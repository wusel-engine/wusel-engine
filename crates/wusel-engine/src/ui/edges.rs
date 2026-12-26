// SPDX-License-Identifier: GPL-3.0-or-later

//! On screens larger than the original knew (option `to_the_edges`): the side panel of
//! Settlers IV goes on to the lower edge, and the messages take all of that edge beside it.

use super::glance::{CHOSEN, UNDER, outline};
use super::{Ui, tables};
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use wusel_formats::guidat::Container;

/// Surfaces of the side panel, from the small map down to the second view.
const PANEL: [u16; 5] = [0, 2, 4, 5, 6];
/// How wide it is below the small map.
pub(super) const WIDTH: f32 = 210.0;
/// So much of the frame around a box of the panel is its upper and its lower edge.
const EDGE: f32 = 16.0;
/// In the picture of a box, what lies outside its thin golden line: left, above, right and below.
const OUTSIDE: [f32; 4] = [6.0, 3.0, 11.0, 6.0];
/// How thick that line is.
pub(super) const LINE: f32 = 3.0;
/// How thick the bar of brass at its side is.
const RIM: f32 = 5.0;
/// The one below the small map, in the picture of that page.
const BAR: [f32; 4] = [40.0, 168.0, 120.0, 4.0];
/// The window with the messages: its rows of text and the line for typing.
const ROWS: std::ops::RangeInclusive<u16> = 958..=961;
const TYPED: u16 = 969;

/// One side of a box, `long` pixels, made of the same side of a picture of `of` pixels: from
/// where to where in the picture, and where in the box. The middle is repeated, every other time
/// mirrored (it ends before it begins), so that no seam shows.
fn pieces(of: f32, long: f32) -> Vec<(f32, f32, f32)> {
    let edge = EDGE.min((long / 2.0).floor()).min(of / 2.0);
    let (first, last, end) = (edge, of - edge, long - edge);
    let mut all = vec![(0.0, first, 0.0)];
    let (mut at, mut mirrored) = (edge, false);
    while at < end && last > first {
        let part = (end - at).min(last - first);
        all.push(if mirrored { (last, last - part, at) } else { (first, first + part, at) });
        (at, mirrored) = (at + part, !mirrored);
    }
    all.push((last, of, end));
    all
}

/// The same without so much of the picture before the first and after the last piece.
fn without(of: f32, long: f32, before: f32, after: f32) -> Vec<(f32, f32, f32)> {
    let mut all: Vec<_> = pieces(of, before + long + after).into_iter().map(|(from, to, at)| (from, to, at - before)).collect();
    if let Some(first) = all.first_mut() {
        (first.0, first.2) = (before, 0.0);
    }
    if let Some(last) = all.last_mut() {
        last.1 -= after;
    }
    all
}

/// The same without the edges: nothing but the middle.
fn middle(of: f32, long: f32) -> Vec<(f32, f32, f32)> {
    let mut all = pieces(of, long + 2.0 * EDGE);
    all.pop();
    all.into_iter().skip(1).map(|(from, to, at)| (from, to, at - EDGE)).collect()
}

/// Pieces of a picture beside and below each other, from a corner on.
fn lay(batch: &mut Batch, s: &SpriteRef, [x, y]: [f32; 2], across: &[(f32, f32, f32)], down: &[(f32, f32, f32)]) {
    for &(y0, y1, below) in down {
        for &(x0, x1, right) in across {
            let (w, h) = (x1 - x0, y1 - y0);
            batch.push_part(s, [x0, y0, w, h], [x + right, y + below, w.abs(), h.abs()], [255; 4]);
        }
    }
}

/// The window with the messages, `more` pixels wider: the rows grow, what stands at their end
/// moves along.
fn widened(window: &Container, more: u16) -> Container {
    let mut wide = window.clone();
    wide.width += more;
    let end = window.controls.iter().filter(|k| ROWS.contains(&k.id)).map(|k| k.x + k.width).max();
    for k in &mut wide.controls {
        if ROWS.contains(&k.id) || k.id == TYPED {
            k.width += more;
        } else if end.is_some_and(|end| k.x >= end) {
            k.x += more;
        }
    }
    wide
}

impl Ui {
    /// What is left below the side panel: x, y, width and height.
    pub(super) fn rest(&self) -> Option<[f32; 4]> {
        if !crate::options::on("to_the_edges") && !self.glance.takes_window() {
            return None;
        }
        let panel = self.open.iter().filter_map(|d| self.container(d.container)).filter(|c| PANEL.contains(&c.slot));
        let end = if self.is_modern() { self.below_end() as f32 } else { f32::from(panel.map(|c| c.y + c.height).max()?) };
        let left = self.screen.1 as f32 - end;
        (left > 0.0).then_some([0.0, end, WIDTH, left])
    }

    /// All of it if the panel goes on there, whatever stands on it. (The block of numbers has a box
    /// of its own else, as high as it is: `glance`.)
    pub(super) fn ground(&self) -> Option<[f32; 4]> {
        self.rest().filter(|_| crate::options::on("to_the_edges") || !self.glance.in_block())
    }

    /// The panel goes on there.
    pub(super) fn draw_rest(&self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch) {
        if let Some(rest) = self.ground() {
            self.draw_box(gpu, cache, sets, batch, rest);
        }
    }

    /// A box with the frame and the ground of those in the side panel, of any size.
    pub(super) fn draw_box(&self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, h]: [f32; 4]) {
        let Some(of) = self.container(tables::OVERVIEW) else { return };
        let ground = sets.get(self.set).and_then(|gfx| cache.get(device, queue, gfx, of.background.into(), 0));
        let Some(ground) = ground else { return };
        lay(batch, &ground, [x, y], &pieces(of.width.into(), w), &pieces(of.height.into(), h));
    }

    /// The same without the brown edge: the thin golden line, and the ground within it.
    pub(super) fn draw_golden(&self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, h]: [f32; 4]) {
        let Some(of) = self.container(tables::OVERVIEW) else { return };
        let ground = sets.get(self.set).and_then(|gfx| cache.get(device, queue, gfx, of.background.into(), 0));
        let Some(ground) = ground else { return };
        let [left, above, right, below] = OUTSIDE;
        lay(batch, &ground, [x, y], &without(of.width.into(), w, left, right), &without(of.height.into(), h, above, below));
    }

    /// The lower edge of the frame around a larger small map, where the rest of the panel is not as
    /// wide as it: the bar of brass that is below the map, once more.
    pub(super) fn draw_map_foot(&self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch) {
        let Some(page) = self.container(0) else { return };
        let page = sets.get(self.set).and_then(|gfx| cache.get(device, queue, gfx, page.background.into(), 0));
        let Some(page) = page else { return };
        let (times, [x, y, _, thick]) = (self.map_times(), BAR);
        // (from the bar at the panel's side to that of the larger page)
        let (from, to) = (WIDTH - RIM, (WIDTH - RIM) * times);
        let bottom = self.map_shape().h as f32;
        batch.push_part(&page, [x, y, (to - from) / times, thick], [from, bottom - thick * times, to - from, thick * times], [255; 4]);
    }

    /// The ground of the side panel without its frame.
    pub(super) fn draw_ground(&self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, h]: [f32; 4]) {
        let Some(of) = self.container(tables::OVERVIEW) else { return };
        let ground = sets.get(self.set).and_then(|gfx| cache.get(device, queue, gfx, of.background.into(), 0));
        let Some(ground) = ground else { return };
        lay(batch, &ground, [x, y], &middle(of.width.into(), w), &middle(of.height.into(), h));
    }

    /// A button with words: the panel's ground in a thin frame.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_button(&self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, r: [f32; 4], on: bool, hover: bool) {
        self.draw_ground(gpu, cache, sets, batch, r);
        let light = if on { 70 } else if hover { 40 } else { 0 };
        batch.push_rect(white, r, [255, 230, 160, light]);
        outline(batch, white, r, if on { CHOSEN } else { UNDER });
    }

    /// Once per frame: the open window with the messages is as wide as it should be, and at the
    /// lower edge.
    pub(super) fn fit_messages(&mut self) {
        let Some(c) = self.message_window() else { return };
        let Some(now) = self.container(c).cloned() else { return };
        let original = self.script.windows.entry(c).or_insert(now).clone();
        let room = (self.screen.0.min(u16::MAX.into()) as u16).saturating_sub(original.x);
        let more = if crate::options::on("to_the_edges") { room.saturating_sub(original.width) } else { 0 };
        let mut window = widened(&original, more);
        window.y = (self.screen.1.min(u16::MAX.into()) as u16).saturating_sub(window.height);
        self.dat.containers[c] = Some(window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without its brown edge a box is as large as it should be, and nothing of that edge is left.
    #[test]
    fn a_box_without_its_edge() {
        let [left, above, right, below] = OUTSIDE;
        for (of, long, before, after) in [(210.0, 46.0, left, right), (210.0, 300.0, left, right), (168.0, 38.0, above, below), (168.0, 32.0, above, below)] {
            let all = without(of, long, before, after);
            let mut at = 0.0;
            for (from, to, place) in &all {
                assert_eq!(*place, at, "{all:?}");
                assert!(from.min(*to) >= before && from.max(*to) <= of - after, "{all:?}");
                at += (to - from).abs();
            }
            assert_eq!((at, all[0].0, all[all.len() - 1].1), (long, before, of - after));
        }
    }

    /// Without a gap, nothing stretched, both edges whole where there is room for them.
    #[test]
    fn a_box_of_any_size() {
        for (of, long) in [168.0_f32, 210.0].into_iter().flat_map(|of| [2.0, 8.0, 31.0, 32.0, 33.0, 56.0, 132.0, 168.0, 169.0, 416.0, 1392.0].map(|l| (of, l))) {
            let all = pieces(of, long);
            let edge = EDGE.min((long / 2.0).floor());
            let mut at = 0.0;
            for &(from, to, place) in &all {
                assert!((0.0..=of).contains(&from) && (0.0..=of).contains(&to), "{long}: {all:?}");
                assert!(place == at || place == long - edge, "{long}: {all:?}");
                at = place + (to - from).abs();
            }
            assert_eq!(at, long, "{all:?}");
            assert_eq!((all[0].1, all[all.len() - 1].0), (edge, of - edge));
            // (two pieces that touch show the same there)
            for two in all[1..all.len() - 1].windows(2) {
                assert_eq!(two[0].1, two[1].0, "{long}: {all:?}");
            }
        }
    }

    #[test]
    fn the_bar_below_the_map_is_long_enough() {
        for times in [1.5, 2.0] {
            assert!((WIDTH - RIM) * (times - 1.0) / times <= BAR[2], "{times}");
        }
    }

    #[test]
    fn ground_without_edges() {
        for long in [1.0, 20.0, 136.0, 137.0, 900.0] {
            let all = middle(168.0, long);
            assert!(all.iter().all(|p| p.0.min(p.1) >= EDGE && p.0.max(p.1) <= 168.0 - EDGE), "{all:?}");
            assert_eq!((all[0].2, all.iter().map(|p| (p.1 - p.0).abs()).sum::<f32>()), (0.0, long));
        }
    }

    #[test]
    fn rows_grow_and_what_ends_them_moves() {
        let control = |id, x, width| wusel_formats::guidat::Control {
            id,
            x,
            width,
            y: 0,
            height: 20,
            image: 0,
            edit_max: 0,
            edit_flags: 0,
            pressed_image: 0,
            tooltip: 0xFFFF,
            tooltip_extra: 0xFFFF,
            kind: 19,
            font: 9,
            state: 0,
            group: 0,
            param2: 0,
            text_format: 0,
        };
        let window = Container { index: 64, slot: 1, x: 206, y: 0, width: 775, height: 98, background: 0, flags: 0, controls: vec![control(958, 24, 720), control(962, 4, 20), control(966, 750, 25), control(968, 765, 10), control(969, 24, 720)] };
        let wide = widened(&window, 939);
        assert_eq!(wide.width, 1714);
        let now: Vec<(u16, u16)> = wide.controls.iter().map(|k| (k.x, k.width)).collect();
        assert_eq!(now, [(24, 1659), (4, 20), (1689, 25), (1704, 10), (24, 1659)]);
    }
}
