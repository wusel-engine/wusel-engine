// SPDX-License-Identifier: GPL-3.0-or-later

//! Players of another game on the same map.
//!
//! In a match between games every game keeps its own rules and its own state, and each state
//! knows all players. One who plays by other rules is a *guest* here
//! ([`Player::playing`](crate::player::Player::playing) is false): no goods, no economy, but land and
//! towers with soldiers in them. So borders, attacks and computer players work as they do
//! among players of this game.
//!
//! The match keeps guests up to date (`wusel_match::mixed`) and carries the outcome of fights
//! to the other game. Everything here works on the state's own land.

use crate::arena::{BuildingId, MovableId};
use crate::building::{Building, Part, tower};
use crate::data;
use crate::geo::{Pos, rings};
use crate::ground::Standing;
use crate::kinds::{Arm, BuildingKind, HEALTH_UNIT, MovableKind, Passage, SoldierClass};
use crate::land::S3Ground;
use crate::movable::{Movable, units};
use crate::state::{State, World};

/// Soldiers by level.
pub type Troops = [u32; 3];

/// Whose a place is in the other game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Foreign {
    /// `None`: nobody's there.
    pub owner: Option<u8>,
    /// A tower holds it, so nobody can take it.
    pub held: bool,
}

/// Units and towers of guests stand still but where soldiers fight at a door. They look around
/// again after so many milliseconds.
pub(crate) const REST: u32 = 1000;

impl State {
    /// `player` counts from 0, as everywhere in these rules. (Places nobody took count, too.)
    pub fn is_guest(&self, player: u8) -> bool {
        self.players.get(usize::from(player)).is_some_and(|p| !p.playing)
    }

    /// Of how many players a match is, for the strength soldiers begin with. With guests the empty
    /// places count as well, as in Settlers IV, which has the same strengths.
    pub(crate) fn players_for_strength(&self) -> usize {
        let is_shared = self.players.iter().any(|p| p.settled && !p.playing);
        self.players.iter().filter(|p| is_shared || p.takes_part()).count()
    }

    /// Whose a tile is, guests included, and whether a tower holds it. By tile, row by row.
    pub fn land_of(&self, tile: usize) -> Foreign {
        match self.land().and_then(|l| l.owner_of(tile)) {
            Some(owner) => Foreign { owner: Some(owner), held: self.economy.is_guarded(tile) },
            None => Foreign::default(),
        }
    }

    /// Changes whenever [`State::land_of`] may have changed. Not the same after loading.
    pub fn land_version(&self) -> (u32, u32) {
        (self.border_changes, self.guard_changes)
    }

    /// The land of guests has changed.
    pub fn set_foreign_land(&mut self, changes: &[(Pos, Foreign)]) {
        self.with(|w| w.set_foreign_land(changes));
    }

    /// To change what grows and lies on the land; `None` if it is not here.
    #[inline]
    pub fn land_mut(&mut self) -> Option<&mut S3Ground> {
        self.land_of_state()
    }

    // --- towers ---

    pub fn is_guest_tower(&self, id: BuildingId) -> bool {
        self.buildings.get(id).is_some_and(|b| b.kind.is_military() && self.is_guest(b.player))
    }

    /// Whether somebody of this game holds land with this tower.
    pub fn holds_land(&self, id: BuildingId) -> bool {
        self.buildings.get(id).is_some_and(|b| matches!(&b.part, Part::Tower(t) if t.holds_land))
    }

    /// A guest has a new tower whose door is as close to `door` as possible; nobody is inside yet.
    /// What grows there makes room.
    pub fn add_guest_tower(&mut self, player: u8, kind: BuildingKind, door: Pos) -> Option<BuildingId> {
        const REACH: i32 = 8;
        debug_assert!(self.is_guest(player) && kind.is_military());
        let data = data::building(self.players.get(usize::from(player))?.people, kind)?;
        let (x, y) = data.door;
        let at = self.with(|w| {
            let fits = |at: &Pos| {
                data.area_at(*at).all(|p| w.g.inside(p) && w.building_at(p).is_none() && w.g.passage(p) == Passage::Land)
            };
            rings(door.plus((-x, -y)), 0, REACH).find(fits)
        })??;
        let land = self.land_of_state()?;
        for p in data.area_at(at) {
            land.make_room(p);
        }
        self.with(|w| {
            w.s.players[usize::from(player)].settled = true;
            w.add_building(player, kind, at, true)
        })
        .flatten()
    }

    /// It is gone in the other game, which shows how.
    pub fn remove_guest_tower(&mut self, id: BuildingId) {
        if self.is_guest_tower(id) {
            self.with(|w| {
                w.send_garrison_away(id);
                w.destroy_building(id, None);
            });
        }
    }

    fn garrison_of(&self, id: BuildingId) -> Vec<MovableId> {
        match self.buildings.get(id).map(|b| &b.part) {
            Some(Part::Tower(t)) => t.soldiers().collect(),
            _ => Vec::new(),
        }
    }

    /// The soldiers in a tower by level, the one at its door too.
    pub fn tower_troops(&self, id: BuildingId) -> Troops {
        let mut troops = [0; 3];
        for m in self.garrison_of(id).into_iter().filter_map(|s| self.movables.get(s)) {
            troops[usize::from(m.kind.level())] += 1;
        }
        troops
    }

    /// Soldiers that fit in.
    pub fn tower_room(&self, id: BuildingId) -> u32 {
        self.buildings.get(id).map_or(0, |b| self.numbers.garrison(b.people, b.kind).len() as u32)
    }

    /// Somebody attacks the tower: its door is broken or damaged, or a soldier fights there.
    pub fn is_under_attack(&self, id: BuildingId) -> bool {
        let Some(b) = self.buildings.get(id) else { return false };
        matches!(&b.part, Part::Tower(t) if t.defender().is_some() || t.door <= 0)
    }

    /// Makes the number of soldiers in a guest's tower right, as far as they fit in. The one at
    /// the door stays.
    pub fn set_guest_troops(&mut self, id: BuildingId, wanted: Troops) {
        if !self.is_guest_tower(id) {
            return;
        }
        let there = self.tower_troops(id);
        for level in 0..3 {
            for _ in wanted[level]..there[level] {
                if !self.one_goes(id, level, None) {
                    break;
                }
            }
        }
        for level in (0..3).rev() {
            for _ in there[level]..wanted[level] {
                self.with(|w| w.guest_moves_in(id, level as u8));
            }
        }
    }

    /// One of this level who is inside and not fighting is gone; `by`: he has fallen.
    fn one_goes(&mut self, id: BuildingId, level: usize, by: Option<Option<u8>>) -> bool {
        let Some(Part::Tower(t)) = self.buildings.get(id).map(|b| &b.part) else { return false };
        let defender = t.defender();
        let goes = t.soldiers().filter(|s| Some(*s) != defender);
        let is_like = |s: &MovableId| self.movables.get(*s).is_some_and(|m| usize::from(m.kind.level()) == level);
        let Some(goes) = goes.filter(is_like).last() else { return false };
        self.with(|w| match by {
            Some(by) => w.kill_by(goes, by),
            None => w.vanish(goes),
        });
        true
    }

    /// A soldier has fallen in the other game's fight for this tower, `by` whose hand. The levels
    /// are asked in this order. Answers whether there was one.
    pub fn defender_falls(&mut self, id: BuildingId, levels: impl IntoIterator<Item = usize>, by: Option<u8>) -> bool {
        levels.into_iter().any(|level| self.one_goes(id, level, Some(by)))
    }

    /// Tells the owner of a tower that it is attacked in the other game.
    pub fn attacked_by_guest(&mut self, id: BuildingId, by: u8, from: Pos) {
        let Some(player) = self.buildings.get(id).map(|b| b.player) else { return };
        self.with(|w| w.notify_hit(player, by, from));
    }

    /// A guest has taken a tower in the other game; it stays, as his, and nobody is inside yet.
    /// What land goes with it, the other game says.
    pub fn guest_takes(&mut self, id: BuildingId, player: u8) {
        debug_assert!(self.is_guest(player));
        self.with(|w| {
            w.send_garrison_away(id);
            tower::guest_takes(w, id, player);
        });
    }

    // --- armies ---

    /// How many soldiers a guest has in all, which the match tells after every tick.
    pub fn set_guest_army(&mut self, player: u8, soldiers: u32) {
        let index = usize::from(player);
        if self.is_guest(player) {
            self.guest_armies.resize(self.guest_armies.len().max(index + 1), 0);
            self.guest_armies[index] = soldiers;
        }
    }

    /// Of a guest; `None` for those who play here.
    pub fn guest_army(&self, player: u8) -> Option<u32> {
        self.guest_armies.get(usize::from(player)).copied().filter(|_| self.is_guest(player))
    }

    // --- soldiers outside ---

    /// The soldiers in the open whose player plays here.
    pub fn field_soldiers(&self) -> impl Iterator<Item = &Movable> {
        let outside = |m: &&Movable| m.kind.is_soldier() && m.visible && m.aboard.is_none() && units::obeys(m);
        self.movables.iter().filter(move |m| outside(m) && !self.is_guest(m.player))
    }

    /// A soldier of a guest stands at `at`, or as near as there is room. He does nothing by
    /// himself, but he can be attacked: the match says where he goes and carries his wounds over.
    pub fn add_guest_soldier(&mut self, player: u8, kind: MovableKind, at: Pos) -> Option<MovableId> {
        debug_assert!(self.is_guest(player));
        self.with(|w| w.room_near(at, None).map(|p| w.add_movable(kind, player, p))).flatten()
    }

    /// He has gone on.
    pub fn move_guest_soldier(&mut self, id: MovableId, at: Pos) {
        self.with(|w| {
            let from = w.s.movables.get(id).map(|m| m.pos);
            if from.is_some() && from != Some(at)
                && let Some(p) = w.room_near(at, from)
                && from != Some(p)
            {
                w.put_at(id, p);
            }
        });
    }

    /// He is gone, which the other game shows.
    pub fn remove_guest_soldier(&mut self, id: MovableId) {
        self.with(|w| w.vanish(id));
    }

    /// Health of somebody in thousandths, `None` if he is gone. Whoever lives has at least one.
    pub fn health_share(&self, id: MovableId) -> Option<u32> {
        let m = self.movables.get(id)?;
        let full = i64::from(self.full_health(m.player, m.kind)).max(1);
        Some((i64::from(m.health.max(1)) * 1000).div_euclid(full).clamp(1, 1000) as u32)
    }

    /// How many points somebody can take when he is whole, his armour counted.
    pub fn toughness(&self, id: MovableId) -> i32 {
        let Some(m) = self.movables.get(id) else { return 0 };
        self.full_health(m.player, m.kind) / HEALTH_UNIT * 100 / (100 - self.numbers.person(m.kind).armour).max(1)
    }

    /// Somebody has so much health now; 0: he falls. `by`: who did it and where he stands.
    pub fn set_health_share(&mut self, id: MovableId, share: u32, by: Option<(u8, Pos)>) {
        self.with(|w| {
            let Some(m) = w.s.movables.get(id) else { return };
            let (player, full) = (m.player, i64::from(w.s.full_health(m.player, m.kind)));
            // (upwards, so that nobody dies of rounding)
            if let Some(m) = w.s.movables.get_mut(id) {
                m.health = ((i64::from(share) * full + 999) / 1000) as i32;
            }
            if let Some((by, from)) = by {
                w.notify_hit(player, by, from);
            }
            if share == 0 {
                w.kill_by(id, by.map(|b| b.0));
            }
        });
    }

    /// The other game says he is out.
    pub fn guest_is_defeated(&mut self, player: u8) {
        // (nobody hears of places that nobody took)
        if self.is_guest(player) && self.players[usize::from(player)].settled && !self.players[usize::from(player)].lost {
            self.with(|w| w.lose(player));
        }
    }

    /// The sight of a building or somebody, for the other game.
    pub fn view_distance_of(&self, b: &Building) -> i32 {
        b.view_distance(&self.numbers)
    }
}

impl World<'_> {
    /// Where a soldier of a guest can stand who is at `at` in the other game; `own` is where he
    /// stands now.
    fn room_near(&self, at: Pos, own: Option<Pos>) -> Option<Pos> {
        const REACH: i32 = 3;
        let is_free = |p: &Pos| {
            self.g.inside(*p)
                && self.g.passage(*p) == Passage::Land
                && !self.g.is_blocked(*p)
                && (self.g.standing(*p) == Standing::Nobody || Some(*p) == own)
        };
        rings(at, 0, REACH).find(is_free)
    }

    /// Whether this one only stands where the match has put it.
    pub(crate) fn is_passive(&self, id: MovableId) -> bool {
        self.s.movables.get(id).is_some_and(|m| self.s.is_guest(m.player) && units::obeys(m))
    }

    /// Nobody is inside any more, and nobody asks where they are.
    fn send_garrison_away(&mut self, id: BuildingId) {
        for soldier in self.s.garrison_of(id) {
            self.vanish(soldier);
        }
    }

    /// A swordsman, or a bowman where there is no more room for one.
    fn guest_moves_in(&mut self, id: BuildingId, level: u8) {
        let has_room = |class| {
            let g = self.garrison(id, class);
            g.inside < g.places
        };
        let arm = if has_room(SoldierClass::Infantry) {
            Arm::Swordsman
        } else if has_room(SoldierClass::Bowman) {
            Arm::Bowman
        } else {
            return;
        };
        tower::station(self, id, MovableKind::soldier(arm, level));
    }
}
