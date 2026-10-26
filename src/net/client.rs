use std::fmt;
use std::io;
use std::net::TcpStream;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::callback::runtime_fault;
use super::frame::{read_frame, write_frame, FrameError, CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX};
use super::messages::{
    self, ActedReply, ActionRequest, ErrorReply, ExecRequest, FaultReply, Rand, ReadyReply,
    ResultReply, Sense, SessionReply, ValueReply,
};
use crate::env::{Environment, EnvironmentError};
use crate::vm::{TurnResult, MEMORY_SIZE};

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

/// executes one remote turn on a new session, using the caller's environment for all callbacks
pub fn execute_remote(
    stream: TcpStream,
    program: &[u8],
    memory: &[i64; MEMORY_SIZE],
    budget: u16,
    environment: &mut dyn Environment,
) -> Result<TurnResult, ClientError> {
    RemoteSession::open(stream, program)?.exec(memory, budget, environment)
}

/// one connection whose submitted program can be executed several times (K.4)
#[derive(Debug)]
pub struct RemoteSession {
    stream: TcpStream,
    session: String,
    payload: Vec<u8>,
    output: Vec<u8>,
}

impl RemoteSession {
    /// greets the server and submits the program once
    pub fn open(mut stream: TcpStream, program: &[u8]) -> Result<Self, ClientError> {
        stream.set_nodelay(true).map_err(ClientError::Io)?;
        let mut payload = Vec::with_capacity(SERVER_PAYLOAD_MAX);
        write_frame(
            &mut stream,
            messages::OPEN,
            br#"{"proto":1,"client":"palestre-cli"}"#,
            CLIENT_PAYLOAD_MAX,
        )
        .map_err(ClientError::Io)?;
        receive_expected(&mut stream, &mut payload, messages::READY)?;
        let ready: ReadyReply = serde_json::from_slice(&payload).map_err(ClientError::Json)?;
        ready.validate().map_err(ClientError::Protocol)?;
        write_frame(&mut stream, messages::SUBMIT, program, CLIENT_PAYLOAD_MAX)
            .map_err(ClientError::Io)?;
        receive_expected(&mut stream, &mut payload, messages::SESSION)?;
        let session: SessionReply = serde_json::from_slice(&payload).map_err(ClientError::Json)?;
        session
            .validate(&format!("{:x}", Sha256::digest(program)))
            .map_err(ClientError::Protocol)?;
        Ok(Self {
            stream,
            session: session.session,
            payload,
            output: Vec::with_capacity(128),
        })
    }

    /// opaque identifier, sent back verbatim in every EXEC
    pub fn id(&self) -> &str {
        &self.session
    }

    /// executes the submitted program once more; the server keeps no memory between runs (K.9)
    pub fn exec(
        &mut self,
        memory: &[i64; MEMORY_SIZE],
        budget: u16,
        environment: &mut dyn Environment,
    ) -> Result<TurnResult, ClientError> {
        let request = ExecRequest {
            session: &self.session,
            mem: memory,
            budget,
        };
        send(&mut self.stream, &mut self.output, messages::EXEC, &request)?;
        loop {
            match receive(&mut self.stream, &mut self.payload)? {
                messages::SENSE => {
                    let request: Sense =
                        serde_json::from_slice(&self.payload).map_err(ClientError::Json)?;
                    match environment.sense(request.k) {
                        Ok(value) => send(
                            &mut self.stream,
                            &mut self.output,
                            messages::SENSED,
                            &ValueReply { value },
                        )?,
                        Err(EnvironmentError::Fault(fault))
                            if runtime_fault(fault.as_str().as_bytes()).is_some() =>
                        {
                            send(
                                &mut self.stream,
                                &mut self.output,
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
                    let request: ActionRequest =
                        serde_json::from_slice(&self.payload).map_err(ClientError::Json)?;
                    let kind = request.validate().map_err(ClientError::Protocol)?;
                    let ok = environment
                        .act(kind, request.arg)
                        .map_err(ClientError::Environment)?;
                    send(
                        &mut self.stream,
                        &mut self.output,
                        messages::ACTED,
                        &ActedReply { ok },
                    )?;
                }
                messages::RAND => {
                    let _: Rand =
                        serde_json::from_slice(&self.payload).map_err(ClientError::Json)?;
                    let value = environment.rand().map_err(ClientError::Environment)?;
                    send(
                        &mut self.stream,
                        &mut self.output,
                        messages::DREW,
                        &ValueReply { value },
                    )?;
                }
                messages::RESULT => {
                    let result: ResultReply =
                        serde_json::from_slice(&self.payload).map_err(ClientError::Json)?;
                    return result.validate(budget).map_err(ClientError::Protocol);
                }
                _ => return Err(ClientError::Protocol("unexpected server message")),
            }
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
