//! Computer players.
//!
//! A computer player is a player like any other: it looks at the match and
//! gives the orders a person could give. It runs on one machine only, the
//! host's ([`crew`](crate::crew)), and its orders travel to the others like everybody's. So it may
//! think as it likes (floating point, threads, scripts, other programs), it can
//! never make two machines differ, replays need nothing of it, and only the
//! host has to have it.
//!
//! # Adding one
//!
//! Implement [`Ai`] (what the lobby shows and offers) and [`Brain`] (one of its
//! players in a running match), and [`register`] it when the program starts.
//! Everything else follows from [`About`]: people can choose it for every tribe
//! in [`About::tribes`], at each of its levels.
//!
//! ```
//! use wusel_match::ai::{self, About, Ai, Brain, Seat};
//! use wusel_match::{GameId, Match, Order};
//!
//! struct Lazy(About);
//! struct LazyBrain;
//!
//! impl Ai for Lazy {
//!     fn about(&self) -> &About {
//!         &self.0
//!     }
//!     fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
//!         Box::new(LazyBrain)
//!     }
//! }
//!
//! impl Brain for LazyBrain {
//!     fn think(&mut self, _m: &Match) -> Vec<Order> {
//!         Vec::new() // tomorrow, maybe
//!     }
//! }
//!
//! ai::register(Lazy(About {
//!     id: "lazy".into(),
//!     name: "Lazy".into(),
//!     author: "Somebody".into(),
//!     text: "Does nothing at all.".into(),
//!     tribes: ai::tribes_of(&[GameId::S2]),
//!     levels: vec!["normal".into()],
//!     cheats: vec![],
//!     choices: vec![],
//!     original: false,
//! }));
//! assert!(ai::for_tribe(ai::tribes_of(&[GameId::S2])[0]).iter().any(|a| a.about().id == "lazy"));
//! ```
//!
//! # Cheating
//!
//! Whatever a computer player may that people may not is a [`Cheat`], and people see it
//! wherever they choose or meet that player: [`Computer::cheats`] names all of them, on
//! every machine. That includes looking at parts of the map its people have never seen.
//!
//! # Player-made ones
//!
//! [`Computer::recipe`] is the text that makes such a computer player (see [`set_maker`]). It
//! travels with the seat, so that the next host can go on with it, and is only data: whatever
//! reads it has to expect anything.

use crate::setup::Tribe;
use crate::{GameId, Match, Order};
use serde::{Deserialize, Serialize};
pub use crate::crew::Crew;
use std::sync::{Arc, OnceLock, RwLock};
use wusel_game::game::Command as S4Command;
use wusel_s2::data::BuildingType as S2Building;
use wusel_s2::geometry::Pt as S2Place;

/// The computer player of Settlers IV. It is part of that game's rules: every
/// machine runs it, and old savegames contain it. (With `Tweaks::sturdy_computers` off it plays as
/// the original's.)
pub const S4_OWN: &str = "s4";

/// The same as the original's was, whatever the options say. The lobby shows it after the levels of
/// [`S4_OWN`]. The rules run it, too.
pub const S4_CLASSIC: &str = "s4-classic";
/// The better of the two levels that game gave its computer players.
const CLASSIC_LEVEL: u8 = 2;

/// Nobody plays there but a script: a mode has a player of its own ([`crate::modes`]). It is not in
/// the lists. The recipe is the name of the seat.
pub const SCRIPT: &str = "script";

/// What a computer player may that people may not.
/// (Messages and savegames have the position: add new ones at the end.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Cheat {
    /// Knows the whole map, also what its people have never seen.
    Sight,
    /// Its mines never run dry, or give more.
    Mines,
    /// Its soldiers fight better than a person's would.
    Strength,
    /// Gets goods for nothing, again and again.
    Goods,
    /// Gets soldiers for nothing, again and again.
    Soldiers,
    /// Gets settlers (in Settlers II helpers) for nothing, again and again.
    Settlers,
    /// Begins with more than people do: [`Head`].
    Start,
}

impl Cheat {
    pub const ALL: [Cheat; 7] = [Cheat::Sight, Cheat::Mines, Cheat::Strength, Cheat::Goods, Cheat::Soldiers, Cheat::Settlers, Cheat::Start];
    /// Those that the match itself carries out, for any computer player of any game: see [`Gift`].
    pub const GIFTS: [Cheat; 3] = [Cheat::Goods, Cheat::Soldiers, Cheat::Settlers];

    /// Whether it is called cheating: only what it is given during a match. To know the map, and mines
    /// that never run dry, belong to the computer players of the originals, and [`Cheat::is_bonus`] is
    /// another thing: all of that is said as well, but not by this word.
    pub fn is_cheating(self) -> bool {
        Cheat::GIFTS.contains(&self)
    }

    /// Soldiers that fight better, and more at the start.
    pub fn is_bonus(self) -> bool {
        matches!(self, Cheat::Strength | Cheat::Start)
    }

    /// For texts and files, for ever.
    pub fn name(self) -> &'static str {
        match self {
            Cheat::Sight => "sight",
            Cheat::Mines => "mines",
            Cheat::Strength => "strength",
            Cheat::Goods => "goods",
            Cheat::Soldiers => "soldiers",
            Cheat::Settlers => "settlers",
            Cheat::Start => "start",
        }
    }

    pub fn from_name(name: &str) -> Option<Cheat> {
        Cheat::ALL.into_iter().find(|c| c.name() == name)
    }
}

/// What a computer player with one of [`Cheat::GIFTS`] gets, and how often. [`Match::step`]
/// gives it on every machine alike, whoever is the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gift {
    pub cheat: Cheat,
    pub amount: u16,
    /// Between two times, in seconds of the match at normal speed.
    pub seconds: u16,
}

impl Gift {
    pub const SECONDS: (u16, u16) = (30, 3600);

    /// Most at a time.
    pub fn most(cheat: Cheat) -> u16 {
        match cheat {
            Cheat::Goods => 100,
            Cheat::Settlers => 50,
            Cheat::Soldiers => 20,
            _ => 0,
        }
    }

    /// What it is if nobody says anything else. `None`: this cheat is no gift.
    pub fn usual(cheat: Cheat) -> Option<Gift> {
        let (amount, seconds) = match cheat {
            Cheat::Goods => (12, 120),
            Cheat::Soldiers => (2, 180),
            Cheat::Settlers => (5, 180),
            _ => return None,
        };
        Some(Gift { cheat, amount, seconds })
    }

    /// Inside what is allowed.
    pub fn limited(self) -> Gift {
        let (least, most) = Gift::SECONDS;
        Gift { amount: self.amount.clamp(1, Gift::most(self.cheat).max(1)), seconds: self.seconds.clamp(least, most), ..self }
    }
}

/// What a computer player with [`Cheat::Start`] has at the beginning besides what everybody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    /// 1 to 3, by its level; 0: not one that people allow.
    pub size: u8,
    pub goods: u16,
    /// People who carry, dig and build.
    pub people: u16,
    pub soldiers: u16,
}

impl Head {
    /// What the hard one of Settlers IV always has more than the middle one: about as much as the
    /// middle one has more than the easy one by the game's own start script.
    const HARD: Head = Head { size: 0, goods: 24, people: 5, soldiers: 5 };
    const ALL: [Head; 3] = [Head { size: 1, goods: 40, people: 10, soldiers: 0 }, Head { size: 2, goods: 80, people: 20, soldiers: 5 }, Head { size: 3, goods: 120, people: 30, soldiers: 10 }];
}

/// How quick a computer player is to go to war. Whoever arranges a match chooses it for every seat
/// ([`crate::setup::Place::temper`]), and it stays the same for the whole match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub enum Temper {
    /// As that computer player plays by itself.
    #[default]
    Usual,
    /// Defends itself, but never attacks first.
    Peaceful,
    /// Attacks early and often.
    Aggressive,
}

impl Temper {
    pub const ALL: [Temper; 3] = [Temper::Peaceful, Temper::Usual, Temper::Aggressive];

    /// For texts and files, for ever.
    pub fn name(self) -> &'static str {
        match self {
            Temper::Usual => "usual",
            Temper::Peaceful => "peaceful",
            Temper::Aggressive => "aggressive",
        }
    }

    pub fn from_name(name: &str) -> Option<Temper> {
        Temper::ALL.into_iter().find(|t| t.name() == name)
    }

    /// Of how it was before: `peaceful`, `usual` or `aggressive`.
    pub fn of<T>(self, peaceful: T, usual: T, aggressive: T) -> T {
        match self {
            Temper::Usual => usual,
            Temper::Peaceful => peaceful,
            Temper::Aggressive => aggressive,
        }
    }
}

/// Which computer player has a seat, and how it plays. Everything that has to
/// be shown is in here: other machines may not have that computer player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Computer {
    /// [`About::id`].
    pub ai: String,
    /// From 1 to the number of [`About::levels`].
    pub level: u8,
    /// [`About::name`].
    pub name: String,
    /// All its cheats, those it always has too. In the order of [`Cheat`].
    pub cheats: Vec<Cheat>,
    /// What makes it if somebody made it in the game ([`Ai::recipe`]).
    pub recipe: String,
    /// One for each of its cheats that is a gift, in the same order.
    pub gifts: Vec<Gift>,
}

/// More is no recipe but an attack.
pub const MOST_RECIPE: usize = 16 << 10;

impl Computer {
    /// Without more cheats than it always has.
    pub fn new(ai: &str, level: u8) -> Computer {
        let known = get(ai);
        let mut computer = Computer::bare(ai, level);
        if let Some(ai) = known {
            computer.name.clone_from(&ai.about().name);
            computer.recipe = ai.recipe();
            computer.cheats = ai.about().cheats_at(level);
            computer.wrap_gifts(&*ai);
        }
        computer
    }

    /// The level by which the rules of Settlers IV know it; `None`: it is not part of them.
    pub fn level_by_rules(&self) -> Option<u8> {
        match self.ai.as_str() {
            S4_OWN => Some(self.level),
            S4_CLASSIC => Some(CLASSIC_LEVEL),
            _ => None,
        }
    }

    /// `ai` at the level that is about as strong as `other` among its own. (Whoever has only one is in
    /// the middle.)
    pub fn like(ai: &str, other: &Computer) -> Computer {
        let levels = |ai: &str| get(ai).map_or(1, |a| a.about().levels.len()).max(1);
        let level = match levels(&other.ai) {
            1 => levels(ai).div_ceil(2),
            all => (usize::from(other.level) * levels(ai)).div_ceil(all),
        };
        Computer::new(ai, level as u8)
    }

    /// One of which no more is known.
    fn bare(ai: &str, level: u8) -> Computer {
        Computer { ai: ai.into(), level, name: ai.into(), cheats: Vec::new(), recipe: String::new(), gifts: Vec::new() }
    }

    /// The seat for a computer player that is not registered: one that somebody has just made.
    pub fn of(ai: &dyn Ai, level: u8) -> Computer {
        let about = ai.about();
        let mut computer = Computer { name: about.name.clone(), recipe: ai.recipe(), cheats: about.cheats_at(level), ..Computer::bare(&about.id, level) };
        computer.wrap_gifts(ai);
        computer
    }

    /// A gift for every cheat that is one: those it has, else what `ai` wants, else the usual.
    fn wrap_gifts(&mut self, ai: &dyn Ai) {
        let old = std::mem::take(&mut self.gifts);
        let wanted = ai.gifts();
        let of = |c: Cheat| old.iter().chain(&wanted).find(|g| g.cheat == c).copied().or_else(|| Gift::usual(c));
        self.gifts = self.cheats.iter().filter_map(|&c| Gift::usual(c).and_then(|_| of(c)).map(Gift::limited)).collect();
    }

    /// Change how much it gets and how often. It has to have the cheat.
    pub fn set_gift(&mut self, gift: Gift) -> bool {
        let old = self.gifts.iter_mut().find(|g| g.cheat == gift.cheat && gift == gift.limited());
        old.map(|g| *g = gift).is_some()
    }

    /// Allow it a cheat, or not. Only those in [`About::choices`] can be chosen.
    pub fn set_cheat(&mut self, cheat: Cheat, on: bool) -> bool {
        let ai = find(self).filter(|a| a.about().choices.contains(&cheat) && !a.about().cheats_at(self.level).contains(&cheat));
        if let Some(ai) = &ai {
            self.cheats.retain(|c| *c != cheat);
            self.cheats.extend(on.then_some(cheat));
            self.cheats.sort();
            self.wrap_gifts(&**ai);
        }
        ai.is_some()
    }

    /// Whether it exists like this: known here, that level, no cheat hidden
    /// and none that it cannot have.
    pub fn is_possible(&self) -> bool {
        let Some(ai) = find(self) else { return false };
        let (about, always) = (ai.about(), ai.about().cheats_at(self.level));
        (1..=about.levels.len()).contains(&usize::from(self.level))
            && self.recipe.len() <= MOST_RECIPE
            && self.cheats.is_sorted_by(|a, b| a < b)
            && always.iter().all(|c| self.cheats.contains(c))
            && self.cheats.iter().all(|c| always.contains(c) || about.choices.contains(c))
            && self.gifts.iter().all(|g| *g == g.limited())
            && self.gifts.iter().map(|g| g.cheat).eq(self.cheats.iter().copied().filter(|&c| Gift::usual(c).is_some()))
    }

    /// How strong it is among its own, in three steps: 1, 2 or 3. `None`: it has one level only, or
    /// nobody here knows it.
    pub fn step(&self) -> Option<u8> {
        let levels = find(self).map_or(1, |a| a.about().levels.len());
        (levels > 1).then(|| (usize::from(self.level).clamp(1, levels) * 3).div_ceil(levels) as u8)
    }

    /// What it has more than others at the beginning, if it cheats like that.
    pub fn head(&self) -> Option<Head> {
        let levels = find(self).map_or(3, |a| a.about().levels.len()).max(1);
        let size = (usize::from(self.level).clamp(1, levels) * 3).div_ceil(levels);
        self.cheats.contains(&Cheat::Start).then(|| Head::ALL[size - 1])
    }

    /// What it has more at the beginning by itself, besides [`Computer::head`]: not where Settlers IV
    /// is as in the original, and not in missions.
    pub fn own_head(&self) -> Option<Head> {
        (self.ai == S4_OWN && self.level >= 3).then_some(Head::HARD)
    }

    /// The gifts of this tick. What `cheats` does not name is never given, and never more than
    /// allowed: the seat may come from another machine.
    pub(crate) fn gifts_at(&self, tick: u32, tick_ms: u32) -> impl Iterator<Item = Gift> {
        let due = move |g: &Gift| tick > 0 && tick % (u32::from(g.seconds) * 1000 / tick_ms.max(1)).max(1) == 0;
        self.gifts.iter().filter(|g| self.cheats.contains(&g.cheat)).map(|g| g.limited()).filter(due)
    }
}

/// A kind of computer player, as the lobby shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct About {
    /// Short and for ever: savegames and replays name it.
    pub id: String,
    pub name: String,
    pub author: String,
    /// A sentence about how it plays. (The client may have translations of
    /// this and the name.)
    pub text: String,
    /// The tribes it can play. It never gets another one.
    pub tribes: Vec<Tribe>,
    /// Its levels from weak to strong, at least one. The client translates
    /// "easy", "normal" and "hard".
    pub levels: Vec<String>,
    /// How it always cheats, and from which level on.
    pub cheats: Vec<(u8, Cheat)>,
    /// How else people may let it cheat. [`Cheat::GIFTS`] need nothing of the computer player
    /// and are good for each.
    pub choices: Vec<Cheat>,
    /// It plays like the one of the original game (the Vanilla choice).
    pub original: bool,
}

impl About {
    pub fn plays(&self, tribe: Tribe) -> bool {
        self.tribes.contains(&tribe)
    }

    /// The cheats it always has at a level.
    pub fn cheats_at(&self, level: u8) -> Vec<Cheat> {
        let mut cheats: Vec<Cheat> = self.cheats.iter().filter(|(from, _)| *from <= level).map(|(_, c)| *c).collect();
        cheats.sort();
        cheats.dedup();
        cheats
    }
}

/// The seat a [`Brain`] plays for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seat {
    pub player: u8,
    pub level: u8,
    /// It may look at the whole map: [`Cheat::Sight`].
    pub sees_all: bool,
    /// Different for every match and seat, the same when a match is started
    /// again or loaded.
    pub seed: u64,
    pub temper: Temper,
}

impl Seat {
    /// `of_match`: a number that all seats of a match share.
    pub fn of(player: u8, computer: &Computer, of_match: u64) -> Seat {
        let seed = (of_match ^ u64::from(player)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        Seat { player, level: computer.level, sees_all: computer.cheats.contains(&Cheat::Sight), seed, temper: Temper::Usual }
    }
}

pub trait Ai: Send + Sync {
    fn about(&self) -> &About;

    /// The text from which any machine can make this computer player with
    /// [`set_maker`]'s function; empty: it is part of the program.
    fn recipe(&self) -> String {
        String::new()
    }

    /// Whether it keeps to a [`Temper`] other than its own.
    fn has_tempers(&self) -> bool {
        false
    }

    /// What it gets if it has a cheat of [`Cheat::GIFTS`], where that is not the usual.
    fn gifts(&self) -> Vec<Gift> {
        Vec::new()
    }

    /// Sit down in a match, which may have been running for hours: in place
    /// of somebody who has left, or after the host has changed. `memory` is
    /// what a brain of the same kind left in a savegame ([`Brain::memory`]).
    fn begin(&self, seat: Seat, m: &Match, memory: Option<&[u8]>) -> Box<dyn Brain>;
}

/// Something a computer player has on its mind, for people who want to know: [`Brain::thoughts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thought {
    /// So many buildings still have to be put up.
    Jobs(u32),
    /// The next of them, near this place.
    Next(S2Building, S2Place),
    /// It has so many of these and wants so many.
    Wants(S2Building, u32, u32),
    /// It has looked for a place for one and found none.
    NoPlace(S2Building),
    /// Something important needs more land.
    NeedsLand,
}

/// What a brain finds again in a savegame of any other version, too ([`Brain::lasting`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lasting {
    /// Of what it is, for whoever has to know whether it is still the same.
    pub of: u64,
    /// In a form that later versions can read.
    pub notes: String,
}

/// One computer player in one match.
pub trait Brain: Send {
    /// Called after every tick, 14 to 20 times a second: spread out what takes
    /// long. The orders count as the player's own; the rules check them as
    /// they check everybody's. What has happened: [`Match::s2_news`],
    /// [`Match::s3_news`].
    ///
    /// All players of a match think at the same time, each on any thread. So whoever wants to
    /// play a match again as it was asks for nothing but its own notes and the match.
    fn think(&mut self, m: &Match) -> Vec<Order>;

    /// What it wants to find again when a savegame is loaded. It has to do
    /// without if there is none.
    fn memory(&self) -> Vec<u8> {
        Vec::new()
    }

    /// What it wants to find again whatever version loads the savegame; [`Brain::memory`] is only
    /// for the same one.
    fn lasting(&self) -> Option<Lasting> {
        None
    }

    /// Before its first thought: what [`Brain::lasting`] has said, there or in another version.
    fn recall(&mut self, _: &Lasting) {}

    /// What it is about to do, the most important things first.
    fn thoughts(&self) -> Vec<Thought> {
        Vec::new()
    }

    /// For the debug view, one line each: what it wants to build and where, how it stands with
    /// its army, what it waits for. In the words of its own code: that is for whoever looks for
    /// a fault in it.
    fn plans(&self, _m: &Match) -> Vec<String> {
        Vec::new()
    }

    /// Mistakes in what somebody has written for it, since the last call: for the people at the
    /// machine where it thinks. Only a few, however often something goes wrong.
    fn faults(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// All tribes of these games that people can play, for [`About::tribes`]: also those of other
/// games that are [full tribes](crate::adopted) of one of them.
pub fn tribes_of(games: &[GameId]) -> Vec<Tribe> {
    games.iter().flat_map(|&game| game.all_tribes().map(move |number| Tribe { game, number })).collect()
}

/// Seats as text, for tests and the command line: `"3:2,4:lazy:1"` puts the
/// tribe's usual computer player on seat 3 at level 2 and the one called
/// `lazy` on seat 4 at level 1. What cannot be is left out.
pub fn seats_from_text(text: &str, m: &Match) -> Vec<(u8, Computer)> {
    let one = |seat: &str| {
        let mut parts = seat.trim().split(':');
        let player: u8 = parts.next()?.parse().ok()?;
        let (ai, level) = match (parts.next()?, parts.next()) {
            (level, None) => (stand_in(m.tribe(player))?.ai, level),
            (ai, Some(level)) => (ai.to_owned(), level),
        };
        let level = level.parse().ok()?;
        let fits = get(&ai).is_some_and(|a| a.about().plays(m.tribe(player)) && (1..=a.about().levels.len()).contains(&usize::from(level)));
        (fits && (1..=m.players()).contains(&player)).then(|| (player, Computer::new(&ai, level)))
    };
    text.split(',').filter_map(one).collect()
}

type List = RwLock<Vec<Arc<dyn Ai>>>;

fn list() -> &'static List {
    static LIST: OnceLock<List> = OnceLock::new();
    LIST.get_or_init(|| RwLock::new(vec![Arc::new(S4Own::new()), Arc::new(S4Own::classic())]))
}

/// Add a computer player for everybody to choose. One with the same id is
/// replaced.
pub fn register(ai: impl Ai + 'static) {
    debug_assert!(!ai.about().levels.is_empty(), "an AI needs a level");
    let mut list = list().write().unwrap_or_else(|e| e.into_inner());
    let new: Arc<dyn Ai> = Arc::new(ai);
    match list.iter_mut().find(|a| a.about().id == new.about().id) {
        Some(old) => *old = new,
        None => list.push(new),
    }
}

/// It cannot be chosen any more; matches it plays in go on.
pub fn forget(id: &str) {
    list().write().unwrap_or_else(|e| e.into_inner()).retain(|a| a.about().id != id);
}

/// In the order in which they were registered.
pub fn all() -> Vec<Arc<dyn Ai>> {
    list().read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn get(id: &str) -> Option<Arc<dyn Ai>> {
    if id == SCRIPT {
        static OWN: OnceLock<Arc<ForScripts>> = OnceLock::new();
        return Some(OWN.get_or_init(|| Arc::new(ForScripts::new())).clone());
    }
    all().into_iter().find(|a| a.about().id == id)
}

type Maker = fn(&str) -> Option<Arc<dyn Ai>>;
static MAKER: OnceLock<Maker> = OnceLock::new();

/// Once, when the program starts: what makes a computer player of a recipe
/// that came with a match. `None`: the recipe is no good.
pub fn set_maker(maker: Maker) {
    let _ = MAKER.set(maker);
}

/// The computer player of a seat. A recipe counts more than what this machine
/// knows under the same name.
pub fn find(computer: &Computer) -> Option<Arc<dyn Ai>> {
    if computer.recipe.is_empty() || computer.ai == SCRIPT {
        return get(&computer.ai);
    }
    (computer.recipe.len() <= MOST_RECIPE).then_some(())?;
    MAKER.get()?(&computer.recipe).filter(|a| a.about().id == computer.ai)
}

/// Those that can play this tribe.
pub fn for_tribe(tribe: Tribe) -> Vec<Arc<dyn Ai>> {
    all().into_iter().filter(|a| a.about().plays(tribe)).collect()
}

/// Who plays on for somebody who has left: the first that can, at its middle
/// level.
pub fn stand_in(tribe: Tribe) -> Option<Computer> {
    opponent(tribe, 0)
}

/// Like [`stand_in`], so many levels better, if it has them.
pub fn opponent(tribe: Tribe, better: u8) -> Option<Computer> {
    let ai = for_tribe(tribe).into_iter().next()?;
    let about = ai.about();
    let level = (about.levels.len().div_ceil(2) + usize::from(better)).min(about.levels.len());
    Some(Computer::new(&about.id, level as u8))
}

/// Who gives an order of a brain: its player. Only the game itself can steer the computer player
/// that is part of the rules; a brain may for its own seat.
pub fn issuer(seat: u8, order: &Order) -> u8 {
    match order {
        Order::S4(S4Command::SteerAi { player, .. } | S4Command::AiAttack { player, .. }) if *player == seat => 0,
        _ => seat,
    }
}

/// Plays nothing: nobody here can play the tribe.
pub(crate) struct Asleep;

impl Brain for Asleep {
    fn think(&mut self, _m: &Match) -> Vec<Order> {
        Vec::new()
    }
}

/// Gives no orders: what happens to the player is up to a script.
struct ForScripts(About);

impl ForScripts {
    fn new() -> ForScripts {
        ForScripts(About {
            id: SCRIPT.into(),
            name: "Script".into(),
            author: "Wusel Engine".into(),
            text: "Belongs to a mode of the match.".into(),
            tribes: tribes_of(&GameId::ALL),
            levels: vec!["normal".into()],
            cheats: vec![],
            choices: vec![],
            original: false,
        })
    }
}

impl Ai for ForScripts {
    fn about(&self) -> &About {
        &self.0
    }

    fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Asleep)
    }
}

struct S4Own(About);

impl S4Own {
    fn new() -> S4Own {
        S4Own(About {
            id: S4_OWN.into(),
            name: "Settlers IV".into(),
            author: "Wusel Engine".into(),
            text: "Plans ahead, feeds its mines well and never stands still for good.".into(),
            // the Dark Tribe too, where a map has it
            tribes: (0..5).chain(GameId::S4.adopted().iter().map(|a| a.0)).map(|number| Tribe { game: GameId::S4, number }).collect(),
            levels: ["easy", "normal", "hard"].map(String::from).to_vec(),
            cheats: vec![(1, Cheat::Sight), (1, Cheat::Mines), (2, Cheat::Strength)],
            choices: [&Cheat::GIFTS[..], &[Cheat::Start]].concat(),
            original: true,
        })
    }

    fn classic() -> S4Own {
        let S4Own(own) = S4Own::new();
        S4Own(About {
            id: S4_CLASSIC.into(),
            text: "Plays like the computer in the original game.".into(),
            levels: vec!["classic".into()],
            cheats: own.cheats_at(CLASSIC_LEVEL).into_iter().map(|c| (1, c)).collect(),
            ..own
        })
    }
}

impl Ai for S4Own {
    fn about(&self) -> &About {
        &self.0
    }

    /// (the rules know it: [`Match::set_tempers`])
    fn has_tempers(&self) -> bool {
        true
    }

    /// Never called: the rules run it.
    fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Asleep)
    }
}
