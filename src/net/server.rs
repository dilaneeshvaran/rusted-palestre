use std::io;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::callback::{parse_reply, Reply};
use super::frame::{read_frame, write_frame, FrameError, CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX};
use super::messages::{self, ErrorCode};
use crate::env::{ActionKind, Environment, EnvironmentError};
use crate::pbc::Program;
use crate::vm::Machine;

pub const SESSIONS_MAX: usize = 16;
static NEXT_CONNECTION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Greeting,
    Idle,
    Executing(Option<u8>),
}

impl State {
    fn permits(self, kind: u8) -> bool {
        match self {
            Self::Greeting => kind == messages::OPEN,
            Self::Idle => matches!(kind, messages::SUBMIT | messages::EXEC),
            Self::Executing(expected) => Some(kind) == expected,
        }
    }
}

struct StoredSession {
    id: String,
    program: Program,
}

struct Connection {
    stream: TcpStream,
    state: State,
    sessions: Vec<StoredSession>,
    machine: Machine,
    id: u64,
    payload: Vec<u8>,
    callback_output: Vec<u8>,
}

pub fn serve(listener: TcpListener) -> io::Result<()> {
    loop {
        let (stream, _) = match listener.accept() {
            Ok(connection) => connection,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        thread::Builder::new().spawn(move || {
            if let Err(error) = serve_connection(stream) {
                eprintln!("connection: {error}");
            }
        })?;
    }
}

pub fn serve_connection(stream: TcpStream) -> io::Result<()> {
    Connection::new(stream)?.run()
}

impl Connection {
    fn new(stream: TcpStream) -> io::Result<Self> {
        stream.set_nodelay(true)?;
        let id = NEXT_CONNECTION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .map_err(|_| io::Error::other("connection identifiers exhausted"))?;
        Ok(Self {
            stream,
            state: State::Greeting,
            sessions: Vec::with_capacity(SESSIONS_MAX),
            machine: Machine::new(),
            id,
            payload: Vec::with_capacity(CLIENT_PAYLOAD_MAX),
            callback_output: Vec::with_capacity(128),
        })
    }

    fn run(&mut self) -> io::Result<()> {
        loop {
            let outcome = match read_frame(&mut self.stream, &mut self.payload, CLIENT_PAYLOAD_MAX)
            {
                Ok(Some(kind)) => self.handle_request(kind),
                Ok(None) => return Ok(()),
                Err(error) => Err(error),
            };
            match outcome {
                Ok(()) => {}
                Err(FrameError::Io(error)) => return Err(error),
                Err(FrameError::Protocol(code)) => {
                    send_error(&mut self.stream, code)?;
                    if !code.keeps_open() {
                        return Ok(());
                    }
                }
            }
        }
    }

    fn handle_request(&mut self, kind: u8) -> Result<(), FrameError> {
        if kind != messages::SUBMIT {
            messages::validate_json(&self.payload).map_err(FrameError::Protocol)?;
        }
        if !self.state.permits(kind) {
            return Err(FrameError::Protocol(ErrorCode::UnexpectedMessage));
        }
        match kind {
            messages::OPEN => self.open(),
            messages::SUBMIT => self.submit(),
            messages::EXEC => self.execute(),
            _ => Err(FrameError::Protocol(ErrorCode::UnexpectedMessage)),
        }
    }

    fn open(&mut self) -> Result<(), FrameError> {
        let open: messages::Open = messages::parse(&self.payload).map_err(FrameError::Protocol)?;
        if open.proto.as_u64() != Some(1) {
            return Err(FrameError::Protocol(ErrorCode::BadProto));
        }
        send_json(
            &mut self.stream,
            messages::READY,
            &messages::Ready {
                proto: 1,
                spec: "PBC1",
                spec_version: "1.8.0",
                sessions_max: SESSIONS_MAX,
            },
        )
        .map_err(FrameError::Io)?;
        self.state = State::Idle;
        Ok(())
    }

    fn submit(&mut self) -> Result<(), FrameError> {
        if self.sessions.len() == SESSIONS_MAX {
            return Err(FrameError::Protocol(ErrorCode::TooManySessions));
        }
        let program = Program::load(&self.payload)
            .map_err(|_| FrameError::Protocol(ErrorCode::BadProgram))?;
        let id = format!("c{:x}_s{:x}", self.id, self.sessions.len() + 1);
        let fingerprint = format!("{:x}", Sha256::digest(&self.payload));
        send_json(
            &mut self.stream,
            messages::SESSION,
            &messages::Session {
                session: &id,
                pbc_sha256: &fingerprint,
                code_len: program.code.len(),
            },
        )
        .map_err(FrameError::Io)?;
        self.sessions.push(StoredSession { id, program });
        Ok(())
    }

    fn execute(&mut self) -> Result<(), FrameError> {
        let exec: messages::Exec = messages::parse(&self.payload).map_err(FrameError::Protocol)?;
        let (mut memory, budget) = exec.validate().map_err(FrameError::Protocol)?;
        let session = self
            .sessions
            .iter()
            .find(|session| session.id == exec.session)
            .ok_or(FrameError::Protocol(ErrorCode::NoSuchSession))?;
        self.state = State::Executing(None);
        let mut environment = RemoteEnvironment {
            stream: &mut self.stream,
            state: &mut self.state,
            payload: &mut self.payload,
            output: &mut self.callback_output,
            error: None,
            unexpected_kind: None,
        };
        let result = self
            .machine
            .run_turn(&session.program, &mut memory, budget, &mut environment);
        let unexpected_kind = environment.unexpected_kind;
        if let Some(mut error) = environment.error {
            // validate forbidden JSON after the VM has stopped
            if unexpected_kind.is_some_and(|kind| kind != messages::SUBMIT)
                && messages::validate_json(&self.payload).is_err()
            {
                error = FrameError::Protocol(ErrorCode::BadFrame);
            }
            return Err(error);
        }
        let result = match result {
            Ok(result) => result,
            Err(EnvironmentError::Io(error)) => return Err(FrameError::Io(error)),
            Err(_) => return Err(FrameError::Protocol(ErrorCode::BadFrame)),
        };
        send_json(
            &mut self.stream,
            messages::RESULT,
            &messages::ResultMessage::from(&result),
        )
        .map_err(FrameError::Io)?;
        self.state = State::Idle;
        Ok(())
    }
}

fn send_json(stream: &mut TcpStream, kind: u8, message: &impl Serialize) -> io::Result<()> {
    let payload = serde_json::to_vec(message).map_err(io::Error::other)?;
    write_frame(stream, kind, &payload, SERVER_PAYLOAD_MAX)
}

fn send_error(stream: &mut TcpStream, code: ErrorCode) -> io::Result<()> {
    send_json(
        stream,
        messages::ERROR,
        &messages::ErrorMessage {
            code: code.as_str(),
            message: code.message(),
        },
    )
}

struct RemoteEnvironment<'a> {
    stream: &'a mut TcpStream,
    state: &'a mut State,
    payload: &'a mut Vec<u8>,
    output: &'a mut Vec<u8>,
    error: Option<FrameError>,
    unexpected_kind: Option<u8>,
}

impl RemoteEnvironment<'_> {
    fn exchange(
        &mut self,
        kind: u8,
        reply: u8,
        message: &impl Serialize,
    ) -> Result<(), FrameError> {
        *self.state = State::Executing(Some(reply));
        self.output.clear();
        serde_json::to_writer(&mut *self.output, message)
            .map_err(|error| FrameError::Io(io::Error::other(error)))?;
        write_frame(self.stream, kind, self.output, SERVER_PAYLOAD_MAX).map_err(FrameError::Io)?;
        match read_frame(self.stream, self.payload, CLIENT_PAYLOAD_MAX)? {
            Some(received) => {
                if !self.state.permits(received) {
                    self.unexpected_kind = Some(received);
                    return Err(FrameError::Protocol(ErrorCode::UnexpectedMessage));
                }
                Ok(())
            }
            None => Err(FrameError::Io(io::ErrorKind::UnexpectedEof.into())),
        }
    }

    fn fail(&mut self, error: FrameError) -> EnvironmentError {
        self.error = Some(error);
        EnvironmentError::InvalidResponse
    }
}

impl Environment for RemoteEnvironment<'_> {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        let outcome = self
            .exchange(
                messages::SENSE,
                messages::SENSED,
                &messages::Sense { k: sensor },
            )
            .and_then(|()| {
                parse_reply(messages::SENSED, self.payload).map_err(FrameError::Protocol)
            });
        match outcome {
            Ok(Reply::Value(value)) => Ok(value),
            Ok(Reply::Fault(fault)) => Err(EnvironmentError::Fault(fault)),
            Ok(_) => Err(self.fail(FrameError::Protocol(ErrorCode::BadFrame))),
            Err(error) => Err(self.fail(error)),
        }
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        let outcome = self
            .exchange(
                messages::ACT,
                messages::ACTED,
                &messages::Act {
                    kind: kind.as_str(),
                    arg,
                },
            )
            .and_then(|()| {
                parse_reply(messages::ACTED, self.payload).map_err(FrameError::Protocol)
            });
        match outcome {
            Ok(Reply::Acted(ok)) => Ok(ok),
            Ok(_) => Err(self.fail(FrameError::Protocol(ErrorCode::BadFrame))),
            Err(error) => Err(self.fail(error)),
        }
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        let outcome = self
            .exchange(messages::RAND, messages::DREW, &messages::Rand {})
            .and_then(|()| parse_reply(messages::DREW, self.payload).map_err(FrameError::Protocol));
        match outcome {
            Ok(Reply::Value(value)) => Ok(value),
            Ok(_) => Err(self.fail(FrameError::Protocol(ErrorCode::BadFrame))),
            Err(error) => Err(self.fail(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_permit_only_the_expected_messages() {
        for kind in 0x11..=0x1D {
            assert_eq!(State::Greeting.permits(kind), kind == messages::OPEN);
            assert_eq!(
                State::Idle.permits(kind),
                matches!(kind, messages::SUBMIT | messages::EXEC)
            );
            for reply in [messages::SENSED, messages::ACTED, messages::DREW] {
                assert_eq!(State::Executing(Some(reply)).permits(kind), kind == reply);
            }
            assert!(!State::Executing(None).permits(kind));
        }
    }

    #[test]
    fn callback_serialization_keeps_its_reserved_storage() {
        let mut output = Vec::with_capacity(128);
        let address = output.as_ptr();
        let capacity = output.capacity();
        serde_json::to_writer(&mut output, &messages::Sense { k: u8::MAX }).unwrap();
        for kind in [
            ActionKind::Move,
            ActionKind::Take,
            ActionKind::Drop,
            ActionKind::Eat,
        ] {
            output.clear();
            serde_json::to_writer(
                &mut output,
                &messages::Act {
                    kind: kind.as_str(),
                    arg: i64::MIN,
                },
            )
            .unwrap();
            assert_eq!(output.as_ptr(), address);
            assert_eq!(output.capacity(), capacity);
        }
        output.clear();
        serde_json::to_writer(&mut output, &messages::Rand {}).unwrap();
        assert_eq!(output, b"{}");
        assert_eq!(output.as_ptr(), address);
        assert_eq!(output.capacity(), capacity);
    }

    #[test]
    fn callback_exchanges_reuse_both_prepared_buffers() -> io::Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        let (server, _) = listener.accept()?;
        server.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
        client.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
        let worker = thread::spawn(move || {
            let mut payload = Vec::new();
            for _ in 0..2 {
                for (kind, reply, body) in [
                    (
                        messages::SENSE,
                        messages::SENSED,
                        br#"{"\u0076alue":-9223372036854775808}"#.as_slice(),
                    ),
                    (messages::ACT, messages::ACTED, br#"{"ok":false}"#),
                    (
                        messages::RAND,
                        messages::DREW,
                        br#"{"value":9223372036854775807}"#,
                    ),
                ] {
                    assert_eq!(
                        read_frame(&mut client, &mut payload, SERVER_PAYLOAD_MAX).unwrap(),
                        Some(kind)
                    );
                    let mut response = body.to_vec();
                    response.resize(CLIENT_PAYLOAD_MAX, b' ');
                    write_frame(&mut client, reply, &response, CLIENT_PAYLOAD_MAX).unwrap();
                }
            }
        });
        let mut connection = Connection::new(server)?;
        let input_address = connection.payload.as_ptr();
        let input_capacity = connection.payload.capacity();
        let output_address = connection.callback_output.as_ptr();
        let output_capacity = connection.callback_output.capacity();
        for _ in 0..2 {
            let mut environment = RemoteEnvironment {
                stream: &mut connection.stream,
                state: &mut connection.state,
                payload: &mut connection.payload,
                output: &mut connection.callback_output,
                error: None,
                unexpected_kind: None,
            };
            assert_eq!(environment.sense(13).unwrap(), i64::MIN);
            assert!(!environment.act(ActionKind::Take, i64::MIN).unwrap());
            assert_eq!(environment.rand().unwrap(), i64::MAX);
            assert_eq!(environment.payload.as_ptr(), input_address);
            assert_eq!(environment.payload.capacity(), input_capacity);
            assert_eq!(environment.output.as_ptr(), output_address);
            assert_eq!(environment.output.capacity(), output_capacity);
        }
        worker.join().unwrap();
        Ok(())
    }
}
