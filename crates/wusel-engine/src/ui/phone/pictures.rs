// SPDX-License-Identifier: GPL-3.0-or-later

//! The game's pictures as the phone's interface wants them: each one by itself, for a renderer of its own.

use crate::objects::Sets;
use std::collections::HashMap;
use wusel_formats::gfx::Image;
use wusel_phone::page::Picture;
use wusel_ui::draw::Pic;
use wusel_ui::node::id;

/// Larger ones are made smaller: houses.
const MOST: u32 = 160;

/// What there is a picture of.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Art {
    /// An image of a set, in a player's colour (from 0).
    Of { set: u32, image: u16, player: u8 },
    House { tribe: u8, btype: u16 },
    Vehicle { tribe: u8, vtype: u8, player: u8 },
    /// Standing still, as it is on the land.
    Figure { set: u32, job: u16, player: u8 },
}

/// A picture that the renderer does not have yet.
pub(super) struct Fresh {
    pub pic: Pic,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Pictures {
    known: HashMap<Art, Option<Picture>>,
    fresh: Vec<Fresh>,
}

impl Pictures {
    pub fn get(&mut self, sets: &mut Sets, art: Art) -> Option<Picture> {
        if let Some(known) = self.known.get(&art) {
            return *known;
        }
        let pic = id("game").at(self.known.len());
        let made = read(sets, art).map(|(w, h, rgba)| {
            self.fresh.push(Fresh { pic, w, h, rgba });
            Picture::Game(pic, w as f32 / h as f32)
        });
        self.known.insert(art, made);
        made
    }

    pub fn take_fresh(&mut self) -> Vec<Fresh> {
        std::mem::take(&mut self.fresh)
    }
}

fn read(sets: &mut Sets, art: Art) -> Option<(u32, u32, Vec<u8>)> {
    let (image, tint): (Image, [u8; 3]) = match art {
        Art::Of { set, image, player } => (sets.get(set)?.image_for(image.into(), player.into()).ok()?, [255; 3]),
        Art::House { tribe, btype } => {
            let look = wusel_game::dark::set::look(tribe, btype);
            let gfx = sets.get(10 + u32::from(look.tribe))?;
            let layers = gfx.building_layers(look.btype.into())?;
            let (i, _) = gfx.layer_frames(layers.start + 1)?;
            (gfx.image_for(i, 0).ok()?, look.tint)
        }
        Art::Vehicle { tribe, vtype, player } => {
            let gfx = sets.get(crate::scene::vehicle_set(tribe))?;
            let job = crate::scene::vehicle_job(vtype);
            let i = gfx.frame(job, 1, 0).or_else(|| gfx.frame(job, 2, 0))?;
            (gfx.image_for(i, player.into()).ok()?, [255; 3])
        }
        Art::Figure { set, job, player } => {
            let gfx = sets.get(set)?;
            let i = gfx.frame(job.into(), 1, 0).or_else(|| gfx.frame(job.into(), 0, 0))?;
            (gfx.image_for(i, player.into()).ok()?, [255; 3])
        }
    };
    let (w, h) = (image.width, image.height);
    if w == 0 || h == 0 {
        return None;
    }
    let mut rgba = image.rgba;
    if tint != [255; 3] {
        for p in rgba.chunks_exact_mut(4) {
            (0..3).for_each(|k| p[k] = (u32::from(p[k]) * u32::from(tint[k]) / 255) as u8);
        }
    }
    let most = w.max(h);
    if most <= MOST {
        return Some((w, h, rgba));
    }
    let [nw, nh] = [w, h].map(|v| (v * MOST / most).max(1));
    let rgba = crate::ui::dark::smaller(&rgba, (w as usize, h as usize), (nw as usize, nh as usize));
    Some((nw, nh, rgba))
}
