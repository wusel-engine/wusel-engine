//! Who is player 1 to 12, and with which device.
//!
//! A seat keeps its devices: a controller that is unplugged leaves the seat
//! waiting, and the same controller, or another one that is not in use,
//! takes it over again.

use crate::{
    device::{DeviceId, DeviceInfo, DeviceKind, Event, EventKind, KEYBOARD, MOUSE, MouseButton, PadButton},
    devices::Devices,
    key::Key,
};

pub const MAX_SEATS: usize = 12;

/// How keyboard and mouse are divided among the players of one screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardMouse {
    /// One player has both. With several mice, the keyboard belongs to the
    /// first of them.
    #[default]
    Together,
    /// The keyboard is one player, the mouse another.
    Split,
    /// They serve whoever's view the pointer is in, and with several mice
    /// the keyboard serves the player whose mouse was used last.
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatEvent {
    Joined(DeviceId),
    Left,
    /// The device this player used last is gone: time to pause.
    Lost(DeviceId),
    /// They have a device again.
    Returned(DeviceId),
}

#[derive(Clone, Debug, Default)]
struct Seat {
    devices: Vec<DeviceId>,
    last: Option<DeviceId>,
    /// No device, or not the one that was used.
    waiting: bool,
    /// The launcher's name for the device that shall sit here.
    wanted: String,
    /// "Back" is held since.
    leaving: Option<(DeviceId, f64)>,
}

/// All seats, counted from 0. In single mode every device drives seat 0;
/// the other seats are kept for later (main menu between two matches).
#[derive(Clone, Debug)]
pub struct Seats {
    seats: Vec<Option<Seat>>,
    alone: Seat,
    pub single: bool,
    /// Who presses a button takes a free seat.
    pub open: bool,
    /// While `open`: holding "back" gives the seat up.
    pub hold_to_leave: bool,
    pub keyboard_mouse: KeyboardMouse,
    /// How many may play here.
    pub limit: usize,
    /// Only the devices that a seat was told to want ([`Self::reserve`],
    /// [`Self::want`]) may sit down: somebody else hands them out.
    pub strict: bool,
    /// Nobody has to press a button for a seat that wants their device.
    pub known: bool,
    /// The view the shared pointer is in.
    pointed: Option<usize>,
}

/// Seconds to hold "back" for leaving.
const LEAVE: f64 = 1.0;

impl Default for Seats {
    fn default() -> Self {
        Seats {
            seats: vec![None; MAX_SEATS],
            alone: Seat::default(),
            single: true,
            open: false,
            hold_to_leave: true,
            keyboard_mouse: KeyboardMouse::Together,
            limit: MAX_SEATS,
            strict: false,
            known: false,
            pointed: None,
        }
    }
}

/// A press that says "me too": "confirm" or the start button, not "back".
fn asks_to_join(e: &Event, devices: &Devices) -> bool {
    match &e.kind {
        EventKind::Pad { button, down: true } => {
            let confirm = if devices.confirms_right(e.device) { PadButton::East } else { PadButton::South };
            *button == confirm || *button == PadButton::Menu
        }
        EventKind::Button { button: MouseButton::Left, down: true } => true,
        EventKind::Key { key: Key::Enter | Key::NumpadEnter | Key::Space, down: true, repeat: false, .. } => true,
        EventKind::Touch { phase, .. } => *phase == crate::device::TouchPhase::Down,
        _ => false,
    }
}

fn is_use(kind: &EventKind) -> bool {
    match kind {
        EventKind::Key { down, .. } | EventKind::Button { down, .. } | EventKind::Pad { down, .. } => *down,
        EventKind::Axis { value, .. } => value.abs() > 0.6,
        EventKind::Cursor { .. } | EventKind::Motion { .. } | EventKind::Touch { .. } | EventKind::Wheel { .. } => true,
        _ => false,
    }
}

impl Seats {
    pub fn is_taken(&self, seat: usize) -> bool {
        if self.single { seat == 0 } else { self.seats.get(seat).is_some_and(Option::is_some) }
    }

    pub fn taken(&self) -> impl Iterator<Item = usize> {
        (0..MAX_SEATS).filter(|s| self.is_taken(*s))
    }

    /// The player sits here without a device that works.
    pub fn is_waiting(&self, seat: usize) -> bool {
        self.seat(seat).is_some_and(|s| s.waiting)
    }

    pub fn devices(&self, seat: usize) -> &[DeviceId] {
        self.seat(seat).map_or(&[], |s| &s.devices)
    }

    /// The device this player used last.
    pub fn last(&self, seat: usize) -> Option<DeviceId> {
        self.seat(seat)?.last
    }

    fn seat(&self, seat: usize) -> Option<&Seat> {
        if self.single { (seat == 0).then_some(&self.alone) } else { self.seats.get(seat)?.as_ref() }
    }

    fn seat_mut(&mut self, seat: usize) -> Option<&mut Seat> {
        if self.single { (seat == 0).then_some(&mut self.alone) } else { self.seats.get_mut(seat)?.as_mut() }
    }

    /// Which player a device belongs to at the moment.
    pub fn seat_of(&self, device: DeviceId) -> Option<usize> {
        if self.single {
            return Some(0);
        }
        if self.keyboard_mouse == KeyboardMouse::Shared
            && (device == KEYBOARD || device == MOUSE)
            && let Some(p) = self.pointed.filter(|p| self.is_taken(*p))
        {
            return Some(p);
        }
        self.owner(device)
    }

    fn owner(&self, device: DeviceId) -> Option<usize> {
        self.seats.iter().position(|s| s.as_ref().is_some_and(|s| s.devices.contains(&device)))
    }

    /// For `Shared`: the view the system's pointer is in, or that of the
    /// mouse used last.
    pub fn point_at(&mut self, seat: Option<usize>) {
        self.pointed = seat;
    }

    /// Players a launcher has seated already, by the names of their devices
    /// (`Devices::launcher_name`; empty: not known). They get their seat as
    /// soon as the device is used; other devices fill what is left.
    pub fn reserve(&mut self, names: &[String]) {
        for (seat, name) in self.seats.iter_mut().zip(names) {
            if seat.is_none() {
                *seat = Some(Seat { waiting: true, wanted: name.clone(), ..Seat::default() });
            }
        }
    }

    /// The device a reserved seat is for; what it has already stays.
    pub fn want(&mut self, seat: usize, name: &str) {
        if let Some(s) = self.seats.get_mut(seat).and_then(Option::as_mut) {
            s.wanted = name.to_string();
        }
    }

    /// With [`Self::known`]: who waits for a device that is here gets it.
    pub fn seat_known(&mut self, devices: &Devices, out: &mut Vec<(usize, SeatEvent)>) {
        for seat in 0..self.seats.len() {
            let Some(s) = self.seats[seat].as_ref().filter(|s| !s.wanted.is_empty() && self.gone(s, devices)) else {
                continue;
            };
            let here = |d: &&DeviceInfo| d.connected && self.owner(d.id).is_none();
            let wanted = |d: &&DeviceInfo| self.name(d.id, devices) == s.wanted;
            if let Some(device) = devices.list().filter(here).find(wanted).map(|d| d.id) {
                self.sit(seat, device, devices, out);
            }
        }
    }

    /// What a player sits here with, for [`Self::reserve`] in another match;
    /// empty if nobody can tell.
    pub fn device_name(&self, seat: usize, devices: &Devices) -> String {
        let own = self.seat(seat).filter(|_| !self.single).and_then(|s| s.last.or(s.devices.first().copied()));
        own.map(|d| self.name(d, devices)).unwrap_or_default()
    }

    /// A device's name as launchers write it: they count the mouse as part of
    /// the keyboard's player.
    fn name(&self, device: DeviceId, devices: &Devices) -> String {
        match devices.launcher_name(device) {
            n if n == "mouse" && self.keyboard_mouse != KeyboardMouse::Split => "keyboard".to_string(),
            n => n,
        }
    }

    /// The seat for a device that has none.
    fn pick(&self, device: DeviceId, devices: &Devices) -> Option<usize> {
        let name = self.name(device, devices);
        if self.strict {
            return self.seats.iter().position(|s| s.as_ref().is_some_and(|s| s.wanted == name));
        }
        let model = |n: &str| n.split('#').next().unwrap_or_default().to_string();
        let first = |ok: &dyn Fn(&Seat) -> bool| {
            self.seats.iter().position(|s| s.as_ref().is_some_and(|s| s.waiting && self.gone(s, devices) && ok(s)))
        };
        let kind = |d: &DeviceId| devices.get(*d).map(|i| i.kind);
        first(&|s| s.wanted == name)
            .or_else(|| first(&|s| s.wanted.contains('#') && model(&s.wanted) == model(&name)))
            .or_else(|| first(&|s| s.wanted.is_empty() && s.devices.iter().any(|d| kind(d) == kind(&device))))
            .or_else(|| first(&|s| s.wanted.is_empty()))
            .or_else(|| {
                let free = self.seats.iter().take(self.limit).position(Option::is_none);
                free.filter(|_| self.open && self.taken().count() < self.limit)
            })
            .or_else(|| first(&|s| s.wanted != "keyboard"))
            .or_else(|| first(&|_| true))
    }

    /// None of its devices works any more.
    fn gone(&self, s: &Seat, devices: &Devices) -> bool {
        !s.devices.iter().any(|d| devices.get(*d).is_some_and(|i| i.connected))
    }

    /// Put a device into a seat, with what belongs to it.
    pub fn sit(&mut self, seat: usize, device: DeviceId, devices: &Devices, out: &mut Vec<(usize, SeatEvent)>) {
        if seat >= MAX_SEATS {
            return;
        }
        for s in self.seats.iter_mut().flatten() {
            s.devices.retain(|d| *d != device);
        }
        let several = devices.several_mice();
        let mut add = vec![device];
        if self.keyboard_mouse == KeyboardMouse::Together {
            let is_mouse = devices.get(device).is_some_and(|d| d.kind == DeviceKind::Mouse);
            if device == KEYBOARD && !several && self.owner(MOUSE).is_none() {
                add.push(MOUSE);
            } else if is_mouse && self.owner(KEYBOARD).is_none() {
                add.push(KEYBOARD);
            }
        }
        let new = self.seats[seat].is_none();
        let s = self.seats[seat].get_or_insert_default();
        let was_waiting = s.waiting && !s.devices.is_empty();
        // a replacement: what it replaces may join again as someone else
        s.devices.retain(|d| devices.get(*d).is_some_and(|i| i.connected));
        s.devices.extend(add);
        s.last = Some(device);
        s.waiting = false;
        out.push((seat, if new || !was_waiting { SeatEvent::Joined(device) } else { SeatEvent::Returned(device) }));
    }

    pub fn leave(&mut self, seat: usize, out: &mut Vec<(usize, SeatEvent)>) {
        if self.seats.get_mut(seat).and_then(Option::take).is_some() {
            out.push((seat, SeatEvent::Left));
        }
    }

    pub fn swap(&mut self, a: usize, b: usize) {
        if a < MAX_SEATS && b < MAX_SEATS {
            self.seats.swap(a, b);
        }
    }

    /// Everybody leaves.
    pub fn clear(&mut self) {
        self.seats.fill(None);
        self.pointed = None;
    }

    /// The player an event belongs to. `None`: nobody's, or a press that was
    /// used up for joining.
    pub fn event(&mut self, e: &Event, devices: &Devices, now: f64, out: &mut Vec<(usize, SeatEvent)>) -> Option<usize> {
        let Some(seat) = self.seat_of(e.device) else {
            if !asks_to_join(e, devices) {
                return None;
            }
            // a mouse next to a player who has only the keyboard so far
            let is_mouse = devices.get(e.device).is_some_and(|d| d.kind == DeviceKind::Mouse);
            let has_mouse = |s: usize| {
                self.devices(s).iter().any(|d| devices.get(*d).is_some_and(|i| i.kind == DeviceKind::Mouse && i.connected))
            };
            if is_mouse
                && self.keyboard_mouse == KeyboardMouse::Together
                && let Some(s) = self.owner(KEYBOARD).filter(|s| !has_mouse(*s))
            {
                if let Some(s) = self.seat_mut(s) {
                    s.devices.push(e.device);
                }
                return Some(s);
            }
            if let Some(s) = self.pick(e.device, devices) {
                self.sit(s, e.device, devices, out);
            }
            return None;
        };
        let back = match &e.kind {
            EventKind::Key { key: Key::Escape, down, repeat: false, .. } => Some(*down),
            EventKind::Pad { button, down } => {
                let back = if devices.confirms_right(e.device) { PadButton::South } else { PadButton::East };
                (*button == back).then_some(*down)
            }
            _ => None,
        };
        let leaving = self.open && self.hold_to_leave && !self.single;
        let s = self.seat_mut(seat)?;
        if e.kind == EventKind::Disconnected {
            let none_left = !s.devices.iter().any(|d| devices.get(*d).is_some_and(|i| i.connected));
            if !s.waiting && (s.last == Some(e.device) || (none_left && !s.devices.is_empty())) {
                s.waiting = true;
                out.push((seat, SeatEvent::Lost(e.device)));
            }
        } else if e.kind == EventKind::Connected || is_use(&e.kind) {
            if s.waiting {
                s.waiting = false;
                out.push((seat, SeatEvent::Returned(e.device)));
            }
            if is_use(&e.kind) {
                s.last = Some(e.device);
            }
        }
        match back {
            Some(true) if leaving => s.leaving = Some((e.device, now)),
            Some(false) => s.leaving = None,
            _ => {}
        }
        Some(seat)
    }

    /// Once per frame: who has held "back" long enough leaves.
    pub fn update(&mut self, now: f64, out: &mut Vec<(usize, SeatEvent)>) {
        for seat in 0..MAX_SEATS {
            if self.leaving(seat, now) >= 1.0 {
                self.leave(seat, out);
            }
        }
    }

    /// How far a player has got with leaving, 0 to 1, for a ring that fills.
    pub fn leaving(&self, seat: usize, now: f64) -> f32 {
        let since = self.seats.get(seat).and_then(|s| s.as_ref()?.leaving).filter(|_| self.open);
        since.map_or(0.0, |(_, t)| ((now - t) / LEAVE).clamp(0.0, 1.0) as f32)
    }
}
