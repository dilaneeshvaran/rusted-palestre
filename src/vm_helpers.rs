use crate::fault::Fault;
use crate::vm::{CALL_STACK_SIZE, MEMORY_SIZE};

pub fn load(memory: &[i64; MEMORY_SIZE], address: i64) -> Result<i64, Fault> {
    Ok(memory[memory_index(address)?])
}

pub fn store(memory: &mut [i64; MEMORY_SIZE], address: i64, value: i64) -> Result<(), Fault> {
    memory[memory_index(address)?] = value;
    Ok(())
}

fn memory_index(address: i64) -> Result<usize, Fault> {
    if !(0..MEMORY_SIZE as i64).contains(&address) {
        return Err(Fault::OutOfBounds);
    }
    Ok(address as usize)
}

/// next_pc is pc + instruction_size, not the address of the jump itself.
pub fn relative_target(code: &[u8], next_pc: usize, displacement: i16) -> Result<usize, Fault> {
    let target = next_pc
        .checked_add_signed(isize::from(displacement))
        .ok_or(Fault::BadJump)?;
    validate_target(code, target)
}

pub fn absolute_target(code: &[u8], target: i64) -> Result<usize, Fault> {
    let target = usize::try_from(target).map_err(|_| Fault::BadJump)?;
    validate_target(code, target)
}

fn validate_target(code: &[u8], target: usize) -> Result<usize, Fault> {
    if code.get(target) != Some(&0x43) {
        return Err(Fault::BadJump);
    }
    Ok(target)
}

pub fn push_return(
    stack: &mut [usize; CALL_STACK_SIZE],
    len: &mut usize,
    next_pc: usize,
) -> Result<(), Fault> {
    let slot = stack.get_mut(*len).ok_or(Fault::CallStackOverflow)?;
    *slot = next_pc;
    *len += 1;
    Ok(())
}

pub fn pop_return(stack: &[usize; CALL_STACK_SIZE], len: &mut usize) -> Result<usize, Fault> {
    let index = len.checked_sub(1).ok_or(Fault::CallStackUnderflow)?;
    let target = *stack.get(index).ok_or(Fault::CallStackOverflow)?;
    *len = index;
    Ok(target)
}
