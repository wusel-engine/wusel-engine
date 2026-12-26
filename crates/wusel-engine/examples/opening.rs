// SPDX-License-Identifier: GPL-3.0-or-later

//! How long it takes until a match on a map can be arranged: `opening <map> …`. For each map, in
//! milliseconds of this thread's own work (other programs do not count, where the system tells): its file
//! read, the sum of its bytes, what its head says, and the match arranged on it.

use std::path::Path;
use std::time::Instant;
use wusel_engine::online::HostMap;
use wusel_match::{GameId, setup::MapData};

fn worked(clock: Instant) -> f64 {
    let ns = std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok());
    ns.map_or_else(|| clock.elapsed().as_secs_f64() * 1e3, |n| n as f64 / 1e6)
}

fn main() {
    let clock = Instant::now();
    println!("{:>8} {:>8} {:>8} {:>8} {:>8}  ms", "file", "sum", "head", "open", "match");
    for name in std::env::args().skip(1) {
        let path = Path::new(&name);
        let format = wusel_catalog::format_of(path, &wusel_catalog::FORMATS);
        let mut at = worked(clock);
        let mut step = || {
            let now = worked(clock);
            let took = now - at;
            at = now;
            took
        };
        let data = MapData::open(format.map_or(GameId::S4, |f| f.game), path);
        let file = step();
        _ = wusel_library::fingerprint(path);
        let sum = step();
        _ = format.map(|f| (f.head)(path).is_ok());
        let head = step();
        let map = HostMap::open(path);
        let open = step();
        let setup = map.as_ref().ok().and_then(|m| m.setup("Anna").ok());
        let arranged = step();
        let (w, h) = data.as_ref().map_or((0, 0), |d| d.sides());
        println!("{file:8.1} {sum:8.1} {head:8.1} {open:8.1} {arranged:8.1}  {w} x {h}, {} places  {name}", setup.map_or(0, |s| s.places.len()));
    }
}
