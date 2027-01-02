// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What is written over the world and the windows: names of buildings,
//! messages, chat, pictures of buttons.

use crate::names;
use crate::seat::{Around, Place};
use crate::solid::Seen;
use crate::words::Word;
use std::sync::Arc;
use wusel_formats_s2::Image;
use wusel_input::action::{Action as Do, Context};
use wusel_input::chord::Chord;
use wusel_input::hints::Hints;
use wusel_input::icon::{self, Theme};
use wusel_input::input::Input;
use wusel_input::key::Labels;
use wusel_input::kind::PadKind;
use wusel_players::fingers::Key;
use wusel_s2::buildings::What;
use wusel_s2::data::BuildingType;
use wusel_s2::geometry::Pt;
use wusel_s2::object::Kind;
use wusel_ui_s2::geom::{Rect, rect};
use wusel_ui_s2::look::{Font, Pic};
use wusel_ui_s2::paint::{Align, Draw, GREY, Painter, RED, WHITE, YELLOW, ink};
use wusel_view_s2::scene::Fog;

/// Names and productivity of the player's buildings, below the windows.
pub fn buildings(place: &Place, a: Around, seen: &Seen, p: &mut Painter) {
    let Some(player) = place.seat.player.filter(|_| place.names || place.productivity) else { return };
    let (state, look) = (a.state, a.shared.look.clone());
    let language = a.shared.options.language;
    let land = place.land(a.shared);
    // (with the cheats of the original also those of others)
    let all = a.shared.cheats_of(Some(player)).on;
    let shown = |p: u8, x, y| p == player || all && land.fog[land.index(x, y)] == Fog::Visible;
    // The original tells of a site only that it is one.
    let vanilla = !place.ui.options.percentages;
    let scale = place.ui.scale() as f32;
    for here in seen.all() {
        let (nx, ny) = here.node;
        let object = state.object_at(Pt::new(nx, ny)).and_then(|id| Some((id, state.obj(id)?)));
        let Some((id, object)) = object else { continue };
        let (typ, line) = match &object.kind {
            Kind::Site(s) if shown(s.node.player, nx, ny) && vanilla => {
                (s.typ, Some((Word::Site.get(language).to_string(), YELLOW)))
            }
            Kind::Site(s) if shown(s.node.player, nx, ny) => (s.typ, Some((site(state, s), GREY))),
            Kind::Building(b) if shown(b.node.player, nx, ny) => {
                let line = match &b.what {
                    What::Military(m) => {
                        let n = m.troops.len();
                        let word = if n == 1 { Word::Soldier } else { Word::Soldiers };
                        let text = format!("({n} {})", word.get(language));
                        Some((text, if n == 0 { RED } else { YELLOW }))
                    }
                    What::Usual(_) if matches!(b.typ, BuildingType::Catapult | BuildingType::LookoutTower) => None,
                    What::Usual(_) if vanilla && b.typ == BuildingType::Forester => None,
                    What::Usual(_) => state.building_look(id).map(|look| {
                        let percent = look.productivity.unwrap_or(0);
                        if !look.staffed {
                            (Word::Empty.get(language).to_string(), GREY)
                        } else if look.stopped {
                            (Word::Stopped.get(language).to_string(), RED)
                        } else {
                            (format!("({percent}%)"), effort(percent))
                        }
                    }),
                    What::Warehouse(_) => None,
                };
                (b.typ, line)
            }
            _ => continue,
        };
        for (at, zoom) in seen.spots(here) {
            let [x, y] = at.map(|v| (v / scale) as i32);
            // Above the house, as in the original.
            let mut y = y - (24.0 * zoom / scale) as i32;
            if place.names {
                let grey = matches!(object.kind, Kind::Site(_)) && !vanilla;
                let color = if grey { GREY } else { YELLOW };
                p.text(Font::Small, look.texts.building(names::building_shown(typ)), x, y, Align::Center, ink(color));
                y += look.height(Font::Small) - 1;
            }
            if let Some((text, color)) = line.as_ref().filter(|_| place.productivity) {
                p.text(Font::Small, text, x, y, Align::Center, ink(*color));
            }
        }
    }
}

/// Everybody's number above their military buildings, headquarters and harbours, as far as they
/// can be seen: colours alone do not tell many players apart.
pub fn numbers(place: &Place, a: Around, seen: &Seen, p: &mut Painter) {
    /// Smaller than that there would be too many of them.
    const LEAST: f32 = 0.4;
    if !a.shared.numbers() || place.eye.zoom < LEAST {
        return;
    }
    let (state, land) = (a.state, place.land(a.shared));
    let scale = place.ui.scale() as f32;
    let high = p.look.height(Font::Small);
    for here in seen.all() {
        let (nx, ny) = here.node;
        if land.fog[land.index(nx, ny)] != Fog::Visible {
            continue;
        }
        let object = state.object_at(Pt::new(nx, ny)).and_then(|id| state.obj(id));
        let Some(Kind::Building(b)) = object.map(|o| &o.kind) else { continue };
        if !matches!(b.what, What::Military(_)) && !matches!(b.typ, BuildingType::Headquarters | BuildingType::HarborBuilding) {
            continue;
        }
        let Some(who) = a.shared.who.get(usize::from(b.node.player)) else { continue };
        for (at, zoom) in seen.spots(here) {
            if zoom < LEAST * place.near as f32 {
                continue;
            }
            let [x, y] = at.map(|v| (v / scale) as i32);
            // beside the door, below the names
            let (text, y) = ((u32::from(b.node.player) + 1).to_string(), y + (6.0 * zoom / scale) as i32);
            let wide = p.look.width(Font::Small, &text) + 6;
            let ([r, g, b], ink_of) = (who.color, wusel_players::color::ink(who.color));
            p.fill(rect(x - wide / 2 - 1, y - 1, wide + 2, high + 2), [0, 0, 0, 200]);
            p.fill(rect(x - wide / 2, y, wide, high), [r, g, b, 255]);
            p.text(Font::Small, &text, x, y, Align::Center, ink(ink_of));
        }
    }
}

/// Colour of a productivity: that of the bars in the windows.
fn effort(percent: u16) -> [u8; 3] {
    match percent {
        50.. => [113, 182, 60],
        20.. => [219, 125, 40],
        _ => [215, 0, 0],
    }
}

fn site(state: &wusel_s2::State, site: &wusel_s2::buildings::Site) -> String {
    let all = site.effort(state.numbers()) as u32;
    format!("({} %)", site.progress as u32 * 100 / all.max(1))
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

/// The time of the match and the other numbers in the upper right corner, and their place.
pub fn corner(place: &Place, a: Around) -> Option<(Rect, String)> {
    let numbers = if place.no_numbers { &a.shared.client.always } else { &a.shared.client.numbers };
    if numbers.is_empty() {
        return None;
    }
    let (look, text) = (&a.shared.look, numbers.join("  "));
    let long = look.width(Font::Small, &text);
    Some((rect(free_right(place) - 6 - long, 4, long, look.height(Font::Small)), text))
}

/// The button for fingers in the upper right corner stays free: things end here.
fn free_right(place: &Place) -> i32 {
    let chat = place.ui.fingers.iter().filter(|b| b.key == Key::Chat).map(|b| b.at[0]).min();
    chat.unwrap_or(place.ui.size().0)
}

/// Where texts at the upper edge of a view may begin: below what reaches down to `below`, in pixels of
/// the window (the bar of the time).
fn free_from(place: &Place, below: f32) -> i32 {
    let into = below - place.area.y as f32;
    if into > 0.0 { (into / place.ui.scale() as f32).ceil() as i32 + 4 } else { 0 }
}

/// Messages, the chat being typed, the state of the seat. Above everything.
pub fn texts(place: &Place, a: Around, banner: Option<&str>, sign: Option<&(String, bool)>, below: f32, p: &mut Painter) {
    let (width, height) = place.ui.size();
    let language = a.shared.options.language;
    let mut top = if place.ui.is_small() { 6 } else { 20 };
    if place.ui.is_small() {
        // (no room beside them)
        let game = a.shared.answers(a.state, place.viewpoint(a.shared));
        top = place.ui.goal_lines(&game).last().map_or(top, |(at, _)| at.bottom() + 2);
    }
    let free = free_from(place, below);
    top = top.max(free);
    let corner = corner(place, a);
    let numbers = corner.as_ref().map(|c| c.0);
    let mut y = top;
    if let Some((text, warns)) = sign {
        y = strip(p, text, free.max(6), width, numbers, Font::Medium, if *warns { YELLOW } else { WHITE }).max(top);
    }
    if let Some(text) = banner {
        y = strip(p, text, y, width, numbers, Font::Medium, WHITE) + 2;
    }
    if a.shared.mode.paused && place.ui.options.busy_pause && banner.is_none() {
        y = strip(p, Word::Paused.get(language), y, width, numbers, Font::Large, WHITE) + 2;
    }
    if a.shared.cheats_of(place.seat.player).on {
        // the exclamation mark of the original
        p.pic(Pic::io(75), free_right(place) - 56, 32);
    }
    if let Some((at, text)) = &corner {
        p.text(Font::Small, text, at.x, at.y, Align::Left, ink(WHITE));
    }
    let high = p.look.height(Font::Medium) + 3;
    for line in &place.lines {
        if a.shared.options.explain_refusals {
            // (on sand nobody could read them)
            y = strip(p, &line.text, y, width, numbers, Font::Medium, WHITE);
            continue;
        }
        let lines = p.look.wrap(Font::Medium, &line.text, width - 40);
        let long = lines.iter().map(|l| p.look.width(Font::Medium, l)).max().unwrap_or(0);
        y = clear_of(numbers, y, width, long);
        for text in lines {
            p.text(Font::Medium, &text, width / 2, y, Align::Center, ink(WHITE));
            y += high;
        }
    }
    let state = match (place.lost, place.waiting) {
        (true, _) => Some(Word::LostDevice),
        (_, true) => Some(Word::PressToPlay),
        _ => None,
    };
    if let Some(word) = state {
        let text = format!("{}: {}", place.seat.name, word.get(language));
        strip(p, &text, height / 2 - high, width, None, Font::Large, WHITE);
    }
    if let Some(typing) = &place.typing {
        let to = if typing.team { Word::TeamChat } else { Word::Chat };
        let area = line(place);
        let y = area.y;
        p.shade(area, 190);
        let to = to.get(language);
        p.text(Font::Medium, to, area.x + 5, y + 4, Align::Left, ink(YELLOW));
        let x = area.x + 10 + p.look.width(Font::Medium, to);
        // The end of a long text is seen.
        let mut text = format!("{}_", typing.text);
        while p.look.width(Font::Medium, &text) > area.right() - x - 5 && !text.is_empty() {
            text.remove(0);
        }
        p.text(Font::Medium, &text, x, y + 4, Align::Left, ink(WHITE));
    }
}

/// Where the line is that somebody writes.
pub fn line(place: &Place) -> Rect {
    let (width, height) = place.ui.size();
    let y = height - if place.ui.is_small() { 48 } else { 64 };
    let w = (width - 40).min(560);
    rect((width - w) / 2, y, w, place.ui.look.height(Font::Medium) + 8)
}

/// The picture at the end of a chapter, as large as the view allows.
pub fn closing(place: &Place, picture: &Arc<Image>, words: &str, p: &mut Painter) {
    let (width, height) = place.ui.size();
    let (w, h) = (picture.width.max(1) as i32, picture.height.max(1) as i32);
    p.fill(rect(0, 0, width, height), [0, 0, 0, 255]);
    let (to_w, to_h) = if width * h <= height * w { (width, width * h / w) } else { (height * w / h, height) };
    let to = rect((width - to_w) / 2, (height - to_h) / 2, to_w, to_h);
    p.out.push(Draw::Picture { image: picture.clone(), to });
    let y = to.y + to.h * 11 / 12 - p.look.height(Font::Large) / 2;
    p.text(Font::Large, words, width / 2, y, Align::Center, ink(YELLOW));
}

/// A thin line around one of several views.
pub fn frame(place: &Place, p: &mut Painter) {
    let (w, h) = place.ui.size();
    for side in [rect(0, 0, w, 1), rect(0, h - 1, w, 1), rect(0, 0, 1, h), rect(w - 1, 0, 1, h)] {
        p.shade(side, 200);
    }
}

/// Height of the button pictures in the interface's pixels.
const BUTTON: i32 = 14;

/// The buttons that do something now, left and right of the bar.
pub fn hints(place: &Place, a: Around, input: &Input, p: &mut Painter) {
    if !a.shared.options.button_hints || place.typing.is_some() || !matches!(place.hints, Hints::Pad(_)) {
        return;
    }
    let menu = place.contexts(a.shared).first() == Some(&Context::Menu);
    let bar = a.shared.keys.action(crate::keys::Own::Bar);
    let quick = a.shared.options.quick_orders;
    let list: Vec<(Context, Do, Word)> = if menu {
        vec![
            (Context::Menu, Do::Confirm, Word::Choose),
            (Context::Menu, Do::Back, Word::Back),
            (Context::Menu, Do::NextTab, Word::Tabs),
        ]
    } else if place.ui.road().is_some() {
        vec![(Context::Match, Do::Select, Word::Choose), (Context::Match, Do::Cancel, Word::Giveup)]
    } else {
        let mut list = vec![(Context::Match, Do::Select, Word::Choose)];
        list.extend(quick.then_some((Context::Match, Do::Order, Word::Road)));
        list.push((Context::Match, bar, Word::Bar));
        list.push((Context::Match, Do::BuildingSites, Word::Aid));
        list
    };
    let game = a.shared.answers(a.state, place.viewpoint(a.shared));
    let windows: Vec<Rect> = place.ui.shown(&game).iter().map(|w| w.at).collect();
    let (width, height) = place.ui.size();
    let scale = place.ui.scale();
    let kind = match place.hints {
        Hints::Pad(kind) => Some(kind),
        _ => None,
    };
    for (i, (context, action, word)) in list.into_iter().enumerate() {
        let Some(chord) = input.hint(place.number, context, action) else { continue };
        let image = button(a, chord, kind, BUTTON as u32 * scale, input.devices.labels());
        let (w, h) = (image.width as i32 / scale as i32, image.height as i32 / scale as i32);
        let text = word.get(a.shared.options.language);
        let whole = w + 4 + p.look.width(Font::Small, text);
        // Two at the left, two at the right.
        let y = height - 4 - (BUTTON + 3) * (2 - i as i32 % 2);
        let x = if i < 2 { 6 } else { width - whole - 6 };
        let area = rect(x - 3, y - 1, whole + 6, h + 2);
        if windows.iter().any(|w| w.overlaps(area)) {
            continue;
        }
        p.shade(area, 110);
        p.picture(image, rect(x, y, w, h));
        let below = (h - p.look.height(Font::Small)) / 2;
        p.text(Font::Small, text, x + w + 4, y + below, Align::Left, ink(WHITE));
    }
}

/// The picture of a chord, drawn once.
fn button(a: Around, chord: Chord, kind: Option<PadKind>, height: u32, labels: &Labels) -> Arc<Image> {
    let mut known = a.shared.buttons.borrow_mut();
    let make = || {
        let icons = icon::icons(&chord, labels, &|_| None);
        let row = icon::render_row(&icons, kind.unwrap_or_default(), height, Theme::Dark);
        Arc::new(Image { width: row.w, height: row.h, origin_x: 0, origin_y: 0, rgba: row.rgba })
    };
    known.entry((chord, kind, height)).or_insert_with(make).clone()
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
