// SPDX-License-Identifier: GPL-3.0-or-later

//! Moments of a replay worth a look, for the marks on its line of time: where people fought, and
//! where somebody lost houses. They come from the numbers a match notes about everybody once a
//! minute, so the last state in the recording tells about all of it, also what computer players did.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wusel_match::chronicle::Number;
use wusel_match::{Match, Rulebook};
use wusel_net::show::{Film, Shelf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// The player beat more of the others' soldiers than anybody else did then.
    Fight,
    /// Houses of the player are gone, and land with them.
    Loss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    /// Of the match, at most a minute off.
    pub second: u32,
    pub player: u8,
    pub what: What,
}

/// Whoever tears a house down keeps the land, but for a few points where borders meet.
fn is_loss(before: u32, now: u32) -> bool {
    now < before && before - now > before / 50
}

/// All that the numbers of this match tell, in the order it happened.
fn all(m: &Match) -> Vec<Moment> {
    let curve = |p: u8, n: Number| m.chronicle().curve(p, n).collect::<Vec<(u32, u32)>>();
    let mut found = Vec::new();
    let players: Vec<u8> = (1..=m.players()).collect();
    let [beaten, houses, land] = [Number::Beaten, Number::Buildings, Number::Land].map(|n| players.iter().map(|p| curve(*p, n)).collect::<Vec<_>>());
    let minutes = beaten.first().map_or(0, Vec::len);
    for i in 1..minutes {
        // (all of them were counted at the same time)
        let pair = |of: &[Vec<(u32, u32)>], at: usize| of[at].get(i - 1).zip(of[at].get(i)).map_or((0, 0), |(a, b)| (a.1, b.1));
        let Some((minute, _)) = beaten[0].get(i) else { continue };
        let second = minute * 60 - 30;
        let won = |at: usize| { let (a, b) = pair(&beaten, at); b.saturating_sub(a) };
        if let Some(at) = (0..players.len()).max_by_key(|at| (won(*at), usize::MAX - at)).filter(|at| won(*at) > 0) {
            found.push(Moment { second, player: players[at], what: What::Fight });
        }
        for (at, player) in players.iter().enumerate() {
            let ((had, has), (wide, now)) = (pair(&houses, at), pair(&land, at));
            if has < had && is_loss(wide, now) {
                found.push(Moment { second, player: *player, what: What::Loss });
            }
        }
    }
    found
}

/// Looks them up beside everything else, once, and again when more is known.
#[derive(Default)]
pub struct Moments {
    list: Arc<[Moment]>,
    coming: Option<Receiver<Vec<Moment>>>,
    /// As far as the numbers went that were looked at last, in minutes.
    known: u32,
}

impl Moments {
    pub fn of(film: &Film, shelf: &Shelf, book: Rulebook) -> Moments {
        let (tell, coming) = channel();
        let (shelf, end) = (shelf.clone(), film.end);
        let look = move || {
            if let Some(m) = shelf.match_before(end, &book) {
                _ = tell.send(all(&m));
            }
        };
        let begun = std::thread::Builder::new().name("moments".into()).spawn(look);
        Moments { coming: begun.is_ok().then_some(coming), ..Moments::default() }
    }

    /// `m`: the match as it is shown, which may be further than the last state in the recording.
    pub fn tend(&mut self, m: &Match) {
        match self.coming.as_ref().map(Receiver::try_recv) {
            Some(Ok(list)) => {
                (self.list, self.coming) = (list.into(), None);
                self.known = self.list.last().map_or(0, |l| l.second / 60 + 1);
            }
            Some(Err(TryRecvError::Disconnected)) => self.coming = None,
            _ => {}
        }
        let minute = (m.seconds() / 60) as u32;
        if self.coming.is_none() && minute > self.known {
            self.known = minute;
            let seen = all(m);
            if seen.last().map(|l| l.second) > self.list.last().map(|l| l.second) {
                self.list = seen.into();
            }
        }
    }

    pub fn list(&self) -> &Arc<[Moment]> {
        &self.list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_points_are_no_loss() {
        assert!(is_loss(3000, 2400) && is_loss(40, 30));
        assert!(!is_loss(3000, 2990) && !is_loss(3000, 3000) && !is_loss(3000, 3100) && !is_loss(0, 0));
    }

    #[test]
    fn nothing_happens_in_a_new_match() {
        let mut moments = Moments::default();
        assert!(moments.list().is_empty());
        let (tell, coming) = channel();
        moments.coming = Some(coming);
        let fight = Moment { second: 90, player: 2, what: What::Fight };
        tell.send(vec![fight]).unwrap();
        let session = crate::among::placeholder().unwrap();
        let m = session.running();
        moments.tend(m);
        assert_eq!(moments.list()[..], [fight]);
        // (a match that is not as far tells nothing new)
        moments.tend(m);
        assert_eq!(moments.list()[..], [fight]);
    }
}
