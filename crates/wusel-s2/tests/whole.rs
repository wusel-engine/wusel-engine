// SPDX-License-Identifier: GPL-3.0-or-later

//! The long match of [`common`] with the usual rules.

use crate::common;
use common::play;
use wusel_stats::Changes;

/// Twice the same, and once saved and loaded every now and then.
#[test]
fn a_match_with_everything() {
    let frames = std::env::var("WUSEL_S2_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(60_000);
    let [first, second, reloaded] = std::thread::scope(|scope| {
        [None, None, Some(1777)].map(|n| scope.spawn(move || play(frames, n, &Changes::default()))).map(|run| run.join().unwrap())
    });
    println!("{first:?}");
    assert_eq!(first, second, "two runs");
    assert_eq!(first, reloaded, "saved and loaded on the way");
    for good in ["Boards", "Stones", "Bread", "Coal", "Iron", "Coins", "Sword"] {
        assert!(first.goods.iter().any(|goods| goods.contains(good)), "nobody has made {good}");
    }
    assert!(first.finished > 80 && first.fights >= 10 && first.captured >= 1, "{first:?}");
    assert!(first.ships >= 2 && first.colonies >= 1 && first.landed >= 3 && first.caravans >= 1, "{first:?}");
}
