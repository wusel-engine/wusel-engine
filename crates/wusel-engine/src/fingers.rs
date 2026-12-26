// SPDX-License-Identifier: GPL-3.0-or-later

//! What fingers do with the buttons over the land, in all games: which ones a view has now, and
//! what is pressed. Where they go and what is on them says [`wusel_players::fingers`]; the interface
//! that is shown there draws them, like buttons of its own.

use winit::event::{Touch, TouchPhase};
use wusel_match::signals::Signal;
pub use wusel_players::fingers::{Area, Button, Key, Symbol};
use wusel_players::fingers::{places, side};

/// Which buttons there are in a view.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct There {
    pub minute: bool,
    /// The two for what the view shows, and whether one finger chooses instead of moving the land.
    pub view: Option<bool>,
    /// Somebody could see a signal.
    pub signals: bool,
    /// The same for what is drawn on the land.
    pub pencil: bool,
    /// The "?" of the interface is to be as large as a finger.
    pub question: bool,
    /// One can write to the others, and whether somebody does now.
    pub chat: Option<bool>,
}

/// The buttons of a view, and the fingers on them.
#[derive(Default)]
pub struct Fingers {
    /// The three signals are there to choose from.
    open: bool,
    /// What the next tap on the land is to say.
    armed: Option<Signal>,
    /// A finger that came down on a button: which one, and whether it is still there.
    pressed: Option<(u64, Key, bool)>,
    /// One that has come down on the land for the signal: where, and what it did so far.
    held: Option<(u64, [f32; 2], Vec<Touch>)>,
    /// One finger draws on the land, and the one that does: as it came down.
    pencil: bool,
    hand: Option<Touch>,
    strokes: Vec<Stroke>,
    /// As they were shown last.
    buttons: Vec<Button>,
    question: Option<Area>,
}

/// What a finger did with the pencil.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stroke {
    /// It is at this point of the window.
    To([f32; 2]),
    Up,
    /// Another one has come: the two of them move the land.
    Away,
}

/// What a finger did, in [`Fingers::finger`].
#[derive(Debug, PartialEq)]
pub enum Finger {
    /// It is for the view.
    Pass(Vec<Touch>),
    Taken,
    Press(Key),
    /// A signal for this point of the window. The touches are for the view if it has something
    /// else there.
    Show(Signal, [f32; 2], Vec<Touch>),
}

fn signal_of(key: Key) -> Option<Signal> {
    Some(match key {
        Key::Look => Signal::Look,
        Key::Attack => Signal::Attack,
        Key::Help => Signal::Help,
        _ => return None,
    })
}

/// The signals are called as in the list of keys.
fn name(key: Key, chooses: bool) -> String {
    match key {
        Key::Minute => tr!("touch-minute"),
        Key::Zoom => tr!("touch-zoom"),
        Key::Drag if chooses => tr!("touch-select"),
        Key::Drag => tr!("touch-scroll"),
        Key::Signals => tr!("touch-signals"),
        Key::Look => tr!("action-match-ping"),
        Key::Attack => tr!("action-match-ping-attack"),
        Key::Help => tr!("action-match-ping-defend"),
        Key::Chat => tr!("touch-chat"),
        Key::Draw => tr!("touch-draw"),
    }
}

impl Fingers {
    /// The buttons for the next picture. `land`: the part of the view that no panel covers;
    /// `density`: pixels per millimetre, 0 if nobody knows; `least`: so wide the interface needs
    /// them.
    pub fn lay(&mut self, there: There, land: [f32; 4], density: f32, least: f32) -> &[Button] {
        if !there.signals {
            (self.armed, self.open) = (None, false);
        }
        self.pencil &= there.pencil;
        let chooses = there.view == Some(true);
        let view = there.view.map(|_| [Key::Zoom, Key::Drag]).into_iter().flatten();
        let chat = there.chat.map(|_| Key::Chat);
        let row: Vec<Key> = chat.into_iter().chain(there.minute.then_some(Key::Minute)).chain(view).collect();
        let group: &[Key] = match (there.signals, self.open, there.pencil) {
            (false, _, false) => &[],
            (false, _, true) => &[Key::Draw],
            (true, false, _) => &[Key::Signals],
            (true, true, false) => &[Key::Signals, Key::Look, Key::Attack, Key::Help],
            (true, true, true) => &[Key::Signals, Key::Look, Key::Attack, Key::Help, Key::Draw],
        };
        if self.pressed.is_some_and(|(_, k, _)| !row.contains(&k) && !group.contains(&k)) {
            self.pressed = None;
        }
        let side = side(density, (land[2], land[3]), least);
        let at = places(land.map(|v| v.round() as i32), side, row.len(), group.len());
        let one = |(&key, at): (&Key, Area)| {
            let symbol = match key {
                Key::Minute => Symbol::Minute,
                Key::Zoom => Symbol::Zoom,
                Key::Drag if chooses => Symbol::Box,
                Key::Drag => Symbol::Hand,
                Key::Signals if self.pencil => Symbol::Draw,
                Key::Signals => self.armed.map_or(Symbol::Signals, crate::signals::symbol),
                Key::Look => Symbol::Look,
                Key::Attack => Symbol::Attack,
                Key::Help => Symbol::Help,
                Key::Chat => Symbol::Chat,
                Key::Draw => Symbol::Draw,
            };
            let lit = match key {
                Key::Drag => chooses,
                Key::Signals => self.open || self.armed.is_some() || self.pencil,
                Key::Draw => self.pencil,
                Key::Chat => there.chat == Some(true),
                _ => false,
            };
            Button { key, symbol, at, held: self.pressed.is_some_and(|p| p.1 == key && p.2), lit, name: name(key, chooses) }
        };
        self.question = there.question.then(|| {
            // (below the signals, also while there are none)
            let [x, y, w, h] = places(land.map(|v| v.round() as i32), side, row.len(), 1).1[0];
            [x, y + h + (side / 10).max(2), w, h]
        });
        self.buttons = row.iter().zip(at.0).chain(group.iter().zip(at.1)).map(one).collect();
        &self.buttons
    }

    /// Where the "?" goes, a button of the interface itself; none: where it is for a mouse.
    pub fn question(&self) -> Option<Area> {
        self.question
    }

    /// What the next tap on the land is to say.
    pub fn armed(&self) -> Option<Signal> {
        self.armed
    }

    /// The next tap on the land is for this.
    pub fn arm(&mut self, signal: Signal) {
        (self.armed, self.open) = (Some(signal), false);
    }

    pub fn disarm(&mut self) {
        (self.armed, self.open, self.pencil) = (None, false, false);
    }

    /// What was drawn on the land since the last time.
    pub fn strokes(&mut self) -> Vec<Stroke> {
        std::mem::take(&mut self.strokes)
    }

    /// While one finger draws: what it does on the land. `None`: this one does not. With a second one
    /// both are for the view, as they came.
    pub fn draw(&mut self, t: &Touch) -> Option<Vec<Touch>> {
        let at = Stroke::To([t.location.x as f32, t.location.y as f32]);
        let Some(first) = self.hand.filter(|_| t.phase == TouchPhase::Started || self.hand.is_some_and(|h| h.id == t.id)) else {
            if !self.pencil || t.phase != TouchPhase::Started {
                return None;
            }
            self.hand = Some(*t);
            self.strokes.push(at);
            return Some(Vec::new());
        };
        match t.phase {
            TouchPhase::Started => {
                self.strokes.push(Stroke::Away);
                self.hand = None;
                return Some(vec![first, *t]);
            }
            TouchPhase::Moved => self.strokes.push(at),
            TouchPhase::Ended => {
                self.strokes.push(Stroke::Up);
                self.hand = None;
            }
            TouchPhase::Cancelled => {
                self.strokes.push(Stroke::Away);
                self.hand = None;
            }
        }
        Some(Vec::new())
    }

    fn at(&self, [x, y]: [f32; 2]) -> Option<Key> {
        let within = |[left, top, w, h]: [f32; 4]| x >= left && x < left + w && y >= top && y < top + h;
        self.buttons.iter().find(|b| within(b.at.map(|v| v as f32))).map(|b| b.key)
    }

    /// Whether a finger is on the buttons, and what it has pressed when it goes up: whoever slides off
    /// a button does not press it.
    pub fn press(&mut self, t: &Touch) -> Option<Option<Key>> {
        let at = [t.location.x as f32, t.location.y as f32];
        if t.phase == TouchPhase::Started {
            let hit = self.at(at).filter(|_| self.pressed.is_none());
            // (the signs are not in the way of anything else)
            self.open &= hit.is_some();
            self.pressed = hit.map(|key| (t.id, key, true)).or(self.pressed);
            return hit.map(|_| None);
        }
        let (_, key, _) = self.pressed.filter(|p| p.0 == t.id)?;
        let over = self.at(at) == Some(key);
        if t.phase == TouchPhase::Moved {
            self.pressed = Some((t.id, key, over));
            return Some(None);
        }
        self.pressed = None;
        if t.phase != TouchPhase::Ended || !over {
            return Some(None);
        }
        match (key, signal_of(key)) {
            (Key::Signals, _) if self.open || self.armed.is_some() || self.pencil => self.disarm(),
            (Key::Draw, _) => (self.pencil, self.open, self.armed) = (!self.pencil, false, None),
            (Key::Signals, _) => self.open = true,
            (_, Some(signal)) => (self.armed, self.open) = (Some(signal), false),
            _ => return Some(Some(key)),
        }
        Some(None)
    }

    /// For views that look themselves what fingers mean: also the tap on the land after a signal was
    /// chosen. `slop`: so far a finger that taps may move.
    pub fn finger(&mut self, t: &Touch, slop: f32) -> Finger {
        let at = [t.location.x as f32, t.location.y as f32];
        // (two fingers move the land)
        if t.phase == TouchPhase::Started
            && let Some((_, _, mut before)) = self.held.take()
        {
            before.push(*t);
            return Finger::Pass(before);
        }
        match self.press(t) {
            Some(Some(key)) => return Finger::Press(key),
            Some(None) => return Finger::Taken,
            None => {}
        }
        match self.draw(t) {
            Some(both) if both.is_empty() => return Finger::Taken,
            Some(both) => return Finger::Pass(both),
            None => {}
        }
        if t.phase == TouchPhase::Started {
            if self.armed.is_some() {
                self.held = Some((t.id, at, vec![*t]));
                return Finger::Taken;
            }
            return Finger::Pass(vec![*t]);
        }
        let Some((_, from, mut before)) = self.held.take_if(|h| h.0 == t.id) else { return Finger::Pass(vec![*t]) };
        before.push(*t);
        match (t.phase, self.armed) {
            (TouchPhase::Ended, Some(signal)) => Finger::Show(signal, from, before),
            (TouchPhase::Moved, _) if (at[0] - from[0]).hypot(at[1] - from[1]) <= slop => {
                self.held = Some((t.id, from, before));
                Finger::Taken
            }
            _ => Finger::Pass(before),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::*;

    const LAND: [f32; 4] = [0.0, 0.0, 800.0, 600.0];

    fn touch(id: u64, phase: TouchPhase, [x, y]: [f32; 2]) -> Touch {
        let location = winit::dpi::PhysicalPosition::new(x.into(), y.into());
        Touch { device_id: winit::event::DeviceId::dummy(), phase, location, force: None, id }
    }

    fn lay(f: &mut Fingers, there: There) -> Vec<Button> {
        f.lay(there, LAND, 0.0, 40.0).to_vec()
    }

    fn middle(all: &[Button], key: Key) -> [f32; 2] {
        let b = all.iter().find(|b| b.key == key).unwrap();
        [(b.at[0] + b.at[2] / 2) as f32, (b.at[1] + b.at[3] / 2) as f32]
    }

    /// The button, a sign, a place: that is a signal. A finger that moves goes on moving the
    /// land in between.
    #[test]
    fn a_signal() {
        let there = There { signals: true, ..There::default() };
        let mut f = Fingers::default();
        let land = [200.0, 400.0];
        assert_eq!(lay(&mut f, there).len(), 1);
        assert!(matches!(f.finger(&touch(1, Started, land), 12.0), Finger::Pass(t) if t.len() == 1));
        assert!(matches!(f.finger(&touch(1, Ended, land), 12.0), Finger::Pass(_)));
        for key in [Key::Signals, Key::Attack] {
            let at = middle(&lay(&mut f, there), key);
            assert_eq!(f.finger(&touch(1, Started, at), 12.0), Finger::Taken);
            assert!(lay(&mut f, there).iter().all(|b| b.held == (b.key == key)));
            assert_eq!(f.finger(&touch(1, Ended, at), 12.0), Finger::Taken);
        }
        let all = lay(&mut f, there);
        assert_eq!((f.armed(), all.len(), all[0].symbol, all[0].lit), (Some(Signal::Attack), 1, Symbol::Attack, true));
        // moving the land
        assert_eq!(f.finger(&touch(1, Started, land), 12.0), Finger::Taken);
        assert_eq!(f.finger(&touch(1, Moved, [205.0, 400.0]), 12.0), Finger::Taken);
        assert!(matches!(f.finger(&touch(1, Moved, [260.0, 400.0]), 12.0), Finger::Pass(t) if t.len() == 3));
        assert!(matches!(f.finger(&touch(1, Ended, [260.0, 400.0]), 12.0), Finger::Pass(t) if t.len() == 1));
        // the signal
        assert_eq!(f.finger(&touch(1, Started, land), 12.0), Finger::Taken);
        assert!(matches!(f.finger(&touch(1, Ended, land), 12.0), Finger::Show(Signal::Attack, at, t) if at == land && t.len() == 2));
        // the button again: nothing after all
        let at = middle(&lay(&mut f, there), Key::Signals);
        f.press(&touch(1, Started, at));
        assert_eq!((f.press(&touch(1, Ended, at)), f.armed()), (Some(None), None));
    }

    /// With the pencil one finger draws until the button is pressed again; two move the land.
    #[test]
    fn a_line() {
        let there = There { signals: true, pencil: true, ..There::default() };
        let mut f = Fingers::default();
        for key in [Key::Signals, Key::Draw] {
            let at = middle(&lay(&mut f, there), key);
            f.finger(&touch(1, Started, at), 12.0);
            assert_eq!(f.finger(&touch(1, Ended, at), 12.0), Finger::Taken);
        }
        let all = lay(&mut f, there);
        assert_eq!((all.len(), all[0].symbol, all[0].lit), (1, Symbol::Draw, true));
        let (a, b) = ([200.0, 400.0], [300.0, 420.0]);
        for (phase, at) in [(Started, a), (Moved, b), (Ended, b)] {
            assert_eq!(f.finger(&touch(1, phase, at), 12.0), Finger::Taken);
        }
        assert_eq!(f.strokes(), [Stroke::To(a), Stroke::To(b), Stroke::Up]);
        assert_eq!(f.finger(&touch(1, Started, a), 12.0), Finger::Taken);
        assert!(matches!(f.finger(&touch(2, Started, b), 12.0), Finger::Pass(t) if t.len() == 2 && t[0].id == 1));
        assert!(matches!(f.finger(&touch(1, Moved, b), 12.0), Finger::Pass(t) if t.len() == 1));
        assert_eq!(f.strokes(), [Stroke::To(a), Stroke::Away]);
        // the button again: one finger moves the land
        let at = middle(&lay(&mut f, there), Key::Signals);
        f.press(&touch(3, Started, at));
        f.press(&touch(3, Ended, at));
        assert!(matches!(f.finger(&touch(3, Started, a), 12.0), Finger::Pass(_)));
        // without signals it is the only one
        assert_eq!(lay(&mut f, There { pencil: true, ..There::default() })[0].key, Key::Draw);
    }

    /// It is pressed when the finger goes up, if it is still there.
    #[test]
    fn whoever_slides_off_presses_nothing() {
        let there = There { minute: true, view: Some(false), ..There::default() };
        let mut f = Fingers::default();
        let all = lay(&mut f, there);
        assert_eq!(all.iter().map(|b| b.key).collect::<Vec<_>>(), [Key::Minute, Key::Zoom, Key::Drag]);
        let (at, away) = (middle(&all, Key::Zoom), [300.0, 300.0]);
        assert_eq!(f.press(&touch(7, Started, at)), Some(None));
        // (another finger is for the land)
        assert_eq!(f.press(&touch(8, Started, away)), None);
        assert_eq!(f.press(&touch(7, Moved, away)), Some(None));
        assert!(lay(&mut f, there).iter().all(|b| !b.held));
        assert_eq!(f.press(&touch(7, Ended, away)), Some(None));
        f.press(&touch(7, Started, at));
        assert_eq!(f.press(&touch(7, Ended, at)), Some(Some(Key::Zoom)));
        assert_eq!(f.press(&touch(7, Started, away)), None);
    }

    /// It is as large as the others, below them, and in none's way.
    #[test]
    fn a_question_mark_for_fingers() {
        let mut f = Fingers { open: true, ..Fingers::default() };
        assert!(lay(&mut f, There { signals: true, ..There::default() }).len() == 4 && f.question().is_none());
        let all = lay(&mut f, There { minute: true, view: Some(false), signals: true, question: true, chat: None, pencil: false });
        let [x, y, w, h] = f.question().unwrap();
        assert!(all.iter().all(|b| [b.at[2], b.at[3]] == [w, h] && b.at[1] + b.at[3] < y));
        assert!((x + w) as f32 <= LAND[0] + LAND[2] && (y + h) as f32 <= LAND[1] + LAND[3]);
    }

    /// Every button has a name of its own.
    #[test]
    fn names() {
        let there = |select| There { minute: true, view: Some(select), signals: true, question: true, chat: Some(false), pencil: true };
        let mut f = Fingers { open: true, ..Fingers::default() };
        let mut all: Vec<String> = [false, true].into_iter().flat_map(|s| lay(&mut f, there(s))).map(|b| b.name).collect();
        assert!(all.iter().all(|n| !n.is_empty() && !n.contains("touch-") && !n.contains("action-")), "{all:?}");
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 10, "{all:?}");
    }

    /// The one for writing is there where one can, and it is pressed as long as somebody writes.
    #[test]
    fn a_word_to_the_others() {
        let mut f = Fingers::default();
        assert!(lay(&mut f, There { signals: true, question: true, ..There::default() }).iter().all(|b| b.key != Key::Chat));
        for writes in [false, true] {
            let all = lay(&mut f, There { signals: true, question: true, chat: Some(writes), ..There::default() });
            assert_eq!(all.iter().map(|b| (b.key, b.lit)).collect::<Vec<_>>(), [(Key::Chat, writes), (Key::Signals, false)]);
            let [_, y, ..] = f.question().unwrap();
            assert!(all.windows(2).all(|b| b[0].at[1] + b[0].at[3] < b[1].at[1]) && all[1].at[1] + all[1].at[3] < y);
            let at = middle(&all, Key::Chat);
            assert_eq!(f.finger(&touch(1, Started, at), 12.0), Finger::Taken);
            assert_eq!(f.finger(&touch(1, Ended, at), 12.0), Finger::Press(Key::Chat));
        }
    }
}
