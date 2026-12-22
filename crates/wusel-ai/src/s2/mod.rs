// SPDX-License-Identifier: GPL-3.0-or-later

//! For Settlers II: the questions a computer player asks, with plain names. Every question
//! can be used on its own.
//!
//! What belongs to the player himself is asked at the [`State`] or here. **Everything about
//! others and about hidden things goes through [`View`]**: it knows whether the computer
//! player may see the whole map or only what a person in its place could know, and nobody has
//! to think of that in more than one place.

pub mod known;
pub mod roads;
pub mod worth;

use crate::grid::Grid;
pub use known::Known;
use wusel_s2::buildings::military::Border;
use wusel_s2::data::{BuildingType, Good, HIT_POINTS, Job, Quality, RANKS, SOLDIERS, TROOPS};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Ground, Resource, ResourceKind};
use wusel_s2::object::{Kind, Object};
use wusel_s2::player::Player;
use wusel_s2::statistics::Stat;
use wusel_s2::visibility::{Fog, Seen};
use wusel_s2::{ObjId, State};

/// Frames in a minute at normal speed.
pub const MINUTE: u32 = 60_000 / wusel_s2::data::FRAME_MS;

/// The match as one player sees it. Players count from 0 here.
#[derive(Clone, Copy)]
pub struct View<'a> {
    state: &'a State,
    me: u8,
    sees_all: bool,
    known: &'a Known,
}

/// How strong two sides are, in hit points of their soldiers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Strength {
    pub ours: u32,
    pub theirs: u32,
}

/// Something that stands on a node, as far as it matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// Nothing that would be in the way of a field.
    Nothing,
    /// A tree that gives wood, now or when it has grown.
    Tree,
    Granite,
    Other,
}

/// So many soldiers fit into a building. For warehouses there is no limit; as many as in a
/// fortress is a guess.
pub fn troops_of(typ: BuildingType) -> u32 {
    match typ {
        BuildingType::Barracks => TROOPS[0],
        BuildingType::Guardhouse => TROOPS[1],
        BuildingType::Watchtower => TROOPS[2],
        _ => TROOPS[3],
    }
}

impl<'a> View<'a> {
    /// `sees_all`: the whole map, mines and fish included. Else only what the player has
    /// seen, and what `known` remembers of it.
    pub fn new(state: &'a State, me: u8, sees_all: bool, known: &'a Known) -> Self {
        Self { state, me, sees_all, known }
    }

    /// For what belongs to the player. For everything else there are questions here.
    pub fn state(self) -> &'a State {
        self.state
    }

    pub fn me(self) -> u8 {
        self.me
    }

    pub fn sees_all(self) -> bool {
        self.sees_all
    }

    pub fn own(self) -> &'a Player {
        &self.state.players[usize::from(self.me)]
    }

    pub fn size(self) -> Size {
        self.state.world.size()
    }

    pub fn distance(self, a: Pt, b: Pt) -> u32 {
        self.size().distance(a, b)
    }

    /// Frames since the match began.
    pub fn now(self) -> u32 {
        self.state.now()
    }

    pub fn minutes_played(self) -> u32 {
        self.now() / MINUTE
    }

    // Goods and people

    /// Goods that lie in the warehouses.
    pub fn in_stock(self, good: Good) -> u32 {
        self.warehouses().map(|w| self.state.warehouse(w).goods(good)).sum()
    }

    /// People who wait in the warehouses.
    pub fn people_in_stock(self, job: Job) -> u32 {
        self.warehouses().map(|w| self.state.warehouse(w).people(job)).sum()
    }

    /// All goods, those on the way and in workshops too.
    pub fn goods(self, good: Good) -> u32 {
        self.own().stock.goods[good.counted()]
    }

    /// All people, those at work too.
    pub fn people(self, job: Job) -> u32 {
        self.own().stock.people[job]
    }

    pub fn soldiers(self) -> u32 {
        SOLDIERS.iter().map(|&job| self.people(job)).sum()
    }

    pub fn soldiers_in_stock(self) -> u32 {
        SOLDIERS.iter().map(|&job| self.people_in_stock(job)).sum()
    }

    // Buildings

    pub fn warehouses(self) -> impl Iterator<Item = ObjId> + 'a {
        self.own().warehouses.iter().copied()
    }

    /// The military buildings, those too that still wait for their first soldier.
    pub fn military(self) -> impl Iterator<Item = ObjId> + 'a {
        self.own().military.iter().copied()
    }

    pub fn sites(self) -> impl Iterator<Item = ObjId> + 'a {
        self.own().sites.iter().copied()
    }

    /// Finished buildings of a kind, neither warehouses nor military ones.
    pub fn workplaces(self, typ: BuildingType) -> &'a [ObjId] {
        &self.own().usual[typ]
    }

    pub fn finished(self, typ: BuildingType) -> u32 {
        self.state.count_buildings(self.me, typ).0 as u32
    }

    pub fn under_construction(self, typ: BuildingType) -> u32 {
        self.state.count_buildings(self.me, typ).1 as u32
    }

    /// Is there one of the player's own, finished or not, at most so far away?
    pub fn own_near(self, typ: BuildingType, p: Pt, distance: u32) -> bool {
        let near = |id: &ObjId| self.distance(p, self.state.pos(*id)) <= distance;
        let own = self.own();
        let same = |id: &ObjId| self.state.building(*id).typ == typ;
        own.usual[typ].iter().any(near)
            || own.warehouses.iter().chain(&own.military).filter(|id| same(id)).any(near)
            || own.sites.iter().filter(|&&s| self.state.site(s).typ == typ).any(near)
    }

    /// Does the match have this building, and may the player order it?
    pub fn is_allowed(self, typ: BuildingType) -> bool {
        typ != BuildingType::Headquarters
            && self.state.settings.options.has_building(typ)
            && !self.own().forbidden.contains(&typ)
    }

    /// What stands on a node of the player's own land: a building or site and its kind.
    pub fn own_building(self, p: Pt) -> Option<BuildingType> {
        let object = self.object(p)?;
        object.node().filter(|n| n.player == self.me)?;
        match &object.kind {
            Kind::Building(b) => Some(b.typ),
            Kind::Site(s) => Some(s.typ),
            _ => None,
        }
    }

    pub fn own_flag(self, p: Pt) -> Option<ObjId> {
        self.state.flag_at(p).filter(|&f| self.state.node(f).player == self.me)
    }

    /// Of a building or site.
    pub fn flag_place(self, building: ObjId) -> Pt {
        self.size().neighbour(self.state.pos(building), Dir::SE)
    }

    /// The own building or site behind a flag.
    pub fn behind_flag(self, flag: Pt) -> Option<BuildingType> {
        self.own_building(self.size().neighbour(flag, Dir::NW))
    }

    // Land

    /// Nodes of land.
    pub fn land(self) -> u32 {
        self.land_of(self.me)
    }

    /// Nodes of land of any player; everybody can look that up in the statistics.
    pub fn land_of(self, player: u8) -> u32 {
        self.state.players[usize::from(player)].statistics.current[Stat::Country].max(0) as u32
    }

    pub fn is_own(self, p: Pt) -> bool {
        self.state.world.owner(p) == self.me + 1
    }

    /// Own land right at the border.
    pub fn is_border(self, p: Pt) -> bool {
        self.state.world.is_border(p, self.me + 1)
    }

    /// What the player can build here now.
    pub fn quality(self, p: Pt) -> Quality {
        self.state.quality(p, self.me)
    }

    /// Could the player put up a flag here?
    pub fn flag_fits(self, p: Pt) -> bool {
        self.quality(p) != Quality::Nothing
            && self.size().neighbours(p).iter().all(|&n| self.state.flag_at(n).is_none())
    }

    fn fog(self, p: Pt) -> &'a Fog {
        self.state.fog_with_allies(p, self.me)
    }

    pub fn sees(self, p: Pt) -> bool {
        self.sees_all || *self.fog(p) == Fog::Visible
    }

    /// Has the player ever seen this?
    pub fn has_seen(self, p: Pt) -> bool {
        self.sees_all || *self.fog(p) != Fog::Unseen
    }

    /// The owner, counted from 1; 0 for nobody and where that is not known.
    pub fn owner(self, p: Pt) -> u8 {
        match self.fog(p) {
            _ if self.sees_all => self.state.world.owner(p),
            Fog::Visible => self.state.world.owner(p),
            Fog::Remembered(memory) => memory.owner,
            Fog::Unseen => 0,
        }
    }

    fn object(self, p: Pt) -> Option<&'a Object> {
        self.state.object_at(p).and_then(|id| self.state.obj(id))
    }

    pub fn stands(self, p: Pt) -> Stands {
        const PINEAPPLE: u8 = 5;
        if self.sees(p) {
            return match self.object(p).map(|o| &o.kind) {
                None | Some(Kind::Fading(_) | Kind::Sign(..) | Kind::Skeleton(_)) => Stands::Nothing,
                Some(Kind::Decoration(d)) if d.size == 0 => Stands::Nothing,
                Some(Kind::Tree(tree)) if tree.kind != PINEAPPLE => Stands::Tree,
                Some(Kind::Granite(_)) => Stands::Granite,
                Some(_) => Stands::Other,
            };
        }
        match self.fog(p) {
            Fog::Remembered(memory) => match memory.object {
                None => Stands::Nothing,
                Some(Seen::Tree { kind, .. }) if kind != PINEAPPLE => Stands::Tree,
                Some(Seen::Granite { .. }) => Stands::Granite,
                Some(_) => Stands::Other,
            },
            _ => Stands::Other,
        }
    }

    /// What lies in the ground: the truth for those who see everything. A person knows it
    /// from the signs of the geologists, and hopes for fish wherever there is water.
    pub fn resource(self, p: Pt) -> Resource {
        if self.sees_all {
            return self.state.world.land.resource(p);
        }
        if let Some(found) = self.known.ore(self.size(), p) {
            return found;
        }
        let fish = self.has_seen(p) && self.state.world.is_water(p) && !self.known.is_fished_out(self.size(), p);
        if fish { Resource::new(ResourceKind::Fish, 1) } else { Resource::NOTHING }
    }

    /// Does the player know what lies in the ground here, be it nothing?
    pub fn is_surveyed(self, p: Pt) -> bool {
        self.sees_all || self.known.ore(self.size(), p).is_some()
    }

    // Others

    pub fn is_enemy(self, player: u8) -> bool {
        self.state.can_attack(self.me, player)
    }

    /// Military buildings, headquarters and harbours of others who can be attacked, as far as
    /// they can be seen, at most so far away.
    pub fn enemies_near(self, p: Pt, distance: u32) -> Vec<ObjId> {
        let mut near = self.military_near(p, distance);
        near.retain(|&id| self.is_enemy(self.state.node(id).player) && self.sees(self.state.pos(id)));
        near
    }

    pub fn is_enemy_near(self, p: Pt, distance: u32) -> bool {
        !self.enemies_near(p, distance).is_empty()
    }

    fn military_near(self, p: Pt, distance: u32) -> Vec<ObjId> {
        const SQUARE: u32 = 20;
        let mut near = self.state.world.military_near(p, distance.div_ceil(SQUARE) as u16);
        near.retain(|&id| self.distance(p, self.state.pos(id)) <= distance);
        near
    }

    /// Hit points of the soldiers in a building that holds land. Who does not see everything
    /// can only guess with others: it is full of soldiers of the middle rank.
    pub fn strength_of(self, building: ObjId) -> u32 {
        let state = self.state;
        let b = state.building(building);
        if self.sees_all || b.node.player == self.me {
            return if b.typ.is_military() {
                let job = |&id: &ObjId| match state.obj(id).map(|o| &o.kind) {
                    Some(Kind::Figure(figure)) => figure.job.rank(),
                    _ => None,
                };
                let ranks = state.military(building).troops.iter().filter_map(job);
                ranks.map(|rank| u32::from(HIT_POINTS[rank])).sum()
            } else {
                let count = |rank: usize| state.warehouse(building).people(SOLDIERS[rank]);
                (0..RANKS).map(|rank| count(rank) * u32::from(HIT_POINTS[rank])).sum()
            };
        }
        troops_of(b.typ) * u32::from(HIT_POINTS[RANKS / 2])
    }

    /// The soldiers in all buildings up to a distance.
    pub fn strength_near(self, p: Pt, distance: u32) -> Strength {
        let mut strength = Strength::default();
        for id in self.military_near(p, distance) {
            let owner = self.state.node(id).player;
            if self.state.is_ally(self.me, owner) {
                strength.ours += self.strength_of(id);
            } else if self.is_enemy(owner) && self.sees(self.state.pos(id)) {
                strength.theirs += self.strength_of(id);
            }
        }
        strength
    }

    /// Is a military building at the front (or at a sea from where somebody could come)?
    pub fn is_front(self, building: ObjId) -> bool {
        self.state.military(building).border != Border::Far
    }

    /// Animals a hunter could go for.
    pub fn game_near(self, p: Pt, distance: u32) -> impl Iterator<Item = Pt> + 'a {
        let state = self.state;
        self.size().disc(p, distance).filter(move |&q| {
            let is_animal = |id: &&ObjId| matches!(state.obj(**id).map(|o| &o.kind), Some(Kind::Animal(_)));
            self.sees(q) && state.world.figures(q).iter().find(is_animal).is_some_and(|&a| state.can_be_hunted(a))
        })
    }
}

#[cfg(test)]
mod tests;
