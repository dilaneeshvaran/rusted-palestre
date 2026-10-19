use std::fmt;
use std::io;

use crate::fault::Fault;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Move,
    Take,
    Drop,
    Eat,
}

#[derive(Debug)]
pub enum EnvironmentError {
    Fault(Fault),
    Io(io::Error),
    InvalidResponse,
}

impl fmt::Display for EnvironmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fault(fault) => write!(formatter, "{fault}"),
            Self::Io(error) => write!(formatter, "{error}"),
            Self::InvalidResponse => formatter.write_str("invalid callback response"),
        }
    }
}

impl std::error::Error for EnvironmentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Fault(fault) => Some(fault),
            Self::Io(error) => Some(error),
            Self::InvalidResponse => None,
        }
    }
}

pub trait Environment {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError>;
    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError>;
    fn rand(&mut self) -> Result<i64, EnvironmentError>;
}
