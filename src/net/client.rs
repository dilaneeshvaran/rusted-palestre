use std::fmt;
use std::io;
use std::net::TcpStream;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::callback::runtime_fault;
use super::frame::{read_frame, write_frame, FrameError, CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX};
use super::messages::{self, valid_session};
use crate::env::{ActionKind, Environment, EnvironmentError};
use crate::vm::{ActionRecord, TurnResult, MEMORY_SIZE};

#[derive(Debug)]
pub enum ClientError {
    Frame(FrameError),
    Io(io::Error),
    Json(serde_json::Error),
    Protocol(&'static str),
    Remote { code: String, message: String },
    Environment(EnvironmentError),
}

impl fmt::Display for ClientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frame(error) => write!(formatter, "frame: {error:?}"),
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Json(error) => write!(formatter, "{error}"),
            Self::Protocol(message) => formatter.write_str(message),
            Self::Remote { code, message } => write!(formatter, "{code}: {message}"),
            Self::Environment(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for ClientError {}

/// executes one remote turn using the caller's environment for all callbacks
pub fn execute_remote(
    mut stream: TcpStream,
    program: &[u8],
    memory: &[i64; MEMORY_SIZE],
    budget: u16,
    environment: &mut dyn Environment,
) -> Result<TurnResult, ClientError> {
    stream.set_nodelay(true).map_err(ClientError::Io)?;
    let mut payload = Vec::with_capacity(SERVER_PAYLOAD_MAX);
    let mut output = Vec::with_capacity(128);
    write_frame(
        &mut stream,
        messages::OPEN,
        br#"{"proto":1,"client":"palestre-cli"}"#,
        CLIENT_PAYLOAD_MAX,
    )
    .map_err(ClientError::Io)?;
    receive_expected(&mut stream, &mut payload, messages::READY)?;
    let ready: Ready = serde_json::from_slice(&payload).map_err(ClientError::Json)?;
    if ready.proto != 1
        || ready.spec != "PBC1"
        || ready.spec_version.is_empty()
        || ready.sessions_max == 0
    {
        return Err(ClientError::Protocol("invalid READY"));
    }
    write_frame(&mut stream, messages::SUBMIT, program, CLIENT_PAYLOAD_MAX)
        .map_err(ClientError::Io)?;
    receive_expected(&mut stream, &mut payload, messages::SESSION)?;
    let session: Session = serde_json::from_slice(&payload).map_err(ClientError::Json)?;
    if !valid_session(&session.session)
        || session.pbc_sha256 != format!("{:x}", Sha256::digest(program))
        || !(1..=65535).contains(&session.code_len)
    {
        return Err(ClientError::Protocol("invalid SESSION"));
    }
    let request =
        serde_json::json!({"session": session.session, "mem": memory.as_slice(), "budget": budget});
    send(&mut stream, &mut output, messages::EXEC, &request)?;
    loop {
        match receive(&mut stream, &mut payload)? {
            messages::SENSE => {
                let request: Sense = serde_json::from_slice(&payload).map_err(ClientError::Json)?;
                match environment.sense(request.k) {
                    Ok(value) => send(
                        &mut stream,
                        &mut output,
                        messages::SENSED,
                        &ValueReply { value },
                    )?,
                    Err(EnvironmentError::Fault(fault))
                        if runtime_fault(fault.as_str().as_bytes()).is_some() =>
                    {
                        send(
                            &mut stream,
                            &mut output,
                            messages::SENSED,
                            &FaultReply {
                                fault: fault.as_str(),
                            },
                        )?;
                    }
                    Err(error) => return Err(ClientError::Environment(error)),
                }
            }
            messages::ACT => {
                let request: Action =
                    serde_json::from_slice(&payload).map_err(ClientError::Json)?;
                let kind = action_kind(&request.kind)?;
                let ok = environment
                    .act(kind, request.arg)
                    .map_err(ClientError::Environment)?;
                send(
                    &mut stream,
                    &mut output,
                    messages::ACTED,
                    &ActedReply { ok },
                )?;
            }
            messages::RAND => {
                let _: Rand = serde_json::from_slice(&payload).map_err(ClientError::Json)?;
                let value = environment.rand().map_err(ClientError::Environment)?;
                send(
                    &mut stream,
                    &mut output,
                    messages::DREW,
                    &ValueReply { value },
                )?;
            }
            messages::RESULT => {
                let result: ResultReply =
                    serde_json::from_slice(&payload).map_err(ClientError::Json)?;
                return result.validate(budget);
            }
            _ => return Err(ClientError::Protocol("unexpected server message")),
        }
    }
}

fn send(
    stream: &mut TcpStream,
    output: &mut Vec<u8>,
    kind: u8,
    message: &impl Serialize,
) -> Result<(), ClientError> {
    output.clear();
    serde_json::to_writer(&mut *output, message).map_err(ClientError::Json)?;
    write_frame(stream, kind, output, CLIENT_PAYLOAD_MAX).map_err(ClientError::Io)
}

fn receive(stream: &mut TcpStream, payload: &mut Vec<u8>) -> Result<u8, ClientError> {
    let kind = read_frame(stream, payload, SERVER_PAYLOAD_MAX)
        .map_err(ClientError::Frame)?
        .ok_or(ClientError::Protocol("server disconnected before RESULT"))?;
    if kind == messages::ERROR {
        let error: ErrorReply = serde_json::from_slice(payload).map_err(ClientError::Json)?;
        return Err(ClientError::Remote {
            code: error.code,
            message: error.message,
        });
    }
    Ok(kind)
}

fn receive_expected(
    stream: &mut TcpStream,
    payload: &mut Vec<u8>,
    expected: u8,
) -> Result<(), ClientError> {
    if receive(stream, payload)? != expected {
        return Err(ClientError::Protocol("unexpected server message"));
    }
    Ok(())
}

fn action_kind(name: &str) -> Result<ActionKind, ClientError> {
    match name {
        "MOVE" => Ok(ActionKind::Move),
        "TAKE" => Ok(ActionKind::Take),
        "DROP" => Ok(ActionKind::Drop),
        "EAT" => Ok(ActionKind::Eat),
        _ => Err(ClientError::Protocol("invalid action kind")),
    }
}

#[derive(Deserialize)]
struct Ready {
    proto: u8,
    spec: String,
    spec_version: String,
    sessions_max: usize,
}

#[derive(Deserialize)]
struct Session {
    session: String,
    pbc_sha256: String,
    code_len: usize,
}

#[derive(Deserialize)]
struct Sense {
    k: u8,
}

#[derive(Deserialize)]
struct Action {
    kind: String,
    arg: i64,
}

#[derive(Deserialize)]
struct Rand {}

#[derive(Serialize)]
struct ValueReply {
    value: i64,
}

#[derive(Serialize)]
struct FaultReply {
    fault: &'static str,
}

#[derive(Serialize)]
struct ActedReply {
    ok: bool,
}

#[derive(Deserialize)]
struct ErrorReply {
    code: String,
    message: String,
}

#[derive(Deserialize)]
struct ResultAction {
    kind: String,
    arg: i64,
    ok: bool,
}

#[derive(Deserialize)]
struct ResultReply {
    mem: Vec<i64>,
    gas_used: u16,
    fault: Option<String>,
    act: Option<ResultAction>,
    trace: Vec<i64>,
}

impl ResultReply {
    fn validate(self, budget: u16) -> Result<TurnResult, ClientError> {
        let mem = self
            .mem
            .as_slice()
            .try_into()
            .map_err(|_| ClientError::Protocol("invalid RESULT memory"))?;
        if self.gas_used > budget || self.trace.len() > usize::from(self.gas_used) {
            return Err(ClientError::Protocol("invalid RESULT gas or trace"));
        }
        let fault = match self.fault {
            None => None,
            Some(name) => Some(
                runtime_fault(name.as_bytes())
                    .ok_or(ClientError::Protocol("invalid RESULT fault"))?,
            ),
        };
        let act = match self.act {
            None => None,
            Some(action) => Some(ActionRecord {
                kind: action_kind(&action.kind)?,
                arg: action.arg,
                ok: action.ok,
            }),
        };
        Ok(TurnResult {
            mem,
            gas_used: self.gas_used,
            fault,
            act,
            trace: self.trace,
        })
    }
}
