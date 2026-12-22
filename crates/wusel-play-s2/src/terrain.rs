// SPDX-License-Identifier: GPL-3.0-or-later

//! How the land looks. The rules only know what a triangle allows, not which
//! picture it has, so this comes from the map next to the state.

use wusel_formats_s2::Result;
use wusel_formats_s2::map::Map;
use wusel_formats_s2::terrain::Landscape;
use wusel_s2::State;
use wusel_s2::ground::{Ground, Surface, SurfaceKind, surface};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terrain {
    pub landscape: Landscape,
    /// Numbers of the two triangles of every node, row by row.
    pub triangles: Vec<[u8; 2]>,
}

impl Terrain {
    pub fn from_map(map: &Map) -> Result<Self> {
        let (width, height) = (map.header.width, map.header.height);
        let nodes = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let triangles = nodes.map(|(x, y)| map.terrains(x, y).into()).collect();
        Ok(Self { landscape: map.landscape()?, triangles })
    }

    /// For land that never was a map file: the usual picture of what each
    /// triangle allows.
    pub fn guess(state: &State, landscape: Landscape) -> Self {
        let mut known: Vec<(Surface, u8)> = Vec::new();
        let mut number = |s: Surface| match known.iter().find(|k| k.0 == s) {
            Some(k) => k.1,
            None => {
                known.push((s, usual(landscape, s)));
                known[known.len() - 1].1
            }
        };
        let land = &state.world.land;
        let nodes = land.size().points();
        let triangles = nodes.map(|p| [number(land.below(p)), number(land.lower_right(p))]).collect();
        Self { landscape, triangles }
    }
}

/// Meadow, water, a mountain, desert, lava, snow.
const USUAL: [u8; 6] = [8, 5, 1, 4, 16, 2];

fn usual(landscape: Landscape, wanted: Surface) -> u8 {
    let all = || USUAL.into_iter().chain(0..64);
    let same = |s: Surface| s.kind == wanted.kind && s.allows == wanted.allows;
    all()
        .find(|&id| surface(landscape, id) == wanted)
        .or_else(|| all().find(|&id| same(surface(landscape, id))))
        .or_else(|| all().find(|&id| surface(landscape, id).kind == wanted.kind))
        .unwrap_or(match wanted.kind {
            SurfaceKind::Land => USUAL[0],
            SurfaceKind::Water => USUAL[1],
            SurfaceKind::Mountain => USUAL[2],
            SurfaceKind::Lava => USUAL[4],
            SurfaceKind::Snow => USUAL[5],
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_gets_its_picture() {
        for landscape in [Landscape::Greenland, Landscape::Wasteland, Landscape::Winterworld] {
            for s in [Surface::MEADOW, Surface::WATER, Surface::MOUNTAIN, Surface::DESERT] {
                let found = surface(landscape, usual(landscape, s));
                assert_eq!((found.kind, found.allows), (s.kind, s.allows), "{landscape:?} {s:?}");
            }
            assert_eq!(surface(landscape, usual(landscape, Surface::LAVA)).kind, SurfaceKind::Lava);
        }
    }
}
