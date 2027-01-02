//! The whole way from simulated devices to what each player does.

use wusel_input::{
    action::{Action as A, Actions, Context as C, Use},
    bindings::{Bindings, Clash, Heard, Slot},
    chord::Chord,
    defaults::{Game, PadStyle, Profile},
    device::{
        DeviceId, EventKind, KEYBOARD, MOUSE, MouseButton, PAD_BUTTONS, PadAxis, PadButton as B, TOUCH, TouchPhase,
    },
    devices::{Devices, Found, Handle, PadSettings, Raw, Source, Unit},
    feel::Rect,
    hints::Hints,
    input::{Input, Out, View},
    key::{Key, Labels, Mods},
    kind::PadKind,
    mapper::Phase,
    seat::{KeyboardMouse, SeatEvent},
};

/// A desk with simulated devices and a clock.
struct Desk {
    input: Input,
    now: f64,
    views: Vec<View>,
}

const W: f32 = 400.0;
const H: f32 = 300.0;

impl Desk {
    fn new(profile: Profile) -> Desk {
        let bindings = Bindings::new(profile, &Actions::new());
        let mut d = Desk { input: Input::new(Devices::simulated(), bindings, false), now: 100.0, views: Vec::new() };
        d.show(1, &[C::Match, C::Global]);
        d
    }

    /// Views in rows of four.
    fn show(&mut self, n: usize, contexts: &[C]) {
        self.views = (0..n)
            .map(|i| View {
                rect: Rect::new((i % 4) as f32 * W, (i / 4) as f32 * H, W, H),
                contexts: contexts.to_vec(),
                targets: Vec::new(),
            })
            .collect();
    }

    fn frame(&mut self) -> Vec<(usize, Out)> {
        self.now += 1.0 / 60.0;
        self.input.update(self.now, &self.views)
    }

    fn wait(&mut self, seconds: f64) -> Vec<(usize, Out)> {
        let n = (seconds * 60.0).ceil() as usize;
        (0..n).flat_map(|_| self.frame()).collect()
    }

    fn plug_pad(&mut self, n: u64, vendor: u16, product: u16, unit: Unit) -> DeviceId {
        let name = format!("pad {n}");
        let guid = format!("03000000{:04x}0000{:04x}000000000000", vendor.swap_bytes(), product.swap_bytes());
        let found = Found { name, vendor, product, unit, rumble: true, guid, order: n as u32, ..Found::default() };
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Plugged(found));
        self.input.devices.pads().last().unwrap().id
    }

    fn plug_mouse(&mut self, n: u64) -> DeviceId {
        let found = Found { mouse: true, name: format!("mouse {n}"), vendor: 0x46d, product: 0xc077, ..Found::default() };
        let found = Found { unit: Unit::Port(format!("usb-{n}")), ..found };
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Plugged(found));
        self.input.devices.mice().last().unwrap().id
    }

    fn unplug(&mut self, n: u64) {
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Unplugged);
    }

    fn raw(&mut self, n: u64, kind: EventKind) {
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Event(kind));
    }

    fn pad(&mut self, n: u64, button: B, down: bool) {
        self.raw(n, EventKind::Pad { button, down });
    }

    fn axis(&mut self, n: u64, axis: PadAxis, value: f32) {
        self.raw(n, EventKind::Axis { axis, value });
    }

    /// Press and release, with a frame between.
    fn push(&mut self, n: u64, button: B) -> Vec<(usize, Out)> {
        self.pad(n, button, true);
        let mut out = self.frame();
        self.pad(n, button, false);
        out.extend(self.frame());
        out
    }

    fn key(&mut self, key: Key, down: bool) {
        self.input.devices.window(KEYBOARD, EventKind::Key { key, ch: key.us_char(), down, repeat: false });
    }

    fn cursor(&mut self, x: f32, y: f32) {
        self.input.devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
    }

    fn button(&mut self, button: MouseButton, down: bool) {
        self.input.devices.window(MOUSE, EventKind::Button { button, down });
    }

    fn finger(&mut self, finger: u64, phase: TouchPhase, x: f32, y: f32) {
        self.input.devices.window(TOUCH, EventKind::Touch { finger, phase, x, y });
    }
}

fn acts(out: &[(usize, Out)]) -> Vec<(usize, A, Phase)> {
    out.iter().filter_map(|(s, o)| if let Out::Act(a) = o { Some((*s, a.action, a.phase)) } else { None }).collect()
}

/// Only what began, without the player.
fn begun(out: &[(usize, Out)]) -> Vec<A> {
    acts(out).into_iter().filter(|a| a.2 == Phase::Down).map(|a| a.1).collect()
}

fn seats(out: &[(usize, Out)]) -> Vec<(usize, SeatEvent)> {
    out.iter().filter_map(|(s, o)| if let Out::Seat(e) = o { Some((*s, *e)) } else { None }).collect()
}

fn hint_changes(out: &[(usize, Out)]) -> Vec<Hints> {
    out.iter().filter_map(|(_, o)| if let Out::Hints(h) = o { Some(*h) } else { None }).collect()
}

fn s4() -> Profile {
    Profile::new(Game::S4)
}

// --- a long text ---

#[test]
fn whoever_writes_a_text_gets_the_keys_themselves() {
    let mut d = Desk::new(s4());
    d.show(1, &[C::Text, C::Global]);
    d.input.writes = true;
    let keys = |out: Vec<(usize, Out)>| -> Vec<(Key, Option<char>, Mods)> {
        out.into_iter().filter_map(|(_, o)| if let Out::Key { key, ch, mods } = o { Some((key, ch, mods)) } else { None }).collect()
    };
    d.key(Key::ControlLeft, true);
    d.key(Key::ShiftLeft, true);
    d.key(Key::KeyZ, true);
    let out = d.frame();
    assert!(acts(&out).is_empty(), "{out:?}");
    assert_eq!(keys(out), [(Key::KeyZ, Some('z'), Mods::CTRL.with(Mods::SHIFT))]);
    for k in [Key::KeyZ, Key::ShiftLeft, Key::ControlLeft] {
        d.key(k, false);
    }
    assert!(keys(d.frame()).is_empty());
    // Enter and Escape mean nothing else meanwhile, letters come as before
    d.key(Key::Enter, true);
    d.key(Key::Escape, true);
    d.input.devices.window(KEYBOARD, EventKind::Text("ä".into()));
    let out = d.frame();
    assert!(acts(&out).is_empty() && out.contains(&(0, Out::Text("ä".into()))), "{out:?}");
    assert_eq!(keys(out).iter().map(|k| k.0).collect::<Vec<_>>(), [Key::Enter, Key::Escape]);
    d.key(Key::Enter, false);
    d.key(Key::Escape, false);
    d.frame();
    // the row of the F keys goes on doing what it does
    d.key(Key::F11, true);
    let out = d.frame();
    assert_eq!((begun(&out), keys(out).len()), (vec![A::Fullscreen], 0));
    d.key(Key::F11, false);
    d.frame();
    d.input.writes = false;
    d.key(Key::KeyZ, true);
    assert!(keys(d.frame()).is_empty());
}

// --- many devices, seats ---

/// Twelve controllers of different makers; four of them of one model.
fn twelve() -> Desk {
    let mut d = Desk::new(s4());
    d.input.seats.single = false;
    d.input.seats.open = true;
    let ids = [
        (0x045e, 0x0b13),
        (0x045e, 0x0b13),
        (0x045e, 0x0b13),
        (0x045e, 0x0b13),
        (0x054c, 0x0ce6),
        (0x054c, 0x0ce6),
        (0x054c, 0x09cc),
        (0x057e, 0x2009),
        (0x057e, 0x2009),
        (0x28de, 0x1205),
        (0x1234, 0x0001),
        (0x1234, 0x0001),
    ];
    for (n, (v, p)) in ids.into_iter().enumerate() {
        d.plug_pad(n as u64, v, p, Unit::Port(format!("port {n}")));
    }
    d
}

#[test]
fn twelve_controllers_and_four_mice() {
    let mut d = twelve();
    d.input.devices.set_mice_mode(true);
    let mice: Vec<DeviceId> = (20..24).map(|n| d.plug_mouse(n)).collect();
    assert_eq!((d.input.devices.pads().count(), d.input.devices.mice().count()), (12, 4));

    // eight controllers join in any order, then the mice
    let order = [3u64, 0, 11, 7, 5, 1, 9, 4];
    for (seat, n) in order.into_iter().enumerate() {
        let id = DeviceId(3 + n as u32);
        let out = d.push(n, B::Menu);
        assert_eq!(seats(&out), [(seat, SeatEvent::Joined(id))]);
        // the press that joins does nothing else
        assert_eq!(acts(&out), []);
    }
    for (i, m) in mice.iter().enumerate() {
        d.raw(20 + i as u64, EventKind::Button { button: MouseButton::Left, down: true });
        d.raw(20 + i as u64, EventKind::Button { button: MouseButton::Left, down: false });
        assert_eq!(seats(&d.frame()), [(8 + i, SeatEvent::Joined(*m))]);
    }
    // the house is full
    assert_eq!(seats(&d.push(2, B::South)), []);
    assert_eq!(d.input.seats.taken().count(), 12);

    // everybody plays at once, each in their own view
    d.show(12, &[C::Match, C::Global]);
    d.frame();
    let start: Vec<(f32, f32)> = (0..12).map(|s| (d.input.player(s).pointer.x, d.input.player(s).pointer.y)).collect();
    for n in order {
        d.axis(n, PadAxis::LeftX, 0.9);
        d.pad(n, B::South, true);
    }
    for m in 20..24 {
        d.raw(m, EventKind::Motion { dx: 10.0 * (m - 19) as f32, dy: -5.0 });
        d.raw(m, EventKind::Button { button: MouseButton::Left, down: true });
    }
    let out = d.frame();
    let mut who: Vec<usize> = acts(&out).into_iter().filter(|a| a.1 == A::Select).map(|a| a.0).collect();
    who.sort();
    assert_eq!(who, (0..12).collect::<Vec<_>>());
    for s in 0..12 {
        let p = &d.input.player(s).pointer;
        assert!(p.x > start[s].0, "{s}");
        assert!(d.views[s].rect.contains(p.x, p.y), "{s}");
    }
    assert_eq!(d.input.player(11).pointer.x - start[11].0, 40.0);
    // the keyboard is with the first mouse
    d.key(Key::KeyP, true);
    assert_eq!(acts(&d.frame()), [(8, A::Pause, Phase::Down)]);
}

#[test]
fn unplugged_controllers_come_back_to_their_seat() {
    let mut d = twelve();
    for n in 0..12 {
        d.push(n, B::Menu);
    }
    d.input.seats.open = false;
    d.show(12, &[C::Match, C::Global]);
    d.frame();
    // three of the same model go while they hold something …
    d.axis(1, PadAxis::RightX, 1.0);
    d.pad(1, B::South, true);
    assert_eq!(acts(&d.frame()), [(1, A::Select, Phase::Down), (1, A::ScrollRight, Phase::Down)]);
    for n in [1, 3, 0] {
        d.unplug(n);
    }
    let out = d.frame();
    let ups = acts(&out);
    assert!(ups.contains(&(1, A::Select, Phase::Up)) && d.input.scroll(1) == (0.0, 0.0), "{ups:?}");
    let lost: Vec<usize> = seats(&out).iter().map(|s| s.0).collect();
    assert_eq!(lost, [1, 3, 0]);
    assert!(d.input.seats.is_waiting(3));

    // … and return in another order, with other numbers from the system
    let back = |d: &mut Desk, n: u64, port: usize| {
        let found = Found { vendor: 0x045e, product: 0x0b13, unit: Unit::Port(format!("port {port}")), ..Found::default() };
        d.input.devices.feed(Handle(Source::Fed, n), Raw::Plugged(found));
        seats(&d.frame())
    };
    assert_eq!(back(&mut d, 100, 3), [(3, SeatEvent::Returned(DeviceId(6)))]);
    assert_eq!(back(&mut d, 101, 1), [(1, SeatEvent::Returned(DeviceId(4)))]);
    // in another socket: only the one still missing can be meant
    assert_eq!(back(&mut d, 102, 77), [(0, SeatEvent::Returned(DeviceId(3)))]);
    assert_eq!(acts(&d.push(102, B::West))[0].0, 0);
    assert_eq!(d.input.devices.list().count(), 3 + 12);
}

#[test]
fn another_controller_takes_a_waiting_seat() {
    let mut d = Desk::new(s4());
    d.input.seats.single = false;
    d.input.seats.open = true;
    for n in 0..3 {
        d.plug_pad(n, 0x045e, 0x0b13, Unit::Serial(format!("{n}")));
    }
    d.push(0, B::South);
    d.push(1, B::South);
    d.input.seats.open = false;
    // nobody can join a running match
    assert_eq!(seats(&d.push(2, B::South)), []);
    d.unplug(0);
    d.frame();
    // but help out; a stick or another button is not enough
    assert_eq!(seats(&d.push(2, B::North)), []);
    assert_eq!(seats(&d.push(2, B::South)), [(0, SeatEvent::Returned(DeviceId(5)))]);
    // the first one is free now
    d.plug_pad(0, 0x045e, 0x0b13, Unit::Serial("0".into()));
    assert_eq!(seats(&d.push(0, B::South)), []);
    assert_eq!(d.input.seats.seat_of(DeviceId(3)), None);
}

#[test]
fn leaving_by_holding_back() {
    let mut d = twelve();
    d.push(0, B::South);
    d.push(7, B::East);
    // on a Switch controller the right button is "A": it joins
    assert_eq!(d.input.seats.seat_of(DeviceId(10)), Some(1));
    d.push(0, B::East);
    assert!(d.input.seats.is_taken(0));
    d.pad(0, B::East, true);
    d.wait(0.5);
    let part = d.input.seats.leaving(0, d.now);
    assert!((0.45..0.6).contains(&part), "{part}");
    assert_eq!(seats(&d.wait(0.6)), [(0, SeatEvent::Left)]);
    d.pad(0, B::East, false);
    d.frame();
    // the free seat goes to the next one
    assert_eq!(seats(&d.push(5, B::South)), [(0, SeatEvent::Joined(DeviceId(8)))]);
}

#[test]
fn who_opens_the_seats_has_one() {
    let mut d = Desk::new(s4());
    let pads: Vec<DeviceId> = (0..2).map(|n| d.plug_pad(n, 0x045e, 0x0b13, Unit::Port(format!("{n}")))).collect();
    d.show(1, &[C::Menu]);
    let invite = |d: &mut Desk| {
        let mut out = Vec::new();
        d.input.seats.invite(&d.input.devices, &mut out);
        out
    };
    d.push(0, B::South);
    // the controller that did everything until now goes on at once, "back" as well
    assert_eq!(invite(&mut d), [(0, SeatEvent::Joined(pads[0]))]);
    assert_eq!(begun(&d.push(0, B::Down)), [A::Down]);
    assert_eq!(begun(&d.push(0, B::East)), [A::Back]);
    // somebody else has to join first
    assert_eq!(begun(&d.push(1, B::East)), []);
    // alone again, with the other controller: that seat is theirs now, and nobody else is made up
    (d.input.seats.single, d.input.seats.open) = (true, false);
    d.push(1, B::Down);
    assert_eq!(invite(&mut d), [(0, SeatEvent::Joined(pads[1]))]);
    assert_eq!(d.input.seats.devices(0), [pads[1]]);
    assert_eq!(d.input.seats.taken().count(), 1);
    // with the keyboard
    (d.input.seats.single, d.input.seats.open) = (true, false);
    d.key(Key::ArrowDown, true);
    d.key(Key::ArrowDown, false);
    d.frame();
    assert_eq!(invite(&mut d), [(0, SeatEvent::Joined(KEYBOARD))]);
    // a mouse leaves the seat to a controller, and until somebody sits there anybody goes back
    d.input.seats.clear();
    (d.input.seats.single, d.input.seats.open) = (true, false);
    d.button(MouseButton::Left, true);
    d.button(MouseButton::Left, false);
    d.frame();
    assert_eq!(invite(&mut d), []);
    assert_eq!(begun(&d.push(1, B::East)), [A::Back]);
    assert_eq!(seats(&d.push(1, B::South)), [(0, SeatEvent::Joined(pads[1]))]);
}

#[test]
fn seats_from_a_launcher() {
    let mut d = Desk::new(s4());
    d.input.seats.single = false;
    let pads: Vec<DeviceId> = (0..3).map(|n| d.plug_pad(n, 0x054c, 0x0ce6, Unit::Port(format!("{n}")))).collect();
    let name = |d: &Desk, i: usize| d.input.devices.launcher_name(pads[i]);
    assert_eq!(name(&d, 1), "pad:030000004c050000e60c000000000000#1");
    let names = ["keyboard".to_string(), name(&d, 1), name(&d, 0), String::new()];
    d.input.seats.reserve(&names);
    assert_eq!(seats(&d.push(0, B::South)), [(2, SeatEvent::Joined(pads[0]))]);
    assert_eq!(seats(&d.push(2, B::South)), [(1, SeatEvent::Joined(pads[2]))]);
    assert_eq!(seats(&d.push(1, B::South)), [(3, SeatEvent::Joined(pads[1]))]);
    d.button(MouseButton::Left, true);
    assert_eq!(seats(&d.frame()), [(0, SeatEvent::Joined(MOUSE))]);
    assert_eq!(d.input.seats.devices(0), [MOUSE, KEYBOARD]);
}

#[test]
fn seats_that_are_handed_out() {
    let mut d = Desk::new(s4());
    d.input.seats.single = false;
    let pads: Vec<DeviceId> = (0..3).map(|n| d.plug_pad(n, 0x054c, 0x0ce6, Unit::Port(format!("{n}")))).collect();
    let name = |d: &Desk, i: usize| d.input.devices.launcher_name(pads[i]);
    d.input.seats.reserve(&[name(&d, 1), String::new()]);
    (d.input.seats.strict, d.input.seats.known) = (true, true);
    // whose device is known sits there without a press
    assert_eq!(seats(&d.frame()), [(0, SeatEvent::Joined(pads[1]))]);
    assert_eq!(d.input.seats.device_name(0, &d.input.devices), name(&d, 1));
    // the other controllers are somebody else's
    assert_eq!(seats(&d.push(0, B::South)), []);
    assert_eq!(seats(&d.push(2, B::South)), []);
    d.input.seats.want(1, &name(&d, 2));
    assert_eq!(seats(&d.frame()), [(1, SeatEvent::Joined(pads[2]))]);
    assert_eq!(seats(&d.push(0, B::South)), []);
}

#[test]
fn keyboard_and_mouse_split_or_shared() {
    let mut d = Desk::new(s4());
    d.input.seats.single = false;
    d.input.seats.open = true;
    d.input.seats.keyboard_mouse = KeyboardMouse::Split;
    d.show(2, &[C::Match]);
    d.key(Key::Enter, true);
    d.key(Key::Enter, false);
    d.button(MouseButton::Left, true);
    d.button(MouseButton::Left, false);
    assert_eq!(seats(&d.frame()), [(0, SeatEvent::Joined(KEYBOARD)), (1, SeatEvent::Joined(MOUSE))]);
    // the keyboard's player gets keys that move a pointer
    let alone = Profile { keyboard_alone: true, ..s4() };
    d.input.player_mut(0).bindings = Bindings::new(alone, &Actions::new());
    let x = d.input.player(0).pointer.x;
    d.key(Key::KeyD, true);
    d.wait(0.2);
    assert!(d.input.player(0).pointer.x > x + 10.0);
    d.key(Key::KeyD, false);
    d.key(Key::Space, true);
    assert_eq!(acts(&d.frame()), [(0, A::Select, Phase::Down)]);
    d.key(Key::Space, false);

    // shared: whoever's view the pointer is in; a held button keeps it there
    d.input.seats.keyboard_mouse = KeyboardMouse::Shared;
    d.input.player_mut(0).bindings = Bindings::new(s4(), &Actions::new());
    d.cursor(100.0, 100.0);
    d.key(Key::ArrowUp, true);
    assert_eq!(acts(&d.frame()).last(), Some(&(0, A::ScrollUp, Phase::Down)));
    d.button(MouseButton::Left, true);
    d.cursor(500.0, 100.0);
    d.button(MouseButton::Left, false);
    assert_eq!(acts(&d.frame()), [(0, A::Select, Phase::Down), (0, A::Select, Phase::Up)]);
    d.cursor(510.0, 100.0);
    d.key(Key::ArrowUp, false);
    d.key(Key::KeyG, true);
    let out = acts(&d.frame());
    assert_eq!(out, [(0, A::ScrollUp, Phase::Up), (1, A::Halt, Phase::Down)]);
}

// --- pictures ---

#[test]
fn a_phone_has_fingers_from_the_start() {
    let mut d = Desk::new(s4());
    d.frame();
    assert!(!d.input.is_touch(0));
    d.input.set_phone(true);
    assert!(d.input.is_touch(0));
    // the gesture for "back" does not mean that there are keys
    d.key(Key::BrowserBack, true);
    d.key(Key::BrowserBack, false);
    assert!(hint_changes(&d.frame()).is_empty());
    // letters on the screen come like those of a keyboard
    d.key(Key::KeyA, true);
    d.key(Key::KeyA, false);
    d.frame();
    assert!(d.input.is_touch(0));
    d.plug_pad(1, 0x054c, 0x0ce6, Unit::Unknown);
    d.push(1, B::South);
    assert!(!d.input.is_touch(0));
    d.finger(1, TouchPhase::Down, 50.0, 50.0);
    d.frame();
    assert!(d.input.is_touch(0));
    // elsewhere a keyboard means a keyboard
    d.input.set_phone(false);
    d.key(Key::KeyA, true);
    d.frame();
    assert!(!d.input.is_touch(0));
}

#[test]
fn hints_follow_the_device_without_flicker() {
    let mut d = Desk::new(s4());
    d.plug_pad(1, 0x054c, 0x0ce6, Unit::Unknown);
    // plugged in: its buttons show at once
    assert_eq!(hint_changes(&d.frame()), [Hints::Pad(PadKind::PlayStation5)]);
    // a shaking mouse changes nothing
    for i in 0..300 {
        d.cursor(100.0 + (i % 3) as f32 * 2.0, 100.0);
        assert!(hint_changes(&d.frame()).is_empty());
    }
    // moving it does
    let mut changes = Vec::new();
    for i in 0..10 {
        d.cursor(100.0 + i as f32 * 5.0, 100.0);
        changes.extend(hint_changes(&d.frame()));
    }
    assert_eq!(changes, [Hints::None]);
    // a worn stick drifts slowly to 0.7 and trembles there
    for i in 0..600 {
        let v = (i as f32 / 300.0).min(0.7) + (i % 2) as f32 * 0.02;
        d.axis(1, PadAxis::LeftX, v);
        assert_eq!(hint_changes(&d.frame()), [], "{i}");
    }
    d.axis(1, PadAxis::LeftX, 0.0);
    d.frame();
    // pushed on purpose
    d.axis(1, PadAxis::LeftX, 0.9);
    assert_eq!(hint_changes(&d.frame()), [Hints::Pad(PadKind::PlayStation5)]);
    // the pointer it moves is no mouse, even if the system says so
    d.axis(1, PadAxis::LeftX, -0.9);
    let mut n = 0;
    for _ in 0..60 {
        for (_, o) in d.frame() {
            match o {
                Out::Pointer { x, y, warp } => {
                    assert!(warp);
                    d.cursor(x, y);
                    n += 1;
                }
                Out::Hints(h) => panic!("{h:?}"),
                _ => {}
            }
        }
    }
    assert!(n > 10);
    d.axis(1, PadAxis::LeftX, 0.0);
    // keys, touch, and the player's own choice of pictures
    d.key(Key::KeyP, true);
    assert_eq!(hint_changes(&d.frame()), [Hints::Keys]);
    d.finger(1, TouchPhase::Down, 50.0, 50.0);
    assert_eq!(hint_changes(&d.frame()), [Hints::None]);
    let key = d.input.devices.pads().next().unwrap().key.clone();
    d.input.devices.set_pad_settings(&key, PadSettings { kind: Some(PadKind::Generic), ..PadSettings::default() });
    d.pad(1, B::South, true);
    assert_eq!(hint_changes(&d.frame()), [Hints::Pad(PadKind::Generic)]);
}

#[test]
fn mouse_and_keyboard_together_do_not_flicker() {
    let mut d = Desk::new(s4());
    let mut changes = Vec::new();
    for i in 0..10 {
        d.cursor(i as f32 * 5.0, 100.0);
        d.frame();
    }
    for i in 0..600 {
        d.cursor((i % 300) as f32, 100.0);
        d.key(Key::KeyW, i % 20 < 10);
        changes.extend(hint_changes(&d.frame()));
    }
    assert_eq!(changes, []);
    // keyboard alone for a while
    d.wait(3.0);
    d.key(Key::KeyP, true);
    assert_eq!(hint_changes(&d.frame()), [Hints::Keys]);
}

#[test]
fn hints_name_the_button_to_press() {
    let mut d = Desk::new(s4());
    d.show(1, &[C::Menu]);
    assert_eq!(d.input.hint(0, C::Menu, A::Confirm), None);
    assert_eq!(d.input.menu_signs(0), None);
    d.plug_pad(1, 0x057e, 0x2009, Unit::Unknown);
    d.frame();
    let chord = d.input.hint(0, C::Menu, A::Confirm).unwrap();
    assert_eq!(chord.to_string(), "PadEast");
    assert_eq!(chord.label(&Labels::default(), PadKind::SwitchPro), "A");
    let signs = d.input.menu_signs(0).unwrap();
    assert_eq!((signs.kind, signs.take), (PadKind::SwitchPro, Some(chord)));
    assert_eq!(signs.back.unwrap().to_string(), "PadSouth");
    assert_eq!(begun(&d.push(1, B::East)), [A::Confirm]);
    assert_eq!(begun(&d.push(1, B::South)), [A::Back]);
    // in a match buttons count by their place
    d.show(1, &[C::Match]);
    d.frame();
    assert_eq!(begun(&d.push(1, B::South)), [A::Select]);
}

// --- actions ---

#[test]
fn keys_of_a_match() {
    let mut d = Desk::new(s4());
    let mut one = |key: Key, mods: &[Key]| {
        for k in mods {
            d.key(*k, true);
        }
        d.key(key, true);
        d.key(key, false);
        for k in mods {
            d.key(*k, false);
        }
        begun(&d.frame())
    };
    assert_eq!(one(Key::Digit3, &[]), [A::Group(3)]);
    assert_eq!(one(Key::Digit3, &[Key::ControlLeft]), [A::MakeGroup(3)]);
    // more modifiers than needed do not matter
    assert_eq!(one(Key::KeyP, &[Key::ShiftLeft]), [A::Pause]);
    assert_eq!(one(Key::Equal, &[]), []);
    assert_eq!(one(Key::NumpadAdd, &[]), [A::Faster]);
    assert_eq!(one(Key::F11, &[]), [A::Fullscreen]);
    assert_eq!(one(Key::ArrowUp, &[]), [A::ScrollUp]);
    // what counts everywhere goes before what asks for less
    assert_eq!(one(Key::Enter, &[]), [A::Chat]);
    assert_eq!(one(Key::Enter, &[Key::AltLeft]), [A::Fullscreen]);
    // a page that only some games have
    assert_eq!(one(Key::KeyQ, &[]), []);
    // the system's own shortcuts
    assert_eq!(one(Key::KeyP, &[Key::SuperLeft]), []);
}

#[test]
fn click_and_drag_share_a_button() {
    let mut d = Desk::new(s4());
    d.cursor(100.0, 100.0);
    d.button(MouseButton::Right, true);
    d.cursor(102.0, 101.0);
    d.button(MouseButton::Right, false);
    assert_eq!(begun(&d.frame()), [A::DragMap, A::Order]);
    d.button(MouseButton::Right, true);
    d.cursor(150.0, 101.0);
    d.button(MouseButton::Right, false);
    assert_eq!(acts(&d.frame()), [(0, A::DragMap, Phase::Down), (0, A::DragMap, Phase::Up)]);
    // with Shift it is another order
    d.key(Key::ShiftLeft, true);
    d.button(MouseButton::Right, true);
    d.button(MouseButton::Right, false);
    assert_eq!(begun(&d.frame()), [A::DragMap, A::OrderAppend]);
}

#[test]
fn trigger_as_a_modifier() {
    let mut d = Desk::new(s4());
    d.plug_pad(1, 0x045e, 0x0b13, Unit::Unknown);
    d.frame();
    assert_eq!(begun(&d.push(1, B::North)), [A::BuildMenu]);
    d.axis(1, PadAxis::LeftTrigger, 0.8);
    assert_eq!(begun(&d.push(1, B::Menu)), [A::Pause]);
    // the right stick zooms instead of moving the map
    d.axis(1, PadAxis::RightY, -0.95);
    d.frame();
    assert!(d.input.zoom(0) > 0.9 && d.input.scroll(0) == (0.0, 0.0));
    d.axis(1, PadAxis::LeftTrigger, 0.0);
    d.frame();
    assert!(d.input.zoom(0) == 0.0 && d.input.scroll(0).1 < -0.9);
}

#[test]
fn a_button_with_two_jobs() {
    // View is bound alone and as a modifier: alone it acts when let go
    let mut d = Desk::new(s4());
    d.plug_pad(1, 0x045e, 0x0b13, Unit::Unknown);
    let chord = Chord::parse("PadView+PadUp").unwrap();
    d.input.player_mut(0).bindings.set(C::Match, A::QuickSave, &[chord]);
    d.frame();
    d.pad(1, B::View, true);
    assert_eq!(begun(&d.frame()), []);
    d.pad(1, B::View, false);
    assert_eq!(begun(&d.frame()), [A::MinimapView]);
    d.pad(1, B::View, true);
    d.frame();
    assert_eq!(begun(&d.push(1, B::Up)), [A::QuickSave]);
    d.pad(1, B::View, false);
    assert_eq!(begun(&d.frame()), []);
    // held for long and let go: changed their mind
    d.pad(1, B::View, true);
    d.wait(0.6);
    d.pad(1, B::View, false);
    assert_eq!(begun(&d.frame()), []);
}

#[test]
fn lists_repeat_and_screens_do_not_leak() {
    let mut d = Desk::new(s4());
    d.show(1, &[C::Menu, C::Global]);
    d.plug_pad(1, 0x045e, 0x0b13, Unit::Unknown);
    d.frame();
    d.axis(1, PadAxis::LeftY, 1.0);
    let out = d.wait(2.0);
    let steps = acts(&out).into_iter().filter(|a| a.1 == A::Down).count();
    assert!((14..30).contains(&steps), "{steps}");
    // the next screen opens with the stick still pushed: it does not walk on
    d.show(1, &[C::Menu]);
    let out = d.wait(1.0);
    assert!(!begun(&out).contains(&A::Down), "{:?}", acts(&out));
    d.axis(1, PadAxis::LeftY, 0.0);
    d.frame();
    d.axis(1, PadAxis::LeftY, 1.0);
    assert_eq!(begun(&d.frame()), [A::Down]);
}

#[test]
fn a_wheel_opens_with_the_button_held() {
    let mut d = Desk::new(s4());
    d.plug_pad(1, 0x045e, 0x0b13, Unit::Unknown);
    let own = &mut d.input.player_mut(0).bindings;
    for i in Actions::new().list().iter().filter(|i| i.context == C::Match) {
        let others: Vec<Chord> = own.chords(C::Match, i.action).iter().copied().filter(|c| !c.holds().any(|h| h == B::RightTrigger)).collect();
        own.set(C::Match, i.action, &others);
    }
    own.set(C::Match, A::CommandWheel, &[Chord::parse("PadRightTrigger").unwrap()]);
    d.frame();
    d.axis(1, PadAxis::RightTrigger, 1.0);
    assert_eq!(begun(&d.frame()), [A::CommandWheel]);
    d.show(1, &[C::Radial, C::Match]);
    d.axis(1, PadAxis::LeftX, 1.0);
    let (x, y) = (d.input.player(0).pointer.x, d.input.player(0).pointer.y);
    d.wait(0.2);
    assert!(d.input.wheel(0).0 > 0.99);
    // the pointer stays
    assert_eq!((d.input.player(0).pointer.x, d.input.player(0).pointer.y), (x, y));
    d.axis(1, PadAxis::RightTrigger, 0.0);
    assert!(acts(&d.frame()).contains(&(0, A::CommandWheel, Phase::Up)));
}

#[test]
fn losing_the_window_lets_go_of_everything() {
    let mut d = Desk::new(s4());
    d.plug_pad(1, 0x045e, 0x0b13, Unit::Unknown);
    d.key(Key::ArrowUp, true);
    d.axis(1, PadAxis::RightX, 1.0);
    d.pad(1, B::South, true);
    d.frame();
    d.input.devices.set_focus(false);
    let out = acts(&d.frame());
    for a in [A::ScrollUp, A::ScrollRight, A::Select] {
        assert!(out.contains(&(0, a, Phase::Up)), "{a:?} {out:?}");
    }
    // meanwhile nothing arrives
    d.pad(1, B::West, true);
    d.axis(1, PadAxis::RightX, 0.5);
    assert_eq!(d.wait(0.5), []);
    d.input.devices.set_focus(true);
    d.frame();
    assert!(d.input.scroll(0).0 > 0.3);
}

#[test]
fn touch_plays_and_paints() {
    use TouchPhase::*;
    let mut d = Desk::new(s4());
    d.finger(1, Down, 100.0, 100.0);
    d.frame();
    d.finger(1, Up, 102.0, 100.0);
    assert_eq!(begun(&d.frame()), [A::Select]);
    // held still, then lifted
    d.finger(1, Down, 100.0, 100.0);
    d.wait(0.6);
    d.finger(1, Up, 100.0, 100.0);
    assert_eq!(begun(&d.frame()), [A::Order]);
    // a picture that takes long makes no other click of a tap
    d.finger(1, Down, 100.0, 100.0);
    d.frame();
    d.now += 2.0;
    d.finger(1, Up, 100.0, 100.0);
    assert_eq!(begun(&d.frame()), [A::Select]);

    // two fingers apart: zoom and move
    d.finger(1, Down, 100.0, 100.0);
    d.finger(2, Down, 200.0, 100.0);
    d.frame();
    d.finger(2, Move, 300.0, 100.0);
    let out = d.frame();
    assert_eq!(acts(&out), [(0, A::DragMap, Phase::Down), (0, A::ZoomIn, Phase::Step)]);
    assert_eq!((d.input.player(0).pointer.x, d.input.player(0).pointer.y), (200.0, 100.0));
    d.finger(1, Up, 0.0, 0.0);
    d.finger(2, Up, 0.0, 0.0);
    d.frame();
    assert!(d.input.player(0).touch.idle());
    // the editor: one finger paints, two tapping undo, three redo
    d.show(1, &[C::Editor]);
    d.input.player_mut(0).touch.mode = wusel_input::touch::Mode::Use;
    d.frame();
    d.finger(1, Down, 100.0, 100.0);
    d.finger(1, Move, 160.0, 100.0);
    d.finger(1, Up, 160.0, 100.0);
    assert_eq!(acts(&d.frame()), [(0, A::Paint, Phase::Down), (0, A::Paint, Phase::Up)]);
    // without a tool it moves the map, and after a rest it draws a box
    d.input.player_mut(0).touch.mode = wusel_input::touch::Mode::MoveMap;
    for (rest, action) in [(0.0, A::DragMap), (0.6, A::Paint)] {
        d.finger(1, Down, 100.0, 100.0);
        d.wait(rest);
        d.finger(1, Move, 160.0, 100.0);
        d.finger(1, Up, 160.0, 100.0);
        assert_eq!(acts(&d.frame()), [(0, action, Phase::Down), (0, action, Phase::Up)]);
    }
    for (fingers, action) in [(2, A::Undo), (3, A::Redo)] {
        for f in 0..fingers {
            d.finger(f, Down, 100.0 + 50.0 * f as f32, 100.0);
        }
        d.frame();
        for f in 0..fingers {
            d.finger(f, Up, 0.0, 0.0);
        }
        assert_eq!(begun(&d.frame()), [action]);
    }
}

/// Where the view can be turned, two fingers do it, and still zoom and move the map.
#[test]
fn two_fingers_turn_and_tilt() {
    use TouchPhase::*;
    /// Both go in ten steps from where they are to where they should be.
    fn go(d: &mut Desk, from: [(f32, f32); 2], to: [(f32, f32); 2]) -> Vec<(A, Phase, f32)> {
        for f in 0..2 {
            d.finger(f as u64, Down, from[f].0, from[f].1);
        }
        let mut all = d.frame();
        for step in 1..=10 {
            for f in 0..2 {
                let at = |a: f32, b: f32| a + (b - a) * step as f32 / 10.0;
                d.finger(f as u64, Move, at(from[f].0, to[f].0), at(from[f].1, to[f].1));
            }
            all.extend(d.frame());
        }
        for f in 0..2 {
            d.finger(f as u64, Up, 0.0, 0.0);
        }
        all.extend(d.frame());
        assert!(d.input.player(0).touch.idle());
        all.iter().filter_map(|(_, o)| if let Out::Act(a) = o { Some((a.action, a.phase, a.amount)) } else { None }).collect()
    }
    let steps = |all: &[(A, Phase, f32)], which: A| all.iter().filter(|a| a.0 == which && a.1 == Phase::Step).map(|a| a.2).sum::<f32>();
    let drags = |all: &[(A, Phase, f32)]| all.iter().filter(|a| a.0 == A::DragMap).count();
    let side = [(400.0, 500.0), (700.0, 500.0)];
    let up = [(405.0, 100.0), (700.0, 90.0)];
    // a quarter to the right around the middle between them
    let quarter = [(550.0, 350.0), (550.0, 650.0)];
    let apart = [(300.0, 520.0), (810.0, 490.0)];
    for turns in [false, true] {
        let mut d = Desk::new(s4());
        d.input.player_mut(0).touch.set_height(1080.0);
        d.input.player_mut(0).touch.turns = turns;
        let tilted = go(&mut d, side, up);
        let back = go(&mut d, up, side);
        let turned = go(&mut d, side, quarter);
        let zoomed = go(&mut d, side, apart);
        assert!(steps(&zoomed, A::ZoomIn) > 3.0 && drags(&zoomed) > 0, "{zoomed:?}");
        for none in [A::TurnLeft, A::TurnRight, A::TiltUp, A::TiltDown] {
            assert_eq!(steps(&zoomed, none), 0.0, "{none:?}");
        }
        if !turns {
            assert!([&tilted, &back, &turned].iter().all(|all| drags(all) > 0 && steps(all, A::TurnLeft) + steps(all, A::TiltUp) == 0.0));
            continue;
        }
        assert!(drags(&tilted) == 0 && steps(&tilted, A::TiltUp) > 3.0 && steps(&tilted, A::TiltDown) == 0.0, "{tilted:?}");
        assert!(drags(&back) == 0 && steps(&back, A::TiltDown) > 3.0 && steps(&back, A::TiltUp) == 0.0, "{back:?}");
        // six steps are a quarter; the first of it only shows that they turn. (The fingers cut the corner)
        assert!((4.0..6.0).contains(&steps(&turned, A::TurnLeft)) && steps(&turned, A::TurnRight) == 0.0, "{turned:?}");
        // a tap still is one
        for f in 0..2 {
            d.finger(f, Down, 100.0 + 90.0 * f as f32, 100.0);
        }
        d.frame();
        for f in 0..2 {
            d.finger(f, Up, 0.0, 0.0);
        }
        assert_eq!(begun(&d.frame()), [A::Cancel]);
    }
}

/// With somebody selected a held finger that moves is not a box, but an order when it lifts.
#[test]
fn a_held_finger_turns_the_ring() {
    use TouchPhase::*;
    let mut d = Desk::new(s4());
    d.input.player_mut(0).touch.ring = true;
    d.finger(1, Down, 100.0, 100.0);
    d.wait(0.2);
    assert_eq!(d.input.player(0).touch.ringing(), None);
    d.wait(0.4);
    assert_eq!(d.input.player(0).touch.ringing(), Some((100.0, 100.0)));
    d.finger(1, Move, 200.0, 100.0);
    assert_eq!(acts(&d.frame()), []);
    assert_eq!(d.input.player(0).touch.ringing(), Some((100.0, 100.0)));
    d.finger(1, Up, 200.0, 100.0);
    assert_eq!(acts(&d.frame()), [(0, A::Order, Phase::Down), (0, A::Order, Phase::Up)]);
    // one that moves at once still moves the map
    d.finger(1, Down, 100.0, 100.0);
    d.finger(1, Move, 200.0, 100.0);
    assert_eq!(begun(&d.frame()), [A::DragMap]);
    d.finger(1, Up, 200.0, 100.0);
    d.frame();
    // a second finger ends it without an order
    d.finger(1, Down, 100.0, 100.0);
    d.wait(0.6);
    d.finger(2, Down, 300.0, 100.0);
    d.finger(1, Up, 100.0, 100.0);
    d.finger(2, Up, 300.0, 100.0);
    assert!(!begun(&d.frame()).contains(&A::Order));
    assert_eq!(d.input.player(0).touch.ringing(), None);
    // without the ring it is the box
    d.input.player_mut(0).touch.ring = false;
    d.finger(1, Down, 100.0, 100.0);
    d.wait(0.6);
    d.finger(1, Move, 200.0, 100.0);
    assert_eq!(begun(&d.frame()), [A::Select]);
}

// --- the screen for changing keys ---

#[test]
fn listening_for_a_new_key() {
    let mut d = Desk::new(s4());
    d.show(1, &[C::Menu]);
    d.plug_pad(1, 0x057e, 0x2009, Unit::Unknown);
    d.frame();
    let heard = |out: &[(usize, Out)]| out.iter().find_map(|(_, o)| if let Out::Heard(h) = o { Some(*h) } else { None });
    let chord = |s: &str| Some(Heard::Chord(Chord::parse(s).unwrap()));

    // Enter began it: its release is not the answer, and ends as usual
    d.key(Key::Enter, true);
    d.frame();
    d.input.listen(0, Slot::KeysAndMouse, C::Match, d.now);
    d.key(Key::Enter, false);
    let out = d.frame();
    assert_eq!((heard(&out), acts(&out)), (None, vec![(0, A::Confirm, Phase::Up)]));
    d.key(Key::ControlLeft, true);
    d.key(Key::KeyP, true);
    let out = d.frame();
    assert_eq!((heard(&out), begun(&out)), (chord("Ctrl+KeyP"), vec![]));
    d.key(Key::KeyP, false);
    d.key(Key::ControlLeft, false);
    d.frame();

    // a modifier alone, the wheel, a click
    d.input.listen(0, Slot::KeysAndMouse, C::Match, d.now);
    d.key(Key::ShiftLeft, true);
    assert_eq!(heard(&d.frame()), None);
    d.key(Key::ShiftLeft, false);
    assert_eq!(heard(&d.frame()), chord("ShiftLeft"));
    d.input.listen(0, Slot::KeysAndMouse, C::Match, d.now);
    d.input.devices.window(MOUSE, EventKind::Wheel { dx: 0.0, dy: 1.0 });
    assert_eq!(heard(&d.frame()), chord("WheelUp"));

    // controller: a combination counts when the first button is let go
    d.input.listen(0, Slot::Pad, C::Match, d.now);
    d.pad(1, B::LeftBumper, true);
    d.pad(1, B::North, true);
    assert_eq!(heard(&d.frame()), None);
    d.pad(1, B::North, false);
    assert_eq!(heard(&d.frame()), chord("PadLeftBumper+PadNorth"));
    d.pad(1, B::LeftBumper, false);
    d.frame();
    // "A" of this controller, in a menu, is what others call "South"
    d.input.listen(0, Slot::Pad, C::Menu, d.now);
    d.pad(1, B::East, true);
    d.pad(1, B::East, false);
    assert_eq!(heard(&d.frame()), chord("PadSouth"));

    // giving up
    d.input.listen(0, Slot::Pad, C::Match, d.now);
    d.key(Key::Escape, true);
    assert_eq!(heard(&d.frame()), Some(Heard::Cancelled));
    d.key(Key::Escape, false);
    d.input.listen(0, Slot::Pad, C::Match, d.now);
    assert_eq!(heard(&d.wait(10.1)), Some(Heard::Cancelled));
    // and nothing leaks into the screen behind
    assert_eq!(acts(&d.wait(0.5)), []);
}

#[test]
fn conflicts_per_context() {
    let actions = Actions::new();
    let labels = Labels::default();
    let mut b = Bindings::new(s4(), &actions);
    let p = Chord::parse("KeyP").unwrap();
    // the same key in another context is fine; the same context is not
    b.add(C::Editor, A::Layers, p);
    assert_eq!(b.conflicts(&labels), []);
    b.add(C::Match, A::Halt, p);
    let c = b.conflicts(&labels);
    assert_eq!(c.len(), 2);
    assert!(c.iter().any(|c| c.action == A::Halt && c.other == (C::Match, A::Pause) && c.clash == Clash::Same));
    // general keys count everywhere
    let f11 = Chord::parse("F11").unwrap();
    assert_eq!(b.clashes(C::Editor, A::Pick, f11, &labels)[0].other, (C::Global, A::Fullscreen));
    // by place and by letter: the same key on this keyboard
    let i = Chord::parse("KeyI").unwrap();
    assert_eq!(b.clashes(C::Editor, A::SaveMap, i, &labels)[0].other, (C::Editor, A::Pick));
    // taking it away from the other
    b.remove(C::Match, A::Halt, p);
    b.take(C::Match, A::Halt, None, p, &labels);
    assert_eq!(b.conflicts(&labels), []);
    assert_eq!(b.chords(C::Match, A::Pause), Chord::parse_list("Pause, PadLeftTrigger+PadMenu").unwrap());
    // a button that is held for something cannot be a modifier as well
    b.set(C::Match, A::CommandWheel, &[Chord::parse("PadRightTrigger").unwrap()]);
    let hold = Chord::parse("PadRightTrigger+PadView").unwrap();
    assert_eq!(b.clashes(C::Match, A::QuickSave, hold, &labels)[0].clash, Clash::HeldByOther);
    // back to normal
    assert!(b.is_changed(C::Match, A::Pause));
    b.reset(C::Match, A::Pause);
    assert!(!b.is_changed(C::Match, A::Pause) && b.is_changed(C::Match, A::Halt));
    b.reset_all(None);
    assert!(actions.list().iter().all(|i| !b.is_changed(i.context, i.action)));
}

#[test]
fn the_editor_screen_has_all_it_needs() {
    let mut actions = Actions::new();
    let mut b = Bindings::new(s4(), &actions);
    let labels = Labels::default();
    let name = |i: &wusel_input::action::ActionInfo| if i.id == "match.pause" { "Anhalten".into() } else { i.label.clone() };
    let find = |b: &Bindings, actions: &Actions, c, s: &str| -> Vec<String> {
        b.entries(actions, c, s, &labels, PadKind::Xbox, &name).iter().map(|e| e.info.id.clone()).collect()
    };
    assert_eq!(find(&b, &actions, None, "").len(), actions.list().len());
    assert_eq!(find(&b, &actions, None, "anhalt"), ["match.pause"]);
    assert_eq!(find(&b, &actions, Some(C::Match), "f5"), ["match.quick_save"]);
    assert!(find(&b, &actions, Some(C::Editor), "undo ctrl+z").contains(&"editor.undo".to_string()));
    // an action that a game adds is listed and can be bound
    let bakery = actions.add(C::Match, "build", "build:s2:bakery", "Build: bakery", Use::Press);
    b.refresh(&actions);
    assert_eq!(find(&b, &actions, None, "bakery"), ["match.build:s2:bakery"]);
    b.add(C::Match, bakery, Chord::parse("Ctrl+KeyB").unwrap());
    let mut d = Desk::new(s4());
    d.input.player_mut(0).bindings = b;
    d.key(Key::ControlLeft, true);
    d.key(Key::KeyB, true);
    assert_eq!(begun(&d.frame()), [bakery]);
}

#[test]
fn controllers_only_as_a_mouse() {
    let mut d = Desk::new(Profile { pad: PadStyle::Mouse, ..s4() });
    d.plug_pad(1, 0x045e, 0x028e, Unit::Unknown);
    d.frame();
    assert_eq!(begun(&d.push(1, B::South)), [A::Select]);
    assert_eq!(begun(&d.push(1, B::East)), [A::Order]);
    // every button does something or nothing, but never panics
    for b in PAD_BUTTONS {
        d.push(1, b);
    }
}

#[test]
fn rumble_goes_to_the_controller_in_use() {
    use wusel_input::{devices::Rumble, feel};
    let mut d = Desk::new(s4());
    let pad = d.plug_pad(1, 0x045e, 0x0b13, Unit::Unknown);
    d.frame();
    d.input.rumble(0, feel::DONE);
    assert_eq!(d.input.devices.take_rumbles(), [(pad, feel::DONE)]);
    // half as strong, then off
    let key = d.input.devices.get(pad).unwrap().key.clone();
    d.input.devices.set_pad_settings(&key, PadSettings { rumble: 50, ..PadSettings::default() });
    d.input.rumble(0, feel::DONE);
    assert_eq!(d.input.devices.take_rumbles(), [(pad, Rumble { weak: 0.25, ..feel::DONE })]);
    d.input.devices.set_pad_settings(&key, PadSettings { rumble: 0, ..PadSettings::default() });
    d.input.rumble(0, feel::ALARM);
    assert_eq!(d.input.devices.take_rumbles(), []);
    // whoever plays with the keyboard has nothing in their hands
    d.input.devices.set_pad_settings(&key, PadSettings::default());
    d.key(Key::KeyP, true);
    d.frame();
    d.input.rumble(0, feel::ALARM);
    assert_eq!(d.input.devices.take_rumbles(), []);
}

/// A key has a letter on it and a place, and some keyboards have the letters elsewhere: what
/// is written on it counts more.
#[test]
fn letters_before_places() {
    let mut b = Bindings::new(s4(), &Actions::new());
    b.set(C::Match, A::Halt, &[Chord::parse("KeyC").unwrap()]);
    let find = |ch: char| {
        let inputs = [wusel_input::chord::Input::Key(Key::KeyC), wusel_input::chord::Input::Char(ch)];
        b.find(C::Match, &inputs, wusel_input::key::Mods::NONE, &[]).into_iter().map(|h| h.0).collect::<Vec<_>>()
    };
    assert_eq!((find('j'), find('c')), (vec![A::Ping], vec![A::Halt]));
}

/// Twelve players pushing everything at once must cost next to nothing.
#[test]
fn a_frame_is_cheap() {
    let mut d = twelve();
    for n in 0..12 {
        d.push(n, B::Menu);
    }
    d.show(12, &[C::Match, C::Global]);
    for v in &mut d.views {
        v.targets = (0..50).map(|i| Rect::new(v.rect.x + 7.0 * i as f32, v.rect.y, 6.0, 6.0)).collect();
    }
    for n in 0..12 {
        for axis in [PadAxis::LeftX, PadAxis::LeftY, PadAxis::RightX, PadAxis::RightY] {
            d.axis(n, axis, 0.7);
        }
    }
    let start = std::time::Instant::now();
    d.wait(5.0);
    let each = start.elapsed().as_secs_f64() / 300.0 * 1000.0;
    println!("{each:.3} ms per frame");
    // a generous limit for slow and busy machines
    assert!(each < 5.0, "{each} ms");
}

/// Two keys for the graphics are gone since 0.5.5294. A file that has some for them keeps all others, and its lines.
#[test]
fn keys_that_are_gone_do_no_harm() {
    use wusel_input::action::{Action, Actions, Context};
    use wusel_input::chord::Chord;
    use wusel_input::controls::{Controls, Whose};
    use wusel_input::defaults::{Game, Profile};
    let text = "controls = 3\nall.keys.match.next_look = KeyN\ns4.keys.match.previous_look = Shift+KeyN\ns4.keys.match.pause = F2\ns4.keys.match.switch_look = F4\n";
    let actions = Actions::new();
    let mut c = Controls::parse(text);
    let b = c.bindings(Profile::new(Game::S4), &actions);
    let has = |action, key: &str| b.chords(Context::Match, action).contains(&Chord::parse(key).unwrap());
    assert!(has(Action::Pause, "F2") && has(Action::SwitchLook, "F4"));
    c.store(&b, &actions, Whose::Game);
    let sorted = |text: &str| {
        let mut all: Vec<String> = text.lines().map(str::to_owned).collect();
        all.sort();
        all
    };
    assert_eq!(sorted(&c.text()), sorted(text));
}
