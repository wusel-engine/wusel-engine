// SPDX-License-Identifier: GPL-3.0-or-later

//! Other ground plans for buildings than the game's files have: which cells a building covers,
//! what has to be level or free for it, where its door is and where its builders stand. A balance
//! brings them (`wusel-balance`).

use crate::rules::{Rules, fnv};
use std::collections::{BTreeMap, BTreeSet};
use wusel_balance::{Ground, Part};
use wusel_formats::gamedata::{BuildingInfo, Mask};

type Cells = BTreeSet<(i32, i32)>;

pub(crate) fn change(r: &mut Rules, grounds: &BTreeMap<(u8, String), Ground>, hash: &mut u64) {
    for ((tribe, of), g) in grounds {
        let id = r.data.names.g(of);
        let Some(b) = r.data.buildings.get_mut(usize::from(*tribe)).and_then(|t| t.get_mut(&id)) else {
            continue;
        };
        apply(b, g);
        fnv(hash, of.as_bytes());
        fnv(hash, &[*tribe]);
        let mut number = |n: i32| fnv(hash, &n.to_le_bytes());
        for (part, cells) in &g.cells {
            number(*part as i32);
            cells.iter().for_each(|(x, y)| [*x, *y].into_iter().for_each(&mut number));
        }
        for (what, at) in [(100, g.door), (101, g.flag)] {
            at.into_iter().for_each(|(x, y)| [what, x, y].into_iter().for_each(&mut number));
        }
        for (x, y, d) in g.builders.iter().flatten() {
            [102, *x, *y, *d].into_iter().for_each(&mut number);
        }
    }
}

fn masks(b: &mut BuildingInfo) -> [(Part, &mut Mask); 7] {
    [
        (Part::Building, &mut b.footprint),
        (Part::Dig, &mut b.dig),
        (Part::Block, &mut b.block),
        (Part::Free, &mut b.repelling),
        (Part::Water, &mut b.water),
        (Part::WaterBlock, &mut b.water_block),
        (Part::WaterFree, &mut b.water_free),
    ]
}

fn apply(b: &mut BuildingInfo, g: &Ground) {
    let hot = b.hotspot;
    let mut plan: Vec<Cells> = Vec::new();
    for (part, mask) in masks(b) {
        let mut cells: Cells = mask.cells(hot).collect();
        for c in g.cells.get(&part).into_iter().flatten() {
            // (there or not: the other way round)
            if !cells.remove(c) {
                cells.insert(*c);
            }
        }
        plan.push(cells);
    }
    // the picture of the plan begins where its first cell is, or before
    let first = |of: fn(&(i32, i32)) -> i32| plan.iter().flatten().map(of).min().unwrap_or(0);
    let hot = (hot.0.max(-first(|c| c.0)), hot.1.max(-first(|c| c.1)));
    for ((_, mask), cells) in masks(b).into_iter().zip(&plan) {
        let rows = cells.iter().map(|c| (c.1 + hot.1) as usize + 1).max().unwrap_or(0).max(mask.0.len());
        *mask = Mask(vec![0; rows]);
        for (x, y) in cells {
            let (x, y) = (x + hot.0, y + hot.1);
            debug_assert!((0..32).contains(&x), "a plan is at most 32 cells wide");
            mask.0[y as usize] |= 0x8000_0000u32.checked_shr(x as u32).unwrap_or(0);
        }
    }
    b.hotspot = hot;
    b.door = g.door.unwrap_or(b.door);
    b.flag = g.flag.unwrap_or(b.flag);
    if let Some(spots) = &g.builders {
        b.builders.clone_from(spots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_with_more_and_fewer_cells() {
        let mask = |rows: &[u32]| Mask(rows.iter().map(|r| r << 24).collect());
        let mut b = BuildingInfo {
            hotspot: (1, 1),
            footprint: mask(&[0b1110_0000, 0b1110_0000]),
            block: mask(&[0b0100_0000]),
            door: (0, 1),
            builders: vec![(1, 1, 4)],
            ..Default::default()
        };
        let before = (b.footprint.cells(b.hotspot).collect::<Cells>(), b.dig.cells(b.hotspot).count());
        let cells = BTreeMap::from([(Part::Building, vec![(-1, -1), (-3, 2)]), (Part::Block, vec![(0, -1), (0, 0)])]);
        apply(&mut b, &Ground { cells, builders: Some(vec![(2, 2, 5)]), ..Ground::default() });
        let mut wanted = before.0;
        assert!(wanted.remove(&(-1, -1)) && wanted.insert((-3, 2)));
        assert_eq!(b.footprint.cells(b.hotspot).collect::<Cells>(), wanted);
        assert_eq!(b.block.cells(b.hotspot).collect::<Vec<_>>(), [(0, 0)]);
        assert_eq!((b.dig.cells(b.hotspot).count(), b.hotspot), (before.1, (3, 1)));
        assert_eq!((b.door, b.flag, b.builders), ((0, 1), (0, 0), vec![(2, 2, 5)]));
    }
}
