// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The whole match: time, things on the map, players, and the list of what
//! happens when.

use crate::save_layout;
use crate::arena::{Arena, Id};
use crate::bob::{Bob, Critter, Job, Worker};
use crate::building::{Building, Use};
use crate::economy::{Economy, Request, Transfer};
use crate::ferry::Boats;
use crate::fleet::{Dock, Fleet};
use crate::ground::{Ground, Kind, Pt, Standing};
use crate::immovable::Immovable;
use crate::player::Player;
use crate::road::{Flag, Road};
use crate::scripted::Deed;
use crate::soldier::Battle;
use crate::ware::Ware;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_formats_wl::model::{AttributeId, Data, Item, Tribe};
use wusel_s2::rng::Rng;

/// Milliseconds that one [`State::step`] takes.
pub const STEP_MS: u32 = 50;

/// Wares and workers have nets of their own: ships and ferries only join the
/// first ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Class {
    Wares,
    Workers,
}

impl Class {
    pub const BOTH: [Class; 2] = [Class::Wares, Class::Workers];
}

pub fn class(item: Item) -> Class {
    match item {
        Item::Ware(_) => Class::Wares,
        Item::Worker(_) => Class::Workers,
    }
}

pub fn number(item: Item) -> usize {
    match item {
        Item::Ware(w) => w.index(),
        Item::Worker(w) => w.index(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thing {
    /// 0: nobody's.
    pub owner: u8,
    /// A worker is on the way to it.
    pub reserved: bool,
    pub what: What,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum What {
    Immovable(Immovable),
    Flag(Flag),
    Road(Road),
    Building(Box<Building>),
    Bob(Box<Bob>),
    Ware(Ware),
    Battle(Battle),
    Dock(Dock),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Event {
    Act(Id, u32),
    Destroy(Id),
    /// The worker goes into the stock of its warehouse.
    Incorporate(Id),
    /// An economy by itself, in old saves.
    Balance(Id, u32),
    /// What a start condition does again and again: player and step.
    Refill(u8, u16),
    /// A coroutine of the script goes on.
    Script(u32),
    Fleet(Id),
    Boats(Id),
    /// The economy a flag is in then balances what is wanted and there is.
    Settle(Id, Class, u32),
    /// The end of what a script has shown.
    Unsee { player: u8, at: Pt, radius: u32 },
}

/// Something the player should see or hear. Not part of the state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Message { player: u8, message: crate::player::Message },
    /// A sound of the data at a place.
    Sound { at: Pt, sound: wusel_formats_wl::model::Sound },
    /// The land looks different here.
    Land { at: Pt, radius: u32 },
    /// For the window of whoever plays a campaign.
    Wish(crate::script::screen::Wish),
    /// For the scripts of the engine.
    Deed(crate::scripted::Deed),
}

/// What the numbers in a state stand for: the names of all things in the data, list by list.
fn names(data: &Data) -> Vec<Vec<String>> {
    macro_rules! of {
        ($list:ident) => { data.$list.iter().map(|x| x.object.name.clone()).collect() };
    }
    vec![
        of!(wares), of!(workers), of!(buildings), of!(immovables), of!(ships), of!(critters),
        data.terrains.iter().map(|t| t.name.clone()).collect(),
        data.resources.iter().map(|r| r.name.clone()).collect(),
        data.attributes.clone(),
        data.tribes.iter().map(|t| t.name.clone()).collect(),
    ]
}

#[derive(Clone, Default)]
pub(crate) struct Known {
    pub sapling: Option<AttributeId>,
    pub sign: Option<AttributeId>,
    pub tree: Option<AttributeId>,
    pub rocks: Option<AttributeId>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    #[serde(skip)]
    pub data: Arc<Data>,
    #[serde(skip)]
    pub(crate) known: Known,
    /// Milliseconds since the beginning.
    pub time: u32,
    pub rng: Rng,
    pub ground: Ground,
    /// In steps; less than two: there are none.
    pub longest_waterway: u32,
    /// Ships make sense: there are two ports to go to.
    pub seafaring: bool,
    /// The first one is nobody.
    pub players: Vec<Player>,
    pub(crate) things: Arena<Thing>,
    pub(crate) economies: Arena<Economy>,
    pub(crate) requests: Arena<Request>,
    pub(crate) transfers: Arena<Transfer>,
    pub(crate) fleets: Arena<Fleet>,
    pub(crate) boats: Arena<Boats>,
    pub(crate) events: BTreeMap<(u32, u32), Event>,
    pub(crate) serial: u32,
    /// Where the players of the map begin.
    pub(crate) starts: Vec<Pt>,
    /// The win condition or the map's own script.
    pub script: Option<Box<crate::script::Script>>,
    /// No war in this match.
    pub peaceful: bool,
    /// The same as long as a script of the engine wants it.
    pub(crate) truce: bool,
    /// Such a script says who wins and loses, not the win condition.
    pub(crate) script_decides: bool,
    /// Houses that are another thing than they were at first, by what they were then: finished,
    /// made larger, or with a new owner.
    pub(crate) now: BTreeMap<Id, Id>,
    pub(crate) trades: Vec<crate::market::Trade>,
    pub(crate) last_trade: u32,
    pub(crate) extensions: Vec<crate::market::Extension>,
    #[serde(skip)]
    pub(crate) notes: Vec<Note>,
    #[serde(skip)]
    pub(crate) parts: crate::scripted::Parts,
}

macro_rules! access {
    ($($variant:ident $type:ty: $get:ident $change:ident $may:ident;)*) => {
        impl State {$(
            pub fn $may(&self, id: Id) -> Option<&$type> {
                match &self.things.get(id)?.what {
                    What::$variant(x) => Some(x),
                    _ => None,
                }
            }

            #[track_caller]
            pub(crate) fn $get(&self, id: Id) -> &$type {
                self.$may(id).expect(stringify!($variant))
            }

            #[track_caller]
            pub(crate) fn $change(&mut self, id: Id) -> &mut $type {
                match self.things.get_mut(id).map(|t| &mut t.what) {
                    Some(What::$variant(x)) => x,
                    _ => panic!(concat!("no ", stringify!($variant))),
                }
            }
        )*}
    };
}

access! {
    Immovable Immovable: immovable immovable_mut as_immovable;
    Flag Flag: flag flag_mut as_flag;
    Road Road: road road_mut as_road;
    Building Building: building building_mut as_building;
    Bob Bob: bob bob_mut as_bob;
    Ware Ware: ware ware_mut as_ware;
    Battle Battle: battle battle_mut as_battle;
}

impl State {
    pub fn thing(&self, id: Id) -> Option<&Thing> {
        self.things.get(id)
    }

    pub fn things(&self) -> impl Iterator<Item = (Id, &Thing)> {
        self.things.iter()
    }

    pub fn owner(&self, id: Id) -> u8 {
        self.things.get(id).map_or(0, |t| t.owner)
    }

    pub fn as_worker(&self, id: Id) -> Option<&Worker> {
        match &self.as_bob(id)?.job {
            Job::Worker(w) => Some(w),
            _ => None,
        }
    }

    #[track_caller]
    pub(crate) fn worker(&self, id: Id) -> &Worker {
        self.as_worker(id).expect("worker")
    }

    #[track_caller]
    pub(crate) fn worker_mut(&mut self, id: Id) -> &mut Worker {
        match &mut self.bob_mut(id).job {
            Job::Worker(w) => w,
            _ => panic!("no worker"),
        }
    }

    pub fn as_critter(&self, id: Id) -> Option<&Critter> {
        match &self.as_bob(id)?.job {
            Job::Critter(c) => Some(c),
            _ => None,
        }
    }

    pub fn tribe(&self, player: u8) -> &Tribe {
        &self.data.tribes[usize::from(self.players[usize::from(player)].tribe)]
    }

    pub(crate) fn add(&mut self, owner: u8, what: What) -> Id {
        self.things.add(Thing { owner, reserved: false, what })
    }

    pub(crate) fn note(&mut self, note: Note) {
        // (nobody may be there to take them)
        if self.notes.len() < 10_000 {
            self.notes.push(note);
        }
    }

    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    pub(crate) fn rand(&mut self, max: u32) -> u32 {
        self.rng.rand(max)
    }

    // ------------------------------------------------------------ time

    pub(crate) fn schedule(&mut self, delay: u32, event: Event) -> u32 {
        let due = self.time.saturating_add(delay);
        self.serial = self.serial.wrapping_add(1);
        self.events.insert((due, self.serial), event);
        due
    }

    /// For things that have no counter of their own.
    pub(crate) fn act_in(&mut self, id: Id, delay: u32) -> u32 {
        self.schedule(delay, Event::Act(id, 0))
    }

    /// One twentieth of a second.
    pub fn step(&mut self) {
        let end = self.time + STEP_MS;
        while let Some(first) = self.events.first_entry() {
            if first.key().0 > end {
                break;
            }
            self.time = first.key().0;
            let event = first.remove();
            self.happen(event);
        }
        self.time = end;
        self.every_step();
    }

    fn happen(&mut self, event: Event) {
        match event {
            Event::Act(id, data) => {
                let Some(thing) = self.things.get(id) else { return };
                match &thing.what {
                    What::Immovable(_) => self.act_immovable(id),
                    What::Flag(_) => self.act_flag(id),
                    What::Road(_) => {}
                    What::Building(_) => self.act_building(id),
                    What::Bob(_) => self.act_bob(id, data),
                    What::Ware(_) => self.update_ware(id),
                    What::Battle(_) => self.act_battle(id),
                    What::Dock(_) => {}
                }
            }
            Event::Destroy(id) => self.destroy(id),
            Event::Incorporate(id) => {
                if self.as_worker(id).is_some() {
                    self.incorporate(id);
                }
            }
            Event::Balance(economy, timer) => self.balance(economy, timer),
            Event::Settle(flag, class, timer) => {
                if let Some(e) = self.as_flag(flag).and_then(|_| self.economy_of(flag, class)) {
                    self.balance(e, timer);
                }
            }
            Event::Refill(player, step) => self.refill(player, step),
            Event::Script(kept) => self.wake_script(kept),
            Event::Fleet(f) => self.act_fleet(f),
            Event::Boats(b) => self.act_boats(b),
            Event::Unsee { player, at, radius } => self.no_longer_shown(player, at, radius),
        }
    }

    // ------------------------------------------------------------ things on the map

    /// Puts it on a node; what was there goes away.
    pub(crate) fn place(&mut self, id: Id, p: Pt, kind: Kind, size: u8, passable: bool) {
        if let Some(old) = self.ground[p].standing.filter(|s| s.id != id) {
            self.remove(old.id);
        }
        self.ground.put(p, Standing { id, kind, size, passable });
    }

    /// Away with it, without a fire.
    pub(crate) fn remove(&mut self, id: Id) {
        let Some(thing) = self.things.get(id) else { return };
        match &thing.what {
            What::Immovable(i) => {
                let at = i.at;
                self.ground.take(at, id);
            }
            What::Flag(_) => self.clean_flag(id),
            What::Road(_) => self.clean_road(id),
            What::Building(_) => {
                self.clean_building(id);
                let first = self.first_name(id);
                if self.now.get(&first) == Some(&id) {
                    self.now.remove(&first);
                }
            }
            What::Bob(_) => self.clean_bob(id),
            What::Ware(_) => self.clean_ware(id),
            What::Battle(_) => self.clean_battle(id),
            What::Dock(d) => {
                let port = d.port;
                self.clean_dock(id);
                self.things.remove(id);
                return self.restore_dock(port, id);
            }
        }
        self.things.remove(id);
    }

    /// Buildings leave a fire behind.
    pub(crate) fn destroy(&mut self, id: Id) {
        let Some(thing) = self.things.get(id) else { return };
        match &thing.what {
            What::Flag(f) => {
                if let Some(building) = f.building {
                    self.destroy(building);
                }
                self.remove(id);
            }
            What::Building(b) => {
                let (at, owner) = (b.at, thing.owner);
                // (what is taken down was told of when that began)
                let gone = Deed::Gone { player: owner, at, kind: b.meant(), by: b.defeated_by.filter(|w| *w != owner).unwrap_or(0) };
                let told = matches!(b.part, Use::Dismantling(_));
                let fire = self.burns(id);
                self.remove(id);
                if !told {
                    self.note_deed(gone);
                }
                if fire && let Some(kind) = self.data.immovable("destroyed_building") {
                    self.create_immovable(at, kind, owner);
                }
            }
            _ => self.remove(id),
        }
    }

    pub(crate) fn destroy_soon(&mut self, id: Id) {
        if let Some(What::Bob(b)) = self.things.get_mut(id).map(|t| &mut t.what) {
            b.act = b.act.wrapping_add(1);
            b.scheduled = true;
        }
        self.schedule(0, Event::Destroy(id));
    }

    pub(crate) fn has_attribute(&self, id: Id, attribute: AttributeId) -> bool {
        let object = match self.things.get(id).map(|t| &t.what) {
            Some(What::Immovable(i)) => &self.data.immovables[i.kind.index()].object,
            Some(What::Building(b)) => &self.data.buildings[b.kind.index()].object,
            Some(What::Bob(b)) => match &b.job {
                Job::Worker(w) => &self.data.workers[w.kind.index()].object,
                Job::Critter(c) => &self.data.critters[c.kind.index()].object,
                Job::Ship(s) => &self.data.ships[s.kind.index()].object,
            },
            _ => return false,
        };
        object.attributes.binary_search(&attribute).is_ok()
    }

    pub(crate) fn name_of(&self, id: Id) -> &str {
        match self.things.get(id).map(|t| &t.what) {
            Some(What::Immovable(i)) => &self.data.immovables[i.kind.index()].object.name,
            Some(What::Building(b)) => &self.data.buildings[b.kind.index()].object.name,
            Some(What::Bob(b)) => match &b.job {
                Job::Worker(w) => &self.data.workers[w.kind.index()].object.name,
                Job::Critter(c) => &self.data.critters[c.kind.index()].object.name,
                Job::Ship(s) => &self.data.ships[s.kind.index()].object.name,
            },
            _ => "",
        }
    }

    /// Everybody on the nodes around.
    pub(crate) fn bobs(&self, center: Pt, radius: u32) -> impl Iterator<Item = Id> + '_ {
        self.ground.region(center, radius).flat_map(|p| self.ground[p].bobs.iter().copied())
    }

    // ------------------------------------------------------------ files

    pub fn hash(&self) -> u64 {
        // FNV-1a over what would be saved
        struct Fnv(u64);
        impl std::io::Write for Fnv {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                for b in bytes {
                    self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
                }
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        bincode::serialize_into(&mut h, self).expect("a state can be written");
        h.0
    }

    pub fn save(&self) -> Vec<u8> {
        let mut out = save_layout::SAVE_FORMAT.to_le_bytes().to_vec();
        bincode::serialize_into(&mut out, &(self.data.fingerprint, names(&self.data))).expect("a state can be written");
        bincode::serialize_into(&mut out, self).expect("a state can be written");
        out
    }

    pub fn load(bytes: &[u8], data: Arc<Data>) -> Result<State, String> {
        let (format, mut rest) = bytes.split_first_chunk::<4>().ok_or("the state is cut short")?;
        let (fingerprint, saved): (u64, Vec<Vec<String>>) = bincode::deserialize_from(&mut rest).map_err(|e| e.to_string())?;
        // (other texts, times or pictures of the same things do no harm)
        if fingerprint != data.fingerprint && saved != names(&data) {
            return Err("this game was played with another version of Widelands' data".into());
        }
        let (mut state, from) = save_layout::HISTORY.read::<State>(rest, u32::from_le_bytes(*format))?;
        if let Some(from) = from {
            save_layout::upgrade(&mut state, from.format);
        }
        // (the first one is nobody)
        if state.players.is_empty() {
            return Err("the state is damaged".into());
        }
        state.know(data);
        Ok(state)
    }

    pub(crate) fn know(&mut self, data: Arc<Data>) {
        self.known = Known {
            sapling: data.attribute("tree_sapling"),
            sign: data.attribute("resi"),
            tree: data.attribute("tree"),
            rocks: data.attribute("rocks"),
        };
        self.data = data;
        self.know_script();
    }
}
