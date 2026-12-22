// SPDX-License-Identifier: GPL-3.0-or-later

//! Counts what is on a map, to compare generated maps with others.

use std::collections::BTreeMap;
use wusel_map::doc::{Document, Layer, Resource};
use wusel_map::heights;
use wusel_map::land::Lands;
use wusel_map::names::{ObjectKind, object_kind};
use wusel_map::terrain::{Kind, kinds};

/// Shares in thousandths, everything by name.
pub fn measure(doc: &Document) -> BTreeMap<&'static str, i64> {
    let grid = doc.grid();
    let n = grid.len();
    let mut out = BTreeMap::new();
    let main: Vec<Option<Kind>> = if doc.ground().has_triangles() {
        // the kind most of the six triangles have
        (0..n)
            .map(|i| {
                let all: Vec<Kind> = doc.around_point(i).flatten().collect();
                all.iter().copied().max_by_key(|k| (all.iter().filter(|o| *o == k).count(), std::cmp::Reverse(*k)))
            })
            .collect()
    } else {
        let table = kinds(doc);
        (0..n).map(|i| table.get(doc.get(Layer::Ground, i) as usize).copied().flatten()).collect()
    };
    let is = |i: usize, k: Kind| main[i] == Some(k);
    let count = |f: &dyn Fn(usize) -> bool| (0..n).filter(|&i| f(i)).count() as i64;
    let water = count(&|i| is(i, Kind::Water));
    let land = n as i64 - water;
    let per = |a: i64, b: i64| if b == 0 { 0 } else { a * 1000 / b };
    let hill = |i: usize| matches!(main[i], Some(Kind::Rock | Kind::Mountain | Kind::Snow | Kind::Lava));
    let green = |i: usize| matches!(main[i], Some(Kind::Grass | Kind::DryGrass | Kind::Path));
    let hills = count(&hill);
    let grass = count(&green);
    out.insert("size", grid.w as i64);
    out.insert("players", doc.info().players.iter().filter(|p| p.start.is_some()).count() as i64);
    out.insert("water", per(water, n as i64));
    out.insert("mountain", per(hills, land));
    out.insert("snow_of_mountain", per(count(&|i| is(i, Kind::Snow)), hills));
    out.insert("desert", per(count(&|i| is(i, Kind::Desert)), land));
    out.insert("swamp", per(count(&|i| is(i, Kind::Swamp)), land));
    out.insert("mud", per(count(&|i| is(i, Kind::Mud)), land));
    out.insert("dry", per(count(&|i| is(i, Kind::DryGrass)), land));
    out.insert("river", per(count(&|i| is(i, Kind::River)), land));
    out.insert("beach", per(count(&|i| is(i, Kind::Beach)), land));
    out.insert("dark", per(doc.layer(Layer::Dark).iter().filter(|&&v| v != 0).count() as i64, land));

    let names: Vec<ObjectKind> =
        std::iter::once(ObjectKind::Other).chain(doc.names().iter().map(|(_, n)| object_kind(n))).collect();
    let object = |i: usize| names.get(doc.get(Layer::Object, i) as usize).copied().filter(|_| doc.get(Layer::Object, i) != 0);
    out.insert("trees", per(count(&|i| object(i) == Some(ObjectKind::Tree)), grass));
    out.insert("stones", per(count(&|i| object(i) == Some(ObjectKind::Stone)), grass) );
    out.insert("stones_count", count(&|i| object(i) == Some(ObjectKind::Stone)));
    let deco = |i: usize| object(i).is_some_and(|k| !matches!(k, ObjectKind::Tree | ObjectKind::Stone));
    out.insert("deco", per(count(&|i| deco(i) && !is(i, Kind::Water)), land));
    // of all trees those with at least two others at most two steps away
    let tree: Vec<bool> = (0..n).map(|i| object(i) == Some(ObjectKind::Tree)).collect();
    let near = |i: usize| grid.around(i, 2).into_iter().filter(|&j| tree[j]).count();
    let trees = count(&|i| tree[i]);
    out.insert("trees_near", (0..n).filter(|&i| tree[i]).map(|i| near(i) as i64 - 1).sum::<i64>() * 100 / trees.max(1));
    out.insert("trees_alone", per(count(&|i| tree[i] && near(i) == 1), trees));

    let rock = |i: usize| is(i, Kind::Mountain);
    let ore = |i: usize| doc.resource(i).filter(|r| r.1 > 0 && r.0.is_ore() && rock(i));
    let ores = count(&|i| ore(i).is_some());
    out.insert("ore_cover", per(ores, count(&rock)));
    for (name, kind) in [
        ("ore_coal", Resource::Coal), ("ore_iron", Resource::Iron), ("ore_gold", Resource::Gold),
        ("ore_stone", Resource::Stone), ("ore_sulfur", Resource::Sulfur), ("ore_gems", Resource::Gems),
    ] {
        out.insert(name, per(count(&|i| ore(i).is_some_and(|r| r.0 == kind)), ores));
    }
    out.insert("ore_amount", (0..n).filter_map(ore).map(|r| r.1 as i64).sum::<i64>() * 100 / ores.max(1));
    let fish = |i: usize| doc.resource(i).filter(|r| r.0 == Resource::Fish && r.1 > 0);
    let fishes = count(&|i| fish(i).is_some());
    out.insert("fish_of_water", per(fishes, water));
    out.insert("fish_amount", (0..n).filter_map(fish).map(|r| r.1 as i64).sum::<i64>() * 100 / fishes.max(1));
    out.insert("animals", per(doc.layer(Layer::Animal).iter().filter(|&&v| v != 0).count() as i64, land));
    out.insert("harbours", doc.layer(Layer::Harbour).iter().filter(|&&v| v != 0).count() as i64);

    let h = |i: usize| doc.get(Layer::Height, i) as i64;
    let part = |f: &dyn Fn(usize) -> bool, p: usize| {
        let mut all: Vec<i64> = (0..n).filter(|&i| f(i)).map(h).collect();
        all.sort_unstable();
        all.get((all.len().max(1) - 1) * p / 100).copied().unwrap_or(0)
    };
    out.insert("height_grass_10", part(&green, 10));
    out.insert("height_grass_50", part(&green, 50));
    out.insert("height_grass_90", part(&green, 90));
    out.insert("height_mountain_50", part(&hill, 50));
    out.insert("height_mountain_90", part(&hill, 90));
    out.insert("height_top", part(&|_| true, 100));
    out.insert("height_water", part(&|i| is(i, Kind::Water), 50));
    let slope = |f: &dyn Fn(usize) -> bool| {
        let (mut sum, mut c) = (0, 0);
        for i in (0..n).filter(|&i| f(i)) {
            for j in grid.neighbours(i) {
                sum += (h(i) - h(j)).abs();
                c += 1;
            }
        }
        sum * 100 / c.max(1)
    };
    out.insert("slope_grass", slope(&green));
    out.insert("slope_mountain", slope(&hill));
    // how uneven: the mean difference in height over some steps to the right
    for (name, by) in [("uneven_grass_1", 1), ("uneven_grass_4", 4), ("uneven_grass_16", 16)] {
        let pairs = (0..n).filter_map(|i| grid.at(grid.hex(i) + wusel_map::grid::hex(by, 0)).map(|j| (i, j)));
        let (sum, c) = pairs.filter(|&(i, j)| green(i) && green(j)).fold((0, 0), |s, (i, j)| (s.0 + (h(i) - h(j)).abs(), s.1 + 1));
        out.insert(name, sum * 100 / c.max(1));
    }
    out.insert("steepest", heights::limits(doc.ground()).slope as i64);

    let lands = Lands::of(doc);
    out.insert("lands", lands.sizes.iter().filter(|&&s| s >= 100).count() as i64);
    out.insert("largest_land", per(lands.sizes.first().copied().unwrap_or(0) as i64, land));
    let starts: Vec<usize> = doc.info().players.iter().filter_map(|p| p.start).filter_map(|(x, y)| grid.index(x, y)).collect();
    let nearest = |a: usize| starts.iter().filter(|&&b| b != a).map(|&b| grid.distance(a, b) as i64).min();
    let all: Vec<i64> = starts.iter().filter_map(|&a| nearest(a)).collect();
    out.insert("rival", all.iter().min().copied().unwrap_or(0));
    out
}

/// Names of objects and how often they stand on each kind of ground.
pub fn objects(doc: &Document) -> BTreeMap<(String, String), usize> {
    let table = kinds(doc);
    let mut out = BTreeMap::new();
    for i in 0..doc.cells() {
        let name = doc.object(i);
        if name.is_empty() {
            continue;
        }
        let kind = table.get(doc.get(Layer::Ground, i) as usize).copied().flatten();
        *out.entry((name.to_owned(), format!("{kind:?}"))).or_default() += 1;
    }
    out
}
