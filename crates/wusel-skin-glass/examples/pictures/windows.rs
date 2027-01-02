// SPDX-License-Identifier: GPL-3.0-or-later
//! The windows over a match of Settlers IV with our own interface, with made-up people and numbers: nothing of it
//! needs a file of the game.

use crate::desk::Desk;
use std::{cell::RefCell, collections::HashMap, path::Path, rc::Rc};
use wusel_match::GameId;
use wusel_menu::{
    sample,
    usual::Usual,
    world::{Ended, Outcome, Window, World},
};
use wusel_skin_glass::Glass;
use wusel_ui::{draw::Pic, node::id, packed::Picture, screen::Screen, skin::Skin, ui::What};

/// What they are called here. "-course" are the curves, "-teams" the same with teams in place of players, and
/// "-secret" the table where the opponents keep their numbers to themselves and are seen as teams.
pub const WINDOWS: [&str; 17] = [
    "statistics", "statistics-course", "statistics-teams", "statistics-secret", "statistics-small", "ended", "leave", "leave-network", "saves", "load", "settings", "give-up",
    "players", "cheats", "play-on", "commands", "vote",
];

/// So many play at most in one match of ours.
const MOST: usize = 24;

type Sizes = Rc<Vec<(Pic, u32, u32)>>;

/// The look those windows have, and how large its pictures are.
fn made(language: &str) -> (Rc<dyn Skin>, Sizes) {
    thread_local! {
        static LOOKS: RefCell<HashMap<String, (Rc<dyn Skin>, Sizes)>> = RefCell::default();
    }
    let make = || {
        let look = Glass::new(GameId::S4, Path::new(""), language).worn();
        let sizes = look.pictures().into_iter().map(|(name, i)| (id(&name), i.w, i.h)).collect();
        (Rc::new(look) as Rc<dyn Skin>, Rc::new(sizes))
    };
    LOOKS.with_borrow_mut(|all| all.entry(language.into()).or_insert_with(make).clone())
}

/// The look those windows have.
pub fn look(language: &str) -> Rc<dyn Skin> {
    made(language).0
}

/// The first player sees the numbers of their own team, and of the others what all in a team have together.
fn only_as_teams(r: &mut Outcome) {
    let team = |n: u8| r.players.iter().find(|p| p.number == n).map_or(0, |p| p.team);
    let own = r.players.first().map_or(0, |p| p.team);
    for f in r.groups.iter_mut().flat_map(|g| &mut g.all) {
        let (seen, hidden): (Vec<_>, Vec<_>) = std::mem::take(&mut f.lines).into_iter().partition(|l| team(l.0) == own);
        f.lines = seen;
        for (number, points) in hidden {
            let t = team(number);
            // (made up: the numbers of one of them stand for all)
            if t > 0 && f.teams.iter().all(|l| l.0 != t) {
                f.teams.push((t, points));
            }
        }
    }
    r.secret = true;
}

/// A match of as many as there can be, and the numbers of all of them.
fn world(which: &str) -> World {
    let mut w = World { only: Some(GameId::S4), over: Some(GameId::S4), ..sample::original(GameId::S4) };
    w.result = sample::crowd_world().result;
    let ended = which == "ended";
    if let Some(r) = &mut w.result {
        r.players.truncate(MOST);
        r.groups.iter_mut().flat_map(|g| &mut g.all).for_each(|f| f.lines.truncate(MOST));
        (r.won, r.running, r.rewatch) = (ended.then_some(true), !ended, ended);
        if which == "statistics-secret" {
            only_as_teams(r);
        }
    }
    w.ended = ended.then_some(Ended { mission: false });
    w.window = Window { always: Some(true), small: which == "statistics-small", ..Window::default() };
    w.saving = Some(sample::saving());
    w.players = sample::somebodies();
    w.may_give_up = vec![(1, "Player 2".into())];
    w.commands = sample::commands();
    w.vote = (which == "vote").then(sample::vote);
    w
}

/// One of them is open.
pub fn open(which: &str, language: &str, screen: Screen) -> Desk {
    let (look, sizes) = made(language);
    // (nobody sees them on a desk, and a program that draws takes them from the look)
    let pictures = move || sizes.iter().map(|(pic, w, h)| (*pic, Picture::kept(*w, *h, Vec::new()).expect("a size"))).collect();
    let whole = Rc::new(Usual(look.clone(), Some(Box::new(pictures))));
    let mut d = Desk::wearing((look, whole), language, screen, world(which));
    let (menu, ui) = (&mut d.menu, &mut d.ui);
    if ["leave", "leave-network", "cheats", "play-on", "give-up"].contains(&which) {
        // (only the question lies over the match)
        menu.world.bare = true;
        menu.refresh(ui);
    }
    match which {
        "leave" => menu.ask_leaving(ui, "Last saved 7 minutes ago.", true),
        "leave-network" => menu.ask_leaving(ui, "The host has left. The others go on without you, and the computer plays for you.", true),
        "saves" | "load" => menu.open_saving(ui, which == "load"),
        "settings" => menu.open(ui, "options"),
        "give-up" => menu.ask_give_up(ui, 1),
        "players" => menu.open(ui, "players"),
        "cheats" => menu.ask_cheats(ui),
        "play-on" => menu.ask_play_on(ui),
        "commands" => menu.open(ui, "commands"),
        "vote" => menu.open(ui, "vote"),
        _ => menu.open(ui, "result"),
    }
    d.wait(1.0);
    match which {
        "statistics-course" => d.say("view", What::Choose(1)),
        "statistics-teams" => d.say("sides", What::Choose(1)),
        _ => {}
    }
    d.wait(0.5);
    d
}
