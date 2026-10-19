use crate::env::ActionKind;
use crate::fault::Fault;

pub const STACK_SIZE: usize = 64;
pub const CALL_STACK_SIZE: usize = 16;
pub const MEMORY_SIZE: usize = 256;
pub const DEFAULT_GAS_BUDGET: u16 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionRecord {
    pub kind: ActionKind,
    pub arg: i64,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnResult {
    pub gas_used: u16,
    pub fault: Option<Fault>,
    pub act: Option<ActionRecord>,
    pub trace: Vec<i64>,
}
