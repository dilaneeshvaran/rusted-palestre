use serde::{Deserialize, Serialize};
use serde_json::Number;

use super::callback::runtime_fault;
pub use super::callback::{parse_reply, Reply};
use crate::env::ActionKind;
use crate::fault::Fault;
use crate::vm::{ActionRecord, TurnResult, MEMORY_SIZE};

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

#[derive(Debug, Serialize, Deserialize)]
pub struct Open {
    pub proto: Number,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
}

impl Open {
    pub fn validate(&self) -> Result<(), ErrorCode> {
        if self.proto.as_u64() != Some(1) {
            return Err(ErrorCode::BadProto);
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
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

#[derive(Debug, Serialize, Deserialize)]
pub struct Sense {
    pub k: u8,
}

#[derive(Serialize)]
pub struct Act {
    pub kind: &'static str,
    pub arg: i64,
}

#[derive(Debug, Serialize, Deserialize)]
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

fn action_kind(name: &str) -> Result<ActionKind, &'static str> {
    match name {
        "MOVE" => Ok(ActionKind::Move),
        "TAKE" => Ok(ActionKind::Take),
        "DROP" => Ok(ActionKind::Drop),
        "EAT" => Ok(ActionKind::Eat),
        _ => Err("invalid action kind"),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReadyReply {
    pub proto: u8,
    pub spec: String,
    pub spec_version: String,
    pub sessions_max: usize,
}

impl ReadyReply {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.proto != 1
            || self.spec != "PBC1"
            || self.spec_version.is_empty()
            || self.sessions_max == 0
        {
            return Err("invalid READY");
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SessionReply {
    pub session: String,
    pub pbc_sha256: String,
    pub code_len: usize,
}

impl SessionReply {
    pub fn validate(&self, expected_hash: &str) -> Result<(), &'static str> {
        if !valid_session(&self.session)
            || self.pbc_sha256 != expected_hash
            || !(1..=65535).contains(&self.code_len)
        {
            return Err("invalid SESSION");
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ActionRequest {
    pub kind: String,
    pub arg: i64,
}

impl ActionRequest {
    pub fn validate(&self) -> Result<ActionKind, &'static str> {
        action_kind(&self.kind)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ValueReply {
    pub value: i64,
}

#[derive(Serialize)]
pub struct FaultReply {
    pub fault: &'static str,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ActedReply {
    pub ok: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorReply {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ResultAction {
    pub kind: String,
    pub arg: i64,
    pub ok: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ResultReply {
    pub mem: Vec<i64>,
    pub gas_used: u16,
    pub fault: Option<String>,
    pub act: Option<ResultAction>,
    pub trace: Vec<i64>,
}

impl ResultReply {
    pub fn validate(self, budget: u16) -> Result<TurnResult, &'static str> {
        let mem = self
            .mem
            .as_slice()
            .try_into()
            .map_err(|_| "invalid RESULT memory")?;
        if self.gas_used > budget || self.trace.len() > usize::from(self.gas_used) {
            return Err("invalid RESULT gas or trace");
        }
        let fault = match self.fault {
            None => None,
            Some(name) => Some(runtime_fault(name.as_bytes()).ok_or("invalid RESULT fault")?),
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

#[derive(Serialize)]
pub struct ExecRequest<'a> {
    pub session: &'a str,
    pub mem: &'a [i64],
    pub budget: u16,
}
