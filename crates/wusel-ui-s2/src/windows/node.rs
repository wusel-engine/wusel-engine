// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What can be done at a point of the map, and the window of a road that is
//! being built.

use crate::{
    game::{Action, Building, Node, Point, Press, Size},
    geom::{Rect, rect},
    item::{Act, Face, Item, Kind, Show, State, button, icon, text},
    layout::Layout,
    look::{Font, Pic},
    window::{Ctx, Window, game},
    words::Word,
};
use wusel_formats_s2::content::io::{
    self,
    ButtonColor::{Green, Grey, Red},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Build,
    Flag,
    SetFlag,
    Road,
    Attack,
    SeaAttack,
    Headquarters,
    View,
}

fn tabs(n: &Node) -> Vec<Tab> {
    let mut tabs = Vec::new();
    if let Some(a) = n.attack {
        tabs.push(Tab::Attack);
        if a.by_sea > 0 {
            tabs.push(Tab::SeaAttack);
        }
    }
    if n.site.is_some() {
        tabs.push(Tab::Build);
    }
    if n.flag.is_some() {
        tabs.push(Tab::Flag);
    } else if n.free_for_flag {
        tabs.push(Tab::SetFlag);
    }
    if n.road && n.flag.is_none() {
        tabs.push(Tab::Road);
    }
    if n.headquarters {
        tabs.push(Tab::Headquarters);
    }
    tabs.push(Tab::View);
    tabs
}

const HUTS: [Building; 10] = [
    Building::Woodcutter,
    Building::Forester,
    Building::Quarry,
    Building::Fishery,
    Building::Hunter,
    Building::Barracks,
    Building::Guardhouse,
    Building::LookoutTower,
    Building::Well,
    Building::Skinner,
];
const HOUSES: [Building; 16] = [
    Building::Sawmill,
    Building::Slaughterhouse,
    Building::Mill,
    Building::Bakery,
    Building::IronSmelter,
    Building::Metalworks,
    Building::Armory,
    Building::Mint,
    Building::Shipyard,
    Building::Brewery,
    Building::Storehouse,
    Building::Watchtower,
    Building::Catapult,
    Building::Winery,
    Building::Tannery,
    Building::LeatherWorks,
];
const CASTLES: [Building; 8] = [
    Building::Farm,
    Building::PigFarm,
    Building::DonkeyBreeding,
    Building::Harbor,
    Building::Fortress,
    Building::Charburner,
    Building::Vineyard,
    Building::Temple,
];
const MINES: [Building; 4] =
    [Building::GoldMine, Building::IronMine, Building::CoalMine, Building::GraniteMine];

/// Buildings of the addons are only there with them.
pub fn exists(cx: &Ctx, b: Building) -> bool {
    let rules = cx.game.rules();
    match b {
        Building::Charburner => rules.charburner,
        Building::Vineyard | Building::Winery | Building::Temple => rules.wine,
        Building::Skinner | Building::Tannery | Building::LeatherWorks => rules.leather,
        _ => true,
    }
}

const MILITARY: [Building; 4] =
    [Building::Barracks, Building::Guardhouse, Building::Watchtower, Building::Fortress];

/// Pages of the build tab: picture, tip, buildings.
fn pages(cx: &Ctx, at: Point, site: Size, no_military: bool) -> Vec<(usize, usize, Vec<Building>)> {
    let own = cx.game.kinds();
    let huts = (io::TAB_HUTS, 239, own.map_or(HUTS.to_vec(), |k| k.huts.clone()));
    let houses = (io::TAB_HOUSES, 240, own.map_or(HOUSES.to_vec(), |k| k.houses.clone()));
    let castles = |harbor| {
        let all = match own {
            Some(k) => k.castles.iter().chain(k.harbors.iter().filter(|_| harbor)).copied().collect(),
            None => CASTLES.into_iter().filter(|b| harbor || *b != Building::Harbor).collect(),
        };
        (io::TAB_CASTLES, 241, all)
    };
    let mut pages = match site {
        Size::Mine => vec![(io::TAB_MINES, 242, own.map_or(MINES.to_vec(), |k| k.mines.clone()))],
        Size::Hut => vec![huts],
        Size::House => vec![huts, houses],
        Size::Castle => vec![huts, houses, castles(false)],
        Size::Harbor => vec![huts, houses, castles(true)],
    };
    for p in &mut pages {
        p.2.retain(|b| exists(cx, *b) && cx.game.may_build(*b) && cx.game.fits(at, *b) && !(no_military && MILITARY.contains(b)));
    }
    pages.retain(|p| !p.2.is_empty());
    pages
}

/// The original's names of tabs begin with an arrow, which says little beside the pointer.
fn tab_tip(cx: &Ctx, tip: &str) -> String {
    if cx.opt.names_at_pointer { tip.trim_start_matches("-> ") } else { tip }.to_string()
}

/// A row of tabs with a bar below. `tabs`: number, picture, tip.
#[allow(clippy::too_many_arguments)]
fn tab_row(
    l: &mut Layout,
    x: i32,
    y: i32,
    w: i32,
    step: i32,
    tabs: impl Iterator<Item = (usize, Pic, String)>,
    chosen: usize,
    act: fn(usize) -> Act,
) {
    // Tabs are as high as the bar reaches down, and their pictures in the middle of that. The bar
    // covers the lower end of all but the chosen one.
    let g = l.group(x, y, w, 44);
    let (mut front, mut buttons) = (None, Vec::new());
    for (i, (n, pic, tip)) in tabs.enumerate() {
        let at = rect(i as i32 * step, 0, step, 44);
        let color = if n == chosen { Green } else { Red };
        let b = button(at, color, Show::Pic(pic), &tip, act(n));
        if n == chosen { front = Some(b) } else { buttons.push(b) }
    }
    g.add(Item::new(rect(0, 0, w, 32), Kind::Texture { pic: Pic::Io(3) }));
    g.items.extend(buttons);
    g.add(Item::new(rect(0, 32, w, 12), Kind::Field { color: Green, raised: true }));
    g.items.extend(front);
}

pub fn first_state(cx: &Ctx, at: Point, s: &mut State) {
    let n = cx.game.node(at);
    if let Some(site) = n.site
        && cx.opt.largest_first
    {
        s.sub = pages(cx, at, site, n.no_military).len().saturating_sub(1);
    }
    // (0: the number the first game offers)
    s.count = i32::from(cx.look.first.is_none());
}

/// Closes the window and does something.
fn and_close(a: Action) -> Act {
    Act::All(vec![Act::Close, game(a)])
}

pub fn node(cx: &Ctx, at: Point, state: &State) -> Layout {
    let n = cx.game.node(at);
    let tabs = tabs(&n);
    let tab = state.tab.min(tabs.len() - 1);
    let mut l = Layout::new(cx.t(156), (202, 138), Pic::Io(1));
    let shown = tabs.iter().enumerate().map(|(i, t)| {
        let (pic, tip) = match t {
            Tab::Build => (io::TAB_BUILD, cx.t(230)),
            Tab::Flag => (io::TAB_FLAG, cx.t(231)),
            Tab::SetFlag => (45, cx.t(231)),
            Tab::Road => (io::REMOVE_ROAD, cx.t(235)),
            Tab::Attack => (98, cx.t(236)),
            Tab::SeaAttack => (io::SEA_ATTACK, cx.own(Word::SeaAttack)),
            Tab::Headquarters => (HEADQUARTERS, cx.own(Word::PlaceHeadquarters)),
            Tab::View => (io::OBSERVE, cx.t(252)),
        };
        (i, Pic::io(pic), tab_tip(cx, tip))
    });
    tab_row(&mut l, 11, 21, 180, 36, shown, tab, Act::Tab);
    match tabs[tab] {
        Tab::Build => build(&mut l, cx, at, &n, state),
        Tab::Flag => flag(&mut l, cx, at, &n),
        Tab::SetFlag => {
            let (pic, tip) = if n.water { (94, 245) } else { (io::TAB_FLAG, 243) };
            let act = and_close(Action::SetFlag(at));
            wide(&mut l, cx, pic, tip, act);
        }
        Tab::Road if n.donkeys => {
            let g = l.group(11, 65, 180, 36);
            g.add(icon(rect(0, 0, 90, 36), Grey, 32, cx.t(235), and_close(Action::DigUpRoad(at))));
            // (the picture of the original's flags beside a road)
            let tip = cx.own(Word::DonkeyRoad);
            g.add(icon(rect(90, 0, 90, 36), Grey, io::SET_FLAG, tip, and_close(Action::DonkeyRoad(at))));
        }
        Tab::Road if !cx.game.besides(at).is_empty() => {
            let more = cx.game.besides(at);
            let w = 180 / (more.len() as i32 + 1);
            let g = l.group(11, 65, 180, 36);
            g.add(icon(rect(0, 0, w, 36), Grey, 32, cx.t(235), and_close(Action::DigUpRoad(at))));
            for (i, p) in (1..).zip(more) {
                g.add(press(rect(i * w, 0, w, 36), p));
            }
        }
        Tab::Road => wide(&mut l, cx, 32, 235, and_close(Action::DigUpRoad(at))),
        Tab::Headquarters => {
            let button = icon(rect(0, 0, 180, 36), Grey, HEADQUARTERS, cx.own(Word::PlaceHeadquarters), and_close(Action::Headquarters(at)));
            l.group(11, 65, 180, 36).add(button);
        }
        Tab::Attack => attack(&mut l, cx, at, n.attack.unwrap_or_default().soldiers, false, state),
        Tab::SeaAttack => attack(&mut l, cx, at, n.attack.unwrap_or_default().by_sea, true, state),
        Tab::View => {
            let g = l.group(11, 65, 180, 36);
            let place = |i: i32| rect(i * 60, 0, 60, 36);
            let act = Act::All(vec![Act::Close, Act::Open(Window::World(NEW_WORLD))]);
            g.add(icon(place(0), Grey, 108, cx.t(158), act));
            g.add(icon(place(1), Grey, io::SHOW_NAMES, cx.t(257), and_close(Action::ToggleNames)));
            let home = cx.game.headquarters();
            let act = home.map_or(Act::Nothing, |p| and_close(Action::GoTo(p)));
            g.add(icon(place(2), Grey, io::SHOW_PRODUCTIVITY, cx.t(258), act).off_if(home.is_none()));
        }
    }
    l.names_at = Some(l.size.1 - 24);
    l
}

/// Where the original puts the pointer in the window of a place: on the first kind of buildings,
/// a likely button, or the tab where that would destroy something.
pub fn first_button(items: &[Item]) -> Option<Rect> {
    let is = |wanted: fn(&Act) -> bool| items.iter().find(|i| i.is_live() && wanted(&i.act)).map(|i| i.at);
    let harms = |a: &Act| match a {
        Act::All(all) => all.iter().any(|a| matches!(a, Act::Game(Action::Attack { .. } | Action::DigUpRoad(_)))),
        _ => false,
    };
    is(|a| *a == Act::Sub(0))
        .or_else(|| items.iter().any(|i| harms(&i.act)).then(|| is(|a| *a == Act::Tab(0)))?)
        .or_else(|| is(|a| !matches!(a, Act::Tab(_))))
        .or_else(|| is(|_| true))
}

/// The picture of the original's button for it.
const HEADQUARTERS: usize = 18;

/// The interface replaces this by a number that is not used yet.
pub const NEW_WORLD: u32 = u32::MAX;

/// A button that only the match knows.
fn press(at: Rect, p: Press) -> Item {
    let off = p.act == Act::Nothing;
    button(at, Grey, Show::Pic(p.pic), &p.name, p.act).on_if(p.on).off_if(off)
}

/// A page with one wide button.
fn wide(l: &mut Layout, cx: &Ctx, pic: usize, tip: usize, act: Act) {
    l.group(11, 65, 180, 36).add(icon(rect(0, 0, 180, 36), Grey, pic, cx.t(tip), act));
}

fn build(l: &mut Layout, cx: &Ctx, at: Point, n: &Node, state: &State) {
    let pages = pages(cx, at, n.site.unwrap_or(Size::Hut), n.no_military);
    let Some(page) = pages.get(state.sub.min(pages.len().saturating_sub(1))) else {
        return;
    };
    let chosen = state.sub.min(pages.len() - 1);
    let shown = pages.iter().enumerate().map(|(i, p)| {
        (i, Pic::io(p.0), tab_tip(cx, cx.t(p.1)))
    });
    tab_row(l, 11, 65, 180, 36, shown, chosen, Act::Sub);
    let nation = cx.game.nation();
    let (cols, cell) = match cx.small {
        Some(s) => (((s.0 - 40) / 48).min(7), 44),
        None => (5, 36),
    };
    let rows = (page.2.len() as i32 + cols - 1) / cols;
    let g = l.group(12, 110, cols.min(page.2.len() as i32) * cell, rows * cell);
    for (i, b) in page.2.iter().enumerate() {
        let i = i as i32;
        let place = rect(i % cols * cell, i / cols * cell, cell, cell);
        let act = and_close(Action::Build(at, *b));
        let show = Show::Pic(Pic::Icon(nation, *b));
        let mut tip = cx.texts().building(*b).to_string();
        let range = if cx.opt.ranges { cx.game.range(*b) } else { 0 };
        if range > 0 {
            tip += &format!(" ({}: {range})", cx.own(Word::Range));
        }
        g.add(button(place, Grey, show, &tip, act).face(Face::Hidden));
    }
    l.size.1 = 146 + rows * 36;
}

fn flag(l: &mut Layout, cx: &Ctx, at: Point, n: &Node) {
    let f = n.flag.unwrap_or_default();
    let mut buttons = vec![(io::BUILD_ROAD, 246, Act::StartRoad { at, water: false })];
    if n.water {
        buttons.push((io::BUILD_WATERWAY, 248, Act::StartRoad { at, water: true }));
    }
    if !f.headquarters {
        buttons.push((118, 234, and_close(Action::PullDownFlag(at))));
    }
    // (other rules send them from there, too)
    if !f.headquarters || cx.game.kinds().is_some() {
        buttons.push((io::GEOLOGIST, 254, and_close(Action::CallGeologist(at))));
        buttons.push((io::SCOUT, 255, and_close(Action::SendScout(at))));
    }
    let more = cx.game.besides(at);
    let w = 180 / (buttons.len() + more.len()) as i32;
    let g = l.group(11, 65, 180, 36);
    let own = buttons.len() as i32;
    for (i, (pic, tip, act)) in buttons.into_iter().enumerate() {
        g.add(icon(rect(i as i32 * w, 0, w, 36), Grey, pic, cx.t(tip), act));
    }
    for (i, p) in (own..).zip(more) {
        g.add(press(rect(i * w, 0, w, 36), p));
    }
}

fn attack(l: &mut Layout, cx: &Ctx, at: Point, most: u16, by_sea: bool, state: &State) {
    if most == 0 {
        l.size.1 = 130;
        let line = text(rect(0, 0, 180, 30), cx.t(265), Font::Medium).center();
        l.group(11, 72, 180, 30).add(line);
        return;
    }
    l.size.1 = 178;
    let most = most as i32;
    let count = state.count.clamp(1, most);
    // Flag 0: the weaker soldiers.
    let weak = state.flag(0);
    let g = l.group(11, 65, 180, 90);
    g.add(icon(rect(3, 4, 26, 32), Grey, io::LESS, cx.t(270), Act::Count((count - 1).max(1))));
    g.add(text(rect(30, 4, 58, 32), format!("{count}/{most}"), Font::Large).center().tip(cx.t(266)));
    g.add(icon(rect(89, 4, 26, 32), Grey, io::MORE, cx.t(269), Act::Count((count + 1).min(most))));
    // Pressing the chosen one changes nothing.
    let kind = |chosen: bool| if chosen { Act::Count(count) } else { Act::Flip(0) };
    g.add(icon(rect(117, 4, 29, 33), Grey, 30, cx.t(267), kind(!weak)).on_if(!weak));
    g.add(icon(rect(146, 4, 29, 33), Grey, 31, cx.t(268), kind(weak)).on_if(weak));
    // A shield for each of up to four soldiers; for more of them parts of the whole.
    let shields = most.min(4);
    let wide = 112 / shields;
    for i in 0..shields {
        let n = if most > 4 { most * (i + 1) / 4 } else { i + 1 };
        let at = rect(3 + i * wide, 38, wide, 32);
        g.add(icon(at, Grey, 204 + i as usize, &n.to_string(), Act::Count(n)));
    }
    let act = and_close(Action::Attack { at, soldiers: count as u16, strong: !weak, by_sea });
    g.add(icon(rect(117, 38, 59, 32), Red, io::ATTACK, cx.t(271), act));
    if let Some(choose) = cx.game.attackers(at) {
        l.size.1 += 36;
        let act = Act::All(vec![Act::Close, Act::Open(Window::Extra(choose.page))]);
        l.group(11, 139, 180, 32).add(icon(rect(0, 0, 180, 32), Grey, choose.pic, &choose.name, act));
    }
}

pub fn road(cx: &Ctx) -> Layout {
    let mut l = Layout::new(cx.t(156), (202, 100), Pic::Io(1));
    let end = cx.road.and_then(|r| r.points.last().copied());
    let long = cx.road.is_some_and(|r| r.points.len() > 1);
    let flag = long && end.is_some_and(|e| cx.game.node(e).free_for_flag);
    let g = l.group(11, 20, 76, 36);
    let mut x = 0;
    if flag {
        // The road's end gets a flag with the road.
        g.add(icon(rect(0, 0, 36, 36), Grey, io::TAB_FLAG, cx.t(243), Act::FinishRoad));
        x = 36;
    }
    g.add(icon(rect(x, 0, 36, 36), Grey, io::STOP_ROAD, cx.t(259), Act::StopRoad));
    l
}
