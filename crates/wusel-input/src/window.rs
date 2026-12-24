//! winit's events: keyboard, system pointer, wheel, touch and focus, and
//! the single mice of Windows.

use crate::{
    chord::Input,
    device::{EventKind, KEYBOARD, MOUSE, MouseButton, TOUCH, TouchPhase},
    devices::Devices,
    key::{Key, Mods},
};
use winit::{
    event::{ElementState, Ime, KeyEvent, MouseScrollDelta, WindowEvent},
    keyboard::PhysicalKey,
};

/// Touchpads scroll by pixels: so many are one step of a wheel.
const PIXELS: f32 = 50.0;

pub fn mouse_button(b: winit::event::MouseButton) -> MouseButton {
    use winit::event::MouseButton as W;
    match b {
        W::Left => MouseButton::Left,
        W::Right => MouseButton::Right,
        W::Middle => MouseButton::Middle,
        W::Back => MouseButton::Back,
        W::Forward => MouseButton::Forward,
        W::Other(n) => MouseButton::Other(n.clamp(6, 32) as u8),
    }
}

/// winit's keys have the names of ours. Some have no place on a keyboard but only a meaning:
/// the back button (or gesture) of a phone is one of them.
fn key(place: PhysicalKey, meaning: &winit::keyboard::Key) -> Option<Key> {
    match (place, meaning) {
        (PhysicalKey::Code(c), _) => Key::from_name(&format!("{c:?}")),
        (PhysicalKey::Unidentified(_), winit::keyboard::Key::Named(n)) => Key::from_name(&format!("{n:?}")),
        _ => None,
    }
}

/// The character a key types on the player's keyboard, if it is one.
fn char_of(e: &KeyEvent) -> Option<char> {
    match &e.logical_key {
        winit::keyboard::Key::Character(s) => only_char(s),
        _ => None,
    }
}

/// A key as [`crate::bindings::Bindings::find`] wants it: by its place and by what it
/// types. For a game that takes winit's events itself.
pub fn key_inputs(e: &KeyEvent) -> Vec<Input> {
    let place = key(e.physical_key, &e.logical_key);
    place.map_or_else(Vec::new, |k| crate::mapper::key_inputs(k, char_of(e)))
}

/// A key that goes down (not again while it is held), and what it types: for whoever reads keys
/// before the [`Devices`] do.
pub fn pressed(e: &KeyEvent) -> Option<(Key, Option<char>)> {
    let down = e.state == ElementState::Pressed && !e.repeat;
    key(e.physical_key, &e.logical_key).filter(|_| down).map(|k| (k, char_of(e)))
}

/// Up and right are positive.
fn wheel(d: MouseScrollDelta) -> EventKind {
    let (x, y) = match d {
        MouseScrollDelta::LineDelta(x, y) => (x, y),
        MouseScrollDelta::PixelDelta(p) => (p.x as f32 / PIXELS, p.y as f32 / PIXELS),
    };
    EventKind::Wheel { dx: -x, dy: y }
}

/// What a text field takes in.
pub(crate) fn typed(t: &str) -> Option<EventKind> {
    let t: String = t.chars().filter(|c| !c.is_control()).collect();
    (!t.is_empty()).then_some(EventKind::Text(t))
}

fn only_char(s: &str) -> Option<char> {
    let mut c = s.chars();
    c.next().filter(|_| c.next().is_none())
}

impl Devices {
    /// Every event of the game's window; those that are no input do nothing.
    /// On Android, `android_events` comes before it and takes all input.
    pub fn window_event(&mut self, e: &WindowEvent) {
        match e {
            WindowEvent::Focused(f) => self.set_focus(*f),
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                let down = event.state == ElementState::Pressed;
                // keys that were held when the window got the focus belong
                // to whatever the player did elsewhere (Alt+Tab)
                if *is_synthetic && down {
                    return;
                }
                let ch = char_of(event);
                if let Some(key) = key(event.physical_key, &event.logical_key) {
                    self.window(KEYBOARD, EventKind::Key { key, ch, down, repeat: event.repeat });
                }
                if down && !self.holds(Mods::SUPER) {
                    if let Some(t) = event.text.as_deref().and_then(typed) {
                        self.window(KEYBOARD, t);
                    }
                }
            }
            WindowEvent::Ime(Ime::Commit(t)) => {
                if let Some(t) = typed(t) {
                    self.window(KEYBOARD, t);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32, position.y as f32);
                self.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed;
                self.window(MOUSE, EventKind::Button { button: mouse_button(*button), down });
            }
            WindowEvent::MouseWheel { delta, .. } => self.window(MOUSE, wheel(*delta)),
            WindowEvent::Touch(t) => {
                let phase = match t.phase {
                    winit::event::TouchPhase::Started => TouchPhase::Down,
                    winit::event::TouchPhase::Moved => TouchPhase::Move,
                    winit::event::TouchPhase::Ended => TouchPhase::Up,
                    winit::event::TouchPhase::Cancelled => TouchPhase::Cancel,
                };
                let (x, y) = (t.location.x as f32, t.location.y as f32);
                self.window(TOUCH, EventKind::Touch { finger: t.id, phase, x, y });
            }
            _ => {}
        }
    }

    /// Raw events, for several mice on Windows; elsewhere they do nothing.
    /// winit must be told to send them only while the window has the focus
    /// (its default).
    #[cfg_attr(not(windows), allow(unused_variables))]
    pub fn device_event(&mut self, id: winit::event::DeviceId, e: &winit::event::DeviceEvent) {
        #[cfg(windows)]
        self.windows_mouse(id, e);
    }
}

#[cfg(windows)]
impl Devices {
    fn windows_mouse(&mut self, id: winit::event::DeviceId, e: &winit::event::DeviceEvent) {
        use crate::devices::{Handle, Raw, Source};
        use winit::{event::DeviceEvent, platform::windows::DeviceIdExtWindows};
        if !self.several_mice() {
            return;
        }
        let at = self.win_mice.iter().position(|m| *m == id);
        if let DeviceEvent::Removed = e {
            if let Some(n) = at {
                self.feed(Handle(Source::Mice, n as u64), Raw::Unplugged);
            }
            return;
        }
        let Some(kind) = raw_mouse(e) else { return };
        // keyboards are announced here as well: a mouse is what acts as one
        let n = at.unwrap_or_else(|| {
            self.win_mice.push(id);
            self.win_mice.len() - 1
        });
        let handle = Handle(Source::Mice, n as u64);
        if !self.knows(handle) {
            self.feed(handle, Raw::Plugged(windows_found(&id.persistent_identifier().unwrap_or_default(), n as u32)));
        }
        self.feed(handle, Raw::Event(kind));
    }
}

#[cfg(any(windows, test))]
fn raw_mouse(e: &winit::event::DeviceEvent) -> Option<EventKind> {
    use winit::event::DeviceEvent;
    Some(match e {
        DeviceEvent::MouseMotion { delta: (x, y) } => {
            let (dx, dy) = (*x as f32, *y as f32);
            // tablets and remote desktops report places, not movements;
            // winit hands them on as if they were
            if dx.hypot(dy) > 3000.0 {
                return None;
            }
            EventKind::Motion { dx, dy }
        }
        DeviceEvent::MouseWheel { delta } => wheel(*delta),
        DeviceEvent::Button { button, state } => {
            let button = match button {
                0 => MouseButton::Left,
                1 => MouseButton::Right,
                2 => MouseButton::Middle,
                3 => MouseButton::Back,
                4 => MouseButton::Forward,
                n => MouseButton::Other((*n).clamp(5, 31) as u8 + 1),
            };
            EventKind::Button { button, down: *state == ElementState::Pressed }
        }
        _ => return None,
    })
}

/// `\\?\HID#VID_046D&PID_C077#7&2a8a4d1&0&0000#{378de44c-…}`
#[cfg(any(windows, test))]
fn windows_found(path: &str, order: u32) -> crate::devices::Found {
    use crate::devices::{Found, Unit};
    let up = path.to_ascii_uppercase();
    let hex = |tag: &str| {
        let at = up.find(tag)? + tag.len();
        // Bluetooth: `VID&0002046d`, the maker is in the last four digits
        let digits: String = up[at..].chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        u16::from_str_radix(&digits[digits.len().saturating_sub(4)..], 16).ok()
    };
    Found {
        mouse: true,
        name: "Mouse".into(),
        vendor: hex("VID_").or_else(|| hex("VID&")).unwrap_or(0),
        product: hex("PID_").or_else(|| hex("PID&")).unwrap_or(0),
        unit: if path.is_empty() { Unit::Unknown } else { Unit::Port(up) },
        order,
        ..Found::default()
    }
}

/// Android's names of keys (`android_activity::input::Keycode`).
#[cfg(any(target_os = "android", test))]
pub(crate) fn android_key(name: &str) -> Option<Key> {
    if name.len() == 1 {
        return Key::from_name(&format!("Key{name}"));
    }
    if let Some(n) = name.strip_prefix("Keycode") {
        return Key::from_name(&format!("Digit{n}"));
    }
    let same = match name {
        "DpadUp" => "ArrowUp",
        "DpadDown" => "ArrowDown",
        "DpadLeft" => "ArrowLeft",
        "DpadRight" => "ArrowRight",
        "DpadCenter" => "Enter",
        "Del" => "Backspace",
        "ForwardDel" => "Delete",
        "MoveHome" => "Home",
        "MoveEnd" => "End",
        "CtrlLeft" => "ControlLeft",
        "CtrlRight" => "ControlRight",
        "MetaLeft" => "SuperLeft",
        "MetaRight" => "SuperRight",
        "Grave" => "Backquote",
        "Equals" => "Equal",
        "LeftBracket" => "BracketLeft",
        "RightBracket" => "BracketRight",
        "Apostrophe" => "Quote",
        "Sysrq" => "PrintScreen",
        "Break" => "Pause",
        "Menu" => "ContextMenu",
        "Back" => "BrowserBack",
        "NumpadDot" => "NumpadDecimal",
        "NumpadEquals" => "NumpadEqual",
        // the phone's own home button never arrives, and is not ours
        "Home" => return None,
        n => n,
    };
    Key::from_name(same)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::Unit;
    use winit::keyboard::KeyCode as K;

    #[test]
    fn keys_have_the_same_names() {
        for (code, ours) in [
            (K::KeyA, Key::KeyA),
            (K::KeyZ, Key::KeyZ),
            (K::Digit0, Key::Digit0),
            (K::F12, Key::F12),
            (K::Escape, Key::Escape),
            (K::Enter, Key::Enter),
            (K::Space, Key::Space),
            (K::ArrowUp, Key::ArrowUp),
            (K::ShiftLeft, Key::ShiftLeft),
            (K::ControlRight, Key::ControlRight),
            (K::AltLeft, Key::AltLeft),
            (K::SuperLeft, Key::SuperLeft),
            (K::Backquote, Key::Backquote),
            (K::BracketLeft, Key::BracketLeft),
            (K::IntlBackslash, Key::IntlBackslash),
            (K::Numpad5, Key::Numpad5),
            (K::NumpadAdd, Key::NumpadAdd),
            (K::NumpadEnter, Key::NumpadEnter),
            (K::PrintScreen, Key::PrintScreen),
            (K::ContextMenu, Key::ContextMenu),
            (K::BrowserBack, Key::BrowserBack),
        ] {
            assert_eq!(key(PhysicalKey::Code(code), &winit::keyboard::Key::Dead(None)), Some(ours));
        }
    }

    #[test]
    fn the_back_button_of_a_phone_has_only_a_meaning() {
        use winit::keyboard::{Key as Meaning, NamedKey, NativeKeyCode};
        let place = PhysicalKey::Unidentified(NativeKeyCode::Android(4));
        assert_eq!(key(place, &Meaning::Named(NamedKey::BrowserBack)), Some(Key::BrowserBack));
        assert_eq!(key(place, &Meaning::Character("x".into())), None);
    }

    #[test]
    fn android_names() {
        for (name, ours) in [
            ("A", Key::KeyA),
            ("Keycode7", Key::Digit7),
            ("DpadUp", Key::ArrowUp),
            ("Del", Key::Backspace),
            ("ForwardDel", Key::Delete),
            ("Back", Key::BrowserBack),
            ("F3", Key::F3),
            ("Numpad3", Key::Numpad3),
            ("Space", Key::Space),
            ("Escape", Key::Escape),
            ("CtrlLeft", Key::ControlLeft),
        ] {
            assert_eq!(android_key(name), Some(ours), "{name}");
        }
        assert_eq!(android_key("Home"), None);
        assert_eq!(android_key("ButtonA"), None);
    }

    #[test]
    fn mice_of_windows() {
        let f = windows_found(r"\\?\HID#VID_046D&PID_C077#7&2a8a4d1&0&0000#{378de44c-56ef-11d1-bc8c-00a0c91405dd}", 0);
        assert_eq!((f.vendor, f.product), (0x046d, 0xc077));
        assert!(matches!(f.unit, Unit::Port(_)));
        let f = windows_found(r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_Dev_VID&02046d_PID&b034_REV&0007#a", 0);
        assert_eq!((f.vendor, f.product), (0x046d, 0xb034));
        assert_eq!(windows_found("", 0).unit, Unit::Unknown);
        assert_eq!(windows_found(r"\\?\HID#VID_", 0).vendor, 0);

        use winit::event::DeviceEvent as D;
        assert_eq!(raw_mouse(&D::MouseMotion { delta: (3.0, -2.0) }), Some(EventKind::Motion { dx: 3.0, dy: -2.0 }));
        assert_eq!(raw_mouse(&D::MouseMotion { delta: (32000.0, 9000.0) }), None);
        let side = D::Button { button: 5, state: ElementState::Pressed };
        assert_eq!(raw_mouse(&side), Some(EventKind::Button { button: MouseButton::Other(6), down: true }));
        assert_eq!(raw_mouse(&D::Added), None);
    }

    #[test]
    fn wheels_and_text() {
        let up = EventKind::Wheel { dx: -0.0, dy: 1.0 };
        assert_eq!(wheel(MouseScrollDelta::LineDelta(0.0, 1.0)), up);
        assert_eq!(wheel(MouseScrollDelta::PixelDelta((0.0, 50.0).into())), up);
        assert_eq!(typed("\u{3}"), None);
        assert_eq!(typed("ä"), Some(EventKind::Text("ä".into())));
        assert_eq!((only_char("ab"), only_char("ß"), only_char("")), (None, Some('ß'), None));
    }

    #[test]
    fn window_events_become_ours() {
        let mut d = Devices::simulated();
        let device_id = winit::event::DeviceId::dummy();
        d.window_event(&WindowEvent::CursorMoved { device_id, position: (5.0, 6.0).into() });
        d.window_event(&WindowEvent::CursorMoved { device_id, position: (8.0, 6.0).into() });
        let button = winit::event::MouseButton::Left;
        d.window_event(&WindowEvent::MouseInput { device_id, state: ElementState::Pressed, button });
        d.window_event(&WindowEvent::Focused(false));
        let kinds: Vec<EventKind> = d.poll().into_iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [
                EventKind::Cursor { x: 5.0, y: 6.0, dx: 0.0, dy: 0.0 },
                EventKind::Cursor { x: 8.0, y: 6.0, dx: 3.0, dy: 0.0 },
                EventKind::Button { button: MouseButton::Left, down: true },
                EventKind::Button { button: MouseButton::Left, down: false },
            ]
        );
    }
}
