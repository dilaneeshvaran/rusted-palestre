use palestre::decode::Instruction;
use palestre::env::{ActionKind, Environment, EnvironmentError};
use palestre::fault::Fault;
use palestre::pbc::Program;
use palestre::vm::{Machine, TurnResult, DEFAULT_GAS_BUDGET, MEMORY_SIZE, STACK_SIZE};

struct UnusedEnvironment;

impl Environment for UnusedEnvironment {
    fn sense(&mut self, _sensor: u8) -> Result<i64, EnvironmentError> {
        panic!("core instructions must not call sense")
    }

    fn act(&mut self, _kind: ActionKind, _arg: i64) -> Result<bool, EnvironmentError> {
        panic!("core instructions must not call act")
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        panic!("core instructions must not call rand")
    }
}

// this fixture covers the core opcodes while the full decoder is pending
fn decode_fixture(code: &[u8], pc: usize) -> Result<(Instruction, usize), Fault> {
    let opcode = code.get(pc).copied().ok_or(Fault::PcOutOfRange)?;
    if opcode == 0x01 || opcode == 0x02 {
        let bytes = code.get(pc + 1..pc + 3).ok_or(Fault::Truncated)?;
        let instruction = if opcode == 0x01 {
            Instruction::Pushc(u16::from_be_bytes([bytes[0], bytes[1]]))
        } else {
            Instruction::Pushi(i16::from_be_bytes([bytes[0], bytes[1]]))
        };
        return Ok((instruction, 3));
    }
    let instruction = match opcode {
        0x00 => Instruction::Halt,
        0x03 => Instruction::Pop,
        0x04 => Instruction::Dup,
        0x05 => Instruction::Swap,
        0x06 => Instruction::Over,
        0x07 => Instruction::Rot,
        0x08 => Instruction::Pushcx,
        0x71 => Instruction::Gas,
        0xF0 => Instruction::Trace,
        _ => return Err(Fault::BadOpcode),
    };
    Ok((instruction, 1))
}

fn run(code: Vec<u8>, constants: Vec<i64>, budget: u16) -> TurnResult {
    Machine::new()
        .run_turn_with_decoder(
            &Program { constants, code },
            &mut [0; MEMORY_SIZE],
            budget,
            &mut UnusedEnvironment,
            decode_fixture,
        )
        .unwrap()
}

fn pushi(code: &mut Vec<u8>, value: i16) {
    code.push(0x02);
    code.extend_from_slice(&value.to_be_bytes());
}

#[test]
fn halt_is_free_and_stops_before_the_next_byte() {
    let result = run(vec![0x00, 0xFF], vec![], 1);
    assert_eq!(result.gas_used, 0);
    assert_eq!(result.fault, None);
    assert_eq!(result.act, None);
    assert!(result.trace.is_empty());
}

#[test]
fn halt_succeeds_after_the_last_gas_is_spent() {
    let result = run(vec![0x02, 0, 7, 0x00], vec![], 1);
    assert_eq!(result.gas_used, 1);
    assert_eq!(result.fault, None);
}

#[test]
fn gas_pushes_998_with_the_usual_budget() {
    let result = run(vec![0x71, 0xF0, 0x00], vec![], DEFAULT_GAS_BUDGET);
    assert_eq!(result.trace, [998]);
    assert_eq!(result.gas_used, 3);
    assert_eq!(result.fault, None);
}

#[test]
fn gas_can_spend_the_entire_budget_before_halt() {
    let result = run(vec![0x71, 0x00], vec![], 2);
    assert_eq!(result.gas_used, 2);
    assert_eq!(result.fault, None);
}

#[test]
fn pushi_sign_extends_and_advances_over_its_operand() {
    let mut code = Vec::new();
    for value in [i16::MIN, -1, 0, i16::MAX] {
        pushi(&mut code, value);
        code.push(0xF0);
    }
    code.push(0x00);
    let result = run(code, vec![], 8);
    assert_eq!(result.trace, [-32768, -1, 0, 32767]);
    assert_eq!(result.gas_used, 8);
    assert_eq!(result.fault, None);
}

#[test]
fn pushc_reads_first_and_last_constant_as_i64() {
    let result = run(
        vec![0x01, 0, 0, 0xF0, 0x01, 0, 1, 0xF0, 0x00],
        vec![i64::MIN, i64::MAX],
        4,
    );
    assert_eq!(result.trace, [i64::MIN, i64::MAX]);
    assert_eq!(result.gas_used, 4);
    assert_eq!(result.fault, None);
}

#[test]
fn pushc_reports_bad_const_after_charging_gas() {
    for (index, constants) in [(0_u16, vec![]), (1, vec![42]), (u16::MAX, vec![42])] {
        let bytes = index.to_be_bytes();
        let result = run(vec![0x01, bytes[0], bytes[1], 0x00], constants, 1);
        assert_eq!(result.fault, Some(Fault::BadConst));
        assert_eq!(result.gas_used, 1);
    }
}

#[test]
fn pushcx_pops_the_index_and_pushes_the_constant() {
    let result = run(
        vec![0x02, 0, 0, 0x08, 0xF0, 0x02, 0, 1, 0x08, 0xF0, 0x00],
        vec![i64::MIN, i64::MAX],
        8,
    );
    assert_eq!(result.trace, [i64::MIN, i64::MAX]);
    assert_eq!(result.gas_used, 8);
    assert_eq!(result.fault, None);
}

#[test]
fn pushcx_rejects_negative_and_out_of_range_i64_indices() {
    for index in [i64::MIN, -1, 1, i64::MAX] {
        let result = run(vec![0x01, 0, 0, 0x08, 0x00], vec![index], 3);
        assert_eq!(result.fault, Some(Fault::BadConst));
        assert_eq!(result.gas_used, 3);
    }
    let result = run(vec![0x02, 0, 0, 0x08, 0x00], vec![], 3);
    assert_eq!(result.fault, Some(Fault::BadConst));
    assert_eq!(result.gas_used, 3);
}

#[test]
fn stack_operations_keep_the_specified_order() {
    let cases = [
        (vec![10, 20], 0x03, vec![10]),
        (vec![10], 0x04, vec![10, 10]),
        (vec![10, 20], 0x05, vec![10, 20]),
        (vec![10, 20], 0x06, vec![10, 20, 10]),
        (vec![10, 20, 30], 0x07, vec![10, 30, 20]),
    ];
    for (values, opcode, expected_trace) in cases {
        let mut code = Vec::new();
        for value in &values {
            pushi(&mut code, *value);
        }
        code.push(opcode);
        code.extend(vec![0xF0; expected_trace.len()]);
        code.push(0x00);
        let expected_gas = (values.len() + 1 + expected_trace.len()) as u16;
        let result = run(code, vec![], expected_gas);
        assert_eq!(result.trace, expected_trace, "opcode {opcode:02x}");
        assert_eq!(result.gas_used, expected_gas);
        assert_eq!(result.fault, None);
    }
}

#[test]
fn each_stack_instruction_checks_all_required_inputs() {
    for (opcode, required, cost) in [
        (0x03, 1, 1),
        (0x04, 1, 1),
        (0x05, 2, 1),
        (0x06, 2, 1),
        (0x07, 3, 1),
        (0x08, 1, 2),
        (0xF0, 1, 1),
    ] {
        for count in 0..required {
            let mut code = Vec::new();
            for _ in 0..count {
                pushi(&mut code, 0);
            }
            code.extend_from_slice(&[opcode, 0x00]);
            let result = run(code, vec![], 100);
            assert_eq!(result.fault, Some(Fault::StackUnderflow));
            assert_eq!(result.gas_used, count + cost);
        }
    }
}

#[test]
fn every_instruction_that_grows_a_full_stack_reports_overflow() {
    for (suffix, cost) in [
        (vec![0x01, 0, 0], 1),
        (vec![0x02, 0, 0], 1),
        (vec![0x04], 1),
        (vec![0x06], 1),
        (vec![0x71], 2),
    ] {
        let mut code = Vec::new();
        for _ in 0..STACK_SIZE {
            pushi(&mut code, 0);
        }
        code.extend(suffix);
        code.push(0x00);
        let result = run(code, vec![42], 100);
        assert_eq!(result.fault, Some(Fault::StackOverflow));
        assert_eq!(result.gas_used, STACK_SIZE as u16 + cost);
    }
}

#[test]
fn operations_without_net_growth_work_on_a_full_stack() {
    for (suffix, cost) in [
        (vec![0x00], 0),
        (vec![0x05, 0x00], 1),
        (vec![0x07, 0x00], 1),
        (vec![0x08, 0xF0, 0x00], 3),
    ] {
        let mut code = Vec::new();
        for _ in 0..STACK_SIZE {
            pushi(&mut code, 0);
        }
        code.extend(suffix);
        let result = run(code, vec![42], 100);
        assert_eq!(result.fault, None);
        assert_eq!(result.gas_used, STACK_SIZE as u16 + cost);
    }
}

#[test]
fn out_of_gas_takes_precedence_over_overflow_on_a_full_stack() {
    let mut code = Vec::new();
    for _ in 0..STACK_SIZE {
        pushi(&mut code, 0);
    }
    pushi(&mut code, 1);
    let result = run(code, vec![], STACK_SIZE as u16);
    assert_eq!(result.fault, Some(Fault::OutOfGas));
    assert_eq!(result.gas_used, STACK_SIZE as u16);
}

#[test]
fn out_of_gas_takes_precedence_over_bad_const_and_underflow() {
    for suffix in [vec![0x01, 0, 0], vec![0x03], vec![0x08], vec![0xF0]] {
        let mut code = vec![0x02, 0, 0, 0x03];
        code.extend(suffix);
        let result = run(code, vec![], 2);
        assert_eq!(result.fault, Some(Fault::OutOfGas));
        assert_eq!(result.gas_used, 2);
    }
}

#[test]
fn refused_instruction_leaves_unspent_gas_unchanged() {
    let result = run(vec![0x02, 0, 7, 0x71, 0x00], vec![], 2);
    assert_eq!(result.fault, Some(Fault::OutOfGas));
    assert_eq!(result.gas_used, 1);
    assert!(result.trace.is_empty());
}

#[test]
fn trace_pops_the_value_and_survives_a_later_fault() {
    let result = run(vec![0x02, 0, 7, 0xF0, 0xF0, 0x00], vec![], 3);
    assert_eq!(result.trace, [7]);
    assert_eq!(result.gas_used, 3);
    assert_eq!(result.fault, Some(Fault::StackUnderflow));
}

#[test]
fn refused_trace_does_not_add_a_value() {
    let result = run(vec![0x02, 0, 7, 0xF0, 0x00], vec![], 1);
    assert!(result.trace.is_empty());
    assert_eq!(result.gas_used, 1);
    assert_eq!(result.fault, Some(Fault::OutOfGas));
}

#[test]
fn pc_range_is_checked_even_when_no_gas_remains() {
    let empty = run(vec![], vec![], 1);
    assert_eq!(empty.fault, Some(Fault::PcOutOfRange));
    assert_eq!(empty.gas_used, 0);

    let result = run(vec![0x02, 0, 7], vec![], 1);
    assert_eq!(result.fault, Some(Fault::PcOutOfRange));
    assert_eq!(result.gas_used, 1);
}

#[test]
fn unknown_opcode_is_reported_before_gas_is_checked() {
    let result = run(vec![0x02, 0, 7, 0xFF], vec![], 1);
    assert_eq!(result.fault, Some(Fault::BadOpcode));
    assert_eq!(result.gas_used, 1);
}

#[test]
fn truncated_operand_is_reported_before_gas_is_checked() {
    for suffix in [vec![0x01], vec![0x01, 0], vec![0x02], vec![0x02, 0]] {
        let mut code = vec![0x02, 0, 7];
        code.extend(suffix);
        let result = run(code, vec![], 1);
        assert_eq!(result.fault, Some(Fault::Truncated));
        assert_eq!(result.gas_used, 1);
    }
}

#[test]
fn machine_resets_each_turn_and_preserves_the_supplied_memory() {
    let mut machine = Machine::new();
    let mut memory = [0; MEMORY_SIZE];
    memory[0] = i64::MIN;
    memory[MEMORY_SIZE - 1] = i64::MAX;
    let initial_memory = memory;
    for code in [
        vec![0x02, 0, 7, 0x00],
        vec![0x03, 0x00],
        vec![0x71, 0xF0, 0x00],
        vec![0x71, 0xF0, 0x00],
    ] {
        let expected = match code[0] {
            0x02 => (1, None, vec![]),
            0x03 => (1, Some(Fault::StackUnderflow), vec![]),
            _ => (3, None, vec![998]),
        };
        let result = machine
            .run_turn_with_decoder(
                &Program {
                    constants: vec![],
                    code,
                },
                &mut memory,
                DEFAULT_GAS_BUDGET,
                &mut UnusedEnvironment,
                decode_fixture,
            )
            .unwrap();
        assert_eq!((result.gas_used, result.fault, result.trace), expected);
        assert_eq!(memory, initial_memory);
    }
}

#[test]
fn trace_is_reserved_for_the_budget_including_the_maximum_budget() {
    for budget in [1, DEFAULT_GAS_BUDGET, u16::MAX] {
        let mut code = Vec::new();
        // keep the fixture within the 65535-byte code limit
        let repetitions = (budget / 2).min((u16::MAX - 1) / 4);
        for _ in 0..repetitions {
            code.extend_from_slice(&[0x02, 0, 7, 0xF0]);
        }
        code.push(0x00);
        let result = run(code, vec![], budget);
        assert_eq!(result.fault, None);
        assert_eq!(result.gas_used, repetitions * 2);
        assert_eq!(result.trace.len(), usize::from(repetitions));
        assert!(result.trace.iter().all(|value| *value == 7));
        assert!(result.trace.capacity() >= usize::from(budget));
    }
}
