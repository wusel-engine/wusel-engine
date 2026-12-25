// SPDX-License-Identifier: GPL-3.0-or-later

//! What the originals let people do who know the right words: win at once, give an order to the
//! script of the map, see everything.
//!
//! Every cheat is an [`Order`], so that it happens on every machine in the same tick and replays
//! repeat it. It does something only where the match allows cheats: when somebody plays alone, or
//! when the rules of a network game say so. From the moment somebody has switched them on, a match
//! counts for nothing outside itself ([`Cheats::used`]).

use crate::ai::{Cheat, Gift};
use crate::sandbox::Change;
use crate::{GameId, Match, Order, Part};
use serde::{Deserialize, Serialize};
use wusel_players::Players;

/// Stands before the name of whoever has the debug view, wherever others read the name.
pub const MARK: &str = "[DEBUG] ";

pub fn is_marked(name: &str) -> bool {
    name.starts_with(MARK.trim_end())
}

/// The name with [`MARK`], which it may have already.
pub fn marked(name: &str) -> String {
    if is_marked(name) { name.to_owned() } else { format!("{MARK}{name}") }
}

/// Longer lines are no orders for a script.
const LINE: usize = 500;

/// One of them. New ones come last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trick {
    /// Switches the others on or off for this player.
    Switch(bool),
    /// The whole map is shown, or again only what is known. Only the screens ask for it: what is
    /// explored stays as it is.
    Sight(bool),
    /// The team of the player has won.
    Win,
    /// A line for the script of the map (Settlers IV).
    Script(String),
    /// A headquarters in nobody's land, with goods and people (Settlers II). As the only game of the
    /// match counts places.
    Headquarters { at: [u16; 2] },
    /// Looks at what the others have and plan, with the debug view. That changes nothing, but the
    /// match counts no longer. Nothing has to be switched on for it.
    Look,
    /// This player has the debug view from now on. Everybody sees that beside the name, for as long
    /// as there is something of this match ([`Cheats::has_debug_view`]).
    DebugView,
    /// Something for nothing, one of [`Cheat::GIFTS`]: as much as a computer player can get at a
    /// time.
    Gift(Cheat),
    /// Somebody has gone back in time and played on from there. Only the game itself says so
    /// (player 0), on the machine where the match runs.
    Turned,
    /// Houses, people, goods or land for any player, by hand ([`crate::sandbox`]). As the only game
    /// of the match counts places, with several games as Settlers IV does.
    Change { player: u8, at: [u16; 2], change: Change },
}

/// What a match knows of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cheats {
    /// The rules of the match allow them.
    rule: bool,
    /// Somebody plays alone here.
    alone: bool,
    used: bool,
    /// Whose are switched on, and who sees everything: players counted from 1.
    on: Players,
    sight: Players,
    /// Who has, or had, the debug view.
    debug: Players,
}

impl Cheats {
    pub fn allowed(&self) -> bool {
        self.rule || self.alone
    }

    /// The people in the match have agreed on them.
    pub fn is_rule(&self) -> bool {
        self.rule
    }

    /// Somebody has switched them on, now or before: no achievement, no ladder, no best time.
    pub fn used(&self) -> bool {
        self.used
    }

    pub fn on(&self, player: u8) -> bool {
        self.allowed() && self.on.contains(player)
    }

    /// This player has, or had, the debug view in this match.
    pub fn has_debug_view(&self, player: u8) -> bool {
        self.debug.contains(player)
    }

    /// This player's screens show the whole map.
    pub fn sees_all(&self, player: u8) -> bool {
        self.allowed() && self.sight.contains(player)
    }
}

impl Match {
    pub fn cheats(&self) -> &Cheats {
        &self.cheats
    }

    /// The rules of the match: may its players cheat in a network game?
    pub fn agree_on_cheats(&mut self, on: bool) {
        self.cheats.rule = on;
        self.tell_cheats();
    }

    /// Where a match begins or goes on: does somebody play it alone, or over the network? The
    /// cheats are off then, as in the originals, until somebody switches them on.
    pub fn play_alone(&mut self, alone: bool) {
        self.cheats = Cheats { alone, rule: self.cheats.rule, used: self.cheats.used, debug: std::mem::take(&mut self.cheats.debug), ..Cheats::default() };
        self.tell_cheats();
    }

    /// These had the debug view already when the match was arranged.
    pub(crate) fn mark(&mut self, players: impl IntoIterator<Item = u8>) {
        for p in players {
            self.cheats.debug.insert(p);
        }
    }

    /// The name of a player as everybody reads it, wherever there is something of this match.
    pub fn known_as(&self, player: u8, name: &str) -> String {
        if self.cheats.has_debug_view(player) { marked(name) } else { name.to_owned() }
    }

    /// After the tick that the orders were given for.
    pub(crate) fn take_cheats(&mut self, orders: &[(u8, Order)]) {
        self.cheats.used |= orders.iter().any(|(player, order)| *player == 0 && matches!(order, Order::Cheat(Trick::Turned)));
        if !self.cheats.allowed() {
            return;
        }
        for (player, order) in orders {
            if let Order::Cheat(trick) = order
                && *player > 0
                && self.plays(*player)
                && (matches!(trick, Trick::Switch(_) | Trick::Look | Trick::DebugView) || self.cheats.on.contains(*player))
            {
                self.cheat(*player, trick);
            }
        }
    }

    fn cheat(&mut self, player: u8, trick: &Trick) {
        log::info!("player {player} cheats: {trick:?}");
        match trick {
            Trick::Switch(on) => {
                self.cheats.used |= on;
                if *on { self.cheats.on.insert(player) } else { self.cheats.on.remove(player) };
                // (whoever sees the whole map goes on seeing it, as in the originals)
                self.tell_cheats();
            }
            Trick::Look => self.cheats.used = true,
            Trick::DebugView => {
                self.cheats.used = true;
                self.cheats.debug.insert(player);
            }
            // (see `take_cheats`)
            Trick::Turned => {}
            Trick::Sight(true) => _ = self.cheats.sight.insert(player),
            Trick::Sight(false) => _ = self.cheats.sight.remove(player),
            Trick::Win => self.let_win(player),
            Trick::Gift(what) => self.give(player - 1, *what, Gift::most(*what)),
            Trick::Script(line) => {
                if let Some(g) = self.s4_mut()
                    && line.len() <= LINE
                {
                    g.run_line(player, line);
                }
            }
            Trick::Change { player, at, change } => {
                if !self.change(*player, *at, *change) {
                    log::debug!("that is not possible");
                }
            }
            Trick::Headquarters { at } => {
                if let Part::S2(g) = &mut self.part {
                    g.place_free_headquarters(player - 1, wusel_s2::geometry::Pt::new(at[0], at[1]));
                }
            }
        }
    }

    /// The rules of Settlers II ask themselves who may build everything.
    pub(crate) fn tell_cheats(&mut self) {
        let on = if self.cheats.allowed() { self.cheats.on.clone() } else { Players::default() };
        let g = match &mut self.part {
            Part::S2(g) => Some(&mut **g),
            Part::Mixed(m) => m.s2.as_mut(),
            _ => None,
        };
        if let Some(g) = g {
            for (n, p) in (1u8..).zip(&mut g.players) {
                p.all_buildings = on.contains(n);
            }
        }
    }
}

/// What somebody wants to say with a line they have typed alone, in the game they play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Cheat(Trick),
    /// Something that begins like a cheat, but is none now. The originals say nothing about it.
    Nothing,
    Chat,
}

/// The words that switch the cheats of Settlers IV on and off: of the version everybody has now,
/// and of the older ones.
const WORDS_S4: [&str; 6] = ["incubation2", "hannetorben", "mkolp", "mklop", "ympq", "wqsa"];

impl Cheats {
    /// Only for a match alone, or one whose rules allow cheats.
    pub fn read(&self, game: GameId, player: u8, line: &str) -> Said {
        let Some(word) = line.strip_prefix('!').filter(|_| game == GameId::S4 && self.allowed()) else { return Said::Chat };
        let on = self.on(player);
        match word.trim_end() {
            w if WORDS_S4.contains(&w) => Said::Cheat(Trick::Switch(!on)),
            _ if !on => Said::Nothing,
            "win" => Said::Cheat(Trick::Win),
            "" => Said::Nothing,
            line => Said::Cheat(Trick::Script(line.to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        let mut c = Cheats { alone: true, ..Default::default() };
        assert_eq!(c.read(GameId::S4, 1, "hello"), Said::Chat);
        assert_eq!(c.read(GameId::S4, 1, "!win"), Said::Nothing);
        assert_eq!(c.read(GameId::S3, 1, "!incubation2"), Said::Chat);
        assert_eq!(c.read(GameId::S4, 1, "!incubation2"), Said::Cheat(Trick::Switch(true)));
        c.on.insert(1u8);
        assert_eq!(c.read(GameId::S4, 1, "!incubation2"), Said::Cheat(Trick::Switch(false)));
        assert_eq!(c.read(GameId::S4, 1, "!win "), Said::Cheat(Trick::Win));
        let line = "Goods.AddPileEx(100, 100, Goods.BOARD, 8)";
        assert_eq!(c.read(GameId::S4, 1, &format!("!{line}")), Said::Cheat(Trick::Script(line.into())));
        // somebody else has to switch them on, too
        assert_eq!(c.read(GameId::S4, 2, "!win"), Said::Nothing);
        c.alone = false;
        assert_eq!(c.read(GameId::S4, 1, "!win"), Said::Chat);
    }
}
