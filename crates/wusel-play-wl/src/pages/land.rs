// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Windows for a place on the land: what can be done there, attacks, another
//! view of it.

use super::Page;
use crate::act::{Act, Topic};
use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;
use wusel_formats_wl::model::{BuildingKind, BuildingSize};
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::ground::caps;
use wusel_wl::state::What;
use wusel_wl::{Id, Order};

const PICTURES: &str = "images/wui/fieldaction/";

fn tab(name: &str) -> Image {
    Image::file(format!("{PICTURES}menu_tab_{name}.png"))
}

fn tool(name: &str) -> Node {
    button(Image::file(format!("{PICTURES}{name}.png")))
}

/// Buttons side by side, a few in each line.
pub fn grid(all: Vec<Node>, columns: usize) -> Node {
    let mut lines = Vec::new();
    let mut all = all.into_iter().peekable();
    while all.peek().is_some() {
        lines.push(row(0.0, all.by_ref().take(columns).collect()));
    }
    column(0.0, lines)
}

/// The buildings that fit there, by the tab they belong to.
fn houses(ask: &Ask, player: u8, p: Pt) -> Vec<(Image, String, Node)> {
    let state = ask.state;
    const TABS: [(&str, &str); 5] = [
        ("buildsmall", "Build small building"),
        ("buildmedium", "Build medium building"),
        ("buildbig", "Build big building"),
        ("buildport", "Build port building"),
        ("buildmine", "Build mines"),
    ];
    let mut found: [Vec<Node>; 5] = Default::default();
    for (kind, _) in &state.tribe(player).buildings {
        let b = ask.building(*kind);
        // (nobody is there to trade with)
        let useless = matches!(b.kind, BuildingKind::Market { .. }) && !super::market::trades_here(ask, player);
        if useless || (b.needs_seafaring && !state.seafaring) || (b.needs_waterways && state.longest_waterway < 2) || !state.can_build(player, *kind, p) {
            continue;
        }
        let n = match b.size {
            Some(BuildingSize::Small) => 0,
            Some(BuildingSize::Medium) => 1,
            Some(BuildingSize::Big) => 2,
            Some(BuildingSize::Port) => 3,
            Some(BuildingSize::Mine) => 4,
            None => continue,
        };
        let there = ask.houses(player).filter(|h| h.1.meant() == *kind).count();
        let name = if there > 0 { format!("{} ({there})", b.object.descname) } else { b.object.descname.clone() };
        let cost = b.buildcost.clone().unwrap_or_default();
        let tip = ask.cost_tip(name, "Construction costs:", &cost);
        found[n].push(button(ask.building_icon(*kind)).act(Act::Build(p, *kind)).tip_of(tip).called(b.object.name.clone()));
    }
    let tabs = TABS.into_iter().zip(found).filter(|t| !t.1.is_empty());
    let own = |image: &str| if image == "buildmine" { "mines".to_owned() } else { image.replace("build", "") };
    tabs.map(|((image, name), all)| (tab(image), ask.t(name), grid(all, 5).called(own(image)))).collect()
}

pub fn place(ask: &Ask, p: Pt) -> Option<Page> {
    let state = ask.state;
    if ask.player.is_some_and(|x| !state.sees(x, p)) {
        return None;
    }
    let mut all = Vec::new();
    let owner = state.ground[p].owner;
    if ask.sees_into(owner) && owner > 0 {
        let mine = ask.rules(owner);
        let mut roads = Vec::new();
        let there = state.thing_at(p).and_then(|(id, _)| Some((id, state.thing(id)?)));
        match there.map(|(id, t)| (id, &t.what)) {
            Some((id, What::Flag(f))) => {
                if mine {
                    roads.push(tool("menu_build_way").act(Act::Then(Box::new(Act::Road(p)))).tip(ask.t("Build road")).called("build_road"));
                    if by_water(ask, p) {
                        roads.push(tool("menu_build_water").act(Act::Then(Box::new(Act::Waterway(p)))).tip(ask.t("Build waterway")).called("build_waterway"));
                    }
                    let fixed = f.building.is_some_and(|b| state.as_building(b).is_some_and(|b| b.site().is_none() && !ask.building(b.kind).destructible));
                    if !fixed {
                        let remove = |all| Act::Then(Box::new(Act::Order(Order::Remove { id, all })));
                        roads.push(tool("menu_rip_flag").act(remove(false)).ctrl(remove(true)).tip(ask.t("Destroy this flag")).called("rip_flag"));
                    }
                }
                roads.push(press("images/wui/stats/genstats_nrwares.png").act(ask.open(Topic::Economy(id))).tip(ask.t("Configure this flag’s economy")).called("configure_economy"));
                if mine {
                    let send = |order| Act::Then(Box::new(Act::Order(order)));
                    roads.push(tool("menu_geologist").act(send(Order::Geologist(id))).tip(ask.t("Send geologist to explore site")).called("geologist"));
                    let (tip, able) = scouting(ask, owner, id);
                    roads.push(press("images/wui/menus/watch_follow.png").act_if(able, send(Order::Scout(id))).tip(tip));
                }
            }
            there => {
                if mine {
                    all = houses(ask, owner, p);
                    if state.ground.caps_for(owner, p) & caps::FLAG != 0 {
                        roads.push(tool("menu_build_flag").act(Act::Then(Box::new(Act::Flag(p)))).tip(ask.t("Place a flag")).called("build_flag"));
                    }
                    if let Some((id, What::Road(r))) = there {
                        let (image, tip, name) = if r.waterway {
                            ("menu_rem_water", "Destroy a waterway", "destroy_waterway")
                        } else {
                            ("menu_rem_way", "Destroy a road", "destroy_road")
                        };
                        let remove = |all| Act::Then(Box::new(Act::Order(Order::Remove { id, all })));
                        roads.push(tool(image).act(remove(false)).ctrl(remove(true)).tip(ask.t(tip)).called(name));
                    }
                }
            }
        }
        if !roads.is_empty() {
            all.push((tab("buildroad"), ask.t("Build road"), row(0.0, roads).called("roads")));
        }
    }
    let watch = tool("menu_watch_field").act(Act::Then(Box::new(Act::Watch(p)))).tip(ask.t("Watch field in a separate window"));
    all.push((tab("watch"), ask.t("Watch"), row(0.0, vec![watch]).called("watch")));
    Some(Page::new(ask.t("Action"), tabs(all, ask.window.tab)))
}

/// The tab that is open at first: the largest buildings.
pub fn first_tab(ask: &Ask, p: Pt) -> usize {
    let owner = ask.state.ground[p].owner;
    if ask.rules(owner) { houses(ask, owner, p).len().saturating_sub(1) } else { 0 }
}

/// The help for the button, and whether it does something.
fn scouting(ask: &Ask, player: u8, flag: Id) -> (String, bool) {
    let state = ask.state;
    let house = state.tribe(player).scouts_house;
    let economy = |f: Id| state.economy_of(f, wusel_wl::state::Class::Workers);
    if ask.houses(player).any(|(_, b)| b.kind == house && economy(b.flag) == economy(flag)) {
        return (ask.t("Send scout to explore surroundings"), true);
    }
    let texts = state.tribe(player).buildings.iter().find(|b| b.0 == house).map(|b| &b.1);
    let own = texts.and_then(|t| t.iter().find(|t| t.0 == "no_scouting_building_connected")).map(|t| t.1.clone());
    (own.unwrap_or_else(|| ask.t("You need to connect this flag to a scouting building before you can send a scout here.")), false)
}

/// Whether a waterway can begin here.
fn by_water(ask: &Ask, p: Pt) -> bool {
    ask.state.longest_waterway >= 2 && ask.state.ground.reach_by_ferry(p)
}

/// While a road is being built. `flag`: where one can be put up to end it.
pub fn road(ask: &Ask, flag: Option<Pt>, from: Pt, water: bool) -> Page {
    let mut all = Vec::new();
    if let Some(p) = flag {
        all.push(tool("menu_build_flag").act(Act::Then(Box::new(Act::EndRoad(p)))).tip(ask.t("Build flag")).called("build_flag"));
    }
    let cancel = if water { "Cancel waterway" } else { "Cancel road" };
    all.push(press("images/wui/menu_abort.png").act(Act::Then(Box::new(Act::CancelRoad))).tip(ask.t(cancel)).called(if water { "cancel_waterway" } else { "cancel_road" }));
    all.push(press("images/wui/menus/goto.png").act(Act::GoTo(from)).tip(ask.t(if water { "Go to waterway" } else { "Go to road" })));
    if water {
        all.push(tool("menu_build_way").act(Act::Then(Box::new(Act::Road(from)))).tip(ask.t("Cancel waterway and start building road")));
    } else if by_water(ask, from) {
        all.push(tool("menu_build_water").act(Act::Then(Box::new(Act::Waterway(from)))).tip(ask.t("Cancel road and start building waterway")));
    }
    let one = if water { (tab("buildwaterway"), ask.t("Build waterways"), row(0.0, all).called("waterways")) } else { (tab("buildroad"), ask.t("Build roads"), row(0.0, all).called("roads")) };
    let one = vec![one];
    Page::new(ask.t("Action"), tabs(one, 0))
}

pub fn world(ask: &Ask, n: u32) -> Page {
    let following = ask.shown.following.contains(&n);
    let follow = press("images/wui/menus/watch_follow.png").down(following).act(Act::Follow(n)).tip(ask.t("Follow"));
    let goto = press("images/wui/menus/goto.png").act(Act::Center(n)).tip(ask.t("Center the main mapview on this"));
    let view = Node::new(Kind::World(n)).least(260.0, 180.0).wide().high();
    Page::new(ask.t("Watch"), column(0.0, vec![view, row(0.0, vec![follow, goto])]))
}

// ---------------------------------------------------------------- soldiers

/// Somebody with health and levels, and the numbers behind them.
pub fn soldier(ask: &Ask, id: Id) -> Option<Node> {
    let state = ask.state;
    let (worker, s) = (state.as_worker(id)?, state.as_soldier(id)?);
    let kind = &ask.data().workers[worker.kind.index()];
    let skills = kind.soldier.as_ref()?;
    let all = [&skills.health, &skills.attack, &skills.defense, &skills.evade];
    let level = |n: usize| all[n].pictures.get(usize::from(s.levels[n])).map(Image::file);
    let health = s.health as f32 / state.max_health(id).max(1) as f32;
    let look = Kind::Soldier {
        icon: Image::file(kind.object.icon.clone().unwrap_or_default()),
        levels: [level(0), level(1), level(2), level(3)],
        health,
        on: false,
    };
    let mut values = Vec::new();
    for (n, skill) in all.iter().enumerate() {
        values.extend([s.levels[n].to_string(), skill.max_level.to_string()]);
    }
    let values: Vec<&str> = values.iter().map(String::as_str).collect();
    let tip = column(2.0, vec![text(ask.f("HP: %1$u/%2$u AT: %3$u/%4$u DE: %5$u/%6$u EV: %7$u/%8$u", &values)), text(format!("{} / {}", s.health / 100, state.max_health(id) / 100)).plain()]);
    Some(Node::new(look).tip_of(tip))
}

pub fn attack(ask: &Ask, id: Id) -> Option<Page> {
    let state = ask.state;
    let b = state.as_building(id)?;
    let (player, owner) = (ask.player?, state.owner(id));
    if !state.hostile(player, owner) || !state.attackable(id) || !state.sees(player, b.at) {
        return None;
    }
    let flag = state.ground.next(b.at, Dir::SE);
    let all = state.attackers(player, flag);
    let chosen: Vec<Id> = all.iter().copied().filter(|s| ask.window.marks.contains(&s.number)).collect();
    let numbers = |list: &[Id]| list.iter().map(|s| s.number).collect::<Vec<u32>>();
    let take = ask.window.value != 0;
    let n = chosen.len();
    let set = |count: usize| {
        // the strongest ones go first
        let mut sorted = all.clone();
        sorted.sort_by_key(|s| std::cmp::Reverse((chosen.contains(s), state.as_soldier(*s).map_or(0, |s| s.total()))));
        Act::MarkAll(numbers(&sorted[..count.min(sorted.len())]))
    };
    let less = press("images/ui_basic/scrollbar_down.png").act_if(n > 0, set(n.saturating_sub(1))).ctrl(set(0)).repeats();
    let more = press("images/ui_basic/scrollbar_up.png").act_if(n < all.len(), set(n + 1)).ctrl(set(all.len())).repeats();
    let less = less.tip(ask.t("Send less soldiers. Hold down Ctrl to send no soldiers"));
    let more = more.tip(ask.t("Send more soldiers. Hold down Ctrl to send as many soldiers as possible"));
    let order = Order::Attack { target: id, soldiers: chosen.clone(), take };
    let start = press("images/wui/buildings/menu_attack.png").painted(LIGHT);
    let start = start.act_if(n > 0, Act::Then(Box::new(Act::Order(order)))).tip(ask.t("Start attack"));
    let count = text(ask.count("%u soldier", "%u soldiers", n as u32)).aligned(0.5).least(100.0, 20.0).center();
    let steering = row(4.0, vec![less, count, more, spring(), start]).wide();
    let list = |out: bool| {
        let some = all.iter().filter(|s| chosen.contains(s) == out);
        let nodes: Vec<Node> = some.filter_map(|s| Some(soldier(ask, *s)?.act(Act::Mark(s.number)))).collect();
        grid(nodes, 7).least(SOLDIER[0] * 7.0, SOLDIER[1])
    };
    let mark = file(if take { "images/ui_basic/checkbox_empty.png" } else { "images/ui_basic/checkbox_checked.png" });
    let burn = row(6.0, vec![mark, text(ask.t("Destroy target")).center()]).act(Act::Value(i32::from(!take)));
    let body = vec![
        steering,
        text(ask.t("Attackers:")),
        plate(BROWN, list(true)).wide(),
        text(ask.t("Not attacking:")),
        scroll(SOLDIER[1] * 4.0, list(false)),
        row(6.0, vec![burn.center(), spring(), ask.goto(b.at, "Center view on this")]).wide(),
    ];
    let title = format!("{}: {}", ask.t("Attack"), ask.building(b.kind).object.descname);
    let mut page = Page::new(title, column(6.0, body));
    page.behind = Some(Image::House(b.kind, ask.color(owner)));
    Some(page)
}
