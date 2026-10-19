use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    BadHeader,
    BadConst,
    BadOpcode,
    Truncated,
    PcOutOfRange,
    BadJump,
    StackUnderflow,
    StackOverflow,
    CallStackOverflow,
    CallStackUnderflow,
    OutOfGas,
    DivByZero,
    OutOfBounds,
    BadSensor,
    BadAction,
    AlreadyActed,
}

impl Fault {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BadHeader => "BadHeader",
            Self::BadConst => "BadConst",
            Self::BadOpcode => "BadOpcode",
            Self::Truncated => "Truncated",
            Self::PcOutOfRange => "PcOutOfRange",
            Self::BadJump => "BadJump",
            Self::StackUnderflow => "StackUnderflow",
            Self::StackOverflow => "StackOverflow",
            Self::CallStackOverflow => "CallStackOverflow",
            Self::CallStackUnderflow => "CallStackUnderflow",
            Self::OutOfGas => "OutOfGas",
            Self::DivByZero => "DivByZero",
            Self::OutOfBounds => "OutOfBounds",
            Self::BadSensor => "BadSensor",
            Self::BadAction => "BadAction",
            Self::AlreadyActed => "AlreadyActed",
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl std::error::Error for Fault {}
