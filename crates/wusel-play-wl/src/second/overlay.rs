// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What is written over the land and the windows of Settlers II: names and status of buildings, numbers,
//! messages, chat, the clock.

use super::seat::Here;
use crate::ask::{Mode, clock};
use crate::overlay::{screen, status};
use crate::seat::{Around, Place};
use wusel_players::fingers::Key;
use wusel_ui_s2::Ui;
use wusel_ui_s2::game::Building;
use wusel_ui_s2::geom::{Rect, rect};
use wusel_ui_s2::look::Font;
use wusel_ui_s2::paint::{Align, Painter, WHITE, YELLOW, ink};
use wusel_view_wl::view;
use wusel_wl::Id;
use wusel_wl::building::Building as House;

/// What the whole window has to show in a seat's view.
#[derive(Clone, Copy)]
pub struct Above<'a> {
    pub banner: Option<&'a str>,
    /// So far down in the window something else reaches in the middle.
    pub below: f32,
    /// One of several views.
    pub framed: bool,
}

/// Everything that stands in view: its place in the interface's own pixels.
fn in_view<'a>(ui: &Ui, place: &Place, a: Around<'a>) -> Vec<(Id, &'a House, [f32; 2])> {
    let camera = place.camera();
    let window = view::window(&camera, place.area.size());
    let scale = ui.scale() as f32;
    let (left, top) = (place.area.x as f32, place.area.y as f32);
    let mut all = Vec::new();
    for y in window.y..window.y + window.rows as i32 {
        for x in window.x..window.x + window.columns as i32 {
            let p = a.land.size.wrap(x, y);
            let Some(id) = a.state.thing_at(p).map(|t| t.0) else { continue };
            let Some(b) = a.state.as_building(id).filter(|b| b.at == p) else { continue };
            let at = screen(place, &camera, a.land.place(x, y));
            all.push((id, b, [(at[0] - left) / scale, (at[1] - top) / scale]));
        }
    }
    all
}

/// Names and status of the player's buildings, below the windows.
pub fn buildings(ui: &Ui, place: &Place, h: Here, p: &mut Painter) {
    if !(place.shown.names || place.shown.status) || place.eye.zoom < 0.5 {
        return;
    }
    let (a, look) = (h.a, p.look);
    let zoom = place.camera().zoom / ui.scale() as f32;
    for (id, b, [x, y]) in in_view(ui, place, a) {
        let owner = a.state.owner(id);
        if place.seat.player.is_some_and(|p| p != owner) {
            continue;
        }
        // Above the house, as in the original.
        let (x, mut y) = (x as i32, (y - 24.0 * zoom) as i32);
        if place.shown.names {
            p.text(Font::Small, look.texts.building(Building::Other(b.meant().0)), x, y, Align::Center, ink(YELLOW));
            y += look.height(Font::Small) - 1;
        }
        if let Some((text, color)) = status(a, id).filter(|_| place.shown.status) {
            p.text(Font::Small, &text, x, y, Align::Center, ink(color));
        }
    }
}

/// Everybody's number below what holds their land, as far as it can be seen: colours alone do not tell
/// many players apart.
pub fn numbers(ui: &Ui, place: &Place, h: Here, p: &mut Painter) {
    let a = h.a;
    if place.eye.zoom < 0.3 || !a.options.numbers.now(a.who.iter().map(|w| w.color)) {
        return;
    }
    let high = p.look.height(Font::Small);
    let zoom = place.camera().zoom / ui.scale() as f32;
    for (id, b, [x, y]) in in_view(ui, place, a) {
        let sees = h.stand.eyes.owner(a.state, b.at).is_some_and(|known| known.1);
        if !sees || a.state.data.buildings[b.kind.index()].conquers() == 0 {
            continue;
        }
        let owner = a.state.owner(id);
        let Some(who) = usize::from(owner).checked_sub(1).and_then(|n| a.who.get(n)) else { continue };
        let (text, x, y) = (owner.to_string(), x as i32, (y + 6.0 * zoom) as i32);
        let wide = p.look.width(Font::Small, &text) + 6;
        let ([r, g, b], ink_of) = (who.color, wusel_players::color::ink(who.color));
        p.fill(rect(x - wide / 2 - 1, y - 1, wide + 2, high + 2), [0, 0, 0, 200]);
        p.fill(rect(x - wide / 2, y, wide, high), [r, g, b, 255]);
        p.text(Font::Small, &text, x, y, Align::Center, ink(ink_of));
    }
}

/// Text on a dark strip in the middle, below what is in the `corner` if there is no room beside it.
fn strip(p: &mut Painter, text: &str, y: i32, width: i32, corner: Option<Rect>, font: Font, color: [u8; 3]) -> i32 {
    let (look, high) = (p.look, p.look.height(font));
    let lines = look.wrap(font, text, width * 9 / 10);
    let long = lines.iter().map(|l| look.width(font, l)).max().unwrap_or(0);
    let mut at = clear_of(corner, y, width, long);
    for line in lines {
        let w = look.width(font, &line);
        p.shade(rect((width - w) / 2 - 6, at - 2, w + 12, high + 4), 150);
        p.text(font, &line, width / 2, at, Align::Center, ink(color));
        at += high + 4;
    }
    at
}

/// Where a text in the middle begins that is so long and should stand at `y`: below the numbers in the
/// corner if it would touch them.
fn clear_of(corner: Option<Rect>, y: i32, width: i32, long: i32) -> i32 {
    // (the strip is a little larger than its letters)
    let touches = |c: &Rect| (width + long) / 2 + 12 > c.x && y - 2 < c.bottom();
    corner.filter(touches).map_or(y, |c| c.bottom() + 3)
}

/// The time of the match, its speed and the other numbers in the upper right corner, and their place.
pub fn corner(ui: &Ui, place: &Place, a: Around) -> (Rect, String) {
    let mut all = match a.mode {
        m if m.paused => vec![a.texts.get("PAUSE")],
        Mode { ahead: Some(minutes), .. } => vec![format!("+{minutes}:00")],
        m if (m.speed - 1.0).abs() > 0.01 => vec![wusel_input::speed::said(m.speed, m.reached)],
        _ => Vec::new(),
    };
    if !place.no_numbers {
        all.extend(a.client.numbers.iter().cloned());
    }
    all.push(clock(a.state.time));
    let text = all.join("  ");
    let long = ui.look.width(Font::Small, &text);
    (rect(free_right(ui) - 6 - long, 4, long, ui.look.height(Font::Small)), text)
}

/// The button for fingers in the upper right corner stays free: things end here.
fn free_right(ui: &Ui) -> i32 {
    ui.fingers.iter().filter(|b| b.key == Key::Chat).map(|b| b.at[0]).min().unwrap_or(ui.size().0)
}

/// Where texts at the upper edge of a view may begin: below what reaches down to `below`, in pixels of
/// the window.
fn free_from(ui: &Ui, place: &Place, below: f32) -> i32 {
    let into = below - place.area.y as f32;
    if into > 0.0 { (into / ui.scale() as f32).ceil() as i32 + 4 } else { 0 }
}

/// Messages, the chat being typed, the state of the seat. Above everything. `goal`: so far down reach the
/// lines of the goal in a small view.
pub fn texts(ui: &Ui, place: &Place, a: Around, corner: (Rect, String), goal: Option<i32>, above: Above, p: &mut Painter) {
    let (width, height) = ui.size();
    let top = goal.unwrap_or(if ui.is_small() { 6 } else { 20 });
    let numbers = Some(corner.0);
    let mut y = top.max(free_from(ui, place, above.below));
    if let Some(text) = above.banner {
        y = strip(p, text, y, width, numbers, Font::Medium, WHITE) + 2;
    } else if a.mode.paused && ui.options.busy_pause {
        y = strip(p, &a.texts.get("PAUSE"), y, width, numbers, Font::Large, WHITE) + 2;
    }
    p.text(Font::Small, &corner.1, corner.0.x, corner.0.y, Align::Left, ink(WHITE));
    for line in &place.lines {
        y = strip(p, &line.text, y, width, numbers, Font::Medium, WHITE);
    }
    if place.lost || place.waiting {
        let high = p.look.height(Font::Medium) + 3;
        strip(p, &place.seat.name, height / 2 - high, width, None, Font::Large, WHITE);
    }
    if let Some(typing) = &place.typing {
        let (area, name) = (line(ui), format!("{}:", place.seat.name));
        p.shade(area, 190);
        p.text(Font::Medium, &name, area.x + 5, area.y + 4, Align::Left, ink(YELLOW));
        let x = area.x + 10 + p.look.width(Font::Medium, &name);
        // The end of a long text is seen.
        let mut text = format!("{}_", typing.text);
        while p.look.width(Font::Medium, &text) > area.right() - x - 5 && !text.is_empty() {
            text.remove(0);
        }
        p.text(Font::Medium, &text, x, area.y + 4, Align::Left, ink(WHITE));
    }
}

/// Where the line is that somebody writes.
pub fn line(ui: &Ui) -> Rect {
    let (width, height) = ui.size();
    let y = height - if ui.is_small() { 48 } else { 64 };
    let w = (width - 40).min(560);
    rect((width - w) / 2, y, w, ui.look.height(Font::Medium) + 8)
}

/// A thin line around one of several views.
pub fn frame(ui: &Ui, p: &mut Painter) {
    let (w, h) = ui.size();
    for side in [rect(0, 0, w, 1), rect(0, h - 1, w, 1), rect(0, 0, 1, h), rect(w - 1, 0, 1, h)] {
        p.shade(side, 200);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A short message stays where it is, a long one goes below the numbers, and the next one below that.
    #[test]
    fn no_message_over_the_clock() {
        let corner = Some(rect(520, 4, 114, 9));
        assert_eq!(clear_of(corner, 6, 640, 200), 6);
        assert_eq!(clear_of(corner, 6, 640, 400), 16);
        assert_eq!(clear_of(corner, 20, 640, 400), 20);
        assert_eq!(clear_of(None, 6, 640, 600), 6);
    }
}
