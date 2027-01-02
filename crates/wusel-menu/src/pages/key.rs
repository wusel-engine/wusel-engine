// SPDX-License-Identifier: GPL-3.0-or-later

//! The random maps of the originals: those that Settlers IV makes, with its
//! settings and the key of eight letters and digits that holds all of them,
//! and maps like those of Settlers III.

use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_mapkeys::{Key, MapKey, Mirror, s3};
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

#[derive(Default)]
pub struct Keyed {
    /// `None`: nobody was here yet.
    pub key: Option<MapKey>,
    /// The last one of the other game.
    pub other: Option<MapKey>,
    /// What somebody typed instead of a key.
    pub wrong: Option<String>,
    pub seen: super::seen::Seen<MapKey>,
    /// The picture is one of a key, not one of our generator's: both have the same place.
    pub shown: bool,
    /// So many teams in III and in IV, 0: everybody alone. As in the original the key says nothing of
    /// them.
    pub teams: [u8; 2],
    /// What the match on it begins with (Settlers IV).
    pub wish: super::chance::Wish,
    /// What lies in the system's clipboard, if it is a map of ours (see [`Menu::clipboard`]).
    pub clip: Option<Clip>,
    /// Somebody has just copied or pasted one: which of the buttons says so, and until when.
    pub done: Option<(&'static str, f64)>,
}

/// A map in the clipboard.
#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Key(MapKey),
    /// One of our own generator. (`None`: the client could not read it, but may say why if somebody pastes it.)
    Recipe(Option<Box<Recipe>>),
}

/// So long a button says that it is done, in seconds.
const DONE: f64 = 1.2;

/// Letters of a typed key, and of what may stand around it.
pub(crate) const TYPED: usize = 24;

/// Those who have a page for random maps.
const GAMES: [GameId; 2] = [GameId::S3, GameId::S4];

pub(crate) fn game_of(key: &MapKey) -> GameId {
    match key {
        MapKey::S3(_) => GameId::S3,
        MapKey::S4(_) => GameId::S4,
    }
}

/// Which of [`Keyed::teams`] is that of a key.
fn of(key: &MapKey) -> usize {
    matches!(key, MapKey::S4(_)).into()
}

/// The numbers of teams that can be chosen. As many as players would be none at all.
fn teams(key: &MapKey) -> Vec<u8> {
    std::iter::once(0).chain(2..key.players()).collect()
}

/// The settings that are lists, in the order of the original's page.
fn lists(key: &MapKey) -> &'static [&'static str] {
    match key {
        MapKey::S3(_) => &["size", "mirror", "players"],
        MapKey::S4(_) => &["size", "land", "mirror", "minerals", "players"],
    }
}

/// Two teams on a large mirrored map, west against east, with much of everything.
const SIDES: Key = Key { seed: 0, size: 1024, land: 90, minerals: 15, mirror: Mirror::Both, players: 8 };

/// The sizes of maps of Settlers IV: those of the original, then the larger ones.
pub(crate) fn sizes() -> Vec<u16> {
    (256..=1024).step_by(64).chain(Key::LARGER).collect()
}

/// So many of them the original has.
const USUAL_SIZES: usize = 13;

/// Larger than the original offers: its page does not take this key.
pub(crate) fn is_larger(key: &MapKey) -> bool {
    matches!(key, MapKey::S4(k) if k.is_larger())
}

/// What a page of the original begins with, but for the seed.
fn usual(key: &MapKey) -> MapKey {
    match key {
        MapKey::S3(k) => s3::Key { seed: k.seed, ..s3::Key::default() }.into(),
        MapKey::S4(k) => Key { seed: k.seed, ..Key::default() }.into(),
    }
}

fn with_seed(key: &MapKey, seed: u32) -> MapKey {
    match *key {
        MapKey::S3(k) => s3::Key { seed: seed % s3::Key::SEEDS, ..k }.into(),
        MapKey::S4(k) => Key { seed: seed % Key::SEEDS, ..k }.into(),
    }
}

fn seats(k: &s3::Key) -> Vec<u8> {
    s3::Key::seats(k.size, k.mirror).collect()
}

/// `(at, how many)` in the list of a setting.
fn place(key: &MapKey, list: &str) -> (usize, usize) {
    match (key, list) {
        (MapKey::S3(k), "size") => (s3::Key::SIZES.iter().position(|s| *s == k.size).unwrap_or(0), s3::Key::SIZES.len()),
        (MapKey::S4(k), "size") => (sizes().iter().position(|s| *s == k.size).unwrap_or(0), sizes().len()),
        (MapKey::S3(s3::Key { mirror, .. }) | MapKey::S4(Key { mirror, .. }), "mirror") => (*mirror as usize, 4),
        (MapKey::S4(k), "land") => (usize::from(k.land / 10 - 1), 9),
        // (the fourth only comes from keys that somebody made up)
        (MapKey::S4(k), "minerals") => (usize::from(k.minerals / 5 - 1), if k.minerals > 15 { 4 } else { 3 }),
        (MapKey::S3(k), _) => (seats(k).iter().position(|p| *p == k.players).unwrap_or(0), seats(k).len()),
        (MapKey::S4(k), _) => (usize::from(k.players - 1), 8),
    }
}

fn choose(key: &MapKey, list: &str, n: usize) -> MapKey {
    let mirror = Mirror::ALL[n.min(3)];
    match *key {
        // (not every number of players goes with every size and mirror)
        MapKey::S3(k) => match list {
            "size" => s3::Key { size: s3::Key::SIZES[n.min(s3::Key::SIZES.len() - 1)], ..k }.seated(),
            "mirror" => s3::Key { mirror, ..k }.seated(),
            _ => s3::Key { players: seats(&k).get(n).copied().unwrap_or(k.players), ..k },
        }
        .into(),
        MapKey::S4(k) => match list {
            "size" => Key { size: sizes().get(n).copied().unwrap_or(k.size), ..k },
            "land" => Key { land: (n.min(8) as u8 + 1) * 10, ..k },
            "minerals" => Key { minerals: (n.min(3) as u8 + 1) * 5, ..k },
            "mirror" => Key { mirror, ..k },
            _ => Key { players: n.min(7) as u8 + 1, ..k },
        }
        .into(),
    }
}

/// The first word of a text that is a key. Those of Settlers III are so short that any number
/// could be one: they need the `RD_` that is copied with them.
pub(crate) fn key_in(text: &str) -> Option<MapKey> {
    let mut words = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    words.find_map(|w| w.parse().ok().filter(|k| game_of(k) == GameId::S4 || w.contains('_')))
}

impl Menu {
    /// The games whose random maps can be had here.
    pub(crate) fn key_games(&self) -> Vec<GameId> {
        let here = |g: &GameId| self.world.can.generator && self.world.generator.games.contains(g);
        self.own_first(GAMES.into_iter().filter(here))
    }

    pub(crate) fn can_key(&self) -> bool {
        !self.key_games().is_empty()
    }

    fn a_seed(&mut self) -> u32 {
        (self.chance() % u64::from(Key::SEEDS)) as u32
    }

    /// There is a picture at once: of the last key, or of the game whose settings of our own
    /// generator somebody comes from.
    pub(crate) fn start_key(&mut self) {
        if self.at.keyed.shown || !self.can_key() {
            return;
        }
        match self.at.keyed.key {
            // (the menu of the original has the original's sizes)
            Some(key) => self.take_key(if self.is_as_it_was() && is_larger(&key) { usual(&key) } else { key }),
            None => {
                let (games, here) = (self.key_games(), self.at.generator.recipe.game);
                // (the page of Settlers IV has more to offer)
                let own = self.world.only.and(games.first()).or(games.last()).copied();
                if let Some(game) = Some(here).filter(|g| games.contains(g)).or(own) {
                    self.key_for(game);
                }
            }
        }
    }

    /// The random maps of the menu of one original game: with the settings that game had for them,
    /// if it had some, else with ours.
    pub(crate) fn open_random(&mut self, ui: &mut Ui) {
        match self.world.only.filter(|g| self.key_games().contains(g)) {
            Some(g) => {
                self.key_for(g);
                if self.is_page_of_four() {
                    self.much_again();
                }
                self.open(ui, "map-key");
            }
            None => {
                self.at.generator.for_editor = false;
                self.open(ui, "generator");
                if let Some(g) = self.world.only {
                    self.generator_for(g);
                }
            }
        }
    }

    /// The last key of this game, or a new one.
    pub(crate) fn key_for(&mut self, game: GameId) {
        let k = &self.at.keyed;
        if k.key.is_some_and(|k| game_of(&k) == game) {
            return;
        }
        let key = match k.other.filter(|k| game_of(k) == game) {
            Some(key) => key,
            None => {
                let seed = self.a_seed();
                match game {
                    GameId::S3 => with_seed(&s3::Key::default().into(), seed),
                    _ => {
                        let first = self.first_key();
                        if let Some(first) = first {
                            self.at.keyed.teams[of(&first)] = 2;
                            with_seed(&first, seed)
                        } else {
                            with_seed(&Key::default().into(), seed)
                        }
                    }
                }
            }
        };
        self.take_key(key);
    }

    /// The menu of an original game where everything is as that game had it: with its values, sizes and
    /// teams. (A game chosen in our menu alone makes it none: it only says what is shown.)
    pub fn is_as_it_was(&self) -> bool {
        // (Settlers IV has one menu, whatever is chosen for the others)
        self.world.only.is_some_and(|g| g != GameId::S4) && self.switched("menus_tidy") == Some(false)
    }

    /// What our own menu begins with; that of the original has the original's values.
    fn first_key(&self) -> Option<MapKey> {
        if self.is_page_of_four() {
            return Some(self.last_random().unwrap_or_else(|| self.usual_of_four()).into());
        }
        let modest = Key { size: 512, players: 4, ..SIDES };
        (!self.is_as_it_was()).then(|| if self.world.generator.modest { modest } else { SIDES }.into())
    }

    pub(crate) fn take_key(&mut self, key: MapKey) {
        let k = &mut self.at.keyed;
        match k.key {
            Some(old) if game_of(&old) != game_of(&key) => (k.other, k.seen) = (Some(old), Default::default()),
            Some(old) if old != key => k.seen.leave(old),
            _ => {}
        }
        self.show_key(key);
    }

    pub(crate) fn show_key(&mut self, key: MapKey) {
        let k = &mut self.at.keyed;
        (k.key, k.wrong, k.shown) = (Some(key), None, true);
        self.out(Out::MakeKey(key));
    }

    /// The text of a page of Settlers III if it needs another one.
    fn key_text(&self, game: GameId, name: &str) -> String {
        let own = || self.known(&format!("{name}-3"), &[]);
        Some(game).filter(|g| *g == GameId::S3).and_then(|_| own()).unwrap_or_else(|| self.t(name))
    }

    /// On the page of our own generator: there is another one.
    pub(crate) fn key_line(&self, game: GameId) -> Option<Entry> {
        self.key_games().contains(&game).then(|| {
            let open = Value::Press(self.t("map-key-open").into());
            let help = if game == GameId::S3 { "map-key-help-3" } else { "map-key-help" };
            Entry::new(self.id("map-key"), &self.t("map-key"), &self.t(help), open)
        })
    }

    /// One of the settings that are lists.
    pub(crate) fn key_choice(&self, key: &MapKey, list: &str) -> Entry {
        let game = game_of(key);
        let (at, mut all) = place(key, list);
        if game == GameId::S4 && list == "size" && self.is_as_it_was() && at < USUAL_SIZES {
            all = USUAL_SIZES;
        }
        let name = |n: usize| {
            let there = choose(key, list, n);
            match list {
                "size" => {
                    let size = self.size(there.size().into(), there.size().into());
                    if is_larger(&there) { format!("{size} +") } else { size }
                }
                "land" => format!("{} %", 10 * (n + 1)),
                "players" => there.players().to_string(),
                _ => self.t(&format!("key-{list}-{n}")),
            }
        };
        let value = Value::Choice { names: (0..all).map(|n| name(n).into()).collect(), at };
        let name = format!("key-{list}");
        let mut e = Entry::new(self.id(&name), &self.t(&name), &self.key_text(game, &format!("{name}-help")), value);
        if game == GameId::S4 && list == "size" && all > USUAL_SIZES {
            e.help = format!("{} {}", e.help, self.t("key-size-larger")).into();
        }
        e
    }

    pub(crate) fn map_key(&self) -> Page {
        let (k, w) = (&self.at.keyed, &self.world.generator);
        let mut p = Page::new("map-key", "map-key", &self.t("map-key"));
        let Some(key) = k.key.filter(|_| self.can_key()) else {
            return p.with("story", self.empty("map-key-none", "map-key-none-text"));
        };
        if let (MapKey::S4(k), true) = (key, self.is_page_of_four()) {
            return self.random_of_four(k);
        }
        let (game, games) = (game_of(&key), self.key_games());
        // (it is one of the tabs of the maps)
        if (self.comes_from("map-key", "maps") || self.is_ours())
            && let Some(tabs) = self.map_folders(true)
        {
            p = p.with("folders", tabs);
        }
        if games.len() > 1 {
            let at = games.iter().position(|g| *g == game).unwrap_or(0);
            let names = games.iter().map(|g| badge(tag(*g)).to_string()).collect();
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("game", "", names, at) }));
        }
        let line = |name: &str, value: Value| Entry::new(self.id(&format!("key-{name}")), &self.t(&format!("key-{name}")), &self.key_text(game, &format!("key-{name}-help")), value);
        let text = |text: &str, hint: &str, most: usize| Value::Text { text: text.into(), hint: self.key_text(game, hint).into(), most };
        let typed = k.wrong.clone().unwrap_or_else(|| key.to_string());
        let mut entries = Vec::new();
        for list in lists(&key) {
            if *list == "players" {
                entries.push(line("seed", text(&key.seed().to_string(), "key-seed-hint", 6)));
                let mut e = line("text", text(&typed, "key-hint", TYPED));
                if is_larger(&key) {
                    (e.name, e.help) = (self.t("key-text-larger").into(), self.t("key-text-larger-help").into());
                }
                entries.push(e);
            }
            entries.push(self.key_choice(&key, list));
        }
        let all = teams(&key);
        if all.len() > 1 {
            let at = all.iter().position(|n| *n == k.teams[of(&key)]).unwrap_or(0);
            let names = all.iter().map(|n| if *n == 0 { self.t("key-teams-none") } else { n.to_string() }.into()).collect();
            entries.push(line("teams", Value::Choice { names, at }));
        }
        let mut lines: Vec<String> = k.wrong.iter().map(|_| self.t("key-wrong")).collect();
        lines.extend(self.state(&w.state, "generating"));
        // (why there is another key than usual has to be seen without scrolling)
        lines.extend(is_larger(&key).then(|| self.t("map-key-text-larger")));
        lines.extend(w.facts.iter().map(|(a, b)| format!("{a}: {b}")));
        if !is_larger(&key) {
            lines.push(self.t(if game == GameId::S3 { "map-key-text-3" } else { "map-key-text" }));
        }
        let pic = (w.picture > 0).then(|| self.pic(Picture::Generated(w.picture))).flatten();
        let mut take = self.main("take", "generator-take", Some(Sign::Check));
        if k.wrong.is_some() {
            (take.locked, take.help) = (true, self.t("key-wrong").into());
        }
        let mut act = vec![take];
        act.extend(self.other_maps(!k.seen.is_first()));
        let copied = if is_larger(&key) { self.t("key-copy-help-larger") } else { self.key_text(game, "key-copy-help") };
        let copy = Item { help: copied.into(), ..self.small("copy", "key-copy", None) };
        let mut more = vec![copy, self.small("paste", "key-paste", None)];
        if key != usual(&key) {
            more.push(self.small("reset", "reset", None));
        }
        if self.first_key().is_some_and(|first| game == GameId::S4 && with_seed(&first, key.seed()) != key) {
            more.push(self.small("sides", "key-sides", None));
        }
        more.push(self.small("generator", "key-ours", Some(Sign::Dice)));
        p.with("main", Body::Options(entries.into()))
            .with("story", Body::Story { title: key.title().into(), text: plain(&lines.join("\n")).into(), pic })
            .with("act", Body::Items(Items::new("map-key-act", act)))
            .with("more", self.small_items("map-key-more", more))
            .with("help", Body::Explain(2))
            .code(self.id("key-seed"))
            .code(self.id("key-text"))
            .first("take")
    }

    pub(crate) fn on_map_key(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(key) = self.at.keyed.key else { return };
        if let (MapKey::S4(k), true) = (key, self.is_page_of_four())
            && self.on_random_of_four(ui, e, name, k)
        {
            return;
        }
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                if let Some(game) = self.key_games().get(*n).copied() {
                    self.key_for(game);
                }
            }
            (What::Choose(n), "folders") => self.take_folder(ui, *n, true),
            (What::Text(t), "key-text") => match t.parse().ok().or_else(|| key_in(t)).filter(|k| self.key_games().contains(&game_of(k))) {
                Some(new) => self.take_key(new),
                // (nothing typed: as it was)
                None => self.at.keyed.wrong = Some(t.trim().to_string()).filter(|t| !t.is_empty()),
            },
            (What::Text(t), "key-seed") => {
                let digits: String = t.chars().filter(char::is_ascii_digit).take(6).collect();
                self.take_key(with_seed(&key, digits.parse().unwrap_or(0)));
            }
            (What::Choose(n), _) if name.strip_prefix("key-").is_some_and(|l| lists(&key).contains(&l)) => self.take_key(choose(&key, &name[4..], *n)),
            (What::Choose(n), "key-teams") => self.at.keyed.teams[of(&key)] = teams(&key).get(*n).copied().unwrap_or(0),
            (What::Press, "reseed") => {
                if let Some(next) = self.at.keyed.seen.on(&key, |k| with_seed(k, key.seed()) == key) {
                    return self.show_key(next);
                }
                let seed = self.a_seed();
                self.take_key(with_seed(&key, seed));
            }
            (What::Press, "undo") => {
                if let Some(old) = self.at.keyed.seen.back(key) {
                    self.show_key(old);
                }
            }
            (What::Press, "reset") => {
                self.at.keyed.teams[of(&key)] = 0;
                self.take_key(usual(&key));
            }
            (What::Press, "sides") => {
                if let Some(first) = self.first_key() {
                    self.at.keyed.teams[of(&first)] = 2;
                    self.take_key(with_seed(&first, key.seed()));
                }
            }
            (What::Press, "copy") => {
                // (the page of the original takes nothing but the key)
                let text = if game_of(&key) == GameId::S4 { key.to_string() } else { key.title() };
                self.out(Out::Copy(text));
                self.is_copied(ui, Clip::Key(key));
            }
            (What::Press, "paste") => self.out(Out::Paste),
            (What::Press, "take") if self.at.keyed.wrong.is_none() => {
                // (somebody may have chosen fewer players since)
                let teams = Some(self.at.keyed.teams[of(&key)]).filter(|n| teams(&key).contains(n)).unwrap_or(0);
                self.take_key_map(key, teams);
                self.open(ui, "free");
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Somebody pasted a text without a map, preset or computer player of ours. True if there is
    /// a key in it.
    pub(crate) fn pasted_key(&mut self, ui: &mut Ui, text: &str) -> bool {
        let Some(key) = key_in(text).filter(|k| self.key_games().contains(&game_of(k))) else { return false };
        self.take_key(key);
        if self.is_page_of_four() {
            self.at.keyed.done = Some(("paste", ui.now() + DONE));
        }
        self.open(ui, "map-key");
        true
    }

    /// The page that shows what can be pasted: it wants to know what lies in the clipboard whenever it opens or
    /// somebody comes back to the window. Where the system tells people each time that somebody has read it, nobody
    /// does before they ask for it.
    pub fn wants_clipboard(&self) -> bool {
        self.is_page_of_four() && !self.world.can.phone && ["map-key", "generator"].contains(&self.page())
    }

    /// That is what lies there now. Only a map of ours is kept, of any other text nothing. `read`: how the client reads one of
    /// our own generator.
    pub fn clipboard(&mut self, ui: &mut Ui, text: &str, read: impl Fn(&serde_json::Value) -> Option<Recipe>) {
        // (somebody may have copied a whole book: nobody waits until that is read)
        let text = if text.len() <= wusel_share::MOST { text } else { "" };
        let shared = || wusel_share::find(text).ok().filter(|s| s.kind == wusel_share::Kind::Map);
        let clip = match shared() {
            Some(s) => Some(Clip::Recipe(read(&s.data).map(Box::new))),
            None => key_in(text).filter(|k| game_of(k) == GameId::S4).map(Clip::Key),
        };
        if self.at.keyed.clip != clip {
            self.at.keyed.clip = clip;
            self.refresh(ui);
        }
    }

    /// What is kept of it.
    pub fn at_clipboard(&self) -> Option<&Clip> {
        self.at.keyed.clip.as_ref()
    }

    /// There is something to paste: another map than the one that is shown.
    pub(crate) fn may_paste(&self, now: &Clip) -> bool {
        self.world.can.phone || self.at.keyed.clip.as_ref().is_some_and(|c| c != now)
    }

    /// It is said on the button itself on the page of Settlers IV, else in a few words.
    pub(crate) fn is_copied(&mut self, ui: &mut Ui, what: Clip) {
        if self.is_page_of_four() {
            if self.is_drawn() {
                ui.notify(&self.t(if matches!(what, Clip::Key(_)) { "key-copied" } else { "copied" }), 2.5);
            }
            (self.at.keyed.clip, self.at.keyed.done) = (Some(what), Some(("copy", ui.now() + DONE)));
        } else {
            ui.notify(&self.t("copied"), 2.5);
        }
    }

    /// Every frame: a button has said for long enough that it is done.
    pub fn done_long_enough(&mut self, ui: &mut Ui) {
        if self.at.keyed.done.take_if(|(_, until)| *until <= ui.now()).is_some() {
            self.refresh(ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_in_texts() {
        let key: MapKey = "LSGN5SF0".parse().unwrap();
        for text in ["LSGN5SF0", " lsgn5sf0\n", "try RD_LSGN5SF0, it is great", "<LSGN5SF0>", "/maps/RD_LSGN5SF0.s4world"] {
            assert_eq!(key_in(text), Some(key), "{text}");
        }
        let small = MapKey::S3(s3::Key { seed: 520_375, ..s3::Key::default() });
        for text in [small.title(), format!("look at {}!", small.title().to_lowercase())] {
            assert_eq!(key_in(&text), Some(small), "{text}");
        }
        assert_eq!(key_in("mine is LGGN5SF04, a large one").map(|k| k.size()), Some(2048));
        for text in ["a random map from yesterday", "for three people", "the code is 384384", "my_map_of_2020"] {
            assert_eq!(key_in(text), None, "{text}");
        }
    }

    #[test]
    fn lists_there_and_back() {
        let keys: [MapKey; 4] = ["LSGN5SF0".parse().unwrap(), "LGGN5SF04".parse().unwrap(), s3::Key::default().into(), s3::Key { size: 768, mirror: Mirror::Both, players: 20, seed: 5 }.into()];
        for key in keys {
            for list in lists(&key) {
                for n in 0..place(&key, list).1 {
                    let k = choose(&key, list, n);
                    let valid = match k {
                        MapKey::S3(k) => k.valid(),
                        MapKey::S4(k) => k.valid(),
                    };
                    assert!(valid && place(&k, list).0 == n, "{key}: {list} {n}");
                }
            }
        }
    }
}
