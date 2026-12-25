// SPDX-License-Identifier: GPL-3.0-or-later

//! What is written over the map and the pages: pictures of buttons, the state
//! of a seat. Chat and messages belong to the interface.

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
use wusel_ui_s3::game::Color;
use wusel_ui_s3::geom::{Rect, rect};
use wusel_ui_s3::look::Font;
use wusel_ui_s3::paint::{Align, Painter, WHITE};

const WARNING: Color = [255, 208, 80];

/// Text on a dark strip in the middle.
fn strip(p: &mut Painter, text: &str, y: i32, width: i32, font: Font, color: Color) -> i32 {
    let (look, high) = (p.look, p.look.height(font, p.size));
    let mut at = y;
    for line in look.wrap(font, p.size, text, width * 9 / 10) {
        let w = look.width(font, p.size, &line);
        p.fill(rect((width - w) / 2 - 6, at - 2, w + 12, high + 4), [0, 0, 0, 150]);
        p.text(font, &line, width / 2, at, Align::Center, color);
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
    let heights = eyes.scene.land.heights();
    let high = p.look.height(Font::Text, p.size);
    for b in a.state.buildings.iter().filter(|b| b.kind.is_military() && eyes.sees(b.pos)) {
        let (x, y) = b.pos.xy();
        let [x, y] = place.me.eye.to_view(heights.place(x, y)).map(|v| (v / scale) as i32);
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

/// The client's banner and the state of the seat. Above everything.
pub fn texts(place: &Place, a: Around, banner: Option<&str>, sign: Option<&(String, bool)>, p: &mut Painter) {
    let (width, height) = place.ui.size();
    let language = a.shared.options.language;
    if let Some((text, warns)) = sign {
        strip(p, text, 4, width, Font::Text, if *warns { WARNING } else { WHITE });
    }
    speed(place, a, p);
    if let Some(text) = banner {
        strip(p, text, height / 5, width, Font::Title, WHITE);
    }
    let state = match (place.lost, place.waiting) {
        (true, _) => Some(Word::LostDevice),
        (_, true) => Some(Word::PressToPlay),
        _ => None,
    };
    if let Some(word) = state {
        let (name, word) = (&place.me.seat.name, word.get(language));
        let text = if name.is_empty() { word.to_string() } else { format!("{name}: {word}") };
        strip(p, &text, height / 2, width, Font::Title, WHITE);
    }
}

/// The clock is in the lower right corner.
pub fn has_clock(shared: &Shared) -> bool {
    shared.options.ui.clock && shared.client.counters.is_none() || shared.client.left.is_some()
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
