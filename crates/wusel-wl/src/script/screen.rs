// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the script of a campaign has to do with its player's window
//! (`wl.ui`). The rules know nothing about windows: the client tells what is
//! open and where the player looks with an [`Order::Screen`], so that a replay
//! and a savegame have the same; what a script wants there goes out as a
//! [`Wish`]. The objects that scripts use are made in `prelude.lua`.
//!
//! [`Order::Screen`]: crate::Order::Screen

use super::{Function, int, list, one, words, wrong};
use crate::ground::Pt;
use crate::state::{Note, State};
use serde::{Deserialize, Serialize};
use wusel_lua::Value;

/// Pixels of a node.
const WIDTH: i32 = 64;
const HEIGHT: i32 = 32;
/// Pixels up for each step of height.
const RISE: i32 = 10;
/// How long the view takes to get somewhere.
pub const TRAVEL_MS: u32 = 500;
/// More windows and tabs are not told.
const MOST: usize = 64;
/// Longer names are none of ours.
const LONG: usize = 200;

/// One of the open windows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pane {
    /// As the original calls it.
    pub name: String,
    pub tabs: Vec<String>,
    /// Which of them is open.
    pub tab: u32,
}

/// What the player of a campaign has before their eyes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    /// In pixels of the interface.
    pub width: u32,
    pub height: u32,
    /// The pixel of the land in the middle.
    pub x: i32,
    pub y: i32,
    /// How many of the land's pixels there are from edge to edge.
    pub across: u32,
    pub down: u32,
    /// They build a road.
    pub road: bool,
    /// What is shown on the land: room for buildings, names and states.
    pub places: bool,
    pub names: bool,
    pub status: bool,
    /// Milliseconds a second.
    pub speed: u32,
    pub panes: Vec<Pane>,
    /// Messages that are put away, by their number, sorted.
    pub archived: Vec<u32>,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            width: 1024,
            height: 768,
            x: 0,
            y: 0,
            across: 1024,
            down: 768,
            road: false,
            places: false,
            names: false,
            status: false,
            speed: 1000,
            panes: Vec::new(),
            archived: Vec::new(),
        }
    }
}

/// A window with a part of the story. The time stands still while it is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tale {
    pub number: u32,
    pub title: String,
    pub text: String,
    pub width: u32,
    pub height: u32,
    /// Otherwise in the middle.
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// The player can go on to the next scenario from here.
    pub next: bool,
    /// The time does not stand still.
    pub beside: bool,
}

/// What a script wants from the player's window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// This pixel of the land in the middle.
    Look(i32, i32),
    /// The pointer goes there.
    Point(Pt),
    PointAt { window: String, name: String },
    Click(Pt),
    /// A button or a tab; of no window: of the toolbar.
    Press { window: String, name: String },
    /// A list of the toolbar opens. `item`: this one is lit, from 1.
    Menu { name: String, item: Option<u32> },
    /// The lit one is chosen.
    Choose(String),
    Close(String),
    Road(Pt),
    NoRoad,
    Places(bool),
    Names(bool),
    Status(bool),
    /// Milliseconds a second.
    Speed(u32),
    /// Something to be kept for later scenarios.
    Keep { campaign: String, scenario: String, text: String },
    /// This scenario is won, by its name.
    Solved(String),
}

pub(super) const METHODS: &[(&str, Function)] = &[
    ("wl.ui.get", |s, lua, a| {
        let key = a.text(0)?.to_string();
        let time = s.time;
        let script = s.script_mut();
        let screen = &script.screen;
        let part = |i: usize| a.text(i).map(|t| t.to_string());
        let pane = |name: &str| screen.panes.iter().find(|p| p.name == name);
        one(match &*key {
            "width" => int(screen.width),
            "height" => int(screen.height),
            "x" => int(i64::from(screen.x)),
            "y" => int(i64::from(screen.y)),
            "is_building_road" => screen.road.into(),
            "is_animating" => (script.moving > time).into(),
            "buildhelp" => screen.places.into(),
            "census" => screen.names.into(),
            "statistics" => screen.status.into(),
            "input" => (!script.hands_off).into(),
            "tale" => script.tale.as_ref().map_or(Value::Nil, |t| int(t.number)),
            "windows" => {
                let mut all: Vec<Value> = screen.panes.iter().map(|p| p.name.as_str().into()).collect();
                if script.tale.is_some() {
                    all.push("story_message_box".into());
                }
                list(lua, all)
            }
            "tabs" => {
                let all: Vec<Value> = pane(&part(1)?).iter().flat_map(|p| p.tabs.iter().map(|t| t.as_str().into())).collect();
                list(lua, all)
            }
            "tab" => {
                let name = part(2)?;
                let found = pane(&part(1)?).and_then(|p| Some(p.tabs.iter().position(|t| *t == name)? == p.tab as usize));
                found.map_or(Value::Nil, |on| on.into())
            }
            "visible" => {
                let p = s.at(a.get(1))?;
                s.on_screen(p).into()
            }
            _ => return wrong(format!("the window has no {key}")),
        })
    }),
    ("wl.ui.wish", |s, _, a| {
        let part = |i: usize| a.text(i).map(|t| t.to_string());
        let on = a.get(1).truthy();
        let wish = match &*part(0)? {
            "look" => {
                let (x, y) = match a.get(1) {
                    v @ Value::Object(_) => s.pixel(s.at(v)?),
                    _ => (a.number(1)? as i32, a.number(2)? as i32),
                };
                let time = s.time;
                let script = s.script_mut();
                (script.screen.x, script.screen.y, script.moving) = (x, y, time + TRAVEL_MS);
                Wish::Look(x, y)
            }
            "point" => {
                let p = s.at(a.get(1))?;
                s.script_mut().moving = s.time + TRAVEL_MS;
                Wish::Point(p)
            }
            "point_at" => {
                s.script_mut().moving = s.time + TRAVEL_MS;
                Wish::PointAt { window: part(1)?, name: part(2)? }
            }
            "click" => Wish::Click(s.at(a.get(1))?),
            "press" => {
                let (window, name) = (part(1)?, part(2)?);
                let screen = &mut s.script_mut().screen;
                if let Some(p) = screen.panes.iter_mut().find(|p| p.name == window)
                    && let Some(n) = p.tabs.iter().position(|t| *t == name)
                {
                    p.tab = n as u32;
                }
                Wish::Press { window, name }
            }
            "menu" => Wish::Menu { name: part(1)?, item: if a.get(2).is_nil() { None } else { Some(a.integer(2)?.clamp(0, 1000) as u32) } },
            "choose" => Wish::Choose(part(1)?),
            "close" => {
                let name = part(1)?;
                let script = s.script_mut();
                script.screen.panes.retain(|p| p.name != name);
                if name == "story_message_box" {
                    script.tale = None;
                }
                Wish::Close(name)
            }
            "road" => {
                let p = s.at(a.get(1))?;
                s.script_mut().screen.road = true;
                Wish::Road(p)
            }
            "no_road" => {
                s.script_mut().screen.road = false;
                Wish::NoRoad
            }
            "buildhelp" => {
                s.script_mut().screen.places = on;
                Wish::Places(on)
            }
            "census" => {
                s.script_mut().screen.names = on;
                Wish::Names(on)
            }
            "statistics" => {
                s.script_mut().screen.status = on;
                Wish::Status(on)
            }
            // (who sits there sees it in the state)
            "input" => {
                s.script_mut().hands_off = !on;
                return Ok(Vec::new());
            }
            other => return wrong(format!("nobody knows how to {other}")),
        };
        s.note(Note::Wish(wish));
        Ok(Vec::new())
    }),
    ("wl.ui.get_shortcut", |_, _, a| one(words::key(&a.text(0)?.to_string()))),
    ("wl.ui.tell", |s, lua, a| {
        let (title, text) = (a.text(1)?.to_string(), a.text(2)?.to_string());
        let mut tale = Tale { number: 0, title, text, width: 400, height: 300, x: None, y: None, next: false, beside: false };
        if let Value::Table(t) = a.get(3) {
            let get = |name: &str| lua.table(*t).field(name);
            let number = |name: &str| get(name).number().map(|n| n.clamp(-10_000.0, 10_000.0) as i32);
            let size = |name: &str, usual: u32| number(name).map_or(usual, |n| n.clamp(50, 2000) as u32);
            (tale.width, tale.height) = (size("w", 400), size("h", 300));
            (tale.x, tale.y) = (number("posx").filter(|x| *x >= 0), number("posy").filter(|y| *y >= 0));
            (tale.next, tale.beside) = (get("allow_next_scenario").truthy(), !get("modal").is_nil() && !get("modal").truthy());
            let field = get("field");
            if !field.is_nil() {
                let (x, y) = s.pixel(s.at(&field)?);
                let script = s.script_mut();
                (script.screen.x, script.screen.y) = (x, y);
                s.note(Note::Wish(Wish::Look(x, y)));
            }
        }
        let script = s.script_mut();
        script.tales += 1;
        tale.number = script.tales;
        let number = int(tale.number);
        script.tale = Some(tale);
        one(number)
    }),
    ("Player.mark_scenario_as_solved", |s, _, a| {
        let name = a.text(1)?.to_string();
        if !s.script_mut().solved.contains(&name) {
            s.script_mut().solved.push(name.clone());
        }
        s.note(Note::Wish(Wish::Solved(name)));
        Ok(Vec::new())
    }),
    ("Player.mark_training_wheel_as_solved", |_, _, _| Ok(Vec::new())),
    ("Game.keep_campaign_data", |s, _, a| {
        let [campaign, scenario, text] = [a.text(1)?, a.text(2)?, a.text(3)?].map(|t| t.to_string());
        s.script_mut().kept.insert(format!("{campaign}/{scenario}"), text.clone());
        s.note(Note::Wish(Wish::Keep { campaign, scenario, text }));
        Ok(Vec::new())
    }),
    ("Game.kept_campaign_data", |s, _, a| {
        let key = format!("{}/{}", a.text(1)?, a.text(2)?);
        one(s.script_mut().kept.get(&key).map_or(Value::Nil, |t| t.as_str().into()))
    }),
];

impl State {
    /// Where a node is on the land's picture.
    pub(crate) fn pixel(&self, p: Pt) -> (i32, i32) {
        let x = i32::from(p.x) * WIDTH + if p.y & 1 == 1 { WIDTH / 2 } else { 0 };
        (x, i32::from(p.y) * HEIGHT - i32::from(self.ground[p].height) * RISE)
    }

    /// Whether the player of the campaign has a node in their view.
    fn on_screen(&self, p: Pt) -> bool {
        let Some(s) = self.script.as_ref().map(|s| &s.screen) else { return false };
        let (x, y) = self.pixel(p);
        let size = self.ground.size;
        // the short way around the land
        let apart = |a: i32, b: i32, all: i32| {
            let d = (a - b).rem_euclid(all.max(1));
            d.min(all - d) as u32
        };
        apart(x, s.x, i32::from(size.w) * WIDTH) * 2 <= s.across && apart(y, s.y, i32::from(size.h) * HEIGHT) * 2 <= s.down
    }

    /// What the client says about the window of a campaign's player.
    pub(crate) fn see_screen(&mut self, player: u8, screen: &Screen) -> bool {
        let Some(script) = self.script.as_mut().filter(|s| s.campaign && s.player == player) else { return false };
        let short = |s: &String| s.len() <= LONG;
        if screen.panes.len() > MOST || screen.panes.iter().any(|p| p.tabs.len() > MOST || !short(&p.name) || !p.tabs.iter().all(short)) || screen.archived.len() > 100_000 {
            return false;
        }
        script.screen = screen.clone();
        true
    }

    /// The player has read a part of the story.
    pub(crate) fn tale_read(&mut self, player: u8, number: u32) -> bool {
        let Some(script) = self.script.as_mut().filter(|s| s.player == player) else { return false };
        let fits = script.tale.as_ref().is_some_and(|t| t.number == number);
        if fits {
            script.tale = None;
        }
        fits
    }
}
