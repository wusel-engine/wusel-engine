// SPDX-License-Identifier: GPL-3.0-or-later

//! From what the interface wants to the commands of the rules.
//!
//! Some commands carry all values of a window at once. Between giving one and
//! its effect some frames pass, in a network game many; a second change in
//! that time has to build on the first. [`Wishes`] remembers it.

use crate::letters::Letters;
use crate::names;
use wusel_s2::State;
use wusel_s2::buildings::What;
use wusel_s2::buildings::warehouse::Orders;
use wusel_s2::buildings::warehouse::Item;
use wusel_s2::commands::{Command, ShipOrder};
use wusel_s2::data::{
    DISTRIBUTION, Good, MILITARY_SCALE, RANKS, TOOLS, TRANSPORT_GROUP, TRANSPORT_GROUPS,
};
use wusel_s2::first;
use wusel_s2::geometry::Pt;
use wusel_s2::object::Kind;
use wusel_s2::pacts::{PactKind, PactState};
use wusel_s2::seas::ShipDir;
use wusel_ui_s2::game::{Action, Cargo, Kept, Setting, StoreCommand};

/// So long (in game frames) an order may take to arrive.
const PATIENCE: u32 = 60;

#[derive(Clone, Debug)]
struct Wish<T> {
    value: T,
    since: u32,
}

/// What a player wants a value to be: the last wish while it is under way,
/// afterwards what the state has.
fn wanted<T: Clone + PartialEq>(wish: &mut Option<Wish<T>>, has: T, now: u32) -> T {
    if wish.as_ref().is_some_and(|w| w.value == has || now >= w.since + PATIENCE || now < w.since) {
        *wish = None;
    }
    wish.as_ref().map_or(has, |w| w.value.clone())
}

#[derive(Clone, Debug, Default)]
pub struct Wishes {
    shares: Option<Wish<Vec<u8>>>,
    tools: Option<Wish<[u8; TOOLS]>>,
    tool_orders: Option<Wish<[u8; TOOLS]>>,
    military: Option<Wish<[u8; MILITARY_SCALE.len()]>>,
    transport: Option<Wish<[u8; TRANSPORT_GROUPS]>>,
    /// The first game's orders of goods: for transport and for leaving a store.
    goods: [Option<Wish<Vec<Good>>>; 2],
    garrisons: Option<Wish<([[u8; 2]; 4], u8)>>,
}

/// The settings as the state has them.
pub fn shares(state: &State, player: u8) -> Vec<u8> {
    let own = &state.players[player as usize];
    DISTRIBUTION.iter().map(|&(good, building, _)| own.distribution[good].percent[building]).collect()
}

pub fn transport(state: &State, player: u8) -> [u8; TRANSPORT_GROUPS] {
    let own = &state.players[player as usize];
    let mut places = [0; TRANSPORT_GROUPS];
    for (group, &place) in TRANSPORT_GROUP.iter().zip(&own.transport.0) {
        places[*group as usize] = place;
    }
    places
}

/// The groups of goods, carried first to carried last.
pub fn transport_order(places: &[u8; TRANSPORT_GROUPS]) -> Vec<u8> {
    let mut groups: Vec<u8> = (0..TRANSPORT_GROUPS as u8).collect();
    groups.sort_by_key(|&g| places[g as usize]);
    groups
}

/// Puts the interface's goods in a new order. What it does not list (leather in most matches)
/// keeps its place.
fn reorder(places: &[u8; TRANSPORT_GROUPS], wanted: &[Cargo]) -> [u8; TRANSPORT_GROUPS] {
    let listed: Vec<u8> = wanted.iter().map(|&c| names::cargo_group(c)).collect();
    let mut next = listed.iter().copied();
    let mut out = *places;
    for (place, group) in transport_order(places).into_iter().enumerate() {
        let group = if listed.contains(&group) { next.next().unwrap_or(group) } else { group };
        out[group as usize] = place as u8;
    }
    out
}

/// Who gives the order, and what is known about it on this side.
pub struct Desk<'a> {
    pub state: &'a State,
    pub player: u8,
    pub letters: &'a Letters,
    pub wishes: &'a mut Wishes,
}

impl Desk<'_> {
    /// The commands for an action. Nothing: the rules have no such command, or
    /// what it was about is gone.
    pub fn commands(&mut self, action: &Action) -> Vec<Command> {
        use wusel_s2::data::Job;
        let point = names::rules_point;
        let one = |c| vec![c];
        match action {
            Action::SetFlag(at) => one(Command::SetFlag { at: point(*at) }),
            Action::PullDownFlag(at) => one(Command::DestroyFlag { at: point(*at) }),
            Action::DigUpRoad(at) => match self.state.road_flag(point(*at), None) {
                Some((flag, dir)) => one(Command::DestroyRoad { flag: self.state.pos(flag), dir }),
                None => Vec::new(),
            },
            Action::BuildRoad(road) => one(Command::BuildRoad {
                from: point(road.start),
                route: road.route.iter().map(|&d| names::rules_direction(d)).collect(),
                boats: road.water,
            }),
            Action::DonkeyRoad(at) => match self.state.road_flag(point(*at), None) {
                Some((flag, dir)) => one(Command::UpgradeRoad { flag: self.state.pos(flag), dir }),
                None => Vec::new(),
            },
            Action::Build(at, kind) => {
                one(Command::Build { building: names::rules_building(*kind), at: point(*at) })
            }
            Action::Demolish(at) => one(Command::DestroyBuilding { at: point(*at) }),
            Action::CallGeologist(at) => {
                one(Command::CallSpecialist { flag: point(*at), job: Job::Geologist })
            }
            Action::SendScout(at) => one(Command::CallSpecialist { flag: point(*at), job: Job::Scout }),
            Action::Attack { at, soldiers, strong, by_sea } => {
                let (at, soldiers, strong) = (point(*at), *soldiers as u32, *strong);
                one(match by_sea {
                    true => Command::SeaAttack { at, soldiers, strong },
                    false => Command::Attack { at, soldiers, strong },
                })
            }
            Action::Set(setting, value) => self.set(*setting, *value),
            Action::SetTransport(cargo) => {
                let now = self.state.now();
                let has = transport(self.state, self.player);
                let places = reorder(&wanted(&mut self.wishes.transport, has, now), cargo);
                self.wishes.transport = Some(Wish { value: places, since: now });
                one(Command::Transport { places })
            }
            Action::SetBuildOrder { custom, order } => one(Command::BuildOrder {
                custom: *custom,
                order: order.iter().map(|&b| names::rules_building(b)).collect(),
            }),
            Action::Production { at, stopped } => {
                one(Command::Production { at: point(*at), on: !stopped })
            }
            Action::BuildShips { at, ships } => {
                one(Command::ShipyardMode { at: point(*at), ships: *ships })
            }
            Action::GoldDelivery { at, on } => one(Command::CoinsAllowed { at: point(*at), on: *on }),
            Action::ArmorDelivery { at, on } => one(Command::ArmorAllowed { at: point(*at), on: *on }),
            Action::StrongestHome(at) => {
                let at = point(*at);
                let Some((rank, most)) = self.strongest(at) else { return Vec::new() };
                // Out with them, and others may come again.
                [0, most].map(|count| Command::TroopLimit { at, rank, count }).to_vec()
            }
            Action::SoldiersHome(at) => (0..RANKS as u8)
                .map(|rank| Command::TroopLimit { at: point(*at), rank, count: u32::from(rank == 0) })
                .collect(),
            Action::Temple { at, wish } => {
                one(Command::TempleMode { at: point(*at), mode: names::rules_wish(*wish) })
            }
            Action::Trade { to, item, count } => {
                one(Command::Trade { to: point(*to), item: names::rules_item(*item), count: *count })
            }
            Action::Store { at, item, command, on } => self.store(point(*at), *item, *command, *on),
            Action::Expedition { at, start } => {
                one(Command::Expedition { harbor: point(*at), start: *start })
            }
            Action::Exploration { at, start } => {
                one(Command::Exploration { harbor: point(*at), start: *start })
            }
            Action::ShipWay { ship, way } => {
                const WAYS: [ShipDir; 6] = [
                    ShipDir::North,
                    ShipDir::NorthEast,
                    ShipDir::SouthEast,
                    ShipDir::South,
                    ShipDir::SouthWest,
                    ShipDir::NorthWest,
                ];
                let order = WAYS.get(*way as usize).map(|&d| ShipOrder::Sail(d));
                order.map(|order| Command::Ship { ship: *ship as u32, order }).into_iter().collect()
            }
            Action::ShipLand { ship } => {
                one(Command::Ship { ship: *ship as u32, order: ShipOrder::Settle })
            }
            Action::ShipCancel { ship } => {
                one(Command::Ship { ship: *ship as u32, order: ShipOrder::Cancel })
            }
            Action::PlaceCastle(at) => one(Command::PlaceCastle { at: point(*at) }),
            Action::CallKnights(count) => one(Command::CallKnights { count: *count as u32 }),
            Action::RelieveKnights => one(Command::RelieveKnights),
            Action::MoveGood { good, to, stores } => {
                let mut goods = self.goods_order(*stores);
                let good = names::rules_good(*good);
                let Some(from) = goods.iter().position(|&g| g == good) else { return Vec::new() };
                goods.remove(from);
                goods.insert((*to as usize).min(goods.len()), good);
                self.order_goods(goods, *stores)
            }
            Action::UsualOrder { stores } => {
                let usual = if *stores { first::EVACUATION_ORDER } else { first::TRANSPORT_ORDER };
                self.order_goods(usual.to_vec(), *stores)
            }
            Action::Garrison { threat, least, more } => {
                let (mut steps, castle) = self.garrisons();
                let Some([most, fewest]) = steps.get_mut(*threat as usize) else { return Vec::new() };
                let changed = if *least { &mut *fewest } else { &mut *most };
                *changed = if *more { (*changed + 1).min(4) } else { changed.saturating_sub(1) };
                // One pushes the other along.
                if *least { *most = (*most).max(*fewest) } else { *fewest = (*fewest).min(*most) }
                self.set_garrisons(steps, castle)
            }
            Action::KeepKnights { more } => {
                let (steps, castle) = self.garrisons();
                let castle = if *more { castle + 1 } else { castle.saturating_sub(1) };
                self.set_garrisons(steps, castle.clamp(1, 99))
            }
            Action::Treaty { player, alliance, accept } => {
                let kind = if *alliance { PactKind::Alliance } else { PactKind::NonAggression };
                self.treaty(*player as u8, kind, *accept).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    /// The first game's order of transport or of leaving a store.
    fn goods_order(&mut self, stores: bool) -> Vec<Good> {
        let has = match self.state.players[self.player as usize].first {
            Some(first) if stores => first.evacuation.to_vec(),
            _ => self.state.transport_order(self.player).to_vec(),
        };
        wanted(&mut self.wishes.goods[stores as usize], has, self.state.now())
    }

    fn order_goods(&mut self, goods: Vec<Good>, stores: bool) -> Vec<Command> {
        self.wishes.goods[stores as usize] = Some(Wish { value: goods.clone(), since: self.state.now() });
        vec![Command::GoodsOrder { goods, stores }]
    }

    fn garrisons(&mut self) -> ([[u8; 2]; 4], u8) {
        let first = self.state.players[self.player as usize].first;
        let has = first.map_or(([[0; 2]; 4], 1), |f| (f.garrisons, f.castle_knights));
        wanted(&mut self.wishes.garrisons, has, self.state.now())
    }

    fn set_garrisons(&mut self, steps: [[u8; 2]; 4], castle: u8) -> Vec<Command> {
        self.wishes.garrisons = Some(Wish { value: (steps, castle), since: self.state.now() });
        vec![Command::Garrisons { steps, castle }]
    }

    fn set(&mut self, setting: Setting, value: u8) -> Vec<Command> {
        let now = self.state.now();
        let own = &self.state.players[self.player as usize];
        vec![match setting {
            Setting::Share(good, building) => {
                let key = (names::rules_good(good), names::rules_building(building));
                let place = DISTRIBUTION.iter().position(|d| (d.0, d.1) == key);
                let Some(place) = place else { return Vec::new() };
                let has = shares(self.state, self.player);
                let mut shares = wanted(&mut self.wishes.shares, has, now);
                shares[place] = value.min(10);
                self.wishes.shares = Some(Wish { value: shares.clone(), since: now });
                Command::Distribution { shares }
            }
            Setting::Tool(n) => {
                let mut priorities = wanted(&mut self.wishes.tools, own.tools, now);
                let Some(tool) = priorities.get_mut(n as usize) else { return Vec::new() };
                *tool = value.min(10);
                self.wishes.tools = Some(Wish { value: priorities, since: now });
                Command::Tools { priorities, orders: [0; TOOLS] }
            }
            Setting::ToolOrder(n) => {
                let priorities = wanted(&mut self.wishes.tools, own.tools, now);
                let mut ordered = wanted(&mut self.wishes.tool_orders, own.tools_ordered, now);
                let Some(count) = ordered.get_mut(n as usize) else { return Vec::new() };
                // The command takes the difference.
                let mut orders = [0; TOOLS];
                orders[n as usize] = (value as i32 - *count as i32).clamp(-100, 100) as i8;
                *count = value;
                self.wishes.tool_orders = Some(Wish { value: ordered, since: now });
                Command::Tools { priorities, orders }
            }
            Setting::Military(which) => {
                let mut values = wanted(&mut self.wishes.military, own.military_settings, now);
                let i = which as usize;
                values[i] = value.min(MILITARY_SCALE[i]);
                self.wishes.military = Some(Wish { value: values, since: now });
                Command::Military { values }
            }
            Setting::Reserve(at, rank) => {
                Command::Reserve { at: names::rules_point(at), rank, count: value as u32 }
            }
            Setting::Troops(at, rank) => {
                Command::TroopLimit { at: names::rules_point(at), rank, count: value as u32 }
            }
            Setting::EffectVolume | Setting::MusicVolume => return Vec::new(),
        }]
    }

    /// The highest rank in a military building with more than one soldier, and how many fit in.
    fn strongest(&self, at: Pt) -> Option<(u8, u32)> {
        let id = self.state.object_at(at)?;
        let Kind::Building(b) = &self.state.obj(id)?.kind else { return None };
        let What::Military(military) = &b.what else { return None };
        let last = military.troops.last().filter(|_| military.troops.len() > 1)?;
        let Kind::Figure(f) = &self.state.obj(*last)?.kind else { return None };
        Some((f.job.rank()? as u8, self.state.max_troops(id)))
    }

    fn store(&self, at: Pt, item: Kept, command: StoreCommand, on: bool) -> Vec<Command> {
        let there = self.state.object_at(at).and_then(|id| self.state.obj(id));
        let Some(Kind::Building(b)) = there.map(|o| &o.kind) else { return Vec::new() };
        let What::Warehouse(store) = &b.what else { return Vec::new() };
        let item = names::rules_item(item);
        let mut orders: Orders = match item {
            Item::Good(good) => store.good_orders(good),
            Item::Job(job) => store.job_orders(job),
        };
        match command {
            StoreCommand::TakeOut => orders.send = on,
            StoreCommand::Stop => orders.stop = on,
            StoreCommand::Collect => orders.collect = on,
        }
        vec![Command::Inventory { at, item, orders }]
    }

    fn treaty(&self, with: u8, kind: PactKind, accept: bool) -> Option<Command> {
        if accept {
            let offer = self.letters.offer(self.state, self.player, with, kind)?;
            return Some(Command::AcceptPact { by: offer.by, kind, id: offer.id });
        }
        Some(match self.state.pact(kind, self.player, with) {
            PactState::None => Command::OfferPact { to: with, kind, frames: None },
            PactState::Offered | PactState::Accepted => Command::CancelPact { with, kind },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_order_of_transport_leaves_leather_alone() {
        let places: [u8; TRANSPORT_GROUPS] = std::array::from_fn(|i| i as u8);
        let mut wanted = Cargo::ALL.to_vec();
        assert_eq!(reorder(&places, &wanted), places);
        // With leather in the list it moves like all others.
        wanted.swap(0, 7);
        assert_eq!(reorder(&places, &wanted)[names::cargo_group(Cargo::Leather) as usize], 0);
        wanted.swap(0, 7);
        wanted.retain(|&c| c != Cargo::Leather);
        assert_eq!(reorder(&places, &wanted), places);
        wanted.swap(0, 13);
        let new = reorder(&places, &wanted);
        assert_eq!(new[names::cargo_group(Cargo::Boats) as usize], 0);
        assert_eq!(new[names::cargo_group(Cargo::Coins) as usize], 14);
        assert_eq!(new[names::cargo_group(Cargo::Leather) as usize], 7);
        let mut sorted = new;
        sorted.sort();
        assert_eq!(sorted, places);
    }

    #[test]
    fn military_values() {
        assert_eq!(wusel_ui_s2::game::MILITARY_MOST, MILITARY_SCALE);
    }

    #[test]
    fn a_wish_holds_until_it_came_true() {
        let mut wish = Some(Wish { value: 7, since: 100 });
        assert_eq!(wanted(&mut wish, 3, 110), 7);
        assert_eq!(wanted(&mut wish, 7, 111), 7);
        assert!(wish.is_none());
        let mut wish = Some(Wish { value: 7, since: 100 });
        assert_eq!(wanted(&mut wish, 3, 100 + PATIENCE), 3);
        // The state was replaced by an older one.
        let mut wish = Some(Wish { value: 7, since: 100 });
        assert_eq!(wanted(&mut wish, 3, 50), 3);
    }
}
