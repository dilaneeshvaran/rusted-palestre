use std::cell::Cell;

use palestre::decode::{decode, Instruction};
use palestre::env::{ActionKind, Environment, EnvironmentError};
use palestre::fault::Fault;
use palestre::pbc::Program;
use palestre::vm::{ActionRecord, Machine, TurnResult, MEMORY_SIZE};
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

fn memory() -> impl Strategy<Value = [i64; MEMORY_SIZE]> {
    prop::collection::vec(any::<i64>(), MEMORY_SIZE).prop_map(|values| values.try_into().unwrap())
}

fn address() -> impl Strategy<Value = u8> {
    prop_oneof![Just(0), Just(255), any::<u8>()]
}

fn encode(program: &Program) -> Vec<u8> {
    let mut bytes = b"PBC1\x01\x00".to_vec();
    bytes.extend_from_slice(&(program.constants.len() as u16).to_be_bytes());
    for value in &program.constants {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.extend_from_slice(&(program.code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&program.code);
    bytes
}

fn push(code: &mut Vec<u8>, value: i16) {
    code.push(0x02);
    code.extend_from_slice(&value.to_be_bytes());
}

#[derive(Debug, Clone)]
enum Op {
    Store(u8, i16),
    Load(u8),
    Add(i16, i16),
    Sense(u8),
    Rand,
}

fn operation() -> impl Strategy<Value = Op> {
    prop_oneof![
        (address(), any::<i16>()).prop_map(|(address, value)| Op::Store(address, value)),
        address().prop_map(Op::Load),
        (any::<i16>(), any::<i16>()).prop_map(|(a, b)| Op::Add(a, b)),
        (0u8..14).prop_map(Op::Sense),
        Just(Op::Rand),
    ]
}

impl Op {
    fn emit(&self, code: &mut Vec<u8>) {
        match *self {
            Self::Store(address, value) => {
                push(code, value);
                push(code, i16::from(address));
                code.push(0x31);
            }
            Self::Load(address) => {
                push(code, i16::from(address));
                code.extend_from_slice(&[0x30, 0xF0]);
            }
            Self::Add(a, b) => {
                push(code, a);
                push(code, b);
                code.extend_from_slice(&[0x10, 0xF0]);
            }
            Self::Sense(sensor) => code.extend_from_slice(&[0x60, sensor, 0xF0]),
            Self::Rand => code.extend_from_slice(&[0x70, 0xF0]),
        }
    }

    // Expected costs from B.3, independent of the production gas lookup.
    fn costs(&self) -> &'static [u16] {
        match self {
            Self::Store(..) => &[1, 1, 5],
            Self::Load(_) => &[1, 4, 1],
            Self::Add(..) => &[1, 1, 2, 1],
            Self::Sense(_) => &[8, 1],
            Self::Rand => &[5, 1],
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Callback {
    Sense(u8),
    Act(ActionKind, i64),
    Rand,
}

struct Script {
    values: Vec<i64>,
    position: usize,
    action_ok: bool,
    sensor_fault: bool,
    calls: Vec<Callback>,
}

impl Script {
    fn new(values: Vec<i64>, action_ok: bool, sensor_fault: bool) -> Self {
        assert!(!values.is_empty());
        Self {
            values,
            position: 0,
            action_ok,
            sensor_fault,
            calls: Vec::new(),
        }
    }

    fn value(&mut self) -> i64 {
        let value = self.values[self.position % self.values.len()];
        self.position += 1;
        value
    }
}

impl Environment for Script {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        self.calls.push(Callback::Sense(sensor));
        if self.sensor_fault {
            Err(EnvironmentError::Fault(Fault::BadSensor))
        } else {
            Ok(self.value())
        }
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        self.calls.push(Callback::Act(kind, arg));
        Ok(self.action_ok)
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        self.calls.push(Callback::Rand);
        Ok(self.value())
    }
}

thread_local! {
    static STEPS_LEFT: Cell<usize> = const { Cell::new(0) };
}

fn guarded_decode(code: &[u8], pc: usize) -> Result<(Instruction, usize), Fault> {
    STEPS_LEFT.with(|left| {
        assert!(
            left.get() > 0,
            "VM exceeded budget + 1 decoded instructions"
        );
        left.set(left.get() - 1);
    });
    decode(code, pc)
}

fn run(
    machine: &mut Machine,
    program: &Program,
    memory: &mut [i64; MEMORY_SIZE],
    budget: u16,
    script: &mut Script,
) -> TurnResult {
    // Every non-HALT instruction costs at least one gas. Allow one final decode.
    STEPS_LEFT.with(|left| left.set(usize::from(budget) + 1));
    machine
        .run_turn_with_decoder(program, memory, budget, script, guarded_decode)
        .unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("proptest-regressions"))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn loader_accepts_or_rejects_arbitrary_bytes_without_panicking(
        bytes in prop_oneof![
            8 => prop::collection::vec(any::<u8>(), 0..4096),
            1 => prop::collection::vec(any::<u8>(), 98307..98310),
        ],
    ) {
        match Program::load(&bytes) {
            Ok(program) => {
                prop_assert!(program.constants.len() <= 4095);
                prop_assert!((1..=65535).contains(&program.code.len()));
                prop_assert_eq!(encode(&program), bytes);
            }
            Err(fault) => prop_assert_eq!(fault, Fault::BadHeader),
        }
    }

    #[test]
    fn valid_files_round_trip_but_truncation_and_trailing_bytes_fail(
        constants in prop::collection::vec(any::<i64>(), 0..33),
        code in prop::collection::vec(any::<u8>(), 1..257),
        cut in any::<usize>(),
        extra in any::<u8>(),
    ) {
        let program = Program { constants, code };
        let mut bytes = encode(&program);
        prop_assert_eq!(Program::load(&bytes), Ok(program));
        prop_assert_eq!(Program::load(&bytes[..cut % bytes.len()]), Err(Fault::BadHeader));
        bytes.push(extra);
        prop_assert_eq!(Program::load(&bytes), Err(Fault::BadHeader));
    }

    #[test]
    fn decoding_arbitrary_offsets_is_bounded(
        code in prop::collection::vec(any::<u8>(), 0..1024),
        pc in prop_oneof![0usize..2048, Just(usize::MAX)],
    ) {
        match decode(&code, pc) {
            Ok((_, size)) => {
                prop_assert!((1..=3).contains(&size));
                prop_assert!(pc < code.len());
                prop_assert!(size <= code.len() - pc);
            }
            Err(fault) if pc >= code.len() => prop_assert_eq!(fault, Fault::PcOutOfRange),
            Err(fault) => prop_assert!(matches!(fault, Fault::BadOpcode | Fault::Truncated)),
        }
    }

    #[test]
    fn identical_inputs_replay_the_same_report_and_callbacks(
        operations in prop::collection::vec(operation(), 0..25),
        initial in memory(),
        values in prop::collection::vec(any::<i64>(), 1..17),
        budget in 1u16..1025,
        action in 0u8..4,
        argument in any::<i16>(),
        action_ok in any::<bool>(),
        sensor_fault in any::<bool>(),
    ) {
        let mut code = Vec::new();
        for op in &operations { op.emit(&mut code); }
        push(&mut code, argument);
        code.extend_from_slice(&[0x61, action, 0xF0, 0]);
        let program = Program { constants: vec![], code };
        let mut machine = Machine::new();
        let mut first_memory = initial;
        let mut first_script = Script::new(values.clone(), action_ok, sensor_fault);
        let first = run(&mut machine, &program, &mut first_memory, budget, &mut first_script);
        for reuse in [true, false] {
            if !reuse { machine = Machine::new(); }
            let mut next_memory = initial;
            let mut next_script = Script::new(values.clone(), action_ok, sensor_fault);
            let next = run(&mut machine, &program, &mut next_memory, budget, &mut next_script);
            prop_assert_eq!(&first, &next);
            prop_assert_eq!(first_memory, next_memory);
            prop_assert_eq!(&first_script.calls, &next_script.calls);
        }
    }

    #[test]
    fn straight_programs_charge_only_the_executed_instruction_costs(
        operations in prop::collection::vec(operation(), 0..25),
        initial in memory(),
        budget in 1u16..1025,
    ) {
        let mut code = Vec::new();
        let mut costs = Vec::new();
        for op in &operations {
            op.emit(&mut code);
            costs.extend_from_slice(op.costs());
        }
        code.push(0);
        let mut expected_gas = 0;
        let mut expected_fault = None;
        for cost in costs {
            if cost > budget - expected_gas {
                expected_fault = Some(Fault::OutOfGas);
                break;
            }
            expected_gas += cost;
        }
        let program = Program { constants: vec![], code };
        let mut memory = initial;
        let result = run(&mut Machine::new(), &program, &mut memory, budget,
            &mut Script::new(vec![0], false, false));
        prop_assert_eq!(result.gas_used, expected_gas);
        prop_assert_eq!(result.fault, expected_fault);
        if expected_fault.is_some() { prop_assert_eq!(memory, initial); }
    }

    #[test]
    fn generated_loops_stop_when_the_next_instruction_cannot_be_paid(
        operations in prop::collection::vec(operation(), 0..17),
        initial in memory(),
        budget in 1u16..4097,
    ) {
        let mut code = vec![0x43];
        let mut costs = vec![1u16];
        for op in &operations {
            op.emit(&mut code);
            costs.extend_from_slice(op.costs());
        }
        let displacement = -i16::try_from(code.len() + 3).unwrap();
        code.push(0x40);
        code.extend_from_slice(&displacement.to_be_bytes());
        costs.push(2);
        let mut expected_gas = 0;
        for cost in costs.iter().cycle() {
            if *cost > budget - expected_gas { break; }
            expected_gas += cost;
        }
        let program = Program { constants: vec![], code };
        let mut memory = initial;
        let result = run(&mut Machine::new(), &program, &mut memory, budget,
            &mut Script::new(vec![17], true, false));
        prop_assert_eq!(result.fault, Some(Fault::OutOfGas));
        prop_assert_eq!(result.gas_used, expected_gas);
        prop_assert_eq!(memory, initial);
        prop_assert!(result.trace.len() <= usize::from(result.gas_used));
    }

    #[test]
    fn faults_roll_back_writes_but_keep_gas_trace_and_attempted_action(
        initial in memory(),
        address in address(),
        trace in any::<i64>(),
        argument in any::<i64>(),
        action_ok in any::<bool>(),
        failure in 0u8..6,
    ) {
        let changed = initial[usize::from(address)].wrapping_add(1);
        let mut code = vec![0x01, 0, 0];
        push(&mut code, i16::from(address));
        code.extend_from_slice(&[0x31, 0x01, 0, 1, 0xF0, 0x01, 0, 2, 0x61, 2, 0x03]);
        let (tail, fault, gas, budget): (&[u8], Fault, u16, u16) = match failure {
            0 => (&[0xFF], Fault::BadOpcode, 23, 64),
            1 => (&[0x02, 0], Fault::Truncated, 23, 64),
            2 => (&[0x02, 0xFF, 0xFF, 0x30], Fault::OutOfBounds, 28, 64),
            3 => (&[0x02, 0, 1, 0x02, 0, 0, 0x13], Fault::DivByZero, 32, 64),
            4 => (&[0x40, 0, 0, 0], Fault::BadJump, 25, 64),
            _ => (&[0x70], Fault::OutOfGas, 23, 23),
        };
        code.extend_from_slice(tail);
        let program = Program { constants: vec![changed, trace, argument], code };
        let mut memory = initial;
        let mut script = Script::new(vec![0], action_ok, false);
        let result = run(&mut Machine::new(), &program, &mut memory, budget, &mut script);
        prop_assert_eq!(memory, initial);
        prop_assert_eq!(result.mem, initial);
        prop_assert_eq!(result.fault, Some(fault));
        prop_assert_eq!(result.gas_used, gas);
        prop_assert_eq!(result.trace, vec![trace]);
        prop_assert_eq!(result.act, Some(ActionRecord {
            kind: ActionKind::Drop, arg: argument, ok: action_ok,
        }));
        prop_assert_eq!(script.calls, vec![Callback::Act(ActionKind::Drop, argument)]);
    }

    #[test]
    fn stores_change_only_the_addressed_cells(
        initial in memory(),
        other in memory(),
        writes in prop::collection::vec((address(), any::<i64>()), 1..33),
    ) {
        let mut expected = initial;
        let mut constants = Vec::new();
        let mut code = Vec::new();
        for (index, (address, value)) in writes.iter().enumerate() {
            constants.push(*value);
            code.push(0x01);
            code.extend_from_slice(&(index as u16).to_be_bytes());
            push(&mut code, i16::from(*address));
            code.push(0x31);
            expected[usize::from(*address)] = *value;
        }
        code.push(0);
        let program = Program { constants, code };
        let mut machine = Machine::new();
        let mut memory = initial;
        let result = run(&mut machine, &program, &mut memory, 1000,
            &mut Script::new(vec![0], false, false));
        prop_assert_eq!(result.fault, None);
        prop_assert_eq!(memory, expected);
        prop_assert_eq!(result.mem, expected);
        prop_assert_eq!(result.gas_used, writes.len() as u16 * 7);
        let mut other_memory = other;
        let read = Program { constants: vec![], code: vec![0x02, 0, 0, 0x30, 0xF0, 0] };
        let second = run(&mut machine, &read, &mut other_memory, 1000,
            &mut Script::new(vec![0], false, false));
        prop_assert_eq!(second.fault, None);
        prop_assert_eq!(second.trace, vec![other[0]]);
        prop_assert_eq!(other_memory, other);
    }

    #[test]
    fn invalid_memory_indices_fault_without_modifying_memory(
        initial in memory(),
        address in prop_oneof![Just(i64::MIN), -1024i64..0, 256i64..1024, Just(i64::MAX)],
        value in any::<i64>(),
        store in any::<bool>(),
    ) {
        let code = if store { vec![0x01, 0, 0, 0x01, 0, 1, 0x31, 0] }
            else { vec![0x01, 0, 1, 0x30, 0] };
        let program = Program { constants: vec![value, address], code };
        let mut memory = initial;
        let result = run(&mut Machine::new(), &program, &mut memory, 100,
            &mut Script::new(vec![0], false, false));
        prop_assert_eq!(result.fault, Some(Fault::OutOfBounds));
        prop_assert_eq!(result.gas_used, if store { 7 } else { 5 });
        prop_assert_eq!(memory, initial);
    }

    #[test]
    fn arbitrary_programs_respect_report_and_rollback_bounds(
        constants in prop::collection::vec(any::<i64>(), 0..17),
        code in prop::collection::vec(any::<u8>(), 1..257),
        initial in memory(),
        budget in 1u16..257,
    ) {
        let program = Program { constants, code };
        let mut memory = initial;
        let result = run(&mut Machine::new(), &program, &mut memory, budget,
            &mut Script::new(vec![42], false, false));
        prop_assert!(result.gas_used <= budget);
        prop_assert!(result.trace.len() <= usize::from(result.gas_used));
        prop_assert_ne!(result.fault, Some(Fault::BadHeader));
        prop_assert_eq!(result.mem, memory);
        if result.fault.is_some() { prop_assert_eq!(memory, initial); }
    }
}
