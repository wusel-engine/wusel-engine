//! The wall of peace: while the peace the players agreed on lasts, every side stays on its own part
//! of the map (`Agreed::wall`).
//!
//! A place belongs to the side that began nearest to it, as the eye measures it, so the border
//! between two sides is a straight line, equally far from both. The wall stands on that line and is
//! about one cell thick. What the map gives to somebody beyond it stays his: the wall bends around it.
//!
//! Worked out once, in the first tick, and kept in [`World::side`](crate::world::World::side). The
//! tiles know it from there (`tiling.rs`), so that what is beyond the wall is somewhere else for
//! everybody who looks for something he can reach. Only thieves get over it, and people who stand
//! beyond it on their way home. When the peace is over, the wall is gone.

use crate::entity::{Id, Kind};
use crate::game::{Command, Game};
use crate::grid::{DIRS, Pos};
use crate::notices::Notice;
use crate::specialists::THIEF;
use crate::world::{Edge, World};

/// No wall.
pub const OFF: u8 = 0;
/// Between the teams, if the peace ends one day.
pub const TEAMS: u8 = 1;
/// Around what belongs to each place where somebody can begin, whoever is there or not.
pub const OWN: u8 = 2;

/// Whose side every cell of a map of `w` × `h` cells is on, 0 the wall itself. `starts`: where
/// somebody begins, and his side (from 1). `held`: the side of whom a cell belongs to from the
/// beginning, 0 if nobody. Empty if there are not two sides.
pub fn parts(w: i32, h: i32, edge: Edge, starts: &[(Pos, u8)], held: &(dyn Fn(usize) -> u8 + Sync)) -> Vec<u8> {
    if starts.iter().all(|s| s.1 == starts[0].1) {
        return Vec::new();
    }
    // (on a map without an end everybody is at several places)
    let mut all: Vec<(i64, i64, u8)> = Vec::new();
    for &(at, side) in starts {
        match edge {
            Edge::End => all.push((at.x.into(), at.y.into(), side)),
            Edge::Wrap { shift } => {
                for (k, m) in (-2..=2).flat_map(|k| (-1..=1).map(move |m| (k, m))) {
                    all.push(((at.x + k * w + m * shift).into(), (at.y + m * h).into(), side));
                }
            }
        }
    }
    let apart = |dx: i64, dy: i64| dx * dx - dx * dy + dy * dy;
    let row = |y: usize| -> Vec<u8> {
        let mut far = vec![0i64; all.len()];
        let side = |x: i32| {
            for (d, s) in far.iter_mut().zip(&all) {
                *d = apart(i64::from(x) - s.0, y as i64 - s.1);
            }
            let (own, a) = far.iter().zip(&all).min_by_key(|(d, _)| **d).expect("there are starts");
            // half a cell or less to the line between him and somebody of another side
            let on_line = |(d, b): (&i64, &(i64, i64, u8))| {
                let more = d - own;
                b.2 != a.2 && more * more <= apart(b.0 - a.0, b.1 - a.1)
            };
            if far.iter().zip(&all).any(on_line) { 0 } else { a.2 }
        };
        (0..w).map(side).collect()
    };
    let nearest: Vec<u8> = wusel_threads::pool::map(h as usize, row).concat();
    let index = |p: Pos| match edge {
        Edge::End if p.x < 0 || p.y < 0 || p.x >= w || p.y >= h => None,
        Edge::End => Some((p.y * w + p.x) as usize),
        Edge::Wrap { shift } => {
            let k = p.y.div_euclid(h);
            Some(((p.y - k * h) * w + (p.x - k * shift).rem_euclid(w)) as usize)
        }
    };
    let bent = |i: usize| match (held(i), nearest[i]) {
        (0, 0) => 0,
        (0, side) => {
            let at = Pos::new(i as i32 % w, i as i32 / w);
            let beside = |d: &(i32, i32)| index(at.offset(d.0, d.1)).map_or(0, held);
            if DIRS.iter().map(beside).any(|o| o != 0 && o != side) { 0 } else { side }
        }
        (side, _) => side,
    };
    let mut parts: Vec<u8> = (0..nearest.len()).map(bent).collect();
    for &(at, side) in starts {
        if let Some(i) = index(at) {
            parts[i] = side;
        }
    }
    parts
}

/// The wall, and the cells beside it.
pub(crate) fn along(w: &World) -> Vec<Pos> {
    let beside = |p: Pos, s: u8| DIRS.iter().map(|d| p.offset(d.0, d.1)).any(|n| w.inside(n) && w.side[w.idx(n)] != s);
    (0..w.cells()).map(|i| (w.pos(i), w.side[i])).filter(|&(p, s)| s == 0 || beside(p, s)).map(|c| c.0).collect()
}

impl Game {
    /// The wall stands.
    pub fn wall_stands(&self) -> bool {
        !self.world.side.is_empty()
    }

    /// `p` is behind the wall for `player`, or on it.
    pub fn beyond_wall(&self, player: u8, p: Pos) -> bool {
        self.wall_stands() && player != 0 && self.world.inside(p) && {
            let home = self.players.get(usize::from(player) - 1).map_or(0, |q| self.world.side[self.world.idx(q.start)]);
            self.world.side[self.world.idx(p)] != home
        }
    }

    /// The wall does not stop him: thieves, and whoever is beyond it and comes home.
    pub(crate) fn may_cross(&self, id: Id) -> bool {
        self.wall_stands() && self.entities.get(id).is_some_and(|e| self.is_thief(id) || self.beyond_wall(e.owner, e.pos))
    }

    pub(crate) fn is_thief(&self, id: Id) -> bool {
        matches!(self.entities.get(id).map(|e| &e.kind), Some(Kind::Settler(s)) if s.stype == THIEF)
    }

    /// The side of everybody who plays, and where he begins. With [`OWN`] also the places where
    /// nobody does.
    fn starts_of_sides(&self) -> Vec<(Pos, u8)> {
        let own = self.tweaks.agreed.wall == OWN;
        let plays = |p: u8| self.script.used(p.into());
        let all = || (1u8..).zip(&self.players).filter(|(_, q)| self.world.inside(q.start));
        let side = |p: u8| if own { p } else { (1..p).find(|&q| plays(q) && self.alliance(q) == self.alliance(p)).unwrap_or(p) };
        let mut starts: Vec<(Pos, u8)> = all().filter(|&(p, _)| plays(p)).map(|(p, q)| (q.start, side(p))).collect();
        if own {
            for (p, q) in all().filter(|&(p, _)| !plays(p)) {
                // (nobody has said where: it is where somebody else is)
                if q.start != Pos::default() && starts.iter().all(|s| s.0 != q.start) {
                    starts.push((q.start, p));
                }
            }
        }
        starts
    }

    /// The wall is there from the first tick on, and gone with the peace.
    pub(crate) fn wall_tick(&mut self) {
        if self.wall_stands() {
            if !self.peace() {
                self.drop_wall();
            }
            return;
        }
        let agreed = &self.tweaks.agreed;
        // (between teams it is part of a peace that ends)
        if self.tick != 1 || agreed.wall == OFF || !self.peace() || agreed.wall != OWN && agreed.peace == u16::MAX {
            return;
        }
        let starts = self.starts_of_sides();
        // (by number, one look each: it is asked for all cells and those beside them)
        let sides: Vec<u8> = (0..=u8::MAX)
            .map(|p| {
                let at = self.players.get(usize::from(p).wrapping_sub(1)).map(|q| q.start).filter(|_| self.script.used(p.into()));
                at.and_then(|at| starts.iter().find(|s| s.0 == at)).map_or(0, |s| s.1)
            })
            .collect();
        let w = &self.world;
        let side = parts(w.w, w.h, w.edge, &starts, &|i| sides[usize::from(w.owner[i])]);
        if side.is_empty() {
            return;
        }
        self.world.side = side.into();
        self.rebuild_tiling();
        self.forget_waters();
    }

    fn drop_wall(&mut self) {
        let along = along(&self.world);
        self.world.side = Default::default();
        if let Some(mut t) = self.tiling.take() {
            t.wall_gone(&self.world, &along);
            self.tiling = Some(t);
        }
        self.forget_waters();
    }

    /// Ships look anew where the water leads.
    fn forget_waters(&mut self) {
        self.veh.water = None;
        self.world.ground_dirty = None;
    }

    /// `issuer` wants something done at a place he has nothing to do with in peace. Only thieves go
    /// there; if anything else is left out, he hears why.
    pub(crate) fn goes_over(&mut self, issuer: u8, at: Pos, cmd: &Command) -> Option<Command> {
        if !self.wall_stands() {
            return None;
        }
        let (rest, all) = match cmd {
            Command::Move { id, .. } => (self.is_thief(*id).then(|| cmd.clone()), true),
            Command::MoveSpecialists { player, ids, to } => {
                let thieves: Vec<Id> = ids.iter().copied().filter(|&id| self.is_thief(id)).collect();
                let all = thieves.len() == ids.len();
                ((!thieves.is_empty()).then(|| Command::MoveSpecialists { player: *player, ids: thieves, to: *to }), all)
            }
            _ => (None, false),
        };
        if rest.is_none() || !all {
            self.notice(issuer, at, Notice::Wall);
        }
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::world;

    const W: i32 = 96;
    const H: i32 = 80;

    fn nobody(_: usize) -> u8 {
        0
    }

    /// How far two cells are from each other, as the eye sees it (squared).
    fn apart(a: Pos, b: Pos) -> i32 {
        let (x, y) = (a.x - b.x, a.y - b.y);
        x * x - x * y + y * y
    }

    /// Nobody steps from one side to another: the wall is between them everywhere.
    fn is_tight(side: &[u8], edge: Edge) -> bool {
        let w = world(W, H, edge);
        let beside = |i: usize| DIRS.map(|d| w.pos(i).offset(d.0, d.1)).into_iter().filter(|&n| w.inside(n)).map(|n| side[w.idx(n)]);
        side.len() == w.cells() && (0..w.cells()).all(|i| side[i] == 0 || beside(i).all(|s| s == 0 || s == side[i]))
    }

    #[test]
    fn a_place_belongs_to_whom_it_is_nearest() {
        let starts = [(Pos::new(15, 12), 1), (Pos::new(70, 20), 2), (Pos::new(60, 66), 3)];
        let side = parts(W, H, Edge::End, &starts, &nobody);
        assert!(is_tight(&side, Edge::End));
        let w = world(W, H, Edge::End);
        for (i, &s) in side.iter().enumerate().filter(|c| *c.1 != 0) {
            let far = starts.map(|(at, _)| apart(at, w.pos(i)));
            assert_eq!(far.iter().min(), Some(&far[usize::from(s) - 1]), "{:?}", w.pos(i));
        }
        // (a line, not a strip)
        let wall = side.iter().filter(|s| **s == 0).count();
        assert!((60..260).contains(&wall), "{wall} cells of the wall");
    }

    /// Whoever has the same number shares his part, and nobody needs a wall without two sides.
    #[test]
    fn a_team_has_one_part() {
        let (a, b, c) = (Pos::new(15, 12), Pos::new(30, 60), Pos::new(80, 40));
        let side = parts(W, H, Edge::End, &[(a, 1), (b, 1), (c, 3)], &nobody);
        assert!(is_tight(&side, Edge::End));
        let w = world(W, H, Edge::End);
        assert!((0..=45).all(|n| side[w.idx(a.offset(n / 3, n))] == 1), "the way from one to the other");
        assert!(parts(W, H, Edge::End, &[(a, 1), (b, 1)], &nobody).is_empty());
        assert!(parts(W, H, Edge::End, &[], &nobody).is_empty());
    }

    /// Two who began opposite each other have the same, cell by cell.
    #[test]
    fn both_get_the_same() {
        let a = Pos::new(20, 30);
        let side = parts(W, H, Edge::End, &[(a, 1), (Pos::new(W - 1 - a.x, H - 1 - a.y), 2)], &nobody);
        assert!(side.contains(&1) && side.iter().zip(side.iter().rev()).all(|(a, b)| *a == [0, 2, 1][usize::from(*b)]));
    }

    /// Land that somebody has from the beginning stays his, with a wall around it.
    #[test]
    fn what_the_map_gives_stays() {
        let w = world(W, H, Edge::End);
        let (a, b, tower) = (Pos::new(15, 40), Pos::new(80, 40), Pos::new(30, 30));
        let held = |i: usize| if apart(tower, w.pos(i)) < 30 { 2 } else { 0 };
        let side = parts(W, H, Edge::End, &[(a, 1), (b, 2)], &held);
        assert!(is_tight(&side, Edge::End));
        assert!((0..w.cells()).all(|i| held(i) == 0 || side[i] == 2) && side[w.idx(a)] == 1);
    }

    /// On a map without an end there is a wall in both directions.
    #[test]
    fn around_a_map_without_an_end() {
        for shift in [0, H / 2] {
            let edge = Edge::Wrap { shift };
            let side = parts(W, H, edge, &[(Pos::new(20, 40), 1), (Pos::new(68, 40), 2)], &nobody);
            assert!(is_tight(&side, edge), "{shift}");
            let of = |n: u8| side.iter().filter(|s| **s == n).count() as i32;
            assert!((of(1) - of(2)).abs() <= 2 * H && of(1) > W * H / 3, "{shift}: {} and {}", of(1), of(2));
        }
    }
}
