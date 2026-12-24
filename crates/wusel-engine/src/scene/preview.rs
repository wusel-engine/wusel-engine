//! The building that is about to be placed, at the place under the pointer. The original
//! shows it where it can stand, solid as the finished house. The option
//! `placement_preview` lets the land shine through, marks the working area, shows it
//! where it cannot stand, too, and shows it to those who play with a finger.
//! A port or shipyard is shown the way it turns to the shore there.

use wusel_game::game::Game;
use wusel_game::grid::Pos;

use super::guise::{self, Brush, Spot, Whose};
use super::{Draw, Gpu, Scene, landscape, look};
use crate::options;

/// Taps closer than this (cells) mean the same place.
const SAME_PLACE: i32 = 2;
/// How much of the building is seen while the land shines through.
const CLEAR: u8 = 215;
/// The colour of one that cannot stand there.
const WRONG: [u8; 4] = [255, 70, 60, 215];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Preview {
    pub btype: u16,
    pub at: Pos,
    tint: [u8; 4],
}

impl Scene {
    /// What is shown now.
    pub(super) fn preview(&self) -> Option<Preview> {
        let btype = self.ui.selected_building?;
        let more = options::on("placement_preview");
        let at = if self.finger {
            self.hand.tried.filter(|t| more && t.0 == btype)?.1
        } else {
            let (x, y) = self.cursor;
            if self.scrolling || self.ui.covers(x, y) {
                return None;
            }
            self.pick(x, y, self.view.0, self.view.1)?
        };
        let g = self.session.game();
        let check = g.check_build(self.player, btype, at);
        let fits = check.is_some();
        let btype = check.map_or_else(|| g.facing(self.player, btype, at), |c| c.btype);
        let tint = match (fits, more) {
            (true, true) => [255, 255, 255, CLEAR],
            (true, false) => [255; 4],
            (false, true) => WRONG,
            (false, false) => return None,
        };
        Some(Preview { btype, at, tint })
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
        let Some(layers) = gfx.building_layers(look.btype.into()) else { return };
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
        let picture = gfx.layer_frames(layers.start + 1).map(|(i, _)| i);
        if let Some(sprite) = picture.and_then(|i| self.sprites.get(&gpu.device, &gpu.queue, gfx, i, 0)) {
            out.push(Draw { sprite, at, order, fraction: 1.0, tint });
        }
    }
}

/// The middle and the radius of the working area it would have.
pub(super) fn area(g: &Game, player: u8, p: Preview) -> Option<(Pos, i32)> {
    let radius = g.building_info(g.tribe_of(player), p.btype)?.working_area_radius;
    let (x, y) = g.first_work_center(player, p.btype)?;
    (radius > 0).then(|| (p.at.offset(x, y), radius))
}
