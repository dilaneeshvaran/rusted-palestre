use std::fs;

use palestre::arena::{play, Agent, MatchError, MatchReport, Setup, World};
use palestre::env::ActionKind;
use palestre::fault::Fault;
use palestre::pbc::Program;
use palestre::vm::ActionRecord;

const IDLE: &[u8] = &[0x00];

fn program(code: &[u8]) -> Program {
    Program {
        constants: vec![],
        code: code.to_vec(),
    }
}

/// PUSHI arg, ACT kind, HALT
fn act(kind: u8, arg: i16) -> Vec<u8> {
    let [high, low] = arg.to_be_bytes();
    vec![0x02, high, low, 0x61, kind, 0x00]
}

/// TAKE on turn 1, then ACT kind with arg on later turns
fn take_then(kind: u8, arg: i16) -> Vec<u8> {
    let [high, low] = arg.to_be_bytes();
    vec![
        0x60, 5, 0x02, 0, 1, 0x20, 0x41, 0, 6, 0x02, 0, 0, 0x61, 1, 0x00, 0x43, 0x02, high, low,
        0x61, kind, 0x00,
    ]
}

/// four columns, three rows, a wall at (2,0), 7 resources at (1,1) and 2 at (3,2)
fn setup(starts: [(i64, i64); 2], energy: i64, turns_max: i64) -> Setup {
    Setup {
        width: 4,
        height: 3,
        walls: vec![(2, 0)],
        resources: vec![((1, 1), 7), ((3, 2), 2)],
        starts,
        energy,
        turns_max,
        gas_budget: 1000,
        eat_rate: 10,
        seed: 1,
    }
}

fn run(setup: &Setup, first: &[u8], second: &[u8]) -> MatchReport {
    play(setup, [&program(first), &program(second)]).unwrap()
}

fn agent(report: &MatchReport, id: usize) -> Agent {
    report.world.agents()[id]
}

/// a program of the interop pack, the same file the other groups run
fn interop(name: &str) -> Program {
    let path = format!(
        "{}/tests/interop/programs/{name}.pbc",
        env!("CARGO_MANIFEST_DIR")
    );
    Program::load(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn sensors_describe_the_acting_agent_and_its_neighbourhood() {
    let mut sense_all = vec![];
    for sensor in 0..=13 {
        sense_all.extend_from_slice(&[0x60, sensor, 0xF0]);
    }
    sense_all.push(0x00);
    let report = run(&setup([(1, 0), (0, 0)], 20, 1), &sense_all, &sense_all);
    // x, y, energy, carried, cell, turn, id, distance, blocked, resources, x_max, y_max, turns_max, occupied
    assert_eq!(
        report.turns[0].result.trace,
        [1, 0, 20, 0, 0, 1, 0, 1, 0b0011, 0b0100, 3, 2, 1, 0b1000]
    );
    assert_eq!(
        report.turns[1].result.trace,
        [0, 0, 20, 0, 0, 1, 1, 1, 0b1001, 0, 3, 2, 1, 0b0010]
    );
    assert_eq!(report.turns[0].result.gas_used, 14 * 9);
}

#[test]
fn a_dead_agent_is_neither_counted_nor_blocking_for_the_rest_of_the_turn() {
    // agent 0 dies at the end of its turn 1; agent 1 still plays turn 1 entirely
    let look_then_move_east = [0x60, 7, 0xF0, 0x60, 13, 0xF0, 0x02, 0, 1, 0x61, 0, 0x00];
    let report = run(&setup([(1, 0), (0, 0)], 1, 10), IDLE, &look_then_move_east);
    assert_eq!(report.last_turn, 1);
    assert_eq!(report.turns.len(), 2);
    assert_eq!(report.turns[1].result.trace, [-1, 0]);
    assert!(report.turns[1].result.act.unwrap().ok);
    let mover = agent(&report, 1);
    assert_eq!(
        (mover.x, mover.y, mover.energy, mover.alive),
        (1, 0, -1, false)
    );
    // both carry nothing, so energy decides even between dead agents (E.5)
    assert_eq!(report.winner, Some(0));
}

#[test]
fn moves_fail_outside_the_grid_into_walls_onto_living_agents_and_for_bad_directions() {
    for (direction, ok, position, energy) in [
        (0, false, (1, 0), 19),
        (1, false, (1, 0), 19),
        (2, true, (1, 1), 18),
        (3, false, (1, 0), 19),
        (4, false, (1, 0), 19),
        (-1, false, (1, 0), 19),
    ] {
        let report = run(&setup([(1, 0), (0, 0)], 20, 1), &act(0, direction), IDLE);
        assert_eq!(
            report.turns[0].result.act,
            Some(ActionRecord {
                kind: ActionKind::Move,
                arg: i64::from(direction),
                ok
            })
        );
        let mover = agent(&report, 0);
        assert_eq!(((mover.x, mover.y), mover.energy), (position, energy));
    }
}

#[test]
fn take_drop_and_eat_respect_their_limits() {
    // turn 1 takes 5 of the 7 resources and leaves energy 19
    for (kind, arg, ok, carried, energy, cell) in [
        (ActionKind::Take, 0, true, 7, 18, 0),
        (ActionKind::Drop, 3, true, 2, 18, 5),
        (ActionKind::Drop, 9, true, 0, 18, 7),
        (ActionKind::Drop, -1, false, 5, 18, 2),
        (ActionKind::Eat, 2, true, 3, 38, 2),
        (ActionKind::Eat, 9, true, 0, 68, 2),
        (ActionKind::Eat, -1, false, 5, 18, 2),
    ] {
        let code = match kind {
            ActionKind::Move => unreachable!(),
            ActionKind::Take => 1,
            ActionKind::Drop => 2,
            ActionKind::Eat => 3,
        };
        let report = run(&setup([(1, 1), (0, 2)], 20, 2), &take_then(code, arg), IDLE);
        assert_eq!(report.turns[2].result.fault, None);
        assert_eq!(
            report.turns[2].result.act,
            Some(ActionRecord {
                kind,
                arg: i64::from(arg),
                ok
            })
        );
        let actor = agent(&report, 0);
        assert_eq!(
            (actor.carried, actor.energy),
            (carried, energy),
            "{kind:?} {arg}"
        );
        assert_eq!(report.world.resource_at(1, 1), cell, "{kind:?} {arg}");
    }
}

#[test]
fn a_fault_restores_the_world_but_keeps_the_report_and_the_turn_decrement() {
    // act, trace its outcome, then POP an empty stack
    for (kind, arg) in [(1, 0), (0, 2)] {
        let mut code = act(kind, arg);
        code.truncate(5);
        code.extend_from_slice(&[0xF0, 0x03]);
        let report = run(&setup([(1, 1), (0, 2)], 20, 1), &code, IDLE);
        let turn = &report.turns[0];
        assert_eq!(turn.result.fault, Some(Fault::StackUnderflow));
        assert_eq!(turn.result.gas_used, 15);
        assert_eq!(turn.result.trace, [1]);
        assert!(turn.result.act.unwrap().ok);
        // the take or the move happened during the turn and is rolled back
        assert_eq!(
            turn.after,
            Agent {
                x: 1,
                y: 1,
                energy: 19,
                carried: 0,
                alive: true
            }
        );
        assert_eq!(report.world.resource_at(1, 1), 7);
    }
}

#[test]
fn death_drops_carried_resources_on_the_current_cell() {
    let report = run(&setup([(1, 1), (0, 2)], 2, 10), &act(1, 0), IDLE);
    // turn 1 takes 5, turn 2 takes the last 2, then both agents run out of energy
    assert_eq!(report.last_turn, 2);
    assert_eq!(report.turns.len(), 4);
    assert_eq!(report.turns[2].result.act.map(|act| act.ok), Some(true));
    for id in 0..2 {
        let state = agent(&report, id);
        assert!(!state.alive);
        assert_eq!((state.energy, state.carried), (0, 0));
    }
    assert_eq!(report.world.resource_at(1, 1), 7);
    assert_eq!(report.winner, None);
}

#[test]
fn turns_max_ends_the_match_and_identifiers_never_break_a_tie() {
    let report = run(&setup([(1, 1), (0, 2)], 20, 3), IDLE, IDLE);
    assert_eq!(report.last_turn, 3);
    assert_eq!(report.turns.len(), 6);
    assert_eq!(report.turns[5].number, 3);
    assert_eq!(report.turns[5].agent, 1);
    assert!(report.world.agents().iter().all(|agent| agent.alive));
    assert_eq!(report.winner, None);
}

#[test]
fn the_winner_carries_the_most_then_has_the_most_energy() {
    // agent 0 takes 5 resources
    let report = run(&setup([(1, 1), (0, 2)], 20, 1), &act(1, 0), IDLE);
    assert_eq!(report.winner, Some(0));
    // agent 0 spends one more energy moving south
    let report = run(&setup([(1, 1), (0, 2)], 20, 1), &act(0, 2), IDLE);
    assert_eq!(report.winner, Some(1));
}

#[test]
fn rand_draws_one_seeded_stream_in_turn_order() {
    let draw = [0x70, 0xF0, 0x00];
    let report = run(&setup([(1, 1), (0, 2)], 20, 1), &draw, &draw);
    assert_eq!(report.turns[0].result.trace, [6364136223846793006]);
    assert_eq!(report.turns[1].result.trace, [-4561710125552423657]);
    let mut other_seed = setup([(1, 1), (0, 2)], 20, 1);
    other_seed.seed = 2;
    let report = run(&other_seed, &draw, &draw);
    assert_ne!(report.turns[0].result.trace, [6364136223846793006]);
}

#[test]
fn a_fault_does_not_rewind_the_rand_stream() {
    // agent 0 draws, traces, then POPs an empty stack: agent 1 still gets the next value
    let report = run(
        &setup([(1, 1), (0, 2)], 20, 1),
        &[0x70, 0xF0, 0x03],
        &[0x70, 0xF0, 0x00],
    );
    assert_eq!(report.turns[0].result.fault, Some(Fault::StackUnderflow));
    assert_eq!(report.turns[0].result.trace, [6364136223846793006]);
    assert_eq!(report.turns[1].result.trace, [-4561710125552423657]);
}

#[test]
fn invalid_setups_are_rejected_before_any_turn() {
    let valid = setup([(1, 1), (0, 2)], 20, 1);
    let changes: [fn(&mut Setup); 10] = [
        |setup| setup.width = 0,
        |setup| setup.height = 257,
        |setup| setup.walls.push((4, 0)),
        |setup| setup.resources.push(((2, 0), 1)),
        |setup| setup.resources.push(((0, 0), -1)),
        |setup| setup.starts = [(2, 0), (0, 2)],
        |setup| setup.starts = [(0, 2), (0, 2)],
        |setup| setup.gas_budget = 0,
        |setup| setup.energy = 0,
        |setup| setup.turns_max = 0,
    ];
    for change in changes {
        let mut invalid = valid.clone();
        change(&mut invalid);
        assert!(matches!(World::new(&invalid), Err(MatchError::Setup(_))));
        assert!(matches!(
            play(&invalid, [&program(IDLE), &program(IDLE)]),
            Err(MatchError::Setup(_))
        ));
    }
    assert!(World::new(&valid).is_ok());
}

#[test]
fn demo_match_replays_identically_and_the_harvester_wins() {
    let load = |name: &str| {
        let path = format!("{}/agents/{name}", env!("CARGO_MANIFEST_DIR"));
        Program::load(&fs::read(path).unwrap()).unwrap()
    };
    let (idler, harvester) = (load("idler.pbc"), load("harvester.pbc"));
    let demo = Setup::demo();
    let report = play(&demo, [&idler, &harvester]).unwrap();
    assert_eq!(play(&demo, [&idler, &harvester]).unwrap(), report);
    assert_eq!(report.last_turn, 40);
    assert_eq!(report.winner, Some(1));
    assert_eq!(
        report.world.agents(),
        &[
            Agent {
                x: 0,
                y: 0,
                energy: 0,
                carried: 0,
                alive: false
            },
            Agent {
                x: 2,
                y: 3,
                energy: 9,
                carried: 14,
                alive: true
            }
        ]
    );
    assert!(report.turns.iter().all(|turn| turn.result.fault.is_none()));
    // the four eaten resources and the fourteen carried ones were all on the map
    for x in 0..7 {
        for y in 0..5 {
            assert_eq!(report.world.resource_at(x, y), 0);
        }
    }
    assert_eq!(
        World::new(&demo).unwrap().to_string(),
        "A . . . . . .\n. . . # . 4 .\n. 3 . # . . .\n. . . # . 6 .\n. 5 . . . . B\n"
    );
}

#[test]
fn a_second_act_undoes_the_first_action_in_the_world_but_not_in_the_report() {
    // TAKE then DROP 1: the interop case second-action-charged expects AlreadyActed after 27 gas,
    // with the TAKE as the attempted action; here the world also gets its five resources back
    let report = play(
        &setup([(1, 1), (0, 2)], 20, 1),
        [&interop("second-action-charged"), &program(IDLE)],
    )
    .unwrap();
    let turn = &report.turns[0];
    assert_eq!(turn.result.fault, Some(Fault::AlreadyActed));
    assert_eq!(turn.result.gas_used, 27);
    assert_eq!(
        turn.result.act,
        Some(ActionRecord {
            kind: ActionKind::Take,
            arg: 0,
            ok: true
        })
    );
    assert_eq!(
        turn.after,
        Agent {
            x: 1,
            y: 1,
            energy: 19,
            carried: 0,
            alive: true
        }
    );
    assert_eq!(report.world.resource_at(1, 1), 7);
}

#[test]
fn the_shared_callback_program_reads_the_world_and_drops_nothing_with_success() {
    // SENSE 7, RAND and DROP 3, each traced, as in the interop case ordered-callbacks; there the
    // scripted client answers DROP with false, the world answers true: only arg < 0 fails (E.4)
    let report = play(
        &setup([(1, 1), (0, 2)], 20, 1),
        [&interop("ordered-callbacks"), &program(IDLE)],
    )
    .unwrap();
    let turn = &report.turns[0];
    assert_eq!(turn.result.fault, None);
    assert_eq!(turn.result.gas_used, 29);
    assert_eq!(turn.result.trace, [2, 6364136223846793006, 1]);
    assert_eq!(
        turn.result.act,
        Some(ActionRecord {
            kind: ActionKind::Drop,
            arg: 3,
            ok: true
        })
    );
    // nothing carried, nothing dropped: only the turn energy is gone
    assert_eq!((turn.after.carried, turn.after.energy), (0, 19));
    assert_eq!(report.world.resource_at(1, 1), 7);
}
