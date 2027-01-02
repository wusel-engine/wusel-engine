//! The building that is about to be placed, at the place under the pointer. The original
//! shows it where it can stand, solid as the finished house, and so do we. The option
//! `placement_preview` shows it where it cannot stand, too (red, and the land shines through),
//! and shows it to those who play with a finger. Its working area: the option `work_area`.
//! A port or shipyard is shown the way it turns to the shore there.

use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};

use super::alike::{Alike, Fit};
use super::guise::{self, Brush, Spot, Whose};
use super::{Draw, Gpu, Scene, landscape, look};
use crate::options;

/// Taps closer than this (cells) mean the same place.
const SAME_PLACE: i32 = 2;
/// So near the sign of a lesson its place is meant, and so far from it (cells) the lesson takes a house.
const AT_SIGN: i32 = 2;
const TAKEN: usize = 4;
/// The colour of one that cannot stand there.
const WRONG: [u8; 4] = [255, 70, 60, 215];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Preview {
    pub btype: u16,
    pub at: Pos,
    tint: [u8; 4],
}

impl Preview {
    /// Can it stand there?
    pub fn fits(&self) -> bool {
        self.tint != WRONG
    }
}

/// How it is painted where it fits and where it does not; `more`: with the option.
fn tint(fits: bool, more: bool) -> Option<[u8; 4]> {
    match (fits, more) {
        (true, _) => Some([255; 4]),
        (false, true) => Some(WRONG),
        (false, false) => None,
    }
}

impl Scene {
    /// What is shown now.
    pub(super) fn preview(&self) -> Option<Preview> {
        let btype = self.ui.selected_building?;
        let more = options::on("placement_preview") || self.ui.on_phone;
        let at = if self.finger || self.ui.on_phone {
            self.hand.tried.filter(|t| more && t.0 == btype)?.1
        } else {
            let (x, y) = self.cursor;
            if self.scrolling || self.ui.covers(x, y) {
                return None;
            }
            self.aimed(btype, self.pick(x, y, self.view.0, self.view.1)?)
        };
        let g = self.session.game();
        let check = g.check_build(self.player, btype, at);
        let fits = check.is_some();
        let btype = check.map_or_else(|| g.facing(self.player, btype, at), |c| c.btype);
        let tint = tint(fits, more)?;
        Some(Preview { btype, at, tint })
    }

    /// The cell a lesson marks is not always one where the house can stand: whoever clicks on the
    /// sign gets the nearest one that is.
    pub(super) fn aimed(&self, btype: u16, at: Pos) -> Pos {
        let sign = self.ui.script.world_cursor.filter(|sign| self.ui.has_lesson_window() && sign.dist(at) <= AT_SIGN);
        let Some(sign) = sign else { return at };
        let fits = |p: &Pos| self.session.game().check_build(self.player, btype, *p).is_some();
        if fits(&at) {
            return at;
        }
        Spiral::get().up_to(TAKEN).iter().map(|e| sign.offset(e.dx as i32, e.dy as i32)).find(fits).unwrap_or(at)
    }

    /// A finger does not hover over the land: its first tap shows the building, the second one
    /// there builds it. The place, if it is to be built now.
    pub(super) fn tapped(&mut self, btype: u16, at: Pos) -> Option<Pos> {
        if !self.finger || self.ui.selected_building.is_none() || !options::on("placement_preview") {
            return Some(at);
        }
        match self.hand.tried.take() {
            Some((b, p)) if b == btype && p.dist(at) <= SAME_PLACE => Some(p),
            _ => {
                self.hand.tried = Some((btype, at));
                None
            }
        }
    }

    /// The finished building, above everything on the land.
    pub(super) fn draw_preview(&mut self, gpu: &Gpu, whose: &Whose, p: Preview, out: &mut Vec<Draw>) {
        let g = self.session.game();
        let tribe = g.tribe_of(self.player);
        let look = look(tribe, p.btype);
        let Some(gfx) = self.sets.get(10 + u32::from(look.tribe)) else { return };
        let at = landscape::point_pos(p.at.x as u32, p.at.y as u32, g.world.height[g.world.idx(p.at)]);
        // before what the original puts above the land
        let order = (u32::MAX, 0);
        let [r, gr, b] = look.tint;
        let colour = crate::sprite::linear([r, gr, b, 255]);
        let part = |i: usize| (u16::from(p.tint[i]) * u16::from(colour[i]) / 255) as u8;
        let tint = [part(0), part(1), part(2), p.tint[3]];
        if let Some(people) = whose.get(self.player) {
            let spot = Spot { at, order, tint, color: self.player.saturating_sub(1) };
            let brush = Brush::new(&mut self.sprites, gpu, out);
            if brush.is_some_and(|mut b| guise::planned(&mut b, g, (tribe, p.btype), people, spot, gfx, p.at)) {
                return;
            }
        }
        let rules = g.rules();
        let alike = if whose.get(self.player).is_none() { Alike::now() } else { Alike::NONE };
        let other = alike.house(&rules.data, &mut self.sets, tribe, p.btype);
        let (set, fit) = other.map_or((look.tribe, Fit::OWN), |o| (o.tribe, o.fit));
        let Some(gfx) = self.sets.get(10 + u32::from(set)) else { return };
        let Some(layers) = gfx.building_layers(look.btype.into()) else { return };
        let picture = gfx.layer_frames(layers.start + 1).map(|(i, _)| i);
        if let Some(sprite) = picture.and_then(|i| self.sprites.get(&gpu.device, &gpu.queue, gfx, i, 0)) {
            out.push(Draw { sprite: fit.sized(sprite), at: fit.place(at), order, fraction: 1.0, tint });
        }
    }
}

/// The middle and the radius of the working area it would have.
pub(super) fn area(g: &Game, player: u8, p: Preview) -> Option<(Pos, i32)> {
    let radius = g.building_info(g.tribe_of(player), p.btype)?.working_area_radius;
    let (x, y) = g.first_work_center(player, p.btype)?;
    (radius > 0).then(|| (p.at.offset(x, y), radius))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As solid as the finished house, with the option and without it; where it cannot stand
    /// nobody takes it for one that can.
    #[test]
    fn as_solid_as_in_the_original() {
        assert_eq!([tint(true, false), tint(true, true)], [Some([255; 4]); 2]);
        let wrong = tint(false, true).unwrap();
        assert!(wrong[0] == 255 && wrong[1] < 100 && wrong[2] < 100 && wrong[3] < 255);
        assert_eq!(tint(false, false), None);
    }
}
