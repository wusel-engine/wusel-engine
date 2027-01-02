//! Game controllers (Steam Deck, Xbox/PlayStation pads) as a mouse.
//!
//! The left stick moves the pointer, A/B (or the triggers) are the left
//! and right button, the right stick and the d-pad scroll the map (the menu's
//! lists in the menu), the bumpers zoom, Start is Escape and Back toggles
//! fullscreen; in a match all this is what the player has not changed
//! (`keys`). Everything becomes the same window events the mouse sends,
//! like the touch input does (`touch.rs`), so the game handles one kind of
//! input. Only the controller that was used last counts: on a Steam Deck
//! Steam's virtual pad and the built-in one may both show up.
//!
//! `gaming_mode` tells whether we run in the Deck's (or any gamescope)
//! Gaming Mode, where the game starts fullscreen.

use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use std::time::Instant;
use crate::input::{PadButton, PadFamily};
use crate::keys::{Hand, Keys};
use crate::scene::hand::Mods;
use wusel_input::action::{self, Context};
use wusel_input::chord::{Dir, Input, Stick};
use wusel_input::device::{Event, EventKind, PadAxis, PadButton as Pushed};
use wusel_input::mapper::{Act, Mapper, Phase};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};

/// What a controller asks the game to do.
pub enum Action {
    /// A mouse event, in window pixels.
    Event(WindowEvent),
    /// In a match: what the mouse's button would do, down or up, and how it is meant.
    Hand(MouseButton, bool, Mods),
    /// In a match: something that is done once.
    Do(action::Action),
    /// In a match: what shows a place to the allies goes down, or up.
    Signal(bool),
    /// In one of the contexts of [`Pad::before`].
    Before(Act),
    /// The view is pushed to the right and down (-1 to 1): that would be so many pixels of the screen, in so many
    /// seconds.
    Pan([f32; 2], f32, f32),
    /// In 3D it is turned to the right and further up for so many seconds.
    Turn([f32; 2], f32),
    /// Where the left stick points while it chooses from the ring of orders or from the wheel of signals ([`Pad::ringing`]).
    Stick(f32, f32),
    Escape,
    ToggleFullscreen,
    /// The raw button (overlay menus bind buttons, not mouse clicks).
    Button(PadButton, bool),
    /// D-pad up (−1) or down (1) pressed: through a list.
    Nav(i32),
    /// The d-pad left/right (−1/1), for overlay menus' values.
    NavX(i32),
}

/// gilrs' button by its position.
fn kit_button(b: Button) -> Option<PadButton> {
    Some(match b {
        Button::South => PadButton::South,
        Button::East => PadButton::East,
        Button::West => PadButton::West,
        Button::North => PadButton::North,
        Button::LeftTrigger => PadButton::LeftBumper,
        Button::RightTrigger => PadButton::RightBumper,
        Button::LeftTrigger2 => PadButton::LeftTrigger,
        Button::RightTrigger2 => PadButton::RightTrigger,
        Button::Select => PadButton::View,
        Button::Start => PadButton::Menu,
        Button::Mode => PadButton::Guide,
        _ => return None,
    })
}

/// The same with the d-pad and the sticks, as the player's choice of buttons names them.
fn pushed(b: Button) -> Option<Pushed> {
    Some(match b {
        Button::South => Pushed::South,
        Button::East => Pushed::East,
        Button::West => Pushed::West,
        Button::North => Pushed::North,
        Button::LeftTrigger => Pushed::LeftBumper,
        Button::RightTrigger => Pushed::RightBumper,
        Button::LeftTrigger2 => Pushed::LeftTrigger,
        Button::RightTrigger2 => Pushed::RightTrigger,
        Button::LeftThumb => Pushed::LeftStick,
        Button::RightThumb => Pushed::RightStick,
        Button::Select => Pushed::View,
        Button::Start => Pushed::Menu,
        Button::Mode => Pushed::Guide,
        Button::DPadUp => Pushed::Up,
        Button::DPadDown => Pushed::Down,
        Button::DPadLeft => Pushed::Left,
        Button::DPadRight => Pushed::Right,
        _ => return None,
    })
}

/// A controller in a match, with what the player has bound to it.
#[derive(Default)]
struct Player {
    mapper: Mapper,
    acts: Vec<Act>,
    before: &'static [Context],
    /// Left x and y, right x and y; down is positive.
    sticks: [f32; 4],
}

/// How far a d-pad pushes, compared with a stick.
const DPAD: f32 = 0.6;
/// Steps of the wheel in a second for a stick that zooms.
const STICK_ZOOM: f32 = 6.0;

impl Player {
    fn event(&mut self, kind: EventKind, keys: &Keys, now: f64) {
        let contexts: Vec<Context> = self.before.iter().copied().chain([Context::Match, Context::Global]).collect();
        self.mapper.set_contexts(&contexts, &mut self.acts);
        let device = wusel_input::device::KEYBOARD;
        self.mapper.event(&Event { device, kind }, &keys.bindings, now, &mut self.acts);
    }

    fn button(&mut self, b: Button, down: bool, keys: &Keys, now: f64) {
        if let Some(button) = pushed(b) {
            self.event(EventKind::Pad { button, down }, keys, now);
        }
    }

    /// The sticks are here now (up is positive).
    fn sticks(&mut self, [lx, ly, rx, ry]: [f32; 4], keys: &Keys, now: f64) {
        self.sticks = [lx, -ly, rx, -ry];
        for (axis, value) in [PadAxis::LeftX, PadAxis::LeftY, PadAxis::RightX, PadAxis::RightY].into_iter().zip(self.sticks) {
            self.event(EventKind::Axis { axis, value }, keys, now);
        }
        self.mapper.update(&keys.bindings, now, &mut self.acts);
    }

    /// How strongly something is held.
    fn push(&self, a: action::Action) -> f32 {
        let one = |input: Input| match input {
            Input::Stick(stick, dir) => {
                let x = if stick == Stick::Left { 0 } else { 2 };
                match dir {
                    Dir::Left => curve(-self.sticks[x]),
                    Dir::Right => curve(self.sticks[x]),
                    Dir::Up => curve(-self.sticks[x + 1]),
                    Dir::Down => curve(self.sticks[x + 1]),
                }
                .max(0.0)
            }
            _ => DPAD,
        };
        self.mapper.sources(Context::Match, a).map(|s| one(s.0)).sum()
    }

    fn direction(&self, [up, down, left, right]: [action::Action; 4]) -> (f32, f32) {
        (self.push(right) - self.push(left), self.push(down) - self.push(up))
    }

    /// Where the pointer is pushed to.
    fn pointer(&self) -> (f32, f32) {
        self.direction(wusel_input::mapper::POINTER)
    }

    /// What was done since the last time, `dt` seconds ago; `h`: the height of the view.
    fn done(&mut self, keys: &Keys, h: f32, dt: f32, out: &mut Vec<Action>) {
        use action::Action as A;
        for act in std::mem::take(&mut self.acts) {
            let down = act.phase == Phase::Down;
            if self.before.contains(&act.context) {
                out.push(Action::Before(act));
                continue;
            }
            if let Some((hand, mods)) = keys.hand(act.action) {
                let b = if hand == Hand::Select { MouseButton::Left } else { MouseButton::Right };
                if matches!(act.phase, Phase::Down | Phase::Up) {
                    out.push(Action::Hand(b, down, mods));
                }
                continue;
            }
            let of_stick = || self.mapper.sources(act.context, act.action).any(|s| matches!(s.0, Input::Stick(..)));
            match act.action {
                A::DragMap if matches!(act.phase, Phase::Down | Phase::Up) => {
                    out.push(Action::Hand(MouseButton::Middle, down, Mods::default()));
                }
                A::Ping if matches!(act.phase, Phase::Down | Phase::Up) => out.push(Action::Signal(down)),
                _ if !down => {}
                A::ScrollUp | A::ScrollDown | A::ScrollLeft | A::ScrollRight => {}
                A::TurnLeft | A::TurnRight | A::TiltUp | A::TiltDown => {}
                A::PointerUp | A::PointerDown | A::PointerLeft | A::PointerRight => {}
                A::ZoomIn | A::ZoomOut if of_stick() => {}
                A::ZoomIn => out.push(wheel(1.0)),
                A::ZoomOut => out.push(wheel(-1.0)),
                A::GameMenu => out.push(Action::Escape),
                A::Fullscreen => out.push(Action::ToggleFullscreen),
                other => out.push(Action::Do(other)),
            }
        }
        let (x, y) = self.direction([A::ScrollUp, A::ScrollDown, A::ScrollLeft, A::ScrollRight]);
        if x != 0.0 || y != 0.0 {
            out.push(Action::Pan([x, y], 1.2 * h * dt, dt));
        }
        let (right, down) = self.direction([A::TiltUp, A::TiltDown, A::TurnLeft, A::TurnRight]);
        if right != 0.0 || down != 0.0 {
            out.push(Action::Turn([right, -down], dt));
        }
        let of_sticks = |a| {
            let stick = |s: &(Input, f32)| matches!(s.0, Input::Stick(..));
            self.mapper.sources(Context::Match, a).filter(stick).map(|s| s.1).sum::<f32>()
        };
        let near = of_sticks(A::ZoomIn) - of_sticks(A::ZoomOut);
        if near != 0.0 {
            out.push(wheel(near * STICK_ZOOM * dt));
        }
    }
}

/// Of a split screen: one person's.
struct Slot {
    id: GamepadId,
    pos: (f64, f64),
    player: Player,
}

pub struct Pad {
    gilrs: Option<Gilrs>,
    active: Option<GamepadId>,
    last: Instant,
    /// The pointer position the pad works from (window pixels).
    pos: (f64, f64),
    /// The game's pointer at the last `set_pos`.
    seen: (f64, f64),
    /// Leftover d-pad / menu scroll, so slow pushes still scroll.
    dpad: (i8, i8),
    /// In a match that somebody has alone.
    player: Player,
    /// For each view: what counts before the keys of the match, such as the bar of a replay.
    pub before: Vec<&'static [Context]>,
    began: Instant,
    /// Split screen: the controller of each view (index = view), with its
    /// pointer. A view is taken by the controller the launcher's
    /// party seated there (`wanted`), else by the next one first used.
    slots: Vec<Option<Slot>>,
    /// The device a launcher seated at each view (`platform::party`):
    /// `pad:<guid>#<n>`, `keyboard`, or none.
    wanted: Vec<Option<String>>,
    /// Controllers of people who read theirs elsewhere, since the last
    /// [`Pad::take_handed_out`].
    handed_out: Vec<(usize, String)>,
    /// Views whose left stick points into the ring of orders instead of moving the pointer.
    pub ringing: Vec<bool>,
}

/// A controller's device id: `pad:<canonical SDL GUID>#<n>`, `n` counting
/// the connected controllers of the same model before it (in event-node
/// order on Linux).
fn device_id(g: &Gilrs, id: GamepadId) -> DeviceKey {
    let guid = hex::encode(g.gamepad(id).uuid());
    let canon = canonical_guid(&guid);
    let order = |id: GamepadId| (node_number(g, id), usize::from(id));
    let n = g
        .gamepads()
        .filter(|(other, p)| p.is_connected() && order(*other) < order(id) && canonical_guid(&hex::encode(p.uuid())) == canon)
        .count();
    DeviceKey::pad(&guid, n as u32)
}

/// An SDL controller GUID without the parts that differ between two
/// controllers of one model: the name checksum (bytes 2–3) and the driver
/// signature (bytes 14–15), when the GUID has the usual vendor/product
/// layout (bytes 6, 7, 10 and 11 zero).
pub fn canonical_guid(guid: &str) -> String {
    let g = guid.trim().to_ascii_lowercase();
    let Some(mut b) = (g.len() == 32).then(|| hex::decode(&g).ok()).flatten() else {
        return g;
    };
    if b[6] != 0 || b[7] != 0 || b[10] != 0 || b[11] != 0 {
        return g;
    }
    for i in [2, 3, 14, 15] {
        b[i] = 0;
    }
    hex::encode(b)
}

/// An input device: `pad:<guid>#<n>` or `keyboard`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceKey(pub String);

impl DeviceKey {
    pub fn pad(guid: &str, n: u32) -> DeviceKey {
        DeviceKey(format!("pad:{}#{n}", canonical_guid(guid)))
    }
    /// The model part (without `#n`).
    pub fn model(&self) -> &str {
        self.0.split_once('#').map(|(m, _)| m).unwrap_or(&self.0)
    }
}

/// The number of a controller's event node (`/dev/input/event12` → 12).
#[cfg(target_os = "linux")]
fn node_number(g: &Gilrs, id: GamepadId) -> u32 {
    use gilrs::LinuxGamepadExt;
    let pad = g.gamepad(id);
    pad.devpath().to_str().and_then(|p| p.rsplit_once("event")).and_then(|(_, n)| n.parse().ok()).unwrap_or(u32::MAX)
}

#[cfg(not(target_os = "linux"))]
fn node_number(_: &Gilrs, _: GamepadId) -> u32 {
    0
}

/// The view a newly used controller drives: the one the launcher seated it
/// at (exact id, else the same model), else the first free view nobody was
/// seated at, else one seated to another controller, else any free one
/// (the keyboard's last).
fn pick_view(wanted: &[Option<String>], free: &[bool], device: &DeviceKey) -> Option<usize> {
    let want = |v: usize| wanted.get(v).and_then(|w| w.as_deref());
    let first = |ok: &dyn Fn(usize) -> bool| (0..free.len()).find(|&v| free[v] && ok(v));
    first(&|v| want(v) == Some(device.0.as_str()))
        .or_else(|| first(&|v| want(v).is_some_and(|w| DeviceKey(w.to_string()).model() == device.model())))
        .or_else(|| first(&|v| want(v).is_none()))
        .or_else(|| first(&|v| want(v) != Some("keyboard")))
        .or_else(|| first(&|_| true))
}

/// The stick's dead zone and response curve: 0 inside, then 0..1 squared.
fn curve(v: f32) -> f32 {
    const DEAD: f32 = 0.15;
    let a = v.abs();
    if a < DEAD {
        0.0
    } else {
        let t = ((a - DEAD) / (1.0 - DEAD)).min(1.0);
        t * t * v.signum()
    }
}

fn dev() -> DeviceId {
    DeviceId::dummy()
}

fn button(b: MouseButton, down: bool) -> Action {
    Action::Event(button_event(b, down))
}

pub fn button_event(button: MouseButton, down: bool) -> WindowEvent {
    let state = if down { ElementState::Pressed } else { ElementState::Released };
    WindowEvent::MouseInput { device_id: dev(), state, button }
}

fn wheel(lines: f32) -> Action {
    Action::Event(WindowEvent::MouseWheel {
        device_id: dev(),
        delta: MouseScrollDelta::LineDelta(0.0, lines),
        phase: winit::event::TouchPhase::Moved,
    })
}

impl Pad {
    pub fn new() -> Pad {
        let gilrs = match Gilrs::new() {
            Ok(g) => Some(g),
            Err(gilrs::Error::NotImplemented(_)) => None,
            Err(e) => {
                log::warn!("controllers: {e}");
                None
            }
        };
        if let Some(g) = &gilrs {
            for (_, p) in g.gamepads() {
                log::info!("controller: {}", p.name());
            }
        }
        Pad {
            gilrs,
            active: None,
            last: Instant::now(),
            pos: (0.0, 0.0),
            seen: (0.0, 0.0),
            dpad: (0, 0),
            player: Player::default(),
            before: Vec::new(),
            began: Instant::now(),
            slots: Vec::new(),
            wanted: crate::platform::get().party().into_iter().map(|d| Some(d).filter(|d| !d.is_empty())).collect(),
            handed_out: Vec::new(),
            ringing: Vec::new(),
        }
    }

    /// A new match: who plays with what, the views' people first (empty: not
    /// known). Nothing known at all: as the launcher's party sits.
    pub fn seat(&mut self, devices: Vec<String>) {
        self.slots.clear();
        self.handed_out.clear();
        if devices.iter().any(|d| !d.is_empty()) {
            self.wanted = devices.into_iter().map(|d| Some(d).filter(|d| !d.is_empty())).collect();
        }
    }

    /// Controllers that were given to people beside the views: which of these
    /// people (from 0), and the device.
    pub fn take_handed_out(&mut self) -> Vec<(usize, String)> {
        std::mem::take(&mut self.handed_out)
    }

    /// Split screen: read every controller; each drives its own view
    /// (`sizes`: the views in pixels; pointer events are in view pixels).
    /// `others`: so many people more get a controller but read it themselves.
    pub fn poll_split(&mut self, sizes: &[(u32, u32)], others: usize, keys: &Keys) -> Vec<(usize, Action)> {
        let now = Instant::now();
        let clock = (now - self.began).as_secs_f64();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        for (slot, before) in self.slots.iter_mut().zip(self.before.iter().copied().chain(std::iter::repeat(&[][..]))) {
            slot.iter_mut().for_each(|s| s.player.before = before);
        }
        let mut out = Vec::new();
        let Some(g) = self.gilrs.as_mut() else {
            return out;
        };
        let people = sizes.len() + others;
        if self.slots.len() < people {
            self.slots.resize_with(people, || None);
        }
        while let Some(ev) = g.next_event() {
            let id = ev.id;
            let known = self.slots.iter().position(|o| o.as_ref().is_some_and(|o| o.id == id));
            match ev.event {
                EventType::Connected | EventType::Disconnected => continue,
                EventType::AxisChanged(_, v, _) if v.abs() < 0.3 && known.is_none() => continue,
                _ => {}
            }
            let slot = match known {
                Some(s) => s,
                None => {
                    let device = device_id(g, id);
                    let free: Vec<bool> = self.slots.iter().take(people).map(Option::is_none).collect();
                    let Some(v) = pick_view(&self.wanted, &free, &device) else {
                        // every view has its controller: this one is ignored
                        continue;
                    };
                    log::info!("split screen: controller {} ({}) drives view {}", g.gamepad(id).name(), device.0, v + 1);
                    if v >= sizes.len() {
                        self.handed_out.push((v - sizes.len(), device.0.clone()));
                    }
                    let size = sizes.get(v).copied().unwrap_or_default();
                    let centre = (size.0 as f64 / 2.0, size.1 as f64 / 2.0);
                    self.slots[v] = Some(Slot { id, pos: centre, player: Player::default() });
                    v
                }
            };
            self.active = Some(id);
            if slot >= sizes.len() {
                continue;
            }
            let (b, down) = match ev.event {
                EventType::ButtonPressed(b, _) => (b, true),
                EventType::ButtonReleased(b, _) => (b, false),
                _ => continue,
            };
            let Some(s) = self.slots[slot].as_mut() else { continue };
            s.player.button(b, down, keys, clock);
        }
        for (slot, s) in self.slots.iter_mut().enumerate().take(sizes.len()) {
            let Some(Slot { id, pos, player }) = s.as_mut() else { continue };
            let p = g.gamepad(*id);
            if !p.is_connected() {
                continue;
            }
            let (w, h) = sizes[slot];
            let raw = axes(&p);
            player.sticks(raw, keys, clock);
            let mut acts = Vec::new();
            let push = player.pointer();
            if self.ringing.get(slot) == Some(&true) {
                acts.push(Action::Stick(raw[0], -raw[1]));
            } else if push != (0.0, 0.0) {
                acts.push(moved(pos, push, (w, h), dt));
            }
            player.done(keys, h.max(1) as f32, dt, &mut acts);
            out.extend(acts.into_iter().map(|a| (slot, a)));
        }
        out
    }

    /// The family of the controller used last (glyph shapes and labels).
    pub fn family(&self) -> PadFamily {
        let (Some(g), Some(id)) = (self.gilrs.as_ref(), self.active) else {
            return PadFamily::default();
        };
        let p = g.gamepad(id);
        match (p.vendor_id(), p.product_id()) {
            (Some(v), Some(pr)) => PadFamily::from_ids(v, pr).unwrap_or_else(|| PadFamily::from_name(p.name())),
            _ => PadFamily::from_name(p.name()),
        }
    }

    /// Controllers present at start (input mode: show their glyphs).
    pub fn connected(&self) -> usize {
        self.gilrs.as_ref().map_or(0, |g| g.gamepads().count())
    }

    /// The game's pointer: when it moved by other means (the mouse, a
    /// touch) the pad goes on from there.
    pub fn set_pos(&mut self, x: f64, y: f64) {
        if (x, y) != self.seen {
            self.seen = (x, y);
            self.pos = (x, y);
        }
    }

    /// What people did with the controllers was not for the match.
    pub fn drop_input(&mut self) {
        self.last = Instant::now();
        self.dpad = (0, 0);
        self.player = Player::default();
        self.slots.iter_mut().flatten().for_each(|s| s.player = Player::default());
        while self.gilrs.as_mut().and_then(Gilrs::next_event).is_some() {}
    }

    /// Read the controllers. `size` is the window in pixels, `keys` what they do in a
    /// match, if there is one.
    pub fn poll(&mut self, size: (u32, u32), keys: Option<&Keys>) -> Vec<Action> {
        let now = Instant::now();
        let clock = (now - self.began).as_secs_f64();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.player.before = self.before.first().copied().unwrap_or_default();
        let mut out = Vec::new();
        let Some(g) = self.gilrs.as_mut() else {
            return out;
        };
        while let Some(ev) = g.next_event() {
            let id = ev.id;
            match ev.event {
                EventType::Connected => {
                    log::info!("controller connected: {}", g.gamepad(id).name());
                    continue;
                }
                EventType::Disconnected => {
                    if self.active == Some(id) {
                        self.active = None;
                    }
                    continue;
                }
                EventType::AxisChanged(_, v, _) if v.abs() < 0.3 && self.active != Some(id) => {
                    // drift of a pad nobody holds
                    continue;
                }
                _ => {}
            }
            if self.active != Some(id) {
                self.active = Some(id);
                self.dpad = (0, 0);
                self.player = Player::default();
            }
            let (b, down) = match ev.event {
                EventType::ButtonPressed(b, _) => (b, true),
                EventType::ButtonReleased(b, _) => (b, false),
                _ => continue,
            };
            raw_actions(b, down, &mut out);
            match keys {
                Some(keys) => self.player.button(b, down, keys, clock),
                None => button_actions(b, down, &mut self.dpad, &mut out),
            }
        }
        let Some(id) = self.active else {
            return out;
        };
        let p = g.gamepad(id);
        let h = size.1.max(1) as f32;
        let raw = axes(&p);
        let Some(keys) = keys else {
            self.player = Player::default();
            let push = (curve(raw[0]), -curve(raw[1]));
            if push != (0.0, 0.0) {
                out.push(moved(&mut self.pos, push, size, dt));
            }
            // right stick and d-pad: scroll
            let (rx, ry) = (curve(raw[2]) + f32::from(self.dpad.0) * DPAD, -curve(raw[3]) + f32::from(self.dpad.1) * DPAD);
            if rx != 0.0 || ry != 0.0 {
                out.push(Action::Pan([rx, ry], 1.2 * h * dt, dt));
            }
            return out;
        };
        self.dpad = (0, 0);
        self.player.sticks(raw, keys, clock);
        let push = self.player.pointer();
        if self.ringing.first() == Some(&true) {
            out.push(Action::Stick(raw[0], -raw[1]));
        } else if push != (0.0, 0.0) {
            out.push(moved(&mut self.pos, push, size, dt));
        }
        self.player.done(keys, h, dt, &mut out);
        out
    }
}

/// Left x and y, right x and y; up is positive.
fn axes(p: &gilrs::Gamepad) -> [f32; 4] {
    [Axis::LeftStickX, Axis::LeftStickY, Axis::RightStickX, Axis::RightStickY].map(|a| p.value(a))
}

/// The pointer goes on: a full push crosses the screen in ~0.8 s.
fn moved(pos: &mut (f64, f64), (x, y): (f32, f32), size: (u32, u32), dt: f32) -> Action {
    let speed = 1.25 * size.1.max(1) as f32 * dt;
    pos.0 = (pos.0 + f64::from(x * speed)).clamp(0.0, f64::from(size.0.saturating_sub(1)));
    pos.1 = (pos.1 + f64::from(y * speed)).clamp(0.0, f64::from(size.1.saturating_sub(1)));
    Action::Event(WindowEvent::CursorMoved { device_id: dev(), position: PhysicalPosition::new(pos.0, pos.1) })
}

/// The button itself, for a menu over the game that knows what it is for.
fn raw_actions(b: Button, down: bool, out: &mut Vec<Action>) {
    if let Some(k) = kit_button(b) {
        out.push(Action::Button(k, down));
    }
    match b {
        Button::DPadUp if down => out.push(Action::Nav(-1)),
        Button::DPadDown if down => out.push(Action::Nav(1)),
        Button::DPadLeft if down => out.push(Action::NavX(-1)),
        Button::DPadRight if down => out.push(Action::NavX(1)),
        _ => {}
    }
}

/// What a button press or release does outside a match; the d-pad's held
/// direction goes into `dpad` (it scrolls).
fn button_actions(b: Button, down: bool, dpad: &mut (i8, i8), out: &mut Vec<Action>) {
    match b {
        Button::South | Button::RightTrigger2 => out.push(button(MouseButton::Left, down)),
        Button::East | Button::LeftTrigger2 => out.push(button(MouseButton::Right, down)),
        Button::LeftTrigger if down => out.push(wheel(-1.0)),
        Button::RightTrigger if down => out.push(wheel(1.0)),
        Button::Start if down => out.push(Action::Escape),
        Button::Select if down => out.push(Action::ToggleFullscreen),
        Button::DPadUp => dpad.1 = if down { -1 } else { 0 },
        Button::DPadDown => dpad.1 = if down { 1 } else { 0 },
        Button::DPadLeft => dpad.0 = if down { -1 } else { 0 },
        Button::DPadRight => dpad.0 = if down { 1 } else { 0 },
        _ => {}
    }
}

/// Running in a gamescope session: the Steam Deck's Gaming Mode (or Steam's
/// Big Picture on a gamescope desktop).
pub fn gaming_mode() -> bool {
    let set = |k: &str| std::env::var(k).is_ok_and(|v| !v.is_empty() && v != "0");
    set("SteamGamepadUI")
        || set("GAMESCOPE_WAYLAND_DISPLAY")
        || std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|v| v.eq_ignore_ascii_case("gamescope"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_has_a_dead_zone_and_keeps_the_sign() {
        assert_eq!(curve(0.1), 0.0);
        assert_eq!(curve(-0.14), 0.0);
        assert!(curve(0.5) > 0.0 && curve(0.5) < 0.5);
        assert!(curve(-0.5) < 0.0);
        assert_eq!(curve(1.0), 1.0);
        assert_eq!(curve(-1.0), -1.0);
    }

    #[test]
    fn party_seats_controllers_to_their_views() {
        use DeviceKey as DeviceId;
        // SDL GUID with a name CRC in bytes 2-3: a launcher writes it canonical
        let sdl = "0300d3a45e0400008e02000014010000";
        let canon = canonical_guid(sdl);
        let wanted = vec![Some("keyboard".to_string()), Some(format!("pad:{canon}#0")), Some(format!("pad:{canon}#1")), None];
        let free = vec![true, true, true, true];
        // the second controller of that model drives view 3 (its party seat)
        assert_eq!(pick_view(&wanted, &free, &DeviceId::pad(sdl, 1)), Some(2));
        assert_eq!(pick_view(&wanted, &free, &DeviceId::pad(sdl, 0)), Some(1));
        // a third one of the same model: the same model, so the next free of them, else the unseated view
        let free = vec![true, false, false, true];
        assert_eq!(pick_view(&wanted, &free, &DeviceId::pad(sdl, 2)), Some(3));
        // an unknown controller never takes the keyboard's view while another is free
        let other = "03000000de280000ff11000001000000";
        assert_eq!(pick_view(&wanted, &free, &DeviceId::pad(other, 0)), Some(3));
        let free = vec![true, false, false, false];
        assert_eq!(pick_view(&wanted, &free, &DeviceId::pad(other, 0)), Some(0));
        assert_eq!(pick_view(&wanted, &[false, false, false, false], &DeviceId::pad(other, 0)), None);
        // no party: views in the order the controllers are first used
        assert_eq!(pick_view(&[], &[true, true], &DeviceId::pad(other, 0)), Some(0));
        assert_eq!(pick_view(&[], &[false, true], &DeviceId::pad(other, 0)), Some(1));
    }
}
