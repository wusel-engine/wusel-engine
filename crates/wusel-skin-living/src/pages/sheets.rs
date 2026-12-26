// SPDX-License-Identifier: GPL-3.0-or-later

//! What lies over a page: a short list, one place of a match, a question,
//! or a part of the page that had no room on it.

use super::*;

pub fn sheet(page: &Page, room: &Room) -> Node {
    let kind = &*page.kind;
    let mut top = vec![head(&page.title).lines(2).wide()];
    if let Some(word) = &page.back {
        top.push(icon_button(BACK, Sign::Cross, word).plate(Plate::Quiet));
    }
    // a question says its name itself
    let mut kids = if kind == "message" { Vec::new() } else { vec![row(top)] };
    let mut says = Vec::new();
    let (mut answers, mut long, mut colors, mut pairs, mut drawn) = (Vec::new(), None, false, false, false);
    for p in &page.parts {
        match &p.body {
            Body::Items(l) if p.slot == "act" => answers.extend(l.items.iter()),
            // thousands of lines need a window of their own
            Body::Items(l) if l.items.len() > 40 => long = Some(lines(l, room.w.min(1060.0) - 160.0, room)),
            Body::Items(l) => {
                // plain colours and the like are small, names need a line
                let tiny = l.items.iter().all(|i| i.pic.is_some() && i.badge.is_empty() && i.note.is_empty());
                colors |= tiny;
                // a picture beside the name of a tribe needs its own room
                let pics = !tiny && l.items.iter().any(|i| i.pic.is_some());
                drawn |= pics;
                let least = if tiny { 170.0 } else if pics { 340.0 } else { 270.0 };
                let most = if tiny { 4 } else if l.items.len() > 5 { 2 } else { 1 };
                pairs |= most == 2;
                for (head, part) in l.parted() {
                    if !head.is_empty() {
                        says.push(label(&head).role(Role::Note).lines(2).pad(6.0, 4.0));
                    }
                    let all = part.items.iter().enumerate().map(|(n, i)| {
                        let mut c = if tiny { color(i) } else { choice(i) }.chosen(part.chosen == Some(n));
                        c.first |= part.chosen == Some(n) && page.first == i.id;
                        c
                    });
                    says.push(grid(least, most, all.collect()).gap(4.0));
                }
            }
            Body::Pick(q) => says.push(wusel_ui::skin::pick(q)),
            Body::Options(o) => says.push(column(o.iter().map(entry).collect()).gap(4.0)),
            Body::Search { id, text, hint } => says.push(field(text, hint, 200).id(*id).wide()),
            Body::Story { title, text, pic } => {
                if let (Some(p), true) = (pic, room.h > 700.0) {
                    says.push(pictured(*p, 1.0, 200.0).wide());
                }
                if kind == "message" {
                    kids.push(head(title).lines(2));
                } else if *title != page.title && !title.is_empty() {
                    says.push(label(title).lines(2));
                }
                says.push(rich(text));
            }
            Body::Explain(n) => {
                if room.h > 700.0 {
                    says.push(explain(*n));
                }
            }
            Body::People(t) => long = Some(table(t)),
            b @ Body::Party(_) => says.push(wusel_ui::skin::part(b, room)),
            Body::Own(f) => says.push(f(room)),
        }
    }
    // a flag with a note is higher
    let two = answers.iter().any(|i| i.rank == Rank::Main && !i.note.is_empty());
    let around = if answers.is_empty() { 200.0 } else if two { 375.0 } else { 330.0 };
    let high = (room.h - around).max(150.0);
    if let Some(n) = long {
        kids.append(&mut says);
        kids.push(n.height(Len::Units(high - 60.0)));
    } else if !says.is_empty() {
        // everything else moves together
        kids.push(scroll(page.id.at(1), column(says)).height(Len::Fit).most(0.0, high));
    }
    if !answers.is_empty() {
        let made = answers.iter().map(|i| if i.rank == Rank::Main { flag(i, 320.0).least(220.0, 0.0) } else { peg(i) }.wide());
        kids.push(turning(made.collect()).gap(20.0));
    }
    let (least, most) = match kind {
        // two beside each other need their room, or the list is higher than it was measured
        "choose" => (if colors || pairs && drawn { 760.0 } else if pairs { 620.0 } else if drawn { 520.0 } else { 420.0 }, 760.0),
        "message" => (600.0, 860.0),
        // not as wide as the longest line: rounded, that may be a hair too
        // narrow, and the line breaks after the height was measured
        _ => (900.0, 900.0),
    };
    let edge = room.w - 80.0;
    let all = column(kids).gap(16.0).least(f32::min(least, edge), 0.0).most(f32::min(most, edge), 0.0);
    // a short list lies next to what was pressed, on a page that stays as
    // bright as it was: paper with an edge, not more mist
    if kind == "choose" { all.plate(Plate::Bubble).pad(8.0, 8.0) } else { all }
}

/// One of a few, with the number of its game.
fn choice(i: &Item) -> Node {
    let mut kids = Vec::new();
    if !i.badge.is_empty() {
        kids.push(badge(&i.badge).width(Len::Units(44.0)));
    }
    if let Some(p) = i.pic {
        kids.push(pictured(p, 44.0, 44.0).spare());
    }
    if let Some(s) = mark(i) {
        kids.push(sign(s, 26.0));
    }
    let mut names = vec![label(&i.name)];
    if !i.note.is_empty() {
        names.push(note(&i.note));
    }
    kids.push(column(names).gap(0.0).wide());
    held(i, press(i.id, row(kids).gap(12.0)).plate(Plate::Button)).also(|n| n.pad.right = -28.0)
}

fn color(i: &Item) -> Node {
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        let mut p = picture(p, 36.0, 36.0);
        if let Kind::Picture { radius, .. } = &mut p.kind {
            *radius = 18.0;
        }
        kids.push(p);
    }
    if i.locked {
        kids.push(sign(Sign::Lock, 24.0));
    }
    kids.push(label(&i.name).role(Role::Note).tone(DARK).wide());
    held(i, press(i.id, row(kids).gap(10.0)).plate(Plate::Quiet))
}
