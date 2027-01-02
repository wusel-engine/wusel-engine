// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The pictures of The Settlers II, read from the player's own copy. It has an
//! answer to every question of [`Look`].
//!
//! Which picture belongs to what is in [`wusel_formats_s2::content`]; here is
//! when each one is shown: lengths of animations, extras on buildings, people
//! at work.

mod buildings;
mod fights;
mod people;

use crate::look::*;
use crate::scene::Player;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use wusel_drawings::{Art, land};
use wusel_drawings::wares::{self, Ware};
use wusel_formats_s2::archive::Archive;
use wusel_formats_s2::bob::Bob;
use wusel_formats_s2::content::{self, AnimalPictures, Building, Good, MapPicture, Nation, Sprite};
use wusel_formats_s2::extra;
use wusel_formats_s2::palette::{Palette, PaletteAnim};
use wusel_formats_s2::picture::{self, Picture};
use wusel_formats_s2::shade::ShadeTable;
use wusel_formats_s2::terrain::{self, Landscape, Rect, Road, Shape, Terrain, Textures, Triangle};
use wusel_formats_s2::{Error, resolve};

/// The light of shadows.
const SHADOW: u8 = 36;
/// The unit in which the original's loops are measured, milliseconds.
const LOOP: u32 = 630;

// Where a picture comes from: the upper half of a `PictureId`. The lower half
// is the number in the archive.
const MAP: u32 = 0;
/// One archive per nation, 1-4.
const NATIONS: u32 = 1;
/// Archives of the campaign, 5-10.
const MISSIONS: u32 = 5;
const WORK: u32 = 11;
const BOAT: u32 = 12;
const SHIP: u32 = 13;
const ARCHIVES: usize = 14;
/// Shadow pictures of the map archive that are drawn in a colour of their own:
/// smoke, and the ground under a fire.
const SHAPE: u32 = 14;
/// The gateway with its moving colours; the number is the step.
const GATEWAY: u32 = 15;
/// Walking people, put together from body and overlay. The number is made by
/// [`figure`].
const JOB: u32 = 16;
const CARRIER: u32 = 17;
/// What comes with the engine, for the addons.
const EXTRA: u32 = 18;
/// Our own drawings of buildings. The number is made by [`buildings::own_id`].
const OWN: u32 = 19;
/// Our own drawings of what grows and lies on the land. The number is made by [`land_id`].
const OWN_LAND: u32 = 20;
/// And of people and pack animals. The number is made by [`people::clothes_id`].
const OWN_FOLK: u32 = 21;
/// And of wares. The number is made by [`ware_id`].
const OWN_WARE: u32 = 22;
/// And of people at work outside. The number is made by [`people::busy_id`].
const OWN_WORK: u32 = 23;

/// Colours of the gateway that move.
const GATEWAY_COLORS: PaletteAnim =
    PaletteAnim { active: true, up: true, rate: 0, first: 248, last: 251 };

fn id(source: u32, number: usize) -> PictureId {
    PictureId((source as u64) << 32 | number as u64)
}

/// `picture`: 0 the thing, 1 its shadow.
fn land_id(thing: land::Thing, stage: u8, picture: usize) -> PictureId {
    id(OWN_LAND, (thing as usize) << 8 | usize::from(stage & 127) << 1 | picture)
}

fn land_image(number: usize) -> Option<Image> {
    let (it, shadow) = land::find(*land::Thing::ALL.get(number >> 8)?, (number >> 1 & 127) as u8);
    let picture = if number & 1 == 0 { it } else { shadow };
    let p = picture.get();
    Some(Image { width: p.width, height: p.height, origin: picture.origin, rgba: p.rgba.clone(), player: None })
}

fn ware_id(ware: Ware, place: wares::Place) -> PictureId {
    id(OWN_WARE, ware.number() << 2 | place as usize)
}

fn ware_image(number: usize) -> Option<Image> {
    let place = [wares::Place::Window, wares::Place::Flag, wares::Place::Basket].into_iter().nth(number & 3)?;
    let cut = Ware::all().nth(number >> 2)?.picture(place);
    let p = cut.pixels;
    Some(Image { width: p.width, height: p.height, origin: cut.origin, rgba: p.rgba, player: None })
}

fn map(number: usize) -> PictureId {
    id(MAP, number)
}

fn work(number: usize) -> PictureId {
    id(WORK, number)
}

fn of(nation: Nation, number: usize) -> PictureId {
    id(NATIONS + nation as u32, number)
}

fn figure(source: u32, set: usize, fat: bool, dir: Direction, step: usize) -> PictureId {
    id(source, set << 7 | (fat as usize) << 6 | (dir as usize) << 3 | step % 8)
}

/// Shadow and picture of a sprite of one archive.
fn sprite(out: &mut Parts, source: u32, sprite: Sprite, x: f32, y: f32) {
    if let Some(shadow) = sprite.shadow {
        out.shadow(id(source, shadow)).at(x, y);
    }
    out.push(id(source, sprite.picture)).at(x, y);
}

/// A good as it is seen on the land, also those of the addons.
fn ware(out: &mut Parts, good: Good, place: extra::Place, x: f32, y: f32) {
    let own = |good: Good| match place {
        extra::Place::Icon => good.icon(),
        extra::Place::Flag => good.at_flag(),
        extra::Place::Donkey => good.on_donkey(),
    };
    match extra::good(good, place) {
        None => out.push(map(own(good))).at(x, y),
        Some(extra::Thing::Own(n)) => out.push(id(EXTRA, n)).at(x, y),
        Some(extra::Thing::Like(like, tint)) => out.push(map(own(like))).at(x, y).tint(tint),
    };
}

/// Both parts a little see-through, for things that appear or disappear.
fn faded(out: &mut Parts, s: Sprite, alpha: f32) {
    faded_of(out, MAP, s, alpha);
}

fn faded_of(out: &mut Parts, source: u32, s: Sprite, alpha: f32) {
    let first = out.list.len();
    sprite(out, source, s, 0.0, 0.0);
    for part in &mut out.list[first..] {
        part.alpha(alpha);
    }
}

pub struct S2Look {
    landscape: Landscape,
    palette: Palette,
    archives: Vec<Option<Archive>>,
    jobs: Bob,
    carriers: Bob,
    textures: Textures,
    /// Some copies of the game come without it.
    shades: Option<ShadeTable>,
    national_catapults: AtomicBool,
}

impl S2Look {
    /// `root` is the folder with `DATA` and `GFX`.
    pub fn open(root: &Path, landscape: Landscape) -> anyhow::Result<Self> {
        let open = |file: &str| -> anyhow::Result<Archive> {
            let path = resolve(root, file);
            Archive::open(&path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
        };
        let bob = |file: &str| -> anyhow::Result<Bob> {
            let missing = || Error::Invalid(format!("{file} is empty"));
            Ok(open(file)?.bob().ok_or_else(missing)?.clone())
        };
        let mut archives = vec![Some(open(landscape.map_file())?)];
        for nation in Nation::ALL {
            archives.push(Some(open(nation.file(landscape.is_winter()))?));
        }
        for n in 0..6 {
            // Only maps of the campaigns need these.
            archives.push(open(&content::mission_file(n)).ok());
        }
        for file in [content::WORK_ARCHIVE, content::BOAT_ARCHIVE, content::SHIP_ARCHIVE] {
            archives.push(Some(open(file)?));
        }
        debug_assert_eq!(archives.len(), ARCHIVES);
        // The game's screen had 256 colours, so land and pictures share the
        // landscape's palette. The one in the texture file differs a little in
        // Greenland and does not fit the light table.
        let number = 5 + landscape as usize;
        let palette = format!("GFX/PALETTE/PAL{number}.BBM");
        let shades = resolve(root, &format!("DATA/TEXTURES/GOU{number}.DAT"));
        let shades = if shades.exists() { Some(ShadeTable::open(&shades)?) } else { None };
        Ok(Self {
            landscape,
            palette: Palette::open(&resolve(root, &palette))?,
            archives,
            jobs: bob(content::JOBS_BOB)?,
            carriers: bob(content::CARRIER_BOB)?,
            textures: Textures::open(root, landscape)?,
            shades,
            national_catapults: AtomicBool::new(false),
        })
    }

    /// Every nation's catapults have wood of their own color. (The game has one picture for all.)
    pub fn national_catapults(&self, on: bool) {
        self.national_catapults.store(on, Ordering::Relaxed);
    }

    /// A player with one of the game's own colours: blue, yellow, red, violet,
    /// black, green, orange, white.
    pub fn player(&self, nation: Nation, color: usize) -> Player {
        let shades = self.palette.player_ramp(color);
        Player { shades, ..Player::new(nation, shades[1]) }
    }

    fn picture(&self, source: u32, number: usize) -> Option<&Picture> {
        if source == EXTRA {
            return extra::archive().picture(number);
        }
        self.archives.get(source as usize)?.as_ref()?.picture(number)
    }
}

/// `pixels` is `None` for a picture without player colours.
fn image(picture: &Picture, palette: &Palette) -> Image {
    let base = picture.rgba(palette);
    Image {
        width: base.width,
        height: base.height,
        origin: [base.origin_x, base.origin_y],
        rgba: base.rgba,
        player: picture.rgba_player_layer().map(|l| l.rgba),
    }
}

fn area(r: Rect) -> Area {
    Area { x: r.x as f32, y: r.y as f32, width: r.width as f32, height: r.height as f32 }
}

/// The corners of a triangle of land in the texture file. The plain values are
/// those of Return to the Roots; measured in a picture of the original, the
/// textures of land begin a little further right and are a little narrower.
fn corners(terrain: &Terrain, t: Triangle) -> [[f32; 2]; 3] {
    let left = terrain.texture.x as f32 + 0.5;
    [t.tip, t.left, t.right].map(|(x, y)| {
        if terrain.shape == Shape::Overlapped {
            [left + 0.8 + (x - left) * 30.4 / 31.0, y - 0.05]
        } else {
            [x, y]
        }
    })
}

/// The part of a road's texture that the original draws from node to node.
fn road(road: Road) -> Area {
    let r = road.texture();
    Area { x: r.x as f32 + 3.25, y: r.y as f32, width: 42.25, height: r.height as f32 }
}

/// Up to how many palettes an animated ground may have.
const MAX_STEPS: usize = 64;

impl Look for S2Look {
    fn name(&self) -> &str {
        "The Settlers II"
    }

    fn files(&self) -> Option<usize> {
        // (somebody else may wear it: `wusel_looks::fitted`)
        Some(std::ptr::from_ref(self).addr())
    }

    fn image(&self, picture: PictureId) -> Option<Image> {
        let (source, n) = ((picture.0 >> 32) as u32, picture.0 as u32 as usize);
        match source {
            JOB | CARRIER => {
                let bob = if source == JOB { &self.jobs } else { &self.carriers };
                let dir = *Direction::ALL.get(n >> 3 & 7)?;
                let whole = bob.figure(n >> 7, n >> 6 & 1 != 0, dir, n & 7)?;
                Some(image(&whole, &self.palette))
            }
            SHAPE => {
                let mut shape = image(self.picture(MAP, n)?, &self.palette);
                for p in shape.rgba.chunks_exact_mut(4) {
                    let there = if p[3] > 0 { 255 } else { 0 };
                    p.copy_from_slice(&[255, 255, 255, there]);
                }
                Some(shape)
            }
            GATEWAY => {
                let palette = GATEWAY_COLORS.apply(&self.palette, n);
                Some(image(self.picture(MAP, content::map::GATEWAY.picture)?, &palette))
            }
            OWN => buildings::own_image(n),
            OWN_LAND => land_image(n),
            OWN_FOLK => people::clothes_image(n),
            OWN_WARE => ware_image(n),
            OWN_WORK => people::busy_image(n, |n| Some(image(self.picture(WORK, n)?, &self.palette))),
            _ => self.picture(source, n).map(|p| image(p, &self.palette)),
        }
    }

    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        buildings::building(self, what, at, out);
        true
    }

    fn door(&self, kind: Building, nation: Nation) -> Door {
        Door::OnWay { y: kind.door_y(nation) as f32 }
    }

    fn door_of(&self, what: &BuildingInfo) -> Door {
        match buildings::own(what) {
            Some(Art { yard: Some(yard), .. }) => Door::At(yard.door.map(f32::from)),
            Some(art) => Door::OnWay { y: art.door_y as f32 },
            None => self.door(what.kind, what.nation),
        }
    }

    fn has_own(&self, what: &BuildingInfo) -> bool {
        buildings::own(what).is_some()
    }

    fn fire(&self, what: &FireInfo, _: Moment, out: &mut Parts) -> bool {
        // Burns for two thirds of the time, one frame per game step.
        if what.progress.fraction() < 2.0 / 3.0 {
            let s = content::map::fire(what.large, what.progress.done as usize / 50);
            out.push(map(s.picture));
            // What the archive has as the fire's shadow is its smoke.
            if let Some(smoke) = s.shadow {
                out.push(id(SHAPE, smoke)).tint([16; 3]).alpha(0.75);
            }
        } else {
            out.push(map(content::map::RUINS[what.large as usize]));
        }
        true
    }

    fn flag(&self, kind: FlagKind, nation: Nation, at: Moment, out: &mut Parts) -> bool {
        let kind = match kind {
            FlagKind::Normal => content::nation::Flag::Normal,
            FlagKind::Large => content::nation::Flag::Large,
            FlagKind::Water => content::nation::Flag::Water,
        };
        let step = at.frame(8, 2 * LOOP, at.x as u32 * 3 + at.y as u32 * 5);
        let s = content::nation::flag(kind, step as usize);
        sprite(out, NATIONS + nation as u32, s, 0.0, 0.0);
        true
    }

    fn border_stone(&self, nation: Nation, out: &mut Parts) -> bool {
        // Without its shadow, as in the original.
        out.push(id(NATIONS + nation as u32, content::nation::BORDER_STONE.picture));
        true
    }

    fn settler(&self, what: &SettlerInfo, _: Moment, out: &mut Parts) -> bool {
        people::settler(what, out);
        true
    }

    fn ship(&self, what: &ShipInfo, at: Moment, out: &mut Parts) -> bool {
        // Where the flags are, by direction.
        const WAITING: [[i8; 2]; 6] = [[-1, -71], [5, -63], [-1, -70], [-3, -77], [-6, -71], [-3, -71]];
        const SAILING: [[i8; 2]; 6] = [[-1, -70], [5, -63], [5, -63], [3, -70], [0, -64], [3, -64]];
        let (ship, flags) = match what.sailing {
            true => (content::ship::sailing(what.direction), SAILING),
            false => (content::ship::waiting(what.direction), WAITING),
        };
        sprite(out, SHIP, ship, 0.0, 0.0);
        if what.loaded {
            out.push(id(SHIP, content::ship::load(what.direction)));
        }
        let [x, y] = flags[what.direction as usize].map(f32::from);
        let flag = id(SHIP, content::ship::flag(at.frame(6, LOOP, at.x as u32) as usize));
        if what.expedition {
            out.push(flag).at(x + 4.0, y + 4.0).player_color([255; 3]);
        }
        out.push(flag).at(x, y);
        true
    }

    fn ship_site(&self, percent: u8, out: &mut Parts) -> bool {
        // Keel, ribs and hull take 4, 2 and 3 of 9 parts of the work.
        let done = percent.min(100) as f32 / 100.0 * 9.0;
        for (i, (start, length)) in [(0.0, 4.0), (4.0, 2.0), (6.0, 3.0)].into_iter().enumerate() {
            let part = (done - start) / length;
            if part > 0.0 {
                out.shadow(id(SHIP, 25 + i * 2)).visible(part);
                out.push(id(SHIP, 24 + i * 2)).visible(part);
            }
        }
        true
    }

    fn good(&self, good: Good, place: GoodPlace, out: &mut Parts) -> bool {
        let place = match place {
            GoodPlace::Ground => extra::Place::Flag,
            GoodPlace::Icon => extra::Place::Icon,
        };
        ware(out, good, place, 0.0, 0.0);
        true
    }

    fn foreign_good(&self, ware: Ware, place: GoodPlace, out: &mut Parts) -> bool {
        out.push(ware_id(ware, match place {
            GoodPlace::Ground => wares::Place::Flag,
            GoodPlace::Icon => wares::Place::Window,
        }));
        true
    }

    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        let gone = |p: Option<Progress>| 1.0 - p.map_or(0.0, |p| p.fraction());
        match *what {
            NatureInfo::Tree { kind, phase } => tree(kind, phase, at, out),
            NatureInfo::Granite { kind, size } => {
                sprite(out, MAP, content::granite(kind.min(1), size), 0.0, 0.0)
            }
            NatureInfo::Grain { kind, size, growing } => {
                let grain = |size| content::grain(kind.min(1), size);
                match growing {
                    Some(p) if size < 3 => {
                        faded(out, grain(size), 1.0 - p.fraction());
                        faded(out, grain(size + 1), p.fraction());
                    }
                    _ => sprite(out, MAP, grain(size), 0.0, 0.0),
                }
            }
            NatureInfo::GrainWithering { kind, size, progress } => {
                faded(out, content::grain(kind.min(1), size), 1.0 - progress.fraction())
            }
            NatureInfo::Vine { kind, size, growing } => match growing {
                Some(p) if size < 3 => {
                    faded_of(out, EXTRA, extra::vine(kind, size), 1.0 - p.fraction());
                    faded_of(out, EXTRA, extra::vine(kind, size + 1), p.fraction());
                }
                _ => sprite(out, EXTRA, extra::vine(kind, size.min(3)), 0.0, 0.0),
            },
            NatureInfo::VineWithering { kind, size, progress } => {
                faded_of(out, EXTRA, extra::vine(kind, size), 1.0 - progress.fraction())
            }
            NatureInfo::CutVine { kind } => sprite(out, EXTRA, extra::vine(kind, 4), 0.0, 0.0),
            NatureInfo::Pile(pile) => charcoal(pile, at, out),
            NatureInfo::Ashes => {
                out.push(id(EXTRA, extra::pile::HARVEST + 6));
            }
            NatureInfo::Decoration(picture) => {
                let (source, n) = match picture {
                    MapPicture::Map(n) => (MAP, n),
                    MapPicture::First(_) => return false,
                    MapPicture::Mission { file, index } => (MISSIONS + file.min(5) as u32, index),
                };
                out.shadow(id(source, picture.shadow()));
                if (source, n) == (MAP, content::map::GATEWAY.picture) {
                    out.push(id(GATEWAY, at.frame(4, 5 * 4 * LOOP / 16, 0) as usize));
                } else {
                    out.push(id(source, n));
                }
            }
            NatureInfo::Sign { found, fading } => {
                faded(out, content::map::resource_sign(found), gone(fading))
            }
            NatureInfo::Animal { species, direction, pose, fading } => {
                let pictures = animal(species);
                let step = match pose {
                    AnimalPose::Walk { cycle } => {
                        (cycle.rem_euclid(1.0) * pictures.steps as f32) as usize
                    }
                    _ => 0,
                };
                match (pose, pictures.dead) {
                    (AnimalPose::Dead, Some(dead)) => faded(out, dead, gone(fading)),
                    _ => faded(out, pictures.walking(direction, step), gone(fading)),
                }
            }
            NatureInfo::Skeleton { kind } => {
                let n = 547 + kind.min(1) as usize;
                sprite(out, MAP, Sprite { picture: n, shadow: Some(n + 100) }, 0.0, 0.0);
            }
            NatureInfo::Drawn(thing, stage) => {
                out.shadow(land_id(thing, stage, 1));
                out.push(land_id(thing, stage, 0));
            }
        }
        true
    }

    fn shot(&self, what: &ShotInfo, out: &mut Parts) -> bool {
        let stone = content::map::CATAPULT_STONE;
        match what {
            ShotInfo::Flying { shadow: false, .. } => {
                out.push(map(stone.picture));
            }
            ShotInfo::Flying { shadow: true, .. } => {
                if let Some(shadow) = stone.shadow {
                    out.shadow(map(shadow));
                }
            }
            ShotInfo::Bursting(p) => {
                out.push(map(3102 + p.step(4) as usize));
            }
        }
        true
    }

    fn mark(&self, what: MarkInfo, out: &mut Parts) -> bool {
        use content::map as m;
        match what {
            MarkInfo::Military | MarkInfo::Target => {
                // On the lower edge of the mark, or larger in the middle of the house.
                let small = matches!(what, MarkInfo::Military);
                let sword = out.push(map(Good::Sword.icon()));
                sword.scale = if small { 0.6 } else { 1.0 };
                sword.at = if small { [7.0, -9.0] } else { [0.0, -20.0] };
                return true;
            }
            MarkInfo::Armor => {
                ware(out, Good::Armor, extra::Place::Donkey, 0.0, 0.0);
                return true;
            }
            MarkInfo::Own => return false,
            _ => {}
        }
        out.push(map(match what {
            MarkInfo::Site(site) => m::SITE_FLAG + site as usize,
            MarkInfo::Cursor(None) => m::CURSOR,
            MarkInfo::Cursor(Some(site)) => match site {
                Site::Flag => m::CURSOR_FLAG,
                Site::Hut => m::CURSOR_HUT,
                Site::House => m::CURSOR_HOUSE,
                Site::Castle => m::CURSOR_CASTLE,
                Site::Mine => m::CURSOR_MINE,
                Site::Harbor => m::CURSOR_HARBOR,
            },
            MarkInfo::Selected => m::SELECTED,
            MarkInfo::RoadEnd => m::ROAD_POINT,
            MarkInfo::RoadNext(slope) => match slope {
                0 => m::ROAD_SLOPES,
                up @ 1.. => m::ROAD_SLOPES + up.min(3) as usize,
                down => m::ROAD_SLOPES + 3 + down.max(-3).unsigned_abs() as usize,
            },
            MarkInfo::RoadBack => m::ROAD_BACK,
            MarkInfo::Range | MarkInfo::Military | MarkInfo::Target | MarkInfo::Armor => m::ROAD_POINT,
            // Nothing: these are the first game's.
            MarkInfo::RoadBlocked | MarkInfo::Beside | MarkInfo::Own => return true,
        }));
        true
    }

    fn ground(&self) -> Option<Ground> {
        let terrains = self.landscape.terrains();
        let mut animations: Vec<PaletteAnim> = Vec::new();
        for a in terrains.iter().filter_map(|t| self.textures.file.animation(t.animation? as usize)) {
            if !animations.contains(a) {
                animations.push(*a);
            }
        }
        // Water has 8 steps and lava 4: after 8 both start again.
        let steps = animations.iter().map(|a| a.steps()).max().unwrap_or(1).min(MAX_STEPS);
        let palettes = (0..steps).map(|step| {
            let still = self.palette.clone();
            animations.iter().fold(still, |p, a| a.apply(&p, step)).colors
        });
        let shades = self.shades.as_ref().map(|table| {
            let all = (0..=255u8).flat_map(|light| (0..=255u8).map(move |color| (light, color)));
            all.map(|(light, color)| table.shade(light, color)).collect()
        });
        let picture = &self.textures.file.picture;
        debug_assert_eq!(picture.kind, picture::Kind::Raw);
        // Shadows take a colour through the light table too. That is nearly the same one for all
        // the colours of water. The table of the wasteland leaves out those that move, and the
        // picture has something else beside the triangles, in its corners.
        let shadow = |water: &Terrain| {
            let (table, r) = (self.shades.as_ref()?, water.texture);
            let pixel = |x: u16, y: u16| picture.pixels[y as usize * picture.width as usize + x as usize];
            let colors: Vec<[u8; 3]> = (r.y..r.y + r.height)
                .flat_map(|y| (r.x..r.x + r.width).map(move |x| (x, y)))
                .map(|(x, y)| pixel(x, y))
                .filter(|&c| c != pixel(r.x, r.y))
                .map(|c| table.shade(SHADOW, c))
                .filter(|&c| c != 0)
                .map(|c| self.palette.colors[c as usize])
                .collect();
            let mean = |i| (colors.iter().map(|c| c[i] as usize).sum::<usize>() / colors.len()) as u8;
            (!colors.is_empty()).then(|| std::array::from_fn(mean))
        };
        Some(Ground {
            width: picture.width as u32,
            height: picture.height as u32,
            pixels: GroundPixels::Indexed {
                pixels: picture.pixels.clone(),
                palettes: palettes.collect(),
                shades,
            },
            length: 5 * steps as u32 * LOOP / 16,
            terrains: terrains
                .iter()
                .map(|t| GroundTexture {
                    terrain: t.id,
                    mapping: Mapping::Triangles {
                        upright: corners(t, t.upright()),
                        upside_down: corners(t, t.upside_down()),
                    },
                    edge: t.edge.map(area),
                    edge_over: self.landscape.all_under(t),
                    shadow: (t.kind == terrain::Kind::Water).then(|| shadow(t)).flatten(),
                    even_light: t.shape != Shape::Overlapped,
                    minimap: t.minimap,
                })
                .collect(),
            roads: [Road::Normal, Road::Upgraded, Road::Boat, Road::Mountain].map(road),
            road_width: 6.0,
            masked: None,
        })
    }
}

fn charcoal(pile: PileInfo, at: Moment, out: &mut Parts) {
    use extra::pile as p;
    let part = |out: &mut Parts, n: usize, percent: u8| {
        out.push(id(EXTRA, n)).visible(percent as f32 / 100.0);
    };
    match pile {
        PileInfo::Wood(percent) => {
            part(out, p::GROUND, 100);
            part(out, p::WOOD, percent);
        }
        PileInfo::Cover(percent) => {
            part(out, p::GROUND, 100);
            part(out, p::WOOD, 100);
            part(out, p::COVERED, percent);
        }
        PileInfo::Smouldering => {
            let (x, y) = (at.x as u32, at.y as u32);
            part(out, p::GLOWING + at.frame(2, 10 * LOOP / 8, x * 10 + y * 10) as usize, 100);
            let step = at.frame(8, 5 * LOOP / 2, (x + y) * 100) as usize;
            for (kind, dx, dy) in [(1, 21.0, -11.0), (2, -2.0, -6.0), (1, -25.0, -11.0), (3, -2.0, -35.0)] {
                out.push(id(SHAPE, content::map::smoke(kind, step))).at(dx, dy).tint([0xEE; 3]).alpha(0.6);
            }
        }
        PileInfo::Uncovering(step) => part(out, p::UNCOVERED + step.min(5) as usize, 100),
        PileInfo::Harvest(step) => part(out, p::HARVEST + step.min(5) as usize, 100),
    }
}

fn animal(species: Species) -> AnimalPictures {
    match species {
        Species::PolarBear => content::POLAR_BEAR,
        Species::WhiteRabbit => content::WHITE_RABBIT,
        Species::GreyRabbit => content::GREY_RABBIT,
        Species::Fox => content::FOX,
        Species::Stag => content::STAG,
        Species::Deer => content::DEER,
        Species::Duck => content::DUCK,
        Species::Sheep => content::SHEEP,
    }
}

fn tree(kind: u8, phase: TreePhase, at: Moment, out: &mut Parts) {
    let kind = kind.min(8);
    match phase {
        TreePhase::Grown => {
            // Every tree sways a little differently.
            let (x, y) = (at.x as u32, at.y as u32);
            let length = (7 - x % 2) * LOOP / (3 + y % 3);
            let step = at.frame(8, length, x * y * 10 * kind as u32);
            sprite(out, MAP, content::tree(kind, step as u8), 0.0, 0.0);
        }
        TreePhase::Young { size, growing } => {
            let size = size.min(2);
            match growing {
                Some(p) => {
                    faded(out, content::tree(kind, 8 + size), 1.0 - p.fraction());
                    let next = if size == 2 { 0 } else { 9 + size };
                    faded(out, content::tree(kind, next), p.fraction());
                }
                None => sprite(out, MAP, content::tree(kind, 8 + size), 0.0, 0.0),
            }
        }
        TreePhase::Falling(p) => {
            let phase = match (p.fraction() * 9.0) as u32 {
                0..4 => 11,
                4..7 => 12,
                _ => 13,
            };
            sprite(out, MAP, content::tree(kind, phase), 0.0, 0.0);
        }
        TreePhase::Lying => sprite(out, MAP, content::tree(kind, 14), 0.0, 0.0),
    }
}
