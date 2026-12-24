//! Which button pictures a player sees: those of the device they used last.
//! Pictures of a controller while it is used, keys for the keyboard, none
//! for mouse and touch, which point at things. A worn stick, a shaking desk
//! or two devices used at once do not make them flicker.

use crate::{
    device::{DeviceId, Event, EventKind, PadAxis, TouchPhase},
    key::Key,
    kind::PadKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Using {
    Mouse,
    Keys,
    Touch,
    Pad(DeviceId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hints {
    None,
    Keys,
    Pad(PadKind),
}

/// The mouse must get this far (pixels, not counting back and forth) …
const TRAVEL: f32 = 12.0;
/// … without a rest longer than this.
const REST: f64 = 0.25;
/// A stick was pushed on purpose if it got from the middle to here …
const PUSHED: f32 = 0.6;
const MIDDLE: f32 = 0.25;
/// … within this time. Drift is slower and stays near one value.
const PUSH_TIME: f64 = 1.0;
/// While a controller is used, moving the mouse does not count for so long.
const BUSY: f64 = 0.5;
/// Keys do not replace a mouse in use: many play with both at once.
const WITH_MOUSE: f64 = 2.0;
/// Some systems send a finger as a mouse as well.
const AFTER_TOUCH: f64 = 0.5;
/// Plugging in a controller shows its buttons, unless something else is in
/// use: it may only have come back into range.
const IDLE: f64 = 10.0;

#[derive(Clone, Debug)]
pub struct HintTracker {
    using: Using,
    kind: PadKind,
    travel: (f32, f32),
    moved: f64,
    mouse: f64,
    touched: f64,
    pushed: f64,
    /// Any use, whatever the device.
    used: f64,
    /// When each axis was last near the middle.
    middle: Vec<(DeviceId, PadAxis, f64)>,
}

impl HintTracker {
    /// `touch`: a phone or tablet.
    pub fn new(touch: bool) -> HintTracker {
        let never = f64::NEG_INFINITY;
        HintTracker {
            using: if touch { Using::Touch } else { Using::Mouse },
            kind: PadKind::Generic,
            travel: (0.0, 0.0),
            moved: never,
            mouse: never,
            touched: never,
            pushed: never,
            used: never,
            middle: Vec::new(),
        }
    }

    pub fn using(&self) -> Using {
        self.using
    }

    pub fn hints(&self) -> Hints {
        match self.using {
            Using::Mouse | Using::Touch => Hints::None,
            Using::Keys => Hints::Keys,
            Using::Pad(_) => Hints::Pad(self.kind),
        }
    }

    fn pad(&mut self, device: DeviceId, kind: PadKind) {
        self.using = Using::Pad(device);
        self.kind = kind;
        self.travel = (0.0, 0.0);
    }

    /// The controller got another kind (the player's own choice).
    pub fn set_kind(&mut self, device: DeviceId, kind: PadKind) {
        if self.using == Using::Pad(device) {
            self.kind = kind;
        }
    }

    /// `kind`: of the controller the event comes from.
    pub fn event(&mut self, e: &Event, kind: PadKind, now: f64) {
        let device = e.device;
        match e.kind {
            EventKind::Connected if matches!(self.using, Using::Touch) && self.used == f64::NEG_INFINITY => {
                self.pad(device, kind);
            }
            EventKind::Connected if now - self.used > IDLE => self.pad(device, kind),
            EventKind::Disconnected => self.middle.retain(|m| m.0 != device),
            EventKind::Pad { down: true, .. } => {
                (self.pushed, self.used) = (now, now);
                self.pad(device, kind);
            }
            EventKind::Axis { axis, value } => {
                let v = value.abs();
                let at = self.middle.iter().position(|m| (m.0, m.1) == (device, axis));
                if v < MIDDLE {
                    match at {
                        Some(i) => self.middle[i].2 = now,
                        None => self.middle.push((device, axis, now)),
                    }
                } else if v > PUSHED {
                    // the first event of a stick at rest may already be the push
                    let since = at.map_or(f64::NEG_INFINITY, |i| self.middle[i].2);
                    let on_purpose = now - since <= PUSH_TIME;
                    if on_purpose {
                        (self.pushed, self.used) = (now, now);
                        self.pad(device, kind);
                    }
                }
            }
            EventKind::Motion { dx, dy } | EventKind::Cursor { dx, dy, .. } => {
                if now - self.pushed < BUSY || now - self.touched < AFTER_TOUCH {
                    self.travel = (0.0, 0.0);
                    return;
                }
                if now - self.moved > REST {
                    self.travel = (0.0, 0.0);
                }
                self.moved = now;
                self.travel = (self.travel.0 + dx, self.travel.1 + dy);
                if self.travel.0.hypot(self.travel.1) >= TRAVEL {
                    self.travel = (0.0, 0.0);
                    (self.mouse, self.used) = (now, now);
                    self.using = Using::Mouse;
                }
            }
            EventKind::Button { down: true, .. } | EventKind::Wheel { .. } if now - self.touched >= AFTER_TOUCH => {
                (self.mouse, self.used) = (now, now);
                self.using = Using::Mouse;
            }
            // (a phone's gesture for "back" comes as a key, too)
            EventKind::Key { key, down: true, .. } if !key.is_modifier() && key != Key::BrowserBack => {
                self.used = now;
                if self.using != Using::Mouse || now - self.mouse > WITH_MOUSE {
                    self.using = Using::Keys;
                }
            }
            EventKind::Touch { phase: TouchPhase::Down, .. } => {
                (self.touched, self.used) = (now, now);
                self.using = Using::Touch;
            }
            _ => {}
        }
    }
}
