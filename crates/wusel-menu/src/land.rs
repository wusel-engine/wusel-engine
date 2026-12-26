// SPDX-License-Identifier: GPL-3.0-or-later

//! The page over a land that is being worked on (kind `land`, the map editor): bars and small
//! panels along the edges, and as much of the land free as possible. Nothing here fills the
//! screen, so that whatever is not under a plate belongs to the land.
//!
//! Slots: `tools` (signs, one below the other), beside them a panel with `drawer` (more tools),
//! `kind` (small pictures to choose from), `set` (settings) and `act` (buttons), whichever there
//! are. With `beside` (its name and a few words) the panel stands at the right below the bar of a
//! match, and has two more: `owner` (players to choose from) and `chart`. Those of whoever
//! watches, at the upper edge (`watch.rs`); `quick` (signs at the upper right), `mini` (a picture
//! at the lower right), `size` (one slider within reach of a thumb), `say` (a line at the lower
//! edge), `wheel` (things around the middle of the screen, each with its place).
//!
//! While people choose where they begin (`choosing.rs`) also: `clock` (what is going on and how
//! long it lasts, at the upper edge), `crowd` (who is there, at the upper left), `chat` with
//! `write` (at the lower left), `go` (the one button that matters, below `say`); there `mini` is a
//! picture to point at.

use wusel_ui::{
    node::*,
    page::*,
    screen::Room,
    theme::{Plate, Role, Theme},
};

/// Width of the panel beside the tools, in units.
fn panel_width(room: &Room) -> f32 {
    if room.finger > 90.0 { 560.0f32.min(room.w * 0.45) } else { 430.0f32.min(room.w * 0.4) }
}

/// How far the picture of a plate reaches around it, as far as it is more than a shadow.
fn reach(theme: &Theme, p: Plate) -> f32 {
    let l = theme.look(p);
    if l.picture.is_empty() { 0.0 } else { (l.shadow * 0.4).min(26.0) }
}

/// In some looks a plate is hardly there, because on a page there is paper below. Over the land
/// something else has to take its place.
fn is_solid(theme: &Theme, p: Plate) -> bool {
    let l = theme.look(p);
    l.fill[3] > 60 || (!l.picture.is_empty() && p != Plate::Button)
}

pub(crate) fn bar_plate(theme: &Theme) -> Plate {
    if is_solid(theme, Plate::Strip) || is_solid(theme, Plate::Tab) { Plate::Strip } else { Plate::Bubble }
}

/// Below lines that have no plates of their own, whatever buttons look like.
pub(crate) fn under_lines(theme: &Theme) -> Plate {
    if is_solid(theme, Plate::Strip) { Plate::Strip } else { Plate::Bubble }
}

/// Words over the land: always on something, and not at its very edge.
fn words(n: Node, theme: &Theme) -> Node {
    if !is_solid(theme, Plate::Strip) {
        return n.plate(Plate::Bubble);
    }
    let l = theme.look(Plate::Strip);
    n.plate(Plate::Strip).pad((18.0 - l.pad_x).max(0.0), (8.0 - l.pad_y).max(0.0))
}

pub fn arrange(page: &Page, room: &Room, theme: &Theme) -> Node {
    let rim = if room.h < 640.0 { 6.0 } else { 14.0 };
    let mut layers = Vec::new();

    // every size is rounded to whole pixels
    let high = room.h - 2.0 * rim - 3.0;
    let gap = 8.0 + reach(theme, Plate::Sheet);
    // how much of the lower edge is taken at the left and at the right
    let mut taken = (0.0, 0.0);
    let mut left = Vec::new();
    if let Some(Body::Items(l)) = page.part("tools") {
        taken.0 += button_side(room).0 + 20.0;
        left.push(column(vec![bar(l, false, room, theme)]).align(Align::Start, Align::Start).own(Align::Start));
    }
    if let Some(Body::Story { title, text, .. }) = page.part("beside") {
        // (the games have their own panels at the left, and the bar needs the upper edge)
        let bar = if room.finger > 90.0 { 290.0 } else { 190.0 };
        layers.extend(panel(page, (title, text), room, (high - bar).max(high * 0.45)).map(|n| n.anchor(1.0, 1.0)));
        taken.1 = panel_width(room) + 20.0;
    } else if let Some(n) = panel(page, (&page.title, &page.note), room, high) {
        taken.0 += panel_width(room) + 2.0 * gap;
        left.push(n.own(Align::Start));
    }
    layers.push(row(left).gap(gap).align(Align::Start, Align::Start).anchor(0.0, 0.0));

    if let Some(Body::People(p)) = page.part("crowd") {
        layers.push(crowd(p, room, theme).anchor(0.0, 0.0));
    }
    if let Some(n) = talk(page, room, theme) {
        taken.0 = talk_width(room) + 20.0;
        layers.push(n.anchor(0.0, 1.0));
    }
    if let Some(Body::Items(l)) = page.part("quick") {
        layers.push(bar(l, true, room, theme).anchor(1.0, 0.0));
    }
    if let Some(Body::Own(make)) = page.part("mini") {
        let (w, h) = mini_size(room);
        taken.1 = w + 40.0;
        let n = make(room).width(Len::Units(w)).height(Len::Units(h));
        layers.push(column(vec![n]).plate(Plate::Card).pad(-4.0, -4.0).anchor(1.0, 1.0));
    }
    if let Some(Body::Items(l)) = page.part("mini") {
        let pictures = l.items.iter().filter_map(|i| {
            let (w, h) = i.place.unwrap_or((1.0, 0.6));
            taken.1 = w + 40.0;
            Some(press(i.id, column(vec![picture(i.pic?, w, h)])).plate(Plate::Card).pad(-4.0, -4.0).help(&i.help))
        });
        layers.push(column(pictures.collect()).anchor(1.0, 1.0));
    }
    if let Some(Body::Story { title, text, .. }) = page.part("clock") {
        let mut kids = vec![label(&page.title), number(title)];
        if !text.is_empty() {
            kids.push(note(text));
        }
        // (beside each other where every line counts)
        let small = is_small(room);
        kids.truncate(if small { 3 } else { 4 });
        let kids = if small { kids.split_off(1) } else { kids };
        let n = if small { row(kids).gap(14.0) } else { column(kids).gap(0.0) };
        layers.push(words(n.align(Align::Center, Align::Center), theme).anchor(0.5, 0.0));
    }
    layers.extend(crate::watch::bar(page, room, theme, high));
    let free = room.w - 2.0 * rim - taken.0 - taken.1;
    let mut low = Vec::new();
    if let Some(Body::Story { title, text, .. }) = page.part("say") {
        let mut kids = Vec::new();
        if !title.is_empty() {
            kids.push(label(title).lines(if room.w < 900.0 { 3 } else { 2 }));
        }
        if !text.is_empty() {
            kids.push(note(text).lines(2));
        }
        low.push(row(kids).gap(18.0).plate(Plate::Bubble).most(free, 0.0));
    }
    if !page.hints.is_empty() {
        // as many beside each other as there is room for: a sign, a gap and so much for each letter
        let mut rows: Vec<(f32, Vec<Node>)> = Vec::new();
        for (action, word) in &page.hints {
            let wide = 100.0 + word.chars().map(|c| if c >= '\u{2e80}' { 30.0 } else { 18.0 }).sum::<f32>();
            match rows.last_mut() {
                Some((w, r)) if *w + wide < free - 130.0 => {
                    *w += wide;
                    r.push(hint(*action, word));
                }
                _ => rows.push((wide, vec![hint(*action, word)])),
            }
        }
        // (whoever chooses where to begin wants to see the land)
        if &*page.kind == "choosing" && is_small(room) {
            rows.truncate(1);
            rows.retain(|(w, _)| *w < free - 60.0);
        }
        let rows: Vec<Node> = rows.into_iter().map(|(_, r)| row(r).gap(20.0)).collect();
        if !rows.is_empty() {
            low.push(column(rows).gap(2.0).plate(Plate::Bubble).most(free, 0.0));
        }
    }
    if let Some(Body::Items(l)) = page.part("go") {
        let one = |(n, i): (usize, &Item)| {
            let mut kids: Vec<Node> = i.sign.map(|s| sign(s, 34.0)).into_iter().collect();
            kids.push(label(&i.name));
            let n = press(i.id, row(kids).gap(10.0).align(Align::Center, Align::Center)).plate(Plate::Button).chosen(l.chosen == Some(n));
            Node { off: i.locked, ..n }.help(&i.help)
        };
        let n = Node { id: l.id, ..row(l.items.iter().enumerate().map(one).collect()) }.gap(10.0);
        low.push(if is_solid(theme, Plate::Button) { n } else { n.plate(bar_plate(theme)) });
    }
    if let Some(Body::Options(o)) = page.part("size") {
        // (the name in the middle: some plates have round ends)
        let one = |e: &Entry| line_with(e, note(&e.name).own(Align::Center));
        low.extend(o.iter().map(|e| one(e).plate(under_lines(theme)).width(Len::Units(420.0))));
    }
    if !low.is_empty() {
        let side = |w: f32| space().width(Len::Units(w)).height(Len::Units(1.0));
        let middle = column(low).gap(8.0).align(Align::Center, Align::End).wide();
        layers.push(row(vec![side(taken.0), middle, side(taken.1)]).align(Align::Start, Align::End).wide().anchor(0.5, 1.0));
    }
    if let Some(Body::Items(l)) = page.part("wheel") {
        layers.push(wheel(l, room, theme).anchor(0.5, 0.5));
    }
    stack(layers).fill().pad(rim, rim)
}

/// Room for the most important only: a phone, or one of many views on a screen.
fn is_small(room: &Room) -> bool {
    room.h < 700.0 || room.w < 1200.0
}

fn mini_size(room: &Room) -> (f32, f32) {
    let w = (room.w * 0.24).min(room.h * 0.42).clamp(190.0, 340.0);
    (w, w * 0.72)
}

fn talk_width(room: &Room) -> f32 {
    (room.w * 0.26).clamp(220.0, 460.0)
}

/// Who is there: number and colour, name, and how far they are. Only the numbers where there is
/// little room.
fn crowd(p: &People, room: &Room, theme: &Theme) -> Node {
    let small = is_small(room);
    let one = |r: &Person| {
        let kids = r.cells.iter().filter_map(|c| match c {
            // (one below the other, whether a sign follows or not)
            Cell::Place { number, color } if small => Some(disc(*color, *number).width(Len::Units(46.0))),
            Cell::Place { number, color } => Some(disc(*color, *number)),
            Cell::Name(n) if !small => Some(label(n).role(Role::Note).wide()),
            Cell::Note(n) if !small => Some(note(n).right()),
            Cell::Sign(s) => Some(sign(*s, if small { 26.0 } else { 30.0 })),
            _ => None,
        });
        row(kids.collect()).gap(if small { 2.0 } else { 10.0 }).align(Align::Center, Align::Start)
    };
    let rows: Vec<Node> = p.rows.iter().map(one).collect();
    let n = if small { grid(68.0, 3, rows).gap(4.0).width(Len::Units(230.0)) } else { column(rows).gap(4.0).width(Len::Units(430.0)) };
    words(n, theme)
}

/// The last lines of a text, as many as fit into so many lines so wide.
fn newest(text: &str, wide: f32, lines: usize) -> String {
    // (more than most letters need: words are not cut)
    let size = |c: char| if c >= '\u{2e80}' { 32.0 } else { 18.0 };
    let need = |s: &str| (s.chars().map(size).sum::<f32>() / wide).ceil().max(1.0) as usize;
    let (mut kept, mut left) = (Vec::new(), lines);
    for l in text.lines().rev() {
        if need(l) > left {
            break;
        }
        left -= need(l);
        kept.push(l);
    }
    if let (true, Some(l)) = (kept.is_empty(), text.lines().last()) {
        let mut room = wide * lines as f32 - size('…');
        let part: String = l.chars().take_while(|c| { room -= size(*c); room >= 0.0 }).collect();
        return format!("{}…", part.trim_end());
    }
    kept.reverse();
    kept.join("\n")
}

/// What has been said, and the line for more of it.
fn talk(page: &Page, room: &Room, theme: &Theme) -> Option<Node> {
    let mut kids = Vec::new();
    if let Some(Body::Story { text, .. }) = page.part("chat") {
        let lines = if is_small(room) { 3 } else { 6 };
        kids.push(rich(&newest(text, talk_width(room) - 40.0, lines)).lines(lines as u16));
    }
    if let Some(Body::Search { id, text, hint }) = page.part("write") {
        kids.push(field(text, hint, 120).id(*id).wide());
    }
    (!kids.is_empty()).then(|| words(column(kids).gap(6.0).width(Len::Units(talk_width(room))), theme))
}

/// Least size of a button of the bars.
pub(crate) fn button_side(room: &Room) -> (f32, f32) {
    if room.finger > 90.0 { (room.finger + 6.0, room.finger + 6.0) } else { (room.finger.max(58.0), 0.0) }
}

/// Buttons with a sign only; what they are called is their help.
pub(crate) fn sign_button(i: &Item, chosen: bool, room: &Room) -> Node {
    let size = if room.finger > 90.0 { 52.0 } else { 38.0 };
    let (w, h) = button_side(room);
    let mut kids = Vec::new();
    match (i.pic, i.sign) {
        (Some(p), _) => kids.push(picture(p, size, size)),
        (None, Some(s)) => kids.push(sign(s, size)),
        (None, None) => kids.push(label(&i.name)),
    }
    if !i.badge.is_empty() {
        kids.push(label(&i.badge));
    }
    let mut n = press(i.id, row(kids).gap(6.0).align(Align::Center, Align::Center)).plate(Plate::Tab).least(w, h).chosen(chosen).pad(-4.0, 0.0);
    (n.key, n.off, n.hold) = (i.key, i.locked, i.hold);
    let shown = i.pic.is_none() && i.sign.is_none();
    n.help(if i.help.is_empty() && !shown { &i.name } else { &i.help })
}

fn bar(l: &Items, across: bool, room: &Room, theme: &Theme) -> Node {
    let all = l.items.iter().enumerate().map(|(n, i)| sign_button(i, l.chosen == Some(n), room)).collect();
    let n = if across { row(all) } else { column(all) };
    let plate = bar_plate(theme);
    let n = Node { id: l.id, ..n }.gap(4.0).plate(plate);
    if plate == Plate::Bubble { n.pad(-6.0, -4.0) } else { n }
}

fn panel(page: &Page, (title, words): (&str, &str), room: &Room, high: f32) -> Option<Node> {
    let mut kids = Vec::new();
    let beside = page.part("beside").is_some();
    for p in &page.parts {
        match (&p.body, p.slot) {
            // (it is lower, and has several of them: signs, and what the chosen one is called)
            (Body::Items(l), "drawer") if beside => {
                let all = l.items.iter().enumerate().map(|(n, i)| sign_button(i, l.chosen == Some(n), room)).collect();
                kids.push(grid(button_side(room).0 + 10.0, 6, all).gap(4.0));
                kids.extend(l.chosen.and_then(|n| l.items.get(n)).map(|i| label(&i.name)));
            }
            (Body::Items(l), "drawer") => {
                // (rows for fingers have room for two lines, and the kinds below them stay in sight)
                let tight = room.finger > 90.0 && page.part("kind").is_some();
                let (lines, part) = if tight { (2, 2.7) } else { (1, 2.3) };
                let one = |(n, i): (usize, &Item)| named_in(i, l.chosen == Some(n), lines);
                kids.push(grid(panel_width(room) / part, 2, l.items.iter().enumerate().map(one).collect()).gap(6.0));
            }
            (Body::Items(l), "kind") => kids.push(tiles(l, room)),
            (Body::People(p), "owner") => {
                let all = p.rows.iter().map(|r| crate::watch::face(r, room)).collect();
                kids.push(grid(button_side(room).0 + 10.0, 6, all).gap(4.0));
            }
            (Body::Own(make), "chart") => kids.push(make(room)),
            (Body::Options(o), "set") => kids.extend(o.iter().map(line)),
            (Body::Items(l), "act") => {
                // (beside the bar they say what somebody waits for, and that is long in some languages)
                let lines = if beside { 2 } else { 1 };
                kids.push(grid(150.0, 2, l.items.iter().map(|i| named_in(i, false, lines)).collect()).gap(6.0));
            }
            _ => {}
        }
    }
    if kids.is_empty() {
        return None;
    }
    let mut names = vec![label(title).role(Role::Head)];
    if !words.is_empty() {
        names.push(note(words).lines(if beside { 4 } else { 2 }));
    }
    let mut out = vec![column(names).gap(0.0)];
    // the list moves, its name stays
    out.push(scroll(page.id.at(2), column(kids).gap(8.0)).height(Len::Fit));
    Some(column(out).gap(8.0).width(Len::Units(panel_width(room))).most(0.0, high).plate(Plate::Sheet))
}

/// Small pictures side by side; names below each other if there are no pictures.
fn tiles(l: &Items, room: &Room) -> Node {
    if l.items.iter().all(|i| i.pic.is_none()) {
        let one = |(n, i): (usize, &Item)| named(i, l.chosen == Some(n));
        let n = grid(panel_width(room) / 2.3, 2, l.items.iter().enumerate().map(one).collect()).gap(6.0);
        return Node { id: l.id, ..n };
    }
    let side = if room.finger > 90.0 { 84.0 } else { 52.0 };
    let one = |(n, i): (usize, &Item)| {
        let inside = match (i.pic, i.sign) {
            (Some(p), _) => picture(p, side, side * 0.72),
            (None, Some(s)) => sign(s, side * 0.72),
            (None, None) => label(&i.name),
        };
        let mut n = press(i.id, column(vec![inside]).align(Align::Center, Align::Center)).plate(Plate::Tab).pad(-8.0, -4.0).chosen(l.chosen == Some(n));
        n.off = i.locked;
        n.help(if i.help.is_empty() { &i.name } else { &i.help })
    };
    let n = grid(side + 8.0, 6, l.items.iter().enumerate().map(one).collect()).gap(4.0);
    Node { id: l.id, ..n }
}

/// A sign with its name.
pub(crate) fn named(i: &Item, chosen: bool) -> Node {
    named_in(i, chosen, 1)
}

/// The same in as many lines as its name needs, at most.
fn named_in(i: &Item, chosen: bool, lines: u16) -> Node {
    let mut kids: Vec<Node> = i.sign.map(|s| sign(s, 28.0)).into_iter().collect();
    let name = label(&i.name).lines(lines).wide();
    kids.push(if lines > 1 { name.roomy() } else { name });
    if !i.note.is_empty() {
        kids.push(note(&i.note).right());
    }
    let mut n = press(i.id, row(kids).gap(8.0)).plate(Plate::Row).chosen(chosen);
    (n.off, n.hold) = (i.locked, i.hold);
    n.help(&i.help)
}

/// A setting in little width: the name above what it is set with.
pub(crate) fn line(e: &Entry) -> Node {
    line_with(e, note(&e.name))
}

fn line_with(e: &Entry, name: Node) -> Node {
    if let Value::Head = e.value {
        return note(&e.name);
    }
    let control = match &e.value {
        Value::Switch(on) => return holds(row(vec![label(&e.name).lines(3).wide(), switch(*on).id(e.id)]), e),
        Value::Press(name) => {
            let n = press(e.id, row(vec![label(&e.name).wide(), note(name).right()])).plate(Plate::Row);
            return n.off(e.off).help(&e.help);
        }
        v => wusel_ui::skin::control(v).id(e.id).wide(),
    };
    holds(column(vec![name, control]).gap(0.0), e)
}

pub(crate) fn holds(n: Node, e: &Entry) -> Node {
    Node { holds: true, ..n }.plate(Plate::Row).off(e.off).help(&e.help)
}

/// Things around the middle: a controller points at them.
fn wheel(l: &Items, room: &Room, theme: &Theme) -> Node {
    let plate = if is_solid(theme, Plate::Button) { Plate::Button } else { Plate::Key };
    // on a phone the names need the whole height, and more width than that
    let high = if room.h < 700.0 { room.h - 20.0 } else { (room.h * 0.78).min(760.0) };
    let wide = high.max(room.w * 0.55).min(high * 1.5);
    let one = |i: &Item, chosen: bool| {
        let mut kids = Vec::new();
        match (i.pic, i.sign) {
            (Some(p), _) => kids.push(picture(p, 64.0, 46.0).own(Align::Center)),
            (None, Some(s)) => kids.push(sign(s, 44.0).own(Align::Center)),
            _ => {}
        }
        kids.push(label(&i.name).lines(2).centered());
        press(i.id, column(kids).gap(0.0)).plate(plate).chosen(chosen).least(150.0, 0.0).most(240.0, 0.0).help(&i.help)
    };
    let kids = l.items.iter().enumerate().map(|(n, i)| (i.place.unwrap_or((0.5, 0.5)), one(i, l.chosen == Some(n)))).collect();
    places(l.id, kids).width(Len::Units(wide)).height(Len::Units(high))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_lines_are_there() {
        assert_eq!(newest("one\ntwo\nthree\nfour", 400.0, 3), "two\nthree\nfour");
        // (18 for a letter: ten of them in a line)
        assert_eq!(newest("one\n123456789012345\nthree", 180.0, 3), "123456789012345\nthree");
        assert_eq!(newest("one\n1234567890123456789012345\nthree", 180.0, 3), "three");
        assert_eq!(newest("one\n1234567890123456789012345", 180.0, 2), "1234567890123456789…");
        assert_eq!(newest("", 180.0, 2), "");
    }
}
