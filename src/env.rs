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

impl ActionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Move => "MOVE",
            Self::Take => "TAKE",
            Self::Drop => "DROP",
            Self::Eat => "EAT",
        }
    }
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

/// host side of SENSE, ACT and RAND
/// a Fault ends the turn with a report, Io and InvalidResponse end it without one
pub trait Environment {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError>;
    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError>;
    fn rand(&mut self) -> Result<i64, EnvironmentError>;
}

/// isolated one cell world with no resources, energy 1 and a fixed random seed
#[derive(Debug)]
pub struct LocalEnvironment {
    random_state: u64,
}

impl Default for LocalEnvironment {
    fn default() -> Self {
        Self { random_state: 1 }
    }
}

impl Environment for LocalEnvironment {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        match sensor {
            0 | 1 | 3 | 4 | 6 | 9 | 10 | 11 | 13 => Ok(0),
            2 | 5 | 12 => Ok(1),
            7 => Ok(-1),
            8 => Ok(15),
            _ => Err(EnvironmentError::Fault(Fault::BadSensor)),
        }
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        // the cell is empty, so TAKE, DROP and EAT cannot change this world
        Ok(match kind {
            ActionKind::Move => false,
            ActionKind::Take => true,
            ActionKind::Drop | ActionKind::Eat => arg >= 0,
        })
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        self.random_state = self
            .random_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        Ok(self.random_state as i64)
    }
}
