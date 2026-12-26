// SPDX-License-Identifier: GPL-3.0-or-later

//! The campaigns of a game and the way through one of them, where there is room for all of it: what
//! belongs together at the left and large pictures beside it; the missions as stations of a way, and
//! below it what the one is about that somebody looks at.

use super::*;

/// How wide the column with the add-ons is.
const PACKS: f32 = 400.0;

/// The painted cards take over up to so many campaigns; more of them are a shelf.
const MANY: usize = 12;

/// The things at the foot of a page, and the corner that a frame has taken.
fn foot(mut left: Vec<Node>, act: Option<&Part>, room: &Room) -> Option<Node> {
    let taken = act.and_then(|p| if let Body::Own(f) = &p.body { Some(f(room)) } else { None });
    if taken.is_none() && left.is_empty() {
        return None;
    }
    left.push(space().height(Len::Fit).wide());
    left.extend(taken);
    Some(row(left).gap(16.0).align(Align::End, Align::Start))
}

/// How much of its width is free.
fn foot_w(act: Option<&Part>, room: &Room) -> f32 {
    let corner = act.map_or(0.0, |p| if let Body::Own(f) = &p.body && let Len::Units(w) = f(room).w { w } else { 0.0 });
    room.w - corner - 32.0
}

/// How high that is.
fn foot_h(act: Option<&Part>, room: &Room) -> f32 {
    let corner = act.map_or(0.0, |p| if let Body::Own(f) = &p.body && let Len::Units(h) = f(room).h { h } else { 0.0 });
    corner.max(room.finger).max(64.0)
}

fn small(l: &Items) -> impl Iterator<Item = Node> + '_ {
    l.items.iter().map(|i| button(i, true).width(Len::Fit).most(520.0, 0.0))
}

/// All campaigns, if there are few enough to show each as a picture.
pub(super) fn campaigns(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Option<Vec<Node>> {
    let Some(Body::Items(all)) = page.part("main") else { return None };
    if all.items.is_empty() || all.items.len() > MANY {
        return None;
    }
    let low = room.h < 820.0;
    parts.take("main");
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    let mut taken = if is_inside(page) { 0.0 } else { 110.0 };
    if let Some(p) = parts.take("game") {
        out.push(skin::part(&p.body, room));
        taken += 80.0;
    }
    let story = parts.take("story");
    let packs = parts.take("packs");
    let left = match (packs.map(|p| &p.body), story.map(|p| &p.body)) {
        (Some(Body::Pick(k)), _) => Some(column_of(k, page.id.at(6))),
        // nothing belongs to anything: what the one is about that somebody is at
        (_, Some(Body::Story { title, text, .. })) if !text.is_empty() => {
            Some(scroll(page.id.at(5), column(vec![head(title).lines(3), rich(text)])))
        }
        _ => None,
    };
    let act = parts.take("act");
    parts.take("help");
    let below = foot_h(act, room);
    let wide = room.w - left.as_ref().map_or(0.0, |_| PACKS + 24.0);
    let columns = match all.items.len() {
        1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    let lines = all.items.len().div_ceil(columns);
    // two lines of them are in sight, and one of a few is not larger than it has to be
    let high = ((room.h - taken - below - 32.0) / lines.min(2) as f32 - 16.0).clamp(220.0, if lines > 1 { 420.0 } else { 520.0 });
    // (a little less than there is: a bar may stand beside them, and they share what is left)
    let each = ((wide - 60.0) / columns as f32 - 18.0).min(900.0);
    let (items, chosen) = (all.items.clone(), all.chosen);
    let look = &theme.texts[Role::Label as usize];
    // (as large as they are meant to be, also in a game with wide letters)
    let letter = look.size * look.wide * 1.3;
    let mut cards = cards(all.id, items.len(), each, high, {
        let items = items.clone();
        move |n| card(&items[n], called(&items[n].name, each - 24.0, letter), chosen == Some(n), low)
    });
    cards.gap = Some(16.0);
    if let Kind::Rows(r) = &mut cards.kind {
        r.ids = items.iter().map(|i| i.id).collect();
        r.chosen = chosen;
    }
    let mut kids: Vec<Node> = left.map(|l| l.width(Len::Units(PACKS)).tall()).into_iter().collect();
    // (one alone does not take all of the page)
    kids.push(if items.len() == 1 { cards.width(Len::Units(each)).height(Len::Fill(1.0)) } else { cards.fill() });
    out.push(row(kids).gap(24.0).align(Align::Stretch, Align::Start).fill());
    // what is seldom needed, all in one line
    let mut under: Vec<Node> = Vec::new();
    for p in parts.0.drain(..) {
        match &p.body {
            Body::Items(l) => under.extend(small(l)),
            // (the words of the buttons beside it need some room, too)
            Body::Pick(k) => under.push(pick(k).width(Len::Units((460.0 + 2.0 * room.finger).min(foot_w(act, room) * 0.45))).own(Align::End)),
            _ => under.push(aside(p, room, true)),
        }
    }
    out.extend(foot(under, act, room));
    Some(out)
}

/// What the campaigns belong to, one below the other, each with how far one is.
fn column_of(k: &Pick, window: Id) -> Node {
    let make = |n: usize, name: &str| {
        let mut kids = vec![label(name).lines(2)];
        kids.extend(k.notes.get(n).filter(|t| !t.is_empty()).map(|t| note(t).lines(2)));
        column(kids).gap(0.0)
    };
    let all = skin::pick_items(k, make).into_iter().map(|n| n.plate(Plate::Button)).collect();
    scroll(window, column(all).gap(12.0))
}

/// Its name on a card with room for three lines. Of one that is too long, what is behind the colon:
/// what it belongs to is the same for several.
fn called(name: &str, wide: f32, letter: f32) -> &str {
    match name.rsplit_once(": ") {
        Some((_, own)) if lines_of(name, wide, letter).is_none_or(|n| n > 3) => own,
        _ => name,
    }
}

/// One campaign: what it looks like, its name, and how far one is.
fn card(i: &Item, name: &str, chosen: bool, low: bool) -> Node {
    let mut over = match i.pic {
        Some(p) => vec![picture(p, 1.0, 1.0).fill()],
        None => vec![space().fill()],
    };
    if !i.badge.is_empty() {
        over.push(row(vec![label(&i.badge).centered()]).plate(Plate::Bubble).anchor(0.0, 0.0));
    }
    match mark(i) {
        Some(Sign::Lock) => over.push(sign(Sign::Lock, 64.0).tone(Tone::Is([255; 4])).anchor(0.5, 0.5)),
        // all of it is won
        Some(Sign::Check) => over.push(sign(Sign::Laurel, if low { 72.0 } else { 100.0 }).tone(Tone::Is(GOLD)).anchor(1.0, 0.0)),
        Some(s) => over.push(row(vec![sign(s, 34.0)]).plate(Plate::Bubble).anchor(1.0, 0.0)),
        None => {}
    }
    let mut under = vec![note(&i.note).lines(1).wide()];
    under.extend(i.steps.filter(|s| s.1 > 1).map(|s| steps(s.0.into(), s.1.into()).own(Align::Center)));
    let kids = vec![stack(over).fill(), label(name).lines(3), row(under).gap(12.0)];
    held(i, press(i.id, column(kids).gap(4.0))).plate(Plate::Card).chosen(chosen).fill().help(if i.help.is_empty() { &i.note } else { &i.help })
}

/// Of the wreath around what is won.
const GOLD: wusel_ui::draw::Color = [246, 206, 92, 255];

/// The room of a station: that of the wreath, and how far every other one stands lower.
const STATION: f32 = 96.0;
const LOWER: f32 = 22.0;

/// Of a mission that nobody can play yet.
const CLOSED: wusel_ui::draw::Color = [104, 100, 92, 255];

/// How wide a letter is beside an `n`.
fn breadth(c: char) -> f32 {
    match c {
        'f' | 'i' | 'j' | 'l' | 'r' | 't' | 'I' | '.' | ',' | ':' | ';' | '!' | '(' | ')' | '\'' | '’' | '-' => 0.5,
        'm' | 'w' | 'M' | 'W' => 1.5,
        // (also the wide letters of Russian, and all of Chinese)
        'ж' | 'м' | 'ш' | 'щ' | 'ы' | 'ю' | 'ф' => 1.4,
        c if c as u32 > 0x2e80 => 1.7,
        c if c.is_uppercase() => 1.25,
        _ => 1.0,
    }
}

/// About how many lines a name takes in letters of this kind; `None`: a word of it is longer than
/// one.
fn lines_of(name: &str, wide: f32, letter: f32) -> Option<usize> {
    let (mut lines, mut at) = (1, 0.0);
    for word in name.split_whitespace() {
        let w: f32 = word.chars().map(breadth).sum::<f32>() * letter;
        // (Chinese goes on in the next line anywhere)
        if w > wide && !word.chars().any(|c| c as u32 > 0x2e80) {
            return None;
        }
        if at > 0.0 && at + letter * 0.5 + w > wide {
            (lines, at) = (lines + 1, 0.0);
        }
        at += letter * 0.5 + w;
        lines += (at / wide) as usize;
        at %= wide;
    }
    Some(lines)
}

/// The missions of a campaign as stations of a way. `room`: how much there is for them.
fn way(l: &Items, (w, h): (f32, f32), theme: &Theme) -> Node {
    let many = l.items.len().max(1);
    let note_look = &theme.texts[Role::Note as usize];
    let line = (note_look.size * note_look.line).ceil();
    // names only where all of them can be read at once; the one somebody is at stands below in full
    let w = w - 24.0;
    // (as small as letters may become; so many lines as there is room for)
    let letter = note_look.min.min(note_look.size) * note_look.wide;
    let lines_in = |rows: usize| ((h / rows as f32 - STATION - LOWER - 8.0) / line).min(4.0) as usize;
    let fit = (1..=many).take_while(|rows| lines_in(*rows) >= 2).find(|rows| {
        let each = w / many.div_ceil(*rows) as f32;
        each >= STATION + 8.0 && l.items.iter().all(|i| lines_of(&i.name, each - 6.0, letter).is_some_and(|n| n <= lines_in(*rows)))
    });
    let most = fit.map_or(2, lines_in);
    let named = fit.is_some();
    let each = many.div_ceil(fit.unwrap_or_else(|| many.div_ceil(((w / (STATION + 4.0)) as usize).max(3))));
    let won = theme.look(Plate::Level).fill;
    let make = |(n, i): (usize, &Item)| {
        let chosen = l.chosen == Some(n);
        let locked = i.locked || i.sign == Some(Sign::Lock);
        let mut over = Vec::new();
        if i.sign == Some(Sign::Check) {
            over.push(sign(Sign::Laurel, STATION).tone(Tone::Is(GOLD)).anchor(0.5, 0.5));
        }
        let color = match () {
            _ if chosen => theme.accent,
            _ if locked => CLOSED,
            _ => won,
        };
        let d = if chosen { 64.0 } else { 52.0 };
        let number = i.badge.parse().unwrap_or(n + 1);
        over.push(disc(color, number).width(Len::Units(d)).height(Len::Units(d)).anchor(0.5, 0.5));
        if locked {
            over.push(sign(Sign::Lock, 26.0).anchor(0.76, 0.86));
        }
        let station = stack(over).width(Len::Units(STATION)).height(Len::Units(STATION)).own(Align::Center);
        let gap = || space().height(Len::Units(LOWER));
        let mut kids = Vec::new();
        if n % 2 == 1 {
            kids.push(gap());
        }
        kids.push(station);
        if named {
            kids.push(note(&i.name).tone(if chosen { Tone::Accent } else { Tone::Ink }).lines(most as u16).centered());
        }
        if n % 2 == 0 {
            kids.push(gap());
        }
        let help = match (named, i.help.is_empty(), i.note.is_empty()) {
            (_, false, _) => i.help.to_string(),
            (true, _, _) => i.note.to_string(),
            (_, _, true) => i.name.to_string(),
            _ => format!("{} · {}", i.name, i.note),
        };
        held(i, press(i.id, column(kids).gap(0.0))).chosen(chosen).help(&help)
    };
    let all = l.items.iter().enumerate().map(make).collect();
    grid(60.0, each, all).gap(0.0).trail().id(l.id)
}

/// What the whole campaign is about: a few words, how far one is, and a painting beside them.
fn banner(about: &About, page: &Page, l: &Items, high: f32) -> Node {
    let done = l.items.iter().filter(|i| i.sign == Some(Sign::Check)).count();
    let mut words = Vec::new();
    if !about.text.is_empty() {
        words.push(scroll(page.id.at(7), rich(&about.text)));
    }
    let far = vec![steps(done, l.items.len()).own(Align::Center), note(&page.note).lines(1)];
    words.push(row(far).gap(14.0));
    let mut kids = vec![column(words).gap(8.0).align(Align::Stretch, Align::End).plate(Plate::Bubble).fill()];
    kids.extend(about.pic.map(|p| picture(p, high * 2.0, high)));
    row(kids).gap(0.0).wide().height(Len::Units(high))
}

/// Which way to play: its name over the choices, all of them in sight and so wide together.
fn levels(k: &Pick, wide: f32, theme: &Theme) -> Node {
    const GAP: f32 = 10.0;
    let look = &theme.texts[Role::Label as usize];
    let each = (wide + GAP) / k.names.len().max(1) as f32 - GAP - 2.0 * theme.look(Plate::Button).pad_x;
    let word = |name: &str| name.chars().map(breadth).sum::<f32>() * look.min * look.wide * 1.1;
    // (their signs are the first that go)
    let signs = k.names.len() <= 3 && k.names.iter().all(|n| word(n) + 30.0 + 8.0 <= each);
    let make = |n: usize, name: &str| {
        let marks = [Sign::Easy, Sign::Fair, Sign::Hard];
        let mut kids: Vec<Node> = marks.get(n).filter(|_| signs).map(|s| sign(*s, 30.0)).into_iter().collect();
        kids.push(label(name).lines(1).centered().wide());
        row(kids).gap(8.0)
    };
    let all = skin::pick_items(k, make).into_iter().map(|n| n.plate(Plate::Button).wide()).collect();
    column(vec![note(&k.name), row(all).gap(GAP)]).gap(4.0)
}

/// A campaign and its missions.
pub(super) fn campaign(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Option<Vec<Node>> {
    let (Some(Body::Items(l)), Some(about)) = (page.part("main"), &page.about) else { return None };
    if l.items.is_empty() {
        return None;
    }
    // two things to choose, one below the other, are the highest in the panel
    let choices = 2.0 * (40.0 + theme.target.max(room.finger)) + 16.0 + 2.0 * theme.look(Plate::Card).pad_y;
    let panel_h = (room.h * 0.3).clamp(210.0, 330.0).max(choices);
    let banner_h = (room.h * 0.22).clamp(110.0, 250.0);
    let below = foot_h(parts.0.iter().copied().find(|p| p.slot == "act"), room);
    let left = room.h - if is_inside(page) { 0.0 } else { 120.0 } - panel_h - banner_h - below - 64.0;
    if left < STATION + LOWER + 24.0 {
        return None;
    }
    parts.take("main");
    let mut out: Vec<Node> = if is_inside(page) { Vec::new() } else { vec![skin::heading(page, Vec::new())] };
    let act = parts.take("act");
    parts.take("help");
    out.push(banner(about, page, l, banner_h));
    let way = way(l, (room.w, left), theme);
    out.push(column(vec![scroll(page.id.at(8), way).height(Len::Fit).most(0.0, left)]).align(Align::Stretch, Align::Center).fill());

    // the one somebody looks at
    let mut panel = Vec::new();
    if let Some(Part { body: Body::Story { title, text, pic }, .. }) = parts.take("story") {
        let seen = l.items.iter().find(|i| i.name == *title);
        if let Some(p) = seen.and_then(|i| i.pic).or(*pic) {
            let h = panel_h - 2.0 * theme.look(Plate::Card).pad_y;
            panel.push(picture(p, h * if room.w < 1500.0 { 0.9 } else { 1.34 }, h));
        }
        let mut words = vec![head(title).lines(1)];
        let line = seen.map(|i| if i.note.is_empty() { i.badge.to_string() } else { format!("{} · {}", i.badge, i.note) });
        words.extend(line.map(|t| note(&t).lines(1)));
        words.push(scroll(page.id.at(5), rich(text)));
        panel.push(column(words).gap(2.0).fill());
    }
    let mut side: Vec<Node> = Vec::new();
    let side_w = (room.w * 0.36).clamp(550.0, 680.0);
    let mut under: Vec<Node> = Vec::new();
    for p in parts.0.drain(..) {
        match &p.body {
            Body::Pick(k) if p.slot == "difficulty" => side.insert(0, levels(k, side_w, theme)),
            Body::Pick(k) => side.push(pick(k)),
            Body::Items(l) => under.extend(small(l)),
            _ => under.push(aside(p, room, true)),
        }
    }
    if !side.is_empty() {
        panel.push(column(side).gap(12.0).width(Len::Units(side_w)));
    }
    out.push(row(panel).gap(20.0).align(Align::Stretch, Align::Start).plate(Plate::Card).height(Len::Units(panel_h)));
    // (the button itself where no frame has it)
    if let Some(Part { body: Body::Items(a), .. }) = act {
        under.push(space().height(Len::Fit).wide());
        under.extend(a.items.iter().map(|i| button(i, true).least(300.0, 0.0).width(Len::Fit)));
        out.push(row(under).gap(16.0));
    } else {
        out.extend(foot(under, act, room));
    }
    Some(out)
}

/// The shape of the land of a mission.
const LAND: f32 = 4.0 / 3.0;

/// Before a mission: its whole land as large as there is room for, and beside it (below it on a
/// screen held upright) what to do, what happened so far, and how to play it.
pub(super) fn briefing(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Option<Vec<Node>> {
    let Some(Body::Story { title, text, .. }) = page.part("story").map(|p| &p.body) else { return None };
    let Some(Body::Own(land)) = page.part("main").map(|p| &p.body) else { return None };
    let upright = room.w < 1.2 * room.h;
    let low = room.h < 640.0;
    let gap = if low { 12.0 } else { 24.0 };
    let act = parts.take("act");
    for slot in ["main", "story", "help"] {
        parts.take(slot);
    }
    let card = theme.look(Plate::Card);
    let (pad_x, pad_y) = if low || upright { (0.0, 0.0) } else { (2.0 * card.pad_x, 2.0 * card.pad_y) };
    let top = if is_inside(page) { 0.0 } else if low { 64.0 } else { 100.0 };
    // (as much as is left, or a good part of it where the words are below)
    let high = room.h - top - foot_h(act, room) - if low { 24.0 } else { 40.0 };
    let wide = match upright {
        true => (high * 0.45 * LAND).min(room.w),
        false => (high * LAND).min(room.w * if low { 0.46 } else { 0.58 }),
    };
    let land = land(room).width(Len::Units(wide)).height(Len::Units(wide / LAND));
    let side_w = if upright { room.w } else { room.w - wide - gap } - pad_x;
    let (mut small_ones, mut choices, mut under) = (Vec::new(), Vec::new(), Vec::new());
    for p in parts.0.drain(..) {
        match &p.body {
            Body::Pick(k) if p.slot == "difficulty" && side_w >= 440.0 => choices.insert(0, levels(k, side_w, theme)),
            Body::Pick(k) => choices.push(pick(k)),
            Body::Items(l) if p.slot == "more" => small_ones.extend(small(l)),
            Body::Items(l) => under.extend(small(l)),
            _ => under.push(aside(p, room, true)),
        }
    }
    let more = (!small_ones.is_empty()).then(|| turning(small_ones).gap(12.0));
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    out.push(if upright {
        let mut all = vec![land.own(Align::Center), head(title).lines(3), rich(text)];
        all.extend(more);
        all.append(&mut choices);
        scroll(page.id.at(5), column(all).gap(14.0)).fill()
    } else {
        let mut words = vec![rich(text)];
        if low {
            // every line counts: what can be chosen moves along with the words
            words.append(&mut choices);
        }
        let mut side = vec![head(title).lines(2), scroll(page.id.at(5), column(words).gap(14.0)).fill()];
        side.extend(more);
        side.append(&mut choices);
        let side = column(side).gap(if low { 6.0 } else { 14.0 });
        let side = if low { side } else { side.plate(Plate::Card) };
        // (never higher than the land, at least not by much)
        let side = side.wide().height(Len::Units(high.min((wide / LAND).max(high * 0.8) + pad_y)));
        row(vec![land, side]).gap(gap).align(Align::Center, Align::Start).fill()
    });
    if let Some(Part { body: Body::Items(a), .. }) = act {
        under.push(space().height(Len::Fit).wide());
        // (what begins the mission stands in the corner)
        under.extend(a.items.iter().skip(1).map(|i| button(i, true).width(Len::Fit)));
        let least = if upright { 200.0 } else { 300.0 };
        under.extend(a.items.first().map(|i| button(i, true).least(least, 0.0).width(Len::Fit)));
        out.push(row(under).gap(16.0));
    } else {
        out.extend(foot(under, act, room));
    }
    Some(out)
}

/// Maps to choose from: the list, and beside it all of the one that somebody looks at, as large as
/// there is room for.
pub(super) fn maps(page: &Page, parts: &mut Parts, room: &Room) -> Option<Vec<Node>> {
    let Some(Body::Story { title, text, pic: Some(pic) }) = page.part("story").map(|p| &p.body) else { return None };
    let list = parts.take("list")?;
    parts.take("story");
    parts.take("help");
    let act = parts.take("act");
    let right = parts.take("search").map(|p| skin::part(&p.body, room)).into_iter().collect();
    let mut out: Vec<Node> = heading(page, right).into_iter().collect();
    // what is shown in the list: all in one line above it
    let (mut top, mut under) = (Vec::new(), Vec::new());
    for p in parts.0.drain(..) {
        match &p.body {
            Body::Pick(k) if k.tabs => top.push(skin::part(&p.body, room)),
            // (its values say what it is about)
            Body::Pick(k) => top.push(pick(&Pick { name: "".into(), ..k.clone() }).width(Len::Units(330.0)).own(Align::Center)),
            Body::Options(_) if p.slot == "filter" => top.push(opens("filter", &p.body).width(Len::Units(330.0)).own(Align::Center)),
            Body::Items(l) => under.extend(small(l)),
            _ => under.push(aside(p, room, true)),
        }
    }
    let lines = if top.is_empty() { 0.0 } else { 70.0 } + if is_inside(page) { 0.0 } else { 100.0 };
    if !top.is_empty() {
        out.push(turning(top).gap(20.0));
    }
    let high = room.h - lines - foot_h(act, room) - 48.0;
    let side_w = (room.w * 0.42).min(high * 0.62 * 1.5);
    let words = column(vec![head(title).lines(2), rich(text)]);
    let side = vec![whole(*pic, side_w, side_w / 1.5), scroll(page.id.at(5), words).fill()];
    let list = centre(list, page, room).wide().tall();
    out.push(row(vec![list, column(side).gap(14.0).width(Len::Units(side_w)).tall()]).gap(28.0).align(Align::Stretch, Align::Start).fill());
    match act {
        Some(Part { body: Body::Items(a), .. }) => {
            // (at the left where the list goes to, at the right what is done with the one)
            under.push(space().height(Len::Fit).wide());
            under.extend(a.items.iter().skip(1).map(|i| button(i, true).width(Len::Fit)));
            under.extend(a.items.first().map(|i| button(i, true).least(300.0, 0.0).width(Len::Fit)));
            out.push(row(under).gap(16.0));
        }
        _ => out.extend(foot(under, act, room)),
    }
    Some(out)
}
