//! Where the settlements begin: where the map says, anywhere, or inside an
//! area of the team, chosen when everybody already sees the land (as in
//! Spring RTS and its successors).
//!
//! All of it happens before the rules begin: the [`Setup`] holds the places,
//! the lobby shares it, and [`Setup::begin`] moves the settlements there. So
//! it is the same for all games, and the matches themselves know nothing of it.
//!
//! Positions are nodes of the map (column, row), as its game counts them.

use crate::Rulebook;
use crate::setup::{MapData, Setup, Wish};
use serde::{Deserialize, Serialize};

/// A node of the map: column, row.
pub type Node = (u16, u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Kind {
    /// Where the map says.
    #[default]
    Map,
    /// Anywhere on the land. The host may set the places before the match.
    Free,
    /// Inside the area of the own team; a team without one may go anywhere
    /// outside those of the others.
    Areas,
}

/// A rectangle of nodes. On land without edges it may reach across them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
}

/// The land that belongs to a team until everybody has a place. A team may
/// have several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub team: u8,
    pub rect: Rect,
}

/// The part of a [`Setup`] about it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Starts {
    pub kind: Kind,
    pub areas: Vec<Area>,
    /// People choose on the land, when the match has been started.
    pub choose: bool,
    /// How long they have for it, in seconds; 0: until all are ready.
    pub time: u16,
    /// Nobody begins nearer than this to somebody else, in nodes.
    pub apart: u16,
    /// Others see only what the own team chooses.
    pub secret: bool,
    /// It is being chosen right now, with so many seconds left.
    pub now: Option<u16>,
}

/// Where a settlement of this map can begin, for pictures and quick answers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spots {
    pub width: u16,
    pub height: u16,
    /// The land has no edges.
    pub wraps: bool,
    /// By node, row by row: room for the first buildings.
    pub room: Vec<bool>,
}

/// Why somebody cannot begin there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum No {
    /// No room for the first buildings.
    Room,
    /// Outside the area of the team.
    Area,
    /// Too near to this player.
    Near(u8),
}

impl Spots {
    /// Looks at the whole land once; `None` for campaign missions.
    pub fn of(_map: &MapData, _book: &Rulebook) -> Result<Spots, String> {
        todo!("starts-rules")
    }
}

impl Setup {
    /// May `player` begin there? (also asked for every [`Wish::Start`])
    pub fn may_start(&self, _spots: &Spots, _player: u8, _at: Node) -> Result<(), No> {
        todo!("starts-rules")
    }

    /// The allowed place nearest to where somebody pointed.
    pub fn nearest_start(&self, _spots: &Spots, _player: u8, _at: Node) -> Option<Node> {
        todo!("starts-rules")
    }

    /// Areas that suit the map and the teams: halves, thirds or corners of the
    /// land with about the same room in each.
    pub fn suggest_areas(&mut self, _spots: &Spots) {
        todo!("starts-rules")
    }

    /// A place for everybody who has none yet: computer players and whoever did
    /// not choose in time. The same for the same `seed`.
    pub fn settle(&mut self, _spots: &Spots, _seed: u64) -> Result<(), String> {
        todo!("starts-rules")
    }

    /// The setup as somebody at `machine` may see it: with [`Starts::secret`]
    /// without the places of the other teams.
    pub fn seen_by(&self, _machine: u32) -> Setup {
        self.clone()
    }

    /// The land without anybody on it, to look at while choosing. Never ticks.
    pub fn empty_land(&self, _map: &MapData, _book: &Rulebook) -> Result<crate::Match, String> {
        todo!("starts-rules")
    }
}

/// Somebody points at the land.
pub fn wish(local: u8, at: Option<Node>) -> Wish {
    Wish::Start { local, at }
}
