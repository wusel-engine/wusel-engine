// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Settlers II as the game draws it.

use super::{Canvas, Moment, small};
use crate::{
    eye::{Eye, Measure},
    look::owner_color,
};
use anyhow::{Context, Result};
use std::{ops::RangeInclusive, path::Path};
use wusel_formats_s2::{
    content::{Building, Nation},
    map::Object,
    terrain::{HEIGHT_STEP, Landscape, TRIANGLE_HEIGHT, TRIANGLE_WIDTH},
};
use wusel_gpu::{Camera, Gpu};
use wusel_input::draw::Image;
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
    scene::{Land, Player, Scene, Thing, Way, What},
    view::{View, window},
};

const MEASURE: Measure =
    Measure { across: TRIANGLE_WIDTH as f32, down: TRIANGLE_HEIGHT as f32, lift: HEIGHT_STEP as f32 };

pub struct S2 {
    format: wgpu::TextureFormat,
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
        let looks = Looks::new(vec![Box::new(S2Look::open(root, landscape)?)]);
        let scene = Scene {
            land: Land::new(landscape, 2, 2, 0),
            players: Vec::new(),
            things: Vec::new(),
            shots: Vec::new(),
            marks: Vec::new(),
            time: 0,
        };
        Ok(S2 { format, looks: Some(looks), view: None, scene, nature: Vec::new(), animals: Vec::new(), rows: None })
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
                let i = land.index(x, y);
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
            if let Some((x, y)) = p.start {
                let house = BuildingInfo::new(Building::Headquarters, Nation::Romans);
                things.push(Thing { x, y, player: n as u8, what: What::Building(house) });
            }
        }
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

fn nature(name: &str) -> Option<NatureInfo> {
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
        MEASURE
    }

    fn zoom(&self) -> RangeInclusive<f32> {
        0.0625..=4.0
    }

    fn show(&mut self, doc: &Document, changed: &Changed) {
        let land = &mut self.scene.land;
        if changed.whole {
            let (w, h) = doc.size();
            *land = Land::new(land.landscape, w, h, 0);
            self.nature.clear();
        }
        let mut take = |i: usize| {
            let byte = |l| doc.get(l, i).min(255) as u8;
            if let Some(h) = land.heights.get_mut(i) {
                *h = byte(Layer::Height);
                land.terrains[i] = [byte(Layer::Ground), byte(Layer::Ground2)];
                land.light[i] = byte(Layer::Light);
            }
        };
        if changed.whole {
            (0..doc.cells()).for_each(take);
            self.rows = None;
        } else {
            changed.cells.iter().for_each(|&i| take(i as usize));
            if let Some(rows) = &mut self.rows {
                rows.extend(changed.cells.iter().map(|&i| (i / u32::from(doc.size().0)) as u16));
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

    #[test]
    fn everything_the_editor_plants_can_be_drawn() {
        for s in crate::look::stocks(Game::S2) {
            for (name, _) in &s.mix {
                assert!(nature(name).is_some(), "{name}");
            }
        }
        assert_eq!(nature("s2:tree_1.8"), Some(NatureInfo::Tree { kind: 0, phase: TreePhase::Young { size: 0, growing: None } }));
        assert_eq!(nature("s4:tree_1"), None);
    }
}
