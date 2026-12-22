//! Controllers through gilrs (Linux: evdev, Windows: Windows.Gaming.Input,
//! macOS: IOKit).

use crate::{
    device::{EventKind, PadAxis, PadButton},
    devices::{Found, Handle, Raw, Rumble, Source, Unit},
};
use gilrs::{
    Axis, Button, EventType, Filter, GamepadId, Gilrs, GilrsBuilder,
    ev::filter::axis_dpad_to_button,
    ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat, Replay, Ticks},
};
use std::time::{Duration, Instant};

pub struct Pads {
    gilrs: Gilrs,
    /// Controllers that were there before us, not told yet.
    news: Vec<GamepadId>,
    /// An effect stops when it is dropped.
    effects: Vec<(Instant, Effect)>,
}

impl Pads {
    pub fn open() -> Option<Pads> {
        // our own dead zones (per controller, round instead of per axis), so
        // only the filter that turns hats into buttons is used
        let gilrs = match GilrsBuilder::new().with_default_filters(false).set_update_state(false).build() {
            Ok(g) => g,
            Err(gilrs::Error::NotImplemented(_)) => return None,
            Err(e) => {
                log::warn!("controllers: {e}");
                return None;
            }
        };
        let news = gilrs.gamepads().map(|(id, _)| id).collect();
        Some(Pads { gilrs, news, effects: Vec::new() })
    }

    fn found(&self, id: GamepadId) -> Found {
        let p = self.gilrs.gamepad(id);
        let guid: String = p.uuid().iter().map(|b| format!("{b:02x}")).collect();
        let (unit, order) = unit(&p, id);
        Found {
            mouse: false,
            name: p.name().to_string(),
            vendor: p.vendor_id().unwrap_or(0),
            product: p.product_id().unwrap_or(0),
            unit,
            rumble: p.is_ff_supported(),
            guid,
            order,
        }
    }

    pub fn poll(&mut self, out: &mut Vec<(Handle, Raw)>) {
        let handle = |id: GamepadId| Handle(Source::Pads, usize::from(id) as u64);
        for id in std::mem::take(&mut self.news) {
            out.push((handle(id), Raw::Plugged(self.found(id))));
        }
        // a stuck device must not keep us here for ever
        for _ in 0..4096 {
            let Some(ev) = self.gilrs.next_event().filter_ev(&axis_dpad_to_button, &mut self.gilrs) else { break };
            self.gilrs.update(&ev);
            let raw = match ev.event {
                EventType::Connected => Raw::Plugged(self.found(ev.id)),
                EventType::Disconnected => Raw::Unplugged,
                // triggers become buttons in `Devices`, at the player's threshold
                EventType::ButtonChanged(Button::LeftTrigger2, value, _) => {
                    Raw::Event(EventKind::Axis { axis: PadAxis::LeftTrigger, value })
                }
                EventType::ButtonChanged(Button::RightTrigger2, value, _) => {
                    Raw::Event(EventKind::Axis { axis: PadAxis::RightTrigger, value })
                }
                EventType::ButtonPressed(b, _) | EventType::ButtonReleased(b, _) => {
                    let down = matches!(ev.event, EventType::ButtonPressed(..));
                    let Some(button) = button(b) else { continue };
                    Raw::Event(EventKind::Pad { button, down })
                }
                EventType::AxisChanged(a, v, _) => {
                    // gilrs: up is positive; the screen: down
                    let (axis, value) = match a {
                        Axis::LeftStickX => (PadAxis::LeftX, v),
                        Axis::LeftStickY => (PadAxis::LeftY, -v),
                        Axis::RightStickX => (PadAxis::RightX, v),
                        Axis::RightStickY => (PadAxis::RightY, -v),
                        _ => continue,
                    };
                    Raw::Event(EventKind::Axis { axis, value })
                }
                _ => continue,
            };
            out.push((handle(ev.id), raw));
        }
        let now = Instant::now();
        self.effects.retain(|(end, _)| *end > now);
    }

    pub fn rumble(&mut self, pad: u64, r: Rumble) {
        let Some(id) = self.gilrs.gamepads().map(|(id, _)| id).find(|id| usize::from(*id) as u64 == pad) else {
            return;
        };
        let ms = (r.seconds * 1000.0) as u32;
        let motor = |kind| BaseEffect {
            kind,
            scheduling: Replay { play_for: Ticks::from_ms(ms), ..Default::default() },
            envelope: Default::default(),
        };
        let magnitude = |v: f32| (v * u16::MAX as f32) as u16;
        let effect = EffectBuilder::new()
            .add_effect(motor(BaseEffectType::Strong { magnitude: magnitude(r.strong) }))
            .add_effect(motor(BaseEffectType::Weak { magnitude: magnitude(r.weak) }))
            .repeat(Repeat::For(Ticks::from_ms(ms)))
            .gamepads(&[id])
            .finish(&mut self.gilrs);
        match effect.and_then(|e| e.play().map(|()| e)) {
            Ok(e) => self.effects.push((Instant::now() + Duration::from_millis(ms as u64 + 100), e)),
            Err(e) => log::debug!("rumble: {e}"),
        }
    }
}

fn button(b: Button) -> Option<PadButton> {
    Some(match b {
        Button::South => PadButton::South,
        Button::East => PadButton::East,
        Button::West => PadButton::West,
        Button::North => PadButton::North,
        Button::LeftTrigger => PadButton::LeftBumper,
        Button::RightTrigger => PadButton::RightBumper,
        Button::LeftThumb => PadButton::LeftStick,
        Button::RightThumb => PadButton::RightStick,
        Button::Select => PadButton::View,
        Button::Start => PadButton::Menu,
        Button::Mode => PadButton::Guide,
        Button::DPadUp => PadButton::Up,
        Button::DPadDown => PadButton::Down,
        Button::DPadLeft => PadButton::Left,
        Button::DPadRight => PadButton::Right,
        _ => return None,
    })
}

/// gilrs gives a returning controller the number of any lost one of the same
/// model; the kernel knows which one it is.
#[cfg(target_os = "linux")]
fn unit(p: &gilrs::Gamepad, _: GamepadId) -> (Unit, u32) {
    use gilrs::LinuxGamepadExt;
    let node = p.devpath().file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let number = node.strip_prefix("event").and_then(|n| n.parse().ok()).unwrap_or(u32::MAX);
    (super::devinput::unit_of(std::path::Path::new(super::devinput::SYS), node), number)
}

/// Windows and macOS: gilrs itself recognizes the device (by the system's
/// id or the entry in the device tree), so its number is as good as a socket.
#[cfg(not(target_os = "linux"))]
fn unit(_: &gilrs::Gamepad, id: GamepadId) -> (Unit, u32) {
    let n = usize::from(id);
    (Unit::Port(format!("gilrs {n}")), n as u32)
}
