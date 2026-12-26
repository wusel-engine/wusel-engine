// SPDX-License-Identifier: GPL-3.0-or-later

//! One campaign: a road over the land, and its missions are the stops. On a
//! picture of the world, if the missions have places there.

use super::*;
use crate::frames::{DOT, STOP, STOP_FOOT};

pub fn campaign(page: &Page, room: &Room) -> Option<Node> {
    let Some(Body::Items(all)) = page.part("main") else { return None };
    if all.items.is_empty() {
        return None;
    }
    let low = room.h < 820.0;
    let beside = (room.w * 0.29).clamp(420.0, 540.0);
    let (mut foot, mut side, mut acts, mut hidden, mut world) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), None);
    let placed = all.items.iter().all(|i| i.place.is_some());
    let mut line = room.w - if low { 200.0 } else { 520.0 };
    for p in &page.parts {
        match &p.body {
            _ if p.slot == "main" => {}
            Body::Pick(k) if general::length(&p.body) < line => {
                line -= general::length(&p.body);
                foot.push(wusel_ui::skin::pick(k));
            }
            Body::Story { title, text, pic } if side.is_empty() => {
                if placed {
                    world = *pic;
                } else if let (Some(p), false) = (pic, low) {
                    side.push(pictured(*p, 1.0, 180.0).wide());
                }
                side.push(head(title).lines(2));
                side.push(scroll(page.id.at(3), rich(text)));
            }
            Body::Items(l) if p.slot == "act" => acts.extend(l.items.iter()),
            // the help of a stop stands next to it
            Body::Explain(_) => {}
            _ => hidden.push(p),
        }
    }
    foot.extend(rest(&hidden));
    let (flags, pegs): (Vec<&Item>, Vec<&Item>) = acts.into_iter().partition(|i| i.rank == Rank::Main);
    if side.is_empty() {
        side.push(space());
    }
    side.extend(pegs.into_iter().map(peg));
    side.extend(flags.into_iter().map(|i| flag(i, beside - 80.0)));

    let size = (room.w - beside - 90.0, room.h - if low { 260.0 } else { 330.0 });
    let map = match world.filter(|_| placed) {
        Some(pic) => on_picture(all, pic, size),
        None => on_road(all, size),
    };
    let head = row(vec![patch(heading(page, size.0, false)).most(size.0, 0.0), space().height(Len::Fit)]);
    let left = column(vec![head, map]).gap(16.0).tall().wide();
    let right = bank(column(side).gap(12.0)).tall().width(Len::Units(beside)).pad(-6.0, -10.0);
    if !low {
        foot.push(space().height(Len::Fit));
        foot.extend(hints(page));
    }
    let mut kids = vec![row(vec![left, right]).gap(44.0).fill().align(Align::Stretch, Align::Start).pad(30.0, 0.0)];
    if !foot.is_empty() {
        kids.push(bank(turning(foot).gap(34.0)).pad(20.0, -14.0));
    }
    Some(column(kids).gap(ABOVE).fill().also(|n| n.pad.top = 20.0))
}

/// The number of a mission on its flag. What it is called stands beside the
/// map as soon as somebody is there.
fn stop(i: &Item, n: usize, chosen: bool) -> Node {
    let (cloth, tone) = match mark(i) {
        Some(Sign::Lock) => ("stop.shut", Tone::Is([74, 58, 44, 255])),
        Some(Sign::Check) => ("stop.won", LIGHT),
        _ => ("stop.open", DARK),
    };
    let number = if i.badge.is_empty() { (n + 1).to_string() } else { i.badge.to_string() };
    let number = row(vec![label(&number).centered().tone(tone).wide()]).width(Len::Units(60.0)).height(Len::Units(46.0));
    let number = column(vec![number]).also(|n| (n.pad.left, n.pad.top) = (STOP_FOOT.0 + 6.0, 22.0));
    let n = press(i.id, stack(vec![own_picture(cloth, STOP.0, STOP.1), number])).plate(Plate::Page).chosen(chosen);
    let mut n = held(i, n.width(Len::Units(STOP.0)).height(Len::Units(STOP.1)));
    // what cannot be played is already in the mist
    n.off = i.locked;
    let more = if i.help.is_empty() { &i.note } else { &i.help };
    let says = if more.is_empty() { i.name.to_string() } else { format!("{}. {more}", i.name) };
    n.help(&says)
}

fn on_picture(l: &Items, pic: wusel_ui::draw::Pic, room: (f32, f32)) -> Node {
    // such pictures are four to three; all of it is there, some of it by
    // scrolling
    let high = room.0 * 0.75;
    let mut ground = pictured(pic, 1.0, 1.0).fill();
    if let Kind::Picture { fit, radius, .. } = &mut ground.kind {
        (*fit, *radius) = (Fit::Whole, 26.0);
    }
    let stops = l.items.iter().enumerate().map(|(n, i)| (i.place.unwrap_or((0.5, 0.5)), stop(i, n, l.chosen == Some(n))));
    let mut stops = places(l.id, stops.collect());
    if let Kind::Places(p) = &mut stops.kind {
        p.pin = (STOP_FOOT.0 / STOP.0, STOP_FOOT.1 / STOP.1);
    }
    scroll(l.id.at(0x5c7), stack(vec![ground, stops]).height(Len::Units(high))).fill()
}

fn on_road(l: &Items, room: (f32, f32)) -> Node {
    // about so high is the window
    let least = room.1 * 0.9;
    let (size, stops) = road(l.items.len(), (room.0, least));
    let at = |(x, y): (f32, f32)| (x / size.0, y / size.1);
    // the foot of the pole stands on the road
    let foot = |(x, y): (f32, f32)| (x - STOP.0 / 2.0 + STOP_FOOT.0, y - STOP.1 / 2.0 + STOP_FOOT.1);
    let mut dots: Vec<((f32, f32), Node)> = Vec::new();
    for w in 0..stops.len().saturating_sub(1) {
        let p = |n: isize| foot(stops[(w as isize + n).clamp(0, stops.len() as isize - 1) as usize]);
        let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
        let far = (c.0 - b.0).hypot(c.1 - b.1);
        let count = (far / 30.0) as usize;
        for k in 1..count {
            let q = curve(a, b, c, d, k as f32 / count as f32);
            dots.push((at(q), own_picture("dot", DOT, DOT)));
        }
    }
    let stops = l.items.iter().enumerate().map(|(n, i)| (at(stops[n]), stop(i, n, l.chosen == Some(n))));
    let still = |mut n: Node| {
        if let Kind::Places(p) = &mut n.kind {
            p.spread = false;
        }
        n
    };
    // the road lies under the flags, and both move together
    let land = stack(vec![still(places(l.id.at(0xd07), dots)), still(places(l.id, stops.collect()))]);
    if size.1 <= least {
        return land.fill();
    }
    scroll(l.id.at(0x5c7), land.height(Len::Units(size.1))).fill()
}

/// Through b and c, softly.
fn curve(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), t: f32) -> (f32, f32) {
    let one = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
    };
    (one(a.0, b.0, c.0, d.0), one(a.1, b.1, c.1, d.1))
}

/// Room for a stop, with a little land around it.
const CELL: (f32, f32) = (166.0, 150.0);

/// The middle of each stop: to and fro over the land, never in a straight
/// line. The land is higher than the window if it has to be.
fn road(n: usize, room: (f32, f32)) -> ((f32, f32), Vec<(f32, f32)>) {
    let fit = ((room.0 / CELL.0) as usize).max(2);
    // as few lines as possible: a road, not a chessboard
    let lines = n.div_ceil(fit).max(1);
    let each = n.div_ceil(lines).max(1);
    let size = (room.0, room.1.max(lines as f32 * CELL.1));
    let (dx, dy) = (size.0 / each as f32, size.1 / lines as f32);
    let stops = (0..n).map(|i| {
        let (line, k) = (i / each, i % each);
        let k = if line % 2 == 0 { k } else { each - 1 - k };
        let play = ((dy - CELL.1) / 2.0).max(0.0).min(110.0);
        let wave = (i as f32 * 1.9 + 0.7).sin() * play + (i as f32 * 0.83).cos() * play * 0.3;
        let y = (line as f32 + 0.5) * dy + wave.clamp(-play, play);
        ((k as f32 + 0.5) * dx, y)
    });
    (size, stops.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_stop_covers_another() {
        for n in 1..=60 {
            for room in [(1290.0, 760.0), (1160.0, 520.0), (900.0, 390.0)] {
                let (size, at) = road(n, room);
                assert!(size.0 >= room.0 && size.1 >= room.1);
                for (i, a) in at.iter().enumerate() {
                    assert!(a.0 >= STOP.0 / 2.0 && a.0 <= size.0 - STOP.0 / 2.0, "{n} {i} {a:?} {size:?}");
                    assert!(a.1 >= STOP.1 / 2.0 && a.1 <= size.1 - STOP.1 / 2.0, "{n} {i} {a:?} {size:?}");
                    for b in &at[i + 1..] {
                        assert!((a.0 - b.0).abs() >= STOP.0 || (a.1 - b.1).abs() >= STOP.1, "{n}: {a:?} {b:?}");
                    }
                }
            }
        }
    }
}
