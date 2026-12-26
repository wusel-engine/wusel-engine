//! Tribes of several games on one map.
//!
//! The games run side by side with their own rules, and each knows all players. Who plays by the
//! rules of another game is a guest there (`wusel_s2::guests`, `wusel_s3::guests`,
//! `wusel_game::guests`): he owns land and military buildings, but nobody works for him.
//!
//! The map is one of Settlers IV, and that game is always there: it is the one the others are
//! connected with, each by a link of its own ([`Link`] for Settlers II, [`S3Link`] for Settlers
//! III). After every tick the links carry over what matters in the other game: land, military
//! buildings and their soldiers, trees and stones, who is out. Two games besides Settlers IV know
//! of each other through it, so their number does not matter.
//!
//! For Settlers II [`Grid`] says which node lies on which cells and `ground` what the land allows;
//! for Settlers III `s3_ground` does both.

mod grid;
mod ground;
mod link;
mod people;
pub(crate) mod s3_ground;
mod s3_link;
#[cfg(test)]
mod s3_tests;
#[cfg(test)]
mod tests;

pub use grid::{CELLS, Grid};
pub use link::{Link, Pair};
pub use people::{Somebody, What};
pub(crate) use s3_ground::{STEEPER, map_of_s3};
pub use s3_link::{S3Link, TowerPair};

use crate::save_layout;
use serde::{Deserialize, Serialize};
use wusel_formats_s3::map::StartGoods;
use wusel_game::game::{Command as S4Command, Game, MS_PER_TICK};
use wusel_game::grid::Pos;
use wusel_s2::State as S2;
use wusel_s2::geometry::Pt;
use wusel_s2::ground::Land;
use wusel_s2::notes::Note;
use wusel_s2::settings::{Control, PlayerSetup, Settings};
use wusel_s3::notify::Notice;
use wusel_s3::player::Player as S3Player;
use wusel_s3::state::{Options as S3Options, State as S3};
use wusel_stats::Changes;

#[derive(Clone)]
pub struct Mixed {
    pub s4: Game,
    pub(crate) s2: Option<S2>,
    pub(crate) s3: Option<(S3, S3Link)>,
    pub(crate) rest: Rest,
}

/// Everything besides the games and what belongs to Settlers III.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Rest {
    pub grid: Grid,
    /// Empty without Settlers II.
    pub link: Link,
    /// Milliseconds that Settlers IV is behind. Its ticks are longer.
    behind: u32,
    /// Orders for its next tick.
    orders: Vec<(u8, S4Command)>,
    /// So much more time passes for it than for the match, in percent. Since format 8; matches
    /// from before go on as they have begun.
    ahead: u32,
}

/// Who plays Settlers II and how. The others are [`Control::Guest`] there.
pub struct PartS2 {
    pub players: Vec<PlayerSetup>,
    pub settings: Settings,
    /// To the numbers of its buildings and units.
    pub changes: Changes,
}

/// Who plays Settlers III and how. The others do not play there
/// ([`Player::playing`](S3Player::playing)). Where they start says Settlers IV.
pub struct PartS3 {
    pub players: Vec<S3Player>,
    pub options: S3Options,
    pub seed: u64,
    pub goods: StartGoods,
    pub changes: Changes,
}

/// What has happened in the games besides Settlers IV during a tick.
#[derive(Default)]
pub(crate) struct News {
    pub s2: Vec<Note>,
    pub s3: Vec<Notice>,
}

/// Runs of Settlers III in a tick of 50 milliseconds.
const S3_STEPS: u32 = crate::S2_MS / wusel_s3::timer::SLICE;
/// So much more time than in the match passes for Settlers IV beside players of Settlers III, in
/// percent. Its settlements need longer to grow, and at the same pace the usual computer players
/// of Settlers III won most of the matches. Soldiers against soldiers the games are even.
const S4_AHEAD: u32 = 10;

impl Mixed {
    /// Begins a match on the map that `s4` stands on, where the players of the other games are
    /// guests. The numbers of Settlers IV have been changed already. `chosen`: the cells where
    /// people have chosen to begin; what stands there finds room close by.
    pub fn new(s4: Game, chosen: &[Option<Pos>], s2: Option<PartS2>, s3: Option<PartS3>) -> Result<Self, String> {
        let grid = Grid::new(s4.world.w, s4.world.h);
        let link = if s2.is_some() { Link::new(&grid) } else { Link::none() };
        let mut mixed = Self { s4, s2: None, s3: None, rest: Rest { grid, link, behind: 0, orders: Vec::new(), ahead: 0 } };
        if let Some(part) = s2 {
            mixed.begin_s2(part, chosen)?;
        }
        if let Some(part) = s3 {
            mixed.begin_s3(part);
            mixed.set_ahead(S4_AHEAD);
        }
        mixed.link();
        Ok(mixed)
    }

    pub(crate) fn set_ahead(&mut self, percent: u32) {
        self.rest.ahead = percent;
        self.s4.set_ahead(percent);
    }

    fn begin_s2(&mut self, part: PartS2, chosen: &[Option<Pos>]) -> Result<(), String> {
        let PartS2 { mut players, mut settings, changes } = part;
        let (s4, Rest { grid, link, .. }) = (&mut self.s4, &mut self.rest);
        // Everybody starts where Settlers IV has put him.
        settings.random_start = false;
        let land = Land::S2(ground::of(s4, grid));
        // Some maps have towers for a place that nobody took.
        for (n, player) in (1..).zip(&mut players) {
            if player.control == Control::Nobody && s4.mil.towers.keys().any(|&t| s4.entities.get(t).is_some_and(|e| e.owner == n)) {
                player.control = Control::Guest;
            }
        }
        let mut s2 = S2::new(land, &players, settings).map_err(|e| e.to_string())?;
        s2.set_numbers(&changes);
        link.all_nature(grid, &mut s2, s4);
        const CLOSE: u32 = 5;
        let place = |(i, p): (usize, &wusel_game::game::PlayerState)| {
            let node = grid.node(p.start);
            let fits = |p: &Pt| s2.castle_possible(*p);
            let near = || std::iter::once(node).chain(grid.size().rings(node, CLOSE).map(|r| r.0)).find(fits);
            Some(chosen.get(i).copied().flatten().and_then(|_| near()).unwrap_or(node))
        };
        let starts: Vec<Option<Pt>> = s4.players.iter().enumerate().map(place).collect();
        s2.start(&starts).map_err(|e| e.to_string())?;
        self.s2 = Some(s2);
        Ok(())
    }

    fn begin_s3(&mut self, part: PartS3) {
        let PartS3 { mut players, options, seed, goods, changes } = part;
        let s4 = &mut self.s4;
        for (player, there) in players.iter_mut().zip(&s4.players) {
            player.start = s3_ground::to_s3(there.start);
        }
        let mut s3 = S3::new(s3_ground::of(s4, seed), players, options, seed);
        s3.set_numbers(&changes);
        let link = S3Link::new(&mut s3, s4);
        let left_out = s3.with(|w| {
            let playing: Vec<u8> = (0..w.s.players.len() as u8).filter(|&p| w.s.players[usize::from(p)].playing).collect();
            playing.into_iter().flat_map(|p| wusel_s3::load::start_with_tower(w, p, goods)).collect::<Vec<_>>()
        });
        if let Some(left_out) = left_out.filter(|l| !l.is_empty()) {
            log::info!("no room for {} things at the start: {left_out:?}", left_out.len());
        }
        self.s3 = Some((s3, link));
    }

    fn link(&mut self) -> News {
        let tick = self.tick();
        let mut news = News::default();
        if let Some(s2) = &mut self.s2 {
            news.s2 = self.rest.link.run(&self.rest.grid, s2, &mut self.s4);
        }
        if let Some((s3, link)) = &mut self.s3 {
            link.run(s3, &mut self.s4, tick);
            news.s3 = s3.take_notices();
        }
        news
    }

    /// Ticks since the match began.
    pub(crate) fn tick(&self) -> u32 {
        match (&self.s2, &self.s3) {
            (Some(s2), _) => s2.now(),
            (_, Some((s3, _))) => s3.now / crate::S2_MS,
            _ => 0,
        }
    }

    /// Runs a tick of 50 milliseconds. The orders for the other games have been given already.
    pub(crate) fn step(&mut self, orders: impl IntoIterator<Item = (u8, S4Command)>) -> News {
        let guest = |game: &Game, player: u8| game.is_guest(player);
        let orders = orders.into_iter().filter(|(player, _)| !guest(&self.s4, *player));
        self.rest.orders.extend(orders);
        if let Some(s2) = &mut self.s2 {
            s2.step();
        }
        if let Some((s3, _)) = &mut self.s3 {
            for _ in 0..S3_STEPS {
                s3.step();
            }
        }
        self.rest.behind += crate::S2_MS * (100 + self.rest.ahead) / 100;
        while self.rest.behind >= MS_PER_TICK {
            self.rest.behind -= MS_PER_TICK;
            let orders = std::mem::take(&mut self.rest.orders);
            self.s4.step(&orders);
        }
        self.link()
    }

    pub fn s2(&self) -> Option<&S2> {
        self.s2.as_ref()
    }

    pub fn s3(&self) -> Option<&S3> {
        self.s3.as_ref().map(|(s3, _)| s3)
    }

    /// Does this player (counted from 1) play Settlers II?
    pub fn plays_s2(&self, player: u8) -> bool {
        self.s2().is_some_and(|s2| link::plays(s2, player))
    }

    /// Does this player (counted from 1) play Settlers III?
    pub fn plays_s3(&self, player: u8) -> bool {
        self.s3().is_some_and(|s3| s3_link::plays(s3, player))
    }

    /// Milliseconds since the last tick of Settlers IV, `passed` after the last one of the match,
    /// for smooth movements.
    pub fn since_s4(&self, passed: f32) -> f32 {
        self.rest.behind as f32 + passed * (100 + self.rest.ahead) as f32 / 100.0
    }

    /// Which node of Settlers II lies on which cells.
    pub fn grid(&self) -> &Grid {
        &self.rest.grid
    }

    /// The military buildings that stand in Settlers II and IV.
    pub fn pairs(&self) -> &[Pair] {
        &self.rest.link.pairs
    }

    /// Those that stand in Settlers III and IV.
    pub fn s3_pairs(&self) -> &[TowerPair] {
        self.s3.as_ref().map_or(&[], |(_, link)| &link.pairs)
    }

    /// For tests: what is not as it should be after a tick.
    pub fn check(&self) -> Vec<String> {
        let mut faults = Vec::new();
        if let Some(s2) = &self.s2 {
            faults.extend(s2.check());
            faults.extend(self.rest.link.check(&self.rest.grid, s2, &self.s4));
        }
        if let Some((s3, link)) = &self.s3 {
            faults.extend(link.check(s3, &self.s4));
        }
        faults
    }

    pub(crate) fn hash(&self) -> u64 {
        let rest = bincode::serialize(&self.rest).unwrap_or_default();
        let (s2, s3) = (self.s2.as_ref().map_or(0, S2::hash), self.s3.as_ref().map_or(0, |(s3, _)| s3.hash()));
        let hash = crate::fnv(s2 ^ self.s4.state_hash().rotate_left(1) ^ s3.rotate_left(2), &rest);
        match &self.s3 {
            Some((_, link)) => crate::fnv(hash, &bincode::serialize(link).unwrap_or_default()),
            None => hash,
        }
    }

    /// Settlers II and IV only: the form that releases up to 0.4.205 know, too.
    pub(crate) fn is_of_two(&self) -> bool {
        self.s2.is_some() && self.s3.is_none()
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let s2 = self.s2.as_ref().map(|s2| s2.save().expect("serialize game"));
        let s4 = (wusel_game::SAVE_FORMAT, bincode::serialize(&self.s4).expect("serialize game"));
        let rest = (save_layout::SAVE_FORMAT, bincode::serialize(&self.rest).expect("serialize match"));
        let bytes = match (s2, &self.s3) {
            (Some(s2), None) => bincode::serialize(&(s2, s4, rest)),
            (s2, s3) => {
                let s3: Option<(Vec<u8>, Vec<u8>)> =
                    s3.as_ref().map(|(s3, link)| (s3.save(), bincode::serialize(link).expect("serialize match")));
                bincode::serialize(&(s2, s4, rest, s3))
            }
        };
        bytes.expect("serialize match")
    }

    /// `of_two`: only Settlers II and IV, see [`Mixed::is_of_two`]. `ready` gives Settlers IV the
    /// rules back, which are not saved.
    pub(crate) fn from_bytes(bytes: &[u8], of_two: bool, ready: impl FnOnce(&mut Game)) -> Result<Self, String> {
        type Part = (u32, Vec<u8>);
        let bad = |e: bincode::Error| format!("reading the state: {e}");
        let (s2, (s4_format, s4), (format, rest), s3): (Option<Vec<u8>>, Part, Part, Option<(Vec<u8>, Vec<u8>)>) = if of_two {
            let (s2, s4, rest) = bincode::deserialize(bytes).map_err(bad)?;
            (Some(s2), s4, rest, None)
        } else {
            bincode::deserialize(bytes).map_err(bad)?
        };
        let s2 = s2.map(|s2| S2::load(&s2).map_err(|e| e.to_string())).transpose()?;
        let (mut s4, from) = wusel_game::save_layout::HISTORY.read::<Game>(&s4, s4_format)?;
        if let Some(from) = from {
            wusel_game::save_layout::upgrade(&mut s4, from.format);
        }
        let (rest, _) = save_layout::MIXED.read::<Rest>(&rest, format)?;
        let unfit = || Err("the maps of the games do not fit together".to_string());
        if rest.grid != Grid::new(s4.world.w, s4.world.h) || s2.as_ref().is_some_and(|s2| s2.world.size() != rest.grid.size()) {
            return unfit();
        }
        let s3 = match s3 {
            Some((s3, link)) => {
                let mut s3 = S3::load(&s3).map_err(|e| e.to_string())?;
                let (link, _) = save_layout::S3_LINK.read::<S3Link>(&link, format)?;
                if s3.size() != (s4.world.w, s4.world.h) || s3.land().is_none() || !link.fits(s4.world.cells()) {
                    return unfit();
                }
                S3Link::tell_armies(&mut s3, &mut s4);
                Some((s3, link))
            }
            None => None,
        };
        ready(&mut s4);
        s4.set_ahead(rest.ahead);
        Ok(Self { s2, s4, s3, rest })
    }
}
