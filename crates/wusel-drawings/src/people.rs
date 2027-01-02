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

use crate::pack::{File, there};
use crate::people_table;
use crate::sheet::Sheet;

pub use crate::sheet::{Cut, Frame};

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
    /// Explores where nobody has been. Only The Settlers II has him, as the following.
    Scout,
    /// A soldier of the fourth of five ranks.
    Officer,
    /// In his boat; what he carries lies before him, towards the bow.
    Rower,
    /// The machine of an emplacement, see [`crate::Kind::Catapult`]. It stands ([`Move::Walk`], one picture)
    /// and throws.
    Catapult,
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
    /// Is hit, falls and lies there: from the first frame to the last, which stays.
    Die,
    /// 16 sides instead of six directions, frame 0 empty, 1 loaded.
    Turn,
    /// While it is made: one picture.
    Built,
    /// Of a [`Job::Rower`], frame by frame like [`Move::Walk`]: only what is nearer to the viewer than a load
    /// when he rows to the north, to be drawn over it.
    Over,
}

/// One move, seen from all sides: the rows are six directions, east, south-east, south-west, west,
/// north-west, north-east. [`Move::Turn`] has 16, clockwise from the east.
pub struct Act {
    pub what: Move,
    sheet: Sheet,
}

impl Act {
    pub(crate) const fn new(
        what: Move,
        file: File,
        cells: [u8; 2],
        origin: [i32; 2],
    ) -> Self {
        Self { what, sheet: Sheet::packed(file, cells, origin) }
    }

    pub const fn rows(&self) -> usize {
        self.sheet.rows()
    }

    pub const fn frames(&self) -> usize {
        self.sheet.frames()
    }

    /// See [`Sheet::frame`].
    pub fn frame(&self, row: usize, frame: usize) -> Frame {
        self.sheet.frame(row, frame)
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

/// All there are. Whether their pictures are here says [`crate::pack::there`].
pub fn all() -> &'static [Person] {
    &people_table::ALL
}

/// `None`: the tribe has somebody of its own for this, nobody has drawn him yet, or his pictures
/// are not here.
pub fn person(job: Job, tribe: Tribe) -> Option<&'static Person> {
    all().iter().find(|p| p.job == job && p.tribe == tribe).filter(|_| there())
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
                        assert!(body.width > 5 && body.height > 9, "{what}: {body:?}");
                        // The point lies at the feet. (Who falls may do so towards the viewer. In a
                        // boat it is the middle of the boat, which reaches further down.)
                        assert!(x > -20 && x < body.width as i32 + 20, "{what}: {x}");
                        let falls = a.what == Move::Die && frame > 0;
                        let part = if p.job == Job::Rower { 3 } else { 2 };
                        assert!(y * part > body.height as i32 || falls && y > -20, "{what}: {y}");
                        assert!(y <= body.height as i32 + 12, "{what}: {y}");
                        assert!(f.shadow.pixels.rgba.chunks(4).all(|c| c[3] == 0 || c[3] == p.tribe.shadow()), "{what}");
                        assert!(f.player.pixels.rgba.chunks(4).all(|c| c[0] == c[1] && c[1] == c[2]), "{what}");
                        dyed |= f.player.pixels.width > 1;
                    }
                }
                assert!(dyed, "{:?} {:?} {:?}: no player's colour", p.job, p.tribe, a.what);
            }
        }
    }

    /// Fighters of ours fall: at the end they lie lower than they stood. (Who falls away from the
    /// viewer reaches nearly as far up in the picture as before.)
    #[test]
    fn every_fighter_can_die() {
        let of_ours = |p: &&Person| matches!(p.job, Job::Special(_) | Job::Leader | Job::Pikeman(_));
        let fighters: Vec<_> = all().iter().filter(of_ours).collect();
        assert_eq!(fighters.len(), 4 * 3 + 4 + 4 * 3);
        for p in fighters {
            let who = format!("{:?} {:?}", p.job, p.tribe);
            let die = p.act(Move::Die).unwrap_or_else(|| panic!("{who} cannot die"));
            assert!(die.rows() == 6 && die.frames() >= 8, "{who}");
            let tops = |frame| [0, 1, 2, 3, 4, 5].map(|row| die.frame(row, frame).body.origin[1]);
            let (stood, lies) = (tops(0), tops(die.frames() - 1));
            assert!(stood.iter().zip(lies).all(|(a, b)| b <= *a), "{who}: {stood:?}, then {lies:?}");
            assert!(lies.iter().sum::<i32>() * 4 < stood.iter().sum::<i32>() * 3, "{who}: {stood:?}, then {lies:?}");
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
