// SPDX-License-Identifier: GPL-3.0-or-later

//! The look of Settlers IV for the economy of Settlers III.
//!
//! One [`S4Look`] shows everything of a player as one tribe; the looks of several tribes share
//! the opened files ([`Source`]). In the view they stand beside the look of Settlers III, and
//! each player says which one shows them (`wusel_view_s3::look::Lent`). Whatever a tribe has no
//! picture for stays that of Settlers III.
//!
//! What stands for what is written in [`table`].
//!
//! # Sizes
//!
//! The rules of Settlers III stay: where a building may stand, where its door, its goods and its
//! workers are. Settlers IV draws everything about 1.5 times as large as Settlers III: people,
//! animals and buildings have one common size, [`SCALE`]. Only a building with much less room than
//! at home is smaller ([`building`]).
//!
//! A tribe that plays by those rules as a people of its own has its own ground plans, made from
//! its pictures: [`S4Look::at_home`].

mod building;
pub mod drawings;
mod figure;
mod goods;
mod ground;
mod nature;
mod settler;
mod sound;
pub mod table;

use crate::drawn::Drawing;
use crate::equals::Tribe;
use crate::s4::files::{Files, Frames, set};
use crate::s4::pictures::{self, Picture};
use crate::s4::place::Place;
use crate::s4::play::TICK;
use crate::s4::number;
use building::Model;
use figure::Figure;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use wusel_formats::defines;
use wusel_formats_s3::contents::{Building, Direction, Good, People, Settler};
use wusel_view_s3::look::*;

/// Land pixels per picture pixel for everything but goods on the ground and ships: their carriers
/// are 46 to 53 pixels high, those of Settlers III 32 to 34.
pub const SCALE: f32 = 0.65;
/// The same for our own jetty, whose pieces have to overlap.
const JETTY: f32 = 0.72;

/// How dark shadows are, between those of both games.
const SHADOW: u8 = 124;

/// Where the rules let the people of a building go and work, in land pixels from its point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ways {
    pub door: [f32; 2],
    /// Where a smith strikes: his anvil has to be there.
    pub anvil: [f32; 2],
}

pub type WaysOf = fn(Building, People) -> Option<Ways>;

/// How a tribe's own ground plan has a building.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// Land pixels per picture pixel.
    pub scale: f32,
    /// Of the flag before its door.
    pub flag: wusel_view_s3::look::Place,
}

/// For a tribe that has its own ground plans in the rules.
pub type PlansOf = fn(Building, Tribe) -> Option<Plan>;

/// What the looks of all tribes share.
pub struct Source {
    files: Files,
    /// The look of Settlers III, to measure the sites.
    original: Arc<dyn Look>,
    ways: WaysOf,
    sounds: sound::Sounds,
    ground: OnceLock<Option<Ground>>,
}

impl Source {
    /// `root`: folder of a Settlers IV installation.
    pub fn open(
        root: &Path,
        original: Arc<dyn Look>,
        ways: WaysOf,
    ) -> wusel_formats::Result<Arc<Self>> {
        let sounds = sound::Sounds::open(root);
        Ok(Arc::new(Self { files: Files::open(root)?, original, ways, sounds, ground: OnceLock::new() }))
    }

    pub fn files(&self) -> &Files {
        &self.files
    }

    fn ground(&self) -> &Option<Ground> {
        self.ground.get_or_init(|| ground::make(self))
    }
}

/// Everything of one player as one tribe of Settlers IV.
pub struct S4Look {
    source: Arc<Source>,
    tribe: Tribe,
    plans: Option<PlansOf>,
    /// By people and building: the sites differ.
    models: Vec<OnceLock<Option<Box<Model>>>>,
    /// By settler: our own for whom the tribe does not have.
    figures: Vec<Option<Figure>>,
}

impl S4Look {
    pub fn new(source: Arc<Source>, tribe: Tribe) -> Self {
        // The Dark Tribe has no economy.
        let tribe = if tribe == Tribe::Dark { Tribe::Roman } else { tribe };
        let count = People::ALL.len() * Building::ALL.len() * (Own::ALL.len() + 1);
        let figure = |&kind: &Settler| drawings::figure(table::settler(kind, tribe).wanted, tribe);
        Self {
            source,
            tribe,
            plans: None,
            models: (0..count).map(|_| OnceLock::new()).collect(),
            figures: Settler::ALL.iter().map(figure).collect(),
        }
    }

    /// The buildings stand as they do in Settlers IV, their picture's origin on their point, and
    /// the tribe's own fighters are in the place of the pikemen.
    pub fn at_home(mut self, plans: PlansOf) -> Self {
        for kind in [Settler::PikemanL1, Settler::PikemanL2, Settler::PikemanL3] {
            self.figures[kind as usize] = None;
        }
        Self { plans: Some(plans), ..self }
    }

    pub fn tribe(&self) -> Tribe {
        self.tribe
    }

    /// Does what takes a while and is otherwise done for the first picture: for a thread,
    /// before a match that runs gets this look. `peoples`: whose sites its buildings stand on.
    pub fn warm(&self, peoples: &[People], ground: bool) {
        for set in set::of(self.tribe as u8) {
            self.files().set(set);
        }
        for &people in peoples {
            for &kind in Building::ALL {
                self.model(kind, None, people);
            }
        }
        if ground {
            self.source.ground();
        }
    }

    fn files(&self) -> &Files {
        &self.source.files
    }

    fn model(&self, kind: Building, own: Option<Own>, people: People) -> Option<&Model> {
        let own_number = own.map_or(0, |o| o.number() + 1);
        let number = (own_number * Building::ALL.len() + kind as usize) * People::ALL.len();
        let slot = self.models.get(number + people as usize)?;
        let home = self.plans.and_then(|plan| plan(kind, self.tribe));
        let make = || Model::new(&self.source, self.tribe, kind, own, people, home).map(Box::new);
        slot.get_or_init(make).as_deref()
    }

    /// Pictures of an object by the name of its animation.
    fn object(&self, name: &str) -> Option<Frames> {
        let job = number(defines::MAP_OBJECT_ANIMATION_JOBS, name)?;
        self.files().set(set::OBJECTS)?.frames(job, 0)
    }

    /// A pile of a good: 1 to 8 pieces. Its name without `GOOD_`.
    fn pile(&self, good: &str, amount: u32) -> Option<Picture> {
        let good = number(defines::GOODS, &format!("GOOD_{good}"))?;
        let frames = self.files().set(set::GOODS)?.frames(good, amount.clamp(1, 8) - 1)?;
        Some(Picture::new(set::GOODS, frames.first))
    }
}

/// The tick of the pictures' clock.
fn now(at: Moment) -> u32 {
    (at.time as f32 / TICK) as u32
}

fn picture_id(picture: Picture) -> PictureId {
    PictureId(picture.id().0)
}

fn shadow_id(picture: Picture) -> PictureId {
    PictureId(picture.shadow().0)
}

/// Adds a picture with its shadow at a point of the placed picture. Returns the picture's part.
fn put<'a>(out: &'a mut Parts, place: &Place, picture: Picture, at: [f32; 2]) -> &'a mut Part {
    out.scale = place.scale;
    let at = place.at(at[0], at[1]);
    out.shadow(shadow_id(picture)).at = at;
    let part = out.push(picture_id(picture));
    part.at = at;
    part
}

/// For things that stand on their point by themselves.
fn on_point() -> Place {
    Place { scale: SCALE, origin: [0.0; 2] }
}

fn tint_from(out: &mut Parts, from: usize, tint: [u8; 3]) {
    for part in out.list[from..].iter_mut().filter(|p| !p.shadow) {
        part.tint = tint;
    }
}

/// Settlers IV counts the directions from the east, clockwise as well.
fn direction(direction: Direction) -> u32 {
    (direction as u32 + 5) % 6
}

/// A picture of the other view's interface, whose fields are the same.
fn image(from: crate::look::Image) -> Image {
    let crate::look::Image { width, height, origin, rgba, player } = from;
    Image { width, height, origin, rgba, player }
}

impl Look for S4Look {
    fn name(&self) -> &str {
        "The Settlers IV"
    }

    fn sound(&self, what: &SettlerInfo) -> Option<(f32, u16)> {
        self.work_sound(what)
    }

    fn image(&self, picture: PictureId) -> Option<Image> {
        let id = crate::look::PictureId(picture.0);
        let mut image = image(pictures::load(self.files(), id)?);
        if id == crate::look::PictureId(id.0 | 1 << 48) {
            for p in image.rgba.chunks_exact_mut(4).filter(|p| p[3] > 0) {
                p[3] = SHADOW;
            }
        }
        Some(image)
    }

    fn in_files(&self, picture: PictureId) -> Option<InFiles> {
        pictures::in_files(crate::look::PictureId(picture.0))
    }

    fn native_zoom(&self) -> f32 {
        1.0 / SCALE
    }

    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_building(what, at, out).is_some()
    }

    fn places(&self, kind: Building, people: People) -> Option<&BuildingPlaces> {
        Some(&self.model(kind, None, people)?.places)
    }

    fn places_of(&self, what: &BuildingInfo) -> Option<&BuildingPlaces> {
        Some(&self.model(what.kind, what.own, what.people)?.places)
    }

    fn guard(&self, kind: Settler, _: People, right: bool, out: &mut Parts) -> bool {
        self.draw_guard(kind, right, out).is_some()
    }

    fn bowl(&self, _: People, _: f32, _: &mut Parts) -> bool {
        // The temples of Settlers IV have none; the drink itself stands beside them as a stack.
        true
    }

    fn flag(&self, kind: FlagKind, _: People, at: Moment, out: &mut Parts) -> bool {
        self.draw_flag(kind, at, out).is_some()
    }

    fn border_post(&self, _: People, out: &mut Parts) -> bool {
        self.draw_border_post(out).is_some()
    }

    fn settler(&self, what: &SettlerInfo, out: &mut Parts) -> bool {
        self.draw_settler(what, out).is_some()
    }

    fn ship(&self, what: &ShipInfo, layer: ShipLayer, out: &mut Parts) -> bool {
        self.draw_ship(what, layer, out).is_some()
    }

    fn deck(&self, kind: Settler) -> Deck {
        settler::deck(kind)
    }

    fn ship_site(&self, what: &ShipInfo, progress: f32, out: &mut Parts) -> bool {
        self.draw_ship_site(what, progress, out).is_some()
    }

    fn stack(&self, good: Good, count: u8, out: &mut Parts) -> bool {
        self.draw_stack(good, count, out).is_some()
    }

    fn icon(&self, good: Good, size: u32, pressed: bool, out: &mut Parts) -> bool {
        self.draw_icon(good, size, pressed, out).is_some()
    }

    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_nature(what, at, out).is_some()
    }

    fn shot(&self, what: ShotKind, to: Direction, progress: f32, out: &mut Parts) -> bool {
        self.draw_shot(what, to, progress, out).is_some()
    }

    /// Our own drawing: ships of Settlers IV land at the beach.
    fn dock(&self, out: &mut Parts) -> bool {
        out.scale = JETTY;
        for shadow in [true, false] {
            let picture = PictureId(pictures::drawing(Drawing::Jetty, shadow).0);
            let part = if shadow { out.shadow(picture) } else { out.push(picture) };
            part.at = [0.0, 2.0 * JETTY];
        }
        true
    }

    fn effect(&self, what: EffectInfo, progress: f32, out: &mut Parts) -> bool {
        self.draw_effect(what, progress, out).is_some()
    }

    fn ground(&self) -> Option<Ground> {
        self.source.ground().clone()
    }

    fn ground_part(&self, what: &GroundTriangle) -> Option<GroundPart> {
        Some(ground::part(what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_begin_in_the_east() {
        assert_eq!(direction(Direction::East), 0);
        assert_eq!(direction(Direction::SouthEast), 1);
        assert_eq!(direction(Direction::NorthEast), 5);
    }
}
