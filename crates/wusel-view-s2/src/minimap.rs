// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The small map: every node is two pixels wide and one high, one pixel for
//! each of its two triangles. Shown at [`ASPECT`] times its width it has the
//! right proportions.

use crate::look::{Ground, NatureInfo};
use crate::scene::{Player, Edges, Fog, Land, Scene, What, neighbour};
use wusel_formats_s2::bob::Direction;
use wusel_players::Numbers;

/// How much wider than the picture's pixels the small map is on the screen: a
/// triangle is as wide as it is high in the picture, but not on the land.
pub const ASPECT: f32 = 1.1547;

/// What to show besides the terrain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layers {
    /// Countries in the players' colours.
    pub territory: bool,
    /// Buildings.
    pub houses: bool,
    pub roads: bool,
    /// Everybody's number in their country, if countries are shown.
    pub numbers: bool,
}

impl Default for Layers {
    fn default() -> Self {
        Self { territory: true, houses: true, roads: true, numbers: false }
    }
}

const TREE: [u8; 3] = [0x00, 0x3C, 0x14];
const GRANITE: [u8; 3] = [0xA2, 0xA2, 0xA2];
const ROAD: [u8; 3] = [0xAA, 0xAA, 0xAA];
const HOUSE: [u8; 3] = [0xFF, 0xFF, 0xFF];
/// Where nobody has been, on the original's small map.
const UNKNOWN: [u8; 3] = [0, 24, 32];

/// Trees and stones are speckled: up to a fifth darker or brighter, always the
/// same at the same place.
fn vary(color: [u8; 3], pixel: usize) -> [u8; 3] {
    let noise = (pixel as u32 ^ 0x5bd1_e995).wrapping_mul(0x9e37_79b1).rotate_left(13);
    let percent = 80 + noise.wrapping_mul(0x85eb_ca6b) % 41;
    color.map(|c| (c as u32 * percent / 100).min(255) as u8)
}

/// Settlers I has a colour for each ground and slope.
fn slope(land: &Land, ground: &Ground, x: usize, y: usize) -> [u8; 3] {
    let (x, y) = (x as i32, y as i32);
    let height = |d| {
        let (x, y) = neighbour(x, y, d);
        land.height_at(x, y)
    };
    let slope = height(Direction::SouthWest) - height(Direction::East);
    let kind = land.terrains[land.index(x as u16, y as u16)][0] as usize;
    let colors = ground.masked.as_ref().and_then(|m| m.small.get(kind));
    colors.map_or([0; 3], |c| c[(slope + 8).clamp(0, 16) as usize])
}

#[derive(Clone, Copy, PartialEq)]
enum Cover {
    Nothing,
    Tree,
    Granite,
    House,
}

/// Pixels to the left of the first row: room for the rows below if the map leans.
fn margin(land: &Land) -> usize {
    match land.edges {
        Edges::Joined => 0,
        Edges::Leaning => land.height as usize / 2 * 2,
    }
}

/// Width and height of the small map in pixels.
pub fn size(land: &Land) -> (u32, u32) {
    ((land.width as usize * 2 + margin(land)) as u32, land.height as u32)
}

/// Where the left triangle of a node is in the picture of [`draw`].
pub fn pixel(land: &Land, (x, y): (u16, u16)) -> [u32; 2] {
    let column = match land.edges {
        Edges::Joined => (u32::from(x) * 2 + u32::from(y & 1)) % (u32::from(land.width.max(1)) * 2),
        Edges::Leaning => {
            let (home, _) = land.home(x, y);
            (home * 2 + (i32::from(y & 1) + margin(land) as i32)).max(0) as u32
        }
    };
    [column, y.into()]
}

/// What every node looks like.
struct Painter<'a> {
    scene: &'a Scene,
    ground: &'a Ground,
    layers: Layers,
    cover: Vec<Cover>,
    colors: [[u8; 3]; 256],
}

impl<'a> Painter<'a> {
    fn new(scene: &'a Scene, ground: &'a Ground, layers: Layers) -> Self {
        let land = &scene.land;
        let mut cover = vec![Cover::Nothing; land.width as usize * land.height as usize];
        for t in &scene.things {
            if t.x < land.width && t.y < land.height {
                let new = match t.what {
                    What::Nature(NatureInfo::Tree { .. }, _) => Cover::Tree,
                    What::Nature(NatureInfo::Granite { .. }, _) => Cover::Granite,
                    What::Building(_) => Cover::House,
                    _ => continue,
                };
                cover[land.index(t.x, t.y)] = new;
            }
        }
        let mut colors = [[0u8; 3]; 256];
        for t in &ground.terrains {
            colors[t.terrain as usize] = t.minimap;
        }
        Self { scene, ground, layers, cover, colors }
    }

    /// The colour of a triangle, and that of its country if it is to be seen. Nothing where
    /// nobody has been.
    fn color(&self, x: usize, y: usize, triangle: usize, pixel: usize) -> Option<([u8; 3], Option<&'a Player>)> {
        let land = &self.scene.land;
        let node = land.index(x as u16, y as u16);
        let mut color = match (land.fog[node], self.cover[node]) {
            (Fog::Unseen, _) => return None,
            (_, Cover::Tree) => vary(TREE, pixel),
            (_, Cover::Granite) => vary(GRANITE, pixel),
            _ if self.ground.masked.is_some() => slope(land, self.ground, x, y),
            _ => {
                let light = land.light[node] as i32 - 64;
                let base = self.colors[land.terrains[node][triangle] as usize];
                base.map(|c| (c as i32 + light).clamp(0, 255) as u8)
            }
        };
        let owner = land.owners[node] as usize;
        let Some(player) = owner.checked_sub(1).and_then(|p| self.scene.players.get(p)) else {
            return Some((color, None));
        };
        let mut country = None;
        if self.layers.houses && self.cover[node] == Cover::House {
            color = HOUSE;
        } else if self.layers.roads && land.roads[node].iter().any(Option::is_some) {
            color = ROAD;
        } else if self.layers.territory {
            country = Some(player);
        }
        Some((color, country))
    }
}

/// The small map as RGBA pixels, [`size`] large. `scene` must have all trees,
/// stones and buildings of the map, not only the visible ones. What is beyond
/// the edges of a leaning map is transparent.
pub fn draw(scene: &Scene, ground: &Ground, layers: Layers) -> Vec<u8> {
    let land = &scene.land;
    let (across, down) = size(land);
    let mut numbers = Numbers::new(across, down, land.edges == Edges::Joined);
    let painter = Painter::new(scene, ground, layers);
    let (width, height) = (land.width as usize, land.height as usize);
    let margin = margin(land);
    let row = width * 2 + margin;
    let mut out = vec![0; row * height * 4];
    for y in 0..height {
        for x in 0..width {
            for triangle in 0..2 {
                // Odd rows are half a node further to the right.
                let column = match land.edges {
                    Edges::Joined => (x * 2 + triangle + (y & 1)) % (width * 2),
                    Edges::Leaning => {
                        let (home, _) = land.home(x as u16, y as u16);
                        (home * 2 + (triangle + (y & 1) + margin) as i32) as usize
                    }
                };
                let pixel = y * row + column;
                if triangle == 0 && land.fog[y * width + x] != Fog::Unseen {
                    numbers.add(land.owners[y * width + x], column as u32, y as u32);
                }
                let mut color = match painter.color(x, y, triangle, pixel) {
                    None => [0; 3],
                    Some((color, None)) => color,
                    Some((color, Some(player))) => {
                        std::array::from_fn(|i| ((color[i] as u16 + player.color[i] as u16) / 2) as u8)
                    }
                };
                if land.fog[y * width + x] == Fog::Seen {
                    color = color.map(|c| c / 2);
                }
                let [r, g, b] = color;
                out[pixel * 4..pixel * 4 + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    if layers.numbers && layers.territory {
        numbers.write(&mut out, |n| color_of(scene, n));
    }
    out
}

fn color_of(scene: &Scene, player: u8) -> [u8; 3] {
    let known = usize::from(player).checked_sub(1).and_then(|p| scene.players.get(p));
    known.map_or([128; 3], |p| p.color)
}

/// The small map as the original draws it: stretched to `side` pixels in both directions, with
/// countries as chequered areas.
pub fn draw_square(scene: &Scene, ground: &Ground, layers: Layers, side: u32) -> Vec<u8> {
    let land = &scene.land;
    let painter = Painter::new(scene, ground, layers);
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    let mut numbers = Numbers::new(side, side, land.edges == Edges::Joined);
    for py in 0..side {
        for px in 0..side {
            let (x, y) = ((px * land.width as u32 / side) as usize, (py * land.height as u32 / side) as usize);
            let color = match painter.color(x, y, 0, y * land.width as usize + x) {
                None => UNKNOWN,
                Some((_, Some(player))) if (px + py) % 2 == 1 => player.shades[0],
                Some((color, _)) if land.fog[land.index(x as u16, y as u16)] == Fog::Seen => color.map(|c| c / 2),
                Some((color, _)) => color,
            };
            out.extend([color[0], color[1], color[2], 255]);
            let node = land.index(x as u16, y as u16);
            if land.fog[node] != Fog::Unseen {
                numbers.add(land.owners[node], px, py);
            }
        }
    }
    if layers.numbers && layers.territory {
        numbers.write(&mut out, |n| color_of(scene, n));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::*;
    use crate::scene::*;
    use wusel_formats_s2::content::{Building, Nation};
    use wusel_formats_s2::terrain::Landscape;

    #[test]
    fn colors() {
        let ground = Ground {
            width: 1,
            height: 1,
            pixels: GroundPixels::Rgba(vec![vec![0; 4]]),
            length: 1,
            terrains: vec![GroundTexture {
                terrain: 8,
                mapping: Mapping::Repeat {
                    area: Area { x: 0.0, y: 0.0, width: 1.0, height: 1.0 },
                    scale: 1.0,
                },
                edge: None,
                edge_over: 0,
                shadow: None,
                even_light: false,
                minimap: [100, 120, 40],
            }],
            roads: [Area { x: 0.0, y: 0.0, width: 1.0, height: 1.0 }; 4],
            road_width: 6.0,
            masked: None,
        };
        let mut land = Land::new(Landscape::Greenland, 4, 4, 8);
        land.light[0] = 74;
        land.owners[1] = 1;
        land.owners[2] = 1;
        land.fog[3] = Fog::Seen;
        land.fog[4] = Fog::Unseen;
        let house = BuildingInfo::new(Building::Well, Nation::Romans);
        let scene = Scene {
            land,
            players: vec![Player::new(Nation::Romans, [200, 0, 0])],
            things: vec![Thing { x: 2, y: 0, player: 0, what: What::Building(house) }],
            shots: Vec::new(),
            marks: Vec::new(),
            time: 0,
        };
        let picture = draw(&scene, &ground, Layers::default());
        let at = |x: usize, y: usize| &picture[(y * 8 + x) * 4..][..3];
        assert_eq!(at(0, 0), [110, 130, 50]);
        assert_eq!(at(3, 0), [150, 60, 20]);
        assert_eq!(at(4, 0), [255; 3]);
        assert_eq!(at(6, 0), [50, 60, 20]);
        // The second row begins one pixel to the right.
        assert_eq!((at(0, 1), at(1, 1), at(3, 1)), (&[100, 120, 40][..], &[0; 3][..], &[100, 120, 40][..]));
        // On a leaning map every row begins half a node farther to the left.
        let mut scene = scene;
        scene.land.edges = Edges::Leaning;
        scene.land.fog.fill(Fog::Visible);
        assert_eq!(size(&scene.land), (12, 4));
        let picture = draw(&scene, &ground, Layers { territory: false, ..Layers::default() });
        let row = |y: usize| -> String {
            (0..12).map(|x| if picture[(y * 12 + x) * 4 + 3] == 0 { ' ' } else { '#' }).collect()
        };
        assert_eq!([0, 1, 2, 3].map(row), ["    ########", "   ######## ", "  ########  ", " ########   "]);
    }
}
