// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a match will be too much for this device. There is no limit of players, so whoever
//! puts a hundred of them on a map shall be told before what that means. Only a hint: nothing
//! is refused because of it.

use crate::GameId;
use crate::setup::Setup;
use std::collections::BinaryHeap;
use std::sync::OnceLock;
use std::time::Instant;

/// What one player costs in a tick, in microseconds, and how many ticks a second has at the
/// usual speed. Measured with `examples/crowd` (64 computer players after 20,000 ticks) on one
/// core of a laptop of 2023, where [`device`] says 1.
fn cost(game: GameId) -> (f32, f32) {
    match game {
        GameId::S1 => (25.0, 20.0),
        GameId::S2 => (100.0, 20.0),
        GameId::S3 => (300.0, 20.0),
        GameId::S4 => (300.0, 14.0),
        GameId::Wl => (150.0, 20.0),
    }
}

/// How many times the usual speed a device that is `device` times as fast as the one of [`cost`]
/// will reach with so many players, roughly.
fn pace_with(game: GameId, players: usize, device: f32) -> f32 {
    let (each, ticks) = cost(game);
    device * 1e6 / (each * ticks * players.max(1) as f32)
}

/// How many times the usual speed this device will reach later in this match, roughly.
pub fn pace(s: &Setup) -> f32 {
    let players = s.players().len();
    // (few players are no question on any device)
    if players <= 8 { f32::INFINITY } else { pace_with(s.map.game, players, device()) }
}

/// How fast this device is; 1 is the one of [`cost`]. Takes some milliseconds the first time.
pub fn device() -> f32 {
    /// So long one round takes on that one, in seconds.
    const ROUND: f32 = 0.002;
    static DEVICE: OnceLock<f32> = OnceLock::new();
    *DEVICE.get_or_init(|| {
        // (the best of some, because something else may be running)
        let rounds = (0..5).map(|n| {
            let clock = Instant::now();
            std::hint::black_box(round(n));
            clock.elapsed().as_secs_f32()
        });
        ROUND / rounds.fold(f32::INFINITY, f32::min).max(1e-6)
    })
}

/// Work like that of a match: things looked up all over the memory and ways searched.
fn round(seed: u64) -> u64 {
    let mut land: Vec<u32> = (0..1 << 18).collect();
    let (mut heap, mut x, mut sum) = (BinaryHeap::new(), seed | 1, 0u64);
    for _ in 0..20_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let at = (x >> 20) as usize % land.len();
        heap.push((land[at] ^ x as u32, at));
        if heap.len() > 500
            && let Some((v, from)) = heap.pop()
        {
            land[from] = v.rotate_left(3);
            sum = sum.wrapping_add(u64::from(v));
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_players_are_slower() {
        for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4, GameId::Wl] {
            assert!(pace_with(game, 8, 1.0) > 10.0, "{game:?}: a usual match is no trouble");
            assert!(pace_with(game, 200, 0.1) < 1.5, "{game:?}: a crowd on an old phone is");
        }
        assert!(device() > 0.0);
    }
}
