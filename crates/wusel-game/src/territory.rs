//! Territory: influence of occupied military buildings, owner
//! resolution, effects of owner changes, border stones;
//! civilians fleeing from foreign land. Land of guests ([`crate::guests`]) is given
//! and taken by the other game.

use crate::ai::grudge;
use crate::entity::{Id, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral};
use crate::world::{flag, ground};
use std::collections::{BTreeMap, BTreeSet};

impl Game {
    /// Finds the owners around a building position again. `exempt`: a building that is out
    /// of the world during this resolution (captured building).
    pub fn territory_update(&mut self, at: Pos, exempt: Id) {
        self.claims_around(at, exempt, 0);
    }

    /// The same when `taker` has just got the building there from somebody else: to them an axis
    /// that a script lets nobody build over is none.
    pub(crate) fn claims_around(&mut self, at: Pos, exempt: Id, taker: u8) {
        let (mw, mh) = (self.world.w, self.world.h);
        let (x0, y0) = ((at.x - 50).max(1), (at.y - 50).max(1));
        let (x1, y1) = ((at.x + 50).min(mw - 2), (at.y + 50).min(mh - 2));
        if x1 < x0 || y1 < y0 {
            return;
        }
        let aw = (x1 - x0 + 1) as usize;
        let ah = (y1 - y0 + 1) as usize;
        let area = |c: Pos| -> Option<usize> {
            (c.x >= x0 && c.x <= x1 && c.y >= y0 && c.y <= y1)
                .then(|| (c.y - y0) as usize * aw + (c.x - x0) as usize)
        };
        // 1. occupied military buildings near enough, row-major order
        let (bx0, by0) = ((at.x - 100).max(1), (at.y - 100).max(1));
        let (bx1, by1) = ((at.x + 100).min(mw - 2), (at.y + 100).min(mh - 2));
        let mut bs: Vec<(Pos, u8, u16)> = Vec::new();
        for (&id, t) in &self.mil.towers {
            if !t.occupied || id == exempt || self.entities.get(id).is_some_and(|e| self.is_guest(e.owner)) {
                continue;
            }
            let Some(e) = self.entities.get(id).filter(|e| e.alive && e.uid == t.uid) else {
                continue;
            };
            let Some(b) = self.entities.building(id) else {
                continue;
            };
            let p = e.pos;
            if p.x < bx0 || p.x > bx1 || p.y < by0 || p.y > by1 {
                continue;
            }
            if p.dist(at) <= self.numbers().territory_reach(b.btype) + 50 {
                bs.push((p, e.owner, b.btype));
            }
        }
        bs.sort_by_key(|b| (b.0.y, b.0.x));
        // 2. influence
        // influence of every player on every cell
        let n = self.players.len() + 1;
        let mut inf = vec![0u8; aw * ah * n];
        let mut imax = vec![0u8; aw * ah];
        let mut best = vec![0u8; aw * ah];
        let (sp, walled) = (Spiral::get(), self.wall_stands());
        for &(p, owner, btype) in &bs {
            let o = (owner as usize).min(n - 1);
            if let Some(a) = area(p) {
                inf[a * n + o] = 255;
                imax[a] = 255;
                best[a] = owner;
            }
            for e in &sp.entries[1..=self.numbers().territory_entries(btype)] {
                let c = p.offset(e.dx as i32, e.dy as i32);
                let Some(a) = area(c) else { continue };
                // (nor does a tower reach over the wall of peace)
                if walled && self.beyond_wall(owner, c) {
                    continue;
                }
                let v = (inf[a * n + o] as u32 + 50 - e.ring as u32).min(254) as u8;
                inf[a * n + o] = v;
                if v > imax[a] {
                    imax[a] = v;
                    best[a] = owner;
                }
            }
        }
        // 3. resolution in spiral order around (x, y); what guests hold is theirs
        let guests = self.has_guests();
        let full = self.any_dark_full();
        let mut changed = Vec::new();
        let mut burn = Vec::new();
        // fields, by who had them and who has them now
        let mut lost: BTreeMap<(u8, u8), u32> = BTreeMap::new();
        // (every claim's rings; the original's castle has 40)
        let rings = self.numbers().territory.iter().fold(40, |a, &r| a.max(r));
        for e in &sp.entries[..=sp.last(rings as usize)] {
            let c = at.offset(e.dx as i32, e.dy as i32);
            let Some(a) = area(c) else { continue };
            let i = self.world.idx(c);
            if guests && self.world.flags[i] & flag::MILITARY != 0 && self.is_guest(self.world.owner[i]) {
                continue;
            }
            // (no tower wins land from the Dark Tribe that is a tribe of its own: gardeners do)
            if full && self.world.flags[i] & flag::DARK != 0 && self.dark_full(self.world.owner[i]) {
                continue;
            }
            let b = best[a];
            if b == 0 {
                self.world.flags[i] &= !flag::MILITARY;
                continue;
            }
            self.world.flags[i] |= flag::MILITARY;
            let old = self.world.owner[i];
            if old != b
                && (old == 0 || inf[a * n + (old as usize).min(n - 1)] == 0)
                && !(self.peace() && (self.enemies(old, b) || self.beyond_axis(b, c)))
                && !(self.tweaks.small_repairs && self.helps(b, old))
                && (b == taker || !self.walled(b, c))
            {
                if self.world.flags[i] & flag::BUILDING != 0 && old != 0 {
                    burn.push(c);
                }
                self.world.owner[i] = b;
                changed.push(c);
                if old != 0 {
                    *lost.entry((old, b)).or_insert(0) += grudge::FIELD;
                }
            }
        }
        for ((had, has), fields) in lost {
            self.wrongs(had, has, fields);
        }
        self.mil.land_version = self.mil.land_version.wrapping_add(1);
        self.apply_owner_changes_ex(&changed, &burn, exempt);
    }

    /// `ally` is a computer player on the side of `player`, a person who still plays: it leaves the
    /// land that no tower holds to `player`. (In the original it takes it, and burns what
    /// stands there.)
    fn helps(&self, ally: u8, player: u8) -> bool {
        let computer = |p: u8| self.script.is_computer(p.into());
        player != 0 && computer(ally) && !computer(player) && !self.enemies(ally, player) && !self.defeated(player)
    }

    /// A tower that stands on the map from the start holds what the map gives its player
    /// around it. It takes nothing: whose the land is, the map says (often no water, and
    /// of two players' towers side by side either may have the cells between them).
    /// Land of another size than the original's, and land beside another game, is claimed.
    pub(crate) fn hold_land(&mut self, tower: Id) {
        let Some(e) = self.entities.get(tower) else { return };
        let Some(b) = self.entities.building(tower) else { return };
        let (at, owner, entries) = (e.pos, e.owner, self.numbers().territory_entries(b.btype));
        if self.numbers().territory != crate::numbers::ORIGINAL.territory || self.has_guests() {
            return self.territory_update(at, 0);
        }
        for e in &Spiral::get().entries[..=entries] {
            let c = at.offset(e.dx as i32, e.dy as i32);
            if self.world.owner_at(c) == owner {
                let i = self.world.idx(c);
                self.world.flags[i] |= flag::MILITARY;
            }
        }
    }

    /// Effects of owner changes: tiles/eco-sectors, border stones, piles;
    /// buildings touching a lost cell burn.
    pub fn apply_owner_changes(&mut self, changed: &[Pos], burn: &[Pos]) {
        self.apply_owner_changes_ex(changed, burn, 0);
    }

    fn apply_owner_changes_ex(&mut self, changed: &[Pos], burn: &[Pos], exempt: Id) {
        if changed.is_empty() {
            return;
        }
        let shut_in = self.shut_in(changed);
        let all = [changed, &shut_in].concat();
        let changed = &all[..];
        self.mil.land_version = self.mil.land_version.wrapping_add(1);
        // piles take the owner of their cell
        for p in self.piles_on(changed) {
            let owner = self.world.owner_at(self.entity_pos(p));
            self.entities.set_owner(p, owner);
        }
        if let Some(t) = self.tiling.as_mut() {
            t.update(&self.world, changed);
        }
        self.update_border(changed);
        if burn.is_empty() {
            return;
        }
        let burn: BTreeSet<Pos> = burn.iter().copied().collect();
        let mut victims: Vec<Id> = Vec::new();
        let rules = self.rules();
        for e in self.entities.iter() {
            let Kind::Building(b) = &e.kind else { continue };
            if !e.alive || e.id == exempt {
                continue;
            }
            let Some(info) = rules
                .data
                .buildings
                .get(e.tribe as usize)
                .and_then(|m| m.get(&(b.btype as i32)))
            else {
                continue;
            };
            // (land in front of a port is its ground, too)
            let hit = (info.footprint.cells(info.hotspot).chain(info.water.cells(info.hotspot)))
                .map(|(dx, dy)| e.pos.offset(dx, dy))
                .any(|c| burn.contains(&c) && !ground::is_water(self.world.ground[self.world.idx(c)]));
            // an occupied military building keeps its land (hotspot = 255); a guest's one stands
            // as long as it does in the other game, where the conqueror may still be at the door
            let occupied = self.mil.towers.get(&e.id).is_some_and(|t| t.occupied);
            if hit && !occupied && !self.is_guest_tower(e.id) {
                victims.push(e.id);
            }
        }
        for v in victims {
            // whoever has the land now
            let (at, owner) = self.entities.get(v).map_or((Pos::default(), 0), |e| (e.pos, e.owner));
            self.culprit = Some(self.world.owner_at(at)).filter(|&now| now != owner).unwrap_or(0);
            self.burn_building(v);
        }
        self.culprit = 0;
    }

    /// Ground nobody can stand on (below rocks, trees, houses, snow) goes to whoever has all the
    /// open fields around it, however large it is and whoever had it: somebody has just got the
    /// `changed` ones. Not if there is water at its edge. Returns what went over.
    fn shut_in(&mut self, changed: &[Pos]) -> Vec<Pos> {
        let mut over = Vec::new();
        for &c in changed {
            let owner = self.world.owner_at(c);
            if owner == 0 || self.world.blocked(c) || self.is_guest(owner) {
                continue;
            }
            let mut next = self.edge_around(c, owner);
            while let Some(n) = next.pop() {
                let had = self.world.owner_at(n);
                let kept = had == owner || self.is_guest(had) || (had != 0 && self.peace()) || self.beyond_axis(owner, n);
                if !self.closed_land(n) || kept {
                    continue;
                }
                let i = self.world.idx(n);
                self.world.owner[i] = owner;
                over.push(n);
                next.extend(DIRS.iter().map(|&(dx, dy)| n.offset(dx, dy)));
            }
        }
        over
    }

    /// Land nobody can stand on.
    fn closed_land(&self, c: Pos) -> bool {
        self.world.inside(c) && self.world.blocked(c) && !ground::is_water(self.world.ground[self.world.idx(c)])
    }

    /// The outer cells of the closed land beside `c`, if the way around it leads back to `c` and
    /// is `owner`'s all along.
    fn edge_around(&self, c: Pos, owner: u8) -> Vec<Pos> {
        let to = |c: Pos, dir: usize| c.offset(DIRS[dir].0, DIRS[dir].1);
        let mut edge = Vec::new();
        for first in (0..6).filter(|&d| self.closed_land(to(c, d)) && !self.world.blocked(to(c, (d + 1) % 6))) {
            // along the open fields with the closed ones to the left; `turns`: to the right less to
            // the left, which says at the end whether it was around them or around within them
            let (mut at, mut dir, mut turns, mut met) = (c, first, 0, Vec::new());
            for _ in 0..0x40000 {
                let n = to(at, dir);
                if self.world.blocked(n) {
                    if !self.closed_land(n) {
                        break;
                    }
                    met.push(n);
                    (dir, turns) = ((dir + 1) % 6, turns + 1);
                    continue;
                }
                if self.world.owner_at(n) != owner {
                    break;
                }
                (at, dir, turns) = (n, (dir + 5) % 6, turns - 1);
                if at == c {
                    if turns < 0 {
                        edge.append(&mut met);
                    }
                    break;
                }
            }
        }
        edge
    }

    // ---------------------------------------------------------- borders

    fn border_bit(&self, c: Pos) -> bool {
        let w = &self.world;
        if !w.inside(c) {
            return false;
        }
        let o = w.owner[w.idx(c)];
        o != 0
            && DIRS.iter().any(|&(dx, dy)| {
                let n = c.offset(dx, dy);
                w.inside(n) && !ground::is_water(w.ground[w.idx(n)]) && w.owner[w.idx(n)] != o
            })
    }

    pub fn rebuild_border(&mut self) {
        let b = (0..self.world.cells()).map(|i| self.border_bit(self.world.pos(i))).collect();
        self.mil.border = b;
    }

    fn update_border(&mut self, cells: &[Pos]) {
        if self.mil.border.len() != self.world.cells() {
            self.rebuild_border();
            return;
        }
        for &c in cells {
            for p in std::iter::once(c).chain(DIRS.iter().map(|&(dx, dy)| c.offset(dx, dy))) {
                if self.world.inside(p) {
                    let i = self.world.idx(p);
                    self.mil.border[i] = self.border_bit(p);
                }
            }
        }
    }

    /// Border stone on a cell.
    pub fn border_stone(&self, p: Pos) -> bool {
        self.world.inside(p)
            && self
                .mil
                .border
                .get(self.world.idx(p))
                .copied()
                .unwrap_or(false)
    }
}
