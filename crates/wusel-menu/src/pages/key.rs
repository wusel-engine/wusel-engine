// SPDX-License-Identifier: GPL-3.0-or-later

//! The random maps of Settlers IV as the original itself makes them: its
//! settings, and the key of eight letters and digits that holds all of them.

use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_mapkeys::{Key, Mirror};
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

#[derive(Default)]
pub struct Keyed {
    /// `None`: nobody was here yet.
    pub key: Option<Key>,
    /// What somebody typed instead of a key.
    pub wrong: Option<String>,
    /// The picture is one of a key, not one of our generator's: both have the same place.
    pub shown: bool,
}

/// Letters of a typed key, and of what may stand around it.
const TYPED: usize = 24;

/// The settings that are lists, as they stand on the page.
const LISTS: [&str; 5] = ["size", "land", "minerals", "mirror", "players"];

/// `(at, how many)` in the list of a setting.
fn place(k: &Key, list: &str) -> (usize, usize) {
    match list {
        "size" => (usize::from(k.size / 64 - 4), 13),
        "land" => (usize::from(k.land / 10 - 1), 9),
        // (the fourth only comes from keys that somebody made up)
        "minerals" => (usize::from(k.minerals / 5 - 1), if k.minerals > 15 { 4 } else { 3 }),
        "mirror" => (k.mirror as usize, 4),
        _ => (usize::from(k.players - 1), 8),
    }
}

fn choose(k: &mut Key, list: &str, n: usize) {
    match list {
        "size" => k.size = (n.min(12) as u16 + 4) * 64,
        "land" => k.land = (n.min(8) as u8 + 1) * 10,
        "minerals" => k.minerals = (n.min(3) as u8 + 1) * 5,
        "mirror" => k.mirror = Mirror::ALL[n.min(3)],
        _ => k.players = n.min(7) as u8 + 1,
    }
}

/// The first word of a text that is a key.
pub(crate) fn key_in(text: &str) -> Option<Key> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').find_map(|w| w.parse().ok())
}

impl Menu {
    /// Its maps need its files.
    pub(crate) fn can_key(&self) -> bool {
        self.world.can.generator && self.world.generator.games.contains(&GameId::S4)
    }

    fn a_seed(&mut self) -> u32 {
        (self.chance() % u64::from(Key::SEEDS)) as u32
    }

    /// There is a picture at once.
    pub(crate) fn start_key(&mut self) {
        if self.at.keyed.shown || !self.can_key() {
            return;
        }
        let new = Key { seed: self.a_seed(), ..Key::default() };
        let key = *self.at.keyed.key.get_or_insert(new);
        self.take_key(key);
    }

    pub(crate) fn take_key(&mut self, key: Key) {
        self.at.keyed = Keyed { key: Some(key), wrong: None, shown: true };
        self.out(Out::MakeKey(key));
    }

    pub(crate) fn map_key(&self) -> Page {
        let (k, w) = (&self.at.keyed, &self.world.generator);
        let p = Page::new("map-key", "map-key", &self.t("map-key"));
        let Some(key) = k.key.filter(|_| self.can_key()) else {
            return p.with("story", self.empty("map-key-none", "map-key-none-text"));
        };
        let line = |name: &str, value: Value| Entry::new(self.id(&format!("key-{name}")), &self.t(&format!("key-{name}")), &self.t(&format!("key-{name}-help")), value);
        let text = |text: &str, hint: &str, most: usize| Value::Text { text: text.into(), hint: self.t(hint).into(), most };
        let typed = k.wrong.clone().unwrap_or_else(|| key.to_string());
        let mut entries = vec![line("text", text(&typed, "key-hint", TYPED)), line("seed", text(&key.seed.to_string(), "key-seed-hint", 6))];
        for list in LISTS {
            let (at, all) = place(&key, list);
            let name = |n: usize| match list {
                "size" => self.size(256 + 64 * n as u32, 256 + 64 * n as u32),
                "land" => format!("{} %", 10 * (n + 1)),
                "players" => (n + 1).to_string(),
                _ => self.t(&format!("key-{list}-{n}")),
            };
            let changed = at != place(&Key::default(), list).0;
            entries.push(Entry { changed, ..line(list, Value::Choice { names: (0..all).map(|n| name(n).into()).collect(), at }) });
        }
        let mut lines: Vec<String> = k.wrong.iter().map(|_| self.t("key-wrong")).collect();
        lines.extend(self.state(&w.state, "generating"));
        lines.extend(w.facts.iter().map(|(a, b)| format!("{a}: {b}")));
        lines.push(self.t("map-key-text"));
        let pic = (w.picture > 0).then(|| self.pic(Picture::Generated(w.picture))).flatten();
        let mut take = self.main("take", "generator-take", Some(Sign::Check));
        if k.wrong.is_some() {
            (take.locked, take.help) = (true, self.t("key-wrong").into());
        }
        let act = vec![take, self.small("reseed", "reseed", Some(Sign::Dice))];
        let mut more = vec![self.small("copy", "key-copy", None), self.small("paste", "key-paste", None)];
        if key != (Key { seed: key.seed, ..Key::default() }) {
            more.push(self.small("reset", "reset", None));
        }
        more.push(self.small("generator", "key-ours", Some(Sign::Dice)));
        p.with("main", Body::Options(entries.into()))
            .with("story", Body::Story { title: key.title().into(), text: plain(&lines.join("\n")).into(), pic })
            .with("act", Body::Items(Items::new("map-key-act", act)))
            .with("more", self.small_items("map-key-more", more))
            .with("help", Body::Explain(2))
            .first("take")
    }

    pub(crate) fn on_map_key(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(key) = self.at.keyed.key else { return };
        match (&e.what, name) {
            (What::Text(t), "key-text") => match key_in(t) {
                Some(new) => self.take_key(new),
                // (nothing typed: as it was)
                None => self.at.keyed.wrong = Some(t.trim().to_string()).filter(|t| !t.is_empty()),
            },
            (What::Text(t), "key-seed") => {
                let digits: String = t.chars().filter(char::is_ascii_digit).take(6).collect();
                self.take_key(Key { seed: digits.parse().unwrap_or(0), ..key });
            }
            (What::Choose(n), _) if name.strip_prefix("key-").is_some_and(|l| LISTS.contains(&l)) => {
                let mut new = key;
                choose(&mut new, &name[4..], *n);
                self.take_key(new);
            }
            (What::Press, "reseed") => {
                let seed = self.a_seed();
                self.take_key(Key { seed, ..key });
            }
            (What::Press, "reset") => self.take_key(Key { seed: key.seed, ..Key::default() }),
            (What::Press, "copy") => {
                self.out(Out::Copy(key.to_string()));
                ui.notify(&self.t("copied"), 2.5);
            }
            (What::Press, "paste") => self.out(Out::Paste),
            (What::Press, "take") if self.at.keyed.wrong.is_none() => {
                self.at.free.shown = Some(Picture::Map(key.path()));
                self.at.free.auto = false;
                let name = key.title();
                self.wait_for_map(&name);
                self.out(Out::OpenMap { game: GameId::S4, path: key.path(), name });
                self.open(ui, "free");
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Somebody pasted a text without a map, preset or computer player of ours. True if there is
    /// a key in it.
    pub(crate) fn pasted_key(&mut self, ui: &mut Ui, text: &str) -> bool {
        let Some(key) = key_in(text).filter(|_| self.can_key()) else { return false };
        self.take_key(key);
        self.open(ui, "map-key");
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_in_texts() {
        let key: Key = "LSGN5SF0".parse().unwrap();
        for text in ["LSGN5SF0", " lsgn5sf0\n", "try RD_LSGN5SF0, it is great", "<LSGN5SF0>", "/maps/RD_LSGN5SF0.s4world"] {
            assert_eq!(key_in(text), Some(key), "{text}");
        }
        assert_eq!(key_in("a random map from yesterday"), None);
    }

    #[test]
    fn lists_there_and_back() {
        let key: Key = "LSGN5SF0".parse().unwrap();
        for list in LISTS {
            for n in 0..place(&key, list).1 {
                let mut k = key;
                choose(&mut k, list, n);
                assert!(k.valid() && place(&k, list).0 == n, "{list} {n}");
            }
        }
    }
}
