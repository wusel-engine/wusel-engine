// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Ships, docks and expeditions.

use super::Page;
use super::house::{Slot, queue};
use super::land::grid;
use crate::act::{Act, Sure, Topic};
use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;
use wusel_formats_wl::model::Item;
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::building::Building;
use wusel_wl::economy::NEVER_ENOUGH;
use wusel_wl::ship::{Goal, Phase, Ship};
use wusel_wl::state::Class;
use wusel_wl::{Id, Order};

const EMPTY: &str = "images/wui/editor/no_ware.png";

fn picture_of(name: &str) -> Image {
    Image::file(format!("images/wui/ship/{name}.png"))
}

/// What it does, in a word and a picture.
fn status(ask: &Ask, id: Id, s: &Ship) -> (String, Image) {
    let (word, picture) = match s.phase {
        Phase::Transport if ask.state.ship_busy(id) => ("Shipping", "images/wui/stats/ship_stats_shipping.png"),
        Phase::Transport | Phase::Doomed | Phase::Sinking => ("Empty", "images/wui/stats/ship_stats_idle.png"),
        Phase::Waiting => ("Waiting", "images/wui/buildings/start_expedition.png"),
        Phase::Scouting => ("Scouting", "images/wui/ship/ship_explore_island_cw.png"),
        Phase::SpaceFound | Phase::Landing => ("Port Space Found", "images/wui/ship/ship_construct_port_space.png"),
    };
    (ask.texts.in_context("ship_state", word), Image::file(picture))
}

fn port_name(ask: &Ask, dock: Id) -> Option<(String, Pt)> {
    let port = ask.state.as_dock(dock)?.port;
    let b = ask.state.as_building(port)?;
    let names = &ask.state.tribe(ask.state.owner(port)).warehouse_names;
    let name = names.get(usize::from(b.warehouse()?.name.0)).cloned().unwrap_or_default();
    Some((name, b.at))
}

/// Where the player sent it.
fn goal(ask: &Ask, s: &Ship) -> Option<(String, Pt)> {
    match s.goal? {
        Goal::Dock(d) => port_name(ask, d),
        Goal::Ship(x) => Some((ask.state.as_ship(x)?.name.clone(), ask.state.as_bob(x)?.at)),
        Goal::Space(p) => Some((ask.t("Port Space"), p)),
    }
}

pub fn ship(ask: &Ask, id: Id) -> Option<Page> {
    let state = ask.state;
    let s = state.as_ship(id)?;
    let (owner, at) = (state.owner(id), state.as_bob(id)?.at);
    if !ask.sees_into(owner) {
        return None;
    }
    let able = ask.rules(owner);
    let (word, picture_now) = status(ask, id, s);
    let mut all = vec![row(6.0, vec![picture(picture_now).center(), text(word).center()])];
    // what it carries, and the room that is left
    let mut slots = Vec::new();
    for (item, n) in state.count_loads(&s.loads) {
        let one = || picture(ask.item_icon(item)).least(26.0, 26.0).tip(ask.item(item).descname.clone());
        slots.extend((0..n).map(|_| one()));
    }
    let free = (s.capacity as usize).saturating_sub(slots.len());
    slots.extend((0..free).map(|_| Node::new(Kind::Picture { image: Image::file(EMPTY), alpha: 90 }).least(26.0, 26.0)));
    all.push(plate(BROWN, grid(slots, 12)).center());
    let commands = matches!(s.phase, Phase::Waiting | Phase::Scouting | Phase::SpaceFound);
    if s.phase != Phase::Transport && !matches!(s.phase, Phase::Doomed | Phase::Sinking) {
        all.push(navigation(ask, id, s, able && commands).center());
        if able && commands {
            all.push(goals(ask, id, s));
        }
    }
    let mut last = Vec::new();
    if able {
        let sinks = !matches!(s.phase, Phase::Landing | Phase::Doomed | Phase::Sinking);
        last.push(button(picture_of("menu_ship_sink")).act_if(sinks, ask.window.child(Topic::Sure(Sure::Sink(id)))).tip(ask.t("Sink the ship")));
        let cancel = button(picture_of("menu_ship_cancel_expedition")).tip(ask.t("Cancel the Expedition"));
        last.push(cancel.act_if(commands, ask.window.child(Topic::Sure(Sure::EndExpedition(id)))));
    }
    last.push(spring());
    let there = goal(ask, s);
    let tip = match &there {
        Some((name, _)) => ask.f("Go to destination (%s)", &[name]),
        None => ask.t("Go to destination"),
    };
    last.push(button(picture_of("menu_ship_destination")).act_if(there.is_some(), Act::GoTo(there.map_or(at, |t| t.1))).tip(tip));
    last.push(button(picture_of("menu_ship_goto")).act(Act::GoTo(at)).tip(ask.t("Go to ship")));
    all.push(row(0.0, last).wide());
    Some(Page::new(s.name.clone(), column(6.0, all)))
}

/// Where an expedition can go from here.
fn navigation(ask: &Ask, id: Id, s: &Ship, able: bool) -> Node {
    let open = ask.state.open_water(id);
    let v = s.voyage.as_deref();
    let course = v.and_then(|v| v.course.filter(|_| v.around.is_none()));
    let around = v.and_then(|v| v.around);
    let to = |dir: Dir, name: &str, tip: &str| {
        let b = button(picture_of(&format!("ship_scout_{name}"))).down(course == Some(dir));
        b.act_if(able && open[dir as usize], Act::Order(Order::Course { ship: id, dir: Some(dir) })).tip(ask.t(tip))
    };
    let coast = open.contains(&false);
    let along = |clockwise: bool, name: &str, tip: &str| {
        let b = button(picture_of(&format!("ship_explore_island_{name}"))).down(around == Some(clockwise));
        b.act_if(able && coast, Act::Order(Order::Around { ship: id, clockwise })).tip(ask.t(tip))
    };
    let port = button(picture_of("ship_construct_port_space")).act_if(able && s.phase == Phase::SpaceFound, Act::Order(Order::Land(id)));
    let stay = button(picture_of("ship_stay")).act_if(able, Act::Order(Order::Course { ship: id, dir: None }));
    column(0.0, vec![
        row(0.0, vec![
            to(Dir::NW, "nw", "Scout towards the north west"),
            along(true, "cw", "Explore the island’s coast clockwise"),
            to(Dir::NE, "ne", "Scout towards the north east"),
        ])
        .center(),
        row(0.0, vec![
            to(Dir::W, "w", "Scout towards the west"),
            port.tip(ask.t("Construct a port at the current location")),
            stay.tip(ask.t("Anchor at the current location")),
            to(Dir::E, "e", "Scout towards the east"),
        ])
        .center(),
        row(0.0, vec![
            to(Dir::SW, "sw", "Scout towards the south west"),
            along(false, "ccw", "Explore the island’s coast counter clockwise"),
            to(Dir::SE, "se", "Scout towards the south east"),
        ])
        .center(),
    ])
}

/// A list of places that it knows.
fn goals(ask: &Ask, id: Id, s: &Ship) -> Node {
    let state = ask.state;
    let owner = state.owner(id);
    let mut all: Vec<(String, Image, Goal)> = Vec::new();
    for (_, f) in state.fleets().filter(|f| f.1.player == owner) {
        for d in &f.ports {
            if let Some((name, _)) = port_name(ask, *d) {
                all.push((name, ask.building_icon(state.tribe(owner).port), Goal::Dock(*d)));
            }
        }
    }
    let spaces = state.players.get(usize::from(owner)).map_or(&[][..], |p| &p.spaces);
    for (n, p) in (1..).zip(spaces) {
        all.push((format!("{} {n}", ask.t("Port Space")), Image::file("images/wui/editor/fsel_editor_set_port_space.png"), Goal::Space(*p)));
    }
    for other in state.ships(owner).filter(|o| *o != id) {
        if let Some(o) = state.as_ship(other) {
            all.push((o.name.clone(), ask.ship_icon(), Goal::Ship(other)));
        }
    }
    let line = |(name, icon, goal): (String, Image, Goal)| {
        let on = s.goal == Some(goal);
        let icon = Node::new(Kind::Picture { image: icon, alpha: 255 }).least(20.0, 20.0).center();
        let order = Order::Sail { ship: id, goal: (!on).then_some(goal) };
        Node::new(Kind::Entry { on }).with(vec![row(6.0, vec![icon, text(name).px(13.0).center()])]).wide().act(Act::Order(order))
    };
    let lines: Vec<Node> = all.into_iter().map(line).collect();
    column(2.0, vec![text(ask.t("Destination")).px(12.0), plate(BROWN, scroll(110.0, column(0.0, lines).least(260.0, 24.0)))])
}

/// All ships of a player.
pub fn ships(ask: &Ask) -> Page {
    let state = ask.state;
    let player = ask.subject();
    let sort = |id: Id| match state.as_ship(id).map(|s| s.phase) {
        Some(Phase::Transport) if state.ship_busy(id) => 2,
        Some(Phase::Waiting) => 3,
        Some(Phase::Scouting) => 4,
        Some(Phase::SpaceFound | Phase::Landing) => 5,
        _ => 1,
    };
    let filters = [
        (1, "images/wui/stats/ship_stats_idle.png", "Show empty ships"),
        (2, "images/wui/stats/ship_stats_shipping.png", "Show ships shipping wares and workers"),
        (3, "images/wui/buildings/start_expedition.png", "Show waiting expeditions"),
        (4, "images/wui/ship/ship_explore_island_cw.png", "Show scouting expeditions"),
        (5, "images/wui/ship/ship_construct_port_space.png", "Show expeditions that have found a port space or are founding a colony"),
    ];
    let now = ask.window.value;
    let buttons = filters.map(|(n, picture, tip)| press(picture).down(now == n).act(Act::Value(if now == n { 0 } else { n })).tip(ask.t(if now == n { "Show all ships" } else { tip })));
    let mut all = vec![row(0.0, buttons.into())];
    let mut lines = Vec::new();
    for id in state.ships(player).filter(|s| now == 0 || sort(*s) == now) {
        let Some(s) = state.as_ship(id) else { continue };
        let (word, picture_now) = status(ask, id, s);
        let small = Node::new(Kind::Picture { image: picture_now, alpha: 255 }).least(24.0, 24.0).center();
        let line = row(4.0, vec![text(s.name.clone()).least(170.0, 26.0).center(), small, text(word).px(13.0).plain().center()]);
        let mut entry = Node::new(Kind::Entry { on: false }).with(vec![line]).wide().act(Act::Open(Topic::Ship(id)));
        if let Some(b) = state.as_bob(id) {
            entry = entry.ctrl(Act::GoTo(b.at));
        }
        lines.push(entry);
    }
    all.push(plate(BROWN, scroll(220.0, column(0.0, lines).least(340.0, 100.0))));
    // how many the shipyards build
    for (f, fleet) in state.fleets().filter(|f| f.1.player == player && (!f.1.ports.is_empty() || !f.1.ships.is_empty())) {
        let (have, target) = (fleet.ships.len() as u32, fleet.target);
        let able = ask.rules(player);
        all.push(target_of(ask, ask.ship_icon(), able, [have, target], |ships| Order::Fleet { fleet: f, ships }));
    }
    let ferry = ask.item_icon(Item::Worker(state.tribe(player).ferry));
    for (b, boats) in state.boats().filter(|b| b.1.player == player) {
        let idle = state.idle_ferries(b).len() as u32;
        let set = |ferries| Order::Ferries { boats: b, ferries };
        all.push(target_of(ask, ferry.clone(), ask.rules(player), [idle, boats.target], set).tip(ask.t("Desired number of unemployed ferries:")));
    }
    Page::new(ask.t("Seafaring Statistics"), column(6.0, all))
}

/// How many there are, how many there shall be.
fn target_of(ask: &Ask, icon: Image, able: bool, [have, target]: [u32; 2], order: impl Fn(u32) -> Order) -> Node {
    let set = |n: u32| Act::Order(order(n));
    let endless = target >= NEVER_ENOUGH;
    let wanted = if endless { "∞".to_owned() } else { target.to_string() };
    let less = if endless { have } else { target.saturating_sub(1) };
    row(4.0, vec![
        picture(icon).center(),
        text(format!("{have} / {wanted}")).center(),
        spring(),
        press("images/ui_basic/scrollbar_down.png").least(26.0, 26.0).act_if(able && target > 0, set(less)).repeats().tip(ask.t("Decrease target")),
        press("images/ui_basic/scrollbar_up.png").least(26.0, 26.0).act_if(able && !endless, set(target.saturating_add(1))).repeats().tip(ask.t("Increase target")),
        press("images/wui/menus/infinity.png").least(26.0, 26.0).act_if(able, set(if endless { have } else { NEVER_ENOUGH })).tip(ask.t("Toggle infinite target")),
    ])
    .wide()
}

/// The tabs of a port: what waits at its dock, and its expedition.
pub fn port(ask: &Ask, id: Id, owner: u8, dock: Id) -> Vec<(Image, String, Node)> {
    let state = ask.state;
    let (Some(d), Some(b)) = (state.as_dock(dock), state.as_building(id)) else { return Vec::new() };
    let waiting = state.waiting_kinds(dock);
    let of = |class: Class| {
        let all = waiting.iter().filter(|w| wusel_wl::state::class(w.0) == class);
        let one = |(item, n): &(Item, u32)| Node::new(Kind::Ware { icon: ask.item_icon(*item), text: n.to_string(), on: false, badge: None, color: PLAIN }).tip(ask.item(*item).descname.clone());
        let all: Vec<Node> = all.map(one).collect();
        if all.is_empty() { text("–").least(200.0, 40.0) } else { grid(all, 8) }
    };
    let picture = |name: &str| Image::file(format!("images/wui/buildings/{name}.png"));
    let mut tabs = vec![
        (picture("menu_tab_wares_dock"), ask.t("Wares waiting to be shipped"), of(Class::Wares)),
        (picture("menu_tab_workers_dock"), ask.t("Workers waiting to embark"), of(Class::Workers)),
    ];
    if d.collecting {
        tabs.push((picture("start_expedition"), ask.t("Expedition"), expedition(ask, id, owner, b)));
    }
    tabs
}

fn expedition(ask: &Ask, id: Id, owner: u8, b: &Building) -> Node {
    let basics = ask.state.expedition_basics(id).min(b.queues.len());
    let (own, more) = b.queues.split_at(basics);
    let mut all: Vec<Node> = own.iter().map(|q| queue(ask, id, owner, Slot::of(b, q), false)).collect();
    let able = ask.rules(owner);
    let mut slots: Vec<Node> = more
        .iter()
        .map(|q| {
            let there = q.filled() > 0;
            let coming = q.request.and_then(|r| ask.state.request(r)).is_some_and(|r| !r.transfers.is_empty());
            let word = if there { "Present" } else if coming { "Coming" } else { "Missing" };
            let tip = format!("{}: {}", ask.item(q.item).descname, ask.t(word));
            let face = Node::new(Kind::Picture { image: ask.item_icon(q.item), alpha: if there { 255 } else { 120 } }).least(26.0, 26.0);
            face.act_if(able, Act::Order(Order::Luggage { port: id, item: q.item, add: false })).tip(tip)
        })
        .collect();
    let used: u32 = b.queues.iter().map(|q| q.size).sum();
    let ship = ask.state.tribe(owner).ship;
    if used < ask.data().ships[ship.index()].capacity {
        slots.push(press(EMPTY).least(28.0, 28.0).act_if(able, Act::Open(Topic::Luggage(id))).tip(ask.t("Additional item")));
    }
    all.push(grid(slots, 10));
    column(4.0, all)
}

/// Something more for an expedition.
pub fn luggage(ask: &Ask, port: Id) -> Option<Page> {
    let state = ask.state;
    let owner = state.owner(port);
    let d = state.dock_of(port).and_then(|d| state.as_dock(d)).filter(|d| d.collecting)?;
    let b = state.as_building(d.port)?;
    if !ask.rules(owner) {
        return None;
    }
    let used: u32 = b.queues.iter().map(|q| q.size).sum();
    let room = used < ask.data().ships[state.tribe(owner).ship.index()].capacity;
    let list = |class: Class| {
        let columns = ask.order(owner, class).into_iter().map(|c| {
            let one = |item: Item| {
                let n = b.warehouse().map_or(0, |w| w.stock(item));
                let order = Act::Order(Order::Luggage { port, item, add: true });
                Node::new(Kind::Ware { icon: ask.item_icon(item), text: n.to_string(), on: false, badge: None, color: PLAIN }).tip(ask.item(item).descname.clone()).act_if(room, order)
            };
            column(3.0, c.into_iter().filter(|i| Some(*i) != ferry(ask, owner)).map(one).collect())
        });
        row(3.0, columns.collect())
    };
    let picture = |name: &str| Image::file(format!("images/wui/buildings/{name}.png"));
    let all = vec![(picture("menu_tab_wares"), ask.t("Wares"), list(Class::Wares)), (picture("menu_tab_workers"), ask.t("Workers"), list(Class::Workers))];
    Some(Page::new(ask.t("Additional item"), tabs(all, ask.window.tab)))
}

fn ferry(ask: &Ask, owner: u8) -> Option<Item> {
    Some(Item::Worker(ask.state.tribe(owner).ferry))
}
