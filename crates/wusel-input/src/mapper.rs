//! From events to actions, for one player.

use crate::{
    action::{Action, Context, Use},
    bindings::Bindings,
    chord::{Chord, DIRS, Dir, Input, Stick},
    device::{DeviceId, Event, EventKind, MouseButton, PadAxis, PadButton},
    feel::{RepeatFeel, Repeater, shape},
    key::{Key, Mods},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    /// Again, because it is held (`Use::Repeat`).
    Repeat,
    Up,
    /// Steps of a wheel for an action that takes amounts; no `Up` follows.
    Step,
}

/// Something the player does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Act {
    pub context: Context,
    pub action: Action,
    pub phase: Phase,
    /// Wheel steps for `Step`, else how far a stick is pushed (1 for keys).
    pub amount: f32,
}

/// What the mapper has to know about a controller.
#[derive(Clone, Copy, Debug)]
pub struct PadFeel {
    pub dead_left: f32,
    pub dead_right: f32,
    /// The right button confirms, the lower one goes back.
    pub confirm_right: bool,
    /// Of its pointer, 1 is normal.
    pub speed: f32,
}

impl Default for PadFeel {
    fn default() -> Self {
        PadFeel { dead_left: 0.15, dead_right: 0.15, confirm_right: false, speed: 1.0 }
    }
}

/// Moving the pointer; `Mapper::pointer` has the sum of it.
pub const POINTER: [Action; 4] = [Action::PointerUp, Action::PointerDown, Action::PointerLeft, Action::PointerRight];

/// Up to this many pixels a click may move.
const CLICK_SLOP: f32 = 6.0;
/// A button that also serves as a modifier does its own thing when it is let
/// go within this time.
const TAP: f64 = 0.4;

type Hit = (Context, Action, Use);

struct Active {
    device: DeviceId,
    /// The key, button or direction that keeps it going.
    origin: Input,
    hit: Hit,
    amount: f32,
    repeat: Option<Repeater>,
}

/// A mouse button that does one thing when dragged and another when clicked.
struct Click {
    device: DeviceId,
    button: MouseButton,
    hits: Vec<Hit>,
    moved: (f32, f32),
    dragged: bool,
}

struct Pad {
    device: DeviceId,
    feel: PadFeel,
    held: Vec<PadButton>,
    /// LeftX, LeftY, RightX, RightY as reported.
    sticks: [f32; 4],
    /// A stick that was pushed when the screen changed must come back to the
    /// middle before it moves through the new one.
    blocked: [bool; 2],
    /// Its own action may still come (`TAP`).
    waiting: Option<(PadButton, f64)>,
}

#[derive(Default)]
pub struct Mapper {
    keys: Vec<(DeviceId, Key)>,
    pads: Vec<Pad>,
    active: Vec<Active>,
    clicks: Vec<Click>,
    /// Parts of wheel steps, for actions that need whole ones.
    wheel: (f32, f32),
    contexts: Vec<Context>,
    pub repeat: RepeatFeel,
}

/// The lower and the right button change places in screens where they mean
/// "confirm" and "back".
pub fn swap_confirm(context: Context, input: Input) -> Input {
    let menu = matches!(context, Context::Menu | Context::Text | Context::Takeover | Context::Radial);
    match input {
        Input::Pad(PadButton::South) if menu => Input::Pad(PadButton::East),
        Input::Pad(PadButton::East) if menu => Input::Pad(PadButton::South),
        i => i,
    }
}

impl Mapper {
    pub fn mods(&self) -> Mods {
        self.keys.iter().fold(Mods::NONE, |m, k| m.with(Mods::of(k.1)))
    }

    /// Whether an action is going on.
    pub fn held(&self, c: Context, a: Action) -> bool {
        self.active.iter().any(|x| (x.hit.0, x.hit.1) == (c, a))
    }

    /// How strongly an action is held, 0 to 1.
    pub fn amount(&self, c: Context, a: Action) -> f32 {
        self.active.iter().filter(|x| (x.hit.0, x.hit.1) == (c, a)).map(|x| x.amount).fold(0.0, f32::max)
    }

    /// Four actions as one direction, x right and y down.
    pub fn direction(&self, c: Context, [up, down, left, right]: [Action; 4]) -> (f32, f32) {
        let v = |a| self.amount(c, a);
        (v(right) - v(left), v(down) - v(up))
    }

    /// Where sticks and keys push the pointer, and how fast the player wants
    /// that on the device they use.
    pub fn pointer(&self) -> ((f32, f32), f32) {
        let Some(a) = self.active.iter().filter(|a| POINTER.contains(&a.hit.1)).max_by(|a, b| a.amount.total_cmp(&b.amount))
        else {
            return ((0.0, 0.0), 1.0);
        };
        let speed = self.pads.iter().find(|p| p.device == a.device).map_or(1.0, |p| p.feel.speed);
        (self.direction(a.hit.0, POINTER), speed)
    }

    pub fn set_pad(&mut self, device: DeviceId, feel: PadFeel) {
        self.pad(device).feel = feel;
    }

    fn pad(&mut self, device: DeviceId) -> &mut Pad {
        let i = self.pads.iter().position(|p| p.device == device).unwrap_or_else(|| {
            self.pads.push(Pad {
                device,
                feel: PadFeel::default(),
                held: Vec::new(),
                sticks: [0.0; 4],
                blocked: [false; 2],
                waiting: None,
            });
            self.pads.len() - 1
        });
        &mut self.pads[i]
    }

    /// The actions of the first context that has any for these inputs; there
    /// the chord that asks for the most wins.
    fn find(&self, b: &Bindings, device: DeviceId, inputs: &[Input], hold: &[PadButton]) -> Vec<Hit> {
        for &c in &self.contexts {
            let hits = self.find_in(b, c, device, inputs, hold);
            if !hits.is_empty() {
                return hits.into_iter().map(|h| h.0).collect();
            }
        }
        Vec::new()
    }

    fn find_in(&self, b: &Bindings, c: Context, device: DeviceId, inputs: &[Input], hold: &[PadButton]) -> Vec<(Hit, Chord)> {
        let mods = self.mods();
        let swap = self.pads.iter().any(|p| p.device == device && p.feel.confirm_right);
        let real = |i: Input| if swap { swap_confirm(c, i) } else { i };
        let mut best: Vec<(Hit, Chord)> = Vec::new();
        for (action, usage, chord) in b.in_context(c) {
            let fits = inputs.iter().any(|i| real(*i) == chord.input)
                && mods.has(chord.mods)
                // the system's own shortcuts are not ours
                && (!mods.has(Mods::SUPER) || chord.mods.has(Mods::SUPER) || chord.input.is_pad())
                && chord.holds().all(|h| hold.contains(&h));
            if !fits {
                continue;
            }
            let weight = best.first().map_or(0, |b| b.1.weight());
            if !best.is_empty() && chord.weight() < weight {
                continue;
            }
            if chord.weight() > weight {
                best.clear();
            }
            if !best.iter().any(|x| x.0.1 == action) {
                best.push(((c, action, usage), chord));
            }
        }
        best
    }

    fn start(&mut self, device: DeviceId, origin: Input, hits: &[Hit], amount: f32, now: f64, out: &mut Vec<Act>) {
        for &hit in hits {
            let repeat = (hit.2 == Use::Repeat).then(|| Repeater::start(now, &self.repeat));
            self.active.push(Active { device, origin, hit, amount, repeat });
            out.push(Act { context: hit.0, action: hit.1, phase: Phase::Down, amount });
        }
    }

    fn end(&mut self, out: &mut Vec<Act>, which: impl Fn(&Active) -> bool) {
        self.active.retain(|a| {
            let ends = which(a);
            if ends {
                out.push(Act { context: a.hit.0, action: a.hit.1, phase: Phase::Up, amount: 0.0 });
            }
            !ends
        });
    }

    fn tap(hits: &[Hit], out: &mut Vec<Act>) {
        for (context, action, _) in hits {
            for phase in [Phase::Down, Phase::Up] {
                out.push(Act { context: *context, action: *action, phase, amount: 1.0 });
            }
        }
    }

    /// The contexts that count now, the most important first. What was held
    /// in one that is gone ends.
    pub fn set_contexts(&mut self, contexts: &[Context], out: &mut Vec<Act>) {
        if self.contexts == contexts {
            return;
        }
        self.contexts = contexts.to_vec();
        self.end(out, |a| !contexts.contains(&a.hit.0));
        self.clicks.retain(|c| c.hits.iter().all(|h| contexts.contains(&h.0)));
        self.block();
    }

    pub fn event(&mut self, e: &Event, b: &Bindings, now: f64, out: &mut Vec<Act>) {
        let device = e.device;
        match e.kind {
            EventKind::Key { key, ch, down: true, repeat: false } => {
                self.keys.push((device, key));
                let mut inputs = vec![Input::Key(key)];
                if let Some(c) = ch.and_then(|c| c.to_lowercase().next()) {
                    inputs.push(Input::Char(c));
                    // Ctrl+Z works on a Greek keyboard too
                    if let (false, Some(us @ 'a'..='z')) = (c.is_ascii(), key.us_char()) {
                        inputs.push(Input::Char(us));
                    }
                }
                let hits = self.find(b, device, &inputs, &[]);
                self.start(device, Input::Key(key), &hits, 1.0, now, out);
            }
            EventKind::Key { key, down: false, .. } => {
                self.keys.retain(|k| *k != (device, key));
                self.end(out, |a| a.device == device && a.origin == Input::Key(key));
            }
            EventKind::Button { button, down: true } => self.press(device, button, b, now, out),
            EventKind::Button { button, down: false } => {
                self.end(out, |a| a.device == device && a.origin == Input::Mouse(button));
                if let Some(i) = self.clicks.iter().position(|c| c.device == device && c.button == button) {
                    let c = self.clicks.remove(i);
                    if !c.dragged {
                        Mapper::tap(&c.hits, out);
                    }
                }
            }
            EventKind::Motion { dx, dy } | EventKind::Cursor { dx, dy, .. } => self.moved(device, dx, dy),
            EventKind::Wheel { dx, dy } => {
                self.turn(b, device, if dy > 0.0 { Dir::Up } else { Dir::Down }, dy.abs(), out);
                self.turn(b, device, if dx > 0.0 { Dir::Right } else { Dir::Left }, dx.abs(), out);
            }
            EventKind::Pad { button, down: true } => self.pad_down(device, button, b, now, out),
            EventKind::Pad { button, down: false } => {
                let p = self.pad(device);
                p.held.retain(|x| *x != button);
                if let Some((w, since)) = p.waiting
                    && w == button
                {
                    p.waiting = None;
                    if now - since <= TAP {
                        let held = p.held.clone();
                        let hits = self.find(b, device, &[Input::Pad(button)], &held);
                        Mapper::tap(&hits, out);
                    }
                }
                self.end(out, |a| a.device == device && a.origin == Input::Pad(button));
            }
            EventKind::Axis { axis, value } => {
                let i = match axis {
                    PadAxis::LeftX => 0,
                    PadAxis::LeftY => 1,
                    PadAxis::RightX => 2,
                    PadAxis::RightY => 3,
                    _ => return,
                };
                self.pad(device).sticks[i] = value;
            }
            _ => {}
        }
    }

    fn press(&mut self, device: DeviceId, button: MouseButton, b: &Bindings, now: f64, out: &mut Vec<Act>) {
        for c in self.contexts.clone() {
            let of = |i| self.find_in(b, c, device, &[i], &[]).into_iter().map(|h| h.0).collect::<Vec<_>>();
            let (click, drag) = (of(Input::Mouse(button)), of(Input::Drag(button)));
            if click.is_empty() && drag.is_empty() {
                continue;
            }
            // dragging starts at once; a click is known when it ends
            self.start(device, Input::Mouse(button), if drag.is_empty() { &click } else { &drag }, 1.0, now, out);
            if !drag.is_empty() {
                self.clicks.push(Click { device, button, hits: click, moved: (0.0, 0.0), dragged: false });
            }
            return;
        }
    }

    /// The pointer moved.
    pub fn moved(&mut self, device: DeviceId, dx: f32, dy: f32) {
        for c in self.clicks.iter_mut().filter(|c| c.device == device) {
            c.moved = (c.moved.0 + dx, c.moved.1 + dy);
            c.dragged |= c.moved.0.hypot(c.moved.1) > CLICK_SLOP;
        }
    }

    fn turn(&mut self, b: &Bindings, device: DeviceId, dir: Dir, steps: f32, out: &mut Vec<Act>) {
        if steps == 0.0 {
            return;
        }
        let signed = if matches!(dir, Dir::Up | Dir::Right) { steps } else { -steps };
        let part = if matches!(dir, Dir::Up | Dir::Down) { &mut self.wheel.1 } else { &mut self.wheel.0 };
        if *part * signed < 0.0 {
            *part = 0.0;
        }
        *part += signed;
        let whole = part.trunc();
        *part -= whole;
        for (context, action, usage) in self.find(b, device, &[Input::Wheel(dir)], &[]) {
            if usage == Use::Amount {
                out.push(Act { context, action, phase: Phase::Step, amount: steps });
            } else {
                for _ in 0..(whole.abs() as u32).min(20) {
                    Mapper::tap(&[(context, action, usage)], out);
                }
            }
        }
    }

    fn pad_down(&mut self, device: DeviceId, button: PadButton, b: &Bindings, now: f64, out: &mut Vec<Act>) {
        let p = self.pad(device);
        let held = p.held.clone();
        p.held.push(button);
        // the buttons held already are now modifiers, if anything uses them so
        let mut hits = Vec::new();
        let mut used: Vec<PadButton> = Vec::new();
        for c in self.contexts.clone() {
            let found = self.find_in(b, c, device, &[Input::Pad(button)], &held);
            if !found.is_empty() {
                used = found.iter().flat_map(|f| f.1.holds()).collect();
                hits = found.into_iter().map(|f| f.0).collect();
                break;
            }
        }
        let modifier = |c: &Context| b.in_context(*c).any(|(_, _, chord)| chord.holds().any(|h| h == button));
        let waits = !hits.is_empty() && self.contexts.iter().any(modifier);
        let p = self.pad(device);
        if p.waiting.is_some_and(|w| used.contains(&w.0)) {
            p.waiting = None;
        }
        if waits {
            p.waiting = Some((button, now));
        } else {
            self.start(device, Input::Pad(button), &hits, 1.0, now, out);
        }
    }

    /// Once per frame, after the events: sticks and repetitions.
    pub fn update(&mut self, b: &Bindings, now: f64, out: &mut Vec<Act>) {
        for i in 0..self.pads.len() {
            for stick in [Stick::Left, Stick::Right] {
                self.stick(i, stick, b, now, out);
            }
        }
        for a in &mut self.active {
            if let Some(r) = &mut a.repeat {
                for _ in 0..r.due(now, &self.repeat) {
                    out.push(Act { context: a.hit.0, action: a.hit.1, phase: Phase::Repeat, amount: a.amount });
                }
            }
        }
    }

    fn stick(&mut self, i: usize, stick: Stick, b: &Bindings, now: f64, out: &mut Vec<Act>) {
        let p = &self.pads[i];
        let (n, dead) = match stick {
            Stick::Left => (0, p.feel.dead_left),
            Stick::Right => (1, p.feel.dead_right),
        };
        let (device, held) = (p.device, p.held.clone());
        let (x, y) = shape(p.sticks[n * 2], p.sticks[n * 2 + 1], dead);
        if x.hypot(y) < 0.3 {
            self.pads[i].blocked[n] = false;
        }
        let blocked = self.pads[i].blocked[n];
        for dir in DIRS {
            let origin = Input::Stick(stick, dir);
            let (push, across) = match dir {
                Dir::Up => (-y, x.abs()),
                Dir::Down => (y, x.abs()),
                Dir::Left => (-x, y.abs()),
                Dir::Right => (x, y.abs()),
            };
            let push = push.max(0.0);
            let mine = |a: &Active| a.device == device && a.origin == origin;
            let is = self.active.iter().any(mine);
            if push == 0.0 && !is {
                continue;
            }
            // which chord counts may change while the stick is held
            let mut found = Vec::new();
            for c in self.contexts.clone() {
                found = self.find_in(b, c, device, &[origin], &held);
                if !found.is_empty() {
                    break;
                }
            }
            let used: Vec<PadButton> = found.iter().flat_map(|f| f.1.holds()).collect();
            if push > 0.3 && self.pads[i].waiting.is_some_and(|w| used.contains(&w.0)) {
                self.pads[i].waiting = None;
            }
            let wanted: Vec<Hit> = found
                .into_iter()
                .map(|f| f.0)
                .filter(|h| match h.2 {
                    Use::Amount => push > 0.0,
                    // as a button: far enough, and more this way than across
                    _ if self.active.iter().any(|a| mine(a) && a.hit == *h) => push > 0.35,
                    _ => push > 0.55 && push > across && !blocked,
                })
                .collect();
            self.end(out, |a| mine(a) && !wanted.contains(&a.hit));
            for h in wanted {
                match self.active.iter_mut().find(|a| mine(a) && a.hit == h) {
                    Some(a) => a.amount = push,
                    None => self.start(device, origin, &[h], push, now, out),
                }
            }
        }
    }

    /// What is pushed now must come back to the middle before it counts as
    /// a press.
    pub fn block(&mut self) {
        for p in &mut self.pads {
            p.blocked = [true; 2];
            p.waiting = None;
        }
    }

    /// The player is gone.
    pub fn clear(&mut self, out: &mut Vec<Act>) {
        self.end(out, |_| true);
        *self = Mapper { repeat: self.repeat, ..Mapper::default() };
    }

    /// A device is not this player's any more.
    pub fn forget(&mut self, device: DeviceId, out: &mut Vec<Act>) {
        self.end(out, |a| a.device == device);
        self.keys.retain(|k| k.0 != device);
        self.pads.retain(|p| p.device != device);
        self.clicks.retain(|c| c.device != device);
    }
}
