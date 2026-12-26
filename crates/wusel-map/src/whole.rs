// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing the map as a whole: size, position, turning, mirroring.
//!
//! These make a new document; [`Editor::replace`] puts it in the place of the
//! old one as one undo step.

use crate::doc::{Document, Game, Layer, Resource, blocked, check_size};
use crate::edit::Editor;
use crate::grid::{Grid, Hex, Symmetry, Transform, hex};
use crate::sites::Rules;
use crate::terrain::{DEEP, Kind, Table, kinds, layer_of};
use crate::{Error, Result, heights, light, memory, rings, s2, tidy};

/// Layers whose values belong to the place, not to its surroundings.
const MOVED: [Layer; 13] = [
    Layer::Height, Layer::Object, Layer::Resource, Layer::Owner, Layer::Blocked, Layer::Dark, Layer::Animal,
    Layer::Harbour, Layer::Road, Layer::Marks, Layer::Unknown1, Layer::Unknown2, Layer::Unknown3,
];

/// Turns or mirrors the whole map: [`Symmetry::HalfTurn`], and the mirrors a
/// grid has. Others give an error.
pub fn transform(doc: &Document, how: Symmetry) -> Result<Document> {
    let grid = doc.grid();
    let images = grid.symmetry(how).map_err(|e| Error::Invalid(e.to_string()))?;
    let &[_, t] = images.transforms.as_slice() else {
        return Err(Error::Invalid("this does not turn or mirror the map".into()));
    };
    let mut out = moved(doc, grid, |p| Some(t.apply(p)), &t);
    refresh(&mut out);
    Ok(out)
}

/// Moves everything by so many steps ([`crate::grid::DIRS`]). A map without an
/// edge only gets another first column and row. On others what leaves the map
/// is lost and deep water comes in.
pub fn shift(doc: &Document, by: Hex) -> Document {
    let mut out = moved(doc, doc.grid(), |p| Some(p + by), &Transform::NONE);
    refresh(&mut out);
    out
}

/// Gives the map another size. `by`: where its old first point comes to lie.
/// `fill`: terrain of new land (Settlers II and Widelands; the others get deep
/// water). What does not fit is cut off. An error if this machine has too little memory for it.
pub fn resize(doc: &Document, w: u16, h: u16, by: Hex, fill: u16) -> Result<Document> {
    check_size(doc.ground(), w, h)?;
    memory::check_new(doc.ground(), (w, h))?;
    if doc.grid().rows == crate::grid::Rows::Shifted && by.b % 2 != 0 {
        return Err(Error::Invalid("this map can only be moved by an even number of rows".into()));
    }
    let new = Grid::new(doc.ground(), w, h);
    // the picture must not come in again on the other side
    let inside = |p: Hex| {
        let (x, y) = column_row(&new, p);
        (x >= 0 && y >= 0 && x < new.w && y < new.h).then_some(p)
    };
    let mut start = doc.clone();
    start.w = w;
    start.h = h;
    let mut out = moved_to(&start, doc, new, |p| inside(p + by), &Transform::NONE, fill);
    refresh(&mut out);
    Ok(out)
}

fn column_row(grid: &Grid, p: Hex) -> (i32, i32) {
    match grid.rows {
        crate::grid::Rows::Slanted => (p.a, p.b),
        crate::grid::Rows::Shifted => (p.a - ((p.b + 1) >> 1), p.b),
    }
}

/// The size nearest to `size` that can be divided into so many equal parts
/// ([`Symmetry::Repeat`]), rather a larger one. `None`: there is none.
pub fn dividing_size(ground: Game, (w, h): (u16, u16), across: u16, down: u16) -> Option<(u16, u16)> {
    let near = |n: u16, fits: &dyn Fn(u16) -> bool| {
        (0..=i32::from(crate::doc::MAX_SIDE)).flat_map(|d| [i32::from(n) + d, i32::from(n) - d]).filter_map(|n| u16::try_from(n).ok()).find(|n| fits(*n))
    };
    let fits = |w: u16, h: u16| check_size(ground, w, h).is_ok() && Grid::new(ground, w, h).divides(across.into(), down.into());
    // (each side for itself: the other one is given something that surely fits)
    let high = |h: u16| fits(across.saturating_mul(crate::doc::MIN_SIDE), h);
    let h = near(h, &high)?;
    Some((near(w, &|w| fits(w, h))?, h))
}

/// Copies one part of the map to all others, so that it becomes exactly
/// symmetric. Of all images of a point the first one counts, so the upper
/// left part stays as it is.
pub fn make_symmetric(doc: &Document, how: Symmetry) -> Result<Document> {
    let grid = doc.grid();
    let images = grid.symmetry(how).map_err(|e| Error::Invalid(e.to_string()))?;
    let mut out = doc.clone();
    for i in 0..grid.len() {
        let first = images.of(&grid, i).into_iter().map(|p| p.0).min().unwrap_or(i);
        for l in MOVED {
            // a building would need its settlers and its place in the list
            let keep = if l == Layer::Blocked { !(blocked::BUILDING | blocked::SLOW) } else { u16::MAX };
            out.put(l, i, doc.get(l, first) & keep);
        }
        if doc.ground().has_triangles() {
            for second in [false, true] {
                let all = images.of_triangle(&grid, i, second);
                let (j, s) = all.into_iter().min().unwrap_or((i, second));
                out.put(layer_of(second), i, doc.get(layer_of(s), j));
            }
        } else {
            out.put(Layer::Ground, i, doc.get(Layer::Ground, first));
        }
    }
    if let Some(table) = Table::of(doc.ground()) {
        for (i, t) in rings::repair_evenly(&grid, table, &out.full_layer(Layer::Ground)) {
            out.put(Layer::Ground, i, t);
        }
    }
    level_out(&mut out);
    refresh(&mut out);
    // things and starts of the first part, given to the others
    let mut e = Editor::new(out);
    e.set_symmetry(how).map_err(|e| Error::Invalid(e.to_string()))?;
    let things = std::mem::take(&mut e.doc_mut().things);
    let parts = images.parts();
    for t in things {
        let Some(i) = grid.index(t.x, t.y) else { continue };
        if images.of(&grid, i).iter().all(|p| p.0 >= i) {
            let name = e.doc().names().get(t.name).to_owned();
            // its owner becomes the first of a group, the others follow
            let owner = t.owner.checked_sub(1).map_or(0, |p| (usize::from(p) / parts * parts + 1) as u8);
            e.place_thing(&name, crate::doc::Thing { owner, ..t })?;
        }
    }
    let starts: Vec<usize> = e.starts();
    e.doc_mut().info.players.iter_mut().for_each(|p| p.start = None);
    let mut group = 0;
    for i in starts {
        let all = images.of(&grid, i);
        if all.len() == parts && all.iter().all(|p| p.0 >= i) && group + parts <= crate::doc::MAX_PLAYERS {
            e.place_start(group, i)?;
            group += parts;
        }
    }
    let mut out = e.into_doc();
    refresh(&mut out);
    Ok(out)
}

/// Lowers whatever is too steep.
pub fn level_out(doc: &mut Document) {
    let grid = doc.grid();
    for i in 0..grid.len() {
        if heights::is_pinned(doc, i) {
            doc.put(Layer::Height, i, 0);
        }
    }
    let all: Vec<(usize, i32)> = (0..grid.len()).map(|i| (i, doc.get(Layer::Height, i) as i32)).collect();
    for (i, h) in heights::settle(doc, &grid, &all) {
        doc.put(Layer::Height, i, h);
    }
}

fn moved(doc: &Document, grid: Grid, to: impl Fn(Hex) -> Option<Hex>, turn: &Transform) -> Document {
    moved_to(doc, doc, grid, to, turn, plain(doc))
}

/// The ground of an empty map.
fn plain(doc: &Document) -> u16 {
    match doc.ground() {
        Game::S1 => crate::s1::MEADOW,
        Game::Widelands => crate::wl::meadow(doc.landscape()),
        _ => 8,
    }
}

/// `new` gives the size of the result; `to` says where a place comes to lie.
fn moved_to(
    new: &Document,
    doc: &Document,
    grid: Grid,
    to: impl Fn(Hex) -> Option<Hex>,
    turn: &Transform,
    fill: u16,
) -> Document {
    let old = doc.grid();
    let mut out = Document::blank(doc.ground(), doc.landscape(), new.w, new.h);
    out.terrains = doc.terrains.clone();
    out.names = doc.names.clone();
    out.info = doc.info.clone();
    out.original = doc.original.clone();
    out.unknown = doc.unknown.clone();
    let target = |i: usize| grid.at(to(old.hex(i))?);
    let cells = grid.len();
    let mut layers: Vec<Vec<u16>> = vec![Vec::new(); Layer::COUNT];
    for l in MOVED {
        if doc.layer(l).iter().any(|&v| v != 0) {
            layers[l as usize] = vec![0; cells];
        }
    }
    // (a number the map does not have would be no ground at all)
    let fill = if doc.terrain_kind(fill).is_some() { fill } else { plain(doc) };
    let ground = if doc.ground().has_rings() { DEEP } else { fill };
    layers[Layer::Ground as usize] = vec![ground; cells];
    if doc.ground().has_triangles() {
        layers[Layer::Ground2 as usize] = vec![ground; cells];
        // new land lies as high as an empty map
        layers[Layer::Height as usize] = vec![10; cells];
    }
    for i in 0..old.len() {
        if let Some(j) = target(i) {
            for l in MOVED {
                if !layers[l as usize].is_empty() {
                    layers[l as usize][j] = doc.get(l, i);
                }
            }
            if !doc.ground().has_triangles() {
                layers[Layer::Ground as usize][j] = doc.get(Layer::Ground, i);
            }
        }
        if doc.ground().has_triangles() {
            for second in [false, true] {
                let (_, s) = turn.triangle(old.hex(i), second);
                // the point that owns it after the move is its top corner
                let corners = Grid::corners(old.hex(i), second).map(&to);
                let top = corners.into_iter().flatten().min_by_key(|p| (p.b, p.a));
                if let Some(j) = top.filter(|_| corners.iter().all(Option::is_some)).and_then(|p| grid.at(p)) {
                    layers[layer_of(s) as usize][j] = doc.get(layer_of(second), i);
                }
            }
        }
    }
    for (l, values) in Layer::ALL.into_iter().zip(layers) {
        out.set_layer(l, values);
    }
    let moved = |x: u16, y: u16| Some(grid.xy(target(old.index(x, y)?)?));
    for t in &doc.things {
        if let Some((x, y)) = moved(t.x, t.y) {
            out.things.push(crate::doc::Thing { x, y, ..t.clone() });
        }
    }
    for p in &mut out.info.players {
        p.start = p.start.and_then(|(x, y)| moved(x, y));
    }
    out.info.places.retain_mut(|p| match moved(p.x, p.y) {
        Some((x, y)) => {
            (p.x, p.y) = (x, y);
            true
        }
        None => false,
    });
    if let Some(table) = Table::of(doc.ground()) {
        // new edges need deep water and its rings
        let fits = |i: usize| !grid.on_border(i) || out.get(Layer::Ground, i) == DEEP;
        if !(0..grid.len()).all(fits) {
            for (i, t) in rings::repair(&grid, table, &out.full_layer(Layer::Ground)) {
                out.put(Layer::Ground, i, t);
            }
        }
    }
    if new.w != doc.w || new.h != doc.h || !old.wraps {
        level_near_changes(&mut out);
    }
    out
}

/// Levels out only if something is too steep, so that a plain move changes
/// nothing.
fn level_near_changes(doc: &mut Document) {
    let water = (0..doc.cells()).any(|i| heights::is_pinned(doc, i) && doc.get(Layer::Height, i) != 0);
    if water || !heights::too_steep(doc).is_empty() {
        level_out(doc);
    }
}

/// Works out light, blocked ground, building sites and resources of the whole
/// map again. Resources and objects that do not fit their ground go.
pub fn refresh(doc: &mut Document) {
    let grid = doc.grid();
    let ground = kinds(doc);
    if doc.ground().has_rings() {
        let feet = tidy::footprints(doc);
        let objects = tidy::object_kinds(doc);
        let reach = tidy::reach(&feet);
        for i in 0..grid.len() {
            let kind: Option<Kind> = ground.get(doc.get(Layer::Ground, i) as usize).copied().flatten();
            let object = doc.get(Layer::Object, i) as usize;
            if object != 0 && kind.is_some_and(|k| !objects[object].fits(k)) && kind == Some(Kind::Water) {
                doc.put(Layer::Object, i, 0);
            }
            if let Some((r, _)) = Resource::read(doc.get(Layer::Resource, i)) {
                if !tidy::resource_fits(doc, &ground, i, r) {
                    doc.put(Layer::Resource, i, 0);
                }
            }
        }
        for i in 0..grid.len() {
            let old = doc.get(Layer::Blocked, i);
            let mut keep = old & !(blocked::WALK | blocked::NEAR_OBJECT);
            if old & blocked::BUILDING != 0 {
                keep |= old & blocked::WALK;
            }
            let v = keep | tidy::blocked_bits(doc, &grid, i, &ground, &feet, reach);
            doc.put(Layer::Blocked, i, v);
        }
    }
    if doc.ground() == Game::S1 {
        let all = (0..grid.len()).flat_map(|i| [(i, false), (i, true)]);
        for (i, second, shade) in crate::s1::shades(doc, &grid, all) {
            doc.put(layer_of(second), i, shade);
        }
    }
    if let (Game::S1 | Game::Widelands, Some(rules)) = (doc.ground(), Rules::of(doc, &grid)) {
        let unfit = |&i: &usize| doc.resource(i).is_some_and(|(kind, _)| !rules.resource_fits(i, kind));
        let unfit: Vec<usize> = (0..grid.len()).filter(unfit).collect();
        drop(rules);
        unfit.into_iter().for_each(|i| doc.put(Layer::Resource, i, 0));
    }
    if !light::depends_on(doc.ground()).is_empty() {
        for i in 0..grid.len() {
            let v = light::value(doc, &grid, i).unwrap_or(0);
            doc.put(Layer::Light, i, v);
        }
    }
    if doc.ground() == Game::S2 {
        let new: Vec<(u16, u16)> = {
            let rules = s2::Rules::new(doc, &grid);
            let resource = |i: usize| {
                if rules.is_unfit(i) { rules.resource(i) } else { doc.get(Layer::Resource, i) }
            };
            (0..grid.len()).map(|i| (resource(i), rules.site(i))).collect()
        };
        for (i, (resource, site)) in new.into_iter().enumerate() {
            doc.put(Layer::Resource, i, resource);
            if doc.get(Layer::Site, i) & 7 != site {
                doc.put(Layer::Site, i, site);
            }
        }
        // areas are counted when the map is written
        doc.set_layer(Layer::Area, Vec::new());
    }
}

/// The step that moves the middle of the map to `at`, for "shift so that this
/// point is in the middle".
pub fn to_middle(doc: &Document, at: usize) -> Hex {
    let grid = doc.grid();
    let middle = (grid.h / 2 * grid.w + grid.w / 2) as usize;
    let d = grid.way(at.min(grid.len() - 1), middle);
    // rows of shifted grids keep their kind, so that pictures of the map in
    // the editor do not jump by half a point
    if grid.rows == crate::grid::Rows::Shifted && d.b % 2 != 0 { d + hex(0, 1) } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::{Brush, Random};
    use crate::rings::Grow;
    use crate::tools::Tool;

    fn random_map(ground: Game, w: u16, h: u16) -> Document {
        let mut e = Editor::new(Document::new(ground, 0, w, h).unwrap());
        let mut random = Random::new(ground as u64 + 11);
        let terrains: &[u16] = if ground == Game::S2 { &[0, 1, 5, 8, 9, 11] } else { &[16, 32, 48, 64, 128, 3, 99] };
        for n in 0..60 {
            let at = random.below(e.grid().len() as u32) as usize;
            let mut tool = Tool::Raise(random.below(40) as i32 - 10);
            if n % 3 != 0 {
                let t = terrains[random.below(terrains.len() as u32) as usize];
                tool = Tool::Ground { mix: vec![(t, 1)], grow: Grow::Auto };
            }
            e.stroke(&tool, &Brush::round(random.below(9) as u16), at, at, n).unwrap();
        }
        let tree = format!("{}:tree{}", ground.prefix(), if ground == Game::S2 { "_1.0" } else { "01a" });
        let plant = Tool::Objects { mix: vec![(tree, 1)], spacing: 1, fitting: true, replace: false };
        let all: Vec<usize> = (0..e.grid().len()).collect();
        e.fill(&plant, &all, 10, 4).unwrap();
        e.place_start(0, (h as usize / 2) * w as usize + w as usize / 2).unwrap();
        e.into_doc()
    }

    /// Nothing is worked out differently from what the tools did step by step.
    #[test]
    fn tools_leave_everything_up_to_date() {
        for g in [Game::S2, Game::S3, Game::S4] {
            let d = random_map(g, 48, 48);
            let mut again = d.clone();
            refresh(&mut again);
            for l in Layer::ALL {
                let bad = (0..d.cells()).filter(|&i| d.get(l, i) != again.get(l, i)).count();
                assert_eq!(bad, 0, "{g:?} {l:?}");
            }
            if g == Game::S2 {
                let grid = d.grid();
                let rules = s2::Rules::new(&d, &grid);
                assert!((0..d.cells()).all(|i| rules.resource(i) == d.get(Layer::Resource, i)));
            }
        }
    }

    #[test]
    fn twice_mirrored_is_the_same() {
        use Symmetry::*;
        for (g, list) in [
            (Game::S2, &[HalfTurn, LeftRight, UpDown][..]),
            (Game::S4, &[HalfTurn, Diagonal, AntiDiagonal][..]),
            (Game::S3, &[HalfTurn, Diagonal][..]),
        ] {
            let d = random_map(g, 48, 48);
            for &s in list {
                let once = transform(&d, s).unwrap();
                assert!(once != d);
                assert!(once.grid().symmetry(s).is_ok());
                assert!(transform(&once, s).unwrap() == d, "{g:?} {s:?}");
            }
            assert!(transform(&d, Symmetry::None).is_err());
        }
    }

    #[test]
    fn shifting() {
        let d = random_map(Game::S2, 32, 48);
        for by in [hex(5, 0), hex(3, 7), hex(0, -4), hex(40, 60)] {
            let s = shift(&d, by);
            assert!(shift(&s, hex(0, 0) - by) == d);
            assert_ne!(s.info().players[0].start, d.info().players[0].start);
        }
        // what leaves a map with an edge is gone
        let d = random_map(Game::S4, 48, 48);
        let s = shift(&d, hex(20, 0));
        let table = Table::of(Game::S4).unwrap();
        assert!(rings::misfits(&s.grid(), table, s.layer(Layer::Ground)).is_empty());
        assert!(heights::too_steep(&s).is_empty());
        assert_eq!(shift(&d, hex(200, 0)).things().len(), 0);
    }

    #[test]
    fn resizing() {
        let d = random_map(Game::S2, 32, 48);
        let big = resize(&d, 64, 64, hex(4, 2), 5).unwrap();
        assert_eq!(big.size(), (64, 64));
        assert!(heights::too_steep(&big).is_empty());
        let back = resize(&big, 32, 48, hex(-4, -2), 5).unwrap();
        // only the seam, where the old map met itself, can differ
        let grid = d.grid();
        for i in (0..grid.len()).filter(|&i| (1..30).contains(&grid.xy(i).0) && grid.xy(i).1 < 46) {
            assert_eq!(back.get(Layer::Ground, i), d.get(Layer::Ground, i), "{:?}", grid.xy(i));
        }
        assert!(resize(&d, 32, 47, hex(0, 0), 5).is_err() && resize(&d, 32, 48, hex(0, 1), 5).is_err());

        let d = random_map(Game::S4, 48, 48);
        for (n, by) in [(64, 8), (32, -8), (32, -16)] {
            let r = resize(&d, n, n, hex(by, by), 0).unwrap();
            let table = Table::of(Game::S4).unwrap();
            assert!(rings::misfits(&r.grid(), table, r.layer(Layer::Ground)).is_empty());
            assert!(heights::too_steep(&r).is_empty());
            r.validate().unwrap();
        }
    }

    #[test]
    fn symmetric_maps() {
        use Symmetry::*;
        for (g, list) in [
            (Game::S2, &[LeftRightUpDown, Eight, RepeatBoth, HalfTurn][..]),
            (Game::S4, &[BothDiagonals, HalfTurn, Diagonal][..]),
        ] {
            let d = random_map(g, 48, 48);
            for &s in list {
                let m = make_symmetric(&d, s).unwrap();
                let grid = m.grid();
                let images = grid.symmetry(s).unwrap();
                for l in [Layer::Height, Layer::Object, Layer::Resource, Layer::Blocked] {
                    for i in 0..grid.len() {
                        for (j, _) in images.of(&grid, i) {
                            assert_eq!(m.get(l, i), m.get(l, j), "{g:?} {s:?} {l:?}");
                        }
                    }
                }
                assert!(heights::too_steep(&m).is_empty(), "{g:?} {s:?}");
                if let Some(table) = Table::of(g) {
                    assert!(rings::misfits(&grid, table, m.layer(Layer::Ground)).is_empty());
                }
            }
        }
    }
}
