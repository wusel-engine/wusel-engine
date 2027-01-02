// SPDX-License-Identifier: GPL-3.0-or-later

//! The random maps in the menu of Settlers IV: everything a match on one needs is on this page, with the maps
//! that were played last. It begins with what people play with others: many ores, many goods, an hour of peace.

use super::key::{Clip, game_of};
use crate::{menu::Menu, out::Out, words::plain, world::*};
use serde::{Deserialize, Serialize};
use wusel_mapkeys::{Key, MapKey, Mirror};
use wusel_match::{
    GameId,
    options::peace_time,
    setup::{GOODS, Setup, known_goods},
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

/// What a match on the next random map begins with: its key says nothing of that.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wish {
    /// As in a setup, one of [`GOODS`].
    pub goods: u8,
    /// Values of the options of these names.
    pub peace_time: i32,
    pub goal: i32,
    /// Nobody sees the land before the match.
    #[serde(default)]
    pub covered: bool,
}

impl Default for Wish {
    fn default() -> Wish {
        Wish { goods: 3, peace_time: peace_time(60), goal: 0, covered: false }
    }
}

/// A random map somebody has played on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Played {
    pub key: String,
    /// Seconds since 1970.
    #[serde(default)]
    pub at: u64,
}

/// So many of them are remembered.
const PLAYED: usize = 20;

/// What people call a match on such a map: how many ores there are and how many goods it begins with, from few to many.
/// (Each of both from 0; `None`: there is no word for these goods.)
fn mode(ores: usize, goods: usize) -> Option<String> {
    const WORDS: [&str; 3] = ["LG", "MG", "HG"];
    Some(format!("{}{}", WORDS[ores.min(2)], WORDS.get(goods)?))
}

/// The ores of a key, as [`mode`] has them.
fn ores_of(k: &Key) -> usize {
    usize::from(k.minerals / 5).saturating_sub(1)
}

/// Few ores in our generator, as usual, and many: half as much lies at one place, and twice as much. (Its setting goes from 0
/// to 100, and 50 is what is usual.)
const ORES: [i32; 3] = [17, 50, 100];

/// Settings of our generator that stand on the page, with the names they have there.
const OURS: [(&str, &str); 4] = [("size", "size"), ("symmetry", "mirror"), ("water", "land"), ("richness", "minerals")];

/// The most minerals the original offers.
const MUCH: u8 = 15;

/// What people play with others.
pub(crate) const USUAL: Key = Key { seed: 0, size: 1024, land: 90, minerals: MUCH, mirror: Mirror::Short, players: 8 };

impl Menu {
    /// Whoever comes here finds much of everything and sees the land, and the rest is as they left it.
    pub(crate) fn much_again(&mut self) {
        (self.at.keyed.wish.goods, self.at.keyed.wish.covered) = (3, false);
        if let Some(MapKey::S4(k)) = self.at.keyed.key
            && k.minerals != MUCH
        {
            self.take_key(Key { minerals: MUCH, ..k }.into());
        }
    }

    /// The page as it was left the last time.
    pub(crate) fn last_random(&self) -> Option<Key> {
        match self.world.memory.random.key.as_deref()?.parse() {
            Ok(MapKey::S4(k)) => Some(Key { minerals: MUCH, ..k }),
            _ => None,
        }
    }

    /// Somebody plays on it: it stands first among those of the last time.
    pub(crate) fn has_played(&mut self, key: &MapKey) {
        let all = &mut self.world.memory.random.played;
        let key = key.to_string();
        all.retain(|p| p.key != key);
        all.insert(0, Played { key, at: super::shelf::now() });
        all.truncate(PLAYED);
    }

    /// `today`, `yesterday`, or how many days ago.
    fn days_ago(&self, at: u64) -> String {
        const DAY: u64 = 86400;
        match (super::shelf::now() / DAY).saturating_sub(at / DAY) {
            _ if at == 0 => String::new(),
            0 => self.t("today"),
            1 => self.t("yesterday"),
            n => self.tw("days-ago", &[("n", &n.to_string())]),
        }
    }

    /// One of the options of a match, for the next one.
    fn wished(&self, key: &str, value: i32) -> Option<Entry> {
        let o = self.world.options.iter().find(|o| o.key == key)?;
        let e = self.option_entry_in(o, value, tag(GameId::S4));
        Some(Entry { id: self.id(&format!("key-{key}")), name: self.t(&format!("key-{}", key.replace('_', "-"))).into(), changed: false, undo: None, ..e })
    }

    fn few_named(&self, name: &str, names: &[&str], at: usize) -> Entry {
        let names = names.iter().map(|n| self.t(n).into()).collect();
        Entry::new(self.id(&format!("key-{name}")), &self.t(&format!("key-{name}")), &self.t(&format!("key-{name}-help")), Value::Choice { names, at })
    }

    /// The game's own maps, or ours.
    fn generator_line(&self, at: usize) -> Entry {
        self.few_named("generator", &["key-generator-0", "key-generator-1"], at)
    }

    fn goods_wished(&self) -> Entry {
        let now = known_goods(self.at.keyed.wish.goods);
        self.few_named("goods", &super::free::GOODS_NAMES, GOODS.iter().position(|g| *g == now).unwrap_or(0))
    }

    fn preview_line(&self) -> Entry {
        Entry::new(self.id("key-preview"), &self.t("key-preview"), &self.t("key-preview-help"), Value::Switch(!self.at.keyed.wish.covered))
    }

    pub(crate) fn random_of_four(&self, key: Key) -> Page {
        let (k, w) = (&self.at.keyed, &self.world.generator);
        let all = MapKey::from(key);
        let mut p = Page::new("map-key", "map-key", &self.t("random-maps"));
        if let Some(tabs) = self.map_folders(true) {
            p = p.with("folders", tabs);
        }
        let line = |name: &str, value: Value| Entry::new(self.id(&format!("key-{name}")), &self.t(&format!("key-{name}")), &self.t(&format!("key-{name}-help")), value);
        let seed = line("seed", Value::Text { text: key.seed.to_string().into(), hint: self.t("key-seed-hint").into(), most: 6 });
        let ours = self.is_drawn();
        let mut entries = if ours { vec![seed.clone(), self.preview_line(), self.generator_line(0)] } else { vec![self.generator_line(0)] };
        entries.extend(["size", "mirror", "land", "minerals"].map(|list| self.key_choice(&all, list)));
        entries.push(self.goods_wished());
        entries.extend(self.wished("goal", k.wish.goal));
        entries.push(self.key_choice(&all, "players"));
        entries.extend(self.wished("peace_time", k.wish.peace_time));
        if ours {
            // (a key comes and goes with the buttons below the map)
            entries.push(self.played_line(&all.to_string()));
        } else {
            let typed = k.wrong.clone().unwrap_or_else(|| all.to_string());
            entries.push(seed);
            entries.push(line("text", Value::Text { text: typed.into(), hint: self.t("key-hint").into(), most: super::key::TYPED }));
            entries.push(self.preview_line());
        }
        let mut lines: Vec<String> = k.wrong.iter().map(|_| self.t("key-wrong")).collect();
        lines.extend(self.state(&w.state, "generating"));
        lines.extend(super::key::is_larger(&all).then(|| self.t("key-larger")));
        let pic = (w.picture > 0 && !k.wish.covered).then(|| self.pic(Picture::Generated(w.picture))).flatten();
        let mode = usize::from(k.wish.goods).checked_sub(1).and_then(|goods| mode(ores_of(&key), goods));
        let mut take = self.main("take", if ours { "maps-take" } else { "generator-take" }, Some(Sign::Check));
        if k.wrong.is_some() {
            (take.locked, take.help) = (true, self.t("key-wrong").into());
        }
        let mut act = vec![take];
        act.extend(self.maps_beside(&k.seen));
        let copied = if super::key::is_larger(&all) { "key-copy-help-larger" } else { "key-copy-help" };
        let copy = Item { help: self.t(copied).into(), ..self.small("copy", "key-copy", None) };
        p = p
            .with("main", Body::Options(entries.into()))
            .with("story", Body::Story { title: mode.unwrap_or_default().into(), text: plain(&lines.join("\n")).into(), pic })
            .with("act", Body::Items(Items::new("map-key-act", act)))
            .with("more", self.taken_along("map-key-more", copy, &Clip::Key(all)));
        if !ours {
            p = self.with_played(p, &all.to_string());
        }
        p.code(self.id("key-seed")).code(self.id("key-text")).first("take")
    }

    /// The map before this one, and the next: while there are any somebody went back from it is one of those, whatever its
    /// settings are, and after the last of them a new one.
    fn maps_beside<T: Clone>(&self, seen: &super::seen::Seen<T>) -> [Item; 2] {
        let [next, former] = self.other_maps(!seen.is_first());
        let on = Item { sign: Some(Sign::Right), help: "".into(), name: self.t("map-after").into(), ..next.clone() };
        [if seen.goes_on() { on } else { next }, former]
    }

    /// What brings a map here, if there is one to bring, and what takes this one along. Whichever of them was pressed
    /// says for a moment that it is done.
    fn taken_along(&self, id: &str, copy: Item, now: &Clip) -> Body {
        let done = self.at.keyed.done.map(|d| d.0);
        let paste = (done == Some("paste") || self.may_paste(now)).then(|| self.small("paste", "key-paste", Some(Sign::Paste)));
        let mut all: Vec<Item> = paste.into_iter().chain([Item { sign: Some(Sign::Copy), ..copy }]).collect();
        for i in all.iter_mut().filter(|i| done.is_some_and(|d| i.id == self.id(d))) {
            i.sign = Some(Sign::Check);
        }
        self.small_items(id, all)
    }

    /// The keys of the maps that were played last.
    fn played_keys(&self) -> impl Iterator<Item = (&Played, MapKey)> {
        self.world.memory.random.played.iter().filter_map(|p| Some((p, p.key.parse().ok().filter(|k| game_of(k) == GameId::S4)?)))
    }

    /// Those maps as one setting: whoever chooses one of them gets it back. `now`: the key of the one that is shown.
    fn played_line(&self, now: &str) -> Entry {
        let mut names: Vec<std::rc::Rc<str>> = self.played_keys().map(|(p, k)| Menu::line(&[&p.key, &k.size().to_string(), &self.days_ago(p.at)]).into()).collect();
        let at = self.played_keys().position(|(p, _)| p.key == now);
        let none = names.is_empty();
        if at.is_none() {
            names.insert(0, "–".into());
        }
        let help = if none { self.t("key-played-none") } else { String::new() };
        Entry { off: none, ..Entry::new(self.id("key-played"), &self.t("key-played"), &help, Value::Choice { names, at: at.unwrap_or(0) }) }
    }

    /// Which of them that is. (`now`: as there.)
    fn played_at(&self, n: usize, now: &str) -> Option<MapKey> {
        let there = self.played_keys().any(|(p, _)| p.key == now);
        self.played_keys().nth(if there { n } else { n.checked_sub(1)? }).map(|p| p.1)
    }

    fn with_played(&self, mut p: Page, now: &str) -> Page {
        let items = self.played_items(now);
        if !items.items.is_empty() {
            return p.with("recent", Body::Items(items));
        }
        p.aside.push(Item { help: self.t("key-played-none").into(), ..Item::new(self.id("played"), &self.t("key-played")) });
        p
    }

    fn played_items(&self, now: &str) -> Items {
        let one = |p: &Played| -> Option<Item> {
            let key: MapKey = p.key.parse().ok().filter(|k| game_of(k) == GameId::S4)?;
            let cells = [key.size().to_string(), key.players().to_string(), self.days_ago(p.at)];
            let i = Item::new(self.id(&format!("played:{}", p.key)), &p.key);
            Some(Item { pic: self.pic(Picture::Map(key.path())), map: true, note: cells.join(" · ").into(), cells: cells.map(Into::into).into(), ..i })
        };
        let items: Vec<Item> = self.world.memory.random.played.iter().filter_map(one).collect();
        let chosen = items.iter().position(|i| &*i.name == now);
        let head = |name: &str, key: &str| Head { id: self.id(name), name: self.t(key).into(), wide: 90.0, sorts: false, falls: false };
        let titles = [head("played", "key-played"), head("played-size", "filter-size"), head("played-players", "key-players"), head("played-at", "key-played-at")];
        Items { chosen, titles: titles.into(), ..Items::new("played-all", items) }
    }

    /// Our own generator with the same settings at the same places.
    pub(crate) fn our_random_of_four(&self) -> Page {
        let (g, k, w) = (&self.at.generator, &self.at.keyed, &self.world.generator);
        let mut p = Page::new("generator", "generator", &self.t("random-maps")).code(self.id("seed"));
        if let Some(tabs) = self.map_folders(true) {
            p = p.with("folders", tabs);
        }
        let ours = self.is_drawn();
        let seed = Value::Text { text: g.recipe.seed.as_str().into(), hint: self.t("seed-hint").into(), most: 24 };
        let seed = Entry::new(self.id("seed"), &self.t("seed"), &self.t("seed-help"), seed);
        let mut entries = if ours { vec![seed.clone(), self.preview_line(), self.generator_line(1)] } else { vec![self.generator_line(1)] };
        entries.extend(OURS.iter().filter_map(|(id, name)| self.our_choice(id, name)));
        entries.extend([self.goods_wished()]);
        entries.extend(self.wished("goal", k.wish.goal));
        entries.extend(self.our_choice("players", "players"));
        entries.extend(self.wished("peace_time", k.wish.peace_time));
        if ours {
            entries.push(self.played_line(""));
        } else {
            entries.extend([seed, self.preview_line()]);
        }
        let mut lines: Vec<String> = self.state(&w.state, "generating").into_iter().collect();
        lines.extend(w.notes.iter().cloned());
        let pic = (w.picture > 0 && !k.wish.covered).then(|| self.pic(Picture::Generated(w.picture))).flatten();
        let mut act = vec![self.main("take", if ours { "maps-take" } else { "generator-take" }, Some(Sign::Check))];
        act.extend(self.maps_beside(&g.seen));
        let name = self.tw("map-generated", &[("seed", &g.recipe.seed)]);
        let copy = Item { help: self.t("copy-text-help").into(), note: name.into(), ..self.small("copy", "preset-share", None) };
        p = p
            .with("main", Body::Options(entries.into()))
            .with("story", Body::Story { title: self.our_mode().unwrap_or_default().into(), text: plain(&lines.join("\n")).into(), pic })
            .with("act", Body::Items(Items::new("generator-act", act)))
            .with("more", self.taken_along("generator-more", copy, &Clip::Recipe(Some(Box::new(g.recipe.clone())))));
        if ours { p } else { self.with_played(p, "") }.first("take")
    }

    /// As [`mode`]: the ores of our generator are a number, and it is the next of the few that stand on the page.
    fn our_mode(&self) -> Option<String> {
        let Setting::Number(now) = self.setting(self.dial("richness")?) else { return None };
        let ores = ORES.iter().enumerate().min_by_key(|(_, v)| (*v - now).abs())?.0;
        mode(ores, usize::from(self.at.keyed.wish.goods).checked_sub(1)?)
    }

    /// A setting of our generator as one of a few, for those that are numbers: which, and what each of them is.
    fn few_of(&self, id: &str) -> Vec<(i32, String)> {
        let within = |all: Vec<(i32, String)>| match self.dial(id).map(|d| &d.kind) {
            Some(DialKind::Amount { from, to, .. }) => all.into_iter().filter(|(v, _)| (from..=to).contains(&v)).collect(),
            _ => Vec::new(),
        };
        within(match id {
            "size" => super::key::sizes().into_iter().map(|s| (s.into(), self.size(s.into(), s.into()))).collect(),
            // (people think of the land, not of the water)
            "water" => (1..=9).map(|n| (100 - 10 * n, format!("{} %", 10 * n))).collect(),
            "richness" => ORES.iter().enumerate().map(|(n, v)| (*v, self.t(&format!("key-minerals-{n}")))).collect(),
            _ => (1..=8).map(|n| (n, n.to_string())).collect(),
        })
    }

    fn our_choice(&self, id: &str, name: &str) -> Option<Entry> {
        let d = self.dial(id)?;
        let e = self.dial_entry(d);
        let named = |value: Value| Entry { name: self.t(&format!("key-{name}")).into(), changed: false, undo: None, value, ..e.clone() };
        let Setting::Number(now) = self.setting(d) else { return Some(named(e.value.clone())) };
        let few = self.few_of(id);
        let at = few.iter().enumerate().min_by_key(|(_, (v, _))| (v - now).abs())?.0;
        Some(named(Value::Choice { names: few.into_iter().map(|f| f.1.into()).collect(), at }))
    }

    /// `false`: see [`Menu::on_generator`].
    pub(crate) fn on_our_random_of_four(&mut self, ui: &mut Ui, e: &Event, name: &str) -> bool {
        match (&e.what, name) {
            (What::Choose(0), "key-generator") => {
                self.key_for(GameId::S4);
                self.start_key();
                self.open(ui, "map-key");
            }
            (What::Choose(n), _) if name.strip_prefix("dial:").is_some_and(|id| !self.few_of(id).is_empty()) => {
                if let Some((v, _)) = self.few_of(&name[5..]).get(*n) {
                    self.set_dial(&name[5..], Setting::Number(*v));
                }
            }
            (What::Press, _) if name.starts_with("played:") => {
                if let Ok(key) = name[7..].parse() {
                    self.take_key(key);
                    self.open(ui, "map-key");
                }
            }
            (What::Choose(n), "key-played") => {
                if let Some(key) = self.played_at(*n, "") {
                    self.take_key(key);
                    self.open(ui, "map-key");
                }
            }
            (What::Press, "paste") => self.out(Out::Paste),
            (What::Press, "reseed") if self.at.generator.seen.goes_on() => {
                let now = self.at.generator.recipe.clone();
                if let Some(r) = self.at.generator.seen.on(&now, |_| true) {
                    self.at.generator.recipe = r;
                    self.generate();
                }
            }
            (What::Press, "take") => {
                self.at.free.wished = Some((None, self.at.keyed.wish.clone()));
                return false;
            }
            _ => return self.on_wish(e, name),
        }
        true
    }

    /// `false`: it is about the key itself, see [`Menu::on_map_key`].
    pub(crate) fn on_random_of_four(&mut self, ui: &mut Ui, e: &Event, name: &str, key: Key) -> bool {
        match (&e.what, name) {
            (What::Choose(1), "key-generator") => {
                self.at.generator.for_editor = false;
                self.open(ui, "generator");
                self.generator_for(GameId::S4);
                self.set_dial("richness", Setting::Number(ORES[2]));
            }
            (What::Press, _) if name.starts_with("played:") => {
                if let Ok(key) = name[7..].parse() {
                    self.take_key(key);
                }
            }
            (What::Choose(n), "key-played") => {
                if let Some(key) = self.played_at(*n, &MapKey::from(key).to_string()) {
                    self.take_key(key);
                }
            }
            (What::Press, "reseed") if self.at.keyed.seen.goes_on() => {
                if let Some(next) = self.at.keyed.seen.on(&key.into(), |_| true) {
                    self.show_key(next);
                }
            }
            (What::Press, "take") if self.at.keyed.wrong.is_none() => {
                self.at.free.wished = Some((Some(MapKey::from(key).path()), self.at.keyed.wish.clone()));
                return false;
            }
            _ => return self.on_wish(e, name),
        }
        true
    }

    /// What the key of a map says nothing of.
    fn on_wish(&mut self, e: &Event, name: &str) -> bool {
        match (&e.what, name) {
            (What::Choose(_), "key-generator") => {}
            (What::Choose(n), "key-goods") => self.at.keyed.wish.goods = GOODS[(*n).min(GOODS.len() - 1)],
            (What::Choose(_), "key-goal" | "key-peace_time") => {
                let o = self.world.options.iter().find(|o| o.key == name[4..]);
                let v = o.and_then(|o| self.new_value_in(o, &e.what, tag(GameId::S4)).map(|v| o.in_game(v, tag(GameId::S4))));
                let wish = &mut self.at.keyed.wish;
                let to = if name == "key-goal" { &mut wish.goal } else { &mut wish.peace_time };
                *to = v.unwrap_or(*to);
            }
            (What::Switch(on), "key-preview") => self.at.keyed.wish.covered = !*on,
            _ => return false,
        }
        true
    }

    /// What people call a match on a random map of Settlers IV. It is chosen with the map, not here.
    pub(crate) fn mode_of_match(&self, s: &Setup) -> Option<String> {
        let Some(MapKey::S4(key)) = self.key_of(s).filter(|_| self.is_page_of_four()) else { return None };
        mode(ores_of(&key), usize::from(s.goods).checked_sub(1)?)
    }

    /// Its map is there: the match begins as it was arranged on the page of random maps.
    pub(crate) fn grant_wish(&mut self) {
        let Some((path, wish)) = self.at.free.wished.take() else { return };
        let on = &self.at.free.on;
        let there = if path.is_some() { on.path == path } else { on.recipe.is_some() };
        if !there {
            return;
        }
        self.at.free.goods.chosen = true;
        self.at.free.peace = super::free::Peace::Chosen;
        self.change(|s| {
            s.goods = wish.goods;
            let mut all = std::mem::take(&mut s.options);
            for (key, v) in [("peace_time", wish.peace_time), ("goal", wish.goal)] {
                all.retain(|o| o.0 != key);
                all.push((key.into(), v));
            }
            s.set_options(all);
        });
        if wish.covered {
            self.at.free.shown = None;
        }
    }

    pub(crate) fn usual_of_four(&self) -> Key {
        // (large maps are too much for some devices)
        if self.world.generator.modest { Key { size: 512, players: 4, ..USUAL } } else { USUAL }
    }
}
