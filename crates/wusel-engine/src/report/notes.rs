// SPDX-License-Identifier: GPL-3.0-or-later

//! The last notes of the program (`log`), kept in memory for a report ([`super`]): what the console
//! says, and also where there is none. Nothing personal leaves this module: [`tail`] gives them
//! without names, codes and folders.

use log::{Level, LevelFilter, Log, Metadata, Record};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

/// So much is kept.
const MOST: usize = 256 << 10;
/// Letters of one note.
const LONGEST: usize = 2000;

#[derive(Default)]
struct Ring {
    lines: VecDeque<String>,
    bytes: usize,
}

impl Ring {
    fn push(&mut self, mut line: String) {
        if line.len() > LONGEST {
            let end = (0..=LONGEST).rev().find(|n| line.is_char_boundary(*n)).unwrap_or(0);
            line.truncate(end);
            line.push('…');
        }
        self.bytes += line.len() + 1;
        self.lines.push_back(line);
        while self.bytes > MOST {
            let Some(old) = self.lines.pop_front() else { break };
            self.bytes -= old.len() + 1;
        }
    }
}

static RING: Mutex<Ring> = Mutex::new(Ring { lines: VecDeque::new(), bytes: 0 });
static BEGUN: OnceLock<Instant> = OnceLock::new();

fn ring() -> MutexGuard<'static, Ring> {
    // (a note may come out of a thread that is just falling over)
    RING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The logger of this system, and our own beside it.
struct Both(Box<dyn Log>);

/// What these libraries tell in passing fills pages.
fn is_wanted(m: &Metadata) -> bool {
    let chatty = ["wgpu", "naga", "symphonia", "cosmic_text", "calloop", "winit"].iter().any(|c| m.target().starts_with(c));
    m.level() <= if chatty { Level::Warn } else { Level::Info }
}

impl Log for Both {
    fn enabled(&self, m: &Metadata) -> bool {
        is_wanted(m) || self.0.enabled(m)
    }

    fn log(&self, r: &Record) {
        self.0.log(r);
        if is_wanted(r.metadata()) {
            let after = BEGUN.get().map_or(0.0, |b| b.elapsed().as_secs_f64());
            ring().push(format!("{after:9.3} {:5} {}: {}", r.level(), r.target(), r.args()));
        }
    }

    fn flush(&self) {
        self.0.flush();
    }
}

/// Instead of `log::set_boxed_logger`: `other` gets everything as before. `most`: what it wants
/// to hear at most.
pub fn begin(other: Box<dyn Log>, most: LevelFilter) {
    _ = BEGUN.set(Instant::now());
    if log::set_boxed_logger(Box::new(Both(other))).is_ok() {
        log::set_max_level(most.max(LevelFilter::Info));
    }
}

/// The program writes notes: it is not a test or a tool.
pub fn begun() -> bool {
    BEGUN.get().is_some()
}

/// How long it runs.
pub fn minutes() -> u64 {
    BEGUN.get().map_or(0, |b| b.elapsed().as_secs() / 60)
}

/// The last notes, for somebody else's eyes.
pub fn tail() -> String {
    let all: Vec<String> = ring().lines.iter().cloned().collect();
    clean(&all.join("\n"))
}

/// Notes without what is nobody's business. `text` as it was written down.
pub fn clean(text: &str) -> String {
    let lines: Vec<String> = text.lines().map(discreet).collect();
    super::private::clean(&lines.join("\n"))
}

/// What comes after these words is somebody's name, up to the end of the line or one of these.
const NAMES: [(&str, &[&str]); 3] = [("logged in as ", &[]), ("registered as ", &[]), ("accounts: ", &[" is no longer"])];
/// After these is the code of a room if it looks like one.
const CODES: [&str; 4] = ["code: ", "code ", "room ", "rejoining room "];

/// One note without the names of people and the codes of rooms.
fn discreet(line: &str) -> String {
    let mut line = line.to_owned();
    for (before, after) in NAMES {
        if let Some(at) = line.find(before).map(|i| i + before.len()) {
            let end = after.iter().filter_map(|a| line[at..].find(a)).min().map_or(line.len(), |n| at + n);
            line.replace_range(at..end, "<name>");
        }
    }
    // "… INFO  wusel_engine::rooms: Anna knocks: admitted"
    if let Some(end) = line.find(" knocks: ") {
        let from = line[..end].find(": ").map_or(0, |i| i + 2);
        line.replace_range(from..end, "<name>");
    }
    // "udp: peer 2 (Anna) connected from …", "hosting on UDP port 47625 (…)"
    for before in ["udp: peer ", "hosting on UDP port "] {
        let Some(open) = line.find(before).and_then(|i| Some(i + line[i..].find('(')? + 1)) else { continue };
        let close = line[open..].rfind(") ").or_else(|| line[open..].rfind(')')).map_or(line.len(), |n| open + n);
        line.replace_range(open..close, "<name>");
    }
    for before in CODES {
        let Some(at) = line.find(before).map(|i| i + before.len()) else { continue };
        let end = line[at..].find(|c: char| !c.is_ascii_alphanumeric() && c != '-').map_or(line.len(), |n| at + n);
        let code = &line[at..end];
        if code.len() >= 4 && code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-') {
            line.replace_range(at..end, "<code>");
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_notes_are_kept() {
        let mut r = Ring::default();
        for n in 0..20_000 {
            r.push(format!("note {n} {}", "ä".repeat(n % 1500)));
        }
        assert!(r.bytes <= MOST && r.bytes > MOST / 2);
        assert_eq!(r.bytes, r.lines.iter().map(|l| l.len() + 1).sum::<usize>());
        assert!(r.lines.back().unwrap().starts_with("note 19999"));
        assert!(r.lines.iter().all(|l| l.len() <= LONGEST + '…'.len_utf8()));
    }

    /// The notes as the program writes them, with a name and a code in each.
    #[test]
    fn nobody_is_named_in_the_notes() {
        let notes = [
            "    1.000 INFO  wusel_engine::session: game code: QXZW7K",
            "    1.000 INFO  wusel_engine::session: Zaphod B. knocks: not a player",
            "    1.000 INFO  wusel_engine::rooms: lobby: code QXZW7K",
            "    1.000 INFO  wusel_engine::rooms: Zaphod knocks: admitted",
            "    1.000 INFO  wusel_net::udp: udp: peer 2 (Zaphod (the 1st)) connected from 192.168.1.20:47625",
            "    1.000 INFO  wusel_engine::lan: hosting on UDP port 47625 (QXZW-7K11)",
            "    1.000 INFO  wusel_engine::lan: joining 192.168.1.20:47625",
            "    1.000 INFO  wusel_engine::lan: joining [fe80::1ff:fe23:4567:890a]:47625",
            "    1.000 INFO  wusel_warpzone::net: warpzone: logged in as Zaphod",
            "    1.000 INFO  wusel_warpzone::net: warpzone: registered as Zaphod",
            "    1.000 INFO  wusel_warpzone::net: joined room QXZW7K, connecting to the host…",
            "    1.000 INFO  wusel_warpzone::wz: rejoining room QXZW7K",
            "    1.000 INFO  wusel_warpzone::launcher_players: accounts: 0aa1 (Zaphod) is no longer the launcher's",
        ];
        for note in notes {
            let c = clean(note);
            assert!(!["Zaphod", "QXZW", "192.168", "fe80", "0aa1"].iter().any(|s| c.contains(s)), "{c}");
            assert!(c.starts_with("    1.000 INFO  wusel_"), "{c}");
        }
        for note in ["1.000 WARN  wusel_engine: no room left on the device", "the error code 5 came back", "map-key room for more"] {
            assert_eq!(clean(note), note);
        }
    }
}
