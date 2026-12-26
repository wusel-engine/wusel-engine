//! Territory: influence of occupied military buildings, owner
//! resolution, effects of owner changes, border stones;
//! civilians fleeing from foreign land. Land of guests ([`crate::guests`]) is given
//! and taken by the other game.

use crate::ai::grudge;
use crate::entity::{Activity, Id, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral};
use crate::military::warrior_type;
use crate::walk::wflag;
use crate::world::{flag, ground};
use std::collections::{BTreeMap, BTreeSet};

impl Game {
    /// Finds the owners around a building position again. `exempt`: a building that is out
    /// of the world during this resolution (captured building).
    pub fn territory_update(&mut self, at: Pos, exempt: Id) {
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
        let sp = Spiral::get();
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
        self.mil.land_version = self.mil.land_version.wrapping_add(1);
        // piles take the owner of their cell
        for &c in changed {
            let i = self.world.idx(c);
            let p = self.world.pile[i];
            let owner = self.world.owner[i];
            if self.entities.pile(p).is_some() {
                self.entities.set_owner(p, owner);
            }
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

    // ---------------------------------------------------------- fleeing

    /// Idle civilians standing on another player's land flee to own land,
    /// or are deleted when there is none.
    pub fn civilians_flee(&mut self) {
        let mut flee: Vec<(Id, Pos, u8)> = Vec::new();
        for e in self.entities.iter() {
            let Kind::Settler(s) = &e.kind else { continue };
            if !e.alive || e.owner == 0 || warrior_type(s.stype) != 0 || s.home != 0 {
                continue;
            }
            if !matches!(s.activity, Activity::Idle) || !s.visible {
                continue;
            }
            let land = self.world.owner_at(e.pos);
            if land == 0 || land == e.owner {
                if self.mil.fleeing.contains_key(&e.id) {
                    flee.push((e.id, e.pos, 0)); // arrived: no longer fleeing
                }
                continue;
            }
            flee.push((e.id, e.pos, e.owner));
        }
        for (id, pos, owner) in flee {
            if owner == 0 {
                self.mil.fleeing.remove(&id);
                continue;
            }
            let uid = self.entities.get(id).unwrap().uid;
            if !self.mil.fleeing.contains_key(&id) && self.dark_catch(id, self.world.owner_at(pos), owner) {
                continue;
            }
            let attempts = match self.mil.fleeing.get(&id) {
                Some(&(u, a)) if u == uid => a,
                _ => 0,
            };
            if attempts >= 4 {
                self.kill_entity(id, 0);
                continue;
            }
            self.mil.fleeing.insert(id, (uid, attempts + 1));
            let sector = self.tiling().sector(&self.world, pos);
            let target = Spiral::get()
                .up_to(40)
                .iter()
                .map(|s| pos.offset(s.dx as i32, s.dy as i32))
                .find(|&c| {
                    self.world.inside(c)
                        && self.world.owner[self.world.idx(c)] == owner
                        && self.world.free(c)
                        && self.tiling().sector(&self.world, c) == sector
                });
            match target {
                Some(t) => {
                    self.start_activity(
                        id,
                        Activity::GoTo {
                            to: t,
                            enter: false,
                        },
                    );
                    if let Some(s) = self.entities.settler_mut(id) {
                        s.walker.go(t, wflag::CLOSE_ENOUGH);
                    }
                }
                None => self.kill_entity(id, 0),
            }
        }
    }
}
