// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Trades: the window of a market, and the list in the one for diplomacy.

use super::Page;
use super::house::{Slot, trade_queue};
use crate::act::{Act, Draft, Sure, Topic};
use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;
use wusel_formats_wl::model::{BuildingKind, Item, WareId};
use wusel_wl::building::Building;
use wusel_wl::market::{Deal, MOST, Trade};
use wusel_wl::state::Class;
use wusel_wl::{Id, Order};

const NEW: &str = "images/wui/buildings/menu_tab_trade.png";
const PROPOSALS: &str = "images/wui/buildings/menu_tab_trade_proposals.png";
const OFFERS: &str = "images/wui/buildings/menu_tab_trade_offers.png";
const YES: &str = "images/wui/menu_okay.png";
const NO: &str = "images/wui/menu_abort.png";
const WIDTH: f32 = 260.0;
/// Between the marks of what is offered and of what is wanted.
const WANTED: u32 = 1 << 16;

fn deal(trade: u32, deal: Deal) -> Act {
    Act::Order(Order::Deal { trade, deal })
}

/// All markets of a player, each with its door.
pub fn markets(ask: &Ask, player: u8) -> Vec<(Id, wusel_s2::geometry::Pt)> {
    ask.houses(player).filter(|h| h.1.market().is_some()).map(|(id, b)| (id, b.at)).collect()
}

// ------------------------------------------------------------------ the window

pub fn market(ask: &Ask, id: Id, owner: u8, b: &Building) -> Vec<(Image, String, Node)> {
    let state = ask.state;
    let able = ask.rules(owner);
    let mut all = Vec::new();
    if able {
        all.push((Image::file(NEW), ask.t("Propose Trade"), propose(ask, id, owner).called("propose")));
    }
    let mine: Vec<&Trade> = state.trades().iter().filter(|t| !t.runs && t.markets[0] == Some(id)).collect();
    let title = ask.f("Proposed Trades (%u)", &[&mine.len().to_string()]);
    let list = if mine.is_empty() {
        let english = if able {
            "There are no pending trade proposals at the moment. You can propose a new trade from the first tab."
        } else {
            "There are no pending trade proposals at the moment."
        };
        wrapped(ask.t(english), WIDTH)
    } else {
        column(10.0, mine.iter().map(|t| proposal(ask, t, 0)).collect())
    };
    all.push((Image::file(PROPOSALS), title, scroll(240.0, list).called("proposals")));
    if able {
        let offers: Vec<&Trade> = offers(ask, owner).filter(|t| t.markets[0].is_some_and(|m| state.can_trade(id, m))).collect();
        let title = ask.f("Trade Offers (%u)", &[&offers.len().to_string()]);
        let list = if offers.is_empty() {
            wrapped(ask.t("Nobody has offered you any trades at the moment."), WIDTH)
        } else {
            column(10.0, offers.iter().map(|t| offer(ask, t, &[(id, None)])).collect())
        };
        all.push((Image::file(OFFERS), title, scroll(240.0, list).called("offers")));
    }
    for (t, side) in state.trades_at(id) {
        let icon = t.gives[side].first().map_or_else(|| Image::file(NEW), |g| ask.item_icon(Item::Ware(g.0)));
        all.push((icon, ask.t("Active Trade"), agreement(ask, id, b, t, side).called(format!("trade_{}", t.id))));
    }
    all
}

/// The wares that both tribes know, to be marked for one side.
fn both_know(ask: &Ask, me: u8, other: u8, of: &[(WareId, u32)], side: u32) -> Node {
    let theirs: Vec<Item> = ask.order(other, Class::Wares).into_iter().flatten().collect();
    let mut columns = Vec::new();
    for list in ask.order(me, Class::Wares) {
        let mut all = Vec::new();
        for item in list.into_iter().filter(|i| theirs.contains(i)) {
            let Item::Ware(w) = item else { continue };
            let n = of.iter().find(|x| x.0 == w).map_or(0, |x| x.1);
            let mark = side + u32::from(w.0);
            let kind = Kind::Ware {
                icon: ask.item_icon(item),
                text: n.to_string(),
                on: ask.window.marks.contains(&mark),
                badge: None,
                color: if n > 0 { YELLOW } else { PLAIN },
            };
            all.push(Node::new(kind).tip(ask.item(item).descname.clone()).act(Act::Mark(mark)));
        }
        if !all.is_empty() {
            columns.push(column(3.0, all));
        }
    }
    row(3.0, columns)
}

/// What the marked wares become with so many more or less.
fn changed(ask: &Ask, draft: &Draft, by: i64) -> Draft {
    let mut new = draft.clone();
    for (side, list) in [(0, &mut new.gives), (WANTED, &mut new.wants)] {
        for m in ask.window.marks.iter().filter(|m| **m & WANTED == side) {
            let ware = WareId((m & 0xffff) as u16);
            let old = list.iter().find(|x| x.0 == ware).map_or(0, |x| x.1);
            let n = (i64::from(old) + by).clamp(0, i64::from(MOST)) as u32;
            list.retain(|x| x.0 != ware);
            if n > 0 {
                list.push((ware, n));
            }
        }
        list.sort_unstable();
    }
    new
}

fn propose(ask: &Ask, id: Id, owner: u8) -> Node {
    let others: Vec<u8> = (1u8..).zip(ask.state.players.iter().skip(1)).filter(|(n, p)| *n != owner && p.plays).map(|p| p.0).collect();
    let Some(first) = others.first() else { return wrapped(ask.t("Please select the player you want to trade with."), WIDTH) };
    let mut draft = ask.window.draft.as_deref().cloned().unwrap_or_default();
    if !others.contains(&draft.to) {
        draft.to = *first;
    }
    let to = |d: Draft| Act::Draft(Box::new(d));
    let (mut lines, mut faces) = (Vec::new(), Vec::new());
    for some in others.chunks(3) {
        let one = |p: &u8| {
            let face = row(4.0, vec![Node::new(Kind::Swatch(ask.color(*p))).least(14.0, 14.0).center(), text(ask.name(*p)).center()]);
            let on = *p == draft.to;
            // (another tribe may not know all of these wares)
            let new = Draft { to: *p, gives: Vec::new(), wants: Vec::new(), ..draft.clone() };
            Node::new(Kind::Button { color: Some(LIGHT), down: on }).least(120.0, 26.0).with(vec![face]).act_if(!on, to(new)).tip(ask.t("Player"))
        };
        faces.push(row(2.0, some.iter().map(one).collect()));
    }
    let many = faces.len() > 5;
    let faces = column(4.0, faces);
    lines.push(if many { scroll(5.0 * 30.0, faces) } else { faces });
    let half = |title: &str, list: &[(WareId, u32)], side: u32| column(4.0, vec![text(ask.t(title)), both_know(ask, owner, draft.to, list, side)]);
    lines.push(row(16.0, vec![half("You offer:", &draft.gives, 0), half("You demand:", &draft.wants, WANTED)]));
    let on = !ask.window.marks.is_empty();
    let step = |picture: &str, by: i64, tip: &str| {
        press(&format!("images/ui_basic/{picture}.png")).least(60.0, 28.0).act_if(on, to(changed(ask, &draft, by))).repeats().tip(ask.t(tip))
    };
    lines.push(row(6.0, vec![
        step("scrollbar_down_fast", -10, "Decrease amount by 10"),
        step("scrollbar_down", -1, "Decrease amount"),
        step("scrollbar_up", 1, "Increase amount"),
        step("scrollbar_up_fast", 10, "Increase amount by 10"),
    ]));
    lines.push(batches(ask, &draft, "Batches:"));
    let fault = fault(ask, &draft);
    let send = Order::Offer { market: id, to: draft.to, gives: draft.gives.clone(), wants: draft.wants.clone(), batches: draft.batches() };
    // the wares are asked for once more, the player and the batches stay
    let empty = Draft { gives: Vec::new(), wants: Vec::new(), ..draft.clone() };
    let act = Act::Both(Box::new(Act::Order(send)), Box::new(to(empty)));
    let tip = fault.clone().unwrap_or_else(|| ask.t("Propose the configured trade to the selected player"));
    lines.push(word_button(ask.t("Propose")).act_if(fault.is_none(), act).tip(tip).called("ok").wide());
    if let Some(f) = fault {
        lines.push(wrapped(f, 400.0).color(MEDIUM));
    }
    column(8.0, lines)
}

/// What is wrong with an offer that somebody is writing.
fn fault(ask: &Ask, d: &Draft) -> Option<String> {
    if d.gives.is_empty() || d.wants.is_empty() {
        return Some(ask.t("Please select the wares you want to send and receive."));
    }
    let sum = |all: &[(WareId, u32)]| all.iter().map(|x| x.1).sum::<u32>();
    if sum(&d.gives) > MOST || sum(&d.wants) > MOST {
        return Some(ask.count(
            "It is not allowed to exchange more than %d ware per batch.",
            "It is not allowed to exchange more than %d wares per batch.",
            MOST,
        ));
    }
    let both: Vec<&str> = d.gives.iter().filter(|g| d.wants.iter().any(|w| w.0 == g.0)).map(|g| ask.item(Item::Ware(g.0)).descname.as_str()).collect();
    (!both.is_empty()).then(|| ask.f("You cannot both send and receive the same ware type (%s).", &[&both.join(", ")]))
}

/// How many batches, or without an end.
fn batches(ask: &Ask, d: &Draft, title: &str) -> Node {
    let to = |n: u32, endless: bool| Act::Draft(Box::new(Draft { count: n, endless, ..d.clone() }));
    let arrow = |picture: &str, on: bool, n: u32| press(&format!("images/ui_basic/{picture}.png")).least(26.0, 26.0).act_if(on && !d.endless, to(n, false)).repeats().center();
    row(6.0, vec![
        text(ask.t(title)).center(),
        arrow("scrollbar_down_fast", d.count > 1, d.count.saturating_sub(10).max(1)),
        arrow("scrollbar_down", d.count > 1, d.count.saturating_sub(1).max(1)),
        text(if d.endless { "∞".to_owned() } else { d.count.to_string() }).plain().least(34.0, 20.0).center(),
        arrow("scrollbar_up", d.count < MOST, d.count + 1),
        arrow("scrollbar_up_fast", d.count < MOST, (d.count + 10).min(MOST)),
        press("images/wui/menus/infinity.png").least(30.0, 26.0).down(d.endless).act(to(d.count, !d.endless)).tip(ask.t("Toggle indefinite trade")).center(),
    ])
}

/// Asks for how much longer a trade shall go on.
pub fn extend(ask: &Ask, id: u32) -> Option<Page> {
    ask.state.trade(id).filter(|t| t.runs && t.batches.is_some() && ask.player.is_some_and(|p| t.side(p).is_some()))?;
    let draft = ask.window.draft.as_deref().cloned().unwrap_or_default();
    let yes = press(YES).least(90.0, 34.0).act(Act::Then(Box::new(deal(id, Deal::Extend(draft.batches())))));
    let no = press(NO).least(90.0, 34.0).act(Act::Close);
    let lines = vec![
        wrapped(ask.t("Select by how many batches you want to extend this trade:"), WIDTH),
        batches(ask, &draft, "Batches:"),
        row(8.0, vec![spring(), no, yes, spring()]).wide(),
    ];
    Some(Page::new(ask.t("Extend Trade"), column(10.0, lines)))
}

// ------------------------------------------------------------------ what is in a trade

fn listed(ask: &Ask, all: &[(WareId, u32)]) -> Vec<Node> {
    let one = |(w, n): &(WareId, u32)| {
        let item = Item::Ware(*w);
        let name = ask.f("%1$i× %2$s", &[&n.to_string(), &ask.item(item).descname]);
        row(6.0, vec![space(8.0, 1.0), picture(ask.item_icon(item)).center(), text(name).plain().center()])
    };
    all.iter().map(one).collect()
}

/// In words, as `side` sees it.
fn about(ask: &Ask, t: &Trade, side: usize) -> Node {
    let state = ask.state;
    let (own, other) = (t.markets[side], ask.name(t.players[1 - side]));
    let market = |m: Option<Id>| m.map_or(String::new(), |m| state.warehouse_name(m).to_owned());
    let able = ask.rules(t.players[side]);
    let heading = match (t.runs, side) {
        (true, _) => ask.f("Trade agreement at %1$s with %2$s", &[&market(own), &other]),
        (false, 1) => ask.f("Trade offer from %s", &[&other]),
        _ => ask.f("Trade offer from %1$s to %2$s", &[&market(own), &other]),
    };
    let mut lines = vec![wrapped(heading, WIDTH)];
    let plain = |s: String| text(s).plain();
    lines.push(plain(match t.batches {
        Some(n) => ask.count("%d batch", "%d batches", n),
        None => ask.t("Trade runs indefinitely"),
    }));
    if t.runs {
        let done = t.sides[side].done;
        lines.push(plain(ask.count("%d batch delivered", "%d batches delivered", done)));
        if let Some(n) = t.batches {
            lines.push(plain(ask.count("%d batch remaining", "%d batches remaining", n.saturating_sub(done))));
        }
        lines.push(plain(match (t.sides[side].paused, t.sides[1 - side].paused) {
            (false, false) => ask.t("Active"),
            (true, true) => ask.t("Paused by both players"),
            (true, false) if able => ask.t("Paused by you"),
            (true, false) => ask.f("Paused by %s", &[&ask.name(t.players[side])]),
            (false, true) => ask.f("Paused by %s", &[&other]),
        }));
    }
    lines.push(text(ask.t(if able { "You send:" } else { "Player sends:" })));
    lines.extend(listed(ask, &t.gives[side]));
    lines.push(text(ask.t(if able { "You receive:" } else { "Player receives:" })));
    lines.extend(listed(ask, &t.gives[1 - side]));
    column(3.0, lines).least(WIDTH, 0.0)
}

/// Buttons that take a trade to another market of the same player.
fn elsewhere(ask: &Ask, t: &Trade, side: usize, tip: &str) -> Vec<Node> {
    let others = markets(ask, t.players[side]).into_iter().filter(|m| t.markets[side] != Some(m.0));
    let one = |(m, _)| press(OFFERS).act(deal(t.id, Deal::Move(m))).tip(ask.f(tip, &[ask.state.warehouse_name(m)]));
    others.map(one).collect()
}

/// An offer of one's own that nobody has answered yet.
fn proposal(ask: &Ask, t: &Trade, side: usize) -> Node {
    let mut line = vec![about(ask, t, side)];
    if ask.rules(t.players[side]) {
        let mut buttons = elsewhere(ask, t, side, "Move this trade proposal to %s");
        buttons.push(press(NO).act(deal(t.id, Deal::Retract)).tip(ask.t("Retract this trade offer")));
        line.push(column(0.0, buttons));
    }
    row(6.0, line)
}

/// Somebody else's offers to this player.
fn offers<'a>(ask: &Ask<'a>, player: u8) -> impl Iterator<Item = &'a Trade> {
    ask.state.trades().iter().filter(move |t| !t.runs && t.players[1] == player)
}

/// `at`: where it can be accepted, with a name if there is a choice.
fn offer(ask: &Ask, t: &Trade, at: &[(Id, Option<String>)]) -> Node {
    let mut buttons: Vec<Node> = Vec::new();
    for (m, name) in at {
        let yes = press(YES).act(deal(t.id, Deal::Accept(*m)));
        buttons.push(match name {
            Some(n) => row(2.0, vec![yes.tip(format!("{}: {n}", ask.t("Market to accept the trade at"))), text(n.clone()).px(12.0).center()]),
            None => yes.tip(ask.t("Accept this trade offer")),
        });
    }
    if at.is_empty() {
        buttons.push(press(YES).tip(ask.t("Build a market to accept trade offers.")));
    }
    buttons.push(press(NO).act(deal(t.id, Deal::Reject)).tip(ask.t("Reject this trade offer")));
    row(6.0, vec![about(ask, t, 1), column(0.0, buttons)])
}

/// What both sides have said about a longer trade.
fn longer(ask: &Ask, t: &Trade, side: usize) -> Vec<Node> {
    let me = t.players[side];
    let able = ask.rules(me);
    let mut lines = Vec::new();
    for e in ask.state.trade_extensions().iter().filter(|e| e.trade == t.id) {
        let who = ask.name(e.player);
        let own = e.player == me && able;
        let words = match (own, e.batches) {
            (true, None) => ask.t("You proposed to extend this trade indefinitely."),
            (true, Some(n)) => ask.count("You proposed to extend this trade by %d batch.", "You proposed to extend this trade by %d batches.", n),
            (false, None) => ask.f("%1$s proposed to extend this trade indefinitely.", &[&who]),
            (false, Some(n)) => {
                let english = ask.texts.count("%1$s proposed to extend this trade by %2$d batch.", "%1$s proposed to extend this trade by %2$d batches.", n);
                crate::ask::fill(&english, &[&who, &n.to_string()])
            }
        };
        let mut line = vec![wrapped(words, WIDTH - 60.0)];
        if own {
            line.push(press(NO).act(deal(t.id, Deal::RetractMore(e.batches))).tip(ask.t("Retract this trade extension proposal")));
        } else if able {
            line.push(press(NO).act(deal(t.id, Deal::RejectMore(e.batches))).tip(ask.t("Reject this trade extension proposal")));
            line.push(press(YES).act(deal(t.id, Deal::AcceptMore(e.batches))).tip(ask.t("Accept this trade extension proposal")));
        }
        lines.push(row(4.0, line));
    }
    lines
}

/// Buttons for a trade that runs.
fn handles(ask: &Ask, t: &Trade, side: usize) -> Vec<Node> {
    let mut all = Vec::new();
    let paused = t.sides[side].paused;
    if let Some(m) = t.markets[side] {
        let (picture, tip) = if paused {
            ("continue", "Resume this paused trade. This requires all queues to be at their maximum capacity.")
        } else {
            ("stop", "Pause this trade")
        };
        // (first everything is asked for again)
        let mut orders = Vec::new();
        if paused && let Some(b) = ask.state.as_building(m) {
            let short = b.queues.iter().filter(|q| q.trade == Some(t.id) && q.wanted < q.size);
            orders.extend(short.map(|q| Order::Share { market: m, trade: t.id, item: q.item, wanted: q.size }));
        }
        orders.push(Order::Deal { trade: t.id, deal: Deal::Pause(!paused) });
        all.push(press(&format!("images/ui_basic/{picture}.png")).down(paused).act(Act::Orders(orders)).tip(ask.t(tip)));
    }
    all.extend(elsewhere(ask, t, side, "Move this trade to %s"));
    let mut more = press(NEW);
    if let Some(n) = t.batches {
        let tip = column(4.0, vec![
            text(ask.t("Propose extending this trade")),
            text(ask.count("Hold down Ctrl to extend it by %d batch", "Hold down Ctrl to extend it by %d batches", n)).px(12.0),
            text(ask.t("Hold down Shift to extend the trade indefinitely")).px(12.0),
        ]);
        more = more
            .act(ask.window.child(Topic::Extend(t.id)))
            .ctrl(deal(t.id, Deal::Extend(Some(n.min(MOST)))))
            .shift(deal(t.id, Deal::Extend(None)))
            .tip_of(tip);
    }
    all.push(more);
    all.push(press(NO).act(ask.window.child(Topic::Sure(Sure::CancelTrade(t.id)))).ctrl(deal(t.id, Deal::Cancel)).tip(ask.t("Cancel this trade")));
    all
}

fn agreement(ask: &Ask, id: Id, b: &Building, t: &Trade, side: usize) -> Node {
    let able = ask.rules(t.players[side]);
    let mut lines = vec![about(ask, t, side)];
    for q in b.queues.iter().filter(|q| q.trade == Some(t.id)) {
        lines.push(trade_queue(ask, id, Slot::of(b, q), t.id, able && t.sides[side].paused));
    }
    if able {
        lines.push(row(6.0, handles(ask, t, side)));
    }
    lines.extend(longer(ask, t, side));
    scroll(330.0, column(6.0, lines))
}

// ------------------------------------------------------------------ in the window for diplomacy

/// Offers, own offers and what runs, below the players.
pub fn all_trades(ask: &Ask, me: u8) -> Node {
    let state = ask.state;
    let trades = state.trades();
    let houses = markets(ask, me);
    let came: Vec<Node> = offers(ask, me)
        .map(|t| {
            let from = t.markets[0].and_then(|m| Some((m, state.as_building(m)?.at)));
            let mut at: Vec<(u32, Id)> = from.map_or_else(Vec::new, |(m, p)| {
                houses.iter().filter(|h| state.can_trade(h.0, m)).map(|h| (state.ground.size.distance(h.1, p), h.0)).collect()
            });
            at.sort_by_key(|a| a.0);
            let named: Vec<(Id, Option<String>)> = at.iter().map(|a| (a.1, Some(state.warehouse_name(a.1).to_owned()))).collect();
            offer(ask, t, &named)
        })
        .collect();
    let with_place = |t: &Trade, side: usize, mut node: Node| {
        if let Some(b) = t.markets[side].and_then(|m| state.as_building(m)) {
            node.children.push(ask.goto(b.at, "Center view on this market"));
        }
        node
    };
    let sent: Vec<Node> = trades.iter().filter(|t| !t.runs && t.players[0] == me).map(|t| with_place(t, 0, proposal(ask, t, 0))).collect();
    let running: Vec<Node> = trades
        .iter()
        .filter(|t| t.runs)
        .filter_map(|t| Some((t, t.side(me)?)))
        .map(|(t, side)| {
            let mut lines = vec![row(6.0, vec![about(ask, t, side), column(0.0, handles(ask, t, side))])];
            lines.extend(longer(ask, t, side));
            with_place(t, side, row(0.0, vec![column(4.0, lines)]))
        })
        .collect();
    let one = |picture: &str, title: &str, list: Vec<Node>, none: &str| {
        let name = ask.f(title, &[&list.len().to_string()]);
        let body = if list.is_empty() { wrapped(ask.t(none), 360.0) } else { column(12.0, list) };
        (Image::file(picture), name, scroll(260.0, body.least(400.0, 0.0)))
    };
    tabs(
        vec![
            one(OFFERS, "Trade Offers (%u)", came, "Nobody has offered you any trades at the moment."),
            one(
                PROPOSALS,
                "Proposed Trades (%u)",
                sent,
                "There are no pending trade proposals at the moment. You can propose a new trade from a market.",
            ),
            one(NEW, "Active Trades (%u)", running, "There are no active trade agreements at the moment."),
        ],
        ask.window.tab,
    )
}

/// Somebody else is there to trade with, and this tribe can build a market.
pub fn trades_here(ask: &Ask, player: u8) -> bool {
    let others = (1u8..).zip(ask.state.players.iter().skip(1)).any(|(n, p)| n != player && p.plays);
    let tribe = ask.state.tribe(player);
    let known = &ask.state.players[usize::from(player)].buildings;
    others && tribe.buildings.iter().any(|(b, _)| known[b.index()] && matches!(ask.building(*b).kind, BuildingKind::Market { .. }))
}
