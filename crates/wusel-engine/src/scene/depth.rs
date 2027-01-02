// SPDX-License-Identifier: GPL-3.0-or-later

//! Who stands in front of whom.
//!
//! Everything is drawn in one sweep over the cells of the land, rows from top to bottom, each thing
//! where its own cell is. That is right for whoever stands on one cell. A house stands on many:
//! beside a slanted wall somebody can be before it in a row above the one of its cell, and behind it
//! in one below. A ship lies across several rows as well. So for the cells around those it is looked
//! up who is before the wall, and what the sweep has wrong is moved to just after or just before the
//! house or the ship.

use super::Draw;
use std::collections::HashMap;
use std::rc::Rc;
use wusel_game::grid::{DIRS, Pos};
use wusel_ui::text::Quickly;

type Cell = (i32, i32);

/// A ship reaches so many cells from its middle, along itself.
const HALF_SHIP: i32 = 4;
/// The same in half cells to the left and to the right, as it is painted.
const SHIP_WIDE: i32 = 9;
/// A house reaches no further than this from its cell.
const HOUSE_REACH: i32 = 16;

/// Column of a cell on the screen, in half cells.
fn column((x, y): Cell) -> i32 {
    2 * x - y
}

/// Whether somebody at `at` stands before these walls (or behind them, `false`): they all end above
/// him, or all below. `None`: he is beside them, or among them.
fn side(walls: &[Cell], at: Cell) -> Option<bool> {
    if walls.contains(&at) {
        return None;
    }
    // (people are wider than half a cell)
    for reach in [1, 3] {
        let mut rows = walls.iter().filter(|w| (column(**w) - column(at)).abs() <= reach).map(|w| w.1).peekable();
        if rows.peek().is_some() {
            let (above, below) = rows.fold((false, false), |(a, b), row| (a || row < at.1, b || row > at.1));
            return (above != below).then_some(above);
        }
    }
    None
}

/// What the sweep does by itself with something at `at`, seen from the thing at (0, 0).
fn swept(at: Cell) -> bool {
    (at.1, at.0) > (0, 0)
}

/// The cells around a house for which the sweep is wrong, and whether one is before it there.
fn around(walls: &[Cell]) -> Vec<(Cell, bool)> {
    let ends = |v: fn(&Cell) -> i32| (walls.iter().map(v).min().unwrap_or(0).min(0), walls.iter().map(v).max().unwrap_or(0).max(0));
    let ((left, right), (top, bottom)) = (ends(|c| c.0), ends(|c| c.1));
    let cells = (top..=bottom).flat_map(|y| (left - 2..=right + 2).map(move |x| (x, y)));
    cells.filter_map(|at| Some((at, side(walls, at)?))).filter(|&(at, before)| at != (0, 0) && before != swept(at)).collect()
}

/// The same for a ship that lies in this direction. It is painted flatter than its cells are.
fn around_ship(dir: u8) -> Vec<(Cell, bool)> {
    let slope = match dir % 3 {
        1 => 0.65,
        2 => -0.65,
        _ => 0.0,
    };
    let rows = (SHIP_WIDE as f32 * 0.65) as i32;
    let cells = (-rows..=rows).flat_map(|y| (-2 * SHIP_WIDE..=2 * SHIP_WIDE).map(move |x| (x, y)));
    let near = cells.filter(|&c| c != (0, 0) && column(c).abs() <= SHIP_WIDE);
    near.map(|c| (c, c.1 as f32 > slope * column(c) as f32)).filter(|&(c, before)| before != swept(c)).collect()
}

/// Whether a ship lies before a house, if that can be said. `at`: its middle, from the house's cell.
fn ship_before(walls: &[Cell], at: Cell, dir: u8) -> Option<bool> {
    let (dx, dy) = DIRS[usize::from(dir) % 6];
    let along = (-HALF_SHIP..=HALF_SHIP).filter_map(|k| side(walls, (at.0 + k * dx, at.1 + k * dy)));
    let sum: i32 = along.map(|before| if before { 1 } else { -1 }).sum();
    (sum != 0).then_some(sum > 0)
}

/// A place in the order of drawing: where the sweep has something (the first number), and for what
/// is moved before or after that (0 or 2) its own place, once more for what goes with a moved ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place(u64, u8, u64, u8, u64);

impl Place {
    fn of(key: u64) -> Self {
        Self(key, 1, 0, 1, 0)
    }

    /// Where something belongs that the sweep has at `key`, if it has to be right before or after this.
    fn beside(self, after: bool, key: u64) -> Self {
        let which = if after { 2 } else { 0 };
        match self {
            Self(at, 1, ..) => Self(at, which, key, 1, 0),
            Self(at, moved, own, ..) => Self(at, moved, own, which, key),
        }
    }
}

struct Walls {
    cells: Vec<Cell>,
    /// See [`around`].
    wrong: Vec<(Cell, bool)>,
}

struct House {
    at: Pos,
    walls: Rc<Walls>,
}

/// Cells where the sweep is wrong: what stands there goes before (`false`) or after one of the
/// houses or ships.
type Wrong = HashMap<Cell, (Place, bool), Quickly>;

/// The houses and ships of one picture.
#[derive(Default)]
pub(super) struct Depth {
    /// By tribe and type.
    known: HashMap<(u8, u16), Rc<Walls>>,
    /// By direction.
    around_ships: HashMap<u8, Vec<(Cell, bool)>>,
    houses: Vec<House>,
    ships: Vec<(Pos, u8)>,
}

impl Depth {
    pub fn begin(&mut self) {
        self.houses.clear();
        self.ships.clear();
    }

    /// `walls`: the cells nobody can walk on, from that of the house.
    pub fn house(&mut self, at: Pos, kind: (u8, u16), walls: impl FnOnce() -> Vec<Cell>) {
        let walls = self.known.entry(kind).or_insert_with(|| {
            let cells = walls();
            Rc::new(Walls { wrong: around(&cells), cells })
        });
        self.houses.push(House { at, walls: walls.clone() });
    }

    pub fn ship(&mut self, at: Pos, dir: u8) {
        self.around_ships.entry(dir % 3).or_insert_with_key(|d| around_ship(*d));
        self.ships.push((at, dir));
    }

    /// The order in which these are drawn, and the row each belongs to. `simple`: everything is too
    /// small for anybody to see who stands before whom.
    pub fn sweep(&self, draws: &[Draw], simple: bool) -> Vec<(u32, u32)> {
        let (ships, cells) = if simple { Default::default() } else { self.wrong() };
        let mut plain: Vec<(u64, u32)> = Vec::with_capacity(draws.len());
        let mut moved: Vec<(Place, u32)> = Vec::new();
        for (n, d) in (0..).zip(draws) {
            let key = super::place_in_sweep(d.order);
            let small = d.order.0 != u32::MAX && d.order.0 % 4 <= 1;
            let place = match ships.get(&key) {
                Some(ship) => *ship,
                None if !small || cells.is_empty() => Place::of(key),
                None => match cells.get(&(d.order.1 as i32, (d.order.0 / 4) as i32)) {
                    Some((big, after)) => big.beside(*after, key),
                    None => Place::of(key),
                },
            };
            if place == Place::of(key) { plain.push((key, n)) } else { moved.push((place, n)) }
        }
        plain.sort_by_key(|s| s.0);
        moved.sort_by_key(|s| s.0);
        let row = |key: u64| if key >> 34 == u64::from(u32::MAX / 4) { u32::MAX } else { (key >> 34) as u32 };
        let mut all = Vec::with_capacity(draws.len());
        let mut moved = moved.into_iter().map(|(p, n)| (p, (n, row(p.0)))).peekable();
        for (key, n) in plain {
            while let Some((_, m)) = moved.next_if(|m| m.0 < Place::of(key)) {
                all.push(m);
            }
            all.push((n, row(key)));
        }
        all.extend(moved.map(|m| m.1));
        all
    }

    /// Where the ships go, by their places in the sweep, and the cells where that is wrong.
    fn wrong(&self) -> (HashMap<u64, Place, Quickly>, Wrong) {
        let key = |p: Pos, layer: u32| super::place_in_sweep((p.y.max(0) as u32 * 4 + layer, p.x.max(0) as u32));
        let mut cells = Wrong::default();
        let mut ships = HashMap::default();
        let mut add = |at: Pos, place: Place, wrong: &[(Cell, bool)]| {
            for &((dx, dy), after) in wrong {
                let new = (place, after);
                // (before one house and behind the next: that one is further away)
                let better = |old: &(Place, bool)| after && (!old.1 || old.0 < place);
                cells.entry((at.x + dx, at.y + dy)).and_modify(|old| if better(old) { *old = new }).or_insert(new);
            }
        };
        for h in &self.houses {
            add(h.at, Place::of(key(h.at, 2)), &h.walls.wrong);
        }
        for &(at, dir) in &self.ships {
            let own = key(at, 1);
            let near = self.houses.iter().filter(|h| at.dist(h.at) <= HOUSE_REACH + HALF_SHIP);
            // (the nearest one counts, and only if the sweep has it wrong)
            let house = near.min_by_key(|h| at.dist(h.at)).and_then(|h| {
                let before = ship_before(&h.walls.cells, (at.x - h.at.x, at.y - h.at.y), dir)?;
                let house = key(h.at, 2);
                (before != (own > house)).then(|| Place::of(house).beside(before, own))
            });
            let place = house.unwrap_or(Place::of(own));
            ships.insert(own, place);
            if let Some(wrong) = self.around_ships.get(&(dir % 3)) {
                add(at, place, wrong);
            }
        }
        (ships, cells)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_gpu::sprite::SpriteRef;

    fn draw(x: u32, y: u32, layer: u32) -> Draw {
        let sprite = SpriteRef { page: 0, uv: [0.0; 4], size: [1.0; 2], offset: [0.0; 2], fine: None };
        Draw { sprite, at: [0.0; 2], order: (y * 4 + layer, x), fraction: 1.0, tint: [255; 4] }
    }

    fn order(depth: &Depth, draws: &[Draw], simple: bool) -> Vec<u32> {
        let all = depth.sweep(draws, simple);
        assert!(all.is_sorted_by_key(|d| d.1), "rows one after the other");
        assert_eq!(all.len(), draws.len());
        all.into_iter().map(|d| d.0).collect()
    }

    /// A wall from the lower left to the upper right.
    const SLANTED: [Cell; 5] = [(-3, 2), (-2, 1), (-1, 0), (0, -1), (1, -2)];

    #[test]
    fn a_slanted_wall_has_two_sides() {
        assert_eq!(side(&SLANTED, (1, -1)), Some(true), "right below its upper end");
        assert_eq!(side(&SLANTED, (-3, 1)), Some(false), "right above its lower end");
        assert_eq!(side(&SLANTED, (0, -1)), None);
        assert_eq!(side(&SLANTED, (9, 0)), None, "far beside it");
        let wrong = around(&SLANTED);
        assert!(wrong.contains(&((1, -1), true)) && wrong.iter().all(|w| w.1 != swept(w.0)));
        assert!(around(&[]).is_empty() && around(&[(0, 0)]).is_empty());
    }

    #[test]
    fn somebody_before_the_wall_comes_after_the_house() {
        let mut depth = Depth::default();
        depth.begin();
        depth.house(Pos::new(20, 20), (0, 1), || SLANTED.to_vec());
        // the house and its flag, somebody before its upper end, somebody far away, a tree behind
        let draws = [draw(20, 20, 2), draw(20, 20, 2), draw(21, 19, 1), draw(40, 20, 1), draw(20, 17, 0)];
        assert_eq!(order(&depth, &draws, false), [4, 0, 1, 2, 3]);
        assert_eq!(order(&depth, &draws, true), [4, 2, 0, 1, 3], "the sweep alone");
        // effects stay where they are
        assert_eq!(order(&depth, &[draw(20, 20, 2), draw(21, 19, 3)], false), [1, 0]);
    }

    #[test]
    fn a_ship_lies_between_those_around_it() {
        // it goes down to the right: before it is who stands below its line
        let wrong = around_ship(1);
        assert!(wrong.contains(&((-4, -2), true)) && wrong.contains(&((4, 2), false)));
        assert!(around_ship(0).iter().all(|w| w.0.1 == 0), "one that lies flat is one row");
        let mut depth = Depth::default();
        depth.ship(Pos::new(50, 50), 1);
        let draws = [draw(50, 50, 1), draw(46, 48, 1), draw(54, 52, 1), draw(50, 51, 1), draw(50, 49, 1)];
        assert_eq!(order(&depth, &draws, false), [4, 2, 0, 1, 3]);
    }

    #[test]
    fn a_ship_at_a_pier() {
        let walls: Vec<Cell> = (-3..=3).map(|x| (x, 2)).collect();
        assert_eq!(ship_before(&walls, (0, 4), 0), Some(true));
        assert_eq!(ship_before(&walls, (0, 1), 0), Some(false));
        assert_eq!(ship_before(&walls, (30, 1), 0), None);
        // its row is below the house's own, but it lies behind the walls; what is behind it goes along
        let mut depth = Depth::default();
        depth.house(Pos::new(30, 30), (0, 2), || walls.clone());
        depth.ship(Pos::new(30, 31), 1);
        let draws = [draw(30, 30, 2), draw(30, 31, 1), draw(33, 32, 1)];
        assert_eq!(order(&depth, &draws, false), [2, 1, 0]);
    }

    #[test]
    fn what_goes_with_something_moved_stays_beside_it() {
        let house = Place::of(100);
        let ship = house.beside(true, 70);
        assert!(house < ship && ship < Place::of(101));
        assert!(ship.beside(false, 60) < ship && ship < ship.beside(true, 60));
        assert!(house < ship.beside(false, 60) && ship.beside(true, 90) < Place::of(101));
        assert!(house.beside(false, 130) < house && Place::of(99) < house.beside(false, 130));
    }
}
