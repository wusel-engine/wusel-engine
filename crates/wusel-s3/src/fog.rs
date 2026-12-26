// SPDX-License-Identifier: GPL-3.0-or-later

//! What every player sees and has seen. The fog hides things from the player
//! only; the rules do not ask it.

use crate::geo::{Circle, Pos};
use crate::read::Reader;
use crate::rows::Rows;
use crate::state::World;
use crate::timer::{SLICE, Task};
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;

/// Every player's view is brought up to date once in this time.
const PERIOD: u32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    Unknown,
    /// Seen before: the land, but not what moves on it.
    Explored,
    Visible,
}

/// One bit per tile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Bits(Pieces<u64>);

impl Bits {
    fn new(tiles: usize) -> Self {
        Bits(Pieces::of(0, tiles.div_ceil(64)))
    }

    fn get(&self, tile: usize) -> bool {
        self.0.get(tile / 64).is_some_and(|w| w >> (tile % 64) & 1 == 1)
    }

    /// Is any of the `count` tiles from `from` on set? 1 to 64.
    fn any(&self, from: usize, count: usize) -> bool {
        let (word, bit) = (from / 64, from % 64);
        let part = |w: usize| self.0.get(w).copied().unwrap_or(0);
        let bits = part(word) >> bit | if bit > 0 { part(word + 1) << (64 - bit) } else { 0 };
        bits & (u64::MAX >> (64 - count.clamp(1, 64))) != 0
    }

    fn set(&mut self, tile: usize) {
        if let Some(w) = self.0.get_mut(tile / 64) {
            *w |= 1 << (tile % 64);
        }
    }

    /// Sets `from` to `to`, both included.
    fn set_range(&mut self, from: usize, to: usize) {
        let (first, last) = (from / 64, to / 64);
        let (begin, end) = (u64::MAX << (from % 64), u64::MAX >> (63 - to % 64));
        // (most of it is seen by others, too, and writing takes longer than looking)
        let mut add = |w: usize, bits: u64| {
            if self.0[w] & bits != bits {
                self.0[w] |= bits;
            }
        };
        if first == last {
            add(first, begin & end);
        } else {
            add(first, begin);
            (first + 1..last).for_each(|w| add(w, u64::MAX));
            add(last, end);
        }
    }

    fn add(&mut self, other: &Bits) {
        self.0.join(&other.0, |a, b| a | b);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fog {
    /// By player; empty for those who do not play.
    explored: Vec<Bits>,
    /// Follows from who stands where, so it is not saved.
    #[serde(skip)]
    visible: Vec<Bits>,
    /// What somebody sees who sees nothing. Everybody's view shares with it what is dark there.
    #[serde(skip)]
    dark: Bits,
    /// By player: where the view has changed.
    #[serde(skip)]
    news: Vec<Rows>,
    /// Whose view is next.
    next: u8,
    eyes: Vec<Eye>,
}

/// A spell lets a team see something for some time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Eye {
    player: u8,
    /// The whole map if there is none.
    circle: Option<Circle>,
    until: u32,
}

impl Fog {
    pub fn new(tiles: usize, playing: &[bool]) -> Self {
        let dark = Bits::new(tiles);
        let bits = || playing.iter().map(|&p| if p { dark.clone() } else { Bits::default() }).collect();
        Fog { explored: bits(), visible: bits(), dark, news: vec![Rows::default(); playing.len()], next: 0, eyes: Vec::new() }
    }

    pub(crate) fn open_eye(&mut self, player: u8, circle: Option<Circle>, until: u32) {
        let eye = Eye { player, circle, until };
        if !self.eyes.contains(&eye) {
            self.eyes.push(eye);
        }
    }

    /// The player sees everything from now on.
    pub(crate) fn lifted(&mut self, player: u8, height: i32) {
        if let Some(news) = self.news.get_mut(player as usize) {
            news.add(0..=height.max(1) as usize - 1);
        }
    }

    pub(crate) fn view(&self, player: u8, tile: usize) -> View {
        let has = |bits: &Vec<Bits>| bits.get(player as usize).is_some_and(|b| b.get(tile));
        if has(&self.visible) {
            View::Visible
        } else if has(&self.explored) {
            View::Explored
        } else {
            View::Unknown
        }
    }
}

impl<'a> Reader<'a> {
    /// Where [`Reader::view`] of a player has changed.
    pub fn view_changed(self, player: u8) -> &'a Rows {
        static NOTHING: Rows = Rows::NONE;
        self.s.fog.news.get(player as usize).unwrap_or(&NOTHING)
    }

    /// What `player` sees at `p`.
    pub fn view(self, player: u8, p: Pos) -> View {
        match self.tile(p) {
            None => View::Unknown,
            Some(_) if !self.s.options.fog => View::Visible,
            Some(_) if self.s.players.get(player as usize).is_some_and(|p| p.sees_all) => View::Visible,
            Some(tile) => self.s.fog.view(player, tile),
        }
    }

    /// Has `player` seen any of the `count` tiles to the right from `p` on, `p` included? All of
    /// them are on the map, and at most 64.
    pub fn knows_some(self, player: u8, p: Pos, count: u32) -> bool {
        let sees = !self.s.options.fog || self.s.players.get(player as usize).is_some_and(|p| p.sees_all);
        let any = |bits: &[Bits], tile| bits.get(player as usize).is_some_and(|b| b.any(tile, count as usize));
        let fog = &self.s.fog;
        self.tile(p).is_some_and(|tile| sees || any(&fog.explored, tile) || any(&fog.visible, tile))
    }
}

impl World<'_> {
    pub(crate) fn fog_turn(&mut self) {
        let count = self.s.players.len().max(1) as u32;
        let now = self.s.now;
        self.s.fog.eyes.retain(|e| e.until > now);
        // Everybody has a turn once in a period: with more players than slices several at a time.
        let at_once = count.div_ceil(PERIOD / SLICE);
        let circles = self.circles();
        for _ in 0..at_once {
            let player = self.s.fog.next;
            self.s.fog.next = ((u32::from(player) + 1) % count) as u8;
            self.look_around(player, &circles);
            if let (Some(e), Some(v)) =
                (self.s.fog.explored.get_mut(player as usize), self.s.fog.visible.get(player as usize))
            {
                e.add(v);
            }
        }
        self.s.timer.add(Task::Fog, PERIOD * at_once / count);
    }

    /// What everybody's buildings and people look over, by player.
    fn circles(&self) -> Vec<Vec<Circle>> {
        let mut all = vec![Vec::new(); self.s.players.len()];
        if self.s.options.fog {
            let buildings = self.s.buildings.iter().map(|b| (b.player, Circle::new(b.pos, b.view_distance(&self.s.numbers))));
            let on_map = self.s.movables.iter().filter(|m| m.aboard.is_none());
            let people = on_map.map(|m| (m.player, Circle::new(m.pos, self.s.numbers.person(m.kind).sight)));
            for (player, circle) in buildings.chain(people).filter(|(_, c)| c.radius > 0) {
                if let Some(of) = all.get_mut(usize::from(player)) {
                    of.push(circle);
                }
            }
        }
        all
    }

    /// Finds out anew what a player and the allies see; `circles`: see [`World::circles`].
    fn look_around(&mut self, player: u8, circles: &[Vec<Circle>]) {
        if !self.s.options.fog || !self.s.players.get(player as usize).is_some_and(|p| p.playing) {
            return;
        }
        let is_friend = |p: u8| usize::from(p) < self.s.players.len() && self.same_team(p, player);
        let friends = circles.iter().enumerate().filter(|(p, _)| is_friend(*p as u8));
        let eyes = || self.s.fog.eyes.iter().filter(|e| is_friend(e.player));
        let seen_by_spells = eyes().filter_map(|e| e.circle).filter(|c| c.radius > 0);
        let circles: Vec<Circle> = friends.flat_map(|(_, c)| c.iter().copied()).chain(seen_by_spells).collect();
        let sees_all = eyes().any(|e| e.circle.is_none());
        let (width, height) = self.g.size();
        let mut bits = self.s.fog.dark.clone();
        if sees_all {
            bits.0.fill(u64::MAX);
        } else if self.g.inside(Pos::new(-1, -1)) {
            // the map goes around
            for tile in circles.into_iter().flat_map(Circle::places).filter_map(|p| self.tile(p)) {
                bits.set(tile);
            }
        } else {
            for (y, from, to) in circles.into_iter().flat_map(Circle::rows) {
                let (from, to) = (from.max(0), to.min(width - 1));
                if (0..height).contains(&y) && from <= to {
                    bits.set_range((from + y * width) as usize, (to + y * width) as usize);
                }
            }
        }
        let fog = &mut self.s.fog;
        let (Some(visible), Some(news)) = (fog.visible.get_mut(player as usize), fog.news.get_mut(player as usize)) else { return };
        let mut changed: Option<(usize, usize)> = None;
        for (i, new, old) in bits.0.differences(&visible.0) {
            let differ = new ^ old;
            let row = |bit: u32| (i * 64 + bit as usize) / width as usize;
            let (first, last) = (row(differ.trailing_zeros()), row(63 - differ.leading_zeros()));
            // most changes touch the row of the one before
            match &mut changed {
                Some(c) if first <= c.1 + 1 => c.1 = last,
                _ => {
                    if let Some((a, b)) = changed.replace((first, last)) {
                        news.add(a..=b);
                    }
                }
            }
        }
        if let Some((a, b)) = changed {
            news.add(a..=b.min(height as usize - 1));
        }
        *visible = bits;
    }

    /// After loading a game.
    pub(crate) fn restore_view(&mut self) {
        let (width, height) = self.g.size();
        let tiles = (width * height) as usize;
        let dark = Bits::new(tiles);
        self.s.fog.explored.iter_mut().for_each(|e| e.0.share(&dark.0));
        self.s.fog.visible =
            self.s.players.iter().map(|p| if p.playing { dark.clone() } else { Bits::default() }).collect();
        self.s.fog.dark = dark;
        self.s.fog.news = vec![Rows::default(); self.s.players.len()];
        let circles = self.circles();
        for player in 0..self.s.players.len() {
            self.look_around(player as u8, &circles);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_of_bits() {
        for (from, to) in [(0, 0), (3, 60), (63, 64), (10, 200), (64, 127), (128, 255)] {
            let (mut a, mut b) = (Bits::new(256), Bits::new(256));
            a.set_range(from, to);
            (from..=to).for_each(|i| b.set(i));
            assert_eq!(a, b, "{from} {to}");
            assert!(a.get(from) && a.get(to) && (to == 255 || !a.get(to + 1)));
            for (first, count) in (0..256).flat_map(|i| [1, 8, 13, 64].map(|n| (i, n))) {
                assert_eq!(a.any(first, count), (first..256.min(first + count)).any(|i| a.get(i)), "{first} {count}");
            }
        }
    }
}
