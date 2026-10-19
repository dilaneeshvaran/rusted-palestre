#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub constants: Vec<i64>,
    pub code: Vec<u8>,
}
