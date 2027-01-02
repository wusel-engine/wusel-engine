// SPDX-License-Identifier: GPL-3.0-or-later

//! Every page without an arrangement of its own, whatever it is about.
//!
//! The rules, by body and slot:
//!
//! * parts of the page (`tabs`) are words below its name;
//! * a search or a preset stands at the right of the name;
//! * the largest thing gets the most room; next to it, if there is room for
//!   both, what the page says about it and what can be done. A table that
//!   needs the whole width gets it, and these stand below;
//! * lines that make a list shorter are a button beside it if there is a
//!   story to read as well, or stand over the list if they are few;
//! * the first `Rank::Main` item is the large flag, others that are not
//!   `Normal` are pegs, those of `more` are words at the foot;
//! * what does not fit is behind a button (see `behind`), and people who
//!   talk are the first to go there.

use super::*;

/// What a page has, by where it goes.
#[derive(Default)]
struct Sorted<'a> {
    /// Parts of the page, and what changes the list below.
    tabs: Vec<&'a Part>,
    /// At the right of the name.
    head: Vec<&'a Part>,
    centre: Vec<&'a Part>,
    side: Vec<&'a Part>,
    /// What makes the list shorter.
    filter: Vec<&'a Part>,
    /// Large ways to go from here.
    ways: Vec<&'a Item>,
    /// What can be done, and the slot it is from.
    act: Vec<(&'static str, &'a Item)>,
    /// And the part they are from.
    more: Vec<&'a Part>,
    help: Option<u16>,
}

fn sort(page: &Page) -> Sorted<'_> {
    let mut s = Sorted::default();
    // lines that fill, below everything else
    let mut bars = Vec::new();
    for p in &page.parts {
        match (&p.body, p.slot) {
            (Body::Pick(k), _) if k.tabs || ["game", "device", "level"].contains(&p.slot) => s.tabs.push(p),
            (Body::Search { .. }, "say") => s.side.push(p),
            (Body::Pick(_) | Body::Search { .. }, _) => s.head.push(p),
            (Body::Explain(n), _) => s.help = Some(*n),
            (Body::Story { .. }, _) | (Body::Own(_), "story") => s.side.push(p),
            (Body::Options(_), "filter" | "rules" | "tribe") => s.filter.push(p),
            (Body::Items(l), "list") if !l.items.iter().any(|i| i.rank == Rank::Main) => s.centre.push(p),
            (Body::Items(l), "account" | "map") if l.items.len() == 1 => s.head.push(p),
            (Body::Items(_), "more") => s.more.push(p),
            (Body::Items(l), "bar") if l.items.iter().any(|i| i.progress.is_some()) => bars.push(p),
            (Body::Items(l), "main") if l.items.len() > 1 && l.items.iter().all(|i| i.rank == Rank::Main) => s.ways.extend(l.items.iter()),
            // (what can be done is no list, whatever its buttons weigh)
            (Body::Items(l), slot) if !l.items.is_empty() && (slot == "act" || l.items.iter().all(|i| i.rank != Rank::Normal)) => {
                s.act.extend(l.items.iter().map(|i| (p.slot, i)));
            }
            _ => s.centre.push(p),
        }
    }
    // nothing but a story: that is what the page is about
    if s.centre.is_empty() && s.ways.is_empty() {
        s.centre.append(&mut s.filter);
    }
    if s.centre.is_empty() && s.ways.is_empty() {
        s.centre.extend(s.side.iter().take(1));
        s.side = s.side.split_off(s.side.len().min(1));
    }
    s.centre.append(&mut bars);
    s
}

/// How wide a page gets: on a large window there is more on it, and still something of the land.
fn broadest(room: &Room) -> f32 {
    (room.w - 240.0).clamp(1680.0, 2700.0)
}

pub fn general(page: &Page, room: &Room) -> Node {
    let mut s = sort(page);
    let mut hidden: Vec<&Part> = Vec::new();
    let across = room.w.min(broadest(room));
    // a table that is as wide as the page leaves no room beside it
    let broad = |p: &&Part| matches!(&p.body, Body::People(t) if broad(t) > across - 650.0);
    let beside = room.w >= 1320.0 && !s.centre.iter().any(|p| broad(&p));
    let low = room.h < 820.0;
    // a list and what is chosen in it: one of them is enough on a small screen
    let mut away = None;
    if !beside {
        s.side.retain(|p| !p.opens_itself());
        hidden.append(&mut s.side);
        if s.centre.len() > 1
            && let Some(n) = s.centre.iter().position(|p| p.slot == "list")
        {
            away = Some(s.centre.remove(n));
        }
    }
    // (nothing stands beside a list here, so nothing has to keep its place: what cannot be done goes;
    // and on a low screen it would push what can be done behind a button)
    if (!beside || low) && page.is_steady() {
        s.act.retain(|(_, i)| !i.locked || i.rank == Rank::Main || !i.help.is_empty());
    }
    // more than a few words need a row of their own, which has to be left by a table
    let words: usize = s.more.iter().map(|p| items(p).len()).sum();
    let table = s.centre.iter().any(|p| matches!(p.body, Body::People(_)));
    if low || words > 3 && table && room.h < 1040.0 {
        hidden.append(&mut s.more);
    }
    // with the largest letters a table and what can be done fill the page (these
    // get a button of their own, which there is only if nothing else is hidden)
    if table && room.h < 600.0 && hidden.is_empty() {
        hidden.append(&mut s.tabs);
    }
    // to talk one needs room for more than what can be done
    let line = room.finger.max(64.0) + 12.0;
    let tabs = s.tabs.iter().chain(&s.filter).map(|p| length(&p.body)).sum::<f32>();
    let tabs = if tabs > across - 90.0 { s.tabs.len() + s.filter.len() } else { 1 };
    let acts = s.act.iter().filter(|(_, i)| i.rank != Rank::Main).count();
    if page.part("say").is_some() && room.h < 560.0 + (tabs + acts + 4) as f32 * line {
        hidden.append(&mut s.side);
    }
    // a few lines may stand over their list, others are behind a button
    let short = |p: &&Part| matches!(&p.body, Body::Options(o) if o.len() <= 2);
    let listed = s.centre.iter().any(|p| p.slot == "list");
    let mut over: Vec<&Part> = Vec::new();
    // (more than two of them only where the list below still has room)
    let above: usize = s.filter.iter().map(|p| if let Body::Options(o) = &p.body { o.len() } else { 0 }).sum();
    if beside && !low && listed && s.side.is_empty() && s.filter.iter().all(short) && (above <= 2 || room.h > 1040.0) {
        over.append(&mut s.filter);
    }

    // the head: the name, and at its right what there is room for
    let wide = beside && !low;
    // (with the largest letters every line above a table counts)
    let names = heading(page, if wide { across } else { across - 260.0 }, table && room.h < 600.0);
    let (mut inside, mut below, mut right) = (Vec::new(), Vec::new(), Vec::new());
    let name = about(&page.title, 68.0).max(about(&page.note, 25.0).min(across * 0.6));
    // (the button for the list says what is chosen in it)
    let list = |p: &&Part| if let Body::Items(l) = &p.body { l.chosen.and_then(|c| l.items.get(c)).map_or(0.0, |i| about(&i.name, 28.0) + 80.0) } else { 0.0 };
    let mut free = across - name - away.as_ref().map_or(0.0, list) - if wide { 420.0 } else { 300.0 };
    for p in &s.head {
        free -= length(&p.body);
        if free > 0.0 {
            right.push(small(p, room));
        } else if wide && (room.h > 1040.0 || s.side.is_empty()) {
            // on the map there is only one line of mist, the rest is on the bank
            below.push(small(p, room));
        } else {
            hidden.push(p);
        }
    }
    let spare = free;
    if let Some(p) = away {
        right.push(away_button(p));
    }
    // parts of the page, then what changes the list below
    let mut tabs: Vec<Node> = Vec::new();
    let mut free = across - 90.0;
    let mut turned = false;
    for p in s.tabs.iter().chain(&s.filter) {
        free -= length(&p.body);
        if low && free < 0.0 && !tabs.is_empty() {
            hidden.push(p);
            continue;
        }
        match &p.body {
            Body::Options(o) => tabs.push(rules_button(p.slot, o)),
            // "next tab" turns the first of them, so only that one says so
            Body::Pick(k) => {
                tabs.push(wusel_ui::skin::pick(&Pick { tabs: k.tabs && !turned, ..k.clone() }));
                turned |= k.tabs;
            }
            b => tabs.push(wusel_ui::skin::part(b, room)),
        }
    }
    let mut lines: Vec<Node> = over.iter().flat_map(|p| if let Body::Options(o) = &p.body { &o[..] } else { &[] }).map(entry).collect();
    // in a low window the first of two lines over a list stands beside the tabs: the list needs the room
    let first = over.iter().find_map(|p| if let Body::Options(o) = &p.body { o.first() } else { None });
    if room.h < 1040.0 && lines.len() == 2 && tabs.len() == 1 && first.is_some_and(|e| about(&e.name, 28.0) + 480.0 < free) {
        tabs.push(lines.remove(0));
    }
    let (rows, tabbed) = (tabs.len(), !tabs.is_empty());
    let kept = s.act.len();
    let mut top = Vec::new();
    // one thing that leads on says where to, instead of a button that hides it
    let on = match &hidden[..] {
        [p] if p.slot == "more" => items(p).first().filter(|i| items(p).len() == 1 && about(&i.name, 28.0) + 20.0 < spare),
        _ => None,
    };
    right.extend(on.map(word).or_else(|| rest(&hidden)));
    if wide {
        // the name on the map, the rest on the bank
        top.push(patch(names.gap(10.0)));
        if !right.is_empty() {
            top.push(patch(row(right).gap(22.0)));
        }
    } else if right.is_empty() {
        inside.push(names);
    } else {
        inside.push(row(vec![names.wide(), row(right).gap(14.0)]).gap(20.0));
    }
    let lines_above = below.len() + if free < 0.0 && rows > 1 { rows } else { tabbed as usize };
    if below.len() > 1 {
        // (beside each other where there is room)
        below = vec![turning(below).gap(30.0)];
    }
    inside.append(&mut below);
    if tabbed {
        inside.push(turning(tabs).gap(30.0));
    }

    // the middle, and how wide a list will be there
    // (numbers of versions are short, what they brought is long)
    let aside = ((across - 120.0) / if &*page.kind == "news" { 1.6 } else { 2.75 }).max(470.0);
    let several = s.centre.iter().filter(|p| fills(p)).count();
    let list = across - 170.0 - if beside && !s.side.is_empty() { aside + 40.0 } else { 0.0 };
    let list = if beside && several == 2 { list / 2.7 } else { list };
    let mut parts: Vec<Node> = Vec::new();
    if !s.ways.is_empty() {
        // in two rows they are no larger than other things, if the list below
        // would have no room
        let widest = s.ways.iter().map(|i| about(&i.name, 38.0) + 80.0).fold(200.0, f32::max);
        let small = room.h < 640.0 && widest * s.ways.len().min(3) as f32 > across - 60.0;
        let each = s.ways.iter().map(|i| about(&i.name, 28.0) + 136.0).fold(200.0, f32::max);
        parts.push(if small && each * s.ways.len().min(3) as f32 > across - 70.0 {
            // with the largest letters they are in one line only without their signs
            let one = |i: &&Item| peg(&Item { sign: None, ..(*i).clone() }).also(|n| n.pad.right = -14.0);
            turning(s.ways.iter().map(one).collect()).gap(0.0)
        } else if small {
            grid(200.0, 3, s.ways.iter().map(|i| peg(i)).collect()).gap(6.0)
        } else {
            grid(if low { 200.0 } else { 300.0 }, 3, s.ways.iter().map(|i| way(i)).collect())
        });
    }
    let (mut flat, mut large, mut begun) = (Vec::new(), Vec::new(), page.first != Id::NONE);
    for p in &s.centre {
        let mut n = body(page, p, (room, list), s.side.is_empty() && several < 2);
        // here one begins, and not at a search
        if !begun {
            begin(&mut n);
            begun = true;
        }
        if p.slot == "list" && !lines.is_empty() {
            let mut kids = std::mem::take(&mut lines);
            kids.push(n.fill());
            n = column(kids).gap(8.0);
        }
        if fills(p) { large.push((p.slot, n)) } else { flat.push(n) }
    }
    if large.len() == 2 && beside {
        // what is chosen from stands on the left
        large.sort_by_key(|(slot, _)| *slot != "list");
        let made = large.into_iter().map(|(slot, n)| n.width(Len::Fill(if slot == "list" { 1.0 } else { 1.7 })).tall());
        parts.push(row(made.collect()).gap(30.0).fill());
    } else {
        parts.extend(large.into_iter().map(|(_, n)| n.fill()));
    }
    // how far something is, as wide as the story above it
    let story = s.centre.first().is_some_and(|p| matches!(p.body, Body::Story { .. }));
    let under = |n: Node| if story { column(vec![n.wide().most(1100.0, 0.0)]).align(Align::Center, Align::Start) } else { n };
    parts.extend(flat.into_iter().map(under));
    let mut middle = column(parts).fill();

    // what can be done: one flag is enough, the others are pegs
    let main = s.act.iter().position(|(_, i)| i.rank == Rank::Main).map(|n| s.act.remove(n).1);
    let longest = s.act.iter().map(|(_, i)| about(&i.name, 28.0) + if mark(i).is_some() { 136.0 } else { 96.0 }).fold(150.0, f32::max);
    let finger = room.finger.max(64.0) + 8.0;
    let mut acts: Vec<Node> = Vec::new();
    let mut help = s.help.filter(|_| !low);
    if beside && !s.side.is_empty() {
        let mut side: Vec<Node> = s.side.iter().map(|p| beside_it(page, p, (room, aside))).collect();
        let columns = if aside > longest * 2.0 + 6.0 { 2 } else { 1 };
        // the story keeps a few lines
        let words = s.more.iter().map(|p| items(p).len()).sum::<usize>();
        let taken = if wide { 266.0 } else { 160.0 }
            + (lines_above + usize::from(words > 3) + usize::from(!low)) as f32 * (finger + 6.0)
            + if main.is_some() { finger.max(100.0) + 36.0 } else { 0.0 };
        // (one that keeps its place needs room for its picture and its name, too)
        let story = if page.is_steady() && stands_still(room) { 130.0 + 88.0 + 20.0 + if page.is_pictured() { story_high(room.h) + 10.0 } else { 0.0 } } else { 2.0 * finger };
        let left = room.h - taken - story - 12.0;
        // (no wider than their place: a long name takes two lines)
        let pegs = pegs(&s.act, columns * ((left / finger).max(1.0) as usize), narrow_peg);
        if !pegs.is_empty() {
            side.push(grid(longest.min(aside), columns, pegs).gap(6.0));
        }
        side.extend(main.map(|i| flag(i, aside)));
        middle = row(vec![middle, column(side).width(Len::Units(aside)).tall()]).gap(40.0).fill();
    } else {
        let flagged = main.map_or(0.0, |i| (about(&i.name, 38.0) + 170.0).max(400.0));
        let long = main.is_some_and(|i| note_is_long(i, flagged));
        let mut free = across - 90.0 - flagged;
        // in one row with what can be done: what is in the way, or else what
        // the line means where somebody is
        if let Some(i) = main.filter(|_| long && beside) {
            acts.push(note(&i.note).lines(3).wide());
            free -= 420.0;
        } else if let Some(n) = help.filter(|_| beside && kept > 0) {
            acts.push(explain(n.min(2)).wide());
            free -= 360.0;
            help = None;
        }
        match &s.act[..] {
            [(_, one)] if free < longest + 60.0 => acts.push(narrow_peg(one)),
            all => acts.extend(pegs(all, (free / (longest + 16.0)).max(1.0) as usize, peg)),
        }
        if let Some(i) = main {
            let n = if long && beside {
                flag(&Item { note: "".into(), ..i.clone() }, flagged)
            } else if long && room.h < 640.0 {
                flag(&brief(i), flagged)
            } else {
                flag(i, flagged)
            };
            acts.push(n.least(300.0, 0.0));
        }
    }
    inside.push(middle);

    // the foot
    if !acts.is_empty() {
        inside.push(row(acts).gap(16.0).align(if beside { Align::Center } else { Align::End }, Align::End));
    }
    let words: Vec<Node> = s.more.iter().flat_map(|p| items(p)).map(word).collect();
    let mut foot: Vec<Node> = Vec::new();
    let long: f32 = s.more.iter().map(|p| length(&p.body)).sum();
    match words.len() {
        0 => {}
        1..=3 if low || long < across - 560.0 => foot.push(row(words).gap(6.0)),
        n => inside.push(grid(190.0, n.min(6), words).gap(4.0)),
    }
    if !low {
        foot.push(help.map_or_else(|| space().height(Len::Fit), |n| explain(n.min(2)).wide()));
        foot.extend(hints(page));
    }
    if !foot.is_empty() {
        inside.push(row(foot).gap(32.0));
    }
    let mist = bank(column(inside).gap(12.0)).fill();
    if !wide {
        // the mist is not the page itself: if all of it has to move, it stays
        // under the words
        return column(vec![mist.pad(-12.0, -14.0)]).fill();
    }
    let top = turning(top).align(Align::Center, Align::Between).gap(60.0);
    let side = ((room.w - broadest(room)) / 2.0).max(0.0);
    let all = vec![column(vec![top]).pad(side, 0.0), column(vec![mist]).pad(side, 0.0).fill()];
    column(all).gap(ABOVE).pad(24.0, 0.0).fill().also(|n| n.pad.top = 18.0)
}

/// About how wide a table has to be at least.
fn broad(t: &People) -> f32 {
    let of = |n: usize, c: &Column| {
        let cells = t.rows.iter().filter_map(|r| r.cells.get(n)).map(cell).fold(about(&c.title, 25.0), f32::max);
        if c.drop > 0 { 0.0 } else { cells.max(c.least) + 16.0 }
    };
    t.columns.iter().enumerate().map(|(n, c)| of(n, c)).sum()
}

/// So many of the smaller things that can be done here; the last place is a
/// button for the rest.
fn pegs(some: &[(&str, &Item)], most: usize, one: fn(&Item) -> Node) -> Vec<Node> {
    if some.len() <= most {
        return some.iter().map(|(_, i)| one(i)).collect();
    }
    let (seen, others) = some.split_at(most - 1);
    let mut out: Vec<Node> = seen.iter().map(|(_, i)| one(i)).collect();
    let names: Vec<&str> = others.iter().map(|(_, i)| &*i.name).collect();
    // one part of the page, or whatever there is
    let slot = if others.iter().all(|(s, _)| *s == others[0].0) { others[0].0 } else { "*" };
    out.push(press(behind(slot), row(vec![label("…").wide()])).plate(Plate::Button).help(&names.join(", ")));
    out
}

/// Something is looked for with that, in a list or among the rules of a match.
fn searches(of: Id) -> bool {
    of == id("search") || of == id("find-rule")
}

/// How wide a field in the head of a page is: the one to search in as wide as what is said in it.
fn field_w(of: Id, hint: &str, room: &Room) -> f32 {
    let (least, most) = if room.w < 1100.0 { (260.0, 380.0) } else { (340.0, 480.0) };
    if searches(of) { (about(hint, 28.0) + 200.0).clamp(least, most) } else { least }
}

/// About how wide it is in the head of a page.
pub(super) fn length(b: &Body) -> f32 {
    match b {
        // tabs have the pictures of two buttons beside them
        Body::Pick(k) => k.names.iter().map(|n| about(n, 28.0) + 44.0).sum::<f32>() + about(&k.name, 28.0) + if k.tabs { 150.0 } else { 60.0 },
        Body::Search { id: of, hint, .. } if searches(*of) => (about(hint, 28.0) + 190.0).clamp(330.0, 470.0),
        Body::Search { .. } => 330.0,
        Body::Items(l) => {
            let words = |i: &Item| about(&i.name, 28.0).max(Some(about(&i.note, 25.0)).filter(|w| *w <= 400.0).unwrap_or(0.0));
            l.items.iter().map(|i| words(i) + 90.0).sum()
        }
        Body::Options(o) => o.iter().take(3).map(|e| about(&e.name, 28.0) + 16.0).sum::<f32>() + 130.0,
        _ => 0.0,
    }
}

/// The focus of whoever comes to the page.
fn begin(n: &mut Node) {
    if n.heads.is_some() {
        return;
    }
    let can = n.press || n.holds || matches!(n.kind, Kind::Rows(_));
    if can {
        n.first = true;
    } else if let Some(k) = n.kids.iter_mut().find(|k| !matches!(k.kind, Kind::Text(_)) && k.heads.is_none()) {
        begin(k);
    }
}

/// A large way to go: a peg with a name in it.
pub(super) fn way(i: &Item) -> Node {
    let mut names = vec![head(&i.name)];
    if !i.note.is_empty() {
        names.push(note(&i.note));
    }
    held(i, press(i.id, row(vec![column(names).gap(0.0).wide()])).plate(Plate::Button).least(0.0, 84.0))
}

fn items(p: &Part) -> &[Item] {
    match &p.body {
        Body::Items(l) => &l.items,
        _ => &[],
    }
}

/// It takes all the room it gets.
fn fills(p: &Part) -> bool {
    match &p.body {
        Body::Items(_) => p.slot != "bar",
        Body::Pick(_) | Body::Search { .. } | Body::Explain(_) => false,
        _ => true,
    }
}

/// At the right of the name.
fn small(p: &Part, room: &Room) -> Node {
    match &p.body {
        Body::Search { id, text, hint } => {
            let n = field(text, hint, 40).id(*id).width(Len::Units(field_w(*id, hint, room)));
            if p.slot == "search" { n.key(Action::Search) } else { n }
        }
        Body::Pick(k) => wusel_ui::skin::pick(k),
        // what is said about it stands there only if it is short
        _ => row(items(p).iter().map(|i| if about(&i.note, 25.0) > 400.0 { word(&brief(i)) } else { word(i) }).collect()),
    }
}

/// A list behind a button that says what is chosen in it.
fn away_button(p: &Part) -> Node {
    let Body::Items(l) = &p.body else { return behind_button(p.slot, &[p]) };
    let Some(i) = l.chosen.and_then(|c| l.items.get(c)) else { return behind_button(p.slot, &[p]) };
    press(behind(p.slot), row(vec![label(&i.name), sign(Sign::Down, 24.0)]).gap(10.0)).plate(Plate::Quiet).help(&i.help)
}

/// What the page is about, about so `wide`. `alone`: nothing else tells what
/// is chosen.
fn body(page: &Page, p: &Part, (room, wide): (&Room, f32), alone: bool) -> Node {
    let key = page.id.at(id(p.slot).0 as usize & 0xffff);
    match &p.body {
        Body::Items(l) if p.slot == "bar" => column(l.items.iter().map(filling).collect()),
        Body::Items(l) => lines(l, wide, room),
        Body::Options(o) => options_wide(key, o, room),
        Body::People(t) => table(t),
        Body::Story { title, text, pic } => story(key, title, text, *pic, page, (alone, room)),
        // (without the name of the page and the row with what can be done)
        Body::Own(f) if page.is_broad() => f(&Room { w: wide, h: room.h - if room.h < 820.0 { 200.0 } else { 330.0 }, ..*room }),
        Body::Own(f) => f(room),
        b => wusel_ui::skin::part(b, room),
    }
}

/// How far something is.
fn filling(i: &Item) -> Node {
    let mut kids = vec![label(&i.name).wide()];
    if !i.note.is_empty() {
        kids.push(note(&i.note));
    }
    let bar = progress(i.progress.unwrap_or(0.0)).height(Len::Units(20.0));
    column(vec![row(kids), bar]).gap(6.0).pad(0.0, 8.0).id(i.id)
}

/// Whether the picture and the name stay where they are, and only the words below move: that needs a
/// large window. (A small square one is as high in units, but its lines are short and take more rows.)
fn stands_still(room: &Room) -> bool {
    room.h >= 1060.0 && room.w >= 1600.0
}

/// How high the picture beside a list is.
fn story_high(high: f32) -> f32 {
    (high * 0.32 - 145.0).clamp(90.0, 200.0)
}

/// Beside a list: whoever goes from one to the next finds everything where it was, and only what
/// there is to read moves.
fn steady_story(key: Id, (name, text, pic): (&str, &str, Option<wusel_ui::draw::Pic>), page: &Page, room: &Room) -> Node {
    let of_map = ["maps", "library", "plans"].contains(&&*page.kind);
    let most = story_high(room.h);
    let mut kids = Vec::new();
    match pic {
        Some(p) => kids.push(pictured(p, 1.0, most).fitted(if of_map { Fit::Land } else { Fit::Cover }).wide()),
        None if page.is_pictured() => kids.push(space().height(Len::Units(most))),
        None => {}
    }
    if !name.is_empty() {
        kids.push(head(name).lines(2).steady());
    }
    let own = key.at(id(name).0 as usize);
    if !stands_still(room) {
        kids.push(rich(text));
        return scroll(own, column(kids).gap(10.0));
    }
    kids.push(scroll(own, rich(text)));
    column(kids).gap(10.0).fill()
}

/// Picture and words. In the middle of a page a line is not too long.
fn story(key: Id, name: &str, text: &str, pic: Option<wusel_ui::draw::Pic>, page: &Page, (alone, room): (bool, &Room)) -> Node {
    if !alone && page.is_steady() {
        return steady_story(key, (name, text, pic), page, room);
    }
    // nothing here to look at: he can as well take a nap
    // (with the largest letters the words need his place)
    let (few, low) = (alone && pic.is_none() && text.len() < 400 && &*page.kind != "news", room.h < 600.0);
    let empty = few && !low;
    let middle = |n: Node| if few { n.centered() } else { n };
    let mut kids = Vec::new();
    if let Some(p) = pic {
        // beside a list its name has to be seen as well
        let most = if alone { 400.0 } else { story_high(room.h) };
        let mut n = pictured(p, 1.0, most).wide();
        // (of the map that somebody is making nothing is missing)
        if let (Kind::Picture { fit, .. }, Some(Body::Options(_))) = (&mut n.kind, page.part("main")) {
            *fit = Fit::Whole;
        }
        kids.push(n);
    } else if empty {
        kids.push(own_picture("asleep", 210.0, 150.0).own(Align::Center));
    }
    // the name of the page needs not be said twice
    if name != &*page.title && !name.is_empty() {
        kids.push(middle(head(name).lines(2)));
    }
    kids.push(middle(rich(text)));
    let all = scroll(key, column(kids).gap(10.0));
    if !alone {
        return all;
    }
    let all = if low { all.least(0.0, 80.0) } else { all };
    column(vec![all.most(1100.0, 0.0)]).align(Align::Center, Align::Start).fill()
}

fn beside_it(page: &Page, p: &Part, room: (&Room, f32)) -> Node {
    match &p.body {
        Body::Search { id, text, hint } => field(text, hint, 120).id(*id).wide(),
        Body::Own(f) => f(&Room { w: room.1, ..*room.0 }).fill(),
        _ => body(page, p, room, false),
    }
}

/// Small changes in the middle of a chain.
pub(super) trait Also: Sized {
    fn also(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}

impl Also for Node {}
