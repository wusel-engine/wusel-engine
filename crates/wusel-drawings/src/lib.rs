// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own pictures of buildings that a tribe of the original games does not have, drawn in the
//! manner of that tribe. Rules of another game or of an addon need them: a charcoal burner for
//! the Romans of The Settlers II, a hunter and a stone mine for the peoples of The Settlers III,
//! and twelve ornaments for each of these. [`field`] has plants that belong to a building.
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

mod table;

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
    /// Makes what the war machine of the people throws: bolts, stone balls, gongs.
    Ammomaker,
    /// Grows what the people's drink is made of, on a field with the plants of [`field`].
    Drinkcrop,
    Sulfurmine,
    // Small things without a job, for the eye; `ORNAMENTS` has them in this order.
    Ornament1,
    Ornament2,
    Ornament3,
    Ornament4,
    Ornament5,
    Ornament6,
    Ornament7,
    Ornament8,
    Ornament9,
    Ornament10,
    Ornament11,
    Ornament12,
}

impl Kind {
    /// The buildings with a job.
    pub const ALL: [Self; 9] = [
        Self::Charburner,
        Self::Residence,
        Self::Healer,
        Self::Hunter,
        Self::Laboratory,
        Self::Stonemine,
        Self::Ammomaker,
        Self::Drinkcrop,
        Self::Sulfurmine,
    ];

    /// The ornaments of a people. They have no door, no flag and no workers.
    pub const ORNAMENTS: [Self; 12] = [
        Self::Ornament1,
        Self::Ornament2,
        Self::Ornament3,
        Self::Ornament4,
        Self::Ornament5,
        Self::Ornament6,
        Self::Ornament7,
        Self::Ornament8,
        Self::Ornament9,
        Self::Ornament10,
        Self::Ornament11,
        Self::Ornament12,
    ];

    pub fn is_ornament(self) -> bool {
        Self::ORNAMENTS.contains(&self)
    }

    /// The kind whose `kind as usize` this is: first the buildings, then the ornaments.
    pub fn numbered(number: usize) -> Option<Self> {
        Self::ALL.iter().chain(&Self::ORNAMENTS).nth(number).copied()
    }
}

/// Whose buildings it stands among. A picture pixel is one of that game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Manner {
    S2Romans,
    S3Romans,
    S3Egyptians,
    S3Asians,
    S3Amazons,
}

impl Manner {
    pub const ALL: [Self; 5] =
        [Self::S2Romans, Self::S3Romans, Self::S3Egyptians, Self::S3Asians, Self::S3Amazons];

    /// How dark the shadows of the game are: alpha of its shadow pictures.
    pub const fn shadow(self) -> u8 {
        match self {
            Self::S2Romans => 64,
            Self::S3Romans | Self::S3Egyptians | Self::S3Asians | Self::S3Amazons => 136,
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
    file: &'static [u8],
    /// The pixel (from the top left corner) that lies on the point of the building.
    pub origin: [i32; 2],
    /// Only its alpha counts.
    pub shadow: bool,
    pixels: OnceLock<Pixels>,
}

impl Picture {
    const fn new(file: &'static [u8], origin: [i32; 2], shadow: bool) -> Self {
        Self { file, origin, shadow, pixels: OnceLock::new() }
    }

    /// Decoded once, when it is first needed.
    pub fn get(&self) -> &Pixels {
        self.pixels.get_or_init(|| {
            decode(self.file).unwrap_or_else(|_| Pixels { width: 0, height: 0, rgba: Vec::new() })
        })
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

/// Places at a building of The Settlers III, in pixels from its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yard {
    /// The foot of the small flag in the player's colour, on the roof.
    pub flag: [i8; 2],
    /// The middle of the threshold, where people come out.
    pub door: [i8; 2],
    /// Free ground before the house, for goods.
    pub goods: [i8; 2],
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
    pub smoke: Option<(u8, [i8; 2])>,
    /// Only for The Settlers III: there the flag of The Settlers II stands on the road.
    pub yard: Option<Yard>,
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

    /// The open door, to be drawn over the house. Settlers III has none.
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

/// What a [`Kind::Drinkcrop`] grows. Every people that has the building has a plant of its own.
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
            Manner::S2Romans | Manner::S3Asians | Manner::S3Amazons => None,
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

/// `None`: the tribe has such a building of its own, or nobody has drawn it yet.
pub fn art(kind: Kind, manner: Manner) -> Option<&'static Art> {
    all().iter().find(|a| a.kind == kind && a.manner == manner)
}

/// The picture with this number of a building; for lists of pictures.
pub fn picture(kind: Kind, manner: Manner, number: usize) -> Option<&'static Picture> {
    art(kind, manner)?.pictures.get(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_drawn_for_somebody() {
        for kind in Kind::ALL {
            assert!(Manner::ALL.iter().any(|&m| art(kind, m).is_some()), "{kind:?}");
        }
    }

    #[test]
    fn numbers_find_every_kind() {
        for (n, &kind) in Kind::ALL.iter().chain(&Kind::ORNAMENTS).enumerate() {
            assert_eq!((kind as usize, Kind::numbered(n)), (n, Some(kind)));
        }
        assert_eq!(Kind::numbered(Kind::ALL.len() + Kind::ORNAMENTS.len()), None);
    }

    #[test]
    fn peoples_of_the_settlers_3_have_twelve_ornaments() {
        for manner in [Manner::S3Romans, Manner::S3Egyptians, Manner::S3Asians, Manner::S3Amazons] {
            for kind in Kind::ORNAMENTS {
                let ornament = art(kind, manner).unwrap_or_else(|| panic!("{manner:?} {kind:?}"));
                assert!(ornament.yard.is_none() && ornament.smoke.is_none(), "{manner:?} {kind:?}");
            }
        }
        assert!(Kind::ALL.iter().all(|k| !k.is_ornament()));
    }

    #[test]
    fn who_grows_something_has_its_plants() {
        for manner in Manner::ALL {
            assert_eq!(art(Kind::Drinkcrop, manner).is_some(), Crop::of(manner).is_some(), "{manner:?}");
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
            assert_eq!(a.pictures.len(), if a.snow { 7 } else { 4 }, "{:?}", a.kind);
            for (n, p) in a.pictures.iter().enumerate() {
                let what = format!("{:?} {n}", a.kind);
                let i = p.get();
                assert!(i.width > 5 && i.width < 180 && i.height > 5 && i.height < 160, "{what}");
                assert_eq!(i.rgba.len(), (i.width * i.height * 4) as usize, "{what}");
                assert_eq!(p.shadow, n == SHADOW || n == FRAME_SHADOW, "{what}");
                let full = if p.shadow { a.manner.shadow() } else { 255 };
                assert!(i.rgba.chunks(4).all(|c| c[3] == 0 || c[3] == full), "{what}");
                assert!(i.rgba.chunks(4).any(|c| c[3] == full), "{what}");
            }
            // The point lies in the lower half of the house, its door below it.
            let (house, [x, y]) = (a.house(false).get(), a.house(false).origin);
            assert!(x > 0 && x < house.width as i32, "{:?}", a.kind);
            assert!(y > house.height as i32 / 2 && y < house.height as i32, "{:?}", a.kind);
            assert!(y + (a.door_y as i32) <= house.height as i32, "{:?}", a.kind);
        }
    }

    /// The flag stands on the house, people and goods on the ground before it.
    #[test]
    fn the_yard_belongs_to_the_house() {
        for a in all() {
            assert_eq!(a.yard.is_none(), a.manner == Manner::S2Romans || a.kind.is_ornament(), "{:?}", a.kind);
            let Some(yard) = a.yard else { continue };
            let what = format!("{:?} {:?}", a.kind, a.manner);
            let (house, [x, y]) = (a.house(false).get(), a.house(false).origin);
            let covered = |[dx, dy]: [i8; 2]| {
                let (x, y) = (x + dx as i32, y + dy as i32);
                let inside = (0..house.width as i32).contains(&x) && (0..house.height as i32).contains(&y);
                inside && house.rgba[(y as usize * house.width as usize + x as usize) * 4 + 3] > 0
            };
            assert!(covered(yard.flag), "{what}: flag");
            assert!(yard.flag[1] < -20, "{what}: flag");
            assert!(yard.door[1] > -10 && yard.goods[1] > 0, "{what}");
            assert!(!covered(yard.goods), "{what}: goods");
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
