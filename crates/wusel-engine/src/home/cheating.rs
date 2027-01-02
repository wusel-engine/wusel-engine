// SPDX-License-Identifier: GPL-3.0-or-later

//! Cheats in the match that runs. The first one of a match is asked for: from then on it counts
//! for nothing, and nobody should come there by a slip of the keyboard. And the page with
//! everybody in it, with all there is to do for whoever may cheat ([`wusel_match::cheats`]).

use super::over::{self, Goal};
use crate::debug_view::DebugView;
use crate::session::Session;
use crate::table::Seat;
use crate::{Running, computers, look, options};
use std::cell::RefCell;
use wusel_match::ai::Cheat;
use wusel_match::cheats::Trick;
use wusel_match::{GameId, Match, Order};
use wusel_menu::world::Somebody;

/// What this screen does as soon as they have answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Later {
    Look(u8),
    Play(u8),
    /// All of the land at a moment that is over.
    SeeAll,
}

/// Between a cheat and the match.
#[derive(Default)]
struct Gate {
    /// There is a window in which somebody can answer.
    window: bool,
    /// They want to cheat in this match.
    agreed: bool,
    /// Until they have answered.
    waits: Vec<(u8, Order)>,
    later: Option<Later>,
    /// The same for orders at a moment that is over; and that is what they are asked about now.
    past: Vec<(u8, Order)>,
    about_past: bool,
}

thread_local! {
    static GATE: RefCell<Gate> = RefCell::default();
}

/// For tests: what waits until they have answered; and they have, with yes.
#[cfg(test)]
pub(crate) fn agree() -> Option<Later> {
    GATE.with_borrow_mut(|g| {
        g.agreed = true;
        g.later.take()
    })
}

/// For tests: as if there were a window in which somebody can answer. How many orders at a moment that is over wait for that.
#[cfg(test)]
pub(crate) fn pretend(window: bool) -> usize {
    GATE.with_borrow_mut(|g| std::mem::replace(g, Gate { window, ..Gate::default() }).past.len())
}

/// Another match.
pub(crate) fn forget(debug: &mut DebugView) {
    GATE.with_borrow_mut(|g| *g = Gate { window: g.window, ..Gate::default() });
    debug.forget();
    crate::typing::forget();
    crate::voting::forget();
    crate::hosting::forget();
}

/// Nobody has cheated in this match, and here they are asked before.
pub(crate) fn asks(m: &Match) -> bool {
    let c = m.cheats();
    // (in a match with others they have said yes to it already)
    c.allowed() && !m.cheats_by_accord() && !c.used() && !options::started_with_debug() && GATE.with_borrow(|g| g.window && !g.agreed) && options::on("cheats_ask")
}

/// Whether this order has to wait until somebody has answered ([`Session::command`]).
pub(crate) fn holds_back(m: &Match, player: u8, order: &Order) -> bool {
    let Order::Cheat(trick) = order else { return false };
    if matches!(trick, Trick::Switch(false) | Trick::Sight(false)) || !asks(m) {
        return false;
    }
    GATE.with_borrow_mut(|g| {
        let new = (player, order.clone());
        if !g.waits.contains(&new) {
            g.waits.push(new);
        }
    });
    true
}

/// An order at a moment that is over: the match would go on from there, and nobody should come to that by a slip
/// of the mouse. True: it waits until somebody has answered.
pub(crate) fn asks_to_play_on(player: u8, order: &Order) -> bool {
    GATE.with_borrow_mut(|g| {
        let new = (player, order.clone());
        if g.window && !g.past.contains(&new) {
            g.past.push(new);
        }
        g.window
    })
}

/// The same for what the screen does itself. True: not yet.
pub(crate) fn waits(session: &Session, what: Later) -> bool {
    let waits = !session.is_replay() && asks(session.running());
    if waits {
        GATE.with_borrow_mut(|g| g.later = Some(what));
    }
    waits
}

/// The same for the fog at a moment that is over. `m`: the match as it is played.
pub(crate) fn waits_to_see(m: &Match) -> bool {
    let waits = asks(m);
    if waits {
        GATE.with_borrow_mut(|g| g.later = Some(Later::SeeAll));
    }
    waits
}

/// Before each frame of a match.
pub(super) fn look(r: &mut Running) {
    let session = r.table.as_mut().map(|t| &mut t.session).or(r.scene.as_mut().map(|s| &mut s.session));
    if let Some(session) = session {
        for player in r.debug.mark(session) {
            session.command(player, Order::Cheat(Trick::DebugView));
        }
    }
    let waits = GATE.with_borrow_mut(|g| {
        g.window = true;
        g.later.is_some() || !g.waits.is_empty()
    });
    if waits && r.over.is_none() {
        GATE.with_borrow_mut(|g| g.about_past = false);
        over::ask(r, Goal::Cheats);
    } else if r.over.is_none() && GATE.with_borrow_mut(|g| std::mem::replace(&mut g.about_past, !g.past.is_empty()) || g.about_past) {
        over::ask(r, Goal::PlayOn);
    }
}

/// They want to cheat in this match, or not.
pub(crate) fn set_agreed(yes: bool) {
    GATE.with_borrow_mut(|g| g.agreed = yes);
}

/// They have been asked.
pub(super) fn answered(r: &mut Running, yes: bool) {
    if crate::typing::answered(r, yes) {
        return;
    }
    let about_past = GATE.with_borrow_mut(|g| std::mem::take(&mut g.about_past).then(|| std::mem::take(&mut g.past)));
    if let Some(orders) = about_past {
        if let Some(session) = over::session(r).filter(|_| yes) {
            session.play_on_with(orders);
        }
        return;
    }
    let (waits, later) = GATE.with_borrow_mut(|g| {
        g.agreed = yes;
        (std::mem::take(&mut g.waits), g.later.take())
    });
    if !yes {
        // (else it would ask again)
        r.debug.show(false);
        return;
    }
    if let Some(session) = over::session(r) {
        waits.into_iter().for_each(|(player, order)| session.command(player, order));
    }
    match later {
        Some(Later::Look(player)) => crate::look_at(r, Some(player)),
        Some(Later::Play(player)) => play_as(r, player),
        Some(Later::SeeAll) => _ = over::session(r).map(Session::see_past),
        None => {}
    }
}

/// Whoever plays alone goes on as this player.
fn play_as(r: &mut Running, player: u8) {
    if over::session(r).is_none_or(|s| waits(s, Later::Play(player))) {
        return;
    }
    crate::look_at(r, None);
    if let Some(t) = r.table.as_mut() {
        if let Err(e) = t.play_as(&r.gpu, player) {
            log::warn!("nobody plays on as player {player}: {e:#}");
            t.message(&e.to_string());
        }
    } else if let Some(sc) = r.scene.as_mut() {
        r.building = None;
        sc.play_as(player);
    }
}

/// One of these screens can go on as the other player: Settlers IV has its own.
fn has_a_screen(m: &Match, now: u8, player: u8) -> bool {
    (m.game_of(now) == GameId::S4) == (m.game_of(player) == GameId::S4)
}

/// Everybody in this match and what can be done for them; nobody where people may not cheat, or
/// where several share the screen and have secrets.
pub(super) fn players(session: &Session, seats: &[Seat], looks: bool) -> Vec<Somebody> {
    let m = session.running();
    if !m.cheats().allowed() || session.is_replay() || session.is_ranked() || session.player() == 0 {
        return Vec::new();
    }
    let alone = matches!(session, Session::Local { .. });
    let mut names = crate::table::names(session, seats);
    let own = session.local_players();
    let one = |player: u8| {
        let mine = own.contains(&player);
        let computer = m.computer(player);
        let name = match &computer {
            Some(c) => computers::name(c),
            None => names.remove(&player).unwrap_or_else(|| m.known_as(player, &tr!("player-number", n = u32::from(player)))),
        };
        Somebody {
            player,
            name,
            tribe: Some(m.tribe(player)),
            color: m.color(player),
            computer: computer.is_some(),
            own: mine,
            // (whoever has not cheated yet does not know it, and with others that is not enough)
            about: if mine || m.cheats().used() && look::may(session) { look::about(session, player, &|_| None).concat() } else { Vec::new() },
            tricks: tricks(m, player, mine, alone && has_a_screen(m, session.player(), player), alone, looks && own.len() < 2),
        }
    };
    (1..=m.players()).filter(|p| m.plays(*p)).map(one).collect()
}

/// What can be done for a player, and what the original wants to be typed or pressed for it.
/// Alone that is something for everybody, with others only for oneself.
fn tricks(m: &Match, player: u8, mine: bool, plays: bool, alone: bool, looks: bool) -> Vec<(&'static str, String)> {
    let game = m.game_of(player);
    let four = game == GameId::S4;
    let word = |s4: &str, s2: &str| match game {
        GameId::S4 => s4.to_owned(),
        GameId::S1 | GameId::S2 => s2.to_owned(),
        _ => String::new(),
    };
    let mut all = Vec::new();
    if !mine && plays && looks {
        all.push(("play", if four && player < 10 { format!("Ctrl+Num {player}") } else { String::new() }));
    }
    if !mine && looks {
        all.push(("look", String::new()));
    }
    if !mine && !alone {
        return all;
    }
    if mine && matches!(game, GameId::S1 | GameId::S2 | GameId::S4) {
        all.push(("switch", word("!incubation2", "winter")));
    }
    if mine {
        all.push(("sight", word("Ctrl+F8", "F7")));
    }
    if !m.defeated(player) {
        if game != GameId::Wl {
            all.push(("goods", word("!Goods.AddPileEx(x, y, good, n)", "")));
            all.push(("settlers", word("!Settlers.AddSettlers(x, y, player, type, n)", "")));
            all.push(("soldiers", String::new()));
        }
        all.push(("win", word("!win", "")));
        all.push(("lose", String::new()));
    }
    all
}

/// The orders behind a button of the page. For whoever has not switched the cheats on yet, that
/// comes with it.
pub(crate) fn orders(m: &Match, player: u8, trick: &str) -> Vec<Order> {
    let c = m.cheats();
    let trick = match trick {
        "switch" => return vec![Order::Cheat(Trick::Switch(!c.on(player)))],
        "sight" => Order::Cheat(Trick::Sight(!c.sees_all(player))),
        "goods" => Order::Cheat(Trick::Gift(Cheat::Goods)),
        "soldiers" => Order::Cheat(Trick::Gift(Cheat::Soldiers)),
        "settlers" => Order::Cheat(Trick::Gift(Cheat::Settlers)),
        "win" => Order::Cheat(Trick::Win),
        "lose" => match m.losing(player) {
            Some(order) => order,
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let on = (!c.on(player)).then_some(Order::Cheat(Trick::Switch(true)));
    on.into_iter().chain([trick]).collect()
}

/// Somebody has pressed one of the buttons, and the page is closed.
pub(super) fn act(r: &mut Running, player: u8, trick: &str) {
    match trick {
        "debug" => {
            let on = !r.debug.is_on();
            return r.debug.show(on);
        }
        "look" => {
            return crate::look_at(r, Some(player));
        }
        "play" => return play_as(r, player),
        _ => {}
    }
    let Some(session) = over::session(r) else { return };
    for order in orders(session.running(), player, trick) {
        session.command(player, order);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};

    fn match_of_two() -> Match {
        let land = S2Ground::flat(Size::new(96, 96), Surface::MEADOW);
        let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
        let mut state = State::new(Land::S2(land), &players, Settings::default()).unwrap();
        state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
        let mut m: Match = state.into();
        m.play_alone(true);
        m
    }

    #[test]
    fn every_button_has_its_order() {
        let mut m = match_of_two();
        for (player, mine) in [(1, true), (2, false)] {
            for (name, _) in tricks(&m, player, mine, true, true, true) {
                let done_here = ["play", "look"].contains(&name);
                assert_eq!(orders(&m, player, name).is_empty(), done_here, "{name}");
            }
        }
        // the first one switches them on, too
        let win = orders(&m, 2, "win");
        assert_eq!(win.len(), 2);
        m.step(&win.into_iter().map(|o| (2, o)).collect::<Vec<_>>());
        assert!(m.won(2) && m.cheats().on(2));
        assert_eq!(orders(&m, 2, "goods").len(), 1);
    }

    #[test]
    fn with_others_only_for_oneself() {
        let m = match_of_two();
        let names = |mine, alone| tricks(&m, 1, mine, alone, alone, true).into_iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(names(false, false), ["look"]);
        assert!(!names(true, false).contains(&"play") && names(true, false).contains(&"goods"));
        assert_eq!(names(false, true)[..2], ["play", "look"]);
    }

    /// Without a window nobody could answer, so nothing waits.
    #[test]
    fn a_first_cheat_waits_for_an_answer() {
        let m = match_of_two();
        let cheat = |on| Order::Cheat(Trick::Switch(on));
        GATE.with_borrow_mut(|g| *g = Gate::default());
        assert!(!holds_back(&m, 1, &cheat(true)));
        GATE.with_borrow_mut(|g| g.window = true);
        let wanted = options::on("cheats_ask");
        assert_eq!(holds_back(&m, 1, &cheat(true)), wanted);
        assert_eq!(holds_back(&m, 1, &cheat(true)), wanted);
        assert!(!holds_back(&m, 1, &cheat(false)));
        assert_eq!(GATE.with_borrow(|g| g.waits.len()), usize::from(wanted));
        forget(&mut DebugView::default());
        assert_eq!(GATE.with_borrow(|g| (g.window, g.waits.len())), (true, 0));
        GATE.with_borrow_mut(|g| *g = Gate::default());
    }
}
