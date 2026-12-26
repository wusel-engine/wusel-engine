// SPDX-License-Identifier: GPL-3.0-or-later

//! Ways to win a free match on a map of Settlers III or IV besides the usual
//! one. The words, half of the land and the twenty minutes are those of the win
//! conditions of Widelands; the rules here are written anew, for the tribes of
//! all games that can play on such a map.
//!
//! Teams count together. The usual end stays: whoever is left alone wins at
//! once. Computer players play as always; land, settlers and goods are what
//! they are after anyway.

use crate::chronicle::Number;
use crate::{GameId, Match, Part};
use serde::{Deserialize, Serialize};
use wusel_game::game::Game;
use wusel_game::ids::good as g4;
use wusel_s2::data::Good as Good2;
use wusel_s3::kinds::Good as Good3;

/// Never change the order: it is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Goal {
    /// Until one team is left, by the rules of the game.
    #[default]
    Usual,
    /// More than half of the land for [`HOLD`].
    TerritorialLord,
    /// The same, or the most land when the time is over.
    TerritorialTime,
    /// The most points for goods in stock when the time is over.
    Collectors,
    /// The most settlers and soldiers when the time is over.
    MostSettlers,
    /// Whoever has no tower left has [`RETURN`] to take one, as long as there
    /// are soldiers. The last team wins.
    LastSoldier,
}

impl Goal {
    /// In the order of the option `goal`.
    pub const ALL: [Goal; 6] =
        [Goal::Usual, Goal::TerritorialLord, Goal::TerritorialTime, Goal::Collectors, Goal::MostSettlers, Goal::LastSoldier];

    /// Whether the time decides.
    pub fn is_timed(self) -> bool {
        matches!(self, Goal::TerritorialTime | Goal::Collectors | Goal::MostSettlers)
    }

    pub fn is_about_land(self) -> bool {
        matches!(self, Goal::TerritorialLord | Goal::TerritorialTime)
    }
}

/// Minutes of a match with a goal that the time decides, by the option
/// `goal_time`.
pub const MINUTES: [u16; 8] = [120, 30, 60, 90, 180, 240, 360, 480];
/// Seconds between two counts.
const PERIOD: u32 = 5;
/// So many seconds more than half of the land has to be held.
pub const HOLD: u32 = 20 * 60;
/// So many seconds somebody without a tower has to get one again.
pub const RETURN: u32 = 10 * 60;

/// In [`Race::homeless`]: has not begun yet (some choose their place first).
const NOBODY: u32 = u32::MAX;
/// There are people, but there was no tower yet: some maps begin like that.
const NO_TOWER_YET: u32 = u32::MAX - 1;

/// A team, or somebody alone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Team {
    /// Players, counted from 1.
    pub players: Vec<u8>,
    /// Points of land, points for goods, people or soldiers.
    pub number: u32,
}

/// The goal of a match and how far everybody is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Race {
    pub goal: Goal,
    pub minutes: u16,
    /// Seconds of the match at the last count.
    counted: u32,
    /// Who is still in it, the best first.
    pub teams: Vec<Team>,
    /// Points of the map that are not water, for the goals about land.
    pub land: u32,
    /// The first player of the team that has more than half of the land, and
    /// since which second.
    holds: Option<(u8, u32)>,
    /// By player: the second in which the last tower was lost, plus one; 0:
    /// there are some; [`NOBODY`] and [`NO_TOWER_YET`].
    homeless: Vec<u32>,
    /// It is decided: the winners.
    pub winners: Vec<u8>,
}

impl Race {
    pub fn new(goal: Goal, minutes: u16) -> Option<Race> {
        (goal != Goal::Usual).then(|| Race { goal, minutes, ..Race::default() })
    }

    /// Seconds until the time decides.
    pub fn left(&self, now: u32) -> Option<u32> {
        let open = self.goal.is_timed() && self.winners.is_empty();
        open.then(|| (u32::from(self.minutes) * 60).saturating_sub(now))
    }

    /// The team that has more than half of the land, and for how many seconds
    /// it still has to hold it.
    pub fn holder(&self, now: u32) -> Option<(&Team, u32)> {
        let (first, since) = self.holds.filter(|_| self.winners.is_empty())?;
        let team = self.teams.iter().find(|t| t.players.contains(&first))?;
        Some((team, (since + HOLD).saturating_sub(now)))
    }

    /// Seconds a player without a tower still has to take one.
    pub fn homeless(&self, player: u8, now: u32) -> Option<u32> {
        let of_player = *self.homeless.get(usize::from(player).checked_sub(1)?)?;
        let since = Some(of_player).filter(|s| *s < NO_TOWER_YET)?.checked_sub(1)?;
        Some((since + RETURN).saturating_sub(now))
    }

    /// Percent of the land.
    pub fn percent(&self, team: &Team) -> u32 {
        (u64::from(team.number) * 100 / u64::from(self.land.max(1))) as u32
    }

    /// The new numbers are there. Answers with the winners, if there are any.
    fn judge(&mut self, now: u32) -> Option<Vec<u8>> {
        self.teams.sort_by_key(|t| (std::cmp::Reverse(t.number), t.players.first().copied()));
        let best = self.teams.first()?;
        if self.goal.is_about_land() {
            let most = u64::from(best.number) * 2 > u64::from(self.land);
            let holder = most.then(|| best.players[0]);
            // (the same team, whoever of it is its first player now)
            let still = self.holds.filter(|h| most && best.players.contains(&h.0));
            self.holds = still.or(holder.map(|p| (p, now)));
            if self.holds.is_some_and(|(_, since)| now >= since + HOLD) {
                return Some(best.players.clone());
            }
        }
        // (when two have the same it goes on until one of them has more)
        let clear = self.teams.get(1).is_none_or(|t| t.number < best.number);
        let over = self.goal.is_timed() && now >= u32::from(self.minutes) * 60;
        (over && clear).then(|| best.players.clone())
    }
}

/// How much a good of Settlers IV is worth: 1 for what lies or grows in the
/// land, more with every workshop it went through.
fn worth_s4(good: u8) -> u32 {
    let good = wusel_game::folk::good_like(good);
    match good {
        0 => 0,
        // agave, grain, honey, log, stone, water, sunflower
        1 | g4::GRAIN | 19 | g4::LOG | g4::STONE | g4::WATER | 42 => 1,
        // ammunition for vehicles, goat, pig, sheep, goose, flour
        g4::BOARD | g4::FISH | g4::COAL | g4::IRONORE | g4::SULFUR | 12 | 13 | 26 | 30 | 39 => 2,
        // mead, tequila, wine, oil
        g4::BREAD | g4::MEAT | g4::GOLDORE | 23 | 35 | 37 | 41 => 3,
        // gunpowder, exploding arrows
        g4::IRONBAR | g4::AMMO | 17 | 40 => 4,
        g4::AXE | g4::HAMMER | g4::PICKAXE | g4::ROD | g4::SAW | g4::SCYTHE | g4::SHOVEL => 5,
        // gold and weapons
        _ => 8,
    }
}

/// The same for Settlers III.
fn worth_s3(good: Good3) -> u32 {
    use Good3::*;
    match good {
        Crop | Honey | Trunk | Stone | Water | Rice | Agave | Sunflower => 1,
        Plank | Fish | Coal | IronOre | Sulfur | Flour | Pig => 2,
        Bread | Meat | GoldOre | Gems | Wine | Mead | Keg | Liquor | AgaveSpirit | SunflowerOil => 3,
        Iron | GunPowder | CannonAmmo | BallistaAmmo | CatapultAmmo => 4,
        Axe | Blade | FishingRod | Hammer | Pick | Saw | Scythe => 5,
        Gold | Sword | Bow | Spear | BattleAxe | Blowgun | BackpackCatapult | MedicBag => 8,
        _ => 0,
    }
}

/// And for the guests from Settlers II.
fn worth_s2(good: Good2) -> u32 {
    use Good2::*;
    match good {
        Wood | Stones | Water | Grain | Grapes => 1,
        Boards | Fish | Coal | IronOre | Flour | Ham | Skins => 2,
        Bread | Meat | Gold | Beer | Wine | Leather => 3,
        Iron => 4,
        Tongs | Hammer | Axe | Saw | PickAxe | Shovel | Crucible | RodAndLine | Scythe | Cleaver | RollingPin | Bow | Boat => 5,
        Coins | Sword | ShieldRomans | ShieldVikings | ShieldAfricans | ShieldJapanese | Armor => 8,
        WaterEmpty => 0,
    }
}

impl Match {
    /// The goal of the match, if it is not the usual one.
    pub fn race(&self) -> Option<&Race> {
        self.race.as_ref()
    }

    /// For [`Race::left`] and the others.
    pub fn race_time(&self) -> u32 {
        self.seconds().min(u32::MAX.into()) as u32
    }

    /// The match gets the goal that these options ask for. Only for a free match on a map of
    /// Settlers III or IV, before its first tick.
    pub fn set_goal(&mut self, options: &[(String, i32)]) {
        self.set_race(crate::options::race(options));
    }

    fn set_race(&mut self, race: Option<Race>) {
        let last = race.as_ref().is_some_and(|r| r.goal == Goal::LastSoldier);
        match &mut self.part {
            Part::S4(g) => g.tweaks.towers_decide_later = last,
            Part::S3(g) => g.options.players_lose &= !last,
            Part::Mixed(m) => {
                m.s4.tweaks.towers_decide_later = last;
                if let Some((g, _)) = &mut m.s3 {
                    g.options.players_lose &= !last;
                }
            }
            Part::S2(_) | Part::Wl(_) => return,
        }
        // (some maps of Settlers IV have a match without an end, or a goal of their own)
        if race.is_some()
            && let Some(g) = self.s4_mut()
            && matches!(g.script.setup.mode, 3 | 5)
        {
            g.script.setup.mode = 0;
        }
        self.race = race;
    }

    /// Somebody has won or lost by the rules of the games already.
    pub(crate) fn is_decided(&self) -> bool {
        match &self.part {
            Part::S4(g) => g.winner().is_some(),
            Part::Mixed(m) => m.s4.winner().is_some(),
            Part::S3(g) => g.read().is_none_or(|r| r.is_over()),
            Part::S2(g) => g.decided,
            Part::Wl(g) => g.is_decided(),
        }
    }

    /// Whether two players win together.
    pub(crate) fn wins_with(&self, a: u8, b: u8) -> bool {
        match &self.part {
            Part::S3(g) => g.read().is_some_and(|r| r.same_team(a - 1, b - 1)),
            Part::S4(g) => a == b || g.alliance(a) == g.alliance(b),
            Part::Mixed(m) => a == b || m.s4.alliance(a) == m.s4.alliance(b),
            Part::S2(g) => g.is_ally(a - 1, b - 1),
            Part::Wl(g) => g.is_friend(a, b),
        }
    }

    /// After every tick.
    pub(crate) fn run_race(&mut self) {
        let now = self.race_time();
        let Some(mut race) = self.race.take_if(|r| r.winners.is_empty() && (now >= r.counted + PERIOD || r.teams.is_empty())) else { return };
        race.counted = now;
        if race.goal == Goal::LastSoldier {
            self.find_homeless(&mut race, now);
        }
        let in_it: Vec<u8> = (1..=self.players()).filter(|&p| self.plays(p) && !self.defeated(p)).collect();
        let numbers = self.race_numbers(&mut race);
        race.teams.clear();
        for p in in_it {
            let number = numbers.get(usize::from(p) - 1).copied().unwrap_or(0);
            match race.teams.iter_mut().find(|t| self.wins_with(t.players[0], p)) {
                Some(t) => {
                    t.players.push(p);
                    t.number = t.number.saturating_add(number);
                }
                None => race.teams.push(Team { players: vec![p], number }),
            }
        }
        let decided = self.is_decided();
        if let Some(winners) = race.judge(now).filter(|_| !decided) {
            self.decide(&winners);
            race.winners = winners;
        }
        self.race = Some(race);
    }

    /// What everybody has of what the goal is about, by player.
    fn race_numbers(&self, race: &mut Race) -> Vec<u32> {
        let of = |numbers: &[Number]| {
            let all = self.samples();
            all.iter().map(|s| numbers.iter().map(|&n| s[n as usize]).sum()).collect()
        };
        match race.goal {
            Goal::Usual => Vec::new(),
            Goal::TerritorialLord | Goal::TerritorialTime => {
                let (land, owned) = self.dry_land();
                race.land = land;
                owned
            }
            Goal::MostSettlers => of(&[Number::Settlers, Number::Soldiers]),
            Goal::LastSoldier => of(&[Number::Soldiers]),
            Goal::Collectors => (1..=self.players()).map(|p| self.points(p)).collect(),
        }
    }

    /// Points of the map that are not water, and how many of them everybody has.
    pub(crate) fn dry_land(&self) -> (u32, Vec<u32>) {
        let mut owned = vec![0u32; usize::from(self.players())];
        let mut land = 0;
        let of_s4 = |g: &Game, owned: &mut Vec<u32>, land: &mut u32| {
            for (&owner, &ground) in g.world.owner.iter().zip(&g.world.ground) {
                if wusel_game::world::ground::is_water(ground) {
                    continue;
                }
                *land += 1;
                if let Some(n) = owned.get_mut(usize::from(owner).wrapping_sub(1)) {
                    *n += 1;
                }
            }
        };
        match &self.part {
            Part::S4(g) => of_s4(g, &mut owned, &mut land),
            // (its land belongs to the players of all games)
            Part::Mixed(m) => of_s4(&m.s4, &mut owned, &mut land),
            Part::S3(g) => {
                if let Some(r) = g.read() {
                    land = r.dry_land(|owner| {
                        if let Some(n) = owner.and_then(|p| owned.get_mut(usize::from(p))) {
                            *n += 1;
                        }
                    });
                }
            }
            Part::S2(_) | Part::Wl(_) => {}
        }
        (land, owned)
    }

    /// Points for all goods in stock.
    fn points(&self, player: u8) -> u32 {
        let at = usize::from(player) - 1;
        let of_s4 = |g: &Game| (0u8..).zip(g.stock(player)).map(|(good, n)| n.saturating_mul(worth_s4(good))).sum();
        let of_s3 = |g: &wusel_s3::state::State| {
            let stored = |r: wusel_s3::read::Reader| {
                Good3::droppable().iter().map(|&good| r.goods_stored(player - 1, good) * worth_s3(good)).sum()
            };
            g.read().map_or(0, stored)
        };
        match &self.part {
            Part::S4(g) => of_s4(g),
            Part::S3(g) => of_s3(g),
            Part::Mixed(m) => match self.game_of(player) {
                GameId::S3 => m.s3().map_or(0, of_s3),
                GameId::S2 => {
                    let p = m.s2().and_then(|g| g.players.get(at));
                    p.map_or(0, |p| Good2::ALL.into_iter().map(|good| p.stock.goods[good] * worth_s2(good)).sum())
                }
                _ => of_s4(&m.s4),
            },
            Part::S2(_) | Part::Wl(_) => 0,
        }
    }

    /// Who has neither a tower nor soldiers, or no tower for too long, is out.
    fn find_homeless(&mut self, race: &mut Race, now: u32) {
        race.homeless.resize(usize::from(self.players()), NOBODY);
        let people = |s: &[u32]| (s[Number::Settlers as usize], s[Number::Soldiers as usize]);
        let people: Vec<(u32, u32)> = self.samples().iter().map(|s| people(&s[..])).collect();
        for player in 1..=self.players() {
            let at = usize::from(player) - 1;
            if !self.plays(player) || self.defeated(player) || self.game_of(player) == GameId::S2 {
                continue;
            }
            let has_tower = match (&self.part, self.game_of(player)) {
                (Part::S3(g), _) => g.has_tower(player - 1),
                (Part::Mixed(m), GameId::S3) => m.s3().is_some_and(|g| g.has_tower(player - 1)),
                (Part::Mixed(m), _) => !m.s4.loss_rule(player.into()),
                (Part::S4(g), _) => !g.loss_rule(player.into()),
                _ => true,
            };
            let since = &mut race.homeless[at];
            if has_tower {
                *since = 0;
                continue;
            }
            let (settlers, soldiers) = people.get(at).copied().unwrap_or_default();
            let out = match *since {
                NOBODY => {
                    if settlers + soldiers > 0 {
                        *since = NO_TOWER_YET;
                    }
                    false
                }
                NO_TOWER_YET => settlers + soldiers == 0,
                0 => {
                    *since = now + 1;
                    soldiers == 0
                }
                since => soldiers == 0 || now >= since - 1 + RETURN,
            };
            if out {
                match &mut self.part {
                    Part::S4(g) => g.mark_player_lost(player.into()),
                    Part::S3(g) => g.declare_lost(player - 1),
                    Part::Mixed(m) => match (&mut m.s3, m.s4.is_guest(player)) {
                        // (Settlers IV hears of it from the link)
                        (Some((g, _)), true) => g.declare_lost(player - 1),
                        _ => m.s4.mark_player_lost(player.into()),
                    },
                    Part::S2(_) | Part::Wl(_) => {}
                }
            }
        }
    }

    /// The cheat: this player and whoever wins with them have won, unless it is decided already.
    pub(crate) fn let_win(&mut self, player: u8) {
        let friends = |g: &wusel_s2::State| {
            let with = |p: &usize| *p == usize::from(player) - 1 || g.settings.locked_teams && g.is_ally(player - 1, *p as u8);
            (0..g.players.len()).filter(with).collect()
        };
        match &mut self.part {
            Part::S2(g) if !g.decided => {
                let winners = friends(g);
                g.decide(winners);
                if let Some(m) = &mut g.mission {
                    m.outcome = wusel_s2::campaign::Outcome::Won;
                }
            }
            Part::Wl(g) => {
                let time = g.time;
                if let Some(s) = g.script.as_mut().filter(|s| s.ending(player).is_none()) {
                    s.endings.push(wusel_wl::script::Ending { player, won: true, time, about: String::new() });
                }
            }
            Part::Mixed(m) => {
                let team = m.s4.alliance(player);
                let winners: Vec<u8> = (1..=m.s4.players.len() as u8).filter(|p| *p == player || m.s4.alliance(*p) == team).collect();
                self.decide(&winners);
            }
            _ => self.decide(&[player]),
        }
    }

    /// The team of the first of them wins, and the match is over in all of its games.
    pub(crate) fn decide(&mut self, winners: &[u8]) {
        let Some(&first) = winners.first() else { return };
        let s4 = |g: &mut Game| {
            let team = g.alliance(first);
            g.team_won(team, None, None);
        };
        match &mut self.part {
            Part::S4(g) => s4(g),
            Part::S3(g) => g.decide(first - 1),
            Part::Mixed(m) => {
                s4(&mut m.s4);
                if let Some((g, _)) = &mut m.s3 {
                    g.decide(first - 1);
                }
                if let Some(g) = &mut m.s2 {
                    g.decide(winners.iter().map(|p| usize::from(*p) - 1).collect());
                }
            }
            Part::S2(g) => g.decide(winners.iter().map(|p| usize::from(*p) - 1).collect()),
            Part::Wl(g) => g.decide(winners),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn race(goal: Goal, minutes: u16) -> Race {
        Race { land: 100, ..Race::new(goal, minutes).unwrap() }
    }

    fn count(r: &mut Race, now: u32, numbers: &[u32]) -> Option<Vec<u8>> {
        r.teams = (1u8..).zip(numbers).map(|(p, &number)| Team { players: vec![p], number }).collect();
        r.judge(now)
    }

    #[test]
    fn the_land_must_be_held_without_a_break() {
        let mut r = race(Goal::TerritorialLord, 0);
        assert_eq!(count(&mut r, 100, &[50, 40]), None);
        assert_eq!((r.left(100), r.holder(100)), (None, None));
        assert_eq!(count(&mut r, 105, &[40, 51]), None);
        let held = |r: &Race, now| r.holder(now).map(|(t, left)| (t.players.clone(), left));
        assert_eq!((r.left(105), held(&r, 105)), (None, Some((vec![2], HOLD))));
        assert_eq!(count(&mut r, 1000, &[40, 50]), None);
        assert_eq!(count(&mut r, 1005, &[40, 60]), None);
        assert_eq!(count(&mut r, 1005 + HOLD - 5, &[40, 60]), None);
        assert_eq!(held(&r, 1005 + HOLD - 5), Some((vec![2], 5)));
        // somebody else has it now
        assert_eq!(count(&mut r, 1005 + HOLD, &[60, 40]), None);
        assert_eq!(count(&mut r, 1005 + 2 * HOLD, &[60, 40]), Some(vec![1]));
    }

    #[test]
    fn the_time_decides_unless_two_are_even() {
        let mut r = race(Goal::Collectors, 30);
        assert_eq!(count(&mut r, 1795, &[10, 500]), None);
        assert_eq!(r.left(1795), Some(5));
        assert_eq!(count(&mut r, 1800, &[500, 500, 3]), None);
        assert_eq!(count(&mut r, 1805, &[501, 500, 3]), Some(vec![1]));
        let mut r = race(Goal::TerritorialTime, 30);
        assert_eq!(count(&mut r, 1800, &[10, 20]), Some(vec![2]));
        assert_eq!(Race::new(Goal::Usual, 30), None);
    }

    #[test]
    fn work_makes_goods_worth_more() {
        assert!(worth_s4(g4::LOG) < worth_s4(g4::BOARD) && worth_s4(g4::IRONORE) < worth_s4(g4::IRONBAR));
        assert!(worth_s4(g4::IRONBAR) < worth_s4(g4::AXE) && worth_s4(g4::AXE) < worth_s4(g4::SWORD));
        assert_eq!(worth_s4(0), 0);
        for (a, b, c) in [
            (g4::LOG, Good3::Trunk, Good2::Wood),
            (g4::BOARD, Good3::Plank, Good2::Boards),
            (g4::BREAD, Good3::Bread, Good2::Bread),
            (g4::IRONBAR, Good3::Iron, Good2::Iron),
            (g4::HAMMER, Good3::Hammer, Good2::Hammer),
            (g4::SWORD, Good3::Sword, Good2::Sword),
        ] {
            assert_eq!((worth_s3(b), worth_s2(c)), (worth_s4(a), worth_s4(a)));
        }
        assert!(Good3::droppable().iter().all(|&g| worth_s3(g) > 0));
        assert!((1..g4::COUNT as u8).all(|g| worth_s4(g) > 0));
    }
}
