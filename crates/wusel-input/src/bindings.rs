//! Which chord triggers which action, and all that a screen for changing it
//! needs: list, search, conflicts, listening for a new key, resetting.

use crate::{
    action::{Action, ActionInfo, Actions, Context, Use},
    chord::{Chord, Dir, Input, Stick},
    defaults::{self, Profile},
    device::{Event, EventKind, MouseButton, PadAxis, PadButton},
    key::{Key, Labels, Mods},
    kind::PadKind,
};
use std::cmp::Ordering;

/// The controls of one game.
#[derive(Clone, Debug)]
pub struct Bindings {
    profile: Profile,
    /// In the order of `Actions::list`, defaults and changes together.
    rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    context: Context,
    action: Action,
    usage: Use,
    chords: Vec<Chord>,
    defaults: Vec<Chord>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// Both would happen.
    Same,
    /// The key of `other` must be held for this chord; `other` then waits
    /// for the release, or does not work at all if it is one to be held.
    HeldByOther,
}

/// Another action that is in the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conflict {
    pub context: Context,
    pub action: Action,
    pub chord: Chord,
    /// The action in the way and its context, which can be `Global`.
    pub other: (Context, Action),
    pub clash: Clash,
}

/// A line of the editor screen.
#[derive(Clone, Debug)]
pub struct Entry<'a> {
    pub info: &'a ActionInfo,
    pub chords: &'a [Chord],
    pub changed: bool,
    pub conflicts: Vec<Conflict>,
}

/// Which column of the editor screen: a chord fits in one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    KeysAndMouse,
    Pad,
}

impl Slot {
    pub fn of(c: &Chord) -> Slot {
        if c.input.is_pad() { Slot::Pad } else { Slot::KeysAndMouse }
    }
}

/// Whether pressing one also is pressing the other. A key by its place and
/// one by its character are the same if the player's keyboard says so.
fn same_input(a: Input, b: Input, labels: &Labels) -> bool {
    match (a, b) {
        (Input::Key(k), Input::Char(c)) | (Input::Char(c), Input::Key(k)) => {
            labels.char_of(k).is_some_and(|l| l.to_lowercase().eq([c]))
        }
        _ => a == b,
    }
}

impl Bindings {
    pub fn new(profile: Profile, actions: &Actions) -> Bindings {
        let mut b = Bindings { profile, rows: Vec::new() };
        b.refresh(actions);
        b
    }

    pub fn profile(&self) -> Profile {
        self.profile
    }

    /// Take in actions that were added since (`Actions::add`).
    pub fn refresh(&mut self, actions: &Actions) {
        let table = defaults::table(self.profile);
        let mut old = std::mem::take(&mut self.rows);
        self.rows = actions
            .list()
            .iter()
            .map(|info| {
                if let Some(i) = old.iter().position(|r| (r.context, r.action) == (info.context, info.action)) {
                    return old.swap_remove(i);
                }
                let chords: Vec<Chord> =
                    table.iter().filter(|(id, _)| *id == info.id).flat_map(|(_, c)| c.iter().copied()).collect();
                Row {
                    context: info.context,
                    action: info.action,
                    usage: info.usage,
                    defaults: chords.clone(),
                    chords,
                }
            })
            .collect();
    }

    fn row(&self, c: Context, a: Action) -> Option<&Row> {
        self.rows.iter().find(|r| r.context == c && r.action == a)
    }

    fn row_mut(&mut self, c: Context, a: Action) -> Option<&mut Row> {
        self.rows.iter_mut().find(|r| r.context == c && r.action == a)
    }

    /// What is set now is what this game begins with: `reset` leads back here.
    pub fn as_defaults(mut self) -> Bindings {
        for r in &mut self.rows {
            r.defaults.clone_from(&r.chords);
        }
        self
    }

    pub fn chords(&self, c: Context, a: Action) -> &[Chord] {
        self.row(c, a).map_or(&[], |r| &r.chords)
    }

    pub fn defaults(&self, c: Context, a: Action) -> &[Chord] {
        self.row(c, a).map_or(&[], |r| &r.defaults)
    }

    pub fn usage(&self, c: Context, a: Action) -> Use {
        self.row(c, a).map_or(Use::Press, |r| r.usage)
    }

    /// Everything bound in a context.
    pub fn in_context(&self, c: Context) -> impl Iterator<Item = (Action, Use, Chord)> {
        self.rows
            .iter()
            .filter(move |r| r.context == c)
            .flat_map(|r| r.chords.iter().map(move |chord| (r.action, r.usage, *chord)))
    }

    /// What one of these inputs does in a context. If several chords fit, the
    /// one that asks for the most of what is held wins, and then the one for
    /// what is written on the key, not for its place; more than one action can
    /// have it.
    pub fn find(&self, c: Context, inputs: &[Input], mods: Mods, hold: &[PadButton]) -> Vec<(Action, Use, Chord)> {
        let mut best: Vec<(Action, Use, Chord)> = Vec::new();
        let weight = |c: Chord| (c.weight(), matches!(c.input, Input::Char(_)));
        for (action, usage, chord) in self.in_context(c) {
            let fits = inputs.contains(&chord.input)
                && mods.has(chord.mods)
                // the system's own shortcuts are not ours
                && (!mods.has(Mods::SUPER) || chord.mods.has(Mods::SUPER) || chord.input.is_pad())
                && chord.holds().all(|h| hold.contains(&h));
            if !fits {
                continue;
            }
            if let Some(b) = best.first() {
                match weight(chord).cmp(&weight(b.2)) {
                    Ordering::Less => continue,
                    Ordering::Equal => {}
                    Ordering::Greater => best.clear(),
                }
            }
            if !best.iter().any(|x| x.0 == action) {
                best.push((action, usage, chord));
            }
        }
        best
    }

    /// The chord to show for an action: the first for controllers, or for
    /// keyboard and mouse.
    pub fn hint(&self, c: Context, a: Action, slot: Slot) -> Option<Chord> {
        self.chords(c, a).iter().find(|c| Slot::of(c) == slot).copied()
    }

    // --- changing ---

    /// Keys come before controller buttons, whatever the order here.
    pub fn set(&mut self, c: Context, a: Action, chords: &[Chord]) {
        if let Some(r) = self.row_mut(c, a) {
            r.chords.clear();
            for c in chords {
                if !r.chords.contains(c) {
                    r.chords.push(*c);
                }
            }
            r.chords.sort_by_key(|c| c.input.is_pad());
        }
    }

    pub fn add(&mut self, c: Context, a: Action, chord: Chord) {
        self.replace(c, a, None, chord);
    }

    /// Put a chord in the place of `old`, or behind the others.
    pub fn replace(&mut self, c: Context, a: Action, old: Option<Chord>, chord: Chord) {
        let mut v = self.chords(c, a).to_vec();
        match v.iter().position(|x| Some(*x) == old) {
            Some(i) => v[i] = chord,
            None => v.push(chord),
        }
        self.set(c, a, &v);
    }

    pub fn remove(&mut self, c: Context, a: Action, chord: Chord) {
        if let Some(r) = self.row_mut(c, a) {
            r.chords.retain(|x| *x != chord);
        }
    }

    /// Bind it here and take it away from every action it would clash with.
    pub fn take(&mut self, c: Context, a: Action, old: Option<Chord>, chord: Chord, labels: &Labels) {
        for hit in self.clashes(c, a, chord, labels) {
            if hit.clash == Clash::Same
                && let Some(r) = self.row_mut(hit.other.0, hit.other.1)
            {
                r.chords.retain(|x| !overlaps(x, &chord, labels));
            }
        }
        self.replace(c, a, old, chord);
    }

    pub fn is_changed(&self, c: Context, a: Action) -> bool {
        self.row(c, a).is_some_and(|r| r.chords != r.defaults)
    }

    pub fn reset(&mut self, c: Context, a: Action) {
        if let Some(r) = self.row_mut(c, a) {
            r.chords = r.defaults.clone();
        }
    }

    /// Back to the defaults, everywhere or in one context.
    pub fn reset_all(&mut self, context: Option<Context>) {
        for r in &mut self.rows {
            if context.is_none_or(|c| r.context == c) {
                r.chords = r.defaults.clone();
            }
        }
    }

    // --- conflicts ---

    /// What a chord would get in the way of, if `a` had it.
    pub fn clashes(&self, c: Context, a: Action, chord: Chord, labels: &Labels) -> Vec<Conflict> {
        let mut v = Vec::new();
        for r in &self.rows {
            if (r.context, r.action) == (c, a) || !r.context.clashes_with(c) {
                continue;
            }
            let hit = |clash| Conflict { context: c, action: a, chord, other: (r.context, r.action), clash };
            if r.chords.iter().any(|c| overlaps(c, &chord, labels)) {
                v.push(hit(Clash::Same));
            } else if r.chords.iter().any(|c| {
                // a held button cannot do something of its own on pressing
                let alone = c.weight() == 0;
                alone && matches!(c.input, Input::Pad(b) if chord.holds().any(|h| h == b)) && r.usage != Use::Press
            }) {
                v.push(hit(Clash::HeldByOther));
            }
        }
        v
    }

    pub fn conflicts(&self, labels: &Labels) -> Vec<Conflict> {
        let all = self.rows.iter().flat_map(|r| r.chords.iter().map(move |chord| (r, *chord)));
        all.flat_map(|(r, chord)| self.clashes(r.context, r.action, chord, labels)).collect()
    }

    // --- the editor screen ---

    /// The lines of the editor screen. `context`: only this one. `search`:
    /// words that must occur in the name, the id or the keys. `name`: the
    /// action's name in the player's language.
    pub fn entries<'a>(
        &'a self,
        actions: &'a Actions,
        context: Option<Context>,
        search: &str,
        labels: &Labels,
        pad: PadKind,
        name: &dyn Fn(&ActionInfo) -> String,
    ) -> Vec<Entry<'a>> {
        let words: Vec<String> = search.to_lowercase().split_whitespace().map(str::to_string).collect();
        let mut v = Vec::new();
        for info in actions.list() {
            let Some(row) = self.row(info.context, info.action) else { continue };
            if context.is_some_and(|c| c != info.context) {
                continue;
            }
            let mut text = format!("{} {} {}", name(info), info.label, info.id);
            for c in &row.chords {
                let label = c.label(labels, pad);
                text += &format!(" {label} {} {c}", label.replace(" + ", "+"));
            }
            let text = text.to_lowercase();
            if !words.iter().all(|w| text.contains(w)) {
                continue;
            }
            v.push(Entry {
                info,
                chords: &row.chords,
                changed: row.chords != row.defaults,
                conflicts: row.chords.iter().flat_map(|c| self.clashes(info.context, info.action, *c, labels)).collect(),
            });
        }
        v
    }
}

/// Whoever presses the one also presses the other on such a keyboard.
pub fn overlaps(a: &Chord, b: &Chord, labels: &Labels) -> bool {
    a.mods == b.mods && a.hold == b.hold && same_input(a.input, b.input, labels)
}

/// Waits for the player to press what an action shall have.
#[derive(Clone, Debug)]
pub struct Listener {
    slot: Slot,
    mods: Mods,
    /// A modifier pressed alone so far: it may be meant itself.
    alone: Option<Key>,
    pad: Vec<PadButton>,
    /// Pressed since listening began: not the click that began it.
    clicks: Vec<MouseButton>,
    until: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    Nothing,
    Chord(Chord),
    /// Escape, or nothing for too long.
    Cancelled,
    /// Delete or backspace: the action shall have no key here.
    Clear,
}

impl Listener {
    /// `now` in seconds. Listening ends by itself after 10 s.
    pub fn start(slot: Slot, now: f64) -> Listener {
        Listener { slot, mods: Mods::NONE, alone: None, pad: Vec::new(), clicks: Vec::new(), until: now + 10.0 }
    }

    pub fn seconds_left(&self, now: f64) -> f64 {
        (self.until - now).max(0.0)
    }

    pub fn update(&self, now: f64) -> Heard {
        if now >= self.until { Heard::Cancelled } else { Heard::Nothing }
    }

    pub fn event(&mut self, e: &Event) -> Heard {
        let keys = self.slot == Slot::KeysAndMouse;
        match &e.kind {
            EventKind::Key { key: Key::Escape, down: true, .. } => return Heard::Cancelled,
            EventKind::Key { key: Key::Delete | Key::Backspace, down: true, .. } if self.mods == Mods::NONE => {
                return Heard::Clear;
            }
            EventKind::Key { key, down, repeat: false, .. } if keys => {
                let m = Mods::of(*key);
                if m != Mods::NONE {
                    if *down {
                        self.alone = (self.mods == Mods::NONE).then_some(*key);
                        self.mods = self.mods.with(m);
                    } else {
                        self.mods = Mods(self.mods.0 & !m.0);
                        if self.alone.take() == Some(*key) {
                            return Heard::Chord(Chord::new(Input::Key(*key)));
                        }
                    }
                } else if *down {
                    return Heard::Chord(Chord::new(Input::Key(*key)).with(self.mods));
                }
            }
            EventKind::Button { button, down } if keys => {
                self.alone = None;
                // a click counts on release; the release of the one that
                // began it does not
                if *down {
                    self.clicks.push(*button);
                } else if self.clicks.contains(button) {
                    return Heard::Chord(Chord::new(Input::Mouse(*button)).with(self.mods));
                }
            }
            EventKind::Wheel { dx, dy } if keys => {
                self.alone = None;
                let d = match (*dx, *dy) {
                    (_, y) if y >= 0.5 => Dir::Up,
                    (_, y) if y <= -0.5 => Dir::Down,
                    (x, _) if x >= 0.5 => Dir::Right,
                    (x, _) if x <= -0.5 => Dir::Left,
                    _ => return Heard::Nothing,
                };
                return Heard::Chord(Chord::new(Input::Wheel(d)).with(self.mods));
            }
            // held buttons are the modifiers of the last one; it counts when
            // the first is let go
            EventKind::Pad { button, down } if !keys => {
                if *down {
                    self.pad.push(*button);
                } else if self.pad.contains(button) {
                    let last = self.pad.pop().unwrap_or(*button);
                    return Heard::Chord(Chord::new(Input::Pad(last)).holding(&self.pad));
                }
            }
            EventKind::Axis { axis, value } if !keys && value.abs() > 0.8 => {
                let (stick, d) = match (axis, *value > 0.0) {
                    (PadAxis::LeftX, true) => (Stick::Left, Dir::Right),
                    (PadAxis::LeftX, false) => (Stick::Left, Dir::Left),
                    (PadAxis::LeftY, true) => (Stick::Left, Dir::Down),
                    (PadAxis::LeftY, false) => (Stick::Left, Dir::Up),
                    (PadAxis::RightX, true) => (Stick::Right, Dir::Right),
                    (PadAxis::RightX, false) => (Stick::Right, Dir::Left),
                    (PadAxis::RightY, true) => (Stick::Right, Dir::Down),
                    (PadAxis::RightY, false) => (Stick::Right, Dir::Up),
                    _ => return Heard::Nothing,
                };
                return Heard::Chord(Chord::new(Input::Stick(stick, d)).holding(&self.pad));
            }
            _ => {}
        }
        Heard::Nothing
    }

    /// Turn a heard click into dragging with that button, for actions that
    /// are held (`Use::Hold`), if the player wants that.
    pub fn as_drag(c: Chord) -> Chord {
        match c.input {
            Input::Mouse(b) if b != MouseButton::Left => Chord { input: Input::Drag(b), ..c },
            _ => c,
        }
    }
}
