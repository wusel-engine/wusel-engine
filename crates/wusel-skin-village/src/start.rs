// SPDX-License-Identifier: GPL-3.0-or-later
//! The start page: the village itself, with a board before each house.

use crate::{color::CREAM, measure::*, pieces::*};
use std::rc::Rc;
use wusel_ui::{
    node::*,
    page::*,
    scene::{Layout, Scene},
    screen::Room,
    skin,
    theme::{Plate, Role},
};

/// How much a board weighs.
#[derive(Clone, Copy, PartialEq)]
enum Board {
    /// What most people come for, in gold.
    Gold,
    Large,
    Small,
    /// Also there.
    Dark,
}

fn weight(i: &Item) -> Board {
    let is = |names: &[&str]| names.iter().any(|n| id(n) == i.id);
    match i.rank {
        _ if is(&["continue", "files"]) => Board::Gold,
        Rank::Main => Board::Large,
        _ if is(&["tutorial", "saves", "options", "online", "more"]) => Board::Small,
        _ => Board::Dark,
    }
}

/// A board with its posts. What to do with it stands in its first child.
/// `large`: there is room for larger letters.
fn board(i: &Item, l: &Layout, finger: f32, large: bool) -> Node {
    let w = weight(i);
    let small = |t: &str| rich(&format!("*{}*", t.replace('*', "\\*"))).role(Role::Body).tone(Tone::Is(CREAM));
    // a long name is put on two lines, so that neighbours keep apart (on the signpost there are
    // others below)
    let most = if i.id == id("news") { 200.0 } else { 300.0 };
    let two = match w {
        Board::Small if wide(&i.name, 30.0) > 190.0 => halved(&i.name, 30.0),
        Board::Dark if wide(&i.name, 27.0) > most => halved(&i.name, 27.0),
        _ => None,
    };
    let name = match w {
        Board::Gold => label(&i.name).role(Role::Title),
        // (letters become smaller until they fit)
        Board::Large if large => label(&i.name).role(Role::Title).width(Len::Units((wide(&i.name, 48.0) * 1.02).min(335.0))),
        Board::Large => label(&i.name).role(Role::Head),
        Board::Small if large && two.is_none() => label(&i.name).role(Role::Head).width(Len::Units(wide(&i.name, 35.0) * 1.02)),
        Board::Small => label(&i.name),
        Board::Dark => small(&i.name),
    };
    let mut words = vec![match two {
        Some(w) => name.centered().lines(2).width(Len::Units(w * 1.05 + 4.0)),
        None => name.centered().lines(1),
    }];
    if w == Board::Gold && !i.note.is_empty() {
        words.push(note(&i.note).centered().lines(1).role(Role::Body));
    }
    let mut kids = vec![column(words).gap(0.0).align(Align::Stretch, Align::Center).wide()];
    if w == Board::Dark && i.id == id("news") && i.sign.is_some() {
        kids.insert(0, sign(Sign::Star, 24.0).tone(Tone::Is(crate::color::GOLD)));
    }
    let (plate, chosen, high, x, legs): (_, _, f32, _, _) = match w {
        Board::Gold => (Plate::Main, false, 124.0, 34.0, 32.0),
        Board::Large => (Plate::Main, true, if large { 74.0 } else { 66.0 }, 16.0, 14.0),
        Board::Small => (Plate::Tab, false, if large { 52.0 } else { 48.0 }, 4.0, 16.0),
        Board::Dark => (Plate::Bubble, false, 44.0, -4.0, 13.0),
    };
    let mut b = press(i.id, row(kids).gap(8.0).fill()).plate(plate).chosen(chosen).pad(x, -8.0);
    let second = match two {
        Some(_) if w == Board::Dark => 38.0,
        Some(_) => 34.0,
        None => 0.0,
    };
    b.h = Len::Units((high + second).max(finger));
    (b.key, b.hold, b.first, b.off) = (i.key, i.hold, i.first, i.locked);
    // what the first one does stands on it
    if w != Board::Gold {
        b = b.help(if i.help.is_empty() { &i.note } else { &i.help });
    }
    let b = skin::led(b, l);
    let post = || picture("village.post", 11.0, legs).height(Len::Units(legs));
    // those at the mast hang there
    if w == Board::Dark && l.place(i.id).is_some_and(|p| p.line.is_none()) {
        return b;
    }
    let far = if w == Board::Gold { 46.0 } else { 26.0 };
    let posts = row(vec![post(), post()]).align(Align::Start, Align::Between).pad(far, 0.0).height(Len::Units(legs));
    column(vec![b, posts]).gap(0.0)
}

/// Only a painting on the easel, for a page that hides what else is to be had here.
pub fn easel(scene: &Rc<Scene>, room: &Room) -> Option<Node> {
    Some(on_scene(scene, scene.choose(room)?, vec![(id("continue").at(1), full("village.painting"))]))
}

/// `None`: no layout suits this window, or something on the page is unknown.
pub fn arrange(scene: &Rc<Scene>, page: &Page, room: &Room) -> Option<Node> {
    let n = scene.choose(room)?;
    let l = scene.layouts.get(n)?;
    let mut kids = Vec::new();
    let mut rest = Vec::new();
    let large = room.finger == 0.0 && room.screen.w >= 1880.0;
    for p in &page.parts {
        match &p.body {
            // it appears beside what it is about
            Body::Explain(_) => {}
            Body::Party(x) => {
                let b = l.boxes.iter().find(|b| b.0 == p.slot)?.1;
                let k = (room.w / l.size.0).max(room.h / l.size.1);
                let make = if b.w > 600.0 { crate::party::camp } else { crate::party::banner };
                kids.push((id(p.slot), make(x, b.w * k, b.h * k)));
            }
            Body::Items(all) => {
                for i in all.items.iter() {
                    // somebody alone has a board with the own name where a party would sit
                    if i.id == id("people") && l.boxes.iter().any(|b| b.0 == "people") {
                        kids.push((i.id, stack(vec![board(i, l, room.finger, large).anchor(0.5, 0.9)])));
                        continue;
                    }
                    if l.place(i.id).is_none_or(|p| p.at.is_none()) {
                        rest.push(i.clone());
                        continue;
                    }
                    kids.push((i.id, board(i, l, room.finger, large)));
                    if l.place(i.id).is_some_and(|p| p.shows.is_some()) {
                        // a painting until there is something better
                        kids.push((i.id.at(1), full(i.pic.unwrap_or(id("village.painting")))));
                    }
                }
            }
            _ => return None,
        }
    }
    // nothing to go on with: something hangs there all the same
    if !page.parts.iter().any(|p| matches!(&p.body, Body::Items(all) if all.items.iter().any(|i| l.place(i.id).is_some_and(|p| p.shows.is_some())))) {
        // the match that runs behind the pages of other looks; until it has begun, a painting
        kids.push((id("continue").at(1), live(full("village.painting"))));
    }
    // what is hardly ever needed has its house as well, if there is one
    kids.extend(page.aside.iter().filter(|i| l.place(i.id).is_some_and(|p| p.at.is_some())).map(|i| (i.id, board(i, l, room.finger, large))));
    if !rest.is_empty() {
        // a post with many signs leads to them
        l.place(id("more"))?;
        let word = page.parts.iter().find(|p| p.slot == "more").map(|_| "…").unwrap_or("…");
        let more = Item { rank: Rank::Small, ..Item::new("behind:more", word) };
        let names: Vec<&str> = rest.iter().map(|i| &*i.name).collect();
        let more = match &rest[..] {
            // (one alone can stand there itself)
            [one] => one.clone(),
            _ => Item { help: names.join(" · ").into(), ..more },
        };
        let mut b = board(&more, l, room.finger, large);
        // its ways are those of the place `more`
        if let Some(press) = b.kids.first_mut() {
            let id_ = std::mem::replace(&mut press.id, id("more"));
            *press = skin::led(press.clone(), l);
            press.id = id_;
        }
        kids.push((id("more"), b));
    }
    Some(on_scene(scene, n, kids))
}
