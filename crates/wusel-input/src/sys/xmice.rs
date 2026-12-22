//! Mice one by one on X11: the raw events of XInput 2 name the device. winit
//! asks only for the common pointer, so this is a connection of its own. It
//! only listens: nothing is grabbed, and no permission is needed.

use crate::{
    device::{EventKind, MouseButton},
    devices::{Found, Handle, Raw, Source, Unit},
};
use std::path::Path;
use x11rb::{
    connection::Connection,
    errors::{ConnectError, ConnectionError, ReplyError, ReplyOrIdError},
    protocol::{
        Event,
        xinput::{
            ConnectionExt as _, DeviceClassData, DeviceType, EventMask, Fp3232, ValuatorMode, XIEventMask,
            XIGetPropertyItems,
        },
        xproto::{AtomEnum, ConnectionExt as _},
    },
    rust_connection::RustConnection,
};

/// Mice and keyboards themselves and the common pointers they move.
const ALL_DEVICES: u16 = 0;

pub struct XMice {
    x: RustConnection,
    node: u32,
    product: u32,
    /// The test server's only mice are the simulated ones of XTEST.
    with_xtest: bool,
    mice: Vec<u16>,
    news: bool,
    broken: bool,
}

/// All the ways a connection can fail, as text for the log.
#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<ConnectError> for Error {
    fn from(e: ConnectError) -> Self {
        Error(e.to_string())
    }
}

impl From<ConnectionError> for Error {
    fn from(e: ConnectionError) -> Self {
        Error(e.to_string())
    }
}

impl From<ReplyError> for Error {
    fn from(e: ReplyError) -> Self {
        Error(e.to_string())
    }
}

impl From<ReplyOrIdError> for Error {
    fn from(e: ReplyOrIdError) -> Self {
        Error(e.to_string())
    }
}

fn number(v: Fp3232) -> f32 {
    v.integral as f32 + v.frac as f32 / 4_294_967_296.0
}

/// The values of axes 0 and 1; only the axes in the mask have one.
fn motion(mask: &[u32], values: &[Fp3232]) -> (f32, f32) {
    let mut v = values.iter();
    let mut axis = |i: u32| (mask.first().is_some_and(|m| m >> i & 1 == 1)).then(|| v.next()).flatten();
    let x = axis(0).map_or(0.0, |v| number(*v));
    (x, axis(1).map_or(0.0, |v| number(*v)))
}

impl XMice {
    pub fn open(display: Option<&str>, with_xtest: bool) -> Result<XMice, Error> {
        let (x, screen) = x11rb::connect(display)?;
        let root = x.setup().roots.get(screen).ok_or_else(|| Error("no screen".into()))?.root;
        let version = x.xinput_xi_query_version(2, 2)?.reply()?;
        if version.major_version < 2 {
            return Err(Error("the X server has no XInput 2".into()));
        }
        let mask = XIEventMask::RAW_MOTION
            | XIEventMask::RAW_BUTTON_PRESS
            | XIEventMask::RAW_BUTTON_RELEASE
            | XIEventMask::HIERARCHY;
        x.xinput_xi_select_events(root, &[EventMask { deviceid: ALL_DEVICES, mask: vec![mask] }])?.check()?;
        let node = x.intern_atom(false, b"Device Node")?.reply()?.atom;
        let product = x.intern_atom(false, b"Device Product ID")?.reply()?.atom;
        Ok(XMice { x, node, product, with_xtest, mice: Vec::new(), news: true, broken: false })
    }

    fn property(&self, device: u16, name: u32) -> Option<Vec<u8>> {
        let r = self.x.xinput_xi_get_property(device, false, name, u32::from(AtomEnum::ANY), 0, 256).ok()?;
        let r = r.reply().ok()?;
        match r.items {
            XIGetPropertyItems::Data8(v) => Some(v),
            XIGetPropertyItems::Data32(v) => Some(v.iter().flat_map(|n| n.to_ne_bytes()).collect()),
            _ => None,
        }
    }

    fn scan(&mut self, out: &mut Vec<(Handle, Raw)>) -> Result<(), Error> {
        let infos = self.x.xinput_xi_query_device(ALL_DEVICES)?.reply()?.infos;
        let mut there = Vec::new();
        for d in infos {
            // what moves relatively: mice, track points and touchpads, but
            // no touch screens or drawing tablets
            let relative = d.classes.iter().any(|c| {
                matches!(&c.data, DeviceClassData::Valuator(v) if v.number == 0 && v.mode == ValuatorMode::RELATIVE)
            });
            let name = String::from_utf8_lossy(&d.name).into_owned();
            if d.type_ != DeviceType::SLAVE_POINTER || !d.enabled || !relative {
                continue;
            }
            if name.contains("XTEST") && !self.with_xtest {
                continue;
            }
            there.push(d.deviceid);
            if self.mice.contains(&d.deviceid) {
                continue;
            }
            let ids = self.property(d.deviceid, self.product).unwrap_or_default();
            let id = |i: usize| ids.get(i * 4..i * 4 + 4).map_or(0, |b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]) as u16);
            let node = self.property(d.deviceid, self.node).unwrap_or_default();
            let node = String::from_utf8_lossy(&node).trim_end_matches('\0').to_string();
            let unit = match node.rsplit('/').next() {
                Some(n) if n.starts_with("event") => super::devinput::unit_of(Path::new(super::devinput::SYS), n),
                _ => Unit::Unknown,
            };
            let found = Found {
                mouse: true,
                name,
                vendor: id(0),
                product: id(1),
                unit,
                order: d.deviceid as u32,
                ..Found::default()
            };
            out.push((Handle(Source::Mice, d.deviceid as u64), Raw::Plugged(found)));
        }
        for gone in self.mice.iter().filter(|m| !there.contains(m)) {
            out.push((Handle(Source::Mice, *gone as u64), Raw::Unplugged));
        }
        self.mice = there;
        Ok(())
    }

    pub fn poll(&mut self, out: &mut Vec<(Handle, Raw)>) {
        if self.broken {
            return;
        }
        if let Err(e) = self.read(out) {
            log::warn!("mice: {e}");
            self.broken = true;
            for m in self.mice.drain(..) {
                out.push((Handle(Source::Mice, m as u64), Raw::Unplugged));
            }
        }
    }

    fn read(&mut self, out: &mut Vec<(Handle, Raw)>) -> Result<(), Error> {
        if std::mem::take(&mut self.news) {
            self.scan(out)?;
        }
        while let Some(ev) = self.x.poll_for_event()? {
            // every event comes twice, from the mouse and from the common
            // pointer it is attached to
            let (device, kind) = match ev {
                Event::XinputRawMotion(e) if e.deviceid == e.sourceid => {
                    // the values with the user's pointer speed applied
                    let (dx, dy) = motion(&e.valuator_mask, &e.axisvalues);
                    if dx == 0.0 && dy == 0.0 {
                        continue;
                    }
                    (e.deviceid, EventKind::Motion { dx, dy })
                }
                Event::XinputRawButtonPress(e) if e.deviceid == e.sourceid => match button(e.detail) {
                    Some(b) => (e.deviceid, EventKind::Button { button: b, down: true }),
                    None => match e.detail {
                        4 => (e.deviceid, EventKind::Wheel { dx: 0.0, dy: 1.0 }),
                        5 => (e.deviceid, EventKind::Wheel { dx: 0.0, dy: -1.0 }),
                        6 => (e.deviceid, EventKind::Wheel { dx: -1.0, dy: 0.0 }),
                        7 => (e.deviceid, EventKind::Wheel { dx: 1.0, dy: 0.0 }),
                        _ => continue,
                    },
                },
                Event::XinputRawButtonRelease(e) if e.deviceid == e.sourceid => match button(e.detail) {
                    Some(b) => (e.deviceid, EventKind::Button { button: b, down: false }),
                    None => continue,
                },
                Event::XinputHierarchy(_) => {
                    self.scan(out)?;
                    continue;
                }
                _ => continue,
            };
            out.push((Handle(Source::Mice, device as u64), Raw::Event(kind)));
        }
        Ok(())
    }
}

fn button(detail: u32) -> Option<MouseButton> {
    Some(match detail {
        1 => MouseButton::Left,
        2 => MouseButton::Middle,
        3 => MouseButton::Right,
        8 => MouseButton::Back,
        9 => MouseButton::Forward,
        10..=20 => MouseButton::Other((detail - 4) as u8),
        _ => return None,
    })
}

#[cfg(test)]
mod server_tests {
    use super::*;
    use x11rb::protocol::{
        xinput::{HierarchyChange, HierarchyChangeData, HierarchyChangeDataAddMaster},
        xtest::ConnectionExt as _,
    };

    fn wait(m: &mut XMice) -> Vec<(u64, Raw)> {
        std::thread::sleep(std::time::Duration::from_millis(150));
        let mut out = Vec::new();
        m.poll(&mut out);
        out.into_iter().map(|(h, r)| (h.1, r)).collect()
    }

    /// Two pointers on a server of its own: `Xvfb :93 & WUSEL_TEST_DISPLAY=:93
    /// cargo test --lib two_mice -- --ignored`. Never the player's own
    /// display: the test moves the pointer.
    #[test]
    #[ignore = "needs an X server of its own"]
    fn two_mice_on_a_test_server() {
        let display = std::env::var("WUSEL_TEST_DISPLAY").expect("WUSEL_TEST_DISPLAY");
        assert_ne!(std::env::var("DISPLAY").ok().as_ref(), Some(&display));
        let (x, screen) = x11rb::connect(Some(&display)).unwrap();
        let root = x.setup().roots[screen].root;
        x.xinput_xi_query_version(2, 2).unwrap().reply().unwrap();
        x.xtest_get_version(2, 2).unwrap().reply().unwrap();

        let mut m = XMice::open(Some(&display), true).unwrap();
        let mut first = wait(&mut m);
        // Xvfb has a mouse of its own that nobody can move
        first.retain(|f| matches!(&f.1, Raw::Plugged(f) if f.name.contains("XTEST")));
        assert_eq!(first.len(), 1, "{first:?}");

        // a second pointer appears while we listen
        let add = HierarchyChangeDataAddMaster { send_core: true, enable: true, name: b"second".to_vec() };
        x.xinput_xi_change_hierarchy(&[HierarchyChange { len: 0, data: HierarchyChangeData::AddMaster(add) }])
            .unwrap()
            .check()
            .unwrap();
        let second = wait(&mut m);
        assert_eq!(second.len(), 1, "{second:?}");
        let (a, b) = (first[0].0, second[0].0);
        assert!(matches!(&second[0].1, Raw::Plugged(f) if f.mouse && f.name.contains("second")), "{second:?}");

        // each moves, clicks and scrolls for itself
        let masters: Vec<u16> = x
            .xinput_xi_query_device(ALL_DEVICES)
            .unwrap()
            .reply()
            .unwrap()
            .infos
            .iter()
            .filter(|d| d.type_ == DeviceType::MASTER_POINTER)
            .map(|d| d.deviceid)
            .collect();
        assert_eq!(masters.len(), 2);
        for (master, mouse, dx) in [(masters[0], a, 5i16), (masters[1], b, -7)] {
            x.xinput_xi_set_client_pointer(x11rb::NONE, master).unwrap().check().unwrap();
            x.xtest_fake_input(6, 1, 0, root, dx, 3, 0).unwrap().check().unwrap();
            for (kind, detail) in [(4, 3), (5, 3), (4, 4), (5, 4)] {
                x.xtest_fake_input(kind, detail, 0, root, 0, 0, 0).unwrap().check().unwrap();
            }
            let right = |down| (mouse, Raw::Event(EventKind::Button { button: MouseButton::Right, down }));
            assert_eq!(
                wait(&mut m),
                [
                    (mouse, Raw::Event(EventKind::Motion { dx: dx as f32, dy: 3.0 })),
                    right(true),
                    right(false),
                    (mouse, Raw::Event(EventKind::Wheel { dx: 0.0, dy: 1.0 })),
                ]
            );
        }
    }
}
