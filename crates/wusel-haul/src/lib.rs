// SPDX-License-Identifier: GPL-3.0-or-later

//! Which goods the carriers of a settlement take first, and who takes them.
//!
//! In the original games the list of the goods decides alone: as long as there are not enough
//! carriers, whoever becomes free takes the first good that somebody wants. Here every transport
//! that waits has a worth: how much the player cares for the good ([`weight`]), how badly the place
//! needs it to go on ([`Job::need`]), and how long it has waited. The one with the most worth *for
//! each step* its carrier has to walk goes first. So a good far down the list gets its carriers too,
//! nobody waits for ever, and nobody crosses the land for what somebody else has beside him.
//!
//! Whole numbers only, and the same result whatever order things are stored in. The work grows
//! with the transports, not with carriers times goods times houses. The numbers below are the best
//! of many that were tried on settlements of 200 to 25,000 people (`examples/haul.rs` of
//! `wusel-game`, `haul_bench` of `wusel-s3`).

mod near;

pub use near::Near;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Column and row of a map whose rows are shifted by half a field each.
pub type Place = (i32, i32);

/// Steps from one place to another.
pub fn steps(a: Place, b: Place) -> i32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if (dx > 0) == (dy > 0) { dx.abs().max(dy.abs()) } else { dx.abs() + dy.abs() }
}

/// A place wants a piece of a good.
#[derive(Clone, Copy, Debug)]
pub struct Job {
    pub good: u8,
    /// Whose share of the good it counts for (the kind of the building), if there are shares.
    pub kind: u16,
    pub to: Place,
    /// Only from this one of the sources.
    pub from: Option<u32>,
    /// Not what lies in a stock already ([`Source::stored`]).
    pub not_stored: bool,
    /// How much the player cares for the good, [`weight`].
    pub weight: u32,
    /// How badly it is needed there, 1 to 300.
    pub need: u32,
    /// Seconds.
    pub waited: u32,
    /// Jobs with the same number are for one building site: when one of them is done, the others
    /// are needed more ([`Town::need`]).
    pub site: Option<u32>,
}

/// Goods of one kind that may be fetched.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub good: u8,
    pub at: Place,
    pub left: u32,
    /// Lies where it was made, and is in the way there: counts as half as far.
    pub fresh: bool,
    /// Lies in a stock.
    pub stored: bool,
}

/// A carrier takes a piece from a source to where it is wanted. All by their numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trip {
    pub job: usize,
    pub source: usize,
    pub carrier: usize,
}

/// Who may have the next piece of a good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    Anyone,
    Nobody,
    Kind(u16),
}

/// What [`plan`] asks and tells the settlement.
pub trait Town {
    /// Who may have the next piece of a good, of the kinds that wait for it.
    fn share(&mut self, good: u8, kinds: &[u16]) -> Share;
    /// Sends somebody. False: it is not possible after all.
    fn send(&mut self, trip: Trip) -> bool;
    /// How badly the good of a job for a site is needed now, after something was sent there.
    fn need(&self, job: usize) -> u32;
}

/// So many places down the list a good counts half as much, twice as many a third …
const HALF: u32 = 8;
/// Whoever has waited so many seconds counts twice as much, after twice as many four times …
const PATIENCE: u32 = 600;
/// The age of a building site counts for each good it lacks, but not more than so many seconds: what
/// it already has should not lie there for long, and yet a new site has its chance. (How long it
/// waits for the next piece of a good counts without an end.)
pub const SITE_AGE: u32 = 600;
/// Steps that every trip takes besides the way: to pick up and put down.
const HANDS: u32 = 8;

/// How much the good at a place of the player's list counts; the first one 256.
pub fn weight(place: usize) -> u32 {
    (256 * HALF / (place as u32 + HALF)).max(1)
}

/// How badly a building site needs what it lacks, of `missing` pieces that are not on their way: a
/// house that lacks little is finished first. `before`: so many other sites get level ground first;
/// until then nobody can use anything there.
pub fn site_need(missing: u32, before: u32) -> u32 {
    4 + 128 * 4 / ((missing + 2) * (4 + before))
}

/// How badly a workshop needs one more, that has so many pieces of the good and gets so many.
pub fn work_need(has: u32, coming: u32) -> u32 {
    16u32.saturating_sub(2 * has + coming).max(1)
}

/// How badly goods that nobody wants should go to a storage; where they pile up, their maker soon
/// has to stop.
pub fn store_need(pile: u32) -> u32 {
    if pile >= 6 { 12 } else { 1 }
}

/// Belongs to a job of the kind that has no shares.
pub const NO_KIND: u16 = u16::MAX;

/// The jobs of one good for one kind, the best first.
struct Queue {
    kind: u16,
    /// Worth, which job, and how often its need had changed: older entries are void.
    jobs: BinaryHeap<(u64, Reverse<u32>, u32)>,
}

struct Ware {
    good: u8,
    queues: Vec<Queue>,
    sources: Near,
    /// Which of all sources they are.
    those: Vec<u32>,
    /// Who may have the next piece; asked once for each.
    share: Option<Share>,
    /// Grows with every change: older notes in the heap of all goods are void.
    version: u32,
    /// Only in turns: its place in the list, how many pieces a turn has, how many were sent.
    turn: (u32, u32, u32),
}

/// What a job is worth for each step; `way`: steps of the carrier, all in all.
fn score(j: &Job, need: u32, way: i32) -> u64 {
    let worth = u64::from(j.weight) * u64::from(need) << 10;
    let (times, rest) = (j.waited / PATIENCE, j.waited % PATIENCE);
    let worth = (worth * u64::from(PATIENCE + rest) / u64::from(PATIENCE)) << times.min(20);
    (worth << 6) / (way.max(0) as u64 + u64::from(HANDS))
}

/// Finds carriers for the jobs until there are no jobs, no goods or no carriers left. The carriers
/// have to come in the order in which they are taken when several are as near.
pub fn plan(jobs: &[Job], sources: &[Source], carriers: &[Place], town: &mut impl Town) {
    go(None, jobs, sources, carriers, town);
}

/// The same, but the goods of a list take turns: from each so many pieces, then the next good, and
/// again from the front until nothing is left. Of the jobs of a good the one with the greatest
/// [`Job::need`] goes first, whatever else it says.
pub fn turns(list: &[(u8, u32)], jobs: &[Job], sources: &[Source], carriers: &[Place], town: &mut impl Town) {
    go(Some(list), jobs, sources, carriers, town);
}

fn go(list: Option<&[(u8, u32)]>, jobs: &[Job], sources: &[Source], carriers: &[Place], town: &mut impl Town) {
    let score = |j: &Job, need: u32, way: i32| if list.is_some() { need.into() } else { score(j, need, way) };
    let mut free = Near::new(carriers.to_vec());
    let mut left: Vec<u32> = sources.iter().map(|s| s.left).collect();
    let mut done = vec![false; jobs.len()];
    let mut need: Vec<(u32, u32)> = jobs.iter().map(|j| (j.need, 0)).collect();
    // where each job is, and those of each site
    let mut lies = vec![(0, 0); jobs.len()];
    let mut sites: Vec<(u32, u32)> = jobs.iter().enumerate().filter_map(|(i, j)| Some((j.site?, i as u32))).collect();
    sites.sort_unstable();
    // by good
    let mut place = [usize::MAX; 256];
    let mut wares: Vec<Ware> = Vec::new();
    for (i, j) in jobs.iter().enumerate() {
        let at = &mut place[usize::from(j.good)];
        if *at == usize::MAX {
            *at = wares.len();
            let turn = list.and_then(|l| l.iter().zip(0..).find(|(x, _)| x.0 == j.good)).map_or((0, 0, 0), |(x, place)| (place, x.1.max(1), 0));
            wares.push(Ware { good: j.good, queues: Vec::new(), sources: Near::new(Vec::new()), those: Vec::new(), share: None, version: 0, turn });
        }
        let queues = &mut wares[*at].queues;
        let q = queues.iter().position(|q| q.kind == j.kind).unwrap_or_else(|| {
            queues.push(Queue { kind: j.kind, jobs: BinaryHeap::new() });
            queues.len() - 1
        });
        lies[i] = (*at, j.kind);
        // (as if everything lay beside it: corrected when it is its turn)
        queues[q].jobs.push((score(j, j.need, 0), Reverse(i as u32), 0));
    }
    for (i, s) in sources.iter().enumerate().filter(|(_, s)| s.left > 0) {
        if let Some(w) = wares.get_mut(place[usize::from(s.good)]) {
            w.those.push(i as u32);
        }
    }
    for w in &mut wares {
        w.sources = Near::new(w.those.iter().map(|&i| sources[i as usize].at).collect());
        // the kinds in an order that does not depend on the jobs'
        w.queues.sort_by_key(|q| q.kind);
    }
    let mut best: BinaryHeap<(u64, Reverse<u8>, usize, u32)> = BinaryHeap::new();
    for i in 0..wares.len() {
        note(&mut wares[i], i, town, &mut best);
    }
    while let Some((_, _, i, version)) = best.pop() {
        if free.left() == 0 {
            return;
        }
        let w = &mut wares[i];
        if version != w.version {
            continue;
        }
        let Some(q) = open(w, town) else { continue };
        let Some((said, Reverse(job), changes)) = w.queues[q].jobs.pop() else { continue };
        let j = &jobs[job as usize];
        if changes != need[job as usize].1 {
            note(&mut wares[i], i, town, &mut best);
            continue;
        }
        let mut others = 0..0;
        let source = match j.from {
            Some(s) => (left[s as usize] > 0).then(|| (s as usize, steps(sources[s as usize].at, j.to))),
            None => {
                let cost = |k: usize, d: i32| match &sources[w.those[k] as usize] {
                    s if s.stored && j.not_stored => i32::MAX,
                    s if s.fresh => d / 2,
                    _ => d,
                };
                w.sources.nearest(j.to, cost).filter(|x| x.1 < i32::MAX).map(|(k, _)| (w.those[k] as usize, steps(sources[w.those[k] as usize].at, j.to)))
            }
        };
        if let Some((s, way)) = source
            && let Some((c, walk)) = free.nearest(sources[s].at, |_, d| d)
        {
            let truly = score(j, need[job as usize].0, way + walk);
            if truly < said {
                w.queues[q].jobs.push((truly, Reverse(job), changes));
            } else if town.send(Trip { job: job as usize, source: s, carrier: c }) {
                free.remove(c);
                w.share = None;
                w.turn.2 += 1;
                left[s] -= 1;
                if left[s] == 0
                    && let Some(k) = w.those.iter().position(|&x| x == s as u32)
                {
                    w.sources.remove(k);
                }
                done[job as usize] = true;
                if let Some(site) = j.site {
                    let from = sites.partition_point(|x| x.0 < site);
                    others = from..from + sites[from..].iter().take_while(|x| x.0 == site).count();
                }
            }
        }
        // (without goods, or not possible: gone from the list until it is asked for again)
        note(&mut wares[i], i, town, &mut best);
        for &(_, k) in &sites[others] {
            let now = town.need(k as usize);
            let (old, changes) = &mut need[k as usize];
            if !done[k as usize] && now > *old {
                (*old, *changes) = (now, *changes + 1);
                let (i, kind) = lies[k as usize];
                if let Some(q) = wares[i].queues.iter_mut().find(|q| q.kind == kind) {
                    q.jobs.push((score(&jobs[k as usize], now, 0), Reverse(k), *changes));
                }
                note(&mut wares[i], i, town, &mut best);
            }
        }
    }
}

/// The queue whose turn it is.
fn open(w: &mut Ware, town: &mut impl Town) -> Option<usize> {
    let waits = |w: &Ware, kind: u16| w.queues.iter().any(|q| q.kind == kind && !q.jobs.is_empty());
    let share = match w.share {
        Some(Share::Kind(k)) if !waits(w, k) => None,
        share => share,
    };
    let share = share.unwrap_or_else(|| {
        let waiting: Vec<u16> = w.queues.iter().filter(|q| q.kind != NO_KIND && !q.jobs.is_empty()).map(|q| q.kind).collect();
        if waiting.is_empty() { Share::Nobody } else { town.share(w.good, &waiting) }
    });
    w.share = Some(share);
    let may = |q: &Queue| q.kind == NO_KIND || share == Share::Anyone || share == Share::Kind(q.kind);
    let tops = (0..w.queues.len()).filter(|&i| may(&w.queues[i]));
    tops.filter_map(|i| Some((w.queues[i].jobs.peek()?, Reverse(i)))).max().map(|x| x.1.0)
}

/// Notes the best of a good among those of all goods.
fn note(w: &mut Ware, i: usize, town: &mut impl Town, best: &mut BinaryHeap<(u64, Reverse<u8>, usize, u32)>) {
    w.version += 1;
    if let Some(q) = open(w, town)
        && let Some(&(score, ..)) = w.queues[q].jobs.peek()
    {
        let (place, pieces, sent) = w.turn;
        let score = if pieces == 0 { score } else { u64::MAX - u64::from(sent / pieces) * 256 - u64::from(place) };
        best.push((score, Reverse(w.good), i, w.version));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Boards (1) and stones (2) for ever, `carriers` who are free each time.
    struct All(Vec<Trip>);

    impl Town for All {
        fn share(&mut self, _: u8, _: &[u16]) -> Share {
            Share::Anyone
        }
        fn send(&mut self, trip: Trip) -> bool {
            self.0.push(trip);
            true
        }
        fn need(&self, job: usize) -> u32 {
            // (twice as much with every piece that is on its way there)
            8 << self.0.iter().filter(|t| t.job / 2 == job / 2).count().min(8)
        }
    }

    fn job(good: u8, to: Place, weight: u32, need: u32, waited: u32) -> Job {
        Job { good, kind: 0, to, from: None, not_stored: false, weight, need, waited, site: None }
    }

    fn source(good: u8, at: Place, left: u32) -> Source {
        Source { good, at, left, fresh: false, stored: false }
    }

    fn sent(jobs: &[Job], sources: &[Source], carriers: &[Place]) -> Vec<Trip> {
        let mut all = All(Vec::new());
        plan(jobs, sources, carriers, &mut all);
        all.0
    }

    #[test]
    fn a_hundred_boards_and_a_hundred_stones() {
        let jobs: Vec<Job> = (0..200).map(|i| job(1 + u8::from(i >= 100), (i % 10 * 3, 20), weight(usize::from(i >= 100)), 8, 0)).collect();
        let sources = [source(1, (14, 0), 100), source(2, (15, 0), 100)];
        let carriers: Vec<Place> = (0..100).map(|i| (i % 30, i / 30)).collect();
        let trips = sent(&jobs, &sources, &carriers);
        assert_eq!(trips.len(), 100);
        let boards = trips.iter().filter(|t| t.source == 0).count();
        assert!((50..=75).contains(&boards), "{boards} boards");
        // nobody twice, nothing twice
        let mut who: Vec<usize> = trips.iter().map(|t| t.carrier).collect();
        let mut what: Vec<usize> = trips.iter().map(|t| t.job).collect();
        (who.sort(), what.sort());
        (who.dedup(), what.dedup());
        assert_eq!((who.len(), what.len()), (100, 100));
    }

    #[test]
    fn goods_that_take_turns() {
        // boards are first in the list, and of coal two are sent in each turn
        let jobs: Vec<Job> = (0..30).map(|i| job(1 + i / 10, (3 * i32::from(i % 10), 20), 1, 1 + u32::from(i % 10), 0)).collect();
        let sources = [source(1, (4, 0), 10), source(2, (5, 0), 10), source(3, (6, 0), 10)];
        let mut all = All(Vec::new());
        turns(&[(1, 1), (3, 2), (2, 1)], &jobs, &sources, &[(4, 4); 18], &mut all);
        let goods: Vec<u8> = all.0.iter().map(|t| jobs[t.job].good).collect();
        assert_eq!(goods, [1, 3, 3, 2, 1, 3, 3, 2, 1, 3, 3, 2, 1, 3, 3, 2, 1, 3]);
        // of each good the greatest need first
        assert_eq!(all.0.iter().filter(|t| t.source == 0).map(|t| t.job).collect::<Vec<_>>(), [9, 8, 7, 6, 5]);
    }

    #[test]
    fn the_last_good_waits_but_not_for_ever() {
        let first = job(1, (5, 5), weight(0), 16, 0);
        let last = |waited| job(9, (5, 5), weight(29), 4, waited);
        let sources = [source(1, (0, 0), 9), source(9, (0, 0), 9)];
        let one = |jobs: [Job; 2]| sent(&jobs, &sources, &[(0, 0)])[0].job;
        assert_eq!(one([first, last(0)]), 0);
        assert_eq!(one([first, last(3600)]), 1);
        // a far place that hardly needs the last good of the list: before a workshop without the
        // first one after 100 minutes
        let least = Job { weight: weight(40), need: 1, waited: 10 * PATIENCE, ..last(0) };
        assert!(score(&least, 1, 60) > score(&first, 16, 0));
    }

    #[test]
    fn boards_and_stones_for_the_same_site() {
        // boards lie near the first site, stones near the second, there is one of each
        let at = |good, x, site| Job { site: Some(site), ..job(good, (x, 0), 256, 8, 0) };
        let jobs = [at(1, 10, 0), at(2, 10, 0), at(1, 30, 1), at(2, 30, 1)];
        let trips = sent(&jobs, &[source(1, (8, 0), 1), source(2, (32, 0), 1)], &[(20, 0); 9]);
        let who: Vec<usize> = trips.iter().map(|t| t.job / 2).collect();
        assert!(who.len() == 2 && who[0] == who[1], "{who:?}");
        // (without the site each would have gone where it is nearest)
        let apart = jobs.map(|j| Job { site: None, ..j });
        let trips = sent(&apart, &[source(1, (8, 0), 1), source(2, (32, 0), 1)], &[(20, 0); 9]);
        assert_eq!(trips.len(), 2);
        assert_ne!(trips[0].job / 2, trips[1].job / 2);
    }

    #[test]
    fn whoever_stands_beside_it_goes() {
        let jobs = [job(1, (100, 0), 16, 8, 0), job(1, (4, 0), 16, 8, 0)];
        let sources = [source(1, (98, 0), 1), source(1, (2, 0), 1)];
        let trips = sent(&jobs, &sources, &[(1, 0), (97, 0)]);
        assert_eq!(trips.len(), 2);
        assert!(trips.contains(&Trip { job: 0, source: 0, carrier: 1 }) && trips.contains(&Trip { job: 1, source: 1, carrier: 0 }));
    }
}
