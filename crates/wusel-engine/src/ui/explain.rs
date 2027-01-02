//! What a button is called and what The Settlers IV says about it, in one box of the interface
//! (the option `explain_beside`): below the pointer as soon as that rests; or close to the button,
//! always at the same place for the same one, and never over it, for a finger. It looks like all else over
//! the land ([`super::flat`]). Without the option the name is at the pointer and the rest in the
//! lower right corner, as in the original.

use wusel_game::ferry::Ride;
use wusel_game::game::Game;

use super::edges::WIDTH;
use super::flat::{self, Letters};
use super::{Ui, tables};
use crate::objects::{Sets, SpriteCache};
use crate::sprite::Batch;
use crate::text::Align;

type Rect = [f32; 4];

/// The longest line.
const WIDEST: f32 = 306.0;
/// A name may be longer: it stays in one line, and what is said about it is as wide.
const NAMES: f32 = 480.0;
/// How far below the pointer it is, so that the arrow does not hide it, and above.
const BELOW: f32 = 22.0;
const ABOVE: f32 = 6.0;
/// Between the box and what it is about.
const GAP: f32 = 6.0;
/// Of who is in a group: the figure with its number below it, and so many beside each other.
const FIGURE: [f32; 2] = [32.0, 54.0];
const IN_ROW: usize = 8;
/// Surfaces of the panel and the columns beside it.
const PANEL: [u16; 7] = [0, 2, 3, 4, 5, 6, 8];
/// How far down the page with the small map is as wide as its buttons; below it is as wide as the
/// panel.
const SHOULDER: f32 = 134.0;

/// The box is at the pointer. (A finger would lie on it.)
pub(super) fn at_pointer(touch: bool) -> bool {
    !touch && crate::options::on("explain_beside")
}

/// Where a box of this size is there: below the pointer, or above it where the view ends.
pub(super) fn under((px, py): (f32, f32), [w, h]: [f32; 2], [right, bottom]: [f32; 2]) -> [f32; 2] {
    let below = py + BELOW;
    let y = if below + h <= bottom { below } else { py - ABOVE - h };
    [px.min(right - w).max(0.0).round(), y.max(0.0).round()]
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

/// How wide the lines may be below a name that is so wide.
fn widest(name: f32, room: f32) -> f32 {
    if name.ceil() <= room { WIDEST.max(name.ceil()) } else { WIDEST }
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
        let c = self.page(c)?;
        let thing = [f32::from(c.x) + f32::from(k.x), f32::from(c.y) + f32::from(k.y), f32::from(k.width), f32::from(k.height)];
        let all = [c.x, c.y, c.width, c.height].map(f32::from);
        let in_land = c.index == tables::WINDOW && self.view_in_land().is_some();
        Some((thing, (!PANEL.contains(&c.slot) || in_land).then_some(all)))
    }

    fn panel_parts(&self) -> impl Iterator<Item = Rect> {
        let in_land = self.view_in_land().map(|_| tables::WINDOW);
        let open = self.open.iter().filter(move |d| Some(d.container) != in_land);
        let open = open.filter_map(|d| self.page(d.container)).filter(|c| PANEL.contains(&c.slot));
        let times = self.map_times();
        open.flat_map(move |c| {
            let all = [c.x, c.y, c.width, c.height].map(f32::from);
            let map = [[0.0, 0.0, all[2], SHOULDER * times], [0.0, 0.0, WIDTH * times, all[3]]];
            let parts = if c.slot == 0 { map } else { [all; 2] };
            parts.into_iter()
        })
    }

    /// Where the panel ends: the map is right of it.
    pub(crate) fn panel_end(&self) -> f32 {
        self.panel_parts().map(|p| p[0] + p[2]).fold(0.0, f32::max)
    }

    fn of_panel(&self, x: f32, y: f32) -> bool {
        self.panel_parts().any(|part| inside(part, (x, y)))
    }

    fn draw_members(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y]: [f32; 2], all: &[(super::sidebars::Member, usize)]) {
        for (i, (who, count)) in all.iter().enumerate() {
            let at = [x + FIGURE[0] * (i % IN_ROW) as f32, y + FIGURE[1] * (i / IN_ROW) as f32];
            self.draw_sunken(gpu, cache, sets, batch, [at[0] + 2.0, at[1], FIGURE[0] - 4.0, 36.0], Some(*who));
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &count.to_string(), crate::text::COUNT, [at[0], at[1] + 37.0, FIGURE[0], 14.0], Align::Center, true, false);
        }
    }

    /// The sign at a ferry or manakopter: how many seats are free, and who would come along. `at`: where the
    /// pointer is; `top`: the sign stays above that, for a finger or a controller.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_ride(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, g: &Game, ride: &Ride, at: (f32, f32), top: Option<f32>) {
        let pad = flat::PAD;
        let title = tr!("boat-seats", free = ride.free, seats = ride.seats);
        let members = self.band(g, 0, &ride.who).1;
        let nobody = if members.is_empty() { tr!("boat-nobody") } else { String::new() };
        let wide = self.text.wide(&title, flat::TITLE.0, flat::TITLE.1).max(self.text.wide(&nobody, flat::TEXT.0, flat::TEXT.1));
        let wide = wide.max(FIGURE[0] * members.len().min(IN_ROW) as f32).ceil();
        let high = if members.is_empty() { flat::LINE } else { members.len().div_ceil(IN_ROW) as f32 * FIGURE[1] };
        let size = [wide + 2.0 * pad[0], flat::LINE + 4.0 + high + 2.0 * pad[1]];
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let [x, y] = match top {
            None => under(at, size, screen),
            Some(top) => [(at.0 - size[0] / 2.0).min(screen[0] - size[0]).max(0.0).round(), (top - GAP - size[1]).max(0.0).round()],
        };
        self.draw_label(gpu, cache, batch, [x, y, size[0], size[1]]);
        let (x, y) = (x + pad[0], y + pad[1]);
        self.say(gpu, cache, batch, &title, flat::TITLE, flat::coat().name, [x, y, flat::LINE]);
        let y = y + flat::LINE + 4.0;
        if members.is_empty() {
            self.say(gpu, cache, batch, &nobody, flat::TEXT, flat::coat().ink, [x, y, flat::LINE]);
        } else {
            self.draw_members(gpu, cache, sets, batch, [x, y], &members);
        }
    }

    /// The box about what the pointer is on.
    pub(super) fn draw_explanation(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch) {
        let pad = flat::PAD;
        let Some((n, more, custom)) = self.tip.clone().filter(|_| self.label.spot().is_some()) else { return };
        let Some((thing, area)) = self.pointed() else { return };
        let name = custom.unwrap_or_else(|| self.text_id(n));
        let text = self.about.clone().unwrap_or_else(|| self.text_id(more));
        let (name, mut text) = (name.trim(), text.trim());
        if text == name {
            text = "";
        }
        let room = NAMES.min(self.screen.0 as f32 - super::edges::WIDTH - 2.0 * (pad[0] + GAP));
        let widest = widest(self.text.wide(name, flat::TITLE.0, flat::TITLE.1), room);
        let mut lines: Vec<(String, Letters)> = Vec::new();
        for (words, font) in [(name, flat::TITLE), (text, flat::TEXT)] {
            if !words.is_empty() {
                let all = flat::lines(&mut self.text, words, widest, font);
                lines.extend(all.into_iter().map(|l| (l, font)));
            }
        }
        if lines.is_empty() {
            return;
        }
        // (who is in a group, so many beside each other, between its name and the text)
        let members = self.told_members.clone();
        let rows = members.len().div_ceil(IN_ROW) as f32;
        let wide = lines.iter().map(|(l, font)| self.text.wide(l, font.0, font.1)).fold(FIGURE[0] * members.len().min(IN_ROW) as f32, f32::max).ceil();
        let between = if name.is_empty() || text.is_empty() { 0.0 } else { 4.0 };
        let high: f32 = lines.len() as f32 * flat::LINE + between + rows * FIGURE[1];
        let size = [wide + 2.0 * pad[0], high + 2.0 * pad[1]];
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let spot = self.label.spot().filter(|_| at_pointer(self.touch));
        let (y, area, bottom) = match area {
            Some(area) => (level(thing, size[1]), area, screen[1]),
            None => {
                // (with the columns and lists beside the panel)
                let parts: Vec<Rect> = self.panel_parts().chain(self.boxes_below()).chain(self.rest()).chain(self.glance.list_beside()).collect();
                let (y, end) = beside_panel(thing, size[1], &parts, screen[1]);
                // (above the messages, where they are in the way)
                (y, [0.0, 0.0, end, screen[1]], self.messages_top_at(end + GAP).unwrap_or(screen[1]))
            }
        };
        let [x, y] = match spot {
            Some(spot) => self.beside_statistics(under(spot, size, screen), size),
            None => place(thing, y, area, size, [screen[0], bottom]),
        };
        let all = [x, y, size[0], size[1]];
        self.draw_label((device, queue), cache, batch, all);
        let mut at = y + pad[1];
        for (i, (line, font)) in lines.iter().enumerate() {
            if i > 0 && lines[i - 1].1 != *font {
                at += between;
                self.draw_members((device, queue), cache, sets, batch, [x + pad[0], at], &members);
                at += rows * FIGURE[1];
            }
            let colour = if *font == flat::TITLE { flat::coat().name } else { flat::coat().ink };
            self.say((device, queue), cache, batch, line, *font, colour, [x + pad[0], at, flat::LINE]);
            at += flat::LINE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [f32; 2] = [1280.0, 720.0];

    /// Otherwise "Bauarbeiter: 14, davon 3 ohne Arbeit" breaks in two.
    #[test]
    fn a_name_stays_in_one_line() {
        assert_eq!([100.0, 306.0, 400.2, 481.0].map(|name| widest(name, NAMES)), [WIDEST, WIDEST, 401.0, WIDEST]);
        let mut text = crate::text::TextRenderer::new().unwrap();
        for (lang, ftl) in crate::tr::CATALOGS {
            let mut words = crate::tr::Catalogs::new(lang);
            words.add(lang, ftl).unwrap();
            for key in ["settlers", "beds", "beds-full", "beds-missing", "diggers", "builders", "priests", "abroad", "home", "level", "captains", "soldiers"] {
                let args = ["all", "free", "n", "level"].map(|name| (name, crate::tr::Arg::from("1.234")));
                let line = words.format(&format!("ui-overview-{key}"), &args);
                let wide = text.wide(&line, flat::TITLE.0, flat::TITLE.1);
                assert!(line.contains("1.234") && wide <= NAMES, "{lang}: {line} is {wide} wide");
            }
        }
    }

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

    /// At the pointer it is always whole, and never below the pointer itself.
    #[test]
    fn under_the_pointer() {
        assert_eq!(under((100.0, 200.0), [200.0, 60.0], VIEW), [100.0, 222.0]);
        // at the right and the lower edge
        assert_eq!(under((1270.0, 200.0), [200.0, 60.0], VIEW), [1080.0, 222.0]);
        assert_eq!(under((100.0, 700.0), [200.0, 60.0], VIEW), [100.0, 634.0]);
        for (px, py) in (0..=64).flat_map(|x| (0..=36).map(move |y| (x as f32 * 20.0, y as f32 * 20.0))) {
            for [w, h] in [[80.0, 25.0], [264.0, 120.0], [264.0, 300.0]] {
                let [x, y] = under((px, py), [w, h], VIEW);
                assert!(x >= 0.0 && x + w <= VIEW[0] && y >= 0.0 && y + h <= VIEW[1], "{w}x{h} at {px}, {py}");
                assert!(py < y || py >= y + h, "{w}x{h} lies on {px}, {py}");
            }
        }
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
