//! The rings of pearls round the middle of a working area, or round the place where new
//! soldiers gather, while it is being chosen: as in the original.

use wusel_game::entity::{Id, Kind};
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::building;

use super::{Draw, Gpu, PEARLS, Scene, landscape};

/// Radius and picture (graphics set 7) of the rings, from the inside out.
fn rings(radius: i32) -> impl Iterator<Item = (i32, usize)> {
    let pictures: &[usize] = if radius <= 5 { &[10, 12, 15] } else { &[10, 11, 13, 15] };
    let parts = pictures.len() as i32;
    (1..=parts).map(move |n| radius * n / parts).zip(pictures.iter().copied()).filter(|r| r.0 > 0)
}

/// Where the pearls of a building lie, and which ones: not where nobody can go, but over the water
/// if that is where the building finds what it looks for (without them half the area of a fisher
/// could not be seen).
fn pearls(g: &Game, id: Id) -> Vec<(Pos, usize)> {
    let Some(e) = g.entities.get(id).filter(|e| e.alive) else { return Vec::new() };
    let Kind::Building(b) = &e.kind else { return Vec::new() };
    let radius = match g.building_info(e.tribe, b.btype) {
        // (new priests gather like new soldiers)
        Some(i) if i.house_kind == wusel_game::ids::house::BIGTEMPLE && g.tweaks.priests_place => 5,
        Some(i) => i.working_area_radius,
        None => 0,
    };
    let radius = radius.min(wusel_game::grid::SPIRAL_MAX_RING);
    let centre = e.pos.offset(b.work_center.0, b.work_center.1);
    let at_water = matches!(b.btype, building::FISHERHUT | building::WATERWORKHUT);
    let shown = |p: Pos| !g.world.blocked(p) || (at_water && g.is_water(p));
    let mut all = Vec::new();
    for (ring, picture) in rings(radius) {
        let round = Spiral::get().up_to(ring as usize).iter().filter(|s| i32::from(s.ring) == ring);
        let places = round.map(|s| centre.offset(s.dx.into(), s.dy.into()));
        all.extend(places.filter(|&p| shown(p)).map(|p| (p, picture)));
    }
    all
}

impl Scene {
    /// The own building whose page is open.
    fn own_house_shown(&self) -> Option<Id> {
        let own = |id: &Id| self.session.game().entities.get(*id).is_some_and(|e| e.owner == self.player);
        self.ui.building_shown().filter(own)
    }

    /// The rings of the building whose working area is being chosen; with the option `work_area`
    /// of any that is chosen, or never.
    pub(super) fn work_area_rings(&mut self, gpu: &Gpu, out: &mut Vec<Draw>) {
        let id = match crate::options::value("work_area") {
            1 => None,
            2 => self.ui.work_area.or_else(|| self.own_house_shown()),
            _ => self.ui.work_area,
        };
        let Some(id) = id else { return };
        let g = self.session.game();
        let Some(gfx) = self.sets.get(7) else { return };
        for (p, picture) in pearls(g, id) {
            if let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, picture, 0) {
                let at = landscape::point_pos(p.x as u32, p.y as u32, g.world.height[g.world.idx(p)]);
                out.push(Draw { sprite, at, order: PEARLS, fraction: 1.0, tint: [255; 4] });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_as_in_the_original() {
        let radii = |r: i32| rings(r).map(|x| x.0).collect::<Vec<_>>();
        // barracks, farms, foresters, woodcutters
        assert_eq!(rings(5).collect::<Vec<_>>(), [(1, 10), (3, 12), (5, 15)]);
        assert_eq!(rings(7).collect::<Vec<_>>(), [(1, 10), (3, 11), (5, 13), (7, 15)]);
        assert_eq!([10, 13, 20].map(radii), [[2, 5, 7, 10], [3, 6, 9, 13], [5, 10, 15, 20]]);
        assert_eq!(rings(0).count(), 0);
    }
}
