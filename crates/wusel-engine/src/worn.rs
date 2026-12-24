// SPDX-License-Identifier: GPL-3.0-or-later

//! The colours people chose for a match of Settlers IV: everything of a player is drawn in the
//! one they wear, not in that of their number.

use wusel_formats::gfx::{PLAYER_COLORS, player_color};
use wusel_match::Match;

/// How many colours the game's own flags, arms and buttons come in.
const DRAWN: usize = 8;

/// The number of everybody's colour (`player_color`). Players are counted from 0. Without a
/// match (menus) everybody has that of their number.
#[derive(Debug, Clone, Default)]
pub struct Worn(Vec<u8>);

impl Worn {
    pub fn of(m: &Match) -> Self {
        Self((1..=m.players()).map(|p| m.color(p)).collect())
    }

    pub fn color(&self, player: u8) -> u8 {
        self.0.get(usize::from(player)).copied().unwrap_or(player)
    }

    pub fn rgb(&self, player: u8) -> [u8; 3] {
        player_color(self.color(player).into())
    }

    /// For flags and arms, which are drawn in eight colours: the player's, or the one most like it.
    pub fn drawn(&self, player: u8) -> usize {
        let own = usize::from(self.color(player));
        if own < DRAWN {
            return own;
        }
        let far = |c: &[u8; 3]| c.iter().zip(self.rgb(player)).map(|(a, b)| (i32::from(*a) - i32::from(b)).pow(2)).sum::<i32>();
        (0..DRAWN).min_by_key(|n| far(&PLAYER_COLORS[*n])).unwrap_or(0)
    }

    /// The same for the players of one page of a list, eight at most: no two alike.
    pub fn listed(&self, players: impl Iterator<Item = u8>) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        let players: Vec<u8> = players.take(DRAWN).collect();
        // (whoever really has one of the eight keeps it)
        let own: Vec<usize> = players.iter().map(|p| usize::from(self.color(*p))).filter(|c| *c < DRAWN).collect();
        for p in players {
            let mine = usize::from(self.color(p)) < DRAWN;
            let free = |c: &usize| !out.contains(c) && (mine || !own.contains(c));
            let like = Some(self.drawn(p)).filter(free);
            out.push(like.or_else(|| (0..DRAWN).find(free)).unwrap_or(0));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_wears_what_they_chose() {
        let plain = Worn::default();
        assert_eq!((plain.color(3), plain.rgb(3), plain.drawn(3)), (3, PLAYER_COLORS[3], 3));
        assert_eq!(plain.listed(0..8), [0, 1, 2, 3, 4, 5, 6, 7]);
        // brown, blue, red, dark green
        let worn = Worn(vec![9, 1, 0, 14]);
        assert_eq!((worn.color(0), worn.rgb(1)), (9, PLAYER_COLORS[1]));
        assert!(worn.drawn(0) < DRAWN && worn.drawn(1) == 1);
        let listed = worn.listed(0..4);
        assert_eq!(listed[1..3], [1, 0]);
        let mut different = listed.clone();
        different.sort_unstable();
        different.dedup();
        assert_eq!(different.len(), 4, "{listed:?}");
    }
}
