// SPDX-License-Identifier: GPL-3.0-or-later

//! The goods of Settlers IV in the window with the statistics: how many of each lie in stock, and of the one that is
//! shown how many were made and used since the start. The match writes down no single goods for that; this screen
//! has counted them every minute ([`super::history`]).

use super::Ui;
use super::history::{History, MINUTE, PlayerSample, SLOTS};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use wusel_game::game::{BEAT, Game};
use wusel_menu::world::{Figure, Figures};

const STOCK: usize = 0;
const FREE: usize = 1;
const MADE: usize = 2;
const USED: usize = 3;

/// What the numbers of a good are called in the window, in every match and language.
static KEYS: LazyLock<Vec<[String; 4]>> =
    LazyLock::new(|| (0..wusel_game::ids::good::COUNT).map(|good| ["stock", "free", "made", "used"].map(|what| format!("good-{what}-{good}"))).collect());

/// The one that is shown first of a good: what lies in stock.
pub(crate) fn key(good: u8) -> &'static str {
    &KEYS[usize::from(good)][STOCK]
}

/// One minute of a player's good: in stock, free (if that was counted), and made since the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Then {
    second: u32,
    stock: u32,
    free: Option<u32>,
    made: Option<u32>,
}

fn seconds(tick: u32) -> u32 {
    BEAT.seconds(tick) as u32
}

fn of(all: &[u32], good: u8) -> Option<u32> {
    all.get(usize::from(good)).copied()
}

/// Only where it changed.
fn changes(all: impl Iterator<Item = (u32, u32)>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (second, n) in all {
        if out.last().is_none_or(|l| l.1 != n) {
            out.push((second, n));
        }
    }
    out
}

/// What was used until each of these moments: what was made and does not lie there any more. It never gets less.
fn used(all: &[Then]) -> Vec<(u32, u32)> {
    let mut most = 0;
    let known: Vec<(u32, u32, u32)> = all.iter().filter_map(|t| Some((t.second, t.stock, t.made?))).collect();
    let Some(&(_, stock, made)) = known.first() else { return Vec::new() };
    let each = known.iter().map(|k| {
        most = most.max((k.2.saturating_sub(made) + stock).saturating_sub(k.1));
        (k.0, most)
    });
    changes(each)
}

impl History {
    /// All that is known until this tick, by the second: the minutes this screen has seen, and before them what a
    /// savegame had, whose steps get larger the longer ago they are.
    fn known(&self, tick: u32) -> BTreeMap<u32, &[PlayerSample]> {
        let mut all = BTreeMap::new();
        let (then, rings) = match &self.start {
            Some((then, rings, _)) => (*then, rings),
            None => (self.last_tick.unwrap_or(0), &self.rings),
        };
        // (the finest last: it takes the place of the others)
        for ring in rings.iter().rev() {
            for k in 0..SLOTS {
                let ago = ring.minutes_ago(k) * MINUTE;
                if let (Some(sample), Some(at)) = (ring.at(k).filter(|s| !s.is_empty()), then.checked_sub(ago)) {
                    all.insert(seconds(at / MINUTE * MINUTE), &sample[..]);
                }
            }
        }
        all.extend(self.all.iter().map(|(at, sample)| (seconds(at / MINUTE * MINUTE), &sample[..])));
        all.split_off(&(seconds(tick) + 1));
        all
    }
}

impl Ui {
    /// The goods of these players for the window with the statistics, now and since the match began.
    pub(crate) fn goods_told(&self, g: &Game, players: &[u8]) -> Figures {
        let now = seconds(g.tick);
        let stats = self.stats(g, 0, true);
        let before = self.history.known(g.tick);
        let course = |player: u8, good: u8| -> Option<Vec<Then>> {
            let p = usize::from(player.checked_sub(1)?);
            let one = |(second, all): (&u32, &&[PlayerSample])| {
                let s = all.get(p)?;
                // (an old savegame did not know what was made, but in the beginning that is nothing)
                let made = of(&s.made, good).or((*second == 0).then_some(0));
                Some(Then { second: *second, stock: of(&s.goods, good)?, free: of(&s.free, good), made })
            };
            let last = Then {
                second: now,
                stock: stats.goods.get(p).and_then(|all| of(all, good)).unwrap_or(0),
                free: self.wares.known(good).filter(|_| player == self.player),
                made: of(&g.players.get(p)?.produced, good),
            };
            Some(before.iter().filter(|t| *t.0 < now).filter_map(one).chain([last]).collect())
        };
        let mut all = Vec::new();
        for good in self.counted_goods() {
            let courses: Vec<(u8, Vec<Then>)> = players.iter().filter_map(|p| Some((*p, course(*p, good)?))).collect();
            let name = self.good_name(good);
            let mut tell = |what: usize, name: String, points: &dyn Fn(&[Then]) -> Vec<(u32, u32)>| {
                // (how it is now stands at the end in any case)
                let line = |(p, all): &(u8, Vec<Then>)| {
                    let mut points = points(all);
                    let last = points.last()?.1;
                    points.retain(|p| p.0 < now);
                    points.push((now, last));
                    Some((*p, points))
                };
                let lines: Vec<_> = courses.iter().filter_map(line).collect();
                if !lines.is_empty() {
                    let key = KEYS[usize::from(good)][what].as_str();
                    all.push(Figure { key, name, part: what != STOCK, counts: what >= MADE, percent: false, lines, teams: Vec::new() });
                }
            };
            tell(STOCK, name.clone(), &|all| changes(all.iter().map(|t| (t.second, t.stock))));
            if crate::options::on("ware_pages") {
                tell(FREE, tr!("figure-good-free", good = &name), &|all| changes(all.iter().filter_map(|t| Some((t.second, t.free?)))));
            }
            tell(MADE, tr!("figure-good-made", good = &name), &|all| changes(all.iter().filter_map(|t| Some((t.second, t.made?)))));
            tell(USED, tr!("figure-good-used", good = &name), &used);
        }
        Figures { name: tr!("figures-goods"), all, folded: true }
    }
}

/// The same of several people at one screen: each good once, with a line for each of them.
pub(crate) fn together(all: impl IntoIterator<Item = Figures>) -> Option<Figures> {
    let mut all = all.into_iter();
    let mut first = all.next()?;
    for other in all {
        // (another tribe may have goods the first one does not know: they follow behind)
        for f in other.all {
            match first.all.iter_mut().find(|o| o.key == f.key) {
                Some(o) => o.lines.extend(f.lines),
                None => first.all.push(f),
            }
        }
    }
    (!first.all.is_empty()).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_made_and_does_not_lie_there_was_used() {
        let then = |second, stock, made| Then { second, stock, free: None, made };
        let all = [then(0, 20, Some(0)), then(60, 15, Some(0)), then(120, 18, Some(5)), then(180, 19, Some(5)), then(240, 0, None), then(300, 10, Some(9))];
        assert_eq!(used(&all), [(0, 0), (60, 5), (120, 7), (300, 19)]);
        assert_eq!(used(&[then(0, 3, None)]), []);
        assert_eq!(changes([(0, 1), (60, 1), (120, 2)].into_iter()), [(0, 1), (120, 2)]);
    }

    #[test]
    fn several_people_have_one_list() {
        let of = |player: u8, goods: &[u8]| Figures {
            all: goods.iter().map(|g| Figure { key: key(*g), lines: vec![(player, vec![(0, 1)])], ..Figure::default() }).collect(),
            ..Figures::default()
        };
        let all = together([of(1, &[1, 2]), of(3, &[2, 4])]).unwrap();
        let told: Vec<(&str, usize)> = all.all.iter().map(|f| (f.key, f.lines.len())).collect();
        assert_eq!(told, [("good-stock-1", 1), ("good-stock-2", 2), ("good-stock-4", 1)]);
        assert_eq!(together([]), None);
    }
}
