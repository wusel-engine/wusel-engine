// SPDX-License-Identifier: GPL-3.0-or-later

//! The campaigns of a game and the way through one of them, where there is room for all of it: what
//! belongs together at the left and large pictures beside it; the missions as stations of a way, and
//! below it what the one is about that somebody looks at.

use super::*;

/// How wide the column with the add-ons is.
const PACKS: f32 = 400.0;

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

/// All campaigns, each as a picture.
pub(super) fn campaigns(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Option<Vec<Node>> {
    let Some(Body::Items(all)) = page.part("main") else { return None };
    if all.items.is_empty() {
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
    // (how far one is stands there as a number, too: a narrow card has no room for both)
    let notes = &theme.texts[Role::Note as usize];
    let told = |i: &Item| i.note.chars().map(breadth).sum::<f32>() * notes.size * notes.wide;
    let drawn = all.items.iter().map(told).fold(0.0, f32::max) + 120.0 <= each;
    let mut cards = cards(all.id, items.len(), each, high, {
        let items = items.clone();
        move |n| card(&items[n], called(&items[n].name, each - 24.0, letter), chosen == Some(n), low, drawn)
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
            // (one of two is a button for each, as in the menu Settlers IV had)
            Body::Pick(k) if k.names.len() == 2 && !k.name.is_empty() => {
                let few = Value::Few { names: k.names.clone(), at: k.at };
                under.push(skin::entry(&Entry::new(k.id, &k.name, "", few)).width(Len::Units((460.0 + 2.0 * room.finger).min(foot_w(act, room) * 0.45))));
            }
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

/// One campaign: what it looks like, its name, and how far one is. `drawn`: that not only as a
/// number.
fn card(i: &Item, name: &str, chosen: bool, low: bool, drawn: bool) -> Node {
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
    under.extend(i.steps.filter(|s| drawn && s.1 > 1).map(|s| steps(s.0.into(), s.1.into()).own(Align::Center)));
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

/// Between the paragraphs of a text, in units.
const APART: f32 = 12.0;

/// How much larger than others the letters of a story may be. (A little smaller is better than to
/// have the end of it out of sight.)
const LARGER: [f32; 8] = [1.3, 1.24, 1.18, 1.12, 1.06, 1.0, 0.95, 0.9];

fn paragraphs(text: &str) -> Vec<&str> {
    text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// The tips at the end of what a mission says, if they are there: a paragraph with its own heading
/// that does not stand first.
fn tips_of(text: &str) -> (Vec<&str>, Option<&str>) {
    let mut all = paragraphs(text);
    let tips = if all.len() > 1 { all.pop_if(|p| p.starts_with('*')) } else { None };
    (all, tips)
}

/// About how high these paragraphs are in letters so many times as large as usual.
fn tall_as(all: &[&str], wide: f32, times: f32, theme: &Theme) -> f32 {
    let look = &theme.texts[Role::Body as usize];
    let size = (look.size * times).round();
    // (in long texts letters take a little less than a name may need)
    let lines: usize = all.iter().flat_map(|p| p.split('\n')).map(|l| lines_of(l, wide, size * look.wide * 0.87).unwrap_or(2)).sum();
    lines as f32 * (size * look.line).ceil() + APART * all.len().saturating_sub(1) as f32
}

/// What somebody reads at leisure, in letters as large as there is room for: nothing of it has to be
/// moved if that can be helped.
fn tale(all: &[&str], (wide, high): (f32, f32), theme: &Theme) -> Node {
    let times = LARGER.into_iter().find(|t| tall_as(all, wide, *t, theme) <= high).unwrap_or(1.0);
    column(all.iter().map(|p| rich(p).times(times)).collect()).gap(APART)
}

/// What a way leaves free at its two ends together.
const EDGES: f32 = 24.0;

/// So many lines of a name have room below a station when the way has `rows` rows and is `h` high.
fn lines_under(rows: usize, h: f32, line: f32) -> usize {
    ((h / rows as f32 - STATION - LOWER - 8.0) / line).min(4.0) as usize
}

/// In how many rows the stations of a way can have their names, all of them to be read in full;
/// `None`: in no way.
fn rows_with_names(l: &Items, (w, h): (f32, f32), theme: &Theme) -> Option<usize> {
    let many = l.items.len().max(1);
    let look = &theme.texts[Role::Note as usize];
    let line = (look.size * look.line).ceil();
    // (as small as letters may become; so many lines as there is room for)
    let letter = look.min.min(look.size) * look.wide;
    let most = |rows: usize| lines_under(rows, h, line);
    (1..=many).take_while(|rows| most(*rows) >= 1).find(|rows| {
        let each = (w - EDGES) / many.div_ceil(*rows) as f32;
        each >= STATION + 8.0 && l.items.iter().all(|i| lines_of(topic(i), each - 6.0, letter).is_some_and(|n| n <= most(*rows)))
    })
}

/// The missions of a campaign as stations of a way, and about how high that is. The second: how much
/// room there is for them.
fn way(l: &Items, (w, h): (f32, f32), theme: &Theme) -> (Node, f32) {
    let many = l.items.len().max(1);
    let note_look = &theme.texts[Role::Note as usize];
    let line = (note_look.size * note_look.line).ceil();
    // names only where all of them can be read at once; the one somebody is at stands below in full
    let fit = rows_with_names(l, (w, h), theme);
    let w = w - EDGES;
    let lines_in = |rows: usize| lines_under(rows, h, line);
    let most = fit.map_or(2, lines_in);
    let named = fit.is_some();
    let each = many.div_ceil(fit.unwrap_or_else(|| many.div_ceil(((w / (STATION + 4.0)) as usize).max(3))));
    let names = |i: &Item| lines_of(topic(i), w / each as f32 - 6.0, note_look.size * note_look.wide).unwrap_or(most).min(most);
    let under = if named { l.items.iter().map(names).max().unwrap_or(1) as f32 * line } else { 0.0 };
    let high = many.div_ceil(each) as f32 * (STATION + LOWER + under);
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
        over.extend(i.mark.map(|s| besides(i.id, s).anchor(0.86, 0.06)));
        let station = stack(over).width(Len::Units(STATION)).height(Len::Units(STATION)).own(Align::Center);
        let gap = || space().height(Len::Units(LOWER));
        let mut kids = Vec::new();
        if n % 2 == 1 {
            kids.push(gap());
        }
        kids.push(station);
        if named {
            kids.push(note(topic(i)).tone(if chosen { Tone::Accent } else { Tone::Ink }).lines(most as u16).centered());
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
    (grid(60.0, each, all).gap(0.0).trail().id(l.id), high)
}

/// The name of a station: without the count before it ("Tutorial 3 · …"), which stands above it.
fn topic(i: &Item) -> &str {
    match i.name.split_once(" · ") {
        Some((count, about)) if !i.badge.is_empty() && count.split(' ').next_back() == Some(&*i.badge) => about,
        _ => &i.name,
    }
}

/// Which way to play: its name over the choices, all of them in sight and so wide together.
/// (Where they do not all fit side by side: one after the other.)
fn levels(k: &Pick, wide: f32, theme: &Theme) -> Node {
    const GAP: f32 = 10.0;
    let look = &theme.texts[Role::Label as usize];
    let each = (wide + GAP) / k.names.len().max(1) as f32 - GAP - 2.0 * theme.look(Plate::Button).pad_x;
    let word = |name: &str| name.chars().map(breadth).sum::<f32>() * look.min * look.wide * 1.1;
    if k.names.iter().any(|n| word(n) > each) {
        return pick(k);
    }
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

/// A campaign and its missions: the way through them, and with most of the room the one somebody
/// looks at, with all it has to say. (What the whole campaign is about stands on the page before.)
pub(super) fn campaign(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Option<Vec<Node>> {
    let (Some(Body::Items(l)), Some(about)) = (page.part("main"), &page.about) else { return None };
    if l.items.is_empty() {
        return None;
    }
    if let Some(all) = on_land(page, l, parts, room, theme) {
        return Some(all);
    }
    // (the button that goes on stands in the corner of the mission itself, if there is nothing else at
    // the foot and no frame has it)
    let slots = ["main", "story", "act", "help", "difficulty"];
    let own = page.part("act").is_some_and(|b| matches!(b, Body::Items(_))) && parts.0.iter().all(|p| slots.contains(&p.slot));
    let below = if own { 0.0 } else { foot_h(parts.0.iter().copied().find(|p| p.slot == "act"), room) + 16.0 };
    // (where every line counts, only what somebody needs)
    let low = room.h < 900.0;
    let top = if is_inside(page) { 44.0 } else { (room.finger + 8.0).max(100.0) };
    let left = room.h - top - below - 2.0 * 16.0;
    // (at least half of the page is for the mission)
    let most = left - room.h * 0.5;
    if most < STATION + LOWER + 8.0 {
        return None;
    }
    parts.take("main");
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    let act = parts.take("act");
    parts.take("help");
    // the picture of the campaign at the end of the way, where that has more room than it needs
    let each = (room.w - 340.0) / l.items.len() as f32;
    let pic_h = most.min(160.0);
    let beside = room.w - 2.0 * pic_h - 20.0;
    // (the names of the missions say more than the picture: it goes where they fit only without it. On a
    // way that is a little narrow it is there only if they need no more lines for it)
    let with_pic = match [beside, room.w].map(|w| rows_with_names(l, (w, most), theme)) {
        [Some(with), Some(without)] => each >= 120.0 || with <= without,
        [None, Some(_)] => false,
        [_, None] => each >= 120.0,
    };
    let pic = about.pic.filter(|_| !low && with_pic);
    let (stations, way_h) = way(l, (if pic.is_some() { beside } else { room.w }, most), theme);
    let mut first = vec![scroll(page.id.at(8), stations).height(Len::Fit).most(0.0, most).wide()];
    first.extend(pic.map(|p| picture(p, 2.0 * pic_h, pic_h)));
    let way_h = if pic.is_some() { way_h.max(pic_h) } else { way_h }.min(most);
    out.push(row(first).gap(20.0));

    let card = theme.look(Plate::Card);
    let rim = ((22.0 - card.pad_x).max(0.0), (14.0 - card.pad_y).max(0.0));
    // (so much is in the panel, about)
    let (wide, high) = (room.w - 2.0 * (card.pad_x + rim.0), left - way_h - 2.0 * (card.pad_y + rim.1));
    let mut panel = Vec::new();
    let mut side: Vec<Node> = Vec::new();
    let mut under: Vec<Node> = Vec::new();
    let mut side_w = (wide * 0.27).clamp(330.0, 480.0);
    if let Some(Part { body: Body::Story { title, text, pic }, .. }) = parts.take("story") {
        let seen = l.items.iter().find(|i| i.name == *title);
        let (words, tips) = tips_of(text);
        let name_h = { let look = &theme.texts[Role::Head as usize]; look.size * look.line + 8.0 };
        // (a bar for what is too long takes some of it)
        let read_w = |side: f32| wide - side - 28.0 - 24.0;
        // little to read: the land is the larger part
        if tall_as(&words, read_w(wide * 0.42), LARGER[0], theme) <= high * 0.5 {
            side_w = wide * 0.42;
        }
        let body = &theme.texts[Role::Note as usize];
        // (a number alone says nothing that its place on the way does not say)
        let line = seen.filter(|i| !low && !i.note.is_empty()).map(|i| format!("{} · {}", i.badge, i.note));
        let line_h = if line.is_some() { body.size * body.line + 12.0 } else { 0.0 };
        // (a line more than reckoned costs the land a little of its height, a line less than there are would
        // push the page out of its window)
        let tips_h = tips.map_or(0.0, |t| tall_as(&[t], side_w - 24.0, 1.0, theme) + (body.size * body.line).ceil() + 12.0);
        let button_h = if own { theme.target.max(room.finger) + 40.0 } else { 0.0 };
        let land_h = (high - line_h - tips_h - button_h).min(side_w * 0.7);
        if let Some(p) = seen.and_then(|i| i.pic).or(*pic).filter(|_| land_h >= 80.0) {
            side.push(whole(p, side_w, land_h));
        }
        side.extend(line.map(|t| note(&t).lines(1).centered()));
        side.extend(tips.map(|t| scroll(page.id.at(9), rich(t)).height(Len::Fit)));
        let story = tale(&words, (read_w(side_w), high - name_h), theme);
        panel.push(column(vec![head(title).lines(1), scroll(page.id.at(5), story)]).gap(8.0).fill());
    }
    for p in parts.0.drain(..) {
        match &p.body {
            Body::Pick(k) if p.slot == "difficulty" => side.insert(0, levels(k, side_w, theme)),
            Body::Pick(k) => side.push(pick(k)),
            Body::Items(l) => under.extend(small(l)),
            _ => under.push(aside(p, room, true)),
        }
    }
    if let (Some(Part { body: Body::Items(a), .. }), true) = (act, own) {
        side.push(space().fill());
        side.extend(a.items.iter().map(|i| button(i, true).wide()));
    }
    if !side.is_empty() {
        panel.push(column(side).gap(12.0).width(Len::Units(side_w)).tall());
    }
    out.push(row(panel).gap(28.0).align(Align::Stretch, Align::Start).plate(Plate::Card).pad(rim.0, rim.1).fill());
    // (the button itself where no frame has it)
    if let (Some(Part { body: Body::Items(a), .. }), false) = (act, own) {
        under.push(space().height(Len::Fit).wide());
        under.extend(a.items.iter().map(|i| button(i, true).least(300.0, 0.0).width(Len::Fit)));
        out.push(row(under).gap(16.0));
    } else if !own {
        out.extend(foot(under, act, room));
    }
    Some(out)
}

/// Missions that lie on one land: it is as large as there is room for, with their names at their
/// places, and beside it stands what there is to say about the one somebody looks at. A press on the
/// land means what lies there.
fn on_land(page: &Page, l: &Items, parts: &mut Parts, room: &Room, theme: &Theme) -> Option<Vec<Node>> {
    let Some(Body::Story { title, text, pic: Some(land) }) = page.part("story") else { return None };
    let own = page.part("act").is_some_and(|b| matches!(b, Body::Items(_)));
    let below = if own { 0.0 } else { foot_h(parts.0.iter().copied().find(|p| p.slot == "act"), room) + 16.0 };
    let top = if is_inside(page) { 44.0 } else { (room.finger + 8.0).max(100.0) };
    let high = room.h - top - below - 16.0;
    let wide = (high * LAND).min(room.w * 0.68);
    let high = high.min(wide / LAND);
    if !l.items.iter().all(|i| i.place.is_some()) || wide < 560.0 || room.w - wide < 300.0 {
        return None;
    }
    let (land, seen) = (*land, l.items.iter().find(|i| i.name == *title));
    for slot in ["main", "story", "help"] {
        parts.take(slot);
    }
    let act = parts.take("act");

    let name_h = { let look = &theme.texts[Role::Note as usize]; (look.size * look.line).ceil() + 10.0 };
    let make = |i: &Item| {
        let chosen = l.chosen.is_some_and(|n| l.items[n].id == i.id);
        let locked = i.locked.then(|| sign(Sign::Lock, 22.0));
        let won = (i.sign == Some(Sign::Check)).then(|| sign(Sign::Laurel, 26.0).tone(Tone::Is(GOLD)));
        let name = note(&i.name).tone(Tone::Ink).lines(1);
        let name = row(won.into_iter().chain(locked).chain([name]).collect()).gap(6.0);
        let help = if i.help.is_empty() { &i.note } else { &i.help };
        // (below its place, where the game marks what is won)
        // (small enough to leave the land to be seen, which can be pressed as well)
        let plate = if chosen { Plate::Main } else { Plate::Button };
        let n = held(i, press(i.id, name)).plate(plate).pad(10.0 - theme.look(plate).pad_x, 0.0).chosen(chosen).help(help);
        column(vec![space().height(Len::Units(wide * 0.03)), n.width(Len::Fit).height(Len::Units(name_h))]).gap(0.0).align(Align::Center, Align::Start)
    };
    let mut map = skin::item_places(l, Some(land), None, make);
    if let Kind::Places(p) = &mut map.kind {
        p.pin = (0.5, 0.0);
    }
    let map = map.width(Len::Units(wide)).height(Len::Units(high)).own(Align::Start);

    let card = theme.look(Plate::Card);
    let side_w = room.w - wide - 20.0 - 2.0 * card.pad_x;
    let mut side = vec![head(title).lines(1)];
    // (where it is low, what can be chosen and read goes before its picture)
    let chosen_h = if parts.0.iter().any(|p| p.slot == "difficulty") { 150.0 } else { 0.0 };
    let button_h = if own { theme.target.max(room.finger) + 24.0 } else { 0.0 };
    let left = high - 2.0 * card.pad_y - chosen_h - button_h;
    if let Some(p) = seen.and_then(|i| i.pic).filter(|_| left >= 480.0) {
        side.push(whole(p, side_w, (side_w * 0.75).min(left * 0.45)));
    }
    side.extend(seen.filter(|i| !i.note.is_empty()).map(|i| note(&i.note).lines(1)));
    side.push(scroll(page.id.at(5), column(paragraphs(text).iter().map(|p| rich(p)).collect()).gap(APART)).fill());
    let mut under: Vec<Node> = Vec::new();
    for p in parts.0.drain(..) {
        match &p.body {
            Body::Pick(k) if p.slot == "difficulty" => side.push(levels(k, side_w, theme)),
            Body::Pick(k) => side.push(pick(k)),
            Body::Items(l) => under.extend(small(l)),
            _ => under.push(aside(p, room, true)),
        }
    }
    if let (Some(Part { body: Body::Items(a), .. }), true) = (act, own) {
        side.extend(a.items.iter().map(|i| button(i, true).wide()));
    }
    let side = column(side).gap(12.0).plate(Plate::Card).wide().height(Len::Units(high));
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    out.push(row(vec![map, side]).gap(20.0).align(Align::Stretch, Align::Start).fill());
    out.extend(foot(under, act.filter(|_| !own), room));
    Some(out)
}

/// The shape of the land of a mission.
const LAND: f32 = 4.0 / 3.0;

/// Before a mission: its whole land as large as there is room for, and beside it (below it on a
/// screen held upright) what to do, what happened so far, and how to play it.
pub(super) fn briefing(page: &Page, parts: &mut Parts, room: &Room, theme: &Theme) -> Option<Vec<Node>> {
    let Some(Body::Story { text, .. }) = page.part("story") else { return None };
    let Some(Body::Own(land)) = page.part("main") else { return None };
    let upright = room.w < 1.2 * room.h;
    let low = room.h < 640.0;
    let gap = if low { 12.0 } else { 24.0 };
    let act = parts.take("act");
    for slot in ["main", "story", "help"] {
        parts.take(slot);
    }
    let card = theme.look(Plate::Card);
    // (some cards have little of a rim, which is enough for buttons but not for so much to read)
    let rim = ((22.0 - card.pad_x).max(0.0), (16.0 - card.pad_y).max(0.0));
    let (pad_x, pad_y) = if low || upright { (0.0, 0.0) } else { (2.0 * (card.pad_x + rim.0), 2.0 * (card.pad_y + rim.1)) };
    // (a frame of its own says what the page is, but not the note below that)
    let note = &theme.texts[Role::Note as usize];
    let top = match is_inside(page) {
        true if page.note.is_empty() => 0.0,
        true => {
            let lines = if page.note.chars().count() as f32 * note.size * note.wide > room.w { 2.0 } else { 1.0 };
            lines * note.size * note.line + 16.0
        }
        false if low => 64.0,
        false => 100.0,
    };
    // (as much as is left, or a good part of it where the words are below)
    let high = room.h - top - foot_h(act, room) - if low { 24.0 } else { 40.0 };
    let wide = match upright {
        true => (high * 0.45 * LAND).min(room.w),
        false => (high * LAND).min(room.w * if low { 0.46 } else { 0.58 }),
    };
    let land = land(room);
    let side_w = if upright { room.w } else { room.w - wide - gap } - pad_x;
    let (mut small_ones, mut picks, mut under) = (Vec::new(), Vec::new(), Vec::new());
    let mut with_others = None;
    // (how long the small buttons are: in one line long words turn into a second and a third one)
    let mut long = Vec::new();
    for p in parts.0.drain(..) {
        match &p.body {
            Body::Pick(k) if p.slot == "difficulty" => picks.insert(0, (k, true)),
            Body::Pick(k) => picks.push((k, false)),
            Body::Items(l) if p.slot == "more" => {
                // (at the foot, at the other end than what begins: see the page)
                for (i, n) in l.items.iter().zip(small(l)) {
                    match i.id == id("together") {
                        true => with_others = Some(n),
                        false => {
                            // (a button for a finger has more around its word)
                            long.push(broad_as(&i.name) + room.finger * 0.35 + if i.sign.is_some() { 42.0 } else { 12.0 });
                            small_ones.push(n);
                        }
                    }
                }
            }
            Body::Items(l) => under.extend(small(l)),
            _ => under.push(aside(p, room, true)),
        }
    }
    // Much to read: the words get a board as high as the page, and the land with what can be chosen
    // below it the rest.
    let (all, tips) = tips_of(text);
    let asks = page.part("more").is_some_and(|b| matches!(b, Body::Items(l) if l.items.iter().any(|i| i.sign == Some(Sign::Ask))));
    // (tips that nobody has asked for yet need their room, too: nothing may move for them)
    let kept = if tips.is_none() && asks { 5.0 * theme.texts[Role::Body as usize].size * theme.texts[Role::Body as usize].line } else { 0.0 };
    let all: Vec<&str> = all.into_iter().chain(tips).collect();
    let choices_h = picks.len() as f32 * (theme.target.max(room.finger) + 60.0);
    if !upright && !low && room.w >= 1250.0 {
        let button_h = theme.target.max(room.finger) + 20.0;
        let usual_h = high - pad_y - choices_h - if small_ones.is_empty() { 0.0 } else { button_h };
        if tall_as(&all, side_w - 24.0, 1.0, theme) + kept > usual_h {
            let land_w = (room.w * if room.w < 1500.0 { 0.36 } else { 0.42 }).min((high - choices_h) * LAND);
            // (what can be chosen has its room, also below a small land)
            let wide = land_w.max(460.0);
            let side_w = room.w - wide - gap - pad_x;
            let mut left = vec![land_of(land, land_w).own(Align::Center)];
            left.extend(picks.into_iter().map(|(k, way)| if way { levels(k, wide, theme) } else { pick(k) }));
            let words = scroll(page.id.at(5), tale(&all, (side_w - 24.0, high - pad_y - kept), theme)).fill();
            let side = column(vec![words]).plate(Plate::Card).pad(rim.0, rim.1).wide().height(Len::Units(high));
            let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
            out.push(row(vec![column(left).gap(14.0).width(Len::Units(wide)), side]).gap(gap).align(Align::Start, Align::Start).fill());
            under.splice(0..0, with_others.into_iter().chain(small_ones));
            out.extend(begins(act, under, room, 300.0));
            return Some(out);
        }
    }
    let land = land_of(land, wide);
    // (never higher than the land, at least not by much)
    let side_h = high.min((wide / LAND).max(high * 0.8) + pad_y);
    // Large buttons leave little of the card for the words: then what can be chosen stands side by
    // side, what is of less use goes to the foot, and at last all of it moves along with the words.
    let button_h = room.finger.max(60.0) + 14.0;
    let turns = (long.iter().sum::<f32>() / side_w.max(1.0)).ceil().max(1.0);
    let left_over = |buttons: bool, lines: usize| side_h - pad_y - if buttons { turns * button_h } else { 0.0 } - lines as f32 * (button_h + 44.0);
    let few = left_over(!small_ones.is_empty(), picks.len()) < 260.0;
    let abreast = few && !upright && !low && picks.len() == 2 && side_w >= 820.0;
    let lines = if abreast { 1 } else { picks.len() };
    if !upright && !low && left_over(true, lines) < 260.0 && room.w >= 1250.0 {
        under.splice(0..0, small_ones.drain(..));
    }
    let along = low || left_over(!small_ones.is_empty(), lines) < 150.0;
    let each = if abreast { (side_w - 24.0) / 2.0 } else { side_w };
    let choice = |(k, way): (&Pick, bool)| if way { levels(k, each, theme) } else { pick(k) };
    let mut choices: Vec<Node> = picks.into_iter().map(choice).collect();
    if abreast {
        choices = vec![row(choices.into_iter().map(|n| n.width(Len::Units(each))).collect()).gap(24.0).align(Align::Stretch, Align::Start)];
    }
    // (what remains of the card for the words)
    let room_h = left_over(!small_ones.is_empty(), lines);
    // (a line that turns has each of them below the other: where the page is low as many as fit stay side by side)
    let mut more: Vec<(f32, Vec<Node>)> = Vec::new();
    for (n, w) in small_ones.into_iter().zip(long) {
        match more.last_mut() {
            Some(l) if !low || upright || l.0 + w <= side_w => {
                l.0 += w;
                l.1.push(n);
            }
            _ => more.push((w, vec![n])),
        }
    }
    let more = more.into_iter().map(|l| turning(l.1).gap(12.0));
    let mut out: Vec<Node> = heading(page, Vec::new()).into_iter().collect();
    let story = if upright || along { rich(text) } else { tale(&all, (side_w - 24.0, room_h), theme) };
    out.push(if upright {
        let mut all = vec![land.own(Align::Center), story];
        all.extend(more);
        all.append(&mut choices);
        scroll(page.id.at(5), column(all).gap(14.0)).fill()
    } else {
        let mut words = vec![story];
        if along {
            words.append(&mut choices);
        }
        let mut side = vec![scroll(page.id.at(5), column(words).gap(14.0)).fill()];
        side.extend(more);
        side.append(&mut choices);
        let side = column(side).gap(if low { 6.0 } else { 14.0 });
        let side = if low { side } else { side.plate(Plate::Card).pad(rim.0, rim.1) };
        let side = side.wide().height(Len::Units(side_h));
        row(vec![land, side]).gap(gap).align(Align::Center, Align::Start).fill()
    });
    under.splice(0..0, with_others);
    out.extend(begins(act, under, room, if upright { 200.0 } else { 300.0 }));
    Some(out)
}

/// The land of a mission, so wide.
fn land_of(n: Node, wide: f32) -> Node {
    n.width(Len::Units(wide)).height(Len::Units(wide / LAND))
}

/// The foot of a briefing: `under`, and in the corner what begins the mission.
fn begins(act: Option<&Part>, mut under: Vec<Node>, room: &Room, least: f32) -> Option<Node> {
    let Some(Part { body: Body::Items(a), .. }) = act else { return foot(under, act, room) };
    // (where many stand side by side on a narrow page, the first one is only as wide as its word)
    let (least, gap) = if room.w < 1400.0 && under.len() + a.items.len() > 3 { (140.0, 10.0) } else { (least, 16.0) };
    under.push(space().height(Len::Fit).wide());
    under.extend(a.items.iter().skip(1).map(|i| button(i, true).width(Len::Fit)));
    under.extend(a.items.first().map(|i| button(i, true).least(least, 0.0).width(Len::Fit)));
    Some(row(under).gap(gap))
}
