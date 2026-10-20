use serde::{Deserialize, Serialize};
use serde_json::Number;

use crate::fault::Fault;
use crate::vm::{TurnResult, MEMORY_SIZE};

pub const OPEN: u8 = 0x11;
pub const READY: u8 = 0x12;
pub const SUBMIT: u8 = 0x13;
pub const SESSION: u8 = 0x14;
pub const EXEC: u8 = 0x15;
pub const SENSE: u8 = 0x16;
pub const SENSED: u8 = 0x17;
pub const ACT: u8 = 0x18;
pub const ACTED: u8 = 0x19;
pub const RAND: u8 = 0x1A;
pub const DREW: u8 = 0x1B;
pub const RESULT: u8 = 0x1C;
pub const ERROR: u8 = 0x1D;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    BadFrame,
    BadProto,
    BadProgram,
    TooManySessions,
    NoSuchSession,
    BadMemory,
    BadBudget,
    UnexpectedMessage,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BadFrame => "bad_frame",
            Self::BadProto => "bad_proto",
            Self::BadProgram => "bad_program",
            Self::TooManySessions => "too_many_sessions",
            Self::NoSuchSession => "no_such_session",
            Self::BadMemory => "bad_memory",
            Self::BadBudget => "bad_budget",
            Self::UnexpectedMessage => "unexpected_message",
        }
    }

    pub fn keeps_open(self) -> bool {
        matches!(self, Self::TooManySessions | Self::NoSuchSession)
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::BadFrame => "invalid frame or JSON payload",
            Self::BadProto => "unsupported protocol version",
            Self::BadProgram => "invalid PBC program",
            Self::TooManySessions => "connection session limit reached",
            Self::NoSuchSession => "unknown session on this connection",
            Self::BadMemory => "memory must contain 256 i64 values",
            Self::BadBudget => "budget must be in 1..=65535",
            Self::UnexpectedMessage => "message not permitted in this state",
        }
    }
}

pub fn parse<'a, T: Deserialize<'a>>(payload: &'a [u8]) -> Result<T, ErrorCode> {
    serde_json::from_slice(payload).map_err(|_| ErrorCode::BadFrame)
}

pub fn validate_json(payload: &[u8]) -> Result<(), ErrorCode> {
    parse::<serde::de::IgnoredAny>(payload).map(|_| ())
}

pub fn valid_session(session: &str) -> bool {
    (1..=64).contains(&session.len())
        && session
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

#[derive(Debug, Deserialize)]
pub struct Open {
    pub proto: Number,
    pub client: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Exec {
    pub session: String,
    pub mem: Vec<i64>,
    pub budget: Number,
}

impl Exec {
    pub fn validate(&self) -> Result<([i64; MEMORY_SIZE], u16), ErrorCode> {
        if !valid_session(&self.session) {
            return Err(ErrorCode::BadFrame);
        }
        let memory = self
            .mem
            .as_slice()
            .try_into()
            .map_err(|_| ErrorCode::BadMemory)?;
        let budget = self.budget.as_u64().ok_or(ErrorCode::BadBudget)?;
        if !(1..=65535).contains(&budget) {
            return Err(ErrorCode::BadBudget);
        }
        Ok((memory, budget as u16))
    }
}

#[derive(Serialize)]
pub struct Ready {
    pub proto: u8,
    pub spec: &'static str,
    pub spec_version: &'static str,
    pub sessions_max: usize,
}

#[derive(Serialize)]
pub struct Session<'a> {
    pub session: &'a str,
    pub pbc_sha256: &'a str,
    pub code_len: usize,
}

#[derive(Serialize)]
pub struct Sense {
    pub k: u8,
}

#[derive(Serialize)]
pub struct Act {
    pub kind: &'static str,
    pub arg: i64,
}

#[derive(Serialize)]
pub struct Rand {}

#[derive(Serialize)]
pub struct ErrorMessage {
    pub code: &'static str,
    pub message: &'static str,
}

#[derive(Serialize)]
pub struct ActionResult {
    pub kind: &'static str,
    pub arg: i64,
    pub ok: bool,
}

#[derive(Serialize)]
pub struct ResultMessage<'a> {
    pub mem: &'a [i64],
    pub gas_used: u16,
    pub fault: Option<&'static str>,
    pub act: Option<ActionResult>,
    pub trace: &'a [i64],
}

impl<'a> From<&'a TurnResult> for ResultMessage<'a> {
    fn from(result: &'a TurnResult) -> Self {
        Self {
            mem: &result.mem,
            gas_used: result.gas_used,
            fault: result.fault.map(Fault::as_str),
            act: result.act.map(|act| ActionResult {
                kind: act.kind.as_str(),
                arg: act.arg,
                ok: act.ok,
            }),
            trace: &result.trace,
        }
    }
}
