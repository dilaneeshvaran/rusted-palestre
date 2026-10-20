use palestre::decode::{decode, Instruction};
use palestre::fault::Fault;

#[test]
fn decodes_every_opcode_and_rejects_every_other_byte() {
    let cases = [
        (0x00, Instruction::Halt, 1),
        (0x01, Instruction::Pushc(65408), 3),
        (0x02, Instruction::Pushi(-128), 3),
        (0x03, Instruction::Pop, 1),
        (0x04, Instruction::Dup, 1),
        (0x05, Instruction::Swap, 1),
        (0x06, Instruction::Over, 1),
        (0x07, Instruction::Rot, 1),
        (0x08, Instruction::Pushcx, 1),
        (0x10, Instruction::Add, 1),
        (0x11, Instruction::Sub, 1),
        (0x12, Instruction::Mul, 1),
        (0x13, Instruction::Div, 1),
        (0x14, Instruction::Mod, 1),
        (0x15, Instruction::Neg, 1),
        (0x20, Instruction::Eq, 1),
        (0x21, Instruction::Lt, 1),
        (0x22, Instruction::Gt, 1),
        (0x23, Instruction::Not, 1),
        (0x24, Instruction::And, 1),
        (0x25, Instruction::Or, 1),
        (0x26, Instruction::Xor, 1),
        (0x27, Instruction::Shl, 1),
        (0x28, Instruction::Shr, 1),
        (0x29, Instruction::Bnot, 1),
        (0x2D, Instruction::Sar, 1),
        (0x30, Instruction::Load, 1),
        (0x31, Instruction::Store, 1),
        (0x40, Instruction::Jmp(-128), 3),
        (0x41, Instruction::Jz(-128), 3),
        (0x42, Instruction::Jnz(-128), 3),
        (0x43, Instruction::Jumpdest, 1),
        (0x44, Instruction::Jmpx, 1),
        (0x50, Instruction::Call(-128), 3),
        (0x51, Instruction::Ret, 1),
        (0x52, Instruction::Callx, 1),
        (0x60, Instruction::Sense(255), 2),
        (0x61, Instruction::Act(255), 2),
        (0x70, Instruction::Rand, 1),
        (0x71, Instruction::Gas, 1),
        (0xF0, Instruction::Trace, 1),
    ];
    for opcode in 0..=255 {
        let code = [0xFF, opcode, 0xFF, 0x80, 0];
        match cases.iter().find(|(byte, _, _)| *byte == opcode) {
            Some((_, instruction, size)) => assert_eq!(decode(&code, 1), Ok((*instruction, *size))),
            None => assert_eq!(decode(&code, 1), Err(Fault::BadOpcode)),
        }
    }
}

#[test]
fn every_immediate_requires_its_complete_operand() {
    for opcode in [0x01, 0x02, 0x40, 0x41, 0x42, 0x50] {
        assert_eq!(decode(&[opcode], 0), Err(Fault::Truncated));
        assert_eq!(decode(&[opcode, 0], 0), Err(Fault::Truncated));
    }
    for opcode in [0x60, 0x61] {
        assert_eq!(decode(&[opcode], 0), Err(Fault::Truncated));
    }
}

#[test]
fn decoder_checks_pc_before_reading_and_uses_only_the_target_offset() {
    for pc in [0, 1, usize::MAX] {
        assert_eq!(decode(&[], pc), Err(Fault::PcOutOfRange));
    }
    assert_eq!(decode(&[0], 1), Err(Fault::PcOutOfRange));
    assert_eq!(decode(&[0x02, 0, 0x43], 2), Ok((Instruction::Jumpdest, 1)));
    assert_eq!(decode(&[0x02, 1, 2], 0), Ok((Instruction::Pushi(258), 3)));
}
