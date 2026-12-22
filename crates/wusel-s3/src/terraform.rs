// Copyright (c) 2020
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Changing the landscape of an area. Desert does not lie beside grass: there
//! are borders between them. So an area goes back to what both have in common,
//! one border after the other, and from there on to the new landscape. At its
//! edge the borders stay.

use crate::geo::Pos;
use crate::ground::Ground;
use crate::kinds::Landscape;

/// The landscape this one lies in: desert in its border, that in grass, and
/// so on down to the deep water.
fn root(l: Landscape) -> Option<Landscape> {
    use Landscape::*;
    Some(match l {
        Water8 => return None,
        Water7 => Water8,
        Water6 => Water7,
        Water5 => Water6,
        Water4 => Water5,
        Water3 => Water4,
        Water2 => Water3,
        Water1 => Water2,
        Sand => Water1,
        River1 | River2 | River3 | River4 | Grass => Sand,
        Flattened | DryGrass | Earth | Road | DryEarth => Grass,
        MountainBorderOuter | DesertBorderOuter | MoorBorderOuter | MudBorderOuter => Grass,
        MountainBorder => MountainBorderOuter,
        Mountain => MountainBorder,
        Gravel | SnowBorderOuter => Mountain,
        SnowBorder => SnowBorderOuter,
        Snow => SnowBorder,
        DesertBorder => DesertBorderOuter,
        Desert => DesertBorder,
        SharpFlattenedDesert | FlattenedDesert => Desert,
        MoorBorder => MoorBorderOuter,
        Moor => MoorBorder,
        MudBorder => MudBorderOuter,
        Mud => MudBorder,
    })
}

fn is_inside(l: Landscape, outer: Landscape) -> bool {
    std::iter::successors(Some(l), |&l| root(l)).any(|r| r == outer)
}

/// Turns the places into `to` as far as their neighbours allow it.
pub(crate) fn fill(g: &mut dyn Ground, to: Landscape, places: &[Pos]) {
    fill_but(g, to, None, places);
}

fn fill_but(g: &mut dyn Ground, to: Landscape, ignored: Option<Landscape>, places: &[Pos]) {
    let is_there = places.iter().all(|&p| is_inside(g.landscape(p), to));
    if let Some(outer) = root(to).filter(|_| !is_there) {
        fill_but(g, outer, Some(to), places);
        replace(g, outer, to, places);
    }
    wear_down(g, to, to, ignored, places);
}

/// Replaces `from` and all that lies in it.
fn wear_down(g: &mut dyn Ground, from: Landscape, to: Landscape, ignored: Option<Landscape>, places: &[Pos]) {
    for &inner in Landscape::ALL {
        if root(inner) == Some(from) && Some(inner) != ignored {
            wear_down(g, inner, from, None, places);
        }
    }
    replace(g, from, to, places);
}

fn replace(g: &mut dyn Ground, from: Landscape, to: Landscape, places: &[Pos]) {
    if from == to {
        return;
    }
    for &p in places {
        if g.landscape(p) == from {
            g.set_landscape(p, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{Circle, at};
    use crate::land::{S3Ground, Tile};

    #[test]
    fn everything_lies_in_deep_water() {
        for &l in Landscape::ALL {
            assert!(is_inside(l, Landscape::Water8), "{l:?}");
            if let Some(r) = root(l) {
                assert!(r.neighbours().contains(&l) && l.neighbours().contains(&r), "{l:?} in {r:?}");
            }
        }
    }

    #[test]
    fn borders_stay_whole() {
        use Landscape::*;
        for (from, to) in [(Grass, Desert), (Desert, Grass), (Moor, Grass), (Snow, Mountain), (Grass, Mud)] {
            let mut land = S3Ground::new(60, 60, 1, |_| Tile { landscape: from, ..Tile::default() });
            let area: Vec<Pos> = Circle::new(at(30, 30), 7).places().collect();
            fill(&mut land, to, &area);
            assert_eq!(land.landscape(at(30, 30)), to, "{from:?}");
            assert_eq!(land.landscape(at(5, 5)), from);
            for p in land.places() {
                let (l, inside) = (land.landscape(p), area.contains(&p));
                assert!(inside || l == from);
                for n in p.neighbours().filter(|&n| land.inside(n)) {
                    assert!(l.neighbours().contains(&land.landscape(n)), "{l:?} at {p:?}");
                }
            }
        }
    }
}
