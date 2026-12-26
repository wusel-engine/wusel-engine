// SPDX-License-Identifier: GPL-3.0-or-later

//! For tests about speed: how long this thread has been at work. While others have the processor
//! it stands still, so a busy machine makes nobody look slow.

use std::time::Duration;

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub fn worked() -> Duration {
    unsafe extern "C" {
        fn clock_gettime(clock: i32, time: *mut [i64; 2]) -> i32;
    }
    const THIS_THREAD: i32 = 3;
    let mut time = [0i64; 2];
    // SAFETY: here a `timespec` is two numbers of 64 bits, seconds and nanoseconds
    let failed = unsafe { clock_gettime(THIS_THREAD, &mut time) };
    assert_eq!(failed, 0, "no clock for this thread");
    Duration::new(time[0] as u64, time[1] as u32)
}

/// Elsewhere the time that passes.
#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
pub fn worked() -> Duration {
    static BEGIN: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
    BEGIN.elapsed()
}
