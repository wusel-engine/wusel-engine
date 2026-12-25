// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything that is counted for the pages, once per game frame for all
//! players together: the pages ask for dozens of numbers in every picture.

use std::collections::VecDeque;
use wusel_s3::kinds::{BuildingKind, Good, MovableKind};
use wusel_s3::movable::{Job, Movable, bearer::Errand};
use wusel_s3::state::State;
use wusel_ui_s3::game::Counted;

/// Milliseconds of the game in one of the sixty columns of the page about
/// production.
const MINUTE: u32 = 60_000;
pub const MINUTES: usize = 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// By [`MovableKind::index`].
    settlers: Vec<u32>,
    /// Finished ones and sites, by [`BuildingKind::index`].
    buildings: Vec<(u32, u32)>,
    pub soldiers: u32,
    /// Those who need a bed and are no soldiers.
    pub civilians: u32,
    /// Fighting strength on foreign land in percent.
    pub strength: u32,
    /// Carriers, diggers, builders and everybody else without work.
    pub idle: [u32; 4],
    /// On all of the land, by [`Good::index`]; only if somebody wants to see it.
    goods: Vec<u32>,
}

impl Counts {
    pub fn settlers(&self, kind: MovableKind) -> u32 {
        self.settlers.get(kind.index()).copied().unwrap_or(0)
    }

    pub fn buildings(&self, kind: BuildingKind) -> (u32, u32) {
        self.buildings.get(kind.index()).copied().unwrap_or((0, 0))
    }

    /// What nobody fetches yet, on all of the player's land.
    pub fn goods(&self, good: Good) -> u32 {
        self.goods.get(good.index()).copied().unwrap_or(0)
    }

    pub fn all_buildings(&self) -> u32 {
        self.buildings.iter().map(|b| b.0).sum()
    }
}

/// Neither ships nor animals of burden are people.
fn is_person(kind: MovableKind) -> bool {
    !kind.is_ship() && kind != MovableKind::Donkey
}

/// Which of [`Counts::idle`] somebody belongs to who has nothing to do.
pub(crate) fn idle(m: &Movable) -> Option<usize> {
    match &m.job {
        Job::Bearer(b) if b.errand == Errand::Nothing && m.carries.is_none() => Some(0),
        Job::Digger(d) if d.site.is_none() => Some(1),
        Job::Bricklayer(b) if b.site.is_none() => Some(2),
        Job::Worker(w) if w.building.is_none() => Some(3),
        _ => None,
    }
}

/// Which of [`Counts::idle`] a number of the bar is.
pub(crate) fn counted(what: Counted) -> Option<usize> {
    match what {
        Counted::Carriers => Some(0),
        Counted::Diggers => Some(1),
        Counted::Builders => Some(2),
        Counted::Workers => Some(3),
        Counted::Soldiers | Counted::Strength | Counted::Good(_) => None,
    }
}

/// The numbers of all players.
#[derive(Clone, Debug, Default)]
pub struct Census {
    players: Vec<Counts>,
}

impl Census {
    /// `goods`: count them, too.
    pub fn take(&mut self, state: &State, goods: bool) {
        self.players.resize_with(state.players.len(), Counts::default);
        for (n, c) in self.players.iter_mut().enumerate() {
            c.settlers.clear();
            c.settlers.resize(MovableKind::COUNT, 0);
            c.buildings.clear();
            c.buildings.resize(BuildingKind::COUNT, (0, 0));
            (c.soldiers, c.civilians, c.idle) = (0, 0, [0; 4]);
            c.goods.clear();
            let strength = state.read().map_or(0, |r| r.combat_strength(n as u8, false));
            c.strength = strength.max(0) as u32 / 10;
            if let Some(reader) = state.read().filter(|_| goods) {
                let parts: Vec<_> = reader.partitions_of(n as u8).map(|(id, _)| id).collect();
                let there = |good: &Good| parts.iter().map(|&id| reader.goods_offered(id, *good)).sum();
                c.goods = Good::ALL.iter().map(there).collect();
            }
        }
        for m in state.movables.iter() {
            let Some(c) = self.players.get_mut(m.player as usize) else { continue };
            c.settlers[m.kind.index()] += 1;
            if let Some(who) = idle(m) {
                c.idle[who] += 1;
            }
            if m.kind.is_soldier() {
                c.soldiers += 1;
            } else if is_person(m.kind) {
                c.civilians += 1;
            }
        }
        for b in state.buildings.iter() {
            let Some(c) = self.players.get_mut(b.player as usize) else { continue };
            let count = &mut c.buildings[b.kind.index()];
            if b.is_finished() { count.0 += 1 } else { count.1 += 1 }
        }
    }

    pub fn of(&self, player: u8) -> Option<&Counts> {
        self.players.get(player as usize)
    }
}

/// How much was made in each of the last minutes. The rules only know how much
/// it was in all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// The minute the last column stands for.
    minute: u32,
    /// What had been made before each column, by [`Good::index`].
    before: VecDeque<Vec<u32>>,
}

impl Tally {
    pub fn update(&mut self, now: u32, produced: &[u32]) {
        let minute = now / MINUTE;
        if self.before.is_empty() || minute < self.minute {
            *self = Self { minute, before: VecDeque::from([produced.to_vec()]) };
            return;
        }
        while self.minute < minute {
            self.minute += 1;
            self.before.push_back(produced.to_vec());
            if self.before.len() > MINUTES {
                self.before.pop_front();
            }
        }
    }

    /// The present minute is the last one.
    pub fn of(&self, good: Good, produced: &[u32]) -> Vec<u32> {
        let at = |list: &[u32]| list.get(good.index()).copied().unwrap_or(0);
        let mut result = vec![0; MINUTES - self.before.len().min(MINUTES)];
        for (i, before) in self.before.iter().enumerate() {
            let after = self.before.get(i + 1).map_or(produced, |v| v);
            result.push(at(after).saturating_sub(at(before)));
        }
        result
    }

    /// For a savegame: the minute, then a line for each column.
    pub fn to_text(&self) -> String {
        let line = |l: &Vec<u32>| l.iter().map(u32::to_string).collect::<Vec<_>>().join(" ");
        let lines = self.before.iter().map(line);
        std::iter::once(self.minute.to_string()).chain(lines).collect::<Vec<_>>().join(";")
    }

    pub fn from_text(text: &str) -> Option<Self> {
        let mut parts = text.split(';');
        let minute = parts.next()?.parse().ok()?;
        let line = |l: &str| l.split(' ').map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>();
        let mut before = parts.map(line).collect::<Option<VecDeque<_>>>()?;
        before.truncate(MINUTES);
        Some(Self { minute, before })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Those who carry, dig, build or work are not idle; goods lie on the land of somebody.
    #[test]
    fn who_waits_and_what_lies_there() {
        use crate::trial;
        use wusel_s3::{kinds::People, state::Options};
        let mut state = trial::meadow((96, 96), &[People::Roman, People::Asian], Options::default());
        let mut census = Census::default();
        census.take(&state, false);
        let counts = census.of(0).expect("a player");
        assert_eq!(counts.idle[0], counts.settlers(MovableKind::Bearer), "nobody has begun");
        assert_eq!(counts.goods(Good::Plank), 0, "not asked for");
        for _ in 0..200 {
            state.step();
        }
        census.take(&state, true);
        let counts = census.of(0).expect("a player");
        assert!(counts.idle[0] <= counts.settlers(MovableKind::Bearer));
        assert!(counts.idle[2] <= counts.settlers(MovableKind::Bricklayer));
        let reader = state.read().expect("a map");
        let parts = reader.partitions_of(0).map(|(id, _)| reader.goods_offered(id, Good::Stone));
        assert_eq!(counts.goods(Good::Stone), parts.sum::<u32>());
    }

    #[test]
    fn minutes_go_by() {
        let mut tally = Tally::default();
        let made = |n: u32| vec![n; Good::COUNT];
        tally.update(0, &made(0));
        tally.update(30_000, &made(3));
        tally.update(65_000, &made(5));
        tally.update(200_000, &made(9));
        let shown = tally.of(Good::Plank, &made(10));
        assert_eq!(shown.len(), MINUTES);
        assert_eq!(shown[MINUTES - 4..], [5, 4, 0, 1]);
        assert_eq!(Tally::from_text(&tally.to_text()), Some(tally.clone()));
        // An older state: begin again.
        tally.update(10_000, &made(1));
        assert_eq!(tally.of(Good::Plank, &made(1)).iter().sum::<u32>(), 0);
        for minute in 0..100 {
            tally.update(minute * MINUTE, &made(minute));
        }
        assert_eq!(tally.of(Good::Plank, &made(100)), [1; MINUTES]);
    }

    #[test]
    fn broken_text_is_no_tally() {
        for text in ["", "x", "3;1 2 x"] {
            assert_eq!(Tally::from_text(text), None, "{text}");
        }
    }
}
