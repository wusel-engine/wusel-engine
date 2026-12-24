// SPDX-License-Identifier: GPL-3.0-or-later

//! Trees, stones, fields, signs and what lies around. Settlers III has no wild animals: those of
//! Settlers II stay.

use super::{Paint, S3Look, SCALE, beside, fade, lay, on_node, tint_from};
use crate::equals::{Dress, decoration_s3, tree_s3};
use crate::look::*;
use crate::s4::place::Place;
use wusel_formats_s2::content::Good;
use wusel_formats_s2::map::Resource;
use wusel_formats_s3::map::types::Resource as Ore;
use wusel_view_s3::look::{self as three, Crop, CropPhase, Look as _};

/// The decoration of Settlers III that shows bones.
const BONES: u8 = 49;

impl S3Look {
    pub(super) fn draw_nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> Option<()> {
        let now = three::Moment { time: at.time as u64, x: at.x, y: at.y };
        let show = |what, place: &Place, out: &mut Parts| self.ask(place, out, |l, o| l.nature(&what, now, o));
        match *what {
            NatureInfo::Tree { kind, phase } => self.tree(kind, phase, now, out),
            NatureInfo::Granite { kind, size } => {
                // 13 pictures from nearly nothing to untouched, for two kinds with six sizes each.
                let left = size.min(5) * 2 + 1 + kind.min(1);
                show(three::NatureInfo::Stone { left }, &on_node(), out)
            }
            NatureInfo::Grain { size, growing, .. } => {
                self.field(Crop::Corn, size, growing, out)
            }
            NatureInfo::Vine { size, growing, .. } => self.field(Crop::Wine, size, growing, out),
            NatureInfo::GrainWithering { progress, .. } => {
                self.rows(Crop::Corn, CropPhase::Harvested, out)?;
                fade(out, 0, 1.0 - progress.fraction());
                Some(())
            }
            NatureInfo::VineWithering { progress, .. } => {
                self.rows(Crop::Wine, CropPhase::Harvested, out)?;
                fade(out, 0, 1.0 - progress.fraction());
                Some(())
            }
            NatureInfo::CutVine { .. } => self.rows(Crop::Wine, CropPhase::Harvested, out),
            NatureInfo::Decoration(picture) => {
                let (number, size) = decoration_s3(picture)?;
                let place = Place { scale: SCALE * size, origin: [0.0; 2] };
                show(three::NatureInfo::Decoration(number), &place, out)
            }
            NatureInfo::Sign { found, fading } => {
                self.sign(found, now, out)?;
                if let Some(p) = fading {
                    fade(out, 0, 1.0 - p.fraction());
                }
                Some(())
            }
            NatureInfo::Skeleton { .. } => {
                let place = Place { scale: SCALE * 0.8, origin: [0.0; 2] };
                show(three::NatureInfo::Decoration(BONES), &place, out)
            }
            // A charburner's piles are drawn as in Settlers II.
            NatureInfo::Animal { .. } | NatureInfo::Pile(_) | NatureInfo::Ashes | NatureInfo::Drawn(..) => None,
        }
    }

    fn tree(&self, kind: u8, phase: TreePhase, now: three::Moment, out: &mut Parts) -> Option<()> {
        let (tree, dress) = tree_s3(kind, self.source.landscape);
        let kind = tree.thing()?;
        let paint = match dress {
            Dress::Plain | Dress::Tint(_) => Paint::None,
            Dress::Snow => Paint::Snow,
            Dress::Pale => Paint::Pale,
            Dress::Rust => Paint::Rust,
        };
        let mut place = on_node();
        let phase = match phase {
            TreePhase::Grown => three::TreePhase::Grown,
            TreePhase::Young { size, growing } => {
                if let Some(p) = growing {
                    // Stretches a little until the next picture fits.
                    place.scale *= 1.0 + 0.25 * p.fraction();
                }
                three::TreePhase::Growing([0.1, 0.5, 0.9][size.min(2) as usize])
            }
            // Falls, and lies there without its branches.
            TreePhase::Falling(p) => three::TreePhase::Dead(p.fraction() * 0.0299),
            TreePhase::Lying => three::TreePhase::Dead(0.05),
        };
        let mut parts = three::Parts::default();
        let tree = three::NatureInfo::Tree { kind, phase };
        self.source.original.nature(&tree, now, &mut parts).then_some(())?;
        lay(&mut parts, &place, paint, out);
        if let Dress::Tint(color) = dress {
            tint_from(out, 0, color);
        }
        Some(())
    }

    /// `size` 0 to 3, which is ripe.
    fn field(&self, crop: Crop, size: u8, growing: Option<Progress>, out: &mut Parts) -> Option<()> {
        let done = size as f32 + growing.map_or(0.0, Progress::fraction);
        let phase =
            if size >= 3 { CropPhase::Ripe } else { CropPhase::Growing((done / 3.0).min(0.99)) };
        self.rows(crop, phase, out)
    }

    /// A field of Settlers II is as large as nine points of Settlers III, each with its own plant.
    /// The farmer works on the node: most of them stand behind it.
    fn rows(&self, crop: Crop, phase: CropPhase, out: &mut Parts) -> Option<()> {
        let mut parts = three::Parts::default();
        let what = three::NatureInfo::Crop { crop, phase };
        for y in -1..=1 {
            for x in -1..=1 {
                let mut one = three::Parts::default();
                let moment = three::Moment { time: 0, x: (x + 1) as u16, y: (y + 1) as u16 };
                self.source.original.nature(&what, moment, &mut one).then_some(())?;
                for mut p in one.list {
                    p.at[0] += x as f32 * 17.0 - y as f32 * 7.0;
                    p.at[1] += y as f32 * 10.0;
                    p.row = y as f32;
                    parts.list.push(p);
                }
            }
        }
        lay(&mut parts, &Place { scale: SCALE * 0.8, origin: [0.0, -4.0] }, Paint::None, out);
        Some(())
    }

    fn sign(&self, found: Option<(Resource, u8)>, now: three::Moment, out: &mut Parts) -> Option<()> {
        let place = Place { scale: SCALE * 1.2, origin: [0.0; 2] };
        let ore = match found {
            Some((Resource::Water, _)) => {
                // No sign for water: a full bucket.
                return self.put_ware(Good::Water, &on_node(), out);
            }
            Some((Resource::Iron, _)) => Some(Ore::IronOre),
            Some((Resource::Gold, _)) => Some(Ore::GoldOre),
            Some((Resource::Coal, _)) => Some(Ore::Coal),
            Some((Resource::Granite | Resource::Fish, _)) | None => None,
        };
        let amount = found.map_or(0.0, |(_, n)| n.min(7) as f32 / 7.0);
        let sign = three::NatureInfo::Sign { found: ore, amount };
        self.ask(&place, out, |l, o| l.nature(&sign, now, o))?;
        if let Some((Resource::Granite, n)) = found {
            // None for granite either: an empty one with stones before it.
            let stones = Place { scale: 0.45, ..beside(3.0, 3.0) };
            let good = wusel_formats_s3::contents::Good::Stone;
            self.ask(&stones, out, |l, o| l.stack(good, 1 + n.min(7) / 3, o))?;
        }
        Some(())
    }
}
