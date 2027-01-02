// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a seat's windows are, and how they are painted: frames, the toolbar,
//! help beside the pointer.

use crate::act::{Act, Topic};
use crate::art::{Art, Image, Pen, Rect};
use crate::node::{self, Frame, Kind, Node, Placed, Scroller, YELLOW, edges, holds, place as lay, plate, row};
use crate::pages;
use crate::seat::{Around, Place};
use crate::solid::Seen as Seen3;
use crate::window::{Seen, Window};
use wusel_view_wl::view;

/// Around a window.
const BORDER: f32 = 20.0;
const FRAME: &str = "templates/default/wui/windows/";

fn part(name: &str) -> Image {
    Image::file(format!("{FRAME}{name}.png"))
}

/// A picture of the toolbar: the tribe's own or the usual one.
fn bar_image(a: Around, player: Option<u8>, name: &str) -> Image {
    let own = player.and_then(|p| a.state.tribe(p).toolbar.iter().find(|t| t.0 == name)).map(|t| t.1.clone());
    Image::file(own.unwrap_or_else(|| format!("images/wui/toolbar/{name}.png")))
}

/// Makes all windows of a seat anew. `true` in the second: the pointer has a new place.
pub fn arrange(place: &mut Place, a: Around, art: &mut Art, can_warp: bool) {
    let room = place.room();
    bar(place, a, art);
    let bar_top = place.bar.as_ref().map_or(room[1], |b| b.rect[1]);
    let mut windows = std::mem::take(&mut place.windows);
    let mut seen = Vec::new();
    let mut open = 0;
    windows.retain_mut(|w| {
        let Some(page) = pages::page(&place.ask(a, w)) else { return false };
        let framed = !w.topic.is_menu();
        let mut scroll = w.scroll;
        let title = art.width(&page.title, node::TEXT, true);
        // (room for the title and the three buttons)
        let least = if framed { [title + 2.0 * 3.0 * 20.0 + 8.0 - 2.0 * BORDER, 0.0] } else { [0.0; 2] };
        let (size, items) = if w.minimal { ([least[0].max(200.0), 0.0], Vec::new()) } else { lay(page.node, art, least, &mut scroll) };
        w.scroll = scroll;
        let border = if framed { BORDER } else { 0.0 };
        let mut whole = [size[0] + 2.0 * border, size[1] + 2.0 * border];
        if w.minimal {
            whole[1] = BORDER;
        }
        let k = (room[0] / whole[0]).min(room[1] / whole[1]).min(1.0);
        let whole = whole.map(|v| (v * k).ceil());
        let at = w.at.unwrap_or_else(|| first_place(place, w, whole, room, bar_top, open));
        // always all of it, except for people who move windows out of the way
        let at = [at[0].clamp(0.0, (room[0] - whole[0]).max(0.0)).round(), at[1].clamp(0.0, (room[1] - whole[1]).max(0.0)).round()];
        w.at = Some(at);
        open += 1;
        seen.push(Seen {
            id: w.id,
            title: page.title,
            behind: page.behind,
            rect: [at[0], at[1], whole[0], whole[1]],
            inner: [at[0] + border * k, at[1] + border * k],
            k,
            items,
            scroll,
            framed,
            minimal: w.minimal,
            pinned: w.pinned,
        });
        true
    });
    let gone: Vec<u32> = place.worlds.keys().copied().filter(|id| !windows.iter().any(|w| w.id == *id)).collect();
    gone.into_iter().for_each(|id| _ = place.worlds.remove(&id));
    place.windows = windows;
    place.seen = seen;
    if let Some(id) = place.first.take()
        && a.options.fast_click
        && !place.touch
        && (can_warp || matches!(place.hints, wusel_input::hints::Hints::Pad(_)))
        && let Some(s) = place.seen.iter().find(|s| s.id == id)
        && let Some(i) = s.items.iter().find(|i| i.act.is_some() && !matches!(i.kind, Kind::Tab { .. }))
    {
        let r = Frame { at: s.inner, k: s.k }.rect(i.rect);
        let middle = [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0].map(|v| v * place.k);
        place.warp = Some((middle[0] + place.area.x as f32, middle[1] + place.area.y as f32));
    }
}

fn first_place(place: &Place, w: &Window, [ww, wh]: [f32; 2], room: [f32; 2], bar_top: f32, open: usize) -> [f32; 2] {
    let pointer = place.local().map(|v| v / place.k);
    match &w.topic {
        t if t.is_menu() => {
            let bar = place.bar.as_ref();
            let button = bar.and_then(|b| Some((b, b.items.iter().find(|i| i.act.as_ref() == Some(&Act::Open(t.clone())))?)));
            let middle = button.map_or(room[0] / 2.0, |(b, i)| b.inner[0] + (i.rect[0] + i.rect[2] / 2.0) * b.k);
            [middle - ww / 2.0, bar_top - wh]
        }
        Topic::Place(_) | Topic::RoadPlace { .. } | Topic::Building(_) | Topic::Attack(_) | Topic::Ship(_) => {
            // beside the pointer, so that the place can still be seen
            const AWAY: f32 = 60.0;
            let x = pointer[0] - ww / 2.0;
            if pointer[1] - AWAY - wh >= 0.0 {
                [x, pointer[1] - AWAY - wh]
            } else if pointer[1] + AWAY + wh <= bar_top {
                [x, pointer[1] + AWAY]
            } else if pointer[0] + AWAY + ww <= room[0] {
                [pointer[0] + AWAY, pointer[1] - wh / 2.0]
            } else {
                [pointer[0] - AWAY - ww, pointer[1] - wh / 2.0]
            }
        }
        Topic::SmallMap => [room[0] - ww - 10.0, 30.0],
        Topic::Sure(_) | Topic::Story(_) | Topic::Asked => [(room[0] - ww) / 2.0, (room[1] - wh) / 2.0],
        _ => {
            let step = (open % 8) as f32 * 24.0;
            [(room[0] - ww) / 2.0 + step, (bar_top - wh) / 2.0 + step]
        }
    }
}

/// The bar is as wide as `whole` or as there is room for; with a finger of so many pixels its
/// buttons are as wide as that, as far as the bar does not take a seventh of the height.
fn bar_scale([w, h]: [f32; 2], whole: f32, finger: f32) -> f32 {
    let high = (finger.min(h / 7.0) / node::BUTTON).max(1.0);
    (w / whole).min(high)
}

fn bar(place: &mut Place, a: Around, art: &mut Art) {
    let room = place.room();
    let player = place.seat.player;
    let open: Vec<&Topic> = place.windows.iter().map(|w| &w.topic).collect();
    let own = Window::new(0, Topic::MainMenu);
    let news = player.and_then(|p| a.state.players.get(usize::from(p))).is_some_and(|p| {
        p.messages.iter().map(pages::key).any(|k| !place.read.read.contains(&k) && !place.read.archived.contains(&k))
    });
    let buttons = pages::toolbar(&place.ask(a, &own), &open, news);
    let (size, items) = lay(row(0.0, buttons), art, [0.0; 2], &mut Scroller::default());
    let mut wide = |name: &str| art.size(&bar_image(a, player, name))[0];
    let ends = wide("left_corner") + wide("center") + wide("right_corner");
    let pieces = ((size[0] - ends) / (wide("left") + wide("right"))).ceil().max(0.0);
    let whole = ends + pieces * (wide("left") + wide("right"));
    let k = bar_scale(room, whole, place.finger / place.k);
    let height = node::BUTTON * k;
    let left = ((room[0] - whole * k) / 2.0).round();
    let rect = [left, room[1] - height, whole * k, height];
    let inner = [left + (whole - size[0]) * k / 2.0, room[1] - height];
    place.bar = Some(Seen {
        id: 0,
        title: String::new(),
        behind: None,
        rect,
        inner,
        k,
        items,
        scroll: Scroller::default(),
        framed: false,
        minimal: false,
        pinned: false,
    });
}

/// Part of the picture that is another view of the land: before which sprite of the batch, which
/// window, and where in the window of the program.
pub struct Cut {
    pub before: usize,
    pub seat: usize,
    pub window: u32,
    pub rect: [u32; 4],
}

/// Everything of a seat that is not the land.
pub fn paint(place: &Place, a: Around, pen: &mut Pen, banner: Option<&str>, below: f32, cuts: &mut Vec<Cut>) {
    let area = place.area;
    pen.clip = [area.x as f32, area.y as f32, area.w as f32, area.h as f32];
    crate::overlay::buildings(place, a, pen);
    let local = place.local();
    let under = place.item(local).map(|(s, i)| (s.id, i.rect));
    let inside = place.seen.iter().chain(&place.bar).any(|s| holds(s.rect, local.map(|v| v / place.k)));
    if !inside && !place.touch && !place.waiting && !place.is_dragging() {
        field(place, a, pen);
    }
    if let Some(b) = &place.bar {
        paint_bar(place, a, pen, b);
        items(place, pen, b, None, under, cuts);
    }
    crate::fingers::paint(place, pen);
    for (n, s) in place.seen.iter().enumerate() {
        if s.framed {
            frame(place, pen, s, n + 1 == place.seen.len());
        }
        items(place, pen, s, Some(s.id), under, cuts);
    }
    crate::overlay::texts(place, a, banner, below, pen);
    let hidden = a.options.hide_dragging && place.drags_map().is_some();
    if !place.touch && !place.waiting && !hidden {
        if !place.is_dragging() && place.names(a.options) {
            tip(place, pen);
        }
        if a.options.pointer_size <= 0.0 {
            return;
        }
        let image = Image::file(if place.is_dragging() { "images/ui_basic/cursor_click.png" } else { "images/ui_basic/cursor.png" });
        let size = pen.art.size(&image);
        let k = place.k * a.options.pointer_size;
        let at = [place.pointer.0 - 3.0 * k, place.pointer.1 - 3.0 * k];
        pen.image(&image, [at[0].round(), at[1].round(), (size[0] * k).round(), (size[1] * k).round()], 255);
    }
}

/// The place the pointer is at.
fn field(place: &Place, a: Around, pen: &mut Pen) {
    let (at, zoom) = match a.solid {
        Some(played) => {
            let there = place.node(a).and_then(|p| Seen3::new(place, a.land, played).spots(p).next());
            let Some((at, zoom)) = there else { return };
            (crate::overlay::in_window(place, at), zoom)
        }
        None => {
            let camera = place.camera();
            let (x, y) = a.land.node_at(view::land_at(&camera, place.area.size(), place.local()));
            (crate::overlay::screen(place, &camera, a.land.place(x, y)), camera.zoom)
        }
    };
    let image = Image::file(match &place.road {
        Some(r) if r.water.is_some() => "images/ui_basic/fsel_waterwaybuilding.png",
        Some(_) => "images/ui_basic/fsel_roadbuilding.png",
        None => "images/ui_basic/fsel.png",
    });
    let size = pen.art.size(&image).map(|v| (v * zoom).round());
    pen.image(&image, [(at[0] - size[0] / 2.0).round(), (at[1] - size[1] / 2.0).round(), size[0], size[1]], 255);
}

/// From a window's content to the pixels of the program's window.
fn of(place: &Place, s: &Seen) -> Frame {
    let origin = [place.area.x as f32, place.area.y as f32];
    Frame { at: [0, 1].map(|i| origin[i] + s.inner[i] * place.k), k: s.k * place.k }
}

fn items(place: &Place, pen: &mut Pen, s: &Seen, window: Option<u32>, under: Option<(u32, Rect)>, cuts: &mut Vec<Cut>) {
    let f = of(place, s);
    for i in &s.items {
        let hover = under == Some((s.id, i.rect)) && !place.touch;
        i.paint(pen, f, hover, place.is_pressed(window, i));
        match i.kind {
            Kind::World(n) => {
                let r = f.rect(i.rect);
                let rect = r.map(|v| v.max(0.0) as u32);
                cuts.push(Cut { before: pen.batch.len(), seat: place.number, window: n, rect });
            }
            Kind::Map(_) => view_on_map(place, pen, f, i),
            _ => {}
        }
    }
    node::paint_scroller(pen, &s.scroll, f);
}

/// The small map shows what the view shows.
fn view_on_map(place: &Place, pen: &mut Pen, f: Frame, map: &Placed) {
    let r = f.rect(map.rect);
    let Some(whole) = place.extent else { return };
    let old = pen.within(r);
    let zoom = place.eye.zoom * place.near;
    let size = [place.area.w as f32 / zoom / whole[0] * r[2], place.area.h as f32 / zoom / whole[1] * r[3]];
    let middle = [place.eye.center[0] / whole[0] * r[2], place.eye.center[1] / whole[1] * r[3]];
    // (it can go over the edge to the other side)
    for (dx, dy) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (0.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0)] {
        let (x, y) = ((r[0] + middle[0] - size[0] / 2.0 + dx * r[2]).round(), (r[1] + middle[1] - size[1] / 2.0 + dy * r[3]).round());
        let (w, h) = (size[0].round().max(2.0), size[1].round().max(2.0));
        let one = place.k.round().max(1.0);
        for side in [[x, y, w, one], [x, y + h - one, w, one], [x, y, one, h], [x + w - one, y, one, h]] {
            pen.fill(side, [255, 255, 255, 200]);
        }
    }
    pen.clip = old;
}

fn frame(place: &Place, pen: &mut Pen, s: &Seen, top: bool) {
    let origin = [place.area.x as f32, place.area.y as f32];
    let f = Frame { at: [0, 1].map(|i| origin[i] + s.rect[i] * place.k), k: s.k * place.k };
    let (w, h) = (s.rect[2] / s.k, s.rect[3] / s.k);
    let b = BORDER;
    let mut put = |name: &str, r: Rect| pen.image(&part(name), f.rect(r), 255);
    if s.minimal {
        put("corner_minimal_left", [0.0, 0.0, b, b]);
        put("corner_minimal_right", [w - b, 0.0, b, b]);
    } else {
        put("corner_top_left", [0.0, 0.0, b, 2.0 * b]);
        put("corner_top_right", [w - b, 0.0, b, 2.0 * b]);
        put("corner_bottom_left", [0.0, h - 2.0 * b, b, 2.0 * b]);
        put("corner_bottom_right", [w - b, h - 2.0 * b, b, 2.0 * b]);
    }
    let mut tiles = |name: &str, r: Rect| {
        let r = f.rect(r);
        let old = pen.within(r);
        pen.tiles(&part(name), r, f.k);
        pen.clip = old;
    };
    tiles("top", [b, 0.0, w - 2.0 * b, b]);
    if !s.minimal {
        tiles("bottom", [b, h - b, w - 2.0 * b, b]);
        tiles("left", [0.0, 2.0 * b, b, h - 4.0 * b]);
        tiles("right", [w - b, 2.0 * b, b, h - 4.0 * b]);
        tiles("background", [b, b, w - 2.0 * b, h - 2.0 * b]);
        if let Some(image) = &s.behind {
            let inner = f.rect([b, b, w - 2.0 * b, h - 2.0 * b]);
            let old = pen.within(inner);
            let size = pen.art.size(image).map(|v| (v * f.k).round());
            pen.image(image, [(inner[0] + (inner[2] - size[0]) / 2.0).round(), (inner[1] + (inner[3] - size[1]) / 2.0).round(), size[0], size[1]], 90);
            pen.clip = old;
        }
    }
    let shade = if top { [220, 220, 250, 40] } else { [50, 0, 0, 40] };
    let sides = if s.minimal { vec![[0.0, 0.0, w, b]] } else { vec![[0.0, 0.0, w, b], [0.0, h - b, w, b], [0.0, b, b, h - 2.0 * b], [w - b, b, b, h - 2.0 * b]] };
    sides.into_iter().for_each(|r| pen.fill(f.rect(r), shade));
    let room = w - 6.0 * b;
    let title = pen.art.cut(&s.title, node::TEXT, true, room.max(40.0) + 2.0);
    let width = pen.art.width(&title, node::TEXT, true);
    let at = f.rect([(w - width) / 2.0, (b - Art::line_height(node::TEXT)) / 2.0, 0.0, 0.0]);
    pen.text(&title, [at[0], at[1]], node::TEXT * f.k, true, YELLOW, true);
    // from the right: close, only the title, keep open
    let names = ["close", if s.minimal { "maximize" } else { "minimize" }, if s.pinned { "unpin" } else { "pin" }];
    let ui = f.local([place.pointer.0, place.pointer.1]);
    for (n, name) in names.into_iter().enumerate() {
        let r = [w - b * (n as f32 + 1.0) + 1.0, 1.0, b - 2.0, b - 2.0];
        let image = part(name);
        let size = pen.art.size(&image);
        let screen = f.rect(r);
        if holds(r, ui) && !place.touch {
            pen.fill(screen, [255, 255, 255, 40]);
        }
        pen.image(&image, f.rect([r[0] + (r[2] - size[0]) / 2.0, r[1] + (r[3] - size[1]) / 2.0, size[0], size[1]]), 255);
    }
}

fn paint_bar(place: &Place, a: Around, pen: &mut Pen, s: &Seen) {
    let player = place.seat.player;
    let k = s.k * place.k;
    let bottom = (place.area.y + place.area.h) as f32;
    let mut x = place.area.x as f32 + s.rect[0] * place.k;
    let mut put = |name: &str, pen: &mut Pen| {
        let image = bar_image(a, player, name);
        let size = pen.art.size(&image);
        let (from, to) = (x.round(), (x + size[0] * k).round());
        let height = (size[1] * k).round();
        pen.image(&image, [from, bottom - height, to - from, height], 255);
        x += size[0] * k;
        size[0]
    };
    let mut used = put("left_corner", pen);
    let whole = s.rect[2] / s.k;
    let ends = ["center", "right_corner"].map(|n| pen.art.size(&bar_image(a, player, n))[0]);
    let both = ["left", "right"].map(|n| pen.art.size(&bar_image(a, player, n))[0]);
    let pieces = ((whole - used - ends[0] - ends[1]) / (both[0] + both[1])).round() as u32;
    (0..pieces).for_each(|_| used += put("left", pen));
    put("center", pen);
    (0..pieces).for_each(|_| used += put("right", pen));
    put("right_corner", pen);
}

/// What the thing under the pointer is.
fn tip(place: &Place, pen: &mut Pen) {
    let Some(node) = place.told(place.local()).and_then(|i| i.tip.clone()) else { return };
    let (k, bottom) = (place.k, (place.area.y + place.area.h) as f32);
    card(place, pen, *node, |[_, high]| {
        let below = place.pointer.1 + 32.0 * k;
        [place.pointer.0 + 2.0 * k, if below + high > bottom { place.pointer.1 - high - 8.0 * k } else { below }]
    });
}

/// Something small on a ground of its own; `at`: where, for its size, in pixels of the window.
pub(crate) fn card(place: &Place, pen: &mut Pen, node: Node, at: impl FnOnce([f32; 2]) -> [f32; 2]) {
    let (size, items) = lay(plate([31, 33, 26], node), pen.art, [0.0; 2], &mut Scroller::default());
    let (k, area) = (place.k, place.area);
    let whole = size.map(|v| v * k);
    let [x, y] = at(whole);
    let x = x.min((area.x + area.w) as f32 - whole[0]).max(area.x as f32);
    let f = Frame { at: [x.round(), y.max(area.y as f32).round()], k };
    let r = f.rect([0.0, 0.0, size[0], size[1]]);
    pen.fill(r, [63, 52, 34, 255]);
    items.iter().skip(1).for_each(|i| i.paint(pen, f, false, false));
    edges(pen, r, k, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_large_enough_for_fingers() {
        // a mouse: as it is, or smaller where there is no room
        assert_eq!(bar_scale([1000.0, 700.0], 500.0, 0.0), 1.0);
        assert_eq!(bar_scale([400.0, 700.0], 500.0, 0.0), 0.8);
        // a finger on a tablet, a small one that needs nothing, and one on a phone
        assert_eq!(bar_scale([1024.0, 640.0], 500.0, 51.0), 1.5);
        assert_eq!(bar_scale([1024.0, 640.0], 500.0, 20.0), 1.0);
        assert!((bar_scale([1370.0, 617.0], 500.0, 120.0) * node::BUTTON - 617.0 / 7.0).abs() < 0.01);
        assert_eq!(bar_scale([600.0, 900.0], 500.0, 120.0), 1.2);
    }
}
