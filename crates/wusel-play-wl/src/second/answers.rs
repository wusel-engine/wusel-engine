// SPDX-License-Identifier: GPL-3.0-or-later

//! What the windows of Settlers II get to know of a match of Widelands.

use super::names::Word;
use super::orders::{self, item_of};
use super::{Book, Memo, kept, pages, point, pt, questions};
use crate::art::Rgb;
use crate::ask::{Ask, Shown};
use crate::pages::{Sort, key, paper, plain};
use crate::seat::{self, Around, Read};
use crate::{act::Topic, window::Window};
use std::cell::RefCell;
use std::sync::Arc;
use wusel_formats_s2::Image;
use wusel_formats_s2::content::{Nation, Size, io};
use wusel_formats_wl::model::{BuildingId, BuildingKind, Item, Wares};
use wusel_s2::geometry::{Dir, Pt};
use wusel_players::marks::Mark;
use wusel_ui_s2::game::{self as ui, Building, Good, Inside, Job, Kept, Layers, Merchandise, Period, Point, STEPS, Statistic};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::look::Pic;
use wusel_view_wl::pictures::Index;
use wusel_view_wl::{Eyes, minimap};
use wusel_wl::building::{self, Former, Use};
use wusel_wl::diary::Count;
use wusel_wl::economy::Policy;
use wusel_wl::ground::caps;
use wusel_wl::ship::{Goal, Phase};
use wusel_wl::state::{Class, State, number};
use wusel_wl::Id;

/// What a seat's windows need besides [`Around`].
#[derive(Clone, Copy)]
pub struct Stand<'a> {
    pub book: &'a Book,
    pub eyes: &'a Eyes,
    /// The colours of the terrains on the small map.
    pub terrain: &'a [Rgb],
    /// In which everybody is seen there.
    pub colors: &'a [Rgb],
    pub index: &'a Index,
    /// What allies show on it, and another number whenever that looks different.
    pub marks: &'a [Mark],
    pub beat: u32,
}

/// What takes long to find out. The small maps that were drawn last, with their time and who was where.
#[derive(Default)]
pub struct Minis {
    maps: RefCell<Vec<(Layers, (u32, u32), Arc<Image>)>>,
    /// Between which markets people can walk, and when that was found out.
    ways: RefCell<Vec<([Id; 2], u32, bool)>>,
}

impl Minis {
    pub fn forget(&self) {
        self.maps.borrow_mut().clear();
        self.ways.borrow_mut().clear();
    }

    /// [`State::can_trade`], looked up again every other second.
    pub(super) fn can_trade(&self, state: &State, a: Id, b: Id) -> bool {
        let now = state.time / 2000;
        let mut list = self.ways.borrow_mut();
        list.retain(|w| w.1 == now);
        if let Some(known) = list.iter().find(|w| w.0 == [a, b]) {
            return known.2;
        }
        let can = state.can_trade(a, b);
        list.push(([a, b], now, can));
        can
    }

    fn get(&self, state: &State, stand: Stand, layers: Layers, numbers: bool) -> Arc<Image> {
        // (soldiers blink twice a second; large maps take longer to draw)
        let pace = 500 * (state.ground.size.count() as u32).div_ceil(1 << 15).min(6);
        let now = (state.time / pace, stand.beat);
        let mut list = self.maps.borrow_mut();
        if let Some(done) = list.iter().find(|m| m.0 == layers && m.1 == now) {
            return done.2.clone();
        }
        list.retain(|m| m.0 != layers && m.1 == now);
        let shown = minimap::Layers {
            terrain: true,
            owner: layers.territory,
            flags: layers.roads,
            roads: layers.roads,
            buildings: layers.houses,
            traffic: false,
            attacks: true,
            numbers,
        };
        let (width, height) = minimap::size(stand.eyes);
        stand.index.wear(stand.colors);
        let mut rgba = minimap::draw(stand.eyes, state, stand.terrain, shown);
        for m in stand.marks {
            m.draw(&mut rgba, (width, height), [f32::from(m.at.0) * 2.0 + f32::from(m.at.1 & 1), m.at.1.into()], true, 1.0);
        }
        let mut image = Image { width, height, origin_x: 0, origin_y: 0, rgba };
        if layers.square > 0 {
            image = square(&image, layers.square.into());
        }
        let image = Arc::new(image);
        list.push((layers, now, image.clone()));
        image
    }
}

/// The whole picture with sides of one length.
fn square(image: &Image, side: u32) -> Image {
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let at = ((y * image.height / side * image.width + x * image.width / side) * 4) as usize;
            rgba.extend_from_slice(&image.rgba[at..at + 4]);
        }
    }
    Image { width: side, height: side, origin_x: 0, origin_y: 0, rgba }
}

pub struct Answers<'a> {
    pub(super) a: Around<'a>,
    pub(super) stand: Stand<'a>,
    pub(super) book: &'a Book,
    /// Nobody: watches.
    pub(super) player: Option<u8>,
    /// Whose numbers are shown.
    pub(super) me: u8,
    /// Gives orders.
    pub(super) rules: bool,
    pub(super) memo: &'a Memo,
    read: &'a Read,
    shown: &'a Shown,
    pub(super) minis: &'a Minis,
    /// Everybody who plays.
    playing: Vec<u8>,
    /// The middle of the view, and its size in nodes.
    center: Pt,
    view: (u16, u16),
    window: Window,
}

/// What belongs to a seat of that.
pub struct Own<'a> {
    pub player: Option<u8>,
    pub memo: &'a Memo,
    pub read: &'a Read,
    pub shown: &'a Shown,
    pub minis: &'a Minis,
    pub center: Pt,
    pub view: (u16, u16),
}

fn small(n: u32) -> u8 {
    n.min(255) as u8
}

/// The last value before each of the times, for a curve of `minutes` that ends now.
fn steps(curve: &[(f32, f32)], minutes: u32) -> Vec<u32> {
    let Some(end) = curve.last().map(|l| l.0) else { return vec![0; STEPS] };
    let at = |n: usize| end - minutes as f32 * (STEPS - 1 - n) as f32 / (STEPS - 1) as f32;
    (0..STEPS).map(|n| curve.iter().rev().find(|c| c.0 <= at(n) + 0.001).map_or(0, |c| c.1.max(0.0) as u32)).collect()
}

impl<'a> Answers<'a> {
    pub fn new(a: Around<'a>, stand: Stand<'a>, own: Own<'a>) -> Answers<'a> {
        let window = Window::new(0, Topic::Messages);
        let Own { player, memo, read, shown, minis, center, view } = own;
        let mut all = Answers { a, stand, book: stand.book, player, me: 1, rules: false, memo, read, shown, minis, playing: orders::playing(a.state), center, view, window };
        let ask = all.ask();
        let (me, rules) = (ask.subject(), player.is_some_and(|p| ask.rules(p)));
        (all.me, all.rules) = (me, rules);
        all
    }

    pub(super) fn ask(&self) -> Ask<'_> {
        Ask {
            state: self.a.state,
            texts: self.a.texts,
            player: self.player,
            who: self.a.who,
            mode: self.a.mode,
            client: self.a.client,
            folder: self.a.folder,
            options: self.a.options,
            keys: self.a.keys,
            shown: self.shown,
            read: self.read,
            typing: None,
            window: &self.window,
        }
    }

    pub(super) fn nation_of(&self, player: u8) -> Nation {
        self.book.nations.get(usize::from(player)).copied().unwrap_or(Nation::Romans)
    }

    /// An own building, or anybody's for somebody who watches.
    fn known(&self, at: Point) -> Option<(Id, &'a building::Building)> {
        let state = self.a.state;
        if !state.ground.size.contains(pt(at)) {
            return None;
        }
        let id = orders::house_at(state, pt(at))?;
        Some((id, state.as_building(id)?)).filter(|_| self.ask().sees_into(state.owner(id)))
    }

    fn house_of(&self, id: Id, b: &building::Building) -> Inside {
        let state = self.a.state;
        let owner = state.owner(id);
        match &b.part {
            Use::Construction(_) => Inside::Materials(self.materials(b)),
            Use::Dismantling(_) => {
                let there = b.queues.iter().filter_map(|q| Some((good(q.item)?, ui::Material { needed: small(q.size), stored: small(q.filled()), used: 0 })));
                Inside::Materials(there.collect())
            }
            Use::Production(p) | Use::Training(p, _) => {
                let needs = b.queues.iter().filter_map(|q| Some(ui::Need { good: good(q.item)?, stored: small(q.filled()), room: small(q.size) }));
                let makes = match &state.data.buildings[b.kind.index()].kind {
                    BuildingKind::ProductionSite(s) | BuildingKind::TrainingSite(s, _) => pages::made_by(s).into_iter().find_map(good),
                    _ => None,
                };
                Inside::Work(ui::Work {
                    occupied: p.complete(),
                    productivity: Some(small(p.productivity())),
                    stopped: p.stopped,
                    needs: needs.collect(),
                    worker: p.positions.first().map(|p| Job::Other(p.kind.0)),
                    makes,
                    ..ui::Work::default()
                })
            }
            Use::Military(m) => {
                let most: u32 = self.most(state.tribe(owner).soldier).iter().sum();
                let soldiers = state.stationed_soldiers(id).into_iter().filter_map(|s| {
                    let one = state.as_soldier(s)?;
                    let learned: u32 = one.levels.iter().map(|l| u32::from(*l)).sum();
                    let full = state.max_health(s);
                    Some(ui::Soldier { rank: small(learned * 4 / most.max(1)).min(4), health: small(one.health / 100), full_health: small(full / 100), ..ui::Soldier::default() })
                });
                Inside::Soldiers(ui::Garrison { soldiers: soldiers.collect(), room: small(m.capacity), ..ui::Garrison::default() })
            }
            Use::Warehouse(w) => {
                let items: Vec<Item> = [Class::Wares, Class::Workers].into_iter().flat_map(|c| self.ask().order(owner, c)).flatten().collect();
                let order = |i: &Item| {
                    let policy = w.policy(*i);
                    let order = ui::StoreOrder { take_out: policy == Policy::Remove, stop: policy == Policy::DontStock, collect: policy == Policy::Prefer };
                    (policy != Policy::Normal).then(|| (kept(*i), order))
                };
                let dock = w.dock.and_then(|d| state.as_dock(d)).filter(|_| state.seafaring);
                Inside::Store(ui::Store {
                    stock: ui::Stock { items: items.iter().map(|i| (kept(*i), w.stock(*i))).filter(|i| i.1 > 0).collect() },
                    orders: items.iter().filter_map(order).collect(),
                    expedition: dock.map(|d| d.collecting),
                    ..ui::Store::default()
                })
            }
            Use::Market(_) => Inside::Work(ui::Work { occupied: true, ..ui::Work::default() }),
        }
    }

    /// Everything a site needs, and how much of it is there and built in.
    fn materials(&self, b: &building::Building) -> Vec<(Good, ui::Material)> {
        let data = &self.a.state.data;
        let former: Vec<BuildingId> = b.former.iter().filter_map(|f| if let Former::Building(was) = f { Some(*was) } else { None }).collect();
        let first = |b: BuildingId| data.buildings[b.index()].buildcost.clone().unwrap_or_default();
        let better = |b: BuildingId| data.buildings[b.index()].enhancement.as_ref().map(|e| e.cost.clone()).unwrap_or_default();
        let cost = bill(&former, b.construction().map_or(0, |s| s.stages as usize), b.meant(), first, better);
        let mut all: Vec<(Good, ui::Material)> = Vec::new();
        for (ware, n) in &cost {
            let (left, there) = b.queue(Item::Ware(*ware)).map_or((0, 0), |q| (b.queues[q].size, b.queues[q].filled()));
            all.push((Good::Other(ware.0), ui::Material { needed: small((*n).max(left)), stored: small(there), used: small(n.saturating_sub(left)) }));
        }
        for q in b.queues.iter().filter(|q| !cost.iter().any(|c| Item::Ware(c.0) == q.item)) {
            if let Some(g) = good(q.item) {
                all.push((g, ui::Material { needed: small(q.size), stored: small(q.filled()), used: 0 }));
            }
        }
        all
    }

    /// A building that cannot be burnt down.
    fn stays(&self, id: Id) -> bool {
        let state = self.a.state;
        state.as_building(id).is_some_and(|b| b.blocked || (b.site().is_none() && !state.data.buildings[b.kind.index()].destructible))
    }

    /// An enemy's building that soldiers could go to.
    fn can_be_attacked(&self, at: Pt) -> Option<Id> {
        let (state, me) = (self.a.state, self.player?);
        let id = orders::house_at(state, at)?;
        (state.hostile(me, state.owner(id)) && state.sees(me, at) && state.attackable(id)).then_some(id)
    }

    /// How much of a group of wares was made until each look, and how much there was.
    fn looks(&self, player: u8, of: Merchandise) -> Vec<(u32, u32, u32)> {
        let mut made = 0u32;
        let one = |l: &wusel_wl::diary::Look| {
            let wares = l.wares.get(usize::from(player)).map_or(&[][..], |w| &w[..]);
            let here = wares.iter().filter(|w| self.book.groups.get(usize::from(w.0)) == Some(&Some(of)));
            let (more, there) = here.fold((0u32, 0u32), |sum, w| (sum.0 + w.1, sum.1 + w.3));
            made += more;
            (l.time, made, there)
        };
        self.a.client.diary.looks().iter().map(one).collect()
    }

    fn goal_at(&self, goal: Goal) -> Option<Point> {
        let state = self.a.state;
        Some(point(match goal {
            Goal::Dock(d) => state.as_building(state.as_dock(d)?.port)?.at,
            Goal::Ship(s) => state.as_bob(s)?.at,
            Goal::Space(p) => p,
        }))
    }
}

fn good(item: Item) -> Option<Good> {
    if let Item::Ware(w) = item { Some(Good::Other(w.0)) } else { None }
}

/// The curve of the statistics that a ware of Widelands belongs to; some things are in none of them. (Its picture does not
/// say so: there are thirty weapons, and reed looks like grain.)
pub(super) fn group(ware: &str) -> Option<Merchandise> {
    let starts = |all: &[&str]| all.iter().any(|w| ware.starts_with(w));
    Some(match ware {
        "log" | "ironwood" | "balsa" => Merchandise::Wood,
        "planks" | "blackwood" => Merchandise::Boards,
        "granite" | "marble" | "marble_column" | "brick" | "clay" | "grout" => Merchandise::Stones,
        "water" => Merchandise::Water,
        "beer" | "beer_strong" | "mead" => Merchandise::Beer,
        "coal" => Merchandise::Coal,
        "iron_ore" | "scrap_iron" | "scrap_metal_mixed" => Merchandise::IronOre,
        "gold_ore" | "gold_dust" => Merchandise::GoldOre,
        "iron" => Merchandise::Iron,
        "gold" => Merchandise::Coins,
        "felling_ax" | "saw" | "pick" | "shovel" | "hammer" | "fire_tongs" | "scythe" | "fishing_rod" | "fishing_net" | "hunting_bow" | "hunting_spear" | "bread_paddle"
        | "kitchen_tools" | "machete" | "milking_tongs" | "hook_pole" | "chisel" | "needles" | "buckets" | "basket" | "stone_bowl" => Merchandise::Tools,
        "fish" | "smoked_fish" | "meat" | "smoked_meat" | "wheat" | "barley" | "corn" | "flour" | "cornmeal" | "cassavaroot" | "cocoa_beans" | "chocolate" | "fruit" | "honey"
        | "ration" | "snack" | "meal" => Merchandise::Food,
        _ if ware.contains("bread") || starts(&["blackroot"]) => Merchandise::Food,
        "ax" | "tunic" => Merchandise::Weapons,
        _ if starts(&["ax_", "sword", "spear", "trident", "armor", "helmet", "shield", "boots_", "fur_garment", "tabard", "vest_", "protector_", "warriors_"]) => Merchandise::Weapons,
        _ => return None,
    })
}

/// How much was made in the time before each of the values of a curve that ends with the last look. `made`: until when how
/// much in all.
fn rates(made: &[(u32, u32)], last: u32) -> Vec<u32> {
    let [first, .., newest] = made else { return vec![0; STEPS] };
    let until = |time: f64| {
        let n = made.partition_point(|m| f64::from(m.0) <= time);
        match (n.checked_sub(1).map(|n| made[n]), made.get(n)) {
            (None, _) => first.1 as f64,
            (Some(a), None) => a.1 as f64,
            (Some(a), Some(b)) => a.1 as f64 + f64::from(b.1 - a.1) * (time - f64::from(a.0)) / f64::from(b.0 - a.0),
        }
    };
    let at = |n: usize| until(f64::from(newest.0) - f64::from(last) * (STEPS as f64 - n as f64) / (STEPS - 1) as f64).round() as u32;
    // (rounded like this nothing is lost)
    (0..STEPS).map(|n| at(n + 1) - at(n)).collect()
}

/// What a building under construction needs in all. It has been `former` before, and became the last `stages` of them while it
/// was being built already. `first`: the price of a building, `better`: of what it is enhanced to.
fn bill(former: &[BuildingId], stages: usize, becomes: BuildingId, first: impl Fn(BuildingId) -> Wares, better: impl Fn(BuildingId) -> Wares) -> Wares {
    let (stood, begun) = former.split_at(former.len().saturating_sub(stages));
    let mut all = stood.last().map_or_else(|| first(begun.first().copied().unwrap_or(becomes)), |was| better(*was));
    for (ware, n) in begun.iter().flat_map(|b| better(*b)) {
        match all.iter_mut().find(|a| a.0 == ware) {
            Some(a) => a.1 += n,
            None => all.push((ware, n)),
        }
    }
    all
}

impl ui::Game for Answers<'_> {
    fn nation(&self) -> Nation {
        self.nation_of(self.me)
    }

    fn time(&self) -> u32 {
        self.a.state.time / 1000
    }

    fn headquarters(&self) -> Option<Point> {
        seat::home(self.a.state, Some(self.me)).map(point)
    }

    fn stock(&self) -> ui::Stock {
        let ask = self.ask();
        let all = [Class::Wares, Class::Workers].into_iter().flat_map(|class| {
            let stock = ask.stock(self.me, class);
            ask.order(self.me, class).into_iter().flatten().map(move |i| (kept(i), stock.get(number(i)).copied().unwrap_or(0)))
        });
        ui::Stock { items: all.filter(|i| i.1 > 0).collect() }
    }

    fn buildings(&self, kind: Building) -> (u32, u32) {
        let Some(kind) = kind.other().map(BuildingId) else { return (0, 0) };
        self.ask().houses(self.me).fold((0, 0), |(done, sites), (_, b)| match &b.part {
            Use::Construction(s) if s.becomes == kind => (done, sites + 1),
            Use::Construction(_) | Use::Dismantling(_) => (done, sites),
            _ if b.kind == kind => (done + 1, sites),
            _ => (done, sites),
        })
    }

    fn productivity(&self, kind: Building) -> Option<u8> {
        let kind = BuildingId(kind.other()?);
        let all: Vec<u32> = self.ask().houses(self.me).filter(|h| h.1.kind == kind).filter_map(|h| Some(h.1.production()?.productivity())).collect();
        (!all.is_empty()).then(|| small(all.iter().sum::<u32>() / all.len() as u32))
    }

    fn settings(&self) -> ui::Settings {
        ui::Settings::default()
    }

    fn default_settings(&self) -> ui::Settings {
        ui::Settings::default()
    }

    fn may_build(&self, kind: Building) -> bool {
        let Some(kind) = kind.other().map(usize::from) else { return false };
        // (a market is for others)
        let market = matches!(self.a.state.data.buildings.get(kind).map(|b| &b.kind), Some(BuildingKind::Market { .. }));
        self.a.state.players[usize::from(self.me)].buildings.get(kind) == Some(&true) && (!market || !orders::partners(self.a.state, self.me).is_empty())
    }

    fn fits(&self, at: Point, kind: Building) -> bool {
        kind.other().is_some_and(|kind| self.a.state.can_build(self.me, BuildingId(kind), pt(at)))
    }

    fn rules(&self) -> ui::Rules {
        ui::Rules { tries: self.a.mode.tries, ..ui::Rules::default() }
    }

    fn kinds(&self) -> Option<&ui::Kinds> {
        self.book.kinds.get(usize::from(self.me))
    }

    fn extra(&self, of: ui::Extra) -> Option<ui::Page> {
        self.page(of)
    }

    fn more(&self, at: Point) -> Vec<ui::Page> {
        self.house_pages(at)
    }

    fn besides(&self, at: Point) -> Vec<ui::Press> {
        let state = self.a.state;
        let there = state.thing_at(pt(at)).map(|t| t.0).filter(|id| self.rules && state.owner(*id) == self.me);
        let fits = |id: &Id| state.as_road(*id).is_some() || state.as_flag(*id).is_some_and(|f| f.building.is_none_or(|b| !self.stays(b)));
        let act = ui::Action::Other(ui::Order { kind: orders::CLEAR, at, ..ui::Order::default() });
        let clear = |_| ui::Press { pic: Pic::io(io::REMOVE_ROAD), name: self.word(Word::DeadEnds), on: false, act: Act::All(vec![Act::Close, Act::Game(act.clone())]) };
        there.filter(fits).map(clear).into_iter().collect()
    }

    fn gives_up(&self) -> Option<ui::Entry> {
        let page = ui::Extra { kind: questions::RESIGN, ..ui::Extra::default() };
        // (the picture for taking down a flag)
        self.rules.then(|| ui::Entry { pic: 118, name: self.word(Word::Resign), page })
    }

    fn attackers(&self, at: Point) -> Option<ui::Entry> {
        self.can_be_attacked(pt(at)).and_then(|_| self.choose(at))
    }

    fn may_demolish(&self, at: Point) -> bool {
        let Some((_, b)) = self.known(at) else { return false };
        self.rules && !b.blocked && (b.site().is_some() || self.a.state.data.buildings[b.kind.index()].destructible)
    }

    fn range(&self, of: Building) -> u16 {
        of.other().map_or(0, |kind| self.ask().reach(BuildingId(kind)).into_iter().max().unwrap_or(0) as u16)
    }

    fn node(&self, at: Point) -> ui::Node {
        let (state, p) = (self.a.state, pt(at));
        let Some(me) = self.player.filter(|_| self.rules && state.ground.size.contains(p)) else { return ui::Node::default() };
        let caps = state.ground.caps_for(me, p);
        let site = match caps & caps::SIZE {
            _ if caps & caps::MINE != 0 => Some(Size::Mine),
            caps::BIG if caps & caps::PORT != 0 && state.seafaring => Some(Size::Harbor),
            caps::BIG => Some(Size::Castle),
            caps::MEDIUM => Some(Size::House),
            caps::SMALL => Some(Size::Hut),
            _ => None,
        };
        // (some houses stand in a tree, where nothing else has room)
        let above = || {
            let all = &state.tribe(me).buildings;
            all.iter().any(|(kind, _)| state.data.buildings[kind.index()].built_over.is_some() && state.can_build(me, *kind, p))
        };
        let site = site.or_else(|| above().then_some(Size::Hut));
        let there = state.thing_at(p).map(|t| t.0).filter(|id| state.owner(*id) == me);
        let flag = there.and_then(|id| state.as_flag(id));
        ui::Node {
            site: site.filter(|_| flag.is_none()),
            free_for_flag: caps & caps::FLAG != 0 && flag.is_none(),
            flag: flag.map(|f| ui::Flag { headquarters: f.building.is_some_and(|b| self.stays(b)), roads: Dir::ALL.map(|d| f.roads[d as usize].is_some()) }),
            road: there.is_some_and(|id| state.as_road(id).is_some()),
            water: state.longest_waterway >= 2 && state.ground.reach_by_ferry(p),
            attack: self.can_be_attacked(p).map(|id| ui::Attack { soldiers: orders::attackers(state, me, id).len() as u16, ..ui::Attack::default() }),
            ..ui::Node::default()
        }
    }

    fn house(&self, at: Point) -> Option<ui::House> {
        let (id, b) = self.known(at)?;
        Some(ui::House { at: point(b.at), kind: Building::Other(b.meant().0), nation: self.nation_of(self.a.state.owner(id)), inside: self.house_of(id, b) })
    }

    fn first_house(&self, kind: Building) -> Option<Point> {
        let kind = BuildingId(kind.other()?);
        self.ask().houses(self.me).find(|h| h.1.kind == kind).map(|h| point(h.1.at))
    }

    fn next_house(&self, at: Point) -> Option<Point> {
        let (id, b) = self.known(at)?;
        let all: Vec<Id> = self.ask().houses(self.a.state.owner(id)).filter(|h| h.1.kind == b.kind).map(|h| h.0).collect();
        let n = all.iter().position(|o| *o == id)?;
        let next = all[(n + 1) % all.len()];
        self.a.state.as_building(next).filter(|_| next != id).map(|b| point(b.at))
    }

    fn me(&self) -> usize {
        self.playing.iter().position(|p| *p == self.me).unwrap_or(0)
    }

    fn players(&self) -> Vec<ui::Player> {
        let (state, ask, me) = (self.a.state, self.ask(), self.me);
        let offers = |from: u8, to: u8| state.players[usize::from(from)].peace.contains(&to);
        let one = |(n, p): (usize, &u8)| {
            let player = &state.players[usize::from(*p)];
            let ally = *p != me && player.team != 0 && player.team == state.players[usize::from(me)].team;
            ui::Player {
                name: ask.name(*p),
                color: ask.color(*p),
                nation: self.nation_of(*p),
                portrait: (n % 13) as u8,
                computer: self.a.who.get(usize::from(*p).wrapping_sub(1)).is_some_and(|w| w.computer),
                ally,
                alive: !state.defeated(*p),
                ping: None,
                alliance: if ally { ui::Treaty::Valid(None) } else { ui::Treaty::None },
                // (each side for itself: with one of them it is only an offer)
                peace: if *p != me && !state.hostile(me, *p) && !state.hostile(*p, me) {
                    ui::Treaty::Valid(None)
                } else if offers(me, *p) || offers(*p, me) {
                    ui::Treaty::Offered
                } else {
                    ui::Treaty::None
                },
            }
        };
        self.playing.iter().enumerate().map(one).collect()
    }

    fn statistics(&self, player: usize, of: Statistic, period: Period) -> Vec<u32> {
        let Some(player) = self.playing.get(player).copied() else { return vec![0; STEPS] };
        let count = match of {
            Statistic::Country => Count::Land,
            Statistic::Buildings => Count::Buildings,
            Statistic::Inhabitants => Count::Workers,
            Statistic::Merchandise => Count::Wares,
            Statistic::Military => Count::Military,
            // (how much there is: nobody makes coins of it)
            Statistic::Gold => {
                let gold: Vec<(f32, f32)> = self.looks(player, Merchandise::Coins).into_iter().map(|l| (l.0 as f32 / 60_000.0, l.2 as f32)).collect();
                return steps(&gold, period.minutes());
            }
            Statistic::Productivity => Count::Productivity,
            Statistic::Vanquished => Count::Kills,
        };
        steps(&self.a.client.curve(count, player), period.minutes())
    }

    fn merchandise(&self, of: Merchandise, period: Period) -> Vec<u32> {
        let made: Vec<(u32, u32)> = self.looks(self.me, of).into_iter().map(|l| (l.0, l.1)).collect();
        rates(&made, period.minutes() * 60_000)
    }

    fn messages(&self) -> Vec<ui::Message> {
        let Some(me) = self.player else { return Vec::new() };
        let ask = self.ask();
        let all = self.a.state.players[usize::from(me)].messages.iter().map(|m| (key(m), m)).filter(|m| !self.read.archived.contains(&m.0));
        all.map(|(id, m)| {
            let paper = paper(&ask, m);
            let heading = if paper.heading.is_empty() { paper.title } else { paper.heading };
            let text = [plain(&heading), plain(&paper.body)].map(|t| t.trim().to_string());
            ui::Message {
                id,
                kind: match paper.sort {
                    Sort::Warfare => ui::MessageKind::Military,
                    Sort::Geologists => ui::MessageKind::Geologist,
                    Sort::Economy | Sort::Seafaring | Sort::Trade => ui::MessageKind::Economy,
                    _ => ui::MessageKind::Other,
                },
                time: m.time / 1000,
                news: ui::News::Text(text.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")),
                at: m.at.map(point),
            }
        })
        .collect()
    }

    fn ships(&self) -> Vec<ui::Ship> {
        let state = self.a.state;
        let one = |id: Id| {
            let (s, at) = (state.as_ship(id)?, state.as_bob(id)?.at);
            let waits = matches!(s.phase, Phase::Waiting | Phase::Scouting | Phase::SpaceFound);
            let expedition = || {
                let open = state.open_water(id);
                ui::Expedition { ways: orders::WAYS.map(|d| open[d as usize]), can_land: s.phase == Phase::SpaceFound }
            };
            Some(ui::Ship {
                name: s.name.clone(),
                at: point(at),
                cargo: state.count_loads(&s.loads).into_iter().map(|(i, n)| (kept(i), n)).collect(),
                target: s.goal.and_then(|g| self.goal_at(g)),
                expedition: waits.then(expedition),
            })
        };
        // (every one is there, so that their numbers fit those of the orders)
        orders::ships(state, self.me).into_iter().filter_map(one).collect()
    }

    fn outline(&self, layers: Layers) -> ui::Outline {
        let size = self.a.state.ground.size;
        let numbers = self.a.options.numbers.now(self.a.who.iter().map(|w| w.color));
        ui::Outline {
            image: self.minis.get(self.a.state, self.stand, layers, numbers),
            width: size.w,
            height: size.h,
            center: point(self.center),
            view: self.view,
            leaning: false,
            shift: 0,
        }
    }

    fn road(&self, road: &ui::Road, to: Point) -> Option<Vec<(ui::Direction, Point)>> {
        let (state, me) = (self.a.state, self.player.filter(|_| self.rules)?);
        if !state.ground.size.contains(pt(to)) {
            return None;
        }
        let begun = seat::Road {
            dirs: road.route.iter().map(|d| orders::dir(*d)).collect(),
            nodes: road.points.iter().map(|p| pt(*p)).collect(),
            water: road.water.then_some(state.longest_waterway),
        };
        if begun.nodes.is_empty() || begun.end() == pt(to) {
            return None;
        }
        let mut at = begun.end();
        let step = |d: Dir| {
            at = state.ground.next(at, d);
            (orders::direction(d), point(at))
        };
        Some(begun.way(state, me, pt(to))?.into_iter().map(step).collect())
    }

    fn mission(&self) -> Option<ui::Mission> {
        let all = crate::pages::goals(&self.ask());
        let text: Vec<String> = all.into_iter().map(|(title, text)| if title.is_empty() { text } else { format!("{title}\n{text}") }).collect();
        Some(ui::Mission { text: text.join("\n\n"), hint: None, portrait: None, diary: true, gate: false })
    }

    fn goal(&self) -> Vec<String> {
        self.a.client.goal(self.player).to_vec()
    }

    fn asked(&self) -> Option<ui::Asked> {
        let asked = self.a.client.asked(self.player?)?;
        Some(ui::Asked { id: asked.id, who: asked.who.clone(), text: asked.text.clone(), answers: asked.answers.clone(), left: asked.left })
    }

    // The client has windows of its own for both.
    fn saves(&self) -> Vec<ui::Save> {
        Vec::new()
    }

    fn sound(&self) -> ui::Sound {
        ui::Sound::default()
    }

    fn tracks(&self) -> (Vec<String>, Option<usize>) {
        (Vec::new(), None)
    }

    fn everybody(&self, of: Job) -> u32 {
        let Some(Item::Worker(kind)) = item_of(Kept::Job(of)) else { return 0 };
        self.ask().stock(self.me, Class::Workers).get(kind.index()).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats_wl::model::WareId;

    #[test]
    fn curves_have_the_same_length() {
        assert_eq!(steps(&[], 15), vec![0; STEPS]);
        let curve: Vec<(f32, f32)> = (0..=60).map(|n| (n as f32, n as f32)).collect();
        let last = steps(&curve, 15);
        assert_eq!((last.len(), last[0], last[STEPS - 1]), (STEPS, 45, 60));
        // Nobody was there before the match began.
        assert_eq!(steps(&curve, 240)[0], 0);
    }

    #[test]
    fn what_was_made_in_each_step() {
        assert_eq!(rates(&[(0, 0)], 900_000), vec![0; STEPS]);
        // Two in every half minute, looked at each minute.
        let made: Vec<(u32, u32)> = (0..=40).map(|n| (n * 60_000, n * 4)).collect();
        assert_eq!(rates(&made, 900_000), vec![2; STEPS]);
        // Nothing gets lost where the steps are of another length, and nobody made anything before the match.
        let all = rates(&made, 3_600_000);
        assert_eq!((all.iter().sum::<u32>(), all[0], all[STEPS - 1]), (160, 0, 8));
    }

    #[test]
    fn what_a_building_needs() {
        let (hut, house, castle) = (BuildingId(1), BuildingId(2), BuildingId(3));
        let (wood, stone) = (WareId(0), WareId(1));
        let bill = |former: &[BuildingId], stages| bill(former, stages, castle, |b| vec![(wood, u32::from(b.0))], |b| vec![(wood, 10), (stone, 10 * u32::from(b.0))]);
        assert_eq!(bill(&[], 0), [(wood, 3)]);
        // Built on top of a house that was finished.
        assert_eq!(bill(&[hut, house], 0), [(wood, 10), (stone, 20)]);
        // The house was never finished: with its own price, out of a hut or not.
        assert_eq!(bill(&[hut, house], 1), [(wood, 20), (stone, 30)]);
        assert_eq!(bill(&[hut, house], 2), [(wood, 21), (stone, 30)]);
    }

    #[test]
    fn curves_of_wares() {
        let is = |ware: &str| group(ware);
        assert!(["ax", "ax_bronze", "shield_steel", "tabard", "trident_long"].iter().all(|w| is(w) == Some(Merchandise::Weapons)));
        assert!(["felling_ax", "bread_paddle", "hunting_spear", "buckets"].iter().all(|w| is(w) == Some(Merchandise::Tools)));
        assert!(["bread_frisians", "honey_bread", "fruit", "blackroot_flour"].iter().all(|w| is(w) == Some(Merchandise::Food)));
        assert!(["reed", "gold_thread", "cloth", "fur", "of_an_add-on"].iter().all(|w| is(w).is_none()));
    }

    #[test]
    fn small_maps_become_square() {
        let image = Image { width: 4, height: 2, origin_x: 0, origin_y: 0, rgba: (0..8).flat_map(|n| [n; 4]).collect() };
        let s = square(&image, 2);
        assert_eq!((s.width, s.height), (2, 2));
        assert_eq!(s.rgba.chunks(4).map(|c| c[0]).collect::<Vec<_>>(), [0, 2, 4, 6]);
    }
}
