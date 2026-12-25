// SPDX-License-Identifier: GPL-3.0-or-later

//! Tribes of The Settlers III in the picture of The Settlers IV: a player whose guise is one of
//! them ([`wusel_match::Match::guise`]) has its buildings, settlers, goods, machines and ships,
//! from the user's own copy of that game. Rules, ground plans and places stay those of the tribe
//! of Settlers IV that he plays; only the pictures change.
//!
//! [`wusel_looks::s3_for_s4`] says what shows what, [`S3Look`] which pictures that takes. A point
//! of the land is 16 x 9 pixels in Settlers III and 24 x 12 here, and its people are smaller in
//! the same measure: everything is enlarged by [`SCALE`], buildings a little more or less so that
//! they cover the ground of the one they stand for ([`Fit`]). The enlarged pictures lie beside
//! those of Settlers IV in the same atlas and are sorted together with them.

use crate::gpu::Gpu;
use crate::landscape::{TILE_H, TILE_W};
use crate::objects::SpriteCache;
use crate::scene::Draw;
use crate::sprite::{Atlas, Batch, SpriteRef};
use crate::ui::guise::Shown;
use std::collections::HashMap;
use wusel_drawings::{Picture, Pixels, people::{Cut, Frame, Tribe}};
use wusel_drawings::sheet::Sheet;
use wusel_drawings::small::{self, FALLS, Small};
use wusel_formats::defines::SETTLER_TYPES;
use wusel_formats::own;
use wusel_formats::gamedata::BuildingInfo as Plan;
use wusel_formats::gfx::GfxFile;
use wusel_formats_s3::contents::{Action, Building, Direction, Good, People, Settler};
use wusel_game::entity::{Activity, Building as House, Entity, Kind, RoleState};
use wusel_game::game::{Game, MS_PER_TICK};
use wusel_game::grid::Pos;
use wusel_game::vehicle::{Vehicle, vt};
use wusel_looks::s3_for_s4::{self as same, figures::{self, Shot}};
use wusel_match::{GameId, Match, files};
use wusel_view_s3::look::{
    BuildingInfo, EffectInfo, Image, Look, Moment, Part, Parts, PictureId, SettlerInfo, ShipInfo, ShipLayer, Stage,
};
use wusel_view_s3::s3look::S3Look;
use wusel_view_s3::grid;

/// Pixels of Settlers IV for one of Settlers III.
pub const SCALE: f32 = 1.5;
/// How much smaller and larger than that a building may become to fit its site.
const SMALLER: f32 = 0.85;
const LARGER: f32 = 1.25;
/// Ticks of one round of walking (two steps), and of a puff of smoke.
const WALK: f32 = 12.0;
const SMOKE: f32 = 26.0;
/// Colour of a picture without parts in the player's colour.
const PLAIN: u8 = u8::MAX;
/// "Colour" of a picture without any: what cannot be built.
const GREY: u8 = u8::MAX - 1;

/// Which people of Settlers III each player looks like here, by his number (0 is nobody).
#[derive(Default, Clone)]
pub struct Whose(Vec<Option<People>>);

impl Whose {
    /// Nobody has a guise if this computer has no Settlers III.
    pub fn of(m: &Match, sprites: &mut SpriteCache) -> Self {
        let guises: Vec<Option<People>> = (0..=m.players()).map(|p| people_of(m, p)).collect();
        if guises.iter().any(Option::is_some) && sprites.faces().is_some() { Self(guises) } else { Self::default() }
    }

    pub fn get(&self, player: u8) -> Option<People> {
        self.0.get(player as usize).copied().flatten()
    }

    pub fn nobody(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    /// Everybody by number.
    pub fn all(self) -> Vec<Option<People>> {
        self.0
    }
}

/// The people that `player` looks like: the one chosen before the match or the one he is, or with
/// the option the one that goes with his tribe.
pub fn people_of(m: &Match, player: u8) -> Option<People> {
    if player == 0 {
        return None;
    }
    let usual = || m.tribe(player).usual_variant(GameId::S3).filter(|_| crate::options::value("look_tribes") == 1);
    let tribe = m.tribe(player);
    let own = || tribe.is_adopted().then(|| tribe.home());
    let guise = m.guise(player).or_else(own).or_else(usual)?;
    (guise.game == GameId::S3).then(|| same::people(guise.number)).flatten()
}

/// Whether what somebody of a people shoots is seen as a net: the special fighters of the Amazons
/// stand for the ones with blowguns, whose victims cannot move either.
pub fn throws_nets(people: Option<People>, missile: u8) -> bool {
    people == Some(People::Amazon) && missile == wusel_game::military::missile::DART
}

/// A picture, its size in 1/64 and the player's colour in it.
type Key = (PictureId, u16, u8);

/// A picture of one of our own figures: the address of its move, row, frame and the player's colour in it.
type FigureKey = (usize, usize, usize, u8);

/// How a building of Settlers III lies on the site of one of Settlers IV.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub scale: f32,
    /// Where its point goes, in pixels from the point of the other one.
    pub at: [f32; 2],
}

/// Left, top, right, bottom.
type Bounds = [f32; 4];

/// The pictures of Settlers III as they are needed here.
pub struct Faces {
    look: S3Look,
    /// The colours of the players.
    worn: crate::worn::Worn,
    sprites: HashMap<Key, Option<SpriteRef>>,
    /// Shadow and body; those of plants have no row and frame.
    figures: HashMap<FigureKey, [Option<SpriteRef>; 2]>,
    fits: HashMap<(People, u8, u16), Option<Fit>>,
    parts: Parts,
}

impl Faces {
    pub fn open() -> Option<Self> {
        let folder = files::folder(GameId::S3)?;
        match S3Look::open(&folder) {
            Ok(look) => Some(Self { look, sprites: HashMap::new(), figures: HashMap::new(), fits: HashMap::new(), parts: Parts::default(), worn: Default::default() }),
            Err(e) => {
                log::warn!("no graphics of The Settlers III: {e:#}");
                None
            }
        }
    }

    fn sprite(&mut self, card: Card, atlas: &mut Atlas, part: &Part, scale: f32, color: u8) -> Option<SpriteRef> {
        let color = if part.shadow { PLAIN } else { color };
        let size = (scale * part.scale * 64.0).round() as u16;
        let key = |color| (part.picture, size, color);
        if let Some(s) = self.sprites.get(&key(color)) {
            return *s;
        }
        let image = self.look.image(part.picture).filter(|i| i.width > 0 && i.height > 0);
        let sprite = image.map(|image| {
            let shown = if color >= GREY { 0 } else { color };
            let mut rgba = painted(&image, self.worn.rgb(shown), part.shadow);
            if color == GREY {
                bleach(&mut rgba);
            }
            let (rgba, [w, h], offset) = enlarged(&rgba, &image, f32::from(size) / 64.0);
            (atlas.add(card.0, card.1, w, h, &rgba, offset), image.player.is_some() || color == GREY)
        });
        if sprite.is_none_or(|s| !s.1) {
            self.sprites.insert(key(PLAIN), sprite.map(|s| s.0));
        }
        self.sprites.insert(key(color), sprite.map(|s| s.0));
        sprite.map(|s| s.0)
    }

    /// Shadow and body of one of our own figures.
    fn figure(&mut self, card: Card, atlas: &mut Atlas, shot: &Shot, color: u8) -> [Option<SpriteRef>; 2] {
        let key = (std::ptr::from_ref(shot.act) as usize, shot.row, shot.frame, color);
        if let Some(s) = self.figures.get(&key) {
            return *s;
        }
        let frame = shot.act.frame(shot.row, shot.frame);
        let shown = if color >= GREY { 0 } else { color };
        let mut body = dressed(&frame, shot.tribe, self.worn.rgb(shown));
        if color == GREY {
            bleach(&mut body.rgba);
        }
        let shadow = image_of(&frame.shadow);
        let dark = painted(&shadow, [0; 3], true);
        let sprites = [(&shadow, &dark), (&body, &body.rgba)].map(|(image, rgba)| {
            let (rgba, [w, h], offset) = (image.width > 0 && image.height > 0).then(|| enlarged(rgba, image, SCALE))?;
            Some(atlas.add(card.0, card.1, w, h, &rgba, offset))
        });
        self.figures.insert(key, sprites);
        sprites
    }

    /// A frame of one of our own effects.
    fn small(&mut self, card: Card, atlas: &mut Atlas, sheet: &'static Sheet, frame: usize) -> Option<SpriteRef> {
        let key = (std::ptr::from_ref(sheet) as usize, 0, frame, PLAIN);
        let sprites = self.figures.entry(key).or_insert_with(|| {
            let image = image_of(&sheet.frame(0, frame).body);
            let body = (image.width > 0 && image.height > 0).then(|| {
                let (rgba, [w, h], offset) = enlarged(&painted(&image, [0; 3], false), &image, SCALE);
                atlas.add(card.0, card.1, w, h, &rgba, offset)
            });
            [None, body]
        });
        sprites[1]
    }

    /// Shadow and picture of one of our own plants.
    fn plant(&mut self, card: Card, atlas: &mut Atlas, [shadow, plant]: [&'static Picture; 2]) -> [Option<SpriteRef>; 2] {
        let key = (std::ptr::from_ref(plant) as usize, 0, 0, PLAIN);
        *self.figures.entry(key).or_insert_with(|| {
            [shadow, plant].map(|p| {
                let Pixels { width, height, ref rgba } = *p.get();
                let image = Image { width, height, origin: p.origin, rgba: rgba.clone(), player: None };
                let rgba = painted(&image, [0; 3], p.shadow);
                let (rgba, [w, h], offset) = (width > 0 && height > 0).then(|| enlarged(&rgba, &image, SCALE))?;
                Some(atlas.add(card.0, card.1, w, h, &rgba, offset))
            })
        })
    }

    /// What a building of Settlers III covers without its shadow, in its own pixels.
    fn body(&mut self, what: &BuildingInfo) -> Option<Bounds> {
        let mut parts = Parts::default();
        if !self.look.building(what, Moment::default(), &mut parts) {
            return None;
        }
        let all = parts.list.iter().filter(|p| !p.shadow).filter_map(|p| {
            let image = self.look.image(p.picture)?;
            let b = bounds(image.width, &image.rgba, |p| p[3] > 0)?;
            let [x, y] = [0, 1].map(|i| p.at[i] - image.origin[i] as f32 * p.scale);
            Some([b[0] * p.scale + x, b[1] * p.scale + y, b[2] * p.scale + x, b[3] * p.scale + y])
        });
        all.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    }

    /// `plan` and `gfx`: of the building of Settlers IV and its tribe.
    fn fit(&mut self, what: &BuildingInfo, tribe: u8, btype: u16, plan: &Plan, gfx: &GfxFile) -> Option<Fit> {
        let key = (what.people, tribe, btype);
        if let Some(fit) = self.fits.get(&key) {
            return *fit;
        }
        let finished = BuildingInfo { stage: Stage::Finished, working: false, metal: None, ..*what };
        let theirs = self.body(&finished);
        let fit = ours(gfx, btype).zip(theirs).map(|(ours, theirs)| {
            let (dx, dy) = (plan.door.0 as f32, plan.door.1 as f32);
            let door = [dx * TILE_W - dy * TILE_W / 2.0, dy * TILE_H];
            fitted(ours, door, theirs, door_of(what))
        });
        self.fits.insert(key, fit);
        fit
    }
}

/// How the button of a spell looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpellLook {
    Plain,
    /// Under the mouse, or chosen.
    Chosen,
    /// There is not enough mana for it.
    Grey,
}

/// The graphics card.
type Card<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

impl SpriteCache {
    /// What a panel shows, by Settlers III: its pictures and where they go; none if there is none.
    /// `grey`: one cannot have it now.
    pub fn icon(&mut self, card: Card, what: Shown, people: People, color: u8, grey: bool) -> Vec<(SpriteRef, [f32; 2])> {
        let color = if grey { GREY } else { color };
        match what {
            Shown::House(btype) => {
                let Some(house) = same::building(btype, people) else { return Vec::new() };
                let what = BuildingInfo { own: house.own, ..BuildingInfo::new(house.kind, people) };
                self.still(card, color, |look, parts| look.building(&what, Moment::default(), parts))
            }
            Shown::Settler(stype) => {
                if let Some(shot) = own::name(SETTLER_TYPES, own::SETTLER_TYPES, i32::from(stype)).and_then(|name| figures::standing(name, people)) {
                    return self.standing(card, &shot, color);
                }
                let Some(kind) = same::settler(stype, people) else { return Vec::new() };
                let what = SettlerInfo { kind, people, action: Action::NoAction, direction: Direction::SouthWest, good: Good::NoMaterial, progress: 0.0 };
                self.still(card, color, |look, parts| look.settler(&what, parts))
            }
            Shown::Good(number) => {
                let Some(good) = same::other_good(number, people) else { return Vec::new() };
                // our own are as large as those of the panels, the others stand on the land
                let icon = self.shown(card, color, 1.0, |look, parts| look.icon(good, 32, false, parts));
                if icon.is_empty() { self.still(card, color, |look, parts| look.stack(good, 1, parts)) } else { icon }
            }
        }
    }

    /// Our own button of a spell, 48 x 34 pixels. It needs no files of Settlers III.
    pub fn spell(&mut self, card: Card, spell: small::Spell, how: SpellLook) -> Option<SpriteRef> {
        let (number, sheet) = small::spell(spell, 34)?;
        let atlas = &mut self.atlas;
        let sprite = self.spells.entry((number, how)).or_insert_with(|| {
            let mut image = image_of(&sheet.frame(0, usize::from(how == SpellLook::Chosen)).body);
            if how == SpellLook::Grey {
                bleach(&mut image.rgba);
            }
            // (both frames lie in the same square, whatever is empty around them)
            atlas.add(card.0, card.1, image.width, image.height, &image.rgba, image.origin.map(|v| -v as f32))
        });
        Some(*sprite)
    }

    /// A machine or ship for the panels, seen from the side.
    pub fn machine(&mut self, card: Card, vtype: u8, people: People, color: u8) -> Vec<(SpriteRef, [f32; 2])> {
        let ours = match vtype {
            vt::CART => figures::standing("trade cart", people),
            vt::WARSHIP => figures::standing("warship", people),
            _ => None,
        };
        if let Some(shot) = ours {
            return self.standing(card, &shot, color);
        }
        let direction = same::direction(0);
        let ship = |kind| ShipInfo { kind, people, direction, sailing: false };
        self.still(card, color, |look, parts| match vtype {
            vt::WARMACHINE => {
                let kind = same::machine(people);
                look.settler(&SettlerInfo { kind, people, action: Action::NoAction, direction, good: Good::NoMaterial, progress: 0.0 }, parts)
            }
            vt::FERRY | vt::TRANSPORT | vt::WARSHIP => {
                let what = ship(if vtype == vt::FERRY { Settler::Ferry } else { Settler::CargoShip });
                [ShipLayer::Hull, ShipLayer::Sail, ShipLayer::Front].map(|layer| look.ship(&what, layer, parts)).contains(&true)
            }
            _ => false,
        })
    }

    fn standing(&mut self, card: Card, shot: &Shot, color: u8) -> Vec<(SpriteRef, [f32; 2])> {
        if self.faces().is_none() {
            return Vec::new();
        }
        let Self { atlas, faces: Some(Some(faces)), .. } = self else { return Vec::new() };
        faces.figure(card, atlas, shot, color)[1].map(|s| (s, [0.0; 2])).into_iter().collect()
    }

    /// The pictures of something that stands still, without its shadow; none if there are none.
    fn still(&mut self, card: Card, color: u8, ask: impl FnOnce(&S3Look, &mut Parts) -> bool) -> Vec<(SpriteRef, [f32; 2])> {
        self.shown(card, color, SCALE, ask)
    }

    fn shown(&mut self, card: Card, color: u8, scale: f32, ask: impl FnOnce(&S3Look, &mut Parts) -> bool) -> Vec<(SpriteRef, [f32; 2])> {
        if self.faces().is_none() {
            return Vec::new();
        }
        let Self { atlas, faces: Some(Some(faces)), .. } = self else { return Vec::new() };
        let mut parts = Parts::default();
        ask(&faces.look, &mut parts);
        let visible = parts.list.iter().filter(|p| !p.shadow);
        visible.filter_map(|p| Some((faces.sprite(card, atlas, p, scale, color)?, p.at.map(|v| v * scale)))).collect()
    }

    /// The pictures of Settlers III; opened when somebody asks for them first.
    pub fn faces(&mut self) -> Option<&mut Faces> {
        let worn = &self.worn;
        self.faces.get_or_insert_with(|| Faces::open().map(|f| Box::new(Faces { worn: worn.clone(), ..f }))).as_deref_mut()
    }
}

/// The door of a building of Settlers III in its pixels.
fn door_of(what: &BuildingInfo) -> Option<[f32; 2]> {
    use wusel_s3::{data, kinds};
    if let Some(door) = what.own.and_then(|own| same::own_door(own, what.people)) {
        return Some(door);
    }
    let kind = kinds::BuildingKind::from_name(what.kind.name())?;
    let people = kinds::People::from_name(what.people.name())?;
    let (x, y) = data::building(people, kind)?.door;
    Some(grid::to_land(x as f32, y as f32, 0.0))
}

/// What a finished building of Settlers IV covers without its shadow.
fn ours(gfx: &GfxFile, btype: u16) -> Option<Bounds> {
    let layers = gfx.building_layers(btype as usize)?;
    let image = gfx.image_for(gfx.layer_frames(layers.start + 1)?.0, 0).ok()?;
    let k = if image.half_scale() { 0.5 } else { 1.0 };
    // (its shadow is black with half the alpha)
    let b = bounds(image.width, &image.rgba, |p| p[3] == 255)?;
    let (x, y) = (-image.left as f32, -image.top as f32);
    Some([(b[0] + x) * k, (b[1] + y) * k, (b[2] + x) * k, (b[3] + y) * k])
}

fn bounds(width: u32, rgba: &[u8], covers: impl Fn(&[u8]) -> bool) -> Option<Bounds> {
    let mut b: Option<[u32; 4]> = None;
    for (i, _) in rgba.chunks_exact(4).enumerate().filter(|(_, p)| covers(p)) {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let [l, t, r, d] = b.unwrap_or([x, y, x, y]);
        b = Some([l.min(x), t.min(y), r.max(x), d.max(y)]);
    }
    b.map(|[l, t, r, d]| [l as f32, t as f32, r as f32 + 1.0, d as f32 + 1.0])
}

/// As wide as the building that stood there, door on door, but never far beside its site.
fn fitted(ours: Bounds, door: [f32; 2], theirs: Bounds, their_door: Option<[f32; 2]>) -> Fit {
    let width = |b: Bounds| b[2] - b[0];
    let wanted = width(ours) / (width(theirs) * SCALE).max(1.0);
    let scale = SCALE * wanted.clamp(SMALLER, LARGER);
    // where its middle and its foot would lie on those of the other one
    let middle = (ours[0] + ours[2]) / 2.0 - (theirs[0] + theirs[2]) / 2.0 * scale;
    let foot = ours[3] - theirs[3] * scale;
    let play = [TILE_W, TILE_H];
    let near = |wanted: f32, center: f32, play: f32| wanted.clamp(center - play, center + play);
    let at = match their_door {
        Some(d) => [near(door[0] - d[0] * scale, middle, play[0]), near(door[1] - d[1] * scale, foot, play[1])],
        None => [middle, foot],
    };
    Fit { scale, at: at.map(f32::round) }
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn bleach(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let light = p[..3].iter().map(|&c| u32::from(c)).sum::<u32>() / 3;
        p[..3].fill(light as u8);
    }
}

fn image_of(cut: &Cut) -> Image {
    let Pixels { width, height, ref rgba } = cut.pixels;
    Image { width, height, origin: cut.origin, rgba: rgba.clone(), player: None }
}

/// A figure with its cloth in the player's colour, without its shadow.
fn dressed(frame: &Frame, tribe: Tribe, color: [u8; 3]) -> Image {
    let layers = [&frame.player, &frame.body].into_iter().filter(|c| c.pixels.width > 0);
    let edges = |c: &Cut| {
        let [x, y] = c.origin.map(|v| -v);
        [x, y, x + c.pixels.width as i32, y + c.pixels.height as i32]
    };
    let all = layers.clone().map(edges).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let [left, top, right, bottom] = all.unwrap_or_default();
    let (width, height) = ((right - left) as u32, (bottom - top) as u32);
    let mut rgba = vec![0; (width * height * 4) as usize];
    for cut in layers {
        let [x, y, ..] = edges(cut);
        for (i, p) in cut.pixels.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0) {
            let (cx, cy) = (i as u32 % cut.pixels.width, i as u32 / cut.pixels.width);
            let at = ((((y - top) as u32 + cy) * width + (x - left) as u32 + cx) * 4) as usize;
            let rgb = if std::ptr::eq(cut, &frame.player) { tribe.dye(p[0], color) } else { [p[0], p[1], p[2]] };
            rgba[at..at + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    Image { width, height, origin: [-left, -top], rgba, player: None }
}

/// The picture with the player's parts in his colour; a shadow as dark as those of Settlers IV.
fn painted(image: &Image, color: [u8; 3], shadow: bool) -> Vec<u8> {
    let mut rgba = image.rgba.clone();
    if shadow {
        for p in rgba.chunks_exact_mut(4) {
            let a = if p[3] > 0 { 200 } else { 0 };
            p.copy_from_slice(&[0, 0, 0, a]);
        }
        return rgba;
    }
    if let Some(player) = &image.player {
        let color = color.map(|c| to_linear(f32::from(c) / 255.0));
        for (p, layer) in rgba.chunks_exact_mut(4).zip(player.chunks_exact(4)) {
            if layer[3] > 0 {
                for c in 0..3 {
                    let light = to_linear(f32::from(layer[c]) / 255.0) * color[c];
                    p[c] = (to_srgb(light) * 255.0).round() as u8;
                }
                p[3] = 255;
            }
        }
    }
    rgba
}

/// Weights of the four pixels around a place `t` (0-1) between the middle two: Catmull-Rom.
fn weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        (-t + 2.0 * t2 - t3) / 2.0,
        (2.0 - 5.0 * t2 + 3.0 * t3) / 2.0,
        (t + 4.0 * t2 - 3.0 * t3) / 2.0,
        (t3 - t2) / 2.0,
    ]
}

/// The picture `scale` times as large, its size and the place of its corner from the point it
/// stands on. The corner lies on a whole pixel.
fn enlarged(rgba: &[u8], image: &Image, scale: f32) -> (Vec<u8>, [u32; 2], [f32; 2]) {
    let size = [image.width as i32, image.height as i32];
    let start = [0, 1].map(|i| (-image.origin[i] as f32 * scale).floor());
    let end = [0, 1].map(|i| ((size[i] - image.origin[i]) as f32 * scale).ceil());
    let [w, h] = [0, 1].map(|i| ((end[i] - start[i]) as u32).max(1));
    // for every column and row: the first of its four pixels and their weights
    let line = |i: usize, count: u32| -> Vec<(i32, [f32; 4])> {
        let at = |n: u32| (start[i] + n as f32 + 0.5) / scale + image.origin[i] as f32 - 0.5;
        (0..count).map(|n| (at(n).floor() as i32 - 1, weights(at(n) - at(n).floor()))).collect()
    };
    let (columns, rows) = (line(0, w), line(1, h));
    // colours weighted with their alpha, first along the rows, then along the columns
    let source = |x: i32, y: i32| -> [f32; 4] {
        if x < 0 || y < 0 || x >= size[0] || y >= size[1] {
            return [0.0; 4];
        }
        let p = &rgba[(y * size[0] + x) as usize * 4..][..4];
        let a = f32::from(p[3]) / 255.0;
        [f32::from(p[0]) * a, f32::from(p[1]) * a, f32::from(p[2]) * a, a]
    };
    let mix = |from: i32, by: &[f32; 4], get: &dyn Fn(i32) -> [f32; 4]| {
        let mut sum = [0.0; 4];
        for (n, k) in by.iter().enumerate() {
            let p = get(from + n as i32);
            for c in 0..4 {
                sum[c] += p[c] * k;
            }
        }
        sum
    };
    let mut wide = Vec::with_capacity((w as i32 * size[1]) as usize);
    for y in 0..size[1] {
        wide.extend(columns.iter().map(|(from, by)| mix(*from, by, &|x| source(x, y))));
    }
    // (a shadow is not opaque anywhere)
    let solid = opacity(rgba) >= 1.0;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for (from, by) in &rows {
        for x in 0..w as i32 {
            let get = |y: i32| if y < 0 || y >= size[1] { [0.0; 4] } else { wide[(y * w as i32 + x) as usize] };
            let p = mix(*from, by, &get);
            let a = p[3].clamp(0.0, 1.0);
            // edges nearly as hard as those of the pictures beside them
            let hard = ((a - 0.5) * 2.0 + 0.5).clamp(0.0, 1.0);
            // (by the alpha as it came out, which can be a little above 1 inside of an edge)
            let color = |c: usize| if a > 0.01 { (p[c] / p[3]).round().clamp(0.0, 255.0) as u8 } else { 0 };
            let alpha = if solid { hard } else { a };
            out.extend([color(0), color(1), color(2), (alpha * 255.0).round() as u8]);
        }
    }
    (out, [w, h], start)
}

/// The largest alpha of a picture, 0 to 1.
fn opacity(rgba: &[u8]) -> f32 {
    f32::from(rgba.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0)) / 255.0
}

/// Where a thing of Settlers III goes in this frame.
#[derive(Clone, Copy)]
pub struct Spot {
    pub at: [f32; 2],
    pub order: (u32, u32),
    pub tint: [u8; 4],
    /// Player whose colour it has, counted from 0.
    pub color: u8,
}

impl Spot {
    fn moved(self, [x, y]: [f32; 2]) -> Self {
        Self { at: [self.at[0] + x, self.at[1] + y], ..self }
    }

    /// Drawn as if it stood so many rows of Settlers III nearer to the viewer.
    fn nearer(self, rows: f32) -> Self {
        let rows = (rows * grid::ROW_HEIGHT * SCALE / TILE_H).round() as i32;
        if self.order.0 == u32::MAX || rows == 0 {
            return self;
        }
        Self { order: (self.order.0.saturating_add_signed(rows * 4), self.order.1), ..self }
    }
}

/// Draws things of Settlers III into the picture of a frame.
pub struct Brush<'a> {
    faces: &'a mut Faces,
    atlas: &'a mut Atlas,
    gpu: &'a Gpu,
    pub out: &'a mut Vec<Draw>,
}

impl<'a> Brush<'a> {
    /// `None`: there are no pictures of Settlers III.
    pub fn new(sprites: &'a mut SpriteCache, gpu: &'a Gpu, out: &'a mut Vec<Draw>) -> Option<Self> {
        sprites.faces()?;
        let SpriteCache { atlas, faces, .. } = sprites;
        Some(Self { faces: faces.as_mut()?.as_deref_mut()?, atlas, gpu, out })
    }

    /// Draws what `ask` answers.
    fn put(&mut self, spot: Spot, scale: f32, ask: impl FnOnce(&S3Look, &mut Parts) -> bool) -> bool {
        let mut parts = std::mem::take(&mut self.faces.parts);
        parts.clear();
        let known = ask(&self.faces.look, &mut parts);
        for part in parts.list.iter().filter(|_| known) {
            self.part(spot, scale, part);
        }
        self.faces.parts = parts;
        known
    }

    fn part(&mut self, spot: Spot, scale: f32, part: &Part) {
        if part.visible <= 0.0 || part.alpha <= 0.0 {
            return;
        }
        let card = (&self.gpu.device, &self.gpu.queue);
        let Some(sprite) = self.faces.sprite(card, self.atlas, part, scale, spot.color) else { return };
        let spot = spot.moved(part.at.map(|v| (v * scale).round())).nearer(part.row);
        let mut tint = spot.tint;
        tint[3] = (f32::from(tint[3]) * part.alpha).round() as u8;
        // what lies on the ground is under everything of its row and those before it
        let order = if part.flat { (0, spot.order.1) } else { spot.order };
        self.out.push(Draw { sprite, at: spot.at, order, fraction: part.visible, tint });
    }

    /// One of our own figures, of which `built` (0-1) can be seen.
    pub fn figure(&mut self, spot: Spot, shot: &Shot, built: f32) -> bool {
        let card = (&self.gpu.device, &self.gpu.queue);
        let sprites = self.faces.figure(card, self.atlas, shot, spot.color);
        let draw = |sprite| Draw { sprite, at: spot.at, order: spot.order, fraction: built, tint: spot.tint };
        self.out.extend(sprites.into_iter().flatten().map(draw));
        sprites[1].is_some()
    }

    /// A net in flight, `way` from 0 to 1.
    pub fn net(&mut self, spot: Spot, way: f32) -> bool {
        self.small(spot, Small::Net, |frames| (way.clamp(0.0, 0.999) * frames as f32) as usize)
    }

    /// A net over somebody who stands there, `age` ticks after it reached him.
    pub fn caught(&mut self, spot: Spot, age: u32) -> bool {
        let turn = |frames| {
            let n = (age / 2) as usize;
            if n < FALLS { n } else { FALLS + (n - FALLS) % (frames - FALLS) }
        };
        self.small(spot, Small::Caught, turn)
    }

    fn small(&mut self, spot: Spot, what: Small, frame: impl Fn(usize) -> usize) -> bool {
        let Some((_, sheet)) = small::find(what) else { return false };
        let card = (&self.gpu.device, &self.gpu.queue);
        let sprite = self.faces.small(card, self.atlas, sheet, frame(sheet.frames()));
        self.out.extend(sprite.map(|sprite| Draw { sprite, at: spot.at, order: spot.order, fraction: 1.0, tint: spot.tint }));
        sprite.is_some()
    }

    pub fn settler(&mut self, spot: Spot, people: People, dir: u8, pose: &same::Pose) -> bool {
        let same::Pose { kind, action, good, progress } = *pose;
        let what = SettlerInfo { kind, people, action, direction: same::direction(dir), good, progress };
        self.put(spot, SCALE, |l, o| l.settler(&what, o))
    }

    /// Goods on a stack. `false`: that good is not known there.
    pub fn stack(&mut self, spot: Spot, people: People, good: u8, count: u8) -> bool {
        let Some(good) = same::good(good, people) else { return false };
        self.put(spot, SCALE, |l, o| l.stack(good, count.clamp(1, 8), o))
    }

    /// Something on a field.
    pub fn plant(&mut self, spot: Spot, plant: same::Plant, at: Moment) -> bool {
        match plant {
            same::Plant::Theirs(what) => self.put(spot, SCALE, |l, o| l.nature(&what, at, o)),
            same::Plant::Ours(crop, growth) => {
                let (picture, shadow) = wusel_drawings::field(crop, growth);
                let card = (&self.gpu.device, &self.gpu.queue);
                let sprites = self.faces.plant(card, self.atlas, [shadow, picture]);
                let draw = |sprite| Draw { sprite, at: spot.at, order: spot.order, fraction: 1.0, tint: spot.tint };
                self.out.extend(sprites.into_iter().flatten().map(draw));
                true
            }
        }
    }

    pub fn border_post(&mut self, spot: Spot, people: People) -> bool {
        self.put(spot, SCALE, |l, o| l.border_post(people, o))
    }

    /// The building with nothing at it. `false`: Settlers III has none like it.
    pub fn building(&mut self, spot: Spot, b: &Site) -> bool {
        let what = b.what;
        let mut front = Vec::new();
        let mut parts = std::mem::take(&mut self.faces.parts);
        parts.clear();
        let known = self.faces.look.building(&what, b.at, &mut parts);
        // the front of a tower comes after its soldiers
        for part in parts.list.iter().filter(|_| known) {
            if part.row > 0.0 && part.row < 1.0 {
                front.push(Part { row: 0.0, ..*part });
            } else {
                self.part(spot.moved(b.fit.at), b.fit.scale, part);
            }
        }
        self.faces.parts = parts;
        for s in &b.soldiers {
            self.garrison(spot, b, s);
        }
        for part in front {
            self.part(spot.moved(b.fit.at), b.fit.scale, &part);
        }
        known
    }

    fn garrison(&mut self, spot: Spot, b: &Site, s: &Soldier) {
        let spot = spot.moved(b.fit.at).moved(s.at.map(|v| v * b.fit.scale));
        let people = b.what.people;
        if s.roof {
            let action = if s.shoots.is_some() { Action::Action1 } else { Action::NoAction };
            let pose = same::Pose { kind: s.kind, action, good: Good::NoMaterial, progress: s.shoots.unwrap_or(0.0) };
            self.settler(spot, people, s.dir, &pose);
        } else {
            self.put(spot, SCALE, |l, o| l.guard(s.kind, people, s.right, o));
        }
    }

    /// Flag, smoke and bowl of a finished building; they belong to its pictures.
    pub fn beside(&mut self, spot: Spot, b: &Site, flag: bool, smoke: Option<f32>, bowl: Option<f32>) {
        let (people, scale) = (b.what.people, b.fit.scale);
        let spot = spot.moved(b.fit.at);
        if let Some(fill) = bowl {
            self.put(spot, scale, |l, o| l.bowl(people, fill, o));
        }
        let Some(places) = self.faces.look.places_of(&b.what).cloned() else { return };
        if let Some((kind, place)) = places.flag.filter(|_| flag) {
            let there = spot.moved(place.at.map(|v| v * scale)).nearer(place.row);
            self.put(there, SCALE, |l, o| l.flag(kind, people, b.at, o));
        }
        if let (Some((fire, place)), Some(progress)) = (places.smoke, smoke) {
            let there = spot.moved(place.at.map(|v| v * scale)).nearer(place.row);
            self.put(there, SCALE, |l, o| l.effect(EffectInfo::Smoke { fire }, progress, o));
        }
    }

    /// `false`: Settlers III has no such vehicle (the trade cart).
    pub fn vehicle(&mut self, spot: Spot, people: People, v: &Vehicle, tick: f32, built: f32) -> bool {
        let direction = same::direction(v.dir);
        let moving = (tick - v.step_start as f32) < f32::from(v.step_ticks);
        let machine = |action, progress| SettlerInfo {
            kind: same::machine(people),
            people,
            action,
            direction,
            good: Good::NoMaterial,
            progress,
        };
        let ship = |kind| ShipInfo { kind, people, direction, sailing: moving };
        let shot = Some((tick - v.fired as f32) / SHOT).filter(|t| v.fired > 0 && (0.0..1.0).contains(t));
        let ours = match v.vtype {
            vt::CART => "trade cart",
            vt::WARSHIP => "warship",
            _ => "",
        };
        let loaded = v.goods.iter().chain(&v.cargo).any(|g| g.1 > 0);
        let steps = moving.then(|| (tick / WALK / 2.0).fract());
        if let Some(shot) = figures::vehicle(ours, people, v.dir, loaded, steps, shot, built) {
            return self.figure(spot, &shot, built);
        }
        match v.vtype {
            vt::WARMACHINE => {
                let what = if let Some(done) = shot {
                    machine(Action::Action1, done)
                } else if moving {
                    machine(Action::Walking, (tick / WALK / 2.0).fract())
                } else {
                    machine(Action::NoAction, 0.0)
                };
                self.put(spot, SCALE, |l, o| {
                    let known = l.settler(&what, o);
                    for part in &mut o.list {
                        part.visible(built);
                    }
                    known
                })
            }
            vt::FERRY | vt::TRANSPORT | vt::WARSHIP => {
                let what = ship(if v.vtype == vt::FERRY { Settler::Ferry } else { Settler::CargoShip });
                if built < 1.0 {
                    return self.put(spot, SCALE, |l, o| l.ship_site(&what, built, o));
                }
                self.put(spot, SCALE, |l, o| l.ship(&what, ShipLayer::Hull, o));
                if v.vtype == vt::WARSHIP {
                    self.put(spot.moved(DECK), SCALE * 0.6, |l, o| {
                        let known = l.settler(&machine(Action::NoAction, 0.0), o);
                        o.list.retain(|p| !p.shadow);
                        known
                    });
                }
                self.put(spot, SCALE, |l, o| l.ship(&what, ShipLayer::Sail, o));
                self.put(spot, SCALE, |l, o| l.ship(&what, ShipLayer::Front, o))
            }
            _ => false,
        }
    }
}

/// Ticks a machine of war takes for a shot, and where its picture stands on a ship.
const SHOT: f32 = 16.0;
const DECK: [f32; 2] = [0.0, -26.0];

/// A soldier in a tower, at a place of the picture.
struct Soldier {
    kind: Settler,
    at: [f32; 2],
    roof: bool,
    right: bool,
    dir: u8,
    /// How far he is with his shot, 0 to 1.
    shoots: Option<f32>,
}

/// A building of Settlers IV as one of Settlers III.
pub struct Site {
    what: BuildingInfo,
    fit: Fit,
    at: Moment,
    soldiers: Vec<Soldier>,
}

/// What a building does, for its smoke, wheels and metal.
struct Work {
    /// Somebody lives or works there.
    inhabited: bool,
    /// The worker is at it.
    busy: bool,
    /// Metal flows.
    metal: Option<f32>,
}

/// `SME_WORK`, the smelter at his furnace.
const SMELTS: u16 = 112;

fn work(g: &Game, b: &House, tick: f32) -> Work {
    let worker = g.entities.get(b.worker).and_then(|e| match &e.kind {
        Kind::Settler(s) => Some(s),
        _ => None,
    });
    let inhabited = b.worker != 0 && !matches!(b.role, RoleState::NeedWorker | RoleState::WorkerComing);
    let run = worker.filter(|_| inhabited).and_then(|s| match &s.activity {
        Activity::Job(run) => Some((s, run)),
        _ => None,
    });
    let metal = run.filter(|(s, run)| s.anim == SMELTS && run.until > run.started).map(|(_, run)| {
        ((tick - run.started as f32) / (run.until - run.started) as f32).clamp(0.0, 1.0)
    });
    Work { inhabited, busy: run.is_some(), metal }
}

/// The finished building of a tribe at a place where it has still to be built, with nobody in it.
pub fn planned(
    brush: &mut Brush,
    g: &Game,
    (tribe, btype): (u8, u16),
    people: People,
    spot: Spot,
    gfx: &GfxFile,
    at: Pos,
) -> bool {
    let (Some(house), Some(plan)) = (same::building(btype, people), g.building_info(tribe, btype)) else {
        return false;
    };
    let what = BuildingInfo { kind: house.kind, own: house.own, people, stage: Stage::Finished, working: false, metal: None };
    let Some(fit) = brush.faces.fit(&what, tribe, btype, &plan, gfx) else { return false };
    brush.building(spot, &Site { what, fit, at: there(at, 0.0), soldiers: Vec::new() })
}

/// Draws a building of a player who looks like `people`, all of it but its goods and its worker:
/// those are the scene's. `false`: Settlers III has none like it. `gfx`: the pictures of the
/// building that it stands for.
#[allow(clippy::too_many_arguments)]
pub fn building(
    brush: &mut Brush,
    g: &Game,
    e: &Entity,
    b: &House,
    people: People,
    spot: Spot,
    gfx: &GfxFile,
    tick: f32,
) -> bool {
    let (Some(house), Some(plan)) = (same::building(b.btype, people), g.building_info(e.tribe, b.btype)) else {
        return false;
    };
    let work = work(g, b, tick);
    let stage = match &b.site {
        None => Stage::Finished,
        Some(site) if site.stage >= 5 => {
            let f = site.work_done as f32 / site.work_total.max(1) as f32;
            Stage::Construction { frame: (2.0 * f).min(1.0), walls: (2.0 * f - 1.0).max(0.0) }
        }
        Some(_) => return true,
    };
    let what = BuildingInfo { kind: house.kind, own: house.own, people, stage, working: work.busy, metal: work.metal };
    let Some(fit) = brush.faces.fit(&what, e.tribe, b.btype, &plan, gfx) else { return false };
    let at = there(e.pos, tick);
    let mut site = Site { what, fit, at, soldiers: Vec::new() };
    if stage != Stage::Finished {
        return brush.building(spot, &site);
    }
    site.soldiers = soldiers(brush, g, e, &plan, &what, tick);
    if !brush.building(spot, &site) {
        return false;
    }
    let tower = g.mil.towers.get(&e.id);
    let flag = match house.kind {
        Building::SmallLivinghouse | Building::MediumLivinghouse | Building::BigLivinghouse => true,
        Building::Stock | Building::BigTemple | Building::Harbor | Building::Barrack => true,
        _ => tower.map_or(work.inhabited, |t| t.occupied),
    };
    let phase = (at.shift() % 97) as f32 / 97.0;
    let smoke = work.busy.then(|| (tick / SMOKE + phase).fract());
    let bowl = (house.kind == Building::Temple).then(|| {
        let goods = b.piles.iter().filter_map(|&p| match &g.entities.get(p)?.kind {
            Kind::Pile(p) => Some(u32::from(p.amount)),
            _ => None,
        });
        goods.sum::<u32>() as f32 / 8.0
    });
    brush.beside(spot, &site, flag, smoke, bowl);
    true
}

/// This point of the map at this tick.
pub fn there(p: Pos, tick: f32) -> Moment {
    Moment { time: (tick.max(0.0) * MS_PER_TICK as f32) as u64, x: p.x as u16, y: p.y as u16 }
}

/// The garrison at the places of the picture: bowmen on the roof, the others behind the windows.
fn soldiers(brush: &Brush, g: &Game, e: &Entity, plan: &Plan, what: &BuildingInfo, tick: f32) -> Vec<Soldier> {
    let (Some(tower), Some(places)) = (g.mil.towers.get(&e.id), brush.faces.look.places_of(what)) else {
        return Vec::new();
    };
    let mut free: Vec<_> = places.soldiers.iter().collect();
    let mut found = Vec::new();
    for (i, &id) in tower.slots.iter().enumerate().filter(|(_, id)| **id != 0 && **id != tower.guard) {
        let Some(Kind::Settler(s)) = g.entities.get(id).map(|e| &e.kind) else { continue };
        let Some(kind) = same::settler(s.stype, what.people) else { continue };
        let bowman = matches!(kind, Settler::BowmanL1 | Settler::BowmanL2 | Settler::BowmanL3);
        // a place of the other kind if there is none left of this one
        let Some(n) = free.iter().position(|p| p.roof == bowman).or(free.first().map(|_| 0)) else { break };
        let place = free.remove(n);
        let shot = tower.shots.get(i).filter(|shot| s.anim > 0 && shot.until > s.anim_start);
        let shoots = shot.map(|shot| ((tick - s.anim_start as f32) / (shot.until - s.anim_start) as f32).clamp(0.0, 1.0));
        let dir = if shoots.is_some() { s.dir } else { plan.soldiers.get(i).map_or(2, |s| s.direction.rem_euclid(6) as u8) };
        found.push(Soldier { kind, at: place.at, roof: place.roof, right: place.right, dir, shoots });
    }
    found
}

/// The pictures of [`SpriteCache::icon`] together as large as they fit into a rectangle, never
/// larger than on the map.
pub fn into_frame(batch: &mut Batch, parts: &[(SpriteRef, [f32; 2])], [x, y, w, h]: [f32; 4]) {
    let corners = parts.iter().map(|(s, at)| {
        let start = [at[0] + s.offset[0], at[1] + s.offset[1]];
        [start[0], start[1], start[0] + s.size[0], start[1] + s.size[1]]
    });
    let all = corners.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let Some([left, top, right, bottom]) = all else { return };
    let k = (w / (right - left)).min(h / (bottom - top)).min(1.0);
    let place = [x + (w - (right - left) * k) / 2.0, y + (h - (bottom - top) * k) / 2.0];
    for (s, at) in parts {
        let start = [place[0] + (at[0] + s.offset[0] - left) * k, place[1] + (at[1] + s.offset[1] - top) * k];
        batch.push_rect(s, [start[0], start[1], s.size[0] * k, s.size[1] * k], [255; 4]);
    }
}

/// How far a settler is with his animation: `frames` pictures, one a tick. `down`: he puts
/// something down.
pub fn moment(tick: f32, started: u32, frames: usize, moving: bool, works: bool, down: bool) -> same::Moment {
    let age = (tick - started as f32).max(0.0);
    let frames = frames.max(1) as f32;
    same::Moment { moving, steps: (age / WALK).fract(), done: (age / frames).fract(), works, down }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32, origin: [i32; 2], rgba: Vec<u8>) -> Image {
        Image { width, height, origin, rgba, player: None }
    }

    #[test]
    fn a_picture_grows_around_its_point() {
        let rgba = [200u8, 100, 50, 255].repeat(8 * 6);
        let image = picture(8, 6, [4, 6], rgba.clone());
        let (big, [w, h], offset) = enlarged(&rgba, &image, 1.5);
        assert_eq!(([w, h], offset), ([12, 9], [-6.0, -9.0]));
        // plain inside, and nowhere another colour
        let middle = &big[(4 * w + 6) as usize * 4..][..4];
        assert_eq!(middle, [200, 100, 50, 255]);
        assert!(big.chunks(4).all(|p| p[3] == 0 || p[0].abs_diff(200) < 3), "{big:?}");
        // the same size: the same picture
        assert_eq!(enlarged(&rgba, &image, 1.0).0, rgba);
    }

    #[test]
    fn a_shadow_stays_half_transparent() {
        let image = picture(6, 6, [3, 3], [0u8, 0, 0, 136].repeat(36));
        let rgba = painted(&image, [0; 3], true);
        assert!(rgba.chunks(4).all(|p| p == [0, 0, 0, 200]));
        let (big, [w, _], _) = enlarged(&rgba, &image, 1.5);
        assert_eq!(big[(4 * w + 4) as usize * 4 + 3], 200);
    }

    #[test]
    fn the_player_has_his_colour() {
        let mut image = picture(2, 1, [0, 0], vec![10, 20, 30, 255, 0, 0, 0, 0]);
        image.player = Some(vec![0, 0, 0, 0, 255, 255, 255, 255]);
        assert_eq!(painted(&image, [240, 21, 21], false), [10, 20, 30, 255, 240, 21, 21, 255]);
    }

    #[test]
    fn a_building_covers_the_site() {
        // as wide as it should be: door on door
        let ours = [-60.0, -100.0, 60.0, 20.0];
        let theirs = [-40.0, -70.0, 40.0, 10.0];
        let fit = fitted(ours, [12.0, 12.0], theirs, Some([6.0, 6.0]));
        assert_eq!(fit, Fit { scale: 1.5, at: [3.0, 3.0] });
        // much too small: larger, but only so much, and near the middle
        let fit = fitted(ours, [500.0, 12.0], [-10.0, -20.0, 10.0, 0.0], Some([0.0; 2]));
        assert_eq!((fit.scale, fit.at[0]), (SCALE * LARGER, TILE_W));
        assert_eq!(fitted(ours, [0.0; 2], theirs, None).at, [0.0, 5.0]);
    }
}
