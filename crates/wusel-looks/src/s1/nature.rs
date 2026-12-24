// SPDX-License-Identifier: GPL-3.0-or-later

//! Trees, stones, fields, signs and what lies around. The first game has no animals on the
//! land.

use super::{PICTURE, S1Look, put};
use crate::look::*;
use wusel_formats_s1::content::object::{self, picture};
use wusel_formats_s2::content::{MapPicture, map};
use wusel_formats_s2::map::Resource;

/// Is it one of the conifers of Settlers II?
fn is_pine(kind: u8) -> bool {
    matches!(kind, 0 | 8)
}

impl S1Look {
    pub(super) fn draw_nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> Option<()> {
        let mut show = |object: u8| Some(put(out, picture(object)?, [0.0; 2]));
        match *what {
            NatureInfo::Tree { kind, phase } => {
                let pine = is_pine(kind);
                let first = if pine { object::PINE } else { object::TREE };
                let sway = at.frame(8, 16 * PICTURE, at.x as u32 * 5 + at.y as u32 * 3) as u8;
                match phase {
                    TreePhase::Grown => return show(first + sway),
                    TreePhase::Young { size: 0 | 1, .. } => {
                        return show(if pine { object::NEW_PINE } else { object::NEW_TREE });
                    }
                    TreePhase::Young { .. } => {
                        out.scale = 0.7;
                        put(out, picture(first + sway)?, [0.0; 2]);
                    }
                    TreePhase::Falling(p) => {
                        let first = if pine { object::FELLED_PINE } else { object::FELLED_TREE };
                        return show(first + p.step(2) as u8);
                    }
                    TreePhase::Lying => {
                        return show(if pine { object::FELLED_PINE } else { object::FELLED_TREE } + 3);
                    }
                }
                Some(())
            }
            NatureInfo::Granite { size, .. } => show(object::STONE + 7 - size.min(7)),
            NatureInfo::Grain { size, growing, .. } => {
                // Six pictures for the four sizes of Settlers II.
                let grown = size.min(3) * 5 / 3 + growing.is_some_and(|p| p.fraction() > 0.5) as u8;
                show(object::FIELD + grown.min(5))
            }
            NatureInfo::GrainWithering { .. } => show(object::OLD_FIELD),
            NatureInfo::Decoration(MapPicture::First(n)) => show(match n as u8 {
                // Palms and trees in the water sway too.
                n @ object::PALM..32 => {
                    let first = n / 4 * 4;
                    first + at.frame(4, 8 * PICTURE, n as u32 + at.x as u32 * 3) as u8
                }
                n => n,
            }),
            NatureInfo::Decoration(MapPicture::Map(n)) if n == map::STUMP => show(object::STUMP),
            NatureInfo::Decoration(MapPicture::Map(n))
                if n == map::CUT_FIELD || n == map::CUT_FIELD + 5 =>
            {
                show(object::OLD_FIELD)
            }
            NatureInfo::Decoration(_) => None,
            NatureInfo::Sign { found, .. } => show(match found {
                None | Some((Resource::Water | Resource::Fish, _)) => object::EMPTY_SIGN,
                Some((resource, amount)) => {
                    let kind = match resource {
                        Resource::Gold => 0,
                        Resource::Iron => 1,
                        Resource::Coal => 2,
                        _ => 3,
                    };
                    object::SIGN + kind * 2 + (amount < 4) as u8
                }
            }),
            NatureInfo::Skeleton { kind } => show(object::SKELETON + (kind & 1)),
            // The addons' vines and piles are drawn as in Settlers II.
            NatureInfo::Animal { .. }
            | NatureInfo::Vine { .. }
            | NatureInfo::VineWithering { .. }
            | NatureInfo::CutVine { .. }
            | NatureInfo::Pile(_)
            | NatureInfo::Ashes
            | NatureInfo::Drawn(..) => None,
        }
    }
}
