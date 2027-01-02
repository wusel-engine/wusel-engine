// SPDX-License-Identifier: GPL-3.0-or-later

//! What is written over the map and the pages: pictures of buttons, the ways of
//! the selected units, the ring of orders, the state of a seat. Chat and
//! messages belong to the interface.

use crate::seat::{Around, Place};
use crate::shared::Shared;
use crate::words::Word;
use std::sync::Arc;
use wusel_formats_s3::picture::Picture;
use wusel_input::action::{Action as Do, Context};
use wusel_input::chord::Chord;
use wusel_input::hints::Hints;
use wusel_input::icon::{self, Theme};
use wusel_input::input::Input;
use wusel_input::key::Labels;
use wusel_input::kind::PadKind;
use wusel_input::ring::{self, Going, Order, Route};
use wusel_s3::geo::Pos;
use wusel_ui_s3::game::Color;
use wusel_ui_s3::geom::{Rect, rect};
use wusel_ui_s3::item::{self, Act, Touch};
use wusel_ui_s3::look::{Font, Size};
use wusel_ui_s3::paint::{Align, Painter, WHITE};

const WARNING: Color = [255, 208, 80];

/// Text on a dark strip in the middle.
fn strip(p: &mut Painter, text: &str, y: i32, left: i32, right: i32, font: Font, color: Color) -> i32 {
    let (width, middle) = (right - left, (left + right) / 2);
    let (look, high) = (p.look, p.look.height(font, p.size));
    let mut at = y;
    for line in look.wrap(font, p.size, text, width * 9 / 10) {
        let w = look.width(font, p.size, &line);
        p.fill(rect(middle - w / 2 - 6, at - 2, w + 12, high + 4), [0, 0, 0, 150]);
        p.text(font, &line, middle, at, Align::Center, color);
        at += high + 4;
    }
    at
}

/// Everybody's number above their military buildings, as far as they can be seen: colours alone
/// do not tell many players apart.
pub fn numbers(place: &Place, a: Around, p: &mut Painter) {
    if !a.shared.numbers() || place.me.eye.zoom < 0.3 {
        return;
    }
    let (width, height) = place.ui.size();
    let scale = place.ui.scale() as f32;
    let eyes = &a.shared.viewers[place.me.viewer].eyes;
    let seen = place.seen(a.shared);
    let high = p.look.height(Font::Text, p.size);
    for b in a.state.buildings.iter().filter(|b| b.kind.is_military() && eyes.sees(b.pos)) {
        let (x, y) = b.pos.xy();
        let Some(at) = seen.place(x, y) else { continue };
        let [x, y] = at.map(|v| (v / scale) as i32);
        if x < 0 || y < 0 || x > width || y > height {
            continue;
        }
        let Some(who) = a.shared.who.get(usize::from(b.player)) else { continue };
        let text = (u32::from(b.player) + 1).to_string();
        // below the door
        let (wide, y) = (p.look.width(Font::Text, p.size, &text) + 6, y + (10.0 * place.me.eye.zoom) as i32);
        let [r, g, b] = who.color;
        p.fill(rect(x - wide / 2 - 1, y - 1, wide + 2, high + 2), [0, 0, 0, 200]);
        p.fill(rect(x - wide / 2, y, wide, high), [r, g, b, 255]);
        p.text(Font::Text, &text, x, y, Align::Center, wusel_players::color::ink(who.color));
    }
}

/// With a dark rim, to be seen on snow and at night.
fn square(p: &mut Painter, (x, y): (f32, f32), size: i32, [r, g, b]: [u8; 3]) {
    let (x, y) = (x as i32 - size / 2, y as i32 - size / 2);
    p.fill(rect(x - 1, y - 1, size + 2, size + 2), [0, 0, 0, 150]);
    p.fill(rect(x, y, size, size), [r, g, b, 255]);
}

/// Where the selected units go on the player's order: dots that wander there, and a sign at each
/// place, with numbers when there are several.
pub fn routes(place: &Place, a: Around, p: &mut Painter) {
    if !a.shared.options.order_routes || a.shared.bare {
        return;
    }
    let of = |at: Pos| (i32::from(at.x), i32::from(at.y));
    let selected = place.me.selection.movables().iter().filter_map(|&id| a.state.movables.get(id));
    let all = selected.filter_map(|m| {
        let way = m.way()?;
        let going = match (way.patrols, way.blind) {
            (true, _) => Going::Patrol,
            (_, true) => Going::March,
            _ => Going::Open,
        };
        Some(Route { from: of(m.pos), ways: way.places.into_iter().map(of).collect(), going })
    });
    let land = place.seen(a.shared);
    let scale = place.ui.scale() as f32;
    let at = |(x, y): (i32, i32)| {
        let (x, y) = Pos::new(x, y).xy();
        let [x, y] = land.place(x, y)?;
        Some((x / scale, y / scale))
    };
    let (width, height) = place.ui.size();
    let seen = |(x, y): (f32, f32)| x >= -8.0 && y >= -8.0 && x < width as f32 + 8.0 && y < height as f32 + 8.0;
    let routes = ring::groups(all);
    for r in &routes {
        for (from, to) in ring::lines(r) {
            let (Some(from), Some(to)) = (at(from), at(to)) else { continue };
            ring::dots(from, to, 9.0, a.shared.clock).filter(|d| seen(*d)).for_each(|d| square(p, d, 2, r.going.color()));
        }
    }
    for r in &routes {
        for (n, &to) in r.ways.iter().enumerate() {
            let Some((x, y)) = at(to).filter(|to| seen(*to)) else { continue };
            square(p, (x, y), 5, r.going.color());
            if r.ways.len() > 1 && r.going != Going::Patrol {
                p.text(Font::Text, &(n + 1).to_string(), x as i32 + 6, y as i32 - 12, Align::Left, WHITE);
            }
        }
    }
}

/// Width and height of a button of the ring, on the game's scale: words on stone.
const ORDER: (i32, i32) = (112, 26);

/// Where the buttons of the ring lie; `all`: where their middles would be on a circle, from its
/// own middle. Words are wide and would cover each other on it: the one on top stays, the others
/// go to the left and the right in rows. All of them are in `free`.
fn around(middle: (i32, i32), (w, h): (i32, i32), free: Rect, all: &[(i32, i32)]) -> Vec<Rect> {
    let (gap, row) = (h / 4, h + 3);
    let upper = all.iter().filter(|b| b.0 != 0 && b.1 < 0).map(|b| b.1).next().unwrap_or(-row / 2);
    let place = |&(x, y): &(i32, i32)| {
        let (x, y) = match (x, y) {
            (0, _) => (0, y.min(upper - row)),
            (_, ..0) => (x.signum() * x.abs().max(w / 2 + gap), y),
            _ => (x.signum() * x.abs().max(w / 2 + gap), y.max(upper + row)),
        };
        rect(middle.0 + x - w / 2, middle.1 + y - h / 2, w, h)
    };
    let places: Vec<Rect> = all.iter().map(place).collect();
    let whole = places.iter().copied().fold(Rect::default(), Rect::around);
    let moved = whole.kept_in(free);
    places.into_iter().map(|r| r.moved(moved.x - whole.x, moved.y - whole.y)).collect()
}

/// The ring of orders: the game's stone buttons around the place.
pub fn ring(place: &Place, a: Around, p: &mut Painter) {
    let Some(open) = place.ring.as_ref().filter(|r| r.is_shown(a.shared.clock)) else { return };
    let scale = place.ui.scale() as f32;
    let at = |(x, y): (f32, f32)| (((x - place.area.x as f32) / scale) as i32, ((y - place.area.y as f32) / scale) as i32);
    let (x, y) = at(open.ring.at);
    for (w, h) in [(9, 1), (1, 9)] {
        p.fill(rect(x - w / 2 - 1, y - h / 2 - 1, w + 2, h + 2), [0, 0, 0, 160]);
    }
    for (w, h) in [(9, 1), (1, 9)] {
        p.fill(rect(x - w / 2, y - h / 2, w, h), [255, 255, 255, 255]);
    }
    // (they lie over the match: one size smaller than the pages of a small view)
    let size = if place.ui.is_small() { Size::Medium } else { place.ui.picture_size() };
    let middle = open.ring.middle;
    let buttons: Vec<_> = open.ring.buttons().collect();
    let from = |v: f32| (v / scale).round() as i32;
    let sides: Vec<_> = buttons.iter().map(|b| (from(b.1.0 - middle.0), from(b.1.1 - middle.1))).collect();
    let (width, height) = place.ui.size();
    let left = (place.ui.panel_width() as f32 / scale) as i32;
    let free = rect(left, 0, width - left, height).inset(3);
    let places = around(at(middle), (size.px(ORDER.0), size.px(ORDER.1)), free, &sides);
    let mut words = Painter::new(p.look, size);
    for ((order, _, chosen), to) in buttons.into_iter().zip(places) {
        let word = match order {
            Order::Then => Word::GoThen,
            Order::March | Order::Walk => Word::March,
            Order::Halt => Word::Halt,
            Order::Wounded => Word::OnlyWounded,
            Order::Patrol => Word::Patrol,
            Order::Work => Word::WorkThere,
        };
        let button = item::words(to, word.get(a.shared.options.language), Act::Nothing).on_if(chosen);
        item::draw(&mut words, &button, Touch::default());
    }
    p.out.append(&mut words.out);
}

/// Where texts at the upper edge of a view may begin: below what reaches down to `below`, in pixels of
/// the window (the bar of the time).
pub fn free_from(place: &Place, below: f32) -> i32 {
    let into = below - place.area.y as f32;
    if into > 0.0 { (into / place.ui.scale() as f32).ceil() as i32 + 4 } else { 0 }
}

/// The client's banner and the state of the seat. Above everything.
pub fn texts(place: &Place, a: Around, banner: Option<&str>, sign: Option<&(String, bool)>, p: &mut Painter) {
    let free = place.ui.below;
    let (width, height) = place.ui.size();
    let language = a.shared.options.language;
    if let Some((text, warns)) = sign {
        strip(p, text, free.max(4), 0, width, Font::Text, if *warns { WARNING } else { WHITE });
    }
    speed(place, a, p);
    if let Some(text) = banner {
        // (over the land: the panel stays free)
        let left = if a.shared.bare { 0 } else { (place.ui.panel_width() / place.ui.scale().max(1)) as i32 };
        strip(p, text, free.max(height / 5), left.min(width / 2), width, Font::Title, WHITE);
    }
    let state = match (place.lost, place.waiting) {
        (true, _) => Some(Word::LostDevice),
        (_, true) => Some(Word::PressToPlay),
        _ => None,
    };
    if let Some(word) = state {
        let (name, word) = (&place.me.seat.name, word.get(language));
        let text = if name.is_empty() { word.to_string() } else { format!("{name}: {word}") };
        strip(p, &text, height / 2, 0, width, Font::Title, WHITE);
    }
}

/// The time that is left is in the lower right corner.
pub fn has_clock(shared: &Shared) -> bool {
    shared.client.left.is_some()
}

/// The numbers at the small map are there: the speed is one of them.
fn has_numbers(place: &Place, a: Around) -> bool {
    !place.me.own.no_numbers && !a.shared.client.numbers.is_empty()
}

/// How fast the match runs, beside the clock.
fn speed(place: &Place, a: Around, p: &mut Painter) {
    if has_numbers(place, a) {
        return;
    }
    let Some((wanted, reached)) = a.shared.mode.told.filter(|_| has_clock(a.shared)) else { return };
    let text = wusel_input::speed::said(wanted, reached);
    let ((width, height), size) = (place.ui.size(), p.size);
    let [long, clock] = [text.as_str(), "00:00:00"].map(|t| p.look.width(Font::Text, size, t));
    let line = p.look.height(Font::Text, size);
    let at = rect(width - 8 - clock - 10 - long, height - line - 6, long, line);
    // (as the clock itself: not half behind a window)
    if place.ui.shown(&place.me.answers(a.shared, a.state)).window.is_none_or(|w| !w.inset(-3).overlaps(at)) {
        p.text(Font::Text, &text, at.x, at.y, Align::Left, WHITE);
    }
}

/// A thin line around one of several views.
pub fn frame(place: &Place, p: &mut Painter) {
    let (w, h) = place.ui.size();
    for side in [rect(0, 0, w, 1), rect(0, h - 1, w, 1), rect(0, 0, 1, h), rect(w - 1, 0, 1, h)] {
        p.fill(side, [0, 0, 0, 200]);
    }
}

/// Height of the button pictures in the interface's pixels.
const BUTTON: i32 = 14;

/// The buttons that do something now, in the lower corners.
pub fn hints(place: &Place, a: Around, input: &Input, p: &mut Painter) {
    let Hints::Pad(kind) = place.hints else { return };
    if !a.shared.options.button_hints || place.waiting {
        return;
    }
    let menu = place.contexts(a.shared).first() == Some(&Context::Menu);
    let selected = !place.me.selection.movables().is_empty();
    let bar = a.shared.keys.action(crate::keys::Own::Bar);
    let list: Vec<(Context, Do, Word)> = if menu {
        vec![
            (Context::Menu, Do::Confirm, Word::Choose),
            (Context::Menu, Do::Back, Word::Back),
            (Context::Menu, Do::NextTab, Word::Pages),
        ]
    } else if place.ring.as_ref().is_some_and(|r| r.is_shown(a.shared.clock)) {
        vec![(Context::Radial, Do::Cancel, Word::Back)]
    } else if place.ui.mode().is_some() {
        vec![(Context::Match, Do::Select, Word::Place), (Context::Match, Do::Cancel, Word::Back)]
    } else {
        let mut list = vec![(Context::Match, Do::Select, Word::Choose)];
        list.push(match selected {
            true => (Context::Match, Do::Order, Word::Send),
            false => (Context::Match, Do::SelectSoldiers, Word::Soldiers),
        });
        list.extend([(Context::Match, Do::BuildMenu, Word::Build), (Context::Match, bar, Word::Panel)]);
        list
    };
    let shown = place.ui.shown(&place.me.answers(a.shared, a.state));
    let mut taken: Vec<Rect> = shown.items.iter().map(|i| i.at).collect();
    taken.extend(shown.window);
    let (width, height) = place.ui.size();
    let scale = place.ui.scale();
    // The time that is left is in the lower right corner, without the panel also other numbers.
    let has_numbers = place.ui.is_small() && has_numbers(place, a);
    let clock = if has_numbers || has_clock(a.shared) { p.look.height(Font::Text, p.size) + 6 } else { 0 };
    for (i, (context, action, word)) in list.into_iter().enumerate() {
        let Some(chord) = input.hint(place.number, context, action) else { continue };
        let image = button(a, chord, kind, BUTTON as u32 * scale, input.devices.labels());
        let (w, h) = (image.width as i32 / scale as i32, image.height as i32 / scale as i32);
        let text = word.get(a.shared.options.language);
        let whole = w + 4 + p.look.width(Font::Text, p.size, text);
        // Two at the left, two at the right.
        let y = height - 4 - (BUTTON + 3) * (2 - i as i32 % 2);
        let (x, y) = if i < 2 { (6, y) } else { (width - whole - 6, y - clock) };
        let area = rect(x - 3, y - 1, whole + 6, h + 2);
        if taken.iter().any(|w| w.overlaps(area)) {
            continue;
        }
        p.fill(area, [0, 0, 0, 110]);
        p.picture(image, rect(x, y, w, h));
        let below = (h - p.look.height(Font::Text, p.size)) / 2;
        p.text(Font::Text, text, x + w + 4, y + below, Align::Left, WHITE);
    }
}

/// The picture of a chord, drawn once.
fn button(a: Around, chord: Chord, kind: PadKind, height: u32, labels: &Labels) -> Arc<Picture> {
    let mut known = a.shared.buttons.borrow_mut();
    let make = || {
        let icons = icon::icons(&chord, labels, &|_| None);
        let row = icon::render_row(&icons, kind, height, Theme::Dark);
        Arc::new(Picture { width: row.w, height: row.h, offset_x: 0, offset_y: 0, rgba: row.rgba })
    };
    known.entry((chord, Some(kind), height)).or_insert_with(make).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a large ring and on one that is smaller than its buttons, in the middle and in a corner.
    #[test]
    fn the_buttons_of_the_ring_have_room() {
        let free = rect(200, 0, 600, 400);
        for reach in [20.0_f32, 45.0, 110.0] {
            let sides: Vec<_> = (0..5)
                .map(|n| (n as f32 / 5.0 * std::f32::consts::TAU).sin_cos())
                .map(|(x, y)| ((x * reach).round() as i32, (-y * reach).round() as i32))
                .collect();
            for middle in [(500, 200), (205, 3), (799, 399)] {
                let all = around(middle, (140, 33), free, &sides);
                assert_eq!(all.len(), 5);
                for (i, r) in all.iter().enumerate() {
                    assert!(free.holds(*r), "{reach} {middle:?}: {r:?}");
                    assert!(all[..i].iter().all(|o| !o.overlaps(*r)), "{reach} {middle:?}: {all:?}");
                }
                // each on its own side
                let x = |n: usize| all[n].center().0;
                assert!(x(1) > x(0) && x(2) > x(0) && x(3) < x(0) && x(4) < x(0));
                assert!(all[0].y < all[1].y && all[1].y < all[2].y);
            }
        }
    }
}
