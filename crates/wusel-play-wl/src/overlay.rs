// SPDX-License-Identifier: GPL-3.0-or-later

//! What is written over the land: names and status of buildings, messages,
//! the clock.

use crate::art::{Art, Pen, Rgb};
use crate::ask::{Mode, clock, fill};
use crate::node::{HIGH, LOW, MEDIUM};
use crate::seat::{Around, Place};
use crate::solid::Seen;
use wusel_input::entry;
use wusel_s2::geometry::Pt;
use wusel_view_wl::view;
use wusel_wl::Id;
use wusel_wl::building::{Building, Use};
use wusel_wl::site::{BUILD, TAKE_APART};

const PALE: Rgb = [255, 250, 170];

/// How a building does, as it is written over it.
pub fn status(a: Around, id: Id) -> Option<(String, Rgb)> {
    let state = a.state;
    let b = state.as_building(id)?;
    let texts = &state.tribe(state.owner(id)).texts;
    let percent = |part: u32, words: &str| (fill(&a.texts.get(words), &[&(part * 100 / 65_536).to_string()]), PALE);
    Some(match &b.part {
        Use::Construction(s) => percent(s.progress(state.time, BUILD), "%u%% built"),
        Use::Dismantling(s) => percent(s.progress(state.time, TAKE_APART), "%u%% dismantled"),
        Use::Production(p) | Use::Training(p, _) => {
            let (mut coming, mut vacant) = (0, 0);
            for p in p.positions.iter().filter(|p| p.worker.is_none()) {
                let on_the_way = p.request.and_then(|r| state.request(r)).is_some_and(|r| !r.transfers.is_empty());
                *(if on_the_way { &mut coming } else { &mut vacant }) += 1;
            }
            match (coming, vacant) {
                (_, 1) => (texts.worker_missing.clone(), LOW),
                (_, 2..) => (texts.workers_missing.clone(), LOW),
                (1, _) => (texts.worker_coming.clone(), LOW),
                (2.., _) => (texts.workers_coming.clone(), LOW),
                _ if p.stopped => (a.texts.get("(stopped)"), MEDIUM),
                _ => {
                    let n = p.productivity();
                    (format!("{n}%"), if n > 66 { HIGH } else if n > 33 { MEDIUM } else { LOW })
                }
            }
        }
        Use::Military(m) => {
            let there = state.present_soldiers(id).len() as u32;
            let all = state.stationed_soldiers(id).len() as u32;
            let missing = m.capacity.saturating_sub(all);
            let form = match (all > there, missing > 0) {
                (false, true) => 0,
                (false, false) => 1,
                (true, true) => 2,
                (true, false) => 3,
            };
            let words = &texts.soldiers[form];
            let words = &words[usize::from(there != 1)];
            let (there, away, missing) = (there.to_string(), (all - there.min(all)).to_string(), missing.to_string());
            let values: [&str; 3] = if form == 0 { [&there, &missing, ""] } else { [&there, &away, &missing] };
            let color = if all == 0 { LOW } else if missing == "0" { HIGH } else { MEDIUM };
            (fill(words, &values), color)
        }
        Use::Warehouse(_) | Use::Market(_) => return None,
    })
}

/// A building in view.
pub(crate) struct Stands<'a> {
    pub id: Id,
    pub building: &'a Building,
    /// Where it stands, in pixels of the window.
    pub at: [f32; 2],
    /// Pixels there for one of the land.
    pub zoom: f32,
}

/// Every building in a seat's view.
pub(crate) fn in_view<'a>(place: &Place, a: Around<'a>) -> Vec<Stands<'a>> {
    let there = |p: Pt| {
        let id = a.state.thing_at(p)?.0;
        Some((id, a.state.as_building(id).filter(|b| b.at == p)?))
    };
    let mut all = Vec::new();
    if let Some(played) = a.solid {
        let seen = Seen::new(place, a.land, played);
        for p in seen.nodes(a.land) {
            let Some((id, building)) = there(p) else { continue };
            let spots = seen.spots(p).map(|(at, zoom)| (in_window(place, at), zoom));
            all.extend(spots.map(|(at, zoom)| Stands { id, building, at, zoom }));
        }
        return all;
    }
    let camera = place.camera();
    let window = view::window(&camera, place.area.size());
    for y in window.y..window.y + window.rows as i32 {
        for x in window.x..window.x + window.columns as i32 {
            let Some((id, building)) = there(a.land.size.wrap(x, y)) else { continue };
            all.push(Stands { id, building, at: screen(place, &camera, a.land.place(x, y)), zoom: camera.zoom });
        }
    }
    all
}

/// From a seat's view to the window.
pub(crate) fn in_window(place: &Place, at: [f32; 2]) -> [f32; 2] {
    [at[0] + place.area.x as f32, at[1] + place.area.y as f32]
}

/// Is the land too small for words about what stands on it? `least`: the smallest size at which it is not.
pub(crate) fn is_far(place: &Place, a: Around, least: f32) -> bool {
    place.eye.zoom < least && !place.walks(a)
}

/// Names and status of the buildings in view.
pub fn buildings(place: &Place, a: Around, pen: &mut Pen) {
    if !(place.shown.names || place.shown.status) || is_far(place, a, 0.5) {
        return;
    }
    for Stands { id, building, at, zoom } in in_view(place, a) {
        let owner = a.state.owner(id);
        if !place.seat.player.is_none_or(|x| x == owner) {
            continue;
        }
        let height = 48.0 * zoom;
        let px = 12.0 * place.k;
        let line = Art::line_height(px);
        let mut center = |text: &str, y: f32, bold: bool, color: Rgb| {
            let width = pen.art.width(text, px, bold);
            pen.text(text, [(at[0] - width / 2.0).round(), y.round()], px, bold, color, true);
        };
        let top = at[1] - height;
        if place.shown.names {
            center(&a.state.data.buildings[building.meant().index()].object.descname, top - line, true, PALE);
        }
        if place.shown.status && let Some((text, color)) = status(a, id) {
            center(&text, top, false, color);
        }
    }
}

/// Everybody's number below what holds their land, as far as it can be seen: colours alone do
/// not tell many players apart.
pub fn numbers(place: &Place, a: Around, sees: impl Fn(Pt) -> bool, pen: &mut Pen) {
    if is_far(place, a, 0.3) || !a.options.numbers.now(a.who.iter().map(|w| w.color)) {
        return;
    }
    let px = 12.0 * place.k;
    let high = Art::line_height(px);
    for Stands { id, building, at, zoom } in in_view(place, a) {
        if !sees(building.at) || a.state.data.buildings[building.kind.index()].conquers() == 0 {
            continue;
        }
        let owner = a.state.owner(id);
        let Some(who) = usize::from(owner).checked_sub(1).and_then(|n| a.who.get(n)) else { continue };
        let [x, y] = at.map(f32::round);
        let (text, y) = (owner.to_string(), y + (8.0 * zoom).round());
        let wide = (pen.art.width(&text, px, true) + 6.0 * place.k).round();
        let left = (x - wide / 2.0).round();
        let ([r, g, b], edge) = (who.color, place.k.round().max(1.0));
        pen.fill([left - edge, y - edge, wide + 2.0 * edge, high + 2.0 * edge], [0, 0, 0, 200]);
        pen.fill([left, y, wide, high], [r, g, b, 255]);
        pen.text(&text, [left + 3.0 * place.k, y], px, true, wusel_players::color::ink(who.color), false);
    }
}

/// Pixels of the window where a place of the land is.
pub fn screen(place: &Place, camera: &wusel_gpu::Camera, at: [f32; 2]) -> [f32; 2] {
    // (as the land is drawn)
    let camera = camera.on_pixels(place.area.size());
    let half = [place.area.w as f32 / 2.0, place.area.h as f32 / 2.0];
    let origin = [place.area.x as f32, place.area.y as f32];
    [0, 1].map(|i| (at[i] - camera.center[i]) * camera.zoom + half[i] + origin[i])
}

/// The clock, lines of text, what somebody types. `below`: so far down in the window something else
/// reaches in the middle.
pub fn texts(place: &Place, a: Around, banner: Option<&str>, below: f32, pen: &mut Pen) {
    let k = place.k;
    let px = 13.0 * k;
    let line = Art::line_height(px);
    let area = place.area;
    let (left, top, w, h) = (area.x as f32, area.y as f32, area.w as f32, area.h as f32);
    let mut numbers = vec![clock(a.state.time)];
    if !place.no_numbers {
        numbers.extend(a.client.numbers.iter().cloned());
    }
    pen.text(&numbers.join("   "), [left + 6.0 * k, top + 4.0 * k], px, true, PALE, true);
    let speed = match a.mode {
        m if m.paused => Some(a.texts.get("PAUSE")),
        Mode { ahead: Some(minutes), .. } => Some(format!("+{minutes}:00")),
        m if (m.speed - 1.0).abs() > 0.01 => Some(wusel_input::speed::said(m.speed, m.reached)),
        _ => None,
    };
    if let Some(text) = speed {
        let width = pen.art.width(&text, px, true);
        pen.text(&text, [left + w - width - 6.0 * k, top + 4.0 * k], px, true, PALE, true);
    }
    // the goals of the match, below the speed
    let small = 12.0 * k;
    let high = Art::line_height(small);
    let mut down = top + 4.0 * k + line;
    for text in a.client.goal(place.seat.player) {
        for l in pen.art.lines(text, small, false, w * 0.4) {
            let width = pen.art.width(&l, small, false);
            pen.text(&l, [(left + w - width - 6.0 * k).round(), down.round()], small, false, [255; 3], true);
            down += high;
        }
    }
    let mut y = (top + h * 0.12).max(below + 4.0 * k);
    let mut say = |pen: &mut Pen, text: &str, color: Rgb| {
        for l in pen.art.lines(text, px, true, w * 0.8) {
            let width = pen.art.width(&l, px, true);
            let x = (left + (w - width) / 2.0).round();
            pen.fill([x - 6.0 * k, y - 1.0, width + 12.0 * k, line], [0, 0, 0, 110]);
            pen.text(&l, [x, y.round()], px, true, color, true);
            y += line;
        }
    };
    if let Some(text) = banner {
        say(pen, text, [255; 3]);
    }
    if place.waiting || place.lost {
        say(pen, &place.seat.name, [255; 3]);
    }
    for l in &place.lines {
        say(pen, &l.text, PALE);
    }
    if let Some(typing) = place.typing.as_ref().filter(|t| t.name.is_none() || place.touch || entry::SYSTEM) {
        // (a phone's keyboard covers the lower half)
        let y = if place.touch || entry::SYSTEM { y + 4.0 * k } else { top + h - 90.0 * k };
        let text = format!("{}: {}|", place.seat.name, typing.text);
        pen.fill([left + 6.0 * k, y, w * 0.6, line + 4.0 * k], [0, 0, 0, 160]);
        pen.text(&text, [left + 10.0 * k, y + 2.0 * k], px, false, [255; 3], false);
    }
}
