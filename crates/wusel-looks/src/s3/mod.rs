// SPDX-License-Identifier: GPL-3.0-or-later

//! The look of Settlers III for the economy of Settlers II.
//!
//! The pictures are those of [`wusel_view_s3::s3look::S3Look`], the look of Settlers III for its
//! own matches: it is asked in the words of that game, and its answers are laid on the land of
//! Settlers II. What stands for what is written in [`crate::equals`].
//!
//! # Sizes
//!
//! Settlers III draws its people half as large again as Settlers II: one of its pixels covers
//! [`SCALE`] land pixels, so its settlers are as large as those of Settlers IV here. Buildings
//! that are wider or higher than their site shrink further, see [`crate::s4::place`].

mod building;
mod goods;
mod ground;
mod nature;
mod settler;

use crate::equals::people_for;
use crate::look::*;
use crate::picture;
use crate::s4::pictures;
use crate::s4::place::Place;
use building::Model;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use wusel_formats_s2::content::{Building, Good, Nation};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::contents::People;
use wusel_view_s3::look::{self as three, Look as _};
use wusel_view_s3::s3look::S3Look as Original;

/// Land pixels per picture pixel, for everything of Settlers III.
pub const SCALE: f32 = 0.7;
/// Its shadows are twice as dark as those of Settlers II. Over the ground of either game this lies
/// well between both.
const SHADOW: f32 = 0.65;

/// What the looks of all peoples share.
pub struct Source {
    original: Arc<Original>,
    landscape: Landscape,
    /// The peoples' buildings in the order of [`every`].
    models: [OnceLock<Vec<Option<Model>>>; 4],
    ground: OnceLock<Option<Ground>>,
}

impl Source {
    /// `root`: folder of a Settlers III installation.
    pub fn open(root: &Path, landscape: Landscape) -> Result<Arc<Self>, String> {
        let original = Original::open(root).map_err(|e| format!("{e:#}"))?;
        Ok(Self::new(Arc::new(original), landscape))
    }

    /// The same with files that are open already.
    pub fn new(original: Arc<Original>, landscape: Landscape) -> Arc<Self> {
        let models = std::array::from_fn(|_| OnceLock::new());
        Arc::new(Self { original, landscape, models, ground: OnceLock::new() })
    }
}

pub struct S3Look {
    source: Arc<Source>,
    /// For each nation of Settlers II.
    peoples: [People; 4],
}

/// The number of a picture of our own ([`pictures`]).
const OURS: u64 = 1 << 62;
/// Changes made to a picture of Settlers III at run time, above its own number.
const PAINT: u32 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
enum Paint {
    None,
    Snow,
    /// Dry leaves in pale and in reddish brown.
    Pale,
    Rust,
    EmptyBucket,
}

impl Paint {
    const ALL: [Self; 5] = [Self::None, Self::Snow, Self::Pale, Self::Rust, Self::EmptyBucket];
}

impl S3Look {
    /// `root`: folder of a Settlers III installation. `people`: for all nations; without it each
    /// nation has its own ([`people_for`]).
    pub fn open(root: &Path, landscape: Landscape, people: Option<People>) -> Result<Self, String> {
        let peoples = Nation::ALL.map(|n| people.unwrap_or(people_for(n)));
        Ok(Self::of_nations(Source::open(root, landscape)?, peoples))
    }

    /// `peoples`: for each nation of Settlers II.
    pub fn of_nations(source: Arc<Source>, peoples: [People; 4]) -> Self {
        Self { source, peoples }
    }

    /// Everybody as one people.
    pub fn new(source: Arc<Source>, people: People) -> Self {
        Self::of_nations(source, [people; 4])
    }

    /// Does what takes a while and is otherwise done for the first picture: for a thread,
    /// before a match that runs gets this look.
    pub fn warm(&self, nations: &[Nation], ground: bool) {
        for people in nations.iter().map(|n| self.people(*n)) {
            self.model(people, Building::Headquarters);
        }
        if ground {
            self.made_ground();
        }
    }

    pub fn people(&self, nation: Nation) -> People {
        self.peoples[nation as usize]
    }

    fn made_ground(&self) -> &Option<Ground> {
        let make = || ground::make(&self.source.original, self.source.landscape);
        self.source.ground.get_or_init(make)
    }

    fn model(&self, people: People, kind: Building) -> Option<&Model> {
        let all = self.source.models[people as usize]
            .get_or_init(|| every().map(|b| Model::new(&self.source.original, people, b)).collect());
        all[every().position(|b| b == kind)?].as_ref()
    }

    /// Asks Settlers III and lays its answer on the land.
    fn ask(
        &self,
        place: &Place,
        out: &mut Parts,
        question: impl FnOnce(&Original, &mut three::Parts) -> bool,
    ) -> Option<()> {
        let mut parts = three::Parts::default();
        question(&self.source.original, &mut parts).then(|| lay(&mut parts, place, Paint::None, out))
    }
}

/// The buildings of Settlers II with those of its addons.
fn every() -> impl Iterator<Item = Building> {
    Building::ALL.into_iter().chain(Building::EXTRA)
}

/// Puts what Settlers III answered on the land: first what lies flat, then the shadows, then
/// everything that stands, the farthest first.
fn lay(parts: &mut three::Parts, place: &Place, paint: Paint, out: &mut Parts) {
    let layer = |p: &three::Part| (!p.flat) as u8 + (!p.flat && !p.shadow) as u8;
    let order = |a: &three::Part, b: &three::Part| {
        layer(a).cmp(&layer(b)).then(if layer(a) == 2 { a.row.total_cmp(&b.row) } else { std::cmp::Ordering::Equal })
    };
    parts.list.sort_by(order);
    for p in &parts.list {
        out.scale = place.scale * p.scale;
        let part = if p.shadow {
            out.shadow(PictureId(p.picture.0))
        } else {
            out.push(PictureId(p.picture.0 | (paint as u64) << PAINT))
        };
        part.at = place.at(p.at[0], p.at[1]);
        part.visible = p.visible;
        part.alpha = p.alpha * if p.shadow { SHADOW } else { 1.0 };
        part.tint = p.tint;
        part.player_color = p.player_color;
    }
}

/// For things that stand on their node by themselves.
fn on_node() -> Place {
    Place { scale: SCALE, origin: [0.0; 2] }
}

/// The same `x` and `y` land pixels beside it.
fn beside(x: f32, y: f32) -> Place {
    Place { scale: SCALE, origin: [x, y] }
}

/// One of our own pictures, with its shadow. They are made for the scale of Settlers IV.
fn put_own(picture: pictures::Picture, place: &Place, out: &mut Parts) {
    out.scale = place.scale;
    out.shadow(PictureId(picture.shadow().0 | OURS)).at = place.origin;
    out.push(PictureId(picture.id().0 | OURS)).at = place.origin;
}

/// Multiplies the colour of everything pushed since `from`.
fn tint_from(out: &mut Parts, from: usize, tint: [u8; 3]) {
    for part in out.list[from..].iter_mut().filter(|p| !p.shadow) {
        part.tint = [0, 1, 2].map(|i| (part.tint[i] as u32 * tint[i] as u32 / 255) as u8);
    }
}

fn fade(out: &mut Parts, from: usize, alpha: f32) {
    for p in &mut out.list[from..] {
        p.alpha *= alpha.clamp(0.0, 1.0);
    }
}

fn image(i: three::Image) -> Image {
    Image { width: i.width, height: i.height, origin: i.origin, rgba: i.rgba, player: i.player }
}

impl Look for S3Look {
    fn name(&self) -> &str {
        "Settlers III"
    }

    fn image(&self, picture: PictureId) -> Option<Image> {
        if picture.0 & OURS != 0 {
            return pictures::own(PictureId(picture.0 & !OURS));
        }
        let paint = Paint::ALL.get((picture.0 >> PAINT) as usize)?;
        let number = three::PictureId(picture.0 & ((1 << PAINT) - 1));
        let mut image = image(self.source.original.image(number)?);
        match paint {
            Paint::None => {}
            Paint::Snow => picture::snow(&mut image),
            Paint::Pale => picture::dry(&mut image, [226, 196, 176]),
            Paint::Rust => picture::dry(&mut image, [214, 134, 100]),
            Paint::EmptyBucket => picture::empty_bucket(&mut image),
        }
        picture::crop(&image)
    }

    fn files(&self) -> Option<usize> {
        Some(Arc::as_ptr(&self.source) as usize)
    }

    fn native_zoom(&self) -> f32 {
        1.0 / SCALE
    }

    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_building(what, at, out).is_some()
    }

    fn door(&self, kind: Building, nation: Nation) -> Door {
        self.model(self.people(nation), kind).map_or(Door::OnWay { y: 8.0 }, |m| Door::At(m.door))
    }

    fn fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_fire(what, at, out).is_some()
    }

    fn flag(&self, kind: FlagKind, nation: Nation, at: Moment, out: &mut Parts) -> bool {
        self.draw_flag(kind, self.people(nation), at, out).is_some()
    }

    fn goods_at_flag(&self) -> [[f32; 2]; 8] {
        crate::s4::goods::AT_FLAG
    }

    fn border_stone(&self, nation: Nation, out: &mut Parts) -> bool {
        let people = self.people(nation);
        let place = Place { scale: 1.0, origin: [0.0; 2] };
        self.ask(&place, out, |l, o| l.border_post(people, o)).is_some()
    }

    fn settler(&self, what: &SettlerInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_settler(what, at, out).is_some()
    }

    fn ship(&self, what: &ShipInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_ship(what, at, out).is_some()
    }

    fn ship_site(&self, percent: u8, out: &mut Parts) -> bool {
        self.draw_ship_site(percent, out).is_some()
    }

    fn good(&self, good: Good, place: GoodPlace, out: &mut Parts) -> bool {
        self.draw_good(good, place, out).is_some()
    }

    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_nature(what, at, out).is_some()
    }

    fn shot(&self, what: &ShotInfo, out: &mut Parts) -> bool {
        self.draw_shot(what, out).is_some()
    }

    fn ground(&self) -> Option<Ground> {
        self.made_ground().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_have_their_numbers() {
        for (n, paint) in Paint::ALL.into_iter().enumerate() {
            assert_eq!(paint as usize, n);
        }
    }

    #[test]
    fn standing_things_come_after_shadows_and_the_near_ones_last() {
        let mut parts = three::Parts::default();
        parts.push(three::PictureId(1)).row(3.0);
        parts.shadow(three::PictureId(2)).row(5.0);
        parts.push(three::PictureId(3)).row(-1.0);
        parts.push(three::PictureId(4)).flat();
        parts.push(three::PictureId(5)).row(3.0);
        let mut out = Parts::default();
        lay(&mut parts, &beside(10.0, 20.0), Paint::None, &mut out);
        let order: Vec<u64> = out.list.iter().map(|p| p.picture.0).collect();
        assert_eq!(order, [4, 2, 3, 1, 5]);
        assert_eq!((out.list[0].at, out.list[0].scale), ([10.0, 20.0], SCALE));
        assert_eq!((out.list[1].alpha, out.list[2].alpha), (SHADOW, 1.0));
    }
}
