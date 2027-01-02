// SPDX-License-Identifier: GPL-3.0-or-later

//! A team of a secret match is beaten, and the others play on: its people see all of it, 15 minutes later like
//! every spectator. They still belong to that match (their machine may be the one that hosts it), so it goes on behind
//! what they see ([`Beaten`]); what they see is its recording, and after that the orders as they come in.
//! With the end of the match they may see everything, and go on to where it is.

use crate::replay::{self, Header, LATER, Recorder, Recording, Sim, Source, matches};
use crate::savegame::Desk;
use crate::session::Session;
use anyhow::{Result, anyhow, bail, ensure};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use wusel_game::beat::Beat;
use wusel_match::{Match, Order, Rulebook};
use wusel_net::keys::{Key, Secret};
use wusel_net::loading::Loading;
use wusel_net::show::Film;

/// The last tick that somebody may see who does not play any more, if the match is at this one. `closed`: it is a secret
/// one that is not over.
fn seen(tick: u32, beat: Beat, closed: bool) -> Option<u32> {
    if closed { tick.checked_sub(beat.minutes(LATER / 60)) } else { Some(tick) }
}

/// The teams of all people here are beaten. (Whoever still has a friend in the match could tell them.)
fn is_beaten(secret: &Secret, here: &[u8]) -> bool {
    let beaten = |p: &u8| secret.lock.team_of(*p).is_some_and(|t| secret.lock.teams[t].given.is_some());
    !here.is_empty() && here.iter().all(beaten)
}

/// Whether the people `here` can look at a secret match that goes on without them; `Some(false)`: not yet.
pub(crate) fn offer(session: &Session, here: &[u8], recorded: bool) -> Option<bool> {
    let secret = session.secret().filter(|_| recorded && session.is_closed() && !session.is_cut_off())?;
    let m = session.running();
    is_beaten(secret, here).then(|| seen(m.tick(), m.beat(), true).is_some())
}

/// What they see first, and what comes after it.
pub(crate) struct Begun {
    pub first: Match,
    pub header: Header,
    film: Film,
}

/// Out of the recording of their match, which has to have everything up to now.
pub(crate) fn begin(session: &Session, file: &Path) -> Result<Begun> {
    read(file, session.secret().map(Secret::key).as_ref(), session.running(), session.is_closed())
}

fn read(file: &Path, key: Option<&Key>, now: &Match, closed: bool) -> Result<Begun> {
    let Recording { header, film, shelf, .. } = matches::open_with(file, key)?;
    let (tick, beat) = (now.tick(), now.beat());
    ensure!(film.end == tick, "the match is at tick {tick}, and its file at {}", film.end);
    // (the recording may begin later than the match: it was a savegame, or the host has sent it anew)
    let Some(limit) = seen(tick, beat, closed).filter(|t| *t >= film.start) else {
        let left = (film.start + beat.minutes(LATER / 60)).saturating_sub(tick);
        bail!("{}", tr!("secret-later-not-yet", minutes = beat.seconds(left).div_ceil(60)));
    };
    let rules = replay::rulebook(&header)?;
    let first = match shelf.match_before(limit, &rules) {
        Some(m) => m,
        None => film.begin(&rules).map_err(|e| anyhow!("{}: {e}", file.display()))?,
    };
    // (from here on nobody goes back)
    let film = Film { first: Vec::new(), states: Vec::new(), ..Arc::unwrap_or_clone(film) };
    Ok(Begun { first, header, film })
}

/// What happens in the match, for whoever sees it later.
struct Course {
    film: Film,
    /// The host has sent the match anew: after this tick it goes on with that state.
    anew: BTreeMap<u32, Arc<Match>>,
    /// The tick that is seen.
    shown: u32,
    /// Ticks at which what is seen is not what was played.
    differs: usize,
}

impl Course {
    fn played(&mut self, tick: u32, orders: &[(u8, Order)]) {
        if !orders.is_empty() {
            self.film.orders.insert(tick, replay::tick_bytes(orders));
        }
        self.film.end = tick;
    }

    /// After this tick came a state that the host has sent, and it has gone on to `now`.
    fn sent_anew(&mut self, after: u32, now: Arc<Match>) {
        let tick = now.tick();
        let from = after.min(tick);
        _ = (self.film.orders.split_off(&(tick + 1)), self.film.checksums.split_off(&(tick + 1)));
        self.film.end = tick;
        _ = self.anew.split_off(&from);
        self.anew.insert(from, now);
    }

    /// The next tick for `sim`, up to this one. False: there is none yet.
    fn step(&mut self, sim: &mut Sim, limit: u32) -> bool {
        let at = sim.game.tick();
        if let Some(sent) = self.anew.first_entry().filter(|s| *s.key() <= at) {
            if sent.get().tick() > limit {
                return false;
            }
            sim.game = Match::clone(&sent.remove()).into();
        } else {
            let orders = self.film.next_orders(&sim.game).filter(|_| at < limit);
            let Some(orders) = orders else { return false };
            sim.game.step(&orders);
            self.differs += usize::from(!self.film.agrees(&sim.game));
        }
        self.shown = sim.game.tick();
        true
    }
}

/// The match as they see it, and as it goes on.
pub(crate) struct Beaten {
    session: Session,
    /// The others know that this machine is busy.
    loading: Option<Loading>,
    rec: Option<Recorder>,
    /// [`Session::keep_keys`]
    keys: Option<Secret>,
    course: Course,
    first: Option<Match>,
    /// So often the match had been sent anew when that was looked at.
    resyncs: u32,
    texture_set: u32,
    desk: Desk,
    acc: f32,
    last: Instant,
}

impl Beaten {
    /// `session` goes on here, and so does `rec`, its recording.
    pub fn new(session: Session, loading: Option<Loading>, rec: Option<Recorder>, begun: Begun, texture_set: u32, desk: Desk) -> Beaten {
        let Begun { first, film, .. } = begun;
        // (the curves would have a gap from now on: none are known then)
        let desk = Desk { curves: Vec::new(), ..desk };
        let course = Course { film, anew: BTreeMap::new(), shown: first.tick(), differs: 0 };
        let resyncs = session.resyncs();
        Beaten { session, loading, rec, keys: None, course, first: Some(first), resyncs, texture_set, desk, acc: 0.0, last: Instant::now() }
    }

    fn whole(&self) -> matches::Whole {
        matches::Whole { kept: self.session.kept(), texture_set: self.texture_set, desk: self.desk.clone(), roster: self.session.roster() }
    }

    fn limit(&self) -> Option<u32> {
        let m = self.session.running();
        seen(m.tick(), m.beat(), self.session.is_closed())
    }

    /// The match itself, so many milliseconds later: the same that the screen does for one that is played.
    fn go_on(&mut self, ms: f32) {
        let was = self.course.film.end;
        let Beaten { session, acc, rec, course, .. } = self;
        session.advance_with(ms, acc, |m, orders| {
            if let Some(r) = rec.as_mut() {
                r.tick(orders, m);
            }
            course.played(m.tick(), orders);
        });
        let sent = self.session.resyncs();
        let anew = std::mem::replace(&mut self.resyncs, sent) != sent;
        if anew {
            self.course.sent_anew(was, self.session.shared());
        }
        let Some(mut rec) = self.rec.take() else { return self.session.keep_keys(&mut self.keys, None) };
        if anew {
            rec.replaced(self.whole());
        } else if rec.wants(self.session.running().tick()) {
            rec.whole(self.whole());
        }
        self.session.keep_keys(&mut self.keys, Some(&mut rec));
        self.session.serve_spectators(&mut rec);
        self.rec = Some(rec);
    }
}

impl Source for Beaten {
    fn first(&mut self, rules: Rulebook) -> Result<Sim> {
        let first = self.first.take().ok_or_else(|| anyhow!("the match has begun already"))?;
        Ok(Sim { game: first.into(), rules })
    }

    fn step(&mut self, sim: &mut Sim) -> Result<bool> {
        Ok(self.limit().is_some_and(|limit| self.course.step(sim, limit)))
    }

    fn desyncs(&self) -> usize {
        self.course.differs
    }

    fn pump(&mut self) -> Option<String> {
        if let Some(loading) = self.loading.take() {
            self.session.has_loaded(Some(loading));
            self.last = Instant::now();
        }
        let ms = std::mem::replace(&mut self.last, Instant::now()).elapsed().as_secs_f32() * 1000.0;
        self.go_on(ms * self.speed());
        // (whoever only looks on cannot be the host: they would not see what they decide about)
        if self.session.asked_to_host().is_some() {
            self.session.answer_offer(false);
        }
        // (nobody is there for what the map says now)
        _ = self.session.take_script_output();
        for (player, fault) in self.session.take_faults() {
            log::warn!("the computer player {player}: {fault}");
        }
        self.session.sent_away().map(Into::into)
    }

    fn behind(&self) -> u64 {
        self.limit().map_or(0, |limit| limit.saturating_sub(self.course.shown).into())
    }

    fn speed(&self) -> f32 {
        crate::options::match_speed()
    }

    fn taking_part(&self) -> Option<&Session> {
        Some(&self.session)
    }
}

/// Whoever leaves has the match in its file as it is now.
impl Drop for Beaten {
    fn drop(&mut self) {
        let Some(mut rec) = self.rec.take() else { return };
        rec.whole(self.whole());
        rec.let_go();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::matches::tests::{Folder, play_secretly, secret, secretly, start_secretly};
    use crate::replay::onward::tests::meadow;

    fn course(first: &Match) -> (Course, Sim) {
        let film = Film { start: first.tick(), end: first.tick(), ..Film::default() };
        (Course { film, anew: BTreeMap::new(), shown: first.tick(), differs: 0 }, Sim { game: first.clone().into(), rules: Rulebook::default() })
    }

    /// Nothing newer than 15 minutes while the others play, and everything after that.
    #[test]
    fn it_is_seen_a_quarter_of_an_hour_later() {
        let beat = meadow().beat();
        let quarter = beat.minutes(15);
        assert_eq!([quarter - 1, quarter, quarter + 70].map(|t| seen(t, beat, true)), [None, Some(0), Some(70)]);
        assert_eq!(seen(quarter + 70, beat, false), Some(quarter + 70));
    }

    /// Somebody whose friend still plays could tell them what they see.
    #[test]
    fn only_a_team_that_is_beaten_looks_on() {
        let mut s = secret();
        assert!(!is_beaten(&s, &[1]));
        s.lock.teams[0].given = s.share(0).cloned();
        assert!(is_beaten(&s, &[1]) && !is_beaten(&s, &[2]) && !is_beaten(&s, &[1, 2]));
        assert!(!is_beaten(&s, &[]) && !is_beaten(&s, &[7]), "somebody who is in no team");
    }

    #[test]
    fn it_is_seen_as_it_was_played() {
        let mut game = meadow();
        let (mut c, mut sim) = course(&game);
        let play = |c: &mut Course, game: &mut Match, ticks: u32| {
            for _ in 0..ticks {
                game.step(&[]);
                c.played(game.tick(), &[]);
            }
        };
        play(&mut c, &mut game, 50);
        let limit = game.tick() - 20;
        while c.step(&mut sim, limit) {}
        assert_eq!((sim.game.tick(), c.shown, c.differs), (limit, limit, 0));

        // the host sends a later state, and the match goes on from there
        let then = game.tick();
        (0..40).for_each(|_| game.step(&[]));
        c.sent_anew(then, Arc::new(game.clone()));
        while c.step(&mut sim, game.tick() - 1) {}
        assert_eq!(sim.game.tick(), then, "what comes after that was sent is not to be seen yet");
        play(&mut c, &mut game, 30);
        while c.step(&mut sim, game.tick()) {}
        assert_eq!((sim.game.tick(), sim.game.state_hash()), (game.tick(), game.state_hash()));
        assert!(c.anew.is_empty());

        // and then one that is earlier than what it had played
        let earlier = game.clone();
        play(&mut c, &mut game, 30);
        c.sent_anew(game.tick(), Arc::new(earlier.clone()));
        assert_eq!(c.film.end, earlier.tick());
        let mut game = earlier;
        play(&mut c, &mut game, 10);
        while c.step(&mut sim, game.tick()) {}
        assert_eq!((sim.game.tick(), sim.game.state_hash(), c.differs), (game.tick(), game.state_hash(), 0));
    }

    /// The file is still being written and is closed: only their own keys open it, and not too early.
    #[test]
    fn it_begins_with_what_their_file_has() {
        let (folder, s) = (Folder::new("later"), secret());
        let mut game = meadow();
        let start = game.tick();
        let mut rec = start_secretly(&folder.0, None, &game, &s);
        play_secretly(&mut rec, &mut game, 90, &s);
        rec.whole(secretly(&game, &s));
        rec.settle();
        assert!(read(&rec.path, Some(&s.key()), &game, true).is_err(), "nobody sees the last minutes");
        assert!(read(&rec.path, None, &game, true).is_err());

        let quarter = u64::from(game.beat().minutes(15));
        play_secretly(&mut rec, &mut game, quarter, &s);
        rec.whole(secretly(&game, &s));
        rec.settle();
        let begun = read(&rec.path, Some(&s.key()), &game, true).unwrap();
        assert!((start..=start + 90).contains(&begun.first.tick()), "{}", begun.first.tick());
        let (mut c, mut sim) = course(&begun.first);
        c.film = begun.film;
        while c.step(&mut sim, game.tick()) {}
        assert_eq!((sim.game.state_hash(), c.differs), (game.state_hash(), 0));
    }
}
