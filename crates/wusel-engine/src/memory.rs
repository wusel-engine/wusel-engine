// SPDX-License-Identifier: GPL-3.0-or-later

//! How much memory the program has, for tests, and giving back what it does
//! not need any more.

use crate::gpu::Gpu;
use std::collections::BTreeMap;

/// Before anything else. What is larger than half a megabyte (pictures, files) has pages
/// of its own that go back when it is freed. Otherwise the C library learns from the first
/// large picture to put all others between the small things, where they leave holes: the
/// start page alone had 70 MB of them.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn begin() {
    // SAFETY: only sets two numbers, and no other thread is there yet
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 512 << 10);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 8 << 20);
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn begin() {}

/// Memory that was freed goes back to the system. After much of it was needed for a
/// moment (the pictures of the menu, the beginning of a match) more than a hundred MB
/// would stay with the program on Linux. In a thread: it takes some milliseconds.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn give_back() {
    let trim = || {
        // SAFETY: may be called at any time, from any thread
        unsafe { libc::malloc_trim(0) };
    };
    if let Err(e) = std::thread::Builder::new().name("memory".into()).spawn(trim) {
        log::info!("no thread to give memory back: {e}");
    }
}

/// Other systems do this themselves.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn give_back() {}

/// Whether the machine has memory for what is only nice to have, such as a match behind the
/// menu: not a phone or handheld with less than 5 GB.
pub fn is_plenty() -> bool {
    // (half of what there is; 0: not known)
    !(1..2500).contains(&wusel_map::memory::here())
}

/// Whether the machine has so little (as [`crate::hd::budget`] sees it) that pictures which only save the card time cost
/// too much.
pub fn is_little() -> bool {
    (1..1300).contains(&wusel_map::memory::here())
}

/// Megabytes that the program has, what of them are files, and the most it had: 0 where the
/// system does not say it this way.
fn sizes() -> [u64; 3] {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) >> 10;
    ["VmRSS:", "RssFile:", "VmHWM:"].map(of)
}

/// Megabytes now, and the most so far; 0: not known.
pub fn of_program() -> (u64, u64) {
    let [now, _, most] = sizes();
    (now, most)
}

/// Megabytes of the program itself by kind, as far as the system says it.
fn own() -> String {
    let [now, files, most] = sizes();
    format!("{now} MB, {files} of them files, {most} at most")
}

/// What is on the card, by what it is for.
pub fn report(gpu: &Gpu) -> String {
    let mut out = format!("the program: {}\n", own());
    // what was let go is only gone once the card has done what it was asked to
    gpu.queue.submit([]);
    _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    let Some(r) = gpu.device.generate_allocator_report() else { return out + "the card: unknown\n" };
    out += &format!("the card: {} MB in use, {} reserved\n", r.total_allocated_bytes >> 20, r.total_reserved_bytes >> 20);
    let mut kinds: BTreeMap<&str, (u64, u32)> = BTreeMap::new();
    for a in &r.allocations {
        let k = kinds.entry(&a.name).or_default();
        *k = (k.0 + a.size, k.1 + 1);
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1.0));
    for (name, (bytes, n)) in kinds.into_iter().take(14) {
        out += &format!("  {:7.1} MB  {n} x {name}\n", bytes as f64 / f64::from(1 << 20));
    }
    out
}
