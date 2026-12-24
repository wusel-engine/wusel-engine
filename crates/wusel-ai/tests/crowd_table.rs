// SPDX-License-Identifier: GPL-3.0-or-later

//! What a tick takes with many players, on a machine without the games.

#[path = "../../wusel-match/tests/common/mod.rs"]
#[allow(dead_code)]
mod common;
#[path = "../../wusel-match/tests/common/table.rs"]
#[allow(dead_code)]
mod table;

use wusel_match::GameId;

fn play(game: GameId, players: usize, size: u16) {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    // (the output of tests that end well is not shown)
    let rows = table::early_and_late(game, players, size, 12, 200).unwrap_or_default();
    let text = format!("{rows}\n");
    std::io::Write::write_all(&mut std::io::stderr(), text.as_bytes()).unwrap();
}

macro_rules! cases {
    ($($name:ident: $game:ident $players:literal $size:literal;)*) => {
        $(#[test] fn $name() { play(GameId::$game, $players, $size); })*
    };
}

cases! {
    s1_40: S1 40 512; s1_100: S1 100 512; s1_250: S1 250 512;
    s2_8: S2 8 256; s2_40: S2 40 512; s2_100: S2 100 512; s2_250: S2 250 1024;
    s3_8: S3 8 384; s3_40: S3 40 768; s3_100: S3 100 1024; s3_250: S3 250 1536;
}
