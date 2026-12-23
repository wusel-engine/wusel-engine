// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Wares and workers in the order of the tribe: economies, warehouses, all
//! there is, and how it goes.

use super::Page;
use crate::act::Act;
use crate::art::Image;
use crate::ask::Ask;
use crate::client::Flow;
use crate::node::*;
use wusel_formats_wl::model::Item;
use wusel_s2::geometry::Pt;
use wusel_wl::economy::{NEVER_ENOUGH, Policy};
use wusel_wl::state::{Class, number};
use wusel_wl::warehouse::Warehouse;
use wusel_wl::{Id, Order};

/// A number for the marks of a window.
fn mark(item: Item) -> u32 {
    match item {
        Item::Ware(w) => u32::from(w.0),
        Item::Worker(w) => 1 << 16 | u32::from(w.0),
    }
}

/// How a cell looks: its text, a sign and the colour of the text.
struct Cell {
    text: String,
    badge: Option<&'static str>,
    color: [u8; 3],
}

impl Cell {
    fn plain(n: u32) -> Cell {
        Cell { text: n.to_string(), badge: None, color: PLAIN }
    }
}

/// The items of a tribe in their columns. `chosen`: they can be marked.
fn cells(ask: &Ask, player: u8, class: Class, chosen: bool, mut cell: impl FnMut(Item) -> Option<Cell>) -> Node {
    let mut columns = Vec::new();
    for column in ask.order(player, class) {
        let mut all = Vec::new();
        for item in column {
            let Some(Cell { text, badge, color }) = cell(item) else { continue };
            let on = chosen && ask.window.marks.contains(&mark(item));
            let node = Node::new(Kind::Ware { icon: ask.item_icon(item), text, on, badge, color }).tip(ask.item(item).descname.clone());
            all.push(node.act_if(chosen, Act::Mark(mark(item))));
        }
        if !all.is_empty() {
            columns.push(crate::node::column(3.0, all));
        }
    }
    row(3.0, columns)
}

const WARES: &str = "images/wui/buildings/menu_tab_wares.png";
const WORKERS: &str = "images/wui/buildings/menu_tab_workers.png";

// ------------------------------------------------------------------ economy

pub fn economy(ask: &Ask, flag: Id) -> Option<Page> {
    let state = ask.state;
    let f = state.as_flag(flag)?;
    let owner = state.owner(flag);
    if !ask.sees_into(owner) {
        return None;
    }
    let one = |class: Class| Some(targets(ask, owner, state.economy_of(flag, class)?, class));
    let tabs = tabs(
        vec![
            (Image::file(WARES), ask.t("Wares"), one(Class::Wares)?.called("wares")),
            (Image::file(WORKERS), ask.t("Workers"), one(Class::Workers)?.called("workers")),
        ],
        ask.window.tab,
    );
    let title = ask.t("Economy options");
    let goto = row(0.0, vec![spring(), ask.goto(f.at, "Center view on this")]).wide();
    Some(Page::new(title, column(4.0, vec![tabs, goto])))
}

/// How much an economy shall have of everything that is made on demand.
fn targets(ask: &Ask, owner: u8, id: Id, class: Class) -> Node {
    let Some(e) = ask.state.economy(id) else { return space(200.0, 100.0) };
    let able = ask.rules(owner);
    let tribe = ask.state.tribe(owner);
    let usual = |item: Item| match item {
        Item::Ware(w) => tribe.wares.iter().flatten().find(|x| x.ware == w).and_then(|x| x.target_quantity),
        Item::Worker(w) => tribe.workers.iter().flatten().find(|x| x.worker == w).and_then(|x| x.target_quantity),
    };
    let target = |item: Item| e.targets.get(number(item)).map_or(0, |t| t.amount);
    let list = cells(ask, owner, class, able, |item| {
        usual(item)?;
        let (now, wanted) = (e.stock.get(number(item)).copied().unwrap_or(0), target(item));
        let (text, color) = match now.cmp(&wanted) {
            _ if wanted >= NEVER_ENOUGH => ("∞".to_owned(), MEDIUM),
            std::cmp::Ordering::Less => (wanted.to_string(), [255, 110, 90]),
            std::cmp::Ordering::Equal => (wanted.to_string(), MEDIUM),
            std::cmp::Ordering::Greater => (wanted.to_string(), [90, 220, 90]),
        };
        Some(Cell { text, badge: None, color })
    });
    let marked: Vec<Item> = ask.order(owner, class).into_iter().flatten().filter(|i| ask.window.marks.contains(&mark(*i)) && usual(*i).is_some()).collect();
    let set = |new: &dyn Fn(Item, u32) -> u32| {
        let all = marked.iter().map(|i| (*i, target(*i)));
        let changed = all.map(|(item, old)| (item, old, new(item, old))).filter(|(_, old, new)| old != new);
        let orders: Vec<Order> = changed.map(|(item, _, amount)| Order::Target { economy: id, item, amount }).collect();
        Act::Orders(orders)
    };
    let less = |by: u32| set(&move |_, old| if old >= NEVER_ENOUGH { old } else { old.saturating_sub(by) });
    let more = |by: u32| set(&move |_, old| if old >= NEVER_ENOUGH { old } else { (old + by).min(NEVER_ENOUGH - 1) });
    let endless = marked.iter().any(|i| target(*i) < NEVER_ENOUGH);
    let infinite = set(&|item, _| if endless { NEVER_ENOUGH } else { usual(item).unwrap_or(1) });
    let on = able && !marked.is_empty();
    let step = |picture: &str, act: Act, tip: &str| press(&format!("images/ui_basic/{picture}.png")).act_if(on, act).tip(ask.t(tip));
    let buttons = row(0.0, vec![
        step("scrollbar_down_fast", less(10), "Decrease target by 10").repeats(),
        step("scrollbar_down", less(1), "Decrease target").repeats(),
        press("images/wui/menus/infinity.png").act_if(on, infinite).tip(ask.t("Toggle infinite target")),
        step("scrollbar_up", more(1), "Increase target").repeats(),
        step("scrollbar_up_fast", more(10), "Increase target by 10").repeats(),
        spring(),
        word_button(ask.t("Default")).act_if(on, set(&|item, old| usual(item).unwrap_or(old))),
    ]);
    column(6.0, vec![list, buttons.wide()])
}

// ---------------------------------------------------------------- warehouse

pub fn warehouse(ask: &Ask, id: Id, owner: u8, w: &Warehouse, class: Class) -> Node {
    let able = ask.rules(owner);
    let list = cells(ask, owner, class, able, |item| {
        let badge = match w.policy(item) {
            Policy::Normal => None,
            Policy::Prefer => Some("images/wui/buildings/stock_policy_prefer.png"),
            Policy::DontStock => Some("images/wui/buildings/stock_policy_dontstock.png"),
            Policy::Remove => Some("images/wui/buildings/stock_policy_remove.png"),
        };
        Some(Cell { badge, ..Cell::plain(w.stock(item)) })
    });
    let mut all = vec![list];
    if able {
        let marked: Vec<Item> = ask.order(owner, class).into_iter().flatten().filter(|i| ask.window.marks.contains(&mark(*i))).collect();
        let one = |(policy, picture, tip): (Policy, &str, &str)| {
            let orders = marked.iter().map(|i| Order::Policy { house: id, item: *i, policy }).collect();
            let on = !marked.is_empty();
            let down = on && marked.iter().all(|i| w.policy(*i) == policy);
            press(&format!("images/wui/buildings/stock_policy_button_{picture}.png")).down(down).act_if(on, Act::Orders(orders)).tip(ask.t(tip))
        };
        let policies = [
            (Policy::Normal, "normal", "Normal policy"),
            (Policy::Prefer, "prefer", "Preferably store selected wares here"),
            (Policy::DontStock, "dontstock", "Do not store selected wares here"),
            (Policy::Remove, "remove", "Remove selected wares from here"),
        ];
        all.push(row(0.0, policies.into_iter().map(one).collect()));
    }
    column(6.0, all)
}

// --------------------------------------------------------------- everything

pub fn stock(ask: &Ask) -> Page {
    let player = ask.subject();
    // everything on the way counts as well, and everybody at work
    let mut away = [vec![0u32; ask.data().wares.len()], vec![0u32; ask.data().workers.len()]];
    let stores = ask.houses(player).filter_map(|h| h.1.warehouse());
    let waiting: std::collections::HashSet<Id> = stores.flat_map(|w| w.inside.iter().chain(&w.soldiers)).copied().collect();
    for (id, t) in ask.state.things().filter(|t| t.1.owner == player) {
        if let wusel_wl::state::What::Ware(w) = &t.what {
            away[0][w.kind.index()] += 1;
        } else if let Some(w) = ask.state.as_worker(id).filter(|_| !waiting.contains(&id)) {
            away[1][w.kind.index()] += 1;
        }
    }
    let evaluate = ask.window.value != 0;
    let mut goals = [vec![None; away[0].len()], vec![None; away[1].len()]];
    for (_, e) in ask.state.economies(player) {
        for (goal, t) in goals[e.class as usize].iter_mut().zip(&e.targets) {
            *goal = Some(goal.unwrap_or(0u32).saturating_add(t.amount));
        }
    }
    let list = |class: Class, all: bool| {
        let stock = ask.stock(player, class);
        cells(ask, player, class, false, |item| {
            let i = number(item);
            // (who learned something waits in a warehouse as somebody)
            let there = stock.get(i).copied().unwrap_or(0);
            let n = if all { there + away[class as usize].get(i).copied().unwrap_or(0) } else { there };
            let goal = goals[class as usize][i].filter(|_| evaluate && !all && on_demand(ask, player, item));
            let color = goal.map_or(PLAIN, |g| match n.cmp(&g) {
                std::cmp::Ordering::Less => [255, 110, 90],
                std::cmp::Ordering::Equal => MEDIUM,
                std::cmp::Ordering::Greater => [90, 220, 90],
            });
            Some(Cell { color, ..Cell::plain(n) })
        })
    };
    let all = vec![
        (Image::file(WARES), ask.t("Wares (total)"), list(Class::Wares, true).called("total_wares")),
        (Image::file(WORKERS), ask.t("Workers (total)"), list(Class::Workers, true).called("workers_total")),
        (Image::file("images/wui/stats/menu_tab_wares_warehouse.png"), ask.t("Wares in warehouses"), list(Class::Wares, false).called("wares_in_warehouses")),
        (Image::file("images/wui/stats/menu_tab_workers_warehouse.png"), ask.t("Workers in warehouses"), list(Class::Workers, false).called("workers_in_warehouses")),
    ];
    let mut body = vec![tabs(all, ask.window.tab)];
    if ask.window.tab >= 2 {
        let mark = file(if evaluate { "images/ui_basic/checkbox_checked.png" } else { "images/ui_basic/checkbox_empty.png" });
        let line = row(6.0, vec![mark, text(ask.t("Evaluate")).center()]);
        body.push(line.act(Act::Value(i32::from(!evaluate))).tip(ask.t("Compare stocked amounts to economy target quantities")));
    }
    Page::new(ask.t("Stock"), column(6.0, body))
}

fn on_demand(ask: &Ask, player: u8, item: Item) -> bool {
    let tribe = ask.state.tribe(player);
    match item {
        Item::Ware(w) => tribe.wares.iter().flatten().any(|x| x.ware == w && x.target_quantity.is_some()),
        Item::Worker(w) => tribe.workers.iter().flatten().any(|x| x.worker == w && x.target_quantity.is_some()),
    }
}

// ------------------------------------------------------------- over the time

/// Colours of lines, as many as can be told apart.
pub const LINES: [[u8; 3]; 16] = [
    [115, 115, 115],
    [255, 0, 0],
    [0, 143, 255],
    [255, 236, 0],
    [0, 213, 0],
    [255, 143, 0],
    [190, 100, 255],
    [0, 213, 213],
    [255, 130, 180],
    [160, 110, 50],
    [130, 160, 0],
    [255, 255, 255],
    [150, 0, 80],
    [90, 120, 170],
    [255, 200, 140],
    [0, 110, 60],
];

/// Minutes that a chart can show.
pub const SPANS: [u32; 6] = [15, 30, 60, 120, 240, 480];

/// Buttons for the time a chart shows; `value`: which one is chosen.
pub fn spans(ask: &Ask) -> (u32, Node) {
    let game = (ask.state.time / 60_000).max(1);
    let shorter: Vec<u32> = SPANS.into_iter().filter(|m| *m < game).collect();
    let chosen = (ask.window.value as usize).min(shorter.len());
    // (0: the whole game)
    let mut all = Vec::new();
    for n in (1..=shorter.len()).chain([0]) {
        let name = match n {
            0 => ask.t("game"),
            n if shorter[n - 1] >= 120 => format!("{} h", shorter[n - 1] / 60),
            n => format!("{} min", shorter[n - 1]),
        };
        all.push(word_button(name).least(58.0, 24.0).down(n == chosen).act(Act::Value(n as i32)));
    }
    let minutes = if chosen == 0 { game } else { shorter[chosen - 1] };
    (minutes, row(0.0, all))
}

/// Lines in one chart, and the largest value of them.
pub fn chart(lines: Vec<(Vec<(f32, f32)>, [u8; 3])>, zero: bool) -> (Node, f32) {
    let values = || lines.iter().flat_map(|l| &l.0).map(|v| v.1);
    let most = values().fold(1.0, f32::max);
    let least = if zero { 0.0 } else { values().fold(0.0, f32::min) };
    let fit = |v: &(f32, f32)| (v.0.clamp(0.0, 1.0), (v.1 - least) / (most - least));
    let lines = lines.iter().map(|(all, color)| Line { values: all.iter().map(fit).collect(), color: *color }).collect();
    (Node::new(Kind::Chart(lines)).least(440.0, 145.0).wide(), most)
}

pub fn flow(ask: &Ask) -> Page {
    let player = ask.subject();
    let (minutes, buttons) = spans(ask);
    // the first ones chosen get the first colours
    let color = |item: Item| ask.window.marks.iter().position(|m| *m == mark(item)).map(|n| LINES[1 + n % (LINES.len() - 1)]);
    let wares: Vec<Item> = ask.order(player, Class::Wares).into_iter().flatten().collect();
    let one = |flow: Flow| {
        let lines = wares.iter().filter_map(|i| Some((ask.client.flow(player, number(*i), flow, minutes * 60_000), color(*i)?)));
        let (node, most) = chart(lines.collect(), flow != Flow::Balance);
        column(2.0, vec![row(0.0, vec![spring(), text(format!("{most}")).px(12.0)]).wide(), node])
    };
    let tab = |name: &str| Image::file(format!("images/wui/stats/menu_tab_wares_{name}.png"));
    let charts = tabs(
        vec![
            (tab("production"), ask.t("Production"), one(Flow::Made).called("production")),
            (tab("consumption"), ask.t("Consumption"), one(Flow::Used).called("consumption")),
            (tab("econ_health"), ask.t("Economy health"), one(Flow::Balance).called("economy_health")),
            (tab("stock"), ask.t("Stock"), one(Flow::Stock).called("stock")),
        ],
        ask.window.tab,
    );
    let mut columns = Vec::new();
    for list in ask.order(player, Class::Wares) {
        let one = |item: Item| {
            let on = color(item);
            let icon = row(0.0, vec![picture(ask.item_icon(item)).center()]).least(26.0, 24.0);
            let swatch = Node::new(Kind::Swatch(on.unwrap_or([40; 3]))).least(26.0, 8.0);
            let cell = Node::new(Kind::Entry { on: on.is_some() }).with(vec![column(1.0, vec![icon, swatch])]);
            cell.act(Act::Mark(mark(item))).tip(ask.item(item).descname.clone())
        };
        columns.push(column(2.0, list.into_iter().map(one).collect()));
    }
    Page::new(ask.t("Ware Statistics"), column(6.0, vec![charts, row(2.0, columns), buttons]))
}

/// A list of places that a button goes through.
pub fn steps(ask: &Ask, places: &[Pt], name: String) -> Node {
    let n = ask.window.value.rem_euclid(places.len().max(1) as i32) as usize;
    let go = |to: usize| Act::Step(to as i32, places[to % places.len()]);
    let on = !places.is_empty();
    let arrow = |picture: &str, to: usize, tip: &str| {
        let b = press(&format!("images/ui_basic/{picture}.png")).least(24.0, 24.0).tip(ask.t(tip));
        if on { b.act(go(to)) } else { b }
    };
    let last = places.len().max(1) - 1;
    row(4.0, vec![
        text(name).plain().center(),
        spring(),
        text(places.len().to_string()).center(),
        arrow("scrollbar_left", n + last, "Show previous building"),
        arrow("scrollbar_right", n + 1, "Show next building"),
    ])
    .wide()
}
