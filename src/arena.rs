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
        let world = &mut *self.world;
        let Agent { x, y, .. } = world.agents[self.agent];
        let cell = world.cell(x, y);
        let ok = match kind {
            ActionKind::Move => {
                let target = usize::try_from(arg)
                    .ok()
                    .and_then(|direction| STEPS.get(direction))
                    .map(|(dx, dy)| (x + dx, y + dy));
                match target {
                    Some((to_x, to_y)) if world.open(to_x, to_y) && !world.occupied(to_x, to_y) => {
                        let agent = &mut world.agents[self.agent];
                        agent.x = to_x;
                        agent.y = to_y;
                        // a successful move costs one more energy than the turn itself
                        agent.energy = agent.energy.saturating_sub(1);
                        true
                    }
                    _ => false,
                }
            }
            ActionKind::Take => {
                if let Some(cell) = cell {
                    let taken = world.resources[cell].min(TAKE_MAX);
                    world.resources[cell] -= taken;
                    let agent = &mut world.agents[self.agent];
                    agent.carried = agent.carried.saturating_add(taken);
                }
                true
            }
            ActionKind::Drop if arg >= 0 => {
                let agent = &mut world.agents[self.agent];
                let dropped = arg.min(agent.carried);
                agent.carried -= dropped;
                if let Some(cell) = cell {
                    world.resources[cell] = world.resources[cell].saturating_add(dropped);
                }
                true
            }
            ActionKind::Eat if arg >= 0 => {
                let agent = &mut world.agents[self.agent];
                let eaten = arg.min(agent.carried);
                agent.carried -= eaten;
                agent.energy = agent
                    .energy
                    .saturating_add(self.setup.eat_rate.saturating_mul(eaten));
                true
            }
            ActionKind::Drop | ActionKind::Eat => false,
        };
        Ok(ok)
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

/// plays turns 1, 2, ... until turns_max or until at most one agent is alive (E.2, E.5)
pub fn play(setup: &Setup, programs: [&Program; 2]) -> Result<MatchReport, MatchError> {
    let mut world = World::new(setup)?;
    let mut memories = [[0; MEMORY_SIZE]; 2];
    let mut machine = Machine::new();
    let mut random = setup.seed;
    let mut turns = Vec::new();
    let mut number = 0;
    // the end test only runs between turns, so a started turn is played by every living agent
    while number < setup.turns_max && world.living() > 1 {
        number += 1;
        for (agent, program) in programs.into_iter().enumerate() {
            if !world.agents[agent].alive {
                continue;
            }
            let snapshot = world.clone();
            let result = machine
                .run_turn(
                    program,
                    &mut memories[agent],
                    setup.gas_budget,
                    &mut Turn {
                        world: &mut world,
                        agent,
                        number,
                        setup,
                        random: &mut random,
                    },
                )
                .map_err(MatchError::Environment)?;
            // the vm restores the memory, the arena restores the world (E.2 step 4)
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
    let [first, second] = world.agents.map(|agent| (agent.carried, agent.energy));
    let winner = match first.cmp(&second) {
        Ordering::Greater => Some(0),
        Ordering::Less => Some(1),
        Ordering::Equal => None,
    };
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
}
