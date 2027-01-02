//! Touch screens (Android, touch laptops): finger gestures become the mouse
//! events the game already understands.
//!
//! - tap: left click (press + release at the finger)
//! - hold still for half a second, then lift: right click (move order)
//! - hold still, then drag: left drag (selection box); while somebody is selected, another
//!   order ([`TouchInput::ring`], `wusel_input::ring`)
//! - drag: scrolls the map (middle-button drag); in the menu it scrolls lists;
//!   in select mode (touch button) it draws a selection box right away
//! - two fingers: pinch to zoom (mouse wheel) and pan at the same time
//!   (middle-button drag at the midpoint; the game zooms around the cursor
//!   while dragging, so both fingers stay on the same spots of the map); in 3D they turn the view when they
//!   turn, and tilt it when both go up or down ([`TouchInput::turned`])

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use winit::dpi::PhysicalPosition;
use winit::event::{
    DeviceId, ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent,
};

const HOLD: Duration = Duration::from_millis(450);
/// A picture that took longer counts as one of this length.
const SLOW: Duration = Duration::from_millis(100);

/// For tests: `WUSEL_TOUCH=1` or `--phone` make the mouse a finger and the pages those of a phone.
pub fn imitated() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("WUSEL_TOUCH").is_some_and(|v| v == "1"));
    *ON || WANTED.load(Ordering::Relaxed)
}

static WANTED: AtomicBool = AtomicBool::new(false);

/// As if the program had been started with `WUSEL_TOUCH=1`.
pub fn start_imitating() {
    WANTED.store(true, Ordering::Relaxed);
}

/// Fingers are what people here have.
pub fn is_phone() -> bool {
    cfg!(target_os = "android") || imitated()
}

/// The mouse's event as one of a finger; `mouse` and `down` are what is remembered.
pub fn imitate(event: WindowEvent, mouse: &mut (f64, f64), down: &mut bool) -> Option<WindowEvent> {
    let (device_id, phase) = match event {
        WindowEvent::CursorMoved { device_id, position } => {
            *mouse = position.into();
            (device_id, down.then_some(TouchPhase::Moved)?)
        }
        WindowEvent::MouseInput { device_id, state, button: MouseButton::Left } => {
            *down = state == ElementState::Pressed;
            (device_id, if *down { TouchPhase::Started } else { TouchPhase::Ended })
        }
        WindowEvent::MouseInput { .. } => return None,
        other => return Some(other),
    };
    let location = PhysicalPosition::new(mouse.0, mouse.1);
    Some(WindowEvent::Touch(Touch { device_id, phase, location, force: None, id: 1 }))
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Idle,
    /// One finger down, not yet moved far.
    Pending,
    /// Scrolling the map / a list.
    Pan,
    /// Held, then dragged: left-button drag.
    Box,
    /// The same with the ring of orders: a right click when it lifts.
    Ring,
    /// Two fingers: zooming (and panning) until one of them lifts.
    Pinch,
}

pub struct TouchInput {
    fingers: Vec<(u64, (f64, f64))>,
    mode: Mode,
    start: (f64, f64),
    /// How long the first finger has been down, see [`TouchInput::pass`].
    rested: Duration,
    passed: Instant,
    pinch: f64,
    /// Menu list scrolling: pixels not yet turned into a wheel step.
    scroll_acc: f64,
    last: (f64, f64),
    /// Finger movement below this many pixels is still a tap.
    slop: f64,
    /// The finger that is on the line at the top, and where it began.
    line: Option<(u64, (f64, f64))>,
    /// Select mode (touch button): a one-finger drag draws a selection box
    /// instead of moving the map.
    pub select: bool,
    /// Where the finger came down a held one chooses an order from a ring.
    pub ring: bool,
    /// A finger that rested taps all the same: nothing is ordered by holding.
    pub plain: bool,
    /// The view can be turned and tilted: two fingers do that, too.
    pub turns: bool,
    /// So many steps to the right and further up they have done since somebody took them away.
    pub turned: [f32; 2],
    /// Finds out what two fingers mean, as in the other games.
    pair: wusel_input::touch::Touch,
}

impl Default for TouchInput {
    fn default() -> Self {
        Self {
            fingers: Vec::new(),
            mode: Mode::Idle,
            start: (0.0, 0.0),
            rested: Duration::ZERO,
            passed: Instant::now(),
            pinch: 0.0,
            scroll_acc: 0.0,
            last: (0.0, 0.0),
            slop: 24.0,
            line: None,
            select: false,
            ring: false,
            plain: false,
            turns: false,
            turned: [0.0; 2],
            pair: Default::default(),
        }
    }
}

/// A placeholder id; the game never looks at device ids.
fn dev() -> DeviceId {
    DeviceId::dummy()
}

fn moved(x: f64, y: f64) -> WindowEvent {
    WindowEvent::CursorMoved {
        device_id: dev(),
        position: PhysicalPosition::new(x, y),
    }
}

fn button(b: MouseButton, down: bool) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id: dev(),
        state: if down {
            ElementState::Pressed
        } else {
            ElementState::Released
        },
        button: b,
    }
}

fn wheel(lines: f32) -> WindowEvent {
    WindowEvent::MouseWheel {
        device_id: dev(),
        delta: MouseScrollDelta::LineDelta(0.0, lines),
        phase: TouchPhase::Moved,
    }
}

impl TouchInput {
    /// Scale the tap tolerance with the screen (about 1/45 of its height).
    pub fn set_screen(&mut self, height: u32) {
        self.slop = (height as f64 / 45.0).max(12.0);
        self.pair.set_height(height as f32);
    }

    fn spread(&self) -> f64 {
        match self.fingers.as_slice() {
            [(_, a), (_, b), ..] => ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt(),
            _ => 0.0,
        }
    }

    fn midpoint(&self) -> Option<(f64, f64)> {
        match self.fingers.as_slice() {
            [(_, a), (_, b), ..] => Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)),
            _ => None,
        }
    }

    /// Start a two-finger gesture: zoom, and on the map also pan.
    fn start_pinch(&mut self, menu: bool, out: &mut Vec<WindowEvent>) {
        self.mode = Mode::Pinch;
        self.pinch = self.spread();
        if !menu && let Some(m) = self.midpoint() {
            out.push(moved(m.0, m.1));
            out.push(button(MouseButton::Middle, true));
        }
    }

    /// Between any two pictures, for the time that a finger rests. When one takes long, the
    /// finger may have lifted long ago and only nobody could look: that must not make a
    /// right click of a tap.
    pub fn pass(&mut self) {
        self.rested += self.passed.elapsed().min(SLOW);
        self.passed = Instant::now();
    }

    /// Where the ring of orders is open: the place the finger came down at.
    pub fn ringing(&self) -> Option<(f64, f64)> {
        let held = self.mode == Mode::Pending && self.rested >= HOLD && self.ring && !self.select;
        (held || self.mode == Mode::Ring).then_some(self.start)
    }

    /// No finger down.
    pub fn idle(&self) -> bool {
        self.fingers.is_empty()
    }

    /// The fingers belong to somebody else now.
    pub fn let_go(&mut self) {
        self.fingers.clear();
        self.mode = Mode::Idle;
        self.pair = Default::default();
        self.pair.set_height(self.slop as f32 * 45.0);
    }

    /// Whether this finger, which is lifted now, has only tapped where a match says what it is waiting
    /// for: in the middle, in all games at most a fifth of the way down.
    pub fn taps_line(&mut self, t: &Touch, (w, h): (u32, u32), scale: f32) -> bool {
        let (x, y) = (t.location.x, t.location.y);
        match t.phase {
            TouchPhase::Started => {
                let on = (0.2..0.8).contains(&(x / f64::from(w))) && y < 0.2 * f64::from(h) + 45.0 * f64::from(scale);
                self.line = on.then_some((t.id, (x, y)));
                false
            }
            TouchPhase::Moved => false,
            TouchPhase::Ended => self.line.take().is_some_and(|(id, at)| id == t.id && (x - at.0).abs() + (y - at.1).abs() <= self.slop),
            TouchPhase::Cancelled => {
                self.line = None;
                false
            }
        }
    }

    /// The mouse events for one touch event. `menu`: the main menu is shown
    /// (a drag scrolls its lists instead of the map).
    pub fn handle(&mut self, t: Touch, menu: bool) -> Vec<WindowEvent> {
        let p = (t.location.x, t.location.y);
        let mut out = Vec::new();
        let only_turns = self.turn(&t, menu);
        match t.phase {
            TouchPhase::Started => {
                self.fingers.retain(|f| f.0 != t.id);
                self.fingers.push((t.id, p));
                if self.fingers.len() == 1 {
                    self.mode = Mode::Pending;
                    self.start = p;
                    self.last = p;
                    self.rested = Duration::ZERO;
                    self.passed = Instant::now();
                    self.scroll_acc = 0.0;
                    out.push(moved(p.0, p.1));
                } else {
                    match self.mode {
                        Mode::Pan if !menu => out.push(button(MouseButton::Middle, false)),
                        Mode::Box => {
                            out.push(moved(self.start.0, self.start.1));
                            out.push(button(MouseButton::Left, false));
                        }
                        Mode::Pinch if !menu => out.push(button(MouseButton::Middle, false)),
                        _ => {}
                    }
                    self.start_pinch(menu, &mut out);
                }
            }
            TouchPhase::Moved => {
                if let Some(f) = self.fingers.iter_mut().find(|f| f.0 == t.id) {
                    f.1 = p;
                }
                match self.mode {
                    Mode::Pending => {
                        let d = (p.0 - self.start.0).abs() + (p.1 - self.start.1).abs();
                        if d > self.slop {
                            if self.ringing().is_some() && !menu {
                                self.mode = Mode::Ring;
                            } else if (self.select || self.rested >= HOLD) && !menu {
                                self.mode = Mode::Box;
                                out.push(moved(self.start.0, self.start.1));
                                out.push(button(MouseButton::Left, true));
                            } else {
                                self.mode = Mode::Pan;
                                if !menu {
                                    out.push(moved(self.start.0, self.start.1));
                                    out.push(button(MouseButton::Middle, true));
                                }
                            }
                            out.extend(self.drag(p, menu));
                        }
                    }
                    Mode::Pan | Mode::Box | Mode::Ring => out.extend(self.drag(p, menu)),
                    Mode::Pinch if only_turns => {}
                    Mode::Pinch => {
                        let s = self.spread();
                        if self.pinch > 1.0 && s > 1.0 {
                            let steps = (s / self.pinch).ln() / 1.15f64.ln();
                            if steps.abs() >= 0.05 {
                                // zoom around the previous midpoint first,
                                // then pan it to where the fingers are now
                                out.push(wheel(steps as f32));
                                self.pinch = s;
                            }
                        }
                        if !menu && let Some(m) = self.midpoint() {
                            out.push(moved(m.0, m.1));
                        }
                    }
                    Mode::Idle => {}
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let cancelled = t.phase == TouchPhase::Cancelled;
                self.fingers.retain(|f| f.0 != t.id);
                match self.mode {
                    Mode::Pending if !cancelled => {
                        let b = if self.rested >= HOLD && !menu && !self.plain {
                            MouseButton::Right
                        } else {
                            MouseButton::Left
                        };
                        out.push(moved(self.start.0, self.start.1));
                        out.push(button(b, true));
                        out.push(button(b, false));
                    }
                    Mode::Ring if !cancelled => {
                        out.push(moved(self.start.0, self.start.1));
                        out.push(button(MouseButton::Right, true));
                        out.push(button(MouseButton::Right, false));
                    }
                    Mode::Pan if !menu => out.push(button(MouseButton::Middle, false)),
                    Mode::Box => {
                        out.push(moved(p.0, p.1));
                        out.push(button(MouseButton::Left, false));
                    }
                    Mode::Pinch if !menu && self.fingers.len() == 1 => {
                        out.push(button(MouseButton::Middle, false))
                    }
                    _ => {}
                }
                if self.fingers.is_empty() {
                    self.mode = Mode::Idle;
                } else if self.mode == Mode::Pinch && self.fingers.len() == 1 {
                    // one finger of a pinch lifted: the other one keeps
                    // panning the map (or scrolling a list) from where it is
                    let q = self.fingers[0].1;
                    self.mode = Mode::Pan;
                    self.start = q;
                    self.last = q;
                    self.scroll_acc = 0.0;
                    if !menu {
                        out.push(moved(q.0, q.1));
                        out.push(button(MouseButton::Middle, true));
                    }
                } else if self.mode != Mode::Pinch {
                    self.start_pinch(menu, &mut out);
                } else if self.fingers.len() >= 2 {
                    // a third finger lifted: carry on with the remaining two
                    self.pinch = self.spread();
                    if !menu && let Some(m) = self.midpoint() {
                        out.push(button(MouseButton::Middle, false));
                        out.push(moved(m.0, m.1));
                        out.push(button(MouseButton::Middle, true));
                    }
                }
            }
        }
        out
    }

    /// Whether two fingers turn or tilt the view, or have not moved far enough to say what they do. Then they do
    /// not move the map.
    fn turn(&mut self, t: &Touch, menu: bool) -> bool {
        use wusel_input::action::{Action, Context};
        use wusel_input::touch::Gesture;
        use wusel_input::device::TouchPhase as Phase;
        self.pair.turns = self.turns;
        let mut out = Vec::new();
        self.pair.set_contexts(if menu { &[Context::Menu] } else { &[Context::Match] }, &mut out);
        out.clear();
        let phase = match t.phase {
            TouchPhase::Started => Phase::Down,
            TouchPhase::Moved => Phase::Move,
            TouchPhase::Ended => Phase::Up,
            TouchPhase::Cancelled => Phase::Cancel,
        };
        self.pair.event(t.id, phase, t.location.x as f32, t.location.y as f32, &mut out);
        for g in &out {
            let Gesture::Act(act) = g else { continue };
            match act.action {
                Action::TurnLeft => self.turned[0] -= act.amount,
                Action::TurnRight => self.turned[0] += act.amount,
                Action::TiltUp => self.turned[1] += act.amount,
                Action::TiltDown => self.turned[1] -= act.amount,
                _ => {}
            }
        }
        // (where they move it, it says where they are)
        self.turns && !menu && !out.iter().any(|g| matches!(g, Gesture::Point(..)))
    }

    fn drag(&mut self, p: (f64, f64), menu: bool) -> Vec<WindowEvent> {
        let mut out = Vec::new();
        if menu && self.mode == Mode::Pan {
            // a finger moving up scrolls the list down
            self.scroll_acc += p.1 - self.last.1;
            let step = self.slop * 1.5;
            let lines = (self.scroll_acc / step).trunc();
            if lines != 0.0 {
                self.scroll_acc -= lines * step;
                out.push(wheel(lines as f32));
            }
        } else {
            out.push(moved(p.0, p.1));
        }
        self.last = p;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::event::Force;

    fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
        Touch {
            device_id: dev(),
            phase,
            location: PhysicalPosition::new(x, y),
            force: None::<Force>,
            id,
        }
    }

    fn names(v: &[WindowEvent]) -> Vec<String> {
        v.iter()
            .map(|e| match e {
                WindowEvent::CursorMoved { .. } => "move".to_string(),
                WindowEvent::MouseInput { state, button, .. } => format!("{button:?}{state:?}"),
                WindowEvent::MouseWheel { .. } => "wheel".to_string(),
                _ => "?".to_string(),
            })
            .collect()
    }

    #[test]
    fn tap_is_a_left_click() {
        let mut t = TouchInput::default();
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        let up = t.handle(touch(1, TouchPhase::Ended, 102.0, 101.0), false);
        assert_eq!(names(&up), ["move", "LeftPressed", "LeftReleased"]);
    }

    /// Only a tap on the line itself counts, not a hand that drags the map there.
    #[test]
    fn the_line_at_the_top() {
        let mut t = TouchInput::default();
        let mut finger = |from: (f64, f64), to: (f64, f64)| {
            let mut one = |phase, (x, y)| t.taps_line(&touch(1, phase, x, y), (1000, 500), 1.0);
            assert!(!one(TouchPhase::Started, from) && !one(TouchPhase::Moved, to));
            one(TouchPhase::Ended, to)
        };
        assert!(finger((500.0, 110.0), (503.0, 112.0)) && finger((400.0, 20.0), (400.0, 20.0)));
        assert!(!finger((500.0, 110.0), (600.0, 112.0)), "drags the map");
        assert!(!finger((500.0, 300.0), (500.0, 300.0)) && !finger((50.0, 110.0), (50.0, 110.0)), "somewhere else");
    }

    #[test]
    fn drag_pans_with_the_middle_button() {
        let mut t = TouchInput::default();
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        let m = t.handle(touch(1, TouchPhase::Moved, 200.0, 100.0), false);
        assert_eq!(names(&m), ["move", "MiddlePressed", "move"]);
        let up = t.handle(touch(1, TouchPhase::Ended, 200.0, 100.0), false);
        assert_eq!(names(&up), ["MiddleReleased"]);
    }

    #[test]
    fn pinch_zooms() {
        let mut t = TouchInput::default();
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        t.handle(touch(2, TouchPhase::Started, 200.0, 100.0), false);
        let m = t.handle(touch(2, TouchPhase::Moved, 300.0, 100.0), false);
        assert_eq!(names(&m), ["wheel", "move"]);
        // lifting fingers after a pinch clicks nothing, only ends the drag
        let up = t.handle(touch(2, TouchPhase::Ended, 300.0, 100.0), false);
        assert_eq!(names(&up), ["MiddleReleased", "move", "MiddlePressed"]);
        let up = t.handle(touch(1, TouchPhase::Ended, 100.0, 100.0), false);
        assert_eq!(names(&up), ["MiddleReleased"]);
    }

    #[test]
    fn one_finger_left_after_a_pinch_pans() {
        let mut t = TouchInput::default();
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        t.handle(touch(2, TouchPhase::Started, 200.0, 100.0), false);
        t.handle(touch(2, TouchPhase::Moved, 300.0, 100.0), false);
        t.handle(touch(2, TouchPhase::Ended, 300.0, 100.0), false);
        let m = t.handle(touch(1, TouchPhase::Moved, 150.0, 140.0), false);
        assert_eq!(names(&m), ["move"]);
        match m[0] {
            WindowEvent::CursorMoved { position, .. } => {
                assert_eq!((position.x, position.y), (150.0, 140.0))
            }
            _ => unreachable!(),
        }
        // and a second finger again starts a new pinch
        let d = t.handle(touch(3, TouchPhase::Started, 300.0, 140.0), false);
        assert_eq!(names(&d), ["MiddleReleased", "move", "MiddlePressed"]);
    }

    #[test]
    fn pinch_pans_at_the_midpoint() {
        let mut t = TouchInput::default();
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        let d = t.handle(touch(2, TouchPhase::Started, 200.0, 100.0), false);
        assert_eq!(names(&d), ["move", "MiddlePressed"]);
        // both fingers move right: the cursor follows their midpoint
        t.handle(touch(1, TouchPhase::Moved, 150.0, 100.0), false);
        let m = t.handle(touch(2, TouchPhase::Moved, 250.0, 100.0), false);
        assert_eq!(names(&m).last().unwrap(), "move");
        match m[m.len() - 1] {
            WindowEvent::CursorMoved { position, .. } => assert_eq!(position.x, 200.0),
            _ => unreachable!(),
        }
    }

    /// Two fingers that turn leave the map where it is, or take it along; both up only tilts.
    #[test]
    fn two_fingers_turn_and_tilt_in_3d() {
        let run = |turns: bool, ways: [[f64; 2]; 2]| {
            let mut t = TouchInput { turns, ..TouchInput::default() };
            t.set_screen(900);
            t.handle(touch(1, TouchPhase::Started, 300.0, 300.0), false);
            t.handle(touch(2, TouchPhase::Started, 500.0, 300.0), false);
            let mut wheel = false;
            for i in 1..=20 {
                for (n, x) in [(0, 300.0), (1, 500.0)] {
                    let by = ways[n].map(|w| w * f64::from(i) / 20.0);
                    let out = t.handle(touch(n as u64 + 1, TouchPhase::Moved, x + by[0], 300.0 + by[1]), false);
                    wheel |= names(&out).contains(&"wheel".to_string());
                }
            }
            (t.turned, wheel)
        };
        let (tilted, wheel) = run(true, [[0.0, -120.0], [0.0, -120.0]]);
        assert!(tilted[1] > 1.0 && tilted[0] == 0.0 && !wheel, "{tilted:?}");
        let (turned, _) = run(true, [[60.0, 150.0], [-60.0, -150.0]]);
        assert!(turned[0].abs() > 1.0 && turned[1] == 0.0, "{turned:?}");
        assert_eq!(run(false, [[0.0, -120.0], [0.0, -120.0]]).0, [0.0; 2], "the flat picture does not turn");
        assert!(run(true, [[-100.0, 0.0], [100.0, 0.0]]).1, "and pinching goes on");
    }

    #[test]
    fn a_slow_picture_makes_no_right_click() {
        let mut t = TouchInput::default();
        let lifts = |t: &mut TouchInput| names(&t.handle(touch(1, TouchPhase::Ended, 100.0, 100.0), false));
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        std::thread::sleep(HOLD + SLOW);
        t.pass();
        assert_eq!(lifts(&mut t), ["move", "LeftPressed", "LeftReleased"]);
        // one that really rests
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        for _ in 0..12 {
            std::thread::sleep(HOLD / 10);
            t.pass();
        }
        assert_eq!(lifts(&mut t), ["move", "RightPressed", "RightReleased"]);
    }

    #[test]
    fn a_held_finger_turns_the_ring() {
        let mut t = TouchInput { ring: true, ..TouchInput::default() };
        let rest = |t: &mut TouchInput| {
            for _ in 0..12 {
                std::thread::sleep(HOLD / 10);
                t.pass();
            }
        };
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        assert_eq!(t.ringing(), None);
        rest(&mut t);
        assert_eq!(t.ringing(), Some((100.0, 100.0)));
        let m = t.handle(touch(1, TouchPhase::Moved, 200.0, 100.0), false);
        assert_eq!(names(&m), ["move"]);
        assert_eq!(t.ringing(), Some((100.0, 100.0)));
        let up = t.handle(touch(1, TouchPhase::Ended, 200.0, 100.0), false);
        assert_eq!(names(&up), ["move", "RightPressed", "RightReleased"]);
        assert_eq!(t.ringing(), None);
        // a second finger ends it without an order
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), false);
        rest(&mut t);
        t.handle(touch(1, TouchPhase::Moved, 200.0, 100.0), false);
        t.handle(touch(2, TouchPhase::Started, 300.0, 100.0), false);
        assert_eq!(t.ringing(), None);
        t.handle(touch(1, TouchPhase::Ended, 200.0, 100.0), false);
        let up = t.handle(touch(2, TouchPhase::Ended, 300.0, 100.0), false);
        assert_eq!(names(&up), ["MiddleReleased"]);
    }

    #[test]
    fn menu_drag_scrolls() {
        let mut t = TouchInput::default();
        t.handle(touch(1, TouchPhase::Started, 100.0, 100.0), true);
        let m = t.handle(touch(1, TouchPhase::Moved, 100.0, 200.0), true);
        assert!(names(&m).contains(&"wheel".to_string()));
    }
}
