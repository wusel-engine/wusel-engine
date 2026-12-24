//! Where the settlements begin: where the map says, anywhere, or inside an
//! area of the team, chosen when everybody already sees the land (as in
//! Spring RTS and its successors).
//!
//! All of it happens before the rules begin: the [`Setup`] holds the places,
//! the lobby shares it, and [`Setup::begin`] moves the settlements there. So
//! it is the same for all games, and the matches themselves know nothing of it.
//!
//! Positions are nodes of the map (column, row), as its game counts them.

mod look;
mod settle;
#[cfg(test)]
mod tests;

use crate::setup::{MapData, Setup, Wish};
use crate::{GameId, Rulebook};
use look::has;
use serde::{Deserialize, Serialize};
use wusel_s2::geometry::{Pt, Size};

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
    /// outside those of the others. ([`Setup::teams`] has the numbers: people
    /// without a team have one of their own.)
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
    /// Nobody begins nearer than this to somebody else, in nodes. (Never so
    /// near that one settlement would stand on the land of the other.)
    pub apart: u16,
    /// Others see only what the own team chooses.
    pub secret: bool,
    /// It is being chosen right now, with so many seconds left (0 as well if
    /// there is no limit: `time` is 0).
    pub now: Option<u16>,
}

/// Nodes along the side of a square of [`Spots::worth`].
pub const SQUARE: u16 = 8;

/// Where a settlement of this map can begin, for pictures and quick answers.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Spots {
    /// Whose map it is: that tells how its rows lie.
    pub game: GameId,
    pub width: u16,
    pub height: u16,
    /// The land has no edges.
    pub wraps: bool,
    /// By node, row by row: room for the first buildings.
    pub room: Vec<bool>,
    /// By square of [`SQUARE`] nodes, row by row: how good it is to live there
    /// (room, wood, stone, mountains, water).
    pub worth: Vec<u8>,
    /// Where the map puts its players.
    pub own: Vec<Option<Node>>,
}

/// Why somebody cannot begin there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum No {
    /// No room for the first buildings.
    Room,
    /// Outside the area of the team.
    Area,
    /// Too near to this player; 0: to somebody whose place is a secret.
    Near(u8),
}

/// About the land that somebody begins with, in nodes.
struct Home {
    /// How far it is good to have wood, stones and so on.
    reach: i32,
    /// Two settlements closer than this would stand on each other's land.
    apart: u16,
    /// Where the second and third building come, and in how many thousandths of
    /// that land there must be room.
    close: i32,
    room: u32,
}

fn home(game: GameId) -> Home {
    match game {
        GameId::S3 | GameId::S4 => Home { reach: 32, apart: 48, close: 16, room: 300 },
        // (its own rules only want room for the castle)
        GameId::S1 => Home { reach: 10, apart: 14, close: 0, room: 0 },
        GameId::S2 => Home { reach: 10, apart: 14, close: 5, room: 120 },
        GameId::Wl => Home { reach: 10, apart: 20, close: 5, room: 120 },
    }
}

impl Spots {
    /// Looks at the whole land once.
    pub fn of(map: &MapData, book: &Rulebook) -> Result<Spots, String> {
        Spots::with_rules(map, map.game(), book)
    }

    /// The same for a match with the rules of another game ([`Setup::rules`]).
    pub fn with_rules(map: &MapData, rules: GameId, book: &Rulebook) -> Result<Spots, String> {
        let mut setup = Setup::for_map(map, "", "", Vec::new())?;
        setup.set_rules(rules);
        Spots::of_land(map, &setup.empty_land(map, book)?)
    }

    /// The same if [`Setup::empty_land`] has been made already.
    pub fn of_land(map: &MapData, land: &crate::Match) -> Result<Spots, String> {
        let own = look::starts(map, land)?;
        let game = if matches!(land.part, crate::Part::Wl(_)) { GameId::Wl } else { map.game() };
        let land = look::all(land);
        let wraps = matches!(game, GameId::S1 | GameId::S2 | GameId::Wl);
        let home = home(game);
        let sites = look::Sums::new(&land, wraps, has::SITE);
        let least = ((2 * home.close + 1).pow(2) as u32 * home.room).div_ceil(1000);
        let width = i32::from(land.width);
        let room = land.nodes.iter().enumerate().map(|(i, node)| {
            let at = (i as i32 % width, i as i32 / width);
            node & has::START != 0 && sites.around(at, home.close) >= least
        });
        Ok(Spots {
            game,
            width: land.width,
            height: land.height,
            wraps,
            room: room.collect(),
            worth: look::worth(&land, wraps, home.reach),
            own,
        })
    }

    /// The nodes of the games that lie like those of Settlers II.
    fn size(&self) -> Option<Size> {
        let (w, h) = (self.width, self.height);
        match self.game {
            GameId::S2 | GameId::Wl => Some(Size::new(w, h)),
            GameId::S1 => Some(Size::leaning(w, h, h / 2 % w.max(1))),
            GameId::S3 | GameId::S4 => None,
        }
    }

    /// Steps from one node to another.
    pub fn distance(&self, a: Node, b: Node) -> u32 {
        match self.size() {
            Some(size) => size.distance(Pt::new(a.0, a.1), Pt::new(b.0, b.1)),
            None => wusel_game::grid::hex_dist(i32::from(b.0) - i32::from(a.0), i32::from(b.1) - i32::from(a.1)).unsigned_abs(),
        }
    }

    /// Room for the first buildings?
    pub fn has_room(&self, (x, y): Node) -> bool {
        x < self.width && y < self.height && self.room.get(self.index((x, y))).is_some_and(|r| *r)
    }

    /// Room there or not more than `steps` away?
    pub fn room_within(&self, at: Node, steps: u32) -> bool {
        self.has_room(at) || steps > 0 && self.nearest(at, |_| true).is_some_and(|n| self.distance(at, n) <= steps)
    }

    fn index(&self, (x, y): Node) -> usize {
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    /// Does the node lie in the rectangle, which may reach across the edges?
    pub fn inside(&self, rect: &Rect, (x, y): Node) -> bool {
        let across = |v: i32, from: u16, length: u16| (i32::from(from)..i32::from(from) + i32::from(length)).contains(&v);
        let (x, y, w, h) = (i32::from(x), i32::from(y), i32::from(self.width), i32::from(self.height));
        if !self.wraps {
            return across(x, rect.left, rect.width) && across(y, rect.top, rect.height);
        }
        let shift = i32::from(self.size().map_or(0, |s| s.shift));
        (0..2).any(|round| {
            // (the same node seen from one land further up)
            let x = (x - round * shift).rem_euclid(w.max(1));
            across(y + round * h, rect.top, rect.height) && (across(x, rect.left, rect.width) || across(x + w, rect.left, rect.width))
        })
    }

    /// The nearest node with room.
    pub fn nearest_room(&self, at: Node) -> Option<Node> {
        self.nearest(at, |_| true)
    }

    /// The nearest of the nodes with room that `fits` allows.
    fn nearest(&self, at: Node, mut fits: impl FnMut(Node) -> bool) -> Option<Node> {
        let (h, mut best) = (i32::from(self.height), None::<(u32, Node)>);
        // row by row away from there, as every row is a step at least
        for step in 0..h {
            if best.is_some_and(|(d, _)| d < step as u32) {
                break;
            }
            let rows = [i32::from(at.1) + step, i32::from(at.1) - step];
            for y in rows.into_iter().take(if step == 0 { 1 } else { 2 }) {
                let y = if self.wraps { y.rem_euclid(h) } else { y };
                if !(0..h).contains(&y) {
                    continue;
                }
                let start = y as usize * usize::from(self.width);
                let row = &self.room[start..start + usize::from(self.width)];
                for x in (0..self.width).filter(|x| row[usize::from(*x)]) {
                    let node = (x, y as u16);
                    let distance = self.distance(at, node);
                    if best.is_none_or(|b| (distance, node) < b) && fits(node) {
                        best = Some((distance, node));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }
}

/// What a player may do, to ask for many nodes.
struct Allowed<'a> {
    spots: &'a Spots,
    /// His areas; those of others if he has none.
    areas: Vec<Rect>,
    in_own: bool,
    others: Vec<(u8, Node)>,
    apart: u32,
}

impl Allowed<'_> {
    fn at(&self, node: Node) -> Result<(), No> {
        if !self.spots.has_room(node) {
            return Err(No::Room);
        }
        if self.areas.iter().any(|r| self.spots.inside(r, node)) != self.in_own {
            return Err(No::Area);
        }
        match self.others.iter().find(|(_, there)| self.spots.distance(*there, node) < self.apart) {
            Some((player, _)) => Err(No::Near(*player)),
            None => Ok(()),
        }
    }
}

impl Setup {
    /// People begin elsewhere than the map says.
    pub fn starts_chosen(&self) -> bool {
        self.starts.kind != Kind::Map && !self.campaign
    }

    /// Does the player begin at a chosen place? Not if nobody does, and not who
    /// can only be where the map has him: the Dark Tribe with its own land.
    pub fn chooses_start(&self, player: u8) -> bool {
        let of_map = |p: &crate::setup::Place| p.fixed && p.tribe.is_some_and(|t| !t.game.tribes().contains(&t.number));
        self.starts_chosen() && self.taken(player) && self.place(player).is_some_and(|p| !of_map(p))
    }

    /// Before the match begins: a place for everybody who needs one, and for
    /// nobody else.
    pub(crate) fn complete_starts(&mut self, map: &MapData, book: &Rulebook, seed: u64) -> Result<(), String> {
        // in Settlers I people choose during the match, unless they have to keep to their land
        let in_match = map.game() == GameId::S1 && self.starts.kind == Kind::Free && !self.starts.choose;
        let needs = |s: &Setup, n: u8| s.chooses_start(n) && !(in_match && s.place(n).is_some_and(|p| p.computer.is_none()));
        for n in 1..=self.places.len() as u8 {
            if !self.chooses_start(n) {
                self.places[usize::from(n) - 1].at = None;
            }
        }
        if self.players().iter().any(|&n| needs(self, n) && self.places[usize::from(n) - 1].at.is_none()) {
            let spots = Spots::of_land(map, &self.empty_land(map, book)?)?;
            self.settle_these(&spots, seed, needs)?;
        }
        Ok(())
    }

    /// Where everybody begins: the chosen places, else those of the map.
    pub(crate) fn begins(&self, own: &[Option<Node>]) -> Vec<Option<Node>> {
        let of_map = |n: usize| own.get(n).copied().flatten();
        self.places.iter().enumerate().map(|(n, p)| p.at.filter(|_| self.starts_chosen() || self.repeat.mirrored).or_else(|| of_map(n))).collect()
    }

    /// Where the player begins, as far as it is known.
    fn begins_at(&self, spots: &Spots, player: u8) -> Option<Node> {
        if self.chooses_start(player) { self.place(player)?.at } else { *spots.own.get(usize::from(player) - 1)? }
    }

    fn allowed<'a>(&self, spots: &'a Spots, player: u8) -> Allowed<'a> {
        let team = self.teams().get(usize::from(player).wrapping_sub(1)).copied();
        let areas: &[Area] = if self.starts.kind == Kind::Areas { &self.starts.areas } else { &[] };
        let in_own = areas.iter().any(|a| Some(a.team) == team);
        let areas = areas.iter().filter(|a| (Some(a.team) == team) == in_own).map(|a| a.rect).collect();
        let others = self.players().into_iter().filter(|n| *n != player);
        let others = others.filter_map(|n| Some((n, self.begins_at(spots, n)?))).collect();
        Allowed { spots, areas, in_own, others, apart: self.starts.apart.max(home(spots.game).apart).into() }
    }

    /// May `player` begin there? (also asked for every [`Wish::Start`])
    pub fn may_start(&self, spots: &Spots, player: u8, at: Node) -> Result<(), No> {
        self.allowed(spots, player).at(at)
    }

    /// The allowed place nearest to where somebody pointed.
    pub fn nearest_start(&self, spots: &Spots, player: u8, at: Node) -> Option<Node> {
        let allowed = self.allowed(spots, player);
        spots.nearest(at, |node| allowed.at(node).is_ok())
    }

    /// The setup as somebody at `machine` may see it: with [`Starts::secret`]
    /// without the places of the other teams.
    pub fn seen_by(&self, machine: u32) -> Setup {
        let mut seen = self.clone();
        if !self.starts.secret || self.starts.kind == Kind::Map {
            return seen;
        }
        let teams = self.teams();
        let team = |player: u8| teams.get(usize::from(player).wrapping_sub(1)).copied();
        let own: Vec<_> = self.players_of(machine).into_iter().filter_map(team).collect();
        for (place, team) in seen.places.iter_mut().zip(&teams) {
            place.at = place.at.filter(|_| own.contains(team));
        }
        seen
    }

    /// The land without anybody on it, to look at while choosing. Never ticks.
    pub fn empty_land(&self, map: &MapData, book: &Rulebook) -> Result<crate::Match, String> {
        look::empty(self, map, book)
    }
}

/// Somebody points at the land.
pub fn wish(local: u8, at: Option<Node>) -> Wish {
    Wish::Start { local, at }
}
