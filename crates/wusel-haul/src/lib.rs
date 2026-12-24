// SPDX-License-Identifier: GPL-3.0-or-later

//! Which goods the carriers of a settlement take first, and who takes them.
//!
//! In the original games the list of the goods decides alone: as long as somebody wants the first
//! good, whoever becomes free carries that one. Here every transport that waits has a worth: how
//! much the player cares for the good, how badly the place needs it to go on, and how long it has
//! waited. The one with the most worth *for each step* its carrier has to walk goes first. So a
//! good far down the list gets its carriers too, nobody waits for ever, and nobody crosses the
//! land for what somebody else has beside him.
//!
//! Whole numbers only, and the same result whatever order things are stored in. The work grows
//! with the transports, not with carriers times goods times houses.

pub mod ideas;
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

/// A place wants pieces of a good.
#[derive(Clone, Copy, Debug)]
pub struct Job {
    pub good: u8,
    /// So many of them, each worth the same: whoever got one is the first to get the next, so what
    /// there is goes to a few places that can do something with it, not one piece to each.
    pub count: u32,
    /// Whose share of the good it counts for (the kind of the building), if there are shares.
    pub kind: u16,
    pub to: Place,
    /// Only from this one of the sources.
    pub from: Option<u32>,
    /// Not what lies in a stock already ([`Source::stored`]).
    pub not_stored: bool,
    /// How much the player cares for the good, [`weight`].
    pub weight: u32,
    /// How badly it is needed there.
    pub need: u32,
    /// Seconds.
    pub waited: u32,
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
}

/// The numbers of the rule.
#[derive(Clone, Copy, Debug)]
pub struct Numbers {
    /// The first good of the list counts so many times as much as the last one.
    pub first: u32,
    /// After so many seconds a transport counts twice as much, after two times as many three times…
    pub patience: u32,
    /// Steps that every trip takes besides the way: to pick up and put down.
    pub hands: u32,
    // --- only to compare ideas ---
    /// So many places down the list a good counts half as much, twice as many a third …; 0: `first`.
    pub half: u32,
    /// For [`site_need`].
    pub least: u32,
    pub little: u32,
    pub dig: u32,
    /// The way does not count.
    pub no_way: bool,
    /// Waiting counts linearly (1), squared (2) or doubles the worth each time (3).
    pub age: u32,
}

impl Default for Numbers {
    fn default() -> Self {
        Numbers { first: 4, patience: 600, hands: 8, half: 8, least: 4, little: 128, dig: 4, no_way: false, age: 3 }
    }
}

/// How much the good at a place of the player's list counts, in sixteenths of the last one.
pub fn weight(n: &Numbers, place: usize, goods: usize) -> u32 {
    if n.half > 0 {
        return (256 * n.half / (place as u32 + n.half)).max(1);
    }
    let last = goods.saturating_sub(1).max(1) as u32;
    16 + 16 * (n.first - 1) * last.saturating_sub(place as u32) / last
}

/// How badly a building site needs what it lacks, of `missing` pieces that are not on their way: a
/// house that lacks little is finished first. `before`: so many other sites get level ground first;
/// until then nobody can use anything there.
pub fn site_need(n: &Numbers, missing: u32, before: u32) -> u32 {
    n.least + n.little * n.dig / ((missing + 2) * (n.dig + before))
}

/// Belongs to a job of the kind that has no shares.
pub const NO_KIND: u16 = u16::MAX;

/// The jobs of one good for one kind, the best first.
struct Queue {
    kind: u16,
    jobs: BinaryHeap<(u64, Reverse<u32>)>,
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
}

fn score(n: &Numbers, j: &Job, way: i32) -> u64 {
    let (patience, waited) = (u64::from(n.patience), u64::from(j.waited.min(4 * 3600)));
    let worth = u64::from(j.weight) * u64::from(j.need) << 10;
    let worth = match n.age {
        1 => worth * (patience + waited) / patience,
        2 => worth * (patience + waited) / patience * (patience + waited) / patience,
        _ => match waited / patience {
            times @ 0..20 => (worth * (patience + waited % patience) / patience) << times,
            _ => worth << 20,
        },
    };
    let way = if n.no_way { 0 } else { way.max(0) as u64 };
    (worth << 6) / (way + u64::from(n.hands))
}

/// Finds carriers for the jobs until there are no jobs, no goods or no carriers left. The carriers
/// have to come in the order in which they are taken when several are as near.
pub fn plan(n: &Numbers, jobs: &[Job], sources: &[Source], carriers: &[Place], town: &mut impl Town) {
    let mut free = Near::new(carriers.to_vec());
    let mut left: Vec<u32> = sources.iter().map(|s| s.left).collect();
    let mut wanted: Vec<u32> = jobs.iter().map(|j| j.count).collect();
    // by good
    let mut place = [usize::MAX; 256];
    let mut wares: Vec<Ware> = Vec::new();
    for (i, j) in jobs.iter().enumerate() {
        let at = &mut place[usize::from(j.good)];
        if *at == usize::MAX {
            *at = wares.len();
            wares.push(Ware { good: j.good, queues: Vec::new(), sources: Near::new(Vec::new()), those: Vec::new(), share: None, version: 0 });
        }
        let queues = &mut wares[*at].queues;
        let q = queues.iter().position(|q| q.kind == j.kind).unwrap_or_else(|| {
            queues.push(Queue { kind: j.kind, jobs: BinaryHeap::new() });
            queues.len() - 1
        });
        // (as if everything lay beside it: corrected when it is its turn)
        if j.count > 0 {
            queues[q].jobs.push((score(n, j, 0), Reverse(i as u32)));
        }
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
        let Some((said, Reverse(job))) = w.queues[q].jobs.pop() else { continue };
        let j = &jobs[job as usize];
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
            let truly = score(n, j, way + walk);
            if truly < said {
                w.queues[q].jobs.push((truly, Reverse(job)));
            } else if town.send(Trip { job: job as usize, source: s, carrier: c }) {
                free.remove(c);
                w.share = None;
                left[s] -= 1;
                if left[s] == 0
                    && let Some(k) = w.those.iter().position(|&x| x == s as u32)
                {
                    w.sources.remove(k);
                }
                wanted[job as usize] -= 1;
                if wanted[job as usize] > 0 {
                    w.queues[q].jobs.push((truly, Reverse(job)));
                }
            }
        }
        // (without goods, or not possible: gone from the list until it is asked for again)
        note(&mut wares[i], i, town, &mut best);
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
        && let Some(&(score, _)) = w.queues[q].jobs.peek()
    {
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
    }

    fn job(good: u8, to: Place, weight: u32, need: u32, waited: u32) -> Job {
        Job { good, count: 1, kind: 0, to, from: None, not_stored: false, weight, need, waited }
    }

    fn source(good: u8, at: Place, left: u32) -> Source {
        Source { good, at, left, fresh: false, stored: false }
    }

    fn sent(n: &Numbers, jobs: &[Job], sources: &[Source], carriers: &[Place]) -> Vec<Trip> {
        let mut all = All(Vec::new());
        plan(n, jobs, sources, carriers, &mut all);
        all.0
    }

    #[test]
    fn a_hundred_boards_and_a_hundred_stones() {
        let n = Numbers::default();
        let jobs: Vec<Job> = (0..200).map(|i| job(1 + u8::from(i >= 100), (i % 10 * 3, 20), weight(&n, usize::from(i >= 100), 28), 8, 0)).collect();
        let sources = [source(1, (14, 0), 100), source(2, (15, 0), 100)];
        let carriers: Vec<Place> = (0..100).map(|i| (i % 30, i / 30)).collect();
        let trips = sent(&n, &jobs, &sources, &carriers);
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
    fn the_last_good_waits_but_not_for_ever() {
        let n = Numbers::default();
        let first = job(1, (5, 5), weight(&n, 0, 30), 16, 0);
        let last = |waited| job(9, (5, 5), weight(&n, 29, 30), 4, waited);
        let sources = [source(1, (0, 0), 9), source(9, (0, 0), 9)];
        let one = |jobs: [Job; 2]| sent(&n, &jobs, &sources, &[(0, 0)])[0].job;
        assert_eq!(one([first, last(0)]), 0);
        assert_eq!(one([first, last(3600)]), 1);
    }

    #[test]
    fn a_few_places_get_all_they_need() {
        // ten sites lack four boards each, and there are only twelve boards
        let jobs: Vec<Job> = (0..10).map(|i| Job { count: 4, ..job(1, (10 + 3 * i, 0), 16, 8, 0) }).collect();
        let carriers: Vec<Place> = (0..30).map(|i| (i, 1)).collect();
        let trips = sent(&Numbers::default(), &jobs, &[source(1, (0, 0), 12)], &carriers);
        assert_eq!(trips.iter().map(|t| t.job).collect::<Vec<_>>(), [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2]);
    }

    #[test]
    fn whoever_stands_beside_it_goes() {
        let n = Numbers::default();
        let jobs = [job(1, (100, 0), 16, 8, 0), job(1, (4, 0), 16, 8, 0)];
        let sources = [source(1, (98, 0), 1), source(1, (2, 0), 1)];
        let trips = sent(&n, &jobs, &sources, &[(1, 0), (97, 0)]);
        assert_eq!(trips.len(), 2);
        assert!(trips.contains(&Trip { job: 0, source: 0, carrier: 1 }) && trips.contains(&Trip { job: 1, source: 1, carrier: 0 }));
    }
}
