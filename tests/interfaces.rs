use std::io;

use palestre::env::{ActionKind, Environment, EnvironmentError};
use palestre::fault::Fault;

#[test]
fn fault_names_match_annex_b5() {
    let faults = [
        (Fault::BadHeader, "BadHeader"),
        (Fault::BadConst, "BadConst"),
        (Fault::BadOpcode, "BadOpcode"),
        (Fault::Truncated, "Truncated"),
        (Fault::PcOutOfRange, "PcOutOfRange"),
        (Fault::BadJump, "BadJump"),
        (Fault::StackUnderflow, "StackUnderflow"),
        (Fault::StackOverflow, "StackOverflow"),
        (Fault::CallStackOverflow, "CallStackOverflow"),
        (Fault::CallStackUnderflow, "CallStackUnderflow"),
        (Fault::OutOfGas, "OutOfGas"),
        (Fault::DivByZero, "DivByZero"),
        (Fault::OutOfBounds, "OutOfBounds"),
        (Fault::BadSensor, "BadSensor"),
        (Fault::BadAction, "BadAction"),
        (Fault::AlreadyActed, "AlreadyActed"),
    ];

    for (fault, name) in faults {
        assert_eq!(fault.as_str(), name);
        assert_eq!(fault.to_string(), name);
    }
}

struct ScriptedEnvironment {
    calls: Vec<&'static str>,
    action: Option<(ActionKind, i64)>,
}

impl Environment for ScriptedEnvironment {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        self.calls.push("sense");
        if sensor == 7 {
            Ok(-1)
        } else {
            Err(EnvironmentError::Fault(Fault::BadSensor))
        }
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        self.calls.push("act");
        self.action = Some((kind, arg));
        Ok(false)
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        self.calls.push("rand");
        Ok(42)
    }
}

#[test]
fn environment_supports_ordered_callbacks_and_failed_actions() -> Result<(), EnvironmentError> {
    let mut scripted = ScriptedEnvironment {
        calls: Vec::with_capacity(3),
        action: None,
    };
    let environment: &mut dyn Environment = &mut scripted;

    assert_eq!(environment.sense(7)?, -1);
    assert!(!environment.act(ActionKind::Move, 0)?);
    assert_eq!(environment.rand()?, 42);

    assert_eq!(scripted.calls, ["sense", "act", "rand"]);
    assert_eq!(scripted.action, Some((ActionKind::Move, 0)));
    Ok(())
}

#[test]
fn sensor_fault_is_distinct_from_callback_failure() {
    let mut scripted = ScriptedEnvironment {
        calls: Vec::with_capacity(1),
        action: None,
    };
    assert!(matches!(
        scripted.sense(255),
        Err(EnvironmentError::Fault(Fault::BadSensor))
    ));

    let disconnected = EnvironmentError::Io(io::Error::from(io::ErrorKind::UnexpectedEof));
    assert!(matches!(disconnected, EnvironmentError::Io(_)));
    assert_eq!(
        EnvironmentError::InvalidResponse.to_string(),
        "invalid callback response"
    );
    assert!(std::error::Error::source(&disconnected).is_some());
    assert!(std::error::Error::source(&EnvironmentError::InvalidResponse).is_none());
}
