// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The encyclopedia: everything a tribe has, what it is for and what it
//! needs. The original writes its pages with scripts; these are made from the
//! same texts and numbers.

use super::Page;
use crate::act::{Act, Subject};
use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;
use wusel_formats_wl::model::{BuildingId, BuildingKind, HelpTexts, Item, ProductionSite};
use wusel_formats_wl::program::SiteAction;

const WIDTH: f32 = 340.0;

fn part<'a>(texts: &'a HelpTexts, key: &str) -> Option<&'a str> {
    texts.iter().find(|t| t.0 == key).map(|t| t.1.as_str()).filter(|t| !t.is_empty())
}

/// What there is to read about something, if the tribe has it.
pub fn help(ask: &Ask, subject: Subject) -> Option<Node> {
    let tribe = ask.state.tribe(ask.subject());
    let texts = match subject {
        Subject::Building(b) => &tribe.buildings.iter().find(|x| x.0 == b)?.1,
        Subject::Item(Item::Ware(w)) => &tribe.wares.iter().flatten().find(|x| x.ware == w)?.help,
        Subject::Item(Item::Worker(w)) => &tribe.workers.iter().flatten().find(|x| x.worker == w)?.help,
    };
    let (icon, name) = match subject {
        Subject::Building(b) => (Image::House(b, ask.color(ask.subject())), ask.building(b).object.descname.clone()),
        Subject::Item(i) => (ask.item_icon(i), ask.item(i).descname.clone()),
    };
    let mut all = vec![text(name).px(17.0)];
    let title = |english: &str| text(ask.t(english)).px(14.0);
    if let Some(lore) = part(texts, "lore") {
        all.push(ask.paragraph(lore, WIDTH));
        if let Some(who) = part(texts, "lore_author") {
            all.push(row(0.0, vec![spring(), ask.paragraph(who, WIDTH)]).wide());
        }
    }
    all.push(row(0.0, vec![spring(), picture(icon), spring()]).wide());
    for (heading, key) in [("Purpose", "purpose"), ("Note", "note")] {
        if let Some(words) = part(texts, key) {
            all.push(title(heading));
            all.push(ask.paragraph(words, WIDTH));
        }
    }
    match subject {
        Subject::Building(b) => building(ask, b, &mut all, texts),
        Subject::Item(i) => {
            let (makers, users) = around(ask, i);
            for (heading, list) in [("Producer", makers), ("Consumers", users)] {
                if !list.is_empty() {
                    all.push(title(heading));
                    all.push(links(ask, list.into_iter().map(Subject::Building)));
                }
            }
            if let Item::Worker(w) = i {
                let own = &ask.data().workers[w.index()];
                if let Some((better, needed)) = own.becomes {
                    all.push(title("Experience levels"));
                    let line = links(ask, [Subject::Item(Item::Worker(better))].into_iter());
                    all.push(row(6.0, vec![text(format!("{needed} →")).plain().center(), line]));
                }
            }
        }
    }
    Some(column(6.0, all))
}

/// Pictures with names that lead to other pages.
fn links(ask: &Ask, all: impl Iterator<Item = Subject>) -> Node {
    let one = |s: Subject| {
        let (icon, name) = match s {
            Subject::Building(b) => (ask.building_icon(b), ask.building(b).object.descname.clone()),
            Subject::Item(i) => (ask.item_icon(i), ask.item(i).descname.clone()),
        };
        let line = row(6.0, vec![row(0.0, vec![picture(icon).center()]).least(30.0, 26.0).center(), text(name).px(13.0).plain().center()]);
        Node::new(Kind::Entry { on: false }).with(vec![line]).act(Act::Subject(s))
    };
    column(0.0, all.map(one).collect())
}

/// Buildings of the tribe that make something, and those that use it up.
fn around(ask: &Ask, item: Item) -> (Vec<BuildingId>, Vec<BuildingId>) {
    let (mut makers, mut users) = (Vec::new(), Vec::new());
    for (b, _) in &ask.state.tribe(ask.subject()).buildings {
        let Some(site) = ask.building(*b).site() else { continue };
        if made(site).contains(&item) {
            makers.push(*b);
        }
        if site.inputs.iter().any(|i| i.0 == item) || matches!(item, Item::Worker(w) if site.working_positions.iter().any(|p| p.0 == w)) {
            users.push(*b);
        }
    }
    (makers, users)
}

fn made(site: &ProductionSite) -> Vec<Item> {
    let mut all = Vec::new();
    for action in site.programs.iter().flat_map(|p| &p.program.actions) {
        match action {
            SiteAction::Produce(list) => all.extend(list.iter().map(|w| Item::Ware(w.0))),
            SiteAction::Recruit(list) => all.extend(list.iter().map(|w| Item::Worker(w.0))),
            _ => {}
        }
    }
    let mut once = Vec::new();
    all.into_iter().for_each(|i| if !once.contains(&i) { once.push(i) });
    once
}

fn building(ask: &Ask, id: BuildingId, all: &mut Vec<Node>, texts: &HelpTexts) {
    let b = ask.building(id);
    let title = |english: &str| text(ask.t(english)).px(14.0);
    let fact = |english: &str, value: String| row(6.0, vec![text(ask.t(english)).px(13.0), text(value).px(13.0).plain()]);
    let reach = ask.reach(id);
    if let Some(r) = reach.last().filter(|_| b.site().is_some()) {
        all.push(fact("Work area radius:", r.to_string()));
    }
    match &b.kind {
        BuildingKind::MilitarySite(m) => {
            let heals = m.heal_per_second;
            all.push(ask.paragraph(&ask.count("Garrisoned soldiers heal %d health point per second.", "Garrisoned soldiers heal %d health points per second.", heals), WIDTH));
            all.push(fact("Capacity:", m.max_soldiers.to_string()));
            all.push(fact("Conquer range:", b.conquers().to_string()));
        }
        BuildingKind::TrainingSite(_, t) => all.push(fact("Capacity:", t.soldier_capacity.to_string())),
        BuildingKind::Warehouse(_) if b.conquers() > 0 => all.push(fact("Conquer range:", b.conquers().to_string())),
        _ => {}
    }
    if let Some(site) = b.site() {
        if !site.inputs.is_empty() {
            all.push(title("Incoming:"));
            all.push(links(ask, site.inputs.iter().map(|i| Subject::Item(i.0))));
        }
        let out = made(site);
        if !out.is_empty() {
            all.push(title("Outgoing:"));
            all.push(links(ask, out.into_iter().map(Subject::Item)));
        }
    }
    if let Some(cost) = b.buildcost.as_ref().filter(|c| !c.is_empty()) {
        all.push(title("Build cost:"));
        all.push(ask.wares(cost));
    }
    let from = ask.state.tribe(ask.subject()).buildings.iter().find(|x| ask.building(x.0).enhancement.as_ref().is_some_and(|e| e.building == id));
    if let Some((old, _)) = from {
        all.push(title(if b.buildcost.is_some() { "Or enhanced from:" } else { "Enhanced from:" }));
        all.push(links(ask, [Subject::Building(*old)].into_iter()));
        if let Some(e) = &ask.building(*old).enhancement {
            all.push(ask.wares(&e.cost));
        }
    }
    if let Some(e) = &b.enhancement {
        all.push(title("Can be enhanced to:"));
        all.push(links(ask, [Subject::Building(e.building)].into_iter()));
    }
    if let Some(site) = b.site().filter(|s| !s.working_positions.is_empty()) {
        all.push(title("Crew required:"));
        for (w, n) in &site.working_positions {
            let who = links(ask, [Subject::Item(Item::Worker(*w))].into_iter());
            all.push(row(4.0, vec![text(format!("{n}×")).plain().center(), who]));
        }
    }
    if let Some(words) = part(texts, "performance") {
        all.push(title("Performance:"));
        all.push(ask.paragraph(words, WIDTH));
    }
}

pub fn book(ask: &Ask) -> Page {
    let tribe = ask.state.tribe(ask.subject());
    let tab = ask.window.tab;
    let mut list: Vec<(Subject, Image, &str)> = match tab {
        0 => tribe.buildings.iter().map(|b| (Subject::Building(b.0), ask.building_icon(b.0), ask.building(b.0).object.descname.as_str())).collect(),
        1 => tribe.wares.iter().flatten().map(|w| Item::Ware(w.ware)).map(|i| (Subject::Item(i), ask.item_icon(i), ask.item(i).descname.as_str())).collect(),
        _ => tribe.workers.iter().flatten().map(|w| Item::Worker(w.worker)).map(|i| (Subject::Item(i), ask.item_icon(i), ask.item(i).descname.as_str())).collect(),
    };
    list.sort_by_key(|e| e.2.to_lowercase());
    // one column at a time: the list, or what was chosen in it
    let body = match ask.window.subject.and_then(|s| help(ask, s)) {
        Some(node) => {
            let back = press("images/ui_basic/scrollbar_left.png").act(Act::NoSubject).tip(ask.t("Back"));
            let mut feet = vec![back];
            if let (Some(Subject::Building(b)), Some(words)) = (ask.window.subject, &ask.options.chains) {
                let more = press("images/wui/stats/menu_tab_wares_production.png").act(Act::Chains(Some(b)));
                feet.extend([spring(), more.tip(words.clone())]);
            }
            column(4.0, vec![scroll(400.0, node.least(WIDTH, 400.0)), row(0.0, feet).wide()])
        }
        None => {
            let line = |(s, icon, name): (Subject, Image, &str)| {
                let line = row(8.0, vec![row(0.0, vec![picture(icon).center()]).least(34.0, 28.0).center(), text(name).px(13.0).center()]);
                Node::new(Kind::Entry { on: false }).with(vec![line]).wide().act(Act::Subject(s))
            };
            scroll(438.0, column(0.0, list.into_iter().map(line).collect()).least(WIDTH, 438.0))
        }
    };
    let picture = |n: usize| match n {
        0 => ("images/wui/menus/statistics_buildings.png", "Buildings"),
        1 => ("images/wui/buildings/menu_tab_wares.png", "Wares"),
        _ => ("images/wui/buildings/menu_tab_workers.png", "Workers"),
    };
    let mut body = Some(body);
    let all = (0..3).map(|n| {
        let (image, name) = picture(n);
        let node = if n == tab.min(2) { body.take() } else { None };
        (Image::file(image), ask.t(name), node.unwrap_or(space(1.0, 1.0)).called(format!("tab_encyclopedia_{}", name.to_lowercase())))
    });
    Page::new(ask.f("%s", &[&tribe.descname]), tabs(all.collect(), tab))
}
