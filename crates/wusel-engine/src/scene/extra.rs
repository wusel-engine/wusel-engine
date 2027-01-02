//! What the original has no keys for: from one building to the next of its kind, all of a
//! kind at once, the last building again, the places one has come from, all working areas.
//! And what spells, towers and soldiers reach.

use wusel_game::entity::{Entity, Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral, hex_dist};
use wusel_game::ids::building;
use wusel_players::ranges;

use super::eye::Eye;
use super::{Batch, Gpu, Scene};
use crate::mil_view::SOLDIERS;
use crate::ui::UiEvent;

/// Places closer than this (cells) are the same one.
const SAME_PLACE: f32 = 8.0;
const MOST_PLACES: usize = 30;

/// Where the view has been, for the way back.
#[derive(Default)]
pub struct Places {
    back: Vec<[f32; 2]>,
    forth: Vec<[f32; 2]>,
}

fn apart(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) > SAME_PLACE * 32.0
}

impl Places {
    /// The view is at `now` and goes to another place.
    pub fn leave(&mut self, now: [f32; 2]) {
        self.forth.clear();
        if self.back.last().is_none_or(|b| apart(*b, now)) {
            self.back.push(now);
            if self.back.len() > MOST_PLACES {
                self.back.remove(0);
            }
        }
    }

    /// The place before, or the one after it again.
    pub fn go(&mut self, now: [f32; 2], back: bool) -> Option<[f32; 2]> {
        let (from, to) = if back { (&mut self.back, &mut self.forth) } else { (&mut self.forth, &mut self.back) };
        while let Some(p) = from.pop() {
            if apart(p, now) {
                to.push(now);
                return Some(p);
            }
        }
        None
    }
}

/// Own buildings of a kind, the oldest first.
fn alike(g: &Game, player: u8, btype: u16) -> Vec<(u32, Id, Pos)> {
    let kind = building::plain(btype);
    let fits = |e: &&Entity| {
        e.alive && e.owner == player && matches!(&e.kind, Kind::Building(b) if building::plain(b.btype) == kind)
    };
    let mut all: Vec<_> = g.entities.iter().filter(fits).map(|e| (e.uid, e.id, e.pos)).collect();
    all.sort_unstable();
    all
}

impl Scene {
    /// The next building like the one whose panel is open (or was the last), with its
    /// panel. False if there is none.
    pub(super) fn next_of_kind(&mut self, back: bool) -> bool {
        let g = self.session.game();
        let open = self.ui.building_shown();
        let here = open.and_then(|id| Some((g.entities.get(id)?.uid, g.entities.building(id)?.btype)));
        let Some((uid, btype)) = here.or(self.hand.house) else { return false };
        self.go_on_from(uid, btype, alike(g, self.player, btype), back)
    }

    /// The next one of these buildings after the one with this number, with its panel; its kind is
    /// `btype` from now on.
    pub(super) fn go_on_from(&mut self, uid: u32, btype: u16, all: Vec<(u32, Id, Pos)>, back: bool) -> bool {
        let next = if back {
            all.iter().rev().find(|e| e.0 < uid).or(all.last())
        } else {
            all.iter().find(|e| e.0 > uid).or(all.first())
        };
        let Some(&(uid, id, at)) = next else { return false };
        self.hand.house = Some((uid, btype));
        self.center_on(at);
        self.select(id);
        true
    }

    /// The next building site of any kind. False if there is none.
    pub(super) fn next_site(&mut self, back: bool) -> bool {
        let g = self.session.game();
        let is_site = |e: &&Entity| e.alive && e.owner == self.player && matches!(&e.kind, Kind::Building(b) if b.site.is_some());
        let mut all: Vec<_> = g.entities.iter().filter(is_site).map(|e| (e.uid, e.id, e.pos)).collect();
        all.sort_unstable();
        let open = self.ui.building_shown().and_then(|id| g.entities.get(id)).map(|e| e.uid);
        let from = open.or(self.hand.house.map(|h| h.0)).unwrap_or(0);
        let kind = |id| g.entities.building(id).map_or(0, |b| b.btype);
        // (what follows it: its kind is that of the site one gets to)
        let after = all.iter().find(|e| e.0 > from).or(all.first());
        let before = all.iter().rev().find(|e| e.0 < from).or(all.last());
        let btype = if back { before } else { after }.map_or(0, |e| kind(e.1));
        self.go_on_from(from, btype, all, back)
    }

    /// The next building like the one whose panel is open that is in the same state: a site or not,
    /// at work or not, with priority or not. False if there is no panel.
    pub(super) fn next_same(&mut self, back: bool) -> bool {
        self.next_same_but(back, &[])
    }

    fn next_same_but(&mut self, back: bool, not: &[Id]) -> bool {
        let g = self.session.game();
        let state = |id: Id| g.entities.building(id).map(|b| (b.site.is_some(), b.working, b.priority));
        let Some(here) = self.ui.building_shown() else { return false };
        let Some((uid, btype)) = g.entities.get(here).zip(g.entities.building(here)).map(|(e, b)| (e.uid, b.btype)) else { return false };
        let mut all = alike(g, self.player, btype);
        all.retain(|e| state(e.1) == state(here) && !not.contains(&e.1));
        self.go_on_from(uid, btype, all, back)
    }

    /// All buildings like the one whose panel is open stop work, or go on.
    pub(super) fn stop_kind(&mut self) -> bool {
        let g = self.session.game();
        let Some(b) = self.ui.building_shown().and_then(|id| g.entities.building(id)) else { return false };
        let on = !b.working;
        let all = alike(g, self.player, b.btype);
        let change = |id: &Id| g.entities.building(*id).is_some_and(|b| b.working != on);
        let ids: Vec<Id> = all.into_iter().map(|e| e.1).filter(change).collect();
        for id in ids {
            self.player_command(Command::SetWorking { id, on });
        }
        true
    }

    /// A button on the panel of a building, and then the next building that is as this one was before. All that are
    /// chosen with it get the order, so it is none of them.
    pub(super) fn press_and_go_on(&mut self, button: &str) -> Option<UiEvent> {
        let chosen = self.chosen_houses();
        let event = self.ui.press_on_panel(&[button])?;
        self.next_same_but(false, &chosen);
        Some(event)
    }

    /// To a building of this kind, or to the next one if its panel is open already. Building sites only if
    /// none is finished.
    pub(super) fn go_to_workshop(&mut self, name: &str) -> bool {
        let g = self.session.game();
        let number = u16::try_from(g.rules().names().g(&format!("BUILDING_{name}"))).ok().filter(|b| *b > 0);
        let Some(btype) = number.and_then(|b| wusel_game::folk::own_building(self.ui.tribe(), b)) else { return false };
        let finished = |id: Id| g.entities.building(id).is_some_and(|b| b.site.is_none());
        let mut all = alike(g, self.player, btype);
        if all.iter().any(|e| finished(e.1)) {
            all.retain(|e| finished(e.1));
        }
        let open = self.ui.building_shown();
        let from = all.iter().find(|e| Some(e.1) == open).map_or(0, |e| e.0);
        self.go_on_from(from, btype, all, false)
    }

    /// Begin to place a building, by its number.
    pub(super) fn place_house(&mut self, btype: u16) -> Option<UiEvent> {
        let own = wusel_game::folk::own_building(self.ui.tribe(), btype)?;
        self.ui.choose_house(own)
    }

    /// The building that was placed last once more.
    pub(super) fn place_again(&mut self) -> Option<UiEvent> {
        self.ui.choose_house(self.hand.placed?)
    }

    /// Soldiers in the picture.
    pub(super) fn select_soldiers(&mut self) -> bool {
        let (w, h) = self.view;
        let limit = self.session.game().max_group();
        let eye = self.eye(w, h);
        let seen = |id: Id| {
            self.unit_screen(&eye, id).is_some_and(|(p, _)| p[0] >= 0.0 && p[1] >= 0.0 && p[0] < w as f32 && p[1] < h as f32)
        };
        let mut all = self.own_units();
        all.retain(|x| x.1.class == SOLDIERS && seen(x.0));
        if crate::options::on("priests_apart") {
            super::hand::without_priests(&mut all);
        }
        let mut ids: Vec<Id> = all.into_iter().map(|x| x.0).collect();
        ids.truncate(limit);
        if ids.is_empty() {
            return false;
        }
        self.leave_modes();
        self.set_selection(ids);
        true
    }

    /// The view goes elsewhere now.
    pub(crate) fn leave_place(&mut self) {
        self.hand.places.leave(self.camera.center);
    }

    /// To the place before, or forward again.
    pub(super) fn last_place(&mut self, back: bool) -> bool {
        let to = self.hand.places.go(self.camera.center, back);
        if let Some(p) = to {
            self.camera.center = p;
        }
        to.is_some()
    }

    /// The edges of the working areas: of all buildings, or of those like the one whose
    /// panel is open.
    /// And of the building that is about to be placed, if somebody wants to see it (option `work_area`).
    pub(super) fn draw_work_areas(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
        const COLOURS: [[u8; 3]; 6] = [[255, 226, 92], [112, 214, 255], [255, 150, 90], [150, 240, 130], [236, 150, 255], [255, 255, 255]];
        let planned = self.preview().filter(|_| crate::options::value("work_area") == super::area::PLACING);
        if !self.hand.areas && planned.is_none() {
            return;
        }
        let middle = planned.and_then(|p| self.planned_middle(p.btype, p.at));
        let g = self.session.game();
        let only = self.ui.building_shown().and_then(|id| Some(building::plain(g.entities.building(id)?.btype)));
        let mut rings: Vec<Ring> = Vec::new();
        let mut ring = |centre: Pos, radius: i32, btype: u16| {
            rings.push((centre, round(radius), COLOURS[usize::from(building::plain(btype)) % COLOURS.len()]));
        };
        if let Some(p) = planned
            && let Some((centre, radius)) = super::preview::area(g, self.player, p)
        {
            ring(middle.unwrap_or(centre), radius, p.btype);
        }
        for e in g.entities.iter().filter(|e| self.hand.areas && e.alive && e.owner == self.player) {
            let Kind::Building(b) = &e.kind else { continue };
            if only.is_some_and(|k| k != building::plain(b.btype)) {
                continue;
            }
            let radius = g.building_info(e.tribe, b.btype).map_or(0, |i| i.working_area_radius);
            if radius <= 0 {
                continue;
            }
            ring(e.pos.offset(b.work_center.0, b.work_center.1), radius, b.btype);
        }
        let size = (6.0 * self.camera.zoom).clamp(4.0, 12.0);
        self.draw_rings(gpu, (w, h), &rings, size);
    }

    /// How far selected squad leaders help, where they help everybody around them.
    pub(super) fn draw_led(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
        const GOLD: [u8; 3] = [255, 214, 64];
        let g = self.session.game();
        if !g.tweaks.agreed.leader_around() || self.viewer() != Some(self.player) {
            return;
        }
        let leads = |id: &&Id| g.entities.settler(**id).is_some_and(|s| s.stype == wusel_game::military::SQUAD_LEADER);
        let leaders = self.mil.selected.iter().filter(leads).filter_map(|id| g.entities.get(*id));
        let all: Vec<Shooter> = leaders.map(|e| Shooter { at: e.pos, range: wusel_game::squad::AROUND as i32, round: true }).collect();
        if all.is_empty() {
            return;
        }
        let ring = (Pos::new(0, 0), ranges::around(&all, Shooter::ring, Shooter::covers), GOLD);
        self.draw_rings(gpu, (w, h), &[ring], (6.0 * self.camera.zoom).clamp(5.0, 12.0));
    }

    /// What the chosen spell reaches, and towers and those who are selected (option `ranges`), see
    /// [`ranges`].
    pub(super) fn draw_ranges(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
        let show = crate::table::ranges();
        if show == ranges::Show::None || self.viewer() != Some(self.player) {
            return;
        }
        let g = self.session.game();
        let mut rings: Vec<Ring> = Vec::new();
        let bowmen = |at: Pos| (at, round(g.numbers().tower_range), ranges::BOWMEN);
        if let Some(spell) = self.ui.spell {
            let (x, y) = self.cursor;
            let hovers = !self.finger && !self.scrolling && !self.ui.covers(x, y);
            let target = if hovers { self.pick(x, y, self.view.0, self.view.1) } else { None };
            let tribe = g.tribe_of(self.player);
            let priests = self.mil.selected.iter().filter(|id| g.entities.settler(**id).is_some_and(|s| s.stype == wusel_game::military::PRIEST));
            // (the one that is sent, see `cast`)
            let priest = priests.filter_map(|id| g.entities.get(*id)).map(|e| e.pos).min_by_key(|p| target.map_or(0, |t| p.dist(t)));
            if let (Some(at), Some(range)) = (priest, casts_from(g, tribe, spell)) {
                rings.push((at, ranges::edge(range, |x, y| hex_dist(x, y) <= range), ranges::PRIEST));
            }
            let radius = works_on(g, tribe, spell);
            if let Some(at) = target.filter(|_| radius > 0) {
                rings.push((at, round(radius), ranges::SPELL));
            }
        } else if let Some(p) = self.preview() {
            let fields = g.numbers().territory_entries(p.btype);
            if fields > 0 {
                rings.push((p.at, first(fields, g.numbers().territory_reach(p.btype)), ranges::LAND));
                rings.push(bowmen(p.at));
            }
        } else if let Some(id) = self.ui.building_shown() {
            let own = g.entities.get(id).filter(|e| e.owner == self.player && g.mil.towers.contains_key(&id));
            rings.extend(own.map(|e| bowmen(e.pos)));
        } else if show == ranges::Show::Soldiers {
            let all: Vec<Shooter> = self.mil.selected.iter().filter_map(|id| shooter(g, *id)).collect();
            rings.push((Pos::new(0, 0), ranges::around(&all, Shooter::ring, Shooter::covers), ranges::BOWMEN));
        }
        if self.hand.signs {
            rings.extend(self.towers_in_view((w, h)));
        }
        self.draw_rings(gpu, (w, h), &rings, ranges::dot(self.camera.zoom));
    }

    /// What the own towers in view can hit, and those of enemies that are seen.
    fn towers_in_view(&self, (w, h): (u32, u32)) -> [Ring; 2] {
        let g = self.session.game();
        let range = g.numbers().tower_range;
        // (a field is less than 32 pixels wide)
        let edge = 32.0 * range as f32 * self.camera.zoom;
        let eye = self.eye(w, h);
        let in_view = |p: Pos| eye.inside(&g.world, p, 0.0, edge).is_some();
        let of = |own: bool| {
            let owned = |owner: u8| if own { owner == self.player } else { owner != 0 && g.alliance(owner) != g.alliance(self.player) };
            let seen = |p: Pos| own || self.mil.fog.as_ref().is_none_or(|f| f.visible(p));
            let towers = g.mil.towers.iter().filter(|t| t.1.occupied).filter_map(|t| g.entities.get(*t.0));
            let towers = towers.filter(|e| e.alive && owned(e.owner) && seen(e.pos) && in_view(e.pos));
            let all: Vec<Shooter> = towers.map(|e| Shooter { at: e.pos, range, round: true }).collect();
            ranges::around(&all, Shooter::ring, Shooter::covers)
        };
        [(Pos::new(0, 0), of(true), ranges::BOWMEN), (Pos::new(0, 0), of(false), ranges::ENEMIES)]
    }

    fn draw_rings(&mut self, gpu: &Gpu, (w, h): (u32, u32), rings: &[Ring], size: f32) {
        let white = self.white(gpu);
        let eye = Eye::new(&self.solid, self.over_land(w, h), (w, h));
        let world = &self.session.game().world;
        let batch: &mut Batch = &mut self.ui_batch;
        for (centre, places, [r, g, b]) in rings {
            let on_screen = |dx: i32, dy: i32| {
                eye.place(world, Some(centre.offset(dx, dy)).filter(|p| world.inside(*p))?, 0.0)
            };
            for [x, y] in ranges::dots(places, on_screen, ranges::gap(size)) {
                if x > -size && y > -size && x < w as f32 && y < h as f32 {
                    batch.push_rect(&white, [x - size / 2.0 - 1.0, y - size / 2.0 - 1.0, size + 2.0, size + 2.0], [0, 0, 0, 225]);
                    batch.push_rect(&white, [x - size / 2.0, y - size / 2.0, size, size], [*r, *g, *b, 255]);
                }
            }
        }
    }
}

/// Its middle, its fields relative to that, its colour.
type Ring = (Pos, Vec<(i32, i32)>, [u8; 3]);

/// Somebody who hits from a distance.
struct Shooter {
    at: Pos,
    range: i32,
    /// Counted in rings of the spiral, not in steps.
    round: bool,
}

impl Shooter {
    /// Places of the map.
    fn ring(&self) -> Vec<(i32, i32)> {
        let ring = if self.round { round(self.range) } else { wusel_game::grid::hex_ring(self.range) };
        ring.into_iter().map(|(x, y)| (self.at.x + x, self.at.y + y)).collect()
    }

    fn covers(&self, x: i32, y: i32) -> bool {
        let (dx, dy) = (x - self.at.x, y - self.at.y);
        if !self.round {
            return hex_dist(dx, dy) < self.range;
        }
        // (as the rings are counted: this one begins behind it)
        let inner = i64::from(100 * (self.range - 1));
        wusel_game::grid::d87(dx, dy) <= inner * inner
    }
}

/// Of the selected: soldiers who shoot, war machines and warships.
fn shooter(g: &Game, id: Id) -> Option<Shooter> {
    use wusel_game::vehicle::vt;
    let e = g.entities.get(id).filter(|e| e.alive)?;
    let (range, round) = match &e.kind {
        Kind::Settler(s) => (g.numbers().reach.get(usize::from(s.stype))?.last, false),
        Kind::Vehicle(v) if matches!(v.vtype, vt::WARMACHINE | vt::WARSHIP) => (g.numbers().vehicle_range[usize::from(v.vtype)], true),
        _ => return None,
    };
    (range >= ranges::FAR).then_some(Shooter { at: e.pos, range, round })
}

/// The ring of the spiral at this distance: the rules count nearly everything in it.
fn round(radius: i32) -> Vec<(i32, i32)> {
    let radius = radius.min(wusel_game::grid::SPIRAL_MAX_RING);
    let all = Spiral::get().up_to(radius.max(0) as usize).iter();
    all.filter(|s| i32::from(s.ring) == radius).map(|s| (s.dx.into(), s.dy.into())).collect()
}

/// The edge of the first so many fields of the spiral. None of them is farther away than `reach`.
fn first(fields: usize, reach: i32) -> Vec<(i32, i32)> {
    let all: std::collections::HashSet<(i32, i32)> = Spiral::get().entries.iter().take(fields + 1).map(|s| (s.dx.into(), s.dy.into())).collect();
    ranges::edge(reach, |x, y| all.contains(&(x, y)))
}

/// How near a priest goes for a spell; nothing: he can stay where he is.
fn casts_from(g: &Game, tribe: u8, k: u8) -> Option<i32> {
    use wusel_game::folk::{self, Effect};
    use wusel_game::magic::spell;
    let anywhere = matches!(folk::effect(tribe, k), Effect::Of(2, spell::DEFENCE) | Effect::Of(4, spell::SPECIAL) | Effect::CallHelp);
    (!anywhere).then(|| g.rules().config.int("MAGIC", "DefaultSpellRange", 15).clamp(5, 50))
}

/// The radius around the target.
fn works_on(g: &Game, tribe: u8, k: u8) -> i32 {
    let name = format!("SpellRadii{}", wusel_game::folk::magic_name(tribe));
    match g.rules().config.get("MAGIC", &name) {
        Some(wusel_formats::cfg::Value::Array(all)) => all.get(usize::from(k)).copied().unwrap_or(8).clamp(0, 30),
        _ => 8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forth() {
        let mut p = Places::default();
        let (a, b, c) = ([0.0, 0.0], [5000.0, 0.0], [5000.0, 5000.0]);
        p.leave(a);
        p.leave(b);
        assert_eq!(p.go(c, true), Some(b));
        assert_eq!(p.go(b, true), Some(a));
        assert_eq!(p.go(a, true), None);
        assert_eq!(p.go(a, false), Some(b));
        assert_eq!(p.go(b, false), Some(c));
        assert_eq!(p.go(c, false), None);
        // a jump from there forgets the way forward
        assert_eq!(p.go(c, true), Some(b));
        p.leave(b);
        assert_eq!(p.go(a, false), None);
    }

    /// Two that stand beside each other have one ring, a little longer than that of one.
    #[test]
    fn a_ring_around_soldiers() {
        for round in [false, true] {
            let of = |xs: &[i32]| {
                let all: Vec<Shooter> = xs.iter().map(|&x| Shooter { at: Pos::new(50 + x, 50), range: 13, round }).collect();
                ranges::around(&all, Shooter::ring, Shooter::covers)
            };
            let one = of(&[0]).len();
            assert!(one >= 6 * 12, "{one}");
            assert!((one..one + one / 2).contains(&of(&[0, 1]).len()), "{round}: {one}, {}", of(&[0, 1]).len());
            assert_eq!(of(&[0, 60]).len(), 2 * one);
        }
    }

    #[test]
    fn rings_are_closed() {
        assert_eq!(round(0), [(0, 0)]);
        assert!(round(8).len() >= 48 && round(8).iter().all(|&(x, y)| hex_dist(x, y) <= 8 + 2));
        let land = first(3499, 37);
        assert!(land.iter().all(|&(x, y)| (25..=37).contains(&hex_dist(x, y))), "{land:?}");
        assert!(land.len() > 150);
    }

    #[test]
    fn a_small_step_is_no_place() {
        let mut p = Places::default();
        p.leave([0.0, 0.0]);
        p.leave([20.0, 0.0]);
        assert_eq!(p.go([30.0, 0.0], true), None);
    }
}
