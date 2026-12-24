// Copyright (c) 2015 - 2020
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Mana, what it is spent on, and what spells do to people. Mana comes from
//! the temples ([`crate::building::temple`]). The player spends it on better
//! soldiers or on spells, which the priests cast ([`crate::movable::mage`],
//! [`crate::spells`]).

use crate::kinds::{Arm, People};
use crate::numbers::Numbers;
use serde::{Deserialize, Serialize};

/// Highest level of soldiers.
pub const MAX_LEVEL: u8 = 2;
/// Mana for the first promotion, the second, and so on. This and the prices of
/// the spells are the usual ones; a game has its own in [`Numbers`].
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
    RomanEye = 10 Roman far;
    /// Desert becomes grass.
    Irrigate = 10 Roman near;
    /// What a farmer, winegrower or forester plants grows faster.
    GreenThumb = 15 Roman near;
    /// Enemies are half as strong abroad.
    Defeatism = 15 Roman near;
    /// Grass becomes desert.
    Desertification = 10 Egyptian near;
    /// Moor becomes grass.
    DrainMoor = 10 Egyptian near;
    /// Fish becomes meat.
    ConvertFood = 15 Egyptian near;
    BurnForest = 15 Egyptian near;
    /// Snow becomes rock.
    MeltSnow = 10 Asian near;
    SummonStone = 10 Asian near;
    SummonFish = 15 Asian near;
    /// Shows the whole map for some seconds.
    AmazonEye = 10 Amazon far;
    SummonForest = 10 Amazon near;
    /// Enemies cannot move.
    FreezeFoes = 15 Amazon near;
    /// Goods around the priest go to another place.
    SendGoods = 15 Amazon far;
    /// Goods out of nothing.
    Gifts = 20 Every near;
    /// Iron becomes gold.
    Gilding = 20 Roman near;
    /// Mines of others lose half of what is left.
    CurseMountain = 25 Roman near;
    /// Enemies change sides.
    Defect = 40 Roman near;
    /// The own soldiers are twice as strong abroad.
    IncreaseMorale = 20 Egyptian near;
    /// Enemies around the priest find themselves somewhere else.
    SendFoes = 25 Egyptian far;
    /// Bowmen of the enemy become pioneers.
    CurseBowman = 40 Egyptian near;
    /// Stone becomes iron.
    MeltStone = 15 Asian near;
    /// The own soldiers are hurt less.
    Shield = 20 Asian near;
    /// The own swordsmen strike faster.
    MotivateSwordsman = 25 Asian near;
    /// Own people from somewhere else come to the priest at once.
    CallHelp = 40 Asian far;
    /// Gold becomes stone.
    RemoveGold = 20 Amazon near;
    /// Goods from somewhere else come to the priest.
    CallGoods = 25 Amazon far;
    /// Bowmen of the enemy have no arrows.
    DestroyArrows = 40 Amazon near;
    /// The own fighters with close weapons are stronger everywhere.
    Bloodlust = 25 Viking near;
    /// Enemies run about and do not fight.
    Fear = 25 Viking near;
    /// Hits the nearest building of an enemy.
    WrathOfThor = 40 Viking near;
    /// Hurts bowmen of the enemy.
    PunishBowmen = 35 Mayan near;
    /// The own soldiers become better ones.
    RaiseRank = 40 Mayan near;
    /// The own miners have food for some time.
    RestockMines = 20 Trojan near;
    /// Doors of the own towers hold longer.
    FortifyDoors = 20 Trojan near;
    /// Nobody attacks the own soldiers until they fight themselves.
    Invisibility = 30 Trojan near;
    /// Soldiers of the enemy become pioneers.
    Pacify = 40 Trojan near;
    /// Hurts soldiers of the enemy.
    Lightning = 30 RomanFour near;
    /// Mountains hold more again.
    MoreResources = 25 RomanFour near;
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

    /// Mana for the next promotion of any arm; `None` when all are done.
    pub fn promotion_price(&self, numbers: &Numbers) -> Option<u32> {
        numbers.promotions.get(self.promotions as usize).copied()
    }

    /// No arm can be two levels ahead of another.
    pub fn can_promote(&self, arm: Arm, numbers: &Numbers) -> bool {
        let level = self.level(arm);
        level < MAX_LEVEL
            && self.promotion_price(numbers).is_some_and(|p| p <= self.amount)
            && self.levels.iter().all(|&l| l >= level)
    }

    /// New soldiers of this arm are better from now on; false if there is not
    /// enough mana or another arm must come first.
    pub(crate) fn promote(&mut self, arm: Arm, numbers: &Numbers) -> bool {
        let price = self.promotion_price(numbers).filter(|_| self.can_promote(arm, numbers));
        if let Some(price) = price {
            self.amount -= price;
            self.promotions += 1;
            self.levels[arm as usize] += 1;
        }
        price.is_some()
    }

    /// A part of the first price, usually a tenth, is added every time.
    pub fn price(&self, spell: Spell, numbers: &Numbers) -> u32 {
        let count = self.casts.get(spell as usize).copied().unwrap_or(0);
        (numbers.spell(spell).mana as u64 * (count as u64 * numbers.spell_increase as u64 + 100) / 100)
            .min(u32::MAX as u64) as u32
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
    /// Bowmen have no arrows.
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
            Self::NoArrows => 20_000,
            Self::Frozen => 10_000,
            Self::GreenThumb => 300_000,
            Self::Afraid => 12_000,
            Self::Invisible => 60_000,
            _ => 30_000,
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
        let (mut mana, usual) = (Mana::default(), Numbers::default());
        mana.add(1000);
        let mut prices = Vec::new();
        for _ in 0..12 {
            prices.push(mana.price(Spell::GreenThumb, &usual));
            assert!(mana.pay(Spell::GreenThumb, &usual));
        }
        assert_eq!(prices, [15, 16, 18, 19, 21, 22, 24, 25, 27, 28, 30, 31]);
        assert_eq!(mana.amount, 1000 - prices.iter().sum::<u32>());
        assert_eq!((mana.price(Spell::Gifts, &usual), mana.made), (20, 1000));
        mana.amount = 19;
        assert!(!mana.pay(Spell::Gifts, &usual));
        assert_eq!(mana.amount, 19);
    }

    #[test]
    fn promotions_go_in_step() {
        let (mut mana, usual) = (Mana::default(), Numbers::default());
        assert!(!mana.promote(Arm::Bowman, &usual));
        mana.add(200);
        assert!(mana.promote(Arm::Bowman, &usual));
        assert!(!mana.promote(Arm::Bowman, &usual), "the others come first");
        assert!(mana.promote(Arm::Swordsman, &usual) && mana.promote(Arm::Pikeman, &usual));
        assert_eq!(mana.amount, 140);
        assert!([Arm::Pikeman, Arm::Swordsman, Arm::Bowman].into_iter().all(|a| mana.promote(a, &usual)));
        assert_eq!((mana.amount, mana.promotion_price(&usual)), (0, None));
        assert_eq!([Arm::Swordsman, Arm::Pikeman, Arm::Bowman].map(|a| mana.level(a)), [2; 3]);
        assert!(!mana.promote(Arm::Bowman, &usual));
    }
}
