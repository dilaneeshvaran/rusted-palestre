use palestre::env::LocalEnvironment;
use palestre::fault::Fault;
use palestre::pbc::Program;
use palestre::vm::{Machine, TurnResult, MEMORY_SIZE};

fn run(code: &[u8], constants: &[i64], budget: u16) -> TurnResult {
    Machine::new()
        .run_turn(
            &Program {
                constants: constants.to_vec(),
                code: code.to_vec(),
            },
            &mut [0; MEMORY_SIZE],
            budget,
            &mut LocalEnvironment::default(),
        )
        .unwrap()
}

#[test]
fn arithmetic_comparison_and_bitwise_operations_use_the_correct_order_and_cost() {
    for (opcode, a, b, expected, cost) in [
        (0x10, i64::MAX, 1, i64::MIN, 2),
        (0x11, i64::MIN, 1, i64::MAX, 2),
        (0x11, 3, 8, -5, 2),
        (0x12, i64::MAX, 2, -2, 2),
        (0x13, -7, 2, -3, 7),
        (0x13, i64::MIN, -1, i64::MIN, 7),
        (0x14, -7, 2, -1, 7),
        (0x14, 7, -2, 1, 7),
        (0x14, i64::MIN, -1, 0, 7),
        (0x20, -7, -7, 1, 2),
        (0x20, -7, 7, 0, 2),
        (0x21, -7, 7, 1, 2),
        (0x21, 7, -7, 0, 2),
        (0x22, 7, -7, 1, 2),
        (0x22, -7, 7, 0, 2),
        (0x24, -1, 5, 5, 2),
        (0x25, 2, 5, 7, 2),
        (0x26, -1, 5, -6, 4),
    ] {
        let result = run(&[0x01, 0, 0, 0x01, 0, 1, opcode, 0xF0, 0], &[a, b], 100);
        assert_eq!(result.fault, None, "opcode {opcode:02x}");
        assert_eq!(result.trace, [expected], "opcode {opcode:02x}");
        assert_eq!(result.gas_used, 3 + cost);
    }
}

#[test]
fn unary_arithmetic_is_wrapping_and_not_differs_from_bnot() {
    for (opcode, input, expected) in [
        (0x15, i64::MIN, i64::MIN),
        (0x15, 7, -7),
        (0x23, 0, 1),
        (0x23, -1, 0),
        (0x29, 0, -1),
        (0x29, 5, -6),
    ] {
        let result = run(&[0x01, 0, 0, opcode, 0xF0, 0], &[input], 4);
        assert_eq!(result.fault, None);
        assert_eq!(result.trace, [expected]);
        assert_eq!(result.gas_used, 4);
    }
}

#[test]
fn shifts_cover_signed_values_and_every_count_boundary() {
    for (opcode, value, count, expected, cost) in [
        (0x27, -1, 0, -1, 3),
        (0x28, -7, 0, -7, 6),
        (0x28, 7, 0, 7, 6),
        (0x2D, -7, 0, -7, 6),
        (0x2D, 7, 0, 7, 6),
        (0x27, 1, 63, i64::MIN, 3),
        (0x28, -1, 1, i64::MAX, 6),
        (0x28, -1, 63, 1, 6),
        (0x2D, -7, 1, -4, 6),
        (0x2D, -1, 63, -1, 6),
    ] {
        let result = run(
            &[0x01, 0, 0, 0x01, 0, 1, opcode, 0xF0, 0],
            &[value, count],
            100,
        );
        assert_eq!(result.fault, None);
        assert_eq!(result.trace, [expected]);
        assert_eq!(result.gas_used, 3 + cost);
    }
    for count in [i64::MIN, -1, 64, i64::MAX] {
        for value in [-7, 7] {
            for opcode in [0x27, 0x28, 0x2D] {
                let result = run(
                    &[0x01, 0, 0, 0x01, 0, 1, opcode, 0xF0, 0],
                    &[value, count],
                    100,
                );
                assert_eq!(result.fault, None);
                assert_eq!(
                    result.trace,
                    [if opcode == 0x2D && value < 0 { -1 } else { 0 }]
                );
            }
        }
    }
}

#[test]
fn arithmetic_and_memory_check_all_required_stack_inputs() {
    for opcode in [
        0x10, 0x11, 0x12, 0x13, 0x14, 0x20, 0x21, 0x22, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2D, 0x31,
    ] {
        for code in [vec![opcode], vec![0x02, 0, 0, opcode]] {
            assert_eq!(run(&code, &[], 100).fault, Some(Fault::StackUnderflow));
        }
    }
    for opcode in [0x15, 0x23, 0x29, 0x30, 0x41, 0x42, 0x44, 0x52, 0x61] {
        assert_eq!(
            run(&[opcode, 0, 0], &[], 100).fault,
            Some(Fault::StackUnderflow)
        );
    }
}

#[test]
fn loads_and_stores_at_both_memory_limits_and_persists_across_turns() {
    let mut machine = Machine::new();
    let mut memory = [0; MEMORY_SIZE];
    let mut environment = LocalEnvironment::default();
    for address in [0, 255] {
        let program = Program {
            constants: vec![i64::MIN, address],
            code: vec![0x01, 0, 0, 0x01, 0, 1, 0x31, 0],
        };
        let result = machine
            .run_turn(&program, &mut memory, 100, &mut environment)
            .unwrap();
        assert_eq!(result.fault, None);
        assert_eq!(result.gas_used, 7);
        assert_eq!(result.mem[address as usize], i64::MIN);
        let read = Program {
            constants: vec![address],
            code: vec![0x01, 0, 0, 0x30, 0xF0, 0],
        };
        let result = machine
            .run_turn(&read, &mut memory, 100, &mut environment)
            .unwrap();
        assert_eq!(result.trace, [i64::MIN]);
        assert_eq!(result.gas_used, 6);
        assert_eq!(result.mem, memory);
    }
    assert_eq!(memory[0], i64::MIN);
    assert_eq!(memory[255], i64::MIN);
}

#[test]
fn memory_rejects_negative_and_out_of_range_addresses() {
    for address in [i64::MIN, -1, 256, i64::MAX] {
        let result = run(&[0x01, 0, 0, 0x30], &[address], 100);
        assert_eq!(result.fault, Some(Fault::OutOfBounds));
        assert_eq!(result.gas_used, 5);
        let result = run(&[0x02, 0, 7, 0x01, 0, 0, 0x31], &[address], 100);
        assert_eq!(result.fault, Some(Fault::OutOfBounds));
        assert_eq!(result.gas_used, 7);
        assert_eq!(result.mem, [0; MEMORY_SIZE]);
    }
}

#[test]
fn relative_and_absolute_jumps_can_land_inside_an_operand() {
    for code in [
        vec![0x40, 0, 2, 0x02, 0, 0x43, 0x02, 0, 9, 0xF0, 0],
        vec![
            0x02, 0, 8, 0x44, 0xFF, 0xFF, 0x02, 0, 0x43, 0x02, 0, 9, 0xF0, 0,
        ],
    ] {
        let result = run(&code, &[], 100);
        assert_eq!(result.fault, None);
        assert_eq!(result.trace, [9]);
    }
    let result = run(&[0x02, 0, 7, 0x40, 0xFF, 0xFA, 0], &[], 100);
    assert_eq!(result.fault, Some(Fault::BadJump));
    // target zero is a marker and the backward branch is relative to its next pc
    let result = run(&[0x43, 0x40, 0xFF, 0xFC], &[], 7);
    assert_eq!(result.fault, Some(Fault::OutOfGas));
    assert_eq!(result.gas_used, 7);
}

#[test]
fn conditional_jumps_validate_the_target_only_when_taken() {
    for (opcode, condition) in [(0x41, 1), (0x42, 0)] {
        let result = run(&[0x02, 0, condition, opcode, 0x7F, 0xFF, 0], &[], 100);
        assert_eq!(result.fault, None);
        assert_eq!(result.gas_used, 3);
    }
    for (opcode, condition) in [(0x41, 0), (0x42, 1)] {
        let result = run(&[0x02, 0, condition, opcode, 0, 1, 0xFF, 0x43, 0], &[], 100);
        assert_eq!(result.fault, None);
        assert_eq!(result.gas_used, 4);
        assert_eq!(
            run(&[0x02, 0, condition, opcode, 0, 0, 0], &[], 100).fault,
            Some(Fault::BadJump)
        );
    }
}

#[test]
fn jumps_reject_negative_past_end_and_unmarked_targets() {
    for target in [i64::MIN, -1, 0, 4, i64::MAX] {
        for opcode in [0x44, 0x52] {
            assert_eq!(
                run(&[0x01, 0, 0, opcode, 0], &[target], 100).fault,
                Some(Fault::BadJump)
            );
        }
    }
    for offset in [i16::MIN, -4, 0, i16::MAX] {
        let bytes = offset.to_be_bytes();
        for opcode in [0x40, 0x50] {
            assert_eq!(
                run(&[opcode, bytes[0], bytes[1], 0], &[], 100).fault,
                Some(Fault::BadJump)
            );
        }
    }
}

#[test]
fn calls_return_without_requiring_a_marker_at_the_return_address() {
    let relative = run(&[0x50, 0, 1, 0, 0x43, 0x02, 0, 7, 0xF0, 0x51], &[], 100);
    assert_eq!(relative.trace, [7]);
    assert_eq!(relative.fault, None);
    assert_eq!(relative.gas_used, 13);
    let absolute = run(
        &[0x02, 0, 5, 0x52, 0, 0x43, 0x02, 0, 7, 0xF0, 0x51],
        &[],
        100,
    );
    assert_eq!(absolute.trace, [7]);
    assert_eq!(absolute.fault, None);
    assert_eq!(absolute.gas_used, 15);
    // RET may restore code_len, which faults at the start of the next cycle
    let result = run(&[0x40, 0, 2, 0x43, 0x51, 0x43, 0x50, 0xFF, 0xFA], &[], 100);
    assert_eq!(result.fault, Some(Fault::PcOutOfRange));
    assert_eq!(result.gas_used, 14);
}

#[test]
fn call_stack_overflow_and_reset_work_for_both_call_forms() {
    for code in [vec![0x43, 0x50, 0xFF, 0xFC], vec![0x43, 0x02, 0, 0, 0x52]] {
        let mut machine = Machine::new();
        let result = machine
            .run_turn(
                &Program {
                    constants: vec![],
                    code,
                },
                &mut [0; MEMORY_SIZE],
                1000,
                &mut LocalEnvironment::default(),
            )
            .unwrap();
        assert_eq!(result.fault, Some(Fault::CallStackOverflow));
        let result = machine
            .run_turn(
                &Program {
                    constants: vec![],
                    code: vec![0x51],
                },
                &mut [0; MEMORY_SIZE],
                100,
                &mut LocalEnvironment::default(),
            )
            .unwrap();
        assert_eq!(result.fault, Some(Fault::CallStackUnderflow));
    }
}

#[test]
fn all_fifteen_runtime_faults_are_observable_with_the_real_decoder() {
    let mut full_stack = vec![];
    for _ in 0..65 {
        full_stack.extend_from_slice(&[0x02, 0, 0]);
    }
    for (code, budget, fault) in [
        (vec![0x01, 0, 0], 100, Fault::BadConst),
        (vec![0xFF], 100, Fault::BadOpcode),
        (vec![0x02, 0], 100, Fault::Truncated),
        (vec![0x02, 0, 0], 100, Fault::PcOutOfRange),
        (vec![0x40, 0, 0], 100, Fault::BadJump),
        (vec![0x03], 100, Fault::StackUnderflow),
        (full_stack, 100, Fault::StackOverflow),
        (vec![0x43, 0x50, 0xFF, 0xFC], 1000, Fault::CallStackOverflow),
        (vec![0x51], 100, Fault::CallStackUnderflow),
        (vec![0x70], 1, Fault::OutOfGas),
        (vec![0x02, 0, 1, 0x02, 0, 0, 0x13], 100, Fault::DivByZero),
        (vec![0x02, 0xFF, 0xFF, 0x30], 100, Fault::OutOfBounds),
        (vec![0x60, 255], 100, Fault::BadSensor),
        (vec![0x02, 0, 0, 0x61, 255], 100, Fault::BadAction),
        (vec![0x02, 0, 0, 0x61, 0, 0x61, 0], 100, Fault::AlreadyActed),
    ] {
        let result = run(&code, &[], budget);
        assert_eq!(result.fault, Some(fault));
        assert_ne!(result.fault, Some(Fault::BadHeader));
    }
    assert_eq!(Program::load(b"not a pbc file"), Err(Fault::BadHeader));
}

#[test]
fn division_and_remainder_by_zero_are_charged_before_faulting() {
    for opcode in [0x13, 0x14] {
        let result = run(&[0x02, 0, 1, 0x02, 0, 0, opcode], &[], 100);
        assert_eq!(result.fault, Some(Fault::DivByZero));
        assert_eq!(result.gas_used, 9);
    }
}
