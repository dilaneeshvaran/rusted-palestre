use palestre::env::{ActionKind, Environment, EnvironmentError, LocalEnvironment};
use palestre::fault::Fault;

#[test]
fn isolated_cell_exposes_all_fourteen_sensors() {
    let mut environment = LocalEnvironment::default();
    for (sensor, expected) in [0, 0, 1, 0, 0, 1, 0, -1, 15, 0, 0, 0, 1, 0]
        .into_iter()
        .enumerate()
    {
        assert_eq!(environment.sense(sensor as u8).unwrap(), expected);
    }
    for sensor in 14..=255 {
        assert!(matches!(
            environment.sense(sensor),
            Err(EnvironmentError::Fault(Fault::BadSensor))
        ));
    }
}

#[test]
fn actions_respect_the_empty_cell_and_negative_quantities() {
    let mut environment = LocalEnvironment::default();
    for arg in [i64::MIN, -1, 0, 1, 2, 3, 4, i64::MAX] {
        assert!(!environment.act(ActionKind::Move, arg).unwrap());
        assert!(environment.act(ActionKind::Take, arg).unwrap());
        for kind in [ActionKind::Drop, ActionKind::Eat] {
            assert_eq!(environment.act(kind, arg).unwrap(), arg >= 0);
        }
    }
    assert_eq!(environment.sense(3).unwrap(), 0);
    assert_eq!(environment.sense(4).unwrap(), 0);
    assert_eq!(environment.sense(2).unwrap(), 1);
}

#[test]
fn random_stream_is_repeatable_from_the_fixed_seed() {
    let mut first = LocalEnvironment::default();
    let mut second = LocalEnvironment::default();
    let initial = first.rand().unwrap();
    assert_eq!(initial, second.rand().unwrap());
    assert_ne!(initial, first.rand().unwrap());
    second.rand().unwrap();
    for _ in 0..200 {
        assert_eq!(first.rand().unwrap(), second.rand().unwrap());
    }
}

#[test]
fn action_names_match_the_execution_report() {
    for (kind, expected) in [
        (ActionKind::Move, "MOVE"),
        (ActionKind::Take, "TAKE"),
        (ActionKind::Drop, "DROP"),
        (ActionKind::Eat, "EAT"),
    ] {
        assert_eq!(kind.as_str(), expected);
    }
}
