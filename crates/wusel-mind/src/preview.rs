// SPDX-License-Identifier: GPL-3.0-or-later

//! What a mind does, without starting a match: one runs by itself at full speed on a thread of
//! its own and tells as it goes. Two of them with the same [`Settings`] but another recipe show
//! two versions side by side: same map, same chance.
//!
//! ```no_run
//! # use wusel_mind::{preview::{Preview, Settings}, styles};
//! # let book: wusel_match::Rulebook = Default::default();
//! let mut preview = Preview::start(styles::all()[0].clone(), Settings::default(), book);
//! // every frame:
//! let report = preview.look();
//! println!("{} minutes, {:?}", report.seconds / 60, report.end);
//! preview.cancel(); // or just drop it
//! ```

use crate::mind::Event;
use crate::play::{Made, Player, seconds};
use crate::recipe::Recipe;
use crate::script::Said;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use wusel_formats::install;
use wusel_formats::map::MapFile;
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::{randmap, world::ground};
use wusel_match::ai::{self, Ai, Brain, Computer, Seat};
use wusel_match::setup::{Map, MapData, Setup};
use wusel_match::{GameId, Match, Order, Rulebook, files};
use wusel_s2::State as S2;
use wusel_s2::data::{BuildingType, SOLDIERS};
use wusel_s2::statistics::Stat;

#[derive(Clone)]
pub enum Opponent {
    Nobody,
    /// Any computer player this machine knows, the one of the rules too.
    Computer(Computer),
    /// Another recipe, at a level.
    Mind(Box<Recipe>, u8),
}

#[derive(Clone)]
pub struct Settings {
    pub game: GameId,
    /// 1 to 3.
    pub level: u8,
    pub opponent: Opponent,
    /// Of the match.
    pub minutes: u32,
    /// Of the machine: it ends then, wherever it is.
    pub limit: Duration,
    /// The land and all chance.
    pub seed: u32,
    /// A map instead of one of [`S4_MAPS`] or [`S2_MAPS`].
    pub map: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            game: GameId::S4,
            level: 2,
            opponent: Opponent::Nobody,
            minutes: 10,
            limit: Duration::from_secs(60),
            seed: 1,
            map: None,
        }
    }
}

/// Seconds of the match between two points of the curves, and between two pictures.
pub const POINT: u32 = 10;
pub const PICTURE: u32 = 30;

/// A player at one moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Numbers {
    /// Cells of land.
    pub land: u32,
    /// Finished ones.
    pub buildings: u32,
    pub soldiers: u32,
    /// Produced since the beginning. (In Settlers II only a preview knows that; for others it
    /// is what its statistics remember, about a quarter of an hour.)
    pub goods: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub second: u32,
    /// The mind first, then the opponent.
    pub players: Vec<Numbers>,
}

/// The whole map, small, seen from above.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub second: u32,
    pub width: usize,
    pub height: usize,
    /// Red, green, blue, opacity.
    pub pixels: Vec<u8>,
}

/// Colours of the players in the pictures, to be used for their curves as well: far enough
/// apart for colour-blind people too.
pub const COLORS: [[u8; 3]; 4] = [[51, 140, 237], [231, 102, 36], [0, 168, 136], [210, 142, 5]];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// All minutes are played.
    Played,
    Won,
    Lost,
    /// The time of the machine was up.
    Limit,
    Cancelled,
    /// In the words of the program.
    Failed(String),
}

/// Lines of a script that a report keeps.
pub const MOST_SAID: usize = 500;

/// Everything known so far.
#[derive(Default, Clone)]
pub struct Report {
    /// Of the match.
    pub seconds: u32,
    pub points: Vec<Point>,
    pub pictures: Vec<Picture>,
    /// What went on in the mind, with the second.
    pub events: Vec<(u32, Event)>,
    /// Orders that the rules refused: second, order and why, in the words of the program.
    pub refused: Vec<(u32, String)>,
    /// What its script has printed, and its mistakes; the last [`MOST_SAID`].
    pub said: Vec<Said>,
    pub end: Option<End>,
    /// Time the machine took.
    pub took: Duration,
}

impl Report {
    /// The stages with the seconds in which they began and ended.
    pub fn stages(&self) -> Vec<(usize, u32, u32)> {
        let mut stages: Vec<(usize, u32, u32)> = Vec::new();
        for (t, e) in &self.events {
            if let Event::Stage(s) = e {
                if let Some(last) = stages.last_mut() {
                    last.2 = *t;
                }
                stages.push((*s, *t, self.seconds));
            }
        }
        stages
    }

    /// The seconds in which a rule did something.
    pub fn rule(&self, at: usize) -> Vec<u32> {
        self.events.iter().filter(|(_, e)| *e == Event::Rule(at)).map(|e| e.0).collect()
    }
}

enum News {
    Point(Point),
    Picture(Picture),
    Events(Vec<(u32, Event)>),
    Refused(u32, String),
    Said(Vec<Said>),
    End(End, u32, Duration),
}

/// A preview under way. Dropping it stops it.
pub struct Preview {
    news: Receiver<News>,
    stop: Arc<AtomicBool>,
    report: Report,
}

impl Preview {
    pub fn start(recipe: Recipe, settings: Settings, book: Rulebook) -> Preview {
        let (tell, news) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let its_stop = stop.clone();
        let run = move || {
            let begun = Instant::now();
            // whatever a recipe does to the rules, it ends here and not the program
            let end = catch_unwind(AssertUnwindSafe(|| run(&recipe, &settings, &book, &its_stop, &tell)));
            let (end, second) = match end {
                Ok(Ok(x)) => x,
                Ok(Err(e)) => (End::Failed(e), 0),
                Err(_) => (End::Failed("the match broke down".into()), 0),
            };
            let _ = tell.send(News::End(end, second, begun.elapsed()));
        };
        let mut report = Report::default();
        if let Err(e) = std::thread::Builder::new().name("preview".into()).spawn(run) {
            report.end = Some(End::Failed(e.to_string()));
        }
        Preview { news, stop, report }
    }

    /// What is known now. It never waits.
    pub fn look(&mut self) -> &Report {
        let r = &mut self.report;
        loop {
            match self.news.try_recv() {
                Ok(News::Point(p)) => {
                    r.seconds = p.second;
                    r.points.push(p);
                }
                Ok(News::Picture(p)) => r.pictures.push(p),
                Ok(News::Events(e)) => r.events.extend(e),
                Ok(News::Refused(t, s)) => r.refused.push((t, s)),
                Ok(News::Said(s)) => {
                    r.said.extend(s);
                    r.said.drain(..r.said.len().saturating_sub(MOST_SAID));
                }
                Ok(News::End(end, second, took)) => {
                    r.seconds = r.seconds.max(second);
                    (r.end, r.took) = (Some(end), took);
                }
                Err(TryRecvError::Disconnected) if r.end.is_none() => r.end = Some(End::Failed("the preview is gone".into())),
                Err(_) => return r,
            }
        }
    }

    /// What was known at the last [`Preview::look`].
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// It stops within a tick.
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// For tests and tools: wait for the end.
    pub fn wait(mut self) -> Report {
        while self.look().end.is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::mem::take(&mut self.report)
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Small maps that come with Settlers IV, on which a computer player gets on well: number 1, 2 …
/// (On random ones the computer player of the rules often finds no stones and stays as it is,
/// which says nothing about a mind.)
pub const S4_MAPS: [&str; 6] = ["Rush Puppy", "Omega", "Keep Smiling", "Dollar", "Nightmare", "Terror"];

/// The same for Settlers II, with their folders.
pub const S2_MAPS: [[&str; 2]; 6] =
    [["MAPS2", "GREEN.WLD"], ["MAPS4", "KARTE06.WLD"], ["MAPS4", "KARTE10.WLD"], ["MAPS4", "KARTE08.WLD"], ["MAPS2", "JAPAN.WLD"], ["MAPS4", "KARTE04.WLD"]];

/// So many places the smallest match of a preview has.
const PLACES: usize = 2;

fn numbered<T>(list: &[T], number: u32) -> &T {
    &list[(number as usize).wrapping_sub(1) % list.len()]
}

/// A file whatever the case of its letters.
fn file(mut at: PathBuf, names: &[&str]) -> Option<PathBuf> {
    for name in names {
        let entry = std::fs::read_dir(&at).ok()?.flatten().find(|e| e.file_name().eq_ignore_ascii_case(name))?;
        at = entry.path();
    }
    Some(at)
}

/// The land for a preview, and its file.
fn map_of(settings: &Settings, book: &Rulebook) -> Result<(MapData, Setup, Option<PathBuf>), String> {
    let own = settings.map.clone();
    let (map, path) = match settings.game {
        GameId::S4 => {
            let name = format!("{}.map", numbered(&S4_MAPS, settings.seed));
            let usual = || Some(install::resolve(&book.s4.as_ref()?.game_dir.join("Map/Multiplayer").join(name))).filter(|p| p.is_file());
            let path = own.or_else(usual);
            let map = match &path {
                Some(path) => MapFile::open(path),
                None => {
                    let p = randmap::Params { seed: settings.seed % 1_000_000, size: 256, land: 60, players: 2, ..Default::default() };
                    MapFile::parse(randmap::generate(&p))
                }
            };
            (MapData::S4(Box::new(map.map_err(|e| e.to_string())?)), path)
        }
        GameId::S2 => {
            // (editions differ in the maps they have)
            let folders = files::folders(GameId::S2);
            let find = |[folder, name]: [&str; 2]| folders.iter().find_map(|f| file(f.clone(), &["DATA", folder, name]));
            let there = || S2_MAPS.into_iter().filter_map(find).collect::<Vec<_>>();
            let path = own.or_else(|| Some(there()).filter(|l| !l.is_empty()).map(|l| numbered(&l, settings.seed).clone()));
            let path = path.ok_or("there are no maps of Settlers II")?;
            (MapData::open(GameId::S2, &path)?, Some(path))
        }
        other => return Err(format!("no preview of {} yet", other.title())),
    };
    let mut setup = Setup::for_map(&map, "Preview", "", vec![settings.game])?;
    setup.map = Map { game: settings.game, name: "Preview".into(), checksum: 0 };
    Ok((map, setup, path))
}

/// A match for these players on the first places of a map; the others stay empty. For
/// previews, tests and tournaments.
pub fn a_match(settings: &Settings, players: &[Computer], book: &Rulebook) -> Result<Match, String> {
    let (map, mut setup, path) = map_of(settings, book)?;
    let mut free = (1..=setup.places.len() as u8).filter(|&p| !setup.places[usize::from(p) - 1].closed).collect::<Vec<_>>();
    if free.len() < PLACES.max(players.len()) {
        return Err(format!("this map has only {} places", free.len()));
    }
    let empty = free.split_off(players.len());
    for (at, (&i, c)) in free.iter().zip(players).enumerate() {
        if usize::from(i) != at + 1 {
            return Err(format!("place {} of this map is closed", at + 1));
        }
        if !setup.set_computer(i, Some(c.clone())) {
            return Err(format!("{} cannot play on place {i}", c.name));
        }
        // every tribe has another economy: the same for all, by the seed
        let tribes = settings.game.tribes();
        let number = tribes[(settings.seed as usize) % tribes.len()];
        setup.set_tribe(i, Some(wusel_match::setup::Tribe { game: settings.game, number }));
    }
    if settings.game != GameId::S4 {
        // (in Settlers IV whoever is not there has nothing either)
        for i in empty {
            setup.set_closed(i, true);
        }
    }
    setup.begin(&map, path.as_deref(), book, settings.seed.into())
}

/// Land, buildings and so on of a player.
pub fn numbers(m: &Match, player: u8) -> Numbers {
    match (m.s4(), m.s2()) {
        (Some(g), _) if m.game_of(player) == GameId::S4 => s4_numbers(g, player),
        (_, Some(g)) if player > 0 && usize::from(player) <= g.players.len() => s2_numbers(g, player - 1),
        _ => Numbers::default(),
    }
}

fn s2_numbers(g: &S2, player: u8) -> Numbers {
    let p = &g.players[usize::from(player)];
    Numbers {
        land: p.statistics.current[Stat::Country].max(0) as u32,
        buildings: BuildingType::ALL.into_iter().map(|b| g.count_buildings(player, b).0 as u32).sum(),
        soldiers: SOLDIERS.iter().map(|&j| p.stock.people[j]).sum(),
        goods: p.statistics.goods.iter().sum::<u32>() + p.statistics.curves[0].goods.iter().flatten().sum::<u32>(),
    }
}

/// Settlers II only keeps the goods of the last quarter of an hour: whoever looks at every step
/// can add them up. For each player what was made before, and what the statistics hold now.
#[derive(Default)]
struct GoodsMade(Vec<(u32, u32)>);

impl GoodsMade {
    fn look(&mut self, m: &Match) {
        let Some(g) = m.s2() else { return };
        self.0.resize(g.players.len(), (0, 0));
        for (made, p) in self.0.iter_mut().zip(&g.players) {
            let now = p.statistics.goods.iter().sum();
            // the last ones go into the curves, and it begins again
            if now < made.1 {
                made.0 += p.statistics.curves[0].goods.back().map_or(made.1, |l| l.iter().sum());
            }
            made.1 = now;
        }
    }

    fn numbers(&self, m: &Match, player: u8) -> Numbers {
        let n = numbers(m, player);
        let made = usize::from(player).checked_sub(1).and_then(|p| self.0.get(p));
        Numbers { goods: made.map_or(n.goods, |x| x.0 + x.1), ..n }
    }
}

fn picture(m: &Match, second: u32) -> Option<Picture> {
    m.s4().map(|g| s4_picture(g, second)).or_else(|| m.s2().map(|g| s2_picture(g, second)))
}

const WATER: [u8; 3] = [38, 78, 120];
const LAND: [u8; 3] = [96, 118, 70];
const HOUSE: [u8; 3] = [250, 250, 245];
const SITE: [u8; 3] = [170, 170, 160];
const SOLDIER: [u8; 3] = [20, 20, 25];

/// Ground in the colour of its owner, who counts from 1.
fn owned(ground: [u8; 3], owner: u8) -> [u8; 3] {
    let Some(at) = usize::from(owner).checked_sub(1) else { return ground };
    let o = COLORS[at % COLORS.len()];
    std::array::from_fn(|k| ((u16::from(ground[k]) + 2 * u16::from(o[k])) / 3) as u8)
}

fn s2_picture(g: &S2, second: u32) -> Picture {
    let size = g.world.size();
    let (w, h) = (usize::from(size.w).max(1), usize::from(size.h).max(1));
    // nodes are twice as far apart sideways as downwards
    let width = (2 * w * HEIGHT / h).clamp(HEIGHT / 2, HEIGHT * 3);
    let mut pixels = Vec::with_capacity(width * HEIGHT * 4);
    for y in 0..HEIGHT {
        for x in 0..width {
            let p = size.point(y * h / HEIGHT * w + x * w / width);
            let water = g.world.is_water(p);
            let c = owned(if water { WATER } else { LAND }, if water { 0 } else { g.world.owner(p) });
            pixels.extend([c[0], c[1], c[2], 255]);
        }
    }
    for (id, o) in g.objects() {
        use wusel_s2::object::Kind;
        let c = match &o.kind {
            Kind::Building(_) => HOUSE,
            Kind::Site(_) => SITE,
            Kind::Figure(f) if f.job.rank().is_some() => SOLDIER,
            _ => continue,
        };
        let p = g.pos(id);
        let (x, y) = (usize::from(p.x) * width / w, usize::from(p.y) * HEIGHT / h);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            if x + dx < width && y + dy < HEIGHT {
                let at = ((y + dy) * width + x + dx) * 4;
                pixels[at..at + 3].copy_from_slice(&c);
            }
        }
    }
    Picture { second, width, height: HEIGHT, pixels }
}

fn s4_numbers(g: &Game, player: u8) -> Numbers {
    let own = |e: &&wusel_game::entity::Entity| e.alive && e.owner == player;
    let soldier = |s: &wusel_game::entity::Settler| wusel_game::ai::mil::weight(s.stype) > 0;
    let count = |f: &dyn Fn(&Kind) -> bool| g.entities.iter().filter(own).filter(|e| f(&e.kind)).count() as u32;
    Numbers {
        land: g.world.owner.iter().filter(|o| **o == player).count() as u32,
        buildings: count(&|k| matches!(k, Kind::Building(b) if b.site.is_none())),
        soldiers: count(&|k| matches!(k, Kind::Settler(s) if soldier(s))),
        goods: g.players.get(usize::from(player) - 1).map_or(0, |p| p.produced.iter().sum()),
    }
}

/// Of all pictures.
const HEIGHT: usize = 160;

fn s4_picture(g: &Game, second: u32) -> Picture {
    let (w, h) = (g.world.w.max(1), g.world.h.max(1));
    // every row stands half a cell further to the left than the one above, and is flatter
    let wide = f64::from(w) + f64::from(h) / 2.0;
    let width = ((wide / (f64::from(h) * 0.866)) * HEIGHT as f64) as usize;
    let mut pixels = vec![0; width * HEIGHT * 4];
    let place = |x: i32, y: i32| {
        let at = f64::from(x) - f64::from(y) / 2.0 + f64::from(h) / 2.0;
        ((at / wide * width as f64) as usize, y as usize * HEIGHT / h as usize)
    };
    for py in 0..HEIGHT {
        let y = (py as i32 * h) / HEIGHT as i32;
        for px in 0..width {
            let x = (px as f64 / width as f64 * wide - f64::from(h) / 2.0 + f64::from(y) / 2.0).floor() as i32;
            if !(0..w).contains(&x) {
                continue;
            }
            let i = (y * w + x) as usize;
            let water = ground::is_water(g.world.ground[i]);
            let c = owned(if water { WATER } else { LAND }, if water { 0 } else { g.world.owner[i] });
            let p = (py * width + px) * 4;
            pixels[p..p + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    for e in g.entities.iter().filter(|e| e.alive && e.owner > 0) {
        let c: [u8; 3] = match &e.kind {
            Kind::Building(b) if b.site.is_none() => HOUSE,
            Kind::Building(_) => SITE,
            Kind::Settler(s) if wusel_game::ai::mil::weight(s.stype) > 0 => SOLDIER,
            _ => continue,
        };
        let (x, y) = place(e.pos.x, e.pos.y);
        if x < width && y < HEIGHT {
            let p = (y * width + x) * 4;
            pixels[p..p + 3].copy_from_slice(&c);
        }
    }
    Picture { second, width, height: HEIGHT, pixels }
}

fn run(recipe: &Recipe, settings: &Settings, book: &Rulebook, stop: &AtomicBool, tell: &Sender<News>) -> Result<(End, u32), String> {
    let begun = Instant::now();
    let level = settings.level.clamp(1, 3);
    let made = Made::new(recipe.clone()).ok_or("this mind plays no game that this version knows")?;
    let mut seats = vec![Computer::of(&made, level)];
    let mut other: Option<Made> = None;
    match &settings.opponent {
        Opponent::Nobody => {}
        Opponent::Computer(c) => seats.push(c.clone()),
        Opponent::Mind(r, level) => {
            let made = Made::new((**r).clone()).ok_or("the opponent plays no game that this version knows")?;
            seats.push(Computer::of(&made, (*level).clamp(1, 3)));
            other = Some(made);
        }
    }
    let mut m = seated(settings, &seats, &[Some(&made), other.as_ref()], book)?;
    let count = seats.len() as u8;

    let of_match = u64::from(settings.seed);
    let mut mind = Player::new(recipe, Seat::of(1, &seats[0], of_match), &m, None);
    let mut opponent: Option<Box<dyn Brain>> = match (&other, seats.get(1)) {
        (Some(made), Some(c)) => Some(made.begin(Seat::of(2, c, of_match), &m, None)),
        (None, Some(c)) if c.ai != ai::S4_OWN => ai::find(c).map(|a| a.begin(Seat::of(2, c, of_match), &m, None)),
        _ => None,
    };
    let (mut orders, mut point, mut next_picture): (Vec<(u8, Order)>, u32, u32) = (Vec::new(), 0, 0);
    let mut goods = GoodsMade::default();
    let mut second;
    let end = loop {
        second = seconds(&m);
        if second >= point {
            point += POINT;
            let _ = tell.send(News::Point(Point { second, players: (1..=count).map(|p| goods.numbers(&m, p)).collect() }));
        }
        if second >= next_picture {
            next_picture += PICTURE;
            if let Some(p) = picture(&m, second) {
                let _ = tell.send(News::Picture(p));
            }
        }
        if stop.load(Ordering::Relaxed) {
            break End::Cancelled;
        }
        if m.defeated(1) {
            break End::Lost;
        }
        if count > 1 && m.defeated(2) {
            break End::Won;
        }
        if second >= settings.minutes * 60 {
            break End::Played;
        }
        if m.tick().is_multiple_of(16) && begun.elapsed() > settings.limit {
            break End::Limit;
        }
        let before = m.tick();
        m.step(&orders);
        goods.look(&m);
        for r in m.refused(before).filter(|r| r.player == 1) {
            let _ = tell.send(News::Refused(second, format!("{:?}: {:?}", r.order, r.why)));
        }
        orders.clear();
        orders.extend(mind.think(&m).into_iter().map(|o| (ai::issuer(1, &o), o)));
        if let Some(o) = &mut opponent {
            orders.extend(o.think(&m).into_iter().map(|o| (ai::issuer(2, &o), o)));
        }
        let log = mind.mind().take_log();
        if !log.is_empty() {
            let _ = tell.send(News::Events(log));
        }
        let said = mind.mind().take_said();
        if !said.is_empty() {
            let _ = tell.send(News::Said(said));
        }
    };
    let _ = picture(&m, second).map(|p| tell.send(News::Picture(p)));
    Ok((end, second))
}

/// A match in which these computer players sit, also those whose recipe only `made` knows.
fn seated(settings: &Settings, seats: &[Computer], made: &[Option<&Made>], book: &Rulebook) -> Result<Match, String> {
    // the lobby's own check needs every one of them to be known to the program, so the seats
    // are filled with the usual computer player first
    crate::play::know_the_usual();
    let stand_ins: Vec<Computer> = seats.iter().map(|_| crate::play::usual(settings.game, 2)).collect();
    let mut m = a_match(settings, &stand_ins, book)?;
    for (i, c) in (1u8..).zip(seats) {
        let plays = |a: &dyn Ai| a.about().plays(m.tribe(i));
        let known = made.get(usize::from(i) - 1).copied().flatten().map(|a| plays(a)).or_else(|| ai::find(c).map(|a| plays(&*a)));
        if !known.unwrap_or(false) {
            return Err(format!("{} cannot play this tribe", c.name));
        }
        m.set_computer(i, Some(c.clone()));
    }
    Ok(m)
}
