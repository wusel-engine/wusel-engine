//! Pathfinding: coarse A* over tiles and fine A* over cells in a
//! 64×64 window.

use crate::grid::{DIRS, Pos, hex_dist};
use crate::tiling::{
    CLASS_CATAPULT, CLASS_LANDING, CLASS_SLOW, CLASS_WATER, FIRST_REAL, Tile, Tiling,
};
use crate::world::World;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How a walker may move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkerKind {
    /// Soldiers, free settlers: any non-blocked land.
    Normal,
    /// Carriers and building workers: own territory, same eco-sector; prefer roads.
    Worker { owner: u8 },
    /// Like the first, and the wall of peace does not stop them (`wall.rs`).
    Crossing,
}

/// Fine-path steps kept per plan.
pub const FINE_STEPS: usize = 16;
/// Coarse waypoints kept per plan.
pub const COARSE_WAYPOINTS: usize = 16;

const W: i32 = 64;

/// What the searches of a thread note down. It is kept from one search to the next: to fill new
/// lists takes longer than most searches, above all on large maps.
#[derive(Default)]
struct Notes {
    /// The number of the search. Whatever has another one is of an earlier search.
    search: u32,
    cells: Vec<Cell>,
    near: Heap,
    tiles: Vec<Reached>,
    far: BinaryHeap<Reverse<(u32, u64, u32)>>,
}

/// A cell of the window that a search has reached.
#[derive(Clone, Copy, Default)]
struct Cell {
    search: u32,
    cost: u32,
    dir: u8,
    closed: bool,
}

/// A tile that a search has reached.
#[derive(Clone, Copy, Default)]
struct Reached {
    search: u32,
    cost: u32,
    parent: u32,
}

thread_local! {
    static NOTES: RefCell<Notes> = RefCell::default();
}

impl Notes {
    fn with<R>(search: impl FnOnce(&mut Notes) -> R) -> R {
        NOTES.with_borrow_mut(|n| {
            n.search = n.search.wrapping_add(1);
            if n.search == 0 {
                *n = Notes { search: 1, ..Notes::default() };
            }
            search(n)
        })
    }
}

/// 1-based binary min-heap with the original's sift rules.
#[derive(Default)]
struct Heap {
    keys: Vec<u64>,
    cells: Vec<u16>,
}

impl Heap {
    fn clear(&mut self) {
        self.keys.clear();
        self.cells.clear();
        self.keys.push(0);
        self.cells.push(0);
    }

    fn len(&self) -> usize {
        self.keys.len() - 1
    }

    fn push(&mut self, key: u64, cell: u16) {
        self.keys.push(key);
        self.cells.push(cell);
        let mut i = self.len();
        while i > 1 && self.keys[i / 2] > self.keys[i] {
            self.keys.swap(i, i / 2);
            self.cells.swap(i, i / 2);
            i /= 2;
        }
    }

    fn sift_down(&mut self, mut i: usize) {
        let n = self.len();
        loop {
            let l = 2 * i;
            if l > n {
                break;
            }
            let mut c = l;
            if l < n && self.keys[l + 1] < self.keys[l] {
                c = l + 1;
            }
            if self.keys[i] > self.keys[c] {
                self.keys.swap(i, c);
                self.cells.swap(i, c);
                i = c;
            } else {
                break;
            }
        }
    }

    fn pop(&mut self) -> Option<u16> {
        if self.len() == 0 {
            return None;
        }
        let top = self.cells[1];
        let lk = self.keys.pop().unwrap();
        let lc = self.cells.pop().unwrap();
        if self.len() > 0 {
            self.keys[1] = lk;
            self.cells[1] = lc;
            self.sift_down(1);
        }
        Some(top)
    }

    fn remove(&mut self, cell: u16) {
        if let Some(i) = (1..self.keys.len()).rev().find(|&i| self.cells[i] == cell) {
            let lk = self.keys.pop().unwrap();
            let lc = self.cells.pop().unwrap();
            if i < self.keys.len() {
                self.keys[i] = lk;
                self.cells[i] = lc;
                self.sift_down(i);
            }
        }
    }
}

/// Cost lookup for cells occupied by settlers: displacement value D (0, 5, 10).
pub trait Occupancy {
    fn displacement(&self, p: Pos) -> Option<u8>;
}

impl<F: Fn(Pos) -> Option<u8>> Occupancy for F {
    fn displacement(&self, p: Pos) -> Option<u8> {
        self(p)
    }
}

/// Fine A* from `start` to `target`. Returns the first ≤16 directions, or
/// None if no path exists inside the window.
/// Opt-in path search statistics (profiling only; no effect on the game):
/// [fine ns, fine calls, fine misses, coarse ns, coarse calls, coarse misses].
pub static STATS: [std::sync::atomic::AtomicU64; 6] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 6];
pub static STATS_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// Profiling: label of the entity being updated (activity name).
    pub static LABEL: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}
/// Profiling: fine-path (ns, misses) per label.
pub static BY_LABEL: std::sync::Mutex<std::collections::BTreeMap<String, (u64, u64)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn stat<R>(base: usize, f: impl FnOnce() -> Option<R>) -> Option<R> {
    use std::sync::atomic::Ordering::Relaxed;
    if !STATS_ON.load(Relaxed) {
        return f();
    }
    let t = std::time::Instant::now();
    let r = f();
    STATS[base].fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    STATS[base + 1].fetch_add(1, Relaxed);
    if r.is_none() {
        STATS[base + 2].fetch_add(1, Relaxed);
    }
    if base == 0 {
        let l = LABEL.with(|l| l.borrow().clone());
        let mut m = BY_LABEL.lock().unwrap();
        let e = m.entry(l).or_default();
        e.0 += t.elapsed().as_nanos() as u64;
        e.1 += r.is_none() as u64;
    }
    r
}

pub fn fine_path(
    w: &World,
    t: &Tiling,
    kind: WalkerKind,
    occ: &dyn Occupancy,
    start: Pos,
    target: Pos,
) -> Option<Vec<u8>> {
    stat(0, || Notes::with(|n| fine_path_inner(n, w, t, kind, occ, start, target)))
}

fn fine_path_inner(
    notes: &mut Notes,
    w: &World,
    t: &Tiling,
    kind: WalkerKind,
    occ: &dyn Occupancy,
    start: Pos,
    target: Pos,
) -> Option<Vec<u8>> {
    let (dx, dy) = (target.x - start.x, target.y - start.y);
    if dx.abs() >= W || dy.abs() >= W {
        return None;
    }
    if start == target {
        return Some(Vec::new());
    }
    let ox = (start.x.min(target.x) + dx.abs() / 2 - 32).max(0);
    let oy = (start.y.min(target.y) + dy.abs() / 2 - 32).max(0);
    let local = |p: Pos| -> Option<u16> {
        let (rx, ry) = (p.x - ox, p.y - oy);
        (rx >= 0 && ry >= 0 && rx < W && ry < W).then_some((ry * 128 + rx) as u16)
    };
    let at = |c: u16| Pos::new(ox + (c as i32 & 127), oy + (c as i32 >> 7));
    let start_eco = t.eco(w, start);
    let passable = |p: Pos| -> bool {
        if !w.inside(p) {
            return false;
        }
        match kind {
            WalkerKind::Normal => !w.blocked(p) && !w.walled_off(start, p),
            WalkerKind::Crossing => !w.blocked(p),
            WalkerKind::Worker { .. } => {
                let id = t.tile_of[w.idx(p)];
                id >= FIRST_REAL && t.tiles[id as usize].eco == start_eco && start_eco != 0
            }
        }
    };
    let move_cost = |p: Pos, k: u32| -> u32 {
        let m = w.move_class(p) as u32;
        let mut c = match kind {
            WalkerKind::Normal | WalkerKind::Crossing => 4 * (m | 2) + 8,
            WalkerKind::Worker { .. } => 4 * m + 8,
        };
        if k < 7 {
            if let Some(d) = occ.displacement(p) {
                c += ((1u32 << d) >> (k / 2)).min(256);
            }
        }
        c
    };
    const TURN: [u32; 6] = [0, 1, 2, 3, 3, 2];
    let Notes { search, cells, near: heap, .. } = notes;
    let search = *search;
    cells.resize(128 * W as usize, Cell::default());
    heap.clear();
    let key = |f: u32, c: u16| ((f as u64) << 8) + (c as u64 >> 8);
    let s = local(start)?;
    cells[s as usize] = Cell { search, cost: 0, dir: 8, closed: false };
    heap.push(key(128 * hex_dist(dx, dy) as u32, s), s);
    while let Some(c) = heap.pop() {
        let from = &mut cells[c as usize];
        if from.closed {
            continue;
        }
        from.closed = true;
        let (gc, p) = (from.cost, from.dir);
        let cp = at(c);
        let k = gc & 7;
        let dirs = if p == 8 { [0, 1, 2, 3, 4, 5] } else { [(p + 5) % 6, p, (p + 1) % 6, 0, 0, 0] };
        for &d in &dirs[..if p == 8 { 6 } else { 3 }] {
            let n = cp.offset(DIRS[d as usize].0, DIRS[d as usize].1);
            let Some(nl) = local(n) else { continue };
            if n == target {
                cells[nl as usize].dir = d;
                return Some(trace(cells, nl, s, &at, local));
            }
            if !passable(n) {
                continue;
            }
            let turn = if p == 8 {
                0
            } else {
                TURN[((d + 6 - p) % 6) as usize]
            };
            let ng = gc + 8 * (turn + move_cost(n, k)) + if k < 7 { 1 } else { 0 };
            let to = &mut cells[nl as usize];
            if to.search == search {
                if ng >= to.cost {
                    continue;
                }
                if !to.closed {
                    heap.remove(nl);
                }
            }
            *to = Cell { search, cost: ng, dir: d, closed: false };
            heap.push(key(ng + 128 * n.dist(target) as u32, nl), nl);
        }
    }
    None
}

fn trace(
    cells: &[Cell],
    target: u16,
    start: u16,
    at: &dyn Fn(u16) -> Pos,
    local: impl Fn(Pos) -> Option<u16>,
) -> Vec<u8> {
    let mut steps = Vec::new();
    let mut c = target;
    while c != start {
        let d = cells[c as usize].dir;
        steps.push(d);
        let p = at(c);
        let (dx, dy) = DIRS[d as usize];
        c = local(p.offset(-dx, -dy)).expect("trace stays in window");
    }
    steps.reverse();
    steps.truncate(FINE_STEPS);
    steps
}

/// Coarse A* over tiles. Returns tile-centre waypoints (goal last), the
/// ≤16 nearest to the start. `nearest`: if unreachable, go to the tile with
/// the smallest heuristic (< 80) instead (its centre becomes the last waypoint).
pub fn coarse_path(
    w: &World,
    t: &Tiling,
    kind: WalkerKind,
    start: Pos,
    goal: Pos,
    nearest: bool,
) -> Option<Vec<Pos>> {
    stat(3, || Notes::with(|n| coarse_path_inner(n, w, t, kind, start, goal, nearest)))
}

fn coarse_path_inner(
    notes: &mut Notes,
    w: &World,
    t: &Tiling,
    kind: WalkerKind,
    start: Pos,
    goal: Pos,
    nearest: bool,
) -> Option<Vec<Pos>> {
    let st = t.tile_of[w.idx(start)];
    let gt = t.tile_of[w.idx(goal)];
    if st < FIRST_REAL {
        return None;
    }
    if st == gt {
        return Some(vec![goal]);
    }
    const CLOSED: u32 = CLASS_WATER | CLASS_LANDING | CLASS_CATAPULT;
    // (nor does anybody get over the wall of peace; whoever stands on it gets off)
    let from = &t.tiles[st as usize];
    let any_side = kind == WalkerKind::Crossing || w.side.get(w.idx(start)) == Some(&0);
    // workers stay on their own land: a way across somebody else's, or nobody's, ends at the border
    let open = |t: &Tile| {
        t.alive && t.ty & CLOSED == 0 && !matches!(kind, WalkerKind::Worker { owner } if t.owner() != owner) && (any_side || t.same_side(from))
    };
    let Notes { search, tiles: reached, far: heap, .. } = notes;
    let search = *search;
    if reached.len() < t.tiles.len() {
        reached.resize(t.tiles.len(), Reached::default());
    }
    heap.clear();
    let mut order = 0u64;
    reached[st as usize] = Reached { search, cost: 0, parent: u32::MAX };
    heap.push(Reverse((
        goal.dist(t.tiles[st as usize].center) as u32,
        order,
        st,
    )));
    let mut best = (u32::MAX, st);
    while let Some(Reverse((_, _, a))) = heap.pop() {
        let ta = &t.tiles[a as usize];
        for &b in &ta.links {
            let tb = &t.tiles[b as usize];
            if !open(tb) {
                continue;
            }
            let mut c = ta.center.dist(tb.center) as u32;
            if tb.ty & CLASS_SLOW != 0 {
                c *= 2;
            }
            let ng = reached[a as usize].cost + c.max(1);
            if b == gt {
                reached[b as usize].parent = a;
                return Some(waypoints(t, reached, st, b, goal));
            }
            let to = &mut reached[b as usize];
            if to.search != search || ng < to.cost {
                *to = Reached { search, cost: ng, parent: a };
                let h = tb.center.dist(goal) as u32;
                if h < best.0 {
                    best = (h, b);
                }
                order += 1;
                heap.push(Reverse((ng + h, order, b)));
            }
        }
    }
    if nearest && best.0 < 80 && best.1 != st {
        let c = t.tiles[best.1 as usize].center;
        return Some(waypoints(t, reached, st, best.1, c));
    }
    None
}

fn waypoints(t: &Tiling, reached: &[Reached], start: u32, end: u32, goal: Pos) -> Vec<Pos> {
    let mut chain = vec![goal];
    let mut c = reached[end as usize].parent;
    while c != start && c != u32::MAX {
        chain.push(t.tiles[c as usize].center);
        c = reached[c as usize].parent;
    }
    chain.reverse();
    chain.truncate(COARSE_WAYPOINTS);
    chain
}
