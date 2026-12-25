//! What happens in one game and matters in the other.
//!
//! After every tick, in this order, on every machine alike:
//!
//! 1. Buildings: a military building stands in both games. In the game of its owner it is a
//!    real one, in the other one it belongs to a guest. When it is taken in a fight, the two
//!    change their parts; when it is gone, the other one goes too.
//! 2. Soldiers: who falls in one game falls in the other, and the guest gets as many as the
//!    real building has.
//! 3. Land: what a player holds in one game nobody can claim in the other.
//! 4. Trees, stones and what is in the way, a few rows of the map at a time.
//! 5. Who is out.

use super::grid::Grid;
use serde::{Deserialize, Serialize};
use wusel_game::entity::Id;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::military::bt;
use wusel_game::nature;
use wusel_game::world::{flag, ground};
use wusel_s2::ObjId;
use wusel_s2::State as S2;
use wusel_s2::data::{BuildingType, RANKS};
use wusel_s2::geometry::Pt;
use wusel_s2::ground::{Foreign, Ground};
use wusel_s2::guests::Nature;
use wusel_s2::notes::Note;
use wusel_s2::object::{Blocking, Kind};
use wusel_s2::settings::Control;
use wusel_threads::pieces::Pieces;

/// The whole map is looked through once in so many ticks (0.8 seconds).
const SCAN: u16 = 16;
/// Every so many ticks a building is looked for that has no counterpart yet.
const PAIRING: u32 = 5;
/// Blocks of stone a node shows at most.
const BLOCKS: u32 = Nature::MOST_BLOCKS as u32;

/// Soldiers by level, as Settlers IV has them.
type Levels = [u32; 3];

/// Ranks of Settlers II by level of Settlers IV: the usual one first.
const RANKS_OF: [&[usize]; 3] = [&[0, 1], &[2, 3], &[4]];

fn levels(ranks: [u32; RANKS]) -> Levels {
    RANKS_OF.map(|of| of.iter().map(|&r| ranks[r]).sum())
}

fn ranks(levels: Levels) -> [u32; RANKS] {
    let mut ranks = [0; RANKS];
    for (level, of) in RANKS_OF.iter().enumerate() {
        ranks[of[0]] = levels[level];
    }
    ranks
}

/// Who falls when it was one of `level`: his like, else a weaker one, else a stronger one.
fn next_best(level: usize) -> impl Iterator<Item = usize> {
    std::iter::once(level).chain((0..level).rev()).chain(level + 1..3)
}

fn tower_for(typ: BuildingType) -> u16 {
    match typ {
        BuildingType::Barracks | BuildingType::Guardhouse | BuildingType::Watchtower => bt::SMALL_TOWER,
        BuildingType::HarborBuilding => bt::BIG_TOWER,
        _ => bt::CASTLE,
    }
}

fn building_for(btype: u16) -> BuildingType {
    match btype {
        bt::SMALL_TOWER => BuildingType::Guardhouse,
        bt::BIG_TOWER => BuildingType::Watchtower,
        _ => BuildingType::Fortress,
    }
}

/// Does this player (counted from 1) play Settlers II? The others are guests there. In Settlers IV
/// those of a third game are guests, too.
pub fn plays(s2: &S2, player: u8) -> bool {
    let at = usize::from(player).wrapping_sub(1);
    s2.players.get(at).is_some_and(|p| p.is_used() && p.control != Control::Guest)
}

/// A military building in both games.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pair {
    pub s2: ObjId,
    pub s4: Id,
    uid: u32,
    /// In this game it is real.
    pub real_in_s2: bool,
    /// Whose it is, counted from 1.
    pub owner: u8,
    /// Soldiers the guest had after the last tick.
    sent: Levels,
    /// Soldiers of a tower in Settlers IV that have fallen in Settlers II, but had to stay,
    /// because a tower there is not left empty.
    owed: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Link {
    pub pairs: Vec<Pair>,
    /// Trees and blocks of stone on each node as both games had them last: 0 nothing,
    /// 1 a tree, 2 and more: so many blocks and one.
    nature: Pieces<u8>,
    /// Nodes on which a building of Settlers II blocks the cells.
    blocked: Pieces<bool>,
    /// The land has been compared up to this state of Settlers IV. Not saved: comparing
    /// twice changes nothing.
    #[serde(skip)]
    land: Option<u32>,
}

impl Link {
    pub fn new(grid: &Grid) -> Self {
        let nodes = grid.size().count();
        Self { pairs: Vec::new(), nature: Pieces::of(0, nodes), blocked: Pieces::of(false, nodes), land: None }
    }

    /// In a match without Settlers II.
    pub fn none() -> Self {
        Self { pairs: Vec::new(), nature: Pieces::default(), blocked: Pieces::default(), land: None }
    }

    /// Before the match begins: all trees and stones of the map.
    pub fn all_nature(&mut self, grid: &Grid, s2: &mut S2, s4: &mut Game) {
        for y in 0..grid.size().h {
            self.nature_of_row(grid, s2, s4, y);
        }
    }

    /// After a tick. Answers with the news of Settlers II, which come from the tick and
    /// from what is done here.
    pub fn run(&mut self, grid: &Grid, s2: &mut S2, s4: &mut Game) -> Vec<Note> {
        let now = s2.now();
        self.buildings(grid, s2, s4, now.is_multiple_of(PAIRING));
        self.soldiers(s2, s4);
        let mut news = Vec::new();
        self.share_land(grid, s2, s4, &mut news);
        for y in (0..grid.size().h).filter(|y| u32::from(y % SCAN) == now % u32::from(SCAN)) {
            self.nature_of_row(grid, s2, s4, y);
            self.obstacles_of_row(grid, s2, s4, y);
        }
        self.defeats(s2, s4);
        // Nothing may be left over: the news are not saved with the match.
        self.share_land(grid, s2, s4, &mut news);
        news
    }

    // Buildings

    fn tower_owner(s4: &Game, pair: &Pair) -> Option<u8> {
        s4.entities.get(pair.s4).filter(|e| e.alive && e.uid == pair.uid).map(|e| e.owner)
    }

    fn building_owner(s2: &S2, id: ObjId) -> Option<u8> {
        match &s2.obj(id)?.kind {
            Kind::Building(b) => Some(b.node.player + 1),
            _ => None,
        }
    }

    fn buildings(&mut self, grid: &Grid, s2: &mut S2, s4: &mut Game, search: bool) {
        let mut pairs = std::mem::take(&mut self.pairs);
        pairs.retain_mut(|pair| Self::still_stands(pair, s2, s4));
        self.pairs = pairs;
        if search {
            self.pair_towers(grid, s2, s4);
            self.pair_buildings(grid, s2, s4);
        }
    }

    /// Brings both sides of a pair in line; `false`: there is nothing left of it.
    fn still_stands(pair: &mut Pair, s2: &mut S2, s4: &mut Game) -> bool {
        let there = (Self::building_owner(s2, pair.s2), Self::tower_owner(s4, pair));
        let (owner2, owner4) = match there {
            (Some(a), Some(b)) => (a, b),
            (Some(_), None) => {
                // (only if it is a guest's: a real one gets a new counterpart)
                s2.remove_guest_building(pair.s2);
                return false;
            }
            (None, Some(_)) => {
                s4.remove_guest_tower(pair.s4);
                return false;
            }
            (None, None) => return false,
        };
        if pair.real_in_s2 {
            if !plays(s2, owner4) {
                // Taken by an attacker in Settlers IV.
                s2.guest_takes(pair.s2, owner4 - 1);
                if Self::building_owner(s2, pair.s2).is_none() {
                    // A headquarters is not taken but destroyed. The tower stays as a real one.
                    return false;
                }
                *pair = Pair { real_in_s2: false, owner: owner4, sent: [0; 3], owed: 0, ..*pair };
            } else if owner2 != pair.owner {
                // One player of Settlers II took it from another.
                s4.remove_guest_tower(pair.s4);
                return false;
            }
        } else if !s2.is_guest(owner2 - 1) {
            s4.guest_takes(pair.s4, owner2);
            *pair = Pair { real_in_s2: true, owner: owner2, sent: [0; 3], owed: 0, ..*pair };
        } else if owner4 != pair.owner || !s4.mil.towers.get(&pair.s4).is_some_and(|t| t.occupied) {
            s2.remove_guest_building(pair.s2);
            return false;
        }
        true
    }

    /// Occupied towers of Settlers IV that Settlers II does not know yet.
    fn pair_towers(&mut self, grid: &Grid, s2: &mut S2, s4: &mut Game) {
        let mut new = Vec::new();
        for (&id, tower) in &s4.mil.towers {
            let Some(e) = s4.entities.get(id).filter(|e| e.alive && e.uid == tower.uid) else { continue };
            if !tower.occupied || plays(s2, e.owner) || self.pairs.iter().any(|p| p.s4 == id && p.uid == e.uid) {
                continue;
            }
            let Some(btype) = s4.entities.building(id).map(|b| b.btype) else { continue };
            new.push((id, e.uid, e.owner, e.pos, btype));
        }
        for (s4_id, uid, owner, at, btype) in new {
            let Some(place) = s2.place_for_guest(grid.node(at)) else { continue };
            let id = s2.add_guest_building(building_for(btype), place, owner - 1);
            self.pairs.push(Pair { s2: id, s4: s4_id, uid, real_in_s2: false, owner, sent: [0; 3], owed: 0 });
        }
    }

    /// Occupied buildings of Settlers II that Settlers IV does not know yet.
    fn pair_buildings(&mut self, grid: &Grid, s2: &S2, s4: &mut Game) {
        for player in (0..s2.players.len() as u8).filter(|&p| !s2.is_guest(p)) {
            let own = &s2.players[usize::from(player)];
            for &id in own.warehouses.iter().chain(&own.military) {
                let building = s2.building(id);
                if !building.holds_land() || self.pairs.iter().any(|p| p.s2 == id) {
                    continue;
                }
                let at = grid.cell(s2.pos(id));
                let Some(tower) = s4.add_guest_tower(player + 1, tower_for(building.typ), at) else { continue };
                let uid = s4.entities.get(tower).map_or(0, |e| e.uid);
                let owner = player + 1;
                self.pairs.push(Pair { s2: id, s4: tower, uid, real_in_s2: true, owner, sent: [0; 3], owed: 0 });
            }
        }
    }

    // Soldiers

    fn soldiers(&mut self, s2: &mut S2, s4: &mut Game) {
        for pair in &mut self.pairs {
            if pair.real_in_s2 {
                Self::guest_in_s4(pair, s2, s4);
            } else {
                Self::guest_in_s2(pair, s2, s4);
            }
        }
    }

    fn guest_in_s4(pair: &mut Pair, s2: &mut S2, s4: &mut Game) {
        let now = s4.tower_troops(pair.s4);
        for level in 0..3 {
            for _ in now[level]..pair.sent[level] {
                s2.defender_falls(pair.s2, next_best(level).flat_map(|l| RANKS_OF[l].iter().copied()));
            }
        }
        // The best ones, as many as there is room for.
        let (mut wanted, mut room) = (levels(s2.troops_by_rank(pair.s2)), s4.tower_room(pair.s4));
        for level in (0..3).rev() {
            wanted[level] = wanted[level].min(room);
            room -= wanted[level];
        }
        if wanted != now {
            s4.set_guest_troops(pair.s4, wanted);
        }
        pair.sent = s4.tower_troops(pair.s4);
    }

    fn guest_in_s2(pair: &mut Pair, s2: &mut S2, s4: &mut Game) {
        let now = levels(s2.troops_by_rank(pair.s2));
        if !s2.is_under_attack(pair.s2) {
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
            s2.set_guest_troops(pair.s2, ranks(wanted));
        }
        pair.sent = levels(s2.troops_by_rank(pair.s2));
    }

    // Land

    /// Until both games agree. Every round gives land only to those who can hold it, so a few
    /// are enough.
    fn share_land(&mut self, grid: &Grid, s2: &mut S2, s4: &mut Game, news: &mut Vec<Note>) {
        const ROUNDS: u32 = 4;
        for _ in 0..ROUNDS {
            let known = s4.mil.land_version;
            if self.land != Some(known) {
                self.land = Some(known);
                Self::land_of_s4(grid, s2, s4);
            }
            let notes = s2.take_notes();
            let nodes = notes.iter().filter_map(|n| if let Note::LandChanged { nodes } = n { Some(nodes) } else { None });
            let changes = nodes.flatten().flat_map(|&p| Self::land_of_node(grid, s2, p));
            // (what becomes free is not that of a third game)
            let changes: Vec<(Pos, u8)> = changes.filter(|&(c, owner)| owner != 0 || plays(s2, s4.world.owner_at(c))).collect();
            news.extend(notes);
            if !changes.is_empty() {
                s4.set_guest_land(&changes);
            }
            if self.land == Some(s4.mil.land_version) {
                return;
            }
        }
    }

    /// The cells of a node for Settlers IV: a player of Settlers II has them, or they are free.
    fn land_of_node(grid: &Grid, s2: &S2, p: Pt) -> Vec<(Pos, u8)> {
        let owner = match s2.world.owner(p) {
            0 => 0,
            owner if s2.is_guest(owner - 1) => 0,
            owner => owner,
        };
        grid.cells(p).map(|c| (c, owner)).collect()
    }

    fn land_of_s4(grid: &Grid, s2: &mut S2, s4: &Game) {
        let mut changes = Vec::new();
        for p in grid.size().points() {
            let mut found = Foreign::NOBODY;
            for c in grid.cells(p) {
                let i = s4.world.idx(c);
                let owner = s4.world.owner[i];
                if owner == 0 || found.held || plays(s2, owner) {
                    continue;
                }
                let held = s4.world.flags[i] & flag::MILITARY != 0;
                if held || found.owner == 0 {
                    found = Foreign { owner, held };
                }
            }
            if found != s2.world.land.foreign_owner(p) {
                changes.push((p, found));
            }
        }
        s2.set_foreign_land(&changes);
    }

    // Trees and stones

    fn nature_of_row(&mut self, grid: &Grid, s2: &mut S2, s4: &mut Game, y: u16) {
        let size = grid.size();
        for x in 0..size.w {
            let p = Pt::new(x, y);
            if !grid.has_land(p) {
                continue;
            }
            let i = size.index(p);
            self.nature.set(i, Self::nature_of(grid, s2, s4, p, self.nature[i]));
        }
    }

    /// Trees and stones of a node, `before` as both games had them last. Answers with what
    /// both have now.
    fn nature_of(grid: &Grid, s2: &mut S2, s4: &mut Game, p: Pt, before: u8) -> u8 {
        const TREE: u8 = 1;
        let there = s2.nature_at(p);
        // Settlers II first: what its people have cut, hewn and planted.
        match (before, there) {
            (0 | TREE, Nature::Tree) => {}
            (TREE, _) => {
                let tree = Self::trees(grid, s4, p).min_by_key(|&(c, grown)| (!grown, c.dist(grid.cell(p))));
                if let Some((c, _)) = tree {
                    s4.guest_fells(c);
                }
            }
            (2.., _) => {
                let left = if let Nature::Granite(blocks) = there { u32::from(blocks) } else { 0 };
                for _ in left..u32::from(before) - 1 {
                    let Some((c, _)) = Self::stones(grid, s4, p).next() else { break };
                    s4.gather_from(c);
                }
            }
            _ => {}
        }
        if before != TREE && there == Nature::Tree {
            let free = grid.cells(p).find(|&c| {
                let i = s4.world.idx(c);
                s4.world.free(c) && s4.world.deco[i] == 0 && s4.world.pile[i] == 0 && !ground::is_water(s4.world.ground[i])
            });
            if let Some(c) = free {
                s4.plant_tree(c);
            }
            return TREE;
        }
        // Then what Settlers IV has.
        let stones: u32 = Self::stones(grid, s4, p).map(|(_, amount)| amount).sum();
        let mut trees = Self::trees(grid, s4, p);
        let wanted = match (stones, there) {
            (1.., _) => Nature::Granite(stones.min(BLOCKS) as u8),
            // (one that grows in both games stays one)
            (_, Nature::Tree) if trees.next().is_some() => Nature::Tree,
            (_, Nature::Tree) => Nature::Nothing,
            _ if trees.any(|(_, grown)| grown) => Nature::Tree,
            _ => Nature::Nothing,
        };
        drop(trees);
        if there != wanted && (there != Nature::Other || wanted != Nature::Nothing) && !s2.set_nature(p, wanted) {
            return 0;
        }
        match wanted {
            Nature::Tree => TREE,
            Nature::Granite(blocks) => blocks + 1,
            _ => 0,
        }
    }

    /// Trees of Settlers IV on a node that are not felled, and whether they are grown.
    fn trees<'a>(grid: &Grid, s4: &'a Game, p: Pt) -> impl Iterator<Item = (Pos, bool)> + use<'a> {
        grid.cells(p).filter_map(|c| {
            let i = s4.world.idx(c);
            let stage = s4.world.deco_stage[i];
            (s4.world.deco[i] != 0 && stage <= 3 && nature::is_tree(s4.world.deco[i])).then_some((c, stage == 3))
        })
    }

    /// Heaps of stone of Settlers IV on a node, with what is left of them.
    fn stones<'a>(grid: &Grid, s4: &'a Game, p: Pt) -> impl Iterator<Item = (Pos, u32)> + use<'a> {
        grid.cells(p).filter_map(|c| {
            let r = s4.world.resource[s4.world.idx(c)];
            (r >> 4 == nature::RES_STONE >> 4 && r & 15 > 0).then_some((c, u32::from(r & 15)))
        })
    }

    // In the way

    fn obstacles_of_row(&mut self, grid: &Grid, s2: &mut S2, s4: &mut Game, y: u16) {
        let size = grid.size();
        let (mut for_s2, mut for_s4) = (Vec::new(), Vec::new());
        for x in 0..size.w {
            let p = Pt::new(x, y);
            if !grid.has_land(p) {
                continue;
            }
            let blocking = Self::blocked_in_s4(grid, s2, s4, p);
            let i = size.index(p);
            // (what this link has blocked there itself does not count)
            let blocking = if self.blocked[i] { Blocking::None } else { blocking };
            if s2.world.land.obstacle(p) != blocking {
                for_s2.push((p, blocking));
            }
            let there = s2.object_at(p).and_then(|id| s2.obj(id));
            let building = there.is_some_and(|o| match &o.kind {
                Kind::Building(b) => !s2.is_guest(b.node.player),
                Kind::Site(_) | Kind::Extension(_) => true,
                _ => false,
            });
            if building != self.blocked[i] {
                self.blocked[i] = building;
                if building {
                    grid.cells(p).for_each(|c| s4.guest_fells(c));
                }
                for_s4.extend(grid.cells(p).map(|c| (c, building)));
            }
        }
        if !for_s2.is_empty() {
            s2.set_obstacles(&for_s2);
        }
        if !for_s4.is_empty() {
            s4.block_for_guests(&for_s4);
        }
    }

    /// Do buildings, rocks and the like of Settlers IV leave no way over this node? Trees and
    /// stones stand in both games, water and swamp are known from the land.
    fn blocked_in_s4(grid: &Grid, s2: &S2, s4: &Game, p: Pt) -> Blocking {
        let blocks = |c: Pos| {
            let i = s4.world.idx(c);
            let thing = s4.world.deco[i];
            // (the counterpart of a building of Settlers II takes up more room than it)
            let counterpart = s4.world.flags[i] & flag::BUILDING != 0 && plays(s2, s4.world.owner[i]);
            s4.world.flags[i] & flag::BLOCKED != 0
                && !counterpart
                && ground::props(s4.world.ground[i]) & ground::BLOCKED == 0
                && !(thing != 0 && (nature::is_tree(thing) || nature::stone_size(thing).is_some()))
                && !s4.world.near_edge(c, 1)
        };
        let count = grid.cells(p).filter(|&c| blocks(c)).count();
        if count >= 5 || grid.cells(p).next().is_some_and(blocks) { Blocking::Single } else { Blocking::None }
    }

    // The end

    fn defeats(&mut self, s2: &mut S2, s4: &mut Game) {
        for player in 0..s2.players.len() as u8 {
            if !s2.players[usize::from(player)].is_used() {
                continue;
            }
            let (out2, out4) = (s2.players[usize::from(player)].defeated, s4.defeated(player + 1));
            if s2.is_guest(player) {
                if out4 && !out2 {
                    s2.guest_is_defeated(player);
                }
            } else if out2 && !out4 {
                s4.mark_player_lost(i32::from(player) + 1);
            }
        }
    }

    /// For tests: where the two games do not agree.
    pub(super) fn check(&self, grid: &Grid, s2: &S2, s4: &Game) -> Vec<String> {
        let mut faults = Vec::new();
        for pair in &self.pairs {
            let there = (Self::building_owner(s2, pair.s2), Self::tower_owner(s4, pair));
            if there != (Some(pair.owner), Some(pair.owner)) {
                faults.push(format!("{pair:?} belongs to {there:?}"));
            } else if pair.real_in_s2 != plays(s2, pair.owner) {
                faults.push(format!("{pair:?} is real in the wrong game"));
            }
        }
        for p in grid.size().points() {
            let owner = s2.world.owner(p);
            let mut held = 0;
            for c in grid.cells(p) {
                let i = s4.world.idx(c);
                let there = s4.world.owner[i];
                if s4.world.flags[i] & flag::MILITARY != 0 && !plays(s2, there) {
                    held = there;
                }
                if there != owner && (plays(s2, owner) || plays(s2, there)) {
                    faults.push(format!("{p:?} is {owner}'s, but {c:?} is {there}'s"));
                }
            }
            if held != 0 && (owner == 0 || plays(s2, owner)) {
                faults.push(format!("{p:?} is {owner}'s, but player {held} holds land there"));
            }
        }
        faults
    }
}
