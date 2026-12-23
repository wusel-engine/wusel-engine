//! The engine-side part of the Dark Tribe computer player that the Dark
//! Tribe needs to function at all on campaign maps (free mana,recruitment
//! orders). Runs only for computer-controlled Dark Tribe players whose AI
//! is not switched off. The rest of the Dark Tribe AI (squads, farm
//! placement, gardener positions, shaman attacks, manakopter use) belongs
//! to the AI module and uses the `Command::Dark*` entry points; when it
//! implements itself, `dark_ai_enabled` can return false.

use super::{BOWMAN, DARK_GARDENER, ORDER_SLOTS, SHAMAN, SWORDSMAN};
use crate::entity::Kind;
use crate::game::Game;

/// Recruitment agent period (ticks).
const RECRUIT_PERIOD: u32 = 100;

impl Game {
    /// Per-difficulty AI variable of the player's AI level; players
    /// without AI use the script value or default of level 2.
    pub fn ai_var(&self, player: u8, name: &str, default: [i32; 3]) -> i32 {
        let k = crate::ai::VARS
            .iter()
            .position(|v| v.0.eq_ignore_ascii_case(name));
        if let (Some(pa), Some(k)) = (self.ai.players.get(player.wrapping_sub(1) as usize), k) {
            if pa.level > 0 {
                return pa.var(k);
            }
        }
        self.script
            .ai_vars
            .iter()
            .find(|((p, n), _)| *p == player && n.eq_ignore_ascii_case(name))
            .map_or(default, |(_, v)| *v)[1]
    }

    /// The built-in Dark Tribe computer logic runs for this player.
    pub fn dark_ai_enabled(&self, player: u8) -> bool {
        self.tribe_of(player) == crate::military::DARK_TRIBE
            && !self.dark_playable(player)
            && self.ai_level(player) > 0
            && !self
                .script
                .ai_off
                .get(player as usize)
                .copied()
                .unwrap_or(false)
            && !self.defeated(player)
    }

    pub(crate) fn dark_ai_tick(&mut self) {
        for p in 1..=self.players.len() as u8 {
            if !self.dark_ai_enabled(p) {
                continue;
            }
            // only while its temple (or fortress) stands
            if self
                .dark_buildings_of(p, &[super::bt::DARK_TEMPLE, super::bt::FORTRESS])
                .is_empty()
            {
                continue;
            }
            self.dark_extra_mana(p);
            if self.tick % RECRUIT_PERIOD == 37 + p as u32 % 8 {
                self.dark_recruit(p);
            }
        }
    }

    /// every `14·DTExtraManaDelay` ticks while mana is below
    /// `DTExtraManaLimit` (0 = no limit): `+ Base + PerFarm2·⌊√farms⌋`.
    fn dark_extra_mana(&mut self, p: u8) {
        let base = self.ai_var(p, "DTExtraManaBaseAmount", [1, 2, 3]);
        let per = self.ai_var(p, "DTExtraManaAmountPerFarm2", [1, 2, 3]);
        let delay = self.ai_var(p, "DTExtraManaDelay", [60, 60, 60]);
        let limit = self.ai_var(p, "DTExtraManaLimit", [100, 200, 0]);
        if (base <= 0 && per <= 0) || delay <= 0 || self.tick % (14 * delay as u32) != 0 {
            return;
        }
        let mana = self.players[p as usize - 1].mana;
        if limit > 0 && mana >= limit as u32 {
            return;
        }
        let farms = self.mushroom_farms(p) as u32;
        let add = base.max(0) as u32 + per.max(0) as u32 * farms.isqrt();
        let ps = &mut self.players[p as usize - 1];
        ps.mana += add;
        ps.mana_total += add;
    }

    /// recruitment: temple orders ("set to") for gardeners, shamans
    /// and soldiers.
    fn dark_recruit(&mut self, p: u8) {
        if self.players[p as usize - 1].mana < 20 {
            return;
        }
        let (mut sw, mut bw, mut gard, mut sham) = (0i32, 0i32, 0i32, 0i32);
        for e in self.entities.iter() {
            if !e.alive || e.owner != p {
                continue;
            }
            if let Kind::Settler(s) = &e.kind {
                match s.stype {
                    29..=31 => sw += 1,
                    32..=34 => bw += 1,
                    DARK_GARDENER => gard += 1,
                    SHAMAN => sham += 1,
                    _ => {}
                }
            }
        }
        let f = sw + bw;
        let cfg = |g: &Game, n: &str, d: i32| g.ai_cfg(n, d);
        let dp = self.dark_player_ref(p).cloned().unwrap_or_default();
        let mut orders = dp.orders;
        let slot = |t: u16| ORDER_SLOTS.iter().position(|&x| x == t).unwrap();
        let min_f = cfg(self, "DTFightersMin", 10);
        if f >= min_f {
            let target = |g: &Game, pre: &str| {
                let a1 = cfg(g, &format!("{pre}Max1A256"), 16);
                let b1 = cfg(g, &format!("{pre}Max1B"), 0);
                let a2 = cfg(g, &format!("{pre}Max2A256"), 8);
                let b2 = cfg(g, &format!("{pre}Max2B"), 5);
                let max = cfg(g, &format!("{pre}Max"), 21);
                ((a1 * f) >> 8)
                    .saturating_add(b1)
                    .min(((a2 * f) >> 8).saturating_add(b2))
                    .min(max)
            };
            if !dp.no_gardeners {
                let t = target(self, "DTGardener");
                orders[slot(DARK_GARDENER)] = (t - gard).clamp(0, 5) as u8;
            }
            if !dp.no_shamans {
                let t = target(self, "DTShaman");
                orders[slot(SHAMAN)] = (t - sham).clamp(0, 5) as u8;
            }
        }
        let limit = self.ai_var(p, "SoldierLimitAbsolute", [250, 500, 0]);
        if limit <= 0 || f < limit {
            let r = cfg(self, "DTBowmanToSwordsmanRatio256", 128).max(1);
            let (mut osw, mut obw) = (0, 0);
            if bw > (r * sw + 128) >> 8 {
                osw = (bw * 256 / r - sw).clamp(0, 10);
            } else {
                obw = (((r * sw + 128) >> 8) - bw).clamp(0, 10);
            }
            if self.players[p as usize - 1].mana >= 50 {
                osw += 4;
                obw += (4 * r + 128) >> 8;
            }
            orders[slot(SWORDSMAN)] = osw.clamp(0, 99) as u8;
            orders[slot(BOWMAN)] = obw.clamp(0, 99) as u8;
        }
        if let Some(d) = self.dark_player(p) {
            d.orders = orders;
        }
    }
}
