// SPDX-License-Identifier: GPL-3.0-or-later

//! Free play: a match being arranged, alone or as a room for others.

use super::{key, start::device};
use crate::{
    menu::{Menu, Over, color},
    out::{Errand, Out},
    words::plain,
    world::*,
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use wusel_catalog::What as Map;
use wusel_input::{action::Action, device::{KEYBOARD, MOUSE, TOUCH}, seat::SeatEvent};
use wusel_mapkeys::MapKey;
use wusel_match::{
    modes::Unfit,
    GameId,
    ai::{self, Computer, Temper},
    setup::{Device, Place as Start, Problem, Setup, Tribe, WL_GOALS, WL_STARTS, Wish, WlGame},
};
use wusel_ui::{
    node::{Column, Len, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Free {
    /// The line somebody writes.
    pub say: String,
    /// Name of the map that is being read.
    pub waiting: Option<String>,
    /// Why there is no map.
    pub failed: Option<String>,
    /// What the picture of the map shows.
    pub shown: Option<Picture>,
    /// Nobody chose the map: it may change when more people come.
    pub auto: bool,
    /// What was chosen for a map of Widelands.
    pub wl: Option<WlGame>,
    /// The computer player that somebody chose for all places.
    pub all: Option<Computer>,
    /// Free places have a computer player by themselves while nobody else can come.
    pub filled: bool,
    /// The places that somebody has arranged one by one: what is chosen for all leaves them alone.
    pub by_hand: BTreeSet<u8>,
    pub peace: Peace,
    pub goods: Goods,
    /// What the match is on, and what the map that is being read is.
    pub on: Ground,
    pub coming: Ground,
    /// This is being arranged again, or everything anew.
    pub recall: Option<Recall>,
    /// What stands there is from the last time.
    pub recalled: bool,
    /// The computer players that are not the game's usual one are in the list, too.
    pub others: bool,
}

/// The goods at the start.
#[derive(Clone, Copy, Debug, Default)]
pub struct Goods {
    /// What the map says; 0: nothing is known of it.
    of_map: u8,
    /// Somebody has chosen them here.
    pub chosen: bool,
}

/// Where a map is from.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    /// Where this machine has it.
    pub path: Option<PathBuf>,
    /// How it was made, if it is a random one.
    pub recipe: Option<Recipe>,
    /// The map itself: a setup on another one is not ours to keep.
    pub map: wusel_match::setup::Map,
}

/// A match that is arranged once more: first its map has to come.
#[derive(Clone, Debug, Default)]
pub struct Recall {
    /// `None`: a clean start.
    pub plan: Option<Plan>,
    /// Somebody chose it: its rules count, and its door is opened, too.
    pub asked: bool,
    /// The map has been asked for.
    opened: bool,
    /// It was made anew from its recipe.
    made: bool,
    /// Its own map is not here: this is another one.
    other: bool,
}

/// Where the peace time of the match comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Peace {
    /// From the preset.
    #[default]
    Usual,
    /// Proposed for a random map: this value of the option.
    Proposed(i32),
    /// Somebody chose it, and it stays.
    Chosen,
}

/// Minutes of peace that a match on a random map proposes, by the strongest computer player: easy,
/// normal, hard.
const PEACE: [u16; 3] = [90, 60, 45];

/// Somebody took a seat at this screen or left it.
pub enum Seated {
    Joined(Device),
    Left,
    Other,
}

impl From<SeatEvent> for Seated {
    fn from(e: SeatEvent) -> Seated {
        match e {
            SeatEvent::Joined(d) if d == MOUSE || d == KEYBOARD => Seated::Joined(Device::Mouse),
            SeatEvent::Joined(d) if d == TOUCH => Seated::Joined(Device::Touch),
            SeatEvent::Joined(_) => Seated::Joined(Device::Controller),
            SeatEvent::Left => Seated::Left,
            _ => Seated::Other,
        }
    }
}

const DOORS: [(Door, &str); 5] =
    [(Door::Here, "door-here"), (Door::Lan, "door-lan"), (Door::Friends, "door-friends"), (Door::Public, "door-public"), (Door::Code, "door-code")];

impl Menu {
    // ---- people at this screen ----

    pub(crate) fn seated(&mut self, seat: usize, what: Seated) {
        match what {
            Seated::Joined(device) => {
                // somebody was made up before anybody touched anything
                if let Some(p) = self.world.people.iter_mut().find(|p| p.seat == seat) {
                    p.device = device;
                    return self.change(|s| {
                        if let Some(p) = s.people.iter_mut().find(|p| p.machine == 0 && p.local == seat as u8) {
                            p.device = device;
                        }
                    });
                }
                let name = self.tw("player-number", &[("n", &(seat + 1).to_string())]);
                self.world.people.push(Local { seat, name: name.clone(), device });
                self.world.people.sort_by_key(|p| p.seat);
                if self.world.setup.is_some() {
                    self.wish(Wish::Join { local: seat as u8, name, device });
                    self.make_room(seat as u8);
                }
            }
            Seated::Left => {
                self.world.people.retain(|p| p.seat != seat);
                if self.world.setup.is_some() {
                    self.wish(Wish::Leave { local: seat as u8 });
                }
            }
            _ => {}
        }
    }

    /// Whoever found no place gets that of a computer player. If there is none
    /// left and nobody chose the map, a larger one comes.
    fn make_room(&mut self, local: u8) {
        let Some(s) = self.world.setup.as_ref().filter(|s| !s.campaign && self.world.host()) else { return };
        if s.person(0, local).is_none_or(|p| p.place.is_some()) {
            return;
        }
        if s.repeat.as_needed {
            let mut there = false;
            self.change(|s| there = s.seat(0, local));
            if there {
                return;
            }
        }
        let Some(s) = self.world.setup.as_ref() else { return };
        let computer = |n: &u8| s.place(*n).is_some_and(|p| p.computer.is_some());
        if let Some(n) = (1..=s.places.len() as u8).rev().find(computer) {
            return self.change(|s| {
                s.set_computer(n, None);
                _ = s.apply(0, Wish::Sit { local, place: Some(n) });
            });
        }
        if self.at.free.auto && self.at.free.waiting.is_none() && !self.others()
            && let Some(path) = self.map_for_all()
        {
            self.take_map(path);
            self.at.free.auto = true;
        }
    }

    fn make_up_somebody(&mut self) {
        if self.world.people.is_empty() {
            let name = self.tw("player-number", &[("n", "1")]);
            self.world.people.push(Local { seat: 0, name, device: Device::Mouse });
        }
    }

    /// Everybody at this screen is in the match; without anybody the first
    /// player is made up.
    fn join_all(&mut self) {
        self.make_up_somebody();
        for p in self.world.people.clone() {
            if self.world.setup.as_ref().is_some_and(|s| s.person(self.world.machine, p.seat as u8).is_none()) {
                self.wish(Wish::Join { local: p.seat as u8, name: p.name, device: p.device });
            }
        }
    }

    /// Something people here want for themselves.
    pub(crate) fn wish(&mut self, w: Wish) {
        if !self.world.host() {
            return self.out(Out::Wish(w));
        }
        self.change(|s| _ = s.apply(0, w));
    }

    /// The host changes the match.
    pub(crate) fn change(&mut self, f: impl FnOnce(&mut Setup)) {
        let Some(s) = self.world.setup.as_mut().filter(|_| self.world.machine == 0) else { return };
        let before = s.clone();
        f(s);
        self.fill_places();
        self.mend_peace();
        self.world.setup.iter_mut().for_each(|s| s.share_tribes(None));
        self.mend_repeat(&before);
        self.mend_starts(&before);
        self.mend_goods();
        self.name_rules();
        if let Some(s) = self.world.setup.as_ref().filter(|s| **s != before) {
            let s = Box::new(s.clone());
            self.out(Out::Setup(s));
        }
    }

    /// The others read which preset it is, and whether this match has something else in places. (Where people
    /// begin and how often the map is there are set for every match and shown on their own.)
    fn name_rules(&mut self) {
        let Some(s) = &self.world.setup else { return };
        let changed = self.own_rules(s).keys().any(|key| !key.starts_with("start_") && key != "repeat_map");
        let called = if s.campaign { Default::default() } else { self.rules_called(changed) };
        if let Some(s) = &mut self.world.setup {
            s.called = called;
        }
    }

    /// Peace at the beginning on a random map. It follows the computer players until somebody
    /// chooses another one.
    fn mend_peace(&mut self) {
        let key = "peace_time";
        let is = |s: &Setup| s.options.iter().find(|o| o.0 == key).map(|o| o.1);
        let Some((s, now)) = self.world.setup.as_ref().and_then(|s| Some((s, is(s)?))) else { return };
        match self.at.free.peace {
            Peace::Chosen => return,
            // (who has one in the preset keeps it)
            Peace::Usual if now != 0 => return,
            Peace::Proposed(p) if p != now => return self.at.free.peace = Peace::Chosen,
            _ => {}
        }
        let new = self.proposed_peace(s);
        self.at.free.peace = new.map_or(Peace::Usual, Peace::Proposed);
        let new = new.unwrap_or(0);
        self.world.setup.iter_mut().flat_map(|s| &mut s.options).filter(|o| o.0 == key).for_each(|o| o.1 = new);
    }

    /// The peace time belongs to the match and not to its preset (for whoever arranges it again).
    pub(crate) fn chosen_peace(&self, s: &Setup) -> Option<(String, i32)> {
        s.options.iter().find(|o| o.0 == "peace_time" && self.at.free.peace == Peace::Chosen).cloned()
    }

    pub(crate) fn proposes_peace(&self) -> bool {
        matches!(self.at.free.peace, Peace::Proposed(_))
    }

    fn proposed_peace(&self, s: &Setup) -> Option<i32> {
        let on = &self.at.free.on;
        let random = on.recipe.is_some() || on.path.as_deref().is_some_and(wusel_match::setup::random::is_name);
        let known = |key: &str| self.world.options.iter().find(|o| o.key == key);
        let wanted = known("random_peace").zip(self.world.presets.get(self.world.preset)).is_some_and(|(o, p)| p.value(o) != 0);
        let counts = known("peace_time").is_some_and(|o| self.fits_game(o, tag(s.rules())));
        let level = s.strongest().filter(|_| random && wanted && counts && !s.campaign)?;
        Some(wusel_match::options::peace_time(PEACE[usize::from(level.min(2))]))
    }

    /// Until somebody chooses the goods at the start, they are what the preset says.
    fn mend_goods(&mut self) {
        let Goods { of_map: 1.., chosen: false } = self.at.free.goods else { return };
        let ours = |s: &&Setup| !s.campaign && s.show.is_none() && s.map == self.at.free.on.map;
        let Some(goods) = self.world.setup.as_ref().filter(ours).map(|s| self.usual_goods(s)) else { return };
        self.world.setup.iter_mut().for_each(|s| s.goods = goods);
    }

    /// What this preset says about the goods at the start. Without it, and in a game that has no
    /// such option, the map decides, and so it does where whoever made it chose them, too.
    fn usual_goods(&self, s: &Setup) -> u8 {
        let made = self.at.free.on.recipe.as_ref().and_then(|r| r.values.get("start_goods"));
        let made = made.is_some_and(|v| *v != Setting::Name("default".into()));
        let option = self.world.options.iter().find(|o| o.key == "usual_goods" && !made && self.fits_game(o, tag(s.rules())));
        let wanted = option.zip(self.world.presets.get(self.world.preset)).map_or(0, |(o, p)| p.value(o));
        if (1..=3).contains(&wanted) { wanted as u8 } else { self.at.free.goods.of_map }
    }

    pub(crate) fn others(&self) -> bool {
        !self.world.host() || self.world.setup.as_ref().is_some_and(|s| s.machines.len() > 1)
    }

    // ---- the map ----

    pub(crate) fn wait_for_map(&mut self, name: &str) {
        (self.at.free.waiting, self.at.free.failed) = (Some(name.into()), None);
    }

    /// Play on this map.
    pub(crate) fn take_map(&mut self, path: PathBuf) {
        (self.at.free.recall, self.at.free.recalled) = (None, false);
        self.open_map(path);
    }

    fn open_map(&mut self, path: PathBuf) {
        if let Some(key) = MapKey::from_path(&path) {
            return self.open_key(key, 0);
        }
        let Some(m) = self.world.maps.iter().find(|m| m.path() == Some(&path)) else { return };
        let (game, name) = (m.game, self.cat(&m.name));
        self.wait_for_map(&name);
        self.at.free.shown = Some(Picture::Map(path.clone()));
        self.at.free.auto = false;
        self.at.free.coming = Ground { path: Some(path.clone()), ..Ground::default() };
        self.world.last_map = Some(path.clone());
        self.out(Out::OpenMap { game, path, name });
    }

    /// Play on this random map of an original.
    pub(crate) fn take_key_map(&mut self, key: MapKey, teams: u8) {
        (self.at.free.recall, self.at.free.recalled) = (None, false);
        self.open_key(key, teams);
    }

    fn open_key(&mut self, key: MapKey, teams: u8) {
        self.wait_for_map(&key.title());
        self.at.free.shown = Some(Picture::Map(key.path()));
        self.at.free.auto = false;
        self.at.free.coming = Ground { path: Some(key.path()), ..Ground::default() };
        self.out(Out::OpenKey { key, teams });
    }

    /// Play on the random map of this recipe.
    pub(crate) fn take_generated(&mut self, r: Recipe) {
        (self.at.free.recall, self.at.free.recalled, self.at.free.auto) = (None, false, false);
        self.open_generated(r);
    }

    fn open_generated(&mut self, r: Recipe) {
        // (its picture is there already if somebody comes from the page that makes them)
        let shown = self.at.generator.recipe == r && self.world.generator.picture > 0;
        self.at.free.shown = shown.then_some(Picture::Generated(self.world.generator.picture));
        let name = self.tw("map-generated", &[("seed", &r.seed)]);
        self.wait_for_map(&name);
        self.at.free.coming = Ground { recipe: Some(r.clone()), ..Ground::default() };
        // (the client says where it is)
        self.world.last_map = None;
        self.out(Out::OpenGenerated(r));
    }

    // ---- as last time ----

    /// Arrange the same match once more; `None`: begin anew with everything.
    pub(crate) fn recall(&mut self, plan: Option<Plan>, asked: bool) {
        (self.at.free.recall, self.at.free.recalled, self.at.free.failed) = (Some(Recall { plan, asked, ..Recall::default() }), false, None);
        self.go_on_recalling();
    }

    /// Ask for its map as soon as it is known where it is.
    fn go_on_recalling(&mut self) {
        let Some(r) = self.at.free.recall.clone().filter(|r| !r.opened) else { return };
        if !self.world.host() {
            return self.forget_map();
        }
        let path = r.plan.as_ref().and_then(|p| p.path.as_ref());
        let here = r.plan.as_ref().is_some_and(|p| self.key_of_plan(p).is_some()) || path.is_some_and(|p| self.world.maps.iter().any(|m| m.path() == Some(p)));
        if !here && !self.world.maps_done {
            // the list is still being read
            let name = r.plan.as_ref().and_then(|p| p.setup.as_ref()).map_or(String::new(), |s| s.map.name.clone());
            return self.wait_for_map(&name);
        }
        self.set_recall(|r| r.opened = true);
        match r.plan.as_ref().map(|p| self.map_of(p)).unwrap_or_default() {
            Where::At(path) => self.open_map(path),
            Where::Made(recipe) => {
                self.set_recall(|r| r.made = true);
                self.open_generated(recipe);
            }
            Where::Nowhere => self.open_another(),
        }
        self.at.free.auto = !r.asked;
    }

    /// Its own map is gone.
    fn open_another(&mut self) {
        self.set_recall(|r| r.other = true);
        match self.map_for_all() {
            Some(path) => self.open_map(path),
            None => {
                self.forget_map();
                self.at.free.failed = Some(self.t("free-no-maps"));
            }
        }
    }

    /// The map that was asked for does not come any more.
    pub fn forget_map(&mut self) {
        (self.at.free.waiting, self.at.free.recall) = (None, None);
    }

    fn set_recall(&mut self, f: impl FnOnce(&mut Recall)) {
        if let Some(r) = &mut self.at.free.recall {
            f(r);
        }
    }

    /// The random map of an original on which it is: everything about it is in its name.
    fn key_of_plan(&self, p: &Plan) -> Option<MapKey> {
        MapKey::from_path(Path::new(&p.file)).filter(|k| self.key_games().contains(&key::game_of(k)))
    }

    /// Where the map of a match is that was arranged another time, or somewhere else.
    pub(crate) fn map_of(&self, p: &Plan) -> Where {
        if let Some(key) = self.key_of_plan(p) {
            return Where::At(key.path());
        }
        let maps = || self.world.maps.iter().filter(|m| m.game == p.game() && m.needs.is_none());
        let at = |m: &wusel_catalog::MapEntry| m.path().map(|p| Where::At(p.into()));
        if let Some(m) = p.path.as_ref().and_then(|path| maps().find(|m| m.path() == Some(path))) {
            return at(m).unwrap_or_default();
        }
        if let Some(r) = p.recipe.as_ref().filter(|r| self.world.can.generator && self.world.generator.games.contains(&r.game)) {
            return Where::Made(r.clone());
        }
        let file = |m: &&wusel_catalog::MapEntry| m.path().and_then(|p| p.file_name()).is_some_and(|n| !p.file.is_empty() && n.to_string_lossy() == p.file);
        let name = p.setup.as_ref().map_or("", |s| &s.map.name);
        let named = |m: &&wusel_catalog::MapEntry| !name.is_empty() && self.cat(&m.name) == name;
        let places = p.setup.as_ref().map_or(0, |s| s.repeat.places.len());
        let named = || maps().filter(named).min_by_key(|m| usize::from(m.players).abs_diff(places));
        maps().find(file).or_else(named).and_then(at).unwrap_or_default()
    }

    /// The rules for a match that was arranged another time.
    fn rules_like(&self, p: &Plan, asked: bool) -> Vec<(String, i32)> {
        let Some(now) = self.world.presets.get(self.world.preset) else {
            return p.setup.as_ref().map(|s| s.options.clone()).unwrap_or_default();
        };
        let same = now.id == p.preset;
        let old = p.setup.as_ref().map_or(&[][..], |s| &s.options);
        let of = |o: &Opt| {
            let own = p.own.get(&o.key).copied();
            let v = match () {
                // (one that was kept with a name is as it was)
                _ if !asked && self.left_out(o) => 0,
                _ if same => own.unwrap_or_else(|| self.usual_rule(now, o)),
                // (what it does not mention came later: as if it did not exist)
                _ if asked => old.iter().find(|v| v.0 == o.key).map_or(o.presets.map_or(0, |p| p[0]), |v| v.1),
                // another preset counts now, but this belongs to the match
                _ if o.key.starts_with("start_") || o.key == "repeat_map" => own.unwrap_or_else(|| self.usual_rule(now, o)),
                _ => self.usual_rule(now, o),
            };
            (o.key.clone(), o.kind.limit(v))
        };
        self.world.options.iter().filter(|o| o.rule && o.presets.is_some()).map(of).collect()
    }

    /// The map for it is there. `new`: what that map says of itself.
    fn recalled(&mut self, ui: &mut Ui, new: Setup, r: Recall) {
        let mut old = r.plan.as_ref().and_then(|p| p.setup.clone());
        // (once everybody began as Romans in Settlers IV: nobody had chosen them)
        if let (Some(p), Some(old)) = (&r.plan, &mut old)
            && !r.asked && p.filled.is_none()
            && old.places.iter().all(|p| !p.fixed && p.tribe == Some(Tribe { game: GameId::S4, number: 0 }))
        {
            old.places.iter_mut().for_each(|p| p.tribe = None);
        }
        // the file of a random map is another one now: made again it is as it was
        if let (Some(p), Some(old)) = (&r.plan, &old)
            && let Some(recipe) = &p.recipe
            && !r.made && !r.other && !new.is_on_the_map_of(old)
        {
            self.at.free.recall = Some(Recall { made: true, ..r.clone() });
            return self.open_generated(recipe.clone());
        }
        let mut s = new;
        let mut people = Vec::new();
        if let Some(now) = self.world.setup.take() {
            // whoever is in the room stays
            (s.machines, people) = (now.machines, now.people);
        }
        people.retain(|p| p.machine != 0);
        self.make_up_somebody();
        people.extend(self.world.people.iter().map(|p| wusel_match::setup::Person {
            machine: 0,
            local: p.seat as u8,
            name: p.name.clone(),
            device: p.device,
            place: None,
            ready: false,
        }));
        if let Some(m) = s.machines.first_mut() {
            m.games = self.world.have();
        }
        let mut lost = Vec::new();
        let mut watched = Vec::new();
        let mut changes = None;
        (self.at.free.filled, self.at.free.by_hand) = (true, BTreeSet::new());
        match (&r.plan, &old) {
            (Some(p), Some(old)) => {
                if s.is_on_the_map_of(old) {
                    (self.at.free.filled, self.at.free.by_hand) = (p.filled == Some(true), p.by_hand.clone());
                }
                // (what is another number than the map's was chosen by somebody)
                let chosen = r.asked || p.goods_chosen.unwrap_or(old.goods != s.goods);
                self.at.free.goods.chosen = chosen && s.is_on_the_map_of(old);
                lost = s.arrange_like(old, self.rules_like(p, r.asked));
                s.seat_as_before(people, old);
                watched = old.people.iter().filter(|p| p.place.is_none()).map(|p| p.local).collect();
                self.at.free.wl = s.wl.or(self.at.free.wl);
                // (the numbers belong to the preset, too)
                let here = self.world.presets.get(self.world.preset).is_some_and(|n| n.id == p.preset);
                // (with another preset the rules are what they were, or all are new)
                let chosen = if here { p.own.contains_key("peace_time") } else { r.asked };
                self.at.free.peace = if chosen { Peace::Chosen } else { Peace::Usual };
                changes = (r.asked && !here).then(|| old.changes.clone());
            }
            _ if r.plan.is_none() => {
                self.at.free.wl = None;
                people.into_iter().for_each(|p| _ = s.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device }));
            }
            _ => people.into_iter().for_each(|p| _ = s.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device })),
        }
        let same = old.as_ref().is_some_and(|old| s.is_on_the_map_of(old));
        self.world.setup = Some(s);
        if same {
            self.areas_are_drawn(r.plan.as_ref().is_some_and(|p| p.drawn));
        }
        for p in self.world.people.clone() {
            let as_before = same && watched.contains(&(p.seat as u8));
            if !as_before {
                self.make_room(p.seat as u8);
            }
        }
        if r.plan.is_none() || self.world.setup.as_ref().is_some_and(|s| s.options.is_empty()) {
            self.set_rules();
        }
        // alone on purpose, or because the others are not here now?
        let fewer = old.as_ref().is_some_and(|s| s.people.len() > self.world.people.len());
        let waits = fewer || r.plan.as_ref().is_some_and(|p| p.door != Door::Here);
        let alone = !self.others() && !(same && (r.asked || !waits));
        // (somebody to play against)
        self.at.free.filled |= alone && self.world.setup.as_ref().is_some_and(|s| s.players().len() < 2);
        self.strength_as_there();
        self.change(|s| {
            if let Some(changes) = changes {
                s.changes = changes;
            }
        });
        self.at.free.recalled = r.plan.is_some() && !r.asked;
        if let Some(s) = self.world.setup.clone() {
            self.out(Out::Setup(Box::new(s)));
        }
        let mut words = Vec::new();
        if let Some(old) = old.filter(|_| r.other) {
            words.push(self.tw("plan-map-gone", &[("name", &old.map.name)]));
        }
        if !lost.is_empty() {
            let names: Vec<String> = lost.iter().map(|t| format!("{} {}", badge(tag(t.game)), self.tribe_name(*t))).collect();
            words.push(self.tw("plan-tribe-gone", &[("names", &names.join(", "))]));
        }
        if !words.is_empty() {
            ui.notify(&words.join(" "), 7.0);
        }
        let door = r.plan.map_or(Door::Here, |p| p.door);
        if r.asked && door != Door::Here && self.world.lobby.door == Door::Here && self.door_names().iter().any(|d| d.0 == door) {
            self.set_door(door);
        }
    }

    fn set_door(&mut self, door: Door) {
        let before = std::mem::replace(&mut self.world.lobby, Lobby { door, ..Lobby::default() }).door;
        self.out(Out::Door(door));
        self.door_moved(before);
    }

    /// The places are for people while a door is open, and for computer players while there is none.
    pub(crate) fn door_moved(&mut self, before: Door) {
        match (before, self.world.lobby.door) {
            (Door::Here, Door::Here) => {}
            (Door::Here, _) => self.empty_places(),
            (_, Door::Here) => self.change(|_| {}),
            _ => {}
        }
    }

    /// A match without a map is the one of the last time, or on a map that fits.
    pub(crate) fn first_map(&mut self) {
        if self.at.free.recall.as_ref().is_some_and(|r| !r.opened) {
            return self.go_on_recalling();
        }
        if self.world.setup.is_some() {
            // (the room is gone, and nobody can come any more)
            if self.page() == "free" && !self.places_to_fill().is_empty() {
                self.change(|_| {});
            }
            return;
        }
        let f = &self.at.free;
        if !["free", "people", "starts", "repeat"].contains(&self.page()) || f.waiting.is_some() || f.failed.is_some() || !self.world.host() {
            return;
        }
        if let Some(plan) = self.world.memory.now.clone().filter(|p| p.setup.is_some() && self.shows(p.game())) {
            return self.recall(Some(plan), false);
        }
        let people = self.world.people.len() as u8;
        let last = |l: &&PathBuf| self.world.maps.iter().any(|m| m.path() == Some(l) && m.players >= people && self.shows(m.game));
        let last = self.world.last_map.as_ref().filter(last).cloned();
        let known = last.is_some() || self.world.maps_done;
        match last.or_else(|| self.map_for_all()) {
            Some(p) if known => {
                self.take_map(p);
                self.at.free.auto = true;
            }
            None if self.world.maps_done => self.at.free.failed = Some(self.t("free-no-maps")),
            // the list is still being read
            _ => {}
        }
    }

    /// A small map with places for everybody at this screen.
    fn map_for_all(&self) -> Option<PathBuf> {
        let people = self.world.people.len() as u8;
        let places = people.max(2)..=people.max(4);
        let fits = |g: GameId, m: &&wusel_catalog::MapEntry| {
            m.game == g && !m.single_player && places.contains(&m.players) && m.needs.is_none() && matches!(m.what, Map::File(_))
        };
        let maps = &self.world.maps;
        let of = |g: &GameId| maps.iter().filter(|m| fits(*g, m)).min_by_key(|m| (m.extent(), &m.source));
        self.own_first([GameId::S4, GameId::S3, GameId::S2, GameId::Wl, GameId::S1]).iter().find_map(of)?.path().map(PathBuf::from)
    }

    /// The map that was asked for is there: a setup made with
    /// `Setup::for_map` (or `set_campaign`). People, computers and rules stay.
    pub fn map_opened(&mut self, ui: &mut Ui, map: Result<Setup, String>) {
        self.at.free.waiting = None;
        let recall = self.at.free.recall.take();
        // (whoever only looks at the page has not chosen anything)
        self.touched |= !self.at.free.auto || recall.as_ref().is_some_and(|r| r.plan.is_none());
        match map {
            // (a file that is there and cannot be read is as good as gone)
            Err(_) if recall.as_ref().is_some_and(|r| r.plan.is_some() && !r.other) => {
                self.at.free.recall = recall;
                self.open_another();
                self.at.free.auto = true;
            }
            Err(why) => {
                if self.world.setup.is_none() {
                    self.at.free.failed = Some(why.clone());
                }
                self.error(ui, &why);
            }
            Ok(new) => {
                self.at.free.failed = None;
                self.forget_land();
                let on = std::mem::take(&mut self.at.free.coming);
                self.at.free.on = Ground { path: on.path.or_else(|| self.world.last_map.clone()), map: new.map.clone(), ..on };
                self.at.free.goods = Goods { of_map: new.goods.clamp(1, 3), chosen: false };
                if let Some(r) = recall.filter(|_| !new.campaign) {
                    self.recalled(ui, new, r);
                    return self.refresh(ui);
                }
                let fresh = self.world.setup.is_none();
                // (whom somebody has chosen stays; on a new map no place is empty)
                self.at.free.filled = true;
                let stays = |n: &u8| self.world.setup.as_ref().and_then(|s| s.place(*n)).is_some_and(|p| p.computer.is_some());
                let by_hand = self.at.free.by_hand.iter().copied().filter(stays).collect();
                self.at.free.by_hand = by_hand;
                let setup = match self.world.setup.take() {
                    Some(mut old) if !old.campaign && !new.campaign => {
                        let fixed = new.places.iter().map(|p| p.tribe.filter(|_| p.fixed)).collect();
                        let before = old.repeat.clone();
                        let wishes = old.wl.or(self.at.free.wl);
                        old.set_map(new.map.clone(), fixed);
                        old.goods = new.goods;
                        // (a map of another game that is played like that has nothing special)
                        old.wl = old.wl.map(|_| new.wl.unwrap_or_default()).map(|map| wishes.map_or(map, |w| w.on(map)));
                        for (n, p) in new.places.iter().enumerate() {
                            old.places[n].team = p.team;
                            if p.closed != old.places[n].closed {
                                old.set_closed(n as u8 + 1, p.closed);
                            }
                        }
                        old.repeat_as_before(&new, &before);
                        old.set_script(new.script);
                        old
                    }
                    Some(old) => {
                        // a mission has places and people of its own
                        let mut s = Setup { machines: old.machines, shared: new.campaign, ..new };
                        for p in old.people {
                            s.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device });
                        }
                        s
                    }
                    None => new,
                };
                self.world.setup = Some(setup);
                self.join_all();
                for p in self.world.people.clone() {
                    self.make_room(p.seat as u8);
                }
                let have = self.world.have();
                self.change(|s| {
                    if let Some(m) = s.machines.first_mut() {
                        m.games = have;
                    }
                });
                if fresh {
                    self.set_rules();
                }
                if let Some(s) = self.world.setup.clone() {
                    self.out(Out::Setup(Box::new(s)));
                }
            }
        }
        self.refresh(ui);
    }

    /// The options everybody shares, from the host's preset.
    pub(crate) fn set_rules(&mut self) {
        let Some(p) = self.world.presets.get(self.world.preset) else { return };
        let rules = self.world.options.iter().filter(|o| o.rule && o.presets.is_some());
        let rules: Vec<(String, i32)> = rules.map(|o| (o.key.clone(), self.usual_rule(p, o))).collect();
        self.at.free.peace = Peace::Usual;
        self.change(|s| {
            s.set_options(rules);
            s.starts_as_optioned();
            s.repeat_as_optioned();
        });
    }

    /// An option for this match only.
    pub(crate) fn option_of_match(&mut self, key: &str, what: &What) {
        let Some(o) = self.world.options.iter().find(|o| o.key == key) else { return };
        let Some(v) = self.new_value(o, what) else { return };
        if key == "peace_time" {
            self.at.free.peace = Peace::Chosen;
        }
        self.change(|s| {
            let mut all = std::mem::take(&mut s.options);
            match all.iter_mut().find(|x| x.0 == key) {
                Some(x) => x.1 = v,
                None => all.push((key.into(), v)),
            }
            s.set_options(all);
            if key.starts_with("start_") {
                s.starts_as_optioned();
            }
        });
    }

    // ---- the page ----

    pub(crate) fn door_names(&self) -> Vec<(Door, String)> {
        let can = &self.world.can;
        let there = |d: Door| match d {
            Door::Here => true,
            Door::Lan => can.lan,
            Door::Friends => can.friends,
            Door::Public => can.public,
            Door::Code => can.code,
        };
        DOORS.iter().filter(|d| there(d.0)).map(|d| (d.0, self.t(d.1))).collect()
    }

    /// The person of this machine at a place, the first if there are several.
    pub(crate) fn own_at(&self, s: &Setup, place: u8) -> Option<u8> {
        s.at(place).find(|p| p.machine == self.world.machine).map(|p| p.local)
    }

    /// The one of the original game has no name of its own.
    pub(crate) fn ai_title(&self, a: &ai::About) -> String {
        if a.original { self.t("ai-original") } else { a.name.clone() }
    }

    /// "Anna (hard, cheats)": whoever cheats is marked, also where only the
    /// host has that computer player.
    pub(crate) fn computer_name(&self, c: &Computer) -> String {
        self.computer_with(c, Temper::Usual)
    }

    /// The same with its temper, if that is another than usual.
    pub(crate) fn computer_with(&self, c: &Computer, temper: Temper) -> String {
        let known = ai::find(c);
        let about = known.as_ref().map(|a| a.about());
        let name = about.map_or_else(|| c.name.clone(), |a| self.ai_title(a));
        let level = match about {
            Some(a) if a.levels.len() < 2 => None,
            Some(a) => a.levels.get(usize::from(c.level).saturating_sub(1)).map(|l| self.level_name(l)),
            None => Some(c.level.to_string()),
        };
        let level = level.into_iter().chain((temper != Temper::Usual).then(|| self.t(&format!("temper-{}", temper.name()))));
        let more: Vec<String> = level.chain(c.cheats.iter().any(|x| x.is_cheating()).then(|| self.t("cheats"))).collect();
        if more.is_empty() { name } else { format!("{name} ({})", more.join(", ")) }
    }

    /// One line per cheat, in plain words; empty if there are none.
    pub(crate) fn cheat_lines(&self, cheats: &[ai::Cheat]) -> Vec<String> {
        cheats.iter().map(|c| self.t(&format!("cheat-{}", c.name()))).collect()
    }

    pub(crate) fn level_name(&self, level: &str) -> String {
        self.known(&format!("ai-level-{}", level.replace(' ', "-")), &[]).unwrap_or_else(|| level.into())
    }

    /// What somebody plays at place `n`, with the game where there is a choice
    /// between several: most of them have Romans. Whoever has the pictures of another game's tribe
    /// is called after that one, with the tribe whose economy it has. Who lives by the rules of
    /// another game than at home is "III Vikings (IV)": those who play at home are "IV Vikings".
    pub(crate) fn tribe_at(&self, s: &Setup, n: u8) -> String {
        let tribe = s.place(n).and_then(|p| p.tribe);
        if let Some(guise) = s.place(n).and_then(|p| p.guise) {
            return format!("{} {}", crate::world::badge(crate::world::tag(guise.game)), self.disguised(guise, tribe));
        }
        let Some(t) = tribe else { return self.t("by-chance") };
        let name = self.tribe_name(t);
        let badge = |t: Tribe| crate::world::badge(crate::world::tag(t.game));
        if t.is_adopted() {
            return format!("{} {name} ({})", badge(t), badge(t.home()));
        }
        match s.all_tribes(n).iter().any(|o| o.game != t.game) {
            true => format!("{} {name}", badge(t)),
            false => name,
        }
    }

    /// The pictures of one tribe with the economy of another: "Egyptians (Trojans)".
    pub(crate) fn disguised(&self, guise: Tribe, economy: Option<Tribe>) -> String {
        let economy = economy.map_or_else(|| self.t("by-chance"), |t| self.tribe_name(t));
        format!("{} ({economy})", self.tribe_name(guise))
    }

    pub(crate) fn team_name(&self, team: u8) -> String {
        if team == 0 { self.t("team-none") } else { self.tw("team", &[("n", &team.to_string())]) }
    }

    fn free_row(&self, s: &Setup, n: u8, p: &Start) -> Person {
        let cell = |name: String, text: String, help: &str| Cell::Press { id: self.id(&name), name: text.into(), help: self.t(help).into() };
        let (host, own) = (self.world.host(), self.own_at(s, n));
        let names: Vec<&str> = s.at(n).map(|p| p.name.as_str()).collect();
        let who = if !names.is_empty() {
            names.join(" + ")
        } else if let Some(c) = &p.computer {
            self.computer_with(c, s.temper(n))
        } else {
            self.t(if p.closed { "place-closed" } else { "place-open" })
        };
        // guests may look at a computer player too: how it cheats is no secret
        let who = if s.campaign || (!host && p.closed) {
            Cell::Name(who.into())
        } else {
            cell(format!("who:{n}"), who, "who-help")
        };
        let mine = own.is_some() || (host && p.computer.is_some() && !s.campaign);
        let (mut tribe, mut team, mut state) = (Cell::Empty, Cell::Empty, Cell::Empty);
        if s.taken(n) {
            let name = self.tribe_at(s, n);
            tribe = if mine && self.can_choose_tribe(s, n) { cell(format!("tribe:{n}"), name, "tribe-help") } else { Cell::Note(name.into()) };
            let name = self.team_name(p.team);
            team = if mine && !s.campaign { cell(format!("team:{n}"), name, "team-help") } else { Cell::Note(name.into()) };
            state = self.state_cell(s, n);
        }
        let seat = own.map(usize::from);
        let mut cells = vec![Cell::Place { number: n as usize, color: color(p.color) }, who, tribe, team, state];
        if s.machines.len() > 1 {
            cells.insert(1, self.ready_cell(s, n));
        }
        Person { id: self.id(&format!("place:{n}")), seat, who: Who::Here, cells }
    }

    /// With others: the green or red field right behind the number, where there is room for it on
    /// every screen. (The last column goes first; it says only what somebody lacks then.)
    fn ready_cell(&self, s: &Setup, n: u8) -> Cell {
        let ready = |p: &wusel_match::setup::Person| p.ready || p.machine == 0;
        match s.at(n).next() {
            Some(_) => Cell::Sign(if s.at(n).all(ready) { Sign::Ready } else { Sign::Unready }),
            None => Cell::Empty,
        }
    }

    /// What is missing, or else what somebody plays with, and how strong a computer player is.
    fn state_cell(&self, s: &Setup, n: u8) -> Cell {
        let Some(p) = s.at(n).next() else {
            return Cell::Sign(s.place(n).and_then(|p| p.computer.as_ref()).map_or(Sign::Computer, super::computers::strength));
        };
        let missing: Vec<GameId> = s
            .problems()
            .into_iter()
            .filter_map(|x| match x {
                Problem::Files { machine, game } if s.at(n).any(|p| p.machine == machine) => Some(game),
                _ => None,
            })
            .collect();
        if !missing.is_empty() {
            return Cell::Note(self.tw("lacks", &[("games", &Menu::badges(&missing))]).into());
        }
        let other = |x: Problem| matches!(x, Problem::Release { machine, .. } | Problem::Scripts { machine } if s.at(n).any(|p| p.machine == machine));
        if s.problems().into_iter().any(other) {
            return Cell::Note(self.t("other-release").into());
        }
        Cell::Sign(device(p.device))
    }

    fn free_table(&self, s: &Setup) -> People {
        let column = |t: &str, w: Len, least: f32, drop: u8| Column {
            title: if t.is_empty() { "".into() } else { self.t(t).into() },
            w,
            least,
            align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 },
            drop,
        };
        let together = s.machines.len() > 1;
        let mut columns = vec![
            column("", Len::Units(56.0), 56.0, 0),
            column("col-who", Len::Fill(3.0), 190.0, 0),
            column("col-tribe", Len::Fill(2.2), 170.0, 0),
            column("col-team", Len::Fill(1.6), 140.0, 2),
            column("", Len::Units(164.0), 164.0, 3),
        ];
        if together {
            columns.insert(1, column("", Len::Units(38.0), 38.0, 0));
        }
        let mut rows: Vec<Person> = s.places.iter().enumerate().map(|(i, p)| self.free_row(s, i as u8 + 1, p)).collect();
        for p in s.people.iter().filter(|p| p.place.is_none()) {
            let id = self.id(&format!("watch:{}.{}", p.machine, p.local));
            let mut cells = vec![Cell::Sign(Sign::Person), Cell::Name(p.name.as_str().into()), Cell::Note(self.t("watches").into()), Cell::Empty, Cell::Empty];
            if together {
                cells.insert(1, Cell::Sign(if p.ready || p.machine == 0 { Sign::Ready } else { Sign::Unready }));
            }
            rows.push(Person { id, seat: None, who: Who::Here, cells });
        }
        People { id: self.id("places"), columns, rows }
    }

    /// The first thing in the way of the start, in words.
    pub(crate) fn in_the_way(&self) -> Option<String> {
        let f = &self.at.free;
        if let Some(why) = &f.failed {
            return Some(why.clone());
        }
        let Some(s) = self.world.setup.as_ref().filter(|_| f.waiting.is_none()) else { return Some(self.t("map-reading")) };
        let game = |g: GameId| self.t(&format!("game-{}", tag(g)));
        let mut problems = s.problems();
        problems.extend(s.missing_mode().filter(|_| self.world.host()));
        let Some(problem) = problems.first() else { return self.wrong_start(s) };
        Some(match problem {
            Problem::Empty => self.t("problem-empty"),
            Problem::Files { machine, game: g } => {
                let name = s.machines.iter().find(|m| m.number == *machine).map_or("?", |m| m.name.as_str());
                self.tw("problem-files", &[("name", name), ("game", &game(*g))])
            }
            Problem::Release { machine, game: g } => {
                let m = s.machines.iter().find(|m| m.number == *machine);
                let (name, version) = m.map_or(("?", "?"), |m| (m.name.as_str(), m.release.as_str()));
                let what = g.map_or_else(|| self.t("several-games"), game);
                self.tw("problem-release", &[("name", name), ("version", version), ("game", &what)])
            }
            Problem::Scripts { machine } => {
                let m = s.machines.iter().find(|m| m.number == *machine);
                let (name, version) = m.map_or(("?", "?"), |m| (m.name.as_str(), m.release.as_str()));
                self.tw("problem-release", &[("name", name), ("version", version), ("game", &self.t("modes"))])
            }
            Problem::Screens { machine } => {
                let name = s.machines.iter().find(|m| m.number == *machine).map_or("?", |m| m.name.as_str());
                self.tw("problem-screens", &[("name", name)])
            }
            Problem::Waiting { machine, local } => {
                let name = s.person(*machine, *local).map_or("?", |p| p.name.as_str());
                self.tw("problem-waiting", &[("name", name)])
            }
            Problem::Mode { id, why } => {
                let name = s.scripts().find(|m| m.id == *id).map_or_else(|| id.clone(), |m| self.name_of_mode(m));
                match why {
                    Unfit::Game(g) => self.tw("problem-mode-game", &[("name", &name), ("game", &game(*g))]),
                    Unfit::Seat => self.tw("problem-mode-seat", &[("name", &name)]),
                    Unfit::Missing => self.tw("problem-mode-missing", &[("name", &name)]),
                }
            }
            Problem::Memory { .. } => self.memory_words(s, "repeat-memory", problem)?,
        })
    }

    fn map_item(&self) -> Item {
        let f = &self.at.free;
        let help = if self.world.host() { "free-map-help" } else { "host-decides" };
        let item = Item { help: self.t(help).into(), ..Item::new(self.id("maps"), "") };
        if let Some(name) = &f.waiting {
            return Item { note: self.t("map-reading").into(), ..super::named(item, name) };
        }
        let Some(s) = &self.world.setup else {
            return Item { note: f.failed.clone().unwrap_or_default().into(), ..super::named(item, &self.t("map-none")) };
        };
        // guests see a picture if they have the same map; (the sketch of a random map has numbers
        // on it, which the card would cut off: its file is there now)
        let large = |p| match p {
            Picture::Map(path) => Picture::MapLarge(path),
            Picture::Generated(_) => f.on.path.clone().map_or(p, Picture::MapLarge),
            _ => p,
        };
        let pic = self.match_picture(s).and_then(|p| self.pic(large(p)));
        let size = match s.repeat.sides() {
            Some((w, h)) if w > 0 => self.size(w.into(), h.into()),
            _ => self.map_here(s).map_or(String::new(), |m| self.size(m.width, m.height)),
        };
        Item {
            pic,
            badge: badge(tag(s.map.game)).into(),
            note: Menu::line(&[&self.room_line(s), &size]).into(),
            ..super::named(item, &s.title())
        }
    }

    fn free_rules(&self, s: &Setup) -> Vec<Entry> {
        let host = self.world.host();
        let entry = |name: &str, key: &str, value: Value| {
            let help = self.t(&format!("{key}-help"));
            let help = if host { help } else { format!("{help} {}", self.t("host-decides")) };
            Entry { off: !host, ..Entry::new(self.id(name), &self.t(key), &help, value) }
        };
        // (one of Widelands' only counts on maps of Settlers II)
        let counts = |o: &Opt| o.key != "mountain_stone" || s.map.game != s.rules();
        let options = |wanted: &dyn Fn(&Opt) -> bool| -> Vec<Entry> {
            let all = self.world.options.iter().filter(|o| o.lobby && !self.left_out(o) && self.fits_game(o, tag(s.rules())) && counts(o) && wanted(o));
            let one = |o: &Opt| {
                let value = s.options.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1);
                let mut e = self.option_entry(o, value);
                e.off = !host || o.off.is_some();
                if let Some(why) = self.fixed_by(s, &o.key) {
                    (e.off, e.help) = (true, format!("{} {why}", e.help).into());
                }
                e
            };
            all.map(one).collect()
        };
        let mut out = Vec::new();
        // whose tribes: it decides about nearly everything that follows
        if let all @ [_, _, ..] = s.all_rules() {
            let names = all.iter().map(|g| self.t(&format!("game-{}", tag(*g))).into()).collect();
            out.push(entry("tribes-of", "tribes-of", Value::Choice { names, at: all.iter().position(|g| *g == s.rules()).unwrap_or(0) }));
        }
        if s.campaign {
            // (as many as its campaign's page has)
            let levels = if matches!(s.rules(), GameId::S4 | GameId::Wl) { 3 } else { 2 };
            let names: Vec<_> = ["easy", "normal", "hard"][..levels].iter().map(|l| self.level_name(l).into()).collect();
            out.push(entry("level-of-mission", "difficulty", Value::Choice { at: usize::from(s.difficulty).min(names.len() - 1), names }));
        } else {
            if s.can_repeat() && (host || !s.repeat.is_once()) {
                // (a page of its own, which guests may look at, too)
                let times = format!("{} × {}", s.repeat.across, s.repeat.down);
                out.push(Entry { off: false, ..entry("repeat", "repeat", Value::Press(times.into())) });
            }
            if self.has_modes(s) {
                // (guests may read what they are about)
                out.push(Entry { off: false, ..entry("modes", "modes", Value::Press(self.modes_line(s).into())) });
            }
            // (a guest reads what the host calls it)
            let called = self.rules_name(&s.called);
            if host && self.world.preset_fixed.is_none() && !self.world.presets.is_empty() {
                let few = self.preset_pick();
                let mut names = few.names;
                // (to whoever has changed it here it is "My own", as on the page of presets)
                let called = called.filter(|_| wusel_options::working(&s.called.id).is_none());
                if let (Some(n), Some(name)) = (names.get_mut(few.at), called) {
                    *n = name.into();
                }
                out.push(Entry { leads: true, ..entry("rules-preset", "rules-word", Value::Choice { names, at: few.at }) });
            } else if let Some(name) = called.filter(|_| !host) {
                out.push(Entry { leads: true, ..entry("rules-preset", "rules-word", Value::Choice { names: vec![name.into()], at: 0 }) });
            }
            if let Some(wl) = &s.wl {
                let choice = |all: Vec<u8>, names: &[&str], what: &str, at: u8| Value::Choice {
                    at: all.iter().position(|n| *n == at).unwrap_or(0),
                    names: all.iter().map(|n| self.t(&format!("wl-{what}-{}", names[usize::from(*n)].replace('_', "-"))).into()).collect(),
                };
                out.push(entry("wl-goal", "wl-goal", choice(wl.goals(), &WL_GOALS, "goal", wl.goal)));
                if let Some(e) = out.last_mut() {
                    e.help = format!("{} {}", self.t(&format!("wl-goal-{}-help", wl.goal_name().replace('_', "-"))), e.help).into();
                }
                if wl.timed() {
                    out.push(entry("wl-minutes", "wl-minutes", Value::Slider { v: wl.minutes.into(), from: 10.0, to: 600.0, step: 10.0, unit: self.t("wl-minutes-unit").into() }));
                }
                out.push(entry("wl-start", "wl-start", choice(wl.starts(), &WL_STARTS, "start", wl.start)));
                if wl.can_be_peaceful() {
                    out.push(entry("wl-peaceful", "wl-peaceful", Value::Switch(wl.peaceful)));
                }
            } else {
                let names = ["goods-few", "goods-medium", "goods-many"].map(|k| self.t(k).into()).to_vec();
                out.push(entry("goods", "goods", Value::Choice { names, at: (s.goods.clamp(1, 3) - 1) as usize }));
            }
            // (the goal of a match belongs to the first things; its time only counts for some)
            out.extend(options(&|o| o.key == "goal" || o.key == "goal_time" && s.has_timed_goal()));
            if self.world.together() || self.world.people.len() > 1 {
                out.push(entry("shared", "shared", Value::Switch(s.shared)));
            }
        }
        // how people begin has a page of its own; here is only what is behind it
        let start = |o: &Opt| o.key.starts_with("start_") && (o.key != "start_kind" || s.campaign);
        out.extend(options(&|o| !start(o) && !matches!(o.key.as_str(), "repeat_map" | "goal" | "goal_time")));
        // whoever has room for one line only says what the value is about
        if !out.iter().any(|e| e.leads)
            && let Some(e) = out.iter_mut().find(|e| matches!(e.value, Value::Choice { .. }))
        {
            e.leads = true;
        }
        out
    }

    /// Peace at the beginning: nobody should have to open the rules to know.
    fn peace_at_first(&self, s: &Setup) -> Option<String> {
        let o = self.world.options.iter().find(|o| o.key == "peace_time" && !s.campaign && self.fits_game(o, tag(s.rules())))?;
        let value = |key: &str| s.options.iter().find(|v| v.0 == key).map_or(0, |v| v.1);
        let counts = value("peace_time") != 0 && value("peaceful") == 0;
        counts.then(|| format!("{}: {}", self.option_name(o), self.value_name(o, value("peace_time"))))
    }

    /// How this match is won if that is not the usual way: nobody should have to open the rules to know.
    pub(crate) fn other_goal(&self, s: &Setup) -> Option<String> {
        if s.campaign {
            return None;
        }
        if let Some(wl) = &s.wl {
            let name = self.t(&format!("wl-goal-{}", wl.goal_name().replace('_', "-")));
            return (Some(&wl.goal) != wl.goals().first()).then(|| format!("{}: {name}", self.t("wl-goal")));
        }
        let o = self.world.options.iter().find(|o| o.key == "goal" && self.fits_game(o, tag(s.map.game)))?;
        let value = s.options.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1);
        (value != 0).then(|| format!("{}: {}", self.option_name(o), self.value_name(o, value)))
    }

    /// Whoever comes to a match with others should know before it begins that its rules allow cheats.
    fn with_cheats(&self) -> bool {
        let agreed = |s: &Setup| s.options.iter().any(|v| v.0 == "cheats" && v.1 != 0);
        self.world.setup.as_ref().is_some_and(agreed)
    }

    pub(crate) fn free(&self) -> Page {
        let w = &self.world;
        let title = self.t(if w.setup.as_ref().is_some_and(|s| s.campaign) { "free-mission" } else { "free" });
        let mut p = Page::new("free", "free", &title);
        if let Some(s) = &w.setup {
            p = p.with("people", Body::People(self.free_table(s)));
        } else {
            let text = self.at.free.failed.clone().unwrap_or_else(|| self.t("map-reading"));
            p = p.with("story", Body::Story { title: self.t("free").into(), text: plain(&text).into(), pic: None });
        }
        p = p.with("map", Body::Items(Items::new("free-map", vec![self.map_item()])));
        // the button is always there and says what is in the way
        let way = self.in_the_way();
        let hint = way.clone().or_else(|| self.too_large(w.setup.as_ref()?)).unwrap_or_default();
        let begin = if w.host() {
            // (a press is enough, however many are there: nobody can start before the others are ready)
            Item { note: hint.into(), ..self.main("begin", "begin", Some(Sign::Flag)) }
        } else if let Some(n) = self.release_here() {
            self.release_button("other-release", n, "join")
        } else {
            let ready = w.setup.as_ref().is_some_and(|s| s.people.iter().filter(|p| p.machine == w.machine).all(|p| p.ready));
            // (a field that is green or red, as in the original: it says how it is, and a press turns it)
            let item = self.main("begin", if ready { "is-ready" } else { "ready-ask" }, Some(if ready { Sign::Ready } else { Sign::Unready }));
            // (what is in the way is the host's business)
            Item { note: if way.is_none() { hint.into() } else { Default::default() }, ..item }
        };
        p = p.with("act", Body::Items(Items::new("free-act", vec![begin])));
        if let Some(s) = &w.setup {
            p = p.with("rules", Body::Options(self.free_rules(s).into())).opening("rules-preset");
        }
        if let Some(pick) = self.strength_pick() {
            p = p.with("level", Body::Pick(pick));
        }
        let doors = self.door_names();
        if w.host() && doors.len() > 1 {
            let at = doors.iter().position(|d| d.0 == w.lobby.door).unwrap_or(0);
            p = p.with("open", Body::Pick(self.pick("open", "door", doors.into_iter().map(|d| d.1).collect(), at)));
        }
        if w.together() {
            let copy = |name: &str, text: &str| Item { note: self.t("press-to-copy").into(), rank: Rank::Small, ..Item::new(self.id(name), text) };
            let mut door = Vec::new();
            if let Some(c) = &w.lobby.code {
                door.push(copy("code", &self.tw("room-code", &[("code", c)])));
            }
            if let Some(a) = &w.lobby.address {
                door.push(copy("address", &self.tw("room-address", &[("address", a)])));
            }
            if !door.is_empty() {
                p = p.with("door", self.small_items("free-door", door));
            }
            let lines: Vec<String> = w.lobby.chat.iter().map(|(n, l)| format!("*{}:* {}", plain(n), plain(l))).collect();
            let text = if lines.is_empty() { plain(&self.t("chat-empty")) } else { lines[lines.len().saturating_sub(50)..].join("\n") };
            p = p.with("chat", Body::Story { title: self.t("chat").into(), text: text.into(), pic: None });
            if w.lobby.may_chat {
                p = p.with("say", self.search("say", &self.at.free.say, "chat-hint"));
            }
        }
        let state = self.state(&w.lobby.state, "room-opening").filter(|_| w.together());
        let again = if self.at.free.recalled { self.t("plan-last") } else { String::new() };
        let modes = w.setup.as_ref().filter(|s| s.scripted()).map(|s| format!("{}: {}", self.t("modes"), self.modes_line(s)));
        let goal = modes.or_else(|| self.other_goal(w.setup.as_ref()?)).unwrap_or_default();
        let peace = w.setup.as_ref().and_then(|s| self.peace_at_first(s)).unwrap_or_default();
        let rules = self.host_chooses().unwrap_or_else(|| Menu::line(&[&again, &goal, &peace]));
        let cheats = if w.together() && self.with_cheats() { self.t("with-cheats") } else { String::new() };
        let note = state.unwrap_or_else(|| Menu::line(&[&rules, &cheats]));
        if !note.is_empty() {
            p = p.note(&note);
        }
        let mut more = Vec::new();
        if self.all_open() {
            if w.setup.as_ref().is_some_and(|s| !s.free_places().is_empty()) {
                more.push(self.small("fill", "all-fill", Some(Sign::Plus)));
            }
            more.push(self.small("everybody", "all-places", Some(Sign::Computer)));
        }
        if self.starts_open() {
            more.push(self.small("starts", "starts", Some(Sign::Flag)));
        }
        if w.host() && w.can.generator {
            more.push(self.small("generator", "generator", Some(Sign::Dice)));
        }
        if w.can.people > 1 {
            more.push(self.small("people", "people-here", Some(Sign::Person)));
        }
        if !w.together() {
            // (guests would see what somebody tries)
            if way.is_none() && w.setup.as_ref().is_some_and(|s| !s.campaign) {
                more.push(self.small("simulate", "simulate", Some(Sign::Layers)));
            }
            more.push(self.small("duel", "duel", None));
        }
        if !w.together() && (w.can.lan || w.can.public || w.can.code) {
            more.push(self.small("online", "join-others", Some(Sign::Globe)));
        }
        if w.together() && w.host() {
            more.extend(self.offer());
        }
        if self.at.free.recalled {
            more.push(self.small("clean", "plan-clean", Some(Sign::Plus)));
        }
        if w.host() && !w.setup.as_ref().is_some_and(|s| s.campaign) {
            more.push(self.small("plans", "plans", Some(Sign::Star)));
        }
        p.with("more", self.small_items("free-more", more))
            .with("help", Body::Explain(2))
            .first("begin")
            .hint(Action::Confirm, &self.t("hint-choose"))
            .hint(Action::Extra, &self.t(if w.host() { "begin" } else { "ready" }))
    }

    pub(crate) fn on_free(&mut self, ui: &mut Ui, e: &Event, name: &str, seat: usize) {
        let host = self.world.host();
        match (&e.what, name) {
            (What::Press, "begin") if host => self.begin(ui),
            (What::Press, "simulate") if !self.world.together() => {
                self.begin(ui);
                if let Some(Out::Start(s)) = self.out.last().cloned() {
                    self.out.pop();
                    self.out(Out::Simulate(s));
                }
            }
            (What::Press, "begin") => {
                let me = self.world.machine;
                let own: Vec<_> = self.world.setup.iter().flat_map(|s| s.people.iter().filter(|p| p.machine == me).map(|p| (p.local, p.ready))).collect();
                let on = !own.iter().all(|p| p.1);
                for (local, _) in own {
                    self.wish(Wish::Ready { local, on });
                }
            }
            (What::Press, "clean") if host => self.recall(None, false),
            (What::Press, "plans") if host => self.show_plans(ui, false),
            (What::Press, "maps") if host => {
                self.at.maps.for_editor = false;
                self.open(ui, "maps");
            }
            (What::Press, "other-release") => {
                if let Some(n) = self.release_here().cloned() {
                    self.to_release(ui, &n, Errand::Lobby);
                }
            }
            (What::Press, "code" | "address") => {
                let l = &self.world.lobby;
                if let Some(text) = if name == "code" { l.code.clone() } else { l.address.clone() } {
                    self.copy(ui, text);
                }
            }
            (What::Choose(n), "open") => {
                if let Some(door) = self.door_names().get(*n).map(|d| d.0) {
                    self.set_door(door);
                }
            }
            (What::Choose(n), "computers") if host => self.choose_strength(*n),
            (What::Press, "fill") if host => self.fill_all(),
            (What::Text(t), "say") => self.at.free.say = t.clone(),
            (What::Done, "say") => {
                let line = std::mem::take(&mut self.at.free.say);
                if !line.trim().is_empty() {
                    self.out(Out::Say(line.trim().into()));
                }
            }
            (What::Undone, "say") => self.at.free.say.clear(),
            (What::Press, "everybody") if host => self.over(ui, None, Place::Center, Over::Everybody),
            (What::Press, _) if name.starts_with("who:") => {
                if let Ok(n) = name[4..].parse() {
                    self.over(ui, None, Place::At(e.id), Over::Seat(n));
                }
            }
            (What::Press, _) if name.starts_with("tribe:") || name.starts_with("team:") => {
                self.over(ui, Some(seat), Place::At(e.id), Over::Choose(name.into(), seat));
            }
            (What::Choose(n), "rules-preset") => self.step_preset(*n),
            (What::Press, "rules-preset") => self.choose_preset(ui, false),
            (What::Choose(n), "tribes-of") => self.play_with(ui, *n),
            (What::Choose(n), "goods") => {
                self.at.free.goods.chosen = true;
                self.change(|s| s.goods = *n as u8 + 1);
            }
            (What::Choose(n), "wl-goal") => self.change_wl(|w| w.goal = w.goals().get(*n).copied().unwrap_or(w.goal)),
            (What::Choose(n), "wl-start") => self.change_wl(|w| w.start = w.starts().get(*n).copied().unwrap_or(w.start)),
            (What::Slide(v), "wl-minutes") => self.change_wl(|w| w.minutes = v.round().clamp(0.0, 6000.0) as u16),
            (What::Switch(on), "wl-peaceful") => self.change_wl(|w| w.peaceful = *on),
            (What::Choose(n), "level-of-mission") => self.change(|s| s.difficulty = *n as u8),
            (What::Switch(on), "shared") => self.change(|s| s.set_shared(*on)),
            (w, _) if name.starts_with("opt:") => self.option_of_match(&name[4..], w),
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// The tribes of another game on this map, with their own rules: all of them.
    fn play_with(&mut self, ui: &mut Ui, choice: usize) {
        let Some(game) = self.world.setup.as_ref().and_then(|s| s.all_rules().get(choice).copied()) else { return };
        if !self.world.installed(tag(game)) {
            let name = self.t(&format!("game-{}", tag(game)));
            let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &name)]), self.t("files-how"));
            return self.no_files(ui, &name, text, tag(game));
        }
        let wishes = self.at.free.wl;
        self.change(|s| {
            s.set_rules(game);
            if let (Some(map), Some(wishes)) = (s.wl, wishes) {
                s.wl = Some(wishes.on(map));
            }
        });
    }

    fn change_wl(&mut self, f: impl Fn(&mut WlGame)) {
        self.change(|s| {
            if let Some(w) = &mut s.wl {
                f(w);
                *w = w.fitting();
            }
        });
        // (kept while maps of other games are looked at)
        self.at.free.wl = self.world.setup.as_ref().and_then(|s| s.wl);
    }

    pub(crate) fn begin(&mut self, ui: &mut Ui) {
        if let Some(why) = self.in_the_way() {
            return ui.notify(&why, 4.0);
        }
        let random = self.chance();
        let Some(mut s) = self.world.setup.clone() else { return };
        let common = s.common_games();
        let mut choices: Vec<Tribe> = s.players().iter().flat_map(|n| s.tribes(*n)).filter(|t| common.contains(&t.game)).collect();
        choices.sort();
        choices.dedup();
        s.draw_tribes(&choices, random);
        // (as it was arranged: chance decides anew the next time)
        if let Some(p) = self.plan_now() {
            self.world.memory.last = Some(p);
            (self.at.free.recalled, self.touched) = (false, true);
        }
        self.out(Out::Start(Box::new(s)));
    }

    pub(crate) fn copy(&mut self, ui: &mut Ui, text: String) {
        self.out(Out::Copy(text));
        ui.notify(&self.t("copied"), 2.5);
    }
}

/// Where the map of a [`Plan`] is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Where {
    At(PathBuf),
    /// It is a random one, and has to be made.
    Made(Recipe),
    #[default]
    Nowhere,
}
