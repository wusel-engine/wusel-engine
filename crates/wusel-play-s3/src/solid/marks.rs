// SPDX-License-Identifier: GPL-3.0-or-later

//! Where points of the land are in the view of a seat, flat or in 3D, and what is drawn on the land in 3D for
//! whoever plays. The marks are the same pictures, as large as what stands around them, and always turned to whoever
//! looks.

use super::Show;
use crate::camera::Eye;
use wusel_formats_s3::contents::Action;
use wusel_gpu3d::View;
use wusel_view_3d::fourth::Fourth;
use wusel_view_3d::maps::THIRD;
use wusel_view_3d::pick::{Sight, Spot, Walls};
use wusel_view_s3::grid::{self, Heights};
use wusel_view_s3::look::MarkInfo;
use wusel_view_s3::scene::{Land, Marks, SceneData};
use wusel_view_s3::{Pin, Pinned, Thing};

/// So many fields ahead somebody on their feet is shown the places for a building, and other marks: further away
/// they would lie on top of each other.
const HELP: f32 = 12.0;
const MARKS: f32 = 30.0;
/// Marks lie in front of the feet of whoever walks: they are smaller than from above, and at most so much larger
/// than the interface.
const LESS: f32 = 0.35;
const MOST: f32 = 1.5;
/// What is so much smaller than in the middle is too far away to be told from the next one.
const FAR: f32 = 0.3;

/// The land in the view of a seat. Places are in its pixels.
pub(crate) struct Seen<'a> {
    eye: &'a Eye,
    land: &'a Land,
    size: (u32, u32),
    solid: Option<Solid<'a>>,
}

struct Solid<'a> {
    sight: Sight<'a, Fourth>,
    /// For somebody on their feet: what they do not see through
    walls: Option<Walls>,
    /// Column and row in the middle
    middle: [f32; 2],
}

impl<'a> Seen<'a> {
    /// `solid`: what is shown in 3D, from where, and whether somebody is on foot there.
    pub fn new(eye: &'a Eye, land: &'a Land, size: (u32, u32), solid: Option<(&'a Show, View, bool)>) -> Seen<'a> {
        let solid = solid.map(|(show, view, walks)| {
            let sight = show.sight(&view, size);
            let walls = walks.then(|| sight.walls(MARKS * sight.field()));
            let (at, _) = Show::about(&view);
            let row = at[1] / (wusel_land::DEEP * THIRD.field);
            Solid { sight, walls, middle: [at[0] / THIRD.field + row / 2.0, row] }
        });
        Seen { eye, land, size, solid }
    }

    fn heights(&self) -> Heights<'a> {
        self.land.heights()
    }

    /// The one nearest to the middle of the picture, if nothing is in front of it.
    fn first(&self, spots: impl Iterator<Item = Spot>) -> Option<Spot> {
        let middle = [self.size.0 as f32 / 2.0, self.size.1 as f32 / 2.0];
        let off = |s: &Spot| (s.at[0] - middle[0]).hypot(s.at[1] - middle[1]);
        spots.filter(|s| s.ahead > 0.0 && !s.hidden).min_by(|a, b| off(a).total_cmp(&off(b)))
    }

    /// Where a point is; nothing if a hill is in front of it, or whoever looks turns their back on it.
    pub fn place(&self, x: i32, y: i32) -> Option<[f32; 2]> {
        self.above(x, y, 0.0).map(|(at, _)| at)
    }

    /// So many pixels of the land above a point, and how many pixels one of the land has there.
    pub fn above(&self, x: i32, y: i32, up: f32) -> Option<([f32; 2], f32)> {
        let Some(solid) = &self.solid else {
            let [x, y] = self.heights().place(x, y);
            return Some((self.eye.to_view([x, y - up]), self.eye.enlargement()));
        };
        let spot = self.first(solid.sight.over([x as f32, y as f32], up))?;
        let node = (u16::try_from(x).ok()?, u16::try_from(y).ok()?);
        if solid.walls.as_ref().is_some_and(|walls| spot.ahead > MARKS * solid.sight.field() || walls.hide(&spot, node)) {
            return None;
        }
        Some((spot.at, spot.zoom))
    }

    /// Whether what is so many fields away from a point can be in the view.
    pub fn reaches(&self, x: i32, y: i32, fields: f32) -> bool {
        /// So many fields around the middle matter in 3D
        const AROUND: f32 = 64.0;
        if let Some(solid) = &self.solid {
            let (dx, dy) = (x as f32 - solid.middle[0], y as f32 - solid.middle[1]);
            return (dx - dy / 2.0).hypot(dy) < AROUND + fields;
        }
        // (a field is less than 32 pixels wide)
        let edge = 32.0 * fields * self.eye.zoom;
        let [x, y] = self.eye.to_view(self.heights().place(x, y));
        x > -edge && y > -edge && x < self.size.0 as f32 + edge && y < self.size.1 as f32 + edge
    }

    /// The point of the land under one of the view.
    pub fn point(&self, at: [f32; 2]) -> Option<(u16, u16)> {
        self.solid.as_ref()?.sight.under(at).node
    }

    /// Who or what is there, of those that are `wanted` and that the scene shows: people first, then the house one points at.
    pub fn thing(&self, at: [f32; 2], scene: &SceneData, wanted: impl Fn(&Thing) -> bool) -> Option<Thing> {
        /// How high the middle of somebody is above their feet, and of a ship
        const MAN: f32 = 11.0;
        const SHIP: f32 = 18.0;
        let solid = self.solid.as_ref()?;
        let mut best: Option<(f32, Thing)> = None;
        let mut look = |place: [f32; 2], up: f32, thing: Thing| {
            if !wanted(&thing) {
                return;
            }
            let Some(spot) = self.first(solid.sight.over(place, up)) else { return };
            // (a finger or a mouse does not hit what is as small as a dot)
            let near = (up * spot.zoom).max(6.0);
            let off = (spot.at[0] - at[0]).hypot(spot.at[1] - at[1]) / near;
            if off < 1.0 && best.is_none_or(|(least, _)| off < least) {
                best = Some((off, thing));
            }
        };
        for s in &scene.settlers {
            let walks = (s.action == Action::Walking).then_some(s.progress);
            look(wayside((s.x, s.y), s.direction, walks), MAN, Thing::Settler(s.id));
        }
        for s in &scene.ships {
            look(wayside((s.x, s.y), s.direction, s.sailing), SHIP, Thing::Ship(s.id));
        }
        if let Some((_, thing)) = best {
            return Some(thing);
        }
        let under = solid.sight.under(at);
        if let Some(node) = under.house {
            return scene.buildings.iter().find(|b| (b.x, b.y) == node).map(|b| Thing::Building(b.id)).filter(wanted);
        }
        let (x, y) = under.node?;
        let stack = scene.stacks.iter().any(|s| (s.x, s.y) == (x, y));
        stack.then_some(Thing::Stack(x, y)).filter(wanted)
    }

    /// Settlers and ships with their middle in a rectangle of the view.
    pub fn within(&self, [a, b]: [[f32; 2]; 2], scene: &SceneData) -> Vec<Thing> {
        let Some(solid) = &self.solid else { return Vec::new() };
        let inside = |place: [f32; 2]| {
            let spot = self.first(solid.sight.over(place, 8.0));
            spot.is_some_and(|s| (0..2).all(|i| (a[i].min(b[i])..=a[i].max(b[i])).contains(&s.at[i])))
        };
        let people = scene.settlers.iter().map(|s| {
            let walks = (s.action == Action::Walking).then_some(s.progress);
            (wayside((s.x, s.y), s.direction, walks), Thing::Settler(s.id))
        });
        let ships = scene.ships.iter().map(|s| (wayside((s.x, s.y), s.direction, s.sailing), Thing::Ship(s.id)));
        people.chain(ships).filter(|(place, _)| inside(*place)).map(|(_, thing)| thing).collect()
    }

    /// All marks of a scene in 3D; the nearest ones are drawn last.
    pub fn pins(&self, scene: &SceneData, marks: &Marks) -> Vec<Pin> {
        let Some(solid) = &self.solid else { return Vec::new() };
        let zoom = self.eye.enlargement();
        let most = MOST * zoom / self.eye.zoom.max(0.01);
        let mut all: Vec<(f32, Pin)> = Vec::new();
        let mut put = |place: [f32; 2], far: f32, player: Option<u8>, what: Pinned| {
            let node = place.map(|v| v.round().max(0.0) as u16);
            for spot in solid.sight.over(place, 0.0) {
                let shown = match &solid.walls {
                    None => !spot.hidden && spot.zoom > zoom * FAR,
                    Some(walls) => !spot.hidden && spot.ahead < far * solid.sight.field() && !walls.hide(&spot, (node[0], node[1])),
                };
                if shown && spot.ahead > 0.0 {
                    let size = if solid.walls.is_some() && player.is_none() { (spot.zoom * LESS).min(most) } else { spot.zoom };
                    all.push((spot.ahead, Pin { what, player, at: spot.at, zoom: size }));
                }
            }
        };
        let at = |x: u16, y: u16| [f32::from(x), f32::from(y)];
        let mark = Pinned::Mark;
        for s in &scene.settlers {
            let walks = (s.action == Action::Walking).then_some(s.progress);
            let place = wayside((s.x, s.y), s.direction, walks);
            if s.selected {
                put(place, MARKS, Some(s.player), mark(MarkInfo::SelectedSettler));
                put(place, MARKS, Some(s.player), mark(MarkInfo::Health(s.health)));
            }
            for (number, spell) in s.spells.iter().enumerate() {
                put(place, MARKS, Some(s.player), mark(MarkInfo::Spell { spell: *spell, number: number as u8 }));
            }
        }
        for s in scene.ships.iter().filter(|s| s.selected) {
            let place = wayside((s.x, s.y), s.direction, s.sailing);
            put(place, MARKS, Some(s.player), mark(MarkInfo::SelectedSettler));
            put(place, MARKS, Some(s.player), mark(MarkInfo::Health(s.health)));
        }
        for b in &scene.buildings {
            if b.selected {
                put(at(b.x, b.y), MARKS, Some(b.player), mark(MarkInfo::SelectedBuilding));
            }
            if b.soundness < 1.0 {
                put(at(b.x, b.y), MARKS, Some(b.player), mark(MarkInfo::Health(b.soundness)));
            }
        }
        for &(x, y) in &marks.site_posts {
            put(at(x, y), MARKS, None, mark(MarkInfo::SitePost));
        }
        for &(x, y) in &marks.site_signs {
            put(at(x, y), MARKS, None, mark(MarkInfo::SiteSign));
        }
        let land = &scene.land;
        let circles = marks.work_area.into_iter().flat_map(|(x, y, radius)| {
            (0..4).map(move |circle| (x, y, radius * (circle + 1) as f32 / 4.0, circle as f32 / 3.0))
        });
        for (x, y, radius, part) in circles.chain(marks.work_areas.iter().map(|&(x, y, radius)| (x, y, radius, 1.0))) {
            let (x, y) = (i32::from(x), i32::from(y));
            // posts stand only on the own land
            for (a, b) in grid::ring(x, y, radius).into_iter().filter(|&(a, b)| land.owner(a, b) == land.owner(x, y)) {
                put([a as f32, b as f32], MARKS, None, mark(MarkInfo::WorkArea(part)));
            }
        }
        for &(x, y, digging) in &marks.construction {
            put(at(x, y), HELP, None, mark(MarkInfo::Construction(digging)));
        }
        for &(x, y, age) in &marks.move_targets {
            put(at(x, y), MARKS, None, mark(MarkInfo::MoveTarget(age)));
        }
        if let Some((x, y, age)) = marks.go_to {
            put(at(x, y), MARKS, None, mark(MarkInfo::Goto { small: age >= 0.5 }));
        }
        // (where it can stand it stands there as a house)
        if let Some(p) = marks.placement.filter(|p| !p.fits) {
            put(at(p.x, p.y), MARKS, Some(p.player), Pinned::Misfit(p));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().map(|(_, pin)| pin).collect()
    }
}

/// Column and row of somebody on the way to a point.
fn wayside((x, y): (u16, u16), direction: wusel_formats_s3::contents::Direction, walks: Option<f32>) -> [f32; 2] {
    let (dx, dy) = grid::step(direction);
    let left = 1.0 - walks.unwrap_or(1.0).clamp(0.0, 1.0);
    [f32::from(x) - dx as f32 * left, f32::from(y) - dy as f32 * left]
}
