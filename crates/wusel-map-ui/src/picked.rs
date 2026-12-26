// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody has chosen on the land without any tool: a building, a settler, the start of a
//! player or just a place, with its values to change. And where a building can stand.

use crate::{
    acts::Do,
    desk::{Desk, Doing},
    hand::{Areas, Kit, PILE, areas, resource_key},
    look,
    marks::{Pencil, outline},
    pages::Sheet,
};
use std::{rc::Rc, sync::Arc};
use wusel_input::feel;
use wusel_map::{
    brush::{Brush, Edge},
    doc::{Layer, Resource, Thing, ThingKind, blocked},
    grid::hex,
    houses::{self, Houses, Obstacle, Wish},
    tools::{Amount, Tool, height_limits, most},
};
use wusel_ui::{
    node::Sign,
    page::*,
};

/// Two presses with less time between them, in seconds, are one.
const AGAIN: f64 = 0.4;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Picked {
    /// With its number, and how it was when somebody looked last: undo may put it elsewhere in
    /// the list.
    Thing(usize, Thing),
    /// Of a player, from 0.
    Start(usize),
    Spot(usize),
}

/// Where the building in the hand would stand, and whether it can.
pub(crate) struct Site {
    /// The place, the state of the map, name and owner of the building, and which one it is if it
    /// only moves.
    key: (usize, u64, String, u8, Option<usize>),
    pub floor: Vec<usize>,
    /// The same on the other sides of a symmetry.
    pub others: Vec<usize>,
    pub door: Option<usize>,
    /// The edge of the land it would bring.
    pub land: Vec<usize>,
    pub owner: u8,
    pub done: Result<(), Obstacle>,
}

/// These swim; everybody else walks.
const SHIPS: [&str; 5] = ["s4:warship", "s4:ferry", "s4:transportship", "s3:cargo_ship", "s3:ferry"];
/// Seconds in which the next value of the same slider takes the place of the one before.
const PULL: f64 = 1.5;

/// For texts: `map-no-place-<key>`.
pub(crate) fn obstacle_key(o: Obstacle) -> &'static str {
    match o {
        Obstacle::Edge => "edge",
        Obstacle::Tribe => "tribe",
        Obstacle::Shore => "shore",
        Obstacle::Mountain => "mountain",
        Obstacle::Ground => "ground",
        Obstacle::Taken => "taken",
        Obstacle::Grown => "grown",
        Obstacle::Nobody => "nobody",
        Obstacle::Foreign => "foreign",
        Obstacle::Steep => "steep",
    }
}

impl Desk {
    /// The rules for buildings, if they are at hand for this game.
    pub(crate) fn rules(&self) -> Option<Arc<dyn Houses>> {
        self.houses.clone().filter(|h| h.knows(self.ed.doc().ground()))
    }

    /// Another number for every state of every map that was open.
    pub(crate) fn map_state(&self) -> u64 {
        (self.maps as u64) << 40 ^ self.ed.state()
    }

    /// The thing somebody means who presses there.
    pub(crate) fn thing_under(&self, at: usize) -> Option<usize> {
        self.thing_of(at, None)
    }

    /// The same of a kind.
    pub(crate) fn thing_of(&self, at: usize, kind: Option<ThingKind>) -> Option<usize> {
        let (doc, g, rules) = (self.ed.doc(), *self.ed.grid(), self.rules());
        let meant = |t: &Thing| kind.map_or(t.kind != ThingKind::Animal, |k| t.kind == k);
        let all = |reach: i32| {
            let near = doc.things().iter().enumerate().filter(|t| meant(t.1));
            near.filter_map(move |(n, t)| Some((g.distance(at, g.index(t.x, t.y)?), n, t))).filter(move |t| t.0 <= reach)
        };
        let small = |reach: i32| all(reach).filter(|t| t.2.kind != ThingKind::Building).map(|t| (t.0, t.1)).min().map(|t| t.1);
        let house = |i: usize| {
            let has = |t: &Thing| match &rules {
                Some(r) => houses::floor_of(doc, &**r, t).contains(&i),
                None => g.index(t.x, t.y).is_some_and(|j| g.distance(i, j) <= 2),
            };
            all(20).find(|t| t.2.kind == ThingKind::Building && has(t.2)).map(|t| t.1)
        };
        // walls hide the land behind them
        let rows = if self.canvas.has_pictures() { 5 } else { 0 };
        let behind = || (1..=rows).filter_map(|k| g.at(g.hex(at) + hex(k / 2, k))).find_map(&house);
        small(0).or_else(|| house(at)).or_else(|| small(1)).or_else(behind)
    }

    /// All that somebody can mean who presses there: things, the start of a player, and at last
    /// the place itself.
    fn all_under(&self, at: usize) -> Vec<Picked> {
        let (doc, g) = (self.ed.doc(), *self.ed.grid());
        let place = |t: &Thing| g.index(t.x, t.y);
        let first = self.thing_under(at);
        let here = first.and_then(|n| place(&doc.things()[n])).unwrap_or(at);
        let same = doc.things().iter().enumerate().filter(|(_, t)| t.kind != ThingKind::Animal && place(t).is_some_and(|i| i == at || i == here));
        let mut all: Vec<usize> = Vec::new();
        for n in first.into_iter().chain(same.map(|t| t.0)).chain(self.thing_of(at, Some(ThingKind::Building))) {
            if !all.contains(&n) {
                all.push(n);
            }
        }
        let things = all.into_iter().map(|n| Picked::Thing(n, doc.things()[n].clone()));
        things.chain(self.start_near(at, 2).map(Picked::Start)).chain([Picked::Spot(at)]).collect()
    }

    /// Chooses what is there. Pressed again: what else is there, one after the other.
    pub(crate) fn choose_at(&mut self, at: usize) {
        let mut all = self.all_under(at);
        let now = all.iter().position(|p| self.is_the_picked(p));
        // (a double click means one thing)
        let next = usize::from(self.now - self.picked_at > AGAIN);
        self.picked = Some(all.swap_remove(now.map_or(0, |n| (n + next) % all.len())));
        self.picked_at = self.now;
        self.selection.clear();
        self.tuned = None;
        if self.small() {
            self.drawer = Some(crate::desk::Drawer::Settings);
        }
        self.panel = true;
        self.fresh = true;
    }

    /// Whether what is chosen is what somebody means who presses there.
    pub(crate) fn is_picked(&self, at: usize) -> bool {
        matches!(self.picked, Some(Picked::Thing(..) | Picked::Start(_))) && self.all_under(at).iter().any(|p| self.is_the_picked(p))
    }

    fn is_the_picked(&self, other: &Picked) -> bool {
        match (&self.picked, other) {
            (Some(Picked::Thing(n, _)), Picked::Thing(m, _)) => n == m,
            (Some(p), _) => p == other,
            (None, _) => false,
        }
    }

    /// The map has changed: where the chosen thing is now.
    pub(crate) fn refind(&mut self) {
        let doc = self.ed.doc();
        self.picked = match self.picked.take() {
            Some(Picked::Thing(n, t)) => {
                let all = doc.things();
                let near = |x: &Thing| (x.kind, x.x, x.y) == (t.kind, t.x, t.y);
                let like = |x: &Thing| (x.kind, x.name) == (t.kind, t.name);
                let here = all.get(n).filter(|x| near(x)).map(|_| n);
                let found = here.or_else(|| all.iter().position(|x| *x == t)).or_else(|| all.iter().position(near));
                // (taken back to where it stood before)
                let found = found.or_else(|| all.get(n).filter(|x| like(x)).map(|_| n));
                found.map(|n| Picked::Thing(n, all[n].clone()))
            }
            Some(Picked::Start(p)) => doc.info().players.get(p).filter(|p| p.start.is_some()).map(|_| Picked::Start(p)),
            Some(Picked::Spot(at)) => (at < doc.cells()).then_some(Picked::Spot(at)),
            None => None,
        };
        self.carry &= matches!(self.picked, Some(Picked::Thing(..) | Picked::Start(_)));
    }

    // ---- values ----

    /// The next value of a slider somebody pulls: one step to take back, not twenty.
    fn pulled(&mut self, key: &str, change: impl FnOnce(&mut Desk)) {
        if let Some((old, state, at)) = self.tuned.take()
            && *old == *key
            && state == self.ed.state()
            && self.now - at < PULL
        {
            self.ed.undo();
        }
        let before = self.ed.state();
        change(self);
        if self.ed.state() != before {
            self.tuned = Some((key.into(), self.ed.state(), self.now));
        }
    }

    /// Other values for the chosen thing; land and all follow.
    fn put(&mut self, n: usize, new: Thing) {
        match self.rules() {
            Some(h) if new.kind == ThingKind::Building => self.ed.settle(&*h, n, new),
            _ => {
                self.ed.begin("change");
                self.ed.set_thing(n, new);
                self.ed.commit();
            }
        }
        // (a temple of another tribe is another thing of the map)
        self.picked = self.ed.doc().things().get(n).map(|t| Picked::Thing(n, t.clone()));
    }

    /// Changes one point as a tool would.
    fn touch_up(&mut self, tool: &Tool, at: usize) {
        let seed = self.seed();
        let brush = Brush { radius: 0, edge: Edge::Sharp, density: 100, ..Brush::default() };
        self.ed.begin(tool.label());
        let done = self.ed.stroke(tool, &brush, at, at, seed);
        self.ed.commit();
        self.worked(done);
    }

    /// A new value for what is chosen.
    pub(crate) fn set_its(&mut self, key: &'static str, v: f32) {
        let n = v.round().max(0.0) as i32;
        let picked = self.picked.clone();
        self.pulled(key, |d| match picked {
            Some(Picked::Thing(i, t)) => match key {
                // (the list begins with nobody as long as the thing is nobody's)
                "owner" if t.owner == 0 && n == 0 => {}
                "owner" => d.put(i, Thing { owner: n as u8 + u8::from(t.owner > 0), ..t }),
                "count" => d.put(i, Thing { amount: n.clamp(1, PILE) as u8, ..t }),
                _ => {}
            },
            Some(Picked::Spot(at)) => {
                let doc = d.ed.doc();
                let game = doc.ground();
                let all = d.resources_at(at);
                let there = Resource::read(doc.get(Layer::Resource, at)).filter(|r| r.1 > 0);
                let tool = match key {
                    "its-height" => Tool::Level(n),
                    "its-resource" => match all.get((n - 1).max(0) as usize).filter(|_| n > 0) {
                        Some(r) => Tool::Resource(Some(*r), Amount::Set(there.map_or(most(game, *r) / 2, |t| i32::from(t.1)).clamp(1, most(game, *r)))),
                        None => Tool::Resource(None, Amount::Set(0)),
                    },
                    "its-amount" => match there {
                        Some((r, _)) => Tool::Resource(Some(r), Amount::Set(n.clamp(1, most(game, r)))),
                        None => return,
                    },
                    "its-land" => Tool::Owner(n as u8),
                    "its-dark" => Tool::Dark(n > 0),
                    "its-harbour" => Tool::Harbour(n > 0),
                    "its-animal" => Tool::Animal(n as u8),
                    _ => return,
                };
                d.touch_up(&tool, at);
            }
            _ => {}
        });
        self.fresh = true;
    }

    /// What can lie in the ground at a place, and what does.
    fn resources_at(&self, at: usize) -> Vec<Resource> {
        let there = self.ed.doc().resource(at).map(|r| r.0);
        look::resources(self.ed.doc().ground()).iter().copied().filter(|r| there == Some(*r) || self.ed.resource_fits(at, *r)).collect()
    }

    /// So many soldiers of a kind, by its number in the list of all, for the chosen guard house.
    pub(crate) fn set_men(&mut self, kind: usize, v: f32) {
        let (Some(Picked::Thing(i, t)), Some(h)) = (self.picked.clone(), self.rules()) else { return };
        let Some(plan) = houses::plan_of(self.ed.doc(), &*h, &t) else { return };
        let all = houses::soldiers(self.ed.doc().ground());
        let Some((_, bows)) = all.get(kind).cloned() else { return };
        let room = if bows { plan.places.1 } else { plan.places.0 };
        self.pulled(&format!("men {kind}"), |d| {
            // (as they were before somebody began to pull)
            let mut men = d.ed.doc().things().get(i).map_or_else(Vec::new, |t| d.men_of(t));
            let Some(old) = men.get(kind).copied() else { return };
            men[kind] = (v.round().max(0.0) as u8).min(room);
            // whoever has no room left makes place for the new ones
            let same: u8 = men.iter().zip(&all).filter(|m| m.1.1 == bows).map(|m| *m.0).sum();
            let mut over = if men[kind] > old { same.saturating_sub(room) } else { 0 };
            for (_, m) in men.iter_mut().enumerate().filter(|(n, _)| *n != kind && all[*n].1 == bows) {
                let gone = over.min(*m);
                *m -= gone;
                over -= gone;
            }
            if men.iter().all(|m| *m == 0) {
                men[kind] = 1;
                d.tell("map-one-soldier");
            }
            d.ed.begin("change");
            let named = all.iter().zip(&men).filter(|m| *m.1 > 0).filter_map(|(k, m)| Some((d.ed.name(&k.0).ok()?, *m))).collect();
            d.put(i, Thing { garrison: named, amount: 1, ..t });
            d.ed.commit();
        });
        self.fresh = true;
    }

    /// How many of each kind of soldiers are in a building.
    fn men_of(&self, t: &Thing) -> Vec<u8> {
        let doc = self.ed.doc();
        let of = |name: &str| t.garrison.iter().filter(|g| doc.names().get(g.0) == name).map(|g| g.1).sum();
        houses::soldiers(doc.ground()).iter().map(|k| of(&k.0)).collect()
    }

    // ---- moving, one more, away ----

    /// The chosen thing goes there, if it can be there.
    pub(crate) fn move_to(&mut self, at: usize) {
        match self.picked.clone() {
            Some(Picked::Thing(n, t)) => {
                let name = self.ed.doc().names().get(t.name).to_string();
                match self.rules() {
                    Some(h) if t.kind == ThingKind::Building => {
                        let wish = Wish { name: houses::family(&name), owner: t.owner, at, instead: Some(n) };
                        if let Err(why) = self.ed.build(&*h, self.map_state(), &wish, &t) {
                            return self.no_place(why);
                        }
                        self.picked = self.ed.doc().things().get(n).map(|t| Picked::Thing(n, t.clone()));
                    }
                    _ => {
                        if let Err(why) = self.can_be(&name, at) {
                            return self.refused(why);
                        }
                        let (x, y) = self.ed.grid().xy(at);
                        let new = Thing { x, y, ..t };
                        self.ed.begin("move");
                        self.ed.set_thing(n, new.clone());
                        self.ed.commit();
                        self.picked = Some(Picked::Thing(n, new));
                    }
                }
                self.rumble(feel::DONE);
            }
            Some(Picked::Start(p)) => self.put_start(p, at),
            _ => return,
        }
        self.carry = false;
        self.fresh = true;
    }

    /// Whether a settler, a pile of goods or a ship can be there; if not, a text that says why.
    pub(crate) fn can_be(&self, name: &str, at: usize) -> Result<(), &'static str> {
        let doc = self.ed.doc();
        match (SHIPS.contains(&name), doc.is_water(at)) {
            (true, false) => Err("map-no-place-land"),
            (false, true) => Err("map-no-place-water"),
            (false, false) if doc.get(Layer::Blocked, at) & blocked::WALK != 0 => Err("map-no-place-taken"),
            _ => Ok(()),
        }
    }

    pub(crate) fn no_place(&mut self, why: Obstacle) {
        self.refused(&format!("map-no-place-{}", obstacle_key(why)));
    }

    pub(crate) fn refused(&mut self, key: &str) {
        self.tell(key);
        self.rumble(feel::REFUSED);
    }

    /// Takes the chosen thing off the map.
    pub(crate) fn take_away(&mut self) {
        match self.picked.take() {
            Some(Picked::Thing(n, t)) => match self.rules() {
                Some(h) if t.kind == ThingKind::Building => self.ed.pull_down(&*h, n),
                _ => {
                    self.ed.begin("remove");
                    self.ed.remove_thing(n);
                    self.ed.commit();
                }
            },
            Some(Picked::Start(p)) => self.ed.edit_info("start", |i| {
                if let Some(p) = i.players.get_mut(p) {
                    p.start = None;
                }
            }),
            Some(Picked::Spot(at)) => {
                self.ed.clear(self.rules().as_deref(), &[at]);
                self.picked = Some(Picked::Spot(at));
            }
            None => {}
        }
        self.carry = false;
        self.fresh = true;
    }

    /// Takes one like the chosen thing into the hand: a tool for more of the same.
    pub(crate) fn one_more(&mut self) {
        let Some(p) = self.picked.clone() else { return };
        self.carry = false;
        match p {
            Picked::Thing(_, t) => {
                let doc = self.ed.doc();
                let name = houses::family(doc.names().get(t.name)).to_string();
                let men = t.garrison.iter().map(|g| (doc.names().get(g.0).to_string(), g.1)).collect::<Vec<_>>();
                self.choose_kit(Kit::Things);
                self.hand.kind = look::KINDS.iter().position(|k| k.0 == t.kind).unwrap_or(0);
                if t.kind != ThingKind::Goods {
                    self.hand.owner = t.owner;
                }
                self.hand.count = t.amount.clamp(1, PILE as u8);
                self.run(Do::Thing(name));
                self.hand.men = (!men.is_empty()).then_some(men);
            }
            Picked::Start(p) => {
                self.choose_kit(Kit::Starts);
                self.hand.player = p;
            }
            Picked::Spot(at) => self.pick_at(at),
        }
    }

    // ---- where a building can stand ----

    /// Looks whether the building in the hand, or the one that moves, can stand under the pointer.
    pub(crate) fn look_for_site(&mut self) {
        let pulled = matches!(self.doing, Doing::Carry(_));
        let wish = match &self.picked {
            _ if !self.sheets.is_empty() || self.wheel.is_some() || self.pasting || self.erasing => None,
            Some(Picked::Thing(n, t)) if self.carry || pulled => {
                let name = houses::family(self.ed.doc().names().get(t.name));
                (t.kind == ThingKind::Building).then(|| (name.to_string(), t.owner, Some(*n)))
            }
            _ if self.hand.kit == Kit::Things && self.hand.thing_kind() == ThingKind::Building => {
                Some((self.hand.things[self.hand.kind.min(3)].clone(), self.hand.master(), None))
            }
            _ => None,
        };
        let at = if pulled { self.sight().point(self.pointer) } else { self.under() };
        let (Some(at), Some((name, owner, instead)), Some(h)) = (at, wish, self.rules()) else {
            self.fresh |= self.site.take().is_some();
            return;
        };
        let key = (at, self.map_state(), name, owner, instead);
        if self.site.as_ref().is_some_and(|s| s.key == key) {
            return;
        }
        let found = self.ed.house_for(&*h, key.1, &Wish { name: &key.2, owner, at, instead });
        let shown = found.clone().unwrap_or_else(|_| houses::turned(&key.2).swap_remove(0));
        let done = found.map(|_| ());
        let (doc, g) = (self.ed.doc(), *self.ed.grid());
        let plan = houses::tribes(doc, owner).into_iter().find_map(|t| h.plan(doc.ground(), t, &shown));
        let floor = |at: usize| plan.iter().flat_map(|p| &p.floor).filter_map(|d| g.at(g.hex(at) + *d)).collect::<Vec<_>>();
        let twins = if instead.is_some() { Vec::new() } else { self.ed.images().of(&g, at) };
        let site = Site {
            floor: floor(at),
            others: twins.into_iter().skip(1).flat_map(|t| floor(t.0)).collect(),
            door: plan.as_ref().and_then(|p| g.at(g.hex(at) + p.door)),
            land: plan.as_ref().map_or_else(Vec::new, |p| outline(&g, &p.land, at)),
            owner,
            done,
            key,
        };
        // the line below says why not
        self.fresh |= self.site.as_ref().map(|s| s.done) != Some(site.done);
        self.site = Some(site);
    }

    /// What is chosen, on the land: the ground of a building, a ring around everything else.
    pub(crate) fn mark_picked(&self, p: &mut Pencil) {
        let g = *self.ed.grid();
        let at = match &self.picked {
            Some(Picked::Thing(_, t)) => {
                let rules = self.rules().filter(|_| t.kind == ThingKind::Building);
                if let Some(h) = rules {
                    p.cells(&houses::floor_of(self.ed.doc(), &*h, t), [255, 255, 255, 110]);
                    return;
                }
                g.index(t.x, t.y)
            }
            Some(Picked::Start(n)) => self.ed.doc().info().players.get(*n).and_then(|p| p.start).and_then(|(x, y)| g.index(x, y)),
            Some(Picked::Spot(at)) => Some(*at),
            None => None,
        };
        if let Some(i) = at {
            p.ring(p.sight.screen(p.sight.copy(i)), p.thin * 9.0);
        }
    }

    // ---- its page ----

    /// The panel with everything about what is chosen.
    pub(crate) fn picked_panel(&mut self, mut p: Page) -> Page {
        let Some(picked) = self.picked.clone() else { return p };
        let game = self.ed.doc().ground();
        let players = self.ed.doc().info().players.len();
        let slider = |v: i32, from: i32, to: i32| Value::Slider { v: v as f32, from: from as f32, to: to as f32, step: 1.0, unit: " ".into() };
        let (mut lines, mut acts) = (Vec::new(), Vec::new());
        let place;
        match &picked {
            Picked::Thing(_, t) => {
                let name = houses::family(self.ed.doc().names().get(t.name)).to_string();
                p.title = self.words.name(&name).into();
                place = Some((t.x, t.y));
                if t.kind == ThingKind::Goods {
                    lines.push(self.entry("count", Do::Its("count"), slider(t.amount.into(), 1, PILE)));
                } else {
                    // (a thing of nobody can only be given to somebody)
                    let nobody = (t.owner == 0).then(|| self.words.say("map-nobody").into());
                    let all = (1..=players.max(t.owner.into()) as u8).map(|o| self.player_name(o).into());
                    let (names, at) = (nobody.into_iter().chain(all).collect(), usize::from(t.owner.max(1)) - 1);
                    lines.push(self.entry("owner", Do::Its("owner"), Value::Choice { names, at }));
                }
                let plan = self.rules().filter(|_| t.kind == ThingKind::Building).and_then(|h| houses::plan_of(self.ed.doc(), &*h, t));
                if let Some(plan) = plan.filter(|p| p.places != (0, 0)) {
                    lines.push(self.head("soldiers"));
                    let men = self.men_of(t);
                    for (n, ((name, bows), v)) in houses::soldiers(game).into_iter().zip(men).enumerate() {
                        let most = if bows { plan.places.1 } else { plan.places.0 };
                        if most == 0 {
                            continue;
                        }
                        let id = self.does(&format!("men:{n}"), Do::Men(n));
                        let help = self.words.say("map-soldiers-help");
                        lines.push(Entry::new(id, &self.words.name(&name), &help, slider(v.into(), 0, most.into())));
                    }
                }
                for (key, sign, d) in [("move-it", Sign::Move, Do::Carry), ("another", Sign::Plus, Do::Another), ("take-off", Sign::Delete, Do::TakeAway)] {
                    acts.push(self.item(key, Some(sign), d));
                }
            }
            Picked::Start(n) => {
                p.title = self.player_name(*n as u8 + 1).into();
                let info = self.ed.doc().info();
                place = info.players.get(*n).and_then(|p| p.start);
                let tribe = info.players.get(*n).map(|p| p.tribe.clone()).unwrap_or_default();
                let tribe = if tribe.is_empty() { self.words.say("map-tribe-any") } else { self.words.name(&tribe) };
                lines.push(self.entry("tribe", Do::Tribe(*n), Value::Press(tribe.into())));
                for (key, sign, d) in [("move-it", Sign::Move, Do::Carry), ("take-off", Sign::Delete, Do::TakeAway)] {
                    acts.push(self.item(key, Some(sign), d));
                }
                acts.push(self.item("all-players", Some(Sign::Flag), Do::Tab(crate::pages::PLAYERS)));
            }
            Picked::Spot(at) => {
                let at = *at;
                p.title = self.words.say("map-this-place").into();
                place = Some(self.ed.grid().xy(at));
                lines.append(&mut self.spot_lines(at));
                acts.push(self.item("another", Some(Sign::Plus), Do::Another));
                acts.push(self.item("empty-it", Some(Sign::Delete), Do::TakeAway));
            }
        }
        if let Some((x, y)) = place {
            p.note = format!("{x}, {y}").into();
        }
        p.with("set", Body::Options(lines.into())).with("act", Body::Items(Items::new("acts", acts)))
    }

    /// What there is at a place, each to be changed.
    fn spot_lines(&mut self, at: usize) -> Vec<Entry> {
        let doc = self.ed.doc();
        let (game, height) = (doc.ground(), i32::from(doc.get(Layer::Height, at)));
        let (object, owner, dark) = (doc.object(at).to_string(), doc.get(Layer::Owner, at), doc.get(Layer::Dark, at) != 0);
        let meant = look::meant(game, doc.get(Layer::Ground, at));
        let ground = look::grounds(doc).into_iter().find(|g| g.id == meant).map(|g| self.words.name(&g.name)).unwrap_or_default();
        let resource = Resource::read(doc.get(Layer::Resource, at)).filter(|r| r.1 > 0);
        let (harbour, animal) = (doc.get(Layer::Harbour, at) != 0, usize::from(doc.get(Layer::Animal, at)));
        let players = doc.info().players.len();
        let slider = |v: i32, from: i32, to: i32| Value::Slider { v: v as f32, from: from as f32, to: to as f32, step: 1.0, unit: " ".into() };

        let mut lines = vec![self.entry("its-ground", Do::There(false), Value::Press(ground.into()))];
        lines.push(self.entry("its-height", Do::Its("its-height"), slider(height, 0, height_limits(game).top)));
        let grows = if object.is_empty() { self.words.say("map-nothing-there") } else { self.words.name(&look::stem(&object)) };
        lines.push(self.entry("its-object", Do::There(true), Value::Press(grows.into())));
        let all = self.resources_at(at);
        if !all.is_empty() {
            let mut names: Vec<Rc<str>> = vec![self.words.say("map-nothing-there").into()];
            names.extend(all.iter().map(|r| self.words.say(&format!("map-resource-{}", resource_key(*r))).into()));
            let now = resource.and_then(|r| all.iter().position(|x| *x == r.0)).map_or(0, |n| n + 1);
            lines.push(self.entry("its-resource", Do::Its("its-resource"), Value::Choice { names, at: now }));
        }
        if let Some((r, n)) = resource {
            lines.push(self.entry("its-amount", Do::Its("its-amount"), slider(n.into(), 1, most(game, r))));
        }
        for a in areas(game) {
            let line = match a {
                Areas::Owner => {
                    let names = (0..=players as u8).map(|o| self.player_name(o).into()).collect();
                    self.entry("its-land", Do::Its("its-land"), Value::Choice { names, at: usize::from(owner).min(players) })
                }
                Areas::Dark => self.entry("its-dark", Do::Its("its-dark"), Value::Switch(dark)),
                // (a place can be in several of them; their tool has them)
                Areas::Named => continue,
                Areas::Harbour => self.entry("its-harbour", Do::Its("its-harbour"), Value::Switch(harbour)),
                Areas::Animals => {
                    let mut names: Vec<Rc<str>> = vec![self.words.say("map-nothing-there").into()];
                    names.extend(look::animals(game).iter().map(|a| self.words.name(a).into()));
                    let at = animal.min(names.len() - 1);
                    self.entry("its-animal", Do::Its("its-animal"), Value::Choice { names, at })
                }
            };
            lines.push(line);
        }
        lines
    }

    /// Everything that can be the ground of the chosen place, or grow there.
    pub(crate) fn there_page(&mut self, grows: bool, whole: bool) -> Page {
        let title = self.words.say(if grows { "map-its-object" } else { "map-its-ground" });
        let p = Page::new("there", if whole { "things" } else { "behind" }, &title);
        let Some(Picked::Spot(at)) = self.picked else { return p };
        let doc = self.ed.doc();
        let (game, landscape) = (doc.ground(), doc.landscape());
        let mut list = Vec::new();
        let mut chosen = None;
        if grows {
            let now = doc.object(at);
            let now = if now.is_empty() { String::new() } else { look::stem(now) };
            let id = self.does("there:none", Do::GrowsThere(None));
            list.push(Item::new(id, &self.words.say("map-nothing-there")));
            for (n, s) in look::stocks(game, landscape).into_iter().map(Rc::new).filter(|s| !s.name.starts_with("mix:")).enumerate() {
                if s.name == now {
                    chosen = Some(list.len());
                }
                let i = self.stock_item(&s);
                list.push(Item { id: self.does(&format!("there:{n}"), Do::GrowsThere(Some(s))), ..i });
            }
        } else {
            let now = look::meant(game, doc.get(Layer::Ground, at));
            for g in look::grounds(self.ed.doc()) {
                if g.id == now {
                    chosen = Some(list.len());
                }
                let i = self.ground_item(&g);
                list.push(Item { id: self.does(&format!("there:{}", g.id), Do::GroundThere(g.id)), ..i });
            }
        }
        if let Some(n) = chosen {
            list[n].sign = Some(Sign::Check);
        }
        p.with(if whole { "main" } else { "list" }, Body::Items(Items { chosen, ..Items::new("all-there", list) }))
    }

    pub(crate) fn change_there(&mut self, d: &Do) {
        let Some(Picked::Spot(at)) = self.picked else { return };
        let tool = match d {
            Do::GroundThere(id) => Tool::Ground { mix: vec![(*id, 1)], grow: self.hand.grow },
            Do::GrowsThere(Some(s)) => {
                let mix = s.mix.iter().map(|m| (m.0.clone(), m.1.max(1))).collect();
                Tool::Objects { mix, spacing: 0, fitting: false, replace: true }
            }
            _ => Tool::EraseObjects,
        };
        self.touch_up(&tool, at);
        if let Some(Sheet::There(..)) = self.sheets.last() {
            self.close_top();
        }
    }

    /// The lines of what is chosen begin with its name for whoever only sees the status.
    pub(crate) fn thing_words(&self, t: &Thing) -> String {
        let name = self.words.name(houses::family(self.ed.doc().names().get(t.name)));
        match t.kind {
            ThingKind::Goods => format!("{name} × {}", t.amount),
            _ => format!("{name} ({})", self.player_name(t.owner)),
        }
    }
}
