// SPDX-License-Identifier: GPL-3.0-or-later

//! Dots where a building can stand, in the player's colours ([`wusel_players::sites`]), and
//! rings on the land around a spell that is about to be cast and around towers, see
//! [`wusel_players::ranges`]. The original shows none.

use crate::names;
use crate::seat::{Around, Place};
use std::sync::Arc;
use wusel_formats_s3::picture::Picture;
use wusel_players::ranges::{self, BOWMEN, LAND, PRIEST, SPELL, edge};
use wusel_players::sites;
use wusel_s3::geo::{Circle, Land, Pos};
use wusel_s3::kinds::{Arm, BuildingKind, MovableKind, People};
use wusel_s3::state::State;
use wusel_ui_s3::geom::rect;
use wusel_ui_s3::pages::Mode as Aim;
use wusel_ui_s3::paint::Painter;

type Ring = (Pos, Vec<(i32, i32)>, [u8; 3]);

/// All fields up to a distance.
fn near(at: Pos, distance: i32, color: [u8; 3]) -> Ring {
    (at, edge(distance, |x, y| at.plus((x, y)).distance(at) <= distance), color)
}

/// What the bowmen on a tower can hit. They stand a little apart from each other, and each of
/// them has a circle of his own; this is the one around the tower.
fn bowmen(state: &State, at: Pos, people: People) -> Ring {
    let bowman = people.soldier(Arm::Bowman, 0);
    near(at, state.numbers().person(bowman).range_tower, BOWMEN)
}

fn land(state: &State, at: Pos, kind: BuildingKind) -> Ring {
    let radius = state.numbers().house(kind).territory;
    let area = Land::new(at, radius);
    // (rows are closer together than columns)
    (at, edge(radius * 5 / 4 + 2, |x, y| area.contains(at.plus((x, y)))), LAND)
}

fn rings(place: &Place, a: Around) -> Vec<Ring> {
    let state = a.state;
    let Some(player) = place.me.player(state) else { return Vec::new() };
    if let Some((at, kind)) = place.planned {
        let people = state.players[usize::from(player)].people;
        return vec![land(state, at, kind), bowmen(state, at, people)];
    }
    match place.ui.mode() {
        Some(Aim::Miracle(miracle)) => {
            let Some(spell) = names::spell(miracle) else { return Vec::new() };
            let target = place.pointed(a.shared).map(|(x, y)| names::pos(wusel_ui_s3::game::Point { x, y }));
            let mut all = Vec::new();
            let mages = place.me.selection.movables().iter().filter_map(|&id| state.movables.get(id));
            let mages = mages.filter(|m| m.kind == MovableKind::Mage && spell.needs_presence());
            // (the nearest one has the shortest way)
            if let Some(mage) = mages.min_by_key(|m| target.map_or(0, |t| m.pos.distance(t))) {
                all.push(near(mage.pos, state.numbers().mage_range, PRIEST));
            }
            // (the eye that sees everything has no circle)
            let radius = spell.radius().map(|_| state.numbers().spell(spell).radius);
            if let (Some(at), Some(radius)) = (target, radius) {
                let area = Circle::new(at, radius);
                all.push((at, edge(radius * 5 / 4 + 1, |x, y| area.contains(at.plus((x, y)))), SPELL));
            }
            all
        }
        None => {
            let own = place.me.selection.building().and_then(|id| state.buildings.get(id));
            let tower = own.filter(|b| b.player == player && b.kind.is_military() && b.is_finished());
            tower.map(|b| bowmen(state, b.pos, b.people)).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// The dots where the chosen building can stand.
pub fn dots(place: &Place, a: Around, p: &mut Painter) {
    let Some(palette) = a.shared.options.site_colors else { return };
    let heights = a.shared.viewers[place.me.viewer].eyes.scene.land.heights();
    let (width, height) = place.ui.size();
    let scale = place.ui.scale();
    // (whole pixels of the interface)
    let wide = (sites::SIDE * place.me.eye.zoom / scale as f32).round().clamp(5.0, 24.0) as i32;
    let side = wide as u32 * scale;
    let mut known = a.shared.dots.borrow_mut();
    for &(x, y, digging) in &place.dots {
        let [x, y] = place.me.eye.to_view(heights.place(x.into(), y.into())).map(|v| (v / scale as f32) as i32 - wide / 2);
        if x < -wide || y < -wide || x > width || y > height {
            continue;
        }
        let step = sites::step(digging);
        let make = || Arc::new(Picture { width: side, height: side, offset_x: 0, offset_y: 0, rgba: palette.picture(step, side) });
        p.picture(known.entry((palette, step, side)).or_insert_with(make).clone(), rect(x, y, wide, wide));
    }
}

pub fn draw(place: &Place, a: Around, p: &mut Painter) {
    if !a.shared.options.ranges || a.shared.bare {
        return;
    }
    let ground = &a.shared.viewers[place.me.viewer].eyes.scene.land;
    let heights = ground.heights();
    let (width, height) = place.ui.size();
    let scale = place.ui.scale() as f32;
    let size = (ranges::dot(place.me.eye.zoom) / scale).round().max(1.0) as i32;
    for (middle, ring, [r, g, b]) in rings(place, a) {
        for at in ring {
            let (x, y) = middle.plus(at).xy();
            if !(0..ground.width as i32).contains(&x) || !(0..ground.height as i32).contains(&y) {
                continue;
            }
            let [x, y] = place.me.eye.to_view(heights.place(x, y)).map(|v| (v / scale) as i32 - size / 2);
            if x < -size || y < -size || x > width || y > height {
                continue;
            }
            p.fill(rect(x - 1, y - 1, size + 2, size + 2), [0, 0, 0, 150]);
            p.fill(rect(x, y, size, size), [r, g, b, 255]);
        }
    }
}
