// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own pictures of buildings that a tribe of the original games does not have, drawn in the
//! manner of that tribe. Rules of another game or of an addon need them: a charcoal burner for
//! the Romans of The Settlers II, a hunter and a stone mine for the peoples of The Settlers III.
//! In The Settlers III only the Romans burn charcoal, in The Settlers IV only the Vikings: the
//! other peoples and tribes of both have a burner here. The tribes of The Settlers IV also have the
//! storehouse, the gems mine and the laboratory of The Settlers III, its Vikings a maker of
//! ammunition and its Romans somebody who grows their vines. The peoples of The Settlers III have
//! what the economy of The Settlers IV needs besides, and its twelve ornaments. What only some of
//! them have in their game the others have here: the gems mine is drawn for the Romans and the
//! Asians, the laboratory for all but the Amazons. The tribes of The Settlers IV also have what only
//! The Settlers II knows: headquarters, a guard hut and a catapult. The Vikings of The Settlers II have
//! what the Barbarians of Widelands need besides, so that these can look like them.
//!
//! [`field`] has plants that belong to a building, [`land`] what else grows and lies on the land,
//! [`people`] figures that move: people, carts and ships.
//! [`emblems`] are signs of the peoples for campaigns, drawn from a few lines.
//! [`pointers`] the pointers of the mouse, for all games.
//! The figures and the [`large`] houses may be in a [`pack`] instead of the program.
//! [`folk`] the trades of Widelands, their work outside and its pack animals for The Settlers II, [`wares`] its wares.
//!
//! Nothing here comes from a game. The programs that paint the pictures are in `art/buildings`
//! (see the README there); `pack.py` puts their work into `pictures/` and writes `table.rs`.
//!
//! ```
//! use wusel_drawings::{Kind, Manner, art};
//!
//! let burner = art(Kind::Charburner, Manner::S2Romans).unwrap();
//! assert_eq!(burner.house(false).get().width, 97);
//! assert!(art(Kind::Charburner, Manner::S3Romans).is_none()); // that game has its own
//! ```

mod beasts4_table;
pub mod emblems;
pub mod folk;
mod folk_table;
mod four_table;
pub mod land;
mod land_table;
mod large_table;
pub mod pack;
pub mod people;
mod people_table;
pub mod pointers;
mod pointers_table;
pub mod sheet;
pub mod small;
mod small_table;
mod table;
pub mod wares;
mod wares_table;
mod works_table;

use std::sync::OnceLock;

/// What the building is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Charburner,
    /// A house for many people.
    Residence,
    Healer,
    Hunter,
    /// Of an alchemist.
    Laboratory,
    /// A mine for stone or granite.
    Stonemine,
    GemsMine,
    /// Makes what the war machine throws: bolts, stone balls, gongs, powder.
    AmmoMaker,
    /// Grows what the tribe's drink is made of; some have plants of our own, see [`field`].
    DrinkFarm,
    /// Goods lie in its yard: its point is the middle of the yard, not of the house.
    Storehouse,
    SulfurMine,
    /// For looks only, without door, flag and workers; by its number in The Settlers IV, 1 to 12.
    Ornament(u8),
    /// The house with which a match on the rules of The Settlers II begins.
    Headquarters,
    /// For the two soldiers of the smallest military building of The Settlers II.
    GuardHut,
    /// The emplacement of a catapult. The machine stands on [`Art::stand`], turns there and throws: it is a
    /// figure, [`people::Job::Catapult`].
    Catapult,
    // What the tribes of Widelands build, and none of the other games:
    /// Cuts reed for roofs.
    ReedYard,
    /// Burns lime, or bricks.
    LimeKiln,
    Tavern,
    Inn,
    /// The inn enlarged.
    BigInn,
    /// Makes soldiers; not the smallest military building of The Settlers II.
    Barracks,
    ScoutHouse,
    /// Any mine that was dug deeper.
    DeepMine,
    /// The smaller training site.
    Arena,
    /// The larger training site.
    TrainingCamp,
    /// Makes helmets, or all armour.
    ArmorSmithy,
    /// Makes the better weapons.
    WarMill,
    /// Makes the stronger drink.
    SecondBrewery,
    WeavingMill,
    /// Sets out game, as the forester does trees.
    Gamekeeper,
    FerryYard,
    Market,
    /// The largest castle, a fortress enlarged.
    Citadel,
    /// Grows grapes; its own house, whatever else may be grown for a drink is [`Self::DrinkFarm`].
    Vineyard,
    Winery,
    SheepFarm,
    /// Hews marble into columns.
    Stonemason,
    /// The arena enlarged.
    Colosseum,
    /// A small military building with two floors.
    Outpost,
    /// A gate between two towers.
    Barrier,
    /// Grows young trees and beds for other houses.
    GardeningCentre,
    /// Sews clothes and light armour.
    Tailor,
    /// Grows what else is eaten: the cassava of the Amazons, the black roots of the Atlanteans.
    SecondCrop,
    /// Smokes fish and meat.
    Smokery,
    /// Cuts lianas from tall trees.
    LianaCutter,
    /// Plants trees with precious wood.
    RareTrees,
    RareTreeCutter,
    /// Keeps fish in a basin and sets them out.
    FishBreeder,
    /// Keeps spiders for their silk.
    SpiderFarm,
    /// Spins gold into thread.
    GoldSpinner,
    /// Digs clay.
    ClayPit,
    /// Keeps bees for honey.
    Beekeeper,
    /// Burns coal in clamps of earth, where the tribe has a kiln, [`Self::Charburner`], as well.
    CoalBurner,
    /// Sews clothes of fur, which others make better.
    SewingRoom,
    /// Plants berry bushes.
    BerryFarm,
    /// Gathers berries.
    Collector,
    /// Builds dikes against the sea.
    Diker,
    /// Bakes the better bread.
    SecondBakery,
    /// Takes worn weapons and armour apart.
    RecyclingCentre,
    /// A high tower with a wide view, for a few soldiers.
    HighTower,
    /// A small lookout for one or two soldiers.
    Sentry,
    /// Cooks for the whole tribe in the open.
    Cook,
    /// Melts gold, where iron has a furnace of its own.
    GoldSmelter,
    /// Makes tools and weapons of stone.
    StoneWorkshop,
    /// The first stone of a new building: one for all peoples of a game, and never half built.
    SiteStone,
    /// Skins animals and stretches their hides to dry.
    Skinner,
    /// Makes leather of hides in vats of tan.
    Tannery,
    /// Makes armour of leather.
    LeatherWorks,
    /// The headquarters of those who have only just landed, as in the first mission of The Settlers II.
    Tent,
    /// The castle with which a match of The Settlers I begins, one for all peoples of a game ([`art`]).
    Castle,
}

impl Kind {
    /// The place in this list is the number of the kind: new ones go to the end.
    pub const ALL: [Self; 81] = [
        Self::Charburner,
        Self::Residence,
        Self::Healer,
        Self::Hunter,
        Self::Laboratory,
        Self::Stonemine,
        Self::GemsMine,
        Self::AmmoMaker,
        Self::DrinkFarm,
        Self::Storehouse,
        Self::SulfurMine,
        Self::Ornament(1),
        Self::Ornament(2),
        Self::Ornament(3),
        Self::Ornament(4),
        Self::Ornament(5),
        Self::Ornament(6),
        Self::Ornament(7),
        Self::Ornament(8),
        Self::Ornament(9),
        Self::Ornament(10),
        Self::Ornament(11),
        Self::Ornament(12),
        Self::Headquarters,
        Self::GuardHut,
        Self::Catapult,
        Self::ReedYard,
        Self::LimeKiln,
        Self::Tavern,
        Self::Inn,
        Self::BigInn,
        Self::Barracks,
        Self::ScoutHouse,
        Self::DeepMine,
        Self::Arena,
        Self::TrainingCamp,
        Self::ArmorSmithy,
        Self::WarMill,
        Self::SecondBrewery,
        Self::WeavingMill,
        Self::Gamekeeper,
        Self::FerryYard,
        Self::Market,
        Self::Citadel,
        Self::Vineyard,
        Self::Winery,
        Self::SheepFarm,
        Self::Stonemason,
        Self::Colosseum,
        Self::Outpost,
        Self::Barrier,
        Self::GardeningCentre,
        Self::Tailor,
        Self::SecondCrop,
        Self::Smokery,
        Self::LianaCutter,
        Self::RareTrees,
        Self::RareTreeCutter,
        Self::FishBreeder,
        Self::SpiderFarm,
        Self::GoldSpinner,
        Self::ClayPit,
        Self::Beekeeper,
        Self::CoalBurner,
        Self::SewingRoom,
        Self::BerryFarm,
        Self::Collector,
        Self::Diker,
        Self::SecondBakery,
        Self::RecyclingCentre,
        Self::HighTower,
        Self::Sentry,
        Self::Cook,
        Self::GoldSmelter,
        Self::StoneWorkshop,
        Self::SiteStone,
        Self::Skinner,
        Self::Tannery,
        Self::LeatherWorks,
        Self::Tent,
        Self::Castle,
    ];

    /// Its place in [`Self::ALL`].
    pub fn number(self) -> usize {
        Self::ALL.iter().position(|&k| k == self).unwrap_or_default()
    }

    pub fn is_ornament(self) -> bool {
        matches!(self, Self::Ornament(_))
    }

    /// One drawing for several buildings of a tribe: something else has to tell which it is.
    pub fn is_of_many(self) -> bool {
        matches!(self, Self::DeepMine)
    }
}

/// Whose buildings it stands among. A picture pixel is one of that game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Manner {
    S2Romans,
    S2Vikings,
    S2Nubians,
    S2Japanese,
    S3Romans,
    S3Egyptians,
    S3Asians,
    S3Amazons,
    S4Romans,
    S4Vikings,
    S4Mayans,
    S4Trojans,
}

impl Manner {
    pub const ALL: [Self; 12] = [
        Self::S2Romans,
        Self::S2Vikings,
        Self::S2Nubians,
        Self::S2Japanese,
        Self::S3Romans,
        Self::S3Egyptians,
        Self::S3Asians,
        Self::S3Amazons,
        Self::S4Romans,
        Self::S4Vikings,
        Self::S4Mayans,
        Self::S4Trojans,
    ];

    /// Its place in [`Self::ALL`].
    pub fn number(self) -> usize {
        Self::ALL.iter().position(|&m| m == self).unwrap_or_default()
    }

    /// How dark the shadows of the game are: alpha of its shadow pictures.
    pub const fn shadow(self) -> u8 {
        match self {
            Self::S2Romans | Self::S2Vikings | Self::S2Nubians | Self::S2Japanese => 64,
            Self::S3Romans | Self::S3Egyptians | Self::S3Asians | Self::S3Amazons => 136,
            Self::S4Romans | Self::S4Vikings | Self::S4Mayans | Self::S4Trojans => 128,
        }
    }
}

/// A decoded picture: red, green, blue, alpha per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One picture of a building.
pub struct Picture {
    file: pack::File,
    /// The pixel (from the top left corner) that lies on the point of the building.
    pub origin: [i32; 2],
    /// Only its alpha counts.
    pub shadow: bool,
    pixels: OnceLock<Pixels>,
}

impl Picture {
    const fn new(file: &'static [u8], origin: [i32; 2], shadow: bool) -> Self {
        Self::packed(pack::File::Here(file), origin, shadow)
    }

    const fn packed(file: pack::File, origin: [i32; 2], shadow: bool) -> Self {
        Self { file, origin, shadow, pixels: OnceLock::new() }
    }

    /// Decoded once, when it is first needed.
    pub fn get(&self) -> &Pixels {
        self.file.once(&self.pixels)
    }

    /// Decoded for the caller alone.
    pub fn read(&self) -> Option<Pixels> {
        self.file.read()
    }
}

fn decode(file: &[u8]) -> Result<Pixels, png::DecodingError> {
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data)?;
    data.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => {
            data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()
        }
        _ => data,
    };
    Ok(Pixels { width: info.width, height: info.height, rgba })
}

/// Places at a building, in pixels from its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yard {
    /// The foot of the small flag in the player's colour, on the roof.
    pub flag: [i16; 2],
    /// The middle of the threshold, where people come out.
    pub door: [i16; 2],
    /// Free ground before the house, for goods.
    pub goods: [i16; 2],
}

/// What a building of The Settlers IV takes of the ground, in cells of the map from its point:
/// a cell to the right is 24 pixels, one down 12 and half a cell to the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Where nobody can walk: the row, its first and its last cell. A row can have several stretches.
    pub blocked: &'static [(i8, i8, i8)],
    /// The cell before the threshold.
    pub door: [i8; 2],
    /// The pile of what the building needs.
    pub takes: [i8; 2],
    /// The pile of what it makes.
    pub gives: [i8; 2],
    /// Where its settler works in the open: at the mouth of a charcoal clamp, at the truck of a mine.
    pub works: [i8; 2],
}

impl Plan {
    pub fn blocks(&self, [x, y]: [i8; 2]) -> bool {
        self.blocked.iter().any(|&(row, first, last)| row == y && (first..=last).contains(&x))
    }
}

/// Everything that belongs to one building. Its numbers count from the point of the building.
pub struct Art {
    pub kind: Kind,
    pub manner: Manner,
    pub pictures: &'static [Picture],
    /// Whether there are pictures with snow.
    pub snow: bool,
    /// How far below the point the threshold of the door is; the door is on the way to the flag.
    pub door_y: i8,
    /// Where smoke rises while somebody works, and which of the game's kinds of smoke.
    pub smoke: Option<(u8, [i16; 2])>,
    /// Not for The Settlers II, where the flag stands on the road and the door on the way to it. Only the castle has one there.
    pub yard: Option<Yard>,
    /// Only for The Settlers IV, where every building has a ground plan of its own.
    pub plan: Option<Plan>,
    /// Of an emplacement: where its machine stands.
    pub stand: Option<[i16; 2]>,
    /// The ends of its roofs, for small flags in the player's colour. Only the castle has them.
    pub tips: &'static [[i16; 2]],
}

impl Art {
    fn at(&self, summer: usize, winter: usize, snowy: bool) -> &Picture {
        &self.pictures[if snowy && self.snow { winter } else { summer }]
    }

    pub fn house(&self, snowy: bool) -> &Picture {
        self.at(HOUSE, WINTER, snowy)
    }

    pub fn shadow(&self) -> &Picture {
        &self.pictures[SHADOW]
    }

    /// The stage of building before the walls.
    pub fn frame(&self) -> &Picture {
        &self.pictures[FRAME]
    }

    pub fn frame_shadow(&self) -> &Picture {
        &self.pictures[FRAME_SHADOW]
    }

    /// The open door, to be drawn over the house. Settlers III and IV have none.
    pub fn door(&self, snowy: bool) -> Option<&Picture> {
        (self.pictures.len() > DOOR).then(|| self.at(DOOR, WINTER_DOOR, snowy))
    }
}

// Places in `Art::pictures`.
pub const HOUSE: usize = 0;
pub const SHADOW: usize = 1;
pub const FRAME: usize = 2;
pub const FRAME_SHADOW: usize = 3;
pub const DOOR: usize = 4;
pub const WINTER: usize = 5;
pub const WINTER_DOOR: usize = 6;

/// What a [`Kind::DrinkFarm`] grows. For peoples of The Settlers III that have no such
/// plant; the tribes of The Settlers IV have theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Crop {
    /// Vines on two stakes, of the Romans.
    Vine,
    /// Barley with long bristles, of the Egyptians.
    Barley,
}

impl Crop {
    pub const ALL: [Self; 2] = [Self::Vine, Self::Barley];

    pub fn of(manner: Manner) -> Option<Self> {
        match manner {
            Manner::S3Romans => Some(Self::Vine),
            Manner::S3Egyptians => Some(Self::Barley),
            _ => None,
        }
    }
}

/// How far a plant of a field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    /// From 0 (just planted) to `GROWING - 1`; larger numbers count as the last one.
    Growing(u8),
    Ripe,
    Harvested,
}

/// Number of pictures of a plant while it grows.
pub const GROWING: u8 = 4;

/// Picture and shadow of one plant; its point is the point of the ground it stands on.
pub fn field(crop: Crop, growth: Growth) -> (&'static Picture, &'static Picture) {
    let stage = match growth {
        Growth::Growing(n) => n.min(GROWING - 1),
        Growth::Ripe => GROWING,
        Growth::Harvested => GROWING + 1,
    } as usize;
    let pictures = &table::FIELDS[crop as usize];
    (&pictures[stage * 2], &pictures[stage * 2 + 1])
}

/// All there are.
pub fn all() -> &'static [Art] {
    &table::ALL
}

/// Who has the picture of a building: there is one castle for all peoples of a game.
const fn painted(kind: Kind, manner: Manner) -> Manner {
    match (kind, manner) {
        (Kind::Castle, Manner::S2Vikings | Manner::S2Nubians | Manner::S2Japanese) => Manner::S2Romans,
        (Kind::Castle, Manner::S3Egyptians | Manner::S3Asians | Manner::S3Amazons) => Manner::S3Romans,
        (Kind::Castle, Manner::S4Vikings | Manner::S4Mayans | Manner::S4Trojans) => Manner::S4Romans,
        _ => manner,
    }
}

/// `None`: the tribe has such a building of its own, or nobody has drawn it yet.
pub fn art(kind: Kind, manner: Manner) -> Option<&'static Art> {
    let manner = painted(kind, manner);
    all().iter().find(|a| a.kind == kind && a.manner == manner)
}

/// The picture with this number of a building; for lists of pictures.
pub fn picture(kind: Kind, manner: Manner, number: usize) -> Option<&'static Picture> {
    art(kind, manner)?.pictures.get(number)
}

/// The house of The Settlers IV (`number` [`HOUSE`]) or its frame ([`FRAME`]) with twice the detail and
/// with the shadow, for those who play with high resolution graphics. `None` also while the [`pack`] is missing.
pub fn large(kind: Kind, manner: Manner, number: usize) -> Option<&'static Picture> {
    let which = [HOUSE, FRAME].iter().position(|&n| n == number)?;
    let manner = painted(kind, manner);
    let (_, _, pictures) = large_table::ALL.iter().find(|l| (l.0, l.1) == (kind, manner))?;
    pictures.get(which).filter(|_| pack::there())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is solid in the picture lies in the same place in the large one.
    #[test]
    fn large_pictures_cover_the_others() {
        for (art, number) in all().iter().flat_map(|a| [(a, HOUSE), (a, FRAME)]) {
            let Some(large) = large(art.kind, art.manner, number) else { continue };
            let what = format!("{:?} {:?} {number}", art.kind, art.manner);
            let (small, fine) = (&art.pictures[number], large.read().expect(&what));
            let solid = |p: &Pixels, x: i32, y: i32| {
                (0..p.width as i32).contains(&x) && (0..p.height as i32).contains(&y) && p.rgba[((y * p.width as i32 + x) * 4 + 3) as usize] > 200
            };
            let own = small.get();
            let places = (0..own.height as i32).flat_map(|y| (0..own.width as i32).map(move |x| (x, y))).filter(|&(x, y)| solid(own, x, y));
            let there = |&(x, y): &(i32, i32)| {
                let [x, y] = [(x - small.origin[0]) * 2 + large.origin[0], (y - small.origin[1]) * 2 + large.origin[1]];
                [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|d| solid(&fine, x + d.0, y + d.1)).count() >= 2
            };
            let (covered, all) = (places.clone().filter(there).count(), places.count());
            // (poles of a frame are only two pixels wide)
            assert!(covered * 100 >= all * 90, "{what}: {covered} of {all}");
        }
        assert!(large(Kind::Winery, Manner::S4Romans, SHADOW).is_none());
    }

    /// A house must not change its colours with the high resolution graphics: parts of 16 by 16 points look alike in both.
    #[test]
    fn large_pictures_have_the_colours_of_the_others() {
        const PART: i32 = 16;
        for (art, number) in all().iter().flat_map(|a| [(a, HOUSE), (a, FRAME)]) {
            let Some(large) = large(art.kind, art.manner, number) else { continue };
            let what = format!("{:?} {:?} {number}", art.kind, art.manner);
            let (small, fine) = (&art.pictures[number], large.read().expect(&what));
            let point = |p: &Pixels, x: i32, y: i32| {
                let inside = (0..p.width as i32).contains(&x) && (0..p.height as i32).contains(&y);
                let color = &p.rgba[inside.then(|| (y * p.width as i32 + x) as usize * 4)?..];
                (color[3] > 200).then(|| [0, 1, 2].map(|c| color[c] as i32))
            };
            let own = small.get();
            // of every part: how many points, and four times the sum of their colours in both pictures
            let mut parts = std::collections::BTreeMap::<(i32, i32), (i32, [[i32; 3]; 2])>::new();
            for (x, y) in (0..own.height as i32).flat_map(|y| (0..own.width as i32).map(move |x| (x, y))) {
                let [left, top] = [(x - small.origin[0]) * 2 + large.origin[0], (y - small.origin[1]) * 2 + large.origin[1]];
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| point(&fine, left + i, top + j));
                let (Some(here), [Some(a), Some(b), Some(c), Some(d)]) = (point(own, x, y), four) else { continue };
                let (points, [one, two]) = parts.entry((x / PART, y / PART)).or_default();
                *points += 1;
                for i in 0..3 {
                    one[i] += here[i] * 4;
                    two[i] += a[i] + b[i] + c[i] + d[i];
                }
            }
            for (at, (points, [one, two])) in parts.into_iter().filter(|(_, (points, _))| *points >= PART * PART / 2) {
                let far = (0..3).map(|i| (one[i] - two[i]).abs()).max().unwrap() / (points * 4);
                assert!(far <= 8, "{what}: part {at:?} is {far} of 255 lighter or darker");
            }
        }
    }

    #[test]
    fn numbers_are_places_in_the_lists() {
        for (n, kind) in Kind::ALL.into_iter().enumerate() {
            assert_eq!(kind.number(), n);
        }
        for (n, manner) in Manner::ALL.into_iter().enumerate() {
            assert_eq!(manner.number(), n);
        }
    }

    #[test]
    fn nothing_is_drawn_twice() {
        for (n, a) in all().iter().enumerate() {
            assert!(!all()[..n].iter().any(|b| (b.kind, b.manner) == (a.kind, a.manner)), "{:?} {:?}", a.kind, a.manner);
        }
    }

    #[test]
    fn peoples_of_the_settlers_3_have_twelve_ornaments() {
        for manner in [Manner::S3Romans, Manner::S3Egyptians, Manner::S3Asians, Manner::S3Amazons] {
            for kind in (1..=12).map(Kind::Ornament) {
                let ornament = art(kind, manner).unwrap_or_else(|| panic!("{manner:?} {kind:?}"));
                assert!(ornament.yard.is_none() && ornament.smoke.is_none(), "{manner:?} {kind:?}");
            }
        }
        assert_eq!(Kind::ALL.iter().filter(|k| k.is_ornament()).count(), 12);
    }

    #[test]
    fn all_peoples_of_a_game_have_the_same_castle() {
        for manner in Manner::ALL {
            let castle = art(Kind::Castle, manner).unwrap_or_else(|| panic!("{manner:?}"));
            assert_eq!(castle.manner.shadow(), manner.shadow(), "{manner:?}");
            assert_eq!(large(Kind::Castle, manner, HOUSE).is_some(), manner.shadow() == 128, "{manner:?}");
        }
        assert!(art(Kind::Tent, Manner::S2Vikings).is_none());
    }

    #[test]
    fn who_grows_something_has_its_plants() {
        for manner in [Manner::S3Romans, Manner::S3Egyptians, Manner::S3Asians, Manner::S3Amazons] {
            assert_eq!(art(Kind::DrinkFarm, manner).is_some(), Crop::of(manner).is_some(), "{manner:?}");
        }
        let stages = [0, 1, 2, 3].map(Growth::Growing).into_iter().chain([Growth::Ripe, Growth::Harvested]);
        for (crop, growth) in Crop::ALL.into_iter().flat_map(|c| stages.clone().map(move |g| (c, g))) {
            let (plant, shadow) = field(crop, growth);
            assert!(!plant.shadow && shadow.shadow, "{crop:?} {growth:?}");
            let i = plant.get();
            assert!((5..40).contains(&i.width) && (3..45).contains(&i.height), "{crop:?} {growth:?}");
            assert!((0..i.width as i32).contains(&plant.origin[0]), "{crop:?} {growth:?}");
            assert!((0..=i.height as i32).contains(&plant.origin[1]), "{crop:?} {growth:?}");
        }
        assert_eq!(field(Crop::Vine, Growth::Growing(9)).0.origin, field(Crop::Vine, Growth::Growing(3)).0.origin);
    }

    #[test]
    fn pictures_are_whole_and_stand_on_their_point() {
        for a in all() {
            let count = match a.kind {
                Kind::SiteStone => 2,
                _ if a.snow => 7,
                _ => 4,
            };
            assert_eq!(a.pictures.len(), count, "{:?}", a.kind);
            for (n, p) in a.pictures.iter().enumerate() {
                let what = format!("{:?} {n}", a.kind);
                let i = p.get();
                // Those of The Settlers IV are half as large again, and high gables throw long shadows.
                let (wide, high) = match a.plan {
                    // Its towers are higher than everything else.
                    _ if a.kind == Kind::Castle => (400, 370),
                    Some(_) if p.shadow => (360, 260),
                    Some(_) => (260, 280),
                    // The largest house of all.
                    None if a.kind == Kind::Headquarters => (230, 180),
                    None => (180, 160),
                };
                assert!(i.width > 5 && i.width < wide && i.height > 5 && i.height < high, "{what}");
                assert_eq!(i.rgba.len(), (i.width * i.height * 4) as usize, "{what}");
                assert_eq!(p.shadow, n == SHADOW || n == FRAME_SHADOW, "{what}");
                let full = if p.shadow { a.manner.shadow() } else { 255 };
                assert!(i.rgba.chunks(4).all(|c| c[3] == 0 || c[3] == full), "{what}");
                assert!(i.rgba.chunks(4).any(|c| c[3] == full), "{what}");
            }
            // The point lies in the lower part of the house, its door below it; a market has stalls before it.
            let (house, [x, y]) = (a.house(false).get(), a.house(false).origin);
            assert!(x > 0 && x < house.width as i32, "{:?}", a.kind);
            assert!(y > house.height as i32 * 2 / 5 && y < house.height as i32, "{:?}", a.kind);
            assert!(y + (a.door_y as i32) <= house.height as i32, "{:?}", a.kind);
        }
    }

    /// The flag stands on the house, people and goods on the ground before it.
    #[test]
    fn the_yard_belongs_to_the_house() {
        for a in all() {
let nobody_enters = a.kind.is_ornament() || a.kind == Kind::SiteStone;
            assert_eq!(a.yard.is_none(), (a.manner.shadow() == 64 && a.kind != Kind::Castle) || nobody_enters, "{:?}", a.kind);
            assert_eq!(a.tips.is_empty(), a.kind != Kind::Castle, "{:?}", a.kind);
            let Some(yard) = a.yard else { continue };
            let what = format!("{:?} {:?}", a.kind, a.manner);
            let (house, [x, y]) = (a.house(false).get(), a.house(false).origin);
            let covered = |[dx, dy]: [i16; 2]| {
                let (x, y) = (x + dx as i32, y + dy as i32);
                let inside = (0..house.width as i32).contains(&x) && (0..house.height as i32).contains(&y);
                inside && house.rgba[(y as usize * house.width as usize + x as usize) * 4 + 3] > 0
            };
            assert!(covered(yard.flag), "{what}: flag");
            // (a roof ends in a point, which can lie between two pixels)
            let near = |&[x, y]: &[i16; 2]| (-2..=2).any(|i| (0..=4).any(|j| covered([x + i, y + j])));
            assert!(a.tips.iter().all(near), "{what}: flags on its roofs");
            assert!(yard.flag[1] < -20, "{what}: flag");
            // A storehouse has its door behind the yard, and the goods lie on the slabs there.
            let store = a.kind == Kind::Storehouse;
            assert!(yard.door[1] > if store { -40 } else { -10 }, "{what}: door");
            assert!(yard.goods[1] > 0, "{what}: goods");
            assert_eq!(covered(yard.goods), store, "{what}: goods");
        }
    }

    /// Doors, piles and work are on free ground, each on its own cell near the house.
    #[test]
    fn ground_plans_leave_room_for_the_settlers() {
        for a in all() {
            let what = format!("{:?} {:?}", a.kind, a.manner);
            assert_eq!(a.plan.is_some(), a.manner.shadow() == 128 && a.kind != Kind::SiteStone, "{what}: only Settlers IV");
            let Some(plan) = a.plan else { continue };
            let yard = a.kind == Kind::Storehouse;
            assert_eq!(plan.blocks([0, 0]), !yard, "{what}: the house stands on its point");
            for w in plan.blocked.windows(2) {
                let ((row, _, last), (next, first, _)) = (w[0], w[1]);
                assert!(row + 1 == next || row == next && last + 1 < first, "{what}: row {row}");
            }
            let places = [plan.door, plan.takes, plan.gives, plan.works];
            for (n, &[x, y]) in places.iter().enumerate() {
                assert!(!plan.blocks([x, y]) && !places[..n].contains(&[x, y]), "{what}: {n}");
                // One walks on the slabs before a house; its goods lie beyond them.
                let far = if yard { 4 } else { 2 };
                let near = |&(row, first, last): &(i8, i8, i8)| {
                    (row - y).abs() <= far && x > first - 2 - far && x < last + 2 + far
                };
                assert!(plan.blocked.iter().any(near), "{what}: {n} is far away");
            }
        }
    }

    #[test]
    fn snow_covers_the_same_house() {
        for a in all().iter().filter(|a| a.snow) {
            let (green, white) = (a.house(false), a.house(true));
            assert_eq!(green.origin, white.origin, "{:?}", a.kind);
            let bright = |p: &Picture| p.get().rgba.chunks(4).filter(|c| c[2] > 200 && c[3] > 0).count();
            assert!(bright(white) > bright(green) + 500, "{:?}", a.kind);
        }
    }
}
