// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Settlers III as the game draws it.

use super::{Canvas, Moment, pass, small};
use crate::{
    eye::Measure,
    look::owner_color,
};
use anyhow::Result;
use std::{ops::RangeInclusive, path::Path};
use wusel_formats_s3::{
    contents::{Building, Direction, Landscape, People, Settler},
    map::types,
};
use wusel_gpu::{Camera, Gpu};
use wusel_input::draw::Image;
use wusel_map::{
    doc::{self, Document, Game, Layer, ThingKind},
    edit::Changed,
    names,
};
use wusel_view_s3::{
    SceneData, View, ZOOM, from_map,
    grid::{FILE_HEIGHT_STEP, POINT_WIDTH, ROW_HEIGHT},
    look::{BuildingInfo, Group, Image as Picture, Look, Looks, NatureInfo, Part, Parts, SettlerInfo, ShipInfo, ShipLayer},
    needs_worker,
    s3look::S3Look,
    scene::{BuildingView, Land, NOBODY, NatureView, PlayerView, SettlerView, ShipView, StackView},
};

const MEASURE: Measure = Measure { across: POINT_WIDTH, down: ROW_HEIGHT, lift: FILE_HEIGHT_STEP };

pub struct S3 {
    format: wgpu::TextureFormat,
    /// Until the first picture; then the view has them.
    looks: Option<Looks>,
    view: Option<View>,
    scene: SceneData,
    /// By number of a name: what is drawn for it.
    nature: Vec<Option<NatureInfo>>,
}

impl S3 {
    /// `root`: the folder of the game, with `GFX` in it.
    pub fn open(format: wgpu::TextureFormat, root: &Path) -> Result<S3> {
        let looks = Looks::new(vec![Box::new(S3Look::open(root)?)]);
        Ok(S3 { format, looks: Some(looks), view: None, scene: SceneData::default(), nature: Vec::new() })
    }

    fn looks(&self) -> Option<&Looks> {
        self.view.as_ref().map(View::looks).or(self.looks.as_ref())
    }

    fn put(&mut self, doc: &Document, t: &doc::Thing) {
        let (x, y) = (t.x, t.y);
        let Some(id) = names::thing_number(Game::S3, t.kind, doc.names().get(t.name)) else { return };
        let id = id.min(255) as u8;
        let player = t.owner.checked_sub(1).unwrap_or(NOBODY);
        let people = self.scene.players.get(player as usize).map_or(People::Roman, |p| p.people);
        let number = (self.scene.buildings.len() + self.scene.settlers.len() + self.scene.ships.len()) as u32;
        match t.kind {
            ThingKind::Building => {
                let Some(kind) = types::building(id) else { return };
                let mut b = BuildingView::new(number, x, y, kind, people, player);
                b.flag = !needs_worker(kind);
                b.bowl = (kind == Building::Temple).then_some(0.0);
                self.scene.buildings.push(b);
            }
            ThingKind::Settler | ThingKind::Vehicle | ThingKind::Animal => {
                let Some(kind) = types::settler(id) else { return };
                let direction = Direction::ALL[(x as usize * 3 + y as usize * 5) % 6];
                if is_ship(kind) {
                    self.scene.ships.push(ShipView {
                        id: number,
                        x,
                        y,
                        kind,
                        people,
                        player,
                        direction,
                        sailing: None,
                        passengers: Vec::new(),
                        cargo: Vec::new(),
                        selected: false,
                        health: 1.0,
                    });
                } else {
                    let s = SettlerView::new(number, x, y, kind, people, player);
                    self.scene.settlers.push(SettlerView { direction, ..s });
                }
            }
            ThingKind::Goods => {
                if let Some(good) = types::good(id) {
                    self.scene.stacks.push(StackView { x, y, good, count: t.amount.clamp(1, 8) as u8 });
                }
            }
        }
    }
}

fn is_ship(kind: Settler) -> bool {
    matches!(kind, Settler::Ferry | Settler::CargoShip)
}

fn nature(name: &str) -> Option<NatureInfo> {
    from_map::nature(names::object_number(Game::S3, name)?.try_into().ok()?)
}

/// Which of the lists of a map a name belongs to.
fn ask(looks: &Looks, name: &str, out: &mut Parts) -> Option<usize> {
    let number = |kind| names::thing_number(Game::S3, kind, name).and_then(|n| u8::try_from(n).ok());
    if let Some(n) = nature(name) {
        return looks.ask(Group::Nature, out, |l, o| l.nature(&n, Default::default(), o));
    }
    if let Some(b) = number(ThingKind::Building).and_then(types::building) {
        let info = BuildingInfo::new(b, People::Roman);
        return looks.ask(Group::Buildings, out, |l, o| l.building(&info, Default::default(), o));
    }
    if let Some(kind) = number(ThingKind::Settler).and_then(types::settler) {
        let (people, direction) = (People::Roman, Direction::SouthEast);
        if is_ship(kind) {
            let info = ShipInfo { kind, people, direction, sailing: false };
            let all = [ShipLayer::Hull, ShipLayer::Sail, ShipLayer::Front];
            return looks.ask(Group::Settlers, out, |l, o| all.iter().fold(false, |any, &s| l.ship(&info, s, o) || any));
        }
        let s = SettlerView::new(0, 0, 0, kind, people, 0);
        let info = SettlerInfo { kind, people, action: s.action, direction, good: s.good, progress: 0.0 };
        return looks.ask(Group::Settlers, out, |l, o| l.settler(&info, o));
    }
    let good = number(ThingKind::Goods).and_then(types::good)?;
    looks.ask(Group::Goods, out, |l, o| l.stack(good, 8, o))
}

fn piece(look: &dyn Look, p: &Part) -> Option<small::Piece> {
    let Picture { width, height, origin, rgba, player } = look.image(p.picture)?;
    let at = (p.at[0] / p.scale - origin[0] as f32, p.at[1] / p.scale - origin[1] as f32);
    let color = p.player_color.unwrap_or(owner_color(1));
    Some(small::Piece { size: (width, height), at, rgba, player, color, shadow: p.shadow })
}

impl Canvas for S3 {
    fn measure(&self) -> Measure {
        MEASURE
    }

    fn zoom(&self) -> RangeInclusive<f32> {
        *ZOOM.start()..=*ZOOM.end()
    }

    fn show(&mut self, doc: &Document, changed: &Changed) {
        let land = &mut self.scene.land;
        if changed.whole {
            let (w, h) = doc.size();
            let version = land.version;
            *land = Land::new(w as u32, h as u32);
            (land.version, land.height_step) = (version, FILE_HEIGHT_STEP);
            land.owner = vec![NOBODY; doc.cells()];
            self.nature.clear();
        }
        land.version += 1;
        let mut take = |i: usize| {
            if let Some(h) = land.heights.get_mut(i) {
                *h = doc.get(Layer::Height, i).min(255) as u8;
                let ground = doc.get(Layer::Ground, i).min(255) as u8;
                land.landscape[i] = Landscape::from_map_id(ground).unwrap_or(Landscape::Grass);
                land.owner[i] = doc.get(Layer::Owner, i).checked_sub(1).map_or(NOBODY, |p| p.min(255) as u8);
            }
        };
        if changed.whole {
            (0..doc.cells()).for_each(take);
        } else {
            changed.cells.iter().for_each(|&i| take(i as usize));
        }
        for n in self.nature.len()..doc.names().len() {
            self.nature.push(nature(doc.names().get(n as u16)));
        }
        if changed.whole || changed.things || changed.info {
            let tribe = |p: &doc::Player| {
                let n = names::tribe_number(Game::S3, &p.tribe)?;
                // (those of Settlers IV look like the ones they are most like)
                use People::{Amazon, Asian, Egyptian, Roman};
                [Roman, Egyptian, Asian, Amazon, Amazon, Asian, Egyptian, Roman].get(n as usize).copied()
            };
            let list = doc.info().players.iter().enumerate();
            self.scene.players = list
                .map(|(n, p)| PlayerView { color: owner_color(n as u8 + 1), ..PlayerView::new(0, tribe(p).unwrap_or(People::Roman)) })
                .collect();
            self.scene.buildings.clear();
            self.scene.settlers.clear();
            self.scene.ships.clear();
            self.scene.stacks.clear();
            doc.things().iter().for_each(|t| self.put(doc, t));
        }
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, now: &Moment) {
        if let Some(looks) = self.looks.take() {
            match View::new(&gpu.device, &gpu.queue, self.format, looks) {
                Ok(v) => self.view = Some(v),
                Err(e) => log::error!("the land of the map cannot be drawn: {e:#}"),
            }
        }
        let camera = Camera { center: [now.eye.middle.0, now.eye.middle.1], zoom: now.eye.zoom };
        self.scene.time = (now.time * 1000.0) as u64;
        self.scene.nature.clear();
        let (w, h) = now.doc.size();
        let objects = now.doc.layer(Layer::Object);
        let see = View::visible(&camera, now.eye.size, 255.0 * FILE_HEIGHT_STEP, self.scene.land.rows);
        for y in (*see.rows().start()).max(0)..=(*see.rows().end()).min(h as i32 - 1) {
            let columns = see.columns(y);
            for x in (*columns.start()).max(0)..=(*columns.end()).min(w as i32 - 1) {
                let object = objects.get(y as usize * w as usize + x as usize).map_or(0, |o| *o as usize);
                if object != 0
                    && let Some(Some(what)) = self.nature.get(object)
                {
                    self.scene.nature.push(NatureView { x: x as u16, y: y as u16, what: *what });
                }
            }
        }
        if let Some(view) = &mut self.view {
            view.prepare(&gpu.device, &gpu.queue, &self.scene, camera, now.eye.size);
        }
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut pass = pass(&mut encoder, target, true);
        if let Some(view) = &self.view {
            view.draw(&mut pass);
        }
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
    }

    fn has_pictures(&self) -> bool {
        true
    }

    fn picture(&mut self, name: &str) -> Option<Image> {
        let (looks, mut parts) = (self.looks()?, Parts::default());
        let look = looks.get(ask(looks, name, &mut parts)?);
        small::together(&parts.list.iter().filter_map(|p| piece(look, p)).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_view_s3::grid::to_land;

    #[test]
    fn the_view_puts_points_where_the_editor_expects_them() {
        let doc = Document::new(Game::S3, 0, 32, 32).unwrap();
        let grid = doc.grid();
        for i in 0..doc.cells() {
            let (x, y) = grid.xy(i);
            let (px, py) = MEASURE.flat(grid.hex(i));
            assert_eq!([px, py - 7.0 * MEASURE.lift], to_land(x as f32, y as f32, 7.0), "{x} {y}");
        }
    }

    #[test]
    fn everything_the_editor_plants_can_be_drawn() {
        for s in crate::look::stocks(Game::S3, 0) {
            for (name, _) in &s.mix {
                assert!(nature(name).is_some(), "{name}");
            }
        }
    }
}
