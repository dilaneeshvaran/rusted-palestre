use palestre::fault::Fault;
use palestre::vm::{CALL_STACK_SIZE, MEMORY_SIZE};
use palestre::vm_helpers::{
    absolute_target, load, pop_return, push_return, relative_target, store,
};

#[test]
fn memory_access_preserves_values_and_neighbouring_cells() {
    let mut memory = [42; MEMORY_SIZE];
    for address in [0, 127, 255] {
        for value in [i64::MIN, -1, 0, i64::MAX] {
            let before = memory;
            assert_eq!(store(&mut memory, address, value), Ok(()));
            assert_eq!(load(&memory, address), Ok(value));
            for (index, (&actual, &previous)) in memory.iter().zip(&before).enumerate() {
                if index != address as usize {
                    assert_eq!(actual, previous);
                }
            }
        }
    }
}

#[test]
fn invalid_memory_addresses_leave_memory_unchanged() {
    let mut memory = [42; MEMORY_SIZE];
    for address in [i64::MIN, -1, 256, i64::MAX] {
        assert_eq!(load(&memory, address), Err(Fault::OutOfBounds));
        assert_eq!(store(&mut memory, address, 7), Err(Fault::OutOfBounds));
        assert_eq!(memory, [42; MEMORY_SIZE]);
    }
}

#[test]
fn relative_targets_start_at_the_next_instruction() {
    let code = [0x43, 0, 0, 0x43, 0, 0x43];
    let pc = 0;
    let instruction_size = 3;
    for (displacement, expected) in [(-3, 0), (0, 3), (2, 5)] {
        assert_eq!(
            relative_target(&code, pc + instruction_size, displacement),
            Ok(expected)
        );
    }
    for displacement in [i16::MIN, -4, -2, 1, 3, i16::MAX] {
        assert_eq!(relative_target(&code, 3, displacement), Err(Fault::BadJump));
    }
}

#[test]
fn target_arithmetic_never_wraps_into_the_code() {
    let code = [0x43];
    for (next_pc, displacement) in [(0, -1), (0, i16::MIN), (usize::MAX, 1)] {
        assert_eq!(
            relative_target(&code, next_pc, displacement),
            Err(Fault::BadJump)
        );
    }
    assert_eq!(relative_target(&[], 0, 0), Err(Fault::BadJump));
}

#[test]
fn absolute_targets_are_bounded_and_require_a_marker() {
    let code = [0x43, 0, 0x43];
    assert_eq!(absolute_target(&code, 0), Ok(0));
    assert_eq!(absolute_target(&code, 2), Ok(2));
    for target in [i64::MIN, -1, 1, 3, i64::MAX] {
        assert_eq!(absolute_target(&code, target), Err(Fault::BadJump));
    }
    assert_eq!(absolute_target(&[], 0), Err(Fault::BadJump));
}

#[test]
fn a_marker_inside_an_operand_is_a_valid_target() {
    let code = [0x02, 0, 0x43, 0];
    assert_eq!(absolute_target(&code, 2), Ok(2));
    assert_eq!(relative_target(&code, 3, -1), Ok(2));
}

#[test]
fn return_stack_holds_sixteen_addresses_and_pops_in_reverse_order() {
    let mut stack = [0; CALL_STACK_SIZE];
    let mut len = 0;
    assert_eq!(pop_return(&stack, &mut len), Err(Fault::CallStackUnderflow));
    assert_eq!(len, 0);
    for address in 0..CALL_STACK_SIZE {
        assert_eq!(push_return(&mut stack, &mut len, address), Ok(()));
    }
    let full_stack = stack;
    assert_eq!(
        push_return(&mut stack, &mut len, 99),
        Err(Fault::CallStackOverflow)
    );
    assert_eq!(stack, full_stack);
    assert_eq!(len, CALL_STACK_SIZE);
    for address in (0..CALL_STACK_SIZE).rev() {
        assert_eq!(pop_return(&stack, &mut len), Ok(address));
    }
    assert_eq!(pop_return(&stack, &mut len), Err(Fault::CallStackUnderflow));
    assert_eq!(len, 0);
}

#[test]
fn returns_preserve_the_saved_address_without_validating_a_marker() {
    let mut stack = [0; CALL_STACK_SIZE];
    let mut len = 0;
    for address in [0, 3, 65535, usize::MAX] {
        assert_eq!(push_return(&mut stack, &mut len, address), Ok(()));
        assert_eq!(pop_return(&stack, &mut len), Ok(address));
    }
}
