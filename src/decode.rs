use crate::fault::Fault;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    Halt,
    Pushc(u16),
    Pushi(i16),
    Pop,
    Dup,
    Swap,
    Over,
    Rot,
    Pushcx,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,
    Eq,
    Lt,
    Gt,
    Not,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Bnot,
    Sar,
    Load,
    Store,
    Jmp(i16),
    Jz(i16),
    Jnz(i16),
    Jumpdest,
    Jmpx,
    Call(i16),
    Ret,
    Callx,
    Sense(u8),
    Act(u8),
    Rand,
    Gas,
    Trace,
}

/// Returns the instruction and its size in bytes, starting at pc.
/// Operand values are checked during execution, after gas is charged.
pub fn decode(code: &[u8], pc: usize) -> Result<(Instruction, usize), Fault> {
    let opcode = *code.get(pc).ok_or(Fault::PcOutOfRange)?;
    if matches!(opcode, 0x01 | 0x02 | 0x40 | 0x41 | 0x42 | 0x50) {
        let operand = code.get(pc + 1..pc + 3).ok_or(Fault::Truncated)?;
        let signed = i16::from_be_bytes([operand[0], operand[1]]);
        let instruction = match opcode {
            0x01 => Instruction::Pushc(u16::from_be_bytes([operand[0], operand[1]])),
            0x02 => Instruction::Pushi(signed),
            0x40 => Instruction::Jmp(signed),
            0x41 => Instruction::Jz(signed),
            0x42 => Instruction::Jnz(signed),
            0x50 => Instruction::Call(signed),
            _ => return Err(Fault::BadOpcode),
        };
        return Ok((instruction, 3));
    }
    if opcode == 0x60 || opcode == 0x61 {
        let operand = *code.get(pc + 1).ok_or(Fault::Truncated)?;
        let instruction = if opcode == 0x60 {
            Instruction::Sense(operand)
        } else {
            Instruction::Act(operand)
        };
        return Ok((instruction, 2));
    }
    let instruction = match opcode {
        0x00 => Instruction::Halt,
        0x03 => Instruction::Pop,
        0x04 => Instruction::Dup,
        0x05 => Instruction::Swap,
        0x06 => Instruction::Over,
        0x07 => Instruction::Rot,
        0x08 => Instruction::Pushcx,
        0x10 => Instruction::Add,
        0x11 => Instruction::Sub,
        0x12 => Instruction::Mul,
        0x13 => Instruction::Div,
        0x14 => Instruction::Mod,
        0x15 => Instruction::Neg,
        0x20 => Instruction::Eq,
        0x21 => Instruction::Lt,
        0x22 => Instruction::Gt,
        0x23 => Instruction::Not,
        0x24 => Instruction::And,
        0x25 => Instruction::Or,
        0x26 => Instruction::Xor,
        0x27 => Instruction::Shl,
        0x28 => Instruction::Shr,
        0x29 => Instruction::Bnot,
        0x2D => Instruction::Sar,
        0x30 => Instruction::Load,
        0x31 => Instruction::Store,
        0x43 => Instruction::Jumpdest,
        0x44 => Instruction::Jmpx,
        0x51 => Instruction::Ret,
        0x52 => Instruction::Callx,
        0x70 => Instruction::Rand,
        0x71 => Instruction::Gas,
        0xF0 => Instruction::Trace,
        _ => return Err(Fault::BadOpcode),
    };
    Ok((instruction, 1))
}

/// Gas charged for one instruction, as specified in B.3.
pub fn gas_cost(instruction: Instruction) -> u16 {
    match instruction {
        Instruction::Halt => 0,
        Instruction::Pushc(_)
        | Instruction::Pushi(_)
        | Instruction::Pop
        | Instruction::Dup
        | Instruction::Swap
        | Instruction::Over
        | Instruction::Rot
        | Instruction::Trace
        | Instruction::Jumpdest => 1,
        Instruction::Pushcx
        | Instruction::Gas
        | Instruction::Add
        | Instruction::Sub
        | Instruction::Mul
        | Instruction::Neg
        | Instruction::Eq
        | Instruction::Lt
        | Instruction::Gt
        | Instruction::Not
        | Instruction::And
        | Instruction::Or
        | Instruction::Bnot
        | Instruction::Jmp(_)
        | Instruction::Jz(_)
        | Instruction::Jnz(_) => 2,
        Instruction::Shl | Instruction::Jmpx => 3,
        Instruction::Xor | Instruction::Load | Instruction::Ret => 4,
        Instruction::Store | Instruction::Rand => 5,
        Instruction::Shr | Instruction::Sar | Instruction::Call(_) => 6,
        Instruction::Div | Instruction::Mod | Instruction::Callx => 7,
        Instruction::Sense(_) => 8,
        Instruction::Act(_) => 12,
    }
}
