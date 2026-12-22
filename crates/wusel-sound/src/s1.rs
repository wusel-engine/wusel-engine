// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers I. Its sounds have names of their own in our reader; when they are played is
//! told by the rules of Settlers II, whose work is much the same: this module only
//! translates its numbers. Not known is the wind (88), which stays silent.

use crate::{Rng, Sound};
use wusel_formats_s1::content::sound as own;

/// The sound of Settlers I for one of Settlers II.
pub fn translate(s: Sound, rng: &mut Rng) -> Option<Sound> {
    let number = match s.number {
        53 => own::AXE,
        85 => own::TREE_FALLS,
        54 | 55 => own::SAW,
        56 | 59 => own::PICK,
        81 => own::GEOLOGIST,
        57 => own::PLANTING,
        76 => own::DIGGING,
        64 => own::MOWING,
        62 => own::FISHING,
        65 | 86 => own::PIG,
        66 => own::BUTCHER,
        77 => own::MILL,
        52 => own::WEAPON_SMITH,
        58 => own::SMELTER,
        72 => own::WOOD_HAMMER,
        78 => own::BUILDER,
        84 => own::ROWING,
        87..=91 => own::BIRDS[(s.number as usize - 87) % 4],
        96 => own::FIRE,
        98..=100 => own::WAVES,
        101 | 103 | 105 => own::FIGHT[rng.below(4) as usize],
        104 => own::KNIGHT_DIES,
        107 => own::GEOLOGIST_FINDS,
        110 | 114 => own::MESSAGE,
        111..=113 => own::CLICK,
        _ => return None,
    };
    Some(Sound { number: number as u16, ..s })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translation_exists() {
        let mut rng = Rng::new(1);
        let known = wusel_formats_s1::game::SOUNDS;
        let given: Vec<_> = (0..200).filter_map(|n| translate(Sound::full(n), &mut rng)).collect();
        assert!(given.len() > 30);
        assert!(given.iter().all(|s| known.contains(&(s.number as usize))));
    }
}
