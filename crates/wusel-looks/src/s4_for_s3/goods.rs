// SPDX-License-Identifier: GPL-3.0-or-later

//! Goods on their stacks, shots, smoke and other things that happen.

use super::{S4Look, direction, on_point, put, table};
use crate::s4::files::{Frames, set};
use crate::s4::number;
use crate::s4::pictures::Picture;
use crate::s4::place::Place;
use wusel_formats::defines;
use wusel_formats_s3::contents::{Direction, Good, Settler};
use wusel_view_s3::look::*;

/// Stacks lie closer together than in Settlers IV.
const STACK: f32 = 0.56;
/// Heights of the flight, as in the look of Settlers III.
const SHOT_HEIGHT: f32 = 20.0;
const STONE_HEIGHT: f32 = 35.0;
const STONE_ARC: f32 = 280.0;

impl S4Look {
    pub(super) fn draw_stack(&self, good: Good, count: u8, out: &mut Parts) -> Option<()> {
        let pile = self.pile(table::good(good, self.tribe)?, count as u32)?;
        let part = put(out, &Place { scale: STACK, origin: [0.0; 2] }, pile, [0.0; 2]);
        if good == Good::Gems {
            part.tint = table::GEMS;
        }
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
        let (name, height) = match what {
            ShotKind::Arrow => ("EFFECT_FLYINGARROWS", SHOT_HEIGHT * (1.0 + p * (1.0 - p))),
            ShotKind::Of(Settler::Catapult) => {
                ("EFFECT_FLYINGSTONE1", STONE_HEIGHT * (1.0 - p) + STONE_ARC * p * (1.0 - p))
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
            EffectInfo::Smoke { fire: false } => ("EFFECT_SMALLSMOKE05", 0.6),
            EffectInfo::Smoke { fire: true } => ("EFFECT_DARKSMOKE02", 0.6),
            EffectInfo::Collapse => ("EFFECT_CRUSHBIG", 0.7),
            // Settlers III has better ones.
            EffectInfo::Ghost | EffectInfo::Spell(_) => return None,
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
