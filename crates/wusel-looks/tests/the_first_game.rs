// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks with the files of The Settlers, whose folder comes from `WUSEL_DATA_S1`. Without it
//! these tests only say that they were skipped.

use std::path::PathBuf;
use std::sync::Arc;
use wusel_formats_s1::{Game, Language};
use wusel_looks::look::{Look, MarkInfo, Parts};
use wusel_looks::s1::S1Look;

/// Its files have a dashed square, which the original never shows: a place that was pointed at
/// has the original's pointer.
#[test]
fn no_square_around_a_place() {
    let Some(folder) = std::env::var_os("WUSEL_DATA_S1").map(PathBuf::from) else {
        eprintln!("skipped: WUSEL_DATA_S1 is not set");
        return;
    };
    let game = Game::open(&folder).unwrap();
    let look = S1Look::new(Arc::new(game.archive(Language::English).unwrap())).unwrap();
    let pictures = |what: MarkInfo| {
        let mut out = Parts::default();
        assert!(look.mark(what, &mut out));
        out.list.iter().map(|p| p.picture).collect::<Vec<_>>()
    };
    assert_eq!(pictures(MarkInfo::Selected), pictures(MarkInfo::Cursor(None)));
}
