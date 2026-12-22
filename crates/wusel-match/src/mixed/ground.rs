//! The land of a map of Settlers IV as the rules of Settlers II see it.

use super::grid::{CELLS, Grid};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_s2::ground::{Ground, Resource, ResourceKind, S2Ground, Surface, SurfaceKind, Use};

/// Beyond the end of the map: nobody can be there.
const NOTHING: Surface = Surface { kind: SurfaceKind::Lava, allows: Use::Nothing, humidity: 0 };

const fn land(kind: SurfaceKind, allows: Use, humidity: u8) -> Surface {
    Surface { kind, allows, humidity }
}

/// What a terrain of Settlers IV allows in Settlers II. The numbers are those of the map files.
fn surface(terrain: u8) -> Surface {
    use SurfaceKind::{Land, Mountain, Snow};
    match terrain {
        0x00..=0x08 => Surface::WATER,
        // next to a mountain
        0x11 => land(Land, Use::Build, 60),
        // next to a desert, and dry grass
        0x14 | 0x18 | 0x19 => land(Land, Use::Build, 40),
        0x10..=0x1f => Surface::MEADOW,
        0x20 => Surface::MOUNTAIN,
        0x21..=0x2f => land(Mountain, Use::Walk, 0),
        // a river can be waded through
        0x60..=0x6f => land(Land, Use::Walk, 100),
        // swamp and snow
        0x50..=0x5f => land(Land, Use::Nothing, 100),
        0x80..=0x8f => land(Snow, Use::Nothing, 0),
        // beach, desert, mud
        _ => land(Land, Use::Walk, 0),
    }
}

/// A triangle between nodes covers some cells: the one inside it says what it is, but
/// houses need good ground everywhere.
fn triangle(world: &World, corner: Pos, cells: [(i32, i32); 7]) -> Surface {
    let at = |(dx, dy): (i32, i32)| {
        let c = corner.offset(dx, dy);
        if world.inside(c) { surface(world.ground[world.idx(c)]) } else { NOTHING }
    };
    let inner = at(cells[0]);
    let rough = cells[1..].iter().filter(|&&c| !matches!(at(c).allows, Use::Build | Use::Mine)).count();
    match inner.allows {
        Use::Build | Use::Mine if rough > 1 => Surface { allows: Use::Walk, ..inner },
        _ => inner,
    }
}

/// Cells of the triangle below a node and of the one to its lower right, counted from the
/// cell in the middle of the node.
const BELOW: [(i32, i32); 7] = [(1, 2), (0, 1), (0, 2), (1, 1), (2, 2), (1, 3), (2, 3)];
const LOWER_RIGHT: [(i32, i32); 7] = [(2, 1), (1, 0), (2, 0), (1, 1), (2, 2), (3, 1), (3, 2)];

/// A step of Settlers II is 5 pixels high at 9/7 of its size, that is about 5.2 steps of
/// Settlers IV.
fn height(height: u8) -> u8 {
    ((u32::from(height) * 77 + 200) / 400) as u8
}

/// Settlers IV has up to 15 of something on a cell, the maps of Settlers II up to 7 on a node.
fn resource(world: &World, grid: &Grid, p: wusel_s2::geometry::Pt) -> Resource {
    let mut found = [0u32; 7];
    for c in grid.cells(p) {
        let i = world.idx(c);
        let amount = u32::from(world.resource[i] & 15);
        let water = world.ground[i] <= 8;
        let kind = match world.resource[i] >> 4 {
            0 if water => ResourceKind::Fish,
            1 => ResourceKind::Coal,
            2 => ResourceKind::Iron,
            3 => ResourceKind::Gold,
            5 => ResourceKind::Granite,
            _ => continue,
        };
        found[kind as usize] += amount;
    }
    let kinds = [ResourceKind::Gold, ResourceKind::Iron, ResourceKind::Coal, ResourceKind::Granite, ResourceKind::Fish];
    let best = kinds.into_iter().rev().max_by_key(|&k| found[k as usize]).filter(|&k| found[k as usize] > 0);
    match best {
        Some(kind) => Resource::new(kind, (found[kind as usize] * 7).div_ceil(9 * 15) as u8),
        // Wells find water under every meadow.
        None => Resource::new(ResourceKind::Water, 7),
    }
}

/// The whole map.
pub fn of(game: &Game, grid: &Grid) -> S2Ground {
    let world = &game.world;
    let mut ground = S2Ground::flat(grid.size(), NOTHING);
    for p in grid.size().points() {
        if !grid.has_land(p) {
            ground.set_height(p, 0);
            continue;
        }
        let middle = grid.cell(p);
        let inside = Pos::new(middle.x.min(world.w - 1), middle.y.min(world.h - 1));
        ground.set_height(p, height(world.height[world.idx(inside)]));
        ground.set_surfaces(p, triangle(world, middle, BELOW), triangle(world, middle, LOWER_RIGHT));
        ground.set_resource(p, resource(world, grid, p));
    }
    ground.share();
    ground
}

const _: () = assert!(CELLS == 3, "the triangles above are made for nodes of 3 × 3 cells");
