// SPDX-License-Identifier: GPL-3.0-or-later

//! What a player plants and breeds: fields, hives, pigs, donkeys on their pasture. Trees, stones
//! and what lies around belong to the map: they are only asked for if everything is to look like
//! Settlers IV.

use super::{S4Look, SCALE, on_point, put, table};
use crate::s4::files::{Frames, set};
use crate::s4::number;
use crate::s4::pictures::{Picture, own_small};
use crate::s4::place::{Place, cell};
use wusel_drawings::small::{self, Small};
use wusel_formats::defines;
use wusel_formats_s3::map::types::Resource;
use wusel_view_s3::look::*;

impl S4Look {
    pub(super) fn draw_nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> Option<()> {
        match *what {
            NatureInfo::Crop { crop, phase } => self.field(crop, phase, at, out),
            NatureInfo::Hive { fill } => {
                let f = self.object(if fill < 2 { "OBJECT_HIVE_GROW" } else { "OBJECT_HIVE_FULL" })?;
                let frame = at.frame(f.count, 90, at.shift());
                put(out, &on_point(), Picture::new(set::OBJECTS, f.first + frame), [0.0; 2]);
                Some(())
            }
            NatureInfo::Pig => {
                let good = table::good(wusel_formats_s3::contents::Good::Pig, self.tribe)?;
                put(out, &on_point(), self.pile(good, 1)?, [0.0; 2]);
                Some(())
            }
            NatureInfo::Donkey => {
                let job = number(defines::SETTLER_JOB_PARTS_ANIMATIONS, "DONKEY_STAND")?;
                let number_of_set = set::SETTLERS + self.tribe as u8;
                let donkeys = self.files().set(number_of_set)?;
                // Turns round now and then.
                let turned = at.frame(6, 2000, at.shift());
                let f = (0..6).find_map(|t| donkeys.frames(job, (turned + t) % 6))?;
                let frame = at.frame(f.count, 90, at.shift());
                put(out, &on_point(), Picture::new(number_of_set, f.first + frame), [0.0; 2]);
                Some(())
            }
            NatureInfo::Tree { kind, phase } => self.tree(kind, phase, at, out),
            NatureInfo::Stone { left } => {
                let f = self.object(&format!("OBJECT_STONEMINE1_{:02}_OBJECT", left.min(12)))?;
                put(out, &on_point(), Picture::new(set::OBJECTS, f.first), [0.0; 2]);
                Some(())
            }
            NatureInfo::Decoration(number) => {
                let (name, size) = table::decoration(number)?;
                let f = self.object(&format!("OBJECT_{name}_OBJECT"))?;
                let frame = at.frame(f.count, 100, at.shift());
                let place = Place { scale: SCALE * size, origin: [0.0; 2] };
                put(out, &place, Picture::new(set::OBJECTS, f.first + frame), [0.0; 2]);
                Some(())
            }
            NatureInfo::Sign { found, amount } => {
                let some = 1 + ((amount.clamp(0.0, 1.0) * 3.0) as u8).min(2);
                if found == Some(Resource::Gems)
                    && let Some((sheet, _)) = small::find(Small::GemSign)
                {
                    put(out, &on_point(), own_small(sheet, 0, u32::from(some) - 1), [0.0; 2]);
                    return Some(());
                }
                let name = match found {
                    Some(Resource::Coal) => format!("COAL{some}"),
                    Some(Resource::GoldOre) => format!("GOLD{some}"),
                    Some(Resource::IronOre) => format!("IRON{some}"),
                    Some(Resource::Sulfur) => format!("SULFUR{some}"),
                    Some(Resource::Gems | Resource::Fish) | None => "EMPTY".into(),
                };
                let f = self.object(&format!("OBJECT_SHIELD_{name}_OBJECT"))?;
                put(out, &on_point(), Picture::new(set::OBJECTS, f.first), [0.0; 2]);
                Some(())
            }
            NatureInfo::Waves | NatureInfo::Fish => None,
        }
    }

    fn tree(&self, kind: u8, phase: TreePhase, at: Moment, out: &mut Parts) -> Option<()> {
        let name = table::tree(kind);
        let (step, done) = match phase {
            TreePhase::Growing(p) if p < 0.33 => ("GROW_01", None),
            TreePhase::Growing(p) if p < 0.66 => ("GROW_02", None),
            TreePhase::Growing(_) => ("GROW_03", None),
            TreePhase::Grown => ("GROWNUP", None),
            // Falls within a moment, is cut to pieces, and what is left rots slowly.
            TreePhase::Dead(p) if p < 0.03 => ("FALLDOWN", Some(p / 0.03)),
            TreePhase::Dead(p) if p < 0.06 => ("CHOPLOG_01", Some(0.0)),
            TreePhase::Dead(p) if p < 0.09 => ("CHOPLOG_02", Some(0.0)),
            TreePhase::Dead(p) if p < 0.1 => ("CHOPLOG_03", Some(0.0)),
            TreePhase::Dead(p) => ("DISAPPEAR", Some((p - 0.1) / 0.9)),
            // Settlers III has flames for that.
            TreePhase::Burning => return None,
        };
        let f = self.object(&format!("OBJECT_{name}_{step}"))?;
        let frame = match done {
            Some(p) => ((p.clamp(0.0, 1.0) * f.count as f32) as u32).min(f.count - 1),
            None => at.frame(f.count, 110, at.shift()),
        };
        put(out, &on_point(), Picture::new(set::OBJECTS, f.first + frame), [0.0; 2]);
        Some(())
    }

    /// One field of Settlers III takes the place of several plants of Settlers IV.
    fn field(&self, crop: Crop, phase: CropPhase, at: Moment, out: &mut Parts) -> Option<()> {
        let name = table::crop(crop, self.tribe);
        let step = match phase {
            CropPhase::Growing(p) if p < 0.34 => "GROW_01",
            CropPhase::Growing(p) if p < 0.67 => "GROW_02",
            CropPhase::Growing(_) => "GROW_03",
            CropPhase::Ripe => "GROWNUP",
            CropPhase::Harvested => "CUT",
        };
        let find = |step: &str| self.object(&format!("OBJECT_{name}_{step}"));
        let f: Frames = find(step).or_else(|| find("ROT")).or_else(|| find("GROW_01"))?;
        let place = Place { scale: on_point().scale * 0.85, origin: [0.0; 2] };
        let single = matches!(name, "GRAPE" | "AGAVE");
        let plants: &[[f32; 2]] =
            if single { &[[0.0; 2]] } else { &[[0.0, -0.6], [-0.35, 0.1], [0.5, 0.1], [0.3, 0.7]] };
        for (n, &[x, y]) in plants.iter().enumerate() {
            let frame = (at.shift() / 7 + n as u32 * 5) % f.count;
            put(out, &place, Picture::new(set::OBJECTS, f.first + frame), cell(x, y));
        }
        Some(())
    }
}
