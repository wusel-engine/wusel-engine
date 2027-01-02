// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody in a match with others wants cheats ([`wusel_match::accord`]): the people at this screen are
//! asked in a small window, and told what came of it.

use crate::home::over::{self, Goal};
use crate::session::Session;
use crate::Running;
use std::cell::RefCell;
use wusel_match::Order;
use wusel_match::accord::Asked;
use wusel_match::cheats::Trick;
use wusel_menu::world::{Vote, Voter};

/// What this screen knows of it.
#[derive(Default)]
struct Seen {
    /// Somebody has asked.
    runs: bool,
    /// The window has been opened, and they have answered.
    open: bool,
    answered: bool,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
}

pub(crate) fn forget() {
    SEEN.take();
}

/// Those at this screen who have not said yes.
fn silent(session: &Session, asked: &Asked) -> Vec<u8> {
    let here = session.local_players();
    asked.people.iter().filter(|(p, yes)| !yes && here.contains(p)).map(|p| p.0).collect()
}

/// As the window shows it; none: it is over.
pub(crate) fn now(session: &Session) -> Option<Vote> {
    let m = session.running();
    let asked = m.asked_for_cheats()?;
    let names = session.player_names();
    let name = |p: u8| {
        let own = session.local_players().contains(&p).then(crate::platform::own_name);
        names.get(&p).cloned().or(own).unwrap_or_else(|| tr!("player-number", n = u32::from(p)))
    };
    // (an empty place has said yes, and nobody knows a name there)
    let empty = |p: u8, yes: bool| yes && p != asked.by && !names.is_empty() && !names.contains_key(&p) && !session.local_players().contains(&p);
    let people = asked.people.iter().filter(|&&(p, yes)| !empty(p, yes)).map(|&(player, yes)| {
        let [r, g, b] = crate::table::color(m, player);
        Voter { player, color: [r, g, b, 255], name: name(player), yes }
    });
    Some(Vote { by: name(asked.by), seconds: asked.seconds, people: people.collect() })
}

/// Before each frame of a match.
pub(crate) fn look(r: &mut Running) {
    let free = r.over.is_none();
    let Some(session) = over::session(r).filter(|s| s.is_multiplayer() && !s.is_replay()) else { return };
    let asked = session.running().asked_for_cheats();
    let agreed = session.running().cheats_by_accord();
    let silent = asked.as_ref().map(|a| silent(session, a)).unwrap_or_default();
    let vote = now(session);
    let (mut told, mut opens, mut refuses) = (false, false, false);
    SEEN.with_borrow_mut(|s| match &asked {
        None => {
            told = s.runs;
            *s = Seen::default();
        }
        Some(_) => {
            s.runs = true;
            if silent.is_empty() || s.answered || !free {
                return;
            }
            // (whoever closes the window has answered)
            (opens, refuses, s.answered) = (!s.open, s.open, s.open);
            s.open = true;
        }
    });
    if refuses {
        say(session, &silent, false);
    }
    if told {
        log::info!("cheats: {}", if agreed { "everybody agrees" } else { "not everybody agrees" });
        crate::typing::say(if agreed { tr!("vote-agreed") } else { tr!("vote-refused") });
    }
    if let Some(vote) = vote.filter(|_| opens) {
        log::info!("cheats: player {} asks, tick {}", asked.as_ref().map_or(0, |a| a.by), over::session(r).map_or(0, |s| s.running().tick()));
        over::ask(r, Goal::Vote(vote));
    }
}

fn say(session: &mut Session, players: &[u8], yes: bool) {
    log::info!("cheats: players {players:?} say {}", if yes { "yes" } else { "no" });
    for p in players {
        session.command(*p, Order::Cheat(Trick::Agree(yes)));
    }
}

/// They have pressed one of the buttons.
pub(crate) fn answered(r: &mut Running, yes: bool) {
    SEEN.with_borrow_mut(|s| s.answered = true);
    let Some(session) = over::session(r) else { return };
    let Some(asked) = session.running().asked_for_cheats() else { return };
    let silent = silent(session, &asked);
    say(session, &silent, yes);
}
