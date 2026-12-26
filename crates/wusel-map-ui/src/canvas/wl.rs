// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Widelands as the game draws it.

use super::{Canvas, Moment, small};
use crate::{
    eye::Measure,
    look::{owner_color, stocks},
};
use anyhow::Result;
use std::{collections::HashMap, ops::RangeInclusive, path::Path, sync::Arc};
use wusel_formats_wl::{
    Files, Options,
    model::{Data, Object},
    sheet::Picture,
};
use wusel_gpu::{Camera, Gpu};
use wusel_input::draw::Image;
use wusel_map::{
    doc::{Document, Game, Layer},
    edit::Changed,
    grid::{EAST, Grid, NORTH_EAST, NORTH_WEST, SOUTH_EAST, SOUTH_WEST, WEST},
    wl,
};
use wusel_s2::geometry::{Pt, Size};
use wusel_view_wl::{
    View,
    eyes::{main_animation, slope_light},
    pictures::{Index, NONE, still},
    scene::{LIFT, Land, Node, ROW, Scene, Sprite, WIDTH},
    view::window,
};

const MEASURE: Measure = Measure { across: WIDTH as f32, down: ROW as f32, lift: LIFT as f32 };

pub struct Wl {
    format: wgpu::TextureFormat,
    files: Arc<Files>,
    data: Arc<Data>,
    index: Arc<Index>,
    view: Option<View>,
    /// It could not be made: nothing is tried again.
    is_broken: bool,
    land: Land,
    /// By number of a terrain of the map: that of the game's files.
    terrains: Vec<u16>,
    /// By number of a name: its picture.
    objects: Vec<u32>,
    critters: Vec<u32>,
}

impl Wl {
    /// `root`: the folder with `world` and `tribes`, which are read. That takes a moment.
    pub fn open(format: wgpu::TextureFormat, root: &Path) -> Result<Wl> {
        let mut files = Files::new();
        files.mount("", root)?;
        let data = wusel_formats_wl::load(&files, &[], &Options::default())?;
        Ok(Self::new(format, Arc::new(files), Arc::new(data)))
    }

    /// With what somebody has read already.
    pub fn new(format: wgpu::TextureFormat, files: Arc<Files>, data: Arc<Data>) -> Wl {
        let colors: Vec<[u8; 3]> = (1..=32).map(owner_color).collect();
        let index = Arc::new(Index::new(&data, &files, &colors));
        let mut out = Wl {
            format,
            files,
            data,
            index,
            view: None,
            is_broken: false,
            land: Land::default(),
            terrains: Vec::new(),
            objects: Vec::new(),
            critters: Vec::new(),
        };
        out.critters = wl::CRITTERS.iter().map(|c| out.number(&wl::full(c))).collect();
        out
    }

    /// The picture of a thing with a name such as `wl:oak_summer_old`, [`NONE`] without one.
    fn number(&self, name: &str) -> u32 {
        let Some(own) = name.strip_prefix("wl:") else { return NONE };
        let first = |o: &Object| main_animation(o);
        if let Some(i) = self.data.immovable(own) {
            return self.index.immovable(i, first(&self.data.immovables[i.index()].object));
        }
        if let Some(c) = self.data.critter(own) {
            return self.index.critter(c, first(&self.data.critters[c.index()].object));
        }
        NONE
    }

    /// The headquarters of a tribe; any if the map does not say which.
    fn headquarters(&self, tribe: &str) -> u32 {
        let own = tribe.strip_prefix("wl:").unwrap_or(tribe);
        let known = self.data.tribe(own).or(self.data.tribes.first());
        let Some(b) = known.and_then(|t| self.data.building(&format!("{}_headquarters", t.name))) else { return NONE };
        self.index.building(b, main_animation(&self.data.buildings[b.index()].object))
    }

    fn view(&mut self, gpu: &Gpu) -> Option<&mut View> {
        if self.view.is_none() && !self.is_broken {
            let make = |used: &[bool]| View::of(gpu, self.format, self.files.clone(), &self.data, self.index.clone(), used);
            // everything somebody may paint with; a graphics card that has no room for that gets
            // what the map has now
            let made = make(&vec![true; self.data.terrains.len()]).or_else(|_| {
                let mut used = vec![false; self.data.terrains.len()];
                self.terrains.iter().for_each(|t| used[usize::from(*t)] = true);
                make(&used)
            });
            match made {
                Ok(v) => self.view = Some(v),
                Err(e) => {
                    log::error!("the land of the map cannot be drawn: {e:#}");
                    self.is_broken = true;
                }
            }
        }
        self.view.as_mut()
    }

    fn scene(&self, doc: &Document, camera: &Camera, size: (u32, u32), now: u32) -> Scene {
        let see = window(camera, size);
        let mut scene = Scene::default();
        let (objects, animals) = (doc.layer(Layer::Object), doc.layer(Layer::Animal));
        let players = &doc.info().players;
        let starts: Vec<(usize, u8, u32)> = players
            .iter()
            .enumerate()
            .filter_map(|(n, p)| {
                let (x, y) = p.start?;
                Some((self.land.size.index(Pt::new(x, y)), n as u8 + 1, self.headquarters(&p.tribe)))
            })
            .collect();
        for y in see.y..see.y + see.rows as i32 {
            for x in see.x..see.x + see.columns as i32 {
                let node = self.land.size.wrap(x, y);
                let i = self.land.size.index(node);
                // every one a little later than the next: or all trees would move as one
                let time = now + (i as u32).wrapping_mul(7919) % 10_000;
                let mut put = |animation: u32, player: u8| {
                    if animation != NONE {
                        scene.sprites.push(Sprite { animation, time, place: self.land.place(x, y), player, alpha: 255, part: 100, id: None, node });
                    }
                };
                match objects.get(i).copied().unwrap_or(0) {
                    0 => {}
                    n => put(self.objects.get(usize::from(n)).copied().unwrap_or(NONE), 0),
                }
                if let Some(n) = animals.get(i).and_then(|a| usize::from(*a).checked_sub(1)) {
                    put(self.critters.get(n).copied().unwrap_or(NONE), 0);
                }
                if let Some((_, player, house)) = starts.iter().find(|s| s.0 == i) {
                    put(*house, *player);
                }
            }
        }
        scene
    }
}

/// What the game calls its land and everything on it, by the names the editor has for them.
pub fn names(data: &Data) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut add = |name: &str, title: &str| {
        if !title.trim().is_empty() {
            out.entry(wl::full(name)).or_insert_with(|| title.to_owned());
        }
    };
    data.terrains.iter().for_each(|t| add(&t.name, &t.descname));
    data.tribes.iter().for_each(|t| add(&t.name, &t.descname));
    for name in wl::CRITTERS {
        if let Some(c) = data.critter(name) {
            add(name, &data.critters[c.index()].object.descname);
        }
    }
    for s in stocks(Game::Widelands, 0) {
        let first = s.mix[0].0.trim_start_matches("wl:");
        let Some(thing) = data.immovable(first).map(|i| &data.immovables[i.index()]) else { continue };
        // all ages of a tree have one name, and `Pebbles 1` to `6` are pebbles
        let title = thing.species.as_deref().unwrap_or(&thing.object.descname);
        add(s.name.trim_start_matches("wl:"), title.trim_end_matches(|c: char| c.is_ascii_digit() || c.is_whitespace()));
    }
    out
}

fn light(doc: &Document, grid: &Grid, i: usize) -> u8 {
    let height = |i: usize| i32::from(doc.get(Layer::Height, i));
    let here = height(i);
    let falls = |d: usize| grid.step(i, d).map_or(0, |j| here - height(j));
    slope_light([WEST, EAST, NORTH_WEST, NORTH_EAST, SOUTH_WEST, SOUTH_EAST].map(falls))
}

impl Canvas for Wl {
    fn measure(&self) -> Measure {
        MEASURE
    }

    fn zoom(&self) -> RangeInclusive<f32> {
        0.0625..=4.0
    }

    fn show(&mut self, doc: &Document, changed: &Changed) {
        let grid = doc.grid();
        if changed.whole {
            let (w, h) = doc.size();
            self.land = Land { size: Size::new(w, h), nodes: vec![Node::default(); doc.cells()] };
            self.objects.clear();
            self.terrains.clear();
        }
        for name in &doc.terrains()[self.terrains.len().min(doc.terrains().len())..] {
            let own = name.strip_prefix("wl:").unwrap_or(name);
            self.terrains.push(self.data.terrain(own).map_or(0, |t| t.0));
        }
        for n in self.objects.len()..doc.names().len() {
            self.objects.push(self.number(doc.names().get(n as u16)));
        }
        let terrain = |l: Layer, i: usize| {
            let n = usize::from(doc.get(l, i));
            self.terrains.get(n).copied().unwrap_or(0).to_le_bytes()
        };
        let mut take = |i: usize| {
            if let Some(n) = self.land.nodes.get_mut(i) {
                n.height = doc.get(Layer::Height, i).min(255) as u8;
                n.light = light(doc, &grid, i);
                n.terrains = [terrain(Layer::Ground2, i), terrain(Layer::Ground, i)];
            }
        };
        if changed.whole {
            (0..doc.cells()).for_each(take);
        } else {
            for &i in &changed.cells {
                take(i as usize);
                // the slopes around it
                grid.neighbours(i as usize).for_each(&mut take);
            }
        }
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, now: &Moment) {
        let camera = Camera { center: [now.eye.middle.0, now.eye.middle.1], zoom: now.eye.zoom };
        let time = (now.time * 1000.0) as u32;
        let scene = self.scene(now.doc, &camera, now.eye.size, time);
        let land = std::mem::take(&mut self.land);
        if let Some(view) = self.view(gpu) {
            view.draw_land(gpu, target, now.eye.size, &land, &scene, &camera, time);
        }
        self.land = land;
    }

    fn is_waiting(&self) -> bool {
        self.view.as_ref().is_some_and(View::is_waiting)
    }

    fn picture(&mut self, name: &str) -> Option<Image> {
        if let Some(t) = self.data.terrain(name.strip_prefix("wl:")?) {
            let texture = self.data.terrains[t.index()].textures.first()?;
            let first = if texture.contains('?') { self.files.numbered(texture).into_iter().next()? } else { texture.clone() };
            let p = Picture::read(&self.files, &first).ok()?;
            return Some(Image { w: p.width, h: p.height, rgba: p.rgba });
        }
        let s = still(&self.files, &self.index, self.number(name), 0)?;
        let at = (s.offset[0], s.offset[1]);
        small::together(&[small::Piece { size: (s.width, s.height), at, rgba: s.rgba, player: None, color: [255; 3], shadow: false }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_puts_points_where_the_editor_expects_them() {
        let doc = Document::new(Game::Widelands, 0, 64, 80).unwrap();
        let grid = doc.grid();
        let land = Land { size: Size::new(64, 80), nodes: vec![Node { height: 7, ..Node::default() }; doc.cells()] };
        for i in 0..doc.cells() {
            let (x, y) = grid.xy(i);
            let (px, py) = MEASURE.flat(grid.hex(i));
            assert_eq!([px, py - 7.0 * MEASURE.lift], land.place(x.into(), y.into()), "{x} {y}");
        }
    }
}
