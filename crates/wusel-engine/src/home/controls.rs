// SPDX-License-Identifier: GPL-3.0-or-later

//! Which key and button does what: the page for it. `wusel-input` knows the
//! actions; what the player changed is a file of its own, once for all pages
//! and for each game's matches.

use super::{Home, hotkeys};
use crate::keys::Own;
use crate::{options, tr};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wusel_input::action::{Action, ActionInfo, Actions, Context};
use wusel_input::alike::{self, Layout};
use wusel_input::bindings::{Bindings, Clash, Heard, Listener, Slot, overlaps};
use wusel_input::chord::Chord;
use wusel_input::controls::{Controls, Whose};
use wusel_input::defaults::{Game, PadStyle, Profile};
use wusel_input::icon;
use wusel_input::key::{Labels, Mods};
use wusel_input::kind::PadKind;
use wusel_input::seat::MAX_SEATS;
use wusel_match::{GameId, files};
use wusel_menu::world::Control;

/// Where pages listen to keys.
const PAGES: [Context; 3] = [Context::Global, Context::Menu, Context::Text];
/// The bar of the time and what belongs to it is the same in all games.
const PAST: [Context; 2] = [Context::Past, Context::Lab];

/// Games with matches of their own.
const GAMES: [GameId; 4] = [GameId::S2, GameId::S3, GameId::S4, GameId::Wl];

/// Without these nobody comes back here to change it again.
const NEEDED: [Action; 6] = [Action::Up, Action::Down, Action::Left, Action::Right, Action::Confirm, Action::Back];

pub fn file() -> PathBuf {
    crate::paths::user_dir().join("controls.txt")
}

/// What the player changed.
pub fn read() -> Controls {
    Controls::parse(&crate::paths::text_of(&file()))
}

/// The keys of all pages outside a match.
pub(super) fn of_pages(changes: &Controls) -> Bindings {
    changes.bindings(Profile::new(Game::S4), &Actions::new())
}

/// Keys that count at the same time.
struct Set {
    tag: &'static str,
    /// Its heading, a key of the texts.
    group: &'static str,
    actions: Actions,
    bindings: Bindings,
    lines: Vec<ActionInfo>,
    /// Lines that every game with them has together with others, by their names here
    /// ([`alike`]).
    common: BTreeSet<String>,
}

/// Which set is for all games' matches at once.
const ONE: &str = "one";

/// How a controller works in a match.
fn pad_style() -> PadStyle {
    if options::on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse }
}

impl Set {
    fn new(tag: &'static str, group: &'static str, actions: Actions, bindings: Bindings, has: impl Fn(&ActionInfo) -> bool) -> Self {
        let lines = actions.list().iter().filter(|i| has(i)).cloned().collect();
        Self { tag, group, actions, bindings, lines, common: BTreeSet::new() }
    }

    fn pages(changes: &Controls) -> Self {
        Self::new("all", "keys-pages", Actions::new(), of_pages(changes), |i| PAGES.contains(&i.context) || PAST.contains(&i.context))
    }

    fn s2(changes: &Controls, layout: Layout) -> Self {
        let keys = wusel_play_s2::keys::Keys::new(layout, changes.clone());
        let bindings = keys.bindings(pad_style(), options::on("quick_orders"), false);
        Self::new("s2", "keys-s2", keys.actions.clone(), bindings, |i| i.context == Context::Match && keys.has(i.action))
    }

    fn s3(changes: &Controls, layout: Layout) -> Self {
        let keys = wusel_play_s3::keys::Keys::new(layout, changes.clone());
        let bindings = keys.bindings(pad_style(), options::on("more_keys"), false);
        Self::new("s3", "keys-s3", keys.actions.clone(), bindings, |i| i.context == Context::Match && keys.has(i.action))
    }

    fn s4(changes: &Controls, layout: Layout) -> Self {
        let Layout { same, wasd } = layout;
        let keys = crate::keys::Keys::new(crate::keys::Rules { same, wasd, ..crate::keys::Rules::now(options::on("game_speed") || options::on("host_speed")) }, changes);
        let has = |i: &ActionInfo| i.context == Context::Match && keys.has(i.action);
        Self::new("s4", "keys-s4", keys.actions.clone(), keys.bindings.clone(), has)
    }

    fn wl(changes: &Controls, layout: Layout) -> Self {
        let keys = wusel_play_wl::keys::Keys::new(layout, changes.clone());
        let bindings = keys.bindings(pad_style(), options::on("quick_orders"), false);
        Self::new("wl", "keys-wl", keys.actions.clone(), bindings, |i| i.context == Context::Match && keys.has(i.action))
    }

    /// Those of the matches of these games.
    fn of_games(changes: &Controls, layout: Layout, games: &[GameId]) -> Vec<Self> {
        let set = |g: &GameId| match g {
            GameId::S1 | GameId::S2 => Self::s2(changes, layout),
            GameId::S3 => Self::s3(changes, layout),
            GameId::S4 => Self::s4(changes, layout),
            GameId::Wl => Self::wl(changes, layout),
        };
        games.iter().map(set).collect()
    }

    /// What more than one of these games can do, once for all of them; the games then know
    /// which of their lines that are. Nothing if each has its own keys.
    fn one(changes: &Controls, layout: Layout, games: &mut [Set]) -> Option<Self> {
        if !layout.same {
            return None;
        }
        let in_games = |f: &alike::Function, games: &[Set]| games.iter().filter(|s| s.lines.iter().any(|i| f.is(&i.id))).count() > 1;
        let shared: Vec<&alike::Function> = alike::TABLE.iter().filter(|f| in_games(f, games)).collect();
        for s in games.iter_mut() {
            s.common = s.lines.iter().filter(|i| shared.iter().any(|f| f.is(&i.id))).map(|i| i.id.clone()).collect();
            // (what it shares comes last, in the order that the lines for all games have)
            s.lines.sort_by_key(|i| shared.iter().position(|f| f.is(&i.id)).map_or(0, |n| n + 1));
        }
        let profile = Profile { pad: pad_style(), ..Profile::new(Game::S4) };
        let (actions, bindings) = alike::functions(profile, layout, changes);
        let mut one = Self::new(ONE, "keys-one", actions, bindings, |_| false);
        // (in the order of the table)
        one.lines = shared.iter().filter_map(|f| one.actions.list().iter().find(|i| i.id == f.id).cloned()).collect();
        (!one.lines.is_empty()).then_some(one)
    }

    /// Keys from elsewhere in place of those that these lines have; what else had them does
    /// without. So many lines have got theirs.
    fn take_over(&mut self, found: &hotkeys::Found, labels: &Labels) -> usize {
        let known = |id: &str| self.lines.iter().find(|i| i.id == id).map(|i| (i.context, i.action));
        let new: Vec<_> = found.keys.iter().filter_map(|(id, chords)| Some((known(id)?, chords))).collect();
        for ((context, action), _) in &new {
            // (the mouse and controllers are not in such a file)
            let others = |c: &Chord| c.input.is_mouse() || Slot::of(c) == Slot::Pad;
            let rest: Vec<Chord> = self.bindings.chords(*context, *action).iter().copied().filter(others).collect();
            self.bindings.set(*context, *action, &rest);
        }
        for ((context, action), chords) in &new {
            for chord in *chords {
                for hit in self.bindings.clashes(*context, *action, *chord, labels) {
                    // (one key can stand for the houses of several tribes)
                    if hit.clash == Clash::Same && !new.iter().any(|n| n.0 == hit.other) {
                        let (context, action) = hit.other;
                        let mut kept = self.bindings.chords(context, action).to_vec();
                        kept.retain(|c| !overlaps(c, chord, labels));
                        self.bindings.set(context, action, &kept);
                    }
                }
                self.bindings.add(*context, *action, *chord);
            }
        }
        new.len()
    }

    /// All keys of Settlers II in words, if they are not those of the original.
    fn in_words(&self) -> Option<String> {
        let original = wusel_play_s2::keys::Keys::default().bindings(PadStyle::Mouse, false, false);
        let keys = |b: &Bindings, i: &ActionInfo| {
            b.chords(i.context, i.action).iter().copied().filter(|c| Slot::of(c) == Slot::KeysAndMouse).collect::<Vec<_>>()
        };
        if self.lines.iter().all(|i| keys(&self.bindings, i) == keys(&original, i)) {
            return None;
        }
        let mut text = String::new();
        for i in &self.lines {
            let all: Vec<String> = keys(&self.bindings, i).iter().map(|c| written(c, &Labels::default(), PadKind::default())).collect();
            if !all.is_empty() {
                text += &format!("{}: {}\n", name(i, &Titles::new()), all.join(", "));
            }
        }
        Some(text)
    }

    /// The game in short, the same in every language.
    fn game(&self) -> &'static str {
        match self.tag {
            "s2" => "I, II",
            "s3" => "III",
            "s4" => "IV",
            _ => "Widelands",
        }
    }

    /// The line of a game for something that more games have.
    fn line(&self, f: &alike::Function) -> Option<&ActionInfo> {
        self.lines.iter().find(|i| f.is(&i.id))
    }

    /// Its heading; there are many buildings, and they have one of their own.
    fn group(&self, info: &ActionInfo) -> &'static str {
        match info.group {
            "s3-place" => "keys-s3-place",
            "s4-place" => "keys-s4-place",
            _ if PAST.contains(&info.context) => "keys-past",
            _ => self.group,
        }
    }

    /// The key of something in words.
    fn label(&self, id: &str) -> Option<String> {
        let is = |i: &&ActionInfo| i.id == id || alike::of(id).is_some_and(|f| f.is(&i.id));
        let info = self.actions.list().iter().find(is)?;
        let all = self.bindings.chords(info.context, info.action);
        let key = all.iter().find(|c| Slot::of(c) == Slot::KeysAndMouse)?;
        Some(written(key, &Labels::default(), PadKind::default()))
    }

    fn control(&self, info: &ActionInfo, titles: &Titles, labels: &Labels, pad: PadKind) -> Control {
        let all = self.bindings.chords(info.context, info.action);
        let of = |slot| all.iter().filter(|c| Slot::of(c) == slot).map(|c| icon::icons(c, labels, &|_| None)).collect();
        let words = |slot| all.iter().filter(|c| Slot::of(c) == slot).map(|c| written(c, labels, pad)).collect::<Vec<_>>().join(", ");
        let mut others: Vec<String> = Vec::new();
        for c in all.iter().flat_map(|c| self.bindings.clashes(info.context, info.action, *c, labels)) {
            // (a page's keys do not count in a match, and the other way round)
            let Some(other) = self.actions.get(c.other.0, c.other.1).filter(|o| self.lines.contains(o)) else { continue };
            let text = format!("{}: {}", written(&c.chord, labels, pad), name(other, titles));
            if !others.contains(&text) {
                others.push(text);
            }
        }
        Control {
            id: format!("{}:{}", self.tag, info.id),
            group: self.group(info).into(),
            name: name(info, titles),
            keys: of(Slot::KeysAndMouse),
            buttons: of(Slot::Pad),
            words: [Slot::KeysAndMouse, Slot::Pad].map(words),
            only_pad: self.tag == "s4" && crate::keys::only_pad(info.action),
            changed: self.bindings.is_changed(info.context, info.action),
            clash: (!others.is_empty()).then(|| others.join(", ")),
            common: self.common.contains(&info.id),
            others: None,
        }
    }

    /// The line for all games that have it. Its name says which, if others are here, too.
    fn control_of_all(&self, info: &ActionInfo, games: &[Set], titles: &Titles, labels: &Labels, pad: PadKind) -> Control {
        let mut c = self.control(info, titles, labels, pad);
        let Some(f) = alike::of(&info.id) else { return c };
        let with: Vec<(&Set, &ActionInfo)> = games.iter().filter_map(|s| Some((s, s.line(f)?))).collect();
        fn list<'a>(games: impl Iterator<Item = &'a Set>) -> String {
            games.map(Set::game).collect::<Vec<_>>().join(",\u{a0}")
        }
        c.name = match with.first() {
            // (each game has a name of its own for it)
            _ if f.id == "match.help" => tr!("keys-help"),
            Some((_, i)) => name(i, titles),
            None => c.name,
        };
        if with.len() < games.len() {
            c.name = format!("{} ({})", c.name, list(with.iter().map(|w| w.0)));
        }
        let own = list(with.iter().filter(|(s, i)| s.bindings.is_changed(i.context, i.action)).map(|w| w.0));
        c.others = (!own.is_empty()).then_some(own);
        // (what no game has together may have the same key)
        let clash = |(s, i): &(&Set, &ActionInfo)| Some(format!("{} ({})", s.control(i, titles, labels, pad).clash?, s.game()));
        c.clash = with.iter().find_map(clash);
        c
    }
}

/// What Settlers III and IV call their buildings, by the names in their files.
type Titles = std::collections::HashMap<String, String>;

fn name(info: &ActionInfo, titles: &Titles) -> String {
    if let Some((_, house)) = info.id.split_once("s4_place_") {
        return titles.get(&format!("BUILDING_{}", house.to_uppercase())).unwrap_or(&info.label).clone();
    }
    if let Some((_, house)) = info.id.split_once("s3_place_") {
        return titles.get(&format!("S3_{house}")).unwrap_or(&info.label).clone();
    }
    let key = info.text_key();
    if tr::has(&key) { tr::text(&key) } else { info.label.clone() }
}

/// The name of a key that types nothing in the player's language.
fn said(name: &str) -> Option<String> {
    let mut key = String::from("key");
    for ch in name.chars() {
        if ch.is_ascii_uppercase() {
            key.push('-');
        }
        key.push(ch.to_ascii_lowercase());
    }
    tr::has(&key).then(|| tr::text(&key))
}

/// A key as it is called in the player's language.
fn written(c: &Chord, labels: &Labels, pad: PadKind) -> String {
    c.words(labels, pad, &said)
}

/// What a match of Settlers IV shows while `mods` are held: their names, and what goes with them,
/// each with what it does. The numbers of the groups are one line.
pub(crate) fn beside_held(keys: &crate::keys::Keys, mods: Mods, units: bool, house: bool, labels: &Labels) -> (String, Vec<[String; 2]>) {
    let found = keys.while_held(mods, units, house);
    // (the names of the buildings are in the game's files)
    let titles = match found.iter().any(|f| keys.house(f.0).is_some()) {
        true => files::folder(GameId::S4).map(|f| crate::ui::tables::titles(&f)).unwrap_or_default(),
        false => Titles::new(),
    };
    let mut rows: Vec<[String; 2]> = Vec::new();
    // each kind of group, where its line is, and its first number
    let mut groups: Vec<(bool, usize, String)> = Vec::new();
    for (action, chord) in found {
        let key = written(&Chord { mods: Mods::NONE, ..chord }, labels, PadKind::default());
        let adds = match (action, keys.own(action)) {
            (Action::MakeGroup(_), _) | (_, Some(Own::MakeGroupZero)) => Some(false),
            (_, Some(Own::AddGroup(_))) => Some(true),
            _ => None,
        };
        let Some(adds) = adds else {
            let name = keys.actions.get(Context::Match, action).map(|i| name(i, &titles));
            rows.extend(name.map(|n| [key, n]));
            continue;
        };
        match groups.iter().find(|g| g.0 == adds) {
            Some((_, line, first)) => rows[*line][0] = format!("{first} … {key}"),
            None => {
                groups.push((adds, rows.len(), key.clone()));
                rows.push([key, if adds { tr!("held-add-group") } else { tr!("held-make-group") }]);
            }
        }
    }
    let held: Vec<String> = Mods::ALL.iter().filter(|m| mods.has(m.0)).map(|m| said(m.1).unwrap_or(m.1.into())).collect();
    (format!("{} + …", held.join(" + ")), rows)
}

/// Texts of options with the names of keys in them.
pub(super) fn speaks_of_keys(key: &str) -> bool {
    const OPTIONS: [&str; 8] = [
        "opt-fullscreen-key-",
        "opt-look-switch-",
        "opt-match-settings-",
        "opt-chains-button-",
        "opt-match-statistics-",
        "opt-help-button-",
        "opt-report-button-",
        "opt-building-places-",
    ];
    OPTIONS.iter().any(|k| key.starts_with(k))
}

/// The keys of these actions as they are set now, once if all games have the same.
pub(super) fn labels() -> Vec<(&'static str, String)> {
    static KNOWN: Mutex<Option<(u32, Vec<(&'static str, String)>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let now = options::version();
    if let Some((_, all)) = known.as_ref().filter(|k| k.0 == now) {
        return all.clone();
    }
    let here = installed();
    let all = labels_of(&Set::of_games(&read(), options::keys(), if here.is_empty() { &GAMES } else { &here }));
    *known = Some((now, all.clone()));
    all
}

/// The keys of Settlers I and II for the game's own help window, one to a line; nothing as long
/// as they are those of the original, which has a text for them.
pub fn help_of_s2() -> Option<Arc<str>> {
    static KNOWN: Mutex<Option<(u32, Option<Arc<str>>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let now = options::version();
    if let Some((_, text)) = known.as_ref().filter(|k| k.0 == now) {
        return text.clone();
    }
    let text = Set::s2(&read(), options::keys()).in_words().map(Arc::from);
    *known = Some((now, text.clone()));
    text
}

fn labels_of(games: &[Set]) -> Vec<(&'static str, String)> {
    // (while the option is off, the key it would have)
    [
        ("full", "global.fullscreen", "F11"),
        ("settings", "match.settings", "Shift+F12"),
        ("chains", "match.chains", "Shift+F1"),
        ("standing", "match.standing", "Shift+F8"),
        ("help", "match.help", "F1"),
        ("report", "global.report", "Ctrl+F11"),
        ("places", "match.building_sites", "Space"),
    ]
    .map(|(name, id, usual)| {
        let mut keys: Vec<(String, Vec<&str>)> = Vec::new();
        for s in games {
            let Some(key) = s.label(id) else { continue };
            match keys.iter_mut().find(|k| k.0 == key) {
                Some(k) => k.1.push(s.game()),
                None => keys.push((key, vec![s.game()])),
            }
        }
        // (the key of the most games comes first)
        keys.sort_by_key(|k| std::cmp::Reverse(k.1.len()));
        let mut keys = keys.into_iter();
        let first = keys.next().map_or_else(|| usual.into(), |k| k.0);
        let others: Vec<String> = keys.map(|(key, games)| format!("{}: {key}", games.join(", "))).collect();
        (name, if others.is_empty() { first } else { format!("{first} ({})", others.join("; ")) })
    })
    .into()
}

/// The games whose files are here.
fn installed() -> Vec<GameId> {
    GAMES.into_iter().filter(|g| files::folder(*g).is_some()).collect()
}

/// All lines of the page.
fn controls(sets: &[Set], titles: &Titles, labels: &Labels, pad: PadKind) -> Vec<Control> {
    let games = sets.iter().position(|s| s.tag == "all").map_or(sets, |at| &sets[at + 1..]);
    let mut all = Vec::new();
    for s in sets {
        for i in &s.lines {
            all.push(if s.tag == ONE { s.control_of_all(i, games, titles, labels, pad) } else { s.control(i, titles, labels, pad) });
        }
    }
    all
}

pub(super) struct Keys {
    pub changes: Controls,
    sets: Vec<Set>,
    /// Read once somebody looks at the page.
    titles: Option<Titles>,
    /// Which line waits, and for what.
    waiting: Option<(usize, usize, Slot, usize)>,
    /// The page has been left since the list was made.
    old: bool,
}

impl Keys {
    pub fn new() -> Self {
        Self { changes: read(), sets: Vec::new(), titles: None, waiting: None, old: true }
    }

    fn gather(&mut self) {
        let layout = options::keys();
        let mut games = Set::of_games(&self.changes, layout, &installed());
        self.titles.get_or_insert_with(|| {
            let mut titles = files::folder(GameId::S4).map(|f| crate::ui::tables::titles(&f)).unwrap_or_default();
            titles.extend(files::folder(GameId::S3).map(|f| crate::table::s3::titles(&f)).unwrap_or_default());
            titles
        });
        self.sets = Set::one(&self.changes, layout, &mut games).into_iter().chain([Set::pages(&self.changes)]).chain(games).collect();
    }

    fn find(&self, id: &str) -> Option<(usize, usize)> {
        let (tag, id) = id.split_once(':')?;
        let s = self.sets.iter().position(|s| s.tag == tag)?;
        Some((s, self.sets[s].lines.iter().position(|i| i.id == id)?))
    }

    /// New keys for one line, instead of all it has of this kind. Nothing for
    /// what the pages cannot do without.
    fn give(&mut self, (s, line): (usize, usize), slot: Slot, new: Option<wusel_input::chord::Chord>) -> bool {
        let set = &mut self.sets[s];
        let info = &set.lines[line];
        if new.is_none() && info.context == Context::Menu && NEEDED.contains(&info.action) {
            return false;
        }
        let new = new.map(|c| if info.action == Action::DragMap { Listener::as_drag(c) } else { c });
        let mut all: Vec<_> = set.bindings.chords(info.context, info.action).iter().copied().filter(|c| Slot::of(c) != slot).collect();
        all.extend(new);
        set.bindings.set(info.context, info.action, &all);
        true
    }

    /// Write down what the sets say, and let every set know.
    fn keep(&mut self, s: usize) -> std::io::Result<()> {
        let set = &self.sets[s];
        self.changes.store(&set.bindings, &set.actions, if set.tag == ONE { Whose::All } else { Whose::Game });
        self.gather();
        wusel_files::replace(&file(), self.changes.text().as_bytes())?;
        // (a match may be running behind the pages)
        crate::options::changed();
        Ok(())
    }
}

impl Home {
    /// The list for the page, made when somebody comes to it.
    pub(super) fn look_keys(&mut self) -> bool {
        if !["controls", "help"].contains(&self.menu.page()) {
            self.keys.old = true;
            // (on the way there for the first time: it opens with its keys, and the first has the focus)
            if self.menu.page() != "options" || !self.menu.world.controls.is_empty() {
                return false;
            }
        } else if !std::mem::take(&mut self.keys.old) {
            return false;
        }
        self.keys.gather();
        self.show_keys();
        true
    }

    fn show_keys(&mut self) {
        let labels = self.input.devices.labels();
        let pad = self.menu.world.pad;
        let none = Titles::default();
        let titles = self.keys.titles.as_ref().unwrap_or(&none);
        self.menu.world.controls = controls(&self.keys.sets, titles, labels, pad);
        self.menu.world.other_keys = files::folder(GameId::S4).is_some_and(|f| hotkeys::is_there(&f));
    }

    fn keys_changed(&mut self, set: usize) {
        if let Err(e) = self.keys.keep(set) {
            self.error(&format!("{}: {e}", file().display()));
        }
        let bindings = of_pages(&self.keys.changes);
        for s in 0..MAX_SEATS {
            self.input.player_mut(s).bindings = bindings.clone();
        }
        self.show_keys();
        self.menu.refresh(&mut self.ui);
    }

    pub(super) fn listen(&mut self, id: &str, pad: bool) {
        let Some((set, line)) = self.keys.find(id) else { return };
        let slot = if pad { Slot::Pad } else { Slot::KeysAndMouse };
        let seat = self.ui.last_seat();
        self.keys.waiting = Some((set, line, slot, seat));
        let context = self.keys.sets[set].lines[line].context;
        self.input.listen(seat, slot, context, self.clock);
        self.menu.world.listening = Some(id.into());
        self.menu.refresh(&mut self.ui);
    }

    /// The key somebody pressed for the line that waits.
    pub(super) fn heard(&mut self, seat: usize, heard: Heard) {
        let Some((set, line, slot, _)) = self.keys.waiting.take_if(|w| w.3 == seat) else { return };
        self.menu.world.listening = None;
        let new = match heard {
            Heard::Chord(c) => Some(c),
            Heard::Clear => None,
            Heard::Nothing | Heard::Cancelled => return self.menu.refresh(&mut self.ui),
        };
        self.bind((set, line), slot, new);
    }

    fn bind(&mut self, line: (usize, usize), slot: Slot, new: Option<wusel_input::chord::Chord>) {
        if self.keys.give(line, slot, new) {
            self.keys_changed(line.0);
        } else {
            self.ui.notify(&tr!("keys-needed"), 5.0);
            self.menu.refresh(&mut self.ui);
        }
    }

    pub(super) fn unbind(&mut self, id: &str, pad: bool) {
        if let Some(line) = self.keys.find(id) {
            self.bind(line, if pad { Slot::Pad } else { Slot::KeysAndMouse }, None);
        }
    }

    /// The keys that somebody has set for Settlers IV in Settlers United.
    pub(super) fn take_keys(&mut self) {
        let Some(found) = files::folder(GameId::S4).and_then(|f| hotkeys::read(&f)) else {
            return self.error(&tr!("keys-unreadable"));
        };
        let Some(s) = self.keys.sets.iter().position(|s| s.tag == "s4") else { return };
        let labels = self.input.devices.labels().clone();
        let count = self.keys.sets[s].take_over(&found, &labels);
        self.keys_changed(s);
        let mut text = tr!("keys-taken", count = count);
        if found.left > 0 {
            text += &format!(" {}", tr!("keys-left", count = found.left));
        }
        self.ui.notify(&text, 8.0);
    }

    pub(super) fn reset_key(&mut self, id: &str) {
        let Some((s, line)) = self.keys.find(id) else { return };
        let set = &mut self.keys.sets[s];
        set.bindings.reset(set.lines[line].context, set.lines[line].action);
        self.keys_changed(s);
    }

    /// Of one group, or of all.
    pub(super) fn reset_keys(&mut self, group: Option<&str>) {
        for s in 0..self.keys.sets.len() {
            let set = &mut self.keys.sets[s];
            let here = |set: &Set, i: &ActionInfo| group.is_none_or(|g| g == set.group(i));
            let lines: Vec<_> = set.lines.iter().filter(|i| here(set, i)).map(|i| (i.context, i.action)).collect();
            if !lines.is_empty() {
                for (context, action) in lines {
                    set.bindings.reset(context, action);
                }
                self.keys_changed(s);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys_with(changes: &str, layout: Layout) -> Keys {
        let changes = Controls::parse(changes);
        let mut games = Set::of_games(&changes, layout, &GAMES);
        let one = Set::one(&changes, layout, &mut games);
        let sets = one.into_iter().chain([Set::pages(&changes)]).chain(games).collect();
        Keys { changes, sets, titles: None, waiting: None, old: false }
    }

    fn keys() -> Keys {
        keys_with("", Layout::default())
    }

    const SAME: Layout = Layout { same: true, wasd: false };

    fn list(k: &Keys) -> Vec<Control> {
        controls(&k.sets, &Titles::new(), &Labels::default(), PadKind::Xbox)
    }

    fn chord(s: &str) -> Chord {
        Chord::parse(s).unwrap()
    }

    #[test]
    fn the_numbers_of_groups_are_one_line() {
        let rules = crate::keys::Rules { more: true, ..Default::default() };
        let k = crate::keys::Keys::new(rules, &Controls::default());
        let of = |mods, units| beside_held(&k, mods, units, false, &Labels::default());
        let (title, rows) = of(Mods::CTRL, true);
        assert!(title.ends_with(" + …") && !title.starts_with(' '), "{title}");
        assert_eq!(rows.iter().filter(|r| r[0] == "1 … 0").count(), 1, "{rows:?}");
        assert!(rows.len() < 14 && rows.iter().flatten().all(|w| !w.is_empty()), "{rows:?}");
        assert_eq!(of(Mods::SHIFT, true).1.iter().filter(|r| r[0] == "1 … 0").count(), 1);
        assert!(of(Mods::CTRL, false).1.iter().all(|r| r[0] != "1 … 0"), "nobody is chosen for a group");
    }

    /// Whatever names a key in its text is told which one it is.
    #[test]
    fn texts_get_their_keys() {
        let known = labels_of(&Set::of_games(&Controls::default(), Layout::default(), &GAMES));
        let mut found = 0;
        for (language, text) in crate::tr::CATALOGS {
            for line in text.lines().filter(|l| l.starts_with("opt-")) {
                let Some((id, words)) = line.split_once(" = ") else { continue };
                if known.iter().any(|(name, _)| words.contains(&format!("{{ ${name} }}"))) {
                    assert!(speaks_of_keys(id), "{language}: {id}");
                    found += 1;
                }
            }
        }
        assert!(found > 0);
    }

    #[test]
    fn a_new_key_counts_in_the_match_too() {
        let mut k = keys();
        let line = k.find("s2:match.pause").expect("the pause");
        assert!(k.give(line, Slot::KeysAndMouse, Some(chord("KeyU"))));
        let set = &k.sets[1];
        k.changes.store(&set.bindings, &set.actions, Whose::Game);
        let read = Controls::parse(&k.changes.text());
        let mut table = wusel_play_s2::keys::Keys::default();
        table.changes = read;
        let b = table.bindings(PadStyle::Strategy, true, false);
        let now = b.chords(Context::Match, Action::Pause);
        assert!(now.contains(&chord("KeyU")) && !now.contains(&chord("Pause")), "{now:?}");
        // the controller's button stays
        assert!(now.iter().any(|c| Slot::of(c) == Slot::Pad), "{now:?}");
        // nothing else was written down
        assert_eq!(k.changes.text().lines().count(), 2, "{}", k.changes.text());
    }

    /// The same for Settlers IV, whose matches read the keys in another way.
    #[test]
    fn a_new_key_counts_in_settlers_iv() {
        let mut k = keys();
        for (id, slot, new) in [
            ("s4:match.pause", Slot::KeysAndMouse, "KeyV"),
            ("s4:match.order", Slot::KeysAndMouse, "MouseMiddle"),
            ("s4:match.s4_place_bakery", Slot::KeysAndMouse, "Ctrl+KeyB"),
            ("s4:match.game_menu", Slot::Pad, "PadLeftStick"),
        ] {
            let line = k.find(id).unwrap_or_else(|| panic!("{id}"));
            assert!(k.give(line, slot, Some(chord(new))), "{id}");
        }
        let s = k.sets.iter().position(|s| s.tag == "s4").unwrap();
        k.changes.store(&k.sets[s].bindings, &k.sets[s].actions, Whose::Game);
        let read = Controls::parse(&k.changes.text());
        let rules = crate::keys::Rules { strategy: options::on("pad_strategy"), ..Default::default() };
        let (keys, before) = (crate::keys::Keys::new(rules, &read), crate::keys::Keys::new(rules, &Controls::default()));
        let now = |a| keys.bindings.chords(Context::Match, a).to_vec();
        let buttons = |a| before.bindings.chords(Context::Match, a).iter().copied().filter(|c| Slot::of(c) == Slot::Pad).collect::<Vec<_>>();
        assert_eq!(now(Action::Pause), [vec![chord("KeyV")], buttons(Action::Pause)].concat());
        assert_eq!(now(Action::Order), [vec![chord("MouseMiddle")], buttons(Action::Order)].concat());
        assert_eq!(now(Action::GameMenu), [chord("Escape"), chord("BrowserBack"), chord("PadLeftStick")]);
        assert_eq!(k.changes.text().lines().count(), 5, "{}", k.changes.text());
    }

    #[test]
    fn nobody_locks_themselves_out() {
        let mut k = keys();
        let line = k.find("all:menu.confirm").unwrap();
        assert!(!k.give(line, Slot::Pad, None));
        assert!(k.give(line, Slot::Pad, Some(chord("PadNorth"))));
        let line = k.find("all:menu.details").unwrap();
        assert!(k.give(line, Slot::Pad, None));
    }

    #[test]
    fn every_line_has_a_name_of_its_own_and_no_clash() {
        for (same, wasd) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut names = BTreeSet::new();
            for c in list(&keys_with("", Layout { same, wasd })) {
                assert!(c.clash.is_none() && !c.changed && c.others.is_none(), "{}: {:?} {:?}", c.id, c.clash, c.others);
                assert!(names.insert((c.id.clone(), c.group.clone())), "{} twice", c.id);
                // (the pages have one name for the same thing in two places)
                let place = c.id.rsplit_once('.').map_or(String::new(), |i| i.0.to_owned());
                assert!(names.insert((format!("{place}: {}", c.name), c.group.clone())), "{}: {} twice", c.id, c.name);
            }
        }
    }

    /// Something that all games have is one line, and a new key for it counts in all of them.
    #[test]
    fn one_line_for_all_games() {
        let mut k = keys_with("", SAME);
        assert_eq!(k.sets[0].tag, ONE);
        let line = k.find("one:match.pause").expect("the pause");
        assert!(k.give(line, Slot::KeysAndMouse, Some(chord("KeyV"))));
        k.changes.store(&k.sets[0].bindings, &k.sets[0].actions, Whose::All);
        assert_eq!(k.changes.text(), "controls = 1\nall.keys.match.pause = KeyV\n");
        let k = keys_with(&k.changes.text(), SAME);
        for s in &k.sets[2..] {
            assert_eq!(s.label("match.pause").as_deref(), Some("V"), "{}", s.tag);
        }
        let find = |k: &Keys, id: &str| list(k).into_iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id}"));
        assert!(find(&k, "one:match.pause").changed && !find(&k, "s4:match.pause").changed);
        // with the keys of the originals it does not count
        assert_eq!(keys_with(&k.changes.text(), Layout::default()).sets[1].label("match.pause").as_deref(), Some("P"));

        // one game can have another key
        let k = keys_with("all.keys.match.pause = KeyV\ns3.keys.match.pause = F2", SAME);
        let one = find(&k, "one:match.pause");
        assert_eq!((one.others.as_deref(), one.common), (Some("III"), false));
        assert!(find(&k, "s3:match.pause").changed && find(&k, "s3:match.pause").common);
        assert_eq!(k.sets[3].label("match.pause").as_deref(), Some("F2"));

        // what only some have says which
        assert!(find(&k, "one:match.wounded").name.ends_with(" (III,\u{a0}IV)"));
        // and what stands in its way somewhere, too
        let k = keys_with("all.keys.match.pause = KeyF", SAME);
        assert!(find(&k, "one:match.pause").clash.is_some_and(|c| c.ends_with("(III)")));
    }

    /// What is the same in every game has the same first key and the same button there.
    #[test]
    fn the_same_everywhere() {
        for wasd in [false, true] {
            let k = keys_with("", Layout { same: true, wasd });
            let first = |b: &Bindings, i: &ActionInfo, slot| b.chords(i.context, i.action).iter().find(|c| Slot::of(c) == slot).copied();
            for i in &k.sets[0].lines {
                let f = alike::of(&i.id).unwrap();
                // (some originals have a key for other pictures, ours has none for the others)
                if i.id == "match.switch_look" {
                    continue;
                }
                for s in &k.sets[2..] {
                    let Some(there) = s.line(f) else { continue };
                    for slot in [Slot::KeysAndMouse, Slot::Pad] {
                        assert_eq!(first(&s.bindings, there, slot), first(&k.sets[0].bindings, i, slot), "{}:{} {slot:?}", s.tag, i.id);
                    }
                }
            }
        }
    }

    /// Keys from another program's file, in a game that had others.
    #[test]
    fn keys_from_elsewhere() {
        let mut k = keys_with("", SAME);
        let s = k.sets.iter().position(|s| s.tag == "s4").unwrap();
        let list = |s: &str| Chord::parse_list(s).unwrap();
        let found = hotkeys::Found {
            keys: vec![
                ("match.pause".into(), list("'l', Pause")),
                ("match.zoom_in".into(), list("PageDown")),
                ("match.s4_place_vinyard".into(), list("','")),
                ("match.s4_place_beekeeperhut".into(), list("','")),
                ("match.nothing_here".into(), list("F2")),
            ],
            left: 0,
        };
        assert_eq!(k.sets[s].take_over(&found, &Labels::default()), 4);
        k.changes.store(&k.sets[s].bindings, &k.sets[s].actions, Whose::Game);
        let k = keys_with(&k.changes.text(), SAME);
        let now = |id: &str| {
            let i = k.sets[s].lines.iter().find(|i| i.id == id).unwrap();
            let keys = |c: &&Chord| Slot::of(c) == Slot::KeysAndMouse;
            Chord::list_text(&k.sets[s].bindings.chords(i.context, i.action).iter().filter(keys).copied().collect::<Vec<_>>())
        };
        assert_eq!(now("match.pause"), "'l', Pause");
        // the wheel stays, and what had one of these keys keeps its others
        assert_eq!(now("match.zoom_in"), "WheelUp, PageDown");
        assert_eq!(now("match.zoom_out"), "WheelDown");
        assert_eq!(now("match.last_message"), "Space");
        assert_eq!((now("match.s4_place_vinyard"), now("match.s4_place_beekeeperhut")), ("','".into(), "','".into()));
        // the other games have what they had
        assert_eq!(k.sets[0].label("match.pause").as_deref(), Some("P"));
    }

    /// The help window of Settlers II has the original's text as long as it is true.
    #[test]
    fn help_for_the_keyboard() {
        let help = |changes: &str, layout| {
            let keys = wusel_play_s2::keys::Keys::new(layout, Controls::parse(changes));
            let b = keys.bindings(PadStyle::Strategy, layout.same, false);
            Set::new("s2", "keys-s2", keys.actions.clone(), b, |i| i.context == Context::Match && keys.has(i.action)).in_words()
        };
        assert_eq!(help("", Layout::default()), None);
        assert!(help("s2.keys.match.pause = KeyV", Layout::default()).unwrap().lines().any(|l| l.ends_with(": V")));
        assert!(help("", SAME).unwrap().lines().any(|l| l.ends_with(": M")));
    }

    #[test]
    fn texts_say_a_key_once() {
        let of = |layout| labels_of(&Set::of_games(&Controls::default(), layout, &GAMES)).into_iter().map(|l| l.1).collect::<Vec<_>>();
        assert_eq!(of(SAME), ["F11", "Shift + F12", "Shift + F1", "Shift + F8", "F1", "Ctrl + F11", "Space"]);
        // (that of Widelands has another key for it)
        assert!(of(Layout::default())[0].starts_with("F11 ("), "{:?}", of(Layout::default()));
    }
}
