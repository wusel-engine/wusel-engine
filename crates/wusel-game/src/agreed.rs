//! What people agree on before a match: peace until some minute, mines that never fail, ground
//! that stays as it is, allies on each other's ferries, what becomes of the land of somebody who
//! gives up. Nothing of it is in the original, and all of it is off when a value is zero.
//!
//! **Peace.** Until its minute nobody can hurt, rob or take anything from another side:
//! soldiers, towers, war machines and warships find no targets, spells against others are not
//! cast (and cost nothing), thieves and saboteurs have no work on foreign land, the Dark Tribe
//! catches nobody, and land that belongs to an enemy stays his, whatever tower is built beside
//! it. Everybody may still walk where he likes. With the **axis** he may not: a place belongs to
//! the side that began nearest to it, and until the peace ends nobody can send anybody to the
//! places of an enemy, build there or claim them. The **wall** (`wall.rs`) stops people, ships and
//! land on their way as well; only thieves get over it. War machines, warships and saboteurs may
//! have to wait longer than everybody else.
//!
//! [`Game::enemies`] says who is on another side, and computer players plan with it at any
//! time; [`Game::at_war`] says who may be attacked now.

use serde::{Deserialize, Serialize};

use crate::entity::{Id, Kind};
use crate::folk::Effect;
use crate::game::{BEAT, Game};
use crate::grid::Pos;
use crate::magic::spell;
use crate::military::{DARK_TRIBE, bt};
use crate::notices::Notice;
use crate::world::flag;

/// See the module. Part of `game::Tweaks`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreed {
    /// Nobody can attack before this minute.
    pub peace: u16,
    /// Until then every side stays on its part of the map.
    pub axis: bool,
    /// Mines: 1 find something as long as there is something, 2 never run out, 3 both.
    pub mines: u8,
    /// Fishers do not empty the waters.
    pub endless_fish: bool,
    /// 1: nothing is levelled, buildings stand on the ground as it is. 2: nobody treads paths
    /// into it either.
    pub ground: u8,
    /// Allies may board each other's ferries.
    pub allied_ferries: bool,
    /// Everybody in a group with a squad leader fights better. (In the original only those who
    /// joined before him: a box takes them row by row, so whoever stands below him does not.)
    pub leader_for_all: bool,
    /// Whose statistics a player sees before the end: 0 all, 1 those of his side, 2 his own.
    pub statistics: u8,
    /// What somebody who gives up leaves behind: 0 all of it, 1 ruins and free land, 2 his
    /// soldiers, towers and land to an ally. Besides [`TOWN_RESTS`], [`TRADES_AT_ONCE`],
    /// [`LEADER_AROUND`], [`PATHS_PLANTED`], [`COMPUTERS_PLANT_PATHS`] and [`GOODS_EARLY`]. (That was the last bit.)
    pub given_up: u8,
    /// Until the peace ends a wall keeps the sides apart ([`wall::TEAMS`](crate::wall::TEAMS),
    /// [`wall::OWN`](crate::wall::OWN), 0: there is none).
    pub wall: u8,
    /// War machines, warships and saboteurs wait so many more minutes after the peace.
    pub later: u8,
}

/// Added to [`Agreed::given_up`] (there savegames have room for it): the town of a player who has
/// lost stands still, see `rest.rs`.
pub const TOWN_RESTS: u8 = 4;
/// Added to [`Agreed::given_up`] for the same reason, though it has nothing to do with giving up:
/// people's diggers and builders are chosen all at once, like specialists.
pub const TRADES_AT_ONCE: u8 = 8;
/// Added to it as well: a squad leader helps everybody around him instead of his group, and stays behind them.
pub const LEADER_AROUND: u8 = 16;
/// Added to it as well: foresters plant on paved paths, which are gone then.
pub const PATHS_PLANTED: u8 = 32;
/// The same, but only those of computer players who keep going.
pub const COMPUTERS_PLANT_PATHS: u8 = 64;
/// Added to it as well: a finished house gets its goods at once, whether anybody works there or not.
pub const GOODS_EARLY: u8 = 128;

impl Agreed {
    /// What somebody who gives up leaves behind, without what is added to it.
    pub fn leaves(&self) -> u8 {
        self.given_up % TOWN_RESTS
    }

    /// The towns of beaten players stand still.
    pub fn town_rests(&self) -> bool {
        self.given_up & TOWN_RESTS != 0
    }

    /// Diggers and builders are chosen all at once (but not those of computer players).
    pub fn trades_at_once(&self) -> bool {
        self.given_up & TRADES_AT_ONCE != 0
    }

    /// Finished houses get their goods before anybody works there.
    pub fn goods_early(&self) -> bool {
        self.given_up & GOODS_EARLY != 0
    }

    /// Squad leaders help everybody around them.
    pub fn leader_around(&self) -> bool {
        self.given_up & LEADER_AROUND != 0
    }

    /// Whose foresters plant on paved paths: 0 nobody's, 1 those of computer players who keep going, 2 everybody's.
    pub fn paths_planted(&self) -> u8 {
        if self.given_up & PATHS_PLANTED != 0 { 2 } else { u8::from(self.given_up & COMPUTERS_PLANT_PATHS != 0) }
    }
}

/// Computer players set out so long before the peace ends, to be there in time.
pub(crate) const SET_OUT: u32 = 840;
/// The last minute of the peace is announced, and with a wall the fifth last.
const ANNOUNCED: [(u32, Notice); 2] = [(1, Notice::PeaceEnds), (5, Notice::PeaceSoon)];

impl Game {
    /// The first tick on which people can attack.
    pub fn peace_ends(&self) -> u32 {
        let ticks = u64::from(BEAT.minutes(self.tweaks.agreed.peace.into()));
        (ticks * u64::from(100 + self.ahead)).div_ceil(100) as u32
    }

    /// The first tick on which war machines, warships and saboteurs can do something, too.
    pub fn arms_from(&self) -> u32 {
        match self.peace_ends() {
            0 => 0,
            end => end.saturating_add(BEAT.minutes(self.tweaks.agreed.later.into()) * (100 + self.ahead) / 100),
        }
    }

    /// They still have to wait.
    pub fn arms_wait(&self) -> bool {
        self.tick < self.arms_from()
    }

    /// How long the peace still lasts, in ticks.
    pub fn peace_left(&self) -> u32 {
        self.peace_ends().saturating_sub(self.tick)
    }

    pub fn peace(&self) -> bool {
        self.peace_left() > 0
    }

    /// `a` may hurt, rob and take land from `b`.
    pub fn at_war(&self, a: u8, b: u8) -> bool {
        self.enemies(a, b) && !self.peace()
    }

    /// `p` is an enemy's land, or beyond the wall, and there is peace.
    pub fn spared(&self, player: u8, p: Pos) -> bool {
        self.peace() && self.world.inside(p) && (self.enemies(player, self.world.owner_at(p)) || self.beyond_wall(player, p))
    }

    /// `p` is land that must not become dark: that of somebody else than the Dark Tribe in peace.
    pub(crate) fn stays_green(&self, p: Pos) -> bool {
        let owner = self.world.owner_at(p);
        owner != 0 && self.peace() && self.tribe_of(owner) != DARK_TRIBE
    }

    /// The side (alliance) that began nearest to `p`.
    pub fn side_at(&self, p: Pos) -> Option<u8> {
        let here = (1u8..).zip(&self.players).filter(|&(i, q)| self.script.used(i.into()) && self.world.inside(q.start));
        here.min_by_key(|&(i, q)| (q.start.dist(p), i)).map(|(i, _)| self.alliance(i))
    }

    /// `p` is beyond the axis or the wall for `player`, and that counts now. (Not before the first
    /// tick: what a map gives to a player is theirs.)
    pub fn beyond_axis(&self, player: u8, p: Pos) -> bool {
        if self.wall_stands() {
            return self.beyond_wall(player, p);
        }
        self.tweaks.agreed.axis && self.tick > 0 && self.peace() && self.side_at(p).is_some_and(|side| side != self.alliance(player))
    }

    /// Spell `k` of `tribe` is one against others: there is none in peace.
    pub fn spell_against(tribe: u8, k: u8) -> bool {
        match crate::folk::effect(tribe, k) {
            Effect::Of(0, what) => matches!(what, spell::ATTACK | spell::SOLDIERS),
            Effect::Of(1, what) => matches!(what, spell::DEFENCE | spell::SOLDIERS | spell::SPECIAL),
            Effect::Of(2, what) => matches!(what, spell::DEFENCE | spell::ATTACK),
            Effect::Of(4, what) => what == spell::SOLDIERS,
            Effect::Pioneers | Effect::NoArrows => true,
            _ => false,
        }
    }

    /// Everybody hears of the last minute of the peace, and of its end.
    pub(crate) fn peace_tick(&mut self) {
        let end = self.peace_ends();
        if end == 0 || self.tick > self.arms_from() {
            return;
        }
        let soon = |n: u32| end == self.tick + BEAT.minutes(n) * (100 + self.ahead) / 100;
        let what = match ANNOUNCED.iter().find(|(n, what)| soon(*n) && (self.wall_stands() || *what != Notice::PeaceSoon)) {
            Some(&(_, what)) => what,
            None if self.tick == end => Notice::PeaceOver,
            None if self.tick == self.arms_from() => Notice::ArmsFree,
            None => return,
        };
        for p in 1..=self.players.len() as u8 {
            let at = self.players[usize::from(p) - 1].start;
            self.notice(p, at, what);
        }
    }

    /// `viewer` may look at the statistics of `other` now ([`Agreed::statistics`]).
    pub fn shows_statistics(&self, viewer: u8, other: u8) -> bool {
        match self.tweaks.agreed.statistics {
            _ if self.mil.winner.is_some() => true,
            1 => self.alliance(viewer) == self.alliance(other),
            2 => viewer == other,
            _ => true,
        }
    }

    /// `player` has given up: nobody listens to him any more.
    pub fn gave_up(&self, player: u8) -> bool {
        player != 0 && self.mil.players.get(usize::from(player) - 1).is_some_and(|p| p.gave_up)
    }

    /// `player` gives up: he has lost, and the others play on. What he had stays where it is,
    /// goes up in flames or goes to an ally ([`Agreed::given_up`]).
    pub(crate) fn give_up(&mut self, player: u8) {
        if !self.script.used(player.into()) || self.has_lost(player.into()) || self.mil.winner.is_some() {
            return;
        }
        let Some(p) = self.mil_player(player) else { return };
        p.gave_up = true;
        self.mark_player_lost(player.into());
        match self.tweaks.agreed.leaves() {
            1 => self.leave_ruins(player, 0, true),
            2 => {
                let heir = self.heir(player);
                self.leave_ruins(player, heir, true);
            }
            _ => {}
        }
    }

    /// `player` gives up for good: his houses fall and his land is free, whatever was agreed. Those who
    /// lived for him stay where they are and do nothing more ([`Game::stands`]).
    pub(crate) fn fall(&mut self, player: u8) {
        if !self.script.used(player.into()) || self.has_lost(player.into()) || self.mil.winner.is_some() {
            return;
        }
        let Some(p) = self.mil_player(player) else { return };
        (p.gave_up, p.stands) = (true, true);
        self.mark_player_lost(player.into());
        self.leave_ruins(player, 0, false);
        self.halt(player);
    }

    /// Nothing of `player` is left. If he still plays, he has given up by that.
    pub fn vanish(&mut self, player: u8) {
        if !self.script.used(player.into()) {
            return;
        }
        if !self.has_lost(player.into()) && self.mil.winner.is_none() {
            let Some(p) = self.mil_player(player) else { return };
            p.gave_up = true;
            self.mark_player_lost(player.into());
        }
        self.leave_ruins(player, 0, true);
    }

    /// The ally who is nearest to `player` and still plays (0: nobody).
    fn heir(&self, player: u8) -> u8 {
        let home = self.players[usize::from(player) - 1].start;
        let friends = (1..=self.players.len() as u8).filter(|&p| {
            p != player
                && self.script.used(p.into())
                && !self.has_lost(p.into())
                && !self.is_guest(p)
                && self.alliance(p) == self.alliance(player)
        });
        friends.min_by_key(|&p| (self.players[usize::from(p) - 1].start.dist(home), p)).unwrap_or(0)
    }

    /// Every house of `player` is gone, and `people`, too; what fights and the land go to `heir`, if
    /// there is one.
    fn leave_ruins(&mut self, player: u8, heir: u8, people: bool) {
        let all = |g: &Game| -> Vec<Id> { g.entities.of(player).filter(|e| e.alive && e.owner == player).map(|e| e.id).collect() };
        if heir != 0 {
            self.hand_over(heir, &all(self));
        }
        // (what every single house would have looked up or worked out again is done once for all: the
        // match stood still for a moment when a large town fell)
        if let Some(t) = self.tiling.as_mut() {
            t.hold();
        }
        // houses first: they let people out, who go next
        self.many_houses(|g| {
            for house in [true, false] {
                for id in all(g) {
                    let Some(e) = g.entities.get(id).filter(|e| e.alive && e.owner == player) else { continue };
                    match &e.kind {
                        Kind::Building(_) if house => g.burn_building(id),
                        Kind::Settler(_) | Kind::Vehicle(_) if !house && people => g.kill_entity(id, 0),
                        _ => {}
                    }
                }
            }
        });
        let mut changed = Vec::new();
        for i in 0..self.world.cells() {
            if self.world.owner[i] == player {
                self.world.owner[i] = heir;
                if heir == 0 {
                    self.world.flags[i] &= !flag::MILITARY;
                }
                changed.push(self.world.pos(i));
            }
        }
        // nobody comes any more for the goods that lie there, or brings some
        for pile in self.piles_on(&changed) {
            if let Some(p) = self.entities.pile_mut(pile) {
                (p.leaving, p.coming) = (0, 0);
            }
        }
        self.apply_owner_changes(&changed, &[]);
        if let Some(t) = self.tiling.as_mut() {
            t.catch_up(&self.world);
        }
    }

    /// Those of these that are soldiers, vehicles or towers belong to `heir` from now on.
    fn hand_over(&mut self, heir: u8, own: &[Id]) {
        for &id in own {
            let Some(e) = self.entities.get(id).filter(|e| e.alive) else { continue };
            match &e.kind {
                Kind::Building(b) if b.site.is_none() && bt::is_tower(b.btype) && self.mil.towers.contains_key(&id) => {
                    let (door, guard) = (self.mil.towers[&id].door, self.mil.towers[&id].guard);
                    let people: Vec<Id> = self.mil.towers[&id].slots.iter().copied().chain([door, guard]).collect();
                    self.entities.set_owner(id, heir);
                    for p in people.into_iter().filter(|&p| p != 0) {
                        self.entities.set_owner(p, heir);
                    }
                }
                Kind::Settler(_) if self.unit(id).is_some_and(|u| u.recruit.is_none()) => {
                    self.leave_groups(id);
                    self.entities.set_owner(id, heir);
                }
                Kind::Vehicle(v) if v.ready() => {
                    // (with whoever is aboard)
                    let aboard: Vec<Id> = v.passengers.iter().map(|p| p.0).collect();
                    self.leave_groups(id);
                    self.entities.set_owner(id, heir);
                    for p in aboard {
                        self.entities.set_owner(p, heir);
                    }
                }
                _ => {}
            }
        }
    }
}
