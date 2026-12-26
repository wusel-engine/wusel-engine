// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages of the interface ask: [`Game`], answered from the state.

use crate::census::{Counts, Tally};
use crate::eyes::{Crowd, Eyes};
use crate::lent;
use crate::letters::Letters;
use crate::names;
use crate::orders;
use crate::selection::Selection;
use crate::shared::{Mode, Who};
use std::cell::RefCell;
use std::sync::Arc;
use wusel_formats_s3::contents::{Good, People, Settler};
use wusel_formats_s3::picture::Picture;
use wusel_players::marks::Mark;
use wusel_s3::building::status::Idle;
use wusel_s3::building::{Building, Part, Phase, stock, tower, trade};
use wusel_s3::data;
use wusel_s3::geo::{Pos, rings};
use wusel_s3::kinds::{BuildingKind, Good as Ware, HEALTH_UNIT, MovableKind, Passage, SoldierClass};
use wusel_s3::magic::Spell;
use wusel_s3::movable::Movable;
use wusel_s3::read::Reader;
use wusel_s3::state::State;
use wusel_ui_s3::game as ui;
use wusel_ui_s3::guest::Guest;
use wusel_ui_s3::kinds::{Arm, House, Miracle, is_made_by};
use wusel_ui_s3::look::Thing;
use wusel_view_s3::look::Lent;
use wusel_view_s3::minimap::{self, Painting, Territory};

/// Small maps that were drawn, so that they are not drawn for every picture.
#[derive(Default)]
pub struct Minis {
    list: RefCell<Vec<Mini>>,
    /// What allies show.
    pub marks: Vec<Mark>,
    /// Those with lines on them, which stay as they are for a while: what they were drawn on, and
    /// which marks they have.
    drawn_on: RefCell<Vec<(Arc<Picture>, Vec<Mark>, Arc<Picture>)>>,
}

/// So many of them are kept.
const DRAWN_ON: usize = 4;

/// The same picture with these marks, made only once if none of them moves.
fn with_marks(kept: &RefCell<Vec<(Arc<Picture>, Vec<Mark>, Arc<Picture>)>>, image: Arc<Picture>, marks: Vec<Mark>, draw: impl FnOnce(&mut Picture, &[Mark])) -> Arc<Picture> {
    let mut kept = kept.borrow_mut();
    if let Some(done) = kept.iter().find(|k| Arc::ptr_eq(&k.0, &image) && k.1 == marks) {
        return done.2.clone();
    }
    let mut with = Picture::clone(&image);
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
    show: ui::MapShow,
    size: (u32, u32),
    /// Milliseconds of the game.
    drawn: u32,
    /// The last picture that used it.
    used: u32,
    image: Arc<Picture>,
    /// Its land, and the newer one that is being drawn since `begun`.
    land: Painting,
    next: Option<Painting>,
    begun: u32,
}

/// Milliseconds of the game until a small map is drawn again: people move all
/// the time.
const MINI_AGE: u32 = 1000;
/// The same if it shall always be up to date.
const LIVE_AGE: u32 = 100;
/// Up to so many pixels.
const LIVE_AREA: u32 = 640_000;
/// Pixels of the land that are drawn for one picture of the game.
const PART: usize = 65_536;
/// Small maps of different sizes and layers that are kept.
const MINIS: usize = 6;

impl Minis {
    pub fn forget(&self) {
        self.list.borrow_mut().clear();
    }

    fn get(&self, state: &State, eyes: &Eyes, crowd: &Crowd, show: ui::MapShow, size: (u32, u32), numbers: bool, live: bool) -> Arc<Picture> {
        let mut list = self.list.borrow_mut();
        let now = state.now;
        // Of a large one more has to be moved.
        let times = (size.0 * size.1).div_ceil(LIVE_AREA).max(1);
        let age = if live { (LIVE_AGE * times).min(MINI_AGE) } else { MINI_AGE };
        let options = minimap::Options {
            territory: match show.land {
                ui::Land::Landscape => Territory::Borders,
                ui::Land::Players => Territory::Areas,
                ui::Land::Simple => Territory::Simple,
            },
            buildings: show.buildings,
            settlers: show.settlers != ui::Dots::None,
            only_soldiers: show.settlers == ui::Dots::Soldiers,
            viewer: eyes.player.unwrap_or(wusel_view_s3::scene::NOBODY),
            numbers,
        };
        let (land, players) = (&eyes.scene.land, &eyes.scene.players);
        let picture = |painting: &Painting| {
            let begun = std::time::Instant::now();
            let minimap::Minimap { width, height, rgba } = painting.with(land, &eyes.whole_map(state, crowd), options);
            log::debug!("the people on the small map took {:?}", begun.elapsed());
            Arc::new(Picture { width, height, offset_x: 0, offset_y: 0, rgba })
        };
        if let Some(mini) = list.iter_mut().find(|m| (m.show, m.size) == (show, size)) {
            let young = |since: u32| (since..since + age).contains(&now);
            mini.used = now;
            if mini.next.is_none() && !young(mini.begun) {
                (mini.next, mini.begun) = (Some(Painting::new(size.0, size.1)), now);
            }
            if mini.next.as_mut().is_some_and(|next| next.go_on(land, players, options, PART))
                && let Some(done) = mini.next.take()
            {
                mini.land = done;
            }
            if !young(mini.drawn) {
                (mini.image, mini.drawn) = (picture(&mini.land), now);
            }
            return mini.image.clone();
        }
        while list.len() >= MINIS {
            let oldest = list.iter().enumerate().min_by_key(|(_, m)| m.used).map_or(0, |(i, _)| i);
            list.swap_remove(oldest);
        }
        let begun = std::time::Instant::now();
        let mut painting = Painting::new(size.0, size.1);
        painting.go_on(land, players, options, usize::MAX);
        log::debug!("the land of the small map took {:?}", begun.elapsed());
        let image = picture(&painting);
        // Not all people's maps are due in the same picture.
        let since = now.saturating_sub(eyes.player.map_or(0, |p| p as u32 * 130 % age));
        list.push(Mini { show, size, drawn: since, used: now, image: image.clone(), land: painting, next: None, begun: since });
        image
    }

    /// The same with what allies show now, and with attacks.
    fn marked(&self, image: Arc<Picture>, land: &wusel_view_s3::scene::Land, attacks: &[Mark]) -> Arc<Picture> {
        if self.marks.is_empty() && attacks.is_empty() {
            self.drawn_on.borrow_mut().clear();
            return image;
        }
        with_marks(&self.drawn_on, image, [attacks, &self.marks[..]].concat(), |image, marks| {
            let size = (image.width, image.height);
            for m in marks {
                let at = minimap::place(land, m.at.0.into(), m.at.1.into(), size.0, size.1);
                m.draw(&mut image.rgba, size, at, false, (size.1 as f32 / 160.0).clamp(1.0, 3.0));
            }
        })
    }
}

/// What the client tells about itself, for the pages about saving, sound and
/// the match.
#[derive(Clone, Debug)]
pub struct ClientInfo {
    pub saves: Vec<ui::Save>,
    /// 0 to 100.
    pub effects: u8,
    pub music: u8,
    pub can_save: bool,
    /// Seconds until the match ends, if it has a limit.
    pub left: Option<u32>,
    /// The lines about the goal of the match, by player; first those for
    /// somebody who only watches.
    pub goal: Vec<Vec<String>>,
    /// How the match stands, for those who play here, while [`crate::Table::reads_standing`].
    pub standing: Option<Arc<ui::Standing>>,
    /// What each player is asked, in the same order.
    pub asked: Vec<Option<ui::Asked>>,
    /// What a bar over the land counts for the people here; `None`: there is none.
    pub counters: Option<Vec<ui::Counted>>,
    /// Numbers at the small map.
    pub numbers: Vec<String>,
    /// It is always up to date.
    pub live_map: bool,
    /// Numbers that are ready to be taken for it.
    pub counter_sets: Vec<ui::CounterSet>,
    /// The words for "keep those of now", if the client can.
    pub counter_keeper: Option<String>,
}

impl Default for ClientInfo {
    fn default() -> Self {
        Self { saves: Vec::new(), effects: 80, music: 60, can_save: true, left: None, goal: Vec::new(), standing: None, asked: Vec::new(), counters: None, counter_sets: Vec::new(), counter_keeper: None, numbers: Vec::new(), live_map: false }
    }
}

/// What a person has set in the game's own settings.
#[derive(Clone, Debug)]
pub struct Own {
    /// 0 to 9: 9 only shows the most important messages.
    pub messages: u8,
    /// 0 to 100.
    pub scroll_speed: u8,
    pub edge_scroll: bool,
    pub hears: ui::Hearers,
    /// Whom the person writes to with "individual setup".
    pub marked: wusel_s3::Players,
    /// The numbers at the small map are hidden.
    pub no_numbers: bool,
}

/// One seat's view of the running match.
pub struct Answers<'a> {
    pub state: &'a State,
    /// Nothing: somebody who watches.
    pub player: Option<u8>,
    pub who: &'a [Who],
    /// Everybody's number is to be seen beside their colour.
    pub numbers: bool,
    /// Which looks show what is the player's.
    pub lent: Lent,
    pub counts: Option<&'a Counts>,
    pub tally: Option<&'a Tally>,
    pub letters: &'a Letters,
    /// Attacks are on the small map.
    pub attacks: bool,
    pub chat: &'a [ui::ChatLine],
    pub eyes: &'a Eyes,
    pub crowd: &'a Crowd,
    pub minis: &'a Minis,
    pub client: &'a ClientInfo,
    pub mode: Mode,
    pub own: Own,
    pub selection: &'a Selection,
    /// A place on the part of the player's land the pages are about.
    pub home: Pos,
    /// What the view shows in land pixels: left, top, right, bottom.
    pub area: [f32; 4],
}

impl<'a> Answers<'a> {
    /// Whose pages these are; for somebody who watches, the first player's.
    fn me_or_first(&self) -> u8 {
        self.player.unwrap_or(0)
    }

    fn own_player(&self) -> Option<&'a wusel_s3::player::Player> {
        self.state.players.get(self.me_or_first() as usize)
    }

    fn own_people(&self) -> wusel_s3::kinds::People {
        self.own_player().map_or(wusel_s3::kinds::People::Roman, |p| p.people)
    }

    /// What a good of the pages is for this player.
    fn ware(&self, good: Good) -> Option<Ware> {
        names::own_good(good, self.own_people())
    }

    fn reader(&self) -> Option<Reader<'a>> {
        self.state.read()
    }

    fn settings(&self) -> Option<&'a wusel_s3::economy::settings::Settings> {
        let reader = self.reader()?;
        Some(&reader.partition(reader.partition_at(self.home))?.settings)
    }

    fn stock_of(&self, good: Ware) -> u32 {
        self.reader().map_or(0, |r| r.goods_offered(r.partition_at(self.home), good))
    }

    fn house_info(&self, b: &Building) -> ui::HouseInfo {
        ui::HouseInfo {
            id: b.id.0 as u64,
            house: names::house(b.kind),
            people: names::whose(b.kind, b.people),
            guest: names::guest(b.people),
            work: orders::work(b.priority),
            can_stop: b.priorities().contains(&wusel_s3::kinds::Priority::Stopped),
            has_area: b.is_finished() && self.state.numbers().house_of(b.people, b.kind).radius > 0 && !b.kind.is_military(),
            goods: self.goods_of(b),
            makes: self.makes(b),
            why: self.why_idle(b),
            runs: Some(b.last_runs()).filter(|runs| b.is_finished() && !runs.is_empty()).map(|runs| {
                let made = runs.iter().filter(|&&made| made).count();
                [made as u8, (runs.len() - made) as u8]
            }),
            inside: self.inside(b),
        }
    }

    /// Whether somebody can still learn the work of a building.
    pub(crate) fn has_carrier(&self, b: &Building) -> bool {
        let home = self.reader().and_then(|r| r.partition(r.partition_at(b.door())));
        home.is_some_and(|p| p.idle_bearers() > 0)
    }

    fn why_idle(&self, b: &Building) -> Option<ui::Why> {
        let reader = self.reader()?;
        let goods = |goods: Vec<Ware>| goods.into_iter().map(names::good).collect();
        Some(match reader.why_idle(b.id)? {
            Idle::Stopped => ui::Why::Stopped,
            Idle::NoWorker { tool: Some(tool), .. } => ui::Why::NoTool(names::good(tool)),
            Idle::NoWorker { .. } if self.has_carrier(b) => ui::Why::NoWorker,
            Idle::NoWorker { .. } => ui::Why::NoCarrier,
            Idle::NoGoods(missing) => ui::Why::NoGoods(goods(missing)),
            Idle::Hungry(_) => ui::Why::Hungry,
            Idle::NoRoom(_) => ui::Why::NoRoom,
            Idle::Enough(_) => ui::Why::Enough,
            Idle::NothingFound if b.kind.is_mine() => ui::Why::Empty,
            Idle::NothingFound => ui::Why::NothingFound,
            Idle::NoOrders => ui::Why::NoOrders,
            Idle::Growing => ui::Why::Growing,
            Idle::NoPatients => ui::Why::NoPatients,
        })
    }

    /// The good a workshop is for, if it makes only one.
    fn makes(&self, b: &Building) -> Option<(Good, u32)> {
        let reader = self.reader().filter(|_| b.is_finished() && Some(b.player) == self.player)?;
        let [only] = b.data().gives[..] else { return None };
        let good = only.good.filter(|_| b.data().worker.is_some())?;
        Some((names::good(good), reader.goods_offered(reader.partition_at(b.door()), good)))
    }

    /// What lies in front of a building or is still to be brought to a site.
    fn goods_of(&self, b: &Building) -> Vec<(Good, u32)> {
        let mut result: Vec<(Good, u32)> = Vec::new();
        let mut add = |good: Ware, count: u32| {
            let good = names::good(good);
            match result.iter_mut().find(|r| r.0 == good) {
                Some(r) => r.1 += count,
                None => result.push((good, count)),
            }
        };
        if !b.is_finished() {
            for request in b.requests().filter_map(|key| self.state.economy.requests.get(key)) {
                add(request.good, request.missing.unwrap_or(0) as u32);
            }
            result.retain(|r| r.1 > 0);
            return result;
        }
        let Some(reader) = self.reader() else { return result };
        let data = b.data();
        for stack in data.wants.iter().chain(&data.gives) {
            if let Some(good) = stack.good {
                add(good, reader.stack_size(b.pos.plus(stack.at), good) as u32);
            }
        }
        result
    }

    fn inside(&self, b: &Building) -> ui::Inside {
        if !b.is_finished() {
            let levelled = matches!(b.phase, Phase::Placed | Phase::Levelling).then(|| self.levelled(b));
            return ui::Inside::Site { levelled };
        }
        match &b.part {
            Part::Mine(mine) => ui::Inside::Mine { findings: mine.productivity().min(100) as u8 },
            Part::Tower(_) => ui::Inside::Soldiers(self.garrison(b)),
            Part::Stock(_) => {
                let takes = Ware::droppable().iter().copied();
                let reader = self.reader();
                let takes = takes.filter(|&g| reader.is_some_and(|r| stock::accepts(r, b.id, g)));
                let own = |g: &Ware| self.ware(names::good(*g)) == Some(*g);
                ui::Inside::Store { takes: takes.filter(own).map(names::good).collect() }
            }
            Part::Market(_) | Part::Harbor(_) => {
                let Some(trade) = b.trade() else { return ui::Inside::Plain };
                let amount = |n: u32| if n == trade::UNLIMITED { ui::UNLIMITED } else { n.min(999) as u16 };
                ui::Inside::Trade(ui::Trade {
                    by_sea: matches!(b.part, Part::Harbor(_)),
                    goods: {
                        let own = trade.orders.iter().filter(|o| self.ware(names::good(o.0)) == Some(o.0));
                        own.map(|&(g, n)| (names::good(g), amount(n))).collect()
                    },
                    places: trade.waypoints.map(|w| w.is_some()),
                    has_dock: b.dock().is_some(),
                })
            }
            Part::Dockyard(yard) => {
                let making = yard.order.map(|kind| match kind {
                    MovableKind::CargoShip => ui::Product::TradeShip,
                    _ => ui::Product::TransportShip,
                });
                ui::Inside::Shipyard(ui::Shipyard { has_dock: yard.dock.is_some(), making })
            }
            Part::MachineHall(hall) => {
                let loads = self.state.numbers().machine(b.people).needs_ammo();
                ui::Inside::Machines { machine: hall.machine, ammo: loads.then_some(hall.ammunition) }
            },
            _ => ui::Inside::Plain,
        }
    }

    /// Percent of a building site that is even already.
    fn levelled(&self, b: &Building) -> u8 {
        let Some(land) = self.state.land() else { return 0 };
        use wusel_s3::ground::Ground;
        let all = b.data().area.len().max(1);
        let even = b.data().area_at(b.pos).filter(|&p| land.height(p) == b.height).count();
        (even * 100 / all) as u8
    }

    fn garrison(&self, b: &Building) -> ui::Garrison {
        let Part::Tower(t) = &b.part else { return ui::Garrison::default() };
        let mut result = ui::Garrison::default();
        for (place, about) in t.places.iter().zip(self.state.numbers().garrison(b.people, b.kind)) {
            let kind = |id| self.state.movables.get(id).map(|m: &Movable| names::settler(m.kind));
            let shown = match *place {
                tower::Place::Empty => ui::Place::Empty,
                tower::Place::Wanted(_) | tower::Place::Coming(..) => ui::Place::Called,
                tower::Place::Inside(id) | tower::Place::AtDoor(id) => {
                    kind(id).map_or(ui::Place::Empty, ui::Place::Taken)
                }
            };
            match about.class {
                SoldierClass::Bowman => result.bowmen.push(shown),
                SoldierClass::Infantry => result.infantry.push(shown),
            }
        }
        result.count = names::ARMS.map(|arm| orders::garrison_count(self.state, b.id, arm));
        result.near = names::ARMS.map(|arm| self.reader().map_or(0, |r| r.soldiers_near(b.id, arm).min(999) as u16));
        result
    }

    fn ship_info(&self, m: &Movable) -> ui::ShipInfo {
        let mut people: Vec<(Settler, u32)> = Vec::new();
        let mut goods: Vec<(Good, u32)> = Vec::new();
        if let Some(t) = m.transport() {
            for kind in t.passengers.iter().filter_map(|&id| self.state.movables.get(id)).map(|m| names::settler(m.kind)) {
                match people.iter_mut().find(|p| p.0 == kind) {
                    Some(p) => p.1 += 1,
                    None => people.push((kind, 1)),
                }
            }
            goods.extend(t.cargo.iter().map(|&(g, n)| (names::good(g), n as u32)));
        }
        ui::ShipInfo {
            id: m.id.0 as u64,
            trade: m.kind == MovableKind::CargoShip,
            can_unload: !people.is_empty() && is_at_coast(self.state, m.pos),
            people,
            goods,
        }
    }

    fn is_ally(&self, other: u8) -> bool {
        self.player.is_some_and(|me| me == other || self.reader().is_some_and(|r| r.same_team(me, other)))
    }

    fn score(&self, player: u8, counts: &Counts) -> [u32; 9] {
        let Some(p) = self.state.players.get(player as usize) else { return [0; 9] };
        let made = |goods: &[Ware]| goods.iter().map(|g| p.statistics.produced.get(g.index()).copied().unwrap_or(0)).sum();
        let settlers = counts.civilians + counts.soldiers;
        let buildings = counts.all_buildings();
        let food: u32 = made(&[Ware::Bread, Ware::Meat, Ware::Fish]);
        let mines: u32 = made(&[Ware::Coal, Ware::IronOre, Ware::GoldOre, Ware::Gems, Ware::Sulfur]);
        let gold: u32 = made(&[Ware::Gold]);
        let manna = p.mana.amount;
        let (soldiers, battles) = (p.statistics.soldiers, p.statistics.kills);
        let sum = [settlers, buildings * 5, food, mines, gold * 5, manna, soldiers * 2, battles * 2];
        [sum.iter().sum(), settlers, buildings, food, mines, gold, manna, soldiers, battles]
    }

    /// Soldiers of an arm and a rank, and what they are worth.
    fn troop(&self, arm: Arm, level: u8) -> ui::Troop {
        let (people, numbers) = (self.own_people(), self.state.numbers());
        let kind = people.soldier(names::arm(arm), level);
        // (their gold counts, or the lack of it)
        let abroad = self.reader().zip(self.player).map_or(0, |(r, p)| r.combat_strength(p, false));
        ui::Troop {
            count: ui::Game::settlers(self, arm.soldier(level.into())),
            hit: ((numbers.person(kind).damage * abroad + 500) / 1000).clamp(0, 9999) as u16,
            health: (numbers.health(people, kind) / HEALTH_UNIT).clamp(0, 9999) as u16,
        }
    }
}

/// Whether a ship can set people ashore here. The rules ask for a free place;
/// for the button land is enough.
fn is_at_coast(state: &State, ship: Pos) -> bool {
    use wusel_s3::ground::Ground;
    let is_land = |land: &wusel_s3::land::S3Ground, p| land.inside(p) && land.passage(p) == Passage::Land;
    state.land().is_some_and(|land| rings(ship, 2, 8).any(|p| is_land(land, p)))
}

/// The middle of the mage's page: how far the manna goes.
fn percent(have: u32, price: u32) -> u8 {
    (have as u64 * 100 / price.max(1) as u64).min(100) as u8
}

impl ui::Game for Answers<'_> {
    fn people(&self) -> People {
        names::people(self.own_people())
    }

    fn guest(&self) -> Option<Guest> {
        names::guest(self.own_people())
    }

    fn lent(&self, thing: Thing) -> Option<u8> {
        self.lent[lent::group(thing) as usize]
    }

    fn me(&self) -> u8 {
        self.me_or_first()
    }

    fn players(&self) -> Vec<ui::Player> {
        let all = self.state.players.iter().enumerate().filter(|(_, p)| p.takes_part());
        all.map(|(i, p)| {
            let who = &self.who[i.min(self.who.len().saturating_sub(1))];
            ui::Player {
                number: i as u8,
                name: who.name.clone(),
                people: names::people(p.people),
                color: who.color,
                team: p.team,
                human: who.human,
                gone: p.lost || who.gone,
                hears: self.own.marked.contains(i),
                ally: self.is_ally(i as u8),
                offers: self.reader().is_some_and(|r| r.offers_alliance(i as u8, self.me_or_first())),
            }
        })
        .collect()
    }

    fn status(&self) -> ui::Status {
        ui::Status {
            paused: self.mode.paused,
            alone: !self.mode.network,
            can_save: self.client.can_save,
            tries: self.mode.tries,
            time: self.state.now / 1000,
            left: self.client.left,
        }
    }

    fn numbers(&self) -> Vec<String> {
        if self.own.no_numbers { Vec::new() } else { self.client.numbers.clone() }
    }

    fn goal(&self) -> Vec<String> {
        let at = self.player.map_or(0, |p| usize::from(p) + 1);
        self.client.goal.get(at).cloned().unwrap_or_default()
    }

    fn asked(&self) -> Option<ui::Asked> {
        self.client.asked.get(usize::from(self.player?) + 1).cloned()?
    }

    fn map_size(&self) -> (u16, u16) {
        let (w, h) = self.state.size();
        (w.max(0) as u16, h.max(0) as u16)
    }

    fn minimap(&self, show: ui::MapShow, width: u32, height: u32) -> Option<ui::Minimap> {
        if width == 0 || height == 0 {
            return None;
        }
        let image = self.minis.get(self.state, self.eyes, self.crowd, show, (width, height), self.numbers, self.client.live_map);
        let attacks: Vec<Mark> = if self.attacks { self.letters.attacks(self.state.now).collect() } else { Vec::new() };
        let image = self.minis.marked(image, &self.eyes.scene.land, &attacks);
        let [x, y, w, h] = minimap::frame(&self.eyes.scene.land, self.area, width, height);
        let part = |v: f32, all: u32| (v / all as f32).clamp(0.0, 1.0);
        let view = [part(x, width), part(y, height), part(x + w, width), part(y + h, height)];
        Some(ui::Minimap { image, view })
    }

    fn can_build(&self, house: House) -> bool {
        let people = self.own_player().map(|p| p.people);
        match (people, names::own_house(house, self.own_people())) {
            (Some(people), Some(kind)) => {
                let is_allowed = kind != BuildingKind::StoneMine || self.state.options.stone_mine;
                self.player.is_some() && is_allowed && data::building(people, kind).is_some()
            }
            _ => false,
        }
    }

    fn count(&self, house: House) -> (u32, u32) {
        let kind = names::own_house(house, self.own_people());
        self.counts.zip(kind).map_or((0, 0), |(c, kind)| c.buildings(kind))
    }

    fn counters(&self) -> Option<Vec<ui::Counter>> {
        use ui::Counted as C;
        let (chosen, _) = self.client.counters.as_ref().zip(self.player)?;
        let counts = self.counts?;
        let count = |what: ui::Counted| {
            let n = match what {
                C::Good(good) if !is_made_by(good, ui::Game::people(self), ui::Game::guest(self)) => return None,
                C::Good(good) => counts.goods(self.ware(good)?),
                C::Carriers => counts.idle[0],
                C::Diggers => counts.idle[1],
                C::Builders => counts.idle[2],
                C::Workers => counts.idle[3],
                C::Soldiers => counts.soldiers,
                C::Strength => counts.strength,
            };
            Some(ui::Counter { what, n, shown: chosen.iter().position(|c| *c == what) })
        };
        Some(C::all().filter_map(count).collect())
    }

    fn counter_sets(&self) -> (Vec<ui::CounterSet>, Option<String>) {
        (self.client.counter_sets.clone(), self.client.counter_keeper.clone())
    }

    fn stock(&self, good: Good) -> u32 {
        self.ware(good).map_or(0, |g| self.stock_of(g))
    }

    fn is_stored(&self, good: Good) -> bool {
        let good = self.ware(good);
        good.zip(self.settings()).is_some_and(|(g, s)| s.stock.get(g.index()).copied().unwrap_or(false))
    }

    fn shares(&self, good: Good) -> Vec<(House, u8)> {
        let shares = self.ware(good).zip(self.settings()).and_then(|(g, s)| s.distribution(g));
        let shares = shares.into_iter().flat_map(|s| s.iter());
        shares.map(|(kind, share)| (names::house(kind), share.min(100) as u8)).collect()
    }

    fn transport(&self) -> Vec<Good> {
        let order = self.settings().map_or(&Ware::DEFAULT_PRIORITIES[..], |s| &s.priorities);
        // Goods of peoples of another game have no place of their own.
        order.iter().filter(|&&g| self.ware(names::good(g)) == Some(g)).map(|&g| names::good(g)).collect()
    }

    fn production(&self, good: Good) -> (u8, u8) {
        let Some((good, settings)) = self.ware(good).zip(self.settings()) else { return (0, 0) };
        let p = &settings.production;
        let share = p.weapon_shares.get(good) + p.tool_shares.get(good);
        (p.ordered(good).min(99) as u8, share.min(100) as u8)
    }

    fn target(&self, building: Option<ui::Id>, good: Good) -> Option<u16> {
        let good = self.ware(good).filter(|_| self.state.options.stock_targets)?;
        let house = building.map(|id| self.state.buildings.get(orders::building_id(id)));
        let at = house.map_or(Some(self.home), |b| Some(b?.door()))?;
        Some(self.reader()?.target(at, good).into())
    }

    fn produced(&self, good: Good) -> Vec<u32> {
        let Some((good, player)) = self.ware(good).zip(self.own_player()) else { return Vec::new() };
        self.tally.map_or(Vec::new(), |t| t.of(good, &player.statistics.produced))
    }

    fn settlers(&self, kind: Settler) -> u32 {
        self.counts.zip(names::own_settler(kind, self.own_people())).map_or(0, |(c, kind)| c.settlers(kind))
    }

    fn beds(&self) -> ui::Beds {
        let beds = self.own_player().map_or(0, |p| p.beds().0);
        let (civilians, soldiers) = self.counts.map_or((0, 0), |c| (c.civilians, c.soldiers));
        ui::Beds { beds, civilians, soldiers }
    }

    fn professions(&self) -> ui::Professions {
        let Some(p) = self.settings().map(|s| &s.professions) else { return ui::Professions::default() };
        let of = |l: &wusel_s3::economy::settings::Limit| l.target.clamp(0, 100) as u8;
        ui::Professions { carriers: of(&p.bearers), diggers: of(&p.diggers), builders: of(&p.bricklayers) }
    }

    fn army(&self) -> ui::Army {
        let Some(player) = self.own_player() else { return ui::Army::default() };
        let mana = &player.mana;
        // without those who have to stay carriers
        let spare = self.settings().map_or(0, |s| s.professions.spare_bearers()) as usize;
        let free = self.reader().and_then(|r| r.partition(r.partition_at(self.home))).map_or(0, |p| p.idle_bearers()).min(spare);
        ui::Army {
            offensive: self.counts.map_or(0, |c| c.strength.min(255) as u8),
            levels: names::ARMS.map(|a| mana.level(a)),
            can_promote: names::ARMS.map(|a| mana.can_promote(a, self.state.numbers())),
            // The rules do it at once.
            promoting: None,
            promotion: mana.promotion_progress(self.state.numbers()).map_or(0, |(made, step)| percent(made, step)),
            weapons: Arm::ALL.map(|a| self.stock(a.weapon()).min(999) as u16),
            ordered: names::ARMS.map(|a| player.recruits.ordered[a as usize]),
            automatic: player.recruits.automatic,
            free: free as u32,
            troops: Arm::ALL.map(|arm| [0, 1, 2].map(|level| self.troop(arm, level))),
        }
    }

    fn manna(&self, miracle: Miracle) -> u8 {
        let spell: Option<Spell> = names::spell(miracle);
        self.own_player().zip(spell).map_or(0, |(p, s)| percent(p.mana.amount, p.mana.price(s, self.state.numbers())))
    }

    fn selection(&self) -> ui::Selection {
        if let Some(b) = self.selection.building().and_then(|id| self.state.buildings.get(id)) {
            return ui::Selection::House(Box::new(self.house_info(b)));
        }
        let all: Vec<&Movable> =
            self.selection.movables().iter().filter_map(|&id| self.state.movables.get(id)).collect();
        match all[..] {
            [] => ui::Selection::Nothing,
            [ship, ..] if ship.kind.is_ship() => ui::Selection::Ship(Box::new(self.ship_info(ship))),
            _ if all.iter().all(|m| m.kind.is_machine()) => {
                let numbers = self.state.numbers();
                let loads = |m: &Movable| numbers.machine_kind(m.kind).is_some_and(|n| n.needs_ammo());
                let ammo = all.iter().filter(|m| loads(m)).filter_map(|m| m.ammo()).map(u32::from);
                let ammo = all.iter().any(|m| loads(m)).then(|| ammo.sum());
                ui::Selection::Machines { count: all.len() as u32, ammo }
            }
            _ => {
                let mut list: Vec<ui::Picked> = Vec::new();
                for m in all {
                    let (kind, hurt) = (names::settler(m.kind), m.is_wounded(self.state) as u32);
                    match list.iter_mut().find(|p| p.kind == kind) {
                        Some(p) => (p.count, p.wounded) = (p.count + 1, p.wounded + hurt),
                        None => list.push(ui::Picked { kind, count: 1, wounded: hurt }),
                    }
                }
                list.sort_by_key(|p| p.kind as usize);
                ui::Selection::Settlers(list)
            }
        }
    }

    fn selection_number(&self) -> u32 {
        self.selection.number()
    }

    fn messages(&self) -> Vec<ui::Message> {
        self.letters.messages(self.own.messages)
    }

    fn chat(&self) -> Vec<ui::ChatLine> {
        self.chat.to_vec()
    }

    fn saves(&self) -> Vec<ui::Save> {
        self.client.saves.clone()
    }

    fn settings(&self) -> ui::Settings {
        ui::Settings {
            effects: self.client.effects,
            music: self.client.music,
            messages: self.own.messages,
            scroll_speed: self.own.scroll_speed,
            edge_scroll: self.own.edge_scroll,
            hears: self.own.hears,
        }
    }

    fn end(&self) -> Option<ui::End> {
        let me = self.state.players.get(self.player? as usize)?;
        let outcome = match (me.won, me.lost) {
            (true, _) => ui::Outcome::Won,
            (_, true) => ui::Outcome::Lost,
            _ => return None,
        };
        let mut census = crate::census::Census::default();
        census.take(self.state, true);
        let rows = self.state.players.iter().enumerate().filter(|(_, p)| p.takes_part());
        // (as the players agreed: those who are still playing keep theirs to themselves)
        let shows = |i: usize| self.reader().zip(self.player).is_none_or(|(r, me)| r.shows_statistics(me, i as u8));
        let rows = rows.filter(|(i, _)| shows(*i)).filter_map(|(i, _)| {
            let who = self.who.get(i)?;
            let values = self.score(i as u8, census.of(i as u8)?);
            Some(ui::Score { name: who.name.clone(), color: who.color, values })
        });
        Some(ui::End { outcome, rows: rows.collect() })
    }

    fn standing(&self) -> Option<Arc<ui::Standing>> {
        self.client.standing.clone()
    }
}
