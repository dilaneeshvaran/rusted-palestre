use crate::decode::Instruction;
use crate::env::{ActionKind, Environment, EnvironmentError};
use crate::fault::Fault;
use crate::pbc::Program;

pub const STACK_SIZE: usize = 64;
pub const CALL_STACK_SIZE: usize = 16;
pub const MEMORY_SIZE: usize = 256;
pub const DEFAULT_GAS_BUDGET: u16 = 1000;

pub type Decoder = fn(&[u8], usize) -> Result<(Instruction, usize), Fault>;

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

#[derive(Debug)]
pub struct Machine {
    stack: [i64; STACK_SIZE],
    stack_len: usize,
    call_stack: [usize; CALL_STACK_SIZE],
    call_stack_len: usize,
    pc: usize,
    gas_remaining: u16,
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    pub fn new() -> Self {
        Self {
            stack: [0; STACK_SIZE],
            stack_len: 0,
            call_stack: [0; CALL_STACK_SIZE],
            call_stack_len: 0,
            pc: 0,
            gas_remaining: 0,
        }
    }

    /// runs the stack, gas and trace instructions with a supplied decoder
    /// other instruction groups return BadOpcode until they are integrated
    /// the decoder must return a valid instruction size and validate its operands
    /// it must not allocate inside the execution loop
    pub fn run_turn_with_decoder(
        &mut self,
        program: &Program,
        _memory: &mut [i64; MEMORY_SIZE],
        budget: u16,
        _environment: &mut dyn Environment,
        decoder: Decoder,
    ) -> Result<TurnResult, EnvironmentError> {
        self.reset_turn(budget);

        // each TRACE costs one gas, so this capacity covers the whole turn
        let mut trace = Vec::with_capacity(usize::from(budget));
        let fault = self.run_loop(program, &mut trace, decoder).err();

        Ok(TurnResult {
            gas_used: budget - self.gas_remaining,
            fault,
            act: None,
            trace,
        })
    }

    fn reset_turn(&mut self, budget: u16) {
        self.stack_len = 0;
        self.call_stack.fill(0);
        self.call_stack_len = 0;
        self.pc = 0;
        self.gas_remaining = budget;
    }

    fn run_loop(
        &mut self,
        program: &Program,
        trace: &mut Vec<i64>,
        decoder: Decoder,
    ) -> Result<(), Fault> {
        loop {
            if self.pc >= program.code.len() {
                return Err(Fault::PcOutOfRange);
            }
            let (instruction, size) = decoder(&program.code, self.pc)?;
            let cost = gas_cost(instruction)?;

            // gas is charged before execution, including execution faults
            if self.gas_remaining < cost {
                return Err(Fault::OutOfGas);
            }
            self.gas_remaining -= cost;

            if instruction == Instruction::Halt {
                return Ok(());
            }
            self.execute(instruction, program, trace)?;
            self.pc += size;
        }
    }

    fn execute(
        &mut self,
        instruction: Instruction,
        program: &Program,
        trace: &mut Vec<i64>,
    ) -> Result<(), Fault> {
        match instruction {
            Instruction::Pushc(index) => {
                let value = program
                    .constants
                    .get(usize::from(index))
                    .copied()
                    .ok_or(Fault::BadConst)?;
                self.push(value)?;
            }
            Instruction::Pushi(value) => self.push(i64::from(value))?,
            Instruction::Pop => {
                self.pop()?;
            }
            Instruction::Dup => {
                self.require_stack(1)?;
                self.push(self.stack[self.stack_len - 1])?;
            }
            Instruction::Swap => {
                self.require_stack(2)?;
                self.stack.swap(self.stack_len - 2, self.stack_len - 1);
            }
            Instruction::Over => {
                self.require_stack(2)?;
                self.push(self.stack[self.stack_len - 2])?;
            }
            Instruction::Rot => {
                self.require_stack(3)?;
                let first = self.stack[self.stack_len - 3];
                self.stack[self.stack_len - 3] = self.stack[self.stack_len - 2];
                self.stack[self.stack_len - 2] = self.stack[self.stack_len - 1];
                self.stack[self.stack_len - 1] = first;
            }
            Instruction::Pushcx => {
                let index = self.pop()?;
                if index < 0 || index >= program.constants.len() as i64 {
                    return Err(Fault::BadConst);
                }
                self.push(program.constants[index as usize])?;
            }
            Instruction::Gas => self.push(i64::from(self.gas_remaining))?,
            Instruction::Trace => trace.push(self.pop()?),
            _ => return Err(Fault::BadOpcode),
        }
        Ok(())
    }

    fn require_stack(&self, count: usize) -> Result<(), Fault> {
        if self.stack_len < count {
            Err(Fault::StackUnderflow)
        } else {
            Ok(())
        }
    }

    fn push(&mut self, value: i64) -> Result<(), Fault> {
        if self.stack_len == STACK_SIZE {
            return Err(Fault::StackOverflow);
        }
        self.stack[self.stack_len] = value;
        self.stack_len += 1;
        Ok(())
    }

    fn pop(&mut self) -> Result<i64, Fault> {
        self.require_stack(1)?;
        self.stack_len -= 1;
        Ok(self.stack[self.stack_len])
    }
}

fn gas_cost(instruction: Instruction) -> Result<u16, Fault> {
    match instruction {
        Instruction::Halt => Ok(0),
        Instruction::Pushc(_)
        | Instruction::Pushi(_)
        | Instruction::Pop
        | Instruction::Dup
        | Instruction::Swap
        | Instruction::Over
        | Instruction::Rot
        | Instruction::Trace => Ok(1),
        Instruction::Pushcx | Instruction::Gas => Ok(2),
        _ => Err(Fault::BadOpcode),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_clears_both_stacks_pc_and_gas() {
        let mut machine = Machine::default();
        assert_eq!(machine.stack.len(), 64);
        assert_eq!(machine.call_stack.len(), 16);
        machine.stack_len = STACK_SIZE;
        machine.call_stack.fill(42);
        machine.call_stack_len = CALL_STACK_SIZE;
        machine.pc = 99;
        machine.gas_remaining = 1;

        machine.reset_turn(DEFAULT_GAS_BUDGET);

        assert_eq!(machine.stack_len, 0);
        assert_eq!(machine.call_stack_len, 0);
        assert_eq!(machine.call_stack, [0; CALL_STACK_SIZE]);
        assert_eq!(machine.pc, 0);
        assert_eq!(machine.gas_remaining, DEFAULT_GAS_BUDGET);
    }

    fn trace_fixture(code: &[u8], pc: usize) -> Result<(Instruction, usize), Fault> {
        match code.get(pc) {
            Some(0x00) => Ok((Instruction::Halt, 1)),
            Some(0xF0) => Ok((Instruction::Trace, 1)),
            Some(_) => Err(Fault::BadOpcode),
            None => Err(Fault::PcOutOfRange),
        }
    }

    #[test]
    fn trace_buffer_keeps_its_storage_when_filled_to_the_budget() {
        for budget in [1_u16, 16, 64] {
            let mut machine = Machine::new();
            machine.reset_turn(budget);
            machine.stack_len = usize::from(budget);
            let mut code = vec![0xF0; usize::from(budget)];
            code.push(0x00);
            let program = Program {
                constants: vec![],
                code,
            };
            let mut trace = Vec::with_capacity(usize::from(budget));
            let storage = trace.as_ptr();
            let capacity = trace.capacity();

            assert_eq!(
                machine.run_loop(&program, &mut trace, trace_fixture),
                Ok(())
            );

            assert_eq!(trace.len(), usize::from(budget));
            assert_eq!(trace.capacity(), capacity);
            assert_eq!(trace.as_ptr(), storage);
            assert_eq!(machine.stack_len, 0);
            assert_eq!(machine.gas_remaining, 0);
        }
    }
}
