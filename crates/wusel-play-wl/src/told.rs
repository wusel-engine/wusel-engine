// SPDX-License-Identifier: GPL-3.0-or-later

//! What a seat's screen shows in words, for whoever asks what the buttons do and what goes on.

use crate::act::{Act, Topic};
use crate::node::{Frame, Kind, Node, Placed};
use crate::pages;
use crate::seat::{Around, Place};
use crate::window::{Seen, Window};
use wusel_input::lookup::Asked;

/// The words of something that is shown beside the pointer.
fn words(n: &Node, out: &mut Vec<String>) {
    if let Kind::Text { lines, .. } = &n.kind {
        out.extend(lines.iter().map(|l| l.trim().replace('\n', " ")).filter(|l| !l.is_empty()));
    }
    n.children.iter().for_each(|c| words(c, out));
}

/// Name and note of a button or a line of a list.
fn named(s: &Seen, i: &Placed) -> Option<(String, String)> {
    let mut all = Vec::new();
    match &i.tip {
        Some(tip) => words(tip, &mut all),
        None if i.act.is_some() => {
            // what is written on it
            let [x, y, w, h] = i.rect;
            let inside = |r: [f32; 4]| r[0] >= x && r[1] >= y && r[0] + r[2] <= x + w + 1.0 && r[1] + r[3] <= y + h + 1.0;
            for t in s.items.iter().filter(|t| inside(t.rect)) {
                if let Kind::Text { lines, .. } = &t.kind {
                    all.extend(lines.iter().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()));
                }
            }
        }
        None => {}
    }
    let mut all = all.into_iter();
    Some((all.next()?, all.collect::<Vec<_>>().join(" ")))
}

pub fn asked(place: &Place, a: Around) -> Asked {
    let area = [place.area.x, place.area.y, place.area.w, place.area.h];
    let mut asked = Asked { player: place.seat.player, area, ..Asked::default() };
    let mut see = |s: &Seen| {
        let frame = Frame { at: s.inner, k: s.k };
        for i in s.items.iter().filter(|i| !matches!(i.act, Some(Act::Help | Act::Open(Topic::HelpMenu)))) {
            if let Some((name, note)) = named(s, i) {
                asked.see(frame.rect(i.rect), place.k, &name, &note);
            }
        }
    };
    // (the lists of the toolbar close by themselves)
    let top = place.windows.iter().rfind(|w| !w.topic.is_menu()).map(|w| w.id);
    let top = place.seen.iter().find(|s| Some(s.id) == top);
    top.into_iter().chain(&place.bar).for_each(&mut see);
    asked.open = top.map(|s| s.title.clone()).unwrap_or_default();
    asked.house = place.open_kind(a.state);
    let own = Window::new(0, Topic::Objectives);
    let ask = place.ask(a, &own);
    if place.seat.player.is_some() {
        asked.goal = pages::goals(&ask);
    }
    let messages = place.seat.player.and_then(|p| a.state.players.get(usize::from(p))).map(|p| &p.messages[..]).unwrap_or_default();
    asked.log = messages
        .iter()
        .map(|m| {
            let paper = pages::paper(&ask, m);
            let head = if paper.heading.is_empty() { paper.title } else { paper.heading };
            let text = [head, pages::plain(&paper.body).replace('\n', " ")];
            let text = text.into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join(": ");
            (Some(m.time / 1000), text)
        })
        .collect();
    asked
}
