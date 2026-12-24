// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rules know of the land. A game of The Settlers III alone uses
//! [`crate::land::S3Ground`]; a match that mixes games brings its own
//! implementation that translates.

use crate::arena::MovableId;
use crate::geo::Pos;
use crate::kinds::{Landscape, Passage, Resource};
use serde::{Deserialize, Serialize};

/// What grows or lies on the land and can be fetched. The place of a crop is
/// where it stands, not where its worker stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Crop {
    Tree,
    Stone,
    Corn,
    Wine,
    Rice,
    Hive,
    /// Two of the peoples from The Settlers IV.
    Agave,
    Sunflower,
}

/// Who stands on a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Standing {
    Nobody,
    /// A movable of this game.
    Own(MovableId),
    /// Somebody of another game; the number means something to the match only.
    Other(u32),
}

/// The land as the rules see it. Questions about places outside the map are
/// allowed: nothing is there, and nobody can go there.
pub trait Ground {
    fn size(&self) -> (i32, i32);

    /// The place `p` really is, on maps that go around; `None` outside.
    fn wrap(&self, p: Pos) -> Option<Pos>;

    fn inside(&self, p: Pos) -> bool {
        self.wrap(p).is_some()
    }

    // --- the surface ---

    fn height(&self, p: Pos) -> u8;
    fn landscape(&self, p: Pos) -> Landscape;
    /// Whether the landscapes around `p` allow this change.
    fn can_change(&self, p: Pos, to: Landscape) -> bool;
    /// Changes the landscape if its neighbours allow it.
    fn set_landscape(&mut self, p: Pos, to: Landscape);
    /// One stroke with the shovel: one step towards `height`, and flat.
    fn level(&mut self, p: Pos, height: u8);
    /// Somebody walked here; grass turns into a path when many do.
    fn tread(&mut self, p: Pos);

    // --- what is allowed on it ---

    /// Nobody can walk here.
    fn is_blocked(&self, p: Pos) -> bool;
    /// Nothing can be built or planted here.
    fn is_protected(&self, p: Pos) -> bool;
    fn set_blocked(&mut self, p: Pos, blocked: bool, protected: bool);
    fn set_protected(&mut self, p: Pos, protected: bool);
    /// Somebody is already on the way to work here.
    fn is_marked(&self, p: Pos) -> bool;
    fn set_marked(&mut self, p: Pos, marked: bool);

    /// What can move here if nothing stands in the way.
    fn passage(&self, p: Pos) -> Passage;
    /// A dock makes land out of water, and gives it back.
    fn set_passage(&mut self, p: Pos, passage: Passage);
    /// Whether the two places are on the same island, or, `by_sea`, in the
    /// same water.
    fn connected(&self, a: Pos, b: Pos, by_sea: bool) -> bool;

    // --- resources and nature ---

    fn resource(&self, p: Pos) -> (Resource, u8);
    fn set_resource(&mut self, p: Pos, resource: Resource, amount: u8);
    /// Takes one unit away; false when there is none of this kind.
    fn take_resource(&mut self, p: Pos, resource: Resource) -> bool;

    fn can_plant(&self, p: Pos, crop: Crop) -> bool;
    /// `time` is the growing time in percent of the usual one.
    fn plant(&mut self, p: Pos, crop: Crop, time: u32) -> bool;
    fn can_harvest(&self, p: Pos, crop: Crop) -> bool;
    fn harvest(&mut self, p: Pos, crop: Crop) -> bool;
    /// Sets a full-grown tree on fire, which spreads to others and leaves mud;
    /// false when there is none.
    fn burn_tree(&mut self, p: Pos) -> bool;
    /// Removes small things that are in the way of the shovel.
    fn clear(&mut self, p: Pos);

    // --- whose, and who ---

    /// The player who owns the place.
    fn owner(&self, p: Pos) -> Option<u8>;
    /// The rules tell the ground when a place changes hands.
    fn set_owner(&mut self, p: Pos, owner: Option<u8>);
    fn standing(&self, p: Pos) -> Standing;
    fn set_standing(&mut self, p: Pos, who: Standing);

    /// Time goes on: things grow and paths grow over. `now` is in
    /// milliseconds and rises by [`crate::timer::SLICE`] per call. A match
    /// with a shared land calls this once, not once per game.
    fn tick(&mut self, now: u32);
}
