// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The windows of buildings.

use super::Page;
use super::land::{grid, soldier};
use super::stock;
use crate::act::{Act, Subject, Sure, Topic};
use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;
use wusel_formats_wl::model::Item;
use wusel_wl::building::{Building, Use};
use wusel_wl::economy::Priority;
use wusel_wl::site::{BUILD, Site, TAKE_APART};
use wusel_wl::soldier::Preference;
use wusel_wl::state::Class;
use wusel_wl::{Id, Order};

const PICTURES: &str = "images/wui/buildings/";

fn image(name: &str) -> Image {
    Image::file(format!("{PICTURES}{name}.png"))
}

pub fn building(ask: &Ask, id: Id) -> Option<Page> {
    let state = ask.state;
    let b = state.as_building(id)?;
    let owner = state.owner(id);
    if !ask.sees_into(owner) {
        return None;
    }
    let mut all: Vec<(Image, String, Node)> = Vec::new();
    let mut name = ask.building(b.kind).object.descname.clone();
    match &b.part {
        Use::Construction(s) => {
            name = ask.f("%1$s (%2$s)", &[&name, &ask.building(s.becomes).object.descname]);
            all.push((image("menu_tab_wares"), ask.t("Building materials"), building_site(ask, id, b, s, BUILD).called("wares")));
            all.push((Image::file("images/wui/menus/options.png"), ask.t("Settings to apply after construction"), settings(ask, id, s).called("settings")));
        }
        Use::Dismantling(s) => {
            name = ask.f("%1$s (%2$s)", &[&name, &ask.building(s.becomes).object.descname]);
            all.push((image("menu_tab_wares"), ask.t("Building materials"), building_site(ask, id, b, s, TAKE_APART).called("wares")));
        }
        Use::Production(_) | Use::Training(..) => {
            if !b.queues.is_empty() {
                let queues = b.queues.iter().map(|q| queue(ask, id, owner, Slot::of(b, q), false)).collect();
                all.push((image("menu_tab_wares"), ask.t("Wares"), column(4.0, queues).called("wares")));
            }
            if let Some(node) = workers(ask, id, b) {
                let one = b.production().is_some_and(|p| p.positions.len() == 1);
                all.push((image("menu_tab_workers"), ask.t(if one { "Worker" } else { "Workers" }), node.called("workers")));
            }
            if let Use::Training(_, t) = &b.part {
                let node = garrison(ask, id, owner, &t.soldiers, (0, t.capacity, t.most), t.preference);
                all.push((image("menu_tab_military"), ask.t("Soldiers in training"), node.called("soldiers")));
            }
        }
        Use::Military(m) => {
            let node = garrison(ask, id, owner, &state.stationed_soldiers(id), (1, m.capacity, m.most), m.preference);
            all.push((image("menu_tab_military"), ask.t("Soldiers"), node.called("soldiers")));
        }
        Use::Warehouse(w) => {
            let own = state.warehouse_name(id);
            if !own.is_empty() {
                name = ask.f("%1$s (%2$s)", &[&name, own]);
            }
            all.push((image("menu_tab_wares"), ask.t("Wares"), stock::warehouse(ask, id, owner, w, Class::Wares).called("wares")));
            all.push((image("menu_tab_workers"), ask.t("Workers"), stock::warehouse(ask, id, owner, w, Class::Workers).called("workers")));
            if let Some(d) = w.dock {
                all.extend(super::sea::port(ask, id, owner, d));
            }
            if w.most > 0 {
                let node = garrison(ask, id, owner, &w.soldiers, (0, w.garrison, w.most), w.preference);
                all.push((image("menu_tab_military"), ask.t("Soldiers"), node.called("soldiers")));
            }
        }
        Use::Market(_) => {
            let own = state.warehouse_name(id);
            if !own.is_empty() {
                name = ask.f("%1$s (%2$s)", &[&name, own]);
            }
            all.extend(super::market::market(ask, id, owner, b));
        }
    }
    let mut body = Vec::new();
    if let Some(p) = b.production() {
        body.push(status(ask, b, p));
    }
    if b.warehouse().is_some() || b.market().is_some() {
        body.push(ask.name_field(id, state.warehouse_name(id)));
    }
    body.push(tabs(all, ask.window.tab));
    body.push(buttons(ask, id, owner, b));
    let mut page = Page::new(name, column(4.0, body));
    page.behind = Some(Image::House(b.meant(), ask.color(owner)));
    Some(page)
}

/// How well it works, or what is missing.
fn status(ask: &Ask, b: &Building, p: &wusel_wl::production::Production) -> Node {
    let texts = &ask.state.tribe(ask.state.owner(b.flag)).texts;
    let (coming, vacant): (Vec<_>, Vec<_>) = p.positions.iter().filter(|p| p.worker.is_none()).partition(|p| {
        p.request.and_then(|r| ask.state.request(r)).is_some_and(|r| !r.transfers.is_empty())
    });
    if !vacant.is_empty() {
        return text(if vacant.len() == 1 { &texts.worker_missing } else { &texts.workers_missing }).color(LOW);
    }
    if !coming.is_empty() {
        return text(if coming.len() == 1 { &texts.worker_coming } else { &texts.workers_coming }).color(MEDIUM);
    }
    if p.stopped {
        return text(ask.t("Stopped")).color(MEDIUM);
    }
    let n = p.productivity();
    let color = if n > 66 { HIGH } else if n > 33 { MEDIUM } else { LOW };
    Node::new(Kind::Bar { part: n as f32 / 100.0, color, text: format!("{n} %") }).least(120.0, 18.0).wide()
}

/// The row under each building's window.
fn buttons(ask: &Ask, id: Id, owner: u8, b: &Building) -> Node {
    let state = ask.state;
    let mut all = Vec::new();
    if ask.rules(owner) {
        if let Some(p) = b.production() {
            let (picture, tip) = if p.stopped { ("images/ui_basic/continue.png", "Continue") } else { ("images/ui_basic/stop.png", "Stop") };
            all.push(press(picture).act(Act::Order(Order::Stop { building: id, on: !p.stopped })).tip(ask.t(tip)));
            let useful = ask.building(b.kind).site().is_some_and(endless_helps);
            if useful {
                let (picture, tip) = if p.endless {
                    ("images/wui/menus/end_infinity.png", "Stop producing indefinitely")
                } else {
                    ("images/wui/menus/infinity.png", "Produce indefinitely regardless of the economy’s needs")
                };
                all.push(press(picture).act(Act::Order(Order::Endless { building: id, on: !p.endless })).tip(ask.t(tip)));
            }
            all.push(space(17.0, 34.0));
        }
        let site = b.construction().filter(|s| state.port(s.becomes));
        let collects = match &b.part {
            Use::Warehouse(w) => w.dock.and_then(|d| state.as_dock(d)).map(|d| d.collecting),
            _ => site.map(|s| s.settings.expedition),
        };
        if let Some(on) = collects.filter(|_| state.seafaring) {
            let (picture, tip) = if on { ("cancel_expedition", "Cancel the expedition") } else { ("start_expedition", "Start an expedition") };
            all.push(button(image(picture)).act(Act::Order(Order::Expedition(id))).tip(ask.t(tip)));
            all.push(space(17.0, 34.0));
        }
        let into = ask.building(b.meant()).enhancement.as_ref().filter(|e| state.players[usize::from(owner)].buildings[e.building.index()]);
        if let Some(e) = into.filter(|_| !matches!(b.part, Use::Dismantling(_))) {
            let name = ask.f("Enhance to %s", &[&ask.building(e.building).object.descname]);
            let tip = ask.cost_tip(name, "Construction costs:", &e.cost);
            let sure = ask.window.child(Topic::Sure(Sure::Enhance(id, e.building)));
            let at_once = Act::Order(Order::Enhance { building: id, into: e.building, keep: true });
            all.push(button(ask.building_icon(e.building)).act(sure).ctrl(at_once).tip_of(tip));
        }
        if b.site().is_some() || ask.building(b.kind).destructible {
            let at_once = Act::Order(Order::Remove { id, all: false });
            all.push(button(image("menu_bld_bulldoze")).act(ask.window.child(Topic::Sure(Sure::Destroy(id)))).ctrl(at_once).tip(ask.t("Destroy")));
        }
        if state.may_dismantle(id) {
            let at_once = Act::Order(Order::Dismantle { building: id, keep: true });
            all.push(button(image("menu_bld_dismantle")).act(ask.window.child(Topic::Sure(Sure::Dismantle(id)))).ctrl(at_once).tip(ask.t("Dismantle")));
        }
        all.push(space(17.0, 34.0));
    }
    all.push(spring());
    if !ask.reach(b.meant()).is_empty() {
        let on = ask.shown.areas.contains(&id);
        let tip = ask.t(if on { "Hide work area" } else { "Show work area" });
        all.push(button(image("toggle_workarea")).down(on).act(Act::Area(id)).tip(tip).called("workarea"));
    }
    all.push(press("images/wui/stats/genstats_nrwares.png").act(Act::Open(Topic::Economy(b.flag))).tip(ask.t("Configure this building’s economy")));
    all.push(ask.goto(b.at, "Center view on this"));
    if let Some(words) = &ask.options.chains {
        let act = Act::Chains(Some(b.meant()));
        all.push(press("images/wui/stats/menu_tab_wares_production.png").act(act).tip(words.clone()).called("chains"));
    }
    all.push(press("images/ui_basic/menu_help.png").act(Act::Subject(Subject::Building(b.meant()))).tip(ask.t("Help")));
    row(0.0, all).wide()
}

/// Some program stops when the economy has enough.
fn endless_helps(site: &wusel_formats_wl::model::ProductionSite) -> bool {
    use wusel_formats_wl::program::SiteAction;
    site.programs.iter().flat_map(|p| &p.program.actions).any(|a| matches!(a, SiteAction::Return { .. }))
}

// ------------------------------------------------------------------ stores

/// One store of wares or workers, there or planned.
pub(super) struct Slot {
    item: Item,
    size: u32,
    wanted: u32,
    filled: u32,
    coming: u32,
    priority: Priority,
}

impl Slot {
    pub(super) fn of(b: &Building, q: &wusel_wl::building::Queue) -> Slot {
        Slot { item: q.item, size: q.size, wanted: q.wanted, filled: q.filled(), coming: 0, priority: b.priority(q.item) }
    }
}

const PRIORITIES: [(Priority, &str); 5] = [
    (Priority::VeryLow, "Priority: Very Low"),
    (Priority::Low, "Priority: Low"),
    (Priority::Normal, "Priority: Normal"),
    (Priority::High, "Priority: High"),
    (Priority::VeryHigh, "Priority: Very High"),
];

/// `fixed`: only shown.
pub(super) fn queue(ask: &Ask, id: Id, owner: u8, q: Slot, fixed: bool) -> Node {
    let item = q.item;
    store(ask, id, q, (ask.rules(owner) && !fixed, fixed, ask.rules(owner)), |n| Order::Queue { building: id, item, wanted: n })
}

/// Of a market. `rests`: the trade is paused, so that the amount can be changed.
pub(super) fn trade_queue(ask: &Ask, id: Id, q: Slot, trade: u32, rests: bool) -> Node {
    let item = q.item;
    store(ask, id, q, (rests, false, ask.rules(ask.state.owner(id))), |n| Order::Share { market: id, trade, item, wanted: n })
}

/// Whether the amount can be changed now, is only shown, and whether the priority can be set.
fn store(ask: &Ask, id: Id, q: Slot, (able, fixed, rules): (bool, bool, bool), order: impl Fn(u32) -> Order) -> Node {
    let icon = ask.item(q.item).icon.clone().unwrap_or_default();
    let want = |n: u32| Act::Order(order(n));
    let mut line = Vec::new();
    let arrow = |path: &str, on: bool, n: u32, all: u32| button(Image::file(path)).least(24.0, 24.0).act_if(on, want(n)).ctrl(want(all)).repeats().center();
    if !fixed {
        let less = arrow("images/ui_basic/scrollbar_left.png", able && q.wanted > 0, q.wanted.saturating_sub(1), 0);
        line.push(less.tip(ask.t("Decrease the number of wares you want to be stored here")));
    }
    for n in 0..q.size {
        if n == q.wanted && !fixed {
            line.push(file("images/wui/buildings/max_fill_indicator.png").center());
        }
        let here = n < q.filled;
        let face = if here { Image::File(icon.clone()) } else { Image::Grey(icon.clone()) };
        let alpha = if here { 255 } else if n < q.filled + q.coming { 200 } else { 110 };
        let slot = Node::new(Kind::Picture { image: face, alpha }).tip(ask.item(q.item).descname.clone()).center();
        line.push(slot.act_if(able, want(if q.wanted == n + 1 { n } else { n + 1 })));
    }
    line.push(spring());
    if !fixed {
        let more = arrow("images/ui_basic/scrollbar_right.png", able && q.wanted < q.size, q.wanted + 1, q.size);
        line.push(more.tip(ask.t("Increase the number of wares you want to be stored here")));
    }
    if let Item::Ware(ware) = q.item {
        line.push(space(6.0, 1.0));
        for (priority, name) in PRIORITIES {
            let on = priority == q.priority;
            let color = match priority {
                _ if !on => BROWN,
                Priority::VeryLow | Priority::Low => [20, 40, 90],
                Priority::Normal => LIGHT,
                _ => [120, 30, 10],
            };
            let step = Node::new(Kind::Button { color: Some(color), down: !on }).least(13.0, if on { 22.0 } else { 14.0 }).with(vec![space(1.0, 1.0)]);
            let act = Act::Order(Order::Priority { building: id, ware, priority });
            line.push(step.act_if(rules, act).tip(ask.t(name)).center());
        }
    }
    row(1.0, line).wide()
}

fn building_site(ask: &Ask, id: Id, b: &Building, s: &Site, step: u32) -> Node {
    let owner = ask.state.owner(id);
    let part = s.progress(ask.state.time, step) as f32 / 65_536.0;
    let bar = Kind::Bar { part, color: [60, 120, 40], text: format!("{} %", (part * 100.0) as u32) };
    let mut all = vec![Node::new(bar).least(240.0, 20.0).wide()];
    all.extend(b.queues.iter().map(|q| queue(ask, id, owner, Slot::of(b, q), true)));
    if let Some(w) = s.builder.filter(|_| ask.rules(owner)) {
        let evict = button(image("menu_drop_soldier")).act(Act::Order(Order::Evict(w))).tip(ask.t("Send the builder away"));
        all.push(row(0.0, vec![spring(), evict]).wide());
    }
    column(4.0, all)
}

fn settings(ask: &Ask, id: Id, s: &Site) -> Node {
    let owner = ask.state.owner(id);
    let able = ask.rules(owner);
    let mut all = Vec::new();
    let now = &s.settings;
    if ask.building(s.becomes).site().is_some() {
        let mark = file(if now.stopped { "images/ui_basic/checkbox_checked.png" } else { "images/ui_basic/checkbox_empty.png" });
        let line = row(6.0, vec![mark, text(ask.t("Stopped")).center()]);
        all.push(line.act_if(able, Act::Order(Order::Stop { building: id, on: !now.stopped })).tip(ask.t("Stop this building’s work after completion")));
    }
    for (item, size, wanted, priority) in &now.queues {
        let slot = Slot { item: *item, size: *size, wanted: *wanted, filled: *wanted, coming: 0, priority: *priority };
        all.push(queue(ask, id, owner, slot, false));
    }
    if let Some((most, capacity)) = now.soldiers {
        let least = u32::from(ask.building(s.becomes).conquers() > 0);
        all.push(capacity_row(ask, id, able, (least, capacity, most)));
    }
    if let Some(p) = now.preference {
        all.push(preferences(ask, id, able, p));
    }
    if all.is_empty() {
        all.push(text("–"));
    }
    column(6.0, all)
}

// ------------------------------------------------------------------ people

fn workers(ask: &Ask, id: Id, b: &Building) -> Option<Node> {
    let positions = &b.production()?.positions;
    if positions.is_empty() {
        return None;
    }
    const COLUMNS: [f32; 3] = [210.0, 60.0, 150.0];
    let cells = |all: [Node; 3]| row(4.0, all.into_iter().zip(COLUMNS).map(|(n, w)| row(4.0, vec![n]).least(w, 24.0).center()).collect());
    let heading = if positions.len() == 1 { "Worker" } else { "Workers" };
    let mut lines = vec![cells([heading, "Exp", "Next Level"].map(|t| text(ask.t(t)).center()))];
    let mut chosen = None;
    let mut list = Vec::new();
    for (n, p) in (0u32..).zip(positions) {
        let worker = p.worker.and_then(|w| ask.state.as_worker(w));
        let kind = worker.map_or(p.kind, |w| w.kind);
        let own = &ask.data().workers[kind.index()];
        let mut name = own.object.descname.clone();
        let (mut experience, mut next) = (String::new(), String::new());
        match worker {
            Some(w) => match own.becomes {
                Some((better, needed)) => {
                    experience = format!("{}/{needed}", w.experience);
                    next.clone_from(&ask.data().workers[better.index()].object.descname);
                }
                None => (experience, next) = ("—".into(), "—".into()),
            },
            None => {
                let coming = p.request.and_then(|r| ask.state.request(r)).is_some_and(|r| !r.transfers.is_empty());
                name = ask.f("%1$s (%2$s)", &[&ask.t(if coming { "coming" } else { "vacant" }), &name]);
            }
        }
        let on = ask.window.marks.contains(&n) || (ask.window.marks.is_empty() && n == 0);
        if on {
            chosen = p.worker;
        }
        let who = row(4.0, vec![picture(ask.item_icon(Item::Worker(kind))).center(), text(name).center()]);
        let line = cells([who, text(experience).center(), text(next).center()]);
        list.push(Node::new(Kind::Entry { on }).with(vec![line]).act(Act::Only(n)));
    }
    lines.push(scroll(180.0, column(0.0, list)));
    if ask.rules(ask.state.owner(id)) {
        let evict = button(image("menu_drop_soldier")).tip(ask.t("Terminate the employment of the selected worker"));
        let evict = match chosen {
            Some(w) => evict.act(Act::Order(Order::Evict(w))),
            None => evict,
        };
        lines.push(row(0.0, vec![spring(), evict]).wide());
    }
    Some(column(2.0, lines))
}

fn garrison(ask: &Ask, id: Id, owner: u8, all: &[Id], capacity: (u32, u32, u32), preference: Preference) -> Node {
    let able = ask.rules(owner);
    let drops = able && all.len() as u32 > capacity.0 && !matches!(ask.state.as_building(id).map(|b| &b.part), Some(Use::Warehouse(_)));
    let one = |s: &Id| Some(soldier(ask, *s)?.act_if(drops, Act::Order(Order::DropSoldier { building: id, soldier: *s })));
    let list = grid(all.iter().filter_map(one).collect(), 6).least(SOLDIER[0] * 6.0, SOLDIER[1]);
    let mut lines = vec![scroll(SOLDIER[1] * 4.0, list)];
    if drops {
        lines.push(text(ask.t("Click soldier to send away")).px(12.0).plain());
    }
    lines.push(row(8.0, vec![preferences(ask, id, able, preference), spring(), capacity_row(ask, id, able, capacity).center()]).wide());
    column(4.0, lines)
}

fn preferences(ask: &Ask, id: Id, able: bool, now: Preference) -> Node {
    let all = [
        (Preference::Rookies, "prefer_rookies", "Prefer rookies"),
        (Preference::Any, "prefer_any", "No preference"),
        (Preference::Heroes, "prefer_heroes", "Prefer heroes"),
    ];
    let one = |(p, picture, tip): (Preference, &str, &str)| {
        let order = Act::Order(Order::Prefer { building: id, preference: p });
        button(image(picture)).down(p == now).act_if(able, order).tip(ask.t(tip))
    };
    row(0.0, all.into_iter().map(one).collect())
}

fn capacity_row(ask: &Ask, id: Id, able: bool, (least, now, most): (u32, u32, u32)) -> Node {
    let want = |n: u32| Act::Order(Order::Soldiers { building: id, wanted: n });
    let less = button(image("menu_down_train")).act_if(able && now > least, want(now.saturating_sub(1))).ctrl(want(least)).repeats();
    let more = button(image("menu_up_train")).act_if(able && now < most, want(now + 1)).ctrl(want(most)).repeats();
    row(2.0, vec![
        text(ask.t("Capacity")).center(),
        less.tip(ask.t("Decrease capacity. Hold down Ctrl to set the capacity to the lowest value")),
        text(now.to_string()).aligned(0.5).least(30.0, 20.0).center(),
        more.tip(ask.t("Increase capacity. Hold down Ctrl to set the capacity to the highest value")),
    ])
}
