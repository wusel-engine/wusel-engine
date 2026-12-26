// SPDX-License-Identifier: GPL-3.0-or-later

//! All campaigns: islands in one sea. Whoever is at one sees a flag on its
//! far shore, and the boat that has brought them.

use super::*;
use crate::sea::{ISLE, LAND, LANDS, which};

pub fn campaigns(page: &Page, room: &Room) -> Option<Node> {
    let Some(Body::Items(all)) = page.part("main") else { return None };
    let low = room.h < 820.0;
    let narrow = room.w < 1250.0;
    let (mut picks, mut hidden, mut story, mut tabs) = (Vec::new(), Vec::new(), None, None);
    for p in &page.parts {
        match &p.body {
            _ if p.slot == "main" => {}
            Body::Pick(k) if k.tabs && tabs.is_none() && general::length(&p.body) < room.w - about(&page.title, 68.0) - 380.0 => {
                tabs = Some(wusel_ui::skin::pick(k));
            }
            Body::Pick(k) if !low && !narrow => picks.push(wusel_ui::skin::pick(k)),
            Body::Story { title, text, .. } if !low && story.is_none() => story = Some((title, text)),
            // the help of an island is said by the story, all others stand
            // next to what they are about
            Body::Explain(_) => {}
            _ => hidden.push(p),
        }
    }
    let mut top = vec![patch(heading(page, room.w * 0.6, false))];
    let mut right: Vec<Node> = tabs.into_iter().collect();
    right.extend(rest(&hidden));
    if !right.is_empty() {
        top.push(patch(row(right).gap(20.0)));
    }
    let top = turning(top).align(Align::Center, Align::Between).gap(56.0);
    let mut kids = vec![column(vec![top]).pad(24.0, 0.0), islands(all)];
    if story.is_some() || !picks.is_empty() {
        let (name, words) = story.map_or(("", ""), |s| (&**s.0, &**s.1));
        let says = vec![head(name), scroll(page.id.at(3), rich(words)).height(Len::Units(76.0))];
        let mut last = picks;
        last.extend(hints(page).map(|h| row(vec![space().height(Len::Fit), h])));
        let foot = vec![column(says).gap(2.0).wide(), column(last).gap(8.0).align(Align::End, Align::End)];
        kids.push(bank(row(foot).gap(70.0)).pad(40.0, -14.0));
    }
    let mut all = column(kids).gap(if low { 26.0 } else { ABOVE + 10.0 }).fill();
    all.pad.top = 18.0;
    Some(all)
}

/// Part of the full size.
const K: f32 = 0.86;

fn islands(l: &Items) -> Node {
    if l.items.is_empty() {
        return asleep();
    }
    let (items, chosen, looks) = (l.items.clone(), l.chosen, looks(&l.items));
    // wide enough for the longest note, high enough for the longest name
    let note = |i: &Item| about(&i.note, 25.0) + about(&i.badge, 28.0) + 34.0;
    let name = l.items.iter().map(|i| about(&i.name, 28.0) * 1.2).fold(0.0, f32::max);
    let wide = l.items.iter().map(note).fold(f32::max(236.0, name / 3.0), f32::max).min(340.0);
    let name = ((name / wide).ceil() as u16).clamp(2, 4);
    let high = ISLE.1 * K + 25.0 + UNDER + (name as f32 - 2.0) * 34.0;
    let card = move |n: usize| island(&items[n], n, looks[n], chosen == Some(n), name);
    let mut n = cards(l.id, l.items.len(), wide, high, card).gap(10.0);
    n.pad = Sides::of(34.0, 0.0);
    named(&mut n, l);
    n
}

/// Land and shore of each: the same for the same campaign, but no two alike
/// next to each other.
fn looks(all: &[Item]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(all.len());
    for (n, i) in all.iter().enumerate() {
        let (mut land, shore) = which(i.id.0);
        let near = |l: usize| out[n.saturating_sub(3)..].iter().chain(n.checked_sub(7).map(|k| &out[k])).any(|o| o.0 == l);
        while near(land) {
            land = (land + 1) % LANDS.len();
        }
        out.push((land, shore));
    }
    out
}

/// Below an island: two lines for its name and one for how far one is. The
/// sunlight of whoever is there ends above it, so its texts stay on the sea.
const UNDER: f32 = 97.0;

fn island(i: &Item, n: usize, (land, shore): (usize, usize), chosen: bool, lines: u16) -> Node {
    let (w, h) = (ISLE.0 * K, ISLE.1 * K);
    let mut over = vec![own_picture(&format!("land.{land}"), LAND.0 * K, LAND.1 * K).anchor(0.5, 0.5)];
    if let Some(p) = i.pic {
        // the shore covers its corners
        let mut p = picture(p, LAND.0 * K, LAND.1 * K).anchor(0.5, 0.5);
        if let Kind::Picture { radius, .. } = &mut p.kind {
            *radius = LAND.1 * K / 2.0;
        }
        over.push(p);
    }
    over.push(own_picture(&format!("shore.{shore}"), w, h));
    let shut = matches!(mark(i), Some(Sign::Lock));
    match mark(i) {
        Some(Sign::Lock) => over.push(own_picture("veil", w, h)),
        Some(Sign::Check) => over.push(own_picture("won", 76.0 * K, 92.0 * K).anchor(0.16, 0.0)),
        Some(s) => over.push(row(vec![sign(s, 40.0).tone(LIGHT)]).anchor(0.5, 0.5)),
        None => {}
    }
    let mut under = Vec::new();
    if !i.badge.is_empty() {
        under.push(label(&i.badge).tone(SUNNY));
    }
    if !i.note.is_empty() {
        under.push(note(&i.note).tone(if shut { SUNNY } else { FOAM }));
    }
    let names = vec![
        label(&i.name).lines(lines).centered().tone(LIGHT),
        row(under).gap(12.0).align(Align::Center, Align::Center),
    ];
    let kids = vec![
        space(),
        stack(over).width(Len::Units(w)).height(Len::Units(h)).own(Align::Center),
        column(names).gap(0.0).least(0.0, UNDER),
    ];
    let mut card = held(i, press(i.id, column(kids).gap(0.0)).plate(Plate::Card).chosen(chosen).fill());
    // no two in one line: this is a sea and not a shelf
    card.pad.bottom = [17.0, 4.0, 12.0, 0.0, 15.0, 7.0, 2.0][n % 7];
    card
}
