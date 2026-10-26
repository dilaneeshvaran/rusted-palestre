use std::collections::VecDeque;
use std::io;

use palestre::env::{ActionKind, Environment, EnvironmentError};
use palestre::fault::Fault;
use palestre::pbc::Program;
use palestre::vm::{ActionRecord, Machine, TurnResult, DEFAULT_GAS_BUDGET, MEMORY_SIZE};

/// one expected callback with the answer given back to the vm
#[derive(Debug)]
enum Answer {
    Sense(u8, Result<i64, EnvironmentError>),
    Act(ActionKind, i64, Result<bool, EnvironmentError>),
    Rand(Result<i64, EnvironmentError>),
}

/// answers callbacks in a fixed order and panics on any callback it did not expect
struct Script {
    answers: VecDeque<Answer>,
}

impl Script {
    fn new(answers: Vec<Answer>) -> Self {
        Self {
            answers: answers.into(),
        }
    }
}

impl Environment for Script {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        match self.answers.pop_front() {
            Some(Answer::Sense(expected, answer)) if expected == sensor => answer,
            other => panic!("unexpected SENSE {sensor}, script has {other:?}"),
        }
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        match self.answers.pop_front() {
            Some(Answer::Act(expected, expected_arg, answer))
                if (expected, expected_arg) == (kind, arg) =>
            {
                answer
            }
            other => panic!(
                "unexpected ACT {} {arg}, script has {other:?}",
                kind.as_str()
            ),
        }
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        match self.answers.pop_front() {
            Some(Answer::Rand(answer)) => answer,
            other => panic!("unexpected RAND, script has {other:?}"),
        }
    }
}

fn run(
    code: &[u8],
    memory: &mut [i64; MEMORY_SIZE],
    script: &mut Script,
) -> Result<TurnResult, EnvironmentError> {
    Machine::new().run_turn(
        &Program {
            constants: vec![],
            code: code.to_vec(),
        },
        memory,
        DEFAULT_GAS_BUDGET,
        script,
    )
}

#[test]
fn every_sensor_number_reaches_the_environment_and_its_reply_is_pushed() {
    // agent 1 alone at (3,4) on a 7x5 grid: wall north, border south, resource east
    let replies = [3, 4, 40, 0, 2, 1, 1, -1, 5, 2, 6, 4, 500, 0];
    let mut code = vec![];
    let mut answers = vec![];
    for (sensor, reply) in (0..).zip(replies) {
        code.extend_from_slice(&[0x60, sensor, 0xF0]);
        answers.push(Answer::Sense(sensor, Ok(reply)));
    }
    code.push(0x00);
    let mut script = Script::new(answers);
    let result = run(&code, &mut [0; MEMORY_SIZE], &mut script).unwrap();
    assert_eq!(result.trace, replies);
    assert_eq!(result.gas_used, 126);
    assert_eq!(result.fault, None);
    assert_eq!(result.act, None);
    assert!(script.answers.is_empty());
}

#[test]
fn callbacks_follow_the_program_order_whatever_the_action_outcome() {
    // RAND, SENSE 3, EAT 2, RAND, each answer traced
    let code = [
        0x70, 0xF0, 0x60, 3, 0xF0, 0x02, 0, 2, 0x61, 3, 0xF0, 0x70, 0xF0, 0x00,
    ];
    for ok in [false, true] {
        let mut script = Script::new(vec![
            Answer::Rand(Ok(i64::MIN)),
            Answer::Sense(3, Ok(5)),
            Answer::Act(ActionKind::Eat, 2, Ok(ok)),
            Answer::Rand(Ok(i64::MAX)),
        ]);
        let result = run(&code, &mut [0; MEMORY_SIZE], &mut script).unwrap();
        assert_eq!(result.trace, [i64::MIN, 5, i64::from(ok), i64::MAX]);
        assert_eq!(
            result.act,
            Some(ActionRecord {
                kind: ActionKind::Eat,
                arg: 2,
                ok
            })
        );
        assert_eq!(result.fault, None);
        assert_eq!(result.gas_used, 35);
        assert!(script.answers.is_empty());
    }
}

#[test]
fn a_fault_from_a_later_callback_keeps_the_earlier_trace_and_restores_memory() {
    // mem[0] = 42, SENSE 2 traced, then SENSE 9 answered with a fault
    let code = [
        0x02, 0, 42, 0x02, 0, 0, 0x31, 0x60, 2, 0xF0, 0x60, 9, 0xF0, 0x00,
    ];
    let mut memory = [17; MEMORY_SIZE];
    let mut script = Script::new(vec![
        Answer::Sense(2, Ok(7)),
        Answer::Sense(9, Err(EnvironmentError::Fault(Fault::BadSensor))),
    ]);
    let result = run(&code, &mut memory, &mut script).unwrap();
    assert_eq!(result.fault, Some(Fault::BadSensor));
    assert_eq!(result.trace, [7]);
    assert_eq!(result.gas_used, 24);
    assert_eq!(memory, [17; MEMORY_SIZE]);
    assert_eq!(result.mem, memory);
    assert!(script.answers.is_empty());
}

#[test]
fn a_transport_error_from_a_later_callback_returns_no_report_and_restores_memory() {
    // mem[0] = 42, SENSE 2 traced, then RAND cannot be answered
    let code = [
        0x02, 0, 42, 0x02, 0, 0, 0x31, 0x60, 2, 0xF0, 0x70, 0xF0, 0x00,
    ];
    for error in [
        EnvironmentError::Io(io::Error::from(io::ErrorKind::ConnectionReset)),
        EnvironmentError::InvalidResponse,
    ] {
        let expected = error.to_string();
        let mut memory = [17; MEMORY_SIZE];
        let mut script = Script::new(vec![Answer::Sense(2, Ok(7)), Answer::Rand(Err(error))]);
        let returned = run(&code, &mut memory, &mut script).unwrap_err();
        assert_eq!(returned.to_string(), expected);
        assert_eq!(memory, [17; MEMORY_SIZE]);
        assert!(script.answers.is_empty());
    }
}
