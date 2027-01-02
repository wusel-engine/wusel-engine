// SPDX-License-Identifier: GPL-3.0-or-later

//! A match in which somebody tries things: a panel beside the bar of the time
//! ([`crate::home::playback`]) of a match that is played alone, in all games. Five pages: let it
//! go on until something happens, change things by hand ([`wusel_match::sandbox`]), who is played
//! by the computer, the ways the match has gone side by side, and what whoever cheats can do.
//!
//! Everything done here is an order of the match, so going back, replays and savegames know it;
//! a match in which something was changed counts for nothing outside itself.

use wusel_game::beat::Beat;
use crate::replay::Control;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use winit::event::{ElementState, MouseButton, WindowEvent};
use wusel_input::speed::{self, SPEEDS};
use wusel_match::ai::{self, Computer};
use wusel_match::cheats::Trick;
use wusel_match::chronicle::Number;
use wusel_match::sandbox::Change;
use wusel_match::setup::Tribe;
use wusel_match::stats::Subject;
use wusel_match::until::{Event, Happened, Wait};
use wusel_match::{GameId, Match, Order};
use wusel_net::show::Past;
use wusel_portraits::Thing as Portrait;
use wusel_ui::node::{Chart, Curve, Id, Sign, id};
use wusel_ui::ui::What as Did;

/// The match is looked at for what somebody waits for after so many ticks.
const GLANCE: u32 = 10;
/// Whoever waits for something that never happens gets the match back after so many minutes.
const PATIENCE: u32 = 180;
/// Minutes that somebody can go on at once.
const FAR: u32 = 240;
/// Steps of the slider for people and goods.
const COUNTS: [u16; 8] = [1, 2, 5, 10, 20, 30, 50, 100];
const RADIUS: (u16, u16) = (2, 30);
/// What the lines are compared by. (The strength is read from the states: also that of the time before a line parted.)
const NUMBERS: [Number; 7] = [Number::Land, Number::Buildings, Number::Settlers, Number::Soldiers, Number::Goods, Number::Gold, Number::Beaten];
/// After all of these: how strong a player is.
const STRENGTH: usize = NUMBERS.len();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Part {
    #[default]
    Go,
    Put,
    Players,
    Compare,
    Cheats,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum What {
    #[default]
    House,
    People,
    Goods,
    Land,
    Clear,
}

impl What {
    const ALL: [What; 5] = [What::House, What::People, What::Goods, What::Land, What::Clear];

    fn subject(self) -> Option<Subject> {
        Some(match self {
            What::House => Subject::Building,
            What::People => Subject::Unit,
            What::Goods => Subject::Good,
            What::Land | What::Clear => return None,
        })
    }
}

/// Something that can be put on the land.
struct Thing {
    kind: u16,
    name: String,
    look: Portrait,
}

/// All there is for a tribe: houses, people, goods.
struct Things {
    tribe: Tribe,
    of: [Vec<Thing>; 3],
}

impl Things {
    fn read(m: &Match, player: u8) -> Things {
        let tribe = m.tribe(player);
        let mut of: [Vec<Thing>; 3] = Default::default();
        let known = crate::home::chains::of_tribe(m, tribe);
        if let Some(e) = known.as_ref().and_then(|k| k.economy.as_ref()) {
            for (subject, word) in crate::home::chains::things(e) {
                let (at, look) = match subject {
                    Subject::Building => (0, Portrait::Building(word.into())),
                    Subject::Unit => (1, Portrait::Unit(word.into())),
                    Subject::Good => (2, Portrait::Good(word.into())),
                    Subject::Spell | Subject::General => continue,
                };
                // (machines and the like cannot be put anywhere)
                let Some(kind) = m.number_of(player, subject, word) else { continue };
                if of[at].iter().any(|t| t.kind == kind) {
                    continue;
                }
                let key = wusel_catalog::numbers::key_of(subject, word);
                let name = known.as_ref().and_then(|k| k.names.get(&key)).cloned().unwrap_or_else(|| word.to_owned());
                of[at].push(Thing { kind, name, look });
            }
        }
        Things { tribe, of }
    }
}

/// The numbers of a match in its course: by player and the place in [`NUMBERS`], after so many seconds.
type Course = Vec<[Vec<(u32, u32)>; NUMBERS.len()]>;

fn course(m: &Match, whole: bool) -> Course {
    let (now, end) = (if whole { m.samples() } else { Vec::new() }, m.seconds() as u32);
    let of = |p: u8, n: Number| {
        let before = m.chronicle().curve(p, n).map(|(minute, v)| (minute * 60, v)).filter(|c| c.0 < end || !whole);
        before.chain(now.get(usize::from(p) - 1).map(|s| (end, s[n as usize]))).collect()
    };
    (1..=m.players()).map(|p| NUMBERS.map(|n| of(p, n))).collect()
}

/// A line of the match and its last tick: what its numbers were read for.
type Line = (usize, u32);

/// The numbers of the lines that are not played, read beside the match.
#[derive(Default)]
struct Courses {
    known: BTreeMap<usize, (u32, Arc<Course>)>,
    coming: Option<(Line, Receiver<Course>)>,
}

impl Courses {
    fn tend(&mut self, past: &Past) {
        if let Some(((number, end), from)) = &self.coming {
            match from.try_recv() {
                Ok(course) => _ = self.known.insert(*number, (*end, course.into())),
                Err(TryRecvError::Empty) => return,
                // (it cannot be read: no more tries for this one)
                Err(TryRecvError::Disconnected) => _ = self.known.entry(*number).or_default().0 = *end,
            }
            self.coming = None;
        }
        let new = past.lines().into_iter().find(|w| !w.now && self.known.get(&w.number).is_none_or(|k| k.0 != w.end));
        let Some(way) = new else { return };
        let Some(ending) = past.ending(way.number) else { return };
        let (tell, coming) = channel();
        let read = move || match ending() {
            Ok(m) => _ = tell.send(course(&m, true)),
            Err(e) => log::warn!("another line of the match: {e}"),
        };
        match std::thread::Builder::new().name("course".into()).spawn(read) {
            Ok(_) => self.coming = Some(((way.number, way.end), coming)),
            Err(e) => log::warn!("no thread for the numbers of a match: {e}"),
        }
    }
}

/// How strong everybody was in the course of each line. The match does not keep that: it is read from
/// the states that were kept, beside the match.
#[derive(Default)]
struct Mights {
    /// By line and tick, then by player.
    known: BTreeMap<usize, BTreeMap<u32, Vec<u32>>>,
    coming: Option<(usize, Receiver<(u32, Vec<u32>)>)>,
}

/// So many points of such a curve are enough.
const POINTS: u32 = 24;

/// Which of these states are worth reading, if some are known already: those with a wide gap to all
/// others.
fn worth(states: &[u32], known: &BTreeMap<u32, Vec<u32>>) -> Vec<u32> {
    let (Some(first), Some(last)) = (states.first(), states.last()) else { return Vec::new() };
    let gap = (last - first) / POINTS;
    let mut all: Vec<u32> = Vec::new();
    for &tick in states {
        let near = |t: u32| t.abs_diff(tick) <= gap;
        let [before, after] = [known.range(..=tick).next_back(), known.range(tick..).next()];
        if ![before, after].into_iter().flatten().any(|k| near(*k.0)) && !all.last().is_some_and(|t| near(*t)) {
            all.push(tick);
        }
    }
    all
}

impl Mights {
    fn tend(&mut self, about: &About) {
        if let Some((number, from)) = &self.coming {
            let known = self.known.entry(*number).or_default();
            loop {
                match from.try_recv() {
                    Ok((tick, all)) => _ = known.insert(tick, all),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.coming = None;
                        break;
                    }
                }
            }
        }
        // (the one that is played can be asked itself)
        let (now, tick) = (about.past.lines().into_iter().find(|w| w.now), about.game.tick());
        let ten = about.game.beat().ticks(10_000u32);
        if let Some(known) = now.map(|w| self.known.entry(w.number).or_default())
            && known.range(tick.saturating_sub(ten)..).next().is_none()
        {
            known.insert(tick, about.game.might());
        }
        if self.coming.is_some() {
            return;
        }
        for way in about.past.lines() {
            let Some((states, read)) = about.past.states(way.number) else { continue };
            let known = self.known.entry(way.number).or_default();
            let new = worth(&states, known);
            if new.is_empty() {
                continue;
            }
            let (tell, coming) = channel();
            let work = move || {
                for tick in new {
                    // (one that cannot be read is no reason to ask for it again)
                    let might = read(tick).map_or_else(Vec::new, |m| m.might());
                    if tell.send((tick, might)).is_err() {
                        return;
                    }
                }
            };
            match std::thread::Builder::new().name("strength".into()).spawn(work) {
                Ok(_) => self.coming = Some((way.number, coming)),
                Err(e) => log::warn!("no thread for the strength of the players: {e}"),
            }
            return;
        }
    }

    /// After so many seconds.
    fn curve(&self, number: usize, player: u8, beat: Beat) -> Vec<(u32, u32)> {
        let known = self.known.get(&number).into_iter().flatten();
        let at = |tick: u32| beat.seconds(tick) as u32;
        known.filter_map(|(tick, all)| Some((at(*tick), *all.get(usize::from(player) - 1)?))).collect()
    }
}

/// What the panel is about.
pub struct About<'a> {
    /// The match as it is played.
    pub game: &'a Match,
    pub past: &'a Past,
    /// Who sits here, and whether they see all of the land.
    pub me: u8,
    pub sees: bool,
}

/// What somebody wants with a press on the panel.
#[derive(Default)]
pub struct Wish {
    pub orders: Vec<(u8, Order)>,
    /// So many ticks are to pass at once.
    pub ahead: Option<u32>,
    /// The match is to go on by itself, or to stand still.
    pub paused: Option<bool>,
    /// It is to go so many times as fast as usual.
    pub speed: Option<f32>,
    /// Another line begins here.
    pub part: bool,
    /// The other lines go on up to this tick.
    pub together: Option<u32>,
    pub way: Option<usize>,
    /// A cheat. Before the first one in a match they are asked.
    pub cheat: Option<Control>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Part(Part),
    Pace,
    Minute,
    GoMinute,
    Until(Event),
    Stop,
    For(u8),
    What(What),
    Thing(u16),
    Site,
    Count,
    Computer(u8),
    Sight,
    Number,
    Of(u8),
    Way(usize),
    Split,
    Together,
    Win,
    Lose,
}

impl Press {
    fn id(self) -> Id {
        match self {
            Press::Part(p) => id("lab-part").at(p as usize),
            Press::Pace => id("lab-pace"),
            Press::Minute => id("lab-minute"),
            Press::GoMinute => id("lab-go-minute"),
            Press::Until(e) => id("lab-until").at(e as usize),
            Press::Stop => id("lab-stop"),
            Press::For(p) => id("lab-for").at(p.into()),
            Press::What(w) => id("lab-what").at(w as usize),
            Press::Thing(n) => id("lab-thing").at(n.into()),
            Press::Site => id("lab-site"),
            Press::Count => id("lab-count"),
            Press::Computer(p) => id("lab-computer").at(p.into()),
            Press::Sight => id("lab-sight"),
            Press::Number => id("lab-number"),
            Press::Of(p) => id("lab-of").at(p.into()),
            Press::Way(n) => id("lab-way").at(n),
            Press::Split => id("lab-split"),
            Press::Together => id("lab-together"),
            Press::Win => id("lab-win"),
            Press::Lose => id("lab-lose"),
        }
    }
}

/// A line of the panel, as the page wants it ([`crate::home::playback`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// Signs with names, of which one counts.
    Choose(Vec<Button>),
    /// Players: number, colour, name, and whether they are chosen.
    Players(Vec<(Id, u8, [u8; 4], String, bool)>),
    /// Small pictures of these things of a tribe.
    Things(Tribe, Vec<(Id, String, Portrait, bool)>),
    Set(Id, String, Value),
    Acts(Vec<Button>),
    Chart(Chart, Vec<(usize, [u8; 4], String)>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: Id,
    pub sign: Option<Sign>,
    pub name: String,
    pub note: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Switch(bool),
    Choice(Vec<String>, usize),
    Slider { v: f32, from: f32, to: f32, unit: String },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub note: String,
    pub rows: Vec<Row>,
}

/// The panel, and what it remembers.
#[derive(Default)]
pub struct Lab {
    pub open: bool,
    part: Part,
    /// For whom something is put on the land (0: for whoever sits here).
    player: u8,
    what: What,
    /// The things that were chosen last: a house, a person, a good.
    chosen: [Option<u16>; 3],
    /// The next click on the land puts it there.
    armed: bool,
    site: bool,
    count: usize,
    radius: u16,
    /// How many times as fast as usual the match goes ([`Session::share_speed`]).
    pub speed: f32,
    /// How many minutes somebody wants to go on.
    minutes: u32,
    wait: Option<Wait>,
    /// It goes on by itself until something happens, or for so many ticks.
    waits: bool,
    news: String,
    number: usize,
    things: Vec<Things>,
    courses: Courses,
    mights: Mights,
    /// The computer players that somebody has sent away.
    sent_away: BTreeMap<u8, Computer>,
}

pub fn number_name(n: Number) -> String {
    match n {
        Number::Land => tr!("flow-stat-land"),
        Number::Buildings => tr!("flow-stat-buildings"),
        Number::Settlers => tr!("flow-stat-settlers"),
        Number::Soldiers => tr!("flow-stat-soldiers"),
        Number::Goods => tr!("flow-stat-goods"),
        Number::Gold => tr!("flow-stat-gold"),
        Number::Beaten => tr!("flow-stat-beaten"),
        Number::Strength => tr!("flow-stat-strength"),
        Number::Weapons => tr!("flow-stat-weapons"),
        Number::Lost => tr!("flow-stat-lost"),
        Number::Army => tr!("flow-stat-army"),
    }
}

fn color(m: &Match, player: u8) -> [u8; 4] {
    let [r, g, b] = wusel_formats::gfx::player_color(m.color(player).into());
    [r, g, b, 255]
}

/// A line of the match has a colour of its own, whoever's numbers are shown.
fn color_of_line(number: usize) -> [u8; 4] {
    let [r, g, b] = wusel_formats::gfx::player_color(number % 8);
    [r, g, b, 255]
}

fn players(m: &Match) -> impl Iterator<Item = u8> + '_ {
    (1..=m.players()).filter(|p| m.plays(*p))
}

impl Lab {
    /// The bar's button for the cheats: it opens their page, and closes the panel from there.
    pub fn turn_cheats(&mut self) {
        self.open = !(self.open && self.part == Part::Cheats);
        (self.part, self.armed) = (Part::Cheats, false);
    }

    /// To try things: any page but that of the cheats.
    pub fn open_for_things(&mut self) {
        self.open = true;
        if self.part == Part::Cheats {
            self.part = Part::Go;
        }
    }

    /// Somebody waits for something.
    pub fn waits(&self) -> bool {
        self.waits
    }

    /// Nobody waits for anything any more.
    pub fn rest(&mut self) {
        (self.wait, self.waits) = (None, false);
    }

    /// After a tick that was played, with how many are still to pass at once. True: that was it, the
    /// match stands still now.
    pub fn look(&mut self, m: &Match, ahead: &mut u32) -> bool {
        if !self.waits {
            return false;
        }
        let over = *ahead == 0;
        let found = match &mut self.wait {
            Some(wait) if over || m.tick() % GLANCE == 0 => wait.look(m),
            _ => None,
        };
        self.news = match &found {
            Some(what) => self.told(m, what),
            None if over && self.wait.is_some() => tr!("lab-nothing", n = PATIENCE),
            None if over => tr!("lab-there", at = crate::replay::clock(m.seconds()).as_str()),
            None => return false,
        };
        self.rest();
        *ahead = 0;
        true
    }

    fn told(&self, m: &Match, what: &Happened) -> String {
        let name = |subject, word: &str| {
            let at = if subject == Subject::Building { 0 } else { 2 };
            let kind = m.number_of(self.player, subject, word);
            let known = self.things.iter().find(|t| t.tribe == m.tribe(self.player)).and_then(|t| t.of[at].iter().find(|t| Some(t.kind) == kind));
            known.map_or_else(|| word.to_owned(), |t| t.name.clone())
        };
        match what {
            Happened::Fight => tr!("lab-fight"),
            Happened::Finished(word) => tr!("lab-finished", what = name(Subject::Building, word).as_str()),
            Happened::Empty(word) => tr!("lab-empty", what = name(Subject::Good, word).as_str()),
            Happened::Beaten(p) => tr!("lab-beaten", n = u32::from(*p)),
        }
    }

    /// Before every frame.
    pub fn tend(&mut self, about: &About) {
        if self.player == 0 || !about.game.plays(self.player) {
            self.player = about.me;
        }
        if self.count == 0 {
            (self.count, self.radius, self.minutes) = (4, 8, 10);
        }
        if !self.open {
            return;
        }
        let tribe = about.game.tribe(self.player);
        if matches!(self.part, Part::Put | Part::Go) && self.things.iter().all(|t| t.tribe != tribe) {
            self.things.push(Things::read(about.game, self.player));
        }
        match self.part {
            Part::Compare if self.number == STRENGTH => self.mights.tend(about),
            Part::Compare => self.courses.tend(about.past),
            _ => {}
        }
    }

    pub fn news(&self) -> &str {
        &self.news
    }

    fn things(&self, m: &Match) -> &[Thing] {
        let at = self.what as usize;
        let tribe = m.tribe(self.player);
        self.things.iter().find(|t| t.tribe == tribe).and_then(|t| t.of.get(at)).map_or(&[], |t| t)
    }

    fn change(&self) -> Option<Change> {
        let count = COUNTS[self.count.min(COUNTS.len() - 1)];
        let kind = || self.chosen.get(self.what as usize).copied().flatten();
        Some(match self.what {
            What::House => Change::House { kind: kind()?, site: self.site },
            What::People => Change::People { kind: kind()?, count },
            What::Goods => Change::Goods { kind: kind()?, count },
            What::Land => Change::Land { radius: self.radius },
            What::Clear => Change::Clear,
        })
    }

    /// Whether the next click on the land is for this.
    pub fn is_armed(&self) -> bool {
        self.open && self.part == Part::Put && self.armed && self.change().is_some()
    }

    /// Nothing is in hand any more. False: nothing was.
    pub fn put_away(&mut self) -> bool {
        std::mem::take(&mut self.armed)
    }

    /// A trick needs the word for all of them first; from then on the match counts for nothing.
    fn trick(about: &About, trick: Trick) -> Vec<(u8, Order)> {
        let first = (!about.game.cheats().on(about.me)).then_some(Trick::Switch(true));
        first.into_iter().chain([trick]).map(|t| (about.me, Order::Cheat(t))).collect()
    }

    /// Somebody has pointed at a place of the land, in the coordinates that orders have.
    pub fn put(&self, about: &About, at: [u16; 2]) -> Wish {
        let Some(change) = self.change().filter(|_| self.is_armed()) else { return Wish::default() };
        // (it is seen at once, even while the match stands still)
        Wish { orders: Self::trick(about, Trick::Change { player: self.player, at, change }), ahead: Some(1), ..Wish::default() }
    }

    /// Somebody did something with a line of the panel.
    pub fn press(&mut self, about: &About, at: Id, did: &Did) -> Wish {
        let mut wish = Wish::default();
        let Some(press) = self.all(about).into_iter().find(|p| p.id() == at) else { return wish };
        if *did == Did::Focus {
            return wish;
        }
        self.news.clear();
        let ticks = |minutes: u32| about.game.beat().minutes(minutes);
        match (press, did) {
            (Press::Part(p), Did::Press) => (self.part, self.armed) = (p, false),
            (Press::Pace, Did::Choose(n)) => wish.speed = SPEEDS.get(*n).copied(),
            (Press::Minute, Did::Slide(v)) => self.minutes = (*v as u32).clamp(1, FAR),
            (Press::GoMinute, Did::Press) => {
                self.rest();
                self.waits = true;
                wish.ahead = Some(ticks(self.minutes));
            }
            (Press::Until(event), Did::Press) => {
                (self.wait, self.waits) = (Some(Wait::new(about.game, self.player, event)), true);
                wish.ahead = Some(ticks(PATIENCE));
            }
            (Press::Stop, Did::Press) => {
                self.rest();
                (wish.ahead, wish.paused) = (Some(0), Some(true));
            }
            (Press::For(p) | Press::Of(p), Did::Press) => self.player = p,
            (Press::What(w), Did::Press) => {
                self.what = w;
                self.armed = self.change().is_some();
            }
            (Press::Thing(kind), Did::Press) => {
                if let Some(chosen) = self.chosen.get_mut(self.what as usize) {
                    *chosen = Some(kind);
                    self.armed = true;
                }
            }
            (Press::Site, Did::Switch(on)) => self.site = *on,
            (Press::Count, Did::Slide(v)) if self.what == What::Land => self.radius = (*v as u16).clamp(RADIUS.0, RADIUS.1),
            (Press::Count, Did::Choose(n)) => self.count = (*n).min(COUNTS.len() - 1),
            (Press::Computer(p), Did::Switch(on)) => {
                let computer = match on {
                    true => self.sent_away.remove(&p).or_else(|| ai::stand_in(about.game.tribe(p))),
                    false => {
                        self.sent_away.extend(about.game.computer(p).map(|c| (p, c)));
                        None
                    }
                };
                // (such a match counts for nothing, either)
                wish.orders = vec![(about.me, Order::Cheat(Trick::Look)), (0, Order::Computer { player: p, computer })];
                wish.ahead = Some(1);
            }
            (Press::Sight, Did::Switch(on)) if *on != about.sees => wish.cheat = Some(Control::Sight),
            (Press::Win, Did::Press) => wish.cheat = Some(Control::Win),
            (Press::Lose, Did::Press) => wish.cheat = Some(Control::Lose),
            (Press::Number, Did::Choose(n)) => self.number = (*n).min(STRENGTH),
            (Press::Way(n), Did::Press) => wish.way = Some(n),
            (Press::Split, Did::Press) => wish.part = true,
            (Press::Together, Did::Press) => wish.together = Some(about.game.tick()),
            _ => {}
        }
        wish
    }

    /// Everything there is to press now.
    fn all(&self, about: &About) -> Vec<Press> {
        let mut all: Vec<Press> = [Part::Go, Part::Put, Part::Players, Part::Compare, Part::Cheats].map(Press::Part).into();
        match self.part {
            Part::Go => {
                all.extend([Press::Pace, Press::Minute, Press::GoMinute, Press::Stop]);
                all.extend(Event::ALL.map(Press::Until));
                all.extend(players(about.game).map(Press::For));
            }
            Part::Put => {
                all.extend(players(about.game).map(Press::For));
                all.extend(What::ALL.map(Press::What));
                all.extend(self.things(about.game).iter().map(|t| Press::Thing(t.kind)));
                all.extend([Press::Site, Press::Count]);
            }
            Part::Players => all.extend(players(about.game).map(Press::Computer)),
            Part::Cheats => all.extend([Press::Win, Press::Lose, Press::Sight]),
            Part::Compare => {
                all.extend(players(about.game).map(Press::Of));
                all.extend(about.past.lines().into_iter().map(|w| Press::Way(w.number)));
                all.extend([Press::Number, Press::Split, Press::Together]);
            }
        }
        all
    }

    /// The panel as it is now.
    pub fn sheet(&self, about: &About) -> Option<Sheet> {
        if !self.open {
            return None;
        }
        let parts = [
            (Part::Go, Sign::Faster, tr!("lab-go")),
            (Part::Put, Sign::Brush, tr!("lab-put")),
            (Part::Players, Sign::Person, tr!("lab-players")),
            (Part::Compare, Sign::Layers, tr!("lab-compare")),
            (Part::Cheats, Sign::Star, tr!("cheats-sign")),
        ];
        let one = |(part, sign, name): (Part, Sign, String)| Button { on: part == self.part, ..button(Press::Part(part), Some(sign), name) };
        let mut rows = vec![Row::Choose(parts.into_iter().map(one).collect())];
        let note = match self.part {
            Part::Go => self.go_on(about, &mut rows),
            Part::Put => self.put_things(about, &mut rows),
            Part::Players => self.players(about, &mut rows),
            Part::Compare => self.compare(about, &mut rows),
            Part::Cheats => cheats(about, &mut rows),
        };
        Some(Sheet { title: tr!("lab-title"), note, rows })
    }

    fn faces(&self, about: &About, press: impl Fn(u8) -> Press) -> Row {
        let one = |p: u8| (press(p).id(), p, color(about.game, p), player_name(about, p), p == self.player);
        Row::Players(players(about.game).map(one).collect())
    }

    fn go_on(&self, about: &About, rows: &mut Vec<Row>) -> String {
        let speeds = SPEEDS.iter().map(|s| speed::said(*s, None)).collect();
        let now = SPEEDS.iter().rposition(|s| *s <= self.speed * 1.01).unwrap_or(0);
        rows.push(Row::Set(Press::Pace.id(), tr!("lab-pace"), Value::Choice(speeds, now)));
        if self.waits {
            rows.push(Row::Acts(vec![button(Press::Stop, Some(Sign::Pause), tr!("lab-stop"))]));
            return tr!("lab-waits");
        }
        let minutes = Value::Slider { v: self.minutes as f32, from: 1.0, to: FAR as f32, unit: format!(" {}", tr!("lab-min")) };
        rows.push(Row::Set(Press::Minute.id(), tr!("lab-minute"), minutes));
        let then = about.game.seconds() + u64::from(self.minutes) * 60;
        rows.push(Row::Acts(vec![button(Press::GoMinute, Some(Sign::Faster), tr!("lab-go-minute", at = crate::replay::clock(then).as_str()))]));
        rows.push(self.faces(about, Press::For));
        let until = |e: Event| {
            let name = match e {
                Event::Fight => tr!("lab-until-fight"),
                Event::Finished => tr!("lab-until-finished"),
                Event::Empty => tr!("lab-until-empty"),
                Event::Beaten => tr!("lab-until-beaten"),
            };
            button(Press::Until(e), None, name)
        };
        rows.push(Row::Acts(Event::ALL.map(until).into()));
        tr!("lab-go-note")
    }

    fn put_things(&self, about: &About, rows: &mut Vec<Row>) -> String {
        rows.push(self.faces(about, Press::For));
        // (in the first two games the land follows the houses)
        let has_land = !matches!(about.game.game_of(self.player), GameId::S1 | GameId::S2);
        let one = |w: What| {
            let (sign, name) = match w {
                What::House => (Sign::House, tr!("lab-houses")),
                What::People => (Sign::Person, tr!("lab-people")),
                What::Goods => (Sign::Gem, tr!("lab-goods")),
                What::Land => (Sign::Area, tr!("lab-land")),
                What::Clear => (Sign::Rubber, tr!("lab-clear")),
            };
            Button { on: w == self.what, ..button(Press::What(w), Some(sign), name) }
        };
        rows.push(Row::Choose(What::ALL.into_iter().filter(|w| *w != What::Land || has_land).map(one).collect()));
        let chosen = self.chosen.get(self.what as usize).copied().flatten();
        match self.what {
            What::House => rows.push(Row::Set(Press::Site.id(), tr!("lab-site"), Value::Switch(self.site))),
            What::People | What::Goods => {
                let counts = COUNTS.iter().map(|n| n.to_string()).collect();
                rows.push(Row::Set(Press::Count.id(), tr!("lab-count"), Value::Choice(counts, self.count.min(COUNTS.len() - 1))));
            }
            What::Land => {
                let value = Value::Slider { v: self.radius.into(), from: RADIUS.0.into(), to: RADIUS.1.into(), unit: String::new() };
                rows.push(Row::Set(Press::Count.id(), tr!("lab-radius"), value));
            }
            What::Clear => {}
        }
        let things = self.things(about.game);
        if self.what.subject().is_some() {
            let one = |t: &Thing| (Press::Thing(t.kind).id(), t.name.clone(), t.look.clone(), Some(t.kind) == chosen);
            rows.push(Row::Things(about.game.tribe(self.player), things.iter().map(one).collect()));
        }
        match things.iter().find(|t| Some(t.kind) == chosen) {
            Some(t) if self.is_armed() => tr!("lab-place", what = t.name.as_str()),
            _ if self.is_armed() => tr!("lab-place-any"),
            _ => tr!("lab-choose"),
        }
    }

    fn players(&self, about: &About, rows: &mut Vec<Row>) -> String {
        for p in players(about.game) {
            let name = format!("{p} · {}", player_name(about, p));
            rows.push(Row::Set(Press::Computer(p).id(), name, Value::Switch(about.game.computer(p).is_some())));
        }
        tr!("lab-players-note")
    }

    fn compare(&self, about: &About, rows: &mut Vec<Row>) -> String {
        let lines = about.past.lines();
        rows.push(self.faces(about, Press::Of));
        rows.push(Row::Set(Press::Number.id(), tr!("lab-number"), Value::Choice(NUMBERS.into_iter().map(number_name).chain([tr!("lab-strength")]).collect(), self.number)));
        let at = usize::from(self.player) - 1;
        let own = course(about.game, false);
        let curve = |number: usize, now: bool| {
            if self.number == STRENGTH {
                return self.mights.curve(number, self.player, about.game.beat());
            }
            let of = if now { Some(&own) } else { self.courses.known.get(&number).map(|k| &*k.1) };
            of.and_then(|c| c.get(at)).map(|c| c[self.number].clone()).unwrap_or_default()
        };
        // (the one that is played lies over the others)
        let mut shown: Vec<_> = lines.iter().map(|w| (w.number, w.now, curve(w.number, w.now))).collect();
        shown.sort_by_key(|s| s.1);
        let named = |w: &wusel_net::show::Way| {
            let beat = about.game.beat();
            let [from, end] = [w.parted, w.end].map(|t| crate::replay::clock(beat.seconds(t)));
            match w.number {
                0 => tr!("past-way-first", end = end.as_str()),
                _ => tr!("past-way", from = from.as_str(), end = end.as_str()),
            }
        };
        let who = lines.iter().map(|w| (w.number + 1, color_of_line(w.number), named(w))).collect();
        rows.push(Row::Chart(chart(shown.into_iter().map(|(n, _, points)| (n, points)).collect()), who));
        let mut acts = vec![button(Press::Split, Some(Sign::Plus), tr!("lab-split"))];
        let behind = lines.iter().any(|w| !w.now && w.end < about.game.tick());
        match about.past.growing() {
            Some((n, percent)) => return tr!("lab-growing", n = n as u32 + 1, percent = u32::from(percent)),
            None if behind => acts.push(button(Press::Together, Some(Sign::After), tr!("lab-together"))),
            None => {}
        }
        rows.push(Row::Acts(acts));
        for w in lines.iter().filter(|_| lines.len() > 1) {
            let name = tr!("lab-way", n = w.number as u32 + 1);
            let note = if w.now { tr!("past-way-now") } else { String::new() };
            rows.push(Row::Acts(vec![Button { note, on: w.now, ..button(Press::Way(w.number), None, name) }]));
        }
        if lines.len() > 1 { tr!("lab-compare-note") } else { tr!("lab-compare-first") }
    }
}

/// To win and to lose, where a match can be lost, and to see all of it.
fn cheats(about: &About, rows: &mut Vec<Row>) -> String {
    if about.game.losing(about.me).is_some() {
        // (the others have no words for it in their chat)
        let typed = |word: &str| if about.game.game_of(about.me) == GameId::S4 { word.to_owned() } else { String::new() };
        let win = Button { note: typed("/win"), ..button(Press::Win, Some(Sign::Laurel), tr!("cheats-win")) };
        let lose = Button { note: typed("/lose"), ..button(Press::Lose, Some(Sign::Flag), tr!("cheats-lose")) };
        rows.push(Row::Acts(vec![win, lose]));
    }
    rows.push(Row::Set(Press::Sight.id(), tr!("lab-sight"), Value::Switch(about.sees)));
    tr!("lab-cheats-note")
}

fn button(press: Press, sign: Option<Sign>, name: String) -> Button {
    Button { id: press.id(), sign, name, note: String::new(), on: false }
}

fn player_name(about: &About, p: u8) -> String {
    let computer = about.game.computer(p).map(|c| crate::computers::name(&c));
    computer.unwrap_or_else(|| tr!("player-number", n = u32::from(p)))
}

/// The curves of lines of the match: by number, after so many seconds.
fn chart(lines: Vec<(usize, Vec<(u32, u32)>)>) -> Chart {
    let points = || lines.iter().flat_map(|l| &l.1);
    let (long, high) = (points().map(|p| p.0).max().unwrap_or(0).max(60), points().map(|p| p.1).max().unwrap_or(0).max(4));
    let round = |least: u32| (0..).map(|n: u32| [1, 2, 5][n as usize % 3] * 10u32.pow(n / 3)).find(|s| *s >= least).unwrap_or(least);
    let (step, time) = (round(high.div_ceil(4)), round((long / 60).div_ceil(5)));
    let top = high.div_ceil(step) * step;
    let place = |p: &(u32, u32)| (p.0 as f32 / long as f32, p.1 as f32 / top as f32);
    let curve = |(number, points): &(usize, Vec<(u32, u32)>)| Curve {
        color: color_of_line(*number),
        text: (number + 1).to_string().into(),
        points: points.iter().map(place).collect(),
        ..Curve::default()
    };
    Chart {
        curves: lines.iter().filter(|l| !l.1.is_empty()).map(curve).collect(),
        up: (0..=top / step).map(|n| ((n * step) as f32 / top as f32, (n * step).to_string().into())).collect(),
        along: (0..=long / 60 / time).map(|n| ((n * time * 60) as f32 / long as f32, tr!("lab-axis", n = n * time).into())).collect(),
        ..Chart::default()
    }
}

/// What the mouse does over the land while somebody has something in hand.
#[derive(Default)]
pub struct Aim {
    at: (f32, f32),
    /// A button went down for this; it goes up for it, too.
    held: Option<MouseButton>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aimed {
    /// It is for the match.
    Pass,
    Taken,
    Put(f32, f32),
    /// They want to have nothing in hand any more.
    Away,
}

impl Aim {
    /// `land`: whether there is land at a point, and nothing over it.
    pub fn event(&mut self, event: &WindowEvent, armed: bool, land: impl Fn(f32, f32) -> bool) -> Aimed {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.at = (position.x as f32, position.y as f32);
                Aimed::Pass
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                let ours = matches!(button, MouseButton::Left | MouseButton::Right);
                if !armed || !ours || !land(self.at.0, self.at.1) {
                    return Aimed::Pass;
                }
                self.held = Some(*button);
                if *button == MouseButton::Left { Aimed::Put(self.at.0, self.at.1) } else { Aimed::Away }
            }
            WindowEvent::MouseInput { state: ElementState::Released, button, .. } => {
                if self.held.take_if(|b| b == button).is_some() { Aimed::Taken } else { Aimed::Pass }
            }
            _ => Aimed::Pass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_has_its_curve() {
        let c = chart(vec![(0, vec![(0, 10), (60, 20), (120, 45)]), (2, vec![(0, 10), (120, 30)]), (3, Vec::new())]);
        assert_eq!(c.curves.len(), 2);
        assert_eq!((&*c.curves[1].text, c.curves[1].points[1]), ("3", (1.0, 0.5)));
        assert_eq!(c.up.last().map(|u| (u.0, u.1.to_string())), Some((1.0, "60".into())));
        assert_eq!(c.along.len(), 3);
        // (nothing is known yet)
        assert!(chart(Vec::new()).curves.is_empty());
    }

    #[test]
    fn a_few_states_are_enough_for_a_curve() {
        let mut known = BTreeMap::new();
        assert!(worth(&[], &known).is_empty());
        let all: Vec<u32> = (0..=2400).step_by(10).collect();
        let first = worth(&all, &known);
        assert_eq!((first.len(), first[0], first[1]), (22, 0, 110));
        known.extend(first.into_iter().map(|t| (t, vec![100])));
        // what is known is not read again, and a longer line needs only its end
        assert!(worth(&all, &known).is_empty());
        let longer: Vec<u32> = (0..=3600).step_by(10).collect();
        let more = worth(&longer, &known);
        assert!((5..=8).contains(&more.len()) && more[0] > 2310, "{more:?}");
        let m = Mights { known: [(3, known)].into(), coming: None };
        assert_eq!(m.curve(3, 1, Beat::new(10))[1], (11, 100));
        assert!(m.curve(3, 2, Beat::new(10)).is_empty() && m.curve(1, 1, Beat::new(10)).is_empty());
    }

    #[test]
    fn a_click_puts_something_there() {
        let device_id = winit::event::DeviceId::dummy();
        let moved = |x: f64| WindowEvent::CursorMoved { device_id, position: (x, 5.0).into() };
        let mouse = |state, button| WindowEvent::MouseInput { device_id, state, button };
        let (down, up) = (ElementState::Pressed, ElementState::Released);
        let mut aim = Aim::default();
        let mut on = |e: WindowEvent, armed| aim.event(&e, armed, |x, _| x < 100.0);
        assert_eq!(on(moved(20.0), true), Aimed::Pass);
        assert_eq!(on(mouse(down, MouseButton::Left), false), Aimed::Pass);
        assert_eq!(on(mouse(up, MouseButton::Left), true), Aimed::Pass);
        assert_eq!(on(mouse(down, MouseButton::Left), true), Aimed::Put(20.0, 5.0));
        // (it may be the last one of its kind)
        assert_eq!(on(mouse(up, MouseButton::Left), false), Aimed::Taken);
        assert_eq!(on(mouse(down, MouseButton::Middle), true), Aimed::Pass);
        assert_eq!(on(mouse(down, MouseButton::Right), true), Aimed::Away);
        assert_eq!(on(mouse(up, MouseButton::Right), false), Aimed::Taken);
        // over a window of the game
        on(moved(200.0), true);
        assert_eq!(on(mouse(down, MouseButton::Left), true), Aimed::Pass);
    }
}
