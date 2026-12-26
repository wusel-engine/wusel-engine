//! What happens in Settlers III and matters in Settlers IV, and the other way round. See
//! [`super::link`] for the same with Settlers II: the order of things is the same, but here a tile
//! of one game is a cell of the other, so everything is compared cell by cell.
//!
//! For most things the link remembers what both games had last. Whoever has something else now has
//! changed it, and the other one gets it.

use super::s3_ground::{amount_to_s4, height_to_s3, height_to_s4, landscape, resource_to_s3, to_s3, to_s4};
use serde::{Deserialize, Serialize};
use wusel_game::entity::Id;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::military::bt;
use wusel_game::nature;
use wusel_game::world::{flag, ground};
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::building::Building;
use wusel_s3::ground::Ground;
use wusel_s3::guests::Foreign;
use wusel_s3::kinds::{Arm, BuildingKind, HEALTH_UNIT, MovableKind};
use wusel_s3::land::Shared;
use wusel_s3::state::State as S3;
use wusel_threads::pieces::Pieces;

/// The whole map is looked through once in so many ticks (0.8 seconds).
const SCAN: i32 = 16;
/// Every so many ticks a tower is looked for that has no counterpart yet.
const PAIRING: u32 = 5;
/// Every so many ticks it is looked who has come near an enemy of the other game.
const LOOK_OUT: u32 = 4;
/// So near soldiers of both games know of each other, and until so far away. Settlers IV looks
/// up to 20 cells around.
const NEAR: i32 = 18;
const FAR: i32 = 24;
/// Whoever comes so near a tower of the other game is seen from there, and until so far away. The
/// computer players of Settlers IV look 32 cells around their towers.
const NEAR_TOWER: i32 = 34;
const FAR_TOWER: i32 = 40;
/// Set for land that a tower holds; the rest is the owner, counted from 1.
const HELD: u8 = 0x80;
const TREE: u8 = 1;

// What is in the way on a cell.
/// Something of Settlers IV, which Settlers III has been told.
const FROM_S4: u8 = 1;
/// Something of Settlers III, which Settlers IV has been told.
const FROM_S3: u8 = 2;
/// A building of Settlers III stands here; one can walk over some of its ground.
const BUILT_ON: u8 = 4;

/// Soldiers by level; both games have three.
type Levels = [u32; 3];

/// Who falls when it was one of `level`: his like, else a weaker one, else a stronger one.
fn next_best(level: usize) -> impl Iterator<Item = usize> {
    std::iter::once(level).chain((0..level).rev()).chain(level + 1..3)
}

fn tower_for(kind: BuildingKind) -> u16 {
    match kind {
        BuildingKind::Castle => bt::CASTLE,
        BuildingKind::BigTower => bt::BIG_TOWER,
        _ => bt::SMALL_TOWER,
    }
}

fn building_for(btype: u16) -> BuildingKind {
    match btype {
        bt::SMALL_TOWER => BuildingKind::Tower,
        bt::BIG_TOWER => BuildingKind::BigTower,
        _ => BuildingKind::Castle,
    }
}

/// The soldier of Settlers III who fights most like this one.
fn soldier_for_s3(stype: u16) -> MovableKind {
    use wusel_game::military::{Class, class_of, level};
    let arm = match class_of(stype) {
        Some(Class::Bo | Class::B | Class::C) => Arm::Bowman,
        _ => Arm::Swordsman,
    };
    MovableKind::soldier(arm, level(stype).clamp(1, 3) - 1)
}

fn soldier_for_s4(kind: MovableKind) -> u16 {
    // (level 1 each)
    const SWORDSMAN_01: u16 = 29;
    const BOWMAN_01: u16 = 32;
    let first = if kind.shoots() { BOWMAN_01 } else { SWORDSMAN_01 };
    first + u16::from(kind.level())
}

/// What somebody loses, in thousandths, when his guest with `guest` points of health lost so many
/// thousandths of them: the same number of points. (A point is worth the same in both games, their
/// swordsmen take 10, 14 and 20.) `whole` are the points he has himself and `even` those that
/// soldiers like him have usually, in his game and in the other one: so that equals are a match for
/// each other, he counts as if he had the mean of the two.
fn in_points(lost: u32, guest: i64, whole: i64, even: [i64; 2]) -> u32 {
    let (points, whole) = (i64::from(lost) * guest * 2 * even[0], whole * (even[0] + even[1]));
    if lost == 0 { 0 } else { ((points + whole / 2) / whole).clamp(1, 1000) as u32 }
}

/// Points of health that soldiers of an arm and a level usually have, in Settlers III and in
/// Settlers IV.
pub(super) fn usual_points(kind: MovableKind) -> [i64; 2] {
    let of_s4 = if kind.arm() == Some(Arm::Bowman) { [75, 120, 160] } else { [100, 150, 210] };
    [i64::from(kind.health() / HEALTH_UNIT), of_s4[usize::from(kind.level())]]
}

/// Does this player (counted from 1) play Settlers III?
pub fn plays(s3: &S3, player: u8) -> bool {
    player != 0 && s3.players.get(usize::from(player) - 1).is_some_and(|p| p.playing)
}

/// A tower in both games.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TowerPair {
    pub s3: BuildingId,
    pub s4: Id,
    pub(super) uid: u32,
    /// In this game it is real.
    pub real_in_s3: bool,
    /// Whose it is, counted from 1.
    pub owner: u8,
    /// Soldiers the guest had after the last tick.
    sent: Levels,
    /// Soldiers of a tower in Settlers IV that have fallen in Settlers III, but had to stay,
    /// because a tower there is not left empty.
    owed: u32,
}

/// A soldier in the open with enemies of the other game or their towers around, who stands in both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoldierPair {
    pub s3: MovableId,
    pub s4: Id,
    uid: u32,
    /// In this game he is real.
    pub real_in_s3: bool,
    /// Health that the guest had after the last tick, in thousandths.
    sent: u32,
}

/// Everything with one entry per cell is as both games had it last.
#[derive(Clone, Serialize, Deserialize)]
pub struct S3Link {
    pub pairs: Vec<TowerPair>,
    pub soldiers: Vec<SoldierPair>,
    land: Pieces<u8>,
    /// 0 nothing, [`TREE`], 2 and more: so many pieces of stone and one.
    nature: Pieces<u8>,
    in_the_way: Pieces<u8>,
    /// Of Settlers IV.
    terrain: Pieces<u8>,
    /// Of Settlers IV and Settlers III.
    heights: Pieces<[u8; 2]>,
    /// What Settlers IV has below the cells, and how much Settlers III has.
    resources: Pieces<[u8; 2]>,
    /// The land has been compared up to this state of both games. Not saved: comparing twice
    /// changes nothing.
    #[serde(skip)]
    seen: Option<((u32, u32), u32)>,
}

impl S3Link {
    /// `s3` has the land that [`super::s3_ground::of`] made; trees, stones and what is in the way
    /// come now.
    pub fn new(s3: &mut S3, s4: &mut Game) -> Self {
        let cells = s4.world.cells();
        let below = |i: usize| {
            let there = s4.world.resource[i];
            [there, resource_to_s3(there, s4.world.ground[i]).1]
        };
        let mut link = Self {
            pairs: Vec::new(),
            soldiers: Vec::new(),
            land: Pieces::of(0, cells),
            nature: Pieces::of(0, cells),
            in_the_way: Pieces::of(0, cells),
            terrain: s4.world.ground.clone(),
            heights: s4.world.height.iter().map(|&h| [h, height_to_s3(h)]).collect(),
            resources: (0..cells).map(below).collect(),
            seen: None,
        };
        link.all_rows(s3, s4);
        link
    }

    /// For a loaded match: does it belong to a map of so many cells?
    pub(super) fn fits(&self, cells: usize) -> bool {
        [self.land.len(), self.nature.len(), self.in_the_way.len(), self.terrain.len()] == [cells; 4]
            && [self.heights.len(), self.resources.len()] == [cells; 2]
    }

    fn all_rows(&mut self, s3: &mut S3, s4: &mut Game) {
        let towers = self.ground_of_towers(s4);
        for y in 0..s4.world.h {
            self.row(s3, s4, y, &towers);
        }
    }

    /// After a tick.
    pub fn run(&mut self, s3: &mut S3, s4: &mut Game, tick: u32) {
        self.towers(s3, s4, tick.is_multiple_of(PAIRING));
        self.soldiers(s3, s4);
        self.fights(s3, s4, tick);
        self.share_land(s3, s4);
        let towers = self.ground_of_towers(s4);
        for y in ((tick % SCAN as u32) as i32..s4.world.h).step_by(SCAN as usize) {
            self.row(s3, s4, y, &towers);
        }
        self.defeats(s3, s4);
        self.share_land(s3, s4);
        Self::tell_armies(s3, s4);
    }

    /// How strong the players of the other game are, for the computer players: of an army only
    /// those stand in both games who are near an enemy. Not saved, so a loaded match needs it, too.
    pub(super) fn tell_armies(s3: &mut S3, s4: &mut Game) {
        let mut of_s3 = vec![(0, 0); s3.players.len()];
        for m in s3.movables.iter().filter(|m| m.kind.is_soldier() && !s3.is_guest(m.player)) {
            if let Some((soldiers, fighters)) = of_s3.get_mut(usize::from(m.player)) {
                *soldiers += 1;
                *fighters += 2 + i32::from(m.kind.level());
            }
        }
        for player in 1..=s4.players.len() as u8 {
            if plays(s3, player) {
                let (soldiers, fighters) = of_s3[usize::from(player) - 1];
                s4.set_guest_army(player, soldiers, fighters);
            } else {
                s3.set_guest_army(player - 1, s4.soldiers_of(player));
            }
        }
    }

    // Towers

    fn owner_in_s4(s4: &Game, pair: &TowerPair) -> Option<u8> {
        s4.entities.get(pair.s4).filter(|e| e.alive && e.uid == pair.uid).map(|e| e.owner)
    }

    fn owner_in_s3(s3: &S3, id: BuildingId) -> Option<u8> {
        s3.buildings.get(id).map(|b| b.player + 1)
    }

    fn towers(&mut self, s3: &mut S3, s4: &mut Game, search: bool) {
        self.pairs.retain_mut(|pair| Self::still_stands(pair, s3, s4));
        if search {
            self.pair_towers_of_s4(s3, s4);
            self.pair_towers_of_s3(s3, s4);
        }
    }

    /// Brings both sides of a pair in line; `false`: there is nothing left of it.
    fn still_stands(pair: &mut TowerPair, s3: &mut S3, s4: &mut Game) -> bool {
        let (owner3, owner4) = match (Self::owner_in_s3(s3, pair.s3), Self::owner_in_s4(s4, pair)) {
            (Some(a), Some(b)) => (a, b),
            (Some(_), None) => {
                // (only if it is a guest's: a real one gets a new counterpart)
                s3.remove_guest_tower(pair.s3);
                return false;
            }
            (None, Some(_)) => {
                s4.remove_guest_tower(pair.s4);
                return false;
            }
            (None, None) => return false,
        };
        if pair.real_in_s3 {
            if !plays(s3, owner4) {
                // Taken by an attacker in Settlers IV.
                s3.guest_takes(pair.s3, owner4 - 1);
                *pair = TowerPair { real_in_s3: false, owner: owner4, sent: [0; 3], owed: 0, ..*pair };
            } else if owner3 != pair.owner {
                // One player of Settlers III took it from another.
                s4.remove_guest_tower(pair.s4);
                return false;
            }
        } else if plays(s3, owner3) {
            s4.guest_takes(pair.s4, owner3);
            *pair = TowerPair { real_in_s3: true, owner: owner3, sent: [0; 3], owed: 0, ..*pair };
        } else if owner4 != pair.owner || !s4.mil.towers.get(&pair.s4).is_some_and(|t| t.occupied) {
            s3.remove_guest_tower(pair.s3);
            return false;
        }
        true
    }

    /// Occupied towers of Settlers IV that Settlers III does not know yet.
    fn pair_towers_of_s4(&mut self, s3: &mut S3, s4: &mut Game) {
        let mut new = Vec::new();
        for (&id, tower) in &s4.mil.towers {
            let Some(e) = s4.entities.get(id).filter(|e| e.alive && e.uid == tower.uid) else { continue };
            if !tower.occupied || e.owner == 0 || plays(s3, e.owner) || self.pairs.iter().any(|p| p.s4 == id && p.uid == e.uid) {
                continue;
            }
            let Some(btype) = s4.entities.building(id).map(|b| b.btype) else { continue };
            let door = s4.door_offset(e.owner, btype);
            new.push((id, e.uid, e.owner, e.pos.offset(door.0, door.1), btype));
        }
        for (s4_id, uid, owner, door, btype) in new {
            let Some(id) = s3.add_guest_tower(owner - 1, building_for(btype), to_s3(door)) else { continue };
            self.pairs.push(TowerPair { s3: id, s4: s4_id, uid, real_in_s3: false, owner, sent: [0; 3], owed: 0 });
        }
    }

    /// Towers of Settlers III that hold land and that Settlers IV does not know yet.
    fn pair_towers_of_s3(&mut self, s3: &S3, s4: &mut Game) {
        let is_new = |b: &&Building| {
            b.kind.is_military() && !s3.is_guest(b.player) && s3.holds_land(b.id) && !self.pairs.iter().any(|p| p.s3 == b.id)
        };
        for b in s3.buildings.iter().filter(is_new).collect::<Vec<_>>() {
            let (owner, btype) = (b.player + 1, tower_for(b.kind));
            let door = s4.door_offset(owner, btype);
            let Some(tower) = s4.add_guest_tower(owner, btype, to_s4(b.door()).offset(-door.0, -door.1)) else { continue };
            let uid = s4.entities.get(tower).map_or(0, |e| e.uid);
            self.pairs.push(TowerPair { s3: b.id, s4: tower, uid, real_in_s3: true, owner, sent: [0; 3], owed: 0 });
        }
    }

    /// Cells on which a tower of both games stands in Settlers IV. There each game has its own.
    fn ground_of_towers(&self, s4: &Game) -> Vec<Pos> {
        let mut cells: Vec<Pos> = self.pairs.iter().flat_map(|p| s4.ground_of(p.s4)).collect();
        cells.sort_by_key(|c| (c.y, c.x));
        cells
    }

    // Soldiers

    fn soldiers(&mut self, s3: &mut S3, s4: &mut Game) {
        for pair in &mut self.pairs {
            if pair.real_in_s3 {
                Self::guest_in_s4(pair, s3, s4);
            } else {
                Self::guest_in_s3(pair, s3, s4);
            }
        }
    }

    fn guest_in_s4(pair: &mut TowerPair, s3: &mut S3, s4: &mut Game) {
        let now = s4.tower_troops(pair.s4);
        for level in 0..3 {
            for _ in now[level]..pair.sent[level] {
                let enemy = Self::enemy_at(s3, s4, pair);
                if let Some((by, from)) = enemy {
                    s3.attacked_by_guest(pair.s3, by, to_s3(from));
                }
                s3.defender_falls(pair.s3, next_best(level), enemy.map(|e| e.0));
            }
        }
        // The best ones, as many as there is room for.
        let (mut wanted, mut room) = (s3.tower_troops(pair.s3), s4.tower_room(pair.s4));
        for level in (0..3).rev() {
            wanted[level] = wanted[level].min(room);
            room -= wanted[level];
        }
        if wanted != now {
            s4.set_guest_troops(pair.s4, wanted);
        }
        pair.sent = s4.tower_troops(pair.s4);
    }

    /// Who attacks a tower of Settlers III in Settlers IV: the nearest soldier of an enemy (counted
    /// from 0) and where he is.
    fn enemy_at(s3: &S3, s4: &Game, pair: &TowerPair) -> Option<(u8, Pos)> {
        const NEAR: i32 = 12;
        let at = to_s4(s3.buildings.get(pair.s3)?.door());
        let read = s3.read()?;
        let fits = |e: &&wusel_game::entity::Entity| {
            e.alive && e.owner != 0 && e.pos.dist(at) <= NEAR && !read.same_team(e.owner - 1, pair.owner - 1)
        };
        let soldiers = s4.entities.iter().filter(|e| s4.entities.settler(e.id).is_some_and(|s| wusel_game::military::warrior_type(s.stype) != 0));
        soldiers.filter(fits).min_by_key(|e| (e.pos.dist(at), e.id)).map(|e| (e.owner - 1, e.pos))
    }

    fn guest_in_s3(pair: &mut TowerPair, s3: &mut S3, s4: &mut Game) {
        let now = s3.tower_troops(pair.s3);
        if !s3.is_under_attack(pair.s3) {
            pair.owed = 0;
        }
        for level in 0..3 {
            for _ in now[level]..pair.sent[level] {
                if !s4.defender_falls(pair.s4, next_best(level)) {
                    pair.owed += 1;
                }
            }
        }
        while pair.owed > 0 && s4.defender_falls(pair.s4, 0..3) {
            pair.owed -= 1;
        }
        let mut wanted = s4.tower_troops(pair.s4);
        let mut fallen = pair.owed;
        for there in &mut wanted {
            let less = fallen.min(*there);
            *there -= less;
            fallen -= less;
        }
        if wanted != now {
            s3.set_guest_troops(pair.s3, wanted);
        }
        pair.sent = s3.tower_troops(pair.s3);
    }

    // Soldiers in the open

    /// Whoever is near an enemy of the other game or his tower stands in both, so each side sees
    /// him coming and can attack by its own rules. The guest follows the real one, and his wounds are carried over.
    fn fights(&mut self, s3: &mut S3, s4: &mut Game, tick: u32) {
        self.soldiers.retain_mut(|pair| Self::carry_over(pair, s3, s4));
        if !tick.is_multiple_of(LOOK_OUT) {
            return;
        }
        let (in_s3, in_s4): (Vec<_>, Vec<_>) = {
            let here = s3.field_soldiers().map(|m| (m.id, m.player + 1, to_s4(m.pos), m.kind));
            let there = s4.field_soldiers().map(|(e, stype)| (e.id, e.owner, e.pos, (e.uid, stype)));
            (here.collect(), there.collect())
        };
        let near = |a: Pos, b: Pos, reach: i32| (a.y - b.y).abs() <= reach && a.dist(b) <= reach;
        let enemies = |a: u8, b: u8| s4.enemies(a, b);
        // Whether an enemy of the other game is so near.
        let meets = |player: u8, at: Pos, others: &[(u8, Pos)], reach: i32| {
            others.iter().any(|&(other, there)| near(at, there, reach) && enemies(player, other))
        };
        let places3: Vec<(u8, Pos)> = in_s3.iter().map(|s| (s.1, s.2)).collect();
        let places4: Vec<(u8, Pos)> = in_s4.iter().map(|s| (s.1, s.2)).collect();
        let towers = |real_in_s3: bool| -> Vec<(u8, Pos)> {
            let own = self.pairs.iter().filter(|p| p.real_in_s3 == real_in_s3);
            own.filter_map(|p| Some((p.owner, s4.entities.get(p.s4)?.pos))).collect()
        };
        let (towers3, towers4) = (towers(true), towers(false));
        let is_seen = |player: u8, at: Pos, others: &[(u8, Pos)], towers: &[(u8, Pos)], is_paired: bool| {
            let (reach, of_tower) = if is_paired { (FAR, FAR_TOWER) } else { (NEAR, NEAR_TOWER) };
            meets(player, at, others, reach) || meets(player, at, towers, of_tower)
        };
        let (mut stay, mut new3, mut new4) = (Vec::new(), Vec::new(), Vec::new());
        for &(id, player, at, kind) in &in_s3 {
            let is_paired = self.soldiers.iter().any(|p| p.real_in_s3 && p.s3 == id);
            if is_seen(player, at, &places4, &towers4, is_paired) {
                if is_paired { stay.push((true, id, 0)) } else { new3.push((id, player, at, kind)) }
            }
        }
        for &(id, player, at, (uid, stype)) in &in_s4 {
            let paired = self.soldiers.iter().find(|p| !p.real_in_s3 && p.s4 == id && p.uid == uid);
            if is_seen(player, at, &places3, &towers3, paired.is_some()) {
                match paired {
                    Some(p) => stay.push((false, p.s3, id)),
                    None => new4.push((id, uid, player, at, stype)),
                }
            }
        }
        self.soldiers.retain(|p| {
            let stays = stay.contains(&(p.real_in_s3, p.s3, if p.real_in_s3 { 0 } else { p.s4 }));
            if !stays && p.real_in_s3 {
                s4.remove_guest_soldier(p.s4);
            } else if !stays {
                s3.remove_guest_soldier(p.s3);
            }
            stays
        });
        for (id, player, at, kind) in new3 {
            let Some(there) = s4.add_guest_soldier(player, soldier_for_s4(kind), at) else { continue };
            let sent = s3.health_share(id).unwrap_or(1000);
            s4.set_health_share(there, sent, None);
            let uid = s4.entities.get(there).map_or(0, |e| e.uid);
            self.soldiers.push(SoldierPair { s3: id, s4: there, uid, real_in_s3: true, sent });
        }
        for (id, uid, player, at, stype) in new4 {
            let Some(there) = s3.add_guest_soldier(player - 1, soldier_for_s3(stype), to_s3(at)) else { continue };
            let sent = s4.health_share(id).unwrap_or(1000);
            s3.set_health_share(there, sent, None);
            self.soldiers.push(SoldierPair { s3: there, s4: id, uid, real_in_s3: false, sent });
        }
    }

    /// `false`: one of the two is gone, and now the other one as well.
    fn carry_over(pair: &mut SoldierPair, s3: &mut S3, s4: &mut Game) -> bool {
        let there = s4.entities.get(pair.s4).filter(|e| e.alive && e.uid == pair.uid).map(|e| (e.owner, e.pos));
        let here = s3.movables.get(pair.s3).map(|m| (m.player + 1, to_s4(m.pos)));
        let (Some((owner, in_s4)), Some((_, in_s3))) = (there, here) else {
            match (there.is_some(), here) {
                (true, None) if pair.real_in_s3 => s4.remove_guest_soldier(pair.s4),
                (true, None) => {
                    let by = Self::nearest_of_s3(s3, s4, there);
                    s4.set_health_share(pair.s4, 0, by);
                }
                (false, Some((player, at))) if pair.real_in_s3 => {
                    let by = Self::nearest_of_s4(s4, player, at);
                    s3.set_health_share(pair.s3, 0, by.map(|(p, at)| (p - 1, to_s3(at))));
                }
                (false, Some(_)) => s3.remove_guest_soldier(pair.s3),
                _ => {}
            }
            return false;
        };
        let (Some(share3), Some(share4)) = (s3.health_share(pair.s3), s4.health_share(pair.s4)) else { return false };
        let (full3, full4) = Self::full_points(pair, s3, s4);
        let [usual3, usual4] = s3.movables.get(pair.s3).map_or([1, 1], |m| usual_points(m.kind));
        if pair.real_in_s3 {
            let lost = in_points(pair.sent.saturating_sub(share4), full4, full3, [usual3, usual4]);
            let now = share3.saturating_sub(lost);
            if lost > 0 {
                let by = Self::nearest_of_s4(s4, owner, in_s3).map(|(p, at)| (p - 1, to_s3(at)));
                s3.set_health_share(pair.s3, now, by);
            }
            if now == 0 {
                s4.remove_guest_soldier(pair.s4);
                return false;
            }
            if now != share4 {
                s4.set_health_share(pair.s4, now, None);
            }
            pair.sent = s4.health_share(pair.s4).unwrap_or(now);
            s4.move_guest_soldier(pair.s4, in_s3);
        } else {
            let lost = in_points(pair.sent.saturating_sub(share3), full3, full4, [usual4, usual3]);
            let now = share4.saturating_sub(lost);
            if lost > 0 {
                let by = Self::nearest_of_s3(s3, s4, there);
                s4.set_health_share(pair.s4, now, by);
            }
            if now == 0 {
                s3.remove_guest_soldier(pair.s3);
                return false;
            }
            if now != share3 {
                s3.set_health_share(pair.s3, now, None);
            }
            pair.sent = s3.health_share(pair.s3).unwrap_or(now);
            s3.move_guest_soldier(pair.s3, to_s3(in_s4));
        }
        true
    }

    /// How many points of health the two of a pair have when they are whole, in Settlers III and
    /// in Settlers IV.
    fn full_points(pair: &SoldierPair, s3: &S3, s4: &Game) -> (i64, i64) {
        let there = s4.entities.get(pair.s4).zip(s4.entities.settler(pair.s4)).map_or(1, |(e, s)| s4.full_hp(e.owner, e.tribe, s.stype));
        (i64::from(s3.toughness(pair.s3)).max(1), i64::from(there).max(1))
    }

    /// Who has probably hit somebody of `player` at `at`: the nearest enemy of Settlers IV and
    /// where he stands.
    fn nearest_of_s4(s4: &Game, player: u8, at: Pos) -> Option<(u8, Pos)> {
        let enemies = s4.field_soldiers().map(|(e, _)| (e.pos.dist(at), e.id, e.owner, e.pos)).filter(|e| e.0 <= FAR && s4.enemies(e.2, player));
        enemies.min().map(|(_, _, owner, at)| (owner, at))
    }

    /// The same for somebody of Settlers IV and an enemy of Settlers III.
    fn nearest_of_s3(s3: &S3, s4: &Game, who: Option<(u8, Pos)>) -> Option<u8> {
        let (player, at) = who?;
        let enemies = s3.field_soldiers().map(|m| (to_s4(m.pos).dist(at), m.id, m.player + 1)).filter(|e| e.0 <= FAR && s4.enemies(e.2, player));
        enemies.min().map(|e| e.2)
    }

    // Land

    fn land_of_s4(s4: &Game, i: usize) -> u8 {
        match s4.world.owner[i] {
            0 => 0,
            owner if s4.world.flags[i] & flag::MILITARY != 0 => owner | HELD,
            owner => owner,
        }
    }

    fn land_of_s3(s3: &S3, i: usize) -> u8 {
        match s3.land_of(i) {
            Foreign { owner: None, .. } => 0,
            Foreign { owner: Some(owner), held } => (owner + 1) | if held { HELD } else { 0 },
        }
    }

    /// Until both games agree. Every round gives land only to those who can hold it, so a few
    /// are enough.
    fn share_land(&mut self, s3: &mut S3, s4: &mut Game) {
        const ROUNDS: u32 = 5;
        for _ in 0..ROUNDS {
            let now = (s3.land_version(), s4.mil.land_version);
            if self.seen == Some(now) {
                return;
            }
            self.seen = Some(now);
            let (mut for_s3, mut for_s4) = (Vec::new(), Vec::new());
            for i in 0..self.land.len() {
                let (in_s3, in_s4) = (Self::land_of_s3(s3, i), Self::land_of_s4(s4, i));
                if in_s3 == in_s4 {
                    self.land.set(i, in_s4);
                } else if in_s4 != self.land[i] {
                    self.land[i] = in_s4;
                    let owner = (in_s4 & !HELD).checked_sub(1);
                    for_s3.push((to_s3(s4.world.pos(i)), Foreign { owner, held: in_s4 & HELD != 0 }));
                } else {
                    self.land[i] = in_s3;
                    for_s4.push((s4.world.pos(i), in_s3 & !HELD, in_s3 & HELD != 0));
                }
            }
            if !for_s3.is_empty() {
                s3.set_foreign_land(&for_s3);
            }
            if !for_s4.is_empty() {
                s4.share_guest_land(&for_s4);
            }
        }
    }

    // The land itself, and what stands on it

    fn row(&mut self, s3: &mut S3, s4: &mut Game, y: i32, towers: &[Pos]) {
        let towers: Vec<i32> = {
            let from = towers.partition_point(|c| c.y < y);
            towers[from..].iter().take_while(|c| c.y == y).map(|c| c.x).collect()
        };
        let mut blocked = Vec::new();
        for x in 0..s4.world.w {
            let c = Pos::new(x, y);
            let i = s4.world.idx(c);
            self.surface(s3, s4, c, i);
            self.resource(s3, s4, c, i);
            self.trees_and_stones(s3, s4, c, i);
            let is_tower = towers.binary_search(&x).is_ok();
            if let Some(on) = self.obstacles(s3, s4, c, i, is_tower) {
                blocked.push((c, on));
            }
        }
        if !blocked.is_empty() {
            s4.block_for_guests(&blocked);
        }
    }

    fn surface(&mut self, s3: &mut S3, s4: &mut Game, c: Pos, i: usize) {
        let Some(land) = s3.land_mut() else { return };
        let (p, terrain) = (to_s3(c), s4.world.ground[i]);
        let before = self.terrain[i];
        self.terrain.set(i, terrain);
        if landscape(before) != landscape(terrain) {
            land.replace_landscape(p, landscape(terrain));
        }
        let now = [s4.world.height[i], land.height(p)];
        if now != self.heights[i] {
            if now[0] != self.heights[i][0] {
                land.set_height(p, height_to_s3(now[0]));
            } else {
                s4.guest_levels(c, height_to_s4(now[1]));
            }
            self.heights[i] = [s4.world.height[i], land.height(p)];
        }
    }

    /// Coal, ores and fish.
    fn resource(&mut self, s3: &mut S3, s4: &mut Game, c: Pos, i: usize) {
        let Some(land) = s3.land_mut() else { return };
        let p = to_s3(c);
        let now = [s4.world.resource[i], land.resource(p).1];
        if now == self.resources[i] {
            return;
        }
        if now[0] != self.resources[i][0] {
            let (kind, amount) = resource_to_s3(now[0], s4.world.ground[i]);
            land.set_resource(p, kind, amount);
        } else if resource_to_s3(now[0], s4.world.ground[i]).1 > 0 {
            s4.world.resource[i] = now[0] & 0xf0 | amount_to_s4(now[1]);
        }
        self.resources[i] = [s4.world.resource[i], land.resource(p).1];
    }

    /// What Settlers IV has on a cell, as [`S3Link::nature`], and whether a tree is grown.
    fn nature_of_s4(s4: &Game, i: usize) -> (u8, bool) {
        let (thing, stage, r) = (s4.world.deco[i], s4.world.deco_stage[i], s4.world.resource[i]);
        if r >> 4 == nature::RES_STONE >> 4 && r & 15 > 0 {
            ((r & 15).min(12) + 1, true)
        } else if thing != 0 && stage <= 3 && nature::is_tree(thing) {
            (TREE, stage == 3)
        } else {
            (0, true)
        }
    }

    fn trees_and_stones(&mut self, s3: &mut S3, s4: &mut Game, c: Pos, i: usize) {
        let Some(land) = s3.land_mut() else { return };
        let (p, before) = (to_s3(c), self.nature[i]);
        let in_s3 = match land.shared(p) {
            Shared::Nothing => 0,
            Shared::Tree { .. } => TREE,
            Shared::Stone(left) => left + 1,
        };
        if in_s3 == before && Self::nature_of_s4(s4, i).0 == before {
            return;
        }
        // Settlers III first: what its people have cut, hewn and planted.
        match (before, in_s3) {
            (TREE, TREE) => {}
            (TREE, _) => s4.guest_fells(c),
            (2.., _) => {
                for _ in in_s3.max(1)..before {
                    s4.gather_from(c);
                }
            }
            (_, TREE) => {
                s4.guest_clears(c);
                s4.plant_tree(c);
                if Self::nature_of_s4(s4, i).0 != TREE {
                    return; // (somebody stands there, so once more later)
                }
            }
            _ => {}
        }
        // Then what Settlers IV has.
        let (now, grown) = Self::nature_of_s4(s4, i);
        if now != in_s3 {
            land.set_shared(p, match now {
                0 => Shared::Nothing,
                TREE => Shared::Tree { grown },
                _ => Shared::Stone(now - 1),
            });
        }
        self.nature.set(i, now);
    }

    /// Answers whether a building of Settlers III is in the way of Settlers IV, if that has
    /// changed.
    fn obstacles(&mut self, s3: &mut S3, s4: &mut Game, c: Pos, i: usize, is_tower: bool) -> Option<bool> {
        let (p, before) = (to_s3(c), self.in_the_way[i]);
        // (what this link has put there itself does not count)
        let from_s4 = s4.world.flags[i] & flag::BLOCKED != 0
            && before & FROM_S3 == 0
            && !is_tower
            && ground::props(s4.world.ground[i]) & ground::BLOCKED == 0
            && self.nature[i] == 0
            && !s4.world.near_edge(c, 1);
        let building = s3.read().and_then(|r| r.building_at(p)).and_then(|id| s3.buildings.get(id));
        let building = building.filter(|b| !s3.is_guest(b.player)).map(|b| b.id);
        let land = s3.land_mut()?;
        if from_s4 != (before & FROM_S4 != 0) || (from_s4 && !land.is_blocked(p)) {
            land.set_obstacle(p, from_s4);
        }
        // (a tower has its counterpart there)
        let from_s3 = building.is_some_and(|id| !self.pairs.iter().any(|pair| pair.s3 == id)) && !from_s4 && land.is_blocked(p);
        if building.is_some() && before & BUILT_ON == 0 {
            s4.guest_clears(c);
        }
        let bit = |on: bool, bit: u8| if on { bit } else { 0 };
        self.in_the_way.set(i, bit(from_s4, FROM_S4) | bit(from_s3, FROM_S3) | bit(building.is_some(), BUILT_ON));
        (from_s3 != (before & FROM_S3 != 0)).then_some(from_s3)
    }

    // The end

    fn defeats(&mut self, s3: &mut S3, s4: &mut Game) {
        for player in 0..s3.players.len() as u8 {
            let (out3, out4) = (s3.players[usize::from(player)].lost, s4.defeated(player + 1));
            if s3.is_guest(player) {
                if out4 && !out3 {
                    s3.guest_is_defeated(player);
                }
            } else if out3 && !out4 {
                s4.mark_player_lost(i32::from(player) + 1);
            }
        }
    }

    /// For tests: where the two games do not agree.
    pub(super) fn check(&self, s3: &S3, s4: &Game) -> Vec<String> {
        let mut faults = Vec::new();
        for pair in &self.pairs {
            let there = (Self::owner_in_s3(s3, pair.s3), Self::owner_in_s4(s4, pair));
            if there != (Some(pair.owner), Some(pair.owner)) {
                faults.push(format!("{pair:?} belongs to {there:?}"));
            } else if pair.real_in_s3 != plays(s3, pair.owner) {
                faults.push(format!("{pair:?} is real in the wrong game"));
            }
        }
        for pair in &self.soldiers {
            let there = s4.entities.get(pair.s4).filter(|e| e.alive && e.uid == pair.uid).map(|e| e.owner);
            let here = s3.movables.get(pair.s3).map(|m| m.player + 1);
            if here.is_none() || here != there || here.is_some_and(|p| plays(s3, p)) != pair.real_in_s3 {
                faults.push(format!("{pair:?} belongs to {here:?} and {there:?}"));
            }
        }
        let guests = s3.movables.iter().filter(|m| s3.is_guest(m.player) && m.visible).count();
        let paired = self.soldiers.iter().filter(|p| !p.real_in_s3).count();
        if guests != paired {
            faults.push(format!("{guests} soldiers of guests in the open, {paired} known"));
        }
        let all = 0..s4.world.cells();
        let differs = all.filter_map(|i| {
            let there = (Self::land_of_s3(s3, i), Self::land_of_s4(s4, i));
            (there.0 != there.1).then(|| format!("{:?} is {:#x}'s in Settlers III and {:#x}'s in Settlers IV", s4.world.pos(i), there.0, there.1))
        });
        faults.extend(differs.take(5));
        faults
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_takes_the_same_points() {
        // 10 of 100 points: a tenth of 100, a twentieth of 200
        assert_eq!(in_points(100, 100, 100, [100, 100]), 100);
        assert_eq!(in_points(100, 100, 200, [100, 100]), 50);
        // who has 150 usually and meets those with 210 counts as if he had 180
        assert_eq!(in_points(50, 210, 150, [150, 210]), 58);
        assert_eq!(in_points(70, 150, 210, [210, 150]), 58);
        // twice the usual health is still twice the health
        assert_eq!(in_points(50, 210, 300, [150, 210]), 29);
        // no wound comes from nothing, and none is lost
        assert_eq!((in_points(0, 100, 100, [100, 100]), in_points(1, 1, 1000, [100, 100])), (0, 1));
        assert_eq!(in_points(1000, 200, 100, [100, 100]), 1000);
    }
}
