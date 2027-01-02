// SPDX-License-Identifier: GPL-3.0-or-later

//! Trees, stones, fields, animals, signs and what lies around.

use super::files::{Frames, set};
use super::pictures::{self, Paint, Picture};
use super::place::{Place, SCALE, cell};
use super::play::walk_frame;
use super::{S4Look, number, on_node, put, tint_from};
use crate::equals::{Dress, decoration_s4, tree_s4};
use crate::look::*;
use wusel_formats::defines;
use wusel_formats_s2::content::{MapPicture, map};
use wusel_formats_s2::map::Resource;

/// The steps of a vine, from planted to ripe.
const VINES: [&str; 4] = ["GROW_01", "GROW_02", "GROW_03", "GROWNUP"];

impl S4Look {
    pub(super) fn draw_nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> Option<()> {
        match what {
            NatureInfo::Tree { kind, phase } => self.tree(*kind, *phase, at, out),
            NatureInfo::Granite { kind, size } => {
                // 13 pictures from nearly nothing to untouched, for two kinds
                // with six sizes each. The rocks of Settlers II are wide.
                let left = (*size).min(5) * 2 + 1 + (*kind).min(1);
                let f = self.object(&format!("OBJECT_STONEMINE1_{left:02}_OBJECT"))?;
                let place = Place { scale: SCALE * 1.2, origin: [0.0; 2] };
                put(out, &place, Picture::new(set::OBJECTS, f.first), [0.0; 2]);
                Some(())
            }
            NatureInfo::Grain { kind, size, growing } => {
                self.field(*kind, *size, 1.0, out)?;
                if let Some(p) = growing.filter(|_| *size < 3) {
                    // The next size already shows through.
                    self.field(*kind, *size + 1, p.fraction(), out)?;
                }
                Some(())
            }
            NatureInfo::GrainWithering { kind, progress, .. } => {
                self.field(*kind, 4, 1.0 - progress.fraction(), out)
            }
            NatureInfo::Decoration(picture) => self.decoration(*picture, at, out),
            NatureInfo::Sign { found, fading } => {
                self.sign(*found, out)?;
                if let Some(p) = fading {
                    fade(out, 1.0 - p.fraction());
                }
                Some(())
            }
            NatureInfo::Animal { species, direction, pose, fading } => {
                self.animal(*species, *direction as u32, *pose, at, out)?;
                if let Some(p) = fading {
                    fade(out, 1.0 - p.fraction());
                }
                Some(())
            }
            NatureInfo::Skeleton { kind } => {
                let bones = Place { scale: SCALE * 0.6, origin: [0.0; 2] };
                let number = 2 - (*kind & 1);
                let f = self.object(&format!("OBJECT_SKELETONDESERT{number}_OBJECT"))?;
                put(out, &bones, Picture::new(set::OBJECTS, f.first), [0.0; 2]);
                Some(())
            }
            NatureInfo::Vine { size, growing, .. } => {
                self.vines(VINES[(*size).min(3) as usize], 1.0, out)?;
                if let Some(p) = growing.filter(|_| *size < 3) {
                    self.vines(VINES[*size as usize + 1], p.fraction(), out)?;
                }
                Some(())
            }
            NatureInfo::VineWithering { size, progress, .. } => {
                self.vines(VINES[(*size).min(3) as usize], 1.0 - progress.fraction(), out)
            }
            NatureInfo::CutVine { .. } => self.vines("CUT", 1.0, out),
            NatureInfo::Drawn(thing, stage) => {
                put(out, &on_node(), pictures::plant(*thing, *stage), [0.0; 2]);
                Some(())
            }
            // An addon's piles are drawn as in Settlers II.
            NatureInfo::Pile(_) | NatureInfo::Ashes => None,
        }
    }

    fn tree(&self, kind: u8, phase: TreePhase, at: Moment, out: &mut Parts) -> Option<()> {
        let (tree, dress) = tree_s4(kind, self.source.landscape);
        let name = tree.thing()?;
        let frames = |part: &str| self.object(&format!("{name}_{part}"));
        let paint = match dress {
            Dress::Plain | Dress::Tint(_) => Paint::None,
            Dress::Snow => Paint::Snow,
            Dress::Pale => Paint::Pale,
            Dress::Rust => Paint::Rust,
        };
        let picture = |f: Frames, n: u32| {
            Picture::new(set::OBJECTS, f.first + n.min(f.count - 1)).paint(paint)
        };
        let sway = |f: Frames| at.frame(f.count, f.count * 110, at.x as u32 * 7 + at.y as u32 * 3);
        const YOUNG: [&str; 4] = ["GROW_01", "GROW_02", "GROW_03", "GROWNUP"];
        match phase {
            TreePhase::Grown => {
                let f = frames("GROWNUP")?;
                put(out, &on_node(), picture(f, sway(f)), [0.0; 2]);
            }
            TreePhase::Young { size, growing } => {
                let f = frames(YOUNG[size.min(2) as usize])?;
                let mut place = on_node();
                if let Some(p) = growing {
                    // Stretches a little until the next picture fits.
                    place.scale *= 1.0 + 0.25 * p.fraction();
                }
                put(out, &place, picture(f, sway(f)), [0.0; 2]);
            }
            TreePhase::Falling(p) => {
                let f = frames("FALLDOWN")?;
                put(out, &on_node(), picture(f, p.step(f.count)), [0.0; 2]);
            }
            TreePhase::Lying => put(out, &on_node(), picture(frames("LYING")?, 0), [0.0; 2]),
        }
        if let Dress::Tint(color) = dress {
            tint_from(out, 0, color);
        }
        Some(())
    }

    /// A field of Settlers II is as large as nine cells of Settlers IV, each
    /// with its own ears. The farmer works on the node: most ears stand
    /// behind it.
    fn field(&self, kind: u8, size: u8, alpha: f32, out: &mut Parts) -> Option<()> {
        let part = ["GROW_01", "GROW_02", "GROW_03", "GROWNUP", "ROT"][size.min(4) as usize];
        let f = self.object(&format!("OBJECT_WHEAT{}_{part}", kind.min(1) + 1))?;
        let from = out.list.len();
        let place = Place { scale: SCALE * 0.8, origin: [0.0, -6.0] };
        for y in -1..=1 {
            for x in -1..=1 {
                let at = cell(x as f32 * 1.1 + y as f32 * 0.5, y as f32);
                let frame = ((x + 1) * 5 + (y + 1) * 3) as u32 % f.count;
                put(out, &place, Picture::new(set::OBJECTS, f.first + frame), at);
            }
        }
        for p in &mut out.list[from..] {
            p.alpha(alpha);
        }
        Some(())
    }

    /// Vines of an addon: two rows of posts, those in front between the others.
    fn vines(&self, part: &str, alpha: f32, out: &mut Parts) -> Option<()> {
        let f = self.object(&format!("OBJECT_GRAPE_{part}"))?;
        let from = out.list.len();
        let place = Place { scale: SCALE * 0.8, origin: [0.0, -2.0] };
        for (x, y) in [(-2.7, -1.4), (-0.7, -1.4), (1.3, -1.4), (-0.6, 0.8), (1.4, 0.8)] {
            put(out, &place, Picture::new(set::OBJECTS, f.first), cell(x, y));
        }
        for p in &mut out.list[from..] {
            p.alpha(alpha);
        }
        Some(())
    }

    fn sign(&self, found: Option<(Resource, u8)>, out: &mut Parts) -> Option<()> {
        let what = match found {
            Some((Resource::Iron, n)) => ("IRON", n),
            Some((Resource::Gold, n)) => ("GOLD", n),
            Some((Resource::Coal, n)) => ("COAL", n),
            Some((Resource::Granite, n)) => ("STONE", n),
            Some((Resource::Water | Resource::Fish, _)) | None => ("EMPTY", 0),
        };
        let name = match what {
            ("EMPTY", _) => "OBJECT_SHIELD_EMPTY_OBJECT".to_string(),
            (ore, n) => format!("OBJECT_SHIELD_{ore}{}_OBJECT", 1 + n.min(7) / 3),
        };
        let f = self.object(&name)?;
        if matches!(found, Some((Resource::Water, _))) {
            // No sign for water: a full bucket.
            let place = Place { scale: 0.42, origin: [0.0; 2] };
            put(out, &place, self.pile("GOOD_WATER", 1)?, [0.0; 2]);
        } else {
            put(out, &on_node(), Picture::new(set::OBJECTS, f.first), [0.0; 2]);
        }
        Some(())
    }

    fn animal(
        &self,
        species: Species,
        direction: u32,
        pose: AnimalPose,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let name = match species {
            Species::PolarBear => "ANIMAL_WILDBEAR",
            Species::WhiteRabbit => "ANIMAL_RABBIT2",
            Species::GreyRabbit => "ANIMAL_RABBIT",
            Species::Fox => "ANIMAL_FOX",
            Species::Stag => "ANIMAL_DEERMA",
            Species::Deer => "ANIMAL_DEERFE",
            Species::Sheep => {
                put(out, &on_node(), self.pile("GOOD_SHEEP", 1)?, [0.0; 2]);
                if pose == AnimalPose::Dead {
                    tint_from(out, 0, [200, 180, 175]);
                }
                return Some(());
            }
            Species::Duck => {
                let job = number(defines::EFFECTS, "EFFECT_DUCKMA")?;
                let effects = self.files().set(set::EFFECTS)?;
                let f = effects.frames(job, direction).or_else(|| effects.frames(job, 0))?;
                let frame = at.frame(f.count, f.count * 120, at.x as u32);
                put(out, &on_node(), Picture::new(set::EFFECTS, f.first + frame), [0.0; 2]);
                return Some(());
            }
        };
        let animals = self.files().set(set::ANIMALS)?;
        let frames = |action: &str| {
            let job = number(defines::ANIMAL_GFX_JOBS, &format!("{name}_{action}"))?;
            [0, 1, 5, 2, 4, 3].iter().find_map(|t| animals.frames(job, (direction + t) % 6))
        };
        let walk = frames("WALK")?;
        let (f, frame) = match pose {
            AnimalPose::Walk { cycle } => (walk, walk_frame(cycle, walk.count)),
            AnimalPose::Stand => (walk, 0),
            AnimalPose::Dead => {
                let die = frames("DIE").unwrap_or(walk);
                (die, die.count - 1)
            }
        };
        let paint = if species == Species::PolarBear { Paint::White } else { Paint::None };
        put(out, &on_node(), Picture::new(set::ANIMALS, f.first + frame).paint(paint), [0.0; 2]);
        Some(())
    }

    fn decoration(&self, picture: MapPicture, at: Moment, out: &mut Parts) -> Option<()> {
        // What is left of a tree when its trunk has been carried away.
        let (name, size) = match picture {
            MapPicture::Map(map::STUMP) => ("OBJECT_TREE01A_NO_MORE_LOG".to_owned(), 0.8),
            picture => decoration_s4(picture).map(|(name, size)| (format!("OBJECT_{name}_OBJECT"), size))?,
        };
        let f = self.object(&name)?;
        let frame = if f.count > 1 { at.frame(f.count, f.count * 100, at.x as u32 * 3) } else { 0 };
        let place = Place { scale: SCALE * size, origin: [0.0; 2] };
        put(out, &place, Picture::new(set::OBJECTS, f.first + frame), [0.0; 2]);
        Some(())
    }
}

fn fade(out: &mut Parts, alpha: f32) {
    for p in &mut out.list {
        p.alpha(alpha);
    }
}
