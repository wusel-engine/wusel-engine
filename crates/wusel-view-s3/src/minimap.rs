// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! The small map: the whole land as a slanted parallelogram, as it lies on
//! the screen, black where nobody has been. Made without the graphics card.

use crate::{
    scene::{EXPLORED, Land, NOBODY, PlayerView, SceneData, UNEXPLORED, VISIBLE, is_water},
};
use wusel_formats_s3::contents::{Landscape, ui};
use wusel_players::Numbers;

/// What the buttons beside the small map choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Territory {
    /// Only land and sea, with the borders.
    Simple,
    /// The landscapes and the borders in the players' colours.
    Borders,
    /// All land in the colour of its owner, what nobody owns grey.
    Areas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub territory: Territory,
    pub buildings: bool,
    pub settlers: bool,
    /// Of the settlers only the soldiers.
    pub only_soldiers: bool,
    /// The player who looks: the own border and people are white.
    pub viewer: u8,
    /// Everybody's number in their country, if countries are shown.
    pub numbers: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            territory: Territory::Borders,
            buildings: true,
            settlers: true,
            only_soldiers: false,
            viewer: NOBODY,
            numbers: false,
        }
    }
}

/// Red, green, blue and alpha per pixel; transparent outside the map's shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Minimap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Width of the picture of a whole map in units of the map's width: the upper
/// edge begins half a width right of the lower one.
const SLANT: f32 = 0.5;

/// Draws the map into a picture of the given size. In the original it is one
/// and a half times as wide as high: a point is as wide as a row is high.
pub fn draw(scene: &SceneData, options: Options, width: u32, height: u32) -> Minimap {
    let mut painting = Painting::new(width, height);
    painting.go_on(&scene.land, &scene.players, options, usize::MAX);
    painting.with(&scene.land, scene, options)
}

/// The land of a small map, drawn some rows at a time, so that a large one
/// does not take longer than there is between two pictures.
#[derive(Debug, Clone)]
pub struct Painting {
    map: Minimap,
    numbers: Numbers,
    /// The next one to be drawn.
    row: u32,
}

/// Up to so many pixels each of them is counted for the place of the numbers.
const COUNTED: u32 = 65_536;

impl Painting {
    pub fn new(width: u32, height: u32) -> Self {
        let map = Minimap { width, height, rgba: vec![0; width as usize * height as usize * 4] };
        Self { map, numbers: Numbers::new(width, height, false), row: 0 }
    }

    /// Draws the next rows, about so many pixels. `true`: that was all.
    pub fn go_on(&mut self, land: &Land, players: &[PlayerView], options: Options, pixels: usize) -> bool {
        let (width, height) = (self.map.width, self.map.height);
        if !land.is_valid() || width == 0 || height == 0 {
            return true;
        }
        let reach = reach(land, width, height);
        // how far to look so that a border has no gaps: at least to the next pixel
        let look = reach.map(|r| r.ceil().max(1.0) as i32);
        let counts = options.numbers && options.territory != Territory::Simple;
        let each = (width * height / COUNTED).isqrt().max(1);
        let rows = (pixels / width as usize).clamp(1, (height - self.row).max(1) as usize) as u32;
        for py in self.row..(self.row + rows).min(height) {
            for px in 0..width {
                let Some((x, y)) = point_at(land, [px as f32 + 0.5, py as f32 + 0.5], width, height)
                else {
                    continue;
                };
                let (x, y) = (x as i32, y as i32);
                let color = color(land, players, options, x, y, look);
                if counts && px % each == 0 && py % each == 0 {
                    let owner = land.owner(x, y);
                    if owner != NOBODY && land.fog(x, y) != UNEXPLORED {
                        self.numbers.add(owner + 1, px, py);
                    }
                }
                let i = (py * width + px) as usize * 4;
                self.map.rgba[i..i + 3].copy_from_slice(&color);
                self.map.rgba[i + 3] = 255;
            }
        }
        self.row = (self.row + rows).min(height);
        self.row == height
    }

    /// The map with the houses and people of `scene` on it, whose land is `land`.
    pub fn with(&self, land: &Land, scene: &SceneData, options: Options) -> Minimap {
        let mut map = self.map.clone();
        if !land.is_valid() || map.width == 0 || map.height == 0 {
            return map;
        }
        let reach = reach(land, map.width, map.height);
        let areas = options.territory == Territory::Areas;
        if options.buildings {
            for b in &scene.buildings {
                if land.fog(b.x as i32, b.y as i32) > UNEXPLORED {
                    // black, or where the land has the player's colour the same darker
                    let color = if areas { player_color(&scene.players, b.player).map(|c| c / 2) } else { [0; 3] };
                    dot(&mut map, land, (b.x, b.y), 3.0, reach, color);
                }
            }
        }
        if options.settlers {
            // those in towers, too
            let inside = scene.buildings.iter().filter(|b| !b.guards.is_empty()).map(|b| (b.x, b.y, b.player, true));
            let outside = scene.settlers.iter().map(|s| (s.x, s.y, s.player, s.kind.name().contains("MAN_L"))); // SWORDSMAN_L1 and so on
            for (x, y, player, soldier) in outside.chain(inside) {
                let visible = land.fog(x as i32, y as i32) > EXPLORED;
                if visible && (soldier || !options.only_soldiers) {
                    let at_home = land.owner(x as i32, y as i32) == player;
                    let color = match () {
                        _ if areas && at_home => [0; 3],
                        _ if !areas && player == options.viewer => OWN,
                        _ => player_color(&scene.players, player),
                    };
                    dot(&mut map, land, (x, y), 0.5, reach, color);
                }
            }
        }
        if options.numbers && options.territory != Territory::Simple {
            self.numbers.write(&mut map.rgba, |n| player_color(&scene.players, n - 1));
        }
        map
    }
}

/// Points of the land per pixel.
fn reach(land: &Land, width: u32, height: u32) -> [f32; 2] {
    [land.width as f32 * (1.0 + SLANT) / width as f32, land.height as f32 / height as f32]
}

/// A thing on the small map, `size` points in every direction but at least a
/// pixel; `reach`: points per pixel.
fn dot(
    map: &mut Minimap,
    land: &Land,
    at: (u16, u16),
    size: f32,
    reach: [f32; 2],
    color: [u8; 3],
) {
    if land.index(at.0 as i32, at.1 as i32).is_none() {
        return;
    }
    let (w, h) = (map.width, map.height);
    let [x, y] = place(land, at.0 as f32 + 0.5, at.1 as f32 + 0.5, w, h);
    let range = |middle: f32, reach: f32, end: u32| {
        let half = (size / reach).max(0.5);
        ((middle - half).round().max(0.0) as u32).min(end)
            ..((middle + half).round().max(0.0) as u32).min(end)
    };
    for y in range(y, reach[1], h) {
        for x in range(x, reach[0], w) {
            let i = (y * w + x) as usize * 4;
            // not beside the land
            if map.rgba[i + 3] != 0 {
                map.rgba[i..i + 3].copy_from_slice(&color);
            }
        }
    }
}

/// The point of the map at a pixel of the small map; `None` beside the map.
pub fn point_at(land: &Land, at: [f32; 2], width: u32, height: u32) -> Option<(u16, u16)> {
    let (u, v) = (at[0] / width.max(1) as f32, at[1] / height.max(1) as f32);
    let x = u * (1.0 + SLANT) - SLANT * (1.0 - v);
    let inside = (0.0..1.0).contains(&x) && (0.0..1.0).contains(&v);
    inside.then(|| ((x * land.width as f32) as u16, (v * land.height as f32) as u16))
}

/// The pixel of a point of the map, the opposite of [`point_at`].
pub fn place(land: &Land, x: f32, y: f32, width: u32, height: u32) -> [f32; 2] {
    let (u, v) = (x / land.width.max(1) as f32, y / land.height.max(1) as f32);
    [(u + SLANT * (1.0 - v)) / (1.0 + SLANT) * width as f32, v * height as f32]
}

/// The part of the land on the screen as left, top, width, height on the small
/// map: a white frame in the original. `area` is given in land pixels, see
/// [`crate::View::to_land`].
pub fn frame(land: &Land, area: [f32; 4], width: u32, height: u32) -> [f32; 4] {
    let corner = |x: f32, y: f32| {
        let [x, y] = land.rows.to_point([x, y], 0.0);
        place(land, x, y, width, height)
    };
    let (a, b) = (corner(area[0], area[1]), corner(area[2], area[3]));
    [a[0], a[1], b[0] - a[0], b[1] - a[1]]
}

/// Adds the frame to the picture.
pub fn draw_frame(map: &mut Minimap, [x, y, w, h]: [f32; 4]) {
    let (x0, y0) = (x.round() as i32, y.round() as i32);
    let (x1, y1) = ((x + w).round() as i32, (y + h).round() as i32);
    let mut dot = |x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < map.width as i32 && y < map.height as i32 {
            let i = (y as u32 * map.width + x as u32) as usize * 4;
            map.rgba[i..i + 4].fill(255);
        }
    };
    for x in x0.max(-1)..=x1.min(1 << 14) {
        dot(x, y0);
        dot(x, y1);
    }
    for y in y0.max(-1)..=y1.min(1 << 14) {
        dot(x0, y);
        dot(x1, y);
    }
}

/// Colour of a landscape on the small map.
pub fn landscape_color(landscape: Landscape) -> [u8; 3] {
    use Landscape::*;
    let rgb: u32 = match landscape {
        // rivers cannot be seen on the original's
        Grass | Road | River1 | River2 | River3 | River4 => 0x156E15,
        DryGrass => 0xAD8432,
        Desert => 0xA09738,
        Earth => 0xA2653E,
        Mountain => 0x5C5C5C,
        Snow => 0xC0CDCF,
        Sand | DryEarth => 0xADAB00,
        Flattened | Mountainborderouter => 0x105910,
        Mountainborder => 0x424142,
        // JSettlers has lighter blues for flat water, the original has not
        Water1 | Water2 | Water3 | Water4 | Water5 | Water6 | Water7 | Water8 => 0x00008C,
        Moor | Moorborder | Moorborderouter => 0x003F1C,
        FlattenedDesert | SharpFlattenedDesert | Desertborder | Desertborderouter => 0x949200,
        // JSettlers has no colour for gravel; that of the mountains around it
        Gravel => 0x5C5C5C,
        Snowborder | Snowborderouter => 0xD7FFFE,
        // blue in JSettlers; this is the average of the ground texture
        Mud | Mudborder | Mudborderouter => 0x322201,
    };
    // (JSettlers has them brighter; measured in the original on flat land and the sea)
    [16, 8, 0].map(|shift| (((rgb >> shift & 0xFF) * 82 + 50) / 100) as u8)
}

/// How much brighter a slope is for each step that it rises.
const RISE: f32 = 0.018;

/// The people of the player who looks.
const OWN: [u8; 3] = [247, 251, 247];
/// Their border.
const OWN_BORDER: [u8; 3] = [156, 158, 156];
/// What nobody owns where the land has the players' colours.
const NO_MANS_LAND: [u8; 3] = [90, 93, 90];

fn player_color(players: &[PlayerView], player: u8) -> [u8; 3] {
    players.get(player as usize).map_or_else(|| ui::player_color(player), |p| p.color)
}

fn color(
    land: &Land,
    players: &[PlayerView],
    options: Options,
    x: i32,
    y: i32,
    [dx, dy]: [i32; 2],
) -> [u8; 3] {
    let Some(index) = land.index(x, y) else { return [0; 3] };
    let fog = land.fog(x, y);
    if fog == UNEXPLORED {
        return [0; 3];
    }
    let light = land.light(x, y) as f32 / VISIBLE as f32;
    let shaded = |c: [f32; 3], light: f32| c.map(|c| (c * light).min(255.0) as u8);
    let owner = land.owner(x, y);
    if options.territory == Territory::Areas {
        // flat, without the shape of the land; the sea stays
        let nobodys = if is_water(land.landscape[index]) { landscape_color(land.landscape[index]) } else { NO_MANS_LAND };
        let color = if owner == NOBODY { nobodys } else { player_color(players, owner) };
        return shaded(color.map(|c| c as f32), light);
    }
    if owner != NOBODY {
        let border = [(-dx, 0), (dx, 0), (0, -dy), (0, dy)].iter().any(|&(dx, dy)| {
            land.index(x + dx, y + dy).is_some() && land.owner(x + dx, y + dy) != owner
        });
        if border {
            let own = owner == options.viewer;
            let color = if own { OWN_BORDER } else { player_color(players, owner) };
            return shaded(color.map(|c| c as f32), light);
        }
    }
    let landscape = match land.landscape[index] {
        l if options.territory == Territory::Simple && !is_water(l) => Landscape::Grass,
        l => l,
    };
    let base = landscape_color(landscape).map(|c| c as f32);
    // slopes towards the viewer are bright; measured over some rows, because a
    // pixel stands for more than one point
    let heights = land.heights();
    let slope = heights.lift(x - 1, y - 2) - heights.lift(x + 1, y + 2);
    shaded(base, light * (1.0 + RISE * slope).clamp(0.5, 1.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{BuildingView, GuardView, SettlerView};
    use wusel_formats_s3::contents::{Action, Building, Direction, People, Settler};

    fn scene() -> SceneData {
        SceneData { land: Land::new(100, 100), ..SceneData::default() }
    }

    #[test]
    fn shape() {
        let map = draw(&scene(), Options::default(), 150, 100);
        let alpha = |x: usize, y: usize| map.rgba[(y * 150 + x) * 4 + 3];
        // the upper left and lower right corners are empty
        assert_eq!((alpha(2, 2), alpha(147, 97)), (0, 0));
        assert_eq!((alpha(147, 2), alpha(2, 97), alpha(75, 50)), (255, 255, 255));
        let land = &scene().land;
        for (x, y) in [(3.0, 5.0), (90.0, 20.0), (50.0, 99.0)] {
            let at = place(land, x + 0.5, y + 0.5, 150, 100);
            assert_eq!(point_at(land, at, 150, 100), Some((x as u16, y as u16)));
        }
        assert_eq!(point_at(land, [1.0, 1.0], 150, 100), None);
    }

    #[test]
    fn colors() {
        let mut scene = scene();
        let pixel = |scene: &SceneData, options, x: f32, y: f32| {
            let map = draw(scene, options, 150, 100);
            let [px, py] = place(&scene.land, x + 0.5, y + 0.5, 150, 100);
            let i = (py as usize * 150 + px as usize) * 4;
            [map.rgba[i], map.rgba[i + 1], map.rgba[i + 2]]
        };
        let all = Options::default();
        assert_eq!(pixel(&scene, all, 50.0, 50.0), [17, 90, 17]);
        scene.buildings =
            vec![BuildingView::new(1, 50, 50, Building::Castle, People::Roman, 0)];
        scene.settlers =
            vec![SettlerView::new(2, 20, 20, Settler::Bearer, People::Roman, 1)];
        assert_eq!(pixel(&scene, all, 50.0, 50.0), [0; 3]);
        assert_eq!(pixel(&scene, all, 20.0, 20.0), ui::player_color(1));
        let soldiers = Options { only_soldiers: true, buildings: false, ..all };
        assert_eq!(pixel(&scene, soldiers, 20.0, 20.0), [17, 90, 17]);
        // Whoever is in a tower can be seen on it.
        let mut tower = BuildingView::new(1, 50, 50, Building::Tower, People::Roman, 0);
        tower.guards = vec![GuardView { kind: Settler::SwordsmanL1, place: 0, action: Action::NoAction, direction: Direction::East, progress: 0.0 }];
        let guarded = SceneData { buildings: vec![tower], ..scene.clone() };
        assert_eq!(pixel(&guarded, all, 50.0, 50.0), ui::player_color(0));
        assert_eq!(pixel(&guarded, Options { settlers: false, ..all }, 50.0, 50.0), [0; 3]);
        // Those of whoever looks are white, and on land in the players' colours dark.
        scene.players = (0..2).map(|n| PlayerView { color: [200, n, 0], ..PlayerView::new(n, People::Roman) }).collect();
        let mine = Options { viewer: 1, buildings: false, ..all };
        assert_eq!(pixel(&scene, mine, 20.0, 20.0), OWN);
        scene.land.owner = (0..100 * 100).map(|i| if i % 100 < 40 { 1 } else { NOBODY }).collect();
        assert_eq!(pixel(&scene, mine, 39.0, 60.0), OWN_BORDER);
        let areas = Options { territory: Territory::Areas, buildings: true, ..mine };
        assert_eq!(pixel(&scene, areas, 20.0, 20.0), [0; 3]);
        assert_eq!((pixel(&scene, areas, 30.0, 60.0), pixel(&scene, areas, 70.0, 60.0)), ([200, 1, 0], NO_MANS_LAND));
        assert_eq!(pixel(&scene, areas, 50.0, 50.0), [100, 0, 0]);
        // Landscapes or only land and sea.
        scene.land.landscape[60 * 100 + 70] = Landscape::Desert;
        scene.land.landscape[60 * 100 + 90] = Landscape::Water5;
        let simple = Options { territory: Territory::Simple, ..mine };
        assert_ne!(pixel(&scene, mine, 70.0, 60.0), pixel(&scene, mine, 80.0, 60.0));
        assert_eq!(pixel(&scene, simple, 70.0, 60.0), pixel(&scene, simple, 80.0, 60.0));
        assert_eq!(pixel(&scene, simple, 90.0, 60.0), landscape_color(Landscape::Water5));
        scene.land.fog = vec![0; 100 * 100];
        assert_eq!(pixel(&scene, all, 70.0, 50.0), [0; 3]);
    }

    #[test]
    fn frame_is_upright() {
        let land = Land::new(100, 100);
        let [x, y] = crate::grid::to_land(50.0, 50.0, 0.0);
        let [a, b, w, h] = frame(&land, [x - 160.0, y - 90.0, x + 160.0, y + 90.0], 150, 100);
        let middle = place(&land, 50.0, 50.0, 150, 100);
        assert!((a + w / 2.0 - middle[0]).abs() < 0.1 && (b + h / 2.0 - middle[1]).abs() < 0.1);
        assert!(w > 10.0 && h > 10.0);
        let mut map = Minimap { width: 10, height: 10, rgba: vec![0; 400] };
        draw_frame(&mut map, [-5.0, 2.0, 100.0, 3.0]);
        assert_eq!(map.rgba[2 * 40 + 3], 255);
        assert_eq!(map.rgba[3 * 40 + 3], 0);
    }

    #[test]
    fn in_parts_as_at_once() {
        let mut scene = scene();
        scene.land.owner = (0..100 * 100).map(|i| if i % 100 < 40 { 2 } else { NOBODY }).collect();
        scene.buildings = vec![BuildingView::new(1, 50, 50, Building::Castle, People::Roman, 0)];
        for (numbers, (w, h)) in [(false, (150, 100)), (true, (150, 100)), (true, (900, 600))] {
            let options = Options { numbers, ..Options::default() };
            let mut parts = Painting::new(w, h);
            let mut times = 1;
            while !parts.go_on(&scene.land, &scene.players, options, 1000) {
                times += 1;
            }
            // (at least a row each time)
            assert_eq!(times, h.div_ceil((1000 / w).max(1)));
            assert_eq!(parts.with(&scene.land, &scene, options), draw(&scene, options, w, h));
        }
    }

    #[test]
    fn no_land_no_map() {
        assert!(draw(&SceneData::default(), Options::default(), 4, 4).rgba.iter().all(|&b| b == 0));
        assert!(draw(&scene(), Options::default(), 0, 4).rgba.is_empty());
    }
}
