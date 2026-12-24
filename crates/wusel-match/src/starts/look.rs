//! What the land of each game offers to somebody who wants to begin there. [`empty`] makes the
//! land, [`all`] looks at every node of it once.

use super::{Node, SQUARE};
use crate::{GameId, Match, Part, Rulebook, Scenery, Wl, options};
use crate::setup::{MapData, Setup};
use wusel_formats_s1::map::World;
use wusel_formats_s3::map::MapFile as S3Map;
use wusel_formats_wl::map::Map as WlMap;
use wusel_formats_s2::Map as S2Map;
use wusel_game::game::Game;
use wusel_s2::ground::{Ground as _, ResourceKind, Use};
use wusel_s2::settings as s2;
use wusel_s3::ground::Ground as _;

/// What is on a node, as bits.
pub(super) mod has {
    /// The first building fits there.
    pub const START: u8 = 1;
    /// Other buildings can come there, as far as one node tells.
    pub const SITE: u8 = 2;
    pub const WOOD: u8 = 4;
    pub const STONE: u8 = 8;
    pub const MOUNTAIN: u8 = 16;
    pub const WATER: u8 = 32;
}

/// The nodes of a land, row by row.
pub(super) struct Land {
    pub width: u16,
    pub height: u16,
    pub nodes: Vec<u8>,
}

/// The land of a map before anybody has come.
pub(super) fn empty(setup: &Setup, map: &MapData, book: &Rulebook) -> Result<Match, String> {
    let text = |e: &dyn std::fmt::Display| e.to_string();
    let nobody = |game: GameId| -> (Vec<s2::PlayerSetup>, s2::Settings) {
        let level = wusel_s2::first::Level { supplies: 0, growth: 0 };
        let player = s2::PlayerSetup {
            control: s2::Control::Nobody,
            nation: crate::setup::S2_NATIONS[0],
            team: None,
            first: (game == GameId::S1).then_some(level),
        };
        let mut settings = s2::Settings { exploration: s2::Exploration::Disabled, objective: s2::Objective::None, ..Default::default() };
        options::apply_s2(&setup.options, &mut settings);
        settings.exploration = s2::Exploration::Disabled;
        settings.random_start = false;
        (vec![player; setup.places.len().clamp(1, wusel_s2::loader::MAX_PLAYERS)], settings)
    };
    let changes = |game| setup.changes_for(game).cloned().unwrap_or_default();
    let (of_map, converted) = (map, setup.converted(map, book)?);
    let mut land: Match = match converted.as_ref().unwrap_or(map) {
        MapData::S4(m) => Game::empty_land(m, book.s4_with(setup.changes_for(GameId::S4))?).map_err(|e| text(&e))?.into(),
        MapData::S2(m) => s2_land(m, nobody(GameId::S2), &changes(GameId::S2))?,
        MapData::S1(world) => s1_land(world, nobody(GameId::S1), &changes(GameId::S2), &changes(GameId::S1))?,
        MapData::S3(m) => s3_land(m, setup)?,
        MapData::Wl(m) => wl_land(m, book)?,
    };
    if let (MapData::S2(m), Some(_)) = (of_map, &converted) {
        land.scenery = Scenery::beside_widelands(m).map_err(|e| text(&e))?;
    }
    land.set_colors(setup.places.iter().map(|p| p.color).collect());
    Ok(land)
}

fn s2_land(map: &S2Map, (players, settings): (Vec<s2::PlayerSetup>, s2::Settings), changes: &wusel_stats::Changes) -> Result<Match, String> {
    let state = wusel_s2::State::from_map_at(map, &[], &players, settings, changes).map_err(|e| e.to_string())?;
    let mut land = Match::from(state);
    land.scenery = Scenery::of(map).map_err(|e| e.to_string())?;
    Ok(land)
}

fn s1_land(
    world: &World,
    (players, settings): (Vec<s2::PlayerSetup>, s2::Settings),
    second: &wusel_stats::Changes,
    first: &wusel_stats::Changes,
) -> Result<Match, String> {
    Ok(wusel_s2::State::from_world(&world.map(), &[], &players, settings, second, first).map_err(|e| e.to_string())?.into())
}

fn s3_land(map: &S3Map, setup: &Setup) -> Result<Match, String> {
    let mut rules = Default::default();
    options::apply_s3(&setup.options, &mut rules);
    Ok(wusel_s3::load::empty(map, rules).map_err(|e| e.to_string())?.into())
}

fn wl_land(map: &WlMap, book: &Rulebook) -> Result<Match, String> {
    let nobody = vec![None; map.info.players.len()];
    Ok(Wl::new(book.wl("")?, map, &nobody, 0)?.into())
}

/// Where the map puts its players.
pub(super) fn starts(map: &MapData, land: &Match) -> Result<Vec<Option<Node>>, String> {
    let node = |(x, y): (u32, u32)| Some((u16::try_from(x).ok()?, u16::try_from(y).ok()?));
    Ok(match map {
        MapData::S4(m) => m.players().map_err(|e| e.to_string())?.iter().map(|p| node(p.start)).collect(),
        MapData::S3(m) => m.players().map_err(|e| e.to_string())?.iter().map(|p| node((p.start_x, p.start_y))).collect(),
        MapData::S2(m) => match &land.part {
            // (Widelands moves some of them a little)
            Part::Wl(g) => (1..=m.start_positions().len()).map(|n| g.players.get(n)?.home.map(|p| (p.x, p.y))).collect(),
            _ => m.start_positions(),
        },
        MapData::Wl(m) => m.starting_positions.clone(),
        MapData::S1(_) => Vec::new(),
    })
}

/// Looks at every node of an empty land.
pub(super) fn all(land: &Match) -> Land {
    match &land.part {
        Part::S4(g) => s4(g),
        Part::Mixed(m) => s4(&m.s4),
        Part::S2(g) => s2(g),
        Part::S3(g) => s3(g),
        Part::Wl(g) => wl(g),
    }
}

/// `bits`: pairs of a bit and whether the node has it.
fn sum(bits: impl IntoIterator<Item = (u8, bool)>) -> u8 {
    bits.into_iter().filter(|b| b.1).fold(0, |all, b| all | b.0)
}

fn s4(g: &Game) -> Land {
    let (w, fits) = (&g.world, g.first_tower_fits());
    let node = |(i, fits): (usize, bool)| {
        let ground = w.ground[i];
        sum([
            (has::START, fits),
            (has::SITE, g.open_ground(i)),
            (has::WOOD, wusel_game::nature::is_tree(w.deco[i])),
            (has::STONE, wusel_game::nature::stone_size(w.deco[i]).is_some()),
            (has::MOUNTAIN, matches!(ground, 0x20..=0x2f)),
            (has::WATER, wusel_game::world::ground::is_water(ground)),
        ])
    };
    Land { width: w.w as u16, height: w.h as u16, nodes: fits.into_iter().enumerate().map(node).collect() }
}

fn s3(g: &crate::S3) -> Land {
    use wusel_s3::kinds::Landscape;
    use wusel_s3::land::NatureKind;
    let (width, height) = g.size();
    let mut nodes = vec![0; (width * height) as usize];
    if let Some(land) = g.land() {
        let fits = wusel_s3::load::first_tower_fits(land, (width, height));
        for ((node, p), fits) in nodes.iter_mut().zip(land.places()).zip(fits) {
            let ground = land.landscape(p);
            *node = sum([
                (has::START, fits),
                (has::SITE, matches!(ground, Landscape::Grass | Landscape::Earth) && !land.is_protected(p)),
                (has::MOUNTAIN, matches!(ground, Landscape::Mountain)),
                (has::WATER, ground.is_water()),
            ]);
        }
        for (p, n) in land.all_nature() {
            let (x, y) = p.xy();
            nodes[(x + y * width) as usize] |= sum([(has::WOOD, n.kind == NatureKind::Tree), (has::STONE, n.kind == NatureKind::Stone)]);
        }
    }
    Land { width: width as u16, height: height as u16, nodes }
}

fn s2(g: &crate::S2) -> Land {
    use wusel_s2::object::Kind;
    let first = g.players.iter().any(|p| p.is_first());
    let size = g.world.size();
    let node = |p| {
        let ore = g.world.land.resource(p);
        let (wood, stone) = match g.object_at(p).and_then(|id| g.obj(id)).map(|o| &o.kind) {
            Some(Kind::Tree(_)) => (true, false),
            Some(Kind::Granite(_)) => (false, true),
            _ => (false, false),
        };
        sum([
            (has::START, if first { g.castle_possible(p) } else { g.headquarters_fits(p) }),
            (has::SITE, g.house_fits(p)),
            (has::WOOD, wood),
            (has::STONE, stone),
            (has::MOUNTAIN, g.world.around(p).iter().all(|s| s.allows == Use::Mine)),
            (has::WATER, ore.has(ResourceKind::Fish)),
        ])
    };
    Land { width: size.w, height: size.h, nodes: size.points().map(node).collect() }
}

fn wl(g: &Wl) -> Land {
    use wusel_wl::ground::caps;
    let size = g.ground.size;
    let node = |p| {
        let n = &g.ground[p];
        let (wood, stone) = g.wood_and_rocks(p);
        sum([
            (has::START, g.may_begin(p)),
            (has::SITE, n.caps & caps::SIZE != 0),
            (has::WOOD, wood),
            (has::STONE, stone),
            (has::MOUNTAIN, n.max_caps & caps::MINE != 0),
            (has::WATER, n.max_caps & (caps::SWIM | caps::WALK) == caps::SWIM),
        ])
    };
    Land { width: size.w, height: size.h, nodes: size.points().map(node).collect() }
}

/// Sums over rectangles, on land with or without edges.
pub(super) struct Sums {
    w: usize,
    h: usize,
    wraps: bool,
    /// With a row and a column of zeros in front.
    sums: Vec<u32>,
}

impl Sums {
    pub fn new(land: &Land, wraps: bool, bit: u8) -> Sums {
        let (w, h) = (usize::from(land.width), usize::from(land.height));
        let mut sums = vec![0u32; (w + 1) * (h + 1)];
        for y in 0..h {
            let mut row = 0;
            for x in 0..w {
                row += u32::from(land.nodes[y * w + x] & bit != 0);
                sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + row;
            }
        }
        Sums { w, h, wraps, sums }
    }

    /// From column `x0` to before `x1`, the same with the rows.
    fn inside(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> u32 {
        let at = |x: usize, y: usize| self.sums[y * (self.w + 1) + x];
        at(x1, y1) + at(x0, y0) - at(x0, y1) - at(x1, y0)
    }

    /// Up to `r` columns and rows around a node.
    pub fn around(&self, (x, y): (i32, i32), r: i32) -> u32 {
        let parts = |v: i32, n: usize| -> [(usize, usize); 2] {
            let (n, from, to) = (n as i32, v - r, v + r + 1);
            let whole = |a: i32, b: i32| (a.clamp(0, n) as usize, b.clamp(0, n) as usize);
            if !self.wraps {
                return [whole(from, to), (0, 0)];
            }
            match () {
                _ if to - from >= n => [(0, n as usize), (0, 0)],
                _ if from < 0 => [whole(0, to), whole(from + n, n)],
                _ if to > n => [whole(from, n), whole(0, to - n)],
                _ => [whole(from, to), (0, 0)],
            }
        };
        let (columns, rows) = (parts(x, self.w), parts(y, self.h));
        rows.iter().flat_map(|r| columns.iter().map(move |c| (c, r))).map(|(c, r)| self.inside(c.0, r.0, c.1, r.1)).sum()
    }
}

/// How much there is to live on around the middle of every square, 0 to 255.
pub(super) fn worth(land: &Land, wraps: bool, home: i32) -> Vec<u8> {
    let bits = [has::SITE, has::WOOD, has::STONE, has::MOUNTAIN, has::WATER].map(|bit| Sums::new(land, wraps, bit));
    // what is enough of it, in thousandths of the land, and how much that is worth
    const ENOUGH: [(u32, u32); 5] = [(400, 110), (40, 45), (6, 40), (60, 45), (40, 15)];
    let nodes = ((2 * home + 1) * (2 * home + 1)) as u32;
    let (columns, rows) = (land.width.div_ceil(SQUARE), land.height.div_ceil(SQUARE));
    let square = |x: u16, y: u16| {
        let at = (i32::from(x * SQUARE + SQUARE / 2), i32::from(y * SQUARE + SQUARE / 2));
        let points = bits.iter().zip(ENOUGH).map(|(s, (enough, points))| {
            let most = (nodes * enough / 1000).max(1);
            points * s.around(at, home).min(most) / most
        });
        points.sum::<u32>().min(255) as u8
    };
    (0..rows).flat_map(|y| (0..columns).map(move |x| (x, y))).map(|(x, y)| square(x, y)).collect()
}
