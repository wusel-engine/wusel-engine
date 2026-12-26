// SPDX-License-Identifier: GPL-3.0-or-later

//! A match being arranged: every player's banner stands on the map that will
//! be played. With more banners than there is room for it is a table.

use super::*;
use wusel_ui::theme::ink_on;

pub fn free(page: &Page, room: &Room) -> Option<Node> {
    let Some(Body::People(people)) = page.part("people") else { return None };
    let low = room.h < 820.0;
    let beside = (room.w * 0.27).clamp(480.0, 520.0 + (room.w - 1920.0).max(0.0) * 0.35).max(room.finger * 2.0 + 352.0);
    let finger = room.finger.max(64.0) + 10.0;
    let area = (room.w - beside - 144.0, room.h - finger - 250.0);
    let under = if people.rows.iter().any(|p| p.under.is_some()) { UNDER } else { 0.0 };
    let high = 2.0 * finger + 24.0 + under;
    let widths: Vec<f32> = people.rows.iter().map(|p| width(p, room)).collect();
    let stands = stands(&widths, high, area)?;
    let (mut side, mut acts, mut foot, mut hidden, mut map) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), None);
    let mut beneath = false;
    let talk = !low && page.part("chat").is_some();
    // about how high the side will be; what has no room there goes to the foot
    let high = |p: &Part| match (&p.body, p.slot) {
        (Body::Items(l), "door") => l.items.iter().map(|i| finger + if i.note.is_empty() { 0.0 } else { 10.0 }).sum(),
        (Body::Items(l), "act") => l.items.iter().map(|i| finger + if i.note.is_empty() { 60.0 } else { 196.0 }).sum(),
        (Body::Pick(_), _) => finger + 34.0,
        (Body::Search { .. }, "say") if talk => finger,
        (Body::Story { .. }, "chat") if talk => 180.0,
        (Body::Options(_), _) => if talk { finger } else { 2.0 * finger },
        _ => 0.0,
    };
    let mut over = page.parts.iter().map(high).sum::<f32>() - (room.h - 150.0 - finger);
    // (on a phone there is no foot for all that: then it is a table, too)
    if low && over > 0.0 {
        return None;
    }
    // and how long the foot
    let mut line = room.w - if low { 200.0 } else { 610.0 };
    for p in &page.parts {
        let key = page.id.at(id(p.slot).0 as usize & 0xffff);
        match (&p.body, p.slot) {
            (_, "people") => {}
            (Body::Items(l), "map") => {
                map = l.items.first();
                let name = map.map_or(0.0, |m| about(&m.name, 28.0).max(about(&m.note, 25.0)) + about(&m.badge, 28.0));
                beneath = about(&page.title, 68.0) + name + 420.0 > area.0;
                line -= if beneath { name + 120.0 } else { 0.0 };
            }
            (Body::Items(l), "act") => acts.extend(l.items.iter()),
            (Body::Items(l), "more") if !low && general::length(&p.body) < line => foot.extend(l.items.iter().map(word)),
            (Body::Items(_), "door") if talk && over > 0.0 => {
                over -= high(p);
                hidden.push(p);
            }
            (Body::Items(l), "door") => side.extend(l.items.iter().map(word)),
            // while people talk the rules are only a line
            (Body::Options(o), slot) if talk => {
                let n = rules_button(slot, o);
                if over > 0.0 {
                    over -= finger;
                    line -= about(&rules_words(o), 28.0) + 110.0;
                    foot.push(n);
                } else {
                    side.push(n.wide());
                }
            }
            (Body::Options(o), _) => side.push(options(key, o)),
            (Body::Pick(k), _) => {
                // under its name: this part of the page is narrow
                side.push(column(vec![note(&k.name), wusel_ui::skin::pick(&Pick { name: "".into(), ..k.clone() }).wide()]).gap(0.0));
            }
            (Body::Story { title, text, .. }, "chat") if !low => {
                side.push(note(title));
                side.push(scroll(key, rich(text)).at_end());
            }
            (Body::Search { id, text, hint }, "say") if !low => side.push(field(text, hint, 120).id(*id).wide()),
            // the help of a banner stands next to it
            (Body::Explain(_), _) => {}
            _ => hidden.push(p),
        }
    }
    foot.extend(rest(&hidden));
    let (flags, pegs): (Vec<&Item>, Vec<&Item>) = acts.into_iter().partition(|i| i.rank == Rank::Main);
    if !side.iter().any(|n| matches!(n.kind, Kind::Scroll { .. })) {
        side.push(space());
    }
    side.extend(pegs.into_iter().map(peg));
    side.extend(flags.into_iter().map(|i| flag(i, beside - 80.0)));

    let mut top = vec![patch(heading(page, area.0, false))];
    if let Some(m) = map {
        // beside the name of the page, or else at the foot
        if beneath { foot.insert(0, map_name(m)) } else { top.push(patch(row(vec![map_name(m)]))) }
    }
    let mut ground = Vec::new();
    if let Some(p) = map.and_then(|m| m.pic) {
        let mut chart = pictured(p, 1.0, 1.0).fill();
        if let Kind::Picture { fit, radius, .. } = &mut chart.kind {
            (*fit, *radius) = (Fit::Whole, 26.0);
        }
        ground.push(chart);
    }
    let stand = people.rows.iter().zip(stands).map(|(p, at)| (at, banner(p, room)));
    ground.push(places(people.id, stand.collect()).pad(20.0, 14.0));
    let left = column(vec![turning(top).gap(24.0), stack(ground).fill()]).gap(18.0).fill();
    let right = bank(column(side).gap(10.0)).tall().width(Len::Units(beside)).pad(-6.0, -10.0);
    if !low {
        foot.push(space().height(Len::Fit));
        foot.extend(hints(page));
    }
    let mut kids = vec![row(vec![left, right]).gap(44.0).fill().align(Align::Stretch, Align::Start).pad(30.0, 0.0)];
    if !foot.is_empty() {
        kids.push(bank(turning(foot).gap(26.0)).pad(20.0, -14.0));
    }
    Some(column(kids).gap(ABOVE).fill().also(|n| n.pad.top = 20.0))
}

/// About how wide the banner of somebody will be.
fn width(p: &Person, room: &Room) -> f32 {
    let name = |c: &Cell| match c {
        Cell::Press { name, .. } | Cell::Name(name) | Cell::Note(name) => about(name, 28.0),
        _ => 0.0,
    };
    let mut all = p.cells.iter().map(name).filter(|w| *w > 0.0);
    let cloth = all.next().unwrap_or(0.0).min(longest(room)) + 130.0;
    let mut strips: f32 = all.map(|w| (w * 0.9 + 28.0).max(room.finger)).sum();
    // (the small words may be wider than the name above them)
    if let Some((u, Cell::Press { name, .. } | Cell::Note(name))) = p.under.as_ref().and_then(|u| Some((u, p.cells.get(u.cell)?))) {
        strips += (about(&u.text, 25.0).min(UNDER_MOST) + 28.0 - about(name, 28.0) * 0.9).max(0.0);
    }
    cloth.max(strips) + 40.0
}

/// The map that will be played; pressing it leads to all others.
fn map_name(m: &Item) -> Node {
    let mut kids = Vec::new();
    if !m.badge.is_empty() {
        kids.push(badge(&m.badge));
    }
    let mut names = vec![label(&m.name)];
    if !m.note.is_empty() {
        names.push(wusel_ui::skin::note_of(m, 1));
    }
    kids.push(column(names).gap(0.0));
    kids.push(sign(Sign::Down, 26.0));
    held(m, press(m.id, row(kids).gap(16.0)).plate(Plate::Quiet))
}

/// Where a player begins, as long as nobody says it better: around the map,
/// as people settle on a real one, a few in the middle if there are many.
fn ground_of(n: usize, of: usize) -> (f32, f32) {
    let inner = if of > 7 { of / 4 } else { 0 };
    let (k, ring, rx, ry) = if n < of - inner { (n, of - inner, 0.42, 0.41) } else { (n - (of - inner), inner, 0.16, 0.10) };
    let turn = (k as f32 + if ring % 2 == 0 { 0.5 } else { 0.0 }) / ring as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
    // a little closer to a rectangle than an ellipse is
    let (s, c) = turn.sin_cos();
    let square = |v: f32| v.signum() * v.abs().powf(0.75);
    (0.5 + square(c) * rx, 0.5 + square(s) * ry)
}

/// Where all of them stand without covering each other: around the map, or in
/// rows if they are too wide for that. `None` if there is no room for all of
/// them and a piece of the map. `high`: each banner; all of it is estimated.
fn stands(widths: &[f32], high: f32, area: (f32, f32)) -> Option<Vec<(f32, f32)>> {
    let need: f32 = widths.iter().map(|w| w * high).sum();
    if need > area.0 * area.1 * 0.62 || widths.iter().any(|w| *w > area.0 * 0.58) {
        return None;
    }
    let at = |w: f32, (x, y): (f32, f32)| {
        // they are kept inside
        let end = |v: f32, size: f32, all: f32| (v * all - size / 2.0).clamp(0.0, (all - size).max(0.0));
        (end(x, w, area.0), end(y, high, area.1))
    };
    let around: Vec<_> = (0..widths.len()).map(|n| ground_of(n, widths.len())).collect();
    let apart = |all: &[(f32, f32)]| {
        let r: Vec<_> = all.iter().zip(widths).map(|(p, w)| (at(*w, *p), *w)).collect();
        r.iter().enumerate().all(|(n, (a, w))| {
            r[n + 1..].iter().all(|(b, v)| a.0 + w <= b.0 || b.0 + v <= a.0 || (a.1 - b.1).abs() >= high)
        })
    };
    if apart(&around) {
        return Some(around);
    }
    // to and fro, so that it still looks as if somebody lived there
    let mut rows: Vec<(f32, Vec<usize>)> = vec![(0.0, Vec::new())];
    for (n, w) in widths.iter().enumerate() {
        if rows.last()?.0 + w > area.0 {
            rows.push((0.0, Vec::new()));
        }
        let last = rows.last_mut()?;
        last.0 += w;
        last.1.push(n);
    }
    if rows.len() as f32 * high > area.1 {
        return None;
    }
    let (count, mut out) = (rows.len() as f32, vec![(0.5, 0.5); widths.len()]);
    for (r, (used, all)) in rows.into_iter().enumerate() {
        let gap = (area.0 - used) / (all.len() + 1) as f32;
        let mut x = if all.len() > 1 { gap } else { (area.0 - used) * if r % 2 == 0 { 0.2 } else { 0.8 } };
        for n in all {
            out[n] = ((x + widths[n] / 2.0) / area.0, (r as f32 + 0.5) / count);
            x += widths[n] + gap;
        }
    }
    apart(&out).then_some(out)
}

/// The pole of a banner, a little narrower than its picture so that the cloth
/// touches it.
const MAST: f32 = 21.0;

/// How wide the small words below a tribe may be before they go on below.
const UNDER_MOST: f32 = 300.0;

/// About how wide the name on a strip is.
fn about_of(c: &Cell) -> f32 {
    if let Cell::Press { name, .. } | Cell::Name(name) | Cell::Note(name) = c { about(name, 26.0) } else { 0.0 }
}

/// The longest name on a cloth.
fn longest(room: &Room) -> f32 {
    if room.w >= wusel_ui::skin::TELLS { 660.0 } else { 560.0 }
}

/// A pole, a cloth in the player's colour with their name, and below it
/// strips with everything else that can be said or chosen.
fn banner(p: &Person, room: &Room) -> Node {
    let mut color: Color = [205, 196, 176, 255];
    let (mut number, mut who, mut marks, mut strips) = (None, None, Vec::new(), Vec::new());
    let mut mine = p.seat;
    for (at, c) in p.cells.iter().enumerate() {
        // (as wide as its words, which end somewhere)
        let under = |n: Node| match p.under(at) {
            Some(u) => wusel_ui::skin::with_under(n, Some(u)).width(Len::Units((about(&u.text, 25.0) + 34.0).min(UNDER_MOST).max(about_of(c)))),
            None => n,
        };
        match c {
            Cell::Empty => {}
            Cell::Place { number: n, color: c } => (number, color) = (Some(*n), *c),
            Cell::Sign(s) => marks.push(*s),
            _ if who.is_none() => who = Some(c),
            Cell::Press { id, name, help } => {
                let n = press(*id, row(vec![under(label(name).role(Role::Note))])).plate(Plate::Key).help(help).begins(mine.take());
                strips.push(n.also(|n| n.pad = Sides::of(2.0, 0.0)).least(room.finger, 0.0));
            }
            Cell::Name(s) | Cell::Note(s) | Cell::Number(s) => strips.push(row(vec![under(note(s))]).plate(Plate::Bubble).pad(-10.0, -8.0)),
        }
    }
    let ink = Tone::Is(ink_on(color));
    let mut words = Vec::new();
    if let Some(n) = number {
        words.push(label(&n.to_string()).tone(ink));
    }
    words.extend(marks.into_iter().map(|s| sign(s, 26.0).tone(ink)));
    let (press_it, name, help) = match who {
        Some(Cell::Press { id, name, help }) => (Some(*id), name.clone(), help.clone()),
        Some(Cell::Name(s) | Cell::Note(s) | Cell::Number(s)) => (None, s.clone(), "".into()),
        _ => (None, "".into(), "".into()),
    };
    words.push(label(&name).tone(ink).wide().most(longest(room), 0.0));
    let mut words = row(words).gap(10.0);
    words.pad = Sides { left: 12.0, right: 34.0, ..Sides::default() };
    let piece = row(vec![tinted("cloth", Len::Fill(1.0), 64.0, color), tinted("cloth.tail", Len::Units(34.0), 64.0, color)]);
    let mut cloth = stack(vec![piece.gap(0.0).fill(), words.fill()]).height(Len::Units(64.0)).least(150.0, 0.0);
    if let Some(i) = press_it {
        cloth = press(i, cloth).plate(Plate::Strip).pad(-2.0, -2.0).help(&help).begins(mine.take());
    }
    let mut hangs = vec![cloth];
    if !strips.is_empty() {
        hangs.push(row(strips).gap(2.0));
    }
    let mast = column(vec![own_picture("mast.top", MAST, 22.0), own_picture("mast", MAST, 40.0).tall()]).gap(0.0).width(Len::Units(MAST));
    let hangs = column(hangs).gap(0.0).align(Align::Start, Align::Start).also(|n| (n.pad.top, n.pad.bottom) = (12.0, 16.0));
    row(vec![mast, hangs]).gap(0.0).align(Align::Stretch, Align::Start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_place_of_their_own() {
        // as wide as it gets, one goes under the other
        assert_eq!(stands(&[500.0, 400.0], 200.0, (900.0, 500.0)).map(|s| s.len()), Some(2));
        assert!(stands(&[450.0, 420.0], 200.0, (800.0, 500.0)).is_some_and(|s| s[0].1 < s[1].1));
        assert!(stands(&[400.0; 12], 200.0, (1290.0, 700.0)).is_none());
        for of in 1..=20 {
            let all: Vec<_> = (0..of).map(|n| ground_of(n, of)).collect();
            for (n, a) in all.iter().enumerate() {
                assert!((0.05..0.95).contains(&a.0) && (0.05..0.95).contains(&a.1), "{of}: {a:?}");
                assert!(all[n + 1..].iter().all(|b| (a.0 - b.0).hypot(a.1 - b.1) > 0.08), "{of}: {all:?}");
            }
        }
    }
}
