// SPDX-License-Identifier: GPL-3.0-or-later

//! Whose computer is too slow for a match, or whose line: everybody reads that with the name, instead of
//! wondering why it goes so slowly.
//!
//! Only the host can tell. It counts the time that the match loses because it has to wait, and for which
//! machine. A guest says with its progress whether it has more ticks than it can run
//! ([`Msg::Progress`](crate::msg::Msg::Progress)): then it is its computer, else its line. Everybody hears what comes
//! out when it changes ([`Msg::Slow`](crate::msg::Msg::Slow)). Nobody has to answer, and nothing of it changes the
//! match. Computer players have no part in it: every machine runs all of them.
//!
//! It is told calmly: only what goes on for some seconds, and it stays until it has been over for some more.
//! Somebody who is not heard at all is another thing ([`Host::waiting_for`](crate::lockstep::Host::waiting_for)).

use crate::lockstep::line;
use crate::msg::Msg;
use std::collections::{BTreeMap, VecDeque};

/// The first protocol whose guests say whether it is their computer.
pub(crate) const PROTOCOL: u32 = 30;
/// So many milliseconds of one standstill count. What lasts longer is no slow machine, but one that is gone.
pub(crate) const STANDS: f32 = 2_500.0;
/// No host names more of them than this.
const MOST: usize = 32;
/// A computer that needs so long for a picture has no time for ticks, either.
const PICTURE: f32 = 200.0;
/// In a fast match so many ticks with one picture are as bad, unless it took no longer than this.
const LEAP: f32 = 10.0;
const SHORT: f32 = 50.0;
/// A match that goes so fast that a guest may be no more milliseconds behind is too fast for any line.
const LEAD: f32 = 200.0;

const SECOND: f32 = 1_000.0;
/// Something is told when in so many seconds (no more than [`GOES`]) …
const COMES: usize = 12;
/// … the match has lost so much: a tenth of them, …
const MUCH: f32 = 1_200.0;
/// … and not at once: it lost at least this in so many of them, which are so far apart. (One standstill
/// goes over four.)
const SOME: f32 = 50.0;
const SECONDS: usize = 3;
const APART: usize = 5;
/// It goes when so many seconds have lost no more than this together.
const GOES: usize = 15;
const LITTLE: f32 = 300.0;

/// The last picture took too long for ticks, of which each lasts `tick` milliseconds. `passed` is in the time of the
/// match, which goes `speed` times as fast as usual (and no more than a second of it goes by with one picture).
pub(crate) fn is_late(passed: f32, speed: f32, tick: f32) -> bool {
    let took = passed / speed;
    took >= PICTURE || took >= SHORT && passed >= LEAP * tick
}

/// A line can be too slow for a match in which a guest may be so many milliseconds behind: others are fast enough.
pub(crate) fn lines_count(lead: f32) -> bool {
    lead >= LEAD
}

/// Why the match has to wait for a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Computer,
    Line,
}

/// Those that the match has to wait for again and again: the number of each machine in the match (0: the host), and
/// what whoever sits there is called.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slow {
    pub computers: Vec<(u32, String)>,
    pub lines: Vec<(u32, String)>,
}

impl Slow {
    pub(crate) fn message(&self) -> Msg {
        Msg::Slow { computers: self.computers.clone(), lines: self.lines.clone() }
    }

    /// As the host has sent it.
    pub(crate) fn heard(computers: Vec<(u32, String)>, lines: Vec<(u32, String)>) -> Slow {
        let named = |all: Vec<(u32, String)>| all.into_iter().take(MOST).map(|(machine, name)| (machine, line(&name))).collect();
        Slow { computers: named(computers), lines: named(lines) }
    }

    pub fn is_empty(&self) -> bool {
        self.computers.is_empty() && self.lines.is_empty()
    }

    /// Why the others wait for this machine.
    pub fn why(&self, machine: u32) -> Option<Why> {
        let has = |all: &[(u32, String)]| all.iter().any(|m| m.0 == machine);
        if has(&self.computers) {
            return Some(Why::Computer);
        }
        has(&self.lines).then_some(Why::Line)
    }
}

/// What the match has lost because of one machine.
#[derive(Debug)]
struct Lost {
    /// Milliseconds in each of the last seconds, because of its computer and of its line; the last one still runs.
    seconds: VecDeque<[f32; 2]>,
    told: Option<Why>,
}

impl Lost {
    fn new() -> Lost {
        Lost { seconds: VecDeque::from([[0.0; 2]]), told: None }
    }

    fn sum(&self, seconds: usize) -> [f32; 2] {
        self.seconds.iter().rev().take(seconds).fold([0.0; 2], |all, s| [all[0] + s[0], all[1] + s[1]])
    }

    /// The match loses time again and again, and much of it.
    fn is_slow(&self) -> bool {
        let [computer, line] = self.sum(COMES);
        let lossy: Vec<usize> = (0..).zip(self.seconds.iter().rev().take(COMES)).filter(|(_, s)| s[0] + s[1] >= SOME).map(|(n, _)| n).collect();
        let apart = lossy.last().zip(lossy.first()).map_or(0, |(last, first)| last - first);
        computer + line >= MUCH && lossy.len() >= SECONDS && apart >= APART
    }

    /// A second is over.
    fn next(&mut self) {
        let [computer, line] = self.sum(GOES);
        let more = if line > computer { Why::Line } else { Why::Computer };
        self.told = match self.told {
            None => self.is_slow().then_some(more),
            Some(_) if computer + line < LITTLE => None,
            // (one that is nearly as much as the other does not turn it to and fro)
            Some(_) if computer.max(line) > 3.0 * computer.min(line) => Some(more),
            told => told,
        };
        self.seconds.push_back([0.0; 2]);
        if self.seconds.len() > GOES {
            self.seconds.pop_front();
        }
    }
}

/// Finds out at the host whom the match waits for. The time in here is that in which the match should run: it stands
/// still in a pause.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    /// How much of the second that runs is over.
    part: f32,
    machines: BTreeMap<u32, Lost>,
}

impl Watch {
    /// The match has lost so many milliseconds because of this machine.
    pub(crate) fn lost(&mut self, machine: u32, why: Why, ms: f32) {
        let lost = self.machines.entry(machine).or_insert_with(Lost::new);
        if let Some(second) = lost.seconds.back_mut() {
            second[why as usize] += ms;
        }
    }

    /// So many milliseconds have gone by.
    pub(crate) fn pass(&mut self, ms: f32) {
        self.part += ms;
        while self.part >= SECOND {
            self.part -= SECOND;
            self.machines.values_mut().for_each(Lost::next);
            self.machines.retain(|_, m| m.told.is_some() || m.sum(GOES) != [0.0; 2]);
        }
    }

    pub(crate) fn forget(&mut self, machine: u32) {
        self.machines.remove(&machine);
    }

    /// The machines that are too slow.
    pub(crate) fn told(&self) -> impl Iterator<Item = (u32, Why)> + '_ {
        self.machines.iter().filter_map(|(machine, m)| Some((*machine, m.told?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is told of machine 1 second by second, when it costs the match so many milliseconds of each.
    fn told(seconds: u32, lost: impl Fn(u32) -> (Why, f32)) -> Vec<Option<Why>> {
        let mut watch = Watch::default();
        let mut all = Vec::new();
        for second in 0..seconds {
            let (why, ms) = lost(second);
            for _ in 0..50 {
                watch.lost(1, why, ms / 50.0);
                watch.pass(20.0);
            }
            all.push(watch.told().next().map(|t| t.1));
        }
        all
    }

    /// How often it changes what is told.
    fn changes(all: &[Option<Why>]) -> usize {
        all.windows(2).filter(|w| w[0] != w[1]).count()
    }

    #[test]
    fn it_comes_after_some_seconds_and_goes_late() {
        // too slow from second 5 to 30: three quarters of the speed
        let all = told(60, |s| (Why::Computer, if (5..30).contains(&s) { 250.0 } else { 0.0 }));
        let first = all.iter().position(Option::is_some).unwrap();
        let last = all.iter().rposition(Option::is_some).unwrap();
        assert!((9..=12).contains(&first), "{first}");
        assert!((40..=45).contains(&last), "{last}");
        assert_eq!(changes(&all), 2);
        assert!(all[first..=last].iter().all(|t| *t == Some(Why::Computer)));
        // a little slower is not worth a word
        assert_eq!(changes(&told(60, |_| (Why::Computer, 70.0))), 0);
    }

    #[test]
    fn a_hiccup_is_not_told() {
        for long in [300.0, 1000.0] {
            // (a standstill counts for two and a half seconds at most)
            let all = told(60, |s| (Why::Line, if (20..23).contains(&s) { long } else { 0.0 }));
            assert_eq!(changes(&all), 0, "{long}");
        }
        // one every now and then
        assert_eq!(changes(&told(120, |s| (Why::Computer, if s % 15 == 0 { 800.0 } else { 0.0 }))), 0);
    }

    #[test]
    fn nothing_flickers() {
        // slow and fast in turn, however long each takes
        for span in 1..13 {
            let all = told(120, |s| (Why::Computer, if s / span % 2 == 0 { 400.0 } else { 0.0 }));
            assert_eq!(changes(&all), 1, "{span}");
        }
        // both at once: it is the one that it was first
        let all = told(120, |s| (if s % 2 == 0 { Why::Computer } else { Why::Line }, if s % 2 == 0 { 300.0 } else { 280.0 }));
        assert_eq!(changes(&all), 1);
        // it turns out to be the line in the end
        let all = told(60, |s| (if s < 20 { Why::Computer } else { Why::Line }, 300.0));
        assert_eq!((changes(&all), all.last()), (2, Some(&Some(Why::Line))));
    }

    /// Of a host that may send anything.
    #[test]
    fn no_endless_list_is_read() {
        let many: Vec<_> = (0..1000).map(|n| (n, "a\n".repeat(200))).collect();
        let slow = Slow::heard(many.clone(), many);
        assert_eq!([slow.computers.len(), slow.lines.len()], [MOST; 2]);
        assert!(slow.computers.iter().all(|c| c.1 == "a".repeat(64)));
    }

    #[test]
    fn long_pictures_are_told_from_a_fast_match() {
        let late = |picture: f32, speed: f32| is_late((picture * speed).min(1000.0), speed, 50.0);
        // 60 pictures a second at any speed are in time, …
        assert!(![1.0, 5.0, 10.0, 60.0].iter().any(|speed| late(16.7, *speed)));
        // … and eight are not, however fast the match is
        assert!([5.0, 10.0, 15.0].iter().all(|speed| late(125.0, *speed)));
        assert!(!late(125.0, 1.0) && late(250.0, 1.0));
    }

    #[test]
    fn whoever_leaves_is_forgotten() {
        let mut watch = Watch::default();
        for _ in 0..20 {
            watch.lost(1, Why::Computer, 300.0);
            watch.lost(3, Why::Line, 300.0);
            watch.pass(1000.0);
        }
        assert_eq!(watch.told().collect::<Vec<_>>(), [(1, Why::Computer), (3, Why::Line)]);
        watch.forget(1);
        assert_eq!(watch.told().collect::<Vec<_>>(), [(3, Why::Line)]);
        let slow = Slow { computers: vec![(0, "Alma".into())], lines: vec![(3, "Bernd".into())] };
        assert_eq!([0, 1, 3].map(|m| slow.why(m)), [Some(Why::Computer), None, Some(Why::Line)]);
    }
}
