// SPDX-License-Identifier: GPL-3.0-or-later

//! The look of Settlers IV for the economy of Settlers II.
//!
//! Every pixel is read from the user's installation of Settlers IV when it is
//! needed. What stands for what is written in [`crate::equals`], how large
//! things are in [`place`].

pub(crate) mod building;
pub(crate) mod figure;
pub mod files;
pub(crate) mod goods;
mod ground;
mod nature;
pub mod pictures;
pub mod place;
pub mod play;
mod settler;

use crate::equals::Tribe;
use crate::look::*;
use crate::picture;
use building::Model;
use files::{Files, Frames, set};
use pictures::Picture;
use place::{Place, SCALE};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use wusel_drawings::{Kind, wares};
use wusel_formats::defines;
use wusel_formats_s2::content::{Building, Good, Nation};
use wusel_formats_s2::terrain::Landscape;

/// What the looks of all tribes share.
pub struct Source {
    files: Files,
    landscape: Landscape,
    /// The tribes' buildings in the order of [`every`].
    models: [OnceLock<Vec<Option<Model>>>; 5],
    /// What they have instead of a headquarters after landing.
    tents: [OnceLock<Option<Model>>; 5],
    /// Buildings of our own that other games have ([`BuildingInfo::own`]), by [`own_number`].
    own: Vec<OnceLock<Option<Model>>>,
    ground: OnceLock<Option<Ground>>,
}

impl Source {
    /// `root`: folder of a Settlers IV installation.
    pub fn open(root: &Path, landscape: Landscape) -> wusel_formats::Result<Arc<Self>> {
        Ok(Arc::new(Self {
            files: Files::open(root)?,
            landscape,
            models: std::array::from_fn(|_| OnceLock::new()),
            tents: std::array::from_fn(|_| OnceLock::new()),
            own: (0..Kind::ALL.len() * 5).map(|_| OnceLock::new()).collect(),
            ground: OnceLock::new(),
        }))
    }
}

pub struct S4Look {
    source: Arc<Source>,
    /// For each nation of Settlers II.
    tribes: [Tribe; 4],
}

impl S4Look {
    /// `root`: folder of a Settlers IV installation. `tribe`: for all nations;
    /// without it each nation has its own ([`Tribe::for_nation`]).
    pub fn open(
        root: &Path,
        landscape: Landscape,
        tribe: Option<Tribe>,
    ) -> wusel_formats::Result<Self> {
        let tribes = Nation::ALL.map(|n| tribe.unwrap_or(Tribe::for_nation(n)));
        Ok(Self::of_nations(Source::open(root, landscape)?, tribes))
    }

    /// `tribes`: for each nation of Settlers II.
    pub fn of_nations(source: Arc<Source>, tribes: [Tribe; 4]) -> Self {
        Self { source, tribes }
    }

    /// Everybody as one tribe.
    pub fn new(source: Arc<Source>, tribe: Tribe) -> Self {
        Self::of_nations(source, [tribe; 4])
    }

    /// Does what takes a while and is otherwise done for the first picture: for a thread,
    /// before a match that runs gets this look.
    pub fn warm(&self, nations: &[Nation], ground: bool) {
        for tribe in nations.iter().map(|n| self.tribe(*n)) {
            for set in set::of(tribe as u8) {
                self.files().set(set);
            }
            self.model(tribe, Building::Headquarters);
        }
        if ground {
            self.made_ground();
        }
    }

    fn made_ground(&self) -> &Option<Ground> {
        self.source.ground.get_or_init(|| ground::make(self.files(), self.source.landscape))
    }

    /// Chooses the tribe for one nation. Pictures already shown stay valid.
    pub fn set_tribe(&mut self, nation: Nation, tribe: Tribe) {
        self.tribes[nation as usize] = tribe;
    }

    pub fn tribe(&self, nation: Nation) -> Tribe {
        self.tribes[nation as usize]
    }

    pub fn files(&self) -> &Files {
        &self.source.files
    }

    fn model(&self, tribe: Tribe, kind: Building) -> Option<&Model> {
        let all = self.source.models[tribe as usize].get_or_init(|| {
            every().map(|b| Model::new(self.files(), tribe, b)).collect()
        });
        // The buildings' numbers have gaps.
        all[every().position(|b| b == kind)?].as_ref()
    }

    /// The tent of a mission that begins with one: with it the headquarters has another picture.
    fn tent(&self, tribe: Tribe) -> Option<&Model> {
        let make = || Model::tent(self.files(), tribe, self.model(tribe, Building::Headquarters)?);
        self.source.tents[tribe as usize].get_or_init(make).as_ref()
    }

    /// The building of our own that is only for this one, if the tribe has it.
    fn own(&self, what: &BuildingInfo) -> Option<&Model> {
        let (tribe, own) = (self.tribe(what.nation), what.own?);
        let make = || match own {
            Kind::Castle => Model::castle(self.files(), tribe),
            _ => Model::drawn(self.files(), tribe, what.kind, own),
        };
        self.source.own[own_number(own, tribe)].get_or_init(make).as_ref()
    }

    /// What shows a building.
    fn model_of(&self, what: &BuildingInfo) -> Option<&Model> {
        let tribe = self.tribe(what.nation);
        let tent = || self.tent(tribe).filter(|_| what.stage == Stage::Tent);
        tent().or_else(|| self.own(what)).or_else(|| self.model(tribe, what.kind))
    }

    /// Pictures of an object by the name of its animation.
    fn object(&self, name: &str) -> Option<Frames> {
        let job = number(defines::MAP_OBJECT_ANIMATION_JOBS, name)?;
        self.files().set(set::OBJECTS)?.frames(job, 0)
    }

    /// A pile of a good: 1 to 8 pieces.
    fn pile(&self, good: &str, amount: u32) -> Option<Picture> {
        let good = number(defines::GOODS, good)?;
        let frames = self.files().set(set::GOODS)?.frames(good, amount.clamp(1, 8) - 1)?;
        Some(Picture::new(set::GOODS, frames.first))
    }
}

fn own_number(own: Kind, tribe: Tribe) -> usize {
    own.number() * 5 + tribe as usize
}

/// The buildings of Settlers II with those of its addons.
fn every() -> impl Iterator<Item = Building> {
    Building::ALL.into_iter().chain(Building::EXTRA)
}

/// Number of a name in one of the tables of [`defines`].
pub(crate) fn number(table: &[(i32, &'static str)], name: &str) -> Option<u32> {
    u32::try_from(defines::value(table, name)?).ok()
}

/// Adds a picture with its shadow at a point of the placed picture.
fn put(out: &mut Parts, place: &Place, picture: Picture, at: [f32; 2]) {
    out.scale = place.scale;
    let at = place.at(at[0], at[1]);
    out.shadow(picture.shadow()).at = at;
    out.push(picture.id()).at = at;
}

/// For things that stand on their node by themselves.
fn on_node() -> Place {
    Place { scale: SCALE, origin: [0.0; 2] }
}

/// Multiplies the colour of everything pushed since `from`.
fn tint_from(out: &mut Parts, from: usize, tint: [u8; 3]) {
    for part in out.list[from..].iter_mut().filter(|p| !p.shadow) {
        part.tint = [0, 1, 2].map(|i| (part.tint[i] as u32 * tint[i] as u32 / 255) as u8);
    }
}

impl Look for S4Look {
    fn name(&self) -> &str {
        "Settlers IV"
    }

    fn image(&self, picture: PictureId) -> Option<Image> {
        pictures::load(self.files(), picture)
    }

    fn files(&self) -> Option<usize> {
        Some(Arc::as_ptr(&self.source) as usize)
    }

    fn in_files(&self, picture: PictureId) -> Option<InFiles> {
        pictures::in_files(picture)
    }

    fn native_zoom(&self) -> f32 {
        1.0 / SCALE
    }

    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_building(what, at, out).is_some()
    }

    fn door(&self, kind: Building, nation: Nation) -> Door {
        self.model(self.tribe(nation), kind).map_or(Door::OnWay { y: 8.0 }, |m| Door::At(m.door))
    }

    fn door_of(&self, what: &BuildingInfo) -> Door {
        self.model_of(what).map_or(Door::OnWay { y: 8.0 }, |m| Door::At(m.door))
    }

    fn has_own(&self, what: &BuildingInfo) -> bool {
        self.own(what).is_some()
    }

    fn fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_fire(what, at, out).is_some()
    }

    fn flag(&self, kind: FlagKind, _: Nation, at: Moment, out: &mut Parts) -> bool {
        self.draw_flag(kind, at, out).is_some()
    }

    fn goods_at_flag(&self) -> [[f32; 2]; 8] {
        goods::AT_FLAG
    }

    fn border_stone(&self, _: Nation, out: &mut Parts) -> bool {
        self.draw_border_stone(out).is_some()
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

    fn foreign_good(&self, ware: wares::Ware, place: GoodPlace, out: &mut Parts) -> bool {
        self.foreign_ware(ware).and_then(|w| self.lay(w, place, out)).is_some()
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
