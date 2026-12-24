// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands' own pictures for the view of Settlers II: for everything that it has no picture of,
//! and for the groups of things that shall look as in Widelands.

use crate::eyes::PLACES;
use crate::pictures::{Index, NONE, cut, sheet};
use crate::scene::{Bar, Sprite};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use wusel_formats_wl::Files;
use wusel_formats_wl::sheet::{Scale, Sprites, scales};
use wusel_view_s2::look::{
    Area, BuildingInfo, Door, Ground, GroundPixels, GroundTexture, Image, Look, Mapping, Part, Parts, PictureId,
};

/// So much of the decoded sheets is kept.
const KEPT: usize = 32 << 20;

// A picture's number: animation, frame, scale, and what else there is to know.
const FRAME: u32 = 24;
const SCALE: u32 = 40;
/// It has the colour of a player.
const COLORED: u64 = 1 << 44;
/// With its empty borders: it grows from its lower edge.
const WHOLE: u64 = 1 << 45;
/// No picture of the files: a rectangle of one colour, width and height.
const BAR: u64 = 1 << 63;

type Sheet = (u32, Scale);

#[derive(Default)]
struct Kept {
    /// The last one used comes last.
    sheets: Vec<(Sheet, Arc<Sprites>)>,
    bytes: usize,
}

pub struct OwnLook {
    files: Arc<Files>,
    index: Arc<Index>,
    /// Which scales an animation has.
    scales: Mutex<HashMap<u32, Vec<Scale>>>,
    kept: Mutex<Kept>,
}

fn bytes(s: &Sprites) -> usize {
    let one = s.width as usize * s.height as usize;
    one * (4 * s.frames.len() + s.masks.len())
}

impl OwnLook {
    pub fn new(files: Arc<Files>, index: Arc<Index>) -> Self {
        Self { files, index, scales: Mutex::default(), kept: Mutex::default() }
    }

    pub(crate) fn index(&self) -> &Index {
        &self.index
    }

    /// `zoom`: pixels of the screen for one of the land.
    pub(crate) fn part(&self, s: &Sprite, zoom: f32) -> Option<Part> {
        if s.animation == NONE || s.part == 0 {
            return None;
        }
        let a = self.index.animations.get(s.animation as usize)?;
        let scale = {
            let mut known = self.scales.lock().ok()?;
            let all = known.entry(s.animation).or_insert_with(|| scales(&self.files, a));
            Scale::best(all, zoom)?
        };
        let frames = self.index.frames[s.animation as usize];
        let n = s.time / a.frame_time.max(1);
        let n = if a.play_once { n.min(frames - 1) } else { n % frames };
        let mut id = u64::from(s.animation) | u64::from(n) << FRAME | (scale as u64) << SCALE;
        if s.player > 0 {
            id |= COLORED;
        }
        if s.part < 100 {
            id |= WHOLE;
        }
        Some(Part {
            visible: f32::from(s.part.min(100)) / 100.0,
            alpha: f32::from(s.alpha) / 255.0,
            ..part(id, s.place, 1.0 / scale.factor())
        })
    }

    /// A coloured rectangle.
    pub(crate) fn bar(b: &Bar) -> Part {
        let [x, y, w, h] = b.rect;
        // (whole land pixels do for the health of a soldier)
        let size = (w.round().clamp(0.0, 255.0) as u64) << 24 | (h.round().clamp(0.0, 255.0) as u64) << 32;
        let [r, g, blue, _] = b.color.map(u64::from);
        part(BAR | size | r << 16 | g << 8 | blue, [x, y], 1.0)
    }

    fn sheet(&self, sheet_of: Sheet) -> Option<Arc<Sprites>> {
        if let Ok(mut kept) = self.kept.lock()
            && let Some(at) = kept.sheets.iter().position(|s| s.0 == sheet_of)
        {
            let found = kept.sheets.remove(at);
            let sheet = found.1.clone();
            kept.sheets.push(found);
            return Some(sheet);
        }
        // (two threads may read the same one: nobody waits for the other)
        let read = Arc::new(sheet(&self.files, &self.index, sheet_of.0, sheet_of.1)?);
        if let Ok(mut kept) = self.kept.lock()
            && kept.sheets.iter().all(|s| s.0 != sheet_of)
        {
            kept.bytes += bytes(&read);
            kept.sheets.push((sheet_of, read.clone()));
            while kept.bytes > KEPT && kept.sheets.len() > 1 {
                let old = kept.sheets.remove(0);
                kept.bytes -= bytes(&old.1);
            }
        }
        Some(read)
    }
}

fn part(id: u64, at: [f32; 2], scale: f32) -> Part {
    Part { picture: PictureId(id), shadow: false, at, scale, visible: 1.0, alpha: 1.0, tint: [255; 3], player_color: None }
}

fn bar_image(id: u64) -> Option<Image> {
    let (width, height) = ((id >> 24 & 255) as u32, (id >> 32 & 255) as u32);
    if width == 0 || height == 0 {
        return None;
    }
    let color = [(id >> 16) as u8, (id >> 8) as u8, id as u8, 255];
    Some(Image { width, height, origin: [0; 2], rgba: color.repeat((width * height) as usize), player: None })
}

impl Look for OwnLook {
    fn name(&self) -> &str {
        "Widelands"
    }

    fn image(&self, PictureId(id): PictureId) -> Option<Image> {
        if id & BAR != 0 {
            return bar_image(id);
        }
        let animation = (id & ((1 << FRAME) - 1)) as u32;
        let frame = (id >> FRAME & 0xffff) as usize;
        let scale = Scale::ALL[(id >> SCALE & 3) as usize];
        let sheet = self.sheet((animation, scale))?;
        if frame >= sheet.frames.len() {
            return None;
        }
        let (width, height, offset, rgba, mask);
        if id & WHOLE != 0 {
            (width, height) = (sheet.width, sheet.height);
            offset = [-sheet.hotspot.0, -sheet.hotspot.1];
            rgba = sheet.frames[frame].rgba.clone();
            mask = sheet.masks.get(frame).cloned().unwrap_or_default();
        } else {
            let f = cut(&sheet, frame);
            (width, height, offset, rgba, mask) = (f.width, f.height, f.offset, f.rgba, f.mask);
        }
        let colored = id & COLORED != 0 && !mask.is_empty();
        Some(Image { width, height, origin: offset.map(|v| -v.round() as i32), player: colored.then(|| layer(&rgba, &mask)), rgba })
    }

    fn other(&self, parts: &[Part], out: &mut Parts) -> bool {
        out.list.extend_from_slice(parts);
        !parts.is_empty()
    }

    /// People walk to the point of the building.
    fn door_of(&self, _: &BuildingInfo) -> Door {
        Door::At([0.0; 2])
    }

    fn goods_at_flag(&self) -> [[f32; 2]; 8] {
        PLACES
    }

    /// Nothing to be seen: the land of Widelands has a painter of its own, [`crate::View::paint_ground`].
    fn ground(&self) -> Option<Ground> {
        let area = Area { x: 0.0, y: 0.0, width: 1.0, height: 1.0 };
        let nothing = GroundTexture {
            terrain: 0,
            mapping: Mapping::Repeat { area, scale: 1.0 },
            edge: None,
            edge_over: 0,
            shadow: None,
            even_light: false,
            minimap: [0; 3],
        };
        Some(Ground {
            width: 1,
            height: 1,
            pixels: GroundPixels::Rgba(vec![vec![0; 4]]),
            length: 1000,
            terrains: vec![nothing],
            roads: [area; 4],
            road_width: 1.0,
            masked: None,
        })
    }
}

/// The part in the player's colour: a pixel keeps its brightness.
fn layer(rgba: &[u8], mask: &[u8]) -> Vec<u8> {
    let bright = |p: &[u8]| (299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2]) + 500) / 1000;
    rgba.chunks_exact(4).zip(mask).flat_map(|(p, m)| {
        let g = bright(p) as u8;
        [g, g, g, *m]
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_are_rectangles() {
        let bar = Bar { after: 0, rect: [-13.0, -40.0, 24.0, 3.0], color: [9, 8, 7, 255] };
        let part = OwnLook::bar(&bar);
        assert_eq!(part.at, [-13.0, -40.0]);
        let image = bar_image(part.picture.0).unwrap();
        assert_eq!((image.width, image.height, &image.rgba[..4]), (24, 3, &[9, 8, 7, 255][..]));
        assert!(bar_image(OwnLook::bar(&Bar { rect: [0.0, 0.0, 0.2, 3.0], ..bar }).picture.0).is_none());
    }

    #[test]
    fn colours_are_a_layer_of_greys() {
        assert_eq!(layer(&[100, 100, 100, 255, 255, 255, 255, 255], &[255, 0]), [100, 100, 100, 255, 255, 255, 255, 0]);
    }
}
