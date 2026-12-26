// SPDX-License-Identifier: GPL-3.0-or-later

//! For Settlers III: the questions a computer player asks about others and about hidden
//! things. For everything of its own it asks the rules, see [`View::reader`].
//!
//! | | |
//! |---|---|
//! | [`View`] | the match as one player may know it. **The only way to what a person could not know** |
//! | [`Known`] | what it has found out: ore by the signs of geologists, how many soldiers it saw |
//! | [`Places`] | places in order, to find the nearest one |
//! | [`Raster`] | numbers for the tiles of a part of the map: distances, sums over circles |

pub mod known;
pub mod places;
pub mod raster;
#[cfg(test)]
mod tests;

pub use known::Known;
pub use places::Places;
pub use raster::{Area, Raster};
use wusel_s3::building::Building;
use wusel_s3::fog;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::{Landscape, People, Resource};
use wusel_s3::land::S3Ground;
use wusel_s3::movable::Movable;
use wusel_s3::player::Player;
use wusel_s3::read::Reader;
use wusel_s3::state::State;

/// Milliseconds in a minute.
pub const MINUTE: u32 = 60_000;

/// The match as one player sees it. Players count from 0 here.
#[derive(Clone, Copy)]
pub struct View<'a> {
    reader: Reader<'a>,
    land: &'a S3Ground,
    me: u8,
    sees_all: bool,
    known: &'a Known,
}

impl<'a> View<'a> {
    /// `sees_all`: the whole map, ore and fish included. Else only what the player has seen,
    /// and what `known` remembers of it. `None`: nobody plays there.
    pub fn new(state: &'a State, me: u8, sees_all: bool, known: &'a Known) -> Option<Self> {
        state.players.get(usize::from(me)).filter(|p| p.playing)?;
        Some(Self { reader: state.read()?, land: state.land()?, me, sees_all, known })
    }

    /// All questions the rules can answer. They look through the fog: ask them only about what
    /// belongs to the player, or together with [`View::knows`] and [`View::sees`].
    pub fn reader(self) -> Reader<'a> {
        self.reader
    }

    pub fn state(self) -> &'a State {
        self.reader.s
    }

    /// For what grows and lies on the land. The same holds as for [`View::reader`].
    pub fn land(self) -> &'a S3Ground {
        self.land
    }

    pub fn me(self) -> u8 {
        self.me
    }

    pub fn sees_all(self) -> bool {
        self.sees_all
    }

    /// Prices, reach, strength: a match may have changed them.
    pub fn numbers(self) -> &'a wusel_s3::numbers::Numbers {
        self.state().numbers()
    }

    pub fn own(self) -> &'a Player {
        &self.state().players[usize::from(self.me)]
    }

    pub fn people(self) -> People {
        self.own().people
    }

    /// Milliseconds since the match began.
    pub fn now(self) -> u32 {
        self.state().now
    }

    pub fn size(self) -> (i32, i32) {
        self.land.size()
    }

    /// The player knows the land here.
    pub fn knows(self, p: Pos) -> bool {
        self.sees_all || self.reader.view(self.me, p) != fog::View::Unknown
    }

    /// The player knows any of the `count` tiles to the right from `p` on: at most 64, all of
    /// them on the map.
    pub fn knows_some(self, p: Pos, count: u32) -> bool {
        self.sees_all || self.reader.knows_some(self.me, p, count)
    }

    /// The player sees who is here now.
    pub fn sees(self, p: Pos) -> bool {
        self.sees_all || self.reader.view(self.me, p) == fog::View::Visible
    }

    /// What is in the ground, as far as the player can know: from geologists' signs, and fish
    /// may be wherever the water is shallow and nobody has fished in vain.
    /// `None`: nobody has looked.
    pub fn ore(self, p: Pos) -> Option<(Resource, u8)> {
        /// About what most waters have.
        const HOPE: u8 = 8;
        if self.sees_all {
            return Some(self.land.resource(p));
        }
        if self.land.landscape(p) == Landscape::Water1 && self.knows(p) {
            let is_empty = self.known.is_fished_out(p);
            return Some(if is_empty { (Resource::Nothing, 0) } else { (Resource::Fish, HOPE) });
        }
        self.known.ore(p)
    }

    /// So many tiles are like the one [`View::ore`] knows about: there are signs at every
    /// other tile of every other row only.
    pub fn tiles_per_sign(self, resource: Resource) -> u32 {
        if self.sees_all || resource == Resource::Fish { 1 } else { 4 }
    }

    /// Nobody has looked for ore at this place yet, and it would be worth it.
    pub fn is_unexamined(self, p: Pos) -> bool {
        let has_signs = p.x % 2 == 0 && p.y % 2 == 0;
        !self.sees_all && has_signs && self.land.landscape(p) == Landscape::Mountain && self.known.ore(p).is_none()
    }

    /// Everybody else who still plays.
    pub fn enemies(self) -> impl Iterator<Item = u8> + use<'a> {
        let players = self.state().players.iter().zip(0..);
        let others = players.filter(|(p, _)| p.takes_part() && !p.lost).map(|(_, i)| i);
        others.filter(move |&i| !self.reader.same_team(i, self.me))
    }

    /// The buildings of others that the player has seen.
    pub fn enemy_buildings(self) -> impl Iterator<Item = &'a Building> + use<'a> {
        let is_enemy = move |b: &&Building| !self.reader.same_team(b.player, self.me) && self.knows(b.pos);
        self.state().buildings.iter().filter(is_enemy)
    }

    /// The soldiers of others that the player sees now.
    pub fn enemy_soldiers(self) -> impl Iterator<Item = &'a Movable> + use<'a> {
        self.reader.enemy_soldiers(self.me).filter(move |m| self.sees(m.pos))
    }

    /// How many soldiers another player has, those in towers too. Without seeing everything:
    /// how many the player saw at once not too long ago, and one for each known tower.
    pub fn soldiers_of(self, player: u8) -> u32 {
        if self.sees_all {
            if let Some(soldiers) = self.state().guest_army(player) {
                return soldiers;
            }
            let is_soldier = |m: &&Movable| m.player == player && m.kind.is_soldier();
            return self.state().movables.iter().filter(is_soldier).count() as u32;
        }
        let is_tower = |b: &&Building| b.player == player && b.kind.is_military() && b.is_finished();
        self.known.soldiers(player) + self.enemy_buildings().filter(is_tower).count() as u32
    }
}
