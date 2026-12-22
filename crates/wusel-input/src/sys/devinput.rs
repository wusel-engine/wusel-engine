//! Mice one by one from Linux' `/dev/input`, for Wayland, which tells no
//! program which mouse moved. The user must be allowed to read these files
//! (usually: member of the group `input`). They are only read, never grabbed:
//! the desktop's pointer goes on moving.

use crate::{
    device::{EventKind, MouseButton},
    devices::{Found, Handle, Raw, SeveralMice, Source, Unit},
};
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const DEV: &str = "/dev/input";
pub const SYS: &str = "/sys/class/input";

/// The same on every processor we build for.
const O_NONBLOCK: i32 = 0o4000;
/// `struct input_event`: two words of time, type, code, value.
const EVENT: usize = 2 * size_of::<usize>() + 8;
const RESCAN: Duration = Duration::from_secs(1);

struct Mouse {
    number: u32,
    file: File,
    moved: (i32, i32),
}

pub struct DevMice {
    dev: PathBuf,
    sys: PathBuf,
    mice: Vec<Mouse>,
    scanned: Option<Instant>,
}

/// One line of `/sys/class/input/<node>/device/…`.
fn attribute(sys: &Path, node: &str, name: &str) -> String {
    std::fs::read_to_string(sys.join(node).join("device").join(name)).unwrap_or_default().trim().to_string()
}

/// A bit of a capability list: hexadecimal words, the lowest one last.
fn has_bit(list: &str, bit: usize) -> bool {
    let word = usize::BITS as usize;
    let w = list.split_whitespace().rev().nth(bit / word).and_then(|w| usize::from_str_radix(w, 16).ok());
    w.is_some_and(|w| w >> (bit % word) & 1 == 1)
}

/// Serial number or radio address, else the socket.
pub fn unit_of(sys: &Path, node: &str) -> Unit {
    let uniq = attribute(sys, node, "uniq");
    if !uniq.is_empty() {
        return Unit::Serial(uniq);
    }
    let phys = attribute(sys, node, "phys");
    if phys.is_empty() { Unit::Unknown } else { Unit::Port(phys) }
}

fn number_of(node: &str) -> Option<u32> {
    node.strip_prefix("event")?.parse().ok()
}

/// Has a left button and moves in both directions.
fn is_mouse(sys: &Path, node: &str) -> bool {
    let rel = attribute(sys, node, "capabilities/rel");
    has_bit(&rel, 0) && has_bit(&rel, 1) && has_bit(&attribute(sys, node, "capabilities/key"), 0x110)
}

fn open_node(dev: &Path, node: &str) -> std::io::Result<File> {
    OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(dev.join(node))
}

/// The nodes of all mice. `/sys` may be read by everyone.
fn mice_in(sys: &Path) -> Vec<(u32, String)> {
    let Ok(dir) = std::fs::read_dir(sys) else { return Vec::new() };
    let mut v: Vec<(u32, String)> = dir
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| Some((number_of(&n)?, n)))
        .filter(|(_, n)| is_mouse(sys, n))
        .collect();
    v.sort();
    v
}

impl DevMice {
    /// Whether the mice may be read.
    pub fn allowed() -> SeveralMice {
        let mice = mice_in(Path::new(SYS));
        if mice.is_empty() {
            SeveralMice::No
        } else if mice.iter().any(|(_, n)| open_node(Path::new(DEV), n).is_ok()) {
            SeveralMice::Yes
        } else {
            SeveralMice::NeedsPermission
        }
    }

    pub fn open() -> Option<DevMice> {
        (DevMice::allowed() == SeveralMice::Yes).then(|| DevMice::open_in(Path::new(DEV), Path::new(SYS)))
    }

    /// With other folders, for tests.
    pub fn open_in(dev: &Path, sys: &Path) -> DevMice {
        DevMice { dev: dev.to_path_buf(), sys: sys.to_path_buf(), mice: Vec::new(), scanned: None }
    }

    fn scan(&mut self, out: &mut Vec<(Handle, Raw)>) {
        for (number, node) in mice_in(&self.sys) {
            if self.mice.iter().any(|m| m.number == number) {
                continue;
            }
            let Ok(file) = open_node(&self.dev, &node) else { continue };
            let id = |name| u16::from_str_radix(&attribute(&self.sys, &node, name), 16).unwrap_or(0);
            let found = Found {
                mouse: true,
                name: attribute(&self.sys, &node, "name"),
                vendor: id("id/vendor"),
                product: id("id/product"),
                unit: unit_of(&self.sys, &node),
                order: number,
                ..Found::default()
            };
            self.mice.push(Mouse { number, file, moved: (0, 0) });
            out.push((Handle(Source::Mice, number as u64), Raw::Plugged(found)));
        }
    }

    pub fn poll(&mut self, out: &mut Vec<(Handle, Raw)>) {
        if self.scanned.is_none_or(|t| t.elapsed() > RESCAN) {
            self.scanned = Some(Instant::now());
            self.scan(out);
        }
        self.mice.retain_mut(|m| {
            let handle = Handle(Source::Mice, m.number as u64);
            let mut buf = [0u8; EVENT * 64];
            for _ in 0..64 {
                match m.file.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        for e in buf[..n].chunks_exact(EVENT) {
                            if let Some(kind) = m.event(e) {
                                out.push((handle, Raw::Event(kind)));
                            }
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    // the mouse is gone
                    Err(_) => {
                        out.push((handle, Raw::Unplugged));
                        return false;
                    }
                }
            }
            true
        });
    }
}

impl Mouse {
    fn event(&mut self, e: &[u8]) -> Option<EventKind> {
        let at = EVENT - 8;
        let (kind, code) = (u16::from_ne_bytes([e[at], e[at + 1]]), u16::from_ne_bytes([e[at + 2], e[at + 3]]));
        let value = i32::from_ne_bytes([e[at + 4], e[at + 5], e[at + 6], e[at + 7]]);
        match (kind, code) {
            // end of a report: both directions together
            (0, 0) if self.moved != (0, 0) => {
                let (dx, dy) = std::mem::take(&mut self.moved);
                Some(EventKind::Motion { dx: dx as f32, dy: dy as f32 })
            }
            (2, 0) => {
                self.moved.0 = self.moved.0.saturating_add(value);
                None
            }
            (2, 1) => {
                self.moved.1 = self.moved.1.saturating_add(value);
                None
            }
            (2, 6) => Some(EventKind::Wheel { dx: value as f32, dy: 0.0 }),
            (2, 8) => Some(EventKind::Wheel { dx: 0.0, dy: value as f32 }),
            (1, 0x110..=0x117) => {
                let button = match code {
                    0x110 => MouseButton::Left,
                    0x111 => MouseButton::Right,
                    0x112 => MouseButton::Middle,
                    0x113 | 0x116 => MouseButton::Back,
                    0x114 | 0x115 => MouseButton::Forward,
                    _ => MouseButton::Other(6),
                };
                Some(EventKind::Button { button, down: value != 0 })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_of_capability_lists() {
        // a real mouse: relative axes 0, 1, 6, 8 and 11
        assert!(has_bit("903", 0) && has_bit("903", 1) && has_bit("903", 8));
        assert!(!has_bit("903", 2));
        if usize::BITS == 64 {
            assert!(has_bit("1f0000 0 0 0 0", 0x110) && !has_bit("1f0000 0 0 0 0", 0x115));
        }
        assert!(!has_bit("", 0) && !has_bit("x", 0));
    }

    /// A made-up `/sys` and `/dev`: a mouse, a keyboard, and a second mouse later.
    #[test]
    fn reads_mice_from_files() {
        let root = std::env::temp_dir().join(format!("wusel-input-{}", std::process::id()));
        let (dev, sys) = (root.join("dev"), root.join("sys"));
        let node = |n: &str, rel: &str, key: &str, phys: &str, events: &[(u16, u16, i32)]| {
            let d = sys.join(n).join("device");
            std::fs::create_dir_all(d.join("capabilities")).unwrap();
            std::fs::create_dir_all(d.join("id")).unwrap();
            std::fs::create_dir_all(&dev).unwrap();
            for (f, v) in [("capabilities/rel", rel), ("capabilities/key", key), ("phys", phys), ("name", n)] {
                std::fs::write(d.join(f), v).unwrap();
            }
            std::fs::write(d.join("id/vendor"), "046d\n").unwrap();
            std::fs::write(d.join("id/product"), "c077\n").unwrap();
            let mut bytes = Vec::new();
            for (t, c, v) in events {
                bytes.extend([0; EVENT - 8]);
                bytes.extend(t.to_ne_bytes());
                bytes.extend(c.to_ne_bytes());
                bytes.extend(v.to_ne_bytes());
            }
            std::fs::write(dev.join(n), bytes).unwrap();
        };
        let left = if usize::BITS == 64 { "10000 0 0 0 0" } else { "10000 0 0 0 0 0 0 0 0" };
        node("event3", "903", left, "usb-1/input0", &[(2, 0, 5), (2, 1, -3), (0, 0, 0), (1, 0x110, 1), (2, 8, -1)]);
        node("event4", "0", "ffffffff", "usb-2/input0", &[]);
        let mut m = DevMice::open_in(&dev, &sys);
        let mut out = Vec::new();
        m.poll(&mut out);
        let h = Handle(Source::Mice, 3);
        assert_eq!(out.len(), 4, "{out:?}");
        assert!(matches!(&out[0], (x, Raw::Plugged(f)) if *x == h && f.vendor == 0x46d && f.unit == Unit::Port("usb-1/input0".into())));
        assert_eq!(out[1], (h, Raw::Event(EventKind::Motion { dx: 5.0, dy: -3.0 })));
        assert_eq!(out[2], (h, Raw::Event(EventKind::Button { button: MouseButton::Left, down: true })));
        assert_eq!(out[3], (h, Raw::Event(EventKind::Wheel { dx: 0.0, dy: -1.0 })));
        node("event7", "3", left, "usb-3/input0", &[]);
        m.scanned = None;
        out.clear();
        m.poll(&mut out);
        assert!(matches!(&out[..], [(Handle(Source::Mice, 7), Raw::Plugged(_))]));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
