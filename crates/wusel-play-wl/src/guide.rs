// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Campaigns and tutorials: what their script gets to know about its player's
//! window, and what it does there — it opens lists, moves the pointer, presses
//! buttons — see [`wusel_wl::script::screen`].

use crate::act::{Act, Switch, Topic};
use crate::ask::Mode;
use crate::node::{Frame, Kind, Placed};
use crate::out::Out;
use crate::pages;
use crate::seat::{Around, Place};
use crate::window::Seen;
use std::collections::VecDeque;
use wusel_wl::script::Script;
use wusel_wl::script::screen::{Pane, Screen, TRAVEL_MS, Wish};
use wusel_wl::{Id, Order, State};

/// Seconds between two orders that say where the player looks.
const PAUSE: f64 = 0.25;
/// Seconds that a button is waited for.
const PATIENCE: f64 = 2.0;

#[derive(Clone, Copy, Debug)]
struct Travel {
    from: [f32; 2],
    to: [f32; 2],
    begun: f64,
}

impl Travel {
    /// Where it is now, and whether it has arrived.
    fn now(&self, clock: f64) -> ([f32; 2], bool) {
        let t = ((clock - self.begun) * 1000.0 / f64::from(TRAVEL_MS)).clamp(0.0, 1.0) as f32;
        let k = t * t * (3.0 - 2.0 * t);
        ([0, 1].map(|i| self.from[i] + (self.to[i] - self.from[i]) * k), t >= 1.0)
    }
}

/// What a seat remembers for the script.
#[derive(Default)]
pub struct Guide {
    told: Option<Screen>,
    told_at: f64,
    /// The part of the story that was opened last, and whether the time was stopped for it.
    tale: u32,
    stopped: bool,
    view: Option<Travel>,
    pointer: Option<Travel>,
    /// What is still to do, and until when it is tried.
    wishes: VecDeque<(Wish, f64)>,
    /// Which line of an open list is lit.
    lit: Option<(Topic, usize)>,
}

/// As scripts call it.
pub fn name_of(topic: &Topic) -> String {
    match topic {
        Topic::Place(_) | Topic::RoadPlace { .. } => "field_action",
        Topic::Building(id) => return format!("building_window_{}", serial(*id)),
        Topic::Economy(_) => "economy_options",
        Topic::MapMenu => "dropdown_menu_mapview",
        Topic::ShowMenu => "dropdown_menu_showhide",
        Topic::SpeedMenu => "dropdown_menu_gamespeed",
        Topic::StatisticsMenu => "dropdown_menu_statistics",
        Topic::MainMenu => "dropdown_menu_main",
        Topic::SmallMap => "minimap",
        Topic::Messages => "messages",
        Topic::Objectives => "objectives",
        Topic::Players => "diplomacy",
        Topic::Stock => "stock_menu",
        Topic::WareStatistics => "ware_statistics",
        Topic::BuildingStatistics => "building_statistics",
        Topic::SoldierStatistics => "soldier_statistics",
        Topic::Statistics => "general_statistics",
        Topic::Ships => "seafaring_statistics",
        // (the list hangs on the button that scripts know as the way to the encyclopedia)
        Topic::Encyclopedia | Topic::HelpMenu => "encyclopedia",
        Topic::Ship(id) => return format!("shipwindow_{}", serial(*id)),
        Topic::Attack(_) => "attack_window",
        Topic::Luggage(_) | Topic::Sure(_) | Topic::World(_) | Topic::Story(_) | Topic::Extend(_) | Topic::Asked => "",
    }
    .into()
}

/// The number that scripts get for a thing.
fn serial(id: Id) -> u32 {
    id.number
}

fn menu_of(name: &str) -> Option<Topic> {
    [Topic::MapMenu, Topic::ShowMenu, Topic::SpeedMenu, Topic::StatisticsMenu, Topic::MainMenu].into_iter().find(|t| name_of(t) == name)
}

fn is_tab(i: &&Placed) -> bool {
    matches!(i.kind, Kind::Tab { .. })
}

/// The scenario's script, if it is about this seat.
fn script<'a>(state: &'a State, place: &Place, mode: Mode) -> Option<&'a Script> {
    let script = state.script.as_deref()?;
    (script.player > 0 && place.seat.player == Some(script.player) && !mode.watches).then_some(script)
}

/// The script shows something and nobody may disturb it.
pub fn is_busy(state: &State, place: &Place, mode: Mode) -> bool {
    script(state, place, mode).is_some_and(|s| s.hands_off)
}

/// The part of the story that everything waits for, by its window.
pub fn waits(place: &Place, state: &State) -> Option<u32> {
    let tale = state.script.as_ref()?.tale.as_ref().filter(|t| !t.beside)?;
    place.windows.iter().find(|w| w.topic == Topic::Story(tale.number)).map(|w| w.id)
}

fn panes(place: &Place) -> Vec<Pane> {
    let all = place.windows.iter().filter_map(|w| {
        let name = name_of(&w.topic);
        let items = place.seen.iter().find(|s| s.id == w.id).map(|s| &s.items[..]).unwrap_or_default();
        let tabs: Vec<&Placed> = items.iter().filter(is_tab).collect();
        let open = tabs.iter().position(|t| matches!(t.kind, Kind::Tab { on: true, .. })).unwrap_or(0) as u32;
        let tabs = tabs.into_iter().map(|t| t.name.clone().unwrap_or_default()).collect();
        (!name.is_empty()).then_some(Pane { name, tabs, tab: open })
    });
    all.collect()
}

fn screen(place: &Place, a: Around, script: &Script, travels: bool) -> Screen {
    let zoom = place.eye.zoom.max(0.01);
    let [width, height] = place.room();
    let messages = a.state.players.get(usize::from(script.player)).map(|p| &p.messages[..]).unwrap_or_default();
    let archived = (0u32..).zip(messages).filter(|(_, m)| place.read.archived.contains(&pages::key(m))).map(|m| m.0).collect();
    // (on its way the script knows best where it will be)
    let middle = if travels { [script.screen.x, script.screen.y] } else { place.eye.center.map(|v| v.round() as i32) };
    Screen {
        width: width as u32,
        height: height as u32,
        x: middle[0],
        y: middle[1],
        across: (width / zoom) as u32,
        down: (height / zoom) as u32,
        road: place.road.is_some(),
        places: place.shown.places,
        names: place.shown.names,
        status: place.shown.status,
        speed: (a.mode.speed * 1000.0) as u32,
        panes: panes(place),
        archived,
    }
}

/// With every picture, after the windows have been laid out.
pub fn guide(place: &mut Place, a: Around, first: bool) {
    let Some(script) = script(a.state, place, a.mode) else { return };
    story(place, a, script);
    travel(place, a.clock);
    if place.guide.view.is_none() && place.guide.pointer.is_none() {
        fulfil(place, a);
    }
    if !(first && script.campaign) {
        return;
    }
    let travels = place.guide.view.is_some();
    let now = screen(place, a, script, travels);
    let Some(told) = &place.guide.told else {
        return tell(place, a.clock, now);
    };
    // a place alone can wait a moment, a window cannot
    let same = Screen { x: told.x, y: told.y, across: told.across, down: told.down, ..now.clone() } == *told;
    if *told != now && (!same || a.clock - place.guide.told_at >= PAUSE) {
        tell(place, a.clock, now);
    }
}

fn tell(place: &mut Place, clock: f64, now: Screen) {
    if let Some(player) = place.seat.player {
        place.out.push(Out::Order { player, order: Order::Screen(Box::new(now.clone())) });
    }
    (place.guide.told, place.guide.told_at) = (Some(now), clock);
}

/// Opens the part of the story that the script tells now.
fn story(place: &mut Place, a: Around, script: &Script) {
    match &script.tale {
        Some(t) if t.number != place.guide.tale => {
            place.guide.tale = t.number;
            place.windows.retain(|w| !w.topic.is_menu());
            let id = place.open(a, Topic::Story(t.number));
            if let (Some(x), Some(y), Some(w)) = (t.x, t.y, place.windows.iter_mut().find(|w| w.id == id)) {
                w.at = Some([x as f32, y as f32]);
            }
            if !t.beside && !a.mode.network && !a.mode.paused {
                place.guide.stopped = true;
                place.out.push(Out::Pause(true));
            }
        }
        // somebody else at this screen has read it
        None if std::mem::take(&mut place.guide.stopped) => place.out.push(Out::Pause(false)),
        _ => {}
    }
}

/// They have read it.
pub fn told(place: &mut Place, tale: u32, leave: bool) {
    let Some(player) = place.seat.player else { return };
    place.out.push(Out::Order { player, order: Order::Read(tale) });
    if std::mem::take(&mut place.guide.stopped) {
        place.out.push(Out::Pause(false));
    }
    if leave {
        place.out.push(Out::Leave);
    }
}

/// The view and the pointer move by themselves.
fn travel(place: &mut Place, clock: f64) {
    if let Some(t) = place.guide.view {
        let (at, there) = t.now(clock);
        place.eye.center = at;
        if there {
            place.guide.view = None;
        }
    }
    if let Some(t) = place.guide.pointer {
        let (at, there) = t.now(clock);
        place.warp = Some((at[0], at[1]));
        if there {
            place.guide.pointer = None;
        }
    }
}

/// What the script wants from the window of a seat.
pub fn wish(place: &mut Place, a: Around, wish: &Wish) {
    if script(a.state, place, a.mode).is_none() {
        // somebody who watches sees where it leads
        if let Wish::Look(x, y) = wish
            && a.mode.watches
        {
            place.eye.center = [*x as f32, *y as f32];
        }
        return;
    }
    let until = a.clock + PATIENCE;
    match wish {
        Wish::Speed(ms) => place.out.push(Out::Speed(*ms as f32 / 1000.0)),
        Wish::Keep { campaign, scenario, text } => {
            place.out.push(Out::Keep { name: format!("{campaign}/{scenario}"), text: text.clone() });
        }
        Wish::Solved(_) => {}
        other => place.guide.wishes.push_back((other.clone(), until)),
    }
}

/// One wish after another.
fn fulfil(place: &mut Place, a: Around) {
    while let Some((wish, until)) = place.guide.wishes.pop_front() {
        if !grant(place, a, &wish) && a.clock < until {
            place.guide.wishes.push_front((wish, until));
            return;
        }
        // the windows have to be laid out again before the next one, and what moves has to arrive
        let again = matches!(wish, Wish::Click(_) | Wish::Press { .. } | Wish::Menu { .. } | Wish::Choose(_));
        if again || place.guide.view.is_some() || place.guide.pointer.is_some() {
            return;
        }
    }
}

/// `false`: not yet.
fn grant(place: &mut Place, a: Around, wish: &Wish) -> bool {
    let clock = a.clock;
    match wish {
        Wish::Look(x, y) => {
            let whole = a.land.extent();
            let from = place.eye.center;
            // the short way around the land
            let to = [(*x as f32, 0), (*y as f32, 1)].map(|(v, i)| from[i] + (v - from[i] + whole[i] / 2.0).rem_euclid(whole[i]) - whole[i] / 2.0);
            let far = (to[0] - from[0]).hypot(to[1] - from[1]);
            place.guide.view = (far > 1.0).then_some(Travel { from, to, begun: clock });
        }
        Wish::Point(p) => {
            let solid = a.solid.and_then(|played| crate::solid::Seen::new(place, a.land, played).spot(*p));
            let flat = || crate::overlay::screen(place, &place.camera(), a.land.place(p.x.into(), p.y.into()));
            let to = solid.map_or_else(flat, |at| crate::overlay::in_window(place, at));
            point(place, to, clock);
        }
        Wish::PointAt { window, name } => {
            let Some(to) = find(place, window, name).map(|(s, i)| middle(place, s, i)) else { return false };
            point(place, to, clock);
        }
        Wish::Click(p) => place.press_place(a, *p),
        Wish::Press { window, name } => {
            let found = find(place, window, name).and_then(|(s, i)| Some((s.id, i.act.clone()?)));
            let Some((id, act)) = found else { return false };
            let act = if matches!(act, Act::Open(Topic::HelpMenu)) { Act::Open(Topic::Encyclopedia) } else { act };
            place.act(a, Some(id).filter(|id| *id != 0), act);
        }
        Wish::Menu { name, item } => {
            let Some(topic) = menu_of(name) else { return true };
            if !place.windows.iter().any(|w| w.topic == topic) {
                place.open(a, topic);
                // (it is lit when it can be seen)
                return item.is_none();
            }
            let Some(n) = item else { return true };
            let line = (*n as usize).saturating_sub(1);
            let Some(to) = lines(place, &topic).nth(line).map(|(s, i)| middle(place, s, i)) else { return false };
            place.guide.lit = Some((topic, line));
            point(place, to, clock);
        }
        Wish::Choose(name) => {
            let Some((topic, line)) = place.guide.lit.clone().filter(|l| Some(&l.0) == menu_of(name).as_ref()) else { return true };
            let Some((id, act)) = lines(place, &topic).nth(line).and_then(|(s, i)| Some((s.id, i.act.clone()?))) else { return false };
            place.act(a, Some(id), act);
            place.windows.retain(|w| !w.topic.is_menu());
        }
        Wish::Close(name) => {
            let all: Vec<u32> = place.windows.iter().filter(|w| name_of(&w.topic) == *name).map(|w| w.id).collect();
            all.into_iter().for_each(|id| place.close(id));
        }
        Wish::Road(p) => place.begin_road(*p),
        Wish::NoRoad => place.road = None,
        Wish::Places(on) => *place.shown.switch(Switch::Places) = *on,
        Wish::Names(on) => *place.shown.switch(Switch::Names) = *on,
        Wish::Status(on) => *place.shown.switch(Switch::Status) = *on,
        Wish::Speed(_) | Wish::Keep { .. } | Wish::Solved(_) => {}
    }
    true
}

fn point(place: &mut Place, to: [f32; 2], clock: f64) {
    place.guide.pointer = Some(Travel { from: [place.pointer.0, place.pointer.1], to, begun: clock });
}

/// The middle of a control in pixels of the program's window.
fn middle(place: &Place, s: &Seen, i: &Placed) -> [f32; 2] {
    let r = Frame { at: s.inner, k: s.k }.rect(i.rect);
    [(r[0] + r[2] / 2.0) * place.k + place.area.x as f32, (r[1] + r[3] / 2.0) * place.k + place.area.y as f32]
}

/// A button or a tab by the script's name for it; of no window: in the toolbar.
fn find<'a>(place: &'a Place, window: &str, name: &str) -> Option<(&'a Seen, &'a Placed)> {
    let fits = |i: &&Placed| i.name.as_deref() == Some(name);
    if window.is_empty() {
        let bar = place.bar.as_ref()?;
        return Some((bar, bar.items.iter().find(fits)?));
    }
    let id = place.windows.iter().find(|w| name_of(&w.topic) == window)?.id;
    let s = place.seen.iter().find(|s| s.id == id)?;
    Some((s, s.items.iter().find(fits)?))
}

/// The lines of an open list.
fn lines<'a>(place: &'a Place, topic: &Topic) -> impl Iterator<Item = (&'a Seen, &'a Placed)> {
    let id = place.windows.iter().find(|w| w.topic == *topic).map(|w| w.id);
    let seen = place.seen.iter().find(|s| Some(s.id) == id);
    seen.into_iter().flat_map(|s| s.items.iter().filter(|i| matches!(i.kind, Kind::Entry { .. })).map(move |i| (s, i)))
}

/// Another state: what was told and wished belongs to the old one.
pub fn reset(place: &mut Place) {
    place.guide = Guide::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_journey() {
        let t = Travel { from: [0.0, 10.0], to: [100.0, 10.0], begun: 5.0 };
        assert_eq!(t.now(5.0), ([0.0, 10.0], false));
        assert_eq!(t.now(5.25), ([50.0, 10.0], false));
        assert_eq!(t.now(9.0), ([100.0, 10.0], true));
    }

    #[test]
    fn lists_have_names() {
        for t in [Topic::MapMenu, Topic::ShowMenu, Topic::SpeedMenu, Topic::StatisticsMenu, Topic::MainMenu] {
            assert_eq!(menu_of(&name_of(&t)), Some(t));
        }
        assert_eq!(menu_of("minimap"), None);
    }
}
