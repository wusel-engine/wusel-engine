// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast this device is, for [`Setup::cost`](crate::setup::Setup::cost): there is no limit of
//! players, so whoever puts a hundred of them on a map shall be told before what that means.

use std::collections::BinaryHeap;
use std::sync::OnceLock;
use std::time::Instant;

/// One core compared with that of the laptop (of 2023) on which the costs of matches were
/// measured, in per cent. Takes some milliseconds the first time.
pub fn speed() -> u32 {
    static SPEED: OnceLock<u32> = OnceLock::new();
    *SPEED.get_or_init(|| speed_in(12))
}

/// The same measured now, as the best of so many rounds, because something else may be running.
pub fn speed_in(rounds: u64) -> u32 {
    /// So long one round takes there, in seconds.
    const ROUND: f32 = 0.002;
    let rounds = (0..rounds).map(|n| {
        let clock = Instant::now();
        std::hint::black_box(round(n));
        clock.elapsed().as_secs_f32()
    });
    (100.0 * ROUND / rounds.fold(f32::INFINITY, f32::min).max(1e-6)).clamp(1.0, 1000.0) as u32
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
