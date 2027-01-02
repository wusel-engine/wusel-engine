// SPDX-License-Identifier: GPL-3.0-or-later

//! The host of a secret match and its end without a winner ([`crate::secrecy`]), for the pages over that match: what
//! the one about it shows, and the small windows in which the people here are asked by somebody else.

use crate::Running;
use crate::home::over::{self, Goal};
use crate::session::Session;
use std::cell::RefCell;
use wusel_menu::SecretAct;
use wusel_menu::world::{Companion, Hosting, SecretAsk};
use wusel_net::keys::Team;

/// What somebody is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Host,
    End,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Open(Asked),
    /// They have closed the window without an answer: they will not be the host.
    Refuse,
}

/// What this screen knows of it.
#[derive(Debug, Default)]
struct Seen {
    /// The window that is open.
    open: Option<Asked>,
    /// They have said whether they want to be the host, and that is on its way.
    answered: bool,
    /// They were asked whether the match shall end. Once is enough: later they read who wants it, and say so themselves.
    end: bool,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
}

pub(crate) fn forget() {
    SEEN.take();
}

impl Seen {
    /// `free`: no page is open. `offer`: somebody here shall be the host. `end`: see [`is_wanted`].
    fn step(&mut self, free: bool, offer: bool, end: bool) -> Option<Step> {
        self.answered &= offer;
        if !free {
            return None;
        }
        let closed = self.open.take();
        if offer && !self.answered {
            self.answered = closed == Some(Asked::Host);
            if self.answered {
                return Some(Step::Refuse);
            }
            self.open = Some(Asked::Host);
        } else if end && !self.end {
            (self.end, self.open) = (true, Some(Asked::End));
        }
        self.open.map(Step::Open)
    }
}

/// Another team wants to end the match without a winner, and the one here has not said so.
fn is_wanted(session: &Session) -> bool {
    session.ending(session.player()).is_some_and(|(agreed, _, own)| agreed > 0 && !own)
}

/// For the page; none: the match is not a secret one.
pub(crate) fn now(session: &Session) -> Option<Hosting> {
    let (secrecy, secret) = (session.secrecy()?, session.secret()?);
    let (here, others, host) = (session.players_here(), session.others(), session.host_player());
    let one = &|team: &Team, (player, name): &(u8, String)| {
        let there = here.contains(player) || others.contains(player);
        let [r, g, b] = crate::table::color(session.running(), *player);
        Companion {
            player: *player,
            color: [r, g, b, 255],
            name: if there || name.trim().is_empty() { session.person(*player) } else { name.clone() },
            team: team.number,
            host: host == Some(*player),
            asked: secrecy.common.asked == *player,
            there,
        }
    };
    let people = secret.lock.teams.iter().flat_map(|t| t.people.iter().map(move |p| one(t, p))).collect();
    Some(Hosting { own: session.is_hosted_here(), people, end: session.ending(session.player()) })
}

/// Before each frame of a match.
pub(crate) fn look(r: &mut Running) {
    let free = r.over.is_none();
    let Some(session) = over::session(r) else { return };
    let (offer, end) = (session.asked_to_host().is_some(), is_wanted(session));
    let ask = match SEEN.with_borrow_mut(|s| s.step(free, offer, end)) {
        None => return,
        Some(Step::Refuse) => return session.answer_offer(false),
        Some(Step::Open(Asked::Host)) => SecretAsk::Host(session.host_player().map_or(String::new(), |p| session.person(p))),
        Some(Step::Open(Asked::End)) => {
            let teams = session.secrecy().map_or(Vec::new(), |s| s.common.end.clone());
            SecretAsk::End(teams.into_iter().map(|t| session.people_of_team(t)).collect::<Vec<_>>().join(", "))
        }
    };
    over::ask(r, Goal::Secret(ask));
}

/// What the open window asks is decided meanwhile.
pub(crate) fn is_moot(r: &mut Running) -> bool {
    let Some(open) = SEEN.with_borrow(|s| s.open) else { return false };
    over::session(r).is_none_or(|s| match open {
        Asked::Host => s.asked_to_host().is_none(),
        Asked::End => !is_wanted(s),
    })
}

/// They have pressed one of the buttons, in such a window or on the page.
pub(crate) fn answered(r: &mut Running, act: SecretAct) {
    SEEN.with_borrow_mut(|s| {
        s.open = None;
        s.answered |= matches!(act, SecretAct::Host(_));
    });
    let Some(session) = over::session(r) else { return };
    let me = session.player();
    match act {
        SecretAct::HandOver(to) => session.offer_host(to),
        SecretAct::Host(yes) => session.answer_offer(yes),
        // (whoever has not agreed takes nothing back)
        SecretAct::End(yes) if session.ending(me).is_some_and(|e| e.2 != yes) => session.agree_to_end(me, yes),
        SecretAct::End(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever closes the window does not want to be the host, and is not asked again while that is on its way. The next
    /// offer counts anew.
    #[test]
    fn an_offer_is_answered_once() {
        let mut s = Seen::default();
        assert_eq!(s.step(true, false, false), None);
        // (they look at the settings first)
        assert_eq!(s.step(false, true, false), None);
        assert_eq!(s.step(true, true, false), Some(Step::Open(Asked::Host)));
        assert_eq!(s.step(false, true, false), None);
        assert_eq!(s.step(true, true, false), Some(Step::Refuse));
        assert_eq!(s.step(true, true, false), None);
        assert_eq!(s.step(true, false, false), None);
        assert_eq!(s.step(true, true, false), Some(Step::Open(Asked::Host)));
        // the host has taken it back: nobody has refused anything
        assert_eq!(s.step(true, false, false), None);
    }

    /// The window about the end comes once, and never over another one.
    #[test]
    fn the_end_is_asked_for_once() {
        let mut s = Seen::default();
        assert_eq!(s.step(true, true, true), Some(Step::Open(Asked::Host)));
        assert_eq!(s.step(false, true, true), None);
        s.open = None;
        s.answered = true;
        assert_eq!(s.step(true, true, true), Some(Step::Open(Asked::End)));
        assert_eq!(s.step(true, false, true), None);
        assert_eq!(s.step(true, false, false), None);
        assert_eq!(s.step(true, false, true), None);
    }
}
