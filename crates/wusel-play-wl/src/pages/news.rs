// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Messages, what there is to do, and the other players.

use super::Page;
use crate::act::{Act, Sure, Topic};
use crate::art::Image;
use crate::ask::{Ask, clock, fill};
use crate::node::*;
use wusel_formats_wl::model::{BuildingKind, MilitaryMessages};
use wusel_wl::Order;
use wusel_wl::market::Told;
use wusel_wl::player::{Message, News, Sea};

/// What a message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Geologists,
    Economy,
    Seafaring,
    Warfare,
    Scenario,
    Trade,
    Other,
}

impl Sort {
    const FILTERS: [(Sort, &'static str); 5] = [
        (Sort::Geologists, "Show geologists’ messages only"),
        (Sort::Economy, "Show economy messages only"),
        (Sort::Seafaring, "Show seafaring messages only"),
        (Sort::Warfare, "Show warfare messages only"),
        (Sort::Scenario, "Show scenario messages only"),
    ];

    fn picture(self) -> &'static str {
        match self {
            Sort::Geologists => "images/wui/fieldaction/menu_geologist.png",
            Sort::Economy => "images/wui/stats/genstats_nrwares.png",
            Sort::Seafaring => "images/wui/buildings/start_expedition.png",
            Sort::Warfare => "images/wui/messages/messages_warfare.png",
            Sort::Scenario => "images/wui/menus/objectives.png",
            Sort::Trade => "images/wui/menus/diplomacy.png",
            Sort::Other => "images/ui_basic/menu_help.png",
        }
    }
}

/// A message in words.
pub struct Paper {
    pub sort: Sort,
    pub icon: Image,
    pub title: String,
    pub heading: String,
    pub body: String,
}

/// The number by which a message is remembered.
pub fn key(m: &Message) -> u32 {
    let at = m.at.map_or(0, |p| u32::from(p.x) << 16 | u32::from(p.y));
    let sort = match &m.news {
        News::WorkerLost(w) => 1 << 16 | u32::from(w.0),
        News::Resource(r, _) => 2 << 16 | u32::from(r.0),
        News::NewWarehouse(b) => 3 << 16 | u32::from(b.0),
        News::OutOfResource(b) => 4 << 16 | u32::from(b.0),
        News::Occupied(b) => 5 << 16 | u32::from(b.0),
        News::EnemySeen(b) => 6 << 16 | u32::from(b.0),
        News::Attacked(b) => 7 << 16 | u32::from(b.0),
        News::SiteLost(b) => 8 << 16 | u32::from(b.0),
        News::SiteTaken(b) => 9 << 16 | u32::from(b.0),
        News::NoRoom => 10 << 16,
        News::Text { title, .. } => 11 << 16 | title.len() as u32,
        News::Sea(s) => 12 << 16 | *s as u32,
        News::NoShore(b) => 13 << 16 | u32::from(b.0),
        News::NewMarket(b) => 14 << 16 | u32::from(b.0),
        News::Trade { told, other, .. } => 15 << 16 | (*told as u32) << 8 | u32::from(*other),
    };
    [m.time, at, sort].into_iter().fold(0x811c_9dc5, |h, v| (h ^ v).wrapping_mul(0x0100_0193).rotate_left(13))
}

pub fn paper(ask: &Ask, m: &Message) -> Paper {
    let data = ask.data();
    let house = |b| &ask.building(b).object;
    let own = |b, pick: fn(&MilitaryMessages) -> &String| match &ask.building(b).kind {
        BuildingKind::MilitarySite(m) => pick(&m.messages).clone(),
        _ => String::new(),
    };
    let war = |b, title: String, heading: &str, body: String| Paper { sort: Sort::Warfare, icon: ask.building_icon(b), title, heading: ask.t(heading), body };
    let in_building = |english: &str| ask.texts.in_context("building", english);
    match &m.news {
        News::WorkerLost(w) => Paper {
            sort: Sort::Economy,
            icon: Image::file("images/ui_basic/menu_help.png"),
            title: ask.t("Worker"),
            heading: ask.t("Worker got lost!"),
            body: ask.f("Your %s can’t find a way home and will likely die.", &[&data.workers[w.index()].object.descname]),
        },
        News::Resource(r, sign) => {
            let r = &data.resources[r.index()];
            Paper {
                sort: Sort::Geologists,
                icon: Image::file(r.representative_image.clone()),
                title: r.descname.clone(),
                heading: data.immovables[sign.index()].object.descname.clone(),
                body: ask.t("A geologist found resources."),
            }
        }
        News::NewWarehouse(b) => {
            let building = ask.building(*b);
            let port = building.size == Some(wusel_formats_wl::model::BuildingSize::Port);
            let body = if port {
                "A new port was added to your economy."
            } else if building.buildcost.is_none() {
                "A new headquarters was added to your economy."
            } else {
                "A new warehouse was added to your economy."
            };
            Paper { sort: if port { Sort::Seafaring } else { Sort::Economy }, icon: ask.building_icon(*b), title: house(*b).descname.clone(), heading: house(*b).descname.clone(), body: ask.t(body) }
        }
        News::OutOfResource(b) => {
            let texts = ask.building(*b).site().and_then(|s| s.out_of_resource.clone());
            let (title, heading, body) = texts.map(|t| (t.title, t.heading, t.message)).unwrap_or_default();
            Paper { sort: Sort::Economy, icon: ask.building_icon(*b), title, heading, body }
        }
        News::Occupied(b) => Paper { heading: house(*b).descname.clone(), ..war(*b, house(*b).descname.clone(), "", own(*b, |m| &m.occupied)) },
        News::EnemySeen(b) => war(*b, in_building("Attack!"), "You are under attack", own(*b, |m| &m.aggressor)),
        News::Attacked(b) => war(*b, in_building("Attack!"), "You are under attack", own(*b, |m| &m.attack)),
        News::SiteLost(b) => war(*b, in_building("Lost!"), "Militarysite lost!", own(*b, |m| &m.defeated_enemy)),
        News::SiteTaken(b) => war(*b, ask.t("Enemy Defeated!"), "Enemy at site defeated!", own(*b, |m| &m.defeated_you)),
        News::NoRoom => Paper {
            sort: Sort::Other,
            icon: Image::file(Sort::Other.picture()),
            title: ask.t("No room"),
            heading: ask.t("No room"),
            body: ask.t("Some of your starting buildings didn’t have enough room and weren’t built. You are at a disadvantage with this; consider restarting this map with a fair starting condition."),
        },
        News::Sea(s) => {
            let [title, heading, body, icon] = at_sea(*s);
            let icon = if icon.is_empty() { ask.ship_icon() } else { Image::file(icon) };
            let title = match title.split_once('|') {
                Some((context, english)) => ask.texts.in_context(context, english),
                None => ask.t(title),
            };
            Paper { sort: Sort::Seafaring, icon, title, heading: ask.t(heading), body: ask.t(body) }
        }
        News::NoShore(b) => {
            let (heading, body) = if ask.data().buildings[b.index()].needs_waterways {
                ("Ferry Yard Without Shore", "Your ferry yard has not been built close enough to a shore. It will not be able to build ferries.")
            } else {
                ("Shipyard Without Shore", "Your shipyard has not been built close enough to a shore. It will not be able to build ships.")
            };
            Paper { sort: Sort::Economy, icon: ask.building_icon(*b), title: in_building("No Shore"), heading: ask.t(heading), body: ask.t(body) }
        }
        News::NewMarket(b) => {
            let name = house(*b).descname.clone();
            Paper { sort: Sort::Trade, icon: ask.building_icon(*b), title: name.clone(), heading: name, body: ask.t("A new market was added to your economy.") }
        }
        News::Trade { told, other, market } => {
            let [title, heading, body] = of_trade(*told);
            // (some name only the market, the others the player before it)
            let who = ask.name(*other);
            let values = if body.contains("%1$s") || !body.contains("Your") { [who.as_str(), market.as_str()] } else { [market.as_str(), market.as_str()] };
            Paper { sort: Sort::Trade, icon: Image::file(Sort::Trade.picture()), title: ask.t(title), heading: ask.t(heading), body: ask.f(body, &values) }
        }
        News::Text { title, text, .. } => {
            let title = super::plain(&ask.spoken(title));
            Paper { sort: Sort::Scenario, icon: Image::file(Sort::Scenario.picture()), title, heading: String::new(), body: ask.spoken(text) }
        }
    }
}

/// Title, heading and text.
fn of_trade(t: Told) -> [&'static str; 3] {
    match t {
        Told::Offered => ["Trade Offer", "New trade offer received", "You have received a new trade offer from %s."],
        Told::Accepted => ["Trade Accepted", "Trade offer accepted", "%1$s has accepted your trade offer at %2$s."],
        Told::Rejected => ["Trade Rejected", "Trade offer rejected", "%1$s has rejected your trade offer at %2$s."],
        Told::Retracted => ["Trade Retracted", "Trade offer retracted", "The trade offer by %s has been retracted."],
        Told::Cancelled => ["Trade Cancelled", "Trade agreement cancelled", "Your trade agreement at %s has been cancelled."],
        Told::Complete => ["Trade Complete", "Trade agreement complete", "Your trade agreement at %s has been completed."],
        Told::Paused => ["Trade Paused", "Trade agreement paused", "%1$s paused the trade with you at %2$s."],
        Told::Resumed => ["Trade Resumed", "Trade agreement resumed", "%1$s resumed the trade with you at %2$s."],
        Told::More => ["Trade Extension Proposal", "New trade extension proposal received", "%s has proposed to extend a trade."],
        Told::MoreAccepted => ["Trade Extension Accepted", "Trade extension proposal accepted", "%s has accepted your proposal to extend a trade."],
        Told::MoreRejected => ["Trade Extension Rejected", "Trade extension proposal rejected", "%s has rejected your proposal to extend a trade."],
        Told::MoreRetracted => ["Trade Extension Retracted", "Trade extension proposal retracted", "The proposal by %s to extend a trade has been retracted."],
    }
}

/// Title (after its context), heading, text and picture; no picture: the ship's own.
fn at_sea(s: Sea) -> [&'static str; 4] {
    match s {
        Sea::NewShip => ["New Ship", "New Ship", "A new ship has been built.", ""],
        Sea::Expedition => ["ship|Expedition", "Expedition Ready", "An expedition ship is waiting for your commands.", "images/wui/buildings/start_expedition.png"],
        Sea::Coast => ["Land Ahoy!", "Coast Reached", "An expedition ship reached a coast and is waiting for further commands.", "images/wui/ship/ship_scout_ne.png"],
        Sea::Around => ["ship|Waiting", "Island Circumnavigated", "An expedition ship sailed around its island without any events.", "images/wui/ship/ship_explore_island_cw.png"],
        Sea::SpaceFound => ["Port Space", "Port Space Found", "An expedition ship found a new port build space.", "images/wui/editor/fsel_editor_set_port_space.png"],
        Sea::SpaceSeen => ["Port Space", "Port Space Spotted", "An expedition ship arrived at a known port build space.", "images/wui/editor/fsel_editor_set_port_space.png"],
        Sea::SpaceLost => ["Port Space Lost!", "No Port Can Be Built", "A discovered port build space is not available for building a port anymore.", "images/wui/editor/fsel_editor_set_port_space.png"],
        Sea::SiteLost => ["Port Lost!", "New port construction site is gone", "Unloading of wares failed, expedition is cancelled now.", "images/wui/ship/menu_ship_cancel_expedition.png"],
        Sea::Arrived => ["Ship Arrived", "Ship Reached Destination", "Your ship has arrived at its destination.", ""],
        Sea::GoalGone => ["Destination Gone", "Ship Destination Vanished", "Your ship’s destination has disappeared.", ""],
        Sea::NoWay => ["Destination Unreachable", "Ship Destination Unreachable", "Your ship could not find a path to its destination.", ""],
        Sea::FleetSplit => ["ship|Fleet split", "Ship Fleet split", "A ship fleet had to be split, because a terrain change blocked a passage.", ""],
        Sea::WaterwayGone => ["ship|Waterway", "Waterway destroyed", "A waterway had to be destroyed to make room for your new port dock.", "images/wui/fieldaction/menu_build_waterway.png"],
    }
}

/// `tab` 0: the new ones, 1: those put away; `value`: a filter from 1 on.
pub fn messages(ask: &Ask) -> Page {
    let archive = ask.window.tab == 1;
    let filter = usize::try_from(ask.window.value - 1).ok().and_then(|n| Sort::FILTERS.get(n)).map(|f| f.0);
    let all = ask.player.and_then(|p| ask.state.players.get(usize::from(p))).map_or(&[][..], |p| &p.messages);
    let shown: Vec<(u32, &Message, Paper)> = all
        .iter()
        .rev()
        .map(|m| (key(m), m))
        .filter(|(k, _)| ask.read.archived.contains(k) == archive)
        .map(|(k, m)| (k, m, paper(ask, m)))
        .filter(|(_, _, p)| filter.is_none_or(|f| f == p.sort))
        .collect();
    let chosen = shown.iter().find(|m| ask.window.marks.contains(&m.0));
    let filters = Sort::FILTERS.iter().enumerate().map(|(n, (sort, tip))| {
        let on = filter == Some(*sort);
        let to = if on { 0 } else { n as i32 + 1 };
        press(sort.picture()).down(on).act(Act::Value(to)).tip(ask.t(if on { "Show all messages" } else { tip }))
    });
    let mut body = vec![row(0.0, filters.collect())];
    const WIDTHS: [f32; 4] = [220.0, 40.0, 44.0, 60.0];
    let cells = |all: [Node; 4]| row(4.0, all.into_iter().zip(WIDTHS).map(|(n, w)| row(0.0, vec![n]).least(w, 22.0).center()).collect());
    let heads = [ask.t("Title"), ask.texts.in_context("message", "Type"), ask.t("Status"), ask.texts.in_context("message", "Sent")];
    body.push(cells(heads.map(|t| text(t).px(12.0).center())));
    let line = |(k, m, p): &(u32, &Message, Paper)| {
        let status = if archive {
            "message_archived"
        } else if ask.read.read.contains(k) {
            "message_read"
        } else {
            "message_new"
        };
        let small = |image: Image| Node::new(Kind::Picture { image, alpha: 255 }).least(20.0, 20.0).center();
        let line = cells([
            text(p.title.clone()).px(13.0).center(),
            small(Image::file(p.sort.picture())),
            small(Image::file(format!("images/wui/messages/{status}.png"))),
            text(clock(m.time)).px(12.0).plain().center(),
        ]);
        Node::new(Kind::Entry { on: ask.window.marks.contains(k) }).with(vec![line]).act(Act::Read(*k))
    };
    body.push(scroll(190.0, column(0.0, shown.iter().map(line).collect()).least(380.0, 190.0)));
    let words = match chosen {
        Some((_, _, p)) => {
            let mut lines = Vec::new();
            if !p.heading.is_empty() {
                lines.push(text(p.heading.clone()).px(15.0));
            }
            let icon = picture(p.icon.clone());
            lines.push(row(8.0, vec![icon, super::rich(Some(ask), &p.body, 320.0)]));
            column(6.0, lines)
        }
        None => space(1.0, 1.0),
    };
    body.push(plate(BROWN, words.least(380.0, 120.0)).wide());
    let k = chosen.map(|c| c.0);
    let all_shown: Vec<u32> = shown.iter().map(|m| m.0).collect();
    let (picture, tip) = if archive { ("message_restore", "Restore selected message") } else { ("message_archive", "Archive selected message") };
    let put = press(&format!("images/wui/messages/{picture}.png")).tip(ask.t(tip));
    let put = match k {
        Some(k) => put.act(Act::Archive(vec![k])).ctrl(Act::Archive(all_shown)),
        None => put,
    };
    let (picture, tip) = if archive { ("message_new", "Show Inbox") } else { ("message_archived", "Show Archive") };
    let turn = press(&format!("images/wui/messages/{picture}.png")).act(Act::Tab(usize::from(!archive))).tip(ask.t(tip));
    let goto = press("images/wui/menus/goto.png").tip(ask.t("Center main mapview on location"));
    let goto = match chosen.and_then(|c| c.1.at) {
        Some(p) => goto.act(Act::GoTo(p)),
        None => goto,
    };
    body.push(row(0.0, vec![put, turn, spring(), goto]).wide());
    Page::new(ask.t(if archive { "Messages: Archive" } else { "Messages: Inbox" }), column(4.0, body))
}

pub fn objectives(ask: &Ask) -> Page {
    let own = ask.state.script.iter().flat_map(|s| &s.objectives).filter(|o| o.visible);
    let own: Vec<Node> = own
        .map(|o| {
            let mark = file(if o.done { "images/ui_basic/checkbox_checked.png" } else { "images/ui_basic/checkbox_empty.png" }).center();
            let head = row(6.0, vec![mark, text(super::plain(&ask.spoken(&o.title))).px(15.0).center()]);
            column(4.0, vec![head, super::rich(Some(ask), &ask.spoken(&o.text), 340.0)])
        })
        .collect();
    if !own.is_empty() {
        let all = scroll(320.0, column(12.0, own).least(360.0, 100.0));
        return Page::new(ask.t("Objectives"), plate(BROWN, all).least(380.0, 120.0));
    }
    Page::new(ask.t("Objectives"), plate(BROWN, ask.paragraph(&no_objectives(ask), 280.0)).least(300.0, 120.0))
}

/// (matches from before there were win conditions)
fn no_objectives(ask: &Ask) -> String {
    let words = "The tribe or team that can defeat all others wins the game! This means the opponents do not have any headquarters, ports or warehouses left.";
    if ask.state.players.iter().filter(|p| p.plays).count() > 1 { ask.t(words) } else { ask.t("No current objectives") }
}

/// The same in plain words: titles and texts.
pub fn goals(ask: &Ask) -> Vec<(String, String)> {
    let own = ask.state.script.iter().flat_map(|s| &s.objectives).filter(|o| o.visible);
    let own: Vec<_> = own.map(|o| (super::plain(&ask.spoken(&o.title)), super::plain(&ask.spoken(&o.text)))).collect();
    if own.is_empty() { vec![(String::new(), super::plain(&no_objectives(ask)))] } else { own }
}

pub fn players(ask: &Ask) -> Page {
    let state = ask.state;
    let mut all = Vec::new();
    for (n, p) in (1u8..).zip(state.players.iter().skip(1)).filter(|p| p.1.plays) {
        let swatch = Node::new(Kind::Swatch(ask.color(n))).least(18.0, 18.0).center();
        let tribe = state.tribe(n);
        let team = if p.team == 0 { ask.t("No team") } else { fill(&ask.t("Team %u"), &[&p.team.to_string()]) };
        let mut line = vec![
            swatch,
            Node::new(Kind::Picture { image: Image::file(tribe.icon.clone()), alpha: 255 }).least(22.0, 22.0).center().tip(tribe.descname.clone()),
            text(ask.name(n)).least(150.0, 24.0).center(),
            text(team).plain().least(80.0, 24.0).center(),
        ];
        let ending = state.script.as_ref().and_then(|s| s.ending(n));
        if ending.is_some_and(|e| e.won) {
            line.push(text(ask.t("Won")).color(HIGH).center());
        } else if p.gave_up {
            line.push(text(ask.t("Resigned")).color(LOW).center());
        } else if ending.is_some() || state.defeated(n) {
            line.push(text(ask.t("Lost")).color(LOW).center());
        } else if let Some(me) = ask.player.filter(|me| *me != n && ask.rules(*me)) {
            let same = p.team != 0 && state.players[usize::from(me)].team == p.team;
            if !same && !state.peaceful {
                let peace = state.players[usize::from(me)].peace.contains(&n);
                let mark = file(if peace { "images/ui_basic/checkbox_empty.png" } else { "images/ui_basic/checkbox_checked.png" }).center();
                let line_of = row(4.0, vec![mark, text(ask.t("Attack")).plain().center()]);
                line.push(line_of.act(Act::Order(Order::Peace { player: n, on: !peace })).center());
            }
        }
        all.push(row(8.0, line));
    }
    if all.len() > 12 {
        all = vec![scroll(12.0 * 32.0, column(6.0, all))];
    }
    if ask.player.is_some_and(|p| ask.rules(p)) {
        let sure = ask.window.child(Topic::Sure(Sure::Resign));
        all.push(row(0.0, vec![spring(), word_button(ask.t("Resign")).act(sure).tip(ask.t("Give up and become a spectator"))]).wide());
    }
    if let Some(me) = ask.player.filter(|p| ask.rules(*p) && (super::market::trades_here(ask, *p) || state.trades().iter().any(|t| t.side(*p).is_some()))) {
        all.push(super::market::all_trades(ask, me));
    }
    Page::new(ask.t("Diplomacy"), column(6.0, all))
}
