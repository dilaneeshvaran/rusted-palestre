use palestre::decode::{decode, gas_cost, Instruction};
use palestre::fault::Fault;

#[test]
fn every_opcode_has_the_instruction_size_and_gas_from_b3() {
    let cases = [
        (0x00, Instruction::Halt, 1, 0),
        (0x01, Instruction::Pushc(65408), 3, 1),
        (0x02, Instruction::Pushi(-128), 3, 1),
        (0x03, Instruction::Pop, 1, 1),
        (0x04, Instruction::Dup, 1, 1),
        (0x05, Instruction::Swap, 1, 1),
        (0x06, Instruction::Over, 1, 1),
        (0x07, Instruction::Rot, 1, 1),
        (0x08, Instruction::Pushcx, 1, 2),
        (0x10, Instruction::Add, 1, 2),
        (0x11, Instruction::Sub, 1, 2),
        (0x12, Instruction::Mul, 1, 2),
        (0x13, Instruction::Div, 1, 7),
        (0x14, Instruction::Mod, 1, 7),
        (0x15, Instruction::Neg, 1, 2),
        (0x20, Instruction::Eq, 1, 2),
        (0x21, Instruction::Lt, 1, 2),
        (0x22, Instruction::Gt, 1, 2),
        (0x23, Instruction::Not, 1, 2),
        (0x24, Instruction::And, 1, 2),
        (0x25, Instruction::Or, 1, 2),
        (0x26, Instruction::Xor, 1, 4),
        (0x27, Instruction::Shl, 1, 3),
        (0x28, Instruction::Shr, 1, 6),
        (0x29, Instruction::Bnot, 1, 2),
        (0x2D, Instruction::Sar, 1, 6),
        (0x30, Instruction::Load, 1, 4),
        (0x31, Instruction::Store, 1, 5),
        (0x40, Instruction::Jmp(-128), 3, 2),
        (0x41, Instruction::Jz(-128), 3, 2),
        (0x42, Instruction::Jnz(-128), 3, 2),
        (0x43, Instruction::Jumpdest, 1, 1),
        (0x44, Instruction::Jmpx, 1, 3),
        (0x50, Instruction::Call(-128), 3, 6),
        (0x51, Instruction::Ret, 1, 4),
        (0x52, Instruction::Callx, 1, 7),
        (0x60, Instruction::Sense(255), 2, 8),
        (0x61, Instruction::Act(255), 2, 12),
        (0x70, Instruction::Rand, 1, 5),
        (0x71, Instruction::Gas, 1, 2),
        (0xF0, Instruction::Trace, 1, 1),
    ];
    for opcode in 0..=255 {
        let code = [0xFF, opcode, 0xFF, 0x80, 0];
        match cases.iter().find(|(byte, _, _, _)| *byte == opcode) {
            Some((_, instruction, size, gas)) => {
                assert_eq!(decode(&code, 1), Ok((*instruction, *size)), "{opcode:#04x}");
                assert_eq!(decode(&code[..1 + size], 1), Ok((*instruction, *size)));
                assert_eq!(gas_cost(*instruction), *gas, "{opcode:#04x}");
            }
            None => {
                assert_eq!(decode(&code, 1), Err(Fault::BadOpcode));
                assert_eq!(decode(&[opcode], 0), Err(Fault::BadOpcode));
            }
        }
    }
}

#[test]
fn every_immediate_requires_its_complete_operand() {
    for (opcode, size) in [
        (0x01, 3),
        (0x02, 3),
        (0x40, 3),
        (0x41, 3),
        (0x42, 3),
        (0x50, 3),
        (0x60, 2),
        (0x61, 2),
    ] {
        let code = [0xFF, opcode, 0x80, 0x01];
        for available in 1..size {
            assert_eq!(decode(&code[1..1 + available], 0), Err(Fault::Truncated));
            assert_eq!(decode(&code[..1 + available], 1), Err(Fault::Truncated));
        }
    }
}

#[test]
fn decoder_checks_pc_before_reading_and_uses_only_the_target_offset() {
    for pc in [0, 1, usize::MAX] {
        assert_eq!(decode(&[], pc), Err(Fault::PcOutOfRange));
    }
    assert_eq!(decode(&[0], 1), Err(Fault::PcOutOfRange));
    assert_eq!(decode(&[0], usize::MAX), Err(Fault::PcOutOfRange));
    assert_eq!(decode(&[0x02, 0, 0x43], 2), Ok((Instruction::Jumpdest, 1)));
    assert_eq!(decode(&[0x02, 1, 2], 0), Ok((Instruction::Pushi(258), 3)));
}

#[test]
fn multi_byte_operands_keep_their_sign_and_big_endian_order() {
    for (bytes, signed, unsigned) in [
        ([0x00, 0x00], 0, 0),
        ([0x01, 0x02], 258, 258),
        ([0x7F, 0xFF], 32767, 32767),
        ([0x80, 0x00], -32768, 32768),
        ([0xFF, 0xFE], -2, 65534),
        ([0xFF, 0xFF], -1, 65535),
    ] {
        for (opcode, instruction) in [
            (0x01, Instruction::Pushc(unsigned)),
            (0x02, Instruction::Pushi(signed)),
            (0x40, Instruction::Jmp(signed)),
            (0x41, Instruction::Jz(signed)),
            (0x42, Instruction::Jnz(signed)),
            (0x50, Instruction::Call(signed)),
        ] {
            assert_eq!(
                decode(&[opcode, bytes[0], bytes[1]], 0),
                Ok((instruction, 3))
            );
        }
    }
}

#[test]
fn sensor_and_action_operands_are_unsigned_and_checked_by_the_vm() {
    for operand in 0..=u8::MAX {
        assert_eq!(
            decode(&[0x60, operand], 0),
            Ok((Instruction::Sense(operand), 2))
        );
        assert_eq!(
            decode(&[0x61, operand], 0),
            Ok((Instruction::Act(operand), 2))
        );
        assert_eq!(gas_cost(Instruction::Sense(operand)), 8);
        assert_eq!(gas_cost(Instruction::Act(operand)), 12);
    }
}
