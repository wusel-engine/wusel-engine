// SPDX-License-Identifier: GPL-3.0-or-later

//! Goods on their stacks, shots, smoke and other things that happen.

use super::{S4Look, direction, on_point, picture_id, put, table};
use crate::s4::files::{Frames, set};
use crate::s4::number;
use crate::equals::Tribe;
use crate::s4::pictures::{Picture, own_small};
use crate::s4::place::Place;
use wusel_drawings::small::{self, Small, Ware};
use wusel_formats::defines;
use wusel_formats_s3::contents::{Direction, Good, Settler};
use wusel_view_s3::look::*;

/// Stacks lie closer together than in Settlers IV.
const STACK: f32 = 0.56;
/// Heights of the flight, as in the look of Settlers III.
const SHOT_HEIGHT: f32 = 20.0;
const STONE_HEIGHT: f32 = 35.0;
const STONE_ARC: f32 = 280.0;

/// What we have drawn of a good that a tribe does not have in Settlers IV. `home`: it is the tribe
/// itself, not a people of Settlers III in its clothes.
pub(super) fn ware(good: Good, tribe: Tribe, home: bool) -> Option<Ware> {
    Some(match (good, tribe) {
        (Good::Gems, _) => Ware::Gems,
        (Good::Spear, Tribe::Roman | Tribe::Dark) if home => Ware::MedicBag,
        (Good::BallistaAmmo, Tribe::Trojan) => Ware::ArrowBundle,
        (Good::CannonAmmo, Tribe::Mayan) => Ware::PowderCharge,
        _ => return None,
    })
}

impl S4Look {
    pub(super) fn ware(&self, good: Good) -> Option<Ware> {
        ware(good, self.tribe, self.plans.is_some())
    }

    /// The first `count` pieces of a pile that we have drawn.
    pub(super) fn own_pile(&self, good: Good, count: u32) -> Option<Picture> {
        let (sheet, _) = small::find(Small::Pile(self.ware(good)?))?;
        Some(own_small(sheet, 0, count.clamp(1, 8) - 1))
    }

    pub(super) fn draw_icon(&self, good: Good, size: u32, pressed: bool, out: &mut Parts) -> Option<()> {
        let (sheet, _) = small::icon(self.ware(good)?, size)?;
        out.push(picture_id(own_small(sheet, 0, pressed as u32)));
        Some(())
    }

    pub(super) fn draw_stack(&self, good: Good, count: u8, out: &mut Parts) -> Option<()> {
        let theirs = || Some(self.pile(table::good(good, self.tribe)?, count as u32)?.paint(table::paint(good)));
        let pile = self.own_pile(good, count as u32).or_else(theirs)?;
        put(out, &Place { scale: STACK, origin: [0.0; 2] }, pile, [0.0; 2]);
        Some(())
    }

    /// An effect with smooth transparency, or else the plain one.
    fn effect_frames(&self, name: &str, direction: u32) -> Option<(u8, Frames)> {
        let job = number(defines::EFFECTS, name)?;
        [set::EFFECTS_SMOOTH, set::EFFECTS].into_iter().find_map(|s| {
            let set = self.files().set(s)?;
            Some((s, set.frames(job, direction).or_else(|| set.frames(job, 0))?))
        })
    }

    pub(super) fn draw_shot(
        &self,
        what: ShotKind,
        to: Direction,
        progress: f32,
        out: &mut Parts,
    ) -> Option<()> {
        let p = progress.clamp(0.0, 1.0);
        // The Mayans throw one of the charges that lie on the pile beside their machine.
        let cannon = what == ShotKind::Of(Settler::Cannon);
        if let Some(charge) = self.own_pile(Good::CannonAmmo, 1).filter(|_| cannon) {
            put(out, &Place { scale: STACK, origin: [0.0; 2] }, charge, [0.0; 2]);
            for part in &mut out.list {
                if !part.shadow {
                    part.at[1] -= SHOT_HEIGHT * (1.0 + p * (1.0 - p));
                }
                part.flat = p >= 1.0;
            }
            return Some(());
        }
        let (name, height) = match what {
            ShotKind::Arrow => ("EFFECT_FLYINGARROWS", SHOT_HEIGHT * (1.0 + p * (1.0 - p))),
            ShotKind::Of(Settler::Catapult) => {
                ("EFFECT_FLYINGSTONE1", STONE_HEIGHT * (1.0 - p) + STONE_ARC * p * (1.0 - p))
            }
            // the arrow thrower
            ShotKind::Of(Settler::Ballista) if self.tribe == Tribe::Trojan => {
                ("EFFECT_FLYINGARROWS", SHOT_HEIGHT * (1.0 + p * (1.0 - p)))
            }
            ShotKind::Of(_) => ("EFFECT_FLYINGSTONE1", SHOT_HEIGHT * (1.0 + p * (1.0 - p))),
        };
        let job = number(defines::EFFECTS, name)?;
        let set = self.files().set(set::EFFECTS)?;
        let dir = direction(to);
        let f = [0, 1, 5, 2, 4, 3].iter().find_map(|t| set.frames(job, (dir + t) % 6))?;
        let frame = ((p * f.count as f32) as u32).min(f.count - 1);
        put(out, &on_point(), Picture::new(set::EFFECTS, f.first + frame), [0.0, 0.0]);
        for part in &mut out.list {
            if !part.shadow {
                part.at[1] -= height;
            }
            part.flat = p >= 1.0;
        }
        Some(())
    }

    pub(super) fn draw_effect(
        &self,
        what: EffectInfo,
        progress: f32,
        out: &mut Parts,
    ) -> Option<()> {
        let p = progress.clamp(0.0, 0.9999);
        let (name, scale) = match what {
            EffectInfo::Dying { kind, direction, .. } => return self.draw_dying(kind, direction as u32, p, out),
            EffectInfo::Smoke { fire: false } => ("EFFECT_SMALLSMOKE05", 0.6),
            EffectInfo::Smoke { fire: true } => ("EFFECT_DARKSMOKE02", 0.6),
            EffectInfo::Collapse => ("EFFECT_CRUSHBIG", 0.7),
            // Settlers III has better ones.
            EffectInfo::Ghost | EffectInfo::Spell(_) | EffectInfo::Miracle(_) | EffectInfo::Blow => return None,
        };
        let (set, f) = self.effect_frames(name, 0)?;
        // The cloud of a collapse has blown away before its last pictures, which are empty.
        let empty = if what == EffectInfo::Collapse { 4 } else { 0 };
        let frame = (p * f.count.saturating_sub(empty).max(1) as f32) as u32;
        let place = Place { scale, origin: [0.0; 2] };
        let part = put(out, &place, Picture::new(set, f.first + frame), [0.0; 2]);
        part.alpha((p * 6.0).min((1.0 - p) * 4.0).min(1.0));
        out.list.retain(|p| !p.shadow);
        Some(())
    }
}
