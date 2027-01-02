// SPDX-License-Identifier: GPL-3.0-or-later
//! The way through the menu as it is now: from the first page everything is clicked that can be seen,
//! and on what comes of it again, until nothing new comes.

use crate::desk::Desk;
use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use wusel_ui::{geom::Rect, page::Body};

/// Clicks from the first page on, in pixels.
pub type Path = Vec<(f32, f32)>;

/// Something the menu can show.
pub struct Stop {
    pub path: Path,
    /// The kind of the page; of a sheet that of the page below it.
    pub page: String,
    pub title: String,
    /// What can be clicked, and which stop comes of it: the number in the list, if it is another one.
    pub ways: Vec<(Rect, Option<usize>)>,
}

/// Longer ways are not looked for: whatever is further away is reached by a shorter one.
const LONGEST: usize = 8;
/// Of a page: a list has more rows than anybody clicks here.
const MOST: usize = 45;

/// What tells one stop from another: the page, the tab, the sheet that lies over it.
fn name(d: &Desk) -> (String, String, String) {
    let page = d.menu.page().to_string();
    let Some(p) = d.ui.offers() else { return (page.clone(), page, String::new()) };
    let tab = p.parts.iter().filter_map(|x| if let Body::Pick(k) = &x.body { k.tabs.then_some(k.at) } else { None }).map(|n| n.to_string()).collect::<Vec<_>>().join(" ");
    // (a sheet is one of many that are called alike; a page has another title for each campaign)
    // (what is behind "Single player" is the first page with other entries)
    let sheet = if *p.kind == *page && page != "start" { String::new() } else { format!("{} {}", p.kind, p.title) };
    (format!("{page}|{sheet}|{tab}"), page, p.title.to_string())
}

fn go(new: &dyn Fn() -> Desk, path: &[(f32, f32)]) -> Desk {
    let mut d = new();
    d.wait(0.6);
    for at in path {
        d.click_at(*at);
        d.wait(0.6);
        // (nobody points at anything)
        d.cursor(1.0, 1.0);
    }
    d.wait(0.4);
    d
}

/// So many of them at once: each window needs memory.
fn at_once<T: Sync, R: Send>(all: &[T], does: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while let Some((n, t)) = { let n = next.fetch_add(1, Ordering::Relaxed); all.get(n).map(|t| (n, t)) } {
                    let r = does(t);
                    out.lock().unwrap_or_else(|e| e.into_inner()).push((n, r));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap_or_else(|e| e.into_inner());
    out.sort_by_key(|r| r.0);
    out.into_iter().map(|r| r.1).collect()
}

pub fn walk(new: &(dyn Fn() -> Desk + Sync)) -> Vec<Stop> {
    let d = go(new, &[]);
    let (first, page, title) = name(&d);
    drop(d);
    let mut known: BTreeMap<String, usize> = [(first, 0)].into();
    let mut stops = vec![Stop { path: Vec::new(), page, title, ways: Vec::new() }];
    let mut from = 0;
    while from < stops.len() {
        let to = stops.len();
        let paths: Vec<(usize, Path)> = (from..to).map(|n| (n, stops[n].path.clone())).filter(|p| p.1.len() < LONGEST).collect();
        let seen = at_once(&paths, |(n, path)| {
            let mut all: Vec<Rect> = Vec::new();
            for (_, r) in go(new, path).ui.places() {
                if r.w > 2.0 && r.h > 2.0 && !all.contains(&r) {
                    all.push(r);
                }
            }
            all.truncate(MOST);
            all.into_iter().map(|r| (*n, path.clone(), r)).collect::<Vec<_>>()
        });
        let clicks: Vec<(usize, Path, Rect)> = seen.into_iter().flatten().collect();
        let came = at_once(&clicks, |(_, path, r)| {
            let path: Path = path.iter().copied().chain([r.center()]).collect();
            (name(&go(new, &path)), path)
        });
        for ((n, _, r), ((key, page, title), path)) in clicks.into_iter().zip(came) {
            let at = *known.entry(key).or_insert_with(|| {
                stops.push(Stop { path, page, title, ways: Vec::new() });
                stops.len() - 1
            });
            stops[n].ways.push((r, (at != n).then_some(at)));
        }
        from = to;
    }
    stops
}

/// What is to be seen at a stop.
pub fn stand(new: &dyn Fn() -> Desk, stop: &Stop) -> Desk {
    go(new, &stop.path)
}
