// SPDX-License-Identifier: GPL-3.0-or-later

//! Which key and button does what: the page for it. `wusel-input` knows the
//! actions; what the player changed is a file of its own, once for all pages
//! and for each game's matches.

use super::Home;
use crate::{options, tr};
use std::path::PathBuf;
use std::sync::Mutex;
use wusel_input::action::{Action, ActionInfo, Actions, Context};
use wusel_input::bindings::{Bindings, Heard, Listener, Slot};
use wusel_input::controls::Controls;
use wusel_input::defaults::{Game, PadStyle, Profile};
use wusel_input::icon;
use wusel_input::key::Labels;
use wusel_input::kind::PadKind;
use wusel_input::seat::MAX_SEATS;
use wusel_match::{GameId, files};
use wusel_menu::world::Control;

/// Where pages listen to keys.
const PAGES: [Context; 3] = [Context::Global, Context::Menu, Context::Text];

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
}

impl Set {
    fn pages(changes: &Controls) -> Self {
        let actions = Actions::new();
        let lines = actions.list().iter().filter(|i| PAGES.contains(&i.context)).cloned().collect();
        Self { tag: "all", group: "keys-pages", bindings: of_pages(changes), actions, lines }
    }

    fn s2(changes: &Controls) -> Self {
        let mut keys = wusel_play_s2::keys::Keys::default();
        keys.changes = changes.clone();
        let on = |key: &str| options::value(key) != 0;
        let pad = if on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse };
        let bindings = keys.bindings(pad, on("quick_orders"), false);
        let lines = keys.actions.list().iter().filter(|i| i.context == Context::Match && keys.has(i.action)).cloned().collect();
        Self { tag: "s2", group: "keys-s2", bindings, actions: keys.actions, lines }
    }

    fn s3(changes: &Controls) -> Self {
        use wusel_play_s3::options::PadStyle;
        let mut keys = wusel_play_s3::keys::Keys::default();
        keys.changes = changes.clone();
        let on = |key: &str| options::value(key) != 0;
        let pad = if on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse };
        let bindings = keys.bindings(pad, on("more_keys"), false);
        let lines = keys.actions.list().iter().filter(|i| i.context == Context::Match && keys.has(i.action)).cloned().collect();
        Self { tag: "s3", group: "keys-s3", bindings, actions: keys.actions, lines }
    }

    fn s4(changes: &Controls) -> Self {
        let keys = crate::keys::Keys::new(crate::keys::Rules::now(true), changes);
        let here = |i: &&ActionInfo| i.context == Context::Match && keys.has(i.action);
        let lines = keys.actions.list().iter().filter(here).cloned().collect();
        Self { tag: "s4", group: "keys-s4", bindings: keys.bindings, actions: keys.actions, lines }
    }

    fn wl(changes: &Controls) -> Self {
        let mut keys = wusel_play_wl::keys::Keys::default();
        keys.changes = changes.clone();
        let on = |key: &str| options::value(key) != 0;
        let pad = if on("pad_strategy") { PadStyle::Strategy } else { PadStyle::Mouse };
        let bindings = keys.bindings(pad, on("quick_orders"), false);
        let lines = keys.actions.list().iter().filter(|i| i.context == Context::Match && keys.has(i.action)).cloned().collect();
        Self { tag: "wl", group: "keys-wl", bindings, actions: keys.actions, lines }
    }

    /// Its heading; there are many buildings, and they have one of their own.
    fn group(&self, info: &ActionInfo) -> &'static str {
        match info.group {
            "s3-place" => "keys-s3-place",
            "s4-place" => "keys-s4-place",
            _ => self.group,
        }
    }

    /// The key of an action in words.
    fn label(&self, id: &str) -> Option<String> {
        let info = self.actions.list().iter().find(|i| i.id.rsplit('.').next() == Some(id))?;
        let all = self.bindings.chords(info.context, info.action);
        let key = all.iter().find(|c| Slot::of(c) == Slot::KeysAndMouse)?;
        Some(key.label(&Labels::default(), PadKind::default()))
    }

    fn control(&self, info: &ActionInfo, titles: &Titles, labels: &Labels, pad: PadKind) -> Control {
        let all = self.bindings.chords(info.context, info.action);
        let of = |slot| all.iter().filter(|c| Slot::of(c) == slot).map(|c| icon::icons(c, labels, &|_| None)).collect();
        let mut others: Vec<String> = Vec::new();
        for c in all.iter().flat_map(|c| self.bindings.clashes(info.context, info.action, *c, labels)) {
            // (a page's keys do not count in a match, and the other way round)
            let Some(other) = self.actions.get(c.other.0, c.other.1).filter(|o| self.lines.contains(o)) else { continue };
            let text = format!("{}: {}", c.chord.label(labels, pad), name(other, titles));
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
            only_pad: self.tag == "s4" && crate::keys::only_pad(info.action),
            changed: self.bindings.is_changed(info.context, info.action),
            clash: (!others.is_empty()).then(|| others.join(", ")),
        }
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

/// Texts of options with the names of keys in them.
pub(super) fn speaks_of_keys(key: &str) -> bool {
    ["opt-fullscreen-key-desc", "opt-look-switch-desc", "opt-match-settings-desc", "opt-chains-button-desc"].contains(&key)
}

/// The names of these keys as they are set now.
pub(super) fn labels() -> Vec<(&'static str, String)> {
    static KNOWN: Mutex<Option<(u32, Vec<(&'static str, String)>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let now = options::version();
    if let Some((_, all)) = known.as_ref().filter(|k| k.0 == now) {
        return all.clone();
    }
    let changes = read();
    let (s2, s3, s4) = (Set::s2(&changes), Set::s3(&changes), Set::s4(&changes));
    // (while the option is off, the key it would have)
    let all = [
        ("full", &s4, "fullscreen", "F11"),
        ("look", &s2, "switch_look", "F7"),
        ("lookiv", &s4, "switch_look", "Shift+F7"),
        ("clock", &s4, "s4_clock", "F7"),
        ("settings", &s4, "s4_settings", "Shift+F12"),
        ("chains", &s4, "chains", "Shift+F1"),
        ("settingsiii", &s3, "s3_settings", "F11"),
    ];
    let all: Vec<_> = all.map(|(name, set, id, usual)| (name, set.label(id).unwrap_or_else(|| usual.into()))).into();
    *known = Some((now, all.clone()));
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
        self.sets = vec![Set::pages(&self.changes)];
        if files::folder(GameId::S2).is_some() {
            self.sets.push(Set::s2(&self.changes));
        }
        let (three, four) = (files::folder(GameId::S3), files::folder(GameId::S4));
        if three.is_some() {
            self.sets.push(Set::s3(&self.changes));
        }
        if four.is_some() {
            self.sets.push(Set::s4(&self.changes));
        }
        self.titles.get_or_insert_with(|| {
            let mut titles = four.as_deref().map(crate::ui::tables::titles).unwrap_or_default();
            titles.extend(three.as_deref().map(crate::table::s3::titles).unwrap_or_default());
            titles
        });
        if files::folder(GameId::Wl).is_some() {
            self.sets.push(Set::wl(&self.changes));
        }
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
        self.changes.store(&set.bindings, &set.actions);
        self.gather();
        let path = file();
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        std::fs::write(&new, self.changes.text())?;
        std::fs::rename(new, path)?;
        // (a match may be running behind the pages)
        crate::options::changed();
        Ok(())
    }
}

impl Home {
    /// The list for the page, made when somebody comes to it.
    pub(super) fn look_keys(&mut self) -> bool {
        if self.menu.page() != "controls" {
            self.keys.old = true;
            return false;
        }
        if !std::mem::take(&mut self.keys.old) {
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
        self.menu.world.controls =
            self.keys.sets.iter().flat_map(|s| s.lines.iter().map(move |i| s.control(i, titles, labels, pad))).collect();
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
    use wusel_input::chord::Chord;

    fn keys() -> Keys {
        let changes = Controls::default();
        let sets = vec![Set::pages(&changes), Set::s2(&changes), Set::s3(&changes), Set::s4(&changes), Set::wl(&changes)];
        Keys { changes, sets, titles: None, waiting: None, old: false }
    }

    fn chord(s: &str) -> Chord {
        Chord::parse(s).unwrap()
    }

    #[test]
    fn a_new_key_counts_in_the_match_too() {
        let mut k = keys();
        let line = k.find("s2:match.pause").expect("the pause");
        assert!(k.give(line, Slot::KeysAndMouse, Some(chord("KeyU"))));
        let set = &k.sets[1];
        k.changes.store(&set.bindings, &set.actions);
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
        k.changes.store(&k.sets[s].bindings, &k.sets[s].actions);
        let read = Controls::parse(&k.changes.text());
        let keys = crate::keys::Keys::new(crate::keys::Rules::default(), &read);
        let now = |a| keys.bindings.chords(Context::Match, a).to_vec();
        assert_eq!(now(Action::Pause), [chord("KeyV")]);
        assert_eq!(now(Action::Order), [chord("MouseMiddle"), chord("PadEast"), chord("PadLeftTrigger")]);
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
        for set in &keys().sets {
            let mut names = std::collections::BTreeSet::new();
            for i in &set.lines {
                let c = set.control(i, &Titles::new(), &Labels::default(), PadKind::Xbox);
                assert!(c.clash.is_none() && !c.changed, "{}: {:?}", c.id, c.clash);
                assert!(names.insert((i.context, c.name.clone())), "{}: {} twice", c.id, c.name);
            }
        }
    }
}
