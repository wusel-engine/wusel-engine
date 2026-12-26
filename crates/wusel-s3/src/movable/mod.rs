// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Everything that moves: settlers, animals, ships.
//!
//! There is one [`Movable`] for all of them. What is special about a
//! profession is in its [`Job`] and in its behaviour tree, which is chosen by
//! [`tree_of`]:
//!
//! * [`tree`]: how trees work
//! * [`common`]: walking, carrying, idling; the pieces all trees are made of
//! * [`bearer`], [`digger`], [`bricklayer`]: the people of the partition
//! * [`worker`]: what all workers of buildings have in common, [`trades`]: the
//!   work itself, [`crafts`]: smiths, miners, bakers and breeders, [`healer`],
//!   [`dockworker`]: who builds the ships, [`machine_builder`]
//! * [`units`]: soldiers and specialists; [`soldier`], [`mage`],
//!   [`specialists`]: what geologists, pioneers and thieves do; [`machine`]:
//!   machines of war; [`route`]: how all of them find long ways
//! * [`transport`]: donkeys and ships; [`cargo`]: those with goods, [`ferry`]:
//!   those with people

pub mod bearer;
pub mod bricklayer;
pub mod cargo;
pub mod common;
pub mod crafts;
pub mod digger;
pub mod dockworker;
pub mod ferry;
pub mod healer;
pub mod machine;
pub mod machine_builder;
pub mod mage;
pub mod route;
pub mod soldier;
pub mod specialists;
pub mod trades;
pub mod transport;
pub mod tree;
pub mod units;
pub mod worker;

use crate::arena::MovableId;
use crate::geo::{Dir, Pos, rings};
use crate::ground::Standing;
use crate::kinds::{Action, Good, MovableKind};
use crate::magic::Influences;
use crate::notify::Notice;
use crate::objects::Effect;
use crate::path::{Path, Walker};
use crate::read::Reader;
use crate::state::{State, World};
use crate::timer::Task;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use tree::{Memory, Node, Status};

/// Shortest time between two turns of a movable.
const PERIOD: u32 = 58;
/// How often a tree may be run in one turn.
const ROUNDS: u32 = 3;
/// How long a ghost is seen.
const GHOST_TIME: u32 = 1000;

/// What only one kind of profession has to remember.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job {
    Bearer(bearer::Bearer),
    Digger(digger::Digger),
    Bricklayer(bricklayer::Bricklayer),
    /// Everyone who works in a building.
    Worker(worker::Worker),
    /// Soldiers and specialists: whoever the player can send around.
    Unit(units::Unit),
    Transport(transport::Transport),
}

impl Job {
    fn new(kind: MovableKind) -> Self {
        match kind {
            MovableKind::Bearer => Job::Bearer(Default::default()),
            MovableKind::Digger => Job::Digger(Default::default()),
            MovableKind::Bricklayer => Job::Bricklayer(Default::default()),
            MovableKind::Donkey | MovableKind::WhiteflaggedDonkey | MovableKind::Ferry | MovableKind::CargoShip => {
                Job::Transport(Default::default())
            }
            _ if kind.is_controllable() => Job::Unit(Default::default()),
            _ => Job::Worker(Default::default()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Movable {
    pub id: MovableId,
    pub kind: MovableKind,
    pub player: u8,
    /// Where it stands, or, while it walks, the place it walks to.
    pub pos: Pos,
    pub dir: Dir,
    /// In [`crate::kinds::HEALTH_UNIT`]s.
    pub health: i32,
    /// False inside of a building. Then nobody stands at `pos`.
    pub visible: bool,
    pub carries: Option<Good>,
    pub action: Action,
    /// When the action began and how long it takes, in milliseconds.
    pub action_since: u32,
    pub action_time: u32,
    /// Changes with every step.
    pub right_step: bool,
    pub job: Job,
    /// Changes when the movable changes its profession.
    pub(crate) serial: u32,
    /// Changes when the next turn is planned anew.
    turn: u32,
    pub(crate) memory: Memory,
    pub(crate) path: Option<Path>,
    /// Somebody wants to pass; set only while they push.
    pushed_from: Option<Pos>,
    steps_aside: bool,
    /// Somebody needs the place.
    must_leave: bool,
    /// Idle settlers look around after this time.
    idle_time: u32,
    drifts_to: Dir,
    /// The place where it will work, marked for others.
    pub(crate) marked: Option<Pos>,
    flight: common::Flight,
    /// The spells it is under.
    pub influences: Influences,
    /// The ferry it is on. Then it is in no place and has no turns.
    pub aboard: Option<MovableId>,
    /// Its tree runs right now.
    #[serde(skip)]
    runs: bool,
}

impl Movable {
    /// How far the current action is, in thousandths.
    pub fn progress(&self, now: u32) -> u32 {
        if self.action_time == 0 {
            return 1000;
        }
        (now.saturating_sub(self.action_since) as u64 * 1000 / self.action_time as u64).min(1000) as u32
    }

    /// The place it is coming from while it walks.
    pub fn comes_from(&self) -> Pos {
        if self.action == Action::Walking { self.pos.step(self.dir.opposite()) } else { self.pos }
    }

    /// Where it is going.
    pub fn target(&self) -> Option<Pos> {
        self.path.as_ref()?.target()
    }

    /// Where the player has sent it, one place after the other.
    pub fn way(&self) -> Option<units::Way> {
        units::way(self)
    }

    /// Stands around and neither goes anywhere nor works.
    fn is_idle(&self) -> bool {
        use Action::*;
        self.path.is_none() && !matches!(self.action, Walking | Action1 | Action2 | Action3 | BendDown | RaiseUp)
    }

    pub fn is_wounded(&self, state: &State) -> bool {
        self.health < state.full_health(self.player, self.kind)
    }

    /// The building somebody works in.
    pub fn workplace(&self) -> Option<crate::arena::BuildingId> {
        match &self.job {
            Job::Worker(w) => w.building,
            _ => None,
        }
    }

    /// Whether the job belongs to the kind, as it does unless a saved game was
    /// tampered with.
    pub(crate) fn is_sound(&self) -> bool {
        std::mem::discriminant(&self.job) == std::mem::discriminant(&Job::new(self.kind))
    }

    pub(crate) fn walker(&self) -> Walker {
        Walker {
            pos: self.pos,
            player: self.player,
            own_ground: self.kind.needs_own_ground(),
            ship: self.kind.is_ship(),
            large: self.kind.is_machine(),
        }
    }
}

fn make_tree(kind: MovableKind) -> Node {
    use MovableKind as K;
    match kind {
        K::Bearer => bearer::tree(),
        K::Digger => digger::tree(),
        K::Bricklayer => bricklayer::tree(),
        K::Donkey | K::WhiteflaggedDonkey | K::Ferry | K::CargoShip => transport::tree(kind),
        _ if kind.is_controllable() => units::tree(kind),
        _ => trades::tree(kind),
    }
}

/// The behaviour of a kind of movable.
pub fn tree_of(kind: MovableKind) -> &'static Node {
    static TREES: [OnceLock<Node>; MovableKind::COUNT] = [const { OnceLock::new() }; MovableKind::COUNT];
    TREES[kind.index()].get_or_init(|| make_tree(kind).root())
}

/// Changes when the trees of this version are not those of the version that
/// saved a game.
pub fn tree_shapes() -> Vec<u64> {
    MovableKind::ALL.iter().map(|&k| tree_of(k).shape()).collect()
}

impl<'a> Reader<'a> {
    pub fn movable_at(self, p: Pos) -> Option<&'a Movable> {
        match self.g.standing(p) {
            Standing::Own(id) => self.s.movables.get(id),
            _ => None,
        }
    }
}

impl World<'_> {
    /// A new movable enters the game.
    pub(crate) fn add_movable(&mut self, kind: MovableKind, player: u8, pos: Pos) -> MovableId {
        let id = MovableId(self.s.movables.next());
        let dir = Dir::ALL[self.s.rng.below(6) as usize];
        let mut m = Movable {
            id,
            kind,
            player,
            pos,
            dir,
            health: self.s.full_health(player, kind),
            visible: true,
            carries: None,
            action: Action::None,
            action_since: 0,
            action_time: 0,
            right_step: false,
            job: Job::new(kind),
            serial: 0,
            turn: 0,
            memory: Memory::default(),
            path: None,
            pushed_from: None,
            steps_aside: false,
            must_leave: false,
            idle_time: 700,
            drifts_to: dir,
            marked: None,
            flight: Default::default(),
            influences: Default::default(),
            aboard: None,
            runs: false,
        };
        if let Job::Bearer(b) = &mut m.job {
            // whoever comes into the game as a carrier brings a bed along
            b.has_bed = true;
            self.s.players[player as usize].beds.add_with_owner();
        }
        self.s.movables.add(m);
        self.enter_map(id);
        id
    }

    fn enter_map(&mut self, id: MovableId) {
        let Some(m) = self.s.movables.get_mut(id) else { return };
        m.turn += 1;
        let turn = m.turn;
        self.appear(id);
        self.s.timer.add(Task::Movable(id, turn), PERIOD);
    }

    /// The movable comes out of nowhere or out of a house. If somebody else
    /// stands there, it stands next to them.
    fn appear(&mut self, id: MovableId) {
        const FARTHEST: i32 = 100;
        let Some(m) = self.s.movables.get(id) else { return };
        let (pos, who) = (m.pos, m.walker());
        let is_taken = |p: Pos| !matches!(self.g.standing(p), Standing::Nobody) && self.g.standing(p) != Standing::Own(id);
        let mut place = pos;
        if is_taken(pos) {
            let is_free = |p: &Pos| self.g.inside(*p) && !is_taken(*p) && !who.is_blocked(&*self.g, *p);
            let near = rings(pos, 1, FARTHEST).find(|p| is_free(p) && self.g.connected(pos, *p, who.ship));
            // the house stands on the old land of somebody who has lost it
            place = near.or_else(|| rings(pos, 1, FARTHEST).find(is_free)).unwrap_or(pos);
        }
        if let Some(m) = self.s.movables.get_mut(id).filter(|_| place != pos) {
            (m.pos, m.path) = (place, None);
        }
        self.stand(id, place, true);
    }

    /// The movable takes up another profession. It keeps its number.
    pub(crate) fn change_kind(&mut self, id: MovableId, kind: MovableKind) {
        self.leave_map(id);
        let Some(m) = self.s.movables.get(id) else { return };
        let (old, new) = (self.s.full_health(m.player, m.kind) as i64, self.s.full_health(m.player, kind) as i64);
        let Some(m) = self.s.movables.get_mut(id) else { return };
        // the health stays the same in proportion; nobody dies of it
        m.health = (m.health as i64 * new / old).max(1) as i32;
        if m.kind != kind {
            m.carries = None;
        }
        m.kind = kind;
        m.serial += 1;
        m.visible = true;
        m.action = Action::None;
        m.job = Job::new(kind);
        m.memory = Memory::default();
        m.path = None;
        m.steps_aside = false;
        m.must_leave = false;
        m.idle_time = 700;
        m.flight = Default::default();
        self.enter_map(id);
    }

    /// By magic a unit changes sides or is somewhere else at once. It forgets
    /// what it was doing. Nobody may stand at `to`.
    pub(crate) fn displace(&mut self, id: MovableId, player: u8, to: Pos) {
        self.leave_map(id);
        let Some(m) = self.s.movables.get_mut(id) else { return };
        (m.player, m.pos) = (player, to);
        let kind = m.kind;
        // the old side has been told already
        m.job = Job::new(kind);
        self.change_kind(id, kind);
    }

    /// The movable gives up its place and everything others expect of it.
    fn leave_map(&mut self, id: MovableId) {
        ferry::forget_passenger(self, id);
        let Some(m) = self.s.movables.get_mut(id) else { return };
        let (pos, marked, job) = (m.pos, m.marked.take(), m.job.clone());
        self.unstand(id, pos);
        if let Some(p) = marked {
            self.g.set_marked(p, false);
        }
        match job {
            Job::Bearer(_) => bearer::leave(self, id),
            Job::Digger(_) => digger::leave(self, id),
            Job::Bricklayer(_) => bricklayer::leave(self, id),
            Job::Worker(_) => worker::leave(self, id),
            Job::Unit(_) => units::leave(self, id),
            Job::Transport(_) => transport::leave(self, id),
        }
    }

    pub(crate) fn kill(&mut self, id: MovableId) {
        self.kill_by(id, None);
    }

    /// The same; `by` is the player who did it, if somebody did.
    pub(crate) fn kill_by(&mut self, id: MovableId, by: Option<u8>) {
        let Some(m) = self.s.movables.get(id) else { return };
        let (pos, player, kind) = (m.pos, m.player, m.kind);
        self.leave_map(id);
        self.put_effect(pos, Effect::Ghost, player, GHOST_TIME);
        self.notify(Notice::MovableDied { player, movable: id, kind, at: pos, by });
        self.s.movables.remove(id);
    }

    /// Gone without a trace: the other game of the match shows what has happened.
    pub(crate) fn vanish(&mut self, id: MovableId) {
        if self.s.movables.get(id).is_some() {
            self.leave_map(id);
            self.s.movables.remove(id);
        }
    }

    /// Somebody of the other game stands there now; how he got there is seen in that game.
    pub(crate) fn put_at(&mut self, id: MovableId, p: Pos) {
        let Some(m) = self.s.movables.get_mut(id) else { return };
        let from = std::mem::replace(&mut m.pos, p);
        self.unstand(id, from);
        self.stand(id, p, true);
    }

    /// The movable stands at `p` from now on. `appears`: it was not next to it
    /// before, so everyone around should have a look.
    fn stand(&mut self, id: MovableId, p: Pos, appears: bool) {
        self.count_out(p);
        self.g.set_standing(p, Standing::Own(id));
        let Some(m) = self.s.movables.get(id) else { return };
        self.s.crowd.enter(p, m.player);
        let is_attackable = m.is_attackable();
        if m.kind == MovableKind::Bearer {
            self.g.tread(p);
        }
        if is_attackable {
            units::seen(self, id, appears);
        }
    }

    fn unstand(&mut self, id: MovableId, p: Pos) {
        if self.g.standing(p) == Standing::Own(id) {
            self.count_out(p);
            self.g.set_standing(p, Standing::Nobody);
        }
    }

    /// Whoever stands at `p` will do so no more.
    fn count_out(&mut self, p: Pos) {
        if let Some(player) = self.movable_at(p).map(|m| m.player) {
            self.s.crowd.leave(p, player);
        }
    }

    pub(crate) fn set_visible(&mut self, id: MovableId, visible: bool) {
        let Some(m) = self.s.movables.get_mut(id) else { return };
        if m.visible == visible {
            return;
        }
        m.visible = visible;
        let pos = m.pos;
        if visible { self.appear(id) } else { self.unstand(id, pos) }
    }

    // --- turns ---

    pub(crate) fn movable_turn(&mut self, id: MovableId, turn: u32) {
        if self.s.movables.get(id).is_none_or(|m| m.turn != turn) {
            return;
        }
        if self.is_passive(id) {
            self.s.timer.add(Task::Movable(id, turn), crate::guests::REST);
            return;
        }
        let mut delay = 0;
        for _ in 0..ROUNDS {
            let (status, wish) = self.run_tree(id);
            delay = wish;
            if status == Status::Gone {
                return; // the new profession has its own turns
            }
            if status != Status::Done {
                break;
            }
        }
        if let Some(m) = self.s.movables.get_mut(id) {
            m.must_leave = false;
            self.s.timer.add(Task::Movable(id, turn), delay.max(PERIOD));
        }
    }

    /// Runs the tree once and returns the time it wants to sleep.
    fn run_tree(&mut self, id: MovableId) -> (Status, u32) {
        let Some(m) = self.s.movables.get_mut(id) else { return (Status::Gone, 0) };
        let mut memory = std::mem::take(&mut m.memory);
        memory.delay = 0;
        m.runs = true;
        let status = tree::run(tree_of(m.kind), self, id, &mut memory);
        let delay = memory.delay;
        if let Some(m) = self.s.movables.get_mut(id) {
            m.runs = false;
            if status != Status::Gone {
                m.memory = memory;
            }
        }
        (status, delay)
    }

    /// Somebody at `from` wants to go where this movable stands. Of two who
    /// both go somewhere the younger one gives way. Whoever is idle always
    /// does; in JSettlers an old idler in a narrow place stops everyone.
    fn push(&mut self, id: MovableId, by: MovableId, from: Pos) {
        if self.is_passive(id) {
            return;
        }
        let now = self.s.now;
        let Some(m) = self.s.movables.get_mut(id) else { return };
        // (in the middle of a step nobody can do anything about it, and an order that waits for the
        // end of the step must not cut it short)
        let steps = m.action == Action::Walking && m.progress(now) < 1000;
        if m.runs || steps || (id <= by && !m.is_idle()) {
            return;
        }
        m.pushed_from = Some(from);
        let before = m.pos;
        let (status, delay) = self.run_tree(id);
        let Some(m) = self.s.movables.get_mut(id) else { return };
        m.pushed_from = None;
        if status != Status::Gone && m.pos != before {
            // it walks now, so its next turn is when the step is done
            m.turn += 1;
            let turn = m.turn;
            self.s.timer.add(Task::Movable(id, turn), delay.max(PERIOD));
        }
    }

    /// Asks whoever stands here to go somewhere else, if there is nothing
    /// more important to do.
    pub(crate) fn ask_to_leave(&mut self, id: MovableId) {
        let Some(m) = self.s.movables.get_mut(id) else { return };
        let busy = match &m.job {
            Job::Worker(w) => !w.waits,
            _ => false,
        };
        m.must_leave |= !busy;
    }

    /// After loading a game of a version with other trees: everybody begins
    /// anew with what they are doing.
    pub(crate) fn restart_trees(&mut self, saved: &[u64]) {
        let now = tree_shapes();
        for id in self.s.movables.ids::<MovableId>() {
            let Some(m) = self.s.movables.get_mut(id) else { continue };
            if saved.get(m.kind.index()) == now.get(m.kind.index()) || m.aboard.is_some() {
                continue;
            }
            m.memory = Memory::default();
            m.path = None;
            m.action = Action::None;
            m.turn += 1;
            let (turn, marked) = (m.turn, m.marked.take());
            let hidden = units::is_inside(m);
            if let Some(p) = marked {
                self.g.set_marked(p, false);
            }
            if !hidden {
                self.set_visible(id, true);
            }
            self.s.timer.add(Task::Movable(id, turn), PERIOD);
        }
    }
}

/// Used by the pieces of the trees: the movable that runs the tree is there.
fn me<'a>(w: &'a World<'_>, id: MovableId) -> &'a Movable {
    w.s.movables.get(id).expect("trees are run for movables that are there")
}

fn me_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Movable {
    w.s.movables.get_mut(id).expect("trees are run for movables that are there")
}
