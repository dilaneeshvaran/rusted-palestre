use std::fs;
use std::process::Command;

use palestre::decode::{decode, Instruction};
use palestre::env::{ActionKind, Environment, EnvironmentError};
use palestre::pbc::Program;
use palestre::vm::{ActionRecord, Machine, TurnResult, DEFAULT_GAS_BUDGET, MEMORY_SIZE};

const IDLER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/agents/idler.pbc");
const HARVESTER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/agents/harvester.pbc");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Callback {
    Sense(u8),
    Act(ActionKind, i64),
}

/// sensor answers seen from the agent cell, with every callback recorded in order
#[derive(Default)]
struct Cell {
    energy: i64,
    carried: i64,
    resource: i64,
    blocked: i64,
    resources: i64,
    occupied: i64,
    callbacks: Vec<Callback>,
}

impl Environment for Cell {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        self.callbacks.push(Callback::Sense(sensor));
        Ok(match sensor {
            2 => self.energy,
            3 => self.carried,
            4 => self.resource,
            8 => self.blocked,
            9 => self.resources,
            13 => self.occupied,
            _ => panic!("unexpected sensor {sensor}"),
        })
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        self.callbacks.push(Callback::Act(kind, arg));
        Ok(match kind {
            ActionKind::Move => {
                (0..4).contains(&arg) && ((self.blocked | self.occupied) >> arg) & 1 == 0
            }
            ActionKind::Take => true,
            ActionKind::Drop | ActionKind::Eat => arg >= 0,
        })
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        panic!("demo agents never draw")
    }
}

fn cell(energy: i64, carried: i64, resource: i64) -> Cell {
    Cell {
        energy,
        carried,
        resource,
        ..Cell::default()
    }
}

fn load(path: &str) -> Program {
    Program::load(&fs::read(path).unwrap()).unwrap()
}

fn turn(program: &Program, memory: &mut [i64; MEMORY_SIZE], cell: &mut Cell) -> TurnResult {
    Machine::new()
        .run_turn(program, memory, DEFAULT_GAS_BUDGET, cell)
        .unwrap()
}

/// first direction clockwise from the heading that is free and holds a resource, else that is free
fn expected_move(cell: &Cell, heading: i64) -> Option<i64> {
    let free = !(cell.blocked | cell.occupied) & 15;
    [free & cell.resources, free].into_iter().find_map(|mask| {
        (0..4)
            .map(|turn| heading.wrapping_add(turn) & 3)
            .find(|direction| (mask >> direction) & 1 == 1)
    })
}

#[test]
fn demo_files_pass_the_loader_with_their_expected_layout() {
    assert_eq!(
        fs::read(IDLER).unwrap(),
        b"PBC1\x01\x00\x00\x00\x00\x00\x00\x01\x00"
    );
    assert_eq!(load(IDLER).code, [0x00]);
    let harvester = load(HARVESTER);
    assert_eq!(harvester.code.len(), 99);
    assert_eq!(harvester.constants.len(), 16);
    // each non-empty four-bit mask maps to its lowest set bit
    for (mask, lowest) in harvester.constants.iter().enumerate().skip(1) {
        assert_eq!(*lowest, i64::from(mask.trailing_zeros()));
    }
}

#[test]
fn harvester_jumps_hit_markers_and_every_act_ends_the_turn() {
    let code = load(HARVESTER).code;
    let mut starts = Vec::new();
    let mut targets = Vec::new();
    let mut acts = 0;
    let mut pc = 0;
    // the code holds no data, so a linear sweep meets every instruction
    while pc < code.len() {
        let (instruction, size) = decode(&code, pc).unwrap();
        starts.push(pc);
        let next = pc + size;
        match instruction {
            Instruction::Jmp(offset)
            | Instruction::Jz(offset)
            | Instruction::Jnz(offset)
            | Instruction::Call(offset) => {
                // relative to the next instruction (B.4)
                targets.push(next as i64 + i64::from(offset));
            }
            Instruction::Jmpx | Instruction::Callx => panic!("computed jump at {pc}"),
            Instruction::Act(_) => {
                acts += 1;
                // the turn stops right after the action, so a second ACT never runs
                assert_eq!(code.get(next), Some(&0x00), "ACT at {pc}");
            }
            _ => {}
        }
        pc = next;
    }
    assert_eq!(acts, 3);
    targets.sort_unstable();
    targets.dedup();
    assert_eq!(targets, [20, 32, 54, 96]);
    for target in targets {
        let target = usize::try_from(target).unwrap();
        assert!(starts.contains(&target), "target {target}");
        assert_eq!(code[target], 0x43, "target {target}");
    }
}

#[test]
fn idler_ends_every_turn_at_once_without_callbacks() {
    let idler = load(IDLER);
    for budget in [1, DEFAULT_GAS_BUDGET, u16::MAX] {
        let mut cell = cell(1, 0, 0);
        let mut memory = [7; MEMORY_SIZE];
        let result = Machine::new()
            .run_turn(&idler, &mut memory, budget, &mut cell)
            .unwrap();
        assert_eq!(result.gas_used, 0);
        assert_eq!(result.fault, None);
        assert_eq!(result.act, None);
        assert!(result.trace.is_empty());
        assert_eq!(memory, [7; MEMORY_SIZE]);
        assert!(cell.callbacks.is_empty());
    }
}

#[test]
fn harvester_branches_have_a_fixed_callback_order_and_gas() {
    use ActionKind::{Eat, Move, Take};
    use Callback::{Act, Sense};
    let harvester = load(HARVESTER);
    let look = [Sense(2), Sense(4), Sense(8), Sense(13), Sense(9)];
    for (mut cell, callbacks, gas) in [
        // weak and carrying: eat one resource
        (cell(10, 3, 5), vec![Sense(2), Sense(3), Act(Eat, 1)], 36),
        // healthy on a resource: take it
        (cell(11, 3, 5), vec![Sense(2), Sense(4), Act(Take, 0)], 37),
        // weak with nothing to eat: take the resource underneath
        (
            cell(10, 0, 5),
            vec![Sense(2), Sense(3), Sense(4), Act(Take, 0)],
            47,
        ),
        // resource to the south: step onto it
        (
            Cell {
                resources: 0b0100,
                ..cell(11, 0, 0)
            },
            [&look[..], &[Act(Move, 2)]].concat(),
            124,
        ),
        // nothing to harvest: keep the initial heading north
        (cell(11, 0, 0), [&look[..], &[Act(Move, 0)]].concat(), 164),
        // walls and an agent all around: no action
        (
            Cell {
                blocked: 0b1011,
                occupied: 0b0100,
                ..cell(11, 0, 0)
            },
            look.to_vec(),
            139,
        ),
    ] {
        let result = turn(&harvester, &mut [0; MEMORY_SIZE], &mut cell);
        assert_eq!(result.fault, None);
        assert_eq!(cell.callbacks, callbacks);
        assert_eq!(result.gas_used, gas, "{callbacks:?}");
        let act = callbacks.iter().find_map(|callback| match callback {
            Act(kind, arg) => Some((*kind, *arg)),
            Sense(_) => None,
        });
        assert_eq!(result.act.map(|act| (act.kind, act.arg)), act);
    }
}

#[test]
fn harvester_moves_like_its_reference_model_in_every_neighbourhood() {
    let harvester = load(HARVESTER);
    let mut machine = Machine::new();
    for blocked in 0..16 {
        for occupied in 0..16 {
            for resources in 0..16 {
                for heading in [0, 1, 2, 3, -1, i64::MIN, i64::MAX] {
                    let mut cell = Cell {
                        blocked,
                        occupied,
                        resources,
                        ..cell(11, 0, 0)
                    };
                    let mut memory = [0; MEMORY_SIZE];
                    memory[0] = heading;
                    let result = machine
                        .run_turn(&harvester, &mut memory, DEFAULT_GAS_BUDGET, &mut cell)
                        .unwrap();
                    let expected = expected_move(&cell, heading);
                    assert_eq!(
                        result.act,
                        expected.map(|arg| ActionRecord {
                            kind: ActionKind::Move,
                            arg,
                            ok: true
                        }),
                        "blocked {blocked:04b}, occupied {occupied:04b}, \
                         resources {resources:04b}, heading {heading}"
                    );
                    assert_eq!(result.fault, None);
                    assert!(result.gas_used <= 164);
                    // only the heading cell is written, and only when the agent moves
                    assert_eq!(memory[0], expected.unwrap_or(heading));
                    assert!(memory[1..].iter().all(|value| *value == 0));
                }
            }
        }
    }
}

#[test]
fn harvester_remembers_its_heading_between_turns() {
    let harvester = load(HARVESTER);
    let mut machine = Machine::new();
    let mut memory = [0; MEMORY_SIZE];
    // north wall, open space, east wall, then boxed in
    for (blocked, direction, heading) in [
        (0b0001, Some(1), 1),
        (0b0000, Some(1), 1),
        (0b0010, Some(2), 2),
        (0b1111, None, 2),
    ] {
        let mut cell = Cell {
            blocked,
            ..cell(50, 0, 0)
        };
        let result = machine
            .run_turn(&harvester, &mut memory, DEFAULT_GAS_BUDGET, &mut cell)
            .unwrap();
        assert_eq!(result.act.map(|act| act.arg), direction);
        assert_eq!(memory[0], heading);
    }
}

#[test]
fn harvester_never_faults_or_acts_twice_on_extreme_sensor_values() {
    let harvester = load(HARVESTER);
    let mut machine = Machine::new();
    let values = [i64::MIN, -1, 0, 1, i64::MAX];
    for energy in values {
        for carried in values {
            for resource in values {
                for blocked in values {
                    for resources in values {
                        for occupied in values {
                            let mut cell = Cell {
                                blocked,
                                resources,
                                occupied,
                                ..cell(energy, carried, resource)
                            };
                            let mut memory = [0; MEMORY_SIZE];
                            let result = machine
                                .run_turn(&harvester, &mut memory, DEFAULT_GAS_BUDGET, &mut cell)
                                .unwrap();
                            assert_eq!(result.fault, None);
                            assert!(result.gas_used <= 174);
                            let acts = cell
                                .callbacks
                                .iter()
                                .filter(|callback| matches!(callback, Callback::Act(..)))
                                .count();
                            assert!(acts <= 1);
                            if let Some(act) = result.act {
                                let range = match act.kind {
                                    ActionKind::Move => 0..4,
                                    ActionKind::Take => 0..1,
                                    ActionKind::Eat => 1..2,
                                    ActionKind::Drop => 0..0,
                                };
                                assert!(range.contains(&act.arg), "{act:?}");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn run_command_executes_both_demo_files() {
    // run answers with energy 1, nothing carried and every neighbour blocked
    for (path, gas) in [(IDLER, 0), (HARVESTER, 149)] {
        let output = Command::new(env!("CARGO_BIN_EXE_palestre"))
            .arg("run")
            .arg(path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<&str> = stdout.lines().collect();
        assert!(lines.contains(&format!("gas_used: {gas}").as_str()));
        assert!(lines.contains(&"fault: null"));
        assert!(lines.contains(&"act: null"));
        assert!(lines.contains(&"trace: []"));
    }
}
