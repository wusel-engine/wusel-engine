//! Android's input queue, read instead of winit, which knows neither
//! controllers nor mice there.

use crate::{
    device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadAxis, PadButton, TOUCH, TouchPhase},
    devices::{Devices, Found, Handle, Raw, Source},
    window::{android_key, typed},
};
use std::time::{Duration, Instant};
use winit::platform::android::activity::{
    AndroidApp, InputStatus,
    input::{
        Axis, InputEvent, KeyAction, KeyEvent, KeyMapChar, Keycode, MotionAction, MotionEvent, ToolType,
    },
};

/// Between two looks for controllers that went away: Android's queue says
/// nothing about it.
const LOOK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct State {
    /// Android's numbers of the controllers.
    pads: Vec<i32>,
    accent: Option<char>,
    looked: Option<Instant>,
}

const GAMEPAD: u32 = 0x401;
const JOYSTICK: u32 = 0x0100_0010;

fn is_pad(source: u32) -> bool {
    source & GAMEPAD == GAMEPAD || source & JOYSTICK == JOYSTICK
}

fn pad_button(code: Keycode) -> Option<PadButton> {
    Some(match code {
        Keycode::ButtonA => PadButton::South,
        Keycode::ButtonB => PadButton::East,
        Keycode::ButtonX => PadButton::West,
        Keycode::ButtonY => PadButton::North,
        Keycode::ButtonL1 => PadButton::LeftBumper,
        Keycode::ButtonR1 => PadButton::RightBumper,
        Keycode::ButtonL2 => PadButton::LeftTrigger,
        Keycode::ButtonR2 => PadButton::RightTrigger,
        Keycode::ButtonThumbl => PadButton::LeftStick,
        Keycode::ButtonThumbr => PadButton::RightStick,
        Keycode::ButtonSelect | Keycode::Back => PadButton::View,
        Keycode::ButtonStart | Keycode::Menu => PadButton::Menu,
        Keycode::ButtonMode => PadButton::Guide,
        Keycode::DpadUp => PadButton::Up,
        Keycode::DpadDown => PadButton::Down,
        Keycode::DpadLeft => PadButton::Left,
        Keycode::DpadRight => PadButton::Right,
        _ => return None,
    })
}

impl Devices {
    /// Android only. To be called in winit's `new_events`, which comes right
    /// before winit reads the queue: everything is taken from it here, and
    /// winit finds nothing.
    ///
    /// `describe`: what Java's `InputDevice` says about a device number;
    /// `None` when it is gone. `Found::unit` should be
    /// `Unit::Serial(getDescriptor())`, `order` the number.
    pub fn android_events(&mut self, app: &AndroidApp, describe: &mut dyn FnMut(i32) -> Option<Found>) {
        if self.android.looked.is_none_or(|t| t.elapsed() >= LOOK) {
            self.android.looked = Some(Instant::now());
            let gone: Vec<i32> = self.android.pads.iter().copied().filter(|p| describe(*p).is_none()).collect();
            for id in gone {
                self.android.pads.retain(|p| *p != id);
                self.feed(Handle(Source::Android, id as u64), Raw::Unplugged);
            }
        }
        let mut events = match app.input_events_iter() {
            Ok(e) => e,
            Err(e) => {
                log::warn!("input: {e}");
                return;
            }
        };
        while events.next(|e| match e {
            InputEvent::MotionEvent(m) => {
                self.motion(m, describe);
                InputStatus::Handled
            }
            InputEvent::KeyEvent(k) => self.android_key(app, k, describe),
            _ => InputStatus::Unhandled,
        }) {}
    }

    fn android_pad(&mut self, id: i32, describe: &mut dyn FnMut(i32) -> Option<Found>) -> Handle {
        let handle = Handle(Source::Android, id as u64);
        if !self.android.pads.contains(&id) {
            self.android.pads.push(id);
            let found = describe(id).unwrap_or_else(|| Found { name: "Controller".into(), ..Found::default() });
            self.feed(handle, Raw::Plugged(found));
        }
        handle
    }

    fn motion(&mut self, m: &MotionEvent<'_>, describe: &mut dyn FnMut(i32) -> Option<Found>) {
        let source = u32::from(m.source());
        if source & JOYSTICK == JOYSTICK {
            if m.action() == MotionAction::Move && m.pointer_count() > 0 {
                let handle = self.android_pad(m.device_id(), describe);
                self.sticks(handle, m);
            }
            return;
        }
        if m.pointer_count() == 0 {
            return;
        }
        let first = m.pointer_at_index(0);
        let mouse = first.tool_type() == ToolType::Mouse || matches!(m.action(), MotionAction::HoverMove | MotionAction::Scroll);
        if mouse {
            self.window(MOUSE, EventKind::Cursor { x: first.x(), y: first.y(), dx: 0.0, dy: 0.0 });
            let state = m.button_state();
            // a touchpad's tap has no button
            let bare = state.0 == 0 && matches!(m.action(), MotionAction::Down | MotionAction::Move);
            for (button, down) in [
                (MouseButton::Left, state.primary() || bare),
                (MouseButton::Right, state.secondary()),
                (MouseButton::Middle, state.teriary()),
                (MouseButton::Back, state.back()),
                (MouseButton::Forward, state.forward()),
            ] {
                // only changes come out at the other end
                self.window(MOUSE, EventKind::Button { button, down });
            }
            if m.action() == MotionAction::Scroll {
                let (dx, dy) = (first.axis_value(Axis::Hscroll), first.axis_value(Axis::Vscroll));
                self.window(MOUSE, EventKind::Wheel { dx, dy });
            }
            return;
        }
        let phase = match m.action() {
            MotionAction::Down | MotionAction::PointerDown => TouchPhase::Down,
            MotionAction::Up | MotionAction::PointerUp => TouchPhase::Up,
            MotionAction::Move => TouchPhase::Move,
            MotionAction::Cancel => TouchPhase::Cancel,
            _ => return,
        };
        let one = matches!(phase, TouchPhase::Down | TouchPhase::Up).then(|| m.pointer_index());
        for p in m.pointers().filter(|p| one.is_none_or(|o| o == p.pointer_index())) {
            self.window(TOUCH, EventKind::Touch { finger: p.pointer_id() as u64, phase, x: p.x(), y: p.y() });
        }
    }

    fn sticks(&mut self, handle: Handle, m: &MotionEvent<'_>) {
        let p = m.pointer_at_index(0);
        let v = |a| p.axis_value(a);
        // half of the makers call the triggers brake and gas
        for (axis, value) in [
            (PadAxis::LeftX, v(Axis::X)),
            (PadAxis::LeftY, v(Axis::Y)),
            (PadAxis::RightX, v(Axis::Z)),
            (PadAxis::RightY, v(Axis::Rz)),
            (PadAxis::LeftTrigger, v(Axis::Ltrigger).max(v(Axis::Brake))),
            (PadAxis::RightTrigger, v(Axis::Rtrigger).max(v(Axis::Gas))),
        ] {
            self.feed(handle, Raw::Event(EventKind::Axis { axis, value }));
        }
        let (x, y) = (v(Axis::HatX), v(Axis::HatY));
        for (button, down) in [
            (PadButton::Left, x < -0.5),
            (PadButton::Right, x > 0.5),
            (PadButton::Up, y < -0.5),
            (PadButton::Down, y > 0.5),
        ] {
            self.feed(handle, Raw::Event(EventKind::Pad { button, down }));
        }
    }

    fn android_key(
        &mut self,
        app: &AndroidApp,
        k: &KeyEvent<'_>,
        describe: &mut dyn FnMut(i32) -> Option<Found>,
    ) -> InputStatus {
        let code = k.key_code();
        if matches!(code, Keycode::VolumeUp | Keycode::VolumeDown | Keycode::VolumeMute) {
            return InputStatus::Unhandled;
        }
        let down = k.action() == KeyAction::Down;
        let repeat = k.repeat_count() > 0;
        if is_pad(u32::from(k.source())) || self.android.pads.contains(&k.device_id()) {
            if let (Some(button), false) = (pad_button(code), repeat) {
                let handle = self.android_pad(k.device_id(), describe);
                self.feed(handle, Raw::Event(EventKind::Pad { button, down }));
            }
            return InputStatus::Handled;
        }
        let ch = self.android_char(app, k, down);
        if let Some(key) = android_key(&format!("{code:?}")) {
            self.window(KEYBOARD, EventKind::Key { key, ch, down, repeat });
        }
        if let (true, false, Some(c)) = (down, k.meta_state().ctrl_on(), ch)
            && let Some(t) = typed(&c.to_string())
        {
            self.window(KEYBOARD, t);
        }
        InputStatus::Handled
    }

    /// The character of a key; an accent waits for the letter it goes on.
    fn android_char(&mut self, app: &AndroidApp, k: &KeyEvent<'_>, down: bool) -> Option<char> {
        let map = app.device_key_character_map(k.device_id()).ok()?;
        match map.get(k.key_code(), k.meta_state()).ok()? {
            KeyMapChar::Unicode(c) => {
                let accent = if down { self.android.accent.take() } else { None };
                accent.and_then(|a| map.get_dead_char(a, c).ok()?).or(Some(c))
            }
            KeyMapChar::CombiningAccent(a) => {
                if down {
                    self.android.accent = Some(a);
                }
                None
            }
            KeyMapChar::None => None,
        }
    }
}
