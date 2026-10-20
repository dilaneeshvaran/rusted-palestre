use std::io;

use palestre::env::{ActionKind, Environment, EnvironmentError};
use palestre::fault::Fault;
use palestre::pbc::Program;
use palestre::vm::{ActionRecord, Machine, TurnResult, MEMORY_SIZE};

#[derive(Default)]
struct TestEnvironment {
    action_ok: bool,
    action_calls: usize,
    sense_calls: usize,
    rand_calls: usize,
    world: i64,
    error: Option<EnvironmentError>,
}

impl Environment for TestEnvironment {
    fn sense(&mut self, _sensor: u8) -> Result<i64, EnvironmentError> {
        self.sense_calls += 1;
        match self.error.take() {
            Some(error) => Err(error),
            None => Ok(-7),
        }
    }

    fn act(&mut self, _kind: ActionKind, _arg: i64) -> Result<bool, EnvironmentError> {
        self.action_calls += 1;
        self.world += 1;
        match self.error.take() {
            Some(error) => Err(error),
            None => Ok(self.action_ok),
        }
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        self.rand_calls += 1;
        match self.error.take() {
            Some(error) => Err(error),
            None => Ok(i64::MIN),
        }
    }
}

fn run(
    code: &[u8],
    budget: u16,
    environment: &mut TestEnvironment,
) -> Result<TurnResult, EnvironmentError> {
    Machine::new().run_turn(
        &Program {
            constants: vec![],
            code: code.to_vec(),
        },
        &mut [0; MEMORY_SIZE],
        budget,
        environment,
    )
}

#[test]
fn sense_and_rand_push_host_values_and_charge_their_costs() {
    let mut environment = TestEnvironment::default();
    let result = run(&[0x60, 13, 0xF0, 0x70, 0xF0, 0x00], 15, &mut environment).unwrap();
    assert_eq!(result.trace, [-7, i64::MIN]);
    assert_eq!(result.gas_used, 15);
    assert_eq!(result.fault, None);
    assert_eq!((environment.sense_calls, environment.rand_calls), (1, 1));
}

#[test]
fn each_action_records_its_argument_and_pushes_its_outcome() {
    for (opcode, kind) in [
        (0, ActionKind::Move),
        (1, ActionKind::Take),
        (2, ActionKind::Drop),
        (3, ActionKind::Eat),
    ] {
        for ok in [false, true] {
            let mut environment = TestEnvironment {
                action_ok: ok,
                ..Default::default()
            };
            let result = run(
                &[0x02, 0xFF, 0xFF, 0x61, opcode, 0xF0, 0x00],
                14,
                &mut environment,
            )
            .unwrap();
            assert_eq!(result.act, Some(ActionRecord { kind, arg: -1, ok }));
            assert_eq!(result.trace, [i64::from(ok)]);
            assert_eq!(result.fault, None);
            assert_eq!(result.gas_used, 14);
            assert_eq!(environment.action_calls, 1);
        }
    }
}

#[test]
fn second_action_is_rejected_even_after_a_failed_action_and_without_an_argument() {
    for ok in [false, true] {
        let mut environment = TestEnvironment {
            action_ok: ok,
            ..Default::default()
        };
        let result = run(
            &[0x02, 0, 2, 0x61, 0, 0xF0, 0x61, 255, 0x00],
            26,
            &mut environment,
        )
        .unwrap();
        assert_eq!(result.fault, Some(Fault::AlreadyActed));
        assert_eq!(result.gas_used, 26);
        assert_eq!(result.trace, [i64::from(ok)]);
        assert_eq!(
            result.act,
            Some(ActionRecord {
                kind: ActionKind::Move,
                arg: 2,
                ok
            })
        );
        assert_eq!(environment.action_calls, 1);
    }
}

#[test]
fn invalid_sensor_and_action_do_not_call_the_host() {
    for (code, fault) in [
        (&[0x60, 14][..], Fault::BadSensor),
        (&[0x02, 0, 0, 0x61, 4][..], Fault::BadAction),
    ] {
        let mut environment = TestEnvironment::default();
        let result = run(code, 100, &mut environment).unwrap();
        assert_eq!(result.fault, Some(fault));
        assert_eq!(
            result.gas_used,
            if fault == Fault::BadSensor { 8 } else { 13 }
        );
        assert_eq!(result.act, None);
        assert_eq!((environment.sense_calls, environment.action_calls), (0, 0));
    }
}

#[test]
fn refused_callbacks_do_not_reach_the_host() {
    for (code, budget) in [
        (&[0x60, 0][..], 7),
        (&[0x70][..], 4),
        (&[0x02, 0, 0, 0x61, 0][..], 12),
    ] {
        let mut environment = TestEnvironment::default();
        let result = run(code, budget, &mut environment).unwrap();
        assert_eq!(result.fault, Some(Fault::OutOfGas));
        assert_eq!(result.act, None);
        assert_eq!(
            (
                environment.sense_calls,
                environment.rand_calls,
                environment.action_calls
            ),
            (0, 0, 0)
        );
    }
}

#[test]
fn callback_faults_produce_reports_but_bad_header_is_an_invalid_response() {
    for code in [&[0x60, 0][..], &[0x70][..], &[0x02, 0, 2, 0x61, 0][..]] {
        let mut environment = TestEnvironment {
            error: Some(EnvironmentError::Fault(Fault::BadSensor)),
            ..Default::default()
        };
        let result = run(code, 100, &mut environment).unwrap();
        assert_eq!(result.fault, Some(Fault::BadSensor));
        if environment.action_calls == 1 {
            assert_eq!(
                result.act,
                Some(ActionRecord {
                    kind: ActionKind::Move,
                    arg: 2,
                    ok: false
                })
            );
        }
        environment.error = Some(EnvironmentError::Fault(Fault::BadHeader));
        assert!(matches!(
            run(code, 100, &mut environment),
            Err(EnvironmentError::InvalidResponse)
        ));
    }
}

#[test]
fn communication_errors_abort_without_a_turn_result() {
    for code in [&[0x60, 0][..], &[0x70][..], &[0x02, 0, 2, 0x61, 0][..]] {
        let mut environment = TestEnvironment {
            error: Some(EnvironmentError::Io(io::Error::from(
                io::ErrorKind::UnexpectedEof,
            ))),
            ..Default::default()
        };
        assert!(matches!(
            run(code, 100, &mut environment),
            Err(EnvironmentError::Io(_))
        ));
        environment.error = Some(EnvironmentError::InvalidResponse);
        assert!(matches!(
            run(code, 100, &mut environment),
            Err(EnvironmentError::InvalidResponse)
        ));
    }
}

#[test]
fn world_restore_belongs_to_the_caller_and_reports_keep_the_attempt() {
    let mut environment = TestEnvironment {
        action_ok: true,
        world: 41,
        ..Default::default()
    };
    let snapshot = environment.world;
    let result = run(&[0x02, 0, 1, 0x61, 0, 0xF0, 0x03], 15, &mut environment).unwrap();
    assert_eq!(result.fault, Some(Fault::StackUnderflow));
    assert_eq!(result.gas_used, 15);
    assert_eq!(result.trace, [1]);
    assert_eq!(
        result.act,
        Some(ActionRecord {
            kind: ActionKind::Move,
            arg: 1,
            ok: true
        })
    );
    assert_eq!(environment.world, 42);
    environment.world = snapshot;
    assert_eq!(environment.world, 41);
    assert!(result.act.unwrap().ok);
}

#[test]
fn action_limit_resets_for_each_turn() {
    let mut machine = Machine::new();
    let mut environment = TestEnvironment::default();
    let program = Program {
        constants: vec![],
        code: vec![0x02, 0, 0, 0x61, 1, 0x00],
    };
    for _ in 0..2 {
        let result = machine
            .run_turn(&program, &mut [0; MEMORY_SIZE], 13, &mut environment)
            .unwrap();
        assert_eq!(result.fault, None);
        assert!(result.act.is_some());
    }
    assert_eq!(environment.action_calls, 2);
}

#[test]
fn real_store_is_rolled_back_while_gas_trace_and_action_survive() {
    let mut environment = TestEnvironment {
        action_ok: true,
        world: 41,
        ..Default::default()
    };
    let world_snapshot = environment.world;
    let mut memory = [17; MEMORY_SIZE];
    let memory_snapshot = memory;
    let program = Program {
        constants: vec![],
        code: vec![
            0x02, 0, 42, 0x02, 0, 255, 0x31, 0x02, 0, 1, 0x61, 0, 0xF0, 0x03,
        ],
    };
    let result = Machine::new()
        .run_turn(&program, &mut memory, 100, &mut environment)
        .unwrap();
    assert_eq!(result.fault, Some(Fault::StackUnderflow));
    assert_eq!(result.gas_used, 22);
    assert_eq!(result.trace, [1]);
    assert_eq!(
        result.act,
        Some(ActionRecord {
            kind: ActionKind::Move,
            arg: 1,
            ok: true
        })
    );
    assert_eq!(memory, memory_snapshot);
    assert_eq!(result.mem, memory_snapshot);
    assert_eq!(environment.world, 42);
    environment.world = world_snapshot;
    assert_eq!(environment.world, 41);
    assert_eq!(result.trace, [1]);
}

#[test]
fn writes_are_rolled_back_for_decode_pc_gas_and_callback_faults() {
    for (suffix, budget, fault) in [
        (vec![0xFF], 100, Fault::BadOpcode),
        (vec![0x02], 100, Fault::Truncated),
        (vec![], 100, Fault::PcOutOfRange),
        (vec![0x70], 10, Fault::OutOfGas),
        (vec![0x60, 0], 100, Fault::BadSensor),
    ] {
        let mut code = vec![0x02, 0, 42, 0x02, 0, 0, 0x31];
        code.extend(suffix);
        let mut memory = [17; MEMORY_SIZE];
        let mut environment = TestEnvironment {
            error: Some(EnvironmentError::Fault(Fault::BadSensor)),
            ..Default::default()
        };
        let result = Machine::new()
            .run_turn(
                &Program {
                    constants: vec![],
                    code,
                },
                &mut memory,
                budget,
                &mut environment,
            )
            .unwrap();
        assert_eq!(result.fault, Some(fault));
        assert_eq!(memory, [17; MEMORY_SIZE]);
        assert_eq!(result.mem, memory);
        assert_eq!(
            result.gas_used,
            if fault == Fault::BadSensor { 15 } else { 7 }
        );
    }
}

#[test]
fn writes_are_also_rolled_back_when_a_callback_cannot_finish() {
    let program = Program {
        constants: vec![],
        code: vec![0x02, 0, 42, 0x02, 0, 0, 0x31, 0x70, 0],
    };
    let mut memory = [17; MEMORY_SIZE];
    let mut environment = TestEnvironment {
        error: Some(EnvironmentError::Io(io::Error::from(
            io::ErrorKind::UnexpectedEof,
        ))),
        ..Default::default()
    };
    let result = Machine::new().run_turn(&program, &mut memory, 100, &mut environment);
    assert!(matches!(result, Err(EnvironmentError::Io(_))));
    assert_eq!(memory, [17; MEMORY_SIZE]);
}

#[test]
fn full_stack_callbacks_report_overflow_but_act_replaces_its_argument() {
    for (suffix, fault, gas_used) in [
        (vec![0x60, 0], Some(Fault::StackOverflow), 72),
        (vec![0x70], Some(Fault::StackOverflow), 69),
        (vec![0x61, 1, 0], None, 76),
    ] {
        let mut code = vec![];
        for _ in 0..64 {
            code.extend_from_slice(&[0x02, 0, 0]);
        }
        code.extend(suffix);
        let mut environment = TestEnvironment::default();
        let result = run(&code, 100, &mut environment).unwrap();
        assert_eq!(result.fault, fault);
        assert_eq!(result.gas_used, gas_used);
    }
}

#[test]
fn gas_is_checked_before_second_action_and_empty_argument() {
    let mut environment = TestEnvironment::default();
    let result = run(&[0x02, 0, 0, 0x61, 0, 0xF0, 0x61, 1], 25, &mut environment).unwrap();
    assert_eq!(result.fault, Some(Fault::OutOfGas));
    assert_eq!(result.gas_used, 14);
    assert_eq!(environment.action_calls, 1);
    let result = run(&[0x61, 0], 100, &mut environment).unwrap();
    assert_eq!(result.fault, Some(Fault::StackUnderflow));
    assert_eq!(result.act, None);
    assert_eq!(result.gas_used, 12);
}
