use crate::decode::{decode, gas_cost, Instruction};
use crate::env::{ActionKind, Environment, EnvironmentError};
use crate::fault::Fault;
use crate::pbc::Program;
use crate::vm_helpers;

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
    pub mem: [i64; MEMORY_SIZE],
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
    act: Option<ActionRecord>,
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
            act: None,
        }
    }

    pub fn run_turn(
        &mut self,
        program: &Program,
        memory: &mut [i64; MEMORY_SIZE],
        budget: u16,
        environment: &mut dyn Environment,
    ) -> Result<TurnResult, EnvironmentError> {
        self.run_turn_with_decoder(program, memory, budget, environment, decode)
    }

    /// runs a turn with a supplied decoder
    /// the decoder must return a valid instruction size and validate its operands
    /// it must not allocate inside the execution loop
    pub fn run_turn_with_decoder(
        &mut self,
        program: &Program,
        memory: &mut [i64; MEMORY_SIZE],
        budget: u16,
        environment: &mut dyn Environment,
        decoder: Decoder,
    ) -> Result<TurnResult, EnvironmentError> {
        self.reset_turn(budget);
        let snapshot = *memory;

        // each TRACE costs one gas, so this capacity covers the whole turn
        let mut trace = Vec::with_capacity(usize::from(budget));
        let outcome = self.run_loop(program, memory, &mut trace, environment, decoder);
        self.finish_turn(memory, snapshot, budget, trace, outcome)
    }

    fn finish_turn(
        &self,
        memory: &mut [i64; MEMORY_SIZE],
        snapshot: [i64; MEMORY_SIZE],
        budget: u16,
        trace: Vec<i64>,
        outcome: Result<(), EnvironmentError>,
    ) -> Result<TurnResult, EnvironmentError> {
        if outcome.is_err() {
            *memory = snapshot;
        }
        let fault = match outcome {
            Ok(()) => None,
            Err(EnvironmentError::Fault(Fault::BadHeader)) => {
                return Err(EnvironmentError::InvalidResponse);
            }
            Err(EnvironmentError::Fault(fault)) => Some(fault),
            Err(error) => return Err(error),
        };

        Ok(TurnResult {
            mem: *memory,
            gas_used: budget - self.gas_remaining,
            fault,
            act: self.act,
            trace,
        })
    }

    fn reset_turn(&mut self, budget: u16) {
        self.stack_len = 0;
        self.call_stack.fill(0);
        self.call_stack_len = 0;
        self.pc = 0;
        self.gas_remaining = budget;
        self.act = None;
    }

    fn run_loop(
        &mut self,
        program: &Program,
        memory: &mut [i64; MEMORY_SIZE],
        trace: &mut Vec<i64>,
        environment: &mut dyn Environment,
        decoder: Decoder,
    ) -> Result<(), EnvironmentError> {
        loop {
            if self.pc >= program.code.len() {
                return Err(EnvironmentError::Fault(Fault::PcOutOfRange));
            }
            let (instruction, size) =
                decoder(&program.code, self.pc).map_err(EnvironmentError::Fault)?;
            let cost = gas_cost(instruction);

            // gas is charged before execution, including execution faults
            if self.gas_remaining < cost {
                return Err(EnvironmentError::Fault(Fault::OutOfGas));
            }
            self.gas_remaining -= cost;

            if instruction == Instruction::Halt {
                return Ok(());
            }
            match instruction {
                Instruction::Load | Instruction::Store => self
                    .execute_memory(instruction, memory)
                    .map_err(EnvironmentError::Fault)?,
                Instruction::Jmp(_)
                | Instruction::Jz(_)
                | Instruction::Jnz(_)
                | Instruction::Jmpx
                | Instruction::Call(_)
                | Instruction::Ret
                | Instruction::Callx => {
                    self.pc = self
                        .execute_control(instruction, self.pc + size, &program.code)
                        .map_err(EnvironmentError::Fault)?;
                    continue;
                }
                Instruction::Jumpdest => {}
                Instruction::Sense(sensor) => {
                    if sensor > 13 {
                        return Err(EnvironmentError::Fault(Fault::BadSensor));
                    }
                    let value = environment.sense(sensor)?;
                    self.push(value).map_err(EnvironmentError::Fault)?;
                }
                Instruction::Act(kind) => self.execute_action(kind, environment)?,
                Instruction::Rand => {
                    let value = environment.rand()?;
                    self.push(value).map_err(EnvironmentError::Fault)?;
                }
                _ => self
                    .execute(instruction, program, trace)
                    .map_err(EnvironmentError::Fault)?,
            }
            self.pc += size;
        }
    }

    fn execute_memory(
        &mut self,
        instruction: Instruction,
        memory: &mut [i64; MEMORY_SIZE],
    ) -> Result<(), Fault> {
        match instruction {
            Instruction::Load => {
                let address = self.pop()?;
                self.push(vm_helpers::load(memory, address)?)
            }
            Instruction::Store => {
                self.require_stack(2)?;
                let address = self.pop()?;
                let value = self.pop()?;
                vm_helpers::store(memory, address, value)
            }
            _ => Err(Fault::BadOpcode),
        }
    }

    fn execute_control(
        &mut self,
        instruction: Instruction,
        next_pc: usize,
        code: &[u8],
    ) -> Result<usize, Fault> {
        if instruction == Instruction::Ret {
            return vm_helpers::pop_return(&self.call_stack, &mut self.call_stack_len);
        }
        let target = match instruction {
            Instruction::Jmp(offset) | Instruction::Call(offset) => {
                vm_helpers::relative_target(code, next_pc, offset)?
            }
            Instruction::Jz(offset) => {
                if self.pop()? != 0 {
                    return Ok(next_pc);
                }
                vm_helpers::relative_target(code, next_pc, offset)?
            }
            Instruction::Jnz(offset) => {
                if self.pop()? == 0 {
                    return Ok(next_pc);
                }
                vm_helpers::relative_target(code, next_pc, offset)?
            }
            Instruction::Jmpx | Instruction::Callx => {
                vm_helpers::absolute_target(code, self.pop()?)?
            }
            _ => return Err(Fault::BadOpcode),
        };
        if matches!(instruction, Instruction::Call(_) | Instruction::Callx) {
            vm_helpers::push_return(&mut self.call_stack, &mut self.call_stack_len, next_pc)?;
        }
        Ok(target)
    }

    fn execute_action(
        &mut self,
        kind: u8,
        environment: &mut dyn Environment,
    ) -> Result<(), EnvironmentError> {
        if self.act.is_some() {
            return Err(EnvironmentError::Fault(Fault::AlreadyActed));
        }
        let kind = match kind {
            0 => ActionKind::Move,
            1 => ActionKind::Take,
            2 => ActionKind::Drop,
            3 => ActionKind::Eat,
            _ => return Err(EnvironmentError::Fault(Fault::BadAction)),
        };
        let arg = self.pop().map_err(EnvironmentError::Fault)?;
        // keep the attempt even when the callback raises a turn fault
        self.act = Some(ActionRecord {
            kind,
            arg,
            ok: false,
        });
        let ok = environment.act(kind, arg)?;
        self.act = Some(ActionRecord { kind, arg, ok });
        self.push(i64::from(ok)).map_err(EnvironmentError::Fault)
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
            Instruction::Neg => {
                let value = self.pop()?;
                self.push(value.wrapping_neg())?;
            }
            Instruction::Not => {
                let value = self.pop()?;
                self.push(i64::from(value == 0))?;
            }
            Instruction::Bnot => {
                let value = self.pop()?;
                self.push(!value)?;
            }
            Instruction::Add
            | Instruction::Sub
            | Instruction::Mul
            | Instruction::Div
            | Instruction::Mod
            | Instruction::Eq
            | Instruction::Lt
            | Instruction::Gt
            | Instruction::And
            | Instruction::Or
            | Instruction::Xor
            | Instruction::Shl
            | Instruction::Shr
            | Instruction::Sar => self.execute_binary(instruction)?,
            _ => return Err(Fault::BadOpcode),
        }
        Ok(())
    }

    fn execute_binary(&mut self, instruction: Instruction) -> Result<(), Fault> {
        self.require_stack(2)?;
        let b = self.pop()?;
        let a = self.pop()?;
        let value = match instruction {
            Instruction::Add => a.wrapping_add(b),
            Instruction::Sub => a.wrapping_sub(b),
            Instruction::Mul => a.wrapping_mul(b),
            Instruction::Div | Instruction::Mod => {
                if b == 0 {
                    return Err(Fault::DivByZero);
                }
                if instruction == Instruction::Div {
                    a.wrapping_div(b)
                } else {
                    a.wrapping_rem(b)
                }
            }
            Instruction::Eq => i64::from(a == b),
            Instruction::Lt => i64::from(a < b),
            Instruction::Gt => i64::from(a > b),
            Instruction::And => a & b,
            Instruction::Or => a | b,
            Instruction::Xor => a ^ b,
            Instruction::Shl => {
                if (0..=63).contains(&b) {
                    ((a as u64) << b) as i64
                } else {
                    0
                }
            }
            Instruction::Shr => {
                if (0..=63).contains(&b) {
                    ((a as u64) >> b) as i64
                } else {
                    0
                }
            }
            Instruction::Sar => {
                if (0..=63).contains(&b) {
                    a >> b
                } else if a < 0 {
                    -1
                } else {
                    0
                }
            }
            _ => return Err(Fault::BadOpcode),
        };
        self.push(value)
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

#[cfg(test)]
mod tests {
    use super::*;

    struct UnusedEnvironment;

    impl Environment for UnusedEnvironment {
        fn sense(&mut self, _sensor: u8) -> Result<i64, EnvironmentError> {
            panic!("unexpected sense")
        }

        fn act(&mut self, _kind: ActionKind, _arg: i64) -> Result<bool, EnvironmentError> {
            panic!("unexpected act")
        }

        fn rand(&mut self) -> Result<i64, EnvironmentError> {
            panic!("unexpected rand")
        }
    }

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

    #[test]
    fn memory_dispatch_uses_value_then_address_stack_layout() {
        let mut machine = Machine::new();
        let mut memory = [0; MEMORY_SIZE];
        machine.push(99).unwrap();
        machine.push(-7).unwrap();
        machine.push(255).unwrap();
        assert_eq!(
            machine.execute_memory(Instruction::Store, &mut memory),
            Ok(())
        );
        assert_eq!(memory[255], -7);
        assert_eq!(machine.stack_len, 1);
        assert_eq!(machine.stack[0], 99);
        machine.push(255).unwrap();
        assert_eq!(
            machine.execute_memory(Instruction::Load, &mut memory),
            Ok(())
        );
        assert_eq!(&machine.stack[..machine.stack_len], &[99, -7]);
    }

    #[test]
    fn memory_dispatch_checks_stack_depth_before_addresses() {
        let mut machine = Machine::new();
        let mut memory = [42; MEMORY_SIZE];
        assert_eq!(
            machine.execute_memory(Instruction::Load, &mut memory),
            Err(Fault::StackUnderflow)
        );
        for len in [0, 1] {
            machine.stack_len = len;
            machine.stack[0] = -1;
            assert_eq!(
                machine.execute_memory(Instruction::Store, &mut memory),
                Err(Fault::StackUnderflow)
            );
            assert_eq!(memory, [42; MEMORY_SIZE]);
        }
    }

    #[test]
    fn conditional_dispatch_skips_validation_only_when_not_taken() {
        let code = [0x43, 0, 0, 0];
        for (instruction, condition, taken) in [
            (Instruction::Jz(-4), 0, true),
            (Instruction::Jz(-4), -1, false),
            (Instruction::Jnz(-4), -1, true),
            (Instruction::Jnz(-4), 0, false),
        ] {
            let mut machine = Machine::new();
            assert_eq!(
                machine.execute_control(instruction, 3, &code),
                Err(Fault::StackUnderflow)
            );
            machine.push(condition).unwrap();
            let expected = if taken { Err(Fault::BadJump) } else { Ok(3) };
            assert_eq!(machine.execute_control(instruction, 3, &code), expected);
            assert_eq!(machine.stack_len, 0);
        }
    }

    #[test]
    fn calls_save_next_pc_and_returns_accept_unmarked_addresses() {
        let code = [0x02, 0, 0x43, 0];
        for instruction in [Instruction::Call(-1), Instruction::Callx] {
            let mut machine = Machine::new();
            if instruction == Instruction::Callx {
                machine.push(2).unwrap();
            }
            assert_eq!(machine.execute_control(instruction, 3, &code), Ok(2));
            assert_eq!(machine.stack_len, 0);
            assert_eq!(machine.call_stack_len, 1);
            assert_eq!(machine.execute_control(Instruction::Ret, 4, &code), Ok(3));
            assert_eq!(machine.call_stack_len, 0);
        }
    }

    #[test]
    fn invalid_calls_leave_the_return_stack_unchanged() {
        let code = [0x43, 0];
        for len in [0, CALL_STACK_SIZE] {
            for instruction in [Instruction::Call(-1), Instruction::Callx] {
                let mut machine = Machine::new();
                machine.call_stack_len = len;
                machine.call_stack.fill(42);
                if instruction == Instruction::Callx {
                    machine.push(1).unwrap();
                }
                assert_eq!(
                    machine.execute_control(instruction, 2, &code),
                    Err(Fault::BadJump)
                );
                assert_eq!(machine.call_stack_len, len);
                assert_eq!(machine.call_stack, [42; CALL_STACK_SIZE]);
            }
        }
    }

    #[test]
    fn absolute_jump_dispatch_pops_its_target() {
        let mut machine = Machine::new();
        let code = [0x02, 0, 0x43, 0];
        assert_eq!(
            machine.execute_control(Instruction::Jmpx, 1, &code),
            Err(Fault::StackUnderflow)
        );
        machine.push(2).unwrap();
        assert_eq!(machine.execute_control(Instruction::Jmpx, 1, &code), Ok(2));
        assert_eq!(machine.stack_len, 0);
        assert_eq!(machine.call_stack_len, 0);
    }

    #[test]
    fn valid_calls_refuse_a_seventeenth_return_address() {
        for instruction in [Instruction::Call(-1), Instruction::Callx] {
            let mut machine = Machine::new();
            machine.call_stack_len = CALL_STACK_SIZE;
            machine.call_stack.fill(42);
            if instruction == Instruction::Callx {
                machine.push(0).unwrap();
            }
            assert_eq!(
                machine.execute_control(instruction, 1, &[0x43]),
                Err(Fault::CallStackOverflow)
            );
            assert_eq!(machine.call_stack_len, CALL_STACK_SIZE);
            assert_eq!(machine.call_stack, [42; CALL_STACK_SIZE]);
        }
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

            assert!(machine
                .run_loop(
                    &program,
                    &mut [0; MEMORY_SIZE],
                    &mut trace,
                    &mut UnusedEnvironment,
                    trace_fixture
                )
                .is_ok());

            assert_eq!(trace.len(), usize::from(budget));
            assert_eq!(trace.capacity(), capacity);
            assert_eq!(trace.as_ptr(), storage);
            assert_eq!(machine.stack_len, 0);
            assert_eq!(machine.gas_remaining, 0);
        }
    }

    #[test]
    fn fault_finalization_restores_memory_but_keeps_the_execution_report() {
        let mut machine = Machine::new();
        machine.reset_turn(100);
        machine.gas_remaining = 73;
        let attempt = ActionRecord {
            kind: ActionKind::Drop,
            arg: 4,
            ok: true,
        };
        machine.act = Some(attempt);
        let snapshot = [42; MEMORY_SIZE];
        let mut memory = [99; MEMORY_SIZE];
        let result = machine
            .finish_turn(
                &mut memory,
                snapshot,
                100,
                vec![7, -1],
                Err(EnvironmentError::Fault(Fault::OutOfGas)),
            )
            .unwrap();
        assert_eq!(memory, snapshot);
        assert_eq!(result.gas_used, 27);
        assert_eq!(result.fault, Some(Fault::OutOfGas));
        assert_eq!(result.trace, [7, -1]);
        assert_eq!(result.act, Some(attempt));
    }

    #[test]
    fn successful_finalization_keeps_memory_changes() {
        let mut machine = Machine::new();
        machine.reset_turn(100);
        let mut memory = [99; MEMORY_SIZE];
        let result = machine
            .finish_turn(&mut memory, [42; MEMORY_SIZE], 100, vec![], Ok(()))
            .unwrap();
        assert_eq!(memory, [99; MEMORY_SIZE]);
        assert_eq!(result.fault, None);
    }

    #[test]
    fn communication_failure_restores_memory_and_returns_no_report() {
        let mut machine = Machine::new();
        machine.reset_turn(100);
        let mut memory = [99; MEMORY_SIZE];
        let outcome = machine.finish_turn(
            &mut memory,
            [42; MEMORY_SIZE],
            100,
            vec![],
            Err(EnvironmentError::InvalidResponse),
        );
        assert_eq!(memory, [42; MEMORY_SIZE]);
        assert!(matches!(outcome, Err(EnvironmentError::InvalidResponse)));
    }
}
