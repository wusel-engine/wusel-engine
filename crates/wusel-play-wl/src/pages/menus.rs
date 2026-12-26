// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The toolbar, the lists that hang on it, and the small map.

use super::Page;
use crate::act::{Act, Switch, Topic};
use crate::art::Image;
use crate::ask::Ask;
use crate::node::*;

const MENUS: &str = "images/wui/menus/";

fn menu(name: &str) -> String {
    format!("{MENUS}{name}.png")
}

fn list(title: String, all: Vec<Node>) -> Page {
    Page::new(title, plate(BROWN, column(0.0, all)))
}

pub fn main(ask: &Ask) -> Page {
    let mut all = vec![ask.entry(&menu("options"), ask.t("Options"), Act::Then(Box::new(Act::Settings)))];
    all.push(ask.entry(&menu("save_game"), ask.t("Save Game"), Act::Then(Box::new(if ask.options.client_saves { Act::Saves { load: false } } else { Act::Save }))));
    if !ask.mode.network {
        all.push(ask.entry(&menu("load_game"), ask.t("Load Game"), Act::Then(Box::new(if ask.options.client_saves { Act::Saves { load: true } } else { Act::Load }))));
    }
    if let Some(words) = &ask.options.chains {
        let picture = "images/wui/stats/menu_tab_wares_production.png";
        all.push(ask.entry(picture, words.clone(), Act::Then(Box::new(Act::Chains(None)))));
    }
    if let Some(words) = ask.options.try_things.as_ref().filter(|_| ask.mode.tries) {
        all.push(ask.entry(&menu("gamespeed"), words.clone(), Act::Then(Box::new(Act::TryThings))));
    }
    if let Some(words) = &ask.options.report {
        all.push(ask.entry(&menu("message_new"), words.clone(), Act::Then(Box::new(Act::Report))));
    }
    let leave = if ask.options.client_asks { Act::Then(Box::new(Act::AskToLeave)) } else { ask.open(Topic::Sure(crate::act::Sure::Leave)) };
    all.push(ask.entry(&menu("exit"), ask.t("Exit Game"), leave));
    list(ask.t("Main Menu"), all)
}

pub fn help(ask: &Ask) -> Page {
    let [ours, book] = ask.options.help.clone().unwrap_or_default();
    let all = vec![
        ask.entry("images/ui_basic/menu_help.png", ours, Act::Then(Box::new(Act::Help))),
        ask.entry(&menu("statistics_buildings"), book, ask.open(Topic::Encyclopedia)),
    ];
    list(ask.t("Help"), all)
}

pub fn map(ask: &Ask) -> Page {
    let mut all = vec![
        ask.entry(&menu("toggle_minimap"), ask.t("Show Minimap"), ask.open(Topic::SmallMap)),
        ask.entry(&menu("zoom_increase"), ask.t("Zoom +"), Act::ZoomBy(1.25)),
        ask.entry(&menu("zoom_reset"), ask.t("Reset zoom"), Act::ZoomReset),
        ask.entry(&menu("zoom_decrease"), ask.t("Zoom –"), Act::ZoomBy(0.8)),
    ];
    if !ask.options.look_switch.is_empty() {
        all.push(ask.entry(&menu("toggle_immovables"), ask.options.look_switch.clone(), Act::SwitchLook));
    }
    list(ask.t("Map View"), all)
}

pub fn show(ask: &Ask) -> Page {
    let shown = ask.shown;
    let one = |switch: Switch, on: bool, picture: &str, texts: [&str; 2]| ask.entry(&menu(picture), ask.t(texts[usize::from(on)]), Act::Toggle(switch));
    list(ask.t("Show / Hide"), vec![
        one(Switch::Places, shown.places, "toggle_buildhelp", ["Show Building Spaces", "Hide Building Spaces"]),
        one(Switch::Names, shown.names, "toggle_census", ["Show Census", "Hide Census"]),
        one(Switch::Status, shown.status, "toggle_statistics", ["Show Status", "Hide Status"]),
        one(Switch::Soldiers, shown.soldiers, "toggle_soldier_levels", ["Show Soldier Levels", "Hide Soldier Levels"]),
    ])
}

pub fn speed(ask: &Ask) -> Page {
    let paused = ask.mode.paused;
    let (picture, name) = if paused { ("gamespeed_resume", "Resume") } else { ("gamespeed_pause", "Pause") };
    let mut all = Vec::new();
    if !ask.mode.network {
        all.push(ask.entry(&menu("gamespeed_increase"), ask.t("Speed +"), Act::Faster));
        all.push(ask.entry(&menu("gamespeed_decrease"), ask.t("Speed -"), Act::Slower));
    }
    all.push(ask.entry(&menu(picture), ask.t(name), Act::Pause));
    all.push(row(0.0, vec![spring(), text(format!("{}×", (ask.mode.speed * 100.0).round() / 100.0)).plain(), spring()]).wide());
    list(ask.t("Game Speed"), all)
}

pub fn statistics(ask: &Ask) -> Page {
    let one = |picture: String, name: &str, topic: Topic| ask.entry(&picture, ask.t(name), ask.open(topic));
    let mut all = vec![
        one("images/wui/buildings/menu_tab_military.png".into(), "Soldiers", Topic::SoldierStatistics),
        one(menu("statistics_stock"), "Stock", Topic::Stock),
        one(menu("statistics_buildings"), "Buildings", Topic::BuildingStatistics),
        one(menu("statistics_wares"), "Wares", Topic::WareStatistics),
        one(menu("statistics_general"), "General", Topic::Statistics),
    ];
    if ask.state.seafaring || ask.state.longest_waterway >= 2 {
        all.insert(0, one("images/wui/buildings/start_expedition.png".into(), "Seafaring", Topic::Ships));
    }
    if let Some(words) = &ask.options.standing {
        all.push(ask.entry("images/wui/stats/genstats_militarystrength.png", words.clone(), Act::Then(Box::new(Act::Standing))));
    }
    list(ask.t("Statistics"), all)
}

pub fn small_map(ask: &Ask) -> Page {
    let l = &ask.shown.layers;
    let all = [
        ("terrn", "Terrain", l.terrain),
        ("owner", "Owner", l.owner),
        ("flags", "Flags", l.flags),
        ("roads", "Roads", l.roads),
        ("bldns", "Buildings", l.buildings),
        ("images/wui/buildings/menu_list_workers.png", "High Traffic", l.traffic),
        ("images/wui/messages/messages_warfare.png", "Attacks", l.attacks),
    ];
    let mut buttons: Vec<Node> = (0u8..)
        .zip(all)
        .map(|(n, (picture, tip, on))| {
            let picture = if picture.contains('/') { picture.to_owned() } else { format!("images/wui/minimap/button_{picture}.png") };
            press(&picture).least(28.0, 24.0).down(on).act(Act::Layer(n)).tip(ask.t(tip))
        })
        .collect();
    let large = ask.window.value != 0;
    buttons.push(press("images/wui/minimap/button_zoom.png").least(28.0, 24.0).down(large).act(Act::Value(i32::from(!large))).tip(ask.t("Zoom")));
    let size = ask.state.ground.size;
    // small maps are shown large anyway
    let k = if large { 2.0 } else { 1.0 };
    let fit = |w: f32, h: f32| (w * k, h * k);
    let (w, h) = fit(f32::from(size.w) * 2.0, f32::from(size.h));
    let picture = Node::new(Kind::Map(Image::Own(ask.window.id, 0))).least(w, h);
    let half = buttons.split_off(4);
    let lines = if w < 8.0 * 28.0 { vec![row(0.0, buttons), row(0.0, half)] } else { vec![row(0.0, buttons.into_iter().chain(half).collect())] };
    Page::new(ask.t("Map"), column(0.0, vec![picture.center(), column(0.0, lines).center()]))
}

/// The buttons below, in three groups, with what is open.
pub fn toolbar(ask: &Ask, open: &[&Topic], news: bool) -> Vec<Node> {
    let is_open = |t: &Topic| open.iter().any(|o| o.is_like(t));
    let one = |picture: String, tip: &str, topic: Topic| {
        let down = is_open(&topic);
        let name = crate::guide::name_of(&topic);
        let mut b = press(&picture).act(Act::Open(topic)).tip(ask.t(tip)).called(name);
        if let Kind::Button { color, .. } = &mut b.kind {
            // (the toolbar itself is what is seen between them)
            *color = None;
        }
        b.down(down)
    };
    let gap = || space(15.0, 1.0);
    let mut all = vec![
        one(menu("main_menu"), "Main Menu", Topic::MainMenu),
        gap(),
        one(menu("toggle_minimap"), "Map View", Topic::MapMenu),
        one(menu("showhide"), "Show / Hide", Topic::ShowMenu),
        one(menu("gamespeed"), "Game Speed", Topic::SpeedMenu),
        gap(),
        one(menu("statistics"), "Statistics", Topic::StatisticsMenu),
    ];
    if ask.player.is_some() {
        all.push(one(menu("objectives"), "Objectives", Topic::Objectives));
    }
    all.push(one(menu("diplomacy"), "Diplomacy", Topic::Players));
    if ask.player.is_some() {
        all.push(one(menu(if news { "message_new" } else { "message_old" }), "Messages", Topic::Messages));
    }
    all.push(gap());
    all.push(one("images/ui_basic/menu_help.png".into(), "Help", if ask.options.help.is_some() { Topic::HelpMenu } else { Topic::Encyclopedia }));
    all
}
