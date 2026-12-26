//! What a button is called and what The Settlers IV says about it, in one box of the interface
//! (the option `explain_beside`): close to the button, always at the same place for the same one,
//! and never over it. It has the frame of the panel or only a thin line around it. Without the
//! option it is as in the original: a yellow label at the pointer, and letters over the land in the
//! lower right corner.

use super::edges::WIDTH;
use super::glance::{UNDER, outline};
use super::Ui;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};

type Rect = [f32; 4];

/// The letters of the name and of the text below it.
const NAME: u8 = 9;
const TEXT: u8 = 6;
/// The longest line, and what is left free: left, above and below, right. With the panel's frame,
/// which is wider at the right, and with a line.
const WIDEST: f32 = 250.0;
const FRAMED: [f32; 3] = [14.0, 10.0, 21.0];
const LINED: [f32; 3] = [7.0, 5.0, 7.0];
/// The value of the option for the panel's frame.
const FRAME: i32 = 1;
/// Between the box and what it is about.
const GAP: f32 = 6.0;
/// Surfaces of the panel and the columns beside it.
const PANEL: [u16; 7] = [0, 2, 3, 4, 5, 6, 8];
/// How far down the page with the small map is as wide as its buttons; below it is as wide as the
/// panel.
const SHOULDER: f32 = 134.0;

/// What is left free in a box, as the player wants it.
pub(super) fn note_edge() -> [f32; 3] {
    if crate::options::value("explain_beside") == FRAME { FRAMED } else { LINED }
}

fn inside([x, y, w, h]: Rect, (px, py): (f32, f32)) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

/// The height a box of this height has beside a thing.
fn level(thing: Rect, h: f32) -> f32 {
    thing[1] + (thing[3] - h) / 2.0
}

/// The height a box has beside a thing of the panel, and where the panel ends there. What of it
/// sticks out further above or below the thing does not push the box away if there is room between.
fn beside_panel(thing: Rect, h: f32, parts: &[Rect], bottom: f32) -> (f32, f32) {
    let end = |top: f32, bottom: f32| {
        let there = parts.iter().filter(|[_, y, _, h]| *y < bottom && y + h > top);
        there.map(|[x, _, w, _]| x + w).fold(0.0, f32::max)
    };
    let (own, middle) = (end(thing[1], thing[1] + thing[3]), thing[1] + thing[3] / 2.0);
    let further = || parts.iter().filter(move |p| p[0] + p[2] > own);
    let from = further().map(|p| p[1] + p[3]).filter(|&y| y <= middle).fold(0.0, f32::max);
    let to = further().map(|p| p[1]).filter(|&y| y >= middle).fold(bottom, f32::min);
    let y = level(thing, h).min(bottom - h).max(0.0);
    let y = if to - from >= h { y.min(to - h).max(from) } else { y };
    (y, end(y, y + h))
}

/// Where a box of this size has its upper left corner: beside `area`, at the height `y` if it is
/// left or right of it. `thing`: what in it the box is about; `view`: how wide and high all of it is.
fn place(thing: Rect, y: f32, area: Rect, [w, h]: [f32; 2], [right, bottom]: [f32; 2]) -> [f32; 2] {
    let x = (thing[0] + (thing[2] - w) / 2.0).min(right - w).max(0.0);
    let y = y.min(bottom - h).max(0.0);
    let beside = |[left, top, wide, high]: Rect| {
        let sides = [[left + wide + GAP, y], [left - GAP - w, y], [x, top + high + GAP], [x, top - GAP - h]];
        // (a bar has its room below or above it)
        let order = if wide > high { [2, 3, 0, 1] } else { [0, 1, 2, 3] };
        order.map(|n| sides[n]).into_iter().find(|[x, y]| *x >= 0.0 && *y >= 0.0 && x + w <= right && y + h <= bottom)
    };
    let [x, y] = beside(area).or_else(|| beside(thing)).unwrap_or([(right - w).max(0.0), (bottom - h).max(0.0)]);
    [x.round(), y.round()]
}

impl Ui {
    /// What the pointer is on, and what of the interface around it stays free; `None` for that: it
    /// is a part of the panel.
    fn pointed(&self) -> Option<(Rect, Option<Rect>)> {
        let (x, y) = self.pointer;
        if self.glance.covers(x, y) {
            return self.glance.pointed(x, y);
        }
        if self.news.covers(x, y) {
            return self.news.pointed(x, y);
        }
        let of_panel = |[x, y, w, h]: Rect| self.of_panel(x + w / 2.0, y + h / 2.0);
        if let Some(e) = self.extras.iter().find(|e| e.tip.is_some() && e.contains(x, y)) {
            return Some((e.rect, (!of_panel(e.rect)).then_some(e.rect)));
        }
        let (c, k) = self.control_at(x, y)?;
        let c = self.container(c)?;
        let thing = [f32::from(c.x) + f32::from(k.x), f32::from(c.y) + f32::from(k.y), f32::from(k.width), f32::from(k.height)];
        let all = [c.x, c.y, c.width, c.height].map(f32::from);
        Some((thing, (!PANEL.contains(&c.slot)).then_some(all)))
    }

    fn panel_parts(&self) -> impl Iterator<Item = Rect> {
        let open = self.open.iter().filter_map(|d| self.container(d.container)).filter(|c| PANEL.contains(&c.slot));
        let times = self.map_times();
        open.flat_map(move |c| {
            let all = [c.x, c.y, c.width, c.height].map(f32::from);
            let map = [[0.0, 0.0, all[2], SHOULDER * times], [0.0, 0.0, WIDTH * times, all[3]]];
            let parts = if c.slot == 0 { map } else { [all; 2] };
            parts.into_iter()
        })
    }

    fn of_panel(&self, x: f32, y: f32) -> bool {
        self.panel_parts().any(|part| inside(part, (x, y)))
    }

    /// The ground of such a box.
    pub(super) fn draw_note(&self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, all: Rect) {
        if note_edge() == FRAMED {
            self.draw_box(gpu, cache, sets, batch, all);
        } else {
            self.draw_ground(gpu, cache, sets, batch, all);
            outline(batch, white, all, UNDER);
        }
    }

    /// The box about what the pointer is on.
    pub(super) fn draw_explanation(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        let pad = note_edge();
        let Some((n, more, custom)) = self.tip.clone().filter(|_| self.label.spot().is_some()) else { return };
        let Some((thing, area)) = self.pointed() else { return };
        let name = custom.unwrap_or_else(|| self.text_id(n));
        let text = self.about.clone().unwrap_or_else(|| self.text_id(more));
        let (name, mut text) = (name.trim(), text.trim());
        if !super::has_long_help() || text == name {
            text = "";
        }
        let mut lines: Vec<(String, u8)> = Vec::new();
        for (words, font) in [(name, NAME), (text, TEXT)] {
            if !words.is_empty() {
                let all = crate::painter::wrap(words, WIDEST, |s| self.text.line_width(s, font));
                lines.extend(all.into_iter().map(|l| (l, font)));
            }
        }
        if lines.is_empty() {
            return;
        }
        let wide = lines.iter().map(|(l, font)| self.text.line_width(l, *font)).fold(0.0, f32::max).ceil();
        let between = if name.is_empty() || text.is_empty() { 0.0 } else { 4.0 };
        let high: f32 = lines.iter().map(|l| TextRenderer::line_height(l.1)).sum::<f32>() + between;
        let size = [wide + pad[0] + pad[2], high + 2.0 * pad[1]];
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let (y, area, bottom) = match area {
            Some(area) => (level(thing, size[1]), area, screen[1]),
            None => {
                // (with the columns and lists beside the panel)
                let parts: Vec<Rect> = self.panel_parts().chain(self.rest()).chain(self.glance.list_beside()).collect();
                let (y, end) = beside_panel(thing, size[1], &parts, screen[1]);
                // (above the messages, where they are in the way)
                (y, [0.0, 0.0, end, screen[1]], self.messages_top_at(end + GAP).unwrap_or(screen[1]))
            }
        };
        let [x, y] = place(thing, y, area, size, [screen[0], bottom]);
        let all = [x, y, size[0], size[1]];
        self.draw_note((device, queue), cache, sets, batch, white, all);
        let mut at = y + pad[1];
        for (i, (line, font)) in lines.iter().enumerate() {
            if i > 0 && lines[i - 1].1 != *font {
                at += between;
            }
            let h = TextRenderer::line_height(*font);
            self.text.draw(device, queue, &mut cache.atlas, batch, line, *font, [x + pad[0], at, wide, h], Align::Left, false, false);
            at += h;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [f32; 2] = [1280.0, 720.0];

    fn apart([x, y]: [f32; 2], [w, h]: [f32; 2], r: Rect) -> bool {
        x >= r[0] + r[2] || x + w <= r[0] || y >= r[1] + r[3] || y + h <= r[1]
    }

    fn place(thing: Rect, area: Rect, size: [f32; 2], view: [f32; 2]) -> [f32; 2] {
        super::place(thing, level(thing, size[1]), area, size, view)
    }

    /// The page with the map (and its buttons, further right), the tabs, a page, the rest.
    #[test]
    fn close_to_the_tabs_below_the_map() {
        for times in [1.0, 1.5, 2.0] {
            let map = 210.0 * times;
            let mut parts = vec![[0.0, 0.0, 281.0 * times, 134.0 * times], [0.0, 0.0, map, map], [0.0, map, 210.0, 40.0], [0.0, map + 40.0, 210.0, 350.0], [0.0, map + 390.0, 210.0, 690.0 - map]];
            let tab = [10.0, 176.0 * times, 43.0, 34.0 * times];
            assert_eq!(beside_panel(tab, 126.0, &parts, 1080.0), ((193.0 * times - 63.0).max(134.0 * times), map));
            // a button beside the map: right of the map's buttons
            assert_eq!(beside_panel([40.0, 40.0, 24.0, 24.0], 60.0, &parts, 1080.0), (22.0, 281.0 * times));
            // the smaller tabs below a larger map
            let small = beside_panel([10.0, map + 4.0, 34.0, 32.0], 100.0, &parts, 1080.0);
            assert_eq!(small, (if times > 1.0 { map } else { 180.0 }, 210.0));
            // a wider page is open below, and there is no room between it and the map's buttons
            parts[3] = [0.0, map + 39.0, 399.0, 351.0];
            if times == 1.0 {
                assert_eq!(beside_panel(tab, 200.0, &parts, 1080.0), (93.0, 399.0));
            }
            // what is in the wider page: beside that
            assert_eq!(beside_panel([300.0, map + 100.0, 20.0, 20.0], 50.0, &parts, 1080.0), (map + 85.0, 399.0));
        }
    }

    #[test]
    fn beside_the_panel_at_the_height_of_the_button() {
        let panel = [0.0, 0.0, 210.0, 720.0];
        assert_eq!(place([20.0, 300.0, 40.0, 40.0], panel, [200.0, 60.0], VIEW), [216.0, 290.0]);
        // at the upper and the lower edge it stays in the view
        assert_eq!(place([20.0, 5.0, 40.0, 20.0], panel, [200.0, 60.0], VIEW), [216.0, 0.0]);
        assert_eq!(place([20.0, 700.0, 40.0, 20.0], panel, [200.0, 60.0], VIEW), [216.0, 660.0]);
    }

    #[test]
    fn below_a_bar_and_above_the_messages() {
        let bar = [700.0, 0.0, 580.0, 30.0];
        assert_eq!(place([1240.0, 4.0, 30.0, 22.0], bar, [200.0, 60.0], VIEW), [1080.0, 36.0]);
        let messages = [206.0, 620.0, 700.0, 100.0];
        assert_eq!(place([230.0, 640.0, 20.0, 20.0], messages, [100.0, 40.0], VIEW), [190.0, 574.0]);
    }

    #[test]
    fn never_over_what_it_is_about() {
        let sizes = [[80.0, 33.0], [276.0, 120.0], [276.0, 400.0]];
        for view in [[640.0, 480.0], VIEW, [1920.0, 1080.0]] {
            for area in [[0.0, 0.0, 210.0, view[1]], [0.0, 0.0, 399.0, view[1]], [300.0, 0.0, view[0] - 300.0, 60.0]] {
                for (i, j) in (0..8).flat_map(|i| (0..8).map(move |j| (i as f32, j as f32))) {
                    let thing = [area[0] + (area[2] - 24.0) * i / 7.0, area[1] + (area[3] - 24.0) * j / 7.0, 24.0, 24.0];
                    for size in sizes {
                        let at = place(thing, area, size, view);
                        assert!(apart(at, size, thing), "{size:?} at {at:?} lies over {thing:?} in {view:?}");
                        assert!(at[0] >= 0.0 && at[1] >= 0.0 && at[0] + size[0] <= view[0] && at[1] + size[1] <= view[1]);
                    }
                }
            }
        }
    }
}
