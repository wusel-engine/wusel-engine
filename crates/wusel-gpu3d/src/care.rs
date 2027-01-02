// SPDX-License-Identifier: GPL-3.0-or-later

//! How much care is taken with a picture: all of it on a card that has the time for it, less on a phone.
//! What the shaders leave out is known when they are built, so that it costs nothing at all.

use wusel_gpu::gpu::Gpu;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Care {
    /// Samples of a pixel for smooth edges: 4 or 1
    pub samples: u32,
    /// Does anything throw shadows? Otherwise nothing of what follows about them matters
    pub shadows: bool,
    /// Side of a picture of the sun, in pixels
    pub shade: u32,
    /// Have shadows soft edges?
    pub soft: bool,
    /// Are there two pictures of the sun, a fine one and a coarse one for what is far away? Otherwise shadows end there
    pub wide: bool,
    /// Is the fine picture of the sun painted only for every second picture? Then the shadow of whoever walks is one behind
    pub turns: bool,
    /// Has water waves of many sizes, strokes of light and a sky in it? Otherwise only a few of all that
    pub waves: bool,
    /// Have clouds small tatters, and shadows that go over the land?
    pub clouds: bool,
    /// Does high grass grow around the eye?
    pub grass: bool,
    /// Has everything the small bumps, the gloss and the light of its own that its pictures know? The bumps of the
    /// ground are painted on its pages
    pub bumps: bool,
    /// Are pages of the ground painted with everything there is? Otherwise with the two kinds there are most of
    pub pages: bool,
    /// Into how many parts a new one is divided, of which each picture paints one; with 1 each picture paints as
    /// many whole ones as the card seems to have time for
    pub parts: u32,
    /// So many pages the ground has at most
    pub kept: u32,
    /// Side of the largest pictures the ground is painted with, in pixels
    pub ground: u32,
    /// The same for those of everything else, unless the card knows them packed
    pub paint: u32,
    /// Dots of a small picture of a whole thing, along a side
    pub stamps: u32,
    /// So many times as large as usual are the dots of the ground
    pub dots: f32,
    /// So many times as far as usual the nets of ground and water may be off
    pub nets: f32,
    /// Things are as coarse as if they were so many times smaller
    pub coarse: f32,
    /// And they become small pictures of themselves as early as if they were so many times smaller (their shadows
    /// as `coarse` says): such a picture shows no needles, so what is near should not be one
    pub flat: f32,
    /// Puffs of smoke that hide less than this become fewer instead of fainter
    pub thin: f32,
    /// Does a picture smaller than the window get its colours before it is enlarged? That takes a card little time for
    /// each pixel of the window, but edges are less smooth
    pub finished: bool,
    /// How sharp a surface stays at a flat angle, at most: 1 to 16
    pub sharp: u16,
    /// The smallest part of the window that is drawn, each way
    pub least: f32,
    /// A card that needs less than this part of its time for a picture as large as the window has enough for the next
    /// finer one of [`Care::LEVELS`]
    pub spare: f32,
}

impl Care {
    pub const FULL: Care = Care {
        samples: 4,
        shadows: true,
        shade: 2048,
        soft: true,
        wide: true,
        turns: false,
        waves: true,
        clouds: true,
        grass: true,
        bumps: true,
        pages: true,
        parts: 1,
        kept: 256,
        ground: 1024,
        paint: u32::MAX,
        stamps: 48,
        dots: 1.0,
        nets: 1.0,
        coarse: 1.0,
        flat: 1.0,
        thin: 0.05,
        finished: false,
        sharp: 16,
        least: 0.75,
        spare: 0.0,
    };

    /// What few people miss is gone.
    pub const FAIR: Care = Care {
        shade: 1024,
        clouds: false,
        grass: false,
        parts: 2,
        kept: 160,
        paint: 1024,
        nets: 1.3,
        coarse: 1.3,
        flat: 1.0,
        sharp: 8,
        least: 0.7,
        spare: 0.65,
        ..Care::FULL
    };

    /// For the card of a phone, which has a twentieth of the time.
    pub const LEAN: Care = Care {
        samples: 1,
        shadows: true,
        shade: 1024,
        soft: false,
        wide: true,
        turns: true,
        waves: false,
        clouds: false,
        grass: false,
        bumps: false,
        pages: false,
        parts: 4,
        kept: 96,
        ground: 512,
        paint: 512,
        stamps: 32,
        dots: 1.8,
        nets: 2.0,
        coarse: 2.3,
        flat: 1.2,
        thin: 0.1,
        finished: true,
        sharp: 2,
        least: 0.4,
        spare: 0.35,
    };

    /// All that a slow card can do without.
    pub const BARE: Care = Care {
        shade: 768,
        wide: false,
        kept: 64,
        thin: 0.2,
        sharp: 1,
        least: 0.3,
        spare: 0.65,
        ..Care::LEAN
    };

    /// The same without shadows: everything that throws one is drawn once and not twice.
    pub const PLAIN: Care = Care { shadows: false, shade: 16, ..Care::BARE };

    /// From the finest to the fastest. (Players choose them by their number, which is remembered as well: new ones
    /// come last.)
    pub const LEVELS: [Care; 5] = [Care::FULL, Care::FAIR, Care::LEAN, Care::BARE, Care::PLAIN];

    /// The one of [`Care::LEVELS`] to begin with on a card that nobody has tried yet.
    pub fn level(gpu: &Gpu) -> usize {
        // (a processor that plays a card is no faster than a phone)
        let slow = cfg!(target_os = "android") || gpu.adapter.get_info().device_type == wgpu::DeviceType::Cpu;
        if slow { 2 } else { 0 }
    }

    /// Its number in [`Care::LEVELS`], however large the pictures of its models are.
    pub(crate) fn number(&self) -> Option<usize> {
        Care::LEVELS.iter().position(|care| Care { paint: self.paint, ..*care } == *self)
    }

    /// What this card has time for.
    pub fn of(gpu: &Gpu) -> Care {
        Care::LEVELS[Care::level(gpu)]
    }

    /// Is everything that was loaded with this one good enough for the other?
    pub fn covers(&self, other: &Care) -> bool {
        let more = |own: bool, others: bool| own || !others;
        more(self.bumps, other.bumps)
            && more(self.grass, other.grass)
            && self.ground >= other.ground
            && self.paint >= other.paint
            && self.stamps >= other.stamps
            && self.dots <= other.dots
    }

    /// A shader for it: its constants tell what there is.
    pub(crate) fn shader(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (name, is) in self.told() {
            let from = format!("const {name} = ");
            if let Some(at) = text.find(&from).map(|at| at + from.len())
                && let Some(end) = text[at..].find(';')
            {
                text.replace_range(at..at + end, &is);
            }
        }
        text
    }

    fn told(&self) -> [(&'static str, String); 7] {
        [
            ("SHADES", self.shadows.to_string()),
            ("WIDE", self.wide.to_string()),
            ("SOFT", self.soft.to_string()),
            ("WAVES", self.waves.to_string()),
            ("CLOUDS", self.clouds.to_string()),
            // Without samples a pixel is there or not
            ("EDGE", if self.samples > 1 { "0.0" } else { "0.5" }.to_owned()),
            ("THIN", self.thin.to_string()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarser_ones_need_nothing_new() {
        for (i, fine) in Care::LEVELS.iter().enumerate() {
            assert!(Care::LEVELS[i..].iter().all(|coarse| fine.covers(coarse)), "{i}");
        }
        assert!(!Care::FAIR.covers(&Care::FULL) && !Care::LEAN.covers(&Care::FAIR));
        // (these differ only in what is not loaded)
        assert!(Care::BARE.covers(&Care::LEAN) && Care::PLAIN.covers(&Care::LEAN));
    }

    #[test]
    fn each_has_its_number() {
        assert!(Care::LEVELS.iter().enumerate().all(|(i, care)| care.number() == Some(i)));
        assert_eq!(Care { paint: 256, ..Care::LEAN }.number(), Some(2));
        assert_eq!(Care { samples: 2, ..Care::LEAN }.number(), None);
    }

    #[test]
    fn shaders_know_all_of_it() {
        let all = concat!(include_str!("common.wgsl"), include_str!("smoke.wgsl"));
        assert_eq!(Care::FULL.shader(all), all);
        let plain = Care::PLAIN.shader(all);
        for (name, is) in Care::PLAIN.told() {
            assert!(plain.contains(&format!("const {name} = {is};")), "{name}");
            assert!(!all.contains(&format!("const {name} = {is};")), "{name}");
        }
    }
}
