//! Everything together: once per frame, [`Input::update`] turns what the
//! devices report into what each player does.

use crate::{
    action::{Action, Actions, Context},
    bindings::{Bindings, Heard, Listener, Slot},
    chord::Chord,
    device::{DeviceId, DeviceKind, Event, EventKind, KEYBOARD, MOUSE, MouseButton, TOUCH, TouchPhase},
    devices::{Devices, Rumble},
    entry::Entry,
    feel::{Pointer, PointerFeel, Rect},
    hints::{HintTracker, Hints, Using},
    key::{Key, Mods},
    kind::PadKind,
    mapper::{Act, Mapper, POINTER, PadFeel, swap_confirm},
    seat::{KeyboardMouse, MAX_SEATS, SeatEvent, Seats},
    touch::{Gesture, Touch},
};

/// The buttons of the controller somebody uses that confirm and go back in menus, for pictures of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuSigns {
    pub kind: PadKind,
    pub take: Option<Chord>,
    pub back: Option<Chord>,
}

/// One player's part of the window for this frame.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// In window pixels.
    pub rect: Rect,
    /// What the player's keys mean now, the most important first.
    pub contexts: Vec<Context>,
    /// Things near the pointer that can be clicked; a controller's pointer
    /// slows down there.
    pub targets: Vec<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Act(Act),
    /// The player's pointer is here now, in window pixels. `warp`: the
    /// system's own pointer should be put there too.
    Pointer { x: f32, y: f32, warp: bool },
    /// Typed, while `Context::Text` is active.
    Text(String),
    /// The same from the keyboard on the screen of a phone, besides letters.
    Entry(Entry),
    /// While somebody writes a long text ([`Input::writes`]): a key went down, or is held.
    /// `ch`: what it types on this keyboard.
    Key { key: Key, ch: Option<char>, mods: Mods },
    /// Other button pictures from now on.
    Hints(Hints),
    Seat(SeatEvent),
    /// While listening for a new key (`Input::listen`).
    Heard(Heard),
}

/// The state of one player's input.
pub struct Player {
    pub mapper: Mapper,
    pub pointer: Pointer,
    pub bindings: Bindings,
    pub touch: Touch,
    hints: HintTracker,
    shown: Hints,
    /// For an action of this context.
    listener: Option<(Listener, Context)>,
    /// Mouse buttons held: the shared pointer stays with this player.
    held: Vec<(DeviceId, MouseButton)>,
}

pub struct Input {
    pub devices: Devices,
    pub seats: Seats,
    pub actions: Actions,
    pub feel: PointerFeel,
    /// The game can put the system's pointer somewhere (not on Wayland, and
    /// phones have none).
    pub can_warp: bool,
    /// Somebody writes a text of many lines: keys come as [`Out::Key`] and do nothing else, but
    /// for F1 to F24.
    pub writes: bool,
    players: Vec<Player>,
    phone: bool,
    /// Which player the shared pointer is with.
    shared: Option<usize>,
    /// The same for each finger on a shared touch screen.
    fingers: Vec<(u64, usize)>,
    /// The player each device's last event went to.
    routes: Vec<Option<usize>>,
    before: Option<f64>,
}

const SCROLL: [Action; 4] = [Action::ScrollUp, Action::ScrollDown, Action::ScrollLeft, Action::ScrollRight];
const TURN: [Action; 4] = [Action::TiltUp, Action::TiltDown, Action::TurnLeft, Action::TurnRight];

impl Input {
    /// `touch`: a phone or tablet, where nobody expects button pictures.
    pub fn new(devices: Devices, bindings: Bindings, touch: bool) -> Input {
        let player = || Player {
            mapper: Mapper::default(),
            pointer: Pointer::default(),
            bindings: bindings.clone(),
            touch: Touch::default(),
            hints: HintTracker::new(touch),
            shown: Hints::None,
            listener: None,
            held: Vec::new(),
        };
        Input {
            devices,
            seats: Seats::default(),
            actions: Actions::new(),
            feel: PointerFeel::default(),
            can_warp: true,
            writes: false,
            players: (0..MAX_SEATS).map(|_| player()).collect(),
            phone: touch,
            shared: None,
            fingers: Vec::new(),
            routes: Vec::new(),
            before: None,
        }
    }

    /// The same as `touch` of [`Input::new`], for whoever learns it later.
    pub fn set_phone(&mut self, phone: bool) {
        if self.phone != phone {
            self.phone = phone;
            self.players.iter_mut().for_each(|p| p.hints = HintTracker::new(phone));
        }
    }

    /// Whether the last thing this person did was with a finger on the screen.
    pub fn by_finger(&self, seat: usize) -> bool {
        self.seats.last(seat) == Some(TOUCH)
    }

    /// This player uses their fingers. On a phone that is so before the first touch, else
    /// everything would change its place under the finger of the first tap; and its keyboard
    /// (letters on the screen, the button "back") does not change it.
    pub fn is_touch(&self, seat: usize) -> bool {
        match self.seats.last(seat) {
            None => self.phone,
            Some(KEYBOARD) if self.phone => true,
            Some(device) => device == TOUCH,
        }
    }

    /// Panics if there is no such seat (`MAX_SEATS`).
    pub fn player(&self, seat: usize) -> &Player {
        &self.players[seat]
    }

    pub fn player_mut(&mut self, seat: usize) -> &mut Player {
        &mut self.players[seat]
    }

    pub fn hints(&self, seat: usize) -> Hints {
        self.players[seat].shown
    }

    /// The next key, button or stick of this player is not an action but the
    /// answer (`Out::Heard`), for an action of this context.
    pub fn listen(&mut self, seat: usize, slot: Slot, context: Context, now: f64) {
        self.players[seat].listener = Some((Listener::start(slot, now), context));
    }

    pub fn stop_listening(&mut self, seat: usize) {
        self.players[seat].listener = None;
    }

    /// Shake the controller this player holds, if that is what they use now.
    pub fn rumble(&mut self, seat: usize, r: Rumble) {
        if let Using::Pad(d) = self.players[seat].hints.using() {
            self.devices.rumble(d, r);
        }
    }

    /// The chord whose picture belongs next to an action right now; `None`
    /// with mouse or touch, or if the action has none.
    pub fn hint(&self, seat: usize, c: Context, a: Action) -> Option<Chord> {
        let slot = match self.players[seat].shown {
            Hints::None => return None,
            Hints::Keys => Slot::KeysAndMouse,
            Hints::Pad(_) => Slot::Pad,
        };
        self.players[seat].bindings.hint(c, a, slot).map(|chord| self.printed(seat, c, chord))
    }

    /// What confirms and goes back in menus, if this player uses a controller now.
    pub fn menu_signs(&self, seat: usize) -> Option<MenuSigns> {
        let Hints::Pad(kind) = self.players.get(seat)?.shown else { return None };
        let of = |a| self.hint(seat, Context::Menu, a);
        Some(MenuSigns { kind, take: of(Action::Confirm), back: of(Action::Back) })
    }

    /// The key or mouse button for an action for somebody at a desk, who sees no pictures of
    /// buttons while they use the mouse.
    pub fn mouse_hint(&self, seat: usize, c: Context, a: Action) -> Option<Chord> {
        let p = &self.players[seat];
        let at_desk = matches!(p.hints.using(), Using::Mouse | Using::Keys);
        at_desk.then(|| p.bindings.hint(c, a, Slot::KeysAndMouse)).flatten()
    }

    /// A chord as this player has to press it: on controllers whose right
    /// button confirms, "confirm" and "back" have changed places.
    pub fn printed(&self, seat: usize, c: Context, chord: Chord) -> Chord {
        let swap = match self.players[seat].hints.using() {
            Using::Pad(d) => self.devices.confirms_right(d),
            _ => false,
        };
        if swap { Chord { input: swap_confirm(c, chord.input), ..chord } } else { chord }
    }

    /// Where a player pushes the map, each −1 to 1 (keys and sticks).
    pub fn scroll(&self, seat: usize) -> (f32, f32) {
        self.direction(seat, SCROLL)
    }

    /// Zooming in (positive) or out by a held key or stick; the wheel comes
    /// as `Phase::Step`.
    pub fn zoom(&self, seat: usize) -> f32 {
        self.amount(seat, Action::ZoomIn) - self.amount(seat, Action::ZoomOut)
    }

    /// Turning the view to the right (positive) or left and tilting it up (positive) or down by a
    /// held key or stick, where the land is seen in 3D.
    pub fn turn(&self, seat: usize) -> (f32, f32) {
        let (right, down) = self.direction(seat, TURN);
        (right, -down)
    }

    /// Where a round menu is pointed to by keys or sticks.
    pub fn wheel(&self, seat: usize) -> (f32, f32) {
        self.players[seat].mapper.direction(Context::Radial, [Action::Up, Action::Down, Action::Left, Action::Right])
    }

    fn amount(&self, seat: usize, a: Action) -> f32 {
        let m = &self.players[seat].mapper;
        [Context::Match, Context::Editor].into_iter().map(|c| m.amount(c, a)).fold(0.0, f32::max)
    }

    fn direction(&self, seat: usize, [up, down, left, right]: [Action; 4]) -> (f32, f32) {
        let v = |a| self.amount(seat, a);
        (v(right) - v(left), v(down) - v(up))
    }

    /// Take in what happened. `now`: seconds from any start; `views`: by
    /// seat, without a view a player has no pointer.
    pub fn update(&mut self, now: f64, views: &[View]) -> Vec<(usize, Out)> {
        let dt = self.before.map_or(0.0, |b| (now - b).clamp(0.0, 0.1)) as f32;
        self.before = Some(now);
        let mut out = Vec::new();
        let mut acts = Vec::new();
        for (seat, p) in self.players.iter_mut().enumerate() {
            let none = View::default();
            let view = views.get(seat).unwrap_or(&none);
            p.pointer.set_area(view.rect);
            p.touch.set_height(view.rect.h);
            p.touch.pass(dt.into());
            p.mapper.set_contexts(&view.contexts, &mut acts);
            let mut gestures = Vec::new();
            p.touch.set_contexts(&view.contexts, &mut gestures);
            acts.extend(gestures.into_iter().filter_map(|g| if let Gesture::Act(a) = g { Some(a) } else { None }));
            pass(seat, &mut acts, &mut out);
        }
        for e in self.devices.poll() {
            self.event(&e, now, views, &mut out);
        }
        let mut seats = Vec::new();
        self.seats.update(now, &mut seats);
        if self.seats.known && !self.seats.single {
            self.seats.seat_known(&self.devices, &mut seats);
        }
        self.seat_events(seats, &mut out);
        for seat in 0..self.players.len() {
            self.frame(seat, now, dt, views, &mut out);
        }
        out
    }

    fn seat_events(&mut self, events: Vec<(usize, SeatEvent)>, out: &mut Vec<(usize, Out)>) {
        for (seat, e) in events {
            if e == SeatEvent::Left {
                // whoever sits down here next starts afresh
                let p = &mut self.players[seat];
                let mut acts = Vec::new();
                p.mapper.clear(&mut acts);
                pass(seat, &mut acts, out);
                p.listener = None;
                p.held.clear();
                p.hints = HintTracker::new(self.phone);
            }
            out.push((seat, Out::Seat(e)));
        }
    }

    /// Shared devices: whose view the pointer or the finger is in.
    fn share(&mut self, e: &Event, is_mouse: bool, views: &[View]) {
        let at = |x: f32, y: f32| views.iter().position(|v| v.rect.contains(x, y));
        match e.kind {
            EventKind::Cursor { x, y, .. } => {
                let busy = self.shared.is_some_and(|s| !self.players[s].held.is_empty());
                if !busy {
                    self.shared = at(x, y).or(self.shared);
                }
            }
            EventKind::Touch { finger, phase: TouchPhase::Down, x, y } => {
                self.fingers.retain(|f| f.0 != finger);
                self.fingers.extend(at(x, y).map(|s| (finger, s)));
            }
            _ if is_mouse && e.device != MOUSE => self.shared = self.seats.seat_of(e.device).or(self.shared),
            _ => {}
        }
        self.seats.point_at(self.shared);
    }

    fn event(&mut self, e: &Event, now: f64, views: &[View], out: &mut Vec<(usize, Out)>) {
        let info = self.devices.get(e.device);
        let (is_pad, is_mouse) =
            info.map_or((false, false), |i| (i.kind == DeviceKind::Pad, i.kind == DeviceKind::Mouse));
        let kind = info.map(|i| i.pad).unwrap_or_default();
        let shared = self.seats.keyboard_mouse == KeyboardMouse::Shared && !self.seats.single;
        if shared {
            self.share(e, is_mouse, views);
        }
        let finger = match e.kind {
            EventKind::Touch { finger, .. } if shared => self.fingers.iter().find(|f| f.0 == finger).map(|f| f.1),
            _ => None,
        };
        let mut events = Vec::new();
        let seat = match finger.filter(|s| self.seats.is_taken(*s)) {
            Some(s) => Some(s),
            None => self.seats.event(e, &self.devices, now, &mut events),
        };
        if seat.is_none() {
            // the press that got them in also says what they play with
            for (s, _) in &events {
                self.players[*s].hints.event(e, kind, now);
            }
        }
        self.seat_events(events, out);
        let Some(seat) = seat else { return };

        // a device that serves someone else now lets go of what it held there
        let d = e.device.0 as usize;
        if self.routes.len() <= d {
            self.routes.resize(d + 1, None);
        }
        let mut acts = Vec::new();
        if let Some(old) = self.routes[d].replace(seat)
            && old != seat
            && e.device != TOUCH
        {
            self.players[old].mapper.forget(e.device, &mut acts);
            self.players[old].held.retain(|h| h.0 != e.device);
            pass(old, &mut acts, out);
        }

        let p = &mut self.players[seat];
        p.hints.event(e, kind, now);
        let confirm_right = is_pad && self.devices.confirms_right(e.device);
        if is_pad {
            let s = self.devices.pad_settings(e.device);
            let feel = PadFeel { dead_left: s.dead_left, dead_right: s.dead_right, confirm_right, speed: s.speed };
            p.mapper.set_pad(e.device, feel);
        }
        if let Some((l, context)) = &mut p.listener {
            let mut heard = l.event(e);
            if let (Heard::Chord(c), true) = (&mut heard, confirm_right) {
                c.input = swap_confirm(*context, c.input);
            }
            if heard != Heard::Nothing {
                p.listener = None;
                p.mapper.block();
                out.push((seat, Out::Heard(heard)));
            }
            // what was pressed before still has to end, and sticks have to
            // be known; the rest was the answer
            let press = matches!(
                e.kind,
                EventKind::Key { down: true, .. }
                    | EventKind::Button { down: true, .. }
                    | EventKind::Pad { down: true, .. }
                    | EventKind::Wheel { .. }
                    | EventKind::Text(_)
                    | EventKind::Entry(_)
                    | EventKind::Touch { .. }
            );
            if press {
                return;
            }
        }
        // (what goes up was pressed before, and the mapper waits for it)
        if self.writes
            && let EventKind::Key { key, ch, down: true, .. } = e.kind
            && !(Key::F1..=Key::F24).contains(&key)
        {
            let mods = Mods::ALL.iter().filter(|m| self.devices.holds(m.0)).fold(Mods::NONE, |all, m| all.with(m.0));
            if !key.is_modifier() {
                out.push((seat, Out::Key { key, ch, mods }));
            }
            return;
        }
        let mut place = |p: &mut Player, x: f32, y: f32| {
            p.pointer.place(x, y);
            out.push((seat, Out::Pointer { x: p.pointer.x, y: p.pointer.y, warp: false }));
        };
        match &e.kind {
            EventKind::Disconnected => p.mapper.forget(e.device, &mut acts),
            EventKind::Cursor { x, y, .. } => place(p, *x, *y),
            EventKind::Motion { dx, dy } => {
                let k = self.devices.pad_settings(e.device).speed;
                let (x, y) = (p.pointer.x + dx * k, p.pointer.y + dy * k);
                place(p, x, y);
            }
            EventKind::Text(t) => {
                if views.get(seat).is_some_and(|v| v.contexts.contains(&Context::Text)) {
                    out.push((seat, Out::Text(t.clone())));
                }
            }
            EventKind::Entry(e) => {
                if views.get(seat).is_some_and(|v| v.contexts.contains(&Context::Text)) {
                    out.push((seat, Out::Entry(*e)));
                }
            }
            EventKind::Touch { finger, phase, x, y } => {
                let mut gestures = Vec::new();
                p.touch.event(*finger, *phase, *x, *y, &mut gestures);
                for g in gestures {
                    match g {
                        Gesture::Point(x, y) => {
                            p.pointer.place(x, y);
                            out.push((seat, Out::Pointer { x: p.pointer.x, y: p.pointer.y, warp: false }));
                        }
                        Gesture::Act(a) => out.push((seat, Out::Act(a))),
                    }
                }
            }
            EventKind::Button { button, down } => {
                p.held.retain(|h| *h != (e.device, *button));
                if *down {
                    p.held.push((e.device, *button));
                }
            }
            _ => {}
        }
        p.mapper.event(e, &p.bindings, now, &mut acts);
        pass(seat, &mut acts, out);
    }

    /// The system's pointer is this player's.
    pub fn has_mouse(&self, seat: usize) -> bool {
        let own = if self.is_mouse_shared() { self.shared == Some(seat) } else { self.seats.single || self.seats.devices(seat).contains(&MOUSE) };
        own && !self.devices.several_mice()
    }

    /// One mouse serves whoever's view it is in.
    fn is_mouse_shared(&self) -> bool {
        self.seats.keyboard_mouse == KeyboardMouse::Shared && !self.seats.single
    }

    fn frame(&mut self, seat: usize, now: f64, dt: f32, views: &[View], out: &mut Vec<(usize, Out)>) {
        let warps = self.can_warp && !self.is_mouse_shared() && self.has_mouse(seat);
        let p = &mut self.players[seat];
        if let Some((l, _)) = &p.listener {
            if l.update(now) == Heard::Cancelled {
                p.listener = None;
                out.push((seat, Out::Heard(Heard::Cancelled)));
            }
        } else {
            let mut acts = Vec::new();
            p.mapper.update(&p.bindings, now, &mut acts);
            pass(seat, &mut acts, out);
        }
        // the pointer follows sticks and, for a keyboard alone, keys
        if let Some(view) = views.get(seat) {
            let (push, speed) = p.mapper.pointer();
            let feel = PointerFeel { speed: self.feel.speed * speed, ..self.feel };
            if p.pointer.push(push, dt, &feel, &view.targets) {
                let (x, y) = (p.pointer.x, p.pointer.y);
                if warps {
                    self.devices.warped(x, y);
                }
                out.push((seat, Out::Pointer { x, y, warp: warps }));
            }
        }
        // the player may have chosen other pictures meanwhile
        if let Using::Pad(d) = p.hints.using()
            && let Some(i) = self.devices.get(d)
        {
            p.hints.set_kind(d, i.pad);
        }
        let hints = p.hints.hints();
        if hints != p.shown {
            p.shown = hints;
            out.push((seat, Out::Hints(hints)));
        }
    }
}

/// What a player did, without the pushes that end in their pointer.
fn pass(seat: usize, acts: &mut Vec<Act>, out: &mut Vec<(usize, Out)>) {
    out.extend(acts.drain(..).filter(|a| !POINTER.contains(&a.action)).map(|a| (seat, Out::Act(a))));
}
