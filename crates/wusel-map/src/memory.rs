// SPDX-License-Identifier: GPL-3.0-or-later

//! How much memory land takes, and how much of it this machine has to give.
//!
//! Maps can be repeated as often as there are numbers for their points. Long before that a
//! device runs out of memory, and then the system ends the program without a word. So whoever
//! makes large land asks here first ([`check`]).

use crate::doc::Game;
use crate::{Error, Result};
use std::sync::OnceLock;

struct Needs {
    /// The program before there is any land: pictures, sounds, the screen. MB.
    alone: u64,
    /// For each point of the land, with how it is drawn. Bytes.
    point: u64,
    /// What each player knows of it. Bytes for each player and point.
    known: u64,
    /// A town. KB for each player.
    town: u64,
}

/// Measured with the example `tiles` of `wusel-match` and with the whole program, after half an
/// hour of a match with a computer player on every place.
fn needs(game: Game) -> Needs {
    match game {
        Game::S1 | Game::S2 => Needs { alone: 350, point: 550, known: 6, town: 4000 },
        Game::S3 => Needs { alone: 400, point: 150, known: 0, town: 2000 },
        Game::S4 => Needs { alone: 800, point: 80, known: 0, town: 200 },
        Game::Widelands => Needs { alone: 350, point: 250, known: 4, town: 1000 },
    }
}

/// What a match on land with so many points takes, with its pictures, in MB.
pub fn of_match(game: Game, points: u64, players: u64) -> u32 {
    let n = needs(game);
    let bytes = points.saturating_mul(n.point + players * n.known);
    u32::try_from(n.alone + (bytes >> 20) + (players * n.town >> 10)).unwrap_or(u32::MAX)
}

/// What a match may take on this machine, in MB: half of what it has, the rest is for the system
/// and other programs. 0: the system does not tell. `WUSEL_MEMORY` (MB) says it for tests.
pub fn here() -> u32 {
    static HERE: OnceLock<u32> = OnceLock::new();
    *HERE.get_or_init(|| {
        let given = std::env::var("WUSEL_MEMORY").ok().and_then(|s| s.trim().parse().ok());
        given.unwrap_or_else(|| u32::try_from(system::bytes().unwrap_or(0) / 2 >> 20).unwrap_or(u32::MAX))
    })
}

/// What programs could still get on this machine now, in MB. `None`: the system does not tell.
/// `WUSEL_MEMORY_FREE` (MB) says it for tests.
pub fn free() -> Option<u32> {
    static GIVEN: OnceLock<Option<u32>> = OnceLock::new();
    let given = *GIVEN.get_or_init(|| std::env::var("WUSEL_MEMORY_FREE").ok().and_then(|s| s.trim().parse().ok()));
    given.or_else(|| u32::try_from(system::free()? >> 20).ok())
}

/// Whether this machine can bear a match on such land.
pub fn check(game: Game, points: u64, players: u64) -> Result<()> {
    match (of_match(game, points, players), here()) {
        (need, have) if have > 0 && need > have => Err(Error::Memory { need, have }),
        _ => Ok(()),
    }
}

/// The same for a new map, or one that gets another size: those the originals knew are never refused.
pub fn check_new(game: Game, (w, h): (u16, u16)) -> Result<()> {
    if w.max(h) <= usual_side(game) { Ok(()) } else { check(game, u64::from(w) * u64::from(h), 0) }
}

/// The longest side of a map the originals and their editors knew.
pub fn usual_side(game: Game) -> u16 {
    if game.has_triangles() { 512 } else { 1024 }
}

/// The longest side offered for new maps. A match on a square map as large as that takes a few GB
/// ([`of_match`]), which a computer of today has. ([`crate::repeat`] makes larger ones yet.)
pub fn longest_side(game: Game) -> u16 {
    match game {
        // (their own programs make no larger ones)
        Game::S1 | Game::Widelands => usual_side(game),
        _ => usual_side(game) * 4,
    }
}

/// `5.1`, from MB.
pub fn gigabytes(mb: u32) -> String {
    let tenths = (u64::from(mb) * 10).div_ceil(1024);
    format!("{}.{}", tenths / 10, tenths % 10)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod system {
    /// All of the machine, or what the group of programs is allowed that this one belongs to
    /// (servers in containers).
    pub fn bytes() -> Option<u64> {
        let all = said("MemTotal:")?;
        Some(of_group().map_or(all, |g| g.min(all)))
    }

    /// With what the system keeps only until somebody needs the room.
    pub fn free() -> Option<u64> {
        said("MemAvailable:")
    }

    fn said(name: &str) -> Option<u64> {
        let info = std::fs::read_to_string("/proc/meminfo").ok()?;
        Some(info.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok())? * 1024)
    }

    fn of_group() -> Option<u64> {
        let groups = std::fs::read_to_string("/proc/self/cgroup").ok()?;
        let own = groups.lines().find_map(|l| l.strip_prefix("0::/"))?;
        let mut folder = std::path::Path::new("/sys/fs/cgroup").join(own);
        let mut least = None;
        while folder.starts_with("/sys/fs/cgroup") {
            let limit = std::fs::read_to_string(folder.join("memory.max")).ok().and_then(|s| s.trim().parse::<u64>().ok());
            least = [least, limit].into_iter().flatten().min();
            if !folder.pop() {
                break;
            }
        }
        least
    }
}

#[cfg(windows)]
mod system {
    #[repr(C)]
    struct Status {
        length: u32,
        load: u32,
        // physical memory: all, free; page files: all, free; addresses: all, free, extended
        sizes: [u64; 7],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
    }

    fn sizes() -> Option<[u64; 7]> {
        let mut s = Status { length: size_of::<Status>() as u32, load: 0, sizes: [0; 7] };
        // SAFETY: the structure is as the system knows it, and says how long it is.
        let done = unsafe { GlobalMemoryStatusEx(&mut s) };
        (done != 0).then_some(s.sizes)
    }

    pub fn bytes() -> Option<u64> {
        Some(sizes()?[0])
    }

    pub fn free() -> Option<u64> {
        Some(sizes()?[1])
    }
}

#[cfg(target_os = "macos")]
mod system {
    pub fn bytes() -> Option<u64> {
        let out = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]).output().ok()?;
        String::from_utf8(out.stdout).ok()?.trim().parse().ok()
    }

    pub fn free() -> Option<u64> {
        None
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos", windows)))]
mod system {
    pub fn bytes() -> Option<u64> {
        None
    }

    pub fn free() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn land_and_players_cost_memory() {
        for game in Game::ALL {
            let of = |side: u64, players| of_match(game, side * side, players);
            assert!(of(1024, 8) < 2048, "{game:?}: every map of the games has room on a phone: {} MB", of(1024, 8));
            assert!(of(2048, 8) > of(1024, 8) && of(1024, 64) >= of(1024, 8));
            assert!(of(u64::from(u16::MAX), 250) > 100_000);
        }
        assert_eq!(gigabytes(1024), "1.0");
        assert_eq!(gigabytes(5200), "5.1");
    }

    #[test]
    fn the_machine_tells_what_it_has() {
        // (all systems the tests run on do)
        assert!(here() > 200, "{} MB", here());
        #[cfg(target_os = "linux")]
        assert!(free().is_some());
    }
}
