// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::brush::{Brush, Random};
use crate::doc::ThingKind;
use crate::edit::Editor;
use crate::land::Lands;
use crate::rings::Grow;
use crate::terrain::GRASS;
use crate::tools::Tool;

const WRAPPING: [(Game, bool); 5] =
    [(Game::S1, false), (Game::S2, false), (Game::S2, true), (Game::Widelands, false), (Game::Widelands, true)];

/// Every point has the same neighbours as on the map itself, and the same
/// triangles around it.
#[test]
fn no_seam_without_an_edge() {
    for (ground, mirrored) in WRAPPING {
        for (w, h) in [(16, 16), (20, 18), (17, 14)] {
            let old = Grid::new(ground, w, h);
            for (across, down) in [(1, 1), (2, 1), (1, 2), (2, 2), (3, 2), (2, 3), (4, 4), (3, 3)] {
                let layout = Layout::new(ground, w, h, Repeat { across, down, mirrored }, [0; 4]).unwrap();
                let new = *layout.grid();
                assert_eq!((new.w, new.h), ((w * across).into(), (h * down).into()));
                let mut times = vec![0; old.len()];
                for j in 0..new.len() {
                    let (copy, i) = layout.source(j);
                    times[i] += 1;
                    let here = format!("{ground:?} {w}×{h} {across}×{down} mirrored: {mirrored}, at {:?}", new.xy(j));
                    assert_eq!(layout.target(copy, i), Some(j), "{here}");
                    // where the last copy meets the first, a mirror image only
                    // fits with an even number of copies
                    let (x, y) = new.xy(j);
                    let last = |at: u16, side: i32, n: u16| mirrored && n % 2 != 0 && n > 1 && (i32::from(at) >= side - 1 || at == 0);
                    if last(x, new.w, across) || last(y, new.h, down) {
                        continue;
                    }
                    let mut around: Vec<usize> = new.neighbours(j).map(|n| layout.source(n).1).collect();
                    if mirrored {
                        // (along the line of the mirror a point has the same
                        // on both sides, also itself)
                        assert!(around.iter().all(|&n| n == i || old.neighbours(i).any(|m| m == n)), "{here}");
                    } else {
                        let mut there: Vec<usize> = old.neighbours(i).collect();
                        around.sort_unstable();
                        there.sort_unstable();
                        assert_eq!(around, there, "{here}");
                    }
                    for second in [false, true].into_iter().filter(|_| ground.has_triangles()) {
                        let (owner, s) = layout.source_triangle(j, second);
                        let mut corners = Grid::corners(new.hex(j), second).map(|p| layout.source(new.at(p).unwrap()).1);
                        let mut there = Grid::corners(old.hex(owner), s).map(|p| old.at(p).unwrap());
                        corners.sort_unstable();
                        there.sort_unstable();
                        let on_line = mirrored && corners.windows(2).any(|c| c[0] == c[1]);
                        // (such a one is like the triangle beside it)
                        assert!(corners == there || on_line && corners.iter().all(|c| there.contains(c)), "{here}, triangle {second}: {corners:?} {there:?}");
                    }
                }
                assert!(times.iter().all(|&n| n == usize::from(across) * usize::from(down)));
            }
        }
    }
}

/// An island with bays, hills and a few players.
fn island(ground: Game, side: u16, seed: u64) -> Document {
    let mut e = Editor::new(Document::new(ground, 0, side, side).unwrap());
    let mut random = Random::new(seed);
    let grid = *e.grid();
    let grass = Tool::Ground { mix: vec![(GRASS, 1)], grow: Grow::Outside };
    let at = |random: &mut Random| {
        let edge = u32::from(side) / 4;
        let mut one = || (random.below(u32::from(side) - 2 * edge) + edge) as usize;
        one() * usize::from(side) + one()
    };
    let mut last = grid.len() / 2 + usize::from(side) / 2;
    for n in 0..8 {
        let next = at(&mut random);
        e.stroke(&grass, &Brush::round(10), last, next, n).unwrap();
        e.stroke(&Tool::Raise(30), &Brush::round(12), next, next, n).unwrap();
        last = next;
        if n % 3 == 0 {
            e.place_start(n as usize / 3, next).unwrap();
        }
    }
    let name = if ground == Game::S4 { "s4:swordsman_01" } else { "s3:swordsman_1" };
    let (x, y) = grid.xy(last);
    let thing = Thing { kind: ThingKind::Settler, name: 0, x, y, owner: 2, amount: 1, garrison: Vec::new(), marks: 0 };
    e.place_thing(name, thing).unwrap();
    e.into_doc()
}

#[test]
fn land_bridges() {
    for ground in [Game::S3, Game::S4] {
        for seed in 0..6 {
            let doc = island(ground, 128, seed);
            assert!(seam::fits(&doc));
            let out = document(&doc, Repeat::new(3, 2)).unwrap();
            assert_eq!(out.joined, Joined::ByLand);
            let new = &out.doc;
            assert!(seam::fits(new), "{ground:?} {seed}: terrain that does not fit");
            assert!(heights_fit(new), "{ground:?} {seed}: too steep");
            assert_eq!(new.info.players.len(), 18);
            let lands = Lands::of(new);
            let grid = new.grid();
            let starts: Vec<u32> = new.info.players.iter().map(|p| p.start.unwrap()).map(|(x, y)| lands.number[grid.index(x, y).unwrap()]).collect();
            assert!(starts.iter().all(|&n| n == starts[0] && n != 0), "{ground:?} {seed}: {starts:?}");
            // everybody has the same ground around
            for (n, p) in new.info.players.iter().enumerate() {
                let (q, r) = (p.start.unwrap(), doc.info.players[n % 3].start.unwrap());
                assert_eq!(new.get(Layer::Height, grid.index(q.0, q.1).unwrap()), doc.get(Layer::Height, doc.grid().index(r.0, r.1).unwrap()));
            }
            assert_eq!(new.things.iter().map(|t| t.owner).collect::<Vec<_>>(), [2, 5, 8, 11, 14, 17]);
            // the same again, and the picture of the file is the same
            assert_eq!(document(&doc, Repeat::new(3, 2)).unwrap().doc, *new);
        }
    }
}

fn heights_fit(doc: &Document) -> bool {
    crate::heights::too_steep(doc).is_empty() && (0..doc.cells()).all(|i| !crate::heights::is_pinned(doc, i) || doc.get(Layer::Height, i) == 0)
}

/// Nobody begins beside their own mirror image.
#[test]
fn mirrors_keep_away_from_starts() {
    let mut e = Editor::new(Document::new(Game::S2, 0, 64, 64).unwrap());
    for (n, (x, y)) in [(2, 1), (60, 32)].into_iter().enumerate() {
        e.place_start(n, y * 64 + x).unwrap();
    }
    let doc = e.into_doc();
    let near = |mirrored: bool| {
        let new = document(&doc, Repeat { mirrored, ..Repeat::new(4, 2) }).unwrap().doc;
        let grid = new.grid();
        let at: Vec<usize> = new.info.players.iter().map(|p| p.start.unwrap()).map(|(x, y)| grid.index(x, y).unwrap()).collect();
        assert_eq!(at.len(), 16);
        (0..16).flat_map(|a| (0..a).map(move |b| (a, b))).map(|(a, b)| grid.distance(at[a], at[b])).min().unwrap()
    };
    assert!(near(true) >= 30, "{}", near(true));
    // only what is needed is moved
    let far = [(32, 32), (28, 30)].into_iter();
    let how = Repeat { mirrored: true, ..Repeat::new(4, 2) };
    assert_eq!(away_from_mirrors((64, 64), far.clone(), how), (0, 0));
    assert_eq!(away_from_mirrors((64, 64), [(0, 32)].into_iter(), Repeat { across: 1, ..how }), (0, 0));
    assert_eq!(away_from_mirrors((64, 64), [(0, 32)].into_iter(), how), (32, 0));
}

/// Starts on two islands: the sea stays, wide enough for ships.
#[test]
fn islands_stay_islands() {
    let mut e = Editor::new(Document::new(Game::S4, 0, 160, 160).unwrap());
    let grass = Tool::Ground { mix: vec![(GRASS, 1)], grow: Grow::Outside };
    let points = [50 * 160 + 50, 110 * 160 + 110];
    for (n, at) in points.into_iter().enumerate() {
        e.stroke(&grass, &Brush::round(20), at, at, 1).unwrap();
        e.place_start(n, at).unwrap();
    }
    let out = document(e.doc(), Repeat::new(2, 2)).unwrap();
    assert_eq!(out.joined, Joined::BySea);
    assert!(seam::fits(&out.doc));
    assert_eq!(Lands::of(&out.doc).sizes.len(), 8);
    assert!(out.layout.grid().w < 320);
}

#[test]
fn as_square_as_possible() {
    let shape = |n, w, h| {
        let r = Repeat::for_copies(n, w, h);
        (r.across, r.down)
    };
    assert_eq!([shape(1, 64, 64), shape(2, 64, 64), shape(3, 64, 64), shape(5, 64, 64)], [(1, 1), (2, 1), (2, 2), (3, 2)]);
    assert_eq!(shape(4, 64, 256), (4, 1));
}

#[test]
fn teams_of_every_copy() {
    let mut doc = island(Game::S4, 128, 1);
    doc.info.setups = vec![Setup { name: "2 teams".into(), places: vec![(0, 0), (1, 2), (0, 1)] }];
    doc.info.title = "Isle".into();
    let out = document(&doc, Repeat::new(2, 1)).unwrap().doc;
    assert_eq!(out.info.setups[0].places, [(0, 0), (1, 2), (0, 1), (2, 0), (3, 2), (2, 1)]);
    assert_eq!(out.info.title, "Isle 2 × 1");
}

/// In the games that count teams from 1 a 0 is nobody's team, in every copy.
#[test]
fn whoever_has_no_team_has_none_in_any_copy() {
    let mut doc = Document::new(Game::S1, 0, 64, 64).unwrap();
    doc.info.players = vec![crate::doc::Player::default(); 3];
    doc.info.setups = vec![Setup { name: String::new(), places: vec![(0, 0), (1, 0), (1, 0)] }];
    let out = document(&doc, Repeat::new(2, 1)).unwrap().doc;
    assert_eq!(out.info.setups[0].places, [(0, 0), (1, 0), (1, 0), (0, 0), (3, 0), (3, 0)]);
}

/// The land of an island of Settlers II reaches every copy, and everything
/// is still the same in each.
#[test]
fn an_isthmus_to_every_copy() {
    // (in the greenland of Settlers II 8 is meadow, 5 water, 2 snow)
    let island = |snow: bool| {
        let mut doc = Document::new(Game::S2, 0, 64, 48).unwrap();
        let grid = doc.grid();
        for i in 0..grid.len() {
            let (x, y) = grid.xy(i);
            let land = (14..50).contains(&x) && (9 + x / 8..36).contains(&y);
            for l in [Layer::Ground, Layer::Ground2] {
                doc.put(l, i, if land { 8 } else if snow { 2 } else { 5 });
            }
            doc.put(Layer::Height, i, if land { 12 + x % 3 } else if snow { 30 } else { 10 });
        }
        let mut e = Editor::new(doc);
        e.place_start(0, 20 * 64 + 20).unwrap();
        e.place_start(1, 30 * 64 + 42).unwrap();
        e.into_doc()
    };
    for (snow, doc) in [(false, island(false)), (true, island(true))] {
        for (across, down, mirrored) in [(2, 1, false), (1, 3, false), (3, 3, false), (2, 2, true), (3, 1, true), (4, 3, true)] {
            let here = format!("{across}×{down} mirrored: {mirrored}, snow: {snow}");
            let out = document(&doc, Repeat { across, down, mirrored }).unwrap();
            assert_eq!(out.joined, Joined::ByLand, "{here}");
            let new = &out.doc;
            let lands = Lands::of(new);
            let grid = new.grid();
            let starts: Vec<u32> = new.info.players.iter().filter_map(|p| p.start).map(|(x, y)| lands.number[grid.index(x, y).unwrap()]).collect();
            assert_eq!(starts.len(), usize::from(across * down) * 2, "{here}");
            assert!(starts.iter().all(|&n| n == starts[0] && n != 0), "{here}: {starts:?}");
            // what a point is, it is in all copies
            let mut first = vec![None; doc.cells()];
            for j in 0..new.cells() {
                let (_, i) = out.layout.source(j);
                let here_now = (new.get(Layer::Height, j), new.get(Layer::Object, j));
                assert_eq!(*first[i].get_or_insert(here_now), here_now, "{here}");
            }
            assert_eq!(document(&doc, Repeat { across, down, mirrored }).unwrap().doc, *new);
        }
    }
}
