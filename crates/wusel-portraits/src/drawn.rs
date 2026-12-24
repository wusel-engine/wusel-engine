// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own drawings of what a tribe's game has no pictures of.

use crate::picture::{Layer, Portrait};
use wusel_drawings::Art;
use wusel_drawings::people::{Act, Cut, Tribe};

/// Side of a figure that looks to the viewer's left, as in [`Act::rows`].
pub const FRONT: usize = 2;

pub fn house(art: &Art) -> Option<Portrait> {
    let p = art.house(false);
    let pixels = p.get();
    let at = [-p.origin[0], -p.origin[1]];
    Portrait::of(&[Layer { at, width: pixels.width, height: pixels.height, rgba: pixels.rgba.clone() }])
}

/// One picture of a move.
pub fn figure(tribe: Tribe, act: &Act, row: usize, frame: usize, color: [u8; 3]) -> Option<Portrait> {
    let layer = |cut: Cut| {
        let at = [-cut.origin[0], -cut.origin[1]];
        Layer { at, width: cut.pixels.width, height: cut.pixels.height, rgba: cut.pixels.rgba }
    };
    let all = act.frame(row, frame);
    let mut cloth = layer(all.player);
    for p in cloth.rgba.chunks_exact_mut(4).filter(|p| p[3] > 0) {
        let dyed = tribe.dye(p[0], color);
        p[..3].copy_from_slice(&dyed);
    }
    // (one that is empty must not count for the size)
    let layers: Vec<Layer> = [cloth, layer(all.body)].into_iter().filter(|l| l.width > 0).collect();
    Portrait::of(&layers)
}
