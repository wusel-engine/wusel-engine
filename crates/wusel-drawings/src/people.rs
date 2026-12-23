// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own moving figures: people, carts and ships that a tribe of The Settlers III or IV does
//! not have, because its game has no such trade. Rules of another game need them: a charcoal
//! burner for the Romans of IV, a hunter for those of III.
//!
//! Nothing here comes from a game. The programs that model, move and paint the figures are in
//! `art/people` (see the README there); `pack.py` puts their work into `people/` and writes
//! `people_table.rs`.
//!
//! ```
//! use wusel_drawings::people::{Job, Move, Tribe, person};
//!
//! let hunter = person(Job::Hunter, Tribe::S3Romans).unwrap();
//! let walk = hunter.act(Move::Walk).unwrap();
//! assert_eq!((walk.rows(), walk.frames()), (6, 12));
//! let east = walk.frame(0, 3);
//! assert!(east.body.pixels.height > 20);
//! assert!(person(Job::Hunter, Tribe::S4Romans).is_none()); // that game has its own
//! ```

use crate::{Pixels, decode, people_table};
use std::sync::OnceLock;

/// Whose people a figure stands among. A picture pixel is one of that game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tribe {
    S3Romans,
    S3Egyptians,
    S3Asians,
    S3Amazons,
    S4Romans,
    S4Vikings,
    S4Mayans,
    S4Trojans,
}

impl Tribe {
    pub const ALL: [Self; 8] = [
        Self::S3Romans,
        Self::S3Egyptians,
        Self::S3Asians,
        Self::S3Amazons,
        Self::S4Romans,
        Self::S4Vikings,
        Self::S4Mayans,
        Self::S4Trojans,
    ];

    /// Which of The Settlers.
    pub const fn game(self) -> u8 {
        match self {
            Self::S3Romans | Self::S3Egyptians | Self::S3Asians | Self::S3Amazons => 3,
            _ => 4,
        }
    }

    /// How dark the shadows of the game are: alpha of the shadow pictures.
    pub const fn shadow(self) -> u8 {
        if self.game() == 3 { 136 } else { 128 }
    }

    /// The player's cloth in his colour, as light as `grey` says: III multiplies, IV goes darker
    /// by the same amount in all three parts.
    pub fn dye(self, grey: u8, color: [u8; 3]) -> [u8; 3] {
        let g = u16::from(grey);
        color.map(|c| {
            if self.game() == 3 {
                (u16::from(c) * g / 255) as u8
            } else {
                c.saturating_sub(((255 - g) * 248 / 255) as u8)
            }
        })
    }
}

/// Who or what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Job {
    /// With its donkey.
    TradeCart,
    Charburner,
    Alchemist,
    Hunter,
    /// Who grows what the drink of the tribe is made from.
    Grower,
    AmmunitionMaker,
    VehicleMaker,
    TempleServant,
    Gardener,
    Saboteur,
    /// Rank 1 to 3.
    Pikeman(u8),
    Leader,
    /// The fighter only this tribe has, rank 1 to 3.
    Special(u8),
    Warship,
}

/// What somebody carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Good {
    Log,
    Board,
    Coal,
    Flasks,
    Gems,
    Sulfur,
    Metals,
    Gold,
    Iron,
    Meat,
    Stone,
    Drink,
    Ammunition,
    Plant,
    Crop,
}

/// What somebody does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Move {
    /// With empty hands or the tools of the trade. Frame 0 stands, the others are two steps that
    /// join on to each other. A cart: empty.
    Walk,
    /// The same with a good.
    Carry(Good),
    /// A cart or a ship with whatever it carries.
    Loaded,
    /// Bends down and comes up with a good; backwards: puts it down.
    Take(Good),
    /// The same without anything to be seen.
    Stoop,
    Work,
    /// Of a hunter: at the shot animal.
    Skin,
    /// Puts something into the ground.
    Plant,
    Fight,
    Heal,
    /// 16 sides instead of six directions, frame 0 empty, 1 loaded.
    Turn,
    /// While it is made: one picture.
    Built,
}

/// One picture and the pixel (from its top left corner) that lies on the point of the figure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    pub pixels: Pixels,
    pub origin: [i32; 2],
}

/// The layers of one frame, to be drawn in this order. An empty layer has no pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Only its alpha counts.
    pub shadow: Cut,
    /// Grey, for [`Tribe::dye`].
    pub player: Cut,
    pub body: Cut,
}

/// One move, seen from all sides.
pub struct Act {
    pub what: Move,
    file: &'static [u8],
    cells: [u8; 2],
    origin: [i32; 2],
    sheet: OnceLock<Pixels>,
}

impl Act {
    pub(crate) const fn new(
        what: Move,
        file: &'static [u8],
        cells: [u8; 2],
        origin: [i32; 2],
    ) -> Self {
        Self { what, file, cells, origin, sheet: OnceLock::new() }
    }

    /// Six: east, south-east, south-west, west, north-west, north-east.
    /// [`Move::Turn`] has 16, clockwise from the east.
    pub const fn rows(&self) -> usize {
        self.cells[0] as usize
    }

    pub const fn frames(&self) -> usize {
        self.cells[1] as usize
    }

    /// Takes a frame out of the sheet, which is decoded when it is first needed. Numbers beyond
    /// the last one start over.
    pub fn frame(&self, row: usize, frame: usize) -> Frame {
        let sheet = self
            .sheet
            .get_or_init(|| decode(self.file).unwrap_or(Pixels { width: 0, height: 0, rgba: Vec::new() }));
        let (w, h) = (sheet.width as usize / self.frames(), sheet.height as usize / self.rows());
        let (x0, y0) = (frame % self.frames() * w, row % self.rows() * h);
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let i = ((y0 + y) * sheet.width as usize + x0 + x) * 4;
            [sheet.rgba[i], sheet.rgba[i + 1], sheet.rgba[i + 2], sheet.rgba[i + 3]]
        };
        let cut = |wanted: fn(u8) -> bool, solid: bool| {
            let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
            for y in 0..h {
                for x in 0..w {
                    if wanted(pixel(x, y)[3]) {
                        (left, top) = (left.min(x), top.min(y));
                        (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
                    }
                }
            }
            let mut out = Cut {
                pixels: Pixels {
                    width: right.saturating_sub(left) as u32,
                    height: bottom.saturating_sub(top) as u32,
                    rgba: Vec::new(),
                },
                origin: [self.origin[0] - left as i32, self.origin[1] - top as i32],
            };
            for y in top..bottom {
                for x in left..right {
                    let [r, g, b, a] = pixel(x, y);
                    let a = if !wanted(a) { 0 } else if solid { 255 } else { a };
                    out.pixels.rgba.extend(if a == 0 { [0; 4] } else { [r, g, b, a] });
                }
            }
            out
        };
        Frame {
            shadow: cut(|a| a > 0 && a < 254, false),
            player: cut(|a| a == 254, true),
            body: cut(|a| a == 255, true),
        }
    }
}

/// Everything there is of one figure.
pub struct Person {
    pub job: Job,
    pub tribe: Tribe,
    pub acts: &'static [Act],
}

impl Person {
    pub fn act(&self, what: Move) -> Option<&'static Act> {
        self.acts.iter().find(|a| a.what == what)
    }

    /// Somebody who has no picture with a good in his hands walks without it.
    pub fn walk(&self, good: Option<Good>) -> Option<&'static Act> {
        good.and_then(|g| self.act(Move::Carry(g))).or_else(|| self.act(Move::Walk))
    }
}

/// All there are.
pub fn all() -> &'static [Person] {
    &people_table::ALL
}

/// `None`: the tribe has somebody of its own for this, or nobody has drawn him yet.
pub fn person(job: Job, tribe: Tribe) -> Option<&'static Person> {
    all().iter().find(|p| p.job == job && p.tribe == tribe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_walks_in_all_directions() {
        for p in all() {
            let who = format!("{:?} {:?}", p.job, p.tribe);
            let walk = p.act(Move::Walk).unwrap_or_else(|| panic!("{who} cannot walk"));
            assert_eq!(walk.rows(), 6, "{who}");
            for (i, a) in p.acts.iter().enumerate() {
                assert!(p.acts[..i].iter().all(|b| b.what != a.what), "{who}: {:?} twice", a.what);
            }
        }
        for (i, p) in all().iter().enumerate() {
            assert!(all()[..i].iter().all(|q| (q.job, q.tribe) != (p.job, p.tribe)), "{:?}", p.job);
        }
    }

    #[test]
    fn frames_are_whole_and_stand_on_their_point() {
        for p in all() {
            for a in p.acts {
                let mut dyed = false;
                for row in 0..a.rows() {
                    for frame in 0..a.frames() {
                        let what = format!("{:?} {:?} {:?} {row}/{frame}", p.job, p.tribe, a.what);
                        let f = a.frame(row, frame);
                        for c in [&f.shadow, &f.player, &f.body] {
                            let size = c.pixels.width * c.pixels.height * 4;
                            assert_eq!(c.pixels.rgba.len(), size as usize, "{what}");
                        }
                        let (body, [x, y]) = (&f.body.pixels, f.body.origin);
                        assert!(body.width > 5 && body.height > 10, "{what}: {body:?}");
                        // The point lies at the feet.
                        assert!(x > -20 && x < body.width as i32 + 20, "{what}: {x}");
                        assert!(y * 2 > body.height as i32 && y <= body.height as i32 + 12, "{what}: {y}");
                        assert!(f.shadow.pixels.rgba.chunks(4).all(|c| c[3] == 0 || c[3] == p.tribe.shadow()), "{what}");
                        assert!(f.player.pixels.rgba.chunks(4).all(|c| c[0] == c[1] && c[1] == c[2]), "{what}");
                        dyed |= f.player.pixels.width > 1;
                    }
                }
                assert!(dyed, "{:?} {:?} {:?}: no player's colour", p.job, p.tribe, a.what);
            }
        }
    }

    #[test]
    fn dye_is_full_at_the_lightest() {
        for t in Tribe::ALL {
            assert_eq!(t.dye(255, [240, 21, 130]), [240, 21, 130]);
            assert!(t.dye(90, [240, 21, 130])[0] < 120);
        }
    }
}
