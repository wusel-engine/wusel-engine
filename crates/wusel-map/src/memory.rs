// SPDX-License-Identifier: GPL-3.0-or-later

//! How much memory land takes, and how much of it this machine has to give.
//!
//! Maps can be repeated as often as there are numbers for their points. Long before that a
//! device runs out of memory, and then the system ends the program without a word. So whoever
//! makes large land asks here first ([`check`]).

use crate::doc::Game;
use crate::{Error, Result};
use std::sync::OnceLock;

/// What the program takes for one game before there is any land (pictures, sounds, the screen), for
/// each point of the land, for each player and point, and for each player: MB, bytes, hundredths
/// of a byte, and MB.
struct Needs {
    alone: u64,
    point: u64,
    player: u64,
    each: u64,
}

/// Measured with the example `tiles` of `wusel-match` and with the whole program, after half an
/// hour of a match with a computer player on every place.
fn needs(game: Game) -> Needs {
    match game {
        Game::S1 => Needs { alone: 400, point: 300, player: 100, each: 4 },
        Game::S2 => Needs { alone: 400, point: 300, player: 100, each: 4 },
        Game::S3 => Needs { alone: 500, point: 200, player: 100, each: 1 },
        Game::S4 => Needs { alone: 700, point: 200, player: 100, each: 1 },
        Game::Widelands => Needs { alone: 500, point: 300, player: 100, each: 2 },
    }
}

/// What a match on land with so many points takes, with its pictures, in MB.
pub fn of_match(game: Game, points: u64, players: u64) -> u32 {
    let n = needs(game);
    let bytes = points.saturating_mul(n.point + players * n.player / 100);
    u32::try_from(n.alone + players * n.each + (bytes >> 20)).unwrap_or(u32::MAX)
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

/// Whether this machine can bear a match on such land.
pub fn check(game: Game, points: u64, players: u64) -> Result<()> {
    match (of_match(game, points, players), here()) {
        (need, have) if have > 0 && need > have => Err(Error::Memory { need, have }),
        _ => Ok(()),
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
        let info = std::fs::read_to_string("/proc/meminfo").ok()?;
        let all = info.lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<u64>().ok())? * 1024;
        Some(of_group().map_or(all, |g| g.min(all)))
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

    pub fn bytes() -> Option<u64> {
        let mut s = Status { length: size_of::<Status>() as u32, load: 0, sizes: [0; 7] };
        // SAFETY: the structure is as the system knows it, and says how long it is.
        let done = unsafe { GlobalMemoryStatusEx(&mut s) };
        (done != 0).then_some(s.sizes[0])
    }
}

#[cfg(target_os = "macos")]
mod system {
    pub fn bytes() -> Option<u64> {
        let out = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]).output().ok()?;
        String::from_utf8(out.stdout).ok()?.trim().parse().ok()
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos", windows)))]
mod system {
    pub fn bytes() -> Option<u64> {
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
    }
}
