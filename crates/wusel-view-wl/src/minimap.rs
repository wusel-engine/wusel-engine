// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The small map. Every node is two pixels wide and one high, as it is on the
//! land; odd rows begin one pixel further right.

use crate::eyes::Eyes;
use wusel_players::Numbers;
use wusel_wl::State;
use wusel_wl::state::What;

/// What to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layers {
    pub terrain: bool,
    /// Countries in the players' colours.
    pub owner: bool,
    pub flags: bool,
    pub roads: bool,
    pub buildings: bool,
    /// Busy roads and full flags stand out.
    pub traffic: bool,
    /// Soldiers in the field blink.
    pub attacks: bool,
    /// Everybody's number in their country, if countries are shown.
    pub numbers: bool,
}

impl Default for Layers {
    fn default() -> Self {
        Layers { terrain: true, owner: true, flags: true, roads: true, buildings: true, traffic: false, attacks: true, numbers: false }
    }
}

type Rgb = [u8; 3];

const WHITE: Rgb = [255; 3];
const RED: Rgb = [255, 0, 0];
const ROAD: Rgb = [220; 3];

fn blend(a: Rgb, b: Rgb) -> Rgb {
    std::array::from_fn(|i| ((u16::from(a[i]) + u16::from(b[i])) / 2) as u8)
}

fn contrast([r, g, b]: Rgb) -> Rgb {
    if r > g && r > b && g < 200 && g + 50 < r { [0, g, b + (255 - b) / 2] } else { [255, g / 2, b / 2] }
}

/// Width and height of the picture.
pub fn size(eyes: &Eyes) -> (u32, u32) {
    (u32::from(eyes.land.size.w) * 2, eyes.land.size.h.into())
}

/// The small map as RGBA pixels, [`size`] large. `colors` are those of the
/// terrains, see [`crate::View::colors`].
pub fn draw(eyes: &Eyes, state: &State, colors: &[Rgb], layers: Layers) -> Vec<u8> {
    let size = eyes.land.size;
    let width = usize::from(size.w) * 2;
    let mut out = vec![0u8; width * usize::from(size.h) * 4];
    let mut numbers = Numbers::new(width as u32, size.h.into(), true);
    for (i, p) in size.points().enumerate() {
        let known = eyes.owner(state, p);
        let color = known.map_or([0; 3], |(owner, now)| {
            let node = &eyes.land.nodes[i];
            let mut color = [0; 3];
            if layers.terrain {
                let terrain = usize::from(u16::from_le_bytes(node.terrains[1]));
                let average = colors.get(terrain).copied().unwrap_or([128; 3]);
                // (flat land has 229)
                color = average.map(|c| (u32::from(c) * u32::from(node.light) / 229).min(255) as u8);
                if layers.owner {
                    color = color.map(|c| (u16::from(c) * 60 / 100) as u8);
                }
            }
            if layers.owner && owner > 0 {
                color = blend(color, eyes.color(owner).map(|c| c + ((255 - u16::from(c)) * 30 / 100) as u8));
            }
            if now { on_top(eyes, state, p, color, layers) } else { color }
        });
        let x = usize::from(p.x) * 2 + usize::from(p.y & 1);
        for x in [x, (x + 1) % width] {
            let at = (usize::from(p.y) * width + x) * 4;
            out[at..at + 3].copy_from_slice(&color);
            out[at + 3] = 255;
        }
        numbers.add(known.map_or(0, |k| k.0), x as u32, p.y.into());
    }
    if layers.numbers && layers.owner {
        numbers.write(&mut out, |n| eyes.color(n));
    }
    out
}

fn on_top(eyes: &Eyes, state: &State, p: wusel_s2::geometry::Pt, below: Rgb, layers: Layers) -> Rgb {
    let node = &state.ground[p];
    let mut color = below;
    if let Some(t) = state.thing_at(p).and_then(|(id, _)| state.thing(id)) {
        let own = eyes.player.is_none_or(|x| x == t.owner);
        let mut busy = false;
        match &t.what {
            What::Flag(f) if layers.flags => {
                color = blend(WHITE, eyes.color(t.owner));
                busy = own && f.wares.len() > 5;
            }
            What::Building(_) if layers.buildings => color = blend(WHITE, eyes.color(t.owner)),
            What::Road(r) if layers.roads => {
                color = ROAD;
                busy = own && r.busy;
            }
            _ => {}
        }
        if busy && layers.traffic {
            color = contrast(below);
        }
    }
    for b in &node.bobs {
        if layers.attacks && state.on_battlefield(*b) {
            return if state.time / 500 % 2 == 0 { RED } else { contrast(RED) };
        }
    }
    color
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(blend([0, 10, 255], [255, 20, 255]), [127, 15, 255]);
        assert_eq!(contrast(RED), [0, 0, 127]);
        assert_eq!(contrast([10, 100, 20]), [255, 50, 10]);
    }
}
