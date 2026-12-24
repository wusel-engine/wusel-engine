// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of this skin: pieces of wood, iron and rope that were rendered
//! one by one (`art/menu/oak`), and how large each of them is.

use crate::files::FILES;
use std::sync::{Mutex, OnceLock, atomic::{AtomicUsize, Ordering}};
use wusel_input::draw::Image;
use wusel_ui::{files::{Bytes, decode}, geom::Sides};

/// One piece. Sizes are units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub name: &'static str,
    pub w: f32,
    pub h: f32,
    /// Around it, for its shadow; `high`: more above.
    pub room: f32,
    pub high: f32,
    /// Pixels per unit.
    pub scale: f32,
    /// Left, top, right, bottom: what keeps its size when the piece is stretched.
    pub edges: [f32; 4],
    /// Its end is its beginning, along x or y.
    pub endless: Option<char>,
    /// Steps of a movement side by side.
    pub steps: usize,
}

impl Piece {
    /// Its edges with the room around it, in pixels of the picture.
    pub fn sides(&self) -> Sides {
        let [left, top, right, bottom] = self.edges.map(|e| (self.room + e) * self.scale);
        Sides { left, top, right, bottom }
    }

    /// With its shadow.
    pub fn outer(&self) -> (f32, f32) {
        (self.w + 2.0 * self.room, self.h + 2.0 * self.room + self.high)
    }
}

/// All of them, by name.
pub fn all() -> &'static [Piece] {
    static ALL: OnceLock<Vec<Piece>> = OnceLock::new();
    ALL.get_or_init(|| {
        let read = |line: &'static str| {
            let mut w = line.split_whitespace();
            let name = w.next()?;
            let mut n = || w.next()?.parse::<f32>().ok();
            let (pw, ph, room, high, scale) = (n()?, n()?, n()?, n()?, n()?);
            let edges = [n()?, n()?, n()?, n()?];
            let endless = w.next()?.chars().next().filter(|c| *c != '-');
            Some(Piece { name, w: pw, h: ph, room, high, scale, edges, endless, steps: w.next()?.parse().ok()? })
        };
        include_str!("../assets/pieces.txt").lines().filter(|l| !l.starts_with('#')).filter_map(read).collect()
    })
}

/// The piece with this name (without `oak.`).
pub fn piece(name: &str) -> Option<&'static Piece> {
    let all = all();
    all.binary_search_by(|p| p.name.cmp(name)).ok().and_then(|n| all.get(n))
}

/// The name a piece has for the toolkit: which one of several stands behind a
/// dot, so that it can choose.
pub fn picture(name: &str) -> String {
    match name.rsplit_once('-') {
        Some((of, n)) if n.bytes().all(|c| c.is_ascii_digit()) => format!("oak.{of}.{n}"),
        // (the rim of a token lies over its paint)
        _ => format!("oak.{}", name.replace("token-rim", "token-paint.rim")),
    }
}

/// The piece of a picture; of several the first.
pub fn of(picture: &str) -> Option<&'static Piece> {
    let name = picture.strip_prefix("oak.")?.replace('.', "-");
    piece(&name).or_else(|| piece(&format!("{name}-1")))
}

/// One picture with the name it has for the toolkit.
pub fn read(name: &str, file: &[u8]) -> Option<(String, Image)> {
    let (w, h, rgba) = decode(file).ok()?;
    Some((picture(name), Image { w, h, rgba }))
}

/// What only some pages show: it needs memory only as long as it is seen.
/// Frames, planks and buttons stay.
const NOW_AND_THEN: [&str; 29] = [
    "brace", "cap", "carry", "emblem", "fetch", "gild", "ground", "hammer", "logs", "name", "painted-blue", "painted-green", "pile", "post", "pot", "raising", "saw", "sheet", "shelf",
    "sign", "sit", "stones", "strap", "tip", "toy", "trunk", "dove", "land", "shoe",
];

fn now_and_then(name: &str) -> bool {
    NOW_AND_THEN.iter().any(|n| name.strip_prefix(n).is_some_and(|rest| rest.is_empty() || rest.starts_with('-')))
}

/// Those that are read when a page shows them.
pub fn files() -> Vec<(String, Bytes)> {
    FILES.iter().filter(|f| now_and_then(f.0)).map(|(name, file)| (picture(name), Bytes::Borrowed(*file))).collect()
}

/// Of these the ones the first page needs.
pub fn first(page: &str) -> Vec<String> {
    let trade = crate::hall::trade(page);
    let begins = |name: &str, of: &[&str]| of.iter().any(|o| name.starts_with(o));
    let of = |name: &str| match page {
        "files" => name == "sheet" || name.starts_with("emblem"),
        "start" => !begins(name, &["raising", "hammer", "emblem", "sheet", "sit"]) || ["sit-1", "sit-2", "raising-5"].contains(&name),
        "loading" => begins(name, &["ground", "hammer", "saw", "logs", "pile", "post", "raising-1"]),
        _ => name.strip_prefix("emblem-") == Some(trade.emblem) || begins(name, &["post", "sit", "ground"]) || picture(name) == trade.toy.0,
    };
    FILES.iter().map(|f| f.0).filter(|n| now_and_then(n) && of(n)).map(picture).collect()
}

/// Every other picture, read on as many processors as there are.
pub fn pictures() -> Vec<(String, Image)> {
    // the largest first
    let mut order: Vec<&(&str, &[u8])> = FILES.iter().filter(|f| !now_and_then(f.0)).collect();
    order.sort_by_key(|f| std::cmp::Reverse(f.1.len()));
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let work = || {
        while let Some((name, file)) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            if let (Some(i), Ok(mut d)) = (read(name, file), done.lock()) {
                d.push(i);
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(12);
    std::thread::scope(|s| {
        for _ in 1..threads {
            s.spawn(work);
        }
        work();
    });
    let mut all = done.into_inner().unwrap_or_default();
    all.push((crate::life::LOW.into(), Image { w: 1, h: 1, rgba: vec![0; 4] }));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_can_be_read_and_has_its_measures() {
        for (name, file) in FILES {
            let (w, h) = wusel_ui::files::size(file).unwrap_or_else(|| panic!("{name}"));
            let p = piece(name).unwrap_or_else(|| panic!("no measures of {name}"));
            let (ow, oh) = p.outer();
            if p.endless.is_none() {
                assert!((w as f32 - ow * p.steps as f32 * p.scale).abs() < 2.0 * p.steps as f32 && (h as f32 - oh * p.scale).abs() < 2.0, "{name}: {w} x {h}, {p:?}");
            }
        }
        assert_eq!(all().len(), FILES.len());
    }

    #[test]
    fn all_pictures_together_are_small() {
        let all: usize = FILES.iter().map(|f| f.1.len()).sum();
        assert!(all < 6_000_000, "{all} bytes");
    }
}
