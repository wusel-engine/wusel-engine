//! What the original has no keys for: from one building to the next of its kind, all of a
//! kind at once, the last building again, the places one has come from, all working areas.

use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::building;

use super::{Batch, Gpu, Scene, landscape, to_screen};
use crate::ui::UiEvent;

/// Places closer than this (cells) are the same one.
const SAME_PLACE: f32 = 8.0;
const MOST_PLACES: usize = 30;
/// The class of soldiers, see [`crate::mil_view::Sort`].
const SOLDIERS: u8 = 3;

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
    let fits = |e: &&wusel_game::entity::Entity| {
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
        let all = alike(g, self.player, btype);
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
        let seen = |id: Id| {
            self.unit_screen(id, w, h).is_some_and(|p| p[0] >= 0.0 && p[1] >= 0.0 && p[0] < w as f32 && p[1] < h as f32)
        };
        let mut ids: Vec<Id> = self.own_units().into_iter().filter(|x| x.1.class == SOLDIERS).map(|x| x.0).collect();
        ids.retain(|&id| seen(id));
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
    /// And of the building that is about to be placed.
    pub(super) fn draw_work_areas(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
        const COLOURS: [[u8; 3]; 6] = [[255, 226, 92], [112, 214, 255], [255, 150, 90], [150, 240, 130], [236, 150, 255], [255, 255, 255]];
        let planned = self.preview().filter(|_| crate::options::on("placement_preview"));
        if !self.hand.areas && planned.is_none() {
            return;
        }
        let g = self.session.game();
        let only = self.ui.building_shown().and_then(|id| Some(building::plain(g.entities.building(id)?.btype)));
        let mut dots: Vec<([f32; 2], [u8; 3])> = Vec::new();
        let mut ring = |centre: Pos, radius: i32, btype: u16| {
            let radius = radius.min(wusel_game::grid::SPIRAL_MAX_RING);
            let colour = COLOURS[usize::from(building::plain(btype)) % COLOURS.len()];
            for s in Spiral::get().up_to(radius as usize).iter().filter(|s| i32::from(s.ring) == radius) {
                let at = centre.offset(s.dx.into(), s.dy.into());
                if g.world.inside(at) {
                    let p = landscape::point_pos(at.x as u32, at.y as u32, g.world.height[g.world.idx(at)]);
                    dots.push((to_screen(&self.camera, w, h, p), colour));
                }
            }
        };
        if let Some(p) = planned
            && let Some((centre, radius)) = super::preview::area(g, self.player, p)
        {
            ring(centre, radius, p.btype);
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
        let white = self.white(gpu);
        let size = (6.0 * self.camera.zoom).clamp(4.0, 12.0);
        let batch: &mut Batch = &mut self.ui_batch;
        for ([x, y], [r, g, b]) in dots {
            if x > -size && y > -size && x < w as f32 && y < h as f32 {
                batch.push_rect(&white, [x - size / 2.0 - 1.0, y - size / 2.0 - 1.0, size + 2.0, size + 2.0], [0, 0, 0, 170]);
                batch.push_rect(&white, [x - size / 2.0, y - size / 2.0, size, size], [r, g, b, 255]);
            }
        }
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

    #[test]
    fn a_small_step_is_no_place() {
        let mut p = Places::default();
        p.leave([0.0, 0.0]);
        p.leave([20.0, 0.0]);
        assert_eq!(p.go([30.0, 0.0], true), None);
    }
}
