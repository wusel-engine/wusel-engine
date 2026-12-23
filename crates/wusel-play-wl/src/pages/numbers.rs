// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Statistics: buildings, soldiers, and all players over the time.

use super::Page;
use super::stock::{chart, spans, steps};
use crate::act::{Act, Subject};
use crate::art::Image;
use crate::ask::Ask;
use crate::client::Count;
use crate::node::*;
use wusel_formats_wl::model::{BuildingId, BuildingKind, BuildingSize};
use wusel_s2::geometry::Pt;
use wusel_wl::building::{Building, Use};
use wusel_wl::Id;

/// All buildings of one kind.
#[derive(Default)]
struct Many {
    owned: Vec<Pt>,
    building: Vec<Pt>,
    /// They work badly, or lack soldiers.
    poor: Vec<Pt>,
    percent: u32,
    soldiers: (u32, u32),
}

/// Percent below which a building works badly.
const POOR: u32 = 33;

fn count<'a>(ask: &Ask, all: impl Iterator<Item = (Id, &'a Building)>) -> Many {
    let mut m = Many::default();
    for (id, b) in all {
        match &b.part {
            Use::Construction(_) => {
                m.building.push(b.at);
                continue;
            }
            Use::Dismantling(_) => continue,
            Use::Production(p) | Use::Training(p, _) => {
                m.percent += p.productivity();
                if p.stopped || p.productivity() < POOR {
                    m.poor.push(b.at);
                }
            }
            Use::Military(s) => {
                let there = ask.state.stationed_soldiers(id).len() as u32;
                m.soldiers = (m.soldiers.0 + there, m.soldiers.1 + s.capacity);
                if there < s.capacity {
                    m.poor.push(b.at);
                }
            }
            _ => {}
        }
        m.owned.push(b.at);
    }
    m
}

pub fn buildings(ask: &Ask) -> Page {
    let player = ask.subject();
    let state = ask.state;
    const TABS: [(&str, &str); 5] = [
        ("buildsmall", "Small buildings"),
        ("buildmedium", "Medium buildings"),
        ("buildbig", "Big buildings"),
        ("buildmine", "Mines"),
        ("buildport", "Ports"),
    ];
    const CALLED: [&str; 5] = ["small", "medium", "big", "mines", "ports"];
    let mut found: [Vec<Node>; 5] = Default::default();
    let chosen = match ask.window.subject {
        Some(Subject::Building(b)) => Some(b),
        _ => None,
    };
    let all_of = |kind: BuildingId| ask.houses(player).filter(move |h| h.1.meant() == kind);
    for (kind, _) in &state.tribe(player).buildings {
        let b = ask.building(*kind);
        if (b.needs_seafaring && !state.seafaring) || (b.needs_waterways && state.longest_waterway < 2) {
            continue;
        }
        let tab = match b.size {
            Some(BuildingSize::Small) => 0,
            Some(BuildingSize::Medium) => 1,
            Some(BuildingSize::Big) => 2,
            Some(BuildingSize::Mine) => 3,
            Some(BuildingSize::Port) => 4,
            None => continue,
        };
        let m = count(ask, all_of(*kind));
        let n = m.owned.len() + m.building.len();
        let own = if n == 0 { String::new() } else { format!("{}/{}", m.owned.len(), m.building.len()) };
        let works = m.owned.len() as u32;
        let (value, color) = match &b.kind {
            _ if works == 0 => (String::new(), PLAIN),
            BuildingKind::ProductionSite(_) | BuildingKind::TrainingSite(..) => {
                let p = m.percent / works;
                (format!("{p}%"), if p < POOR { LOW } else if p < 2 * POOR { MEDIUM } else { HIGH })
            }
            BuildingKind::MilitarySite(_) => {
                let (there, room) = m.soldiers;
                (format!("{there}/{room}"), if there < room / 2 { LOW } else if there < room { MEDIUM } else { HIGH })
            }
            _ => (String::new(), PLAIN),
        };
        let icon = button(ask.building_icon(*kind)).down(chosen == Some(*kind)).act_if(n > 0, Act::Subject(Subject::Building(*kind)));
        let small = |t: String, c| row(0.0, vec![text(t).px(11.0).color(c)]).least(1.0, 14.0).center();
        let cell = column(0.0, vec![icon.center(), small(own, PLAIN), small(value, color)]);
        found[tab].push(cell.least(42.0, 64.0).tip(b.object.descname.clone()));
    }
    let tabs_of = TABS.into_iter().zip(CALLED).zip(found).filter(|t| !t.1.is_empty());
    let all: Vec<_> = tabs_of
        .map(|(((picture, name), own), nodes)| {
            let image = Image::file(format!("images/wui/fieldaction/menu_tab_{picture}.png"));
            (image, ask.t(name), super::land::grid(nodes, 8).least(8.0 * 42.0, 64.0).called(format!("building_stats_{own}")))
        })
        .collect();
    let mut body = vec![tabs(all, ask.window.tab)];
    match chosen {
        Some(kind) => {
            let m = count(ask, all_of(kind));
            let b = ask.building(kind);
            body.push(text(b.object.descname.clone()));
            body.push(steps(ask, &m.owned, ask.t("Owned:")));
            body.push(steps(ask, &m.building, ask.t("Under construction:")));
            match &b.kind {
                BuildingKind::ProductionSite(_) | BuildingKind::TrainingSite(..) => body.push(steps(ask, &m.poor, ask.t("Low productivity:"))),
                BuildingKind::MilitarySite(_) => body.push(steps(ask, &m.poor, ask.t("Lacking soldiers:"))),
                _ => body.push(space(1.0, 24.0)),
            }
        }
        None => body.push(text(ask.t("(no building selected)")).plain().least(100.0, 120.0)),
    }
    Page::new(ask.t("Building Statistics"), column(4.0, body))
}

pub fn soldiers(ask: &Ask) -> Page {
    let player = ask.subject();
    let kind = &ask.data().workers[ask.soldier_kind(player).index()];
    let Some(skills) = &kind.soldier else { return Page::new(ask.t("Soldier Statistics"), space(200.0, 60.0)) };
    let skills = [&skills.health, &skills.attack, &skills.defense, &skills.evade];
    const NAMES: [&str; 4] = ["Health: %u", "Attack: %u", "Defense: %u", "Evade: %u"];
    let mut each: std::collections::BTreeMap<std::cmp::Reverse<[u8; 4]>, u32> = Default::default();
    let mut total = 0;
    for (id, t) in ask.state.things() {
        if t.owner == player && let Some(s) = ask.state.as_soldier(id) {
            *each.entry(std::cmp::Reverse(std::array::from_fn(|i| s.levels[i]))).or_default() += 1;
            total += 1;
        }
    }
    // who waits in a warehouse without having learned anything is only a number there
    let known: u32 = ask.houses(player).filter_map(|h| h.1.warehouse()).map(|w| w.soldiers.len() as u32).sum();
    let stock = ask.stock(player, wusel_wl::state::Class::Workers)[ask.soldier_kind(player).index()];
    if stock > known {
        *each.entry(std::cmp::Reverse([0; 4])).or_default() += stock - known;
        total += stock - known;
    }
    let icon = Image::file(kind.object.icon.clone().unwrap_or_default());
    let times = |n: u32| text(ask.f("×%u", &[&n.to_string()])).px(13.0).plain().center();
    let level = |skill: usize, n: u8| skills[skill].pictures.get(usize::from(n)).map(Image::file);
    let overview = each.iter().map(|(levels, n)| {
        let all = levels.0;
        let look = Kind::Soldier { icon: icon.clone(), levels: std::array::from_fn(|i| level(i, all[i])), health: 1.0, on: false };
        let tip = (0..4).map(|i| ask.f(NAMES[i], &[&all[i].to_string()])).collect::<Vec<_>>().join("\n");
        column(0.0, vec![Node::new(look).center(), times(*n)]).least(44.0, 54.0).tip(tip)
    });
    let overview = scroll(54.0 * 4.0, super::land::grid(overview.collect(), 8).least(44.0 * 8.0, 54.0));
    let mut lines = Vec::new();
    for (i, skill) in skills.iter().enumerate() {
        let one = |n: u32| {
            let there: u32 = each.iter().filter(|e| u32::from(e.0.0[i]) == n).map(|e| e.1).sum();
            let image = level(i, n as u8).map_or(space(20.0, 20.0), |p| Node::new(Kind::Picture { image: p, alpha: 255 }).least(20.0, 20.0));
            row(2.0, vec![image.center(), times(there)]).least(58.0, 26.0).tip(ask.f(NAMES[i], &[&n.to_string()]))
        };
        lines.push(row(4.0, (0..=skill.max_level).map(one).collect()));
    }
    let title = ask.f("Overview (%u)", &[&total.to_string()]);
    let all = vec![
        (Image::file("images/wui/buildings/menu_tab_military.png"), title, overview),
        (Image::file("images/wui/buildings/menu_up_train.png"), ask.t("By Attribute"), column(4.0, lines).least(44.0 * 8.0, 100.0)),
    ];
    Page::new(ask.t("Soldier Statistics"), tabs(all, ask.window.tab))
}

/// All players over the time. `marks`: who is hidden.
pub fn general(ask: &Ask) -> Page {
    let (minutes, buttons) = spans(ask);
    let state = ask.state;
    let players: Vec<u8> = (1u8..).zip(state.players.iter().skip(1)).filter(|p| p.1.plays).map(|p| p.0).collect();
    let points = state.script.as_ref().and_then(|s| s.points.as_ref());
    let there = |c: &Count| match c {
        Count::Ships | Count::WarshipsLost | Count::WarshipsBeaten => state.seafaring,
        Count::Points => points.is_some(),
        _ => true,
    };
    let count = Count::ALL.get(ask.window.tab).copied().filter(there).unwrap_or(Count::Land);
    let end = state.time as f32 / 60_000.0;
    let now = state.counts();
    let begin = (end - minutes as f32).max(0.0);
    let shown = players.iter().filter(|p| !ask.window.marks.contains(&u32::from(**p)));
    let lines = shown.map(|p| {
        let mut all = ask.client.curve(count, *p);
        all.extend(now.get(usize::from(*p)).map(|c| (end, c[count as usize] as f32)));
        // one value before the chart begins, so that lines come in from the edge
        let from = all.partition_point(|v| v.0 < begin).saturating_sub(1);
        let place = |v: &(f32, f32)| ((v.0 - begin) / (end - begin).max(0.01), v.1);
        (all[from..].iter().map(place).collect(), ask.color(*p))
    });
    let (node, most) = chart(lines.collect(), true);
    let who = players.iter().map(|p| {
        let off = ask.window.marks.contains(&u32::from(*p));
        let face = Node::new(Kind::Swatch(if off { [60; 3] } else { ask.color(*p) })).least(22.0, 22.0);
        let mut b = Node::new(Kind::Button { color: Some(BROWN), down: !off }).with(vec![face]).least(34.0, 28.0);
        b = b.act(Act::Mark(u32::from(*p))).tip(ask.name(*p));
        b
    });
    let name = |c: Count| match c {
        Count::Land => ("landsize", "Land"),
        Count::Workers => ("nrworkers", "Workers"),
        Count::Buildings => ("nrbuildings", "Buildings"),
        Count::Wares => ("nrwares", "Wares"),
        Count::Productivity => ("productivity", "Productivity"),
        Count::Ships => ("ships", "Ships"),
        Count::WarshipsLost => ("naval_losses", "Warships lost"),
        Count::WarshipsBeaten => ("naval_victories", "Warships defeated"),
        Count::Casualties => ("casualties", "Casualties"),
        Count::Kills => ("kills", "Kills"),
        Count::SitesLost => ("msites_lost", "Military buildings lost"),
        Count::SitesBeaten => ("msites_defeated", "Military buildings defeated"),
        Count::HousesLost => ("civil_blds_lost", "Civilian buildings lost"),
        Count::HousesBeaten => ("civil_blds_defeated", "Civilian buildings destroyed"),
        Count::Military => ("militarystrength", "Military"),
        Count::Points => ("points", points.map_or("", |p| &p.name)),
    };
    let sorts = Count::ALL.iter().enumerate().filter(|c| there(c.1)).map(|(n, c)| {
        let (picture, tip) = name(*c);
        let picture = match points {
            Some(p) if *c == Count::Points => p.picture.clone(),
            _ => format!("images/wui/stats/genstats_{picture}.png"),
        };
        press(&picture).down(*c == count).act(Act::Tab(n)).tip(ask.t(tip))
    });
    let top = row(0.0, vec![text(ask.t(name(count).1)), spring(), text(format!("{most}")).px(12.0).plain()]).wide();
    let body = vec![top, node, row(0.0, who.collect()), super::land::grid(sorts.collect(), 13), buttons];
    Page::new(ask.t("General Statistics"), column(6.0, body))
}
