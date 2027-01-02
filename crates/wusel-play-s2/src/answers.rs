// SPDX-License-Identifier: GPL-3.0-or-later

//! What the windows of the interface ask: [`Game`], answered from the state.

use crate::eyes::Eyes;
use crate::letters::{self, Letters};
use crate::mission::Book;
use crate::names;
use crate::orders;
use crate::words::Word;
use crate::Who;
use std::cell::RefCell;
use std::sync::Arc;
use wusel_formats_s2::Image;
use wusel_formats_s2::content::Nation;
use wusel_players::marks::Mark;
use wusel_s2::State;
use wusel_s2::arena::ObjId;
use wusel_s2::buildings::warehouse::{Item, Orders, Warehouse};
use wusel_s2::buildings::{Building, What};
use wusel_s2::campaign::{Character, HUMAN};
use wusel_s2::data::{self, BuildingType, DISTRIBUTION, Job};
use wusel_s2::first;
use wusel_s2::figures::Role;
use wusel_s2::flags::FlagLook;
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::ground::{Ground as _, ResourceKind, SurfaceKind};
use wusel_s2::object::Kind;
use wusel_s2::pacts::{PactKind, PactState};
use wusel_s2::path::Finder;
use wusel_s2::roads::RoadKind;
use wusel_s2::seas::ShipDir;
use wusel_s2::settings::{Control, DefenderSetting, GoldDeposits, MilitaryControl};
use wusel_s2::ships::ShipState;
use wusel_s2::visibility::Fog;
use wusel_ui_s2::game as ui;
use wusel_ui_s2::game::{Game, Kept, Point};
use wusel_view_s2::look::Ground;
use wusel_view_s2::minimap;
use wusel_view_s2::scene::Edges;

/// The shortest route over a new road that is still looked for.
const LONGEST_ROAD: u32 = 100;

const FRAMES_PER_SECOND: u32 = 1000 / data::FRAME_MS;

/// Small maps that were drawn, so that they are not drawn for every picture.
#[derive(Default)]
pub struct Minis {
    list: RefCell<Vec<Mini>>,
    /// What allies show.
    pub marks: Vec<Mark>,
    /// Those with lines on them, which stay as they are for a while: what they were drawn on, and
    /// which marks they have.
    drawn_on: RefCell<Vec<(Arc<Image>, Vec<Mark>, Arc<Image>)>>,
}

/// So many of them are kept.
const DRAWN_ON: usize = 4;

/// The same picture with these marks, made only once if none of them moves.
fn with_marks(kept: &RefCell<Vec<(Arc<Image>, Vec<Mark>, Arc<Image>)>>, image: Arc<Image>, marks: Vec<Mark>, draw: impl FnOnce(&mut Image, &[Mark])) -> Arc<Image> {
    let mut kept = kept.borrow_mut();
    if let Some(done) = kept.iter().find(|k| Arc::ptr_eq(&k.0, &image) && k.1 == marks) {
        return done.2.clone();
    }
    let mut with = Image::clone(&image);
    draw(&mut with, &marks);
    let with = Arc::new(with);
    if !Mark::is_moving(&marks) {
        kept.retain(|k| !Arc::ptr_eq(&k.0, &image));
        let many = (kept.len() + 1).saturating_sub(DRAWN_ON);
        kept.drain(..many);
        kept.push((image, marks, with.clone()));
    }
    with
}

struct Mini {
    layers: ui::Layers,
    changes: u32,
    /// In game frames.
    drawn: u32,
    image: Arc<Image>,
}

/// Game frames until a small map is drawn again if something has changed.
const MINI_AGE: u32 = 20;
/// The same if it shall always be up to date.
const LIVE_AGE: u32 = 2;
/// Up to so many pixels.
const LIVE_AREA: u32 = 131_072;

impl Minis {
    pub fn forget(&self) {
        self.list.borrow_mut().clear();
    }

    fn get(&self, state: &State, eyes: &Eyes, ground: &Ground, layers: ui::Layers, numbers: bool, live: bool) -> Arc<Image> {
        let mut list = self.list.borrow_mut();
        let now = state.now();
        if let Some(mini) = list.iter().find(|m| m.layers == layers) {
            // (a very large one takes longer to draw and is drawn less often for that)
            let live_age = LIVE_AGE * (mini.image.width * mini.image.height).div_ceil(LIVE_AREA).max(1);
            let young = now >= mini.drawn && now < mini.drawn + if live { live_age.min(MINI_AGE) } else { MINI_AGE };
            if young || mini.changes == eyes.changes {
                return mini.image.clone();
            }
        }
        list.retain(|m| m.layers != layers);
        let shown =
            minimap::Layers { territory: layers.territory, houses: layers.houses, roads: layers.roads, numbers };
        let begun = std::time::Instant::now();
        let scene = eyes.whole_map(state);
        let (rgba, (width, height)) = match layers.square as u32 {
            0 => (minimap::draw(&scene, ground, shown), minimap::size(&eyes.scene.land)),
            side => (minimap::draw_square(&scene, ground, shown, side), (side, side)),
        };
        log::debug!("the small map took {:?}", begun.elapsed());
        let image = Arc::new(Image { width, height, origin_x: 0, origin_y: 0, rgba });
        list.push(Mini { layers, changes: eyes.changes, drawn: now, image: image.clone() });
        image
    }

    /// The same with what allies show now.
    fn marked(&self, image: Arc<Image>, land: &wusel_view_s2::scene::Land, square: u32) -> Arc<Image> {
        if self.marks.is_empty() {
            self.drawn_on.borrow_mut().clear();
            return image;
        }
        with_marks(&self.drawn_on, image, self.marks.clone(), |image, marks| {
            for m in marks {
                let at = match square {
                    0 => minimap::pixel(land, m.at).map(|v| v as f32),
                    side => [(m.at.0, land.width), (m.at.1, land.height)].map(|(v, all)| (u32::from(v) * side / u32::from(all.max(1))) as f32),
                };
                m.draw(&mut image.rgba, (image.width, image.height), at, land.edges == Edges::Joined, 1.0);
            }
        })
    }
}

/// What the client tells about itself, for the windows about saving and sound.
#[derive(Clone, Debug, Default)]
pub struct ClientInfo {
    pub saves: Vec<ui::Save>,
    /// Suggested for a new one.
    pub save_name: String,
    pub sound: ui::Sound,
    pub tracks: Vec<String>,
    pub track: Option<usize>,
    /// For maps with a text of their own. Missions of the campaigns are read from
    /// the state.
    pub mission: Option<ui::Mission>,
    /// The lines about the goal of the match, by player; first those for somebody who only
    /// watches.
    pub goal: Vec<Vec<String>>,
    /// What each player is asked, in the same order.
    pub asked: Vec<Option<ui::Asked>>,
    /// For everybody who plays at this screen.
    pub lesson: Option<ui::Lesson>,
    /// What the computer players that are calculated here think, for the window about it.
    pub thoughts: Vec<ui::Thoughts>,
    /// The time, the pictures a second and so on, in the corner.
    pub numbers: Vec<String>,
    /// Those of them that are there also when the player hides them.
    pub always: Vec<String>,
    /// Small maps are always up to date.
    pub live_map: bool,
    /// The numbers of all the others are no secret here, whatever was agreed.
    pub compares: bool,
}

/// One seat's view of the running match.
pub struct Answers<'a> {
    pub state: &'a State,
    /// Whose windows these are; for somebody who watches, the first player's.
    pub player: u8,
    pub watches: bool,
    /// Things can be tried in this match.
    pub tries: bool,
    pub who: &'a [Who],
    /// Everybody's number is to be seen beside their colour.
    pub numbers: bool,
    pub letters: &'a Letters,
    pub cheats: crate::cheats::Cheats,
    pub eyes: &'a Eyes,
    pub ground: &'a Ground,
    pub minis: &'a Minis,
    pub finder: &'a RefCell<Finder>,
    pub client: &'a ClientInfo,
    /// The words of the interface.
    pub texts: &'a wusel_ui_s2::look::Texts,
    pub book: &'a Book,
    /// The diary says more than that of the original.
    pub explains: bool,
    /// The page of the diary that has just opened.
    pub page: Option<usize>,
    /// The middle of the seat's view and its size in nodes.
    pub center: Point,
    pub view: (u16, u16),
}

impl Answers<'_> {
    /// An ally's store that can be seen here.
    fn ally_store(&self, at: Point) -> Option<(ObjId, &Building)> {
        let p = names::rules_point(at);
        let state = self.state;
        if self.watches || !state.settings.options.trade || !state.world.size().contains(p) {
            return None;
        }
        let (id, b) = building_at(state, p)?;
        let ally = b.node.player != self.player && state.is_ally(self.player, b.node.player);
        let known = self.eyes.sees(state, p);
        (ally && known && matches!(b.what, What::Warehouse(_))).then_some((id, b))
    }

    /// Below the task of a mission: the buildings of it that do not stand yet.
    fn with_missing(&self, mut m: ui::Mission) -> ui::Mission {
        let all = if self.explains { self.state.mission_lacks() } else { Vec::new() };
        if !all.is_empty() {
            let names: Vec<_> = all.into_iter().map(|typ| self.texts.building(names::building_shown(typ))).collect();
            let line = format!("{} {}", Word::StillMissing.get(self.texts.language), names.join(", "));
            m.hint = Some(m.hint.map_or_else(|| line.clone(), |hint| format!("{}\n\n{line}", hint.trim_end())));
        }
        m
    }

    /// What to do in a match for the most goods.
    fn contest_text(&self) -> Option<ui::Mission> {
        let contest = self.state.contest.as_ref()?;
        let goods: Vec<_> = contest.goods.iter().map(|&g| self.texts.good(names::good(g))).collect();
        let minutes = contest.end.map(|end| end / FRAMES_PER_SECOND / 60);
        let (title, text) = crate::words::contest(&goods, minutes, self.texts.language);
        let text = format!("{title}\n\n{text}");
        Some(ui::Mission { text, hint: None, portrait: None, diary: false, gate: false })
    }

    /// The groups of goods that are carried in this match.
    fn cargo_order(&self, groups: impl Iterator<Item = ui::Cargo>) -> Vec<ui::Cargo> {
        let leather = self.state.settings.options.leather;
        groups.filter(|&c| leather || c != ui::Cargo::Leather).collect()
    }

    fn own(&self) -> &wusel_s2::player::Player {
        &self.state.players[self.player as usize]
    }

    /// Everything the player has of a kind of building, finished.
    fn houses(&self, typ: BuildingType) -> Vec<ObjId> {
        let own = self.own();
        let class = typ.class();
        let list: &[ObjId] = match class {
            data::Class::Usual => &own.usual[typ],
            data::Class::Military => &own.military,
            data::Class::Warehouse => &own.warehouses,
        };
        let same = |&id: &ObjId| building(self.state, id).is_some_and(|(_, b)| b.typ == typ);
        list.iter().copied().filter(same).collect()
    }

    fn stores(&self) -> impl Iterator<Item = &Warehouse> {
        self.own().warehouses.iter().filter_map(|&id| match &building(self.state, id)?.1.what {
            What::Warehouse(store) => Some(&**store),
            _ => None,
        })
    }

    /// What a ship has aboard, each kind once.
    fn cargo(&self, id: ObjId) -> Vec<(Kept, u32)> {
        let (state, ship) = (self.state, self.state.ship(id));
        let mut out: Vec<(Kept, u32)> = Vec::new();
        let mut add = |kept: Option<Kept>, count: u32| {
            let Some(kept) = kept.filter(|_| count > 0) else { return };
            match out.iter_mut().find(|(k, _)| *k == kept) {
                Some((_, sum)) => *sum += count,
                None => out.push((kept, count)),
            }
        };
        if ship.on_expedition() || ship.explores() {
            let (goods, (job, people)) = state.implied_cargo(id);
            goods.iter().for_each(|&(good, count)| add(names::kept_good(good), count));
            add(names::kept_job(job), people);
        }
        for object in ship.wares.iter().chain(&ship.figures).filter_map(|&id| state.obj(id)) {
            match &object.kind {
                Kind::Ware(ware) => add(names::kept_good(ware.good), 1),
                Kind::Figure(figure) => add(names::kept_job(figure.job), 1),
                _ => {}
            }
        }
        out
    }

    fn treaty(&self, with: u8, kind: PactKind) -> ui::Treaty {
        if self.state.pact(kind, self.player, with) == PactState::Accepted {
            return ui::Treaty::Valid(None);
        }
        match self.state.pact(kind, with, self.player) {
            PactState::Offered => ui::Treaty::Offered,
            _ => ui::Treaty::None,
        }
    }

    fn inside(&self, id: ObjId, b: &Building) -> ui::Inside {
        let info = b.typ.info();
        match &b.what {
            What::Usual(usual) => {
                let needs = info.goods.iter().zip(usual.goods);
                let room = self.state.numbers().house(b.typ).space;
                let measured = !matches!(b.typ, BuildingType::LookoutTower | BuildingType::Catapult);
                ui::Inside::Work(ui::Work {
                    occupied: b.has_worker(),
                    productivity: measured.then(|| self.state.productivity(id).min(100) as u8),
                    stopped: usual.stopped,
                    needs: needs
                        .map(|(&good, stored)| ui::Need {
                            good: names::good(good).into(),
                            stored,
                            room,
                        })
                        .collect(),
                    ships: (b.typ == BuildingType::Shipyard).then_some(usual.ships),
                    temple: (b.typ == BuildingType::Temple).then(|| names::wish(usual.temple)),
                    worker: None,
                    makes: None,
                })
            }
            What::Military(military) => {
                let soldier = |&id: &ObjId| match &self.state.obj(id)?.kind {
                    Kind::Figure(f) => {
                        let rank = f.job.rank()?;
                        let Role::Soldier(soldier) = &f.role else { return None };
                        Some(ui::Soldier {
                            rank: rank as u8,
                            health: soldier.hit_points,
                            full_health: self.state.book(b.node.player).rank(rank).health,
                            armor: f.armored,
                        })
                    }
                    _ => None,
                };
                let small = |n: u32| n.min(255) as u8;
                ui::Inside::Soldiers(ui::Garrison {
                    soldiers: military.troops.iter().filter_map(soldier).collect(),
                    room: self.state.max_troops(id) as u8,
                    coins: military.coins as u8,
                    coin_room: self.state.max_coins(id) as u8,
                    gold: military.coins_allowed,
                    armor: self.state.settings.options.leather.then(|| ui::Armor {
                        stored: small(military.armor),
                        room: small(self.state.max_coins(id)),
                        wanted: military.armor_allowed,
                    }),
                    limits: military.limits.map(small),
                })
            }
            What::Warehouse(store) => {
                let main = b.typ != BuildingType::Storehouse;
                let harbor = b.typ == BuildingType::HarborBuilding;
                ui::Inside::Store(ui::Store {
                    stock: stock([&**store].into_iter()),
                    orders: store_orders(store),
                    reserve: main.then(|| {
                        std::array::from_fn(|rank| {
                            let all = store.people(data::SOLDIERS[rank]) + store.reserve[rank];
                            let small = |n: u32| n.min(255) as u8;
                            (small(store.reserve_wanted[rank]), small(all.max(store.reserve_wanted[rank])))
                        })
                    }),
                    expedition: harbor.then_some(store.harbor.expedition.is_some()),
                    exploration: harbor.then_some(store.harbor.exploration.is_some()),
                })
            }
        }
    }
}

fn building(state: &State, id: ObjId) -> Option<(Pt, &Building)> {
    let object = state.obj(id)?;
    match &object.kind {
        Kind::Building(b) => Some((object.pos, b)),
        _ => None,
    }
}

fn building_at(state: &State, p: Pt) -> Option<(ObjId, &Building)> {
    let id = state.object_at(p)?;
    building(state, id).map(|(_, b)| (id, b))
}

/// Everything in some stores together.
fn stock<'a>(stores: impl Iterator<Item = &'a Warehouse>) -> ui::Stock {
    let mut out = ui::Stock::default();
    for good in data::Good::ALL {
        out.items.extend(names::kept_good(good).map(|kept| (kept, 0)));
    }
    for job in Job::ALL {
        out.items.extend(names::kept_job(job).map(|kept| (kept, 0)));
    }
    for store in stores {
        let goods = data::Good::ALL.into_iter().filter_map(|g| names::kept_good(g).map(|_| store.goods(g)));
        let people = Job::ALL.into_iter().filter_map(|j| {
            let reserve = data::SOLDIERS.iter().position(|&s| s == j).map_or(0, |r| store.reserve[r]);
            names::kept_job(j).map(|_| store.people(j) + reserve)
        });
        for (item, count) in out.items.iter_mut().zip(goods.chain(people)) {
            item.1 += count;
        }
    }
    out
}

fn store_orders(store: &Warehouse) -> Vec<(Kept, ui::StoreOrder)> {
    let goods = data::Good::ALL.into_iter().filter_map(|g| Some((names::kept_good(g)?, store.good_orders(g))));
    let people = Job::ALL.into_iter().filter_map(|j| Some((names::kept_job(j)?, store.job_orders(j))));
    goods
        .chain(people)
        .filter(|(_, o)| *o != Orders::default())
        .map(|(kept, o)| (kept, ui::StoreOrder { take_out: o.send, stop: o.stop, collect: o.collect }))
        .collect()
}

/// Can a player attack this building, as far as he knows by the rules of this game?
pub fn attackable(state: &State, player: u8, p: Pt) -> bool {
    let Some((id, _)) = building_at(state, p) else { return false };
    *state.fog_with_allies(p, player) == Fog::Visible && state.is_attackable(id, player)
}

/// The settings a match starts with, as the interface shows them.
fn distribution(state: &State, value: impl Fn(usize) -> u8) -> Vec<ui::Share> {
    let options = &state.settings.options;
    let extra = |good, building| {
        // Two goods the original has no choice for.
        let original = good != data::Good::Wood && good != data::Good::Ham;
        original || options.has_building(building) && (options.charburner || options.wine || options.leather)
    };
    let known = DISTRIBUTION.iter().enumerate().filter(|(_, d)| extra(d.0, d.1));
    known
        .filter_map(|(i, d)| {
            Some(ui::Share { good: names::good(d.0).into(), to: names::building(d.1)?.into(), value: value(i) })
        })
        .collect()
}

impl Game for Answers<'_> {
    fn nation(&self) -> Nation {
        names::nation(self.own().nation)
    }

    fn time(&self) -> u32 {
        letters::seconds(self.state)
    }

    fn headquarters(&self) -> Option<Point> {
        self.own().hq.map(names::point)
    }

    fn stock(&self) -> ui::Stock {
        stock(self.stores())
    }

    fn buildings(&self, kind: ui::Building) -> (u32, u32) {
        let (done, sites) = self.state.count_buildings(self.player, names::rules_building(kind));
        (done as u32, sites as u32)
    }

    fn productivity(&self, kind: ui::Building) -> Option<u8> {
        let typ = names::rules_building(kind);
        if typ.class() != data::Class::Usual {
            return None;
        }
        let all = self.houses(typ);
        let sum: u32 = all.iter().map(|&id| self.state.productivity(id) as u32).sum();
        sum.checked_div(all.len() as u32).map(|p| p.min(100) as u8)
    }

    fn settings(&self) -> ui::Settings {
        let own = self.own();
        let shares = orders::shares(self.state, self.player);
        let groups = orders::transport_order(&orders::transport(self.state, self.player));
        ui::Settings {
            distribution: distribution(self.state, |i| shares[i]),
            transport: self.cargo_order(groups.into_iter().filter_map(names::group_cargo)),
            tools: own.tools,
            tool_orders: own.tools_ordered,
            military: own.military_settings,
        }
    }

    fn default_settings(&self) -> ui::Settings {
        let is_first = self.state.is_first(self.player);
        let share = |i: usize| {
            let (good, building, usual) = DISTRIBUTION[i];
            let own = first::DISTRIBUTION.iter().filter(|_| is_first).find(|d| (d.0, d.1) == (good, building));
            own.map_or(usual, |d| d.2)
        };
        ui::Settings {
            distribution: distribution(self.state, share),
            transport: self.cargo_order(ui::Cargo::ALL.into_iter()),
            tools: if is_first { first::TOOLS_DEFAULT } else { data::TOOLS_DEFAULT },
            tool_orders: [0; 12],
            military: if is_first { first::MILITARY_DEFAULT } else { data::MILITARY_DEFAULT },
        }
    }

    fn may_build(&self, kind: ui::Building) -> bool {
        let typ = names::rules_building(kind);
        let useful = match typ {
            BuildingType::GoldMine | BuildingType::Mint => {
                self.state.settings.options.gold_deposits == GoldDeposits::Keep
            }
            BuildingType::Catapult => self.state.may_build_catapult(self.player),
            _ => true,
        };
        useful && self.state.knows_building(self.player, typ)
    }

    fn rules(&self) -> ui::Rules {
        let o = &self.state.settings.options;
        ui::Rules {
            charburner: o.charburner,
            wine: o.wine,
            leather: o.leather,
            donkey_roads: o.manual_donkey_roads,
            build_order: o.custom_build_order,
            trade: o.trade,
            economy: self.state.contest.is_some(),
            tries: self.tries,
            fixed_defenders: o.defenders == DefenderSetting::Fixed,
            troops: match o.military_control {
                MilitaryControl::None => ui::Troops::Nothing,
                MilitaryControl::Minimal => ui::Troops::Strongest,
                MilitaryControl::Full => ui::Troops::Ranks,
            },
        }
    }

    fn range(&self, of: ui::Building) -> u16 {
        self.state.reach(self.player, names::rules_building(of)) as u16
    }

    fn build_order(&self) -> ui::BuildOrder {
        let own = self.own();
        let shown = |order: &[BuildingType]| -> Vec<ui::Building> {
            order.iter().filter_map(|&b| Some(names::building(b)?.into())).collect()
        };
        ui::BuildOrder {
            custom: own.custom_build_order,
            order: shown(&own.build_order),
            usual: shown(&wusel_s2::player::Player::usual_build_order()),
        }
    }

    fn trade(&self, at: Point) -> Option<ui::Trade> {
        let (_, store) = self.ally_store(at)?;
        let have = |item: Item| self.own().warehouses.iter().map(|&w| self.state.for_trade(w, item)).sum::<u32>();
        let goods = data::Good::ALL.into_iter().filter_map(|g| Some((names::kept_good(g)?, Item::Good(g))));
        let people = Job::ALL.into_iter().filter_map(|j| Some((names::kept_job(j)?, Item::Job(j))));
        Some(ui::Trade {
            with: self.who[store.node.player as usize].name.clone(),
            kind: names::building_shown(store.typ).into(),
            nation: names::nation(store.nation),
            items: goods.chain(people).map(|(kept, item)| (kept, have(item))).collect(),
        })
    }

    fn economy(&self) -> Option<ui::Economy> {
        let contest = self.state.contest.as_ref()?;
        let amounts = self.state.contest_amounts();
        let leads = wusel_s2::contest::leads(&amounts);
        let over = self.state.decided;
        // This player's own team first.
        let mut order: Vec<usize> = (0..contest.teams.len()).collect();
        order.sort_by_key(|&t| !contest.teams[t].players.contains(self.player));
        let team = |(n, t): (usize, usize)| {
            let known = over || self.watches || n == 0;
            let players = &contest.teams[t].players;
            ui::Collected {
                colors: (0..self.who.len()).filter(|&i| players.contains(i)).map(|i| self.who[i].color).collect(),
                amounts: known.then(|| amounts[t].clone()),
                leads: leads[t].iter().map(|&l| l && (over || self.watches)).collect(),
            }
        };
        Some(ui::Economy {
            goods: contest.goods.iter().map(|&g| names::good(g).into()).collect(),
            own: contest.goods.iter().map(|&g| self.state.collected(self.player, g)).collect(),
            teams: order.into_iter().enumerate().map(team).collect(),
            left: contest.end.map(|end| end.saturating_sub(self.state.now()) / FRAMES_PER_SECOND),
        })
    }

    fn shows_statistics(&self, player: usize) -> bool {
        self.watches || self.client.compares || self.state.shows_statistics(self.player, player as u8)
    }

    fn thoughts(&self) -> Vec<ui::Thoughts> {
        self.client.thoughts.clone()
    }

    fn node(&self, at: Point) -> ui::Node {
        let p = names::rules_point(at);
        let state = self.state;
        if self.watches || !state.world.size().contains(p) {
            return ui::Node::default();
        }
        let own_flag = |id: ObjId| state.obj(id).and_then(|o| o.node()).is_some_and(|n| n.player == self.player);
        let flag = state.flag_at(p).filter(|&id| own_flag(id));
        let quality = state.quality(p, self.player);
        let wet = || state.world.around(p).iter().any(|s| s.kind == SurfaceKind::Water);
        let home = || {
            let behind = building_at(state, state.world.next(p, Dir::NW));
            behind.is_some_and(|(_, b)| b.typ == BuildingType::Headquarters)
        };
        let donkeys = || state.road_flag(p, None).is_some_and(|(id, dir)| own_flag(id) && state.is_plain_road(id, dir));
        let on_road = flag.is_none()
            && state.building_at(p).is_none()
            && state.world.owner(p) == self.player + 1
            && state.world.on_road(p);
        let attack = (self.eyes.sees(state, p) && attackable(state, self.player, p))
            .then(|| {
                let finder = &mut *self.finder.borrow_mut();
                let groups = state.attackers_by_distance(finder, self.player, p).map(|n| n as u16);
                ui::Attack {
                    soldiers: groups.iter().sum(),
                    by_sea: state.sea_attackers_for(finder, self.player, p) as u16,
                    groups,
                    offer: match building_at(state, p).map(|(_, b)| b.typ) {
                        Some(BuildingType::Headquarters) => 20,
                        Some(BuildingType::Fortress) => 12,
                        Some(BuildingType::Watchtower) => 6,
                        _ => 3,
                    },
                }
            });
        ui::Node {
            headquarters: self.cheats.headquarters && state.free_headquarters_fits(p),
            site: names::site(quality).filter(|_| flag.is_none()),
            instead: state.room_for_another(p, self.player).and_then(names::site),
            no_military: state.military_building_near(p, self.player),
            free_for_flag: quality != data::Quality::Nothing
                && state.flag_at(p).is_none()
                && !state.flag_next_to(p),
            flag: flag.map(|id| ui::Flag {
                headquarters: home(),
                roads: Dir::ALL.map(|d| state.flag(id).node.routes[d as usize].is_some()),
            }),
            donkeys: on_road && state.settings.options.manual_donkey_roads && donkeys(),
            road: on_road && state.road_flag(p, None).is_some_and(|(flag, _)| own_flag(flag)),
            water: match flag {
                Some(id) => state.flag(id).look == FlagLook::Water,
                None => wet(),
            },
            attack,
        }
    }

    fn house(&self, at: Point) -> Option<ui::House> {
        let p = names::rules_point(at);
        if !self.state.world.size().contains(p) {
            return None;
        }
        let id = self.state.object_at(p)?;
        let mine = |player: u8| player == self.player || self.watches;
        match &self.state.obj(id)?.kind {
            Kind::Site(s) if mine(s.node.player) => {
                let costs = self.state.numbers().house(s.typ);
                let material = |needed, stored, used| ui::Material { needed, stored, used };
                Some(ui::House {
                    at,
                    kind: names::building_shown(s.typ).into(),
                    nation: names::nation(s.nation),
                    inside: ui::Inside::Site {
                        boards: material(costs.boards, s.boards, s.used_boards),
                        stones: material(costs.stones, s.stones, s.used_stones),
                    },
                })
            }
            Kind::Building(b) if mine(b.node.player) => Some(ui::House {
                at,
                kind: names::building_shown(b.typ).into(),
                nation: names::nation(b.nation),
                inside: self.inside(id, b),
            }),
            _ => None,
        }
    }

    fn first_house(&self, kind: ui::Building) -> Option<Point> {
        let first = self.houses(names::rules_building(kind)).first().copied()?;
        building(self.state, first).map(|(p, _)| names::point(p))
    }

    fn next_house(&self, at: Point) -> Option<Point> {
        let (id, b) = building_at(self.state, names::rules_point(at))?;
        let all = self.houses(b.typ);
        let here = all.iter().position(|&h| h == id)?;
        let next = all[(here + 1) % all.len()];
        building(self.state, next).map(|(p, _)| names::point(p))
    }

    fn me(&self) -> usize {
        self.player as usize
    }

    fn players(&self) -> Vec<ui::Player> {
        let mission = self.state.mission.as_ref().and_then(|progress| progress.id.mission());
        let player = |(i, p): (usize, &wusel_s2::player::Player)| {
            let (i, who) = (i as u8, &self.who[i]);
            let before = &self.state.players[..i as usize];
            let nth = before.iter().filter(|o| o.is_used() && o.nation == p.nation).count();
            let seat = mission.and_then(|m| m.seats.get(i as usize));
            let leader = seat.map_or_else(|| Character::of(p.nation, nth), |s| s.character);
            ui::Player {
                name: who.name.clone(),
                color: who.color,
                nation: names::nation(p.nation),
                portrait: leader.portrait(),
                computer: p.control != Control::Human,
                ally: i != self.player && self.state.is_ally(self.player, i),
                alive: p.is_used() && !p.defeated,
                ping: who.ping,
                alliance: self.treaty(i, PactKind::Alliance),
                peace: self.treaty(i, PactKind::NonAggression),
            }
        };
        self.state.players.iter().enumerate().map(player).collect()
    }

    fn statistics(&self, player: usize, of: ui::Statistic, period: ui::Period) -> Vec<u32> {
        let Some(p) = self.state.players.get(player) else { return vec![0; ui::STEPS] };
        // Both sides list the kinds in the same order.
        let column = of as usize;
        let points = p.statistics.curves[period as usize].values.iter().map(|v| v[column]);
        curve(points.chain([p.statistics.current.0[column]]).map(|v| v.max(0) as u32))
    }

    fn merchandise(&self, of: ui::Merchandise, period: ui::Period) -> Vec<u32> {
        let statistics = &self.own().statistics;
        let column = of as usize;
        let points = statistics.curves[period as usize].goods.iter().map(|g| g[column]);
        curve(points.chain([statistics.goods[column]]))
    }

    fn messages(&self) -> Vec<ui::Message> {
        self.letters.messages()
    }

    fn ships(&self) -> Vec<ui::Ship> {
        let state = self.state;
        let ship = |&id: &ObjId| {
            let ship = state.ship(id);
            let target = ship.goal.and_then(|place| state.world.seas.harbors.get(place));
            ui::Ship {
                name: state.ship_name(id).to_string(),
                at: names::point(state.pos(id)),
                cargo: self.cargo(id),
                target: target.map(|place| names::point(place.pos)),
                expedition: (ship.state == ShipState::ExpeditionWaiting).then(|| ui::Expedition {
                    ways: ShipDir::ALL.map(|way| state.next_harbor_place(id, way).is_some()),
                    can_land: state.can_settle(id),
                }),
            }
        };
        self.own().ships.iter().map(ship).collect()
    }

    fn ship_at(&self, at: Point) -> Option<usize> {
        let state = self.state;
        let at = names::rules_point(at);
        if !state.world.size().contains(at) {
            return None;
        }
        // Sails stand in front of the two nodes above the ship.
        let below = [Dir::SE, Dir::SW].map(|dir| state.world.next(at, dir));
        let ships = &self.own().ships;
        [at].into_iter().chain(below).find_map(|p| {
            let there = |waits: bool| {
                let is = |id: ObjId| state.pos(id) == p && (state.ship(id).state == ShipState::ExpeditionWaiting) == waits;
                ships.iter().position(|&id| is(id))
            };
            there(true).or_else(|| there(false))
        })
    }

    fn outline(&self, layers: ui::Layers) -> ui::Outline {
        let land = &self.eyes.scene.land;
        ui::Outline {
            image: self.minis.marked(self.minis.get(self.state, self.eyes, self.ground, layers, self.numbers, self.client.live_map), land, layers.square as u32),
            width: land.width,
            height: land.height,
            center: self.center,
            view: self.view,
            leaning: land.edges == Edges::Leaning,
            shift: land.shift,
        }
    }

    fn road(&self, road: &ui::Road, to: Point) -> Option<Vec<(ui::Direction, Point)>> {
        let state = self.state;
        let to = names::rules_point(to);
        let from = names::rules_point(*road.points.last()?);
        if self.watches || !state.world.size().contains(to) || from == to {
            return None;
        }
        let mine = |p| state.world.inside_territory(p, Some(self.player + 1));
        let ends = match state.flag_at(to) {
            Some(flag) => state.node(flag).player == self.player,
            None => mine(to) && state.road_possible(to, road.water),
        };
        // Neither over itself nor back to where it began.
        let used: Vec<Pt> = road.points.iter().map(|&p| names::rules_point(p)).collect();
        if !ends || used.contains(&to) {
            return None;
        }
        let most = match (road.water, state.settings.options.waterway_length) {
            (true, most @ 1..) => (most as u32).saturating_sub(road.route.len() as u32),
            _ => LONGEST_ROAD,
        };
        let free = |p| mine(p) && state.road_possible(p, road.water) && !used.contains(&p);
        let way = self.finder.borrow_mut().free.find(state, from, to, most, Dir::W, free, |_, _| true)?;
        let mut p = from;
        let step = |d: Dir| {
            p = state.world.next(p, d);
            (names::direction(d), names::point(p))
        };
        Some(way.into_iter().map(step).collect())
    }

    fn mission(&self) -> Option<ui::Mission> {
        // Missions are for one person.
        let book = (self.player == HUMAN).then_some(self.book);
        let new = book.and_then(|book| self.page.and_then(|n| book.page(n)));
        let diary = || book.and_then(Book::diary).map(|m| self.with_missing(m.clone()));
        new.cloned().or_else(diary).or_else(|| self.client.mission.clone()).or_else(|| self.contest_text())
    }

    fn goal(&self) -> Vec<String> {
        let at = if self.watches { 0 } else { usize::from(self.player) + 1 };
        self.client.goal.get(at).cloned().unwrap_or_default()
    }

    fn lesson(&self) -> Option<ui::Lesson> {
        self.client.lesson.clone().filter(|_| !self.watches)
    }

    fn asked(&self) -> Option<ui::Asked> {
        self.client.asked.get(usize::from(self.player) + 1).filter(|_| !self.watches).cloned()?
    }

    fn saves(&self) -> Vec<ui::Save> {
        self.client.saves.clone()
    }

    fn save_name(&self) -> String {
        self.client.save_name.clone()
    }

    fn sound(&self) -> ui::Sound {
        self.client.sound
    }

    fn tracks(&self) -> (Vec<String>, Option<usize>) {
        (self.client.tracks.clone(), self.client.track)
    }

    fn first(&self) -> Option<ui::First> {
        let state = self.state;
        self.own().first.map(|own| ui::First {
            wants_castle: !self.watches && state.wants_castle(self.player),
            morale: state.morale(self.player),
            knights: state.possible_knights(self.player),
            gold: self.own().stock.goods[data::Good::Coins],
            sailors: {
                let sails = |&&id: &&ObjId| {
                    let road = state.road(id);
                    road.kind == RoadKind::Water && road.carriers[0].is_some()
                };
                self.own().roads.iter().filter(sails).count() as u32
            },
            transport: state.transport_order(self.player).into_iter().map(|g| names::good(g).into()).collect(),
            evacuation: own.evacuation.into_iter().map(|g| names::good(g).into()).collect(),
            garrisons: own.garrisons,
            castle_knights: own.castle_knights,
            castle_now: self
                .own()
                .hq
                .and_then(|p| building_at(state, p))
                .and_then(|(_, b)| match &b.what {
                    What::Warehouse(store) => Some(data::SOLDIERS.iter().map(|&j| store.people(j)).sum()),
                    _ => None,
                })
                .unwrap_or(0)
                .min(own.castle_knights.into()),
        })
    }

    fn castle_fits(&self, at: Point) -> bool {
        let p = names::rules_point(at);
        self.state.world.size().contains(p) && self.state.castle_possible(p)
    }

    /// What miners could reach from mines around the place, nearer deposits counting more. The
    /// scale is the engine's own: a good mountain full of an ore gives 9.
    fn deposits(&self, at: Point) -> [u8; 4] {
        const REACH: u32 = 12;
        const FULL: u32 = 6000;
        let world = &self.state.world;
        let p = names::rules_point(at);
        if !world.size().contains(p) {
            return [0; 4];
        }
        let mut sums = [0; 4];
        for (q, ring) in world.size().rings(p, REACH) {
            let found = world.land.resource(q);
            let kind = match found.kind {
                ResourceKind::Gold => 0,
                ResourceKind::Iron => 1,
                ResourceKind::Coal => 2,
                ResourceKind::Granite => 3,
                _ => continue,
            };
            sums[kind] += u32::from(found.amount) * (REACH + 1 - ring);
        }
        sums.map(|sum| if sum == 0 { 0 } else { (1 + sum * 8 / FULL).min(9) as u8 })
    }

    fn supply(&self, kind: ui::Building, good: ui::Good) -> Option<u8> {
        use ui::Good as G;
        let typ = names::rules_building(kind);
        let state = self.state;
        let (mut has, mut room) = (0, 0);
        match (typ, good) {
            (BuildingType::Headquarters, _) => {
                for &id in &self.own().sites {
                    let site = state.site(id);
                    let costs = state.numbers().house(site.typ);
                    let (here, all) = match good {
                        G::Boards => (site.boards + site.used_boards, costs.boards),
                        _ => (site.stones + site.used_stones, costs.stones),
                    };
                    has += u32::from(here);
                    room += u32::from(all);
                }
            }
            (BuildingType::Barracks, G::Coins) => {
                for &id in &self.own().military {
                    has += state.military(id).coins;
                    room += state.max_coins(id);
                }
            }
            _ => {
                let space = u32::from(state.numbers().house(typ).space);
                let food = good == G::Fish;
                let wanted = |g: &data::Good| food || good.own() == Some(names::good(*g));
                for id in self.houses(typ) {
                    let Some((_, Building { what: What::Usual(usual), .. })) = building(state, id) else { continue };
                    let goods = typ.info().goods.iter().zip(usual.goods).filter(|(g, _)| wanted(g));
                    has += goods.map(|(_, n)| u32::from(n)).sum::<u32>().min(space);
                    room += space;
                }
            }
        }
        (has.min(room) * 100).checked_div(room).map(|p| p as u8)
    }

    fn score(&self, player: usize, span: usize) -> Vec<[u32; 3]> {
        self.state.players.get(player).map_or(Vec::new(), |p| p.charts.shares(span).collect())
    }

    fn made(&self, good: ui::Good) -> Vec<u32> {
        self.own().charts.made(names::rules_good(good)).collect()
    }

    fn sight(&self, at: Point) -> ui::Sight {
        let (state, p) = (self.state, names::rules_point(at));
        if !state.world.size().contains(p) || (!self.watches && *self.eyes.knows(state, p) == Fog::Unseen) {
            return ui::Sight::default();
        }
        ui::Sight {
            owner: state.world.owner(p).checked_sub(1),
            house: state.building_at(p).is_some(),
            road: state.world.on_road(p),
            kind: match state.object_at(p).and_then(|id| state.obj(id)).map(|o| &o.kind) {
                Some(Kind::Building(b)) if b.node.player == self.player => names::building(b.typ).map(Into::into),
                Some(Kind::Site(s)) if s.node.player == self.player => names::building(s.typ).map(Into::into),
                _ => None,
            },
            jam: state.flag_at(p).is_some_and(|flag| state.node(flag).player == self.player && state.is_jammed(flag)),
        }
    }

    fn everybody(&self, of: ui::Job) -> u32 {
        let people = Job::ALL.into_iter().filter(|&j| names::kept_job(j) == Some(Kept::Job(of)));
        people.map(|j| self.own().stock.people[j]).sum()
    }
}

/// The last [`ui::STEPS`] values, zeros before the beginning.
fn curve(values: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut all: Vec<u32> = values.collect();
    let extra = all.len().saturating_sub(ui::STEPS);
    all.drain(..extra);
    let mut out = vec![0; ui::STEPS - all.len()];
    out.extend(all);
    out
}
