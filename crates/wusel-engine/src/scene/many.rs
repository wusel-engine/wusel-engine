// SPDX-License-Identifier: GPL-3.0-or-later

//! Several houses of Settlers IV chosen at once (option `many_houses`), with the keys that choose
//! several units: the page shows one of them, and what is ordered there holds for all. Beside it a
//! house is built like one that stands there, and one gets the settings of another. All of it
//! becomes ordinary orders, one for each house.

use wusel_game::entity::{Building, Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::building;
use wusel_game::military::TowerOp;

use super::hand::Mods;
use super::{Draw, Gpu, PEARLS, Scene, landscape};
use crate::ui::UiEvent;

/// The ring of pearls round a chosen house: its distance and its picture (graphics set 7).
const RING: (i32, usize) = (5, 15);

/// A house, with the number that no later one in its place has.
type House = (Id, u32);

#[derive(Default)]
pub struct Many {
    /// The one whose page is open.
    first: Id,
    /// The others.
    more: Vec<House>,
    /// Whose settings others can get.
    copied: Option<House>,
}

/// They have the same page: the same kind, and both are built or both are not.
fn same_page(a: &Building, b: &Building) -> bool {
    building::plain(a.btype) == building::plain(b.btype) && a.site.is_some() == b.site.is_some()
}

/// The house an order is for.
fn house_of(c: &Command) -> Option<Id> {
    match *c {
        Command::Demolish { id }
        | Command::SetWorking { id, .. }
        | Command::SitePriority { id }
        | Command::SetStorageAccept { id, .. }
        | Command::SetWorkArea { id, .. }
        | Command::TowerCommand { id, .. }
        | Command::WorkshopOrder { id, .. }
        | Command::SetTradeTarget { id, .. }
        | Command::SetTradeOrder { id, .. } => Some(id),
        _ => None,
    }
}

/// A finished tower cannot be stopped.
fn can_stop(g: &Game, id: Id, b: &Building) -> bool {
    b.site.is_some() || !g.mil.towers.contains_key(&id)
}

/// The order that was given to the first of the chosen, for another of them. Nothing if it
/// already is as it shall be, or has no such thing.
fn also(g: &Game, c: &Command, id: Id) -> Option<Command> {
    let (a, b) = (g.entities.building(house_of(c)?)?, g.entities.building(id)?);
    match *c {
        // (a tower with enemies about cannot be pulled down)
        Command::Demolish { .. } => return (!g.besieged(id)).then_some(Command::Demolish { id }),
        Command::SetWorking { on, .. } => return (b.working != on && can_stop(g, id, b)).then_some(Command::SetWorking { id, on }),
        // (it turns round what is: only for those that are like the first)
        Command::SitePriority { .. } => {
            return (b.site.is_some() && b.priority == a.priority).then_some(Command::SitePriority { id });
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

/// The orders that make a house like another one of its kind: whether it works, what it takes,
/// makes and sends, how many soldiers it wants, and its working area if the player has moved it.
fn like(g: &Game, from: Id, id: Id) -> Vec<Command> {
    let (Some(a), Some(b)) = (g.entities.building(from), g.entities.building(id)) else { return Vec::new() };
    if from == id || building::plain(a.btype) != building::plain(b.btype) {
        return Vec::new();
    }
    let mut all = Vec::new();
    if a.working != b.working && can_stop(g, id, b) {
        all.push(Command::SetWorking { id, on: a.working });
    }
    if a.site.is_some() && b.site.is_some() && a.priority != b.priority {
        all.push(Command::SitePriority { id });
    }
    let good = (0..64u8).filter(|good| (a.accept ^ b.accept) & (1 << good) != 0);
    all.extend(good.map(|good| Command::SetStorageAccept { id, good, on: a.accept & (1 << good) != 0 }));
    if let (Some(x), Some(y)) = (g.entities.get(from), g.entities.get(id)) {
        let moved = g.first_work_center(x.owner, a.btype).is_some_and(|first| first != a.work_center);
        let at = x.pos.offset(a.work_center.0, a.work_center.1);
        let there = y.pos.offset(b.work_center.0, b.work_center.1);
        let at = g.work_center(id, at).filter(|at| moved && *at != there);
        all.extend(at.map(|at| Command::SetWorkArea { id, at }));
    }
    if let (Some(x), Some(y)) = (g.mil.towers.get(&from), g.mil.towers.get(&id)) {
        for (kind, (x, y)) in (0u8..).zip(x.wish.into_iter().zip(y.wish)) {
            let op = if x > y { TowerOp::More { kind } } else { TowerOp::Less { kind } };
            all.extend((0..x.abs_diff(y)).map(|_| Command::TowerCommand { id, op }));
        }
    }
    if let Some(x) = g.workshop(from) {
        let there = g.workshop(id).map_or([0; wusel_game::vehicle::vt::COUNT], |w| w.orders);
        let orders = (0u8..).zip(x.orders.into_iter().zip(there)).filter(|(_, (x, y))| x != y);
        all.extend(orders.map(|(vtype, (x, y))| Command::WorkshopOrder { id, vtype, delta: i16::from(x) - i16::from(y) }));
    }
    if let Some(x) = g.trade_state(from) {
        let there = g.trade_state(id);
        if x.target != 0 && there.is_none_or(|t| t.target != x.target) && g.trade_possible(id, x.target) {
            all.push(Command::SetTradeTarget { id, target: x.target });
        }
        for (good, &count) in (0u8..).zip(&x.leave) {
            if there.map_or(0, |t| t.leave.get(usize::from(good)).copied().unwrap_or(0)) != count {
                all.push(Command::SetTradeOrder { id, good, count });
            }
        }
    }
    all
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

    /// Before the page is filled.
    pub(super) fn count_houses(&mut self) {
        self.ui.houses = self.others().len() + 1;
    }

    /// After its orders went out: whoever is gone is not chosen any more, and nobody is if another
    /// page is open.
    pub(super) fn follow_houses(&mut self) {
        self.hand.many.more = self.others().into_iter().map(|id| self.house(id)).collect();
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

    /// Begin to place a house like the one under the pointer.
    pub(super) fn place_like(&mut self) -> Option<UiEvent> {
        let id = self.house_at_pointer().filter(|_| crate::options::on("many_houses"))?;
        let btype = self.session.game().entities.building(id)?.btype;
        self.place_house(building::canonical(btype))
    }

    /// The settings of the house under the pointer, or of the one whose page is open, are
    /// remembered.
    pub(super) fn copy_house(&mut self) -> bool {
        let id = self.house_at_pointer().filter(|id| self.is_own_building(*id)).or_else(|| self.ui.building_shown());
        let Some(id) = id.filter(|id| crate::options::on("many_houses") && self.is_own_building(*id)) else { return false };
        self.hand.many.copied = Some(self.house(id));
        true
    }

    /// The house under the pointer gets them, or all that are chosen.
    pub(super) fn paste_house(&mut self) -> bool {
        let Some((from, _)) = self.hand.many.copied.filter(|h| crate::options::on("many_houses") && self.own_house(*h)) else { return false };
        let to = match self.house_at_pointer().filter(|id| self.is_own_building(*id)) {
            Some(id) => vec![id],
            None => self.ui.building_shown().into_iter().chain(self.others()).collect(),
        };
        let g = self.session.game();
        let all: Vec<Command> = to.into_iter().filter(|id| self.is_own_building(*id)).flat_map(|id| like(g, from, id)).collect();
        let done = !all.is_empty();
        for c in all {
            self.player_command(c);
        }
        done
    }

    /// A ring of pearls round every chosen house, if there are several.
    pub(super) fn house_rings(&mut self, gpu: &Gpu, out: &mut Vec<Draw>) {
        let more = self.others();
        if more.is_empty() {
            return;
        }
        let g = self.session.game();
        let Some(gfx) = self.sets.get(7) else { return };
        for middle in std::iter::once(self.hand.many.first).chain(more).filter_map(|id| g.entities.get(id)).map(|e| e.pos) {
            let round = Spiral::get().up_to(RING.0 as usize).iter().filter(|s| i32::from(s.ring) == RING.0);
            for p in round.map(|s| middle.offset(s.dx.into(), s.dy.into())).filter(|p| g.world.inside(*p) && !g.world.blocked(*p)) {
                if let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, RING.1, 0) {
                    let at = landscape::point_pos(p.x as u32, p.y as u32, g.world.height[g.world.idx(p)]);
                    out.push(Draw { sprite, at, order: PEARLS, fraction: 1.0, tint: [255; 4] });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A match with houses of player 1 of these kinds, finished or not (with the installed game
    /// only).
    fn with(houses: &[(u16, bool)]) -> Option<(Game, Vec<Id>)> {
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
        // what is not for a house goes to nobody else
        assert_eq!(also(&g, &Command::GiveUp { player: 1 }, b), None);
    }

    #[test]
    fn a_house_like_another_one() {
        let (hut, store, tower) = (building::WOODCUTTERHUT, building::STORAGEAREA, wusel_game::military::bt::GUARDTOWERSMALL);
        let Some((mut g, ids)) = with(&[(hut, true), (hut, true), (store, true), (store, true), (tower, true), (tower, true)]) else { return };
        let [a, b, c, d, x, y] = ids[..] else { unreachable!() };
        assert_eq!([like(&g, a, b), like(&g, a, c), like(&g, a, a)], [vec![], vec![], vec![]]);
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
}
