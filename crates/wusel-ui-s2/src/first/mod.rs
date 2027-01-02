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
    kinds::{Building, Good, Job},
    look::Pic,
    paint::Painter,
};
use wusel_formats_s1::content::{Building as FirstBuilding, icon, screen};
use wusel_formats_s2::content::io::ButtonColor;

/// A window with its frame, and where its inside begins.
pub const WINDOW: (i32, i32) = (144, 160);
pub const INSIDE: (i32, i32) = (8, 9);
/// Size of a slider; the first and the last 7 columns are its ends.
pub const SLIDER: (i32, i32) = (64, 8);
const SLIDER_END: i32 = 7;
/// Numbers and texts in the windows.
pub const GREEN: [u8; 3] = [0x73, 0xB3, 0x43];

/// The colours of the first four parties: light blue, light red, magenta, light yellow.
pub const COLORS: [[u8; 3]; 4] = [[0x00, 0xE4, 0xE4], [0xCC, 0x60, 0x60], [0xDC, 0x78, 0xEC], [0xEC, 0xEC, 0x88]];

/// The icon of a player's face: one of the opponents, or the player's own.
pub fn face(portrait: Option<u8>) -> usize {
    use wusel_formats_s1::content::icons::FACE;
    const PLAYER: usize = 11;
    FACE + portrait.map_or(PLAYER, |n| usize::from(n) % PLAYER)
}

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
    matches!(g, Good::ShieldRomans | Good::ShieldVikings | Good::ShieldAfricans | Good::ShieldJapanese)
}

/// In the first game's order.
pub(crate) const GOODS: [Good; 26] = [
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

/// The wooden frame around the view: two posts, a beam on top, and boards beside the panel at
/// the bottom.
pub fn border(p: &mut Painter, w: i32, h: i32, panel: Rect) {
    const POST: (i32, i32) = (16, 200);
    /// The lower part of a post goes on and on.
    const AGAIN: i32 = 80;
    let h = h - panel.h;
    for (post, x) in screen::POSTS.map(entry).into_iter().zip([0, w - POST.0]) {
        let mut y = 0;
        while y < h {
            let from = if y == 0 { 0 } else { AGAIN };
            let part = rect(0, from, POST.0, (POST.1 - from).min(h - y));
            p.part(post, false, part, x, y, [255; 4]);
            y += POST.1 - from;
        }
    }
    const BEAM: (i32, i32) = (320, 8);
    let (left, right) = (POST.0, w - POST.0);
    p.clip(rect(left, 0, right - left, BEAM.1));
    let mut x = left;
    while x + BEAM.0 < right {
        p.pic(entry(screen::BAR), x, 0);
        x += 288;
    }
    p.pic(entry(screen::BAR), right - BEAM.0, 0);
    p.unclip();
    // Boards of three pieces.
    const BOARDS: [i32; 3] = [0, 24, 120];
    const WHOLE: i32 = 144;
    let pieces = (panel.x.max(0) + WHOLE - 1) / WHOLE;
    for n in 0..pieces {
        for start in [panel.x - (n + 1) * WHOLE, panel.right() + n * WHOLE] {
            for (i, x) in BOARDS.into_iter().enumerate() {
                p.pic(entry(screen::WOOD + i), start + x, panel.y);
            }
        }
    }
}

/// So many pixels of a view are under the posts and the beam of [`border`].
pub const FRAME: (i32, i32) = (16, 8);

/// A button like those of the panel, of any size, without a picture.
pub fn round(p: &mut Painter, at: Rect, down: bool, lit: bool) {
    /// Of the hollow.
    const SIDE: i32 = 32;
    /// So far below the upper edge of the panel's boards its buttons lie.
    const BELOW: i32 = 4;
    /// Boards and hollow repeat with this.
    const AGAIN: i32 = 80;
    let shade = if down { 0xC0 } else { 0xFF };
    let tint = [shade, shade, shade, 255];
    let (x, y) = (at.x + (at.w - SIDE) / 2, at.y + (at.h - SIDE) / 2);
    p.tiled(entry(screen::PANEL_GAP), at, (BELOW - (y - at.y)).rem_euclid(AGAIN), false, tint);
    p.clip(at);
    p.part(Pic::Hollow, false, rect(0, 0, SIDE, SIDE), x, y, tint);
    p.unclip();
    p.edge(at, ButtonColor::Grey, !down);
    if lit {
        p.golden(at.inset(1));
    }
}

/// The frame of a window and its pattern.
pub fn frame(p: &mut Painter, a: Rect, background: Pic) {
    let [top, bottom, left, right] = screen::WINDOW.map(entry);
    p.tiled(background, rect(a.x + INSIDE.0, a.y + INSIDE.1, a.w - 16, 144), 0, false, [255; 4]);
    p.pic(left, a.x, a.y + 9);
    p.pic(right, a.right() - 8, a.y + 9);
    for (pic, y) in [(top, a.y), (bottom, a.y + 153)] {
        // (only the engine's own letters need more than one)
        if a.w > WINDOW.0 {
            p.tiled(pic, rect(a.x + 8, y, a.w - 16, p.look.size(pic).h), 8, false, [255; 4]);
        }
        p.pic(pic, a.right() - WINDOW.0, y);
        if a.w > WINDOW.0 {
            p.pic(pic, a.x, y);
        }
    }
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
