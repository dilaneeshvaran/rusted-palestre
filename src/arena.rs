//! local world and match rules (annex E)

use std::cmp::Ordering;
use std::fmt;

use crate::env::{ActionKind, Environment, EnvironmentError};
use crate::fault::Fault;
use crate::pbc::Program;
use crate::vm::{Machine, TurnResult, MEMORY_SIZE};

/// neighbours in the order of MOVE arguments and sensor masks: north, east, south, west
const STEPS: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
/// largest grid side, which bounds the world allocation
pub const SIDE_MAX: i64 = 256;
const TAKE_MAX: i64 = 5;

/// starting world and rules of a match; annex E leaves the starting world to each implementation
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    pub width: i64,
    pub height: i64,
    pub walls: Vec<(i64, i64)>,
    pub resources: Vec<((i64, i64), i64)>,
    pub starts: [(i64, i64); 2],
    pub energy: i64,
    pub turns_max: i64,
    pub gas_budget: u16,
    pub eat_rate: i64,
    pub seed: u64,
}

impl Setup {
    /// the fixed world of the demonstration match
    pub fn demo() -> Self {
        Self {
            width: 7,
            height: 5,
            walls: vec![(3, 1), (3, 2), (3, 3)],
            resources: vec![((5, 1), 4), ((1, 2), 3), ((5, 3), 6), ((1, 4), 5)],
            starts: [(0, 0), (6, 4)],
            energy: 40,
            turns_max: 500,
            gas_budget: 1000,
            eat_rate: 10,
            seed: 1,
        }
    }
}

impl fmt::Display for Setup {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            formatter,
            "setup: grid {}x{}, energy {}, turns_max {}, gas_budget {}, eat_rate {}, seed {}",
            self.width,
            self.height,
            self.energy,
            self.turns_max,
            self.gas_budget,
            self.eat_rate,
            self.seed
        )?;
        formatter.write_str("walls:")?;
        for (x, y) in &self.walls {
            write!(formatter, " ({x},{y})")?;
        }
        formatter.write_str("\nresources:")?;
        for ((x, y), quantity) in &self.resources {
            write!(formatter, " ({x},{y})={quantity}")?;
        }
        let [(x0, y0), (x1, y1)] = self.starts;
        writeln!(
            formatter,
            "\nstarts: agent 0 ({x0},{y0}), agent 1 ({x1},{y1})"
        )
    }
}

#[derive(Debug)]
pub enum MatchError {
    Setup(&'static str),
    Environment(EnvironmentError),
}

impl fmt::Display for MatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup(message) => write!(formatter, "invalid setup: {message}"),
            Self::Environment(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for MatchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agent {
    pub x: i64,
    pub y: i64,
    pub energy: i64,
    pub carried: i64,
    pub alive: bool,
}

/// grid, resources and both agents; memories stay with the match so a turn can borrow both
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    width: i64,
    height: i64,
    walls: Vec<bool>,
    resources: Vec<i64>,
    agents: [Agent; 2],
}

impl World {
    pub fn new(setup: &Setup) -> Result<Self, MatchError> {
        let invalid = |message| Err(MatchError::Setup(message));
        if !(1..=SIDE_MAX).contains(&setup.width) || !(1..=SIDE_MAX).contains(&setup.height) {
            return invalid("grid size");
        }
        if setup.energy < 1 || setup.turns_max < 1 || setup.gas_budget == 0 || setup.eat_rate < 0 {
            return invalid("energy, turns_max, gas_budget or eat_rate");
        }
        let cells = (setup.width * setup.height) as usize;
        let mut world = Self {
            width: setup.width,
            height: setup.height,
            walls: vec![false; cells],
            resources: vec![0; cells],
            agents: setup.starts.map(|(x, y)| Agent {
                x,
                y,
                energy: setup.energy,
                carried: 0,
                alive: true,
            }),
        };
        for &(x, y) in &setup.walls {
            let Some(cell) = world.cell(x, y) else {
                return invalid("wall outside the grid");
            };
            world.walls[cell] = true;
        }
        for &((x, y), quantity) in &setup.resources {
            match world.cell(x, y) {
                Some(cell) if !world.walls[cell] && quantity >= 0 => {
                    world.resources[cell] = world.resources[cell].saturating_add(quantity);
                }
                _ => return invalid("resource outside the grid, on a wall or negative"),
            }
        }
        let [first, second] = setup.starts;
        if first == second || !world.open(first.0, first.1) || !world.open(second.0, second.1) {
            return invalid("start outside the grid, on a wall or shared");
        }
        Ok(world)
    }

    pub fn agents(&self) -> &[Agent; 2] {
        &self.agents
    }

    /// quantity on a cell; outside the grid and walls hold nothing
    pub fn resource_at(&self, x: i64, y: i64) -> i64 {
        self.cell(x, y).map_or(0, |cell| self.resources[cell])
    }

    fn cell(&self, x: i64, y: i64) -> Option<usize> {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            Some((y * self.width + x) as usize)
        } else {
            None
        }
    }

    fn open(&self, x: i64, y: i64) -> bool {
        self.cell(x, y).is_some_and(|cell| !self.walls[cell])
    }

    fn occupied(&self, x: i64, y: i64) -> bool {
        self.agents
            .iter()
            .any(|agent| agent.alive && (agent.x, agent.y) == (x, y))
    }

    fn living(&self) -> usize {
        self.agents.iter().filter(|agent| agent.alive).count()
    }

    /// one bit per neighbour of the agent, in the order of STEPS
    fn mask(&self, agent: usize, test: impl Fn(i64, i64) -> bool) -> i64 {
        let Agent { x, y, .. } = self.agents[agent];
        STEPS
            .iter()
            .enumerate()
            .filter(|(_, (dx, dy))| test(x + dx, y + dy))
            .fold(0, |mask, (bit, _)| mask | 1 << bit)
    }

    /// SENSE answers for one agent (E.3), read without changing the world
    fn sense(&self, agent: usize, sensor: u8, turn: i64, turns_max: i64) -> Result<i64, Fault> {
        let me = self.agents[agent];
        let other = self.agents[1 - agent];
        Ok(match sensor {
            0 => me.x,
            1 => me.y,
            2 => me.energy,
            3 => me.carried,
            4 => self.resource_at(me.x, me.y),
            5 => turn,
            6 => agent as i64,
            7 if other.alive => (me.x - other.x).abs() + (me.y - other.y).abs(),
            7 => -1,
            8 => self.mask(agent, |x, y| !self.open(x, y)),
            9 => self.mask(agent, |x, y| self.resource_at(x, y) > 0),
            10 => self.width - 1,
            11 => self.height - 1,
            12 => turns_max,
            13 => self.mask(agent, |x, y| self.occupied(x, y)),
            _ => return Err(Fault::BadSensor),
        })
    }

    /// ACT for one agent (E.4); false is a failed action, never a fault
    fn act(&mut self, agent: usize, kind: ActionKind, arg: i64, eat_rate: i64) -> bool {
        let Agent { x, y, .. } = self.agents[agent];
        let cell = self.cell(x, y);
        match kind {
            ActionKind::Move => {
                let target = usize::try_from(arg)
                    .ok()
                    .and_then(|direction| STEPS.get(direction))
                    .map(|(dx, dy)| (x + dx, y + dy));
                match target {
                    Some((to_x, to_y)) if self.open(to_x, to_y) && !self.occupied(to_x, to_y) => {
                        let me = &mut self.agents[agent];
                        me.x = to_x;
                        me.y = to_y;
                        // a successful move costs one more energy than the turn itself
                        me.energy = me.energy.saturating_sub(1);
                        true
                    }
                    _ => false,
                }
            }
            ActionKind::Take => {
                if let Some(cell) = cell {
                    let taken = self.resources[cell].min(TAKE_MAX);
                    self.resources[cell] -= taken;
                    let me = &mut self.agents[agent];
                    me.carried = me.carried.saturating_add(taken);
                }
                true
            }
            ActionKind::Drop if arg >= 0 => {
                let me = &mut self.agents[agent];
                let dropped = arg.min(me.carried);
                me.carried -= dropped;
                if let Some(cell) = cell {
                    self.resources[cell] = self.resources[cell].saturating_add(dropped);
                }
                true
            }
            ActionKind::Eat if arg >= 0 => {
                let me = &mut self.agents[agent];
                let eaten = arg.min(me.carried);
                me.carried -= eaten;
                me.energy = me.energy.saturating_add(eat_rate.saturating_mul(eaten));
                true
            }
            ActionKind::Drop | ActionKind::Eat => false,
        }
    }

    /// energy decrement and death check, applied even after a fault (E.2 steps 5 and 6)
    fn end_turn(&mut self, agent: usize) {
        let state = &mut self.agents[agent];
        state.energy = state.energy.saturating_sub(1);
        if state.energy > 0 {
            return;
        }
        state.alive = false;
        let carried = std::mem::take(&mut state.carried);
        let (x, y) = (state.x, state.y);
        if let Some(cell) = self.cell(x, y) {
            self.resources[cell] = self.resources[cell].saturating_add(carried);
        }
    }

    /// tie-break of E.5 on (carried, energy), dead agents included; None is a draw
    fn winner(&self) -> Option<usize> {
        let [first, second] = self.agents.map(|agent| (agent.carried, agent.energy));
        match first.cmp(&second) {
            Ordering::Greater => Some(0),
            Ordering::Less => Some(1),
            Ordering::Equal => None,
        }
    }
}

/// grid with walls `#`, resources `1`-`9` (`+` above), living agents `A` and `B`, empty cells `.`
impl fmt::Display for World {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for y in 0..self.height {
            for x in 0..self.width {
                let symbol = match self
                    .agents
                    .iter()
                    .position(|agent| agent.alive && (agent.x, agent.y) == (x, y))
                {
                    Some(0) => 'A',
                    Some(_) => 'B',
                    None if !self.open(x, y) => '#',
                    None => match self.resource_at(x, y) {
                        0 => '.',
                        quantity @ 1..=9 => char::from(b'0' + quantity as u8),
                        _ => '+',
                    },
                };
                if x > 0 {
                    formatter.write_str(" ")?;
                }
                write!(formatter, "{symbol}")?;
            }
            formatter.write_str("\n")?;
        }
        Ok(())
    }
}

/// the world as seen by the agent playing the current turn
struct Turn<'a> {
    world: &'a mut World,
    agent: usize,
    number: i64,
    setup: &'a Setup,
    random: &'a mut u64,
}

impl Environment for Turn<'_> {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        self.world
            .sense(self.agent, sensor, self.number, self.setup.turns_max)
            .map_err(EnvironmentError::Fault)
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        Ok(self.world.act(self.agent, kind, arg, self.setup.eat_rate))
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        // one stream for the whole match, drawn in turn order, like LocalEnvironment
        *self.random = self
            .random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        Ok(*self.random as i64)
    }
}

/// report of one agent turn, with the agent state after the end of its turn
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentTurn {
    pub number: i64,
    pub agent: usize,
    pub result: TurnResult,
    pub after: Agent,
}

impl fmt::Display for AgentTurn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "turn {}, agent {}: gas {}, fault ",
            self.number, self.agent, self.result.gas_used
        )?;
        match self.result.fault {
            Some(fault) => write!(formatter, "{fault}")?,
            None => formatter.write_str("null")?,
        }
        match self.result.act {
            Some(act) => write!(
                formatter,
                ", act {} arg={} ok={}",
                act.kind.as_str(),
                act.arg,
                act.ok
            )?,
            None => formatter.write_str(", act null")?,
        }
        let Agent {
            x,
            y,
            energy,
            carried,
            alive,
        } = self.after;
        write!(
            formatter,
            ", trace {:?}, at ({x},{y}), energy {energy}, carried {carried}",
            self.result.trace
        )?;
        if !alive {
            formatter.write_str(", dead")?;
        }
        formatter.write_str("\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchReport {
    pub turns: Vec<AgentTurn>,
    pub last_turn: i64,
    pub world: World,
    /// most carried, then most energy; None is a draw, the identifier never decides (E.5)
    pub winner: Option<usize>,
}

impl fmt::Display for MatchReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for turn in &self.turns {
            write!(formatter, "{turn}")?;
        }
        writeln!(
            formatter,
            "end: turn {}, {} agent(s) alive",
            self.last_turn,
            self.world.living()
        )?;
        write!(formatter, "{}", self.world)?;
        for (id, agent) in self.world.agents.iter().enumerate() {
            writeln!(
                formatter,
                "agent {id}: {}, at ({},{}), energy {}, carried {}",
                if agent.alive { "alive" } else { "dead" },
                agent.x,
                agent.y,
                agent.energy,
                agent.carried
            )?;
        }
        match self.winner {
            Some(id) => writeln!(formatter, "winner: agent {id}"),
            None => writeln!(formatter, "winner: null (draw)"),
        }
    }
}

/// plays a match between two programs, each agent turn run by the local vm
pub fn play(setup: &Setup, programs: [&Program; 2]) -> Result<MatchReport, MatchError> {
    let mut memories = [[0; MEMORY_SIZE]; 2];
    let mut machine = Machine::new();
    play_with(setup, |agent, environment| {
        machine.run_turn(
            programs[agent],
            &mut memories[agent],
            setup.gas_budget,
            environment,
        )
    })
}

/// plays turns 1, 2, ... until turns_max or until at most one agent is alive (E.2, E.5)
/// run_turn plays one agent turn: the vm in play, a script in the tests
fn play_with(
    setup: &Setup,
    mut run_turn: impl FnMut(usize, &mut dyn Environment) -> Result<TurnResult, EnvironmentError>,
) -> Result<MatchReport, MatchError> {
    let mut world = World::new(setup)?;
    let mut random = setup.seed;
    let mut turns = Vec::new();
    let mut number = 0;
    // the end test only runs between turns, so a started turn is played by every living agent
    while number < setup.turns_max && world.living() > 1 {
        number += 1;
        for agent in 0..2 {
            if !world.agents[agent].alive {
                continue;
            }
            let snapshot = world.clone();
            let result = run_turn(
                agent,
                &mut Turn {
                    world: &mut world,
                    agent,
                    number,
                    setup,
                    random: &mut random,
                },
            )
            .map_err(MatchError::Environment)?;
            // the runner restores the memory, the arena restores the world (E.2 step 4)
            if result.fault.is_some() {
                world = snapshot;
            }
            world.end_turn(agent);
            turns.push(AgentTurn {
                number,
                agent,
                result,
                after: world.agents[agent],
            });
        }
    }
    let winner = world.winner();
    Ok(MatchReport {
        turns,
        last_turn: number,
        world,
        winner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::ActionRecord;

    /// a grid without walls or resources, the rest as in the demo
    fn plain(width: i64, height: i64, starts: [(i64, i64); 2]) -> Setup {
        Setup {
            width,
            height,
            walls: vec![],
            resources: vec![],
            starts,
            ..Setup::demo()
        }
    }

    /// answer on turn 1 of 500
    fn sense(world: &World, agent: usize, sensor: u8) -> Result<i64, Fault> {
        world.sense(agent, sensor, 1, 500)
    }

    /// agent expected, action sent to the world, then the fault that ends the turn
    type Scripted = (usize, Option<(ActionKind, i64)>, Option<Fault>);

    /// a match whose turns follow the script instead of the vm; each turn traces SENSE 5
    /// and SENSE 6, and the whole script has to be played
    fn scripted(setup: &Setup, script: &[Scripted]) -> MatchReport {
        let mut script = script.iter();
        let report = play_with(setup, |agent, environment| {
            let Some(&(expected, action, fault)) = script.next() else {
                panic!("unexpected turn for agent {agent}, the script is over");
            };
            assert_eq!(agent, expected);
            let trace = vec![environment.sense(5)?, environment.sense(6)?];
            let act = match action {
                Some((kind, arg)) => Some(ActionRecord {
                    kind,
                    arg,
                    ok: environment.act(kind, arg)?,
                }),
                None => None,
            };
            Ok(TurnResult {
                mem: [0; MEMORY_SIZE],
                gas_used: 0,
                fault,
                act,
                trace,
            })
        })
        .unwrap();
        assert_eq!(script.len(), 0, "scripted turns never played");
        report
    }

    #[test]
    fn position_and_grid_limits_reach_the_corners_of_the_smallest_and_largest_grids() {
        for (width, height, starts) in [
            (2, 1, [(0, 0), (1, 0)]),
            (1, 2, [(0, 1), (0, 0)]),
            (256, 256, [(0, 0), (255, 255)]),
        ] {
            let world = World::new(&plain(width, height, starts)).unwrap();
            for (agent, (x, y)) in starts.into_iter().enumerate() {
                assert_eq!(
                    [0, 1, 10, 11].map(|sensor| sense(&world, agent, sensor)),
                    [Ok(x), Ok(y), Ok(width - 1), Ok(height - 1)]
                );
            }
        }
    }

    #[test]
    fn energy_carried_cell_and_identifier_belong_to_the_acting_agent() {
        let setup = Setup {
            resources: vec![((1, 0), 1000)],
            ..plain(2, 1, [(0, 0), (1, 0)])
        };
        let mut world = World::new(&setup).unwrap();
        world.agents[0].energy = 1;
        world.agents[1].carried = 12;
        // energy, carried, resource on the cell, identifier
        assert_eq!(
            [2, 3, 4, 6].map(|sensor| sense(&world, 0, sensor)),
            [Ok(1), Ok(0), Ok(0), Ok(0)]
        );
        assert_eq!(
            [2, 3, 4, 6].map(|sensor| sense(&world, 1, sensor)),
            [Ok(40), Ok(12), Ok(1000), Ok(1)]
        );
    }

    #[test]
    fn turn_sensors_give_the_turn_being_played_and_the_last_one() {
        let world = World::new(&plain(2, 1, [(0, 0), (1, 0)])).unwrap();
        for (turn, turns_max) in [(1, 1), (1, 500), (500, 500)] {
            for agent in 0..2 {
                assert_eq!(world.sense(agent, 5, turn, turns_max), Ok(turn));
                assert_eq!(world.sense(agent, 12, turn, turns_max), Ok(turns_max));
            }
        }
    }

    #[test]
    fn distance_ignores_walls_and_is_minus_one_once_the_other_agent_is_dead() {
        // a full wall column: no path between the agents, the distance stays 2
        let setup = Setup {
            walls: vec![(1, 0), (1, 1), (1, 2)],
            ..plain(3, 3, [(0, 1), (2, 1)])
        };
        let mut world = World::new(&setup).unwrap();
        assert_eq!(sense(&world, 0, 7), Ok(2));
        assert_eq!(sense(&world, 1, 7), Ok(2));
        world.agents[1].alive = false;
        assert_eq!(sense(&world, 0, 7), Ok(-1));
        for (width, height, starts, distance) in [
            (2, 1, [(0, 0), (1, 0)], 1),
            (256, 256, [(0, 0), (255, 255)], 510),
        ] {
            let world = World::new(&plain(width, height, starts)).unwrap();
            assert_eq!(sense(&world, 0, 7), Ok(distance));
            assert_eq!(sense(&world, 1, 7), Ok(distance));
        }
    }

    #[test]
    fn blocked_mask_counts_the_border_and_walls_but_not_agents() {
        let corners = World::new(&plain(3, 3, [(0, 0), (2, 2)])).unwrap();
        assert_eq!(sense(&corners, 0, 8), Ok(0b1001));
        assert_eq!(sense(&corners, 1, 8), Ok(0b0110));
        // one column: the other agent to the south is no wall
        let column = World::new(&plain(1, 2, [(0, 0), (0, 1)])).unwrap();
        assert_eq!(sense(&column, 0, 8), Ok(0b1011));
        assert_eq!(sense(&column, 1, 8), Ok(0b1110));
        let setup = Setup {
            walls: vec![(1, 0), (2, 1), (1, 2), (0, 1)],
            ..plain(3, 3, [(1, 1), (0, 0)])
        };
        assert_eq!(sense(&World::new(&setup).unwrap(), 0, 8), Ok(0b1111));
    }

    #[test]
    fn resource_mask_shows_presence_around_the_agent_but_not_under_it() {
        // one unit to the east, a thousand to the south, four under agent 0
        let setup = Setup {
            resources: vec![((2, 0), 1), ((1, 1), 1000), ((1, 0), 4)],
            ..plain(3, 2, [(1, 0), (0, 1)])
        };
        let mut world = World::new(&setup).unwrap();
        assert_eq!(sense(&world, 0, 9), Ok(0b0110));
        assert_eq!(sense(&world, 0, 4), Ok(4));
        assert_eq!(sense(&world, 1, 9), Ok(0b0010));
        let east = world.cell(2, 0).unwrap();
        world.resources[east] = 0;
        assert_eq!(sense(&world, 0, 9), Ok(0b0100));
    }

    #[test]
    fn agent_mask_sees_only_living_neighbours() {
        let mut world = World::new(&plain(3, 3, [(1, 1), (2, 1)])).unwrap();
        assert_eq!(sense(&world, 0, 13), Ok(0b0010));
        assert_eq!(sense(&world, 1, 13), Ok(0b1000));
        world.agents[1].alive = false;
        assert_eq!(sense(&world, 0, 13), Ok(0));
        let diagonal = World::new(&plain(3, 3, [(1, 1), (2, 2)])).unwrap();
        assert_eq!(sense(&diagonal, 0, 13), Ok(0));
    }

    #[test]
    fn blocked_and_agent_masks_predict_every_move() {
        let setup = Setup {
            walls: vec![(1, 1)],
            ..plain(3, 3, [(0, 0), (2, 2)])
        };
        let start = World::new(&setup).unwrap();
        let cells: Vec<_> = (0..3)
            .flat_map(|y| (0..3).map(move |x| (x, y)))
            .filter(|&(x, y)| start.open(x, y))
            .collect();
        for &me in &cells {
            for &other in cells.iter().filter(|&&cell| cell != me) {
                for alive in [true, false] {
                    for direction in 0..4 {
                        let mut world = start.clone();
                        (world.agents[0].x, world.agents[0].y) = me;
                        (world.agents[1].x, world.agents[1].y) = other;
                        world.agents[1].alive = alive;
                        let blocked = sense(&world, 0, 8).unwrap() | sense(&world, 0, 13).unwrap();
                        let mut random = setup.seed;
                        let moved = Turn {
                            world: &mut world,
                            agent: 0,
                            number: 1,
                            setup: &setup,
                            random: &mut random,
                        }
                        .act(ActionKind::Move, direction)
                        .unwrap();
                        assert_eq!(
                            moved,
                            (blocked >> direction) & 1 == 0,
                            "{me:?} {other:?} {alive} {direction}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn answers_repeat_for_the_same_world_and_unknown_sensors_are_bad_sensor() {
        let demo = Setup::demo();
        let (first, second) = (World::new(&demo).unwrap(), World::new(&demo).unwrap());
        for agent in 0..2 {
            for sensor in 0..=u8::MAX {
                let answer = first.sense(agent, sensor, 7, 500);
                assert_eq!(first.sense(agent, sensor, 7, 500), answer);
                assert_eq!(second.sense(agent, sensor, 7, 500), answer);
                if sensor <= 13 {
                    assert!(answer.is_ok());
                } else {
                    assert_eq!(answer, Err(Fault::BadSensor));
                }
            }
        }
    }

    #[test]
    fn a_move_changes_only_the_position_and_one_energy() {
        for (direction, to) in [(0, (1, 0)), (1, (2, 1)), (2, (1, 2)), (3, (0, 1))] {
            let mut world = World::new(&plain(3, 3, [(1, 1), (2, 2)])).unwrap();
            let mut expected = world.clone();
            (expected.agents[0].x, expected.agents[0].y) = to;
            expected.agents[0].energy = 39;
            assert!(world.act(0, ActionKind::Move, direction, 10));
            assert_eq!(world, expected);
        }
        // the move itself never kills: death comes with the turn decrement
        let mut world = World::new(&plain(3, 3, [(1, 1), (2, 2)])).unwrap();
        world.agents[0].energy = 1;
        assert!(world.act(0, ActionKind::Move, 2, 10));
        assert_eq!(world.agents[0].energy, 0);
        assert!(world.agents[0].alive);
    }

    #[test]
    fn failed_moves_change_nothing_and_only_a_living_agent_blocks() {
        // agent 0 at (0,1): wall to the north, agent 1 to the east, border to the west
        let setup = Setup {
            walls: vec![(0, 0)],
            ..plain(3, 3, [(0, 1), (1, 1)])
        };
        let mut world = World::new(&setup).unwrap();
        let before = world.clone();
        for direction in [0, 1, 3, 4, -1, i64::MIN, i64::MAX] {
            assert!(
                !world.act(0, ActionKind::Move, direction, 10),
                "{direction}"
            );
            assert_eq!(world, before, "{direction}");
        }
        world.agents[1].alive = false;
        assert!(world.act(0, ActionKind::Move, 1, 10));
        assert_eq!((world.agents[0].x, world.agents[0].y), (1, 1));
    }

    #[test]
    fn take_picks_up_at_most_five_resources_whatever_its_argument() {
        for (on_cell, taken) in [(0, 0), (3, 3), (5, 5), (7, 5)] {
            for arg in [0, -1, i64::MIN, i64::MAX] {
                let setup = Setup {
                    resources: vec![((0, 0), on_cell)],
                    ..plain(2, 1, [(0, 0), (1, 0)])
                };
                let mut world = World::new(&setup).unwrap();
                world.agents[0].carried = 2;
                let mut expected = world.clone();
                expected.resources[0] = on_cell - taken;
                expected.agents[0].carried = 2 + taken;
                assert!(world.act(0, ActionKind::Take, arg, 10));
                assert_eq!(world, expected, "{on_cell} {arg}");
            }
        }
    }

    #[test]
    fn drop_and_eat_are_bounded_by_what_is_carried_and_fail_on_a_negative_quantity() {
        for kind in [ActionKind::Drop, ActionKind::Eat] {
            for (arg, ok, moved) in [
                (0, true, 0),
                (3, true, 3),
                (4, true, 4),
                (9, true, 4),
                (i64::MAX, true, 4),
                (-1, false, 0),
                (i64::MIN, false, 0),
            ] {
                // 4 carried, 2 already on the cell
                let setup = Setup {
                    resources: vec![((0, 0), 2)],
                    ..plain(2, 1, [(0, 0), (1, 0)])
                };
                let mut world = World::new(&setup).unwrap();
                world.agents[0].carried = 4;
                let mut expected = world.clone();
                expected.agents[0].carried = 4 - moved;
                if kind == ActionKind::Drop {
                    expected.resources[0] = 2 + moved;
                } else {
                    expected.agents[0].energy = 40 + 10 * moved;
                }
                assert_eq!(world.act(0, kind, arg, 10), ok, "{kind:?} {arg}");
                assert_eq!(world, expected, "{kind:?} {arg}");
            }
        }
    }

    #[test]
    fn eat_converts_with_the_given_rate_and_saturates() {
        assert_eq!(Setup::demo().eat_rate, 10);
        for (eat_rate, energy) in [(0, 40), (10, 70), (i64::MAX, i64::MAX)] {
            let mut world = World::new(&plain(2, 1, [(0, 0), (1, 0)])).unwrap();
            world.agents[0].carried = 3;
            assert!(world.act(0, ActionKind::Eat, 3, eat_rate));
            assert_eq!(
                (world.agents[0].carried, world.agents[0].energy),
                (0, energy)
            );
        }
    }

    #[test]
    fn actions_keep_resources_except_eat_and_never_touch_the_other_agent() {
        // agent 0 at (0,0) on 7 with 4 carried, 2 more on (1,0), agent 1 at (2,0)
        let setup = Setup {
            resources: vec![((0, 0), 7), ((1, 0), 2)],
            ..plain(3, 1, [(0, 0), (2, 0)])
        };
        let total = |world: &World| {
            world.resources.iter().sum::<i64>()
                + world.agents.iter().map(|agent| agent.carried).sum::<i64>()
        };
        for kind in [
            ActionKind::Move,
            ActionKind::Take,
            ActionKind::Drop,
            ActionKind::Eat,
        ] {
            for arg in [i64::MIN, -1, 0, 1, 3, 5, 9, i64::MAX] {
                let mut world = World::new(&setup).unwrap();
                world.agents[0].carried = 4;
                let before = world.clone();
                world.act(0, kind, arg, 10);
                let lost = total(&before) - total(&world);
                let gained = world.agents[0].energy - before.agents[0].energy;
                if kind == ActionKind::Eat {
                    assert_eq!(gained, 10 * lost, "{kind:?} {arg}");
                } else {
                    assert_eq!(lost, 0, "{kind:?} {arg}");
                }
                assert_eq!(world.agents[1], before.agents[1]);
                assert_eq!(world.resources[1..], before.resources[1..]);
            }
        }
    }

    #[test]
    fn the_turn_uses_the_match_eat_rate_and_answers_a_failed_action_with_false() {
        let setup = Setup {
            eat_rate: 3,
            ..plain(2, 1, [(0, 0), (1, 0)])
        };
        let mut world = World::new(&setup).unwrap();
        world.agents[0].carried = 2;
        let mut random = setup.seed;
        let mut turn = Turn {
            world: &mut world,
            agent: 0,
            number: 1,
            setup: &setup,
            random: &mut random,
        };
        assert!(matches!(turn.act(ActionKind::Eat, -1), Ok(false)));
        assert!(matches!(turn.act(ActionKind::Move, 4), Ok(false)));
        assert!(matches!(turn.act(ActionKind::Eat, 2), Ok(true)));
        assert_eq!((world.agents[0].carried, world.agents[0].energy), (0, 46));
    }

    #[test]
    fn turns_start_at_one_and_follow_identifier_order_until_turns_max() {
        let setup = Setup {
            turns_max: 3,
            ..plain(2, 1, [(0, 0), (1, 0)])
        };
        let report = scripted(&setup, &[(0, None, None), (1, None, None)].repeat(3));
        assert_eq!(report.last_turn, 3);
        // turn number and identifier as the world gave them to each turn
        let seen: Vec<_> = report
            .turns
            .iter()
            .map(|turn| turn.result.trace.clone())
            .collect();
        assert_eq!(seen, [[1, 0], [1, 1], [2, 0], [2, 1], [3, 0], [3, 1]]);
        for turn in &report.turns {
            assert_eq!(turn.result.trace, [turn.number, turn.agent as i64]);
        }
    }

    #[test]
    fn the_round_of_a_death_is_played_to_the_end_and_is_the_last_one() {
        // energy 2: a move and the turn decrement kill the mover in round 1 of 500
        let setup = Setup {
            energy: 2,
            ..plain(3, 1, [(0, 0), (2, 0)])
        };
        for (script, survivor) in [
            ([(0, Some((ActionKind::Move, 1)), None), (1, None, None)], 1),
            ([(0, None, None), (1, Some((ActionKind::Move, 3)), None)], 0),
        ] {
            let report = scripted(&setup, &script);
            assert_eq!(report.last_turn, 1);
            assert!(report.world.agents[survivor].alive);
            assert!(!report.world.agents[1 - survivor].alive);
        }
    }

    #[test]
    fn a_fault_leaves_the_world_as_an_idle_turn_would_but_keeps_the_attempted_action() {
        // 7 resources under each agent and a free cell between them; both take on every turn,
        // except one agent which acts in round 2 and then faults
        let setup = Setup {
            resources: vec![((0, 0), 7), ((2, 0), 7)],
            turns_max: 2,
            ..plain(3, 1, [(0, 0), (2, 0)])
        };
        let take = Some((ActionKind::Take, 0));
        // agent 0 moves east and agent 1 moves west, onto the free cell
        for (faulty, towards_middle) in [(0, 1), (1, 3)] {
            for (kind, arg) in [
                (ActionKind::Move, towards_middle),
                (ActionKind::Take, 0),
                (ActionKind::Drop, 3),
                (ActionKind::Eat, 3),
            ] {
                let mut idle = [
                    (0, take, None),
                    (1, take, None),
                    (0, take, None),
                    (1, take, None),
                ];
                idle[2 + faulty] = (faulty, None, None);
                let mut faulting = idle;
                faulting[2 + faulty] = (faulty, Some((kind, arg)), Some(Fault::StackUnderflow));
                let report = scripted(&setup, &faulting);
                assert_eq!(
                    report.world,
                    scripted(&setup, &idle).world,
                    "{faulty} {kind:?}"
                );
                assert_eq!(
                    report.turns[2 + faulty].result.act,
                    Some(ActionRecord {
                        kind,
                        arg,
                        ok: true
                    })
                );
            }
        }
    }

    #[test]
    fn death_drops_the_load_on_the_cell_where_the_turn_ends_even_after_a_fault() {
        // agent 0 takes 5 of 7 in round 1, then moves east on its last energy in round 2
        let setup = Setup {
            energy: 2,
            resources: vec![((0, 0), 7)],
            ..plain(3, 1, [(0, 0), (2, 0)])
        };
        // the move stands and agent 0 dies on (1,0), or a fault undoes it and it dies on (0,0)
        for (fault, x, energy, resources) in [
            (None, 1, -1, [2, 5, 0]),
            (Some(Fault::StackUnderflow), 0, 0, [7, 0, 0]),
        ] {
            let report = scripted(
                &setup,
                &[
                    (0, Some((ActionKind::Take, 0)), None),
                    (1, None, None),
                    (0, Some((ActionKind::Move, 1)), fault),
                    (1, None, None),
                ],
            );
            assert_eq!(
                report.world.agents[0],
                Agent {
                    x,
                    y: 0,
                    energy,
                    carried: 0,
                    alive: false
                }
            );
            assert_eq!(report.world.resources, resources);
        }
    }

    #[test]
    fn carried_then_energy_decide_the_winner_and_swapping_the_agents_swaps_it() {
        let mut world = World::new(&plain(2, 1, [(0, 0), (1, 0)])).unwrap();
        // (carried, energy) of agents 0 and 1, then the winner
        for (first, second, winner) in [
            ((5, 1), (4, 1000), Some(0)),
            ((3, 10), (3, 11), Some(1)),
            ((3, 10), (3, 10), None),
            // energies of two dead agents, the second one died after a move
            ((0, 0), (0, -1), Some(0)),
            ((i64::MAX, i64::MIN), (i64::MAX - 1, i64::MAX), Some(0)),
            ((0, i64::MIN), (0, i64::MIN), None),
        ] {
            // the identifier never decides: swapped agents give the swapped winner
            for (pair, expected) in [
                ([first, second], winner),
                ([second, first], winner.map(|id| 1 - id)),
            ] {
                for (agent, (carried, energy)) in world.agents.iter_mut().zip(pair) {
                    (agent.carried, agent.energy) = (carried, energy);
                }
                assert_eq!(world.winner(), expected, "{pair:?}");
            }
        }
    }
}
