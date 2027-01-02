// SPDX-License-Identifier: GPL-3.0-or-later

//! Free play: a match being arranged, alone or as a room for others.

use super::{
    computers::{ROMANS, as_allowed, can_have_bonus, in_a_word, is_hard},
    key,
    rules::{Profile, playable},
    sheets::on_trial,
    start::device,
};
use crate::{
    menu::{Menu, Over, color},
    out::{Errand, Out},
    words::plain,
    world::*,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::RangeInclusive,
    path::{Path, PathBuf},
};
use wusel_catalog::{MapEntry, What as Map};
use wusel_input::{action::Action, device::{KEYBOARD, MOUSE, TOUCH}, seat::SeatEvent};
use wusel_mapkeys::MapKey;
use wusel_match::{
    modes::Unfit,
    GameId,
    ai::{self, Computer, Temper},
    same_tribes::EACH,
    starts::Kind as How,
    setup::{DARK_TRIBE, Device, GOODS, MINIMAL, MINIMAL_PLUS, Place as Start, Problem, Setup, Tribe, WL_GOALS, WL_STARTS, Wish, WlGame, known_goods},
};
use wusel_options::tribes;
use wusel_ui::{
    node::{Column, Len, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Free {
    /// The line somebody writes.
    pub say: String,
    /// Name of the map that is being read.
    pub waiting: Option<String>,
    /// Why there is no map.
    pub failed: Option<String>,
    /// What the picture of the map shows.
    pub shown: Option<Picture>,
    /// Nobody chose the map: it may change when more people come.
    pub auto: bool,
    /// What was chosen for a map of Widelands.
    pub wl: Option<WlGame>,
    /// The computer player that somebody chose for all places.
    pub all: Option<Computer>,
    /// The place whose handicap somebody sets number by number.
    pub own_handicap: Option<u8>,
    /// Free places have a computer player by themselves while nobody else can come.
    pub filled: bool,
    /// The places that somebody has arranged one by one: what is chosen for all leaves them alone.
    pub by_hand: BTreeSet<u8>,
    pub peace: Peace,
    pub goods: Goods,
    /// What the match is on, and what the map that is being read is.
    pub on: Ground,
    pub coming: Ground,
    /// This is being arranged again, or everything anew.
    pub recall: Option<Recall>,
    /// What stands there is from the last time.
    pub recalled: bool,
    /// The computer players that are not the game's usual one are in the list, too.
    pub others: bool,
    pub rules: Profile,
    /// What somebody looks for among the other rules.
    pub find: String,
    /// Somebody has pressed the start while the map was still being read: it begins as soon as that is there.
    pub starts_soon: bool,
    /// The match that stands there has begun, and nobody has changed it since.
    pub begun: bool,
    /// A match to look for mistakes is arranged here: it is nobody's last match, and the computer plays along at
    /// everybody's place.
    pub testing: bool,
    /// It is the one to watch a computer player in ([`Menu::open_showcase`]).
    pub showing: bool,
    /// Who plays at the place of whoever watches there, if not the same as the opponent.
    pub shown_here: Option<Computer>,
    /// How that one was arranged at first, and what has been said since of the changes ([`Menu::tell_changed`]).
    pub shown_first: Option<Box<Setup>>,
    pub shown_said: u8,
    /// Whose rules matches had before that one ([`Profile::like`]).
    pub rules_before: Option<Option<String>>,
    /// How strong the computer players of a match were before that one ([`Free::all`]).
    pub all_before: Option<Option<Computer>>,
    /// The map that is on its way was for something nobody wants any more.
    pub dropped: bool,
    /// The places in whose list of tribes somebody has unfolded those that only have other pictures
    /// (`false`: folded again), until the list is opened the next time.
    pub pictures: BTreeMap<u8, bool>,
    /// Somebody has asked for the colours that have no name.
    pub all_colors: bool,
    /// How the match on this random map is to begin, until the map is there.
    pub wished: Option<(Option<PathBuf>, super::chance::Wish)>,
}

/// The goods at the start that were chosen for a random map. Its file knows only some of them, and in some games none.
fn goods_of(r: &Recipe) -> Option<u8> {
    let Some(Setting::Name(name)) = r.values.get("start_goods") else { return None };
    match name.as_str() {
        "minimal" => Some(MINIMAL),
        "minimal_plus" => Some(MINIMAL_PLUS),
        "few" => Some(1),
        "medium" => Some(2),
        "many" => Some(3),
        _ => None,
    }
}

/// The goods at the start.
#[derive(Clone, Copy, Debug, Default)]
pub struct Goods {
    /// What the map says; 0: nothing is known of it.
    of_map: u8,
    /// Somebody has chosen them here.
    pub chosen: bool,
}

/// Where a map is from.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    /// Where this machine has it.
    pub path: Option<PathBuf>,
    /// How it was made, if it is a random one.
    pub recipe: Option<Recipe>,
    /// The map itself: a setup on another one is not ours to keep.
    pub map: wusel_match::setup::Map,
}

/// A match that is arranged once more: first its map has to come.
#[derive(Clone, Debug, Default)]
pub struct Recall {
    /// `None`: a clean start.
    pub plan: Option<Plan>,
    /// Somebody chose it: its rules count, and its door is opened, too.
    pub asked: bool,
    /// The map has been asked for.
    opened: bool,
    /// It was made anew from its recipe.
    made: bool,
    /// Its own map is not here: this is another one.
    other: bool,
}

/// Where the peace time of the match comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Peace {
    /// From the preset.
    #[default]
    Usual,
    /// Proposed for a random map: this value of the option.
    Proposed(i32),
    /// Somebody chose it, and it stays.
    Chosen,
}

/// An option that stands beside the players once it is not as usual.
const SEEN_IF_SET: &str = "same_tribes";

/// The line that all other rules are behind, and the page with them.
pub(crate) const MORE_RULES: &str = "more-rules";
pub(crate) const ALL_RULES: &str = "match-rules";

/// What is behind "More …" beside the map of a match.
const FREE_REST: &str = "behind:free-rest";

/// The line beside the players of Settlers IV that opens the tribes of the match ([`Menu::allowed_tribes_sheet`]).
const TRIBES_LINE: &str = "opt:tribes";

/// The only other rules in our menu for Settlers IV.
const FEW_RULES: [&str; 2] = ["match_speed", "cheats"];

/// From so many rules on there is a search.
const MANY_RULES: usize = 20;

/// What the options of a match are about, beside their category: whom people play.
const ABOUT_TRIBES: [&str; 5] = ["same_tribes", "more_tribes", "shared_tribes", "handicap", "guests"];

/// Rules of a match under one heading.
type Group = (String, Vec<Entry>);

/// What [`GOODS`] are called.
pub(crate) const GOODS_NAMES: [&str; 5] = ["goods-minimal", "goods-minimal-plus", "goods-few", "goods-medium", "goods-many"];

/// Minutes of peace that a match on a random map proposes, and with few goods at the start: then it takes
/// longer until there are soldiers.
const PEACE: [u16; 2] = [60, 90];

/// How people begin, once it is said in which way.
fn is_start(o: &Opt) -> bool {
    o.key.starts_with("start_") && o.key != "start_kind"
}

/// The peace at the beginning, and what it brings with it.
pub(super) fn is_of_peace(key: &str) -> bool {
    matches!(key, "peace_time" | "peace_wall" | "peace_machines")
}

/// The choice "own area" of the option `peace_wall`.
const WALL_OWN: i32 = 2;

/// The value of an option of the match.
fn option_of(s: &Setup, key: &str) -> i32 {
    s.options.iter().find(|v| v.0 == key).map_or(0, |v| v.1)
}

/// Whether that means something in this match: a wall needs peace, and nothing waits after one that never ends.
fn counts_in_peace(s: &Setup, key: &str) -> bool {
    let on = |key: &str| s.options.iter().any(|v| v.0 == key && v.1 != 0);
    match key {
        "peace_wall" => on("peace_time") || on("peaceful"),
        "peace_machines" => on("peace_time") && !on("peaceful"),
        _ => true,
    }
}

/// Somebody took a seat at this screen or left it.
pub enum Seated {
    Joined(Device),
    Left,
    Other,
}

impl From<SeatEvent> for Seated {
    fn from(e: SeatEvent) -> Seated {
        match e {
            SeatEvent::Joined(d) if d == MOUSE || d == KEYBOARD => Seated::Joined(Device::Mouse),
            SeatEvent::Joined(d) if d == TOUCH => Seated::Joined(Device::Touch),
            SeatEvent::Joined(_) => Seated::Joined(Device::Controller),
            SeatEvent::Left => Seated::Left,
            _ => Seated::Other,
        }
    }
}

const DOORS: [(Door, &str); 5] =
    [(Door::Here, "door-here"), (Door::Lan, "door-lan"), (Door::Friends, "door-friends"), (Door::Public, "door-public"), (Door::Code, "door-code")];

impl Menu {
    // ---- people at this screen ----

    pub(crate) fn seated(&mut self, seat: usize, what: Seated) {
        match what {
            Seated::Joined(device) => {
                // somebody was made up before anybody touched anything
                if let Some(p) = self.world.people.iter_mut().find(|p| p.seat == seat) {
                    p.device = device;
                    return self.change(|s| {
                        if let Some(p) = s.people.iter_mut().find(|p| p.machine == 0 && p.local == seat as u8) {
                            p.device = device;
                        }
                    });
                }
                let name = self.tw("player-number", &[("n", &(seat + 1).to_string())]);
                self.world.people.push(Local { seat, name: name.clone(), device });
                self.world.people.sort_by_key(|p| p.seat);
                if self.world.setup.is_some() {
                    self.wish(Wish::Join { local: seat as u8, name, device });
                    self.make_room(seat as u8);
                }
            }
            Seated::Left => {
                self.world.people.retain(|p| p.seat != seat);
                if self.world.setup.is_some() {
                    self.wish(Wish::Leave { local: seat as u8 });
                }
            }
            _ => {}
        }
    }

    /// Whoever found no place gets that of a computer player. If there is none
    /// left and nobody chose the map, a larger one comes.
    fn make_room(&mut self, local: u8) {
        let Some(s) = self.world.setup.as_ref().filter(|s| !s.campaign && self.world.host()) else { return };
        if s.person(0, local).is_none_or(|p| p.place.is_some()) {
            return;
        }
        if s.repeat.as_needed {
            let mut there = false;
            self.change(|s| there = s.seat(0, local));
            if there {
                return;
            }
        }
        let Some(s) = self.world.setup.as_ref() else { return };
        let computer = |n: &u8| s.place(*n).is_some_and(|p| p.computer.is_some());
        if let Some(n) = (1..=s.places.len() as u8).rev().find(computer) {
            return self.change(|s| {
                s.set_computer(n, None);
                _ = s.apply(0, Wish::Sit { local, place: Some(n) });
            });
        }
        if self.at.free.auto && self.at.free.waiting.is_none() && !self.others()
            && let Some(path) = self.map_for_all()
        {
            self.take_map(path);
            self.at.free.auto = true;
        }
    }

    fn make_up_somebody(&mut self) {
        if self.world.people.is_empty() {
            let name = self.tw("player-number", &[("n", "1")]);
            self.world.people.push(Local { seat: 0, name, device: Device::Mouse });
        }
    }

    /// Everybody at this screen is in the match; without anybody the first
    /// player is made up.
    fn join_all(&mut self) {
        self.make_up_somebody();
        for p in self.world.people.clone() {
            if self.world.setup.as_ref().is_some_and(|s| s.person(self.world.machine, p.seat as u8).is_none()) {
                self.wish(Wish::Join { local: p.seat as u8, name: p.name, device: p.device });
            }
        }
    }

    /// Something people here want for themselves.
    pub(crate) fn wish(&mut self, w: Wish) {
        if !self.world.host() {
            return self.out(Out::Wish(w));
        }
        self.change(|s| _ = s.apply(0, w));
    }

    /// The host changes the match.
    pub(crate) fn change(&mut self, f: impl FnOnce(&mut Setup)) {
        let Some(s) = self.world.setup.as_mut().filter(|_| self.world.machine == 0) else { return };
        self.at.free.begun = false;
        let before = s.clone();
        f(s);
        self.fill_places();
        self.world.setup.iter_mut().for_each(|s| s.share_tribes(None));
        self.mend_computers(&before);
        self.mend_repeat(&before);
        self.mend_starts(&before);
        self.mend_goods();
        self.mend_peace();
        self.name_rules();
        self.tell_guests();
        if let Some(s) = self.world.setup.as_ref().filter(|s| **s != before) {
            let s = Box::new(s.clone());
            self.out(Out::Setup(s));
        }
    }

    /// In a room everybody is offered the tribes that the host lets in: it stands among the options
    /// of the match, while others may take part and only if it is on.
    fn tell_guests(&mut self) {
        let on = self.world.together() && self.switched("guests") == Some(true);
        let Some(s) = self.world.setup.as_mut().filter(|s| s.show.is_none()) else { return };
        if on != s.options.iter().any(|o| o.0 == "guests") {
            s.options.retain(|o| o.0 != "guests");
            if on {
                s.options.push(("guests".into(), 1));
            }
        }
    }

    /// Peace at the beginning. It follows the goods at the start until somebody
    /// chooses another one.
    fn mend_peace(&mut self) {
        let key = "peace_time";
        let is = |s: &Setup| s.options.iter().find(|o| o.0 == key).map(|o| o.1);
        let Some((s, now)) = self.world.setup.as_ref().and_then(|s| Some((s, is(s)?))) else { return };
        match self.at.free.peace {
            Peace::Chosen => return,
            // (who has one in the preset keeps it)
            Peace::Usual if now != 0 => return,
            Peace::Proposed(p) if p != now => return self.at.free.peace = Peace::Chosen,
            _ => {}
        }
        let new = self.proposed_peace(s);
        self.at.free.peace = new.map_or(Peace::Usual, Peace::Proposed);
        let new = new.unwrap_or(0);
        self.world.setup.iter_mut().flat_map(|s| &mut s.options).filter(|o| o.0 == key).for_each(|o| o.1 = new);
    }

    /// The peace time belongs to the match and not to its preset (for whoever arranges it again).
    pub(crate) fn chosen_peace(&self, s: &Setup) -> Option<(String, i32)> {
        s.options.iter().find(|o| o.0 == "peace_time" && self.at.free.peace == Peace::Chosen).cloned()
    }

    pub(crate) fn proposes_peace(&self) -> bool {
        matches!(self.at.free.peace, Peace::Proposed(_))
    }

    fn proposed_peace(&self, s: &Setup) -> Option<i32> {
        let known = |key: &str| self.world.options.iter().find(|o| o.key == key);
        let wanted = known("random_peace").zip(self.rules_preset()).is_some_and(|(o, p)| p.value(o) != 0);
        let counts = known("peace_time").is_some_and(|o| self.fits_game(o, tag(s.rules())));
        // (a map with a story for several people has its own times)
        let on = self.at.free.on.path.as_deref();
        let story = on.is_some_and(|p| self.world.maps.iter().any(|m| m.coop && m.path() == Some(p)));
        s.strongest().filter(|_| wanted && counts && !story && !s.campaign)?;
        let few = ![2, 3].contains(&known_goods(s.goods));
        Some(wusel_match::options::peace_time(PEACE[usize::from(few)]))
    }

    /// Until somebody chooses the goods at the start, they are what the preset says.
    fn mend_goods(&mut self) {
        let Goods { of_map: 1.., chosen: false } = self.at.free.goods else { return };
        let ours = |s: &&Setup| !s.campaign && s.show.is_none() && s.map == self.at.free.on.map;
        let Some(goods) = self.world.setup.as_ref().filter(ours).map(|s| self.usual_goods(s)) else { return };
        self.world.setup.iter_mut().for_each(|s| s.goods = goods);
    }

    /// What this preset says about the goods at the start. Without it, and in a game that has no
    /// such option, the map decides, and so it does where whoever made it chose them, too.
    fn usual_goods(&self, s: &Setup) -> u8 {
        let made = self.at.free.on.recipe.as_ref().and_then(goods_of).is_some();
        let option = self.world.options.iter().find(|o| o.key == "usual_goods" && !made && self.fits_game(o, tag(s.rules())));
        let wanted = option.zip(self.rules_preset()).map_or(0, |(o, p)| p.value(o));
        if (1..=5).contains(&wanted) { wanted as u8 } else { self.at.free.goods.of_map }
    }

    /// Somebody has chosen others. (Guests only know what their host's rules say about them.)
    fn other_goods(&self, s: &Setup) -> bool {
        if self.world.host() {
            return self.at.free.goods.chosen && s.goods != self.usual_goods(s);
        }
        let usual = self.world.options.iter().find(|o| o.key == "usual_goods" && self.fits_game(o, tag(s.rules())));
        let usual = usual.zip(self.compared_with(&s.called)).map_or(0, |(o, p)| p.value(o));
        (1..=5).contains(&usual) && usual != i32::from(s.goods)
    }

    pub(crate) fn others(&self) -> bool {
        !self.world.host() || self.world.setup.as_ref().is_some_and(|s| s.machines.len() > 1)
    }

    // ---- the map ----

    pub(crate) fn wait_for_map(&mut self, name: &str) {
        (self.at.free.waiting, self.at.free.failed, self.at.free.dropped) = (Some(name.into()), None, false);
        if self.at.free.starts_soon {
            self.world.loading.title = name.into();
        }
    }

    /// Play on this map.
    pub(crate) fn take_map(&mut self, path: PathBuf) {
        (self.at.free.recall, self.at.free.recalled) = (None, false);
        self.open_map(path);
    }

    /// The page for a match on the map in this file, also if the catalogue has not read it yet.
    pub fn play_on(&mut self, ui: &mut Ui, game: Option<GameId>, path: PathBuf, title: &str) {
        if self.world.maps.iter().any(|m| m.path() == Some(&path)) {
            self.take_map(path);
        } else {
            self.wait_for_map(title);
            self.at.free.shown = Some(Picture::Map(path.clone()));
            self.out(Out::OpenMap { game: game.unwrap_or(GameId::S2), path, name: title.into() });
        }
        self.open(ui, "free");
    }

    fn open_map(&mut self, path: PathBuf) {
        if let Some(key) = MapKey::from_path(&path) {
            return self.open_key(key, 0);
        }
        let Some(m) = self.world.maps.iter().find(|m| m.path() == Some(&path)) else { return };
        let (game, name) = (m.game, self.cat(&m.name));
        self.open_file(game, path, name);
    }

    fn open_file(&mut self, game: GameId, path: PathBuf, name: String) {
        self.wait_for_map(&name);
        self.at.free.shown = Some(Picture::Map(path.clone()));
        self.at.free.auto = false;
        self.at.free.coming = Ground { path: Some(path.clone()), ..Ground::default() };
        self.world.last_map = Some(path.clone());
        self.out(Out::OpenMap { game, path, name });
    }

    /// Play on this random map of an original.
    pub(crate) fn take_key_map(&mut self, key: MapKey, teams: u8) {
        (self.at.free.recall, self.at.free.recalled) = (None, false);
        self.open_key(key, teams);
    }

    fn open_key(&mut self, key: MapKey, teams: u8) {
        self.wait_for_map(&key.title());
        self.at.free.shown = Some(Picture::Map(key.path()));
        self.at.free.auto = false;
        self.at.free.coming = Ground { path: Some(key.path()), ..Ground::default() };
        self.out(Out::OpenKey { key, teams });
    }

    /// Play on the random map of this recipe.
    pub(crate) fn take_generated(&mut self, r: Recipe) {
        (self.at.free.recall, self.at.free.recalled, self.at.free.auto) = (None, false, false);
        self.open_generated(r);
    }

    /// A match of computer players alone, to look for mistakes: the way of a random map, with another end.
    pub(crate) fn open_test_match(&mut self, ui: &mut Ui) {
        self.world.setup = None;
        self.forget_map();
        self.at.free.testing = true;
        self.open_random(ui);
    }

    /// Nobody arranges a test match any more: what was arranged before comes back.
    pub(crate) fn leave_test_match(&mut self) {
        (self.at.free.showing, self.at.free.shown_here, self.at.free.shown_first) = (false, None, None);
        if let Some(like) = self.at.free.rules_before.take() {
            self.at.free.rules.like = like;
        }
        if let Some(all) = self.at.free.all_before.take() {
            self.at.free.all = all;
        }
        if std::mem::take(&mut self.at.free.testing) {
            self.at.free.dropped = self.at.free.waiting.is_some();
            self.world.setup = None;
            self.forget_map();
        }
    }

    /// Its first map is there: cheats are allowed, and each team has every tribe, until somebody says otherwise.
    fn arrange_test_match(&mut self) {
        self.change(|s| {
            let mut all = std::mem::take(&mut s.options);
            for (key, v) in [("same_tribes", EACH), ("cheats", 1)] {
                all.retain(|o| o.0 != key);
                all.push((key.into(), v));
            }
            s.set_options(all);
        });
    }

    /// Watch the computer player that everybody gets on hard, on the map it is tried out on, until somebody chooses
    /// another one, or another tribe, map or rule.
    /// (For now: the button goes when it is as good as it shall be.)
    pub(crate) fn open_showcase(&mut self, ui: &mut Ui) {
        let Ok(key) = SHOWCASE.parse() else { return };
        self.world.setup = None;
        self.forget_map();
        (self.at.free.testing, self.at.free.showing, self.at.free.shown_here) = (true, true, None);
        (self.at.free.shown_first, self.at.free.shown_said) = (None, 0);
        // (what is chosen there is for that match alone)
        let all = self.at.free.all.take();
        self.at.free.all_before.get_or_insert(all);
        self.take_key_map(key, 0);
        self.open(ui, "free");
    }

    /// Two hard Romans, one of them at the place of whoever watches and the other at the first one that is left, with the
    /// rules, the goods and the peace they are measured with. The other places are empty; whoever is put there is Roman, too,
    /// and in a team of their own.
    fn arrange_showcase(&mut self) {
        // (the numbers of that balance, too; until somebody leaves this match)
        let before = self.at.free.rules.like.clone();
        self.at.free.rules_before.get_or_insert(before);
        self.rules_like_those_of("ubo");
        self.set_rules();
        let me = self.world.machine;
        // (else they become what the player's own preset says)
        self.at.free.goods.chosen = true;
        self.change(|s| {
            let mut all = std::mem::take(&mut s.options);
            all.retain(|o| o.0 != "peace_time");
            all.push(("peace_time".into(), wusel_match::options::peace_time(PEACE[0])));
            s.set_options(all);
            s.goods = 3;
            let mine = s.players_of(me).first().map_or(0, |n| usize::from(*n) - 1);
            let other = usize::from(mine == 0);
            let mut team = 1;
            for (n, p) in s.places.iter_mut().enumerate() {
                (p.computer, p.plain_start, p.closed) = ((n == other).then(shown), n == other, n != mine && n != other);
                p.tribe = Some(ROMANS);
                p.team = if n == mine {
                    1
                } else {
                    team += 1;
                    team
                };
            }
        });
    }

    fn begin_test_match(&mut self) {
        let Some(mut s) = self.arranged() else { return };
        // (whoever sits here has a computer player like the others, with the same goods at the start)
        let Some(here) = self.plays_here(&s) else { return self.out(Out::TestMatch(s)) };
        let alike = s.places.iter().find(|p| p.computer.as_ref().is_some_and(|c| (&c.ai, c.level) == (&here.ai, here.level))).map(|p| p.plain_start);
        let plain = alike.unwrap_or_else(|| here.ai == ai::S4_OWN || s.begins_plain(&here));
        for n in s.players_of(self.world.machine) {
            if let Some(p) = usize::from(n).checked_sub(1).and_then(|n| s.places.get_mut(n)) {
                p.computer = Some(here.clone());
                p.plain_start = plain;
                // (a plan is for its tribe)
                if self.at.free.showing {
                    p.tribe = super::computers::only_tribe(&here).or(p.tribe);
                }
            }
        }
        self.out(Out::TestMatch(s));
    }

    /// The computer player at the place of whoever watches: like the opponent, or by the plan chosen there, as strong.
    pub(crate) fn plays_here(&self, s: &Setup) -> Option<Computer> {
        let other = s.places.iter().find_map(|p| p.computer.clone()).or_else(|| self.at.free.showing.then(shown))?;
        let here = match &self.at.free.shown_here {
            Some(here) if self.at.free.showing => here.clone(),
            _ => other,
        };
        // (hard is for Romans there, too)
        let fits = s.players_of(self.world.machine).iter().all(|n| self.can_be_hard(s, *n));
        Some(if is_hard(&here) && !fits { as_allowed(Computer::new(&here.ai, 2), &here) } else { here })
    }

    /// What is arranged there is not what the showcase is for any more: somebody plays who is not better than they used to be.
    fn shows_others(&self, s: &Setup) -> bool {
        // (nor is there anything to say where nobody knows such an order)
        if ai::builder(&shown(), Tribe { game: GameId::S4, number: 0 }, true).is_none() {
            return false;
        }
        let (here, mine) = (self.plays_here(s), s.players_of(self.world.machine));
        s.players().into_iter().any(|n| {
            let Some(p) = s.place(n) else { return false };
            let c = if mine.contains(&n) { here.as_ref() } else { p.computer.as_ref() };
            c.is_some_and(|c| super::computers::only_tribe(c).filter(|_| mine.contains(&n)).or(p.tribe).is_none_or(|t| !s.plays_improved(c, t)))
        })
    }

    /// Something about the showcase is not as it was arranged any more: whoever changes it first reads that, and once more
    /// as soon as somebody plays who is not better than they used to be.
    pub(crate) fn tell_changed(&mut self, ui: &mut Ui) {
        if !self.at.free.showing || self.is_reading() || !["free", ALL_RULES].contains(&self.page()) {
            return;
        }
        let Some(s) = &self.world.setup else { return };
        let Some(first) = &self.at.free.shown_first else {
            self.at.free.shown_first = Some(Box::new(s.clone()));
            return;
        };
        let of = |s: &Setup| -> Vec<_> { s.places.iter().map(|p| (p.computer.clone(), p.closed, p.tribe, p.team, p.temper, p.plain_start, p.most_soldiers)).collect() };
        let here = self.plays_here(s).is_none_or(|c| c == shown());
        let same = here && s.map == first.map && s.goods == first.goods && s.options == first.options && s.changes == first.changes && of(s) == of(first);
        let now = if self.shows_others(s) { 2 } else { u8::from(!same) };
        if now <= self.at.free.shown_said {
            return;
        }
        self.at.free.shown_said = now;
        let mut q = self.question("showcase-changed", "showcase-changed-text", &["ok"]);
        if now > 1 {
            q.text = format!("{}\n\n{}", q.text, self.t("showcase-other"));
        }
        self.over(ui, None, Place::Center, Over::Ask(q, crate::menu::Then::Nothing));
    }

    /// The next strength for the computer player of a place, as a press on its sign goes through them in the original:
    /// easy, normal, hard, then the one that plays as it did in the original, and from the beginning.
    fn next_strength(&mut self, n: u8) {
        let Some(s) = self.world.setup.as_ref().filter(|s| self.world.host() && !s.campaign) else { return };
        let here = self.plays_here(s).filter(|_| self.at.free.showing);
        let own = here.is_some() && self.own_at(s, n).is_some();
        let Some(now) = (if own { here.clone() } else { s.place(n).and_then(|p| p.computer.clone()) }) else { return };
        let offered = self.computers_here(s, n);
        let Some(usual) = offered.first().map(|c| c.ai.clone()) else { return };
        let plan = super::computers::is_a_plan(&now);
        let old = |ai: &str| ai == ai::S4_CLASSIC && usual == ai::S4_OWN;
        let among = if plan || now.ai == usual || old(&now.ai) { usual.as_str() } else { now.ai.as_str() };
        let mut all: Vec<Computer> = offered.iter().filter(|c| c.ai == among || among == usual && old(&c.ai)).cloned().collect();
        all.sort_by_key(|c| (old(&c.ai), c.level));
        if plan {
            // (another level still builds by the plan that was chosen)
            all.iter_mut().filter(|c| c.ai == usual).for_each(|c| *c = Computer::new(&now.ai, c.level));
        }
        let at = all.iter().position(|c| (&c.ai, c.level) == (&now.ai, now.level)).map_or(0, |at| at + 1);
        let Some(new) = all.get(at % all.len().max(1)).cloned() else { return };
        if own {
            self.at.free.shown_here = Some(new);
        } else {
            // (the one where somebody sits stays who it is)
            if self.at.free.showing {
                self.at.free.shown_here = here;
            }
            self.set_by_hand(n, Some(new));
        }
    }

    fn open_generated(&mut self, r: Recipe) {
        // (its picture is there already if somebody comes from the page that makes them)
        let shown = self.at.generator.recipe == r && self.world.generator.picture > 0;
        self.at.free.shown = shown.then_some(Picture::Generated(self.world.generator.picture));
        let name = self.tw("map-generated", &[("seed", &r.seed)]);
        self.wait_for_map(&name);
        self.at.free.coming = Ground { recipe: Some(r.clone()), ..Ground::default() };
        // (the client says where it is)
        self.world.last_map = None;
        self.out(Out::OpenGenerated(r));
    }

    // ---- as last time ----

    /// Arrange the same match once more; `None`: begin anew with everything.
    pub(crate) fn recall(&mut self, plan: Option<Plan>, asked: bool) {
        (self.at.free.recall, self.at.free.recalled, self.at.free.failed) = (Some(Recall { plan, asked, ..Recall::default() }), false, None);
        self.go_on_recalling();
    }

    /// Ask for its map as soon as it is known where it is.
    fn go_on_recalling(&mut self) {
        let Some(r) = self.at.free.recall.clone().filter(|r| !r.opened) else { return };
        if !self.world.host() {
            return self.forget_map();
        }
        let path = r.plan.as_ref().and_then(|p| p.path.as_ref());
        let here = r.plan.as_ref().is_some_and(|p| self.key_of_plan(p).is_some()) || path.is_some_and(|p| self.world.maps.iter().any(|m| m.path() == Some(p)));
        if !here && !self.world.knows_maps() {
            // (where it was the last time: nobody has to wait for all the others)
            if let Some((p, path)) = r.plan.as_ref().zip(path).filter(|(_, path)| path.exists()) {
                let name = p.setup.as_ref().map_or(String::new(), |s| s.map.name.clone());
                self.set_recall(|r| r.opened = true);
                self.open_file(p.game(), path.clone(), name);
                return self.at.free.auto = !r.asked;
            }
            // the list is still being read
            let name = r.plan.as_ref().and_then(|p| p.setup.as_ref()).map_or(String::new(), |s| s.map.name.clone());
            return self.wait_for_map(&name);
        }
        self.set_recall(|r| r.opened = true);
        match r.plan.as_ref().map(|p| self.map_of(p)).unwrap_or_default() {
            Where::At(path) => self.open_map(path),
            Where::Made(recipe) => {
                self.set_recall(|r| r.made = true);
                self.open_generated(recipe);
            }
            Where::Nowhere => self.open_another(),
        }
        self.at.free.auto = !r.asked;
    }

    /// Its own map is gone.
    fn open_another(&mut self) {
        self.set_recall(|r| r.other = true);
        match self.map_for_all() {
            Some(path) => self.open_map(path),
            None => {
                self.forget_map();
                self.at.free.failed = Some(self.t("free-no-maps"));
            }
        }
    }

    /// The map that was asked for does not come any more.
    pub fn forget_map(&mut self) {
        (self.at.free.waiting, self.at.free.recall) = (None, None);
    }

    fn set_recall(&mut self, f: impl FnOnce(&mut Recall)) {
        if let Some(r) = &mut self.at.free.recall {
            f(r);
        }
    }

    /// The random map of an original on which it is: everything about it is in its name.
    fn key_of_plan(&self, p: &Plan) -> Option<MapKey> {
        MapKey::from_path(Path::new(&p.file)).filter(|k| self.key_games().contains(&key::game_of(k)))
    }

    /// Where the map of a match is that was arranged another time, or somewhere else.
    pub(crate) fn map_of(&self, p: &Plan) -> Where {
        if let Some(key) = self.key_of_plan(p) {
            return Where::At(key.path());
        }
        let maps = || self.world.maps.iter().filter(|m| m.game == p.game() && m.needs.is_none());
        let at = |m: &wusel_catalog::MapEntry| m.path().map(|p| Where::At(p.into()));
        if let Some(m) = p.path.as_ref().and_then(|path| maps().find(|m| m.path() == Some(path))) {
            return at(m).unwrap_or_default();
        }
        if let Some(r) = p.recipe.as_ref().filter(|r| self.world.can.generator && self.world.generator.games.contains(&r.game)) {
            return Where::Made(r.clone());
        }
        let file = |m: &&wusel_catalog::MapEntry| m.path().and_then(|p| p.file_name()).is_some_and(|n| !p.file.is_empty() && n.to_string_lossy() == p.file);
        let name = p.setup.as_ref().map_or("", |s| &s.map.name);
        let named = |m: &&wusel_catalog::MapEntry| !name.is_empty() && self.cat(&m.name) == name;
        let places = p.setup.as_ref().map_or(0, |s| s.repeat.places.len());
        let named = || maps().filter(named).min_by_key(|m| usize::from(m.players).abs_diff(places));
        maps().find(file).or_else(named).and_then(at).unwrap_or_default()
    }

    /// The preset for matches says the same about them as the one that this match was arranged with.
    fn has_rules_of_plan(&self, p: &Plan) -> bool {
        let old = self.preset_at(&p.preset).map(|n| &self.world.presets[n]);
        old.zip(self.rules_preset()).is_some_and(|(old, now)| self.same_rules(old, now))
    }

    /// The rules for a match that was arranged another time.
    fn rules_like(&self, p: &Plan, asked: bool) -> Vec<(String, i32)> {
        let Some(now) = self.rules_preset() else {
            return p.setup.as_ref().map(|s| s.options.clone()).unwrap_or_default();
        };
        let same = self.has_rules_of_plan(p);
        let old = p.setup.as_ref().map_or(&[][..], |s| &s.options);
        let game = p.setup.as_ref().map(|s| s.rules());
        // (older versions allowed more in every match: whoever has such a tribe there keeps it)
        let foreign = |t: Tribe| t == DARK_TRIBE || t.game == GameId::S4 && t.is_adopted();
        let allowed = asked || p.own.contains_key(tribes::KEY) || p.setup.as_ref().is_some_and(|s| s.places.iter().any(|p| p.tribe.is_some_and(foreign)));
        let gone = if self.world.installed("s3") { 0 } else { tribes::OF_THREE };
        let of = |o: &Opt| {
            let own = p.own.get(&o.key).copied();
            let v = match () {
                // (one without the files of Settlers III cannot allow its tribes)
                _ if o.key == tribes::KEY && allowed => tribes::allowed(old) & !gone,
                // (one that was kept with a name is as it was)
                _ if !asked && self.left_out(o) => 0,
                // (it is a new match, and nobody is asked for this any more)
                _ if game.is_some_and(|g| wusel_options::is_decided(&o.key, g.into())) => self.usual_rule(now, o, game),
                _ if same => own.unwrap_or_else(|| self.usual_rule(now, o, game)),
                // (what it does not mention came later: as if it did not exist)
                _ if asked => old.iter().find(|v| v.0 == o.key).map_or(o.presets.map_or(0, |p| p[0]), |v| v.1),
                // another preset counts now, but this belongs to the match
                _ if o.key.starts_with("start_") || o.key == "repeat_map" => own.unwrap_or_else(|| self.usual_rule(now, o, game)),
                _ => self.usual_rule(now, o, game),
            };
            (o.key.clone(), o.kind.limit(v))
        };
        self.world.options.iter().filter(|o| o.rule && o.presets.is_some()).map(of).collect()
    }

    /// The map for it is there. `new`: what that map says of itself.
    fn recalled(&mut self, ui: &mut Ui, new: Setup, r: Recall) {
        let mut old = r.plan.as_ref().and_then(|p| p.setup.clone());
        // (once everybody began as Romans in Settlers IV: nobody had chosen them)
        if let (Some(p), Some(old)) = (&r.plan, &mut old)
            && !r.asked && p.filled.is_none()
            && old.places.iter().all(|p| !p.fixed && p.tribe == Some(Tribe { game: GameId::S4, number: 0 }))
        {
            old.places.iter_mut().for_each(|p| p.tribe = None);
        }
        // (and once the easy and the normal one of Settlers IV began with a bonus that nobody had chosen)
        if let (Some(p), Some(old)) = (&r.plan, &mut old)
            && !r.asked && !p.bonus_chosen
        {
            old.places.iter_mut().filter(|p| p.computer.as_ref().is_some_and(can_have_bonus)).for_each(|p| p.plain_start = true);
        }
        // the file of a random map is another one now: made again it is as it was
        if let (Some(p), Some(old)) = (&r.plan, &old)
            && let Some(recipe) = &p.recipe
            && !r.made && !r.other && !new.is_on_the_map_of(old)
        {
            self.at.free.recall = Some(Recall { made: true, ..r.clone() });
            return self.open_generated(recipe.clone());
        }
        let mut s = new;
        let mut people = Vec::new();
        if let Some(now) = self.world.setup.take() {
            // whoever is in the room stays
            (s.machines, people) = (now.machines, now.people);
        }
        people.retain(|p| p.machine != 0);
        self.make_up_somebody();
        people.extend(self.world.people.iter().map(|p| wusel_match::setup::Person {
            machine: 0,
            local: p.seat as u8,
            name: p.name.clone(),
            device: p.device,
            place: None,
            ready: false,
        }));
        if let Some(m) = s.machines.first_mut() {
            m.games = self.world.can_play();
        }
        let mut lost = Vec::new();
        let mut watched = Vec::new();
        let mut changes = None;
        (self.at.free.filled, self.at.free.by_hand) = (true, BTreeSet::new());
        self.forget_rules();
        match (&r.plan, &old) {
            (Some(p), Some(old)) => {
                if s.is_on_the_map_of(old) {
                    (self.at.free.filled, self.at.free.by_hand) = (p.filled == Some(true), p.by_hand.clone());
                }
                // (what is another number than the map's was chosen by somebody)
                let chosen = r.asked || p.goods_chosen.unwrap_or(old.goods != s.goods);
                self.at.free.goods.chosen = chosen && s.is_on_the_map_of(old);
                if r.asked || p.apart {
                    self.rules_like_those_of(&p.preset);
                }
                lost = s.arrange_like(old, self.rules_like(p, r.asked));
                s.seat_as_before(people, old);
                watched = old.people.iter().filter(|p| p.place.is_none()).map(|p| p.local).collect();
                self.at.free.wl = s.wl.or(self.at.free.wl);
                // (the numbers belong to the preset, too)
                let here = self.has_rules_of_plan(p);
                // (with another preset the rules are what they were, or all are new)
                let chosen = if here { p.own.contains_key("peace_time") } else { r.asked };
                self.at.free.peace = if chosen { Peace::Chosen } else { Peace::Usual };
                changes = (r.asked && !here).then(|| old.changes.clone());
            }
            _ if r.plan.is_none() => {
                self.at.free.wl = None;
                people.into_iter().for_each(|p| _ = s.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device }));
            }
            _ => people.into_iter().for_each(|p| _ = s.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device })),
        }
        let same = old.as_ref().is_some_and(|old| s.is_on_the_map_of(old));
        self.world.setup = Some(s);
        if same {
            self.areas_are_drawn(r.plan.as_ref().is_some_and(|p| p.drawn));
        }
        for p in self.world.people.clone() {
            let as_before = same && watched.contains(&(p.seat as u8));
            if !as_before {
                self.make_room(p.seat as u8);
            }
        }
        if r.plan.is_none() || self.world.setup.as_ref().is_some_and(|s| s.options.is_empty()) {
            self.set_rules();
        }
        // alone on purpose, or because the others are not here now?
        let fewer = old.as_ref().is_some_and(|s| s.people.len() > self.world.people.len());
        let waits = fewer || r.plan.as_ref().is_some_and(|p| p.door != Door::Here);
        let alone = !self.others() && !(same && (r.asked || !waits));
        // (somebody to play against)
        self.at.free.filled |= alone && self.world.setup.as_ref().is_some_and(|s| s.players().len() < 2);
        self.strength_as_there();
        self.rules_are_taken_over();
        self.give_other_numbers(&[]);
        self.change(|s| {
            if let Some(changes) = changes {
                s.changes = changes;
            }
        });
        self.at.free.recalled = r.plan.is_some() && !r.asked;
        if let Some(s) = self.world.setup.clone() {
            self.out(Out::Setup(Box::new(s)));
        }
        let mut words = Vec::new();
        if let Some(old) = old.filter(|_| r.other) {
            words.push(self.tw("plan-map-gone", &[("name", &old.map.name)]));
        }
        if !lost.is_empty() {
            let names: Vec<String> = lost.iter().map(|t| format!("{} {}", badge(tag(t.game)), self.tribe_name(*t))).collect();
            words.push(self.tw("plan-tribe-gone", &[("names", &names.join(", "))]));
        }
        if !words.is_empty() {
            ui.notify(&words.join(" "), 7.0);
        }
        let door = r.plan.map_or(Door::Here, |p| p.door);
        if r.asked && door != Door::Here && self.world.lobby.door == Door::Here && self.door_names().iter().any(|d| d.0 == door) {
            match self.asks_first(door) {
                true => self.ask_online(ui, vec![Out::Door(door)]),
                false => self.set_door(door),
            }
        }
    }

    /// (Only what [`Menu::asks_first`] does not hold back.)
    pub(crate) fn set_door(&mut self, door: Door) {
        let before = std::mem::replace(&mut self.world.lobby, Lobby { door, ..Lobby::default() }).door;
        self.out(Out::Door(door));
        self.door_moved(before);
    }

    /// The places are for people while a door is open, and for computer players while there is none.
    pub(crate) fn door_moved(&mut self, before: Door) {
        match (before, self.world.lobby.door) {
            (Door::Here, Door::Here) => {}
            (Door::Here, _) => {
                self.empty_places();
                self.change(|_| {});
            }
            (_, Door::Here) => self.change(|_| {}),
            _ => {}
        }
    }

    /// A match without a map is the one of the last time, or on a map that fits.
    pub(crate) fn first_map(&mut self) {
        if self.at.free.recall.as_ref().is_some_and(|r| !r.opened) {
            return self.go_on_recalling();
        }
        if self.world.setup.is_some() {
            // (the room is gone, and nobody can come any more)
            if self.page() == "free" && !self.places_to_fill().is_empty() {
                self.change(|_| {});
            }
            return;
        }
        let f = &self.at.free;
        let wanted = f.starts_soon || ["free", "people", "starts", "repeat", ALL_RULES].contains(&self.page());
        if !wanted || f.waiting.is_some() || f.failed.is_some() || !self.world.host() {
            return;
        }
        if let Some(plan) = self.world.memory.now.clone().filter(|p| p.setup.is_some() && self.shows(p.game())) {
            return self.recall(Some(plan), false);
        }
        let people = self.world.people.len() as u8;
        let last = |l: &&PathBuf| self.world.maps.iter().any(|m| m.path() == Some(l) && m.players >= people && self.shows(m.game));
        let last = self.world.last_map.as_ref().filter(last).cloned();
        let known = last.is_some() || self.world.knows_maps();
        match last.or_else(|| self.map_for_all()) {
            Some(p) if known => {
                self.take_map(p);
                self.at.free.auto = true;
            }
            None if self.world.knows_maps() => self.at.free.failed = Some(self.t("free-no-maps")),
            // the list is still being read
            _ => {}
        }
    }

    /// A small map with places for everybody at this screen: one of the game itself, if it has
    /// any (among those people make are some where nothing can be built), and one that is won by
    /// defeating everybody.
    fn map_for_all(&self) -> Option<PathBuf> {
        let people = self.world.people.len() as u8;
        self.usual_map(self.world.maps.iter(), people.max(2)..=people.max(4))?.path().map(PathBuf::from)
    }

    /// The one of these maps a new player gets along with best.
    pub(crate) fn usual_map<'a>(&self, maps: impl Iterator<Item = &'a MapEntry>, places: RangeInclusive<u8>) -> Option<&'a MapEntry> {
        let fits = |m: &&MapEntry| !m.single_player && places.contains(&m.players) && m.needs.is_none() && matches!(m.what, Map::File(_));
        let games = self.own_first([GameId::S4, GameId::S3, GameId::S2, GameId::Wl, GameId::S1]);
        let game = |m: &MapEntry| games.iter().position(|g| *g == m.game);
        maps.filter(fits).filter_map(|m| Some(((game(m)?, m.asks, m.own, m.extent(), &m.source), m))).min_by_key(|m| m.0).map(|m| m.1)
    }

    /// The map that was asked for is there: a setup made with
    /// `Setup::for_map` (or `set_campaign`). People, computers and rules stay.
    pub fn map_opened(&mut self, ui: &mut Ui, map: Result<Setup, String>) {
        let is_there = map.is_ok();
        self.take_opened(ui, map);
        self.tell_changed(ui);
        if self.at.free.starts_soon && !self.is_reading() {
            self.stay_here(ui);
            // (not the match on the map before it)
            if is_there && self.at.free.failed.is_none() {
                self.begin(ui);
            }
        }
    }

    /// These places of the map have no room for the temple of the Dark Tribe: whoever has it there is told and gets another
    /// one by chance.
    pub fn temples_known(&mut self, ui: &mut Ui, without: &[u8]) {
        let dark = |s: &Setup, n: &u8| s.place(*n).is_some_and(|p| p.tribe == Some(DARK_TRIBE));
        let Some(s) = &self.world.setup else { return };
        let had: Vec<u8> = s.players().into_iter().filter(|n| dark(s, n)).collect();
        self.change(|s| s.know_temples(without));
        let Some(s) = &self.world.setup else { return };
        let lost: Vec<String> = had.iter().filter(|n| !dark(s, n)).map(|n| self.who_at(s, *n)).collect();
        if !lost.is_empty() {
            ui.notify(&format!("{}: {}", lost.join(", "), self.t("dark-no-room")), 7.0);
        }
        self.refresh(ui);
    }

    /// Nobody waits for the start any more.
    pub(crate) fn stay_here(&mut self, ui: &mut Ui) {
        self.at.free.starts_soon = false;
        self.world.loading = Loading::default();
        if self.page() == "loading" {
            self.open(ui, "free");
        }
    }

    /// Somebody has pressed the start, and the map is still on its way.
    pub fn starts_soon(&self) -> bool {
        self.at.free.starts_soon
    }

    /// The map is on its way.
    fn is_reading(&self) -> bool {
        let f = &self.at.free;
        f.failed.is_none() && (f.waiting.is_some() || self.world.setup.is_none())
    }

    fn take_opened(&mut self, ui: &mut Ui, map: Result<Setup, String>) {
        if std::mem::take(&mut self.at.free.dropped) {
            return;
        }
        self.at.free.waiting = None;
        let recall = self.at.free.recall.take();
        // (whoever only looks at the page has not chosen anything)
        self.touched |= !self.at.free.auto || recall.as_ref().is_some_and(|r| r.plan.is_none());
        match map {
            // (a file that is there and cannot be read is as good as gone)
            Err(_) if recall.as_ref().is_some_and(|r| r.plan.is_some() && !r.other) => {
                self.at.free.recall = recall;
                self.open_another();
                self.at.free.auto = true;
            }
            Err(why) => {
                if self.world.setup.is_none() {
                    self.at.free.failed = Some(why.clone());
                }
                if self.at.free.starts_soon {
                    // (going back closes whatever is open: the reason is said after that)
                    self.stay_here(ui);
                }
                self.error(ui, &why);
            }
            Ok(mut new) => {
                self.at.free.failed = None;
                self.forget_land();
                let on = std::mem::take(&mut self.at.free.coming);
                if let Some(goods) = on.recipe.as_ref().and_then(goods_of) {
                    new.goods = goods;
                }
                self.at.free.on = Ground { path: on.path.or_else(|| self.world.last_map.clone()), map: new.map.clone(), ..on };
                self.at.free.goods = Goods { of_map: known_goods(new.goods), chosen: false };
                if let Some(r) = recall.filter(|_| !new.campaign) {
                    self.recalled(ui, new, r);
                    return self.refresh(ui);
                }
                let fresh = self.world.setup.is_none();
                // (whom somebody has chosen stays; on a new map no place is empty)
                self.at.free.filled = true;
                let stays = |n: &u8| self.world.setup.as_ref().and_then(|s| s.place(*n)).is_some_and(|p| p.computer.is_some());
                let by_hand = self.at.free.by_hand.iter().copied().filter(stays).collect();
                self.at.free.by_hand = by_hand;
                let mut before = Vec::new();
                let setup = match self.world.setup.take() {
                    Some(mut old) if !old.campaign && !new.campaign => {
                        before = playable(&old);
                        let fixed = new.places.iter().map(|p| p.tribe.filter(|_| p.fixed)).collect();
                        let before = old.repeat.clone();
                        let wishes = old.wl.or(self.at.free.wl);
                        old.set_map(new.map.clone(), fixed);
                        old.goods = new.goods;
                        // (a map of another game that is played like that has nothing special)
                        old.wl = old.wl.map(|_| new.wl.unwrap_or_default()).map(|map| wishes.map_or(map, |w| w.on(map)));
                        for (n, p) in new.places.iter().enumerate() {
                            old.places[n].team = p.team;
                            if p.closed != old.places[n].closed {
                                old.set_closed(n as u8 + 1, p.closed);
                            }
                        }
                        old.repeat_as_before(&new, &before);
                        old.set_script(new.script);
                        old
                    }
                    Some(old) => {
                        // a mission has places and people of its own
                        let mut s = Setup { machines: old.machines, shared: new.campaign, ..new };
                        for p in old.people {
                            s.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device });
                        }
                        s
                    }
                    None => new,
                };
                self.world.setup = Some(setup);
                self.join_all();
                for p in self.world.people.clone() {
                    self.make_room(p.seat as u8);
                }
                let have = self.world.can_play();
                self.change(|s| {
                    if let Some(m) = s.machines.first_mut() {
                        m.games = have;
                    }
                });
                if fresh {
                    self.set_rules();
                    if self.at.free.showing {
                        self.arrange_showcase();
                    } else if self.at.free.testing {
                        self.arrange_test_match();
                    }
                }
                self.grant_wish();
                self.give_other_numbers(&before);
                if let Some(s) = self.world.setup.clone() {
                    self.out(Out::Setup(Box::new(s)));
                }
            }
        }
        self.refresh(ui);
    }

    /// An option for this match only.
    pub(crate) fn option_of_match(&mut self, key: &str, what: &What) {
        let Some(o) = self.world.options.iter().find(|o| o.key == key) else { return };
        let game = self.world.setup.as_ref().map_or("", |s| tag(s.rules()));
        let Some(v) = self.new_value_in(o, what, game).map(|v| o.in_game(v, game)) else { return };
        if key == "peace_time" {
            self.at.free.peace = Peace::Chosen;
        }
        self.change(|s| {
            let mut all = std::mem::take(&mut s.options);
            match all.iter_mut().find(|x| x.0 == key) {
                Some(x) => x.1 = v,
                None => all.push((key.into(), v)),
            }
            s.set_options(all);
            if key.starts_with("start_") {
                s.starts_as_optioned();
            }
        });
    }

    // ---- the page ----

    pub(crate) fn door_names(&self) -> Vec<(Door, String)> {
        let can = &self.world.can;
        let there = |d: Door| match d {
            Door::Here => true,
            Door::Lan => can.lan,
            Door::Friends => can.friends,
            Door::Public => can.public,
            Door::Code => can.code,
        };
        DOORS.iter().filter(|d| there(d.0)).map(|d| (d.0, self.t(d.1))).collect()
    }

    /// The person of this machine at a place, the first if there are several.
    pub(crate) fn own_at(&self, s: &Setup, place: u8) -> Option<u8> {
        s.at(place).find(|p| p.machine == self.world.machine).map(|p| p.local)
    }

    /// The one of the original game has no name of its own.
    pub(crate) fn ai_title(&self, a: &ai::About) -> String {
        if a.original { self.t("ai-original") } else { self.known(&format!("ai-{}-name", a.id), &[]).unwrap_or_else(|| a.name.clone()) }
    }

    /// "Anna (hard, cheats)": whoever cheats is marked, also where only the
    /// host has that computer player; whoever does not, but has a bonus, is "Anna (hard, bonus)".
    pub(crate) fn computer_name(&self, c: &Computer) -> String {
        self.computer_with(c, Temper::Usual, "")
    }

    /// The same with its temper, if that is another than usual, and with `mark` at the level:
    /// "Anna (hard+, cheats)".
    pub(crate) fn computer_with(&self, c: &Computer, temper: Temper, mark: &str) -> String {
        let (name, mut more) = self.computer_words(c, temper, mark);
        more.extend(self.cheat_words(in_a_word(c)).into_iter().find(|w| !w.is_empty()));
        if more.is_empty() { name } else { with_more(&name, &more.join(", ")) }
    }

    /// The same for a list of places: whoever cheats has a [`CHEATS`], which the note of the page explains.
    fn computer_marked(&self, c: &Computer, temper: Temper, mark: &str) -> String {
        let (name, more) = self.computer_words(c, temper, mark);
        let mark = if cheats(c) { CHEATS } else { "" };
        if more.is_empty() { format!("{name}{mark}") } else { with_more(&name, &format!("{}{mark}", more.join(", "))) }
    }

    /// The same with the word for the bonus at the start, if the host gives it to this one of Settlers IV.
    pub(super) fn with_bonus(&self, s: &Setup, n: u8, c: &Computer, name: String) -> String {
        let on = can_have_bonus(c) && s.has_start_goods(n) == Some(true) && !c.cheats.contains(&ai::Cheat::Start);
        if on { with_more(&name, &self.t("bonus")) } else { name }
    }

    /// "* cheats", on one line.
    pub(super) fn star_means(&self) -> String {
        format!("{CHEATS}\u{a0}{}", self.t("cheats"))
    }

    fn computer_words(&self, c: &Computer, temper: Temper, mark: &str) -> (String, Vec<String>) {
        if c.ai == ai::SCRIPT {
            let seats = self.world.setup.as_ref().map(|s| s.seats()).unwrap_or_default();
            let name = seats.iter().find(|s| s.0 == c.recipe).map(|s| self.words_of(s.1));
            return (name.unwrap_or_else(|| c.name.clone()), Vec::new());
        }
        let known = ai::find(c);
        let about = known.as_ref().map(|a| a.about());
        let name = about.map_or_else(|| c.name.clone(), |a| self.ai_title(a));
        let level = match about {
            Some(a) if a.levels.len() < 2 && a.id != ai::S4_CLASSIC => None,
            Some(a) => a.levels.get(usize::from(c.level).saturating_sub(1)).map(|l| self.level_name(l)),
            None => Some(c.level.to_string()),
        };
        let level = if mark.is_empty() { level } else { Some(format!("{}{mark}", level.unwrap_or_default())) };
        // (where it is shown it has a short name, with its level)
        let (name, level) = match level {
            Some(_) if !self.at.free.showing && self.own_name_of(c).is_some() => (format!("{}{mark}", self.own_name_of(c).unwrap_or_default()), None),
            Some(l) if self.at.free.showing && c.ai == ai::S4_OWN => {
                let large: String = l.chars().take(1).flat_map(char::to_uppercase).chain(l.chars().skip(1)).collect();
                (self.tw("showcase-who", &[("level", &large)]), None)
            }
            level => (name, level),
        };
        let more = level.into_iter().chain((temper != Temper::Usual).then(|| self.t(&format!("temper-{}", temper.name()))));
        (name, more.collect())
    }

    pub(crate) fn level_name(&self, level: &str) -> String {
        self.known(&format!("ai-level-{}", level.replace(' ', "-")), &[]).unwrap_or_else(|| level.into())
    }

    /// What somebody plays at place `n`, with the game where there is a choice
    /// between several: most of them have Romans. What is unusual about it is said by
    /// [`Menu::tribe_under`].
    pub(crate) fn tribe_at(&self, s: &Setup, n: u8) -> String {
        let Some(p) = s.place(n) else { return String::new() };
        let Some(t) = p.tribe else { return self.t("by-chance") };
        let name = self.tribe_name(t);
        match t.is_adopted() || p.guise.is_some() || s.all_tribes(n).iter().any(|o| o.game != t.game) {
            true => format!("{} {name}", badge(tag(t.home().game))),
            false => name,
        }
    }

    /// What everybody shall know about the tribe of place `n`, below its name: by whose rules it plays
    /// if not by those of a tribe of this match, whom it looks like, and whether that is still being
    /// tried out. (The cell is for the caller to say.)
    pub(crate) fn tribe_under(&self, s: &Setup, n: u8) -> Option<Under> {
        let p = s.place(n).filter(|_| !s.campaign)?;
        if let Some(t) = s.excluded(n) {
            let text = self.tw("tribe-excluded", &[("name", &self.who_at(s, n)), ("tribe", &self.tribe_name(t))]);
            return Some(Under { cell: 0, text: text.into(), sign: None });
        }
        let foreign = |t: &Tribe| t.game != s.rules() || t.is_adopted();
        let rules = p.tribe.filter(foreign).map(|t| self.rules_of(t.game));
        let looks = p.guise.map(|g| self.tw("looks-like", &[("name", &self.tribe_name(g))]));
        // (what the map itself decides is nothing to try out)
        let trial = p.guise.is_some() || p.tribe.is_some_and(|t| is_on_trial(t.home().game) || !p.fixed && on_trial(s, t));
        let mut words: Vec<String> = rules.into_iter().chain(looks).collect();
        if words.is_empty() && trial {
            words.push(self.t("experimental"));
        }
        let sign = trial.then_some(Sign::Trial);
        (!words.is_empty()).then(|| Under { cell: 0, text: words.join(" · ").into(), sign })
    }

    /// "Rules of III".
    pub(crate) fn rules_of(&self, game: GameId) -> String {
        self.tw("tribe-adopted", &[("short", badge(tag(game)))])
    }

    pub(crate) fn team_name(&self, team: u8) -> String {
        if team == 0 { self.t("team-none") } else { self.tw("team", &[("n", &team.to_string())]) }
    }

    fn free_row(&self, s: &Setup, n: u8, p: &Start) -> Person {
        let cell = |name: String, text: String, help: &str| Cell::Press { id: self.id(&name), name: text.into(), help: self.t(help).into() };
        let (host, own) = (self.world.host(), self.own_at(s, n));
        let names: Vec<&str> = s.at(n).map(|p| p.name.as_str()).collect();
        // everybody sees who plays with an advantage or a burden; computer players have no room for
        // the word
        let (handicap, mark) = (s.handicap(n), self.handicap_name(s.handicap(n)));
        let who = if !names.is_empty() {
            let names = names.join(" + ");
            match self.plays_here(s).filter(|_| self.at.free.showing && own.is_some()) {
                Some(c) => self.computer_marked(&c, Temper::Usual, handicap.sign()),
                None if mark.is_empty() => names,
                None => format!("{names} ({mark})"),
            }
        } else if let Some(c) = &p.computer {
            // (without a help there it has to be said in words)
            let (temper, sign) = (s.temper(n), handicap.sign());
            if s.campaign { self.computer_with(c, temper, sign) } else { self.with_bonus(s, n, c, self.computer_marked(c, temper, sign)) }
        } else {
            self.t(match p.closed {
                _ if self.at.free.showing => "showcase-empty",
                true => "place-closed",
                false => "place-open",
            })
        };
        // guests may look at a computer player too: how it cheats is no secret
        let who = if s.campaign || (!host && p.closed) {
            Cell::Name(who.into())
        } else {
            let mut cell = cell(format!("who:{n}"), who, "who-help");
            if let (Cell::Press { help, .. }, Some(c)) = (&mut cell, p.computer.as_ref().filter(|c| names.is_empty() && !c.cheats.is_empty())) {
                *help = format!("{}. {help}", self.cheat_line(c)).into();
            }
            cell
        };
        let mine = own.is_some() || (host && p.computer.is_some() && !s.campaign);
        let (mut tribe, mut team, mut state) = (Cell::Empty, Cell::Empty, Cell::Empty);
        if s.taken(n) {
            let name = self.tribe_at(s, n);
            tribe = if mine && self.can_choose_tribe(s, n) { cell(format!("tribe:{n}"), name, "tribe-help") } else { Cell::Note(name.into()) };
            let name = self.team_name(p.team);
            team = if mine && !s.campaign { cell(format!("team:{n}"), name, "team-help") } else { Cell::Note(name.into()) };
            state = self.state_cell(s, n);
            // (the computer plays where somebody sits)
            if let (Cell::Sign(_), Some(c)) = (&state, self.plays_here(s).filter(|_| self.at.free.showing && own.is_some())) {
                state = Cell::Sign(super::computers::strength(&c));
            }
        }
        if mine {
            // (a look may let people press the number itself, and the sign of a computer player)
            self.id(&format!("color:{n}"));
            self.id(&format!("strength:{n}"));
        }
        let seat = own.map(usize::from);
        let mut cells = vec![Cell::Place { number: n as usize, color: color(p.color) }, who, tribe, team, state];
        let together = s.machines.len() > 1;
        if together {
            cells.insert(1, self.ready_cell(s, n));
        }
        // (with that column a small window has no room for a computer player's name, level and cheats
        // in one line)
        let who = if together && p.computer.is_some() { Who::Nobody } else { Who::Here };
        let under = self.tribe_under(s, n).filter(|_| s.taken(n)).map(|u| Under { cell: 2 + usize::from(together), ..u });
        Person { id: self.id(&format!("place:{n}")), seat, who, cells, under }
    }

    /// With others: the green or red field right behind the number, where there is room for it on
    /// every screen. (The last column goes first; it says only what somebody lacks then.)
    fn ready_cell(&self, s: &Setup, n: u8) -> Cell {
        let ready = |p: &wusel_match::setup::Person| p.ready || p.machine == 0;
        match s.at(n).next() {
            Some(_) => Cell::Sign(if s.at(n).all(ready) { Sign::Ready } else { Sign::Unready }),
            None => Cell::Empty,
        }
    }

    /// What is missing, or else what somebody plays with, and how strong a computer player is.
    fn state_cell(&self, s: &Setup, n: u8) -> Cell {
        let Some(p) = s.at(n).next() else {
            return Cell::Sign(s.place(n).and_then(|p| p.computer.as_ref()).map_or(Sign::Computer, super::computers::strength));
        };
        let missing: Vec<GameId> = s
            .problems()
            .into_iter()
            .filter_map(|x| match x {
                Problem::Files { machine, game } if s.at(n).any(|p| p.machine == machine) => Some(game),
                _ => None,
            })
            .collect();
        if !missing.is_empty() {
            return Cell::Note(self.tw("lacks", &[("games", &Menu::badges(&missing))]).into());
        }
        let other = |x: Problem| matches!(x, Problem::Release { machine, .. } | Problem::Scripts { machine } if s.at(n).any(|p| p.machine == machine));
        if s.problems().into_iter().any(other) {
            return Cell::Note(self.t("other-release").into());
        }
        Cell::Sign(device(p.device))
    }

    fn free_table(&self, s: &Setup) -> People {
        let column = |t: &str, w: Len, least: f32, drop: u8| Column {
            title: if t.is_empty() { "".into() } else { self.t(t).into() },
            w,
            least,
            align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 },
            drop,
            above: false,
        };
        let together = s.machines.len() > 1;
        let mut columns = vec![
            column("", Len::Units(56.0), 56.0, 0),
            column("col-who", Len::Fill(3.0), 190.0, 0),
            column("col-tribe", Len::Fill(2.2), 170.0, 0),
            column("col-team", Len::Fill(1.6), 140.0, 2),
            column("", Len::Units(164.0), 164.0, 3),
        ];
        if together {
            columns.insert(1, column("", Len::Units(38.0), 38.0, 0));
        }
        let mut rows: Vec<Person> = s.places.iter().enumerate().map(|(i, p)| self.free_row(s, i as u8 + 1, p)).collect();
        for p in s.people.iter().filter(|p| p.place.is_none()) {
            let id = self.id(&format!("watch:{}.{}", p.machine, p.local));
            let mut cells = vec![Cell::Sign(Sign::Person), Cell::Name(p.name.as_str().into()), Cell::Note(self.t("watches").into()), Cell::Empty, Cell::Empty];
            if together {
                cells.insert(1, Cell::Sign(if p.ready || p.machine == 0 { Sign::Ready } else { Sign::Unready }));
            }
            rows.push(Person { id, seat: None, who: Who::Here, cells, under: None });
        }
        People { id: self.id("places"), columns, rows }
    }

    /// The first thing in the way of the start, in words.
    pub(crate) fn in_the_way(&self) -> Option<String> {
        let f = &self.at.free;
        if let Some(why) = &f.failed {
            return Some(why.clone());
        }
        let Some(s) = self.world.setup.as_ref().filter(|_| f.waiting.is_none()) else { return Some(self.t("map-reading")) };
        let game = |g: GameId| self.t(&format!("game-{}", tag(g)));
        let mut problems = s.problems();
        problems.extend(s.missing_mode().filter(|_| self.world.host()));
        let Some(problem) = problems.first() else { return self.wrong_start(s) };
        Some(match problem {
            Problem::Empty => self.t("problem-empty"),
            Problem::Files { machine, game: g } => {
                let name = s.machines.iter().find(|m| m.number == *machine).map_or("?", |m| m.name.as_str());
                self.tw("problem-files", &[("name", name), ("game", &game(*g))])
            }
            Problem::Release { machine, game: g } => {
                let m = s.machines.iter().find(|m| m.number == *machine);
                let (name, version) = m.map_or(("?", "?"), |m| (m.name.as_str(), m.release.as_str()));
                let what = g.map_or_else(|| self.t("several-games"), game);
                self.tw("problem-release", &[("name", name), ("version", version), ("game", &what)])
            }
            Problem::Scripts { machine } => {
                let m = s.machines.iter().find(|m| m.number == *machine);
                let (name, version) = m.map_or(("?", "?"), |m| (m.name.as_str(), m.release.as_str()));
                self.tw("problem-release", &[("name", name), ("version", version), ("game", &self.t("modes"))])
            }
            Problem::Screens { machine } => {
                let name = s.machines.iter().find(|m| m.number == *machine).map_or("?", |m| m.name.as_str());
                self.tw("problem-screens", &[("name", name)])
            }
            Problem::Tribe { player } => self.tw("problem-tribe", &[("name", &self.who_at(s, *player))]),
            Problem::Waiting { machine, local } => {
                let name = s.person(*machine, *local).map_or("?", |p| p.name.as_str());
                self.tw("problem-waiting", &[("name", name)])
            }
            Problem::Mode { id, why } => {
                let name = s.scripts().find(|m| m.id == *id).map_or_else(|| id.clone(), |m| self.name_of_mode(m));
                match why {
                    Unfit::Game(g) => self.tw("problem-mode-game", &[("name", &name), ("game", &game(*g))]),
                    Unfit::Seat => self.tw("problem-mode-seat", &[("name", &name)]),
                    Unfit::Missing => self.tw("problem-mode-missing", &[("name", &name)]),
                }
            }
            Problem::Memory { .. } => self.memory_words(s, "repeat-memory", problem)?,
        })
    }

    fn map_item(&self) -> Item {
        let f = &self.at.free;
        let help = if self.world.host() { "free-map-help" } else { "host-decides" };
        let item = Item { help: self.t(help).into(), ..Item::new(self.id("maps"), "") };
        if let Some(name) = &f.waiting {
            return super::named(item, name);
        }
        let Some(s) = &self.world.setup else {
            // (while the maps are still being looked for, nothing is missing yet)
            let name = self.t(if f.failed.is_none() && self.world.host() { "maps" } else { "map-none" });
            return Item { note: f.failed.clone().unwrap_or_default().into(), ..super::named(item, &name) };
        };
        // guests see a picture if they have the same map; (the sketch of a random map has numbers
        // on it, which the card would cut off: its file is there now)
        let large = |p| match p {
            Picture::Map(path) => Picture::MapLarge(path),
            Picture::Generated(_) => f.on.path.clone().map_or(p, Picture::MapLarge),
            _ => p,
        };
        let walled = |p| match (p, self.walled_sides(s)) {
            (Picture::MapLarge(path), Some(sides)) => Picture::Walled(path, sides),
            (p, _) => p,
        };
        let pic = self.match_picture(s).and_then(|p| self.pic(walled(large(p))));
        let size = match s.repeat.sides() {
            Some((w, h)) if w > 0 => self.size(w.into(), h.into()),
            _ => self.map_here(s).map_or(String::new(), |m| self.size(m.width, m.height)),
        };
        // (first, for the end is cut off where there is little room)
        let trial = is_on_trial(s.rules());
        let word = if trial { self.t("experimental") } else { String::new() };
        Item {
            pic,
            badge: badge(tag(s.map.game)).into(),
            note: Menu::line(&[&word, &self.room_line(s), &size, &self.mode_of_match(s).unwrap_or_default()]).into(),
            sign: trial.then_some(Sign::Trial),
            ..super::named(item, &s.title())
        }
    }

    /// On which side of the wall of peace each place is, and the colour of that side; `None`: there is no wall, or
    /// nobody knows yet where it stands.
    fn walled_sides(&self, s: &Setup) -> Option<Vec<Option<(u8, u8)>>> {
        let (wall, ends, stays) = (option_of(s, "peace_wall"), option_of(s, "peace_time") != 0, option_of(s, "peaceful") != 0);
        let own = wall == WALL_OWN;
        // (between teams it is part of a peace that ends)
        let stands = wall != 0 && if own { ends || stays } else { ends && !stays };
        let of_map = s.starts.kind == How::Map && s.repeat.is_once() && !s.campaign;
        if !stands || !of_map || (s.map.game, s.rules()) != (GameId::S4, GameId::S4) {
            return None;
        }
        if own {
            return Some((1..).zip(&s.places).map(|(n, p)| Some((n, p.color))).collect());
        }
        let teams = s.teams();
        let sides = |plays: &dyn Fn(u8) -> bool| -> Option<Vec<Option<(u8, u8)>>> {
            let there: Vec<Option<(u8, u8)>> = (1..).zip(&teams).zip(&s.places).map(|((n, t), p)| plays(n).then_some((*t, p.color))).collect();
            let first = there.iter().flatten().next()?.0;
            there.iter().flatten().any(|x| x.0 != first).then_some(there)
        };
        // (as long as there is nobody else: where it will stand when the others have come)
        let (taken, free) = (s.players(), s.free_places());
        sides(&|n| taken.contains(&n)).or_else(|| sides(&|n| taken.contains(&n) || free.contains(&n)))
    }

    /// What the wall of peace means for the sides, as soon as its picture is made: who has a bad place, and how much
    /// land each of them has. With `short` only the first.
    fn wall_told(&self, s: &Setup, short: bool) -> String {
        /// No more of the one and of the other: it is one line.
        const WARNINGS: usize = 2;
        const SIDES: usize = 4;
        let Some(parts) = self.map_item().pic.and_then(|p| self.world.walls.get(&p)) else { return String::new() };
        let own = option_of(s, "peace_wall") == WALL_OWN;
        let (teams, players) = (s.teams(), s.players());
        let name = |side: u8| {
            let n = if own { side } else { (1..).zip(&teams).find(|x| *x.1 == side).map_or(side, |x| x.0) };
            match s.place(n) {
                Some(p) if !own && p.team != 0 => self.team_name(side),
                _ => self.who_at(s, n),
            }
        };
        // (an area where nobody begins is closed, but nobody has to know how large it is)
        let parts: Vec<_> = parts.iter().filter(|p| !own || players.contains(&p.side)).collect();
        let mut all = Vec::new();
        for p in &parts {
            for (is, key) in [(p.split, "wall-split"), (p.small, "wall-small"), (p.no_stone, "wall-no-stone")] {
                if is && all.len() < WARNINGS {
                    all.push(self.tw(key, &[("name", &name(p.side))]));
                }
            }
        }
        if !short && !parts.is_empty() {
            all.push(if parts.len() > SIDES {
                let shares = || parts.iter().map(|p| p.share);
                let (least, most) = (shares().min().unwrap_or(0), shares().max().unwrap_or(0));
                self.tw("wall-shares-many", &[("least", &least.to_string()), ("most", &most.to_string())])
            } else {
                let share = |p: &&wusel_catalog::Part| self.tw("wall-share", &[("name", &name(p.side)), ("percent", &p.share.to_string())]);
                self.tw("wall-shares", &[("sides", &parts.iter().map(share).collect::<Vec<_>>().join(", "))])
            });
        }
        all.join(" ")
    }

    /// What stands beside the players: whose rules, the goods at the start, how the match is won and the peace at
    /// first (how strong the computer players are stands above that, see [`Menu::strength_pick`]), and what is not
    /// as usual about the tribes. All others have a page of their own, behind one line that says how many are changed there.
    /// Each line is as high as the others: what a goal means is told to whoever is at it.
    fn free_rules(&self, s: &Setup) -> Vec<Entry> {
        let mut out = Vec::new();
        if s.campaign {
            // (as many as its campaign's page has)
            let levels = if s.rules() == GameId::Wl { 3 } else { 2 };
            let names: Vec<_> = ["easy", "normal", "hard"][..levels].iter().map(|l| self.level_name(l).into()).collect();
            let at = usize::from(s.difficulty).min(names.len() - 1);
            out.push(self.of_match("level-of-mission", "difficulty", Value::Choice { names, at }, false));
        } else {
            let ours = self.is_ours();
            out.extend(self.rules_entries(s).into_iter().filter(|_| ours));
            out.extend(self.rules_entry(s).filter(|_| !ours).map(|e| {
                let help = if e.note.is_empty() { e.help.to_string() } else { format!("{}. {}", e.note, e.help) };
                Entry { note: "".into(), help: help.into(), ..e }
            }));
            out.extend(self.goods_line(s));
            out.extend(self.goal_lines(s).into_iter().map(|e| Entry { help: format!("{} {}", e.note, e.help).trim().into(), note: "".into(), ..e }));
            out.extend(self.options_of_match(s, |o| is_of_peace(&o.key) && counts_in_peace(s, &o.key)));
            out.extend(self.options_of_match(s, |o| o.key == SEEN_IF_SET).into_iter().filter(|e| e.changed));
            out.extend(self.tribes_line(s));
        }
        // whoever has room for one line only says what the value is about
        if let Some(e) = out.first_mut() {
            e.leads = true;
        }
        // (what is said here is not said again)
        let changed = self.other_rules_of(s).iter().flat_map(|g| &g.1).filter(|e| e.changed && out.iter().all(|o| o.id != e.id)).count();
        let says = if changed == 0 { String::new() } else { self.tw("rules-changed", &[("n", &changed.to_string())]) };
        if self.one_page() {
            // (the words of the game's own page)
            for e in &mut out {
                for (of, word) in [("rules-preset", "map-presets"), ("opt:goal", "key-goal"), ("goods", "key-goods")] {
                    if e.id == self.id(of) && !(self.is_ours() && of == "rules-preset") {
                        e.name = self.t(word).into();
                    }
                }
            }
        }
        // (what is still being tried out: below the others, see `tried_last`)
        out.extend(self.tried_rules(s).into_iter().filter(|_| self.tries_beside_players()));
        if self.is_ours() {
            let has: Vec<std::rc::Rc<str>> = self.free_rest().into_iter().filter(|i| !i.locked).map(|i| i.name).take(3).collect();
            out.push(Entry::new(self.id(FREE_REST), &self.t("presets-other"), &has.join(" · "), Value::Press("".into())));
            return out;
        }
        out.push(Entry::new(self.id(MORE_RULES), &self.t(if self.is_page_of_four() { "presets-other" } else { "rules-more" }), &self.t("rules-more-help"), Value::Press(says.into())));
        out
    }

    /// Who can be played in a match of Settlers IV. Others than the host may look, too.
    fn tribes_line(&self, s: &Setup) -> Option<Entry> {
        let all = self.options_of_match(s, |o| o.key == tribes::KEY).into_iter().next();
        all.filter(|_| s.chooses_tribes() && s.places.iter().any(|p| !p.fixed)).map(|e| Entry { off: false, ..e })
    }

    /// What is behind "More …" on the page of a match, in our menus for the games: where everybody begins, all other rules, what
    /// one begins with, and what one can do with a match besides playing it.
    fn free_rest(&self) -> Vec<Item> {
        let Some(s) = &self.world.setup else { return Vec::new() };
        let of_four = self.is_page_of_four();
        let mut all = vec![self.small_if(self.starts_open(), "starts", "starts", None), self.small(MORE_RULES, "rules-more", None)];
        if of_four && self.world.start_now.is_some() {
            all.push(self.small("my-starts", "my-starts", None));
        }
        let together = self.world.together();
        if together && self.all_open() && !s.free_places().is_empty() {
            all.push(self.small("fill", "all-fill", None));
        }
        // (the page of all rules has these too where there is one)
        if of_four && !s.campaign {
            if s.can_repeat() && (self.world.host() || !s.repeat.is_once()) {
                all.push(self.small("repeat", "repeat", None));
            }
            if self.has_modes(s) {
                all.push(self.small("modes", "modes", None));
            }
            all.extend(self.around_items());
        } else if together && self.world.can.people > 1 {
            all.push(self.small("people", "people-here", None));
        }
        // (a list of names, without signs)
        all.into_iter().map(|i| Item { sign: None, ..i }).collect()
    }

    pub(crate) fn free_rest_sheet(&self) -> Option<Page> {
        let all = self.free_rest();
        let first = all.iter().find(|i| !i.locked)?.id;
        Some(Page::new("behind", "behind", &self.t("presets-other")).with("act", self.small_items("free-rest", all)).first(first))
    }

    /// The map of the match, as large as the screen allows.
    pub(crate) fn free_land(&self) -> Option<(std::rc::Rc<str>, wusel_ui::draw::Pic)> {
        let i = self.map_item();
        Some((i.name, i.pic?))
    }

    /// Whether the rules that are still being tried out stand beside the players.
    fn tries_beside_players(&self) -> bool {
        self.switched("experimental") == Some(true)
    }

    fn tried_rules(&self, s: &Setup) -> Vec<Entry> {
        let all = self.other_rules_of(s).into_iter().flat_map(|g| g.1);
        all.filter(|e| matches!(e.mark, Some((Sign::Trial, _)))).collect()
    }

    /// A line about a match that is no option. `changed`: not as usual.
    fn of_match(&self, name: &str, key: &str, value: Value, changed: bool) -> Entry {
        let help = self.t(&format!("{key}-help"));
        let host = self.world.host();
        let help = if host { help } else { format!("{help} {}", self.t("host-decides")) };
        Entry { off: !host, changed, ..Entry::new(self.id(name), &self.t(key), &help, value) }
    }

    /// The options of this match that a lobby shows.
    fn options_of_match(&self, s: &Setup, wanted: impl Fn(&Opt) -> bool) -> Vec<Entry> {
        let game = tag(s.rules());
        // (one of Widelands' only counts on maps of Settlers II)
        let counts = |o: &Opt| o.key != "mountain_stone" || s.map.game != s.rules();
        // (one that hardly anybody wants is there for whoever searches, or once it is on)
        let searched = !self.at.free.find.trim().is_empty();
        let seen = |o: &Opt| searched || !wusel_options::is_sought(&o.key, s.rules().into()) || s.options.iter().any(|v| v.0 == o.key && v.1 != 0);
        let all = self.world.options.iter().filter(|o| o.lobby && !self.left_out(o) && self.fits_game(o, game) && counts(o) && seen(o) && wanted(o));
        let one = |o: &Opt| {
            let value = s.options.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1);
            let mut e = self.option_entry_in(o, value, game);
            if !s.campaign {
                e.changed = self.is_other_rule(s, o, value);
            }
            if o.key == "goal" {
                // (what is chosen says below what it means)
                (e.note, e.help) = (self.goal_help(o, value, &s.options).into(), self.theirs("opt-goal-desc").into());
            }
            e.off = !self.world.host() || o.off.is_some();
            if let Some(why) = self.fixed_by(s, &o.key) {
                (e.off, e.help) = (true, format!("{} {why}", e.help).into());
            }
            e
        };
        all.map(one).collect()
    }

    /// How a match is won, and after which time if it is a matter of time.
    fn goal_lines(&self, s: &Setup) -> Vec<Entry> {
        let mut out = Vec::new();
        if let Some(wl) = &s.wl {
            let names = wl.goals().iter().map(|n| self.wl_goal(WL_GOALS[usize::from(*n)]).into()).collect();
            let at = wl.goals().iter().position(|n| *n == wl.goal).unwrap_or(0);
            let goal = self.of_match("wl-goal", "wl-goal", Value::Choice { names, at }, at > 0);
            out.push(Entry { note: self.wl_goal_help(wl, wl.goal_name()).into(), ..goal });
            if wl.timed() {
                let minutes = Value::Slider { v: wl.minutes.into(), from: 10.0, to: 600.0, step: 10.0, unit: self.t("wl-minutes-unit").into() };
                out.push(self.of_match("wl-minutes", "wl-minutes", minutes, false));
            }
        }
        out.extend(self.options_of_match(s, |o| o.key == "goal"));
        out.extend(self.options_of_match(s, |o| o.key == "goal_time" && s.has_timed_goal()));
        out
    }

    /// With what people begin.
    fn goods_line(&self, s: &Setup) -> Option<Entry> {
        let Some(wl) = &s.wl else {
            let names = GOODS_NAMES.map(|k| self.t(k).into()).to_vec();
            let at = GOODS.iter().position(|n| *n == known_goods(s.goods)).unwrap_or(0);
            return Some(self.of_match("goods", "goods", Value::Choice { names, at }, self.other_goods(s)));
        };
        let names = wl.starts().iter().map(|n| self.t(&format!("wl-start-{}", WL_STARTS[usize::from(*n)].replace('_', "-"))).into()).collect();
        let at = wl.starts().iter().position(|n| *n == wl.start).unwrap_or(0);
        Some(self.of_match("wl-start", "wl-start", Value::Choice { names, at }, at > 0))
    }

    /// Whether who else can come in is to be seen beside the players: only if somebody does, or could.
    fn shows_door(&self) -> bool {
        self.world.together() || self.world.lobby.door != Door::Here || self.world.people.len() > 1
    }

    fn door_pick(&self) -> Option<Pick> {
        let doors = self.door_names();
        let at = doors.iter().position(|d| d.0 == self.world.lobby.door).unwrap_or(0);
        (self.world.host() && doors.len() > 1).then(|| self.pick("open", "door", doors.into_iter().map(|d| d.1).collect(), at))
    }

    /// Everything that does not stand beside the players, under a few headings: the match itself, the tribes,
    /// and then as in the settings.
    fn other_rules_of(&self, s: &Setup) -> Vec<Group> {
        let host = self.world.host();
        let (mut of_match, mut tribes) = (Vec::new(), Vec::new());
        if let Some(k) = self.door_pick().filter(|_| !self.shows_door()) {
            of_match.push(Entry::new(k.id, &k.name, &k.help, Value::Choice { names: k.names, at: k.at }));
        }
        if !s.campaign {
            // as simple as in Settlers II, or that of Widelands: it decides about much that follows
            if let all @ [own, _, ..] = s.all_rules() {
                let names = all.iter().map(|g| self.t(if g == own { "economy-own" } else { "economy-complex" }).into()).collect();
                let at = all.iter().position(|g| *g == s.rules()).unwrap_or(0);
                let mark = Some((Sign::Trial, self.t("experimental").into()));
                // (our menus have no button for what is still being tried out: the line says it itself)
                if at > 0 || self.is_ours() || self.experiments() {
                    of_match.push(Entry { mark, ..self.of_match("economy", "economy", Value::Choice { names, at }, at > 0) });
                }
            }
            // (no rule of the match: whether the tribes of other games are offered to whoever sits here)
            if let Some(o) = self.guests().filter(|_| host && self.world.only.is_none()) {
                tribes.push(Entry { changed: false, ..self.option_entry(o, o.value) });
            }
            if let Some(wl) = s.wl.as_ref().filter(|wl| wl.can_be_peaceful()) {
                of_match.push(self.of_match("wl-peaceful", "wl-peaceful", Value::Switch(wl.peaceful), wl.peaceful));
            }
            if self.world.together() || self.world.people.len() > 1 {
                of_match.push(self.of_match("shared", "shared", Value::Switch(s.shared), s.shared));
            }
            if self.starts_open() {
                let open = self.opener("starts", &self.t("starts"), &self.t("starts-help"));
                of_match.push(Entry { changed: self.other_starts(s), ..open });
            }
            if s.can_repeat() && (host || !s.repeat.is_once()) {
                // (a page of its own, which guests may look at, too)
                let times = format!("{} × {}", s.repeat.across, s.repeat.down);
                of_match.push(Entry { off: false, ..self.of_match("repeat", "repeat", Value::Press(times.into()), !s.repeat.is_once()) });
            }
            if self.has_modes(s) {
                // (guests may read what they are about)
                of_match.push(Entry { off: false, ..self.of_match("modes", "modes", Value::Press(self.modes_line(s).into()), s.scripted()) });
            }
        }
        let mut out = vec![(self.t("rules-of-match"), of_match), (self.t("rules-tribes"), tribes)];
        // how people begin has a page of its own; here is only what is behind it
        let elsewhere = |o: &Opt| is_start(o) || matches!(o.key.as_str(), "repeat_map" | "goal" | "goal_time" | tribes::KEY) || is_of_peace(&o.key);
        let mut categories: Vec<(usize, String)> = self.world.options.iter().filter(|o| o.lobby).map(|o| self.category_of(o)).collect();
        categories.sort();
        categories.dedup();
        for (n, title) in categories {
            let of = |about: bool| self.options_of_match(s, |o| self.category_of(o).1 == title && !elsewhere(o) && ABOUT_TRIBES.contains(&o.key.as_str()) == about);
            out[1].1.extend(of(true));
            // (what several people agree on is about the match)
            let rest = of(false);
            if n == wusel_options::Category::Multiplayer as usize { out[0].1.extend(rest) } else { out.push((title, rest)) }
        }
        out.retain(|g| !g.1.is_empty());
        out
    }

    /// Whether people begin in another way than usual.
    fn other_starts(&self, s: &Setup) -> bool {
        let starts = self.world.options.iter().filter(|o| is_start(o) && o.lobby && self.fits_game(o, tag(s.rules())));
        starts.filter_map(|o| Some((o, s.options.iter().find(|v| v.0 == o.key)?.1))).any(|(o, v)| self.is_other_rule(s, o, v))
    }

    /// All other rules of the match, and what is seldom wanted while one is arranged.
    pub(crate) fn match_rules(&self) -> Page {
        let page = Page::new(ALL_RULES, ALL_RULES, self.t("rules-more").trim_end_matches(['…', ' ', '\u{a0}']));
        // (the room may be gone)
        let Some(s) = &self.world.setup else { return page.with("story", self.empty("no-hits", "no-hits-text")) };
        let few = self.is_ours() && self.is_page_of_four() && !s.campaign;
        if few && self.world.host() {
            return self.few_rules(s, page);
        }
        let mut groups = self.other_rules_of(s);
        if self.is_ours() && !self.world.host() {
            groups.push((self.t("rules-else"), self.rules_without_line(s, &groups)));
        }
        let count: usize = groups.iter().map(|g| g.1.len()).sum();
        // (in Settlers IV all of that is behind "More …")
        groups.push((self.t("rules-around"), if few { Vec::new() } else { self.around_match() }));
        groups.retain(|g| !g.1.is_empty());
        let find = self.at.free.find.trim();
        if !find.is_empty() {
            // (also what stands beside the players)
            let peace = self.options_of_match(s, |o| is_of_peace(&o.key));
            let first = self.rules_entry(s).into_iter().chain(self.goods_line(s)).chain(self.goal_lines(s)).chain(peace).chain(self.tribes_line(s)).filter(|_| !s.campaign).collect();
            groups.insert(0, (self.t("rules-first"), first));
            groups.iter_mut().for_each(|(title, all)| all.retain(|e| Menu::fits(find, &[&e.name, &e.help, title])));
            groups.retain(|g| !g.1.is_empty());
        }
        let nothing = groups.is_empty();
        let beside = self.tries_beside_players() && find.is_empty();
        groups.iter_mut().for_each(|g| g.1.retain(|e| !beside || !matches!(e.mark, Some((Sign::Trial, _)))));
        groups.retain(|g| !g.1.is_empty());
        let mut lines: Vec<Entry> = groups.into_iter().flat_map(|(title, all)| std::iter::once(self.head(&title, &title)).chain(all)).collect();
        let first = lines.iter().find(|e| !matches!(e.value, Value::Head)).map(|e| e.id).unwrap_or_default();
        if nothing {
            lines.push(self.head("none", &self.t("no-hits")));
        }
        let lines = self.tried_last(lines, "tries-match");
        let idle = if nothing { "options-no-hits-text" } else { "rules-more-help" };
        let mut page = Page { told: Some(self.told(idle, std::rc::Rc::new([]))), ..page }.with("main", Body::Options(lines.into())).opening("rules-preset").opening("opt:goal").opening("wl-goal").first(first);
        let sought = |o: &Opt| o.lobby && self.fits_game(o, tag(s.rules())) && wusel_options::is_sought(&o.key, s.rules().into());
        if count > MANY_RULES || self.world.options.iter().any(sought) {
            page = page.with("search", self.search("find-rule", &self.at.free.find, "options-search")).hint(Action::Search, &self.t("search"));
        }
        // (whoever only reads them is told first what they are like)
        let guest = self.is_ours() && !self.world.host() && !s.campaign;
        let like = self.rules_told(s).filter(|_| guest).map(|t| self.told_note(&t)).filter(|n| !n.is_empty());
        self.host_chooses().into_iter().chain(like).reduce(|a, b| format!("{a} {b}")).into_iter().fold(page, |p, why| p.note(&why))
    }

    /// The few that are left in our menu for Settlers IV: how it is played and with which balance says all about the others.
    fn few_rules(&self, s: &Setup, page: Page) -> Page {
        let mut lines = self.options_of_match(s, |o| Self::is_few_rule(s, o));
        let find = self.at.free.find.trim();
        if !find.is_empty() {
            // (also what stands beside the players, or would if there were a peace)
            lines.splice(0..0, self.options_of_match(s, |o| is_of_peace(&o.key)));
            lines.retain(|e| Menu::fits(find, &[&e.name, &e.help]));
        }
        if lines.is_empty() {
            lines.push(self.head("none", &self.t("no-hits")));
        }
        let first = lines.first().map(|e| e.id).unwrap_or_default();
        let back = Item { help: self.t("rules-usual-help").into(), ..self.small("rules-usual", "option-back", None) };
        let back = Item { locked: !self.world.host(), ..back };
        let act = vec![back, self.main("rules-done", "take-over", None)];
        let page = page.with("main", Body::Options(lines.into())).with("act", Body::Items(Items::new("rules-act", act))).first(first);
        let page = page.with("search", self.search("find-rule", &self.at.free.find, "options-search")).hint(Action::Search, &self.t("search"));
        page.note(&self.host_chooses().unwrap_or_else(|| self.t("rules-for-all")))
    }

    /// One of those, or one that only the search finds.
    fn is_few_rule(s: &Setup, o: &Opt) -> bool {
        FEW_RULES.contains(&o.key.as_str()) || wusel_options::is_sought(&o.key, s.rules().into())
    }

    /// They are as the way to play has them, again.
    fn usual_few_rules(&mut self) {
        let Some(s) = self.world.setup.as_ref().filter(|_| self.world.host()) else { return };
        let game = tag(s.rules());
        let usual = self.compared_with(&s.called).unwrap_or(Preset { base: wusel_options::RECOMMENDED, ..Preset::default() });
        let few = self.world.options.iter().filter(|o| Self::is_few_rule(s, o));
        let few: Vec<(String, i32)> = few.map(|o| (o.key.clone(), o.in_game(self.usual_rule(&usual, o, Some(s.rules())), game))).collect();
        self.change(|s| {
            let mut all = std::mem::take(&mut s.options);
            all.retain(|v| few.iter().all(|f| f.0 != v.0));
            all.extend(few.iter().cloned());
            s.set_options(all);
        });
    }

    /// What one can do with a match besides playing it. None of it is needed to begin.
    fn around_match(&self) -> Vec<Entry> {
        self.around_items().into_iter().map(|i: Item| Entry::new(i.id, &i.name, &i.help, Value::Press(i.note))).collect()
    }

    fn around_items(&self) -> Vec<Item> {
        let w = &self.world;
        let campaign = w.setup.as_ref().is_some_and(|s| s.campaign);
        let mut more = Vec::new();
        if w.host() && !campaign {
            more.push(self.small("plans", "plans", Some(Sign::Star)));
        }
        if self.at.free.recalled {
            more.push(self.small("clean", "plan-clean", Some(Sign::Plus)));
        }
        if self.all_open() {
            more.push(self.small("everybody", "all-places", Some(Sign::Computer)));
        }
        if w.host() && w.can.generator {
            more.push(self.small("generator", "generator", Some(Sign::Dice)));
        }
        if w.can.people > 1 {
            more.push(self.small("people", "people-here", Some(Sign::Person)));
        }
        if !w.together() {
            // (guests would see what somebody tries)
            if self.in_the_way().is_none() && !campaign && !self.at.free.testing {
                more.push(self.small("simulate", "simulate", Some(Sign::Layers)));
            }
            more.push(self.small("duel", "duel", None));
            if w.can.lan || w.can.public || w.can.code {
                more.push(self.small("online", "join-others", Some(Sign::Globe)));
            }
        }
        more
    }

    /// "Most goods in stock"
    fn wl_goal(&self, name: &str) -> String {
        self.t(&format!("wl-goal-{}", name.replace('_', "-")))
    }

    fn wl_goal_help(&self, wl: &WlGame, name: &str) -> String {
        let time = self.time_said(wl.minutes);
        self.tw(&format!("wl-goal-{}-help", name.replace('_', "-")), &[("time", &time)])
    }

    /// "90 min", "2 h"
    fn time_said(&self, minutes: u16) -> String {
        format!("{minutes} {}", self.t("wl-minutes-unit"))
    }

    /// The goals of a match, each with what it means below its name; `None`: this cell has no such list.
    pub(crate) fn goal_sheet(&self, cell: &str) -> Option<Page> {
        // (a list like any other in our menus for the games: the field says what the goal means)
        if self.is_ours() {
            return None;
        }
        let s = self.world.setup.as_ref()?;
        let (title, all, at): (String, Vec<(String, String)>, usize) = match cell {
            "wl-goal" => {
                let wl = s.wl.as_ref()?;
                let names = wl.goals().into_iter().map(|n| WL_GOALS[usize::from(n)]);
                (self.t("wl-goal"), names.map(|n| (self.wl_goal(n), self.wl_goal_help(wl, n))).collect(), wl.goals().iter().position(|n| *n == wl.goal)?)
            }
            "opt:goal" => {
                let o = self.world.options.iter().find(|o| o.key == "goal")?;
                let all = o.values(tag(s.rules()));
                let now = s.options.iter().find(|v| v.0 == o.key).map_or(0, |v| v.1);
                (self.option_name(o), all.iter().map(|v| (self.value_name(o, *v), self.goal_help(o, *v, &s.options))).collect(), all.iter().position(|v| *v == now)?)
            }
            _ => return None,
        };
        let line = |(n, (name, means)): (usize, (String, String))| {
            let press = self.t(if n == at { "goal-chosen" } else { "goal-choose" });
            Entry { note: means.into(), mark: (n == at).then(|| (Sign::Check, "".into())), ..Entry::new(self.id(&format!("choice:{n}")), &name, "", Value::Press(press.into())) }
        };
        let first = self.id(&format!("choice:{at}"));
        let lines: Vec<Entry> = all.into_iter().enumerate().map(line).collect();
        Some(Page::new("choose", "behind", &title).with("main", Body::Options(lines.into())).first(first))
    }

    /// Peace at the beginning: nobody should have to open the rules to know.
    fn peace_at_first(&self, s: &Setup) -> Option<String> {
        let o = self.world.options.iter().find(|o| o.key == "peace_time" && !s.campaign && self.fits_game(o, tag(s.rules())))?;
        let value = |key: &str| s.options.iter().find(|v| v.0 == key).map_or(0, |v| v.1);
        let counts = value("peace_time") != 0 && value("peaceful") == 0;
        counts.then(|| format!("{}: {}", self.option_name(o), self.value_name(o, value("peace_time"))))
    }

    /// How this match is won if that is not the usual way, and after which time: nobody should have to open the
    /// rules to know.
    pub(crate) fn other_goal(&self, s: &Setup) -> Option<String> {
        if s.campaign {
            return None;
        }
        let with_time = |title: String, name: String, time: Option<String>| {
            let time = time.map_or(String::new(), |t| format!(", {t}"));
            Some(format!("{title}: {name}{time}"))
        };
        if let Some(wl) = &s.wl {
            // (to defeat everybody is what all expect)
            if Some(&wl.goal) == wl.goals().first() || wl.goal_name() == "defeat_all" {
                return None;
            }
            return with_time(self.t("wl-goal"), self.wl_goal(wl.goal_name()), wl.timed().then(|| self.time_said(wl.minutes)));
        }
        let o = self.world.options.iter().find(|o| o.key == "goal" && self.fits_game(o, tag(s.map.game)))?;
        let value = s.options.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1);
        if value == 0 {
            return None;
        }
        with_time(self.option_name(o), self.value_name(o, value), s.has_timed_goal().then(|| self.goal_time(&s.options)))
    }

    /// Whoever comes to a match with others should know before it begins that its rules allow cheats.
    fn with_cheats(&self) -> bool {
        let agreed = |s: &Setup| s.options.iter().any(|v| v.0 == "cheats" && v.1 != 0);
        self.world.setup.as_ref().is_some_and(agreed)
    }

    pub(crate) fn free(&self) -> Page {
        let w = &self.world;
        let title = self.t(if w.setup.as_ref().is_some_and(|s| s.campaign) {
            "free-mission"
        } else if self.at.free.showing {
            "showcase"
        } else if self.at.free.testing {
            "test-match"
        } else if self.is_ours() && w.together() {
            "lobby"
        } else if self.one_page() {
            "new-match-four"
        } else {
            "free"
        });
        let mut p = Page::new("free", "free", &title);
        if let Some(s) = &w.setup {
            p = p.with("people", Body::People(self.free_table(s)));
        } else {
            // (it comes in a moment, and nothing has to be said about that)
            let failed = self.at.free.failed.clone();
            let title = if failed.is_some() { self.t("free") } else { String::new() };
            p = p.with("story", Body::Story { title: title.into(), text: plain(&failed.unwrap_or_default()).into(), pic: None });
        }
        p = p.with("map", Body::Items(Items::new("free-map", vec![self.map_item()])));
        if self.one_page() && w.host() {
            // (for a look that shows the map and has a button for another one below it)
            p.aside.push(self.small("maps", "free-other-map", None));
        }
        if self.is_ours() && self.free_land().is_some() {
            p.aside.push(self.small("behind:land", "maps-large", None));
        }
        // the button is always there and says one word; what is in the way stands with the rest about the match
        // (for a guest that is the host's business)
        let way = self.in_the_way().filter(|_| w.host() && w.setup.is_some() && self.at.free.waiting.is_none());
        let hint = way.or_else(|| self.too_large(w.setup.as_ref()?)).unwrap_or_default();
        let begin = if w.host() {
            // (a press is enough, however many are there: nobody can start before the others are ready)
            self.main("begin", "begin", Some(Sign::Flag))
        } else if let Some(n) = self.release_here() {
            self.release_button("other-release", n, "join")
        } else {
            let ready = w.setup.as_ref().is_some_and(|s| s.people.iter().filter(|p| p.machine == w.machine).all(|p| p.ready));
            // (a field that is green or red, as in the original: it says how it is, and a press turns it)
            self.main("begin", if ready { "is-ready" } else { "ready-ask" }, Some(if ready { Sign::Ready } else { Sign::Unready }))
        };
        p = p.with("act", Body::Items(Items::new("free-act", vec![begin])));
        if let Some(s) = &w.setup {
            if !s.campaign && !self.at.free.showing && !self.is_ours() {
                p = self.with_tries(p);
            }
            p = p.with("rules", Body::Options(self.tried_last(self.free_rules(s), "tries-match").into()));
            if !self.is_ours() {
                p = p.opening("rules-preset").opening("opt:goal").opening("wl-goal");
            }
        }
        // (our menus for the games have one field there: who may join, or how strong the computer players are)
        if let Some(pick) = self.strength_pick().filter(|_| !(self.is_ours() && self.shows_door() && self.door_pick().is_some())) {
            p = p.with("level", Body::Pick(pick));
        }
        if let Some(mut pick) = self.door_pick().filter(|_| self.shows_door()) {
            if self.is_ours() {
                pick.name = self.t("door-who").into();
            }
            p = p.with("open", Body::Pick(pick));
        }
        if w.together() {
            let copy = |name: &str, text: &str| Item { note: self.t("press-to-copy").into(), rank: Rank::Small, ..Item::new(self.id(name), text) };
            let mut door = Vec::new();
            if let Some(c) = &w.lobby.code {
                door.push(copy("code", &self.tw("room-code", &[("code", c)])));
            }
            if let Some(a) = &w.lobby.address {
                door.push(copy("address", &self.tw("room-address", &[("address", a)])));
            }
            if !door.is_empty() {
                p = p.with("door", self.small_items("free-door", door));
            }
            let lines: Vec<String> = w.lobby.chat.iter().map(|(n, l)| format!("*{}:* {}", plain(n), plain(l))).collect();
            let text = if lines.is_empty() { plain(&self.t("chat-empty")) } else { lines[lines.len().saturating_sub(50)..].join("\n") };
            p = p.with("chat", Body::Story { title: self.t("chat").into(), text: text.into(), pic: None });
            if w.lobby.may_chat {
                p = p.with("say", self.search("say", &self.at.free.say, "chat-hint"));
            }
        }
        let state = self.state(&w.lobby.state, "room-opening").filter(|_| w.together());
        let again = match (self.at.free.showing, self.at.free.testing) {
            (true, _) => self.t("showcase-you"),
            (_, true) => self.t("test-match-you"),
            _ => String::new(),
        };
        let modes = w.setup.as_ref().filter(|s| s.scripted()).map(|s| format!("{}: {}", self.t("modes"), self.modes_line(s)));
        let goal = modes.or_else(|| self.other_goal(w.setup.as_ref()?)).unwrap_or_default();
        // (on the board of Settlers IV the peace stands among the fields)
        let peace = w.setup.as_ref().filter(|_| !self.is_page_of_four()).and_then(|s| self.peace_at_first(s)).unwrap_or_default();
        let rules = self.host_chooses().unwrap_or_else(|| Menu::line(&[&again, &goal, &peace]));
        let cheats = if w.together() && self.with_cheats() { self.t("with-cheats") } else { String::new() };
        let marked = w.setup.as_ref().is_some_and(|s| !s.campaign && s.computer_places().iter().any(|n| s.at(*n).next().is_none() && s.place(*n).and_then(|p| p.computer.as_ref()).is_some_and(self::cheats)));
        let marked = if marked { self.star_means() } else { String::new() };
        let wall = w.setup.as_ref().map(|s| self.wall_told(s, !hint.is_empty())).unwrap_or_default();
        // (what is in the way comes first, and until it is gone nobody has to know how it was last time)
        let note = state.unwrap_or_else(|| Menu::line(&[if hint.is_empty() { &rules } else { &hint }, &wall, &cheats, &marked]));
        if !note.is_empty() {
            p = p.note(&note);
        }
        // (only what people need while they wait for each other)
        let mut more = Vec::new();
        if (w.together() || w.people.len() > 1) && !self.is_ours() {
            if self.all_open() && w.setup.as_ref().is_some_and(|s| !s.free_places().is_empty()) {
                more.push(self.small("fill", "all-fill", Some(Sign::Plus)));
            }
            if w.can.people > 1 {
                more.push(self.small("people", "people-here", Some(Sign::Person)));
            }
        }
        if w.together() && w.host() {
            more.extend(self.offer());
        }
        if !more.is_empty() {
            p = p.with("more", self.small_items("free-more", more));
        }
        p.with("help", Body::Explain(2))
            .first("begin")
            .hint(Action::Confirm, &self.t("hint-choose"))
            .hint(Action::Extra, &self.t(if w.host() { "begin" } else { "ready" }))
    }

    pub(crate) fn on_free(&mut self, ui: &mut Ui, e: &Event, name: &str, seat: usize) {
        let host = self.world.host();
        match (&e.what, name) {
            (What::Press, "begin") if host => self.begin(ui),
            (What::Press, "simulate") if !self.world.together() => {
                self.begin(ui);
                if let Some(Out::Start(s)) = self.out.last().cloned() {
                    self.out.pop();
                    self.out(Out::Simulate(s));
                }
            }
            (What::Press, "begin") => {
                let me = self.world.machine;
                let own: Vec<_> = self.world.setup.iter().flat_map(|s| s.people.iter().filter(|p| p.machine == me).map(|p| (p.local, p.ready))).collect();
                let on = !own.iter().all(|p| p.1);
                for (local, _) in own {
                    self.wish(Wish::Ready { local, on });
                }
            }
            (What::Press, "clean") if host => self.recall(None, false),
            (What::Press, "plans") if host => self.show_plans(ui, false),
            (What::Press, "maps") if host => {
                self.at.maps.for_editor = false;
                self.open(ui, "maps");
            }
            (What::Press, "other-release") => {
                if let Some(n) = self.release_here().cloned() {
                    self.to_release(ui, &n, Errand::Lobby);
                }
            }
            (What::Press, "code" | "address") => {
                let l = &self.world.lobby;
                if let Some(text) = if name == "code" { l.code.clone() } else { l.address.clone() } {
                    self.copy(ui, text);
                }
            }
            (What::Choose(n), "open") => {
                match self.door_names().get(*n).map(|d| d.0) {
                    Some(door) if self.asks_first(door) => self.ask_online(ui, vec![Out::Door(door)]),
                    Some(door) => self.set_door(door),
                    None => {}
                }
            }
            (What::Choose(n), "computers") if host => {
                // (in the showcase that is for both)
                self.at.free.shown_here = None;
                self.choose_strength(*n);
            }
            (What::Press, _) if name.starts_with("strength:") => {
                if let Ok(n) = name["strength:".len()..].parse() {
                    self.next_strength(n);
                }
            }
            (What::Press, "fill") if host => self.fill_all(),
            (What::Text(t), "say") => self.at.free.say = t.clone(),
            (What::Done, "say") => {
                let line = std::mem::take(&mut self.at.free.say);
                if !line.trim().is_empty() {
                    self.out(Out::Say(line.trim().into()));
                }
            }
            (What::Undone, "say") => self.at.free.say.clear(),
            (What::Press, "everybody") if host => self.over(ui, None, Place::Center, Over::Everybody),
            // (the colours stand first on that sheet)
            (What::Press, _) if name.starts_with("who:") || name.starts_with("color:") => {
                if let Some(Ok(n)) = name.split_once(':').map(|x| x.1.parse()) {
                    self.over(ui, None, Place::At(e.id), Over::Seat(n));
                }
            }
            (What::Press, _) if name.starts_with("tribe:") || name.starts_with("team:") => {
                self.over(ui, Some(seat), Place::At(e.id), Over::Choose(name.into(), seat));
            }
            (What::Choose(n), "rules-preset") => self.step_rules(*n),
            (What::Choose(n), "rules-balance") => self.step_balance(*n),
            (What::Press, "rules-usual") => self.usual_few_rules(),
            (What::Press, "rules-done") => self.back(ui),
            (What::Press, "rules-preset") => self.open_rules(ui),
            (What::Press, MORE_RULES) => self.open(ui, ALL_RULES),
            (What::Text(t), "find-rule") => self.at.free.find = t.clone(),
            (What::Press, "opt:goal" | "wl-goal") if host => self.over(ui, Some(seat), Place::At(e.id), Over::Choose(name.into(), seat)),
            (What::Choose(n), "economy") => self.play_with(ui, *n),
            (What::Choose(n), "goods") => {
                self.at.free.goods.chosen = true;
                self.change(|s| s.goods = GOODS.get(*n).copied().unwrap_or(s.goods));
            }
            (What::Choose(n), "wl-goal") => self.change_wl(|w| w.goal = w.goals().get(*n).copied().unwrap_or(w.goal)),
            (What::Choose(n), "wl-start") => self.change_wl(|w| w.start = w.starts().get(*n).copied().unwrap_or(w.start)),
            (What::Slide(v), "wl-minutes") => self.change_wl(|w| w.minutes = v.round().clamp(0.0, 6000.0) as u16),
            (What::Switch(on), "wl-peaceful") => self.change_wl(|w| w.peaceful = *on),
            (What::Choose(n), "level-of-mission") => self.change(|s| s.difficulty = *n as u8),
            (What::Switch(on), "shared") => self.change(|s| s.set_shared(*on)),
            (What::Press, TRIBES_LINE) => self.over(ui, None, Place::Center, Over::Behind("tribes".into())),
            (What::Press, _) if name.starts_with("allow:") => {
                if let Ok(n) = name["allow:".len()..].parse() {
                    self.allow_tribe(ui, n);
                }
            }
            (What::Press, "tribes-own") => self.allow_tribes(tribes::OWN),
            // (the sheet is closed already)
            (What::Press, "tribes-done") => {}
            (w, "opt:guests") => self.turn_option(ui, "guests", w),
            (w, _) if name.starts_with("opt:") => self.option_of_match(&name[4..], w),
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// The tribes of another game on this map, with their own rules: all of them.
    fn play_with(&mut self, ui: &mut Ui, choice: usize) {
        let Some(game) = self.world.setup.as_ref().and_then(|s| s.all_rules().get(choice).copied()) else { return };
        if !self.world.installed(tag(game)) {
            let name = self.t(&format!("game-{}", tag(game)));
            let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &name)]), self.t("files-how"));
            return self.no_files(ui, &name, text, tag(game));
        }
        let wishes = self.at.free.wl;
        self.change(|s| {
            s.set_rules(game);
            if let (Some(map), Some(wishes)) = (s.wl, wishes) {
                s.wl = Some(wishes.on(map));
            }
        });
    }

    fn change_wl(&mut self, f: impl Fn(&mut WlGame)) {
        self.change(|s| {
            if let Some(w) = &mut s.wl {
                f(w);
                *w = w.fitting();
            }
        });
        // (kept while maps of other games are looked at)
        self.at.free.wl = self.world.setup.as_ref().and_then(|s| s.wl);
    }

    pub(crate) fn begin(&mut self, ui: &mut Ui) {
        if self.is_reading() {
            // nobody has to press again
            self.at.free.starts_soon = true;
            let title = self.at.free.waiting.clone().unwrap_or_default();
            self.world.loading = Loading { title, picture: self.at.free.shown.clone(), can_stop: true, ..Loading::default() };
            return self.open(ui, "loading");
        }
        if let Some(why) = self.in_the_way() {
            return ui.notify(&why, 4.0);
        }
        if self.at.free.testing {
            return self.begin_test_match();
        }
        let Some(s) = self.arranged() else { return };
        // (as it was arranged: chance decides anew the next time)
        if let Some(p) = self.plan_now() {
            // (whoever only looked at a random map has not played on it)
            if let Some(key) = self.at.keyed.key.filter(|k| self.is_page_of_four() && p.path.as_ref() == Some(&k.path())) {
                self.has_played(&key);
            }
            self.world.memory.last = Some(p);
            (self.at.free.recalled, self.touched) = (false, true);
        }
        self.at.free.begun = true;
        self.out(Out::Start(s));
    }

    /// The match as it begins: nobody's tribe is open any more.
    fn arranged(&mut self) -> Option<Box<Setup>> {
        let random = self.chance();
        let mut s = self.world.setup.clone()?;
        let common = s.common_games();
        let mut choices: Vec<Tribe> = s.players().iter().flat_map(|n| s.tribes(*n)).filter(|t| common.contains(&t.game)).collect();
        choices.sort();
        choices.dedup();
        let here = self.plays_here(&s).filter(|_| self.at.free.testing);
        self.hard_ones_are_roman(&mut s, here.as_ref());
        s.draw_tribes(&choices, random);
        Some(Box::new(s))
    }

    pub(crate) fn copy(&mut self, ui: &mut Ui, text: String) {
        self.out(Out::Copy(text));
        ui.notify(&self.t("copied"), 2.5);
    }
}

/// The random map the founders try the computer players on.
const SHOWCASE: &str = "JSHKFBH0";

/// Who is shown there: the usual one, as everybody gets it on hard. (What it builds by is its own business.)
fn shown() -> Computer {
    Computer::new(ai::S4_OWN, 3)
}

/// Behind a computer player that cheats, where there is no room for the word.
pub(super) const CHEATS: &str = "*";

fn cheats(c: &Computer) -> bool {
    c.cheats.iter().any(|x| x.is_cheating())
}

/// Where the map of a [`Plan`] is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Where {
    At(PathBuf),
    /// It is a random one, and has to be made.
    Made(Recipe),
    #[default]
    Nowhere,
}

/// `Anna (hard)`; what has something in brackets already gets more in there: `Hard (Wusel, bonus)`.
fn with_more(name: &str, more: &str) -> String {
    match name.char_indices().last() {
        Some((at, end @ (')' | '）'))) => format!("{}{}{more}{end}", &name[..at], if end == ')' { ", " } else { "，" }),
        _ => format!("{name} ({more})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever can be chosen for a random map begins a match, or says that the map decides.
    #[test]
    fn goods_of_a_random_map() {
        let of = |name: &str| goods_of(&Recipe { values: [("start_goods".to_owned(), Setting::Name(name.into()))].into(), ..Recipe::default() });
        assert_eq!(["minimal", "minimal_plus", "few", "medium", "many"].map(of), GOODS.map(Some));
        assert_eq!((of("default"), of("later"), goods_of(&Recipe::default())), (None, None, None));
    }
}
