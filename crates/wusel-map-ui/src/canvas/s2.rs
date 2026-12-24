// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Settlers II as the game draws it, and with the same view that of Settlers I.

use super::{Canvas, Moment, small};
use crate::{
    eye::{Eye, Measure},
    look::owner_color,
};
use anyhow::{Context, Result};
use std::{ops::RangeInclusive, path::Path, sync::Arc};
use wusel_formats_s2::{
    content::{Building, MapPicture, Nation},
    map::Object,
    terrain::{HEIGHT_STEP, Landscape, TRIANGLE_HEIGHT, TRIANGLE_WIDTH},
};
use wusel_gpu::{Camera, Gpu};
use wusel_input::draw::Image;
use wusel_looks::s1::S1Look;
use wusel_map::{
    doc::{Document, Game, Layer, ThingKind},
    edit::Changed,
    names,
};
use wusel_view_s2::{
    look::{
        AnimalPose, BuildingInfo, Direction, Group, Looks, NatureInfo, Parts, Species, TreePhase,
    },
    s2look::S2Look,
    scene::{Grid as Steps, Land, Player, Scene, Thing, Way, What},
    view::{View, window},
};

const MEASURE: Measure =
    Measure { across: TRIANGLE_WIDTH as f32, down: TRIANGLE_HEIGHT as f32, lift: HEIGHT_STEP as f32 };

/// Its triangles are smaller and steeper.
const FIRST: Measure =
    Measure { across: Steps::FIRST.width as f32, down: Steps::FIRST.height as f32, lift: Steps::FIRST.step as f32 };

pub struct S2 {
    format: wgpu::TextureFormat,
    /// Settlers II, or Settlers I with rows that lean: see [`node`].
    game: Game,
    /// Until the first picture; then the view has them.
    looks: Option<Looks>,
    view: Option<View>,
    scene: Scene,
    /// By number of a name: what is drawn for it.
    nature: Vec<Option<NatureInfo>>,
    /// Animals that are listed apart from the layers.
    animals: Vec<(u16, u16, Species)>,
    /// Rows that have changed since the last picture; `None`: all.
    rows: Option<Vec<u16>>,
}

impl S2 {
    /// `root`: the folder with `DATA` and `GFX`. The pictures are those of the map's landscape.
    pub fn open(format: wgpu::TextureFormat, root: &Path, doc: &Document) -> Result<S2> {
        let landscape = Landscape::from_map(doc.landscape()).context("unknown landscape")?;
        Ok(Self::with(format, Game::S2, landscape, Looks::new(vec![Box::new(S2Look::open(root, landscape)?)])))
    }

    /// A world of Settlers I. `root`: the folder of that game.
    pub fn first(format: wgpu::TextureFormat, root: &Path) -> Result<S2> {
        use wusel_formats_s1::{Game as Files, Language};
        let look = S1Look::new(Arc::new(Files::open(root)?.archive(Language::English)?))?;
        Ok(Self::with(format, Game::S1, Landscape::Greenland, Looks::new(vec![Box::new(look)])))
    }

    fn with(format: wgpu::TextureFormat, game: Game, landscape: Landscape, looks: Looks) -> S2 {
        let scene = Scene {
            land: Land::new(landscape, 2, 2, 0),
            players: Vec::new(),
            things: Vec::new(),
            shots: Vec::new(),
            marks: Vec::new(),
            time: 0,
        };
        S2 { format, game, looks: Some(looks), view: None, scene, nature: Vec::new(), animals: Vec::new(), rows: None }
    }

    fn looks(&self) -> Option<&Looks> {
        self.view.as_ref().map(View::looks).or(self.looks.as_ref())
    }

    /// Everything on the points that can be seen, each only once: the view repeats a small map.
    fn things(&mut self, doc: &Document, camera: &Camera, size: (u32, u32)) {
        let Scene { land, things, .. } = &mut self.scene;
        things.clear();
        let see = window(land, camera, size);
        let (columns, rows) = (see.columns.min(land.width as u32), see.rows.min(land.height as u32));
        let (objects, animals) = (doc.layer(Layer::Object), doc.layer(Layer::Animal));
        for row in 0..rows as i32 {
            for column in 0..columns as i32 {
                let (x, y) = land.wrap(see.x + column, see.y + row);
                let i = cell(self.game, land, x, y);
                let object = objects.get(i).map_or(0, |o| *o as usize);
                if object != 0
                    && let Some(Some(info)) = self.nature.get(object)
                {
                    things.push(Thing { x, y, player: 0, what: What::Nature(*info, None) });
                }
                if let Some(s) = animals.get(i).and_then(|a| species(*a)) {
                    things.push(standing(x, y, s));
                }
            }
        }
        things.extend(self.animals.iter().map(|&(x, y, s)| standing(x, y, s)));
        for (n, p) in doc.info().players.iter().enumerate() {
            if let Some((x, y)) = p.start.map(|(x, y)| node(self.game, land.width, x, y)) {
                let house = BuildingInfo::new(Building::Headquarters, Nation::Romans);
                things.push(Thing { x, y, player: n as u8, what: What::Building(house) });
            }
        }
    }
}

/// The place in the view's rows for one of the map's. Those of Settlers I begin half a point
/// farther left with every row, those of the view go up and down.
fn node(game: Game, width: u16, x: u16, y: u16) -> (u16, u16) {
    match game {
        Game::S1 => ((x + width - y.div_ceil(2) % width) % width, y),
        _ => (x, y),
    }
}

/// The other way round: the number of the map's point.
fn cell(game: Game, land: &Land, x: u16, y: u16) -> usize {
    match game {
        Game::S1 => land.index((x + y.div_ceil(2) % land.width) % land.width, y),
        _ => land.index(x, y),
    }
}

fn camera(eye: &Eye) -> Camera {
    Camera { center: [eye.middle.0, eye.middle.1], zoom: eye.zoom }
}

fn species(byte: u16) -> Option<Species> {
    use Species::*;
    [GreyRabbit, Fox, Stag, Deer, Duck, Sheep].get((byte as usize).checked_sub(1)?).copied()
}

fn animal(species: Species, direction: Direction) -> NatureInfo {
    NatureInfo::Animal { species, direction, pose: AnimalPose::Walk { cycle: 0.0 }, fading: None }
}

fn standing(x: u16, y: u16, species: Species) -> Thing {
    let direction = Direction::ALL[(x as usize + y as usize * 3) % 6];
    Thing { x, y, player: 0, what: What::Nature(animal(species, direction), None::<Way>) }
}

/// The same kinds a match has for the things of Settlers I.
fn first_nature(name: &str) -> Option<NatureInfo> {
    let n = names::object_number(Game::S1, name)? as u8;
    let tree = |kind: u8| NatureInfo::Tree { kind, phase: TreePhase::Grown };
    Some(match n {
        8..=15 => tree([2, 1, 7, 6][usize::from(n % 4)]),
        16..=23 => tree([0, 8][usize::from(n % 2)]),
        72..=79 => NatureInfo::Granite { kind: n % 2, size: 79 - n },
        n => NatureInfo::Decoration(MapPicture::First(n.into())),
    })
}

fn nature(name: &str) -> Option<NatureInfo> {
    if name.starts_with("s1:") {
        return first_nature(name);
    }
    let [kind, index] = names::object_number(Game::S2, name)?.to_be_bytes();
    Some(match Object::read(kind, index)? {
        Object::Tree { kind, phase: phase @ 8..=10 } => {
            NatureInfo::Tree { kind, phase: TreePhase::Young { size: phase - 8, growing: None } }
        }
        Object::Tree { kind, .. } => NatureInfo::Tree { kind, phase: TreePhase::Grown },
        Object::Granite { kind, size } => NatureInfo::Granite { kind, size },
        Object::Decoration { picture, .. } => NatureInfo::Decoration(picture),
        Object::Headquarters { .. } | Object::Unknown { .. } => return None,
    })
}

impl Canvas for S2 {
    fn measure(&self) -> Measure {
        if self.game == Game::S1 { FIRST } else { MEASURE }
    }

    fn zoom(&self) -> RangeInclusive<f32> {
        0.0625..=4.0
    }

    fn show(&mut self, doc: &Document, changed: &Changed) {
        let land = &mut self.scene.land;
        if changed.whole {
            let (w, h) = doc.size();
            *land = Land::new(land.landscape, w, h, 0);
            if self.game == Game::S1 {
                (land.grid, land.shift) = (Steps::FIRST, h / 2 % w);
            }
            self.nature.clear();
        }
        let (width, is_first) = (usize::from(land.width.max(1)), self.game == Game::S1);
        let place = |i: usize| node(self.game, width as u16, (i % width) as u16, (i / width) as u16);
        let take = |land: &mut Land, i: usize| {
            let byte = |l| doc.get(l, i).min(255) as u8;
            let (x, y) = place(i);
            let to = land.index(x, y);
            if let Some(h) = land.heights.get_mut(to) {
                *h = byte(Layer::Height);
                land.terrains[to] = [byte(Layer::Ground), byte(Layer::Ground2)];
                if !is_first {
                    land.light[to] = byte(Layer::Light);
                }
            }
        };
        if changed.whole {
            (0..doc.cells()).for_each(|i| take(land, i));
            // (such a map says nothing about light)
            if is_first {
                land.shade_all();
            }
            self.rows = None;
        } else {
            changed.cells.iter().for_each(|&i| take(land, i as usize));
            let mut rows_of: Vec<u16> = changed.cells.iter().map(|&i| (i as usize / width) as u16).collect();
            if is_first && changed.has(Layer::Height) {
                for &i in &changed.cells {
                    let (x, y) = place(i as usize);
                    land.shade_around(x, y);
                }
                let height = land.height;
                rows_of.dedup();
                rows_of = rows_of.iter().flat_map(|y| [(y + height - 1) % height, *y, (y + 1) % height]).collect();
            }
            if let Some(rows) = &mut self.rows {
                rows.extend(rows_of);
                rows.sort_unstable();
                rows.dedup();
            }
        }
        for n in self.nature.len()..doc.names().len() {
            self.nature.push(nature(doc.names().get(n as u16)));
        }
        if changed.whole || changed.things {
            let animals = doc.things().iter().filter(|t| t.kind == ThingKind::Animal);
            let number = |n: u16| names::thing_number(Game::S2, ThingKind::Animal, doc.names().get(n));
            self.animals = animals.filter_map(|t| Some((t.x, t.y, species(number(t.name)?)?))).collect();
        }
        let players = 0..doc.info().players.len() as u8;
        self.scene.players = players.map(|p| Player::new(Nation::Romans, owner_color(p + 1))).collect();
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, now: &Moment) {
        if let Some(looks) = self.looks.take() {
            match View::new(gpu, self.format, looks) {
                Ok(v) => self.view = Some(v),
                Err(e) => log::error!("the land of the map cannot be drawn: {e:#}"),
            }
        }
        let camera = camera(&now.eye);
        self.things(now.doc, &camera, now.eye.size);
        self.scene.time = (now.time * 1000.0) as u32;
        if let Some(view) = &mut self.view {
            view.smooth = now.eye.zoom.fract() != 0.0;
            view.rows = self.rows.replace(Vec::new());
            view.draw(gpu, target, now.eye.size, &self.scene, &camera);
        }
    }

    fn picture(&mut self, name: &str) -> Option<Image> {
        let info = nature(name).or_else(|| {
            let n = names::thing_number(Game::S2, ThingKind::Animal, name)?;
            Some(animal(species(n)?, Direction::SouthEast))
        })?;
        let (looks, mut parts) = (self.looks()?, Parts::default());
        let look = looks.ask(Group::Nature, &mut parts, |l, o| l.nature(&info, Default::default(), o))?;
        let look = looks.get(look);
        let pieces = parts.list.iter().filter_map(|p| {
            let i = look.image(p.picture)?;
            Some(small::Piece {
                size: (i.width, i.height),
                at: (p.at[0] / p.scale - i.origin[0] as f32, p.at[1] / p.scale - i.origin[1] as f32),
                rgba: i.rgba,
                player: i.player,
                color: p.player_color.unwrap_or(owner_color(1)),
                shadow: p.shadow,
            })
        });
        small::together(&pieces.collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_puts_points_where_the_editor_expects_them() {
        let doc = Document::new(Game::S2, 0, 32, 64).unwrap();
        let land = Land::new(Landscape::Greenland, 32, 64, 0);
        let grid = doc.grid();
        for i in 0..doc.cells() {
            let (x, y) = grid.xy(i);
            let (px, py) = MEASURE.flat(grid.hex(i));
            let [vx, vy] = land.place(x as i32, y as i32);
            assert_eq!((px, py - land.heights[i] as f32 * MEASURE.lift), (vx, vy), "{x} {y}");
        }
    }

    /// Also far beyond the edges, where a world of Settlers I goes on farther to the side.
    #[test]
    fn points_of_settlers_1_lie_where_the_editor_expects_them() {
        for (w, h) in [(64, 64), (128, 64), (64, 128)] {
            let doc = Document::new(Game::S1, 0, w, h).unwrap();
            let mut land = Land::new(Landscape::Greenland, w, h, 0);
            (land.grid, land.shift) = (Steps::FIRST, h / 2 % w);
            let grid = doc.grid();
            for (n, height) in land.heights.iter_mut().enumerate() {
                *height = (n % 23) as u8;
            }
            for y in -70..200 {
                for x in -70..200 {
                    let place = land.place(x, y);
                    let (nx, ny) = land.wrap(x, y);
                    let up = f32::from(land.heights[land.index(nx, ny)]) * FIRST.lift;
                    let at = grid.at(FIRST.hex((place[0], place[1] + up))).unwrap();
                    assert_eq!(cell(Game::S1, &land, nx, ny), at, "{x} {y} of {w}x{h}");
                    let (cx, cy) = grid.xy(at);
                    assert_eq!(node(Game::S1, w, cx, cy), (nx, ny));
                }
            }
        }
    }

    #[test]
    fn everything_the_editor_plants_can_be_drawn() {
        for s in [Game::S1, Game::S2].into_iter().flat_map(|g| crate::look::stocks(g, 0)) {
            for (name, _) in &s.mix {
                assert!(nature(name).is_some(), "{name}");
            }
        }
        assert_eq!(nature("s2:tree_1.8"), Some(NatureInfo::Tree { kind: 0, phase: TreePhase::Young { size: 0, growing: None } }));
        assert_eq!(nature("s4:tree_1"), None);
    }
}
