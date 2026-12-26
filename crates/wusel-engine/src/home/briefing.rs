// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of a mission with everybody's place on it: a badge with the sign of each people, and a
//! pin where the player begins.

use crate::online::HostMap;
use std::path::Path;
use wusel_catalog::Ground;
use wusel_drawings::emblems::{self, Emblem, POINT};
use wusel_input::draw::Image;
use wusel_match::{
    GameId,
    setup::{Setup, Tribe},
};

/// Pixels of the picture, in the shape of all previews.
const SIZE: (u32, u32) = (1024, 768);
/// Of a badge.
const BADGE: u32 = 76;
const PIN: u32 = 84;

pub fn picture(path: &Path, campaign: &str, mission: &str) -> anyhow::Result<Image> {
    let text = anyhow::Error::msg::<String>;
    let map = HostMap::open(path)?;
    let mut setup = map.setup("")?;
    setup.set_mission(&map.data, campaign, mission, 0).map_err(text)?;
    let land = Ground::of(&map.data).map_err(text)?.picture(SIZE.0, SIZE.1);
    let mut image = Image { w: land.width, h: land.height, rgba: land.rgba };
    let own = setup.people.first().and_then(|p| p.place).unwrap_or(1);
    let places = land.starts.iter().filter(|s| is_there(&setup, s.player + 1));
    // (the player's own on top of all others)
    let mut places: Vec<(u8, f32, f32)> = places.map(|s| (s.player + 1, s.x, s.y)).collect();
    places.sort_by_key(|p| p.0 == own);
    for (n, x, y) in places {
        let name = setup.place(n).and_then(|p| p.tribe).map_or("banner", sign);
        let half = BADGE as f32 / 2.0;
        // (all of it is seen, also at the edge of the picture)
        let inside = |at: f32, most: u32| at.clamp(half, most as f32 - half);
        let (mx, my) = (inside(x, image.w), inside(y, image.h));
        if let Some(e) = emblems::badge(name, BADGE) {
            stamp(&mut image, &e, mx - half, my - half);
        }
        if n == own {
            let size = PIN as f32;
            // it stands at the upper edge of the badge
            let (px, py) = (mx + half * 0.35, (my - half * 0.55).max(size * POINT.1));
            stamp(&mut image, &emblems::pin(PIN), px - size * POINT.0, py - size * POINT.1);
        }
    }
    Ok(image)
}

/// Whether anybody plays there.
fn is_there(s: &Setup, place: u8) -> bool {
    s.place(place).is_some_and(|p| p.computer.is_some() || s.people.iter().any(|x| x.place == Some(place)))
}

/// The emblem of a people.
fn sign(t: Tribe) -> &'static str {
    let names: &[&str] = match t.game {
        GameId::S1 => &[],
        GameId::S2 => &["roman", "viking", "asian", "nubian"],
        GameId::S3 => &["roman", "egyptian", "asian", "amazon", "viking", "maya", "trojan", "roman"],
        GameId::S4 => &["roman", "viking", "maya", "dark", "trojan"],
        GameId::Wl => &["barbarians", "empire", "atlanteans", "frisians", "amazon"],
    };
    names.get(usize::from(t.number)).copied().unwrap_or("banner")
}

/// Lays it on the picture.
fn stamp(on: &mut Image, e: &Emblem, x: f32, y: f32) {
    let (x, y) = (x.round() as i64, y.round() as i64);
    for (n, p) in e.rgba.chunks_exact(4).enumerate() {
        let (px, py) = (x + n as i64 % i64::from(e.width), y + n as i64 / i64::from(e.width));
        if p[3] == 0 || !(0..i64::from(on.w)).contains(&px) || !(0..i64::from(on.h)).contains(&py) {
            continue;
        }
        let at = (py as usize * on.w as usize + px as usize) * 4;
        let under = &mut on.rgba[at..at + 4];
        let (a, b) = (f32::from(p[3]) / 255.0, f32::from(under[3]) / 255.0);
        let all = a + b * (1.0 - a);
        for i in 0..3 {
            under[i] = ((f32::from(p[i]) * a + f32::from(under[i]) * b * (1.0 - a)) / all).round() as u8;
        }
        under[3] = (all * 255.0).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_match::setup::{S2_NATIONS, S3_PEOPLES};

    #[test]
    fn every_people_has_a_sign() {
        let count = |game| match game {
            GameId::S1 => 0,
            GameId::S2 => S2_NATIONS.len(),
            GameId::S3 => S3_PEOPLES.len(),
            GameId::S4 | GameId::Wl => 5,
        };
        for game in GameId::ALL {
            for number in 0..count(game) as u8 {
                let name = sign(Tribe { game, number });
                assert!(name != "banner" && emblems::badge(name, 40).is_some(), "{game:?} {number}: {name}");
            }
        }
    }

    #[test]
    fn a_mark_lies_on_the_land() {
        let mut i = Image { w: 40, h: 40, rgba: [20, 90, 30, 255].repeat(1600) };
        stamp(&mut i, &emblems::badge("roman", 20).unwrap(), 30.0, 10.0);
        let at = |x: usize, y: usize| &i.rgba[(y * 40 + x) * 4..][..4];
        assert_eq!((at(5, 5), at(30, 10)), (&[20, 90, 30, 255][..], &[20, 90, 30, 255][..]));
        assert_ne!(at(39, 20), &[20, 90, 30, 255]);
    }
}
