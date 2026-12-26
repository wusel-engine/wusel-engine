// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What a player can set for the economy of one partition. Shares are in
//! percent, so that no fractions are needed.

use super::targets::TargetStock;
use crate::data;
use crate::kinds::{BuildingKind, Good, MovableKind, People};
use crate::numbers::Numbers;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Most tools or weapons that can be ordered at once.
pub const MAX_ORDER: u32 = 99;
/// Largest share that can be set.
pub const MAX_SHARE: u32 = 1000;

/// Weights for a random choice.
// (without a name in the layout, see `wusel_layout::nameless`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shares<T>(Vec<(T, u32)>);

impl<T: Copy + PartialEq> Shares<T> {
    pub fn new(shares: impl IntoIterator<Item = (T, u32)>) -> Self {
        Shares(shares.into_iter().collect())
    }

    pub fn get(&self, what: T) -> u32 {
        self.0.iter().find(|s| s.0 == what).map_or(0, |s| s.1)
    }

    /// False when there is no such share.
    pub fn set(&mut self, what: T, share: u32) -> bool {
        let found = self.0.iter_mut().find(|s| s.0 == what);
        found.map(|s| s.1 = share).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (T, u32)> {
        self.0.iter().copied()
    }

    /// Chooses at random by weight; `None` when all weights are zero.
    pub fn draw(&self, rng: &mut Rng) -> Option<T> {
        self.draw_of(rng, |_| true)
    }

    /// The same among those that `takes_part`.
    pub fn draw_of(&self, rng: &mut Rng, takes_part: impl Fn(T) -> bool) -> Option<T> {
        let shares = || self.0.iter().filter(|s| takes_part(s.0));
        let sum = shares().map(|s| s.1).sum();
        if sum == 0 {
            return None;
        }
        let mut at = rng.below(sum);
        for &(what, share) in shares() {
            if at < share {
                return Some(what);
            }
            at -= share;
        }
        None
    }
}

/// What the smiths make.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Production {
    pub weapon_shares: Shares<Good>,
    pub tool_shares: Shares<Good>,
    /// Ordered numbers; made before anything else.
    pub weapon_orders: Shares<Good>,
    pub tool_orders: Shares<Good>,
}

impl Production {
    fn new(people: People, numbers: &Numbers) -> Self {
        let [sword, special, bow] = people.weapons();
        let none = |goods: &[Good]| Shares::new(goods.iter().map(|&g| (g, 0)));
        Production {
            weapon_shares: Shares::new([bow, special, sword].map(|w| (w, numbers.weapon_share(w)))),
            tool_shares: none(&Good::TOOLS),
            weapon_orders: none(&people.weapons()),
            tool_orders: none(&Good::TOOLS),
        }
    }

    /// Orders are made from the top of the list to its end, as the game's
    /// manual says; JSettlers draws one of them.
    fn next_order(orders: &mut Shares<Good>) -> Option<Good> {
        let (good, amount) = orders.iter().find(|o| o.1 > 0)?;
        orders.set(good, amount - 1);
        Some(good)
    }

    /// The next weapon to make: ordered ones first, then by share those that
    /// `lacks` says.
    pub fn next_weapon(&mut self, rng: &mut Rng, lacks: impl Fn(Good) -> bool) -> Option<Good> {
        Self::next_order(&mut self.weapon_orders).or_else(|| self.weapon_shares.draw_of(rng, lacks))
    }

    /// The next ordered tool. Without orders, a smith makes what is missing
    /// (`World::next_missing_tool`) and then goes by share.
    pub fn next_ordered_tool(&mut self) -> Option<Good> {
        Self::next_order(&mut self.tool_orders)
    }

    /// A tool by share among those that `lacks` says.
    pub fn next_tool_by_share(&self, rng: &mut Rng, lacks: impl Fn(Good) -> bool) -> Option<Good> {
        self.tool_shares.draw_of(rng, lacks)
    }

    /// Orders `amount` of a tool or weapon; false for other goods.
    pub fn order(&mut self, good: Good, amount: u32) -> bool {
        let amount = amount.min(MAX_ORDER);
        self.weapon_orders.set(good, amount) || self.tool_orders.set(good, amount)
    }

    pub fn ordered(&self, good: Good) -> u32 {
        self.weapon_orders.get(good) + self.tool_orders.get(good)
    }

    pub fn set_share(&mut self, good: Good, share: u32) -> bool {
        let share = share.min(MAX_SHARE);
        self.weapon_shares.set(good, share) || self.tool_shares.set(good, share)
    }
}

/// How many people of a profession there may (or must) be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    /// The target is a share of all workers in percent, not a number.
    pub relative: bool,
    pub target: i32,
    /// People counted last time, with those who changed since.
    pub count: i32,
    /// On the way to become one (or, for carriers, to stop being one).
    planned: i32,
}

impl Limit {
    fn percent(target: i32) -> Self {
        Limit { relative: true, target, count: 0, planned: 0 }
    }

    /// People still wanted, in hundredths.
    fn missing(&self, workers: i32) -> i32 {
        let target = if self.relative { self.target * workers } else { self.target * 100 };
        target - 100 * (self.count + self.planned)
    }
}

/// Who may take up which profession.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Professions {
    /// Everyone who works for the partition.
    pub workers: i32,
    /// At least so many carriers are left.
    pub bearers: Limit,
    /// At most so many.
    pub diggers: Limit,
    pub bricklayers: Limit,
}

impl Professions {
    fn new(numbers: &Numbers) -> Self {
        Professions {
            workers: 0,
            bearers: Limit::percent(numbers.kept_bearers),
            diggers: Limit::percent(25),
            bricklayers: Limit::percent(25),
        }
    }
}

impl Professions {
    pub fn limit(&self, kind: MovableKind) -> Option<&Limit> {
        Some(match kind {
            MovableKind::Bearer => &self.bearers,
            MovableKind::Digger => &self.diggers,
            MovableKind::Bricklayer => &self.bricklayers,
            _ => return None,
        })
    }

    fn limit_mut(&mut self, kind: MovableKind) -> Option<&mut Limit> {
        Some(match kind {
            MovableKind::Bearer => &mut self.bearers,
            MovableKind::Digger => &mut self.diggers,
            MovableKind::Bricklayer => &mut self.bricklayers,
            _ => return None,
        })
    }

    /// Whether a carrier may become a `kind`: as long as there are less than the limit, so that
    /// a quarter of 19 people is five, as in the original.
    pub fn allows(&self, kind: MovableKind) -> bool {
        if self.spare_bearers() == 0 {
            return false;
        }
        match kind {
            MovableKind::Digger => self.diggers.missing(self.workers) > 0,
            MovableKind::Bricklayer => self.bricklayers.missing(self.workers) > 0,
            _ => true,
        }
    }

    /// Carriers who may become something else: of 32 among 38 workers 25, if a fifth has to stay.
    pub fn spare_bearers(&self) -> u32 {
        let l = &self.bearers;
        let stay = if l.relative { l.target * self.workers / 100 } else { l.target };
        (l.count + l.planned - stay).max(0) as u32
    }

    /// People of the profession beyond the limit.
    pub fn too_many(&self, kind: MovableKind) -> i32 {
        self.limit(kind).map_or(0, |l| (-l.missing(self.workers) / 100).max(0))
    }

    fn plan(&mut self, kind: MovableKind, by: i32) {
        self.bearers.planned -= by;
        if let Some(l) = self.limit_mut(kind) {
            l.planned += by;
        }
    }

    /// A carrier is on the way to become a `kind`.
    pub fn planned(&mut self, kind: MovableKind) {
        self.plan(kind, 1);
    }

    pub fn failed(&mut self, kind: MovableKind) {
        self.plan(kind, -1);
    }

    pub fn done(&mut self, kind: MovableKind) {
        self.plan(kind, -1);
        self.changed(MovableKind::Bearer, kind);
    }

    /// Somebody changed the profession at once.
    pub fn changed(&mut self, from: MovableKind, to: MovableKind) {
        if let Some(l) = self.limit_mut(from) {
            l.count -= 1;
        }
        if let Some(l) = self.limit_mut(to) {
            l.count += 1;
        }
    }

    /// Adds the people of a partition that was joined to this one.
    pub(super) fn join(&mut self, other: &Professions) {
        self.workers += other.workers;
        let others = [other.bearers, other.diggers, other.bricklayers];
        for (l, o) in [&mut self.bearers, &mut self.diggers, &mut self.bricklayers].into_iter().zip(others) {
            l.count += o.count;
            l.planned += o.planned;
        }
    }

    /// Nobody is counted and nobody is on the way, but the limits stay.
    pub(super) fn forget_people(&mut self) {
        self.reset_count();
        for l in [&mut self.bearers, &mut self.diggers, &mut self.bricklayers] {
            l.planned = 0;
        }
    }

    fn reset_count(&mut self) {
        self.workers = 0;
        for l in [&mut self.bearers, &mut self.diggers, &mut self.bricklayers] {
            l.count = 0;
        }
    }

    pub fn count(&mut self, kind: MovableKind) {
        self.workers += 1;
        if let Some(l) = self.limit_mut(kind) {
            l.count += 1;
        }
    }

    /// Sets a limit, or changes it by `value`; false for professions without.
    pub fn set(&mut self, kind: MovableKind, value: i32, change: bool) -> bool {
        let Some(l) = self.limit_mut(kind) else { return false };
        let target = if change { l.target.saturating_add(value) } else { value };
        l.target = target.clamp(0, if l.relative { 100 } else { 10_000 });
        true
    }

    /// Counts the limit in percent or in people from now on.
    pub fn set_relative(&mut self, kind: MovableKind, relative: bool) -> bool {
        let workers = self.workers;
        let Some(l) = self.limit_mut(kind) else { return false };
        if l.relative != relative {
            l.target = match relative {
                true if workers > 0 => (l.target * 100 / workers).min(100),
                true => 0,
                false => l.target * workers / 100,
            };
            l.relative = relative;
        }
        true
    }
}

/// Buildings that take any good and are served without a share.
pub const STORES: [BuildingKind; 3] = [BuildingKind::Stock, BuildingKind::Harbor, BuildingKind::MarketPlace];

/// Building sites have a share of planks and stones like a kind of building.
/// They stand in the list under a kind that never needs either once it is
/// finished, so that saved games of all versions know it.
pub const SITES: BuildingKind = BuildingKind::LookoutTower;

/// The order of the original's page for the distribution of goods.
const ON_PAGE: [BuildingKind; 21] = {
    use BuildingKind::*;
    [
        SITES, IronMelt, GoldMelt, Weaponsmith, Toolsmith, Mill, Baker, PigFarm, DonkeyFarm, Brewery, MeadBrewery,
        Dockyard, CharcoalBurner, CoalMine, IronMine, GoldMine, SulfurMine, GemsMine, Distillery, PowderMaker,
        StoneMine,
    ]
};

/// Whether a good is asked for at building sites.
pub(crate) fn is_for_sites(good: Good) -> bool {
    matches!(good, Good::Plank | Good::Stone)
}

/// Everything that can be set for a partition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// All goods, the most urgent first.
    pub priorities: Vec<Good>,
    /// Which buildings get how much of the goods with a distribution.
    distribution: Vec<(Good, Shares<BuildingKind>)>,
    pub production: Production,
    /// Goods the stocks take if they are not told otherwise.
    pub stock: Vec<bool>,
    pub professions: Professions,
    /// How much of each good shall lie in stock.
    pub targets: Vec<TargetStock>,
}

impl Settings {
    /// `priorities`: the order in which goods are carried at first. `stone_mine`: whether
    /// there can be mines for stones, which want food, too.
    pub fn new(people: People, numbers: &Numbers, priorities: &[Good], stone_mine: bool) -> Self {
        let distributed = Good::droppable().iter().copied().filter(|g| g.has_distribution());
        Settings {
            priorities: priorities.to_vec(),
            distribution: distributed.filter_map(|g| Some((g, Self::first_shares(people, g, numbers, stone_mine)?))).collect(),
            production: Production::new(people, numbers),
            stock: Good::droppable().iter().map(|&g| numbers.is_stored(g, people)).collect(),
            professions: Professions::new(numbers),
            targets: vec![TargetStock::default(); Good::DROPPABLE],
        }
    }

    /// `None` if there is only one kind of building for the good.
    fn first_shares(people: People, good: Good, numbers: &Numbers, stone_mine: bool) -> Option<Shares<BuildingKind>> {
        let sites = is_for_sites(good).then_some(SITES);
        let users = data::users_of(people, good).filter(|k| stone_mine || *k != BuildingKind::StoneMine);
        let users = sites.into_iter().chain(users);
        let mut shares: Vec<_> = users.map(|k| (k, numbers.share(people, good, k))).collect();
        shares.sort_by_key(|s| ON_PAGE.iter().position(|&k| k == s.0).unwrap_or(ON_PAGE.len()));
        // somebody with a full bar is at the top
        if let Some(full) = shares.iter().position(|s| s.1 == 100) {
            shares[..=full].rotate_right(1);
        }
        (shares.len() > 1).then_some(Shares(shares))
    }

    /// The shares of a good; `None` when it goes to whoever asks first.
    pub fn distribution(&self, good: Good) -> Option<&Shares<BuildingKind>> {
        self.distribution.iter().find(|d| d.0 == good).map(|d| &d.1)
    }

    pub fn set_share(&mut self, good: Good, building: BuildingKind, share: u32) -> bool {
        let found = self.distribution.iter_mut().find(|d| d.0 == good);
        found.is_some_and(|d| d.1.set(building, share.min(MAX_SHARE)))
    }

    /// Sets the order of the goods; false when not every good is there once.
    pub fn set_priorities(&mut self, order: &[Good]) -> bool {
        let mut sorted = order.to_vec();
        sorted.sort();
        let is_native = sorted == Good::droppable()[..Good::NATIVE];
        if !is_native && sorted != Good::droppable() {
            return false;
        }
        self.priorities = order.to_vec();
        self.add_goods();
        true
    }

    /// Orders and saved games from before there were the goods of the peoples
    /// from The Settlers IV do not name these: they come last. Older ones do
    /// not have target stocks either.
    pub(crate) fn add_goods(&mut self) {
        let missing = Good::DEFAULT_PRIORITIES.iter().filter(|g| !self.priorities.contains(g));
        let missing: Vec<Good> = missing.copied().collect();
        self.priorities.extend(missing);
        self.stock.resize(Good::DROPPABLE, false);
        self.targets.resize(Good::DROPPABLE, TargetStock::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_by_weight() {
        let mut rng = Rng::new(3);
        let shares = Shares::new([('a', 0), ('b', 300), ('c', 100)]);
        let draws: Vec<_> = (0..4000).filter_map(|_| shares.draw(&mut rng)).collect();
        let b = draws.iter().filter(|&&d| d == 'b').count();
        assert!(!draws.contains(&'a') && (2850..3150).contains(&b), "{b}");
        assert_eq!(Shares::new([('a', 0)]).draw(&mut rng), None);
    }

    #[test]
    fn orders_come_first() {
        let mut rng = Rng::new(3);
        let mut p = Production::new(People::Roman, &Numbers::default());
        assert!(p.order(Good::Spear, 2) && p.order(Good::Saw, 1) && !p.order(Good::Fish, 1));
        assert_eq!((p.next_weapon(&mut rng, |_| true), p.next_weapon(&mut rng, |_| true)), (Some(Good::Spear), Some(Good::Spear)));
        assert_eq!(p.ordered(Good::Spear), 0);
        assert!(p.next_weapon(&mut rng, |_| true).is_some());
        assert!(p.order(Good::Hammer, 2));
        let made: Vec<_> = std::iter::from_fn(|| p.next_ordered_tool()).collect();
        assert_eq!(made, [Good::Hammer, Good::Hammer, Good::Saw], "from top to bottom");
        assert_eq!(p.next_tool_by_share(&mut rng, |_| true), None);
    }

    #[test]
    fn professions_keep_their_limits() {
        let mut p = Professions::new(&Numbers::default());
        assert!(!p.allows(MovableKind::Digger));
        for _ in 0..20 {
            p.count(MovableKind::Bearer);
        }
        // a quarter of 20 may dig, four must stay carriers
        for _ in 0..5 {
            assert!(p.allows(MovableKind::Digger));
            p.planned(MovableKind::Digger);
        }
        assert!(!p.allows(MovableKind::Digger) && p.allows(MovableKind::Farmer));
        p.done(MovableKind::Digger);
        p.failed(MovableKind::Digger);
        assert!(p.allows(MovableKind::Digger));
        assert_eq!(p.too_many(MovableKind::Digger), 0);
        p.set(MovableKind::Digger, 0, false);
        assert_eq!(p.too_many(MovableKind::Digger), 4);
        p.set_relative(MovableKind::Bearer, false);
        assert_eq!(p.bearers.target, 4);

        // Of 38 people 32 are carriers: 25 may go in the original.
        let mut p = Professions::new(&Numbers::default());
        (0..32).for_each(|_| p.count(MovableKind::Bearer));
        (0..6).for_each(|_| p.count(MovableKind::Farmer));
        assert_eq!(p.spare_bearers(), 25);

        // Five of 19 dig in the original.
        let mut p = Professions::new(&Numbers::default());
        for _ in 0..19 {
            p.count(MovableKind::Bearer);
        }
        for _ in 0..5 {
            assert!(p.allows(MovableKind::Digger));
            p.changed(MovableKind::Bearer, MovableKind::Digger);
        }
        assert!(!p.allows(MovableKind::Digger));
        assert_eq!(p.too_many(MovableKind::Digger), 0);
        p.changed(MovableKind::Bearer, MovableKind::Digger);
        assert_eq!(p.too_many(MovableKind::Digger), 1);
    }

    /// As the original's page shows it, from top to bottom.
    #[test]
    fn shares_at_the_start() {
        use BuildingKind::*;
        use People::*;
        let usual = Numbers::default();
        let list = |people, good| Settings::first_shares(people, good, &usual, false).map_or(Vec::new(), |s| s.iter().collect::<Vec<_>>());
        let coal = [(IronMelt, 100), (GoldMelt, 100), (Weaponsmith, 75), (Toolsmith, 38)];
        assert_eq!(list(Roman, Good::Coal)[..4], coal);
        assert_eq!(list(Asian, Good::Coal)[..5], [&coal[..], &[(Distillery, 50)]].concat());
        assert_eq!(list(Egyptian, Good::Crop), [(Mill, 100), (PigFarm, 100), (DonkeyFarm, 50), (Brewery, 50)]);
        assert_eq!(list(Amazon, Good::Water), [(Baker, 100), (PigFarm, 100), (DonkeyFarm, 50), (MeadBrewery, 50)]);
        assert_eq!(list(Roman, Good::Bread), [(CoalMine, 100), (IronMine, 0), (GoldMine, 0)]);
        assert_eq!(list(Egyptian, Good::Meat), [(IronMine, 100), (CoalMine, 0), (GoldMine, 0), (GemsMine, 0)]);
        assert_eq!(list(Egyptian, Good::Fish), [(GoldMine, 100), (CoalMine, 0), (IronMine, 0), (GemsMine, 100)]);
        assert_eq!(list(Roman, Good::Plank)[..3], [(SITES, 100), (Dockyard, 50), (CharcoalBurner, 25)]);
        assert!(list(Roman, Good::Sword).is_empty());
    }

    #[test]
    fn priorities_must_be_complete() {
        let mut s = Settings::new(People::Roman, &Numbers::default(), &Good::DEFAULT_PRIORITIES, false);
        let mut order = s.priorities.clone();
        order.reverse();
        assert!(s.set_priorities(&order));
        order[0] = order[1];
        assert!(!s.set_priorities(&order));
        let mut old = Good::droppable()[..Good::NATIVE].to_vec();
        old.reverse();
        assert!(s.set_priorities(&old), "a list of an older version");
        assert!(s.priorities.len() == Good::DROPPABLE && s.priorities.starts_with(&old));
        assert!(s.set_share(Good::Coal, BuildingKind::IronMelt, 20));
        assert!(!s.set_share(Good::Coal, BuildingKind::Farm, 20));
    }
}
