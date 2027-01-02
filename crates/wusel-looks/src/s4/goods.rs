// SPDX-License-Identifier: GPL-3.0-or-later

//! Goods, flags and border stones.

use super::files::set;
use super::pictures::{Paint, Picture, WAVES, own_small};
use super::place::{Place, SCALE};
use super::{S4Look, on_node, pictures, put};
use crate::drawn::Drawing;
use crate::equals::{Tribe, good_s4};
use crate::look::*;
use crate::picture;
use wusel_drawings::small::{self, Small};
use wusel_drawings::wares;
use wusel_formats_s2::content::Good;

/// Goods are a little smaller at flags, where up to eight lie side by side.
pub const AT_FLAG_SCALE: f32 = 0.47;

/// In two rows before and beside the pole; the first lies in front.
pub const AT_FLAG: [[f32; 2]; 8] = [
    [2.0, 7.0],
    [-10.0, 5.0],
    [13.0, 4.0],
    [-20.0, 1.0],
    [-4.0, 0.0],
    [8.0, -2.0],
    [-14.0, -4.0],
    [18.0, -4.0],
];

/// How a good is shown: a picture and whether it is much smaller than usual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ware {
    Files(Picture),
    Own(Drawing),
}

/// Our own drawing of a good that only Settlers II has.
pub fn own_drawing(good: Good) -> Option<Drawing> {
    Some(match good {
        Good::Tongs => Drawing::Tongs,
        Good::Crucible => Drawing::Crucible,
        Good::Cleaver => Drawing::Cleaver,
        Good::RollingPin => Drawing::RollingPin,
        Good::Boat => Drawing::Boat,
        _ => return None,
    })
}

impl S4Look {
    /// One piece of a good.
    pub(super) fn ware(&self, good: Good, tribe: Tribe) -> Option<Ware> {
        if let Some(name) = good_s4(good, tribe).thing() {
            let picture = self.pile(name, 1)?;
            let paint = if good == Good::WaterEmpty { Paint::EmptyBucket } else { Paint::None };
            return Some(Ware::Files(picture.paint(paint)));
        }
        own_drawing(good).map(Ware::Own)
    }

    /// One piece of a ware that only Widelands has.
    pub(super) fn foreign_ware(&self, ware: wares::Ware) -> Option<Ware> {
        // (the bucket is there)
        if ware.name() == "buckets" {
            return self.ware(Good::WaterEmpty, self.tribes[0]);
        }
        Some(Ware::Files(pictures::foreign_ware(ware)))
    }

    /// `at` in picture pixels.
    pub(super) fn put_ware(&self, ware: Ware, place: &Place, at: [f32; 2], out: &mut Parts) {
        match ware {
            Ware::Files(picture) => put(out, place, picture, at),
            Ware::Own(drawing) => {
                out.scale = place.scale;
                let at = place.at(at[0], at[1]);
                out.shadow(pictures::drawing(drawing, true)).at = at;
                out.push(pictures::drawing(drawing, false)).at = at;
            }
        }
    }

    pub(super) fn draw_good(&self, good: Good, place: GoodPlace, out: &mut Parts) -> Option<()> {
        self.lay(self.ware(good, self.tribes[0])?, place, out)
    }

    pub(super) fn lay(&self, ware: Ware, place: GoodPlace, out: &mut Parts) -> Option<()> {
        match place {
            GoodPlace::Ground => {
                let place = Place { scale: AT_FLAG_SCALE, origin: [0.0; 2] };
                self.put_ware(ware, &place, [0.0; 2], out);
            }
            GoodPlace::Icon => {
                // In the middle, as large as the icons of Settlers II.
                const SIZE: f32 = 26.0;
                let id = match ware {
                    Ware::Files(picture) => picture.id(),
                    Ware::Own(drawing) => pictures::drawing(drawing, false),
                };
                let [left, top, right, bottom] =
                    picture::bounds(&self.image(id)?)?.map(|v| v as f32);
                out.scale = (SIZE / (right - left).max(bottom - top)).min(1.0);
                out.push(id).at(-(left + right) / 2.0, -(top + bottom) / 2.0);
            }
        }
        Some(())
    }

    pub(super) fn draw_flag(&self, kind: FlagKind, at: Moment, out: &mut Parts) -> Option<()> {
        let f = self.object("OBJECT_FLAG_OBJECT")?;
        let step = at.frame(WAVES, 1100, at.x as u32 * 5 + at.y as u32 * 3);
        let flag = Picture::new(set::OBJECTS, f.first).paint(Paint::Wave(step as u8));
        let place = |scale| Place { scale, origin: [0.0; 2] };
        match kind {
            FlagKind::Normal => put(out, &place(0.31), flag, [0.0; 2]),
            // Roads for donkeys: larger, held by stones.
            FlagKind::Large => {
                put(out, &place(0.4), flag, [0.0; 2]);
                put(out, &place(0.3), self.pile("GOOD_STONE", 2)?, [0.0, 4.0]);
            }
            // At the shore, between reeds.
            FlagKind::Water => {
                let reed = Picture::new(set::OBJECTS, self.object("OBJECT_REED1_OBJECT")?.first);
                put(out, &place(0.31), flag, [0.0; 2]);
                put(out, &place(0.3), reed, [0.0, 6.0]);
            }
        }
        Some(())
    }

    pub(super) fn draw_border_stone(&self, out: &mut Parts) -> Option<()> {
        let f = self.object("OBJECT_BOUNDARY_OBJECT")?;
        let stone = Picture::new(set::OBJECTS, f.first).paint(Paint::PlayerStone);
        put(out, &on_node(), stone, [0.0; 2]);
        Some(())
    }

    pub(super) fn draw_shot(&self, what: &ShotInfo, out: &mut Parts) -> Option<()> {
        match what {
            ShotInfo::Flying { .. } => boulder(what, out)?,
            ShotInfo::Bursting(progress) => {
                let job = super::number(wusel_formats::defines::EFFECTS, "EFFECT_IMPACT_GROUND")?;
                let f = self.files().set(set::EFFECTS)?.frames(job, 0)?;
                let frame = f.first + progress.step(f.count);
                put(out, &on_node(), Picture::new(set::EFFECTS, frame), [0.0; 2]);
            }
        }
        Some(())
    }
}

/// The stone of a catapult in flight, or its shadow. Nothing of anything else.
pub(crate) fn boulder(what: &ShotInfo, out: &mut Parts) -> Option<()> {
    // The machine needs a moment to swing (its picture still has the stone), and it stands high.
    const SWINGS: u32 = 100;
    const HIGH: f32 = 36.0;
    let ShotInfo::Flying { shadow, flight } = what else { return Some(()) };
    if flight.done < SWINGS && flight.length > SWINGS {
        return Some(());
    }
    let (sheet, _) = small::find(Small::Boulder)?;
    out.scale = SCALE;
    if *shadow {
        out.shadow(own_small(sheet, 1, 0).shadow());
    } else {
        let stone = own_small(sheet, 0, flight.done / 70 % 8);
        out.push(stone.id()).at = [0.0, HIGH * (flight.fraction() - 1.0)];
    }
    Some(())
}
