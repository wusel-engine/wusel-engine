//! Places for those who have not chosen, and areas that suit the map.

use super::{Area, Kind, Node, Rect, SQUARE, Spots, home};
use crate::setup::Setup;

/// splitmix64: the next number.
fn next(random: &mut u64) -> u64 {
    *random = random.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *random;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Whole square root, rounded down.
fn root(n: u64) -> u32 {
    let mut r = 0u64;
    for bit in (0..32).rev() {
        let more = r | 1 << bit;
        if more * more <= n {
            r = more;
        }
    }
    r as u32
}

impl Spots {
    /// One node with room in every square, the one closest to its middle, with
    /// what the square is worth; not more than `most`, taken evenly.
    fn samples(&self, most: usize) -> Vec<(Node, u32)> {
        let columns = self.width.div_ceil(SQUARE);
        let in_square = |i: usize| {
            let (left, top) = ((i % usize::from(columns)) as u16 * SQUARE, (i / usize::from(columns)) as u16 * SQUARE);
            let middle = (left + SQUARE / 2, top + SQUARE / 2);
            let nodes = (top..(top + SQUARE).min(self.height)).flat_map(|y| (left..(left + SQUARE).min(self.width)).map(move |x| (x, y)));
            let off = |n: &Node| (n.0.abs_diff(middle.0) + n.1.abs_diff(middle.1), n.1, n.0);
            nodes.filter(|n| self.has_room(*n)).min_by_key(off)
        };
        let worth = |i: usize| self.worth.get(i).copied().unwrap_or(0).into();
        let squares = usize::from(columns) * usize::from(self.height.div_ceil(SQUARE));
        let mut all: Vec<_> = (0..squares).filter_map(|i| Some((in_square(i)?, worth(i)))).collect();
        let every = all.len().div_ceil(most.max(1)).max(1);
        if every > 1 {
            all = all.chunks(every).filter_map(|c| c.iter().max_by_key(|(n, worth)| (*worth, std::cmp::Reverse(*n))).copied()).collect();
        }
        all
    }

    /// How far everybody would be from the next one if `n` shared the land
    /// evenly.
    fn elbow_room(&self, n: usize) -> u32 {
        let room = self.room.iter().filter(|r| **r).count() as u64;
        // (land without room for a start lies between them as well)
        let nodes = (room * 2).min(self.room.len() as u64);
        root(nodes / n.max(1) as u64).max(1)
    }
}

impl Setup {
    /// A place for everybody who has none yet: computer players and whoever did
    /// not choose in time. The same for the same `seed`. Whoever has a place
    /// that is not allowed (any more) gets another one. If it is too narrow for
    /// [`Starts::apart`](super::Starts::apart), that becomes less.
    pub fn settle(&mut self, spots: &Spots, seed: u64) -> Result<(), String> {
        self.settle_these(spots, seed, |_, _| true)
    }

    /// The same for computer players alone, before people begin to choose.
    pub fn settle_computers(&mut self, spots: &Spots, seed: u64) -> Result<(), String> {
        self.settle_these(spots, seed, |s, n| s.place(n).is_some_and(|p| p.computer.is_some()))
    }

    pub(super) fn settle_these(&mut self, spots: &Spots, seed: u64, who: impl Fn(&Setup, u8) -> bool) -> Result<(), String> {
        let before = self.clone();
        for n in 1..=self.places.len() as u8 {
            if !self.chooses_start(n) && let Some(p) = self.place_mut(n) {
                p.at = None;
            }
        }
        let players: Vec<u8> = self.players().into_iter().filter(|&n| self.chooses_start(n)).collect();
        for &n in &players {
            if let Some(at) = self.place(n).and_then(|p| p.at)
                && self.may_start(spots, n, at).is_err()
                && let Some(p) = self.place_mut(n)
            {
                p.at = None;
            }
        }
        let new: Vec<u8> = players.into_iter().filter(|&n| who(self, n) && self.place(n).is_some_and(|p| p.at.is_none())).collect();
        if new.is_empty() {
            return Ok(());
        }
        let least = home(spots.game).apart;
        loop {
            let Err(player) = self.spread(spots, &new, seed) else { return Ok(()) };
            if self.starts.apart <= least {
                // as close together as may be; from there everybody looks for something better
                if self.pack(spots, &new) && self.spread(spots, &new, seed).is_ok() {
                    return Ok(());
                }
                *self = before;
                return Err(format!("no room on this land for player {player} to begin"));
            }
            self.starts.apart = (self.starts.apart / 4 * 3).max(least);
            log::info!("too narrow here: people may begin {} from each other", self.starts.apart);
        }
    }

    /// Places for `new` side by side, row by row, which leaves the least land between them: more
    /// people than that do not fit. `false` if they are too many.
    fn pack(&mut self, spots: &Spots, new: &[u8]) -> bool {
        let (w, h) = (i32::from(spots.width), i32::from(spots.height));
        let mut free = spots.room.clone();
        let block = |free: &mut [bool], at: Node, apart: u32| {
            let far = apart as i32;
            for y in i32::from(at.1) - far..=i32::from(at.1) + far {
                let y = if spots.wraps { y.rem_euclid(h) } else { y };
                if !(0..h).contains(&y) {
                    continue;
                }
                let row = y as usize * w as usize;
                for x in 0..w {
                    if free[row + x as usize] && spots.distance(at, (x as u16, y as u16)) < apart {
                        free[row + x as usize] = false;
                    }
                }
            }
        };
        let apart = u32::from(self.starts.apart.max(home(spots.game).apart));
        for n in self.players() {
            if !new.contains(&n) && let Some(at) = self.begins_at(spots, n) {
                block(&mut free, at, apart);
            }
        }
        for &n in new {
            // (the others do not matter here: what is too near to them is not free)
            let mut allowed = self.allowed(spots, n);
            allowed.others.clear();
            let node = |i: usize| ((i % w as usize) as u16, (i / w as usize) as u16);
            let at = free.iter().enumerate().filter(|(_, free)| **free).map(|(i, _)| node(i)).find(|&at| allowed.at(at).is_ok());
            drop(allowed);
            let Some(at) = at else { return false };
            block(&mut free, at, apart);
            self.places[usize::from(n) - 1].at = Some(at);
        }
        true
    }

    /// Gives every one of `new` a place, or tells for whom there was none.
    fn spread(&mut self, spots: &Spots, new: &[u8], seed: u64) -> Result<(), u8> {
        const SAMPLES: usize = 3000;
        const ROUNDS: usize = 3;
        let samples = spots.samples(SAMPLES);
        let wide = spots.elbow_room(self.players().len()).max(self.starts.apart.into());
        let teams = self.teams();
        for round in 0..=ROUNDS {
            for &n in new {
                let mut random = seed ^ u64::from(n) << 32;
                let old = self.places[usize::from(n) - 1].at.take();
                let allowed = self.allowed(spots, n);
                let team = |n: u8| teams[usize::from(n) - 1];
                let score = |at: Node, worth: u32, chance: u32| {
                    let (mut foe, mut friend) = (wide, None::<u32>);
                    for &(other, there) in &allowed.others {
                        let distance = spots.distance(at, there);
                        if team(other) == team(n) {
                            friend = Some(friend.map_or(distance, |f| f.min(distance)));
                        } else {
                            foe = foe.min(distance);
                        }
                    }
                    // away from others; friends beside each other, but with land of their own
                    let friend = friend.map_or(100, |f| 100 * f.min(wide * 2 / 3) / wide - 60 * f.saturating_sub(wide).min(wide) / wide);
                    2 * worth + 500 * foe / wide + friend + chance
                };
                let fits = samples.iter().map(|s| (s, (next(&mut random) % 40) as u32)).filter(|((at, _), _)| allowed.at(*at).is_ok());
                let best = fits.map(|(&(at, worth), chance)| (score(at, worth, chance), at)).max_by_key(|&(s, at)| (s, std::cmp::Reverse(at)));
                let at = best.map(|b| b.1).or(old).or_else(|| {
                    // hardly anything is left: anywhere then
                    let middle = (spots.width / 2, spots.height / 2);
                    spots.nearest(middle, |node| allowed.at(node).is_ok())
                });
                drop(allowed);
                self.places[usize::from(n) - 1].at = at;
                if at.is_none() {
                    new.iter().for_each(|&n| self.places[usize::from(n) - 1].at = None);
                    return Err(n);
                }
            }
            if round == 0 && new.len() == 1 {
                break;
            }
        }
        Ok(())
    }

    /// Areas that suit the map and the teams: halves, thirds or corners of the
    /// land with about the same room in each. Everybody without a team gets one
    /// of his own (see [`Setup::teams`]).
    pub fn suggest_areas(&mut self, spots: &Spots) {
        let all = self.teams();
        let mut teams: Vec<u8> = self.players().iter().filter(|&&n| self.starts.kind == Kind::Map || self.chooses_start(n)).map(|&n| all[usize::from(n) - 1]).collect();
        teams.sort();
        teams.dedup();
        self.starts.areas = divide(spots, teams.len()).into_iter().zip(teams).map(|(rect, team)| Area { team, rect }).collect();
    }
}

/// Where to cut a line of so much room into `n` equal parts: `n + 1` places.
fn cuts(room: &[u32], n: usize) -> Vec<usize> {
    let all: u64 = room.iter().map(|r| u64::from(*r)).sum();
    let mut out = vec![0];
    let mut sum = 0;
    for (i, r) in room.iter().enumerate() {
        sum += u64::from(*r);
        while out.len() < n && sum * n as u64 >= all * out.len() as u64 {
            // (without any room: evenly)
            out.push(if all == 0 { room.len() * out.len() / n } else { i + 1 });
        }
    }
    out.resize(n, room.len());
    out.push(room.len());
    out
}

/// `n` rectangles with about the same room, in rows, with land between them
/// that is nobody's.
fn divide(spots: &Spots, n: usize) -> Vec<Rect> {
    let (w, h) = (usize::from(spots.width), usize::from(spots.height));
    if n == 0 || w == 0 || h == 0 {
        return Vec::new();
    }
    // the rows lie along the longer side
    let lying = w >= h;
    let (long, short) = if lying { (w, h) } else { (h, w) };
    let has = |along: usize, across: usize| spots.room[if lying { across * w + along } else { along * w + across }];
    let rows = root(n as u64) as usize;
    // more of them in the first rows if it does not come out even
    let in_row = |r: usize| n / rows + usize::from(r < n % rows);
    let across: Vec<u32> = (0..short).map(|a| (0..long).filter(|&l| has(l, a)).count() as u32).collect();
    // cut where the rows have room for their areas
    let whole = cuts(&across, n);
    let mut out = Vec::new();
    let mut before = 0;
    for r in 0..rows {
        let (top, bottom) = (whole[before], whole[before + in_row(r)]);
        before += in_row(r);
        let along: Vec<u32> = (0..long).map(|l| (top..bottom).filter(|&a| has(l, a)).count() as u32).collect();
        for c in cuts(&along, in_row(r)).windows(2) {
            let gap = |from: usize, to: usize, side: usize, parts: usize| {
                // a strip along every edge that has a neighbour behind it
                let strip = (side / parts / 10).min((to - from) / 4);
                let first = if from > 0 || (spots.wraps && parts > 1) { strip } else { 0 };
                let last = if to < side || (spots.wraps && parts > 1) { strip } else { 0 };
                (from + first, to - first - last - from)
            };
            let ((l, length), (a, breadth)) = (gap(c[0], c[1], long, in_row(r)), gap(top, bottom, short, rows));
            let rect = |left: usize, top: usize, width: usize, height: usize| Rect { left: left as u16, top: top as u16, width: width as u16, height: height as u16 };
            out.push(if lying { rect(l, a, length, breadth) } else { rect(a, l, breadth, length) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_roots() {
        assert_eq!([0, 1, 3, 4, 24, 25, 1 << 40].map(root), [0, 1, 1, 2, 4, 5, 1 << 20]);
    }

    #[test]
    fn even_cuts() {
        assert_eq!(cuts(&[1; 9], 3), [0, 3, 6, 9]);
        assert_eq!(cuts(&[0, 0, 0, 5, 5, 0], 2), [0, 4, 6]);
        assert_eq!(cuts(&[0; 8], 4), [0, 2, 4, 6, 8]);
        assert_eq!(cuts(&[9, 0, 0], 3).len(), 4);
    }
}
