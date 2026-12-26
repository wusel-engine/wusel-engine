//! All devices behind one door: [`Devices`] gives every device a number that
//! survives unplugging, keeps presses and releases in pairs, and hands out
//! one list of events, whether they come from the system or from a test.

use crate::{
    device::{
        DeviceId, DeviceInfo, DeviceKind, Event, EventKind, FIRST_FREE, KEYBOARD, MOUSE, MouseButton, PAD_AXES,
        PadAxis, PadButton, TOUCH, TouchPhase,
    },
    key::{Key, Labels},
    kind::PadKind,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// What was pressed last in this program was a controller's or the glass.
static FAR: AtomicBool = AtomicBool::new(false);

/// Whoever pressed something last did so with a mouse or on a keyboard, and so sits near the screen.
pub fn is_near() -> bool {
    !FAR.load(Ordering::Relaxed)
}

/// Who reports a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The controller library.
    Pads,
    /// Mice read one by one.
    Mice,
    Android,
    /// Tests, and platforms that bring their own input.
    Fed,
}

/// A device as its source numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Handle(pub Source, pub u64);

/// What tells two devices of one model apart.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Unit {
    #[default]
    Unknown,
    /// The socket it is plugged into.
    Port(String),
    /// Its own serial number or radio address.
    Serial(String),
}

/// A device that appeared.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A mouse; otherwise a controller.
    pub mouse: bool,
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub unit: Unit,
    pub rumble: bool,
    /// The controller's SDL GUID (32 hex digits), if known.
    pub guid: String,
    /// Place in the system's own order of devices.
    pub order: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Raw {
    Plugged(Found),
    Unplugged,
    Event(EventKind),
}

/// Whether each mouse can have its own pointer here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeveralMice {
    Yes,
    /// The user would have to be allowed to read `/dev/input`.
    NeedsPermission,
    /// The system does not say which mouse moved.
    No,
}

/// What a player can set for one controller.
#[derive(Clone, Debug, PartialEq)]
pub struct PadSettings {
    /// Other button pictures than the detected ones.
    pub kind: Option<PadKind>,
    /// Dead zones of the sticks, 0 to 0.9.
    pub dead_left: f32,
    pub dead_right: f32,
    /// How far a trigger is pulled when it counts as pressed, 0.1 to 0.95.
    pub trigger: f32,
    /// Right button confirms, lower one goes back; `None`: as is usual for
    /// the controller.
    pub confirm_right: Option<bool>,
    /// 0 to 100.
    pub rumble: u8,
    /// Pointer speed, 1 is normal.
    pub speed: f32,
}

impl Default for PadSettings {
    fn default() -> Self {
        PadSettings {
            kind: None,
            dead_left: 0.15,
            dead_right: 0.15,
            trigger: 0.5,
            confirm_right: None,
            rumble: 100,
            speed: 1.0,
        }
    }
}

/// Which devices to read.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub pads: bool,
    /// A pointer for every mouse, if the system can (`several_mice_support`).
    pub several_mice: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { pads: true, several_mice: false }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Key(Key),
    Button(MouseButton),
    Pad(PadButton),
    Finger(u64, f32, f32),
}

struct Slot {
    info: DeviceInfo,
    /// The part of `info.key` that names the model.
    model: String,
    unit: Unit,
    guid: String,
    order: u32,
    handle: Option<Handle>,
    /// Counts up with every loss: the smallest is gone the longest.
    lost: u64,
    held: Vec<Held>,
    axes: [f32; 6],
}

/// Every keyboard, mouse, touch screen and controller.
pub struct Devices {
    slots: Vec<Slot>,
    out: Vec<Event>,
    focused: bool,
    losses: u64,
    several_mice: bool,
    labels: Labels,
    settings: BTreeMap<String, PadSettings>,
    /// The system pointer's place and where the game has put it lately.
    cursor: Option<(f32, f32)>,
    warps: Vec<(f32, f32)>,
    /// Rumble for devices nobody here can shake (`Source::Fed`, Android).
    rumbles: Vec<(DeviceId, Rumble)>,
    ignore: IgnoreList,
    #[cfg(feature = "system")]
    system: crate::sys::System,
    #[cfg(all(feature = "winit", windows))]
    pub(crate) win_mice: Vec<winit::event::DeviceId>,
    #[cfg(all(feature = "winit", target_os = "android"))]
    pub(crate) android: crate::sys::android::State,
}

/// One shake of a controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    /// The heavy and the light motor, 0 to 1.
    pub strong: f32,
    pub weak: f32,
    pub seconds: f32,
}

fn fixed(id: DeviceId, kind: DeviceKind, key: &str) -> Slot {
    Slot {
        info: DeviceInfo {
            id,
            kind,
            name: key.to_string(),
            vendor: 0,
            product: 0,
            pad: PadKind::Generic,
            key: key.to_string(),
            connected: true,
            rumble: false,
        },
        model: key.to_string(),
        unit: Unit::Unknown,
        guid: String::new(),
        order: 0,
        handle: None,
        lost: 0,
        held: Vec::new(),
        axes: [0.0; 6],
    }
}

/// FNV-1a: serial numbers go into the settings file only as this.
fn hash(s: &str) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    format!("{:08x}", (h ^ (h >> 32)) as u32)
}

fn model_of(f: &Found) -> String {
    let kind = if f.mouse { "mouse" } else { "pad" };
    if f.vendor != 0 || f.product != 0 {
        format!("{kind}:{:04x}:{:04x}", f.vendor, f.product)
    } else {
        format!("{kind}:{}", hash(&f.name))
    }
}

impl Default for Devices {
    fn default() -> Self {
        Devices::simulated()
    }
}

impl Devices {
    /// No real devices: only what is fed.
    pub fn simulated() -> Devices {
        Devices {
            slots: vec![
                fixed(KEYBOARD, DeviceKind::Keyboard, "keyboard"),
                fixed(MOUSE, DeviceKind::Mouse, "mouse"),
                fixed(TOUCH, DeviceKind::Touch, "touch"),
            ],
            out: Vec::new(),
            focused: true,
            losses: 0,
            several_mice: false,
            labels: Labels::default(),
            settings: BTreeMap::new(),
            cursor: None,
            warps: Vec::new(),
            rumbles: Vec::new(),
            ignore: IgnoreList::default(),
            #[cfg(feature = "system")]
            system: Default::default(),
            #[cfg(all(feature = "winit", windows))]
            win_mice: Vec::new(),
            #[cfg(all(feature = "winit", target_os = "android"))]
            android: Default::default(),
        }
    }

    /// The devices of this machine. What cannot be read is left out with a
    /// line in the log; keyboard, mouse and touch come from the window.
    #[cfg(feature = "system")]
    pub fn open(options: Options) -> Devices {
        let mut d = Devices::simulated();
        d.ignore = IgnoreList::from_env();
        d.set_pads(options.pads);
        d.set_several_mice(options.several_mice);
        d
    }

    /// Read controllers or leave them alone (a setting of the player).
    /// Android's come with the window's input and stay on.
    #[cfg(feature = "system")]
    pub fn set_pads(&mut self, on: bool) {
        self.system.set_pads(on);
        if !on {
            self.unplug_source(Source::Pads);
        }
    }

    /// Whether `set_several_mice` can work here.
    pub fn several_mice_support(&self) -> SeveralMice {
        #[cfg(feature = "system")]
        return crate::sys::several_mice_support();
        #[cfg(not(feature = "system"))]
        SeveralMice::No
    }

    /// Give every mouse its own pointer, or one pointer to all of them.
    /// While it is on, the window's own mouse events are ignored: the caller
    /// hides and confines the system's pointer. Returns what is on now.
    #[cfg(feature = "system")]
    pub fn set_several_mice(&mut self, on: bool) -> bool {
        let on = on && self.system.open_mice();
        self.set_mice_mode(on);
        if !self.several_mice {
            self.system.close_mice();
            self.unplug_source(Source::Mice);
        }
        self.several_mice
    }

    /// The same for fed mice, without opening anything.
    pub fn set_mice_mode(&mut self, several: bool) {
        if several != self.several_mice {
            self.release_all(MOUSE.0 as usize);
        }
        self.several_mice = several;
    }

    pub fn several_mice(&self) -> bool {
        self.several_mice
    }

    #[cfg(feature = "system")]
    fn unplug_source(&mut self, source: Source) {
        let handles: Vec<Handle> = self.slots.iter().filter_map(|s| s.handle).filter(|h| h.0 == source).collect();
        for h in handles {
            self.feed(h, Raw::Unplugged);
        }
    }

    /// What happened since the last call. Never waits.
    pub fn poll(&mut self) -> Vec<Event> {
        #[cfg(feature = "system")]
        {
            let mut raw = Vec::new();
            self.system.poll(&mut raw);
            for (h, r) in raw {
                self.feed(h, r);
            }
        }
        std::mem::take(&mut self.out)
    }

    /// A device's news from its source. Tests and platforms with their own
    /// input use `Source::Fed` and any numbers they like.
    pub fn feed(&mut self, handle: Handle, raw: Raw) {
        let at = self.slots.iter().position(|s| s.handle == Some(handle));
        match raw {
            Raw::Plugged(found) => {
                if at.is_none() && !(self.ignore.ignores(&found) && !found.mouse) {
                    self.plug(handle, found);
                }
            }
            Raw::Unplugged => {
                if let Some(i) = at {
                    self.release_all(i);
                    self.losses += 1;
                    let s = &mut self.slots[i];
                    s.handle = None;
                    s.lost = self.losses;
                    s.info.connected = false;
                    self.emit(i, EventKind::Disconnected);
                }
            }
            Raw::Event(kind) => {
                if let Some(i) = at {
                    self.push(i, kind);
                }
            }
        }
    }

    fn plug(&mut self, handle: Handle, found: Found) {
        let model = model_of(&found);
        let gone = |s: &&Slot| s.handle.is_none() && s.model == model;
        // the very same device; or, for one without a number of its own,
        // the one of its model that has been missing the longest: it was
        // moved to another socket
        let same = self.slots.iter().filter(gone).find(|s| s.unit != Unit::Unknown && s.unit == found.unit);
        let moved = || {
            let known = matches!(found.unit, Unit::Serial(_));
            let other = |s: &&Slot| !known && !matches!(s.unit, Unit::Serial(_));
            self.slots.iter().filter(gone).filter(other).min_by_key(|s| s.lost)
        };
        let old = same.or_else(moved).map(|s| s.info.id);
        let i = match old {
            Some(id) => id.0 as usize,
            None => {
                let id = DeviceId(self.slots.len() as u32);
                debug_assert!(id.0 >= FIRST_FREE);
                let kind = if found.mouse { DeviceKind::Mouse } else { DeviceKind::Pad };
                self.slots.push(fixed(id, kind, ""));
                id.0 as usize
            }
        };
        let base = match &found.unit {
            Unit::Unknown => model.clone(),
            Unit::Port(u) | Unit::Serial(u) => format!("{model}@{}", hash(u)),
        };
        // a returning device keeps its key: its settings hang on it
        let mut key = if old.is_some() { self.slots[i].info.key.clone() } else { base.clone() };
        let mut n = 2;
        while self.slots.iter().enumerate().any(|(j, s)| j != i && s.info.key == key) {
            key = format!("{base}#{n}");
            n += 1;
        }
        let s = &mut self.slots[i];
        s.info.name = found.name;
        s.info.vendor = found.vendor;
        s.info.product = found.product;
        s.info.key = key;
        s.info.connected = true;
        s.info.rumble = found.rumble;
        s.model = model;
        s.unit = found.unit;
        s.guid = found.guid;
        s.order = found.order;
        s.handle = Some(handle);
        s.axes = [0.0; 6];
        self.name_kind(i);
        log::info!("{} connected: {}", self.slots[i].info.key, self.slots[i].info.name);
        self.emit(i, EventKind::Connected);
    }

    fn name_kind(&mut self, i: usize) {
        let own = self.pad_settings(DeviceId(i as u32)).kind;
        let info = &mut self.slots[i].info;
        info.pad = own.unwrap_or_else(|| PadKind::detect(info.vendor, info.product, &info.name));
    }

    /// An event of keyboard, system pointer or touch screen.
    pub fn window(&mut self, device: DeviceId, kind: EventKind) {
        if device == MOUSE && self.several_mice {
            return;
        }
        self.push(device.0 as usize, kind);
    }

    fn emit(&mut self, i: usize, kind: EventKind) {
        self.out.push(Event { device: DeviceId(i as u32), kind });
    }

    /// Presses and releases always come in pairs from here on, whatever the
    /// system leaves out.
    fn push(&mut self, i: usize, kind: EventKind) {
        if !self.focused {
            // remember the sticks, so that they are right when we are back
            if let EventKind::Axis { axis, value } = kind {
                self.slots[i].axes[axis as usize] = value;
            }
            return;
        }
        match kind {
            EventKind::Key { down: true, .. } | EventKind::Button { down: true, .. } => FAR.store(false, Ordering::Relaxed),
            EventKind::Pad { down: true, .. } | EventKind::Touch { phase: TouchPhase::Down, .. } => FAR.store(true, Ordering::Relaxed),
            _ => {}
        }
        match kind {
            EventKind::Key { key, ch, down, repeat } => {
                let is = self.slots[i].held.contains(&Held::Key(key));
                if down == is && !(down && repeat) {
                    return;
                }
                // a repeat whose press we missed is a press
                let repeat = repeat && is;
                if down && !repeat && self.mods_held(i) == 0 {
                    if let Some(c) = ch {
                        self.labels.learn(key, c);
                    }
                }
                self.hold(i, Held::Key(key), down);
                self.emit(i, EventKind::Key { key, ch, down, repeat });
            }
            EventKind::Button { button, down } => {
                if self.hold(i, Held::Button(button), down) {
                    self.emit(i, kind);
                }
            }
            EventKind::Pad { button, down } => {
                if self.hold(i, Held::Pad(button), down) {
                    self.emit(i, kind);
                }
            }
            EventKind::Axis { axis, value } => {
                let value = if value.is_finite() { value.clamp(-1.0, 1.0) } else { 0.0 };
                if self.slots[i].axes[axis as usize] == value {
                    return;
                }
                self.slots[i].axes[axis as usize] = value;
                self.emit(i, EventKind::Axis { axis, value });
                self.trigger(i, axis, value);
            }
            EventKind::Cursor { x, y, .. } => {
                if let Some(n) = self.warps.iter().position(|w| (w.0 - x).abs() < 1.5 && (w.1 - y).abs() < 1.5) {
                    // the echo of our own move
                    self.warps.drain(..=n);
                    return;
                }
                let (px, py) = self.cursor.unwrap_or((x, y));
                self.cursor = Some((x, y));
                self.emit(i, EventKind::Cursor { x, y, dx: x - px, dy: y - py });
            }
            EventKind::Touch { finger, phase, x, y } => {
                let at = self.slots[i].held.iter().position(|h| matches!(h, Held::Finger(f, ..) if *f == finger));
                match (phase, at) {
                    (TouchPhase::Down, None) => self.slots[i].held.push(Held::Finger(finger, x, y)),
                    (TouchPhase::Move, Some(n)) => self.slots[i].held[n] = Held::Finger(finger, x, y),
                    (TouchPhase::Up | TouchPhase::Cancel, Some(n)) => {
                        self.slots[i].held.remove(n);
                    }
                    _ => return,
                }
                self.emit(i, kind);
            }
            EventKind::Motion { .. } | EventKind::Wheel { .. } | EventKind::Text(_) | EventKind::Entry(_) => self.emit(i, kind),
            EventKind::Connected | EventKind::Disconnected => {}
        }
    }

    /// Triggers are buttons too, with a gap between pressed and released so
    /// that a resting finger does not make them chatter.
    fn trigger(&mut self, i: usize, axis: PadAxis, value: f32) {
        let button = match axis {
            PadAxis::LeftTrigger => PadButton::LeftTrigger,
            PadAxis::RightTrigger => PadButton::RightTrigger,
            _ => return,
        };
        let on = self.pad_settings(DeviceId(i as u32)).trigger.clamp(0.1, 0.95);
        let is = self.slots[i].held.contains(&Held::Pad(button));
        let down = if is { value > on * 0.7 } else { value >= on };
        if down != is {
            self.hold(i, Held::Pad(button), down);
            self.emit(i, EventKind::Pad { button, down });
        }
    }

    /// Returns whether that changed anything.
    fn hold(&mut self, i: usize, h: Held, down: bool) -> bool {
        let held = &mut self.slots[i].held;
        match (held.iter().position(|x| *x == h), down) {
            (None, true) => held.push(h),
            (Some(n), false) => {
                held.remove(n);
            }
            _ => return false,
        }
        true
    }

    fn mods_held(&self, i: usize) -> usize {
        self.slots[i].held.iter().filter(|h| matches!(h, Held::Key(k) if k.is_modifier())).count()
    }

    /// Let go of everything a device holds.
    fn release_all(&mut self, i: usize) {
        for h in std::mem::take(&mut self.slots[i].held) {
            let kind = match h {
                Held::Key(key) => EventKind::Key { key, ch: None, down: false, repeat: false },
                Held::Button(button) => EventKind::Button { button, down: false },
                Held::Pad(button) => EventKind::Pad { button, down: false },
                Held::Finger(finger, x, y) => EventKind::Touch { finger, phase: TouchPhase::Cancel, x, y },
            };
            self.emit(i, kind);
        }
        for axis in PAD_AXES {
            if self.slots[i].axes[axis as usize] != 0.0 {
                self.emit(i, EventKind::Axis { axis, value: 0.0 });
            }
        }
    }

    /// The window got or lost the keyboard. Without it nothing is reported
    /// (some systems go on telling what mice and controllers do) and nothing
    /// stays pressed.
    pub fn set_focus(&mut self, focused: bool) {
        if focused == self.focused {
            return;
        }
        if !focused {
            for i in 0..self.slots.len() {
                self.release_all(i);
            }
        }
        self.focused = focused;
        if focused {
            for i in 0..self.slots.len() {
                for axis in PAD_AXES {
                    let value = self.slots[i].axes[axis as usize];
                    if value != 0.0 {
                        self.emit(i, EventKind::Axis { axis, value });
                        self.trigger(i, axis, value);
                    }
                }
            }
        }
    }

    /// The game moved the system's pointer itself: the event that follows is
    /// not the player's hand.
    pub fn warped(&mut self, x: f32, y: f32) {
        self.cursor = Some((x, y));
        self.warps.push((x, y));
        if self.warps.len() > 32 {
            self.warps.remove(0);
        }
    }

    /// Known devices, those not connected right now included.
    pub fn list(&self) -> impl Iterator<Item = &DeviceInfo> {
        self.slots.iter().map(|s| &s.info)
    }

    /// Connected controllers.
    pub fn pads(&self) -> impl Iterator<Item = &DeviceInfo> {
        self.list().filter(|d| d.kind == DeviceKind::Pad && d.connected)
    }

    /// Single mice, while several are on.
    pub fn mice(&self) -> impl Iterator<Item = &DeviceInfo> {
        self.list().filter(|d| d.kind == DeviceKind::Mouse && d.connected && d.id != MOUSE)
    }

    /// Whether this modifier is held on the keyboard.
    pub fn holds(&self, mods: crate::key::Mods) -> bool {
        let held = |k: &Key| mods.has(crate::key::Mods::of(*k)) && k.is_modifier();
        self.slots[KEYBOARD.0 as usize].held.iter().any(|h| matches!(h, Held::Key(k) if held(k)))
    }

    /// Whether a device of this source is plugged in.
    pub fn knows(&self, handle: Handle) -> bool {
        self.slots.iter().any(|s| s.handle == Some(handle))
    }

    /// The source's own number of a connected device.
    pub fn handle(&self, id: DeviceId) -> Option<Handle> {
        self.slots.get(id.0 as usize)?.handle
    }

    pub fn get(&self, id: DeviceId) -> Option<&DeviceInfo> {
        self.slots.get(id.0 as usize).map(|s| &s.info)
    }

    pub fn labels(&self) -> &Labels {
        &self.labels
    }

    /// The device's name as launchers write it: `keyboard`, or
    /// `pad:<SDL GUID>#<n>` with `n` counting the connected controllers of
    /// the same model before it.
    pub fn launcher_name(&self, id: DeviceId) -> String {
        let Some(s) = self.slots.get(id.0 as usize) else { return String::new() };
        if s.info.kind != DeviceKind::Pad {
            return s.info.key.clone();
        }
        let guid = canonical_guid(&s.guid);
        let before = |o: &&Slot| {
            o.info.kind == DeviceKind::Pad
                && o.info.connected
                && canonical_guid(&o.guid) == guid
                && (o.order, o.info.id) < (s.order, s.info.id)
        };
        format!("pad:{guid}#{}", self.slots.iter().filter(before).count())
    }

    /// The settings of a controller: its own, else those of its model.
    pub fn pad_settings(&self, id: DeviceId) -> PadSettings {
        let Some(s) = self.slots.get(id.0 as usize) else { return PadSettings::default() };
        let own = self.settings.get(&s.info.key).or_else(|| self.settings.get(&s.model));
        own.cloned().unwrap_or_default()
    }

    /// `key`: a device's own key or that of a model (`pad:045e:0b13`).
    pub fn set_pad_settings(&mut self, key: &str, settings: PadSettings) {
        self.settings.insert(key.to_string(), settings);
        for i in FIRST_FREE as usize..self.slots.len() {
            self.name_kind(i);
        }
    }

    pub fn all_pad_settings(&self) -> &BTreeMap<String, PadSettings> {
        &self.settings
    }

    /// The right button confirms on this controller.
    pub fn confirms_right(&self, id: DeviceId) -> bool {
        let kind = self.get(id).map_or(PadKind::Generic, |d| d.pad);
        self.pad_settings(id).confirm_right.unwrap_or(kind.confirms_right())
    }

    /// Shake a controller, as strong as its settings allow.
    pub fn rumble(&mut self, id: DeviceId, mut r: Rumble) {
        let k = self.pad_settings(id).rumble.min(100) as f32 / 100.0;
        let Some(s) = self.slots.get(id.0 as usize) else { return };
        let (Some(handle), true) = (s.handle, s.info.rumble && self.focused && k > 0.0) else { return };
        r.strong = (r.strong * k).clamp(0.0, 1.0);
        r.weak = (r.weak * k).clamp(0.0, 1.0);
        r.seconds = r.seconds.clamp(0.0, 5.0);
        #[cfg(feature = "system")]
        if handle.0 == Source::Pads {
            self.system.rumble(handle.1, r);
            return;
        }
        let _ = handle;
        self.rumbles.push((id, r));
    }

    /// Shakes for devices that were fed: whoever feeds them passes them on.
    pub fn take_rumbles(&mut self) -> Vec<(DeviceId, Rumble)> {
        std::mem::take(&mut self.rumbles)
    }
}

/// An SDL controller GUID without the parts that differ between two
/// controllers of one model: the name checksum (bytes 2–3) and the driver
/// signature (bytes 14–15), when the GUID has the usual vendor/product
/// layout (bytes 6, 7, 10 and 11 zero).
pub fn canonical_guid(guid: &str) -> String {
    let g = guid.trim().to_ascii_lowercase();
    if g.len() != 32 || !g.bytes().all(|b| b.is_ascii_hexdigit()) {
        return g;
    }
    let zero = |byte: usize| &g[byte * 2..byte * 2 + 2] == "00";
    if ![6, 7, 10, 11].into_iter().all(zero) {
        return g;
    }
    format!("{}0000{}0000", &g[..4], &g[8..28])
}

/// Steam translates controllers into virtual ones and names the real ones in
/// these variables, so that games do not see every controller twice.
#[derive(Clone, Debug, Default)]
struct IgnoreList {
    ignored: Vec<(u16, u16)>,
    only: Vec<(u16, u16)>,
}

impl IgnoreList {
    #[cfg(feature = "system")]
    fn from_env() -> IgnoreList {
        let read = |name: &str| IgnoreList::parse(&std::env::var(name).unwrap_or_default());
        IgnoreList {
            ignored: read("SDL_GAMECONTROLLER_IGNORE_DEVICES"),
            only: read("SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT"),
        }
    }

    /// `0x28de/0x1205,0x045e/0x028e`
    #[cfg(any(feature = "system", test))]
    fn parse(s: &str) -> Vec<(u16, u16)> {
        let hex = |t: &str| {
            let t = t.trim();
            u16::from_str_radix(t.strip_prefix("0x").or(t.strip_prefix("0X")).unwrap_or(t), 16).ok()
        };
        s.split(',').filter_map(|p| p.split_once('/')).filter_map(|(v, p)| Some((hex(v)?, hex(p)?))).collect()
    }

    fn ignores(&self, f: &Found) -> bool {
        let id = (f.vendor, f.product);
        if id == crate::kind::STEAM_VIRTUAL {
            return false;
        }
        self.ignored.contains(&id) || (!self.only.is_empty() && !self.only.contains(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guids_of_one_model_are_equal() {
        assert_eq!(canonical_guid("0300d3a45e0400008e02000014010000"), "030000005e0400008e02000014010000");
        assert_eq!(canonical_guid("0300D3A45E0400008E02000014016800"), "030000005e0400008e02000014010000");
        // another layout is left alone
        assert_eq!(canonical_guid("05000000556e6b6e6f776e2050616400"), "05000000556e6b6e6f776e2050616400");
        assert_eq!(canonical_guid("?"), "?");
    }

    #[test]
    fn steam_hides_the_real_controller() {
        let mut d = Devices::simulated();
        d.ignore.ignored = IgnoreList::parse("0x28de/0x1205, 0x045e/0x028e,nonsense");
        assert_eq!(d.ignore.ignored, [(0x28de, 0x1205), (0x045e, 0x028e)]);
        let pad = |vendor, product| Raw::Plugged(Found { vendor, product, ..Found::default() });
        d.feed(Handle(Source::Fed, 1), pad(0x28de, 0x1205));
        d.feed(Handle(Source::Fed, 2), pad(0x28de, 0x11ff));
        assert_eq!(d.pads().count(), 1);
    }
}
