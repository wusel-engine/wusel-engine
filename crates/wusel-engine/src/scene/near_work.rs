//! The option `near_work`: a new building's working area lies where there is something to do. The
//! fisherman gets his at the nearest fish, the hunter at the game, the woodcutter at the trees, the
//! stonecutter at the stones, the waterworks at a river, and whoever has fields, vines or hives
//! where there is room for them. In the original it lies around the flag, and there it stays if
//! enough is there. It is an ordinary order after the one to build. When there is nothing left, the
//! area goes on to the next place, unless the player has moved it.

use std::cmp::Reverse;

use wusel_game::entity::Kind;
use wusel_game::game::{Command, Game, WORK_AREA_REACH};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::building;
use wusel_game::nature::Search;

use super::Scene;

/// How long (ticks) the site is waited for.
const PATIENCE: u32 = 600;
/// How many places are looked at more closely.
const PLACES: usize = 48;

/// Free cells that are enough for a farm (each field takes one and some room around it), and how
/// much further than the nearest ones it looks for a better place: vines need a slope.
const ROOM: usize = 40;
const FURTHER: i32 = 3;

/// A building that was just ordered, and the middle of its working area.
pub(super) struct Wish {
    btype: u16,
    at: Pos,
    middle: Pos,
    since: u32,
}

/// What was found last for a building at a place (its preview asks in every picture).
pub(super) type Found = ((u16, Pos, u32), Option<Pos>);

/// The cells with something to do for `btype`, and how many of them are enough.
fn work(g: &Game, btype: u16, around: Pos, eco: u32) -> Option<(Vec<Pos>, usize)> {
    let (what, enough) = match btype {
        building::FISHERHUT => (Search::Fish, 25),
        building::WOODCUTTERHUT => (Search::Tree, 8),
        building::STONECUTTERHUT => (Search::Stone, 3),
        building::WATERWORKHUT => (Search::Water, 1),
        building::GRAINFARM => (Search::GrainSeedPos, ROOM),
        building::VINYARD => (Search::VineSeedPos, ROOM),
        building::AGAVEFARMERHUT => (Search::AgaveSeedPos, ROOM),
        building::SUNFLOWERFARMERHUT => (Search::SunflowerSeedPos, ROOM),
        building::BEEKEEPERHUT => (Search::HiveSeedPos, ROOM),
        building::HUNTERHUT => return Some((g.huntable(eco).filter(|p| p.dist(around) < WORK_AREA_REACH).collect(), 4)),
        _ => return None,
    };
    let near = Spiral::get().up_to(WORK_AREA_REACH as usize - 1).iter();
    let cells = near.map(|s| around.offset(s.dx.into(), s.dy.into()));
    Some((cells.filter(|&p| g.search_target_ok(what, p, eco)).collect(), enough))
}

/// The middle of the working area for `btype` at `at`, unless the usual one is as good.
pub(super) fn middle(g: &Game, player: u8, btype: u16, at: Pos) -> Option<Pos> {
    let (x, y) = g.first_work_center(player, btype)?;
    let radius = g.building_info(g.tribe_of(player), btype)?.working_area_radius;
    let usual = at.offset(x, y);
    let eco = g.eco_of(usual);
    let (work, enough) = work(g, btype, at, eco).filter(|w| eco != 0 && !w.0.is_empty())?;
    let has = |c: Pos| work.iter().filter(|p| p.dist(c) <= radius).take(enough).count();
    if has(usual) == enough {
        return None;
    }
    let first = work.iter().map(|p| p.dist(usual)).min()?;
    let reach = first + radius * if enough == ROOM { FURTHER } else { 1 };
    let mut places: Vec<Pos> = work.iter().copied().filter(|p| p.dist(usual) <= reach).collect();
    places.sort_by_key(|p| (p.dist(usual), p.x, p.y));
    let step = places.len().div_ceil(PLACES);
    // (on land of his own, like one that is chosen by hand)
    let on_land = |p: Pos| {
        let mut near = Spiral::get().up_to(radius.max(0) as usize).iter().map(|s| p.offset(s.dx.into(), s.dy.into()));
        near.find(|&c| g.eco_of(c) == eco && c.dist(at) < WORK_AREA_REACH)
    };
    let all = places.into_iter().step_by(step).filter_map(on_land).chain([usual]);
    let best = all.max_by_key(|&c| (has(c), Reverse(c.dist(usual)), Reverse((c.x, c.y))))?;
    (best != usual).then_some(best)
}

/// Where a building whose work is done finds more of it, its area being around `now`.
fn next(g: &Game, player: u8, btype: u16, at: Pos, now: Pos) -> Option<Pos> {
    let (x, y) = g.first_work_center(player, btype)?;
    let radius = g.building_info(g.tribe_of(player), btype)?.working_area_radius;
    let usual = at.offset(x, y);
    let next = middle(g, player, btype, at).unwrap_or(usual);
    let (work, _) = work(g, btype, at, g.eco_of(usual))?;
    (next != now && work.iter().any(|p| p.dist(next) <= radius)).then_some(next)
}

impl Scene {
    /// The building at `at` finds nothing to do any more: its area goes on, if it is still where it
    /// was put for it. Says whether it does.
    pub(super) fn find_more_work(&mut self, at: Pos) -> bool {
        if !crate::options::on("near_work") || self.session.is_replay() {
            return false;
        }
        let g = self.session.game();
        let here = |e: &&wusel_game::entity::Entity| e.alive && e.owner == self.player && e.pos == at && matches!(e.kind, Kind::Building(_));
        let Some((e, b)) = g.entities.iter().find(here).and_then(|e| Some((e, g.entities.building(e.id)?))) else { return false };
        let now = at.offset(b.work_center.0, b.work_center.1);
        let led = self.hand.led.get(&e.uid) == Some(&now);
        if !led && g.first_work_center(self.player, b.btype) != Some(b.work_center) {
            return false;
        }
        let Some(to) = next(g, self.player, b.btype, at, now) else { return false };
        let (id, uid) = (e.id, e.uid);
        self.hand.led.insert(uid, to);
        self.player_command(Command::SetWorkArea { id, at: to });
        true
    }

    /// The middle of the working area that a building gets there.
    pub(super) fn planned_middle(&mut self, btype: u16, at: Pos) -> Option<Pos> {
        if !crate::options::on("near_work") {
            return None;
        }
        let g = self.session.game();
        // (trees grow and animals walk)
        let asked = (btype, at, g.tick / 64);
        if let Some((_, found)) = self.hand.found.filter(|f| f.0 == asked) {
            return found;
        }
        let found = middle(g, self.player, btype, at);
        self.hand.found = Some((asked, found));
        found
    }

    /// `btype` was ordered at `at`.
    pub(super) fn wish_area(&mut self, btype: u16, at: Pos) {
        if let Some(middle) = self.planned_middle(btype, at) {
            let since = self.session.game().tick;
            self.hand.wishes.push(Wish { btype, at, middle, since });
        }
    }

    /// The working areas of the sites that are there by now.
    pub(super) fn order_areas(&mut self) {
        if self.hand.wishes.is_empty() {
            return;
        }
        let g = self.session.game();
        let (mut orders, mut later) = (Vec::new(), Vec::new());
        for w in std::mem::take(&mut self.hand.wishes) {
            let here = |e: &&wusel_game::entity::Entity| {
                e.alive && e.owner == self.player && e.pos == w.at && matches!(&e.kind, Kind::Building(b) if b.btype == w.btype)
            };
            match g.entities.iter().find(here) {
                Some(e) => {
                    self.hand.led.insert(e.uid, w.middle);
                    orders.push(Command::SetWorkArea { id: e.id, at: w.middle });
                }
                None if g.tick < w.since + PATIENCE => later.push(w),
                None => {}
            }
        }
        self.hand.wishes = later;
        for order in orders {
            self.send_order(order);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Huts all over the start of a mission: where there is something in reach, they get to it.
    #[test]
    fn there_is_something_to_do() {
        let Some(data) = wusel_formats::install::find() else { return };
        let Ok(map) = wusel_formats::map::MapFile::open(&data.join("Map/Campaign/roman01.map")) else { return };
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false).unwrap());
        let mut g = Game::from_map(&map, rules).unwrap();
        for _ in 0..50 {
            g.step(&[]);
        }
        let start = g.players[0].start;
        let farms = [building::GRAINFARM, building::VINYARD, building::AGAVEFARMERHUT, building::SUNFLOWERFARMERHUT, building::BEEKEEPERHUT];
        let huts = [building::FISHERHUT, building::WOODCUTTERHUT, building::STONECUTTERHUT, building::WATERWORKHUT, building::HUNTERHUT];
        for btype in huts.into_iter().chain(farms) {
            // (a farm of another people)
            if g.building_info(g.tribe_of(1), btype).is_none() {
                continue;
            }
            let radius = g.building_info(g.tribe_of(1), btype).unwrap().working_area_radius;
            let (mut moved, mut stayed) = (0, 0);
            for s in Spiral::get().up_to(30).iter().step_by(97) {
                let at = start.offset(s.dx.into(), s.dy.into());
                if g.check_build(1, btype, at).is_none() {
                    continue;
                }
                let (x, y) = g.first_work_center(1, btype).unwrap();
                let usual = at.offset(x, y);
                let (cells, enough) = work(&g, btype, at, g.eco_of(usual)).unwrap();
                let has = |c: Pos| cells.iter().filter(|p| p.dist(c) <= radius).count();
                match middle(&g, 1, btype, at) {
                    Some(c) => {
                        assert!(has(c) > has(usual) && c.dist(at) < WORK_AREA_REACH && g.eco_of(c) == g.eco_of(usual), "{btype} at {at:?}");
                        // (when that is done, there is more elsewhere or nothing at all)
                        assert_eq!(next(&g, 1, btype, at, usual), Some(c));
                        assert_ne!(next(&g, 1, btype, at, c), Some(c));
                        moved += 1;
                    }
                    None => {
                        assert!(cells.is_empty() || has(usual) >= enough.min(cells.len()) || has(usual) > 0, "{btype} at {at:?}");
                        stayed += 1;
                    }
                }
            }
            eprintln!("{btype}: {moved} moved, {stayed} as usual");
        }
    }
}
