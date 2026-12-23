// SPDX-License-Identifier: GPL-3.0-or-later

//! The interface of the first game: its panel at the bottom and its windows, all of one size
//! and full of pictures. The rest (pointer, keys, controllers, roads) is [`crate::Ui`]'s.
//!
//! Its layout is that of the original where that is known; the windows for saving, keys and
//! the like, for which the original had its own programs or none, are made from its parts.

pub mod art;
pub mod panel;
pub mod windows;

use crate::{
    geom::{Rect, rect},
    look::Pic,
    paint::Painter,
};
use wusel_formats_s1::content::{Building as FirstBuilding, icon, screen};
use wusel_formats_s2::content::{Building, Good, Job};

/// A window with its frame, and where its inside begins.
pub const WINDOW: (i32, i32) = (144, 160);
pub const INSIDE: (i32, i32) = (8, 9);
/// Size of a slider; the first and the last 7 columns are its ends.
pub const SLIDER: (i32, i32) = (64, 8);
const SLIDER_END: i32 = 7;
/// Numbers and texts in the windows.
pub const GREEN: [u8; 3] = [0x73, 0xB3, 0x43];

/// A picture of the archive.
pub fn entry(n: usize) -> Pic {
    Pic::First(n as u16)
}

/// The icon of a good. All goods of the first game are also in the second one.
pub fn good(g: Good) -> Option<Pic> {
    let n = GOODS.iter().position(|&o| o == g || shield(o) && shield(g))?;
    Some(entry(icon(34 + n)))
}

fn shield(g: Good) -> bool {
    use Good::*;
    matches!(g, ShieldRomans | ShieldVikings | ShieldAfricans | ShieldJapanese)
}

/// In the first game's order.
const GOODS: [Good; 26] = [
    Good::Fish,
    Good::Ham,
    Good::Meat,
    Good::Grain,
    Good::Flour,
    Good::Bread,
    Good::Wood,
    Good::Boards,
    Good::Boat,
    Good::Stones,
    Good::IronOre,
    Good::Iron,
    Good::Coal,
    Good::Gold,
    Good::Coins,
    Good::Shovel,
    Good::Hammer,
    Good::RodAndLine,
    Good::Cleaver,
    Good::Scythe,
    Good::Axe,
    Good::Saw,
    Good::PickAxe,
    Good::Tongs,
    Good::Sword,
    Good::ShieldRomans,
];

/// The heads of the professions, in the order of their icons, which begin at 9.
pub const HEADS: [Job; 25] = [
    Job::Helper,
    // The sailor: carriers on the water are no profession of their own in the rules.
    Job::Helper,
    Job::Planer,
    Job::Builder,
    Job::Woodcutter,
    Job::Carpenter,
    Job::Stonemason,
    Job::Forester,
    Job::Miner,
    Job::IronFounder,
    Job::Fisher,
    Job::PigBreeder,
    Job::Butcher,
    Job::Farmer,
    Job::Miller,
    Job::Baker,
    Job::Shipwright,
    Job::Metalworker,
    Job::Armorer,
    Job::Geologist,
    Job::Private,
    Job::PrivateFirstClass,
    Job::Sergeant,
    Job::Officer,
    Job::General,
];

pub fn head(job: Job) -> Option<Pic> {
    let job = if job == Job::Minter { Job::IronFounder } else { job };
    HEADS.iter().position(|&j| j == job).map(|n| entry(icon(9 + n)))
}

/// The building as it stands on the map.
pub fn house(b: Building) -> Option<Pic> {
    building(b).map(|b| entry(b.picture()))
}

fn building(b: Building) -> Option<FirstBuilding> {
    use FirstBuilding as F;
    Some(match b {
        Building::Headquarters => F::Castle,
        Building::Barracks => F::Hut,
        Building::Watchtower => F::Tower,
        Building::Fortress => F::Fortress,
        Building::GraniteMine => F::StoneMine,
        Building::CoalMine => F::CoalMine,
        Building::IronMine => F::IronMine,
        Building::GoldMine => F::GoldMine,
        Building::Woodcutter => F::Lumberjack,
        Building::Fishery => F::Fisher,
        Building::Quarry => F::Stonecutter,
        Building::Forester => F::Forester,
        Building::Slaughterhouse => F::Butcher,
        Building::Armory => F::WeaponSmith,
        Building::Metalworks => F::Toolmaker,
        Building::IronSmelter => F::SteelSmelter,
        Building::PigFarm => F::PigFarm,
        Building::Storehouse => F::Stock,
        Building::Mill => F::Mill,
        Building::Bakery => F::Baker,
        Building::Sawmill => F::Sawmill,
        Building::Mint => F::GoldSmelter,
        Building::Shipyard => F::BoatBuilder,
        Building::Farm => F::Farm,
        _ => return None,
    })
}

/// The frame of a window and its pattern.
pub fn frame(p: &mut Painter, a: Rect, background: Pic) {
    let [top, bottom, left, right] = screen::WINDOW.map(entry);
    p.tiled(background, rect(a.x + INSIDE.0, a.y + INSIDE.1, 128, 144), 0, false, [255; 4]);
    p.pic(left, a.x, a.y + 9);
    p.pic(right, a.x + 136, a.y + 9);
    p.pic(top, a.x, a.y);
    p.pic(bottom, a.x, a.y + 153);
}

/// `x` from the slider's left end.
pub fn slider_part(x: i32, max: u8) -> crate::item::SliderPart {
    use crate::item::SliderPart;
    let room = SLIDER.0 - 2 * SLIDER_END;
    match x - SLIDER_END {
        ..0 => SliderPart::Less,
        x if x >= room => SliderPart::More,
        x => SliderPart::Value(((x * max as i32 + (room - 1) / 2) / (room - 1)) as u8),
    }
}

pub fn draw_slider(p: &mut Painter, at: Rect, value: u8, max: u8) {
    p.pic(entry(icon(236)), at.x, at.y);
    let room = SLIDER.0 - 2 * SLIDER_END;
    let w = room * value.min(max) as i32 / max.max(1) as i32;
    p.fill(rect(at.x + SLIDER_END, at.y + 2, w, 4), [0x4F, 0xA0, 0x2B, 255]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::SliderPart;

    #[test]
    fn sliders() {
        assert_eq!(slider_part(0, 10), SliderPart::Less);
        assert_eq!(slider_part(60, 10), SliderPart::More);
        assert_eq!(slider_part(7, 10), SliderPart::Value(0));
        assert_eq!(slider_part(56, 10), SliderPart::Value(10));
        assert_eq!(slider_part(32, 10), SliderPart::Value(5));
    }

    #[test]
    fn pictures() {
        assert_eq!(good(Good::ShieldJapanese), Some(entry(929)));
        assert_eq!(good(Good::Fish), Some(entry(904)));
        assert_eq!(good(Good::Beer), None);
        assert_eq!(head(Job::Geologist), Some(entry(898)));
        assert_eq!(head(Job::General), Some(entry(903)));
        assert_eq!(head(Job::Scout), None);
    }
}
