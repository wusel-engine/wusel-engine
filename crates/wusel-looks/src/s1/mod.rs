// SPDX-License-Identifier: GPL-3.0-or-later

//! The look of Settlers I for the economy of Settlers II, whose rules also run the matches of
//! the first game. All pictures are read from the user's own archive.
//!
//! Its pictures are as small as those of Settlers II: one of their pixels is one land pixel.
//! Its land has nodes that lie closer together ([`crate::look`], [`Masked`]); the houses fit
//! on both.

mod building;
mod ground;
mod nature;
pub mod same;
mod settler;

use crate::look::*;
use std::sync::Arc;
use wusel_formats_s1::content::{self as first, BORDER_BUOY, BORDER_POSTS, effect, palette, pointer};
use wusel_formats_s1::settler::is_body;
use wusel_formats_s1::{Archive, Palette, Result, animation::Animations};
use wusel_formats_s2::content::{Building, Good, Nation};
use wusel_formats_s2::palette::shades_of;

/// Pictures with colours of the first player, which become those of any player.
const FLAGS: std::ops::Range<usize> = 1378..1382;
/// The first of a player's four colours in the palette.
const PLAYER: u8 = 64;
/// Milliseconds that the game shows a picture of an animation: 8 of its ticks.
const PICTURE: u32 = 80;

pub struct S1Look {
    archive: Arc<Archive>,
    colors: Palette,
    animations: Animations,
    /// Where the head goes for each picture of a pair of arms, from [`settler::ARMS`].
    heads: Vec<(i8, i8)>,
}

fn id(entry: usize) -> PictureId {
    PictureId(entry as u64)
}

/// A thing with its shadow, at the thing's point.
fn put(out: &mut Parts, entry: usize, at: [f32; 2]) {
    out.shadow(id(first::shadow(entry))).at(at[0], at[1]);
    out.push(id(entry)).at(at[0], at[1]);
}

impl S1Look {
    pub fn new(archive: Arc<Archive>) -> Result<Self> {
        Ok(Self {
            colors: archive.palette(palette::GAME)?,
            animations: archive.animations()?,
            heads: settler::heads(&archive),
            archive,
        })
    }

    pub fn archive(&self) -> &Arc<Archive> {
        &self.archive
    }

    /// The four shades of one of the game's own player colours, 0 to 3.
    pub fn player_shades(&self, player: usize) -> [[u8; 3]; 4] {
        self.colors.player_shades(player)
    }

    /// Whether the archive has this entry; some shadows are missing.
    fn has(&self, entry: usize) -> bool {
        self.archive.entry(entry).is_some_and(|e| !e.is_empty())
    }
}

/// Which picture of `count` an animation shows that runs all the time.
fn running(at: Moment, count: u32, ahead: u32) -> usize {
    at.frame(count, count * PICTURE, ahead) as usize
}

impl Look for S1Look {
    fn name(&self) -> &str {
        "Settlers I"
    }

    fn image(&self, picture: PictureId) -> Option<Image> {
        let entry = picture.0 as usize;
        if !self.has(entry) {
            return None;
        }
        let p = self.archive.picture(entry).ok()?;
        let origin = [-p.x as i32, -p.y as i32];
        let mut image = p.rgba(&self.colors);
        // Which of the player's shades each pixel has.
        let shade = |c: u8| match entry {
            _ if is_body(entry) => Some(c).filter(|c| *c < 4),
            _ if FLAGS.contains(&entry) => c.checked_sub(PLAYER).filter(|c| *c < 4),
            _ => None,
        };
        let player = (is_body(entry) || FLAGS.contains(&entry)).then(|| {
            let greys = shades_of([255; 3]);
            let pixel = |c: Option<u8>| match c.and_then(shade) {
                Some(s) => [greys[s as usize][0]; 3].into_iter().chain([255]),
                None => [0; 3].into_iter().chain([0]),
            };
            p.pixels.iter().flat_map(|&c| pixel(c)).collect()
        });
        if is_body(entry) {
            // Colours of a body count from the player's first one.
            image.rgba = p.recolored(PLAYER).rgba(&self.colors).rgba;
        }
        Some(Image { width: image.width, height: image.height, origin, rgba: image.rgba, player })
    }

    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_building(what, at, out).is_some()
    }

    fn door(&self, _: Building, _: Nation) -> Door {
        // They vanish in the middle of the house's front.
        Door::OnWay { y: 5.0 }
    }

    fn fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_fire(what, at, out);
        true
    }

    fn flag(&self, _: FlagKind, _: Nation, at: Moment, out: &mut Parts) -> bool {
        put(out, FLAGS.start + running(at, 4, at.x as u32 * 3 + at.y as u32), [0.0; 2]);
        true
    }

    fn goods_at_flag(&self) -> [[f32; 2]; 8] {
        [
            [6.0, 4.0],
            [-4.0, 4.0],
            [10.0, 2.0],
            [-8.0, 2.0],
            [-8.0, -2.0],
            [10.0, -2.0],
            [-4.0, -4.0],
            [6.0, -4.0],
        ]
    }

    fn border_stone(&self, _: Nation, out: &mut Parts) -> bool {
        out.push(id(BORDER_POSTS));
        true
    }

    fn border_post(&self, ground: u8, climb: i32, out: &mut Parts) -> bool {
        out.push(id(match ground {
            0..=3 => BORDER_BUOY,
            _ => BORDER_POSTS + ground::group(ground) * 3 + ground::shade(climb),
        }));
        true
    }

    fn settler(&self, what: &SettlerInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_settler(what, at, out).is_some()
    }

    fn ship_site(&self, percent: u8, out: &mut Parts) -> bool {
        out.push(id(effect::BOAT + (percent as usize * 8 / 101)));
        true
    }

    fn good(&self, good: Good, _: GoodPlace, out: &mut Parts) -> bool {
        same::good(good).map(|g| out.push(id(g.picture()))).is_some()
    }

    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        self.draw_nature(what, at, out).is_some()
    }

    fn mark(&self, what: MarkInfo, out: &mut Parts) -> bool {
        // Not in this game's files.
        if matches!(what, MarkInfo::Military | MarkInfo::Target | MarkInfo::Armor | MarkInfo::Own) {
            return false;
        }
        let site = |s: Site| match s {
            Site::Flag => pointer::FLAG,
            Site::Hut => pointer::SMALL_HOUSE,
            Site::House | Site::Castle | Site::Harbor => pointer::LARGE_HOUSE,
            Site::Mine => pointer::MINE,
        };
        out.push(id(match what {
            MarkInfo::Site(s) | MarkInfo::Cursor(Some(s)) => site(s),
            // (The files also have a dashed square; the original never shows it.)
            MarkInfo::Cursor(None) | MarkInfo::Selected | MarkInfo::RoadEnd => pointer::NOTHING,
            MarkInfo::Range | MarkInfo::Military | MarkInfo::Target | MarkInfo::Armor | MarkInfo::Own => pointer::DOT,
            MarkInfo::RoadNext(slope) => {
                (pointer::SLOPE as i32 + 4 + slope.clamp(-4, 4) as i32) as usize
            }
            MarkInfo::RoadBack => pointer::UNDO,
            MarkInfo::RoadBlocked => pointer::IMPOSSIBLE,
            MarkInfo::Beside => pointer::DOT,
        }));
        true
    }

    fn ground(&self) -> Option<Ground> {
        ground::make(&self.archive).ok()
    }
}
