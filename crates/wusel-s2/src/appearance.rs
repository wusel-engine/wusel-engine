// SPDX-License-Identifier: GPL-3.0-or-later

//! What a renderer has to know about people, buildings at work and ships.
//!
//! Where somebody is and how far his step has got is in his [`Walk`](crate::object::Walk);
//! this is the rest: whether he is to be seen at all, what he carries and what he is doing,
//! since when and for how long. Animations and their sounds follow from that. Everything is
//! in game frames and only reads the state.
//!
//! Two soldiers in a [fight](crate::fights) are one thing on the map, [`State::fight_look`]
//! tells what both do. The stones of catapults are in [`State::stones`].

use crate::State;
use crate::arena::ObjId;
use crate::buildings::What;
use crate::buildings::harbor::Expedition;
use crate::buildings::military::Border;
use crate::catapults::Shooting;
use crate::data::{Good, Job};
use crate::event::Timer;
use crate::fights::FightPhase;
use crate::figures::builder::BuilderState;
use crate::figures::flag_worker::FlagTask;
use crate::figures::planner::PlannerState;
use crate::figures::soldier;
use crate::figures::worker::{WorkState, Worker};
use crate::figures::{Figure, Phase, Role};
use crate::geometry::Dir;
use crate::object::Kind;
use crate::pile::PileState;
use crate::ships::ShipLook;
use crate::trade::{Part, Trader};

/// What somebody does who is not walking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Woodcutter. The tree falls in a time of its own.
    Chop,
    /// Stonemason.
    Quarry,
    /// Forester with a new tree.
    Plant,
    /// Farmer on a new field.
    Sow,
    /// Farmer with the scythe.
    Harvest,
    /// Winegrower with new vines.
    PlantVine,
    PickGrapes,
    /// Charburner: he puts wood or grain on the pile, takes off the cover, takes the coal.
    BuildPile,
    UncoverPile,
    TakeCoal,
    /// Whether something will be on the hook is certain from the start.
    Fish { caught: bool },
    /// Hunter: stands and waits until the animal stands still.
    Aim,
    Shoot,
    /// Hunter with the dead animal.
    Gut,
    /// Skinner with what is left of it.
    Skin,
    /// Geologist: with the hammer on the stones.
    Dig,
    /// Geologist: has found something.
    Cheer,
    /// Planner with the shovel.
    Level,
    /// Builder; where he stands is in his role (`offset`).
    Hammer,
    /// Shipwright at a hull on the shore.
    BuildShip,
    /// Any craftsman in his house: not to be seen, but to be heard.
    Craft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Doing {
    pub act: Act,
    /// The game frame in which he began.
    pub since: u32,
    pub length: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FigureLook {
    pub job: Job,
    pub player: u8,
    /// In his building, or one of two in a fight, and not to be drawn.
    pub inside: bool,
    /// He is making a step, or was stopped in the middle of one.
    pub walking: bool,
    pub dir: Dir,
    pub carries: Option<Good>,
    /// Soldiers only.
    pub armored: bool,
    /// Nothing: he walks, stands or waits.
    pub doing: Option<Doing>,
    /// He walks in front of a caravan. His job is helper, but he looks like a scout.
    pub leads: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingLook {
    pub door_open: bool,
    /// The worker has arrived.
    pub staffed: bool,
    /// Production is switched off, or a military building does not take coins.
    pub stopped: bool,
    /// A military building does not take armour (option `leather`).
    pub no_armor: bool,
    /// Smoke, fire in a mine, turning sails. Also while somebody works outside.
    pub working: bool,
    /// The craftsman's work inside.
    pub work: Option<Doing>,
    /// Percent; only buildings with a worker have one.
    pub productivity: Option<u16>,
    /// For the flags on the roof, at most [`ROOF_FLAGS`]. Also those about to leave.
    pub soldiers: u32,
    /// Military buildings that are occupied: how near the enemy is.
    pub border: Option<Border>,
    /// What a catapult aims at and how it turns; `work` has the time for it. Without it the
    /// catapult rests.
    pub shooting: Option<Shooting>,
    /// Harbours: what is ready for an expedition and waits on the quay.
    pub expedition: Option<Expedition>,
}

/// More flags than this are not shown.
pub const ROOF_FLAGS: u32 = 4;

/// What one of two in a fight does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightAct {
    /// The first moment: both step apart.
    StepApart,
    Attack,
    /// One of three ways, 0 to 2.
    Parry(u8),
    /// He will be hit at the end of the blow, by a soldier of this rank.
    Hit { by: u8 },
    Die,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub job: Job,
    pub player: u8,
    pub armored: bool,
    pub act: FightAct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightLook {
    /// On the left, looking to the right, and the other way round. The winner has gone on
    /// while the other one dies.
    pub fighters: [Option<Fighter>; 2],
    /// The blow, or whatever it is, by game frames.
    pub since: u32,
    pub length: u32,
}

fn doing(act: Act, timer: Timer) -> Doing {
    Doing { act, since: timer.start, length: timer.length }
}

impl State {
    /// `None`: this is nobody, or gone.
    pub fn figure_look(&self, id: ObjId) -> Option<FigureLook> {
        let Kind::Figure(figure) = &self.obj(id)?.kind else { return None };
        let walk = &figure.walk;
        let walking = walk.moving || figure.waiting;
        let mut look = FigureLook {
            job: figure.job,
            player: figure.player,
            inside: false,
            walking,
            dir: walk.dir,
            carries: self.carried_good(figure),
            armored: figure.armored,
            doing: None,
            leads: matches!(&figure.role, Role::Trader(t) if matches!(t.part, Part::Leader(_))),
        };
        if matches!(self.mission(id).map(|m| m.act), Some(soldier::Act::Fighting | soldier::Act::FightingDefender)) {
            look.inside = true;
            return Some(look);
        }
        if walking {
            return Some(look);
        }
        look.inside = self.building_at(self.pos(id)).is_some();
        if figure.phase == Phase::Job
            && let Some(act) = self.act_of(figure)
            && let Some(timer) = walk.timer
        {
            look.doing = Some(doing(act, timer));
            if let Role::Worker(Worker { task, .. }) = &figure.role
                && matches!(act, Act::Fish { .. } | Act::Aim | Act::Shoot)
            {
                look.dir = task.look.unwrap_or(look.dir);
            }
        }
        Some(look)
    }

    fn carried_good(&self, figure: &Figure) -> Option<Good> {
        let ware = |id: Option<ObjId>| id.map(|id| self.ware(id).good);
        match &figure.role {
            Role::Carrier(carrier) => ware(carrier.ware),
            Role::WarehouseWorker(worker) => ware(worker.ware),
            Role::Worker(worker) => worker.ware.or(worker.task.load),
            Role::Trader(trader) => match &**trader {
                Trader { part: Part::Follower { good, .. }, .. } => *good,
                _ => None,
            },
            _ => None,
        }
    }

    fn act_of(&self, figure: &Figure) -> Option<Act> {
        match &figure.role {
            Role::Worker(worker) => self.act_of_worker(figure.job, worker),
            Role::FlagWorker(worker) => match worker.task {
                FlagTask::Dig => Some(Act::Dig),
                FlagTask::Cheer => Some(Act::Cheer),
                _ => None,
            },
            Role::Planner(planner) => (planner.state == PlannerState::Digging).then_some(Act::Level),
            Role::Builder(builder) => (builder.state == BuilderState::Hammering).then_some(Act::Hammer),
            Role::Passive
            | Role::Carrier(_)
            | Role::WarehouseWorker(_)
            | Role::Soldier(_)
            | Role::Trader(_) => None,
        }
    }

    fn act_of_worker(&self, job: Job, worker: &Worker) -> Option<Act> {
        match worker.state {
            WorkState::WaitingForAnimal => return Some(Act::Aim),
            WorkState::Shooting => return Some(Act::Shoot),
            WorkState::Eviscerating => return Some(Act::Gut),
            WorkState::Skinning => return Some(Act::Skin),
            WorkState::Working => {}
            _ => return None,
        }
        let Some(place) = worker.task.place else { return Some(Act::Craft) };
        Some(match (job, worker.task.harvest) {
            (Job::Woodcutter, _) => Act::Chop,
            (Job::Stonemason, _) => Act::Quarry,
            (Job::Forester, _) => Act::Plant,
            (Job::Fisher, _) => Act::Fish { caught: worker.task.caught },
            (Job::Farmer, false) => Act::Sow,
            (Job::Farmer, true) => Act::Harvest,
            (Job::Winegrower, false) => Act::PlantVine,
            (Job::Winegrower, true) => Act::PickGrapes,
            (Job::CharBurner, _) => match self.object_at(place).map(|id| &self.get(id).kind) {
                Some(Kind::Pile(pile)) if pile.state == PileState::RemoveCover => Act::UncoverPile,
                Some(Kind::Pile(pile)) if pile.state == PileState::Harvest => Act::TakeCoal,
                _ => Act::BuildPile,
            },
            // The shipwright.
            _ => Act::BuildShip,
        })
    }

    /// `None`: not a finished building.
    pub fn building_look(&self, id: ObjId) -> Option<BuildingLook> {
        let Kind::Building(building) = &self.obj(id)?.kind else { return None };
        let mut look = BuildingLook {
            door_open: building.door_is_open(),
            staffed: building.has_worker(),
            stopped: false,
            working: false,
            work: None,
            productivity: None,
            no_armor: false,
            soldiers: self.soldiers_inside(id).min(ROOF_FLAGS),
            border: None,
            shooting: None,
            expedition: self.is_harbor(id).then(|| self.harbor(id).expedition).flatten(),
        };
        match &building.what {
            What::Usual(usual) => {
                look.stopped = usual.stopped;
                look.working = usual.working;
                look.productivity = Some(self.productivity(id));
                let at_work = usual.worker.and_then(|worker| self.figure_look(worker));
                look.work = at_work.and_then(|worker| worker.doing).filter(|doing| doing.act == Act::Craft);
                look.shooting = usual.shooting;
            }
            What::Military(military) => {
                look.stopped = !military.coins_allowed;
                look.no_armor = self.settings.options.leather && !military.armor_allowed;
                look.border = (!military.never_occupied).then_some(military.border);
            }
            What::Warehouse(_) => {}
        }
        Some(look)
    }

    /// `None`: not a fight.
    pub fn fight_look(&self, id: ObjId) -> Option<FightLook> {
        let Kind::Fight(fight) = &self.obj(id)?.kind else { return None };
        let timer = fight.timer?;
        let look = |i: usize| {
            let fighter = fight.fighters[i]?;
            let act = match fight.phase {
                FightPhase::StepApart => FightAct::StepApart,
                FightPhase::Dying { .. } => FightAct::Die,
                FightPhase::Blow { by, .. } if usize::from(by) == i => FightAct::Attack,
                FightPhase::Blow { parry: Some(way), .. } => FightAct::Parry(way),
                FightPhase::Blow { .. } => {
                    FightAct::Hit { by: fight.fighters[1 - i].map_or(0, |f| self.soldier_rank(f) as u8) }
                }
            };
            let figure = self.fig(fighter);
            Some(Fighter { job: figure.job, player: figure.player, armored: figure.armored, act })
        };
        Some(FightLook { fighters: [look(0), look(1)], since: timer.start, length: timer.length })
    }

    /// `None`: not a ship. How much there is of a ship that is still being built says
    /// [`ShipSite::percent`](crate::figures::shipwright::ShipSite::percent).
    pub fn ship_look(&self, id: ObjId) -> Option<ShipLook> {
        let Kind::Ship(ship) = &self.obj(id)?.kind else { return None };
        Some(ship.look())
    }
}
