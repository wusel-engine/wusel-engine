// SPDX-License-Identifier: GPL-3.0-or-later

//! Several houses of Settlers IV chosen at once (option `many_houses`), with the keys that choose
//! several units: the page shows one of them, and what is ordered there holds for all. Beside it a
//! house is built like one that stands there, and one gets the settings of another. All of it
//! becomes ordinary orders, one for each house.

use std::collections::BTreeMap;

use serde_json::Value;
use wusel_formats::gamedata::BuildingInfo;
use wusel_game::entity::{Building, Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::building;

use super::hand::Mods;
use super::like::{Settings, can_stop};
use super::Scene;
use crate::ui::UiEvent;

/// The pearls round a chosen house (graphics set 7).
const PEARL: usize = 15;

/// A house, with the number that no later one in its place has.
type House = (Id, u32);

#[derive(Default)]
pub struct Many {
    /// The one whose page is open.
    first: Id,
    /// The others.
    more: Vec<House>,
    /// The settings that others can get, those of one house of each kind. (`None`: nobody has
    /// asked yet what is left of the matches before.)
    copied: Option<BTreeMap<u16, Settings>>,
    /// Those of the houses that are placed now.
    new: Option<Settings>,
}

/// Where the copied settings are remembered.
const KEPT: &str = "houses_of_4";

fn from_json(v: &Value) -> BTreeMap<u16, Settings> {
    let all = v.as_object().into_iter().flatten();
    all.filter_map(|(kind, v)| kind.parse::<u16>().ok().and_then(|kind| Some((kind, Settings::from_json(kind, v)?)))).collect()
}

fn to_json(all: &BTreeMap<u16, Settings>) -> Value {
    all.iter().map(|(kind, s)| (kind.to_string(), s.to_json())).collect::<serde_json::Map<_, _>>().into()
}

impl Many {
    fn copied(&mut self) -> &mut BTreeMap<u16, Settings> {
        self.copied.get_or_insert_with(|| from_json(&crate::remembered::get(KEPT)))
    }
}

/// They have the same page: the same kind, and both are built or both are not.
fn same_page(a: &Building, b: &Building) -> bool {
    building::plain(a.btype) == building::plain(b.btype) && a.site.is_some() == b.site.is_some()
}

/// The ring round a house that stands at `at`: its middle, and how far it is from there. It goes
/// just round the ground of the house, whose place is one of its corners.
fn ring(info: &BuildingInfo, at: Pos) -> (Pos, i32) {
    let all: Vec<Pos> = info.footprint.cells(info.hotspot).map(|(x, y)| at.offset(x, y)).collect();
    let mean = |of: fn(&Pos) -> i32| (all.iter().map(of).sum::<i32>() as f32 / all.len() as f32).round() as i32;
    let middle = if all.is_empty() { at } else { Pos::new(mean(|p| p.x), mean(|p| p.y)) };
    (middle, all.iter().map(|p| middle.dist(*p)).max().unwrap_or(0) + 1)
}

/// The building sites of a player, those near `at` first.
fn sites(g: &Game, player: u8, at: Option<Pos>) -> Vec<Id> {
    let own = g.entities.iter().filter(|e| e.alive && e.owner == player);
    let own = own.filter(|e| matches!(&e.kind, Kind::Building(b) if b.site.is_some()));
    let mut all: Vec<(i32, Id)> = own.map(|e| (at.map_or(0, |at| at.dist(e.pos)), e.id)).collect();
    all.sort_unstable();
    all.into_iter().map(|s| s.1).collect()
}

/// The house an order is for.
fn house_of(c: &Command) -> Option<Id> {
    match *c {
        Command::Demolish { id }
        | Command::SetWorking { id, .. }
        | Command::SitePriority { id }
        | Command::LevelOnly { id, .. }
        | Command::SetStorageAccept { id, .. }
        | Command::SetWorkArea { id, .. }
        | Command::TowerCommand { id, .. }
        | Command::WorkshopOrder { id, .. }
        | Command::SetTradeTarget { id, .. }
        | Command::SetTradeOrder { id, .. } => Some(id),
        _ => None,
    }
}

/// The order that was given to the first of the chosen, for another of them. Nothing if it
/// already is as it shall be, or has no such thing.
fn also(g: &Game, c: &Command, id: Id) -> Option<Command> {
    let (a, b) = (g.entities.building(house_of(c)?)?, g.entities.building(id)?);
    match *c {
        // (a tower with enemies about cannot be pulled down)
        Command::Demolish { .. } => return (!g.besieged(id)).then_some(Command::Demolish { id }),
        Command::SetWorking { on, .. } => return (b.working != on && can_stop(g, id)).then_some(Command::SetWorking { id, on }),
        // (it turns round what is: only for those that are like the first)
        Command::SitePriority { .. } => {
            return (b.site.is_some() && b.priority == a.priority).then_some(Command::SitePriority { id });
        }
        Command::LevelOnly { on, .. } => {
            let differs = b.site.as_ref().is_some_and(|s| s.only_level != on) && (!on || g.can_only_level(id));
            return differs.then_some(Command::LevelOnly { id, on });
        }
        _ if !same_page(a, b) => return None,
        _ => {}
    }
    Some(match *c {
        Command::SetStorageAccept { good, on, .. } => Command::SetStorageAccept { id, good, on },
        // (all of them work at that place)
        Command::SetWorkArea { at, .. } => Command::SetWorkArea { id, at: g.work_center(id, at)? },
        Command::TowerCommand { op, .. } => Command::TowerCommand { id, op },
        Command::WorkshopOrder { vtype, delta, .. } => Command::WorkshopOrder { id, vtype, delta },
        Command::SetTradeTarget { target, .. } if target == 0 || g.trade_possible(id, target) => Command::SetTradeTarget { id, target },
        Command::SetTradeOrder { good, count, .. } => Command::SetTradeOrder { id, good, count },
        _ => return None,
    })
}

impl Scene {
    /// One of the player's own houses that still stands.
    fn own_house(&self, (id, uid): House) -> bool {
        self.is_own_building(id) && self.session.game().entities.get(id).is_some_and(|e| e.alive && e.uid == uid)
    }

    fn house(&self, id: Id) -> House {
        (id, self.session.game().entities.get(id).map_or(0, |e| e.uid))
    }

    /// The other chosen houses, as long as the page of the first one is open.
    fn others(&self) -> Vec<Id> {
        let many = &self.hand.many;
        let open = self.ui.building_shown() == Some(many.first);
        many.more.iter().filter(|h| open && self.own_house(**h)).map(|h| h.0).collect()
    }

    /// The house whose page is open, and those that are chosen with it.
    pub(super) fn chosen_houses(&self) -> Vec<Id> {
        self.ui.building_shown().filter(|id| self.is_own_building(*id)).into_iter().chain(self.others()).collect()
    }

    /// Before the page is filled.
    pub(super) fn count_houses(&mut self) {
        self.ui.others = self.others();
        self.ui.houses = self.ui.others.len() + 1;
    }

    /// After its orders went out: whoever is gone is not chosen any more, and nobody is if another
    /// page is open.
    pub(super) fn follow_houses(&mut self) {
        self.hand.many.more = self.others().into_iter().map(|id| self.house(id)).collect();
        let placed = self.ui.selected_building.map(building::plain);
        self.hand.many.new = self.hand.many.new.take().filter(|s| placed == Some(s.btype));
    }

    /// The page of a house opens, and all of these are chosen.
    fn choose_houses(&mut self, first: Id, more: Vec<Id>) {
        self.select(first);
        let more = more.into_iter().filter(|id| *id != first && self.is_own_building(*id)).map(|id| self.house(id)).collect();
        (self.hand.many.first, self.hand.many.more) = (first, more);
    }

    /// Houses are chosen together, and the page of one is open.
    pub(super) fn has_houses(&self) -> bool {
        crate::options::on("many_houses") && self.ui.building_shown().is_some_and(|id| self.is_own_building(id))
    }

    /// The player clicked on a house of theirs: with Ctrl it joins the chosen ones or leaves them,
    /// with Shift and Alt all of its kind near by and further away are chosen (`reach`: so far; of
    /// building sites all kinds).
    pub(super) fn click_house(&mut self, id: Id, held: Mods, reach: i32) {
        let open = self.ui.building_shown();
        if !crate::options::on("many_houses") {
            return self.select(id);
        }
        if held.shift || held.alt {
            let all = self.houses_like(id, |g, p| g.entities.get(id).is_some_and(|e| e.pos.dist(p) <= reach));
            self.choose_houses(id, all);
        } else if let Some(open) = open.filter(|_| held.ctrl) {
            let mut all: Vec<Id> = std::iter::once(open).chain(self.others()).collect();
            match all.iter().position(|x| *x == id) {
                // (the last one stays)
                Some(at) if all.len() > 1 => drop(all.remove(at)),
                Some(_) => {}
                None => all.push(id),
            }
            self.choose_houses(all[0], all);
        } else {
            self.choose_houses(id, Vec::new());
        }
    }

    /// The own houses with the same page as one of them where `there` says so; of building sites
    /// all, whatever they become.
    fn houses_like(&self, id: Id, there: impl Fn(&Game, Pos) -> bool) -> Vec<Id> {
        let g = self.session.game();
        let Some(b) = g.entities.building(id) else { return Vec::new() };
        let fits = |o: &Building| if b.site.is_some() { o.site.is_some() } else { same_page(b, o) };
        let all = g.entities.iter().filter(|e| e.alive && e.owner == self.player);
        all.filter(|e| matches!(&e.kind, Kind::Building(o) if fits(o)) && there(g, e.pos)).map(|e| e.id).collect()
    }

    /// All building sites of the player are chosen: the page is that of the one that is open, or of
    /// the nearest to the middle of the picture. False: there are none.
    pub(super) fn choose_sites(&mut self) -> bool {
        if !crate::options::on("many_houses") {
            return false;
        }
        let g = self.session.game();
        let all = sites(g, self.player, self.ui.view_center);
        let open = self.ui.building_shown().filter(|id| all.contains(id));
        let Some(first) = open.or(all.first().copied()) else { return false };
        self.choose_houses(first, all);
        true
    }

    /// Those in a box like the one whose page is open join the chosen ones. False: there are none.
    pub(super) fn add_houses(&mut self, inside: impl Fn(&Self, Pos) -> bool) -> bool {
        let Some(open) = self.ui.building_shown().filter(|_| self.has_houses()) else { return false };
        let found = self.houses_like(open, |_, p| inside(self, p));
        if found.is_empty() {
            return false;
        }
        let mut all = self.others();
        all.extend(found);
        all.sort_unstable();
        all.dedup();
        self.choose_houses(open, all);
        true
    }

    /// An order for the house whose page is open holds for all that are chosen.
    pub(super) fn house_command(&mut self, c: Command) {
        let (g, many) = (self.session.game(), &self.hand.many);
        // (the page may be closed already: it does so when a house is torn down)
        let more = many.more.iter().filter(|h| house_of(&c) == Some(many.first) && self.own_house(**h));
        let all: Vec<Command> = more.filter_map(|h| also(g, &c, h.0)).collect();
        self.player_command(c);
        for c in all {
            self.player_command(c);
        }
    }

    /// The house under the pointer, whoever owns it.
    fn house_at_pointer(&self) -> Option<Id> {
        let ((x, y), (w, h)) = (self.cursor, self.view);
        if self.ui.covers(x, y) {
            return None;
        }
        self.pick(x, y, w, h).and_then(|at| self.building_at(at))
    }

    /// Begin to place a house like the one under the pointer. It will be set like that one, too.
    pub(super) fn place_like(&mut self) -> Option<UiEvent> {
        let id = self.house_at_pointer().filter(|_| crate::options::on("many_houses"))?;
        let g = self.session.game();
        let btype = g.entities.building(id)?.btype;
        // (how others have set theirs cannot be seen)
        let set = Settings::of(g, id).filter(|_| self.is_own_building(id)).map(Settings::for_new);
        let event = self.place_house(building::canonical(btype))?;
        self.hand.many.new = set;
        Some(event)
    }

    /// A site was ordered: if it was placed like another house, it is set like that one.
    pub(super) fn set_new_house(&mut self, btype: u16, at: Pos) {
        if let Some(set) = self.hand.many.new.clone().filter(|s| s.btype == building::plain(btype)) {
            self.hand.back.set_new(self.session.game(), at, set);
        }
    }

    /// The settings of the house under the pointer, or of the one whose page is open, are
    /// remembered for others of its kind.
    pub(super) fn copy_house(&mut self) -> bool {
        let id = self.house_at_pointer().filter(|id| self.is_own_building(*id)).or_else(|| self.ui.building_shown());
        let Some(id) = id.filter(|id| crate::options::on("many_houses") && self.is_own_building(*id)) else { return false };
        let Some(settings) = Settings::of(self.session.game(), id) else { return false };
        let copied = self.hand.many.copied();
        copied.insert(settings.btype, settings);
        crate::remembered::set(KEPT, to_json(copied));
        true
    }

    /// The house under the pointer gets them, or all that are chosen.
    pub(super) fn paste_house(&mut self) -> bool {
        if !crate::options::on("many_houses") {
            return false;
        }
        let to = match self.house_at_pointer().filter(|id| self.is_own_building(*id)) {
            Some(id) => vec![id],
            None => self.chosen_houses(),
        };
        let copied = self.hand.many.copied().clone();
        let g = self.session.game();
        let settings = |id: Id| copied.get(&building::plain(g.entities.building(id)?.btype));
        let all: Vec<Command> = to.into_iter().filter_map(|id| Some(settings(id)?.orders(g, id))).flatten().collect();
        let done = !all.is_empty();
        for c in all {
            self.player_command(c);
        }
        done
    }

    /// A ring of pearls round every chosen house, if there are several.
    pub(super) fn house_pearls(&self) -> Vec<(Pos, usize)> {
        let more = self.others();
        let mut all = Vec::new();
        if more.is_empty() {
            return all;
        }
        let g = self.session.game();
        for id in std::iter::once(self.hand.many.first).chain(more) {
            let (Some(e), Some(b)) = (g.entities.get(id), g.entities.building(id)) else { continue };
            let Some(info) = g.building_info(e.tribe, b.btype) else { continue };
            let (middle, far) = ring(&info, e.pos);
            let round = Spiral::get().up_to(far as usize).iter().filter(|s| i32::from(s.ring) == far);
            all.extend(round.map(|s| middle.offset(s.dx.into(), s.dy.into())).filter(|p| g.world.inside(*p)).map(|p| (p, PEARL)));
        }
        all
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use wusel_game::military::TowerOp;

    fn like(g: &Game, from: Id, id: Id) -> Vec<Command> {
        Settings::of(g, from).unwrap().orders(g, id)
    }

    /// A match with houses of player 1 of these kinds, finished or not (with the installed game
    /// only).
    pub fn with(houses: &[(u16, bool)]) -> Option<(Game, Vec<Id>)> {
        let dir = wusel_formats::install::find()?;
        let map = wusel_formats::map::MapFile::open(&dir.join("Map/Multiplayer/Arena.map")).ok()?;
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
        let mut g = Game::from_map(&map, rules).unwrap();
        let start = g.players[0].start;
        let ids = houses.iter().map(|&(kind, built)| {
            let near = Spiral::get().up_to(50).iter().map(|e| start.offset(e.dx.into(), e.dy.into()));
            let at = near.into_iter().find(|p| g.world.inside(*p) && g.check_build(1, kind, *p).is_some()).unwrap();
            if built { g.place_finished_building(1, kind, at) } else { g.place_site(1, kind, at) }.unwrap()
        });
        let ids = ids.collect();
        Some((g, ids))
    }

    #[test]
    fn an_order_for_all_of_them() {
        let (hut, store) = (building::WOODCUTTERHUT, building::STORAGEAREA);
        let Some((mut g, ids)) = with(&[(hut, true), (hut, true), (store, true), (store, true), (hut, false), (store, false)]) else { return };
        let [a, b, c, d, site, other] = ids[..] else { unreachable!() };
        let stop = Command::SetWorking { id: a, on: false };
        assert_eq!(also(&g, &stop, b), Some(Command::SetWorking { id: b, on: false }));
        assert_eq!(also(&g, &stop, c), Some(Command::SetWorking { id: c, on: false }), "of any kind");
        g.step(&[(1, Command::SetWorking { id: b, on: false })]);
        assert_eq!(also(&g, &stop, b), None, "it stands still already");
        assert_eq!(also(&g, &Command::Demolish { id: a }, c), Some(Command::Demolish { id: c }));
        // what only some have
        let board = wusel_game::ids::good::BOARD;
        let take = Command::SetStorageAccept { id: c, good: board, on: false };
        assert_eq!(also(&g, &take, d), Some(Command::SetStorageAccept { id: d, good: board, on: false }));
        assert_eq!([also(&g, &take, a), also(&g, &take, other)], [None, None]);
        // all of them go to one place
        let at = g.entities.get(a).unwrap().pos.offset(3, 3);
        let at = g.work_center(a, at).unwrap();
        assert_eq!(also(&g, &Command::SetWorkArea { id: a, at }, b), Some(Command::SetWorkArea { id: b, at }));
        // the first one is turned to "first", and so are those that were not
        let first = Command::SitePriority { id: site };
        assert_eq!(also(&g, &first, other), Some(Command::SitePriority { id: other }));
        g.step(&[(1, Command::SitePriority { id: other })]);
        assert_eq!(also(&g, &first, other), None);
        assert_eq!(also(&g, &first, a), None, "it is no building site");
        // all sites, the nearest first, and none of another player
        let [near, far] = [site, other].map(|id| g.entities.get(id).unwrap().pos);
        assert_eq!([near, far].map(|at| sites(&g, 1, Some(at))), [vec![site, other], vec![other, site]]);
        assert!(sites(&g, 2, Some(near)).is_empty());
        // only where there is still something to level
        g.tweaks.level_first = true;
        for (id, left) in [(site, 5), (other, 0)] {
            let s = g.entities.building_mut(id).unwrap().site.as_mut().unwrap();
            (s.stage, s.level_left) = (2, left);
        }
        let level = |id: Id, on: bool| Command::LevelOnly { id, on };
        assert_eq!(also(&g, &level(other, true), site), Some(level(site, true)));
        assert_eq!([also(&g, &level(site, true), other), also(&g, &level(site, false), other)], [None, None]);
        // what is not for a house goes to nobody else
        assert_eq!(also(&g, &Command::GiveUp { player: 1 }, b), None);
    }

    #[test]
    fn a_house_like_another_one() {
        let (hut, store, tower) = (building::WOODCUTTERHUT, building::STORAGEAREA, wusel_game::military::bt::SMALL_TOWER);
        let Some((mut g, ids)) = with(&[(hut, true), (hut, true), (store, true), (store, true), (tower, true), (tower, true)]) else { return };
        let [a, b, c, d, x, y] = ids[..] else { unreachable!() };
        assert_eq!([like(&g, a, b), like(&g, a, c), like(&g, a, a)], [vec![], vec![], vec![]]);
        // (a new tower does not know yet how many soldiers it wants)
        for _ in 0..500 {
            g.step(&[]);
        }
        assert!([x, y].iter().all(|id| g.mil.towers.contains_key(id)));
        let at = g.work_center(a, g.entities.get(a).unwrap().pos.offset(4, 4)).unwrap();
        let board = wusel_game::ids::good::BOARD;
        let takes = g.entities.building(c).unwrap().accept >> board & 1 != 0;
        g.step(&[
            (1, Command::SetWorking { id: a, on: false }),
            (1, Command::SetWorkArea { id: a, at }),
            (1, Command::SetStorageAccept { id: c, good: board, on: !takes }),
            (1, Command::TowerCommand { id: x, op: TowerOp::Fill }),
        ]);
        assert_eq!(like(&g, a, b), [Command::SetWorking { id: b, on: false }, Command::SetWorkArea { id: b, at }]);
        assert_eq!(like(&g, c, d), [Command::SetStorageAccept { id: d, good: board, on: !takes }]);
        assert!(!like(&g, x, y).is_empty());
        for (from, to) in [(a, b), (c, d), (x, y)] {
            let orders: Vec<(u8, Command)> = like(&g, from, to).into_iter().map(|c| (1, c)).collect();
            g.step(&orders);
            assert_eq!(like(&g, from, to), [], "it is like it now");
        }
    }

    /// Of several towers each may be one of many, and with all of them goes the land.
    #[test]
    fn the_last_towers_go_together() {
        let tower = wusel_game::military::bt::SMALL_TOWER;
        let Some((mut g, ids)) = with(&[(building::WOODCUTTERHUT, true), (tower, true), (tower, true)]) else { return };
        let [hut, x, y] = ids[..] else { unreachable!() };
        for _ in 0..500 {
            g.step(&[]);
        }
        // only these two have soldiers
        for (id, t) in g.mil.towers.iter_mut() {
            t.occupied = [x, y].contains(id);
        }
        assert_eq!(g.occupied_towers(1), 2);
        assert!(!g.last_tower(x) && !g.last_tower(y));
        assert!([&[][..], &[hut], &[x], &[y], &[hut, x]].iter().all(|ids| !g.last_towers(ids)));
        assert!(g.last_towers(&[x, y]) && g.last_towers(&[hut, y, x]));
        // one is left, and it is not the first of those that are chosen
        g.mil.towers.get_mut(&x).unwrap().occupied = false;
        assert!(g.last_tower(y) && g.last_towers(&[hut, x, y]) && !g.last_towers(&[hut, x]));
    }

    /// No pearl of a ring lies on the house, and none far from it.
    #[test]
    fn a_ring_goes_round_the_house() {
        let kinds = [building::WOODCUTTERHUT, building::STORAGEAREA, building::HEALERHUT, wusel_game::military::bt::SMALL_TOWER];
        let Some((g, ids)) = with(&kinds.map(|kind| (kind, true))) else { return };
        for id in ids {
            let (e, b) = (g.entities.get(id).unwrap(), g.entities.building(id).unwrap());
            let info = g.building_info(e.tribe, b.btype).unwrap();
            let (middle, far) = ring(&info, e.pos);
            let ground: Vec<Pos> = info.footprint.cells(info.hotspot).map(|(x, y)| e.pos.offset(x, y)).collect();
            assert!(!ground.is_empty() && ground.iter().all(|p| middle.dist(*p) < far), "{}", b.btype);
            assert!(ground.iter().any(|p| middle.dist(*p) == far - 1) && (2..12).contains(&far), "{}: {far}", b.btype);
        }
    }
}
