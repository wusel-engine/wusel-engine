//! Pathfinding: coarse A* over tiles and fine A* over cells in a
//! 64×64 window.

use crate::grid::{DIRS, Pos, hex_dist};
use crate::tiling::{
    CLASS_CATAPULT, CLASS_LAND, CLASS_LANDING, CLASS_SLOW, CLASS_WATER, FIRST_REAL, Tiling,
};
use crate::world::World;
use std::collections::BinaryHeap;

/// How a walker may move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkerKind {
    /// Soldiers, free settlers: any non-blocked land.
    Normal,
    /// Carriers and building workers: own territory, same eco-sector; prefer roads.
    Worker { owner: u8 },
}

/// Fine-path steps kept per plan.
pub const FINE_STEPS: usize = 16;
/// Coarse waypoints kept per plan.
pub const COARSE_WAYPOINTS: usize = 16;

const W: i32 = 64;

/// 1-based binary min-heap with the original's sift rules.
struct Heap {
    keys: Vec<u64>,
    cells: Vec<u16>,
}

impl Heap {
    fn new() -> Self {
        Self {
            keys: vec![0],
            cells: vec![0],
        }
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
    stat(0, || fine_path_inner(w, t, kind, occ, start, target))
}

fn fine_path_inner(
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
            WalkerKind::Normal => !w.blocked(p),
            WalkerKind::Worker { .. } => {
                let id = t.tile_of[w.idx(p)];
                id >= FIRST_REAL && t.tiles[id as usize].eco == start_eco && start_eco != 0
            }
        }
    };
    let move_cost = |p: Pos, k: u32| -> u32 {
        let m = w.move_class(p) as u32;
        let mut c = match kind {
            WalkerKind::Normal => 4 * (m | 2) + 8,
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
    let size = 128 * W as usize;
    let mut g = vec![u32::MAX; size];
    let mut dir = vec![8u8; size];
    let mut closed = vec![false; size];
    let mut heap = Heap::new();
    let key = |f: u32, c: u16| ((f as u64) << 8) + (c as u64 >> 8);
    let s = local(start)?;
    g[s as usize] = 0;
    heap.push(key(128 * hex_dist(dx, dy) as u32, s), s);
    while let Some(c) = heap.pop() {
        if closed[c as usize] {
            continue;
        }
        closed[c as usize] = true;
        let cp = at(c);
        let gc = g[c as usize];
        let k = gc & 7;
        let p = dir[c as usize];
        let dirs: Vec<u8> = if p == 8 {
            (0..6).collect()
        } else {
            vec![(p + 5) % 6, p, (p + 1) % 6]
        };
        for d in dirs {
            let n = cp.offset(DIRS[d as usize].0, DIRS[d as usize].1);
            let Some(nl) = local(n) else { continue };
            if n == target {
                dir[nl as usize] = d;
                g[nl as usize] = gc;
                return Some(trace(&dir, nl, s, &at, local));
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
            let ni = nl as usize;
            if g[ni] != u32::MAX {
                if ng >= g[ni] {
                    continue;
                }
                if closed[ni] {
                    closed[ni] = false;
                } else {
                    heap.remove(nl);
                }
            }
            g[ni] = ng;
            dir[ni] = d;
            heap.push(key(ng + 128 * n.dist(target) as u32, nl), nl);
        }
    }
    None
}

fn trace(
    dir: &[u8],
    target: u16,
    start: u16,
    at: &dyn Fn(u16) -> Pos,
    local: impl Fn(Pos) -> Option<u16>,
) -> Vec<u8> {
    let mut steps = Vec::new();
    let mut c = target;
    while c != start {
        let d = dir[c as usize];
        steps.push(d);
        let p = at(c);
        let (dx, dy) = DIRS[d as usize];
        c = local(p.offset(-dx, -dy)).expect("trace stays in window");
    }
    steps.reverse();
    steps.truncate(FINE_STEPS);
    steps
}

/// The whole way to `target` over all the land there is, for whoever finds none with [`fine_path`]:
/// that one looks only at the land close by and never turns sharply, so it misses ways round
/// something long and through narrow bends.
pub fn long_path(w: &World, t: &Tiling, kind: WalkerKind, start: Pos, target: Pos) -> Option<Vec<u8>> {
    const NEW: u8 = 8;
    let start_eco = t.eco(w, start);
    let passable = |p: Pos| match kind {
        WalkerKind::Normal => !w.blocked(p),
        WalkerKind::Worker { .. } => start_eco != 0 && t.eco(w, p) == start_eco,
    };
    let mut came = vec![NEW; w.cells()];
    came[w.idx(start)] = 0;
    let mut open = std::collections::VecDeque::from([start]);
    while let Some(p) = open.pop_front() {
        for d in 0..6 {
            let n = p.step(d);
            if !w.inside(n) || came[w.idx(n)] != NEW || n != target && !passable(n) {
                continue;
            }
            came[w.idx(n)] = d;
            if n == target {
                let mut steps = Vec::new();
                let mut at = n;
                while at != start {
                    let d = came[w.idx(at)];
                    steps.push(d);
                    at = at.step(crate::grid::opposite(d));
                }
                steps.reverse();
                return Some(steps);
            }
            open.push_back(n);
        }
    }
    None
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
    stat(3, || coarse_path_inner(w, t, kind, start, goal, nearest))
}

fn coarse_path_inner(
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
    let mut mask = CLASS_WATER | CLASS_LANDING | CLASS_CATAPULT;
    if let WalkerKind::Worker { owner } = kind {
        mask |= (0..=8u32)
            .filter(|&o| o != owner as u32)
            .map(|o| 16u32 << o)
            .fold(0, |a, b| a | b);
    }
    let _ = CLASS_LAND;
    let n = t.tiles.len();
    let mut g = vec![u32::MAX; n];
    let mut parent = vec![u32::MAX; n];
    let mut heap = BinaryHeap::new();
    let mut order = 0u64;
    g[st as usize] = 0;
    heap.push(std::cmp::Reverse((
        goal.dist(t.tiles[st as usize].center) as u32,
        order,
        st,
    )));
    let mut best = (u32::MAX, st);
    while let Some(std::cmp::Reverse((_, _, a))) = heap.pop() {
        let ta = &t.tiles[a as usize];
        for &b in &ta.links {
            let tb = &t.tiles[b as usize];
            if !tb.alive || tb.ty & mask != 0 {
                continue;
            }
            let mut c = ta.center.dist(tb.center) as u32;
            if tb.ty & CLASS_SLOW != 0 {
                c *= 2;
            }
            let ng = g[a as usize] + c.max(1);
            if b == gt {
                parent[b as usize] = a;
                return Some(waypoints(t, &parent, st, b, goal));
            }
            if ng < g[b as usize] {
                g[b as usize] = ng;
                parent[b as usize] = a;
                let h = tb.center.dist(goal) as u32;
                if h < best.0 {
                    best = (h, b);
                }
                order += 1;
                heap.push(std::cmp::Reverse((ng + h, order, b)));
            }
        }
    }
    if nearest && best.0 < 80 && best.1 != st {
        let c = t.tiles[best.1 as usize].center;
        return Some(waypoints(t, &parent, st, best.1, c));
    }
    None
}

fn waypoints(t: &Tiling, parent: &[u32], start: u32, end: u32, goal: Pos) -> Vec<Pos> {
    let mut chain = vec![goal];
    let mut c = parent[end as usize];
    while c != start && c != u32::MAX {
        chain.push(t.tiles[c as usize].center);
        c = parent[c as usize];
    }
    chain.reverse();
    chain.truncate(COARSE_WAYPOINTS);
    chain
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::world;
    use crate::world::{Edge, flag};

    /// A wall much longer than the land the usual search looks at, with its only gap at the far end.
    #[test]
    fn a_long_path_leads_round_a_long_wall() {
        let mut w = world(200, 60, Edge::End);
        w.ground.fill(16);
        for x in 0..190 {
            let i = w.idx(Pos::new(x, 30));
            w.flags[i] |= flag::BLOCKED;
        }
        let t = Tiling::new(&w);
        let (from, to) = (Pos::new(20, 28), Pos::new(20, 32));
        assert_eq!(fine_path(&w, &t, WalkerKind::Normal, &|_| None, from, to), None);
        let way = long_path(&w, &t, WalkerKind::Normal, from, to).unwrap();
        let mut at = from;
        for d in way {
            at = at.step(d);
            assert!(!w.blocked(at));
        }
        assert_eq!(at, to);
        // and none where there is none
        for x in 190..200 {
            let i = w.idx(Pos::new(x, 30));
            w.flags[i] |= flag::BLOCKED;
        }
        assert_eq!(long_path(&w, &Tiling::new(&w), WalkerKind::Normal, from, to), None);
    }
}
