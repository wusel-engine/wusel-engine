// SPDX-License-Identifier: GPL-3.0-or-later

//! Dots where a building can stand, in the player's colours ([`wusel_players::sites`]), and
//! rings on the land around a spell that is about to be cast, around towers and those who are
//! selected, see [`wusel_players::ranges`]. The original shows none.

use crate::names;
use crate::seat::{Around, Place};
use std::sync::Arc;
use wusel_formats_s3::picture::Picture;
use wusel_players::ranges::{self, BOWMEN, ENEMIES, FAR, LAND, PRIEST, SPELL, Show, edge};
use wusel_players::sites;
use wusel_s3::building::Part;
use wusel_s3::fog::View;
use wusel_s3::geo::{Circle, Land, Pos, grid_distance};
use wusel_s3::kinds::{Arm, BuildingKind, MovableKind, People};
use wusel_s3::state::State;
use wusel_ui_s3::geom::rect;
use wusel_ui_s3::pages::Mode as Aim;
use wusel_ui_s3::paint::Painter;

type Ring = (Pos, Vec<(i32, i32)>, [u8; 3]);

/// All fields up to a distance.
fn near(at: Pos, distance: i32, color: [u8; 3]) -> Ring {
    (at, ranges::ring(distance), color)
}

/// How far the bowmen on a tower hit. They stand a little apart from each other, and each of
/// them has a circle of his own; this is the one around the tower.
fn from_tower(state: &State, people: People) -> i32 {
    state.numbers().person(people.soldier(Arm::Bowman, 0)).range_tower
}

fn bowmen(state: &State, at: Pos, people: People) -> Ring {
    near(at, from_tower(state, people), BOWMEN)
}

/// One line around all of these: where they are, and how far they hit.
fn around(all: &[(Pos, i32)], color: [u8; 3]) -> Ring {
    let ring = |(at, range): &(Pos, i32)| ranges::ring(*range).into_iter().map(|by| at.plus(by).xy()).collect();
    let inside = |(at, range): &(Pos, i32), x: i32, y: i32| grid_distance(x - i32::from(at.x), y - i32::from(at.y)) < *range;
    (Pos::new(0, 0), ranges::around(all, ring, inside), color)
}

/// What the own towers in view can hit, and those of enemies that are seen.
fn towers(place: &Place, a: Around, player: u8) -> Option<[Ring; 2]> {
    let (state, reader) = (a.state, a.state.read()?);
    let heights = a.shared.viewers[place.me.viewer].eyes.scene.land.heights();
    let of = |own: bool, color: [u8; 3]| {
        let towers = state.buildings.iter().filter(|b| matches!(&b.part, Part::Tower(t) if t.is_manned()));
        let towers = towers.filter(|b| if own { b.player == player } else { !reader.same_team(b.player, player) && reader.view(player, b.pos) == View::Visible });
        let in_view = |&(at, range): &(Pos, i32)| {
            // (a field is less than 32 pixels wide)
            let edge = 32.0 * range as f32 * place.me.eye.zoom;
            let [x, y] = place.me.eye.to_view(heights.place(at.x.into(), at.y.into()));
            x > -edge && y > -edge && x < place.area.w as f32 + edge && y < place.area.h as f32 + edge
        };
        let all: Vec<(Pos, i32)> = towers.map(|b| (b.pos, from_tower(state, b.people))).filter(in_view).collect();
        around(&all, color)
    };
    Some([of(true, BOWMEN), of(false, ENEMIES)])
}

fn land(state: &State, at: Pos, kind: BuildingKind) -> Ring {
    let radius = state.numbers().house(kind).territory;
    let area = Land::new(at, radius);
    // (rows are closer together than columns)
    (at, edge(radius * 5 / 4 + 2, |x, y| area.contains(at.plus((x, y)))), LAND)
}

/// Around what the player has chosen or is about to place.
fn chosen(place: &Place, a: Around, player: u8) -> Vec<Ring> {
    let state = a.state;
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
            let tower = tower.map(|b| bowmen(state, b.pos, b.people));
            let selected = place.me.selection.movables().iter().filter_map(|&id| state.movables.get(id));
            let shoot = selected.map(|m| (m.pos, state.numbers().person(m.kind).range)).filter(|s| s.1 >= FAR);
            let shoot: Vec<(Pos, i32)> = shoot.filter(|_| a.shared.options.ranges == Show::Soldiers).collect();
            tower.into_iter().chain([around(&shoot, BOWMEN)]).collect()
        }
        _ => Vec::new(),
    }
}

fn rings(place: &Place, a: Around) -> Vec<Ring> {
    let Some(player) = place.me.player(a.state) else { return Vec::new() };
    let mut all = chosen(place, a, player);
    all.extend(place.all_signs.then(|| towers(place, a, player)).flatten().into_iter().flatten());
    all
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
    if a.shared.options.ranges == Show::None || a.shared.bare {
        return;
    }
    let ground = &a.shared.viewers[place.me.viewer].eyes.scene.land;
    let heights = ground.heights();
    let (width, height) = place.ui.size();
    let scale = place.ui.scale() as f32;
    let size = (ranges::dot(place.me.eye.zoom) / scale).round().max(1.0) as i32;
    for (middle, ring, [r, g, b]) in rings(place, a) {
        let on_screen = |dx: i32, dy: i32| {
            let (x, y) = middle.plus((dx, dy)).xy();
            let there = (0..ground.width as i32).contains(&x) && (0..ground.height as i32).contains(&y);
            there.then(|| place.me.eye.to_view(heights.place(x, y)).map(|v| v / scale))
        };
        for at in ranges::dots(&ring, on_screen, ranges::gap(size as f32)) {
            let [x, y] = at.map(|v| v as i32 - size / 2);
            if x < -size || y < -size || x > width || y > height {
                continue;
            }
            p.fill(rect(x - 1, y - 1, size + 2, size + 2), [0, 0, 0, 150]);
            p.fill(rect(x, y, size, size), [r, g, b, 255]);
        }
    }
}
