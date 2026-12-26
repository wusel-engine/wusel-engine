//! Who has done something to a computer player: hit its people and its towers, burned its houses,
//! taken its land. Whoever goes too far is its enemy at once, also before the time at which it
//! begins to attack by itself. It forgets again. Nothing of that in a peace that was agreed on (nobody
//! can hurt anybody then), nor in campaigns, whose scripts know when somebody attacks.

use super::{PlayerAi, VARS, var};
use crate::game::Game;

/// What it holds against somebody for a field of its land, a hit, somebody dead, a house.
pub(crate) const FIELD: u32 = 1;
pub(crate) const HIT: u32 = 1;
pub(crate) const DEATH: u32 = 5;
pub(crate) const HOUSE: u32 = 20;
/// It goes to war at so much. Whoever is aggressive or peaceful by temper: `Game::set_ai_temper`.
const TOO_MUCH: u16 = 30;
pub(super) const SOON: u16 = 10;
pub(super) const LATE: u16 = 120;
/// It remembers so much of one enemy at most, and forgets a tenth of it in every such time.
const MOST: u16 = 400;
const FORGETS: u32 = 840;
/// Minutes until the first attack by its own will, by level. (The original's are shorter at the
/// middle and the high level.)
const WAITS: [i32; 3] = [75, 60, 45];
/// What an aggressive one waits, in percent of that.
pub(super) const EAGER: i32 = 40;

impl Game {
    /// `by` has done something to `player`. (`much`: how bad that is.)
    pub(crate) fn wrongs(&mut self, player: u8, by: u8, much: u32) {
        if self.tweaks.never_provoked || !self.at_war(player, by) || self.script.setup.campaign {
            return;
        }
        if !self.tweaks.sturdy_computers {
            return;
        }
        let Some(p) = usize::from(player).checked_sub(1).and_then(|i| self.ai.players.get_mut(i)) else { return };
        // (whoever is steered fights when that one says so)
        if p.level == 0 || p.classic || p.steer.is_some() {
            return;
        }
        let at = p.wrongs.binary_search_by_key(&by, |w| w.0).unwrap_or_else(|at| {
            p.wrongs.insert(at, (by, 0));
            at
        });
        let old = &mut p.wrongs[at].1;
        *old = (u32::from(*old) + much).min(MOST.into()) as u16;
    }

    pub(super) fn ai_forgets(&mut self) {
        if self.tick % FORGETS != 0 {
            return;
        }
        for p in &mut self.ai.players {
            p.wrongs.iter_mut().for_each(|w| w.1 -= w.1.div_ceil(10));
            p.wrongs.retain(|w| w.1 > 0);
        }
    }
}

impl PlayerAi {
    /// Whom it attacks because of what they did, the worst of them.
    pub(super) fn provoked_by(&self, g: &Game) -> Option<u8> {
        let enough = if self.patience == 0 { TOO_MUCH } else { self.patience };
        // (whoever has lost, or gone over to its side, is forgiven)
        let bad = self.wrongs.iter().filter(|w| w.1 >= enough && !g.defeated(w.0));
        bad.max_by_key(|w| (w.1, std::cmp::Reverse(w.0))).map(|w| w.0)
    }

    /// Ticks from the beginning of the match until it attacks by its own will. What a script says
    /// counts, and campaigns have the original's times.
    pub(super) fn waits(&self, g: &Game) -> u32 {
        let said = self.var(var::ATTACK_DELAY);
        let level = usize::from(self.level.clamp(1, 3)) - 1;
        let (usual, ours) = (VARS[var::ATTACK_DELAY].3[level], WAITS[level]);
        let minutes = match said {
            _ if !self.sturdy(g) || self.steer.is_some() || g.script.setup.campaign => said,
            _ if said == usual => ours,
            _ if said == usual * EAGER / 100 => ours * EAGER / 100,
            _ => said,
        };
        minutes.max(0) as u32 * 840
    }
}
