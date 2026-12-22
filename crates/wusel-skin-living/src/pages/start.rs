// SPDX-License-Identifier: GPL-3.0-or-later

//! The first page: a map, and on it the few places one can go to. All other
//! ways are words on the mist at its lower edge.

use super::*;

pub fn start(page: &Page, room: &Room, theme: &Theme) -> Node {
    let (mut main, mut people, mut hidden) = (Vec::new(), Vec::new(), Vec::new());
    // with the part of the page they are from
    let (mut small, mut news): (Vec<Slotted>, Vec<Slotted>) = (Vec::new(), Vec::new());
    let mut help = None;
    for p in &page.parts {
        match &p.body {
            Body::Items(l) if p.slot == "people" => people.extend(l.items.iter()),
            Body::Items(l) if p.slot == "news" => news.extend(l.items.iter().map(|i| (p.slot, i))),
            Body::Items(l) => {
                let large = |i: &&Item| i.rank == Rank::Main || (p.slot == "main" && i.rank == Rank::Normal);
                let (a, b): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(large);
                main.extend(a);
                small.extend(b.into_iter().map(|i| (p.slot, i)));
            }
            Body::Explain(n) => help = Some(*n),
            _ => hidden.push(p),
        }
    }
    let map = room.w >= 1250.0 && room.h >= 640.0 && (1..=6).contains(&main.len());
    if !map {
        return narrow(page, room, theme, (&main, &small, &people, &news, &hidden));
    }
    let low = room.h < 820.0;
    if low {
        // the corner has no room for it
        small.splice(0..0, news.drain(..));
    }
    let says = if low { 0.0 } else { 90.0 };
    let finger = room.finger.max(64.0) + 4.0;
    let (mut foot, mut lines) = (Vec::new(), 0);
    if !small.is_empty() || !hidden.is_empty() {
        // as many columns as fit, but no line for a single word
        let longest = small.iter().map(|(_, i)| about(&i.name, 28.0) + if mark(i).is_some() { 76.0 } else { 36.0 }).fold(150.0, f32::max);
        let fit = (((room.w - 100.0) / longest) as usize).max(1);
        // the map is what this page is about: it keeps room for its places
        let need = [260.0, 400.0, 480.0, 560.0, 600.0, 620.0][main.len() - 1];
        let most = (((room.h - 90.0 - says - need) / finger) as usize).max(1);
        let words = words(&mut small, &hidden, fit * most);
        let n = words.len();
        let full = |c: &usize| n.is_multiple_of(*c) || n % c >= c.div_ceil(2);
        let columns = (3..=fit.clamp(3, 7)).rev().find(full).filter(|c| n.div_ceil(*c) <= most).unwrap_or(fit);
        lines = n.div_ceil(columns);
        foot.push(grid(longest.min(room.w / columns as f32 - 24.0), columns, words).gap(4.0));
    }
    if !low {
        let mut says = vec![help.map_or_else(|| space().height(Len::Fit), |n| explain(n.min(2)).wide())];
        says.extend(hints(page));
        foot.push(row(says).gap(40.0));
    }
    // the name of the program, and who is there
    let mut corner = vec![head(&page.title).right()];
    let few = people.len() <= 2;
    if !people.is_empty() {
        let mut all: Vec<Node> = people.iter().map(|i| person(i, few, theme)).collect();
        if few && low {
            // all of it in one line
            all.append(&mut corner);
        }
        corner.push(if few { row(all).gap(6.0) } else { grid(100.0, 5, all).gap(2.0).width(Len::Units(530.0)) });
    }
    corner.extend(news.iter().map(|(_, i)| word(i)));
    let corner = patch(column(corner).gap(2.0)).most(if low { 860.0 } else { 600.0 }, 0.0).anchor(1.0, 0.0);

    // whatever would lie under that corner moves down
    let name = about(&page.title, 38.0) + 90.0;
    let named = people.iter().map(|i| about(&i.name, 25.0) + 90.0).sum::<f32>() + 70.0;
    let wide = news.iter().map(|(_, i)| about(&i.name, 28.0) + 130.0).fold(name, f32::max);
    let wide = if !few { wide.max(590.0) } else if low { name + named - 40.0 } else { wide.max(named) };
    let rows = if people.is_empty() { 0.0 } else { people.len().div_ceil(if few { 2 } else { 5 }) as f32 };
    let high = 66.0 + rows * finger + if few && low { 0.0 } else { 60.0 } + news.len() as f32 * finger;
    let ground = room.h - 90.0 - lines as f32 * finger - says;
    let wishes = main.iter().enumerate().map(|(n, i)| (i.place.unwrap_or_else(|| spot(main.len(), n)), across(i)));
    let ways = clear(&wishes.collect::<Vec<_>>(), (room.w, ground), (wide, high));
    let at = main.iter().zip(ways).map(|(i, at)| (at, place(i))).collect();
    let mut map = places(page.id.at(1), at).tall();
    if let Kind::Places(p) = &mut map.kind {
        // the frames reach further than the places themselves
        p.pin = (0.0, 0.0);
    }
    let foot = bank(column(foot).gap(8.0)).pad(((room.w - 1760.0) / 2.0).clamp(10.0, 50.0), -14.0);
    column(vec![stack(vec![map.fill(), corner]).fill(), foot]).gap(ABOVE).fill()
}

type Slotted<'a> = (&'static str, &'a Item);

/// The words at the foot, at most so many. The last one is a button for the
/// others, but the options are never behind it.
fn words(small: &mut Vec<Slotted>, hidden: &[&Part], most: usize) -> Vec<Node> {
    let most = most.max(2);
    if small.len() + usize::from(!hidden.is_empty()) <= most {
        return small.iter().map(|(_, i)| word(i)).chain(rest(hidden)).collect();
    }
    let others = small.split_off(most - 1);
    let mut others: Vec<Slotted> = others;
    if let (Some(gear), Some(last)) = (others.iter().position(|(_, i)| i.sign == Some(Sign::Gear)), small.last_mut()) {
        std::mem::swap(&mut others[gear], last);
    }
    let one = hidden.is_empty() && others.iter().all(|(s, _)| *s == others[0].0);
    let names: Vec<&str> = others.iter().take(6).map(|(_, i)| &*i.name).collect();
    let dots = press(behind(if one { others[0].0 } else { "*" }), row(vec![label("…").wide()]));
    small.iter().map(|(_, i)| word(i)).chain([dots.plate(Plate::Quiet).help(&names.join(", "))]).collect()
}

/// Good places for a few, as they would lie on a map: in a triangle, never
/// under each other, the first where one looks first.
fn spot(of: usize, n: usize) -> (f32, f32) {
    let all: &[(f32, f32)] = match of {
        1 => &[(0.36, 0.30)],
        2 => &[(0.30, 0.12), (0.62, 0.56)],
        3 => &[(0.33, 0.10), (0.66, 0.46), (0.07, 0.64)],
        4 => &[(0.07, 0.09), (0.42, 0.24), (0.68, 0.52), (0.12, 0.66)],
        5 => &[(0.07, 0.09), (0.42, 0.18), (0.68, 0.40), (0.10, 0.62), (0.46, 0.72)],
        _ => &[(0.07, 0.08), (0.40, 0.10), (0.70, 0.36), (0.07, 0.42), (0.38, 0.50), (0.66, 0.76)],
    };
    all[n % all.len()]
}

/// Where all of them stand, as near as possible to where they should: none
/// covers another, and the corner at the top right is kept free. `all`: the
/// place, and how wide it is.
fn clear(all: &[((f32, f32), f32)], area: (f32, f32), corner: (f32, f32)) -> Vec<(f32, f32)> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    let mut best = one_by_one(all, &order, area, corner);
    // the first always has the first choice; of the others, whoever comes
    // early may be in the way of the next: then somebody else comes early
    let mut tries = 24;
    let (mut k, mut turns) = (1, vec![0; all.len()]);
    while best.0 > 0.0 && tries > 0 && k + 1 < all.len() {
        if turns[k] < k {
            order.swap(if k % 2 == 0 { 1 } else { turns[k] + 1 }, k + 1);
            let next = one_by_one(all, &order, area, corner);
            if next.0 < best.0 {
                best = next;
            }
            turns[k] += 1;
            (k, tries) = (1, tries - 1);
        } else {
            turns[k] = 0;
            k += 1;
        }
    }
    best.1
}

/// Each to the best place that is left. How much they cover, and the places.
fn one_by_one(all: &[((f32, f32), f32)], order: &[usize], area: (f32, f32), corner: (f32, f32)) -> (f32, Vec<(f32, f32)>) {
    // what lies on the map already: x, y, width, height
    let mut taken = vec![(area.0 - corner.0, -200.0, corner.0 + 200.0, corner.1 + 200.0)];
    let (mut out, mut sum) = (vec![(0.0, 0.0); all.len()], 0.0);
    for &n in order {
        let ((u, v), w) = all[n];
        let (x, y) = (u * area.0, v * area.1);
        let (right, bottom) = ((area.0 - w - 20.0).max(0.0), (area.1 - HIGH).max(0.0));
        let covers = |x: f32, y: f32| {
            let one = |t: &(f32, f32, f32, f32)| {
                let a = (x + w).min(t.0 + t.2 + AROUND) - x.max(t.0 - AROUND);
                let b = (y + HIGH).min(t.1 + t.3 + AROUND) - y.max(t.1 - AROUND);
                if a > 0.0 && b > 0.0 { a * b } else { 0.0 }
            };
            taken.iter().map(one).sum::<f32>()
        };
        let (mut least, mut best) = (f32::MAX, (0.0, 0.0));
        let mut look = |at: (f32, f32)| {
            let bad = (at.0 - x).abs() + (at.1 - y).abs() * 1.6 + covers(at.0, at.1) * 10.0;
            if bad < least {
                (least, best) = (bad, at);
            }
        };
        look((x.min(right), y.min(bottom)));
        for k in 0..13 * 19 {
            look((right * (k % 13) as f32 / 12.0, bottom * (k / 13) as f32 / 18.0));
        }
        sum += covers(best.0, best.1);
        taken.push((best.0, best.1, w, HIGH));
        out[n] = (best.0 / area.0, best.1 / area.1);
    }
    (sum, out)
}

/// How high a place is, and how far its mist reaches over its neighbours.
const HIGH: f32 = 118.0;
const AROUND: f32 = 50.0;

/// About how wide a place will be.
fn across(i: &Item) -> f32 {
    let words = about(&i.name, 68.0).max(about(&i.note, 28.0)) * 1.04;
    (words + 112.0 + if i.pic.is_some() { 156.0 } else { 0.0 }).max(330.0)
}

/// A place on the map: a pole, a name, a few words.
fn place(i: &Item) -> Node {
    let mut names = vec![title(&i.name)];
    if !i.note.is_empty() {
        names.push(text(&i.note).lines(1));
    }
    let mut kids = vec![column(names).gap(0.0).wide()];
    if let Some(p) = i.pic {
        kids.push(pictured(p, 132.0, 88.0));
    }
    let n = press(i.id, row(kids).gap(24.0)).plate(Plate::Bar).also(|n| n.pad.right = -34.0);
    held(i, n.least(330.0, HIGH))
}

/// Somebody at this screen: number, device, and the name if there is room.
fn person(i: &Item, named: bool, theme: &Theme) -> Node {
    let mut kids = Vec::new();
    if let Ok(n @ 1..=99) = i.badge.parse::<usize>() {
        kids.push(disc(theme.seats[(n - 1) % 12], n).width(Len::Units(38.0)).height(Len::Units(38.0)));
    } else if !i.badge.is_empty() {
        kids.push(badge(&i.badge));
    }
    if let Some(s) = mark(i) {
        kids.push(sign(s, 28.0));
    }
    if named || kids.is_empty() {
        kids.push(label(&i.name).role(Role::Note).tone(DARK).wide());
    }
    let n = press(i.id, row(kids).gap(8.0)).plate(Plate::Quiet).also(|n| n.pad = Sides::of(-6.0, 0.0));
    let n = held(i, n);
    if named { n } else { n.help(&format!("{}. {}", i.name, i.help)) }
}

/// Where a map with places on it would be too crowded: the same as a list.
fn narrow(page: &Page, room: &Room, theme: &Theme, all: (&[&Item], &[Slotted], &[&Item], &[Slotted], &[&Part])) -> Node {
    let (main, small, people, news, hidden) = all;
    let mut top = vec![title(&page.title).wide()];
    let mut kids = Vec::new();
    if !people.is_empty() && room.w >= 900.0 {
        let all: Vec<Node> = people.iter().map(|i| person(i, false, theme)).collect();
        // beside the name, or in rows of their own if they are too many
        if about(&page.title, 68.0) + all.len() as f32 * 96.0 + 80.0 < room.w {
            top.push(row(all).gap(2.0));
        } else {
            kids.push(grid(96.0, 8, all).gap(2.0));
        }
    }
    kids.push(grid(400.0, 2, main.iter().map(|i| general::way(i)).collect()));
    let mut words: Vec<Node> = small.iter().chain(news).map(|(_, i)| word(i)).collect();
    if room.w < 900.0 {
        words.extend(people.iter().map(|i| word(i)));
    }
    words.extend(rest(hidden));
    if !words.is_empty() {
        kids.push(grid(210.0, 4, words).gap(6.0));
    }
    let list = scroll(page.id.at(1), column(kids).gap(20.0));
    bank(column(vec![row(top), list]).gap(12.0)).pad(-4.0, -8.0).fill()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_do_not_cover_each_other() {
        for (area, corner) in [((1920.0, 760.0), (500.0, 240.0)), ((1730.0, 580.0), (600.0, 180.0)), ((1600.0, 520.0), (480.0, 260.0)), ((1600.0, 520.0), (590.0, 260.0))] {
            for of in 1..=4 {
                let all: Vec<_> = (0..of).map(|n| (spot(of, n), [830.0, 480.0, 620.0, 520.0][n])).collect();
                let at = clear(&all, area, corner);
                for (n, a) in at.iter().enumerate() {
                    let (x, y, w) = (a.0 * area.0, a.1 * area.1, all[n].1);
                    assert!(x + w <= area.0 && y + HIGH <= area.1 + 0.1, "{of} {n} {at:?}");
                    assert!(x + w <= area.0 - corner.0 || y >= corner.1, "{of} {n} {at:?}");
                    for (m, b) in at.iter().enumerate().skip(n + 1) {
                        let (p, q) = (b.0 * area.0, b.1 * area.1);
                        assert!(x + w <= p || p + all[m].1 <= x || (y - q).abs() >= HIGH, "{of} {n} {m} {at:?}");
                    }
                }
            }
        }
    }
}
