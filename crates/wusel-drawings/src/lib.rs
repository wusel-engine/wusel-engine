// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own pictures of buildings that a tribe of the original games does not have, drawn in the
//! manner of that tribe. Rules of another game or of an addon need them: a charcoal burner for
//! the Romans of The Settlers II, a hunter for those of The Settlers III.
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
    StoneMine,
    SulfurMine,
    GemsMine,
    /// Makes ammunition or powder.
    AmmoMaker,
    /// Grows what the tribe's drink is made of.
    DrinkFarm,
    Storehouse,
    /// For looks only; by its number in Settlers IV, 1 to 12.
    Ornament(u8),
}

impl Kind {
    /// The place in this list is the number of the kind: new ones go to the end.
    pub const ALL: [Self; 23] = [
        Self::Charburner,
        Self::Residence,
        Self::Healer,
        Self::Hunter,
        Self::Laboratory,
        Self::StoneMine,
        Self::SulfurMine,
        Self::GemsMine,
        Self::AmmoMaker,
        Self::DrinkFarm,
        Self::Storehouse,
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
    ];

    /// Its place in [`Self::ALL`].
    pub fn number(self) -> usize {
        Self::ALL.iter().position(|&k| k == self).unwrap_or_default()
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
    S4Romans,
    S4Vikings,
    S4Mayans,
    S4Trojans,
}

impl Manner {
    pub const ALL: [Self; 9] = [
        Self::S2Romans,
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
            Self::S2Romans => 64,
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
    fn pictures_are_whole_and_stand_on_their_point() {
        for a in all() {
            assert_eq!(a.pictures.len(), if a.snow { 7 } else { 4 }, "{:?}", a.kind);
            for (n, p) in a.pictures.iter().enumerate() {
                let what = format!("{:?} {n}", a.kind);
                let i = p.get();
                assert!(i.width > 5 && i.width < 160 && i.height > 5 && i.height < 160, "{what}");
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
