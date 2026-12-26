//! What a player has set for the economy, taken from one match and given as ordinary orders in
//! another: the order of transport, the shares of goods, weapons, trades and tools. The match
//! itself knows nothing of it.

use crate::game::{Command, Game, PriorityMove};
use crate::ids::settler::{BUILDER, DIGGER};
use serde::{Deserialize, Serialize};

/// Whoever has none of them keeps this many carriers.
const USUAL_CARRIERS: u16 = 5;
/// The trades somebody can ask for, besides builders and diggers.
const SPECIAL: std::ops::RangeInclusive<u16> = 46..=50;

/// One of the things that can be taken along or left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Transport,
    Shares,
    Weapons,
    Trades,
    Tools,
}

pub const PARTS: [Part; 5] = [Part::Transport, Part::Shares, Part::Weapons, Part::Trades, Part::Tools];

impl Part {
    /// For texts and files.
    pub fn key(self) -> &'static str {
        match self {
            Part::Transport => "transport",
            Part::Shares => "shares",
            Part::Weapons => "weapons",
            Part::Trades => "trades",
            Part::Tools => "tools",
        }
    }
}

/// Goods, houses and trades by the game's own numbers. What is as usual is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habits {
    /// All goods, the first one is carried first.
    pub transport: Vec<u8>,
    /// House, good and how much of it the house gets, 0 to 100.
    pub shares: Vec<(u16, u8, u8)>,
    pub weapons: Weapons,
    /// How many people of a trade there shall be.
    pub trades: Vec<(u16, u16)>,
    /// How many carriers are always kept.
    pub carriers: Option<u16>,
    /// Tools to be made; 100: without end.
    pub tools: Vec<(u8, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weapons {
    /// The smith goes by the shares when nothing is ordered.
    pub by_shares: Option<bool>,
    pub shares: Vec<(u8, u8)>,
    /// Weapons to be made; 100: without end.
    pub orders: Vec<(u8, u8)>,
}

impl Habits {
    pub fn is_usual(&self, part: Part) -> bool {
        match part {
            Part::Transport => self.transport.is_empty(),
            Part::Shares => self.shares.is_empty(),
            Part::Weapons => self.weapons == Weapons::default(),
            Part::Trades => self.trades.is_empty() && self.carriers.is_none(),
            Part::Tools => self.tools.is_empty(),
        }
    }
}

fn numbered(all: &[u8]) -> impl Iterator<Item = (u8, u8)> + '_ {
    all.iter().enumerate().map(|(good, n)| (good as u8, *n))
}

impl Game {
    /// What this player has set. `None`: nobody, or a people that has none of these pages.
    pub fn habits_of(&self, player: u8) -> Option<Habits> {
        let p = self.players.get(usize::from(player).checked_sub(1)?)?;
        let rules = self.rules();
        let usual = rules.transport_order.get(usize::from(p.tribe)).filter(|all| !all.is_empty())?;
        let shares = crate::eco::default_supply(&rules, p.tribe);
        let weapons = crate::production::default_weapon_pct(p.tribe);
        let number = |trade: u16| {
            let wanted = match trade {
                DIGGER => p.want_diggers,
                BUILDER => p.want_builders,
                special => p.want_special.get(usize::from(special - SPECIAL.start())).copied().unwrap_or(0),
            };
            (self.count_settlers(player, trade) as i32 + i32::from(wanted)).clamp(0, u16::MAX.into()) as u16
        };
        Some(Habits {
            transport: if p.transport == *usual { Vec::new() } else { p.transport.clone() },
            shares: p.supply.iter().filter(|(of, n)| shares.get(*of) != Some(*n)).map(|(&(house, good), &n)| (house, good, n)).collect(),
            weapons: Weapons {
                by_shares: (!p.auto_weapons).then_some(false),
                shares: if p.weapon_pct == weapons { Vec::new() } else { numbered(&p.weapon_pct).filter(|w| w.1 > 0 || weapons.get(usize::from(w.0)).is_some_and(|n| *n > 0)).collect() },
                orders: numbered(&p.weapon_orders).filter(|w| w.1 > 0).collect(),
            },
            trades: [DIGGER, BUILDER].into_iter().chain(SPECIAL).map(|t| (t, number(t))).filter(|t| t.1 > 0).collect(),
            carriers: (p.min_carriers != USUAL_CARRIERS).then_some(p.min_carriers),
            tools: numbered(&p.tool_orders).filter(|t| t.1 > 0).collect(),
        })
    }

    /// The orders that set these parts of it for this player. People who are there already stay in
    /// their trade: only more are asked for.
    pub fn orders_for(&self, player: u8, habits: &Habits, parts: &[Part]) -> Vec<Command> {
        let mut all = Vec::new();
        let Some(now) = self.habits_of(player) else { return all };
        let (p, has) = (&self.players[usize::from(player) - 1], |part: Part| parts.contains(&part) && !habits.is_usual(part));
        if has(Part::Transport) {
            all.extend(self.transport_orders(player, &habits.transport));
        }
        if has(Part::Shares) {
            let known = |house: u16| self.building_info(p.tribe, house).is_some();
            let new = habits.shares.iter().filter(|s| known(s.0) && p.supply.get(&(s.0, s.1)) != Some(&s.2));
            all.extend(new.map(|&(btype, good, weight)| Command::SetSupplyWeight { player, btype, good, weight }));
        }
        if has(Part::Weapons) {
            let w = &habits.weapons;
            all.extend(w.by_shares.filter(|on| *on != p.auto_weapons).map(|on| Command::SetAutoWeapons { player, on }));
            all.extend(w.shares.iter().map(|&(good, percent)| Command::SetWeaponPercent { player, good, percent }));
            all.extend(w.orders.iter().map(|&(good, count)| Command::SetWeaponOrder { player, good, count }));
        }
        if has(Part::Trades) {
            all.extend(habits.carriers.map(|count| Command::SetMinCarriers { player, count }));
            for &(stype, wanted) in &habits.trades {
                let there = now.trades.iter().find(|t| t.0 == stype).map_or(0, |t| t.1);
                let delta = wanted.saturating_sub(there).min(i16::MAX as u16) as i16;
                all.extend((delta > 0).then_some(Command::WantSpecialists { player, stype, delta }));
            }
        }
        if has(Part::Tools) {
            all.extend(habits.tools.iter().map(|&(good, count)| Command::SetToolOrder { player, good, count }));
        }
        all
    }

    /// The goods that are out of order go to the top or to the end one after the other, whichever
    /// takes fewer orders.
    fn transport_orders(&self, player: u8, wanted: &[u8]) -> Vec<Command> {
        let now = &self.players[usize::from(player) - 1].transport;
        // (a good this people does not have is nobody's matter, one that is not named stays the last)
        let mut order: Vec<u8> = wanted.iter().copied().filter(|g| now.contains(g)).collect();
        order.extend(now.iter().filter(|g| !wanted.contains(g)));
        let first = in_order(order.iter(), now.iter());
        let last = in_order(order.iter().rev(), now.iter().rev());
        let move_to = move |to: PriorityMove| move |good: u8| Command::MoveTransportPriority { player, good, to };
        if first >= last {
            order[first..].iter().copied().map(move_to(PriorityMove::Bottom)).collect()
        } else {
            order[..order.len() - last].iter().rev().copied().map(move_to(PriorityMove::Top)).collect()
        }
    }
}

/// How many of the first ones of `order` follow each other the same way in `now`.
fn in_order<'a>(order: impl Iterator<Item = &'a u8>, mut now: impl Iterator<Item = &'a u8>) -> usize {
    order.take_while(|good| now.any(|other| other == *good)).count()
}
