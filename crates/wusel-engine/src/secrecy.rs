// SPDX-License-Identifier: GPL-3.0-or-later

//! A secret match for the people at this machine ([`wusel_net::secret`]): whether everything is still closed,
//! who the host is, ending the match together, and what there is to tell about all of it.

use crate::replay::Recorder;
use crate::session::Session;
use wusel_net::keys::Secret;
use wusel_net::secret::{Common, Secrecy};

impl Session {
    /// What this machine knows of a secret match. In an ordinary one there is nothing in it.
    pub(crate) fn secrecy(&self) -> Option<&Secrecy> {
        match self {
            Session::Local { .. } | Session::Replay(_) => None,
            Session::Host(h) => Some(&h.secrecy),
            Session::Guest(g) => Some(&g.secrecy),
        }
    }

    /// The match in the network that goes on behind what the people here watch ([`crate::later`]).
    pub(crate) fn taking_part(&self) -> Option<&Session> {
        if let Session::Replay(v) = self { v.taking_part() } else { None }
    }

    /// The keys, if the match is a secret one.
    pub fn secret(&self) -> Option<&Secret> {
        self.secrecy()?.secret.as_ref()
    }

    /// It is a secret match that is not over: nobody may see what the others do.
    pub fn is_closed(&self) -> bool {
        self.secrecy().is_some_and(Secrecy::is_closed)
    }

    /// The player who is the host. (Whoever has the connections may have handed that over.)
    pub fn host_player(&self) -> Option<u8> {
        match self {
            Session::Local { .. } | Session::Replay(_) => None,
            Session::Host(h) => Some(h.host_player()),
            Session::Guest(g) => g.host_player(),
        }
    }

    /// Somebody at this machine is the host.
    pub fn is_hosted_here(&self) -> bool {
        match self {
            Session::Local { .. } | Session::Replay(_) => false,
            Session::Host(h) => h.secrecy.common.host == 0,
            Session::Guest(g) => g.players.contains(&g.secrecy.common.host) && g.secrecy.common.host > 0,
        }
    }

    /// Whom the host here can ask to be it from now on: everybody else who is there, of any team. Only in a secret match.
    pub fn next_hosts(&self) -> Vec<u8> {
        if self.secret().is_none() || !self.is_hosted_here() {
            return Vec::new();
        }
        self.others()
    }

    /// The host here asks this player to be it; `None`: no longer.
    pub fn offer_host(&mut self, to: Option<u8>) {
        let Some(by) = self.host_player().filter(|_| self.is_hosted_here()) else { return };
        match self {
            Session::Local { .. } | Session::Replay(_) => {}
            Session::Host(h) => h.offer_host(by, to.unwrap_or(by)),
            Session::Guest(g) => g.offer_host(by, to.unwrap_or(by)),
        }
    }

    /// The player here who was asked to be the host, and has not answered.
    pub fn asked_to_host(&self) -> Option<u8> {
        let asked = self.secrecy()?.common.asked;
        self.players_here().into_iter().find(|p| *p == asked && asked > 0)
    }

    pub fn answer_offer(&mut self, yes: bool) {
        let Some(by) = self.asked_to_host() else { return };
        match self {
            Session::Local { .. } | Session::Replay(_) => {}
            Session::Host(h) => h.answer_offer(by, yes),
            Session::Guest(g) => g.answer_offer(by, yes),
        }
    }

    /// The people of the team at this place in the lock, by name.
    pub(crate) fn people_of_team(&self, at: usize) -> String {
        let team = self.secret().and_then(|s| s.lock.teams.get(at));
        team.iter().flat_map(|t| &t.people).map(|p| self.person(p.0)).collect::<Vec<_>>().join(", ")
    }

    /// How many teams want to end the secret match without a winner, of how many, and whether that of `player` is one of
    /// them. `None`: that cannot be asked for.
    pub fn ending(&self, player: u8) -> Option<(usize, usize, bool)> {
        let secrecy = self.secrecy()?;
        let asked = secrecy.has_a_say();
        let own = secrecy.team_of(player).filter(|t| asked.contains(t))?;
        let end = &secrecy.common.end;
        Some((asked.iter().filter(|t| end.contains(t)).count(), asked.len(), end.contains(&own)))
    }

    /// The team of `player` wants to end the secret match without a winner, or does not any more.
    pub fn agree_to_end(&mut self, player: u8, yes: bool) {
        match self {
            Session::Local { .. } | Session::Replay(_) => {}
            Session::Host(h) => h.agree_to_end(player, yes),
            Session::Guest(g) => g.agree_to_end(player, yes),
        }
    }

    /// The match is over because all teams wanted that, and nobody has won it.
    pub fn is_ended_together(&self) -> bool {
        self.secrecy().is_some_and(|s| s.common.ended)
    }

    /// What is known of the keys goes to this player's own, and into the recording. To be called after the ticks.
    pub(crate) fn keep_keys(&self, kept: &mut Option<Secret>, rec: Option<&mut Recorder>) {
        let Some(secret) = self.secret() else { return };
        if kept.as_ref() != Some(secret) {
            crate::keyring::own().follow(secret, &self.players_here());
            *kept = Some(secret.clone());
        }
        if let Some(rec) = rec {
            rec.keys(secret);
        }
    }
}

/// What was told of a secret match already.
#[derive(Default)]
pub(crate) struct Told {
    common: Common,
    host: Option<u8>,
    closed: bool,
}

/// What can happen in one, for everybody to read.
#[derive(Debug, PartialEq, Eq)]
enum News {
    /// This player is the host now.
    Host(u8),
    /// This one was asked, …
    Asked(u8),
    /// … and will not be it: they do not want to, or are not asked any more.
    Refused(u8),
    /// The team at this place in the lock wants to end the match, …
    End(usize),
    /// … or does not any more.
    NoEnd(usize),
    /// All of them wanted it.
    Ended,
    /// The match is decided.
    Open,
}

impl Told {
    /// What there is to say since the last time.
    pub fn news(&mut self, session: &Session) -> Vec<String> {
        // (whoever watches later hears it, too, and that it is over)
        let session = session.taking_part().unwrap_or(session);
        let Some(secrecy) = session.secrecy().filter(|s| s.secret.is_some()) else { return Vec::new() };
        let said = self.look(&secrecy.common, session.host_player(), secrecy.is_closed()).into_iter().map(|n| match n {
            News::Host(p) => tr!("secret-host-now", name = session.person(p).as_str()),
            News::Asked(p) => tr!("secret-host-asked", name = session.person(p).as_str()),
            News::Refused(p) => tr!("secret-host-refused", name = session.person(p).as_str()),
            News::End(t) => tr!("secret-end-wanted", names = session.people_of_team(t).as_str()),
            News::NoEnd(t) => tr!("secret-end-not-wanted", names = session.people_of_team(t).as_str()),
            News::Ended => tr!("secret-ended"),
            News::Open => tr!("secret-open-now"),
        });
        said.collect()
    }

    fn look(&mut self, common: &Common, host: Option<u8>, closed: bool) -> Vec<News> {
        let (old, was) = (std::mem::replace(&mut self.common, common.clone()), self.host);
        let mut news = Vec::new();
        // (a guest hears who takes part a moment after the match)
        self.host = host.or(was);
        let new_host = self.host.filter(|h| was.is_some_and(|w| w != *h));
        news.extend(new_host.map(News::Host));
        if common.asked != old.asked {
            // (whoever has just become the host has not refused it)
            news.extend((old.asked > 0 && new_host != Some(old.asked) && common.asked == 0).then_some(News::Refused(old.asked)));
            news.extend((common.asked > 0).then_some(News::Asked(common.asked)));
        }
        if common.ended && !old.ended {
            news.push(News::Ended);
        } else if closed {
            news.extend(common.end.iter().filter(|t| !old.end.contains(t)).map(|t| News::End(*t)));
            news.extend(old.end.iter().filter(|t| !common.end.contains(t)).map(|t| News::NoEnd(*t)));
        } else if self.closed {
            news.push(News::Open);
        }
        self.closed = closed;
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each thing is said once, and nothing that was only not known before: else everybody would read at the
    /// beginning of every match who is its host.
    #[test]
    fn everybody_hears_what_was_agreed() {
        let mut told = Told::default();
        let mut now = Common::default();
        assert_eq!(told.look(&now, None, true), []);
        assert_eq!(told.look(&now, Some(1), true), []);
        now.asked = 3;
        assert_eq!(told.look(&now, Some(1), true), [News::Asked(3)]);
        assert_eq!(told.look(&now, Some(1), true), []);
        now.asked = 0;
        assert_eq!(told.look(&now, Some(1), true), [News::Refused(3)]);
        now.asked = 2;
        assert_eq!(told.look(&now, Some(1), true), [News::Asked(2)]);
        (now.asked, now.host) = (0, 2);
        assert_eq!(told.look(&now, Some(2), true), [News::Host(2)]);
        // the connection to all of them is gone for a moment
        assert_eq!(told.look(&now, None, true), []);
        now.end = vec![1];
        assert_eq!(told.look(&now, Some(2), true), [News::End(1)]);
        now.end = vec![0];
        assert_eq!(told.look(&now, Some(2), true), [News::End(0), News::NoEnd(1)]);
        (now.end, now.ended) = (vec![0, 1], true);
        assert_eq!(told.look(&now, Some(2), false), [News::Ended]);
        assert_eq!(told.look(&now, Some(2), false), []);
    }

    #[test]
    fn the_end_is_told_once() {
        let (mut told, now) = (Told::default(), Common::default());
        assert_eq!(told.look(&now, Some(1), true), []);
        assert_eq!(told.look(&now, Some(1), false), [News::Open]);
        assert_eq!(told.look(&now, Some(1), false), []);
        // whoever comes to one that is over hears nothing of it
        assert_eq!(Told::default().look(&now, Some(1), false), []);
    }
}
