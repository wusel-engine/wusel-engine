// Copyright (c) 2015 - 2020
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Mana, what it is spent on, and what spells do to people. Mana comes from
//! the temples ([`crate::building::temple`]). The player spends it on spells,
//! which the priests cast ([`crate::movable::mage`], [`crate::spells`]).
//! Soldiers become better by all the mana that was ever made; that takes
//! nothing away from the spells.

use crate::kinds::{Arm, People};
use crate::numbers::Numbers;
use serde::{Deserialize, Serialize};

/// Highest level of soldiers.
pub const MAX_LEVEL: u8 = 2;
/// Mana to make for the first promotion, for the second after that, and so on:
/// 10, 30, 60, 110, 170 and 200 in all. This and the prices of the spells are
/// the usual ones; a game has its own in [`Numbers`].
pub(crate) const PROMOTIONS: [u32; 6] = [10, 20, 30, 50, 60, 30];

macro_rules! spells {
    ($($(#[$doc:meta])* $id:ident = $price:literal $people:ident $presence:ident;)*) => {
        /// The acts of the gods: eight for each people. The numbers are part
        /// of recorded games, so new ones come at the end. The peoples from The
        /// Settlers IV share some with the others: [`People::spells`].
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum Spell {
            $($(#[$doc])* $id,)*
        }

        impl Spell {
            pub const ALL: &'static [Spell] = &[$(Spell::$id,)*];

            /// Price for the first time, people (none: all) and whether the
            /// priest must go there.
            fn data(self) -> (u32, Option<People>, bool) {
                match self {
                    $(Spell::$id => ($price, spells!(people $people), spells!(presence $presence)),)*
                }
            }
        }
    };
    (people Every) => { None };
    (people $people:ident) => { Some(People::$people) };
    (presence near) => { true };
    (presence far) => { false };
}

spells! {
    /// Shows a place for some seconds.
    RomanEye = 2 Roman far;
    /// Desert becomes grass.
    Irrigate = 4 Roman near;
    /// What a farmer, winegrower or forester plants grows faster.
    GreenThumb = 8 Roman near;
    /// Enemies are half as strong abroad.
    Defeatism = 15 Roman near;
    /// Grass becomes desert.
    Desertification = 20 Egyptian near;
    /// Moor becomes grass.
    DrainMoor = 15 Egyptian near;
    /// Fish becomes meat.
    ConvertFood = 10 Egyptian near;
    BurnForest = 20 Egyptian near;
    /// Snow becomes rock.
    MeltSnow = 10 Asian near;
    SummonStone = 12 Asian near;
    SummonFish = 10 Asian near;
    /// Shows the whole map for some seconds.
    AmazonEye = 30 Amazon far;
    SummonForest = 10 Amazon near;
    /// Enemies cannot move.
    FreezeFoes = 15 Amazon near;
    /// Goods around the priest go to another place.
    SendGoods = 15 Amazon far;
    /// Goods out of nothing.
    Gifts = 10 Every near;
    /// Iron becomes gold.
    Gilding = 15 Roman near;
    /// Mines of others lose half of what is left.
    CurseMountain = 20 Roman near;
    /// Enemies change sides.
    Defect = 60 Roman near;
    /// The own soldiers are twice as strong abroad.
    IncreaseMorale = 25 Egyptian near;
    /// Enemies around the priest find themselves somewhere else.
    SendFoes = 20 Egyptian far;
    /// Bowmen of the enemy become pioneers.
    CurseBowman = 15 Egyptian near;
    /// Stone becomes iron.
    MeltStone = 25 Asian near;
    /// The own soldiers are hurt less.
    Shield = 20 Asian near;
    /// The own swordsmen strike faster.
    MotivateSwordsman = 15 Asian near;
    /// Own people from somewhere else come to the priest at once.
    CallHelp = 10 Asian far;
    /// Gold becomes stone.
    RemoveGold = 10 Amazon near;
    /// Goods from somewhere else come to the priest.
    CallGoods = 2 Amazon far;
    /// The arrows of the enemy do no harm to the own soldiers.
    DestroyArrows = 20 Amazon near;
    /// The own fighters with close weapons are stronger everywhere.
    Bloodlust = 20 Viking near;
    /// Enemies run about and do not fight.
    Fear = 20 Viking near;
    /// Hits the nearest building of an enemy.
    WrathOfThor = 30 Viking near;
    /// Hurts bowmen of the enemy.
    PunishBowmen = 20 Mayan near;
    /// The own soldiers become better ones.
    RaiseRank = 30 Mayan near;
    /// The own miners have food for some time.
    RestockMines = 15 Trojan near;
    /// Doors of the own towers hold longer.
    FortifyDoors = 15 Trojan near;
    /// Nobody attacks the own soldiers until they fight themselves.
    Invisibility = 20 Trojan near;
    /// Soldiers of the enemy become pioneers.
    Pacify = 40 Trojan near;
    /// Hurts soldiers of the enemy.
    Lightning = 25 RomanFour near;
    /// Mountains hold more again.
    MoreResources = 20 RomanFour near;
}

impl People {
    /// What the priests of a people from The Settlers IV can do; `None`: a
    /// people of the game itself has those of [`Spell::data`].
    fn spells(self) -> Option<[Spell; 8]> {
        use Spell::*;
        Some(match self {
            People::Viking => [Gifts, MeltStone, SummonFish, MeltSnow, FreezeFoes, Bloodlust, Fear, WrathOfThor],
            People::Mayan => [Gifts, Gilding, GreenThumb, Desertification, SummonStone, SendFoes, PunishBowmen, RaiseRank],
            People::Trojan => [Gifts, ConvertFood, RomanEye, DrainMoor, RestockMines, FortifyDoors, Invisibility, Pacify],
            People::RomanFour => [Gifts, Gilding, SummonFish, Irrigate, Shield, Lightning, MoreResources, Defect],
            _ => return None,
        })
    }
}

impl Spell {
    /// The usual price for the first time.
    pub fn base_price(self) -> u32 {
        self.data().0
    }

    /// The priest must go to the place, and does not cast it from afar.
    pub fn needs_presence(self) -> bool {
        self.data().2
    }

    pub fn is_known_to(self, people: People) -> bool {
        match people.spells() {
            Some(spells) => spells.contains(&self),
            None => self.data().1.is_none_or(|p| p == people),
        }
    }

    /// The sequence of pictures in the original's file of map objects that
    /// JSettlers plays where [`crate::objects::Effect::Spell`] is; `None`: it
    /// shows nothing.
    pub fn animation(self) -> Option<u16> {
        use Spell::*;
        Some(match self {
            Gifts => 114,
            IncreaseMorale | MotivateSwordsman | Bloodlust | RaiseRank | Invisibility => 115,
            Defeatism | Shield | DestroyArrows | FreezeFoes | Fear | FortifyDoors | Pacify => 116,
            Defect => 119,
            CurseMountain | WrathOfThor | Lightning | PunishBowmen => 120,
            RemoveGold | Gilding | ConvertFood | MeltStone | SendFoes | CallHelp | RestockMines | MoreResources => 121,
            Irrigate => 125,
            RomanEye | AmazonEye => 126,
            Desertification | DrainMoor | MeltSnow => 127,
            _ => return None,
        })
    }

    /// The number of its sound in the original's sound file, if JSettlers
    /// plays one.
    pub fn sound(self) -> Option<u16> {
        use Spell::*;
        Some(match self {
            Gifts => 78,
            RomanEye | AmazonEye => 80,
            RemoveGold | Gilding | ConvertFood | MeltStone | Defect => 95,
            CurseMountain | WrathOfThor | Lightning | PunishBowmen => 100,
            _ => return None,
        })
    }
}

/// The mana of a player and what it was used for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mana {
    pub amount: u32,
    /// All that was ever sacrificed.
    pub made: u32,
    /// Levels of new swordsmen, pikemen and bowmen.
    levels: [u8; 3],
    promotions: u8,
    /// How often each spell was cast, by number.
    casts: Vec<u32>,
    /// A big temple was lost, so new ones please nobody.
    pub(crate) temple_lost: bool,
}

impl Default for Mana {
    fn default() -> Self {
        let casts = vec![0; Spell::ALL.len()];
        Mana { amount: 0, made: 0, levels: [0; 3], promotions: 0, casts, temple_lost: false }
    }
}

impl Mana {
    pub(crate) fn add(&mut self, amount: u32) {
        self.amount = self.amount.saturating_add(amount);
        self.made = self.made.saturating_add(amount);
    }

    /// Saved by a version with fewer spells.
    pub(crate) fn add_spells(&mut self) {
        self.casts.resize(Spell::ALL.len(), 0);
    }

    /// Level of new soldiers of an arm, 0 to [`MAX_LEVEL`].
    pub fn level(&self, arm: Arm) -> u8 {
        self.levels[arm as usize]
    }

    /// What must have been made in all for the next promotion of any arm, see
    /// [`Mana::made`]; `None` when all are done.
    pub fn promotion_price(&self, numbers: &Numbers) -> Option<u32> {
        Some(numbers.promotions.get(..=self.promotions as usize)?.iter().sum())
    }

    /// How much was made since the last promotion could be had, and how much
    /// there is to make from there to the next; `None` when all are done.
    pub fn promotion_progress(&self, numbers: &Numbers) -> Option<(u32, u32)> {
        let step = numbers.promotions.get(self.promotions as usize)?;
        let last = self.promotion_price(numbers)? - step;
        Some((self.made.saturating_sub(last).min(*step), *step))
    }

    /// No arm can be two levels ahead of another.
    pub fn can_promote(&self, arm: Arm, numbers: &Numbers) -> bool {
        let level = self.level(arm);
        level < MAX_LEVEL
            && self.promotion_price(numbers).is_some_and(|p| p <= self.made)
            && self.levels.iter().all(|&l| l >= level)
    }

    /// New soldiers of this arm are better from now on; false if there was not
    /// enough mana or another arm must come first.
    pub(crate) fn promote(&mut self, arm: Arm, numbers: &Numbers) -> bool {
        let done = self.can_promote(arm, numbers);
        if done {
            self.promotions += 1;
            self.levels[arm as usize] += 1;
        }
        done
    }

    /// Every time it costs a part more than the last time, usually a quarter,
    /// and what is left of a point counts as a whole one: 20, 25, 32, 40.
    pub fn price(&self, spell: Spell, numbers: &Numbers) -> u32 {
        let count = self.casts.get(spell as usize).copied().unwrap_or(0);
        let (mut price, percent) = (numbers.spell(spell).mana as u64, 100 + numbers.spell_increase as u64);
        if price == 0 || percent == 100 {
            return price as u32;
        }
        for _ in 0..count {
            price = (price * percent).div_ceil(100);
            if price > u32::MAX as u64 {
                return u32::MAX;
            }
        }
        price as u32
    }

    pub fn can_pay(&self, spell: Spell, numbers: &Numbers) -> bool {
        self.price(spell, numbers) <= self.amount
    }

    pub(crate) fn pay(&mut self, spell: Spell, numbers: &Numbers) -> bool {
        let done = self.can_pay(spell, numbers);
        if done {
            self.amount -= self.price(spell, numbers);
            if let Some(count) = self.casts.get_mut(spell as usize) {
                *count = count.saturating_add(1);
            }
        }
        done
    }
}

/// What a spell does to somebody for some time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Influence {
    /// Strikes twice as fast, and harder.
    Motivated,
    /// Twice as strong abroad.
    Morale,
    /// Half as strong abroad.
    Defeatism,
    /// Is hurt less.
    Shielded,
    /// Arrows do no harm.
    NoArrows,
    /// Cannot move.
    Frozen,
    /// What is planted grows faster.
    GreenThumb,
    /// Stronger everywhere.
    Bloodlust,
    /// Runs about and does not fight.
    Afraid,
    /// Nobody attacks them.
    Invisible,
}

impl Influence {
    pub const ALL: [Influence; 10] = [
        Self::Motivated,
        Self::Morale,
        Self::Defeatism,
        Self::Shielded,
        Self::NoArrows,
        Self::Frozen,
        Self::GreenThumb,
        Self::Bloodlust,
        Self::Afraid,
        Self::Invisible,
    ];

    /// How long it usually works, in milliseconds. A game has its own times:
    /// [`crate::numbers::Magic::duration`].
    pub fn time(self) -> u32 {
        match self {
            Self::Frozen => 15_000,
            Self::GreenThumb => 300_000,
            Self::Afraid => 18_000,
            Self::Invisible => 60_000,
            _ => 25_000,
        }
    }
}

/// The influences somebody is under: when each of them ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Influences([u32; Influence::ALL.len()]);

impl Influences {
    pub fn has(&self, influence: Influence, now: u32) -> bool {
        self.left(influence, now) > 0
    }

    /// Milliseconds until it ends.
    pub fn left(&self, influence: Influence, now: u32) -> u32 {
        self.0[influence as usize].saturating_sub(now)
    }

    pub(crate) fn begin(&mut self, influence: Influence, now: u32, time: u32) {
        self.0[influence as usize] = now + time;
    }

    pub(crate) fn end(&mut self, influence: Influence) {
        self.0[influence as usize] = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_people_has_eight_spells() {
        for &people in People::ALL {
            assert_eq!(Spell::ALL.iter().filter(|s| s.is_known_to(people)).count(), 8, "{people:?}");
        }
        for &spell in Spell::ALL {
            assert!(People::ALL.iter().any(|&p| spell.is_known_to(p)), "{spell:?}");
        }
        let sets: std::collections::BTreeSet<Vec<_>> =
            People::ALL.iter().map(|&p| Spell::ALL.iter().filter(|s| s.is_known_to(p)).collect()).collect();
        assert_eq!(sets.len(), People::COUNT, "nobody has the same as somebody else");
    }

    #[test]
    fn prices_rise() {
        let mut mana = Mana::default();
        let usual = Numbers::default();
        mana.add(1000);
        let mut prices = Vec::new();
        for _ in 0..8 {
            prices.push(mana.price(Spell::Shield, &usual));
            assert!(mana.pay(Spell::Shield, &usual));
        }
        assert_eq!(prices, [20, 25, 32, 40, 50, 63, 79, 99]);
        assert_eq!(mana.amount, 1000 - prices.iter().sum::<u32>());
        // the cheapest: 2, 3, 4, 5, 7
        mana.casts[Spell::CallGoods as usize] = 4;
        assert_eq!((mana.price(Spell::CallGoods, &usual), mana.made), (7, 1000));
        mana.amount = 6;
        assert!(!mana.pay(Spell::CallGoods, &usual));
        assert_eq!(mana.amount, 6);
        // nobody can pay this any more
        mana.casts[Spell::Shield as usize] = 1_000_000;
        assert_eq!(mana.price(Spell::Shield, &usual), u32::MAX);
    }

    #[test]
    fn promotions_go_in_step_and_cost_nothing() {
        let (mut mana, usual) = (Mana::default(), Numbers::default());
        assert!(!mana.promote(Arm::Bowman, &usual));
        let mut made = Vec::new();
        let mut arms = [Arm::Bowman, Arm::Swordsman, Arm::Pikeman].into_iter().cycle();
        while let Some(price) = mana.promotion_price(&usual) {
            made.push(price);
            mana.add(price - 1 - mana.made);
            let arm = arms.next().unwrap();
            assert!(!mana.promote(arm, &usual));
            mana.add(1);
            assert!(mana.promote(arm, &usual));
            assert!(!mana.promote(arm, &usual), "the others come first");
        }
        assert_eq!(made, [10, 30, 60, 110, 170, 200]);
        assert_eq!(mana.promotion_progress(&usual), None);
        assert_eq!((mana.amount, mana.made), (200, 200));
        assert_eq!([Arm::Swordsman, Arm::Pikeman, Arm::Bowman].map(|a| mana.level(a)), [2; 3]);
        mana.add(1000);
        assert!(!mana.promote(Arm::Bowman, &usual));
        // the way from one to the next is shown
        let mut mana = Mana { promotions: 4, ..Mana::default() };
        let progress = [90, 110, 139, 200].map(|made| {
            mana.made = made;
            mana.promotion_progress(&usual).unwrap()
        });
        assert_eq!(progress, [(0, 60), (0, 60), (29, 60), (60, 60)]);
        // what the spells take does not count
        let mut mana = Mana::default();
        mana.add(30);
        assert!(mana.pay(Spell::Shield, &usual));
        assert!(mana.promote(Arm::Pikeman, &usual) && mana.promote(Arm::Bowman, &usual));
        assert_eq!(mana.amount, 10);
    }
}
