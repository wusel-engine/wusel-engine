//! The player's own controls as a text file.
//!
//! ```text
//! controls = 1
//! s4.keys.match.pause = KeyP, F8
//! s4.pad.match.halt = PadLeftTrigger+PadEast
//! all.keys.menu.search =
//! all.keys.match.last_place = KeyV
//! pad:045e:0b13@1f3a9c07.dead_left = 0.2
//! ```
//!
//! Only what differs from the defaults is written, so that better defaults
//! of a later version arrive. Keys and controller are separate lines: a
//! change to one leaves the other alone. Lines nobody understands here (a
//! later version, a game that is not installed) are kept as they are.
//!
//! A key of a match belongs to one game (`s4.`), or to a function of all games
//! that have it (`all.`, with the names of [`crate::alike`]); what is said about
//! one game goes before that.

use crate::{
    action::{ActionInfo, Actions, Context},
    alike,
    bindings::{Bindings, Slot},
    chord::Chord,
    defaults::{PadStyle, Profile},
    devices::PadSettings,
    kind::PadKind,
};
use std::collections::BTreeMap;

/// The first line of the file; counts up when the meaning of lines changes.
const VERSION: u32 = 1;
/// More for one action is a broken file.
const MOST: usize = 8;

/// Actions that got another name: old, new.
const RENAMES: &[(&str, &str)] = &[];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Controls {
    version: u32,
    /// By `s4.keys.match.pause`.
    changes: BTreeMap<String, Vec<Chord>>,
    /// By `DeviceInfo::key`, or a part of it for all of one model.
    pub pads: BTreeMap<String, PadSettings>,
    /// Comments and lines from elsewhere.
    kept: Vec<String>,
}

/// Whose keys are meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// Those of the profile's game.
    Game,
    /// Those of all games at once, by the names of [`crate::alike`].
    All,
}

/// What a change belongs to. Menus and the editor are the same for all
/// games; a player with the keyboard alone has keys of their own, and so
/// has a controller that is used as a mouse.
fn name(p: Profile, whose: Whose, slot: Slot, context: Context, id: &str) -> String {
    let game = match (whose, context) {
        (Whose::Game, Context::Match | Context::Replay | Context::Takeover) => p.game.id(),
        _ => "all",
    };
    let part = match (slot, p.keyboard_alone, p.pad) {
        (Slot::KeysAndMouse, false, _) => "keys",
        (Slot::KeysAndMouse, true, _) => "alone",
        (Slot::Pad, _, PadStyle::Strategy) => "pad",
        (Slot::Pad, _, PadStyle::Mouse) => "padmouse",
    };
    format!("{game}.{part}.{id}")
}

fn renamed(name: &str, renames: &[(&str, &str)]) -> String {
    let mut parts = name.splitn(3, '.');
    if let (Some(game), Some(part), Some(id)) = (parts.next(), parts.next(), parts.next())
        && let Some(r) = renames.iter().find(|r| r.0 == id)
    {
        return format!("{game}.{part}.{}", r.1);
    }
    name.to_string()
}

fn of(chords: &[Chord], slot: Slot) -> Vec<Chord> {
    chords.iter().copied().filter(|c| Slot::of(c) == slot).collect()
}

impl Controls {
    pub fn parse(text: &str) -> Controls {
        let mut c = Controls { version: VERSION, ..Controls::default() };
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if !line.is_empty() && !c.line(line, RENAMES) {
                c.kept.push(line.to_string());
            }
        }
        c
    }

    fn line(&mut self, line: &str, renames: &[(&str, &str)]) -> bool {
        let Some((key, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else { return false };
        let (key, value) = (key.trim(), value.trim());
        if key == "controls" {
            let Ok(v) = value.parse::<u32>() else { return false };
            self.version = v.max(VERSION);
            return true;
        }
        if key.starts_with("pad:") || key.starts_with("mouse:") {
            let Some((device, field)) = key.rsplit_once('.') else { return false };
            // the settings only come into being with a line that is right
            let mut s = self.pads.get(device).cloned().unwrap_or_default();
            if !set_field(&mut s, field, value) {
                return false;
            }
            self.pads.insert(device.to_string(), s);
            return true;
        }
        let known = |part: &str| matches!(part, "keys" | "alone" | "pad" | "padmouse");
        if !key.split('.').nth(1).is_some_and(known) {
            return false;
        }
        let Some(chords) = Chord::parse_list(value).filter(|c| c.len() <= MOST) else { return false };
        self.changes.insert(renamed(key, renames), chords);
        true
    }

    pub fn text(&self) -> String {
        let mut t = format!("controls = {}\n", self.version.max(VERSION));
        for line in &self.kept {
            t += &format!("{line}\n");
        }
        for (name, chords) in &self.changes {
            t += format!("{name} = {}", Chord::list_text(chords)).trim_end();
            t.push('\n');
        }
        for (device, s) in &self.pads {
            for (field, value) in fields(s) {
                t += &format!("{device}.{field} = {value}\n");
            }
        }
        t
    }

    /// The defaults of a profile with the player's changes.
    pub fn bindings(&self, profile: Profile, actions: &Actions) -> Bindings {
        let mut b = Bindings::new(profile, actions);
        self.apply(&mut b, actions);
        b
    }

    /// The player's changes, for a game that begins with keys of its own
    /// ([`Bindings::as_defaults`]).
    pub fn apply(&self, b: &mut Bindings, actions: &Actions) {
        let profile = b.profile();
        self.apply_named(b, actions, |slot, i| Some(name(profile, Whose::Game, slot, i.context, &i.id)));
    }

    /// The player's changes for all games at once, for one of them: they are what it begins
    /// with ([`Bindings::as_defaults`]).
    pub fn apply_common(&self, b: &mut Bindings, actions: &Actions) {
        let profile = b.profile();
        self.apply_named(b, actions, |slot, i| {
            let f = alike::of(&i.id).filter(|_| i.context == Context::Match)?;
            Some(name(profile, Whose::All, slot, i.context, f.id))
        });
    }

    fn apply_named(&self, b: &mut Bindings, actions: &Actions, name: impl Fn(Slot, &ActionInfo) -> Option<String>) {
        for i in actions.list() {
            let mut chords = Vec::new();
            for slot in [Slot::KeysAndMouse, Slot::Pad] {
                match name(slot, i).and_then(|n| self.changes.get(&n)) {
                    Some(c) => chords.extend(c),
                    None => chords.extend(of(b.chords(i.context, i.action), slot)),
                }
            }
            b.set(i.context, i.action, &chords);
        }
    }

    /// Remember what the player changed on the editor screen. Changes to
    /// actions that `b` does not know stay.
    pub fn store(&mut self, b: &Bindings, actions: &Actions, whose: Whose) {
        let function = |i: &&ActionInfo| i.context == Context::Match && alike::of(&i.id).is_some_and(|f| f.id == i.id);
        for i in actions.list().iter().filter(|i| whose == Whose::Game || function(i)) {
            for slot in [Slot::KeysAndMouse, Slot::Pad] {
                let name = name(b.profile(), whose, slot, i.context, &i.id);
                let now = of(b.chords(i.context, i.action), slot);
                if now == of(b.defaults(i.context, i.action), slot) {
                    self.changes.remove(&name);
                } else {
                    self.changes.insert(name, now);
                }
            }
        }
    }
}

fn number(v: f32) -> String {
    format!("{}", (v * 1000.0).round() / 1000.0)
}

/// Only what is not the default.
fn fields(s: &PadSettings) -> Vec<(&'static str, String)> {
    let d = PadSettings::default();
    let mut v = Vec::new();
    if let Some(k) = s.kind {
        v.push(("kind", k.id().to_string()));
    }
    for (name, now, default) in [
        ("dead_left", s.dead_left, d.dead_left),
        ("dead_right", s.dead_right, d.dead_right),
        ("trigger", s.trigger, d.trigger),
        ("speed", s.speed, d.speed),
    ] {
        if number(now) != number(default) {
            v.push((name, number(now)));
        }
    }
    if let Some(c) = s.confirm_right {
        v.push(("confirm_right", c.to_string()));
    }
    if s.rumble != d.rumble {
        v.push(("rumble", s.rumble.to_string()));
    }
    v
}

fn set_field(s: &mut PadSettings, field: &str, value: &str) -> bool {
    let between = |low: f32, high: f32| value.parse::<f32>().ok().filter(|v| (low..=high).contains(v));
    let put = |to: &mut f32, v: Option<f32>| v.map(|v| *to = v).is_some();
    match field {
        "kind" => PadKind::from_id(value).map(|k| s.kind = Some(k)).is_some(),
        "dead_left" => put(&mut s.dead_left, between(0.0, 0.9)),
        "dead_right" => put(&mut s.dead_right, between(0.0, 0.9)),
        "trigger" => put(&mut s.trigger, between(0.1, 0.95)),
        "speed" => put(&mut s.speed, between(0.1, 10.0)),
        "confirm_right" => value.parse().map(|v| s.confirm_right = Some(v)).is_ok(),
        "rumble" => value.parse().ok().filter(|v| *v <= 100).map(|v| s.rumble = v).is_some(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        action::{Action as A, Context as C, Use},
        defaults::{GAMES, Game},
        key::Labels,
    };

    fn chord(s: &str) -> Chord {
        Chord::parse(s).unwrap()
    }

    #[test]
    fn changes_survive_the_file() {
        let actions = Actions::new();
        let s4 = Profile::new(Game::S4);
        let mut c = Controls::parse("");
        assert_eq!(c.text(), "controls = 1\n");
        let mut b = c.bindings(s4, &actions);
        b.set(C::Match, A::Pause, &[chord("F8"), chord("PadGuide")]);
        b.add(C::Match, A::Halt, chord("Ctrl+'+'"));
        b.set(C::Menu, A::Search, &[]);
        c.store(&b, &actions, Whose::Game);
        c.pads.insert(
            "pad:045e:0b13@00ff".into(),
            PadSettings {
                kind: Some(PadKind::SwitchPro),
                dead_left: 0.2,
                confirm_right: Some(false),
                rumble: 0,
                ..PadSettings::default()
            },
        );
        let text = c.text();
        assert_eq!(
            text,
            "controls = 1\n\
             all.keys.menu.search =\n\
             all.pad.menu.search =\n\
             s4.keys.match.halt = KeyH, Ctrl+'+'\n\
             s4.keys.match.pause = F8\n\
             s4.pad.match.pause = PadGuide\n\
             pad:045e:0b13@00ff.kind = switch-pro\n\
             pad:045e:0b13@00ff.dead_left = 0.2\n\
             pad:045e:0b13@00ff.confirm_right = false\n\
             pad:045e:0b13@00ff.rumble = 0\n"
        );
        let again = Controls::parse(&text);
        assert_eq!(again, c);
        let b2 = again.bindings(s4, &actions);
        for i in actions.list() {
            assert_eq!(b2.chords(i.context, i.action), b.chords(i.context, i.action), "{}", i.id);
        }
        // menus are the same in every game, matches are not
        let s2 = again.bindings(Profile::new(Game::S2), &actions);
        assert!(s2.is_changed(C::Menu, A::Search) && !s2.is_changed(C::Match, A::Pause));
        // resetting takes the lines out again
        b.reset_all(None);
        c.store(&b, &actions, Whose::Game);
        assert!(!c.text().contains("match"));
    }

    #[test]
    fn a_change_of_keys_leaves_the_controller_alone() {
        let actions = Actions::new();
        let c = Controls::parse("s4.keys.match.select = Space");
        let of = |pad| c.bindings(Profile { pad, ..Profile::new(Game::S4) }, &actions);
        let text = |b: Bindings| Chord::list_text(b.chords(C::Match, A::Select));
        assert_eq!(text(of(PadStyle::Strategy)), "Space, PadSouth");
        assert_eq!(text(of(PadStyle::Mouse)), "Space, PadSouth, PadRightTrigger");
    }

    #[test]
    fn unknown_lines_are_kept() {
        let text = "controls = 3\n\
                    # my keys\n\
                    s9.keys.match.fly = KeyF\n\
                    s4.voice.match.pause = \"stop\"\n\
                    s4.keys.match.pause = Warp+KeyP\n\
                    pad:1:2.wobble = 7\n\
                    pad:1:2.dead_left = much\n\
                    nonsense\n\
                    s4.keys.match.build:s2:bakery = KeyB\n";
        let mut actions = Actions::new();
        let mut c = Controls::parse(text);
        let b = c.bindings(Profile::new(Game::S4), &actions);
        assert!(!b.is_changed(C::Match, A::Pause));
        c.store(&b, &actions, Whose::Game);
        let mut lines: Vec<&str> = text.lines().collect();
        let after = c.text();
        let mut now: Vec<&str> = after.lines().collect();
        lines.sort();
        now.sort();
        assert_eq!(now, lines);
        assert!(c.pads.is_empty());
        // once the game that adds it is there, the line counts
        let bakery = actions.add(C::Match, "build", "build:s2:bakery", "Build: bakery", Use::Press);
        let b = c.bindings(Profile::new(Game::S4), &actions);
        assert_eq!(b.chords(C::Match, bakery), [chord("KeyB")]);
    }

    #[test]
    fn broken_files_do_no_harm() {
        let actions = Actions::new();
        for text in ["=", "= =", "s4.keys = KeyP", "s4.keys.=KeyP", "pad:.=", ".", "controls = x", "'", "s4.keys.match.pause = '", "\u{feff}controls = 1"] {
            let c = Controls::parse(text);
            c.bindings(Profile::new(Game::S4), &actions);
            assert_eq!(Controls::parse(&c.text()), c, "{text}");
        }
        let many = format!("s4.keys.match.pause = {}", ["KeyP"; 50].join(","));
        assert!(!Controls::parse(&many).bindings(Profile::new(Game::S4), &actions).is_changed(C::Match, A::Pause));
        let nan = Controls::parse("pad:1:2.speed = NaN\npad:1:2.trigger = inf");
        assert!(nan.pads.is_empty());
    }

    #[test]
    fn old_names_go_on() {
        assert_eq!(renamed("s4.keys.match.stop", &[("match.stop", "match.halt")]), "s4.keys.match.halt");
        let actions = Actions::new();
        for r in RENAMES {
            assert!(actions.by_id(r.1).is_some() && actions.by_id(r.0).is_none());
        }
    }

    /// Every default can be written and read back.
    #[test]
    fn all_defaults_have_a_text() {
        let actions = Actions::new();
        for game in GAMES {
            let b = Bindings::new(Profile::new(game), &actions);
            for i in actions.list() {
                let chords = b.chords(i.context, i.action);
                assert_eq!(Chord::parse_list(&Chord::list_text(chords)).as_deref(), Some(chords));
                for c in chords {
                    assert!(!c.label(&Labels::default(), PadKind::Generic).is_empty());
                }
            }
        }
    }
}
