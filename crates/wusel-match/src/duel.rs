// SPDX-License-Identifier: GPL-3.0-or-later

//! Who wins? Two armies fight each other as often as somebody wants to know, beside every match,
//! and what is told is how often each of them is left.
//!
//! In Settlers III and IV they stand on empty flat land and get the orders that people would give;
//! the match is played by the usual rules until one side is gone. In Settlers I and II and in
//! Widelands soldiers fight in pairs, whoever wins meets the next one, and nothing but the two and
//! the dice matters: there only the fights themselves are played.

use crate::sandbox::Change;
use crate::setup::{FirstWorld, MapData, Setup, Tribe, people_of};
use crate::{AllChanges, GameId, Match, Order, Part, Rulebook};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use wusel_game::entity::Kind;
use wusel_game::grid::Pos as S4Pos;
use wusel_map::doc::{Document, Game, Player};
use wusel_map::edit::Editor;
use wusel_map::rings::Grow;
use wusel_map::terrain::Table;
use wusel_map::tools::Tool;
use wusel_s2::data::SOLDIERS;
use wusel_s2::rng::Rng;
use wusel_s3::arena::MovableId;
use wusel_s3::kinds::{Arm, Good, MovableKind};

/// So many of one kind at most.
pub const MOST: u16 = 200;
/// Of people or goods by one [`Change`].
const AT_ONCE: u16 = wusel_game::sandbox::MOST;
/// Nodes along a side of the field.
const FIELD: u16 = 192;
/// Between those in front, before both have made room for their size.
const APART: i32 = 24;
/// The land of whoever is at home.
const HOME: u16 = 40;
/// Everybody gets new orders after so many times this long without a wound.
const LOOK: u32 = 5_000;
const QUIET: u32 = 4;
/// Milliseconds after which nobody has won.
const LONG: u32 = 20 * 60_000;

/// Where it happens. Whoever is at home is as strong as at home and waits for the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    Between,
    /// The land of the first army, or of the second one.
    Home(usize),
}

/// Somebody an army can have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Soldier {
    /// As in [`Army::men`].
    pub kind: u16,
    /// What the rules call it. In Widelands all soldiers have the same name.
    pub word: String,
    /// From 1 on; 0: there is only this one.
    pub level: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Army {
    pub tribe: Tribe,
    /// The kind ([`soldiers`]), and how many of it.
    pub men: Vec<(u16, u16)>,
    /// Abroad, in percent. In Settlers II and in Widelands there is nothing of this kind.
    pub strength: u16,
}

impl Army {
    fn size(&self) -> u32 {
        self.men.iter().map(|m| u32::from(m.1.min(MOST))).sum()
    }
}

#[derive(Clone, Debug)]
pub struct Duel {
    pub armies: [Army; 2],
    pub place: Place,
    /// The rules, as in a [`Setup`].
    pub options: Vec<(String, i32)>,
    pub changes: AllChanges,
}

/// How one of the fights ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Number of the army; `None`: both are gone, or it took too long.
    pub winner: Option<usize>,
    /// Who is left of the winner.
    pub left: u32,
    /// Of the game's time. 0 where only the fights are played.
    pub seconds: u32,
}

/// Which games' tribes can be against each other.
pub fn can_meet(a: Tribe, b: Tribe) -> bool {
    let on_field = |t: Tribe| matches!(t.game, GameId::S3 | GameId::S4);
    a.game == b.game || on_field(a) && on_field(b)
}

/// Whether strength and place mean anything in this game.
pub fn has_strength(game: GameId) -> bool {
    !matches!(game, GameId::S2 | GameId::Wl)
}

/// All that an army of this tribe can have. In Widelands: without training, half and fully trained.
pub fn soldiers(tribe: Tribe) -> Vec<Soldier> {
    match tribe.game {
        GameId::S4 => {
            let words = |n: u16| wusel_formats::own::name(wusel_formats::defines::SETTLER_TYPES, wusel_formats::own::SETTLER_TYPES, n.into());
            let all = (0..10).filter_map(|slot| wusel_game::barracks::recruit_need(tribe.number, slot));
            // (the Dark Tribe has nobody of a higher level, and no leaders)
            let is_dark = tribe == crate::setup::DARK_TRIBE;
            let all = all.filter(|r| !is_dark || r.level == 1);
            all.filter_map(|r| Some(Soldier { kind: r.stype, word: words(r.stype)?.to_owned(), level: if r.level > 3 { 0 } else { r.level } })).collect()
        }
        GameId::S3 => {
            let people = people_of(tribe);
            let one = |arm: Arm, level: u8| {
                let kind = people.soldier(arm, level);
                Soldier { kind: kind.index() as u16, word: kind.name().to_owned(), level: level + 1 }
            };
            [Arm::Swordsman, Arm::Pikeman, Arm::Bowman].into_iter().flat_map(|arm| (0..3).map(move |level| one(arm, level))).collect()
        }
        GameId::S1 | GameId::S2 => {
            let one = |(rank, job): (u16, &wusel_s2::data::Job)| Soldier { kind: rank, word: format!("{job:?}"), level: rank as u8 + 1 };
            (0u16..).zip(&SOLDIERS).map(one).collect()
        }
        GameId::Wl => (0..3u8).map(|n| Soldier { kind: n.into(), word: "soldier".into(), level: n + 1 }).collect(),
    }
}

impl Match {
    /// How strong the soldiers of a player are now, in percent: abroad and at home. In Settlers II
    /// and in Widelands there is nothing of this kind.
    pub fn strength(&self, player: u8) -> Option<[u32; 2]> {
        let of = |whole: i32, v: i32| (i64::from(v.max(0)) * 100 / i64::from(whole)) as u32;
        match self.game_of(player) {
            GameId::S4 => self.s4().map(|g| [g.offence(player), g.defence(player)].map(|v| of(256, v))),
            GameId::S3 => {
                let r = self.s3()?.read()?;
                Some([false, true].map(|home| of(1000, r.combat_strength(player - 1, home))))
            }
            GameId::S1 => self.s2().map(|g| [g.morale(player - 1), 100]),
            GameId::S2 | GameId::Wl => None,
        }
    }
}

impl Match {
    /// How strong everybody is now, for a curve of it: abroad and in percent where the games have
    /// that ([`Match::strength`]), else what their own statistics count.
    pub fn might(&self) -> Vec<u32> {
        let counts = self.wl().map(|g| g.counts()).unwrap_or_default();
        let of = |player: u8| match self.game_of(player) {
            GameId::Wl => counts.get(usize::from(player)).map_or(0, |c| c[wusel_wl::diary::Count::Military as usize]),
            GameId::S2 => {
                let people = |g: &wusel_s2::State| {
                    let stock = &g.players.get(usize::from(player - 1))?.stock;
                    Some((1u32..).zip(&SOLDIERS).map(|(rank, job)| rank * stock.people[*job]).sum::<u32>())
                };
                self.s2().and_then(people).unwrap_or(0)
            }
            _ => self.strength(player).map_or(0, |s| s[0]),
        };
        (1..=self.players()).map(of).collect()
    }
}

/// Everything that is the same in all fights of a [`Duel`].
pub struct Field {
    duel: Duel,
    setup: Setup,
    /// None in Widelands, where only its data are needed.
    map: Option<MapData>,
    book: Rulebook,
    /// The same with the armies the other way round: each is the first player equally often. In a match
    /// somebody has their turn first, and where soldiers fight side by side that decides much: of
    /// two equal armies of Settlers III one wins three times as often.
    turned: Option<Box<Field>>,
}

fn ground(game: Game) -> Result<MapData, String> {
    let text = |e: wusel_map::Error| e.to_string();
    let mut e = Editor::new(Document::new(game, 0, FIELD, FIELD).map_err(text)?);
    let rim = 14;
    let start = |x, y| Player { start: Some((x, y)), ..Player::default() };
    let far = FIELD - rim - 22;
    // (as far as there is from the middle: these two corners)
    e.edit_info("players", |i| i.players = vec![start(rim + 22, far), start(far, rim + 22)]);
    let grid = *e.grid();
    let inside = |i: &usize| {
        let (x, y) = grid.xy(*i);
        (rim..FIELD - rim).contains(&x) && (rim..FIELD - rim).contains(&y)
    };
    let cells: Vec<usize> = (0..grid.len()).filter(inside).collect();
    let grass = Table::of(game).and_then(|t| t.terrains.iter().find(|t| t.key == "grass"));
    if let Some(grass) = grass {
        e.fill(&Tool::Ground { mix: vec![(grass.id, 1)], grow: Grow::Auto }, &cells, 100, 1).map_err(text)?;
    }
    let bytes = wusel_map::formats::for_playing(&e.into_doc()).map_err(text)?;
    Ok(match game {
        Game::S3 => MapData::S3(Box::new(wusel_formats_s3::map::MapFile::parse(bytes).map_err(|e| e.to_string())?)),
        Game::S4 => MapData::S4(Box::new(wusel_formats::map::MapFile::parse(bytes).map_err(|e| e.to_string())?)),
        Game::S2 => MapData::S2(Box::new(wusel_formats_s2::Map::parse(&bytes).map_err(|e| e.to_string())?)),
        Game::S1 | Game::Widelands => return Err(format!("no field for {}", game.prefix())),
    })
}

/// Somebody of an army on the field. Numbers are used again in Settlers IV, the second one is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Man {
    id: u32,
    uid: u32,
}

/// Where somebody is, and how well.
struct Now {
    man: Man,
    at: (i32, i32),
    health: i32,
}

fn all_men(m: &Match, player: u8) -> Vec<Now> {
    if m.game_of(player) == GameId::S3 {
        let Some(g) = m.s3() else { return Vec::new() };
        let own = g.movables.iter().filter(|o| o.player + 1 == player && o.kind.is_soldier());
        return own.map(|o| Now { man: Man { id: o.id.0, uid: 0 }, at: o.pos.xy(), health: o.health }).collect();
    }
    let Some(g) = m.s4() else { return Vec::new() };
    let own = g.entities.of(player).filter(|e| e.alive && matches!(&e.kind, Kind::Settler(_)) && g.unit(e.id).is_some());
    own.map(|e| Now { man: Man { id: e.id, uid: e.uid }, at: (e.pos.x, e.pos.y), health: e.health }).collect()
}

fn go(m: &Match, player: u8, men: &[Now], (x, y): (i32, i32)) -> (u8, Order) {
    let ids = || men.iter().map(|n| n.man.id);
    let order = match m.game_of(player) {
        GameId::S3 => Order::S3(crate::S3Command::Move { movables: ids().map(MovableId).collect(), to: wusel_s3::geo::at(x, y) }),
        _ => Order::S4(crate::S4Command::MoveUnits { player, ids: ids().collect(), to: S4Pos::new(x, y), flags: 0 }),
    };
    (player, order)
}

impl Field {
    pub fn new(duel: Duel, book: &Rulebook) -> Result<Field, String> {
        let on_field = matches!(duel.armies[0].tribe.game, GameId::S3 | GameId::S4);
        let turned = on_field.then(|| {
            let [a, b] = duel.armies.clone();
            let place = if let Place::Home(n) = duel.place { Place::Home(1 - n) } else { duel.place };
            Self::one(Duel { armies: [b, a], place, ..duel.clone() }, book)
        });
        let turned = turned.transpose()?.map(Box::new);
        Ok(Field { turned, ..Self::one(duel, book)? })
    }

    fn one(duel: Duel, book: &Rulebook) -> Result<Field, String> {
        let [a, b] = [&duel.armies[0], &duel.armies[1]];
        if !can_meet(a.tribe, b.tribe) {
            return Err(format!("{} and {} do not meet", a.tribe.game.title(), b.tribe.game.title()));
        }
        let game = if a.tribe.game == b.tribe.game { a.tribe.game } else { GameId::S4 };
        let map = match game {
            GameId::S4 => Some(ground(Game::S4)?),
            GameId::S3 => Some(ground(Game::S3)?),
            GameId::S2 => Some(ground(Game::S2)?),
            GameId::S1 => Some(MapData::S1(Box::new(FirstWorld::open("8667715887436237-3.s1world".as_ref())?))),
            GameId::Wl => None,
        };
        let mut setup = match &map {
            Some(map) => Setup::for_map(map, "", "", crate::files::installed())?,
            None => Setup::default(),
        };
        setup.set_places(2);
        for (place, army) in setup.places.iter_mut().zip(&duel.armies) {
            place.tribe = Some(army.tribe);
            // (somebody has to be there; nobody gives any orders but this field)
            place.computer = crate::ai::stand_in(army.tribe);
        }
        (setup.options, setup.changes, setup.goods) = (duel.options.clone(), duel.changes.clone(), 1);
        Ok(Field { duel, setup, map, book: book.clone(), turned: None })
    }

    pub fn fight(&self, seed: u64) -> Result<Outcome, String> {
        let [a, b] = [&self.duel.armies[0], &self.duel.armies[1]];
        if a.size() == 0 || b.size() == 0 {
            let winner = [b.size() == 0 && a.size() > 0, a.size() == 0 && b.size() > 0].iter().position(|w| *w);
            return Ok(Outcome { winner, left: a.size() + b.size(), seconds: 0 });
        }
        // (neighbouring seeds begin alike)
        let mut rng = Rng::new(seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        for _ in 0..8 {
            rng.rand(2);
        }
        match a.tribe.game {
            GameId::Wl => self.pairs_wl(rng),
            GameId::S1 | GameId::S2 => self.pairs_s2(rng),
            // (who is the first player and on which side of the land matters: of four fights in a row
            // each is another way round, which chance would not do as evenly)
            GameId::S3 | GameId::S4 => match &self.turned {
                Some(t) if seed & 1 == 1 => t.battle(rng, seed & 2 == 0).map(|o| Outcome { winner: o.winner.map(|w| 1 - w), ..o }),
                _ => self.battle(rng, seed & 2 == 0),
            },
        }
    }

    fn begin(&self, rng: &mut Rng) -> Result<Match, String> {
        let map = self.map.as_ref().ok_or("no land for this")?;
        let mut m = self.setup.begin(map, None, &self.book, rng.rand(u32::MAX).into())?;
        for player in 1..=2 {
            m.set_computer(player, None);
        }
        Ok(m)
    }

    /// Everybody of an army, one by one, in an order that chance makes.
    fn queue(&self, army: usize, rng: &mut Rng) -> Vec<u16> {
        let men = &self.duel.armies[army].men;
        let mut all: Vec<u16> = men.iter().flat_map(|(kind, n)| std::iter::repeat_n(*kind, (*n).min(MOST).into())).collect();
        rng.shuffle(&mut all);
        all
    }

    /// Pair by pair. `meet`: who wins, given their kinds and what they have left (`None`: all).
    fn pairs(&self, rng: &mut Rng, mut meet: impl FnMut(&mut Rng, [(u16, Option<u32>); 2]) -> (usize, u32)) -> Outcome {
        let mut queues = [self.queue(0, rng), self.queue(1, rng)];
        let mut now: [Option<(u16, Option<u32>)>; 2] = queues.each_mut().map(|q| q.pop().map(|k| (k, None)));
        while let [Some(first), Some(second)] = now {
            let (winner, left) = meet(rng, [first, second]);
            let loser = 1 - winner;
            now[winner] = now[winner].map(|(kind, _)| (kind, Some(left)));
            now[loser] = queues[loser].pop().map(|k| (k, None));
        }
        let winner = usize::from(now[0].is_none());
        Outcome { winner: Some(winner), left: queues[winner].len() as u32 + 1, seconds: 0 }
    }

    fn pairs_s2(&self, mut rng: Rng) -> Result<Outcome, String> {
        let mut m = self.begin(&mut rng)?;
        let Part::S2(g) = &mut m.part else { return Err("no match of Settlers II".into()) };
        let morale = [0, 1].map(|n| {
            let at_home = self.duel.place == Place::Home(n);
            if at_home { 100 } else { u32::from(self.duel.armies[n].strength) }
        });
        Ok(self.pairs(&mut rng, |_, men| {
            let men = [0, 1].map(|n| {
                let (player, rank) = (n as u8, usize::from(men[n].0).min(SOLDIERS.len() - 1));
                let hit_points = men[n].1.map_or_else(|| g.hit_points_of(player, rank), |left| left as u8);
                wusel_s2::fights::Champion { player, rank, hit_points, morale: morale[n] }
            });
            let (winner, left) = g.try_fight(men);
            (winner, left.into())
        }))
    }

    fn pairs_wl(&self, mut rng: Rng) -> Result<Outcome, String> {
        use wusel_wl::soldier::{Champion, try_fight};
        let data = self.book.wl("")?;
        let mut kinds = Vec::new();
        for army in &self.duel.armies {
            let name = crate::setup::WL_TRIBES[usize::from(army.tribe.number) % crate::setup::WL_TRIBES.len()];
            let tribe = data.tribes.iter().find(|t| t.name == name).ok_or_else(|| format!("Widelands' files have no {name}"))?;
            kinds.push(data.workers[tribe.soldier.index()].soldier.as_deref().ok_or("nobody who fights")?);
        }
        Ok(self.pairs(&mut rng, |rng, men| {
            let two = [0, 1].map(|n| {
                let of = kinds[n];
                let levels = [&of.health, &of.attack, &of.defense, &of.evade].map(|s| (s.max_level * u32::from(men[n].0.min(2))).div_ceil(2) as u8);
                let fresh = Champion::new(of, levels);
                Champion { health: men[n].1.unwrap_or(fresh.health), ..fresh }
            });
            // (chance says who comes first)
            if rng.rand(2) == 0 {
                return try_fight(rng, two);
            }
            let (winner, left) = try_fight(rng, [two[1], two[0]]);
            (1 - winner, left)
        }))
    }

    /// Everybody stands on the field, both armies face each other, the first one on the `left`.
    fn line_up(&self, m: &mut Match, rng: &mut Rng, left: bool) -> [Vec<Man>; 2] {
        let duel = &self.duel;
        let middle = i32::from(FIELD) / 2 + rng.rand(5) as i32 - 2;
        let side = if left { 1 } else { -1 };
        let shoots = |army: usize, kind: u16| match duel.armies[army].tribe.game {
            GameId::S3 => MovableKind::from_index(kind.into()).is_some_and(|k| k.shoots()),
            _ => matches!(kind, 32..=37 | 41..=43 | 61..=63 | 71..=73 | 77..=82),
        };
        if let Place::Home(n) = duel.place {
            m.change(n as u8 + 1, [middle as u16; 2], Change::Land { radius: HOME });
        }
        [0, 1].map(|n| {
            let player = n as u8 + 1;
            let before: Vec<Man> = all_men(m, player).iter().map(|n| n.man).collect();
            let deep = |far: bool| {
                let count: u32 = duel.armies[n].men.iter().filter(|(kind, _)| shoots(n, *kind) == far).map(|m| u32::from(m.1.min(MOST))).sum();
                // (as much land as a disk with so many places)
                (0..).find(|r: &i32| 3 * r * (r + 1) + 1 >= count as i32).unwrap_or(0)
            };
            let front = deep(false);
            for (far, back) in [(false, front), (true, 2 * front + deep(true) + 1)] {
                let x = middle + side * if n == 0 { -1 } else { 1 } * (APART / 2 + back);
                for &(kind, count) in duel.armies[n].men.iter().filter(|(kind, _)| shoots(n, *kind) == far) {
                    let mut left = count.min(MOST);
                    while left > 0 {
                        let now = left.min(AT_ONCE);
                        m.change(player, [x.max(1) as u16, middle as u16], Change::People { kind, count: now });
                        left -= now;
                    }
                }
            }
            all_men(m, player).iter().map(|n| n.man).filter(|man| !before.contains(man)).collect()
        })
    }

    fn arm(&self, m: &mut Match) {
        for (army, player) in self.duel.armies.iter().zip(1u8..) {
            if m.game_of(player) == GameId::S3 {
                let Some(g) = m.s3() else { continue };
                let gold = g.read().map_or(0, |r| r.gold_for(player - 1, army.strength.into()));
                let Some(house) = g.buildings.iter().find(|b| b.player + 1 == player) else { continue };
                let (x, y) = house.pos.xy();
                let mut left = gold.min(4000) as u16;
                while left > 0 {
                    let now = left.min(AT_ONCE);
                    m.change(player, [x as u16, y as u16 + 6], Change::Goods { kind: Good::Gold.index() as u16, count: now });
                    left -= now;
                }
            } else if let Some(p) = m.s4_mut().and_then(|g| g.mil.players.get_mut(usize::from(player) - 1)) {
                p.strength_override = army.strength.into();
            }
        }
    }

    fn battle(&self, mut rng: Rng, left: bool) -> Result<Outcome, String> {
        let mut m = self.begin(&mut rng)?;
        if let Some(g) = m.s4_mut() {
            // (Settlers IV begins every match with the same chance)
            g.rng = wusel_game::rng::Rand16::new(rng.rand(u32::MAX));
        }
        self.arm(&mut m);
        let armies = self.line_up(&mut m, &mut rng, left);
        let tick = m.tick_ms().max(1);
        let look = (LOOK / tick).max(1);
        let (mut before, mut quiet) = (0, 0);
        for t in 0..LONG / tick {
            let mut orders = Vec::new();
            if t % look == 0 {
                let there = [0, 1].map(|n: usize| {
                    let all = all_men(&m, n as u8 + 1);
                    all.into_iter().filter(|a| armies[n].contains(&a.man)).collect::<Vec<_>>()
                });
                let left = there.each_ref().map(Vec::len);
                if left.contains(&0) {
                    let winner = left.iter().position(|n| *n > 0);
                    return Ok(Outcome { winner, left: left[0].max(left[1]) as u32, seconds: m.seconds() as u32 });
                }
                let health: i64 = there.iter().flatten().map(|n| i64::from(n.health)).sum();
                quiet = if health == before { quiet + 1 } else { 0 };
                before = health;
                let waits = |n: usize| t == 0 && self.duel.place == Place::Home(n);
                if t == 0 || quiet >= QUIET {
                    quiet = 0;
                    for n in [0, 1].into_iter().filter(|n| !waits(*n)) {
                        let from = there[n][there[n].len() / 2].at;
                        let far = |a: &&Now| (a.at.0 - from.0).pow(2) + (a.at.1 - from.1).pow(2);
                        let Some(to) = there[1 - n].iter().min_by_key(far) else { continue };
                        orders.push(go(&m, n as u8 + 1, &there[n], to.at));
                    }
                }
            }
            m.step(&orders);
        }
        Ok(Outcome { seconds: LONG / 1000, ..Outcome::default() })
    }
}

/// How all fights so far have ended.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Tally {
    pub runs: u32,
    pub wins: [u32; 2],
    /// Of all victories of an army together.
    pub left: [u64; 2],
    pub seconds: u64,
    pub error: Option<String>,
}

impl Tally {
    fn add(&mut self, fight: Result<Outcome, String>) {
        match fight {
            Ok(o) => {
                self.runs += 1;
                self.seconds += u64::from(o.seconds);
                if let Some(n) = o.winner {
                    self.wins[n] += 1;
                    self.left[n] += u64::from(o.left);
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// In percent: the first army, the second one, nobody. Always 100 together.
    pub fn percent(&self) -> [u32; 3] {
        let of = |n: u32| (n * 100 + self.runs / 2) / self.runs.max(1);
        let nobody = self.runs - self.wins[0] - self.wins[1];
        let first = of(self.wins[0]);
        let none = if nobody == 0 { 0 } else { of(nobody).min(100 - first) };
        if self.runs == 0 { [0; 3] } else { [first, 100 - first - none, none] }
    }

    /// How many of an army are left when it wins.
    pub fn usually_left(&self, army: usize) -> Option<u32> {
        let n = u64::from(self.wins[army]);
        (n > 0).then(|| ((self.left[army] + n / 2) / n) as u32)
    }
}

/// Fights that are played beside everything else. They end when nobody wants them any more.
pub struct Runs {
    tally: Arc<Mutex<Tally>>,
    /// The next one.
    next: Arc<AtomicU32>,
    pub all: u32,
}

fn lock(tally: &Mutex<Tally>) -> MutexGuard<'_, Tally> {
    tally.lock().unwrap_or_else(|e| e.into_inner())
}

impl Runs {
    /// `book`: reads what the rules need of the installed games, beside everything else, too.
    pub fn start(duel: Duel, book: impl FnOnce() -> Result<Rulebook, String> + Send + 'static, all: u32) -> Runs {
        let runs = Runs { tally: Arc::default(), next: Arc::default(), all };
        let (tally, next) = (runs.tally.clone(), runs.next.clone());
        let begin = move || {
            let field = match book().and_then(|b| Field::new(duel, &b)) {
                Ok(f) => f,
                Err(e) => return lock(&tally).add(Err(e)),
            };
            let one = || {
                loop {
                    let n = next.fetch_add(1, Relaxed);
                    if n >= all {
                        return;
                    }
                    let fight = field.fight(n.into());
                    if fight.is_err() {
                        next.store(all, Relaxed);
                    }
                    lock(&tally).add(fight);
                }
            };
            // (one is left for whoever looks at it)
            let hands = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 8);
            std::thread::scope(|s| (0..hands).for_each(|_| _ = s.spawn(&one)));
        };
        if let Err(e) = std::thread::Builder::new().name("duel".into()).spawn(begin) {
            lock(&runs.tally).add(Err(e.to_string()));
        }
        runs
    }

    pub fn tally(&self) -> Tally {
        lock(&self.tally).clone()
    }

    pub fn is_over(&self) -> bool {
        let t = lock(&self.tally);
        t.runs >= self.all || t.error.is_some()
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        self.next.store(self.all, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_always_all() {
        let t = |runs, a, b| Tally { runs, wins: [a, b], ..Tally::default() }.percent();
        assert_eq!(t(0, 0, 0), [0, 0, 0]);
        assert_eq!(t(3, 1, 2), [33, 67, 0]);
        assert_eq!(t(3, 1, 1), [33, 34, 33]);
        assert_eq!(t(200, 199, 1), [100, 0, 0]);
        assert_eq!(t(8, 0, 0), [0, 0, 100]);
    }

    #[test]
    fn everybody_has_soldiers() {
        for game in GameId::ALL {
            for &number in game.tribes() {
                let all = soldiers(Tribe { game, number });
                assert!(all.len() >= 3, "{game:?} {number}");
                assert!(all.iter().enumerate().all(|(i, s)| all[..i].iter().all(|o| o.kind != s.kind)), "{game:?} {number}");
            }
        }
        assert_eq!(soldiers(crate::setup::DARK_TRIBE).len(), 2);
    }
}
