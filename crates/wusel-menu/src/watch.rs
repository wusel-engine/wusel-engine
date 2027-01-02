// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar of whoever watches a replay or a running match, or goes back in a match of their own: at the upper
//! edge of the page over the land ([`crate::land`]). It is the same in every match and every state, and nothing
//! in it moves: what cannot be used now is pale.
//!
//! Slots of the first line: `left` (things to do, all equally wide), `seen` (whose settlement is seen: a button),
//! `play` (steps in time and the pause between them, each a sign, a number and a unit), `pace` (slower, how fast,
//! faster), `close`. Of the second one: `state` (what is going on, with its help; chosen: not the match that runs),
//! `time` (the line of time) with `passed` (what stands at its handle) and `hover` (what stands where the pointer
//! is; its `place` says where that is, from 0 to 1), `more` (signs for what is not always there), `end` (on from here, and to the end).
//! Open below them: `whose` (people to look at, under `seen`), `seats` (a list to
//! choose from, with the page's title), `news` (what others have just done).
//!
//! `fold`: only a small handle that opens the rest. `resume`: who plays which settlement from here on, a table in a
//! window of its own, with `choices` (Options: the lists that open in it, each in place of the cell that has its id)
//! and `foot` (the way back at the left, what goes on at the right) and nothing of the bar.
//! `above`: nothing to see; the `place` of its first item says how much of the left edge is not the land's and how
//! high what stands above the bar is, that of its second one how wide the bar may be.

use crate::land::{button_side, named, sign_button};
use wusel_ui::{
    geom::Sides,
    node::*,
    page::*,
    screen::Room,
    theme::{Plate, Role},
};

/// The bar itself, without what is open below it.
pub const BAR: Id = id("bar-plate");

/// How wide everything is where there is room for it, and the least of that. In units.
#[derive(Clone, Copy)]
struct Sizes {
    side: f32,
    whom: f32,
    step: f32,
    small: f32,
    pace: f32,
    end: f32,
    state: f32,
    /// Between two buttons, before the last one, and between two groups of them.
    near: f32,
    last: f32,
    apart: f32,
}

const LARGE: Sizes = Sizes { side: 208.0, whom: 280.0, step: 139.0, small: 67.0, pace: 104.0, end: 168.0, state: 304.0, near: 11.0, last: 32.0, apart: 48.0 };
const LEAST: Sizes = Sizes { side: 204.0, whom: 176.0, step: 134.0, small: 56.0, pace: 102.0, end: 152.0, state: 304.0, near: 7.0, last: 10.0, apart: 12.0 };
/// How high a button is: room for two lines of small letters.
const HIGH: f32 = 66.0;
/// A step in time without its unit.
const BARE: f32 = 88.0;
/// A step in time with its unit where letters cannot get any smaller.
const SPELLED: f32 = 150.0;
/// Around what is on the plate.
const PAD: (f32, f32) = (26.0, 20.0);
/// How high the time at the handle is, and how far above the middle of the line it ends.
const TOLD: (f32, f32) = (40.0, 22.0);
/// As far into the line of time as its handle can go.
const HANDLE: f32 = 19.0;
/// The same for a list of people: a line, and how many of them stand below each other.
const LINE: f32 = 51.0;
const BELOW: usize = 8;

/// How the buttons are shared out over the lines of the bar.
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    /// All in one, above the line of time.
    One,
    /// The same, but how fast it goes stands beside the line of time.
    PaceBelow,
    /// Two of them above the line of time.
    Two,
}

impl Sizes {
    /// The buttons for how fast it goes.
    fn pace_wide(&self) -> f32 {
        2.0 * self.small + self.pace + 2.0 * self.near
    }

    /// The least for two lines of buttons, without the plate.
    fn two(&self) -> f32 {
        let steps = 5.0 * self.step + 4.0 * self.near + self.pace_wide();
        steps.max(2.0 * self.side + self.whom + self.small + 2.0 * self.near) + 40.0
    }

    /// Of a line with everything in it with everything in it, without the plate.
    fn line(&self) -> f32 {
        2.0 * self.side + self.whom + 5.0 * self.step + 3.0 * self.small + self.pace + 8.0 * self.near + self.last + 2.0 * self.apart
    }

    fn between(a: Sizes, b: Sizes, t: f32) -> Sizes {
        let at = |a: f32, b: f32| a + (b - a) * t;
        Sizes {
            side: at(a.side, b.side),
            whom: at(a.whom, b.whom),
            step: at(a.step, b.step),
            small: at(a.small, b.small),
            pace: at(a.pace, b.pace),
            end: at(a.end, b.end),
            state: at(a.state, b.state),
            near: at(a.near, b.near),
            last: at(a.last, b.last),
            apart: at(a.apart, b.apart),
        }
    }

    /// A step without its unit.
    fn bare_step(room: &Room) -> f32 {
        BARE.max(room.finger)
    }

    /// How wide the bar has to be for everything in it, without the plate.
    fn needed(room: &Room) -> f32 {
        Sizes { step: Sizes::bare_step(room), small: LEAST.small.max(room.finger), ..LEAST }.two()
    }

    /// For so much room beside each other: also whether the steps have their units, and in which lines they stand.
    fn of(room: &Room, wide: f32) -> (Sizes, bool, Lines) {
        // (letters have a least size, so on few pixels a step with its unit needs more of them)
        let letters = if room.screen.h < 1200.0 { SPELLED } else { 0.0 };
        let touch = |s: Sizes| Sizes { step: s.step.max(room.finger).max(letters), small: s.small.max(room.finger), ..s };
        let (least, large) = (touch(LEAST), touch(LARGE));
        if least.line() <= wide {
            let t = (wide - least.line()) / (large.line() - least.line()).max(1.0);
            return (Sizes::between(least, large, t.min(1.0)), true, Lines::One);
        }
        let bare = Sizes { step: Sizes::bare_step(room), whom: least.whom.max((wide - 2.0 * least.side - least.small - 30.0).min(LARGE.whom)), ..least };
        let one = Sizes { whom: least.whom, ..bare };
        if one.line() <= wide {
            return (one, false, Lines::One);
        }
        // (three lines of buttons for fingers would take too much of the land. Beside the line of time there has to be room for all that
        // can ever stand there, two signs with a number too, or something would move)
        let first = one.line() - one.pace_wide() - one.last;
        let below = 350.0 + one.pace_wide() + 8.0 + one.end + one.side + 12.0 + 24.0 + 2.0 * (one.small + 20.0) + 24.0 + 40.0;
        if room.touch && first <= wide && below <= wide {
            return (Sizes { whom: (one.whom + wide - first).min(LARGE.whom), ..one }, false, Lines::PaceBelow);
        }
        (bare, false, Lines::Two)
    }
}

/// Only the number in its colour, or a sign: the rest is its help.
pub(crate) fn face(r: &Person, room: &Room) -> Node {
    let (mut kids, mut words) = (Vec::new(), Vec::new());
    for c in &r.cells {
        match c {
            Cell::Place { number, color } => kids.push(disc(*color, *number)),
            Cell::Sign(s) => kids.push(sign(*s, 38.0)),
            Cell::Name(n) | Cell::Note(n) if !n.is_empty() => words.push(n.to_string()),
            _ => {}
        }
    }
    let (w, h) = button_side(room);
    let n = press(r.id, row(kids).align(Align::Center, Align::Center)).plate(Plate::Tab).least(w, h).pad(-4.0, 0.0);
    n.chosen(r.seat.is_some()).help(&words.join(" · "))
}

/// The buttons of a slot.
fn items<'a>(page: &'a Page, slot: &str) -> &'a [Item] {
    if let Some(Body::Items(l)) = page.part(slot) { &l.items } else { &[] }
}

fn units(w: f32, h: f32, n: Node) -> Node {
    n.width(Len::Units(w)).height(Len::Units(h))
}

/// A button of exactly this size.
fn pressed(i: &Item, (w, h): (f32, f32), kids: Vec<Node>) -> Node {
    let n = press(i.id, row(kids).gap(8.0).align(Align::Center, Align::Center)).plate(Plate::Button);
    Node { off: i.locked, ..units(w, h, n) }.help(&i.help)
}

/// Its number in its colour or a sign, and whose it is.
fn whose(r: &Person, lines: u16) -> Vec<Node> {
    let one = |c: &Cell| match c {
        Cell::Place { number, color } => Some(units(40.0, 40.0, disc(*color, *number))),
        Cell::Sign(s) => Some(sign(*s, 34.0)),
        Cell::Name(n) => Some(label(n).lines(lines).wide().brief()),
        _ => None,
    };
    r.cells.iter().filter_map(one).collect()
}

/// A step in time: arrows to the side it goes to, how far, and in what.
fn step(i: &Item, size: (f32, f32), units: bool) -> Node {
    let far = if i.note.is_empty() { Vec::new() } else { vec![label(&i.name)] };
    let unit = (units && !i.note.is_empty()).then(|| note(&i.note));
    let mut kids: Vec<Node> = far.into_iter().chain(unit).collect();
    if let Some(s) = i.sign {
        let back = matches!(s, Sign::Earlier | Sign::Slower);
        kids.insert(if back { 0 } else { kids.len() }, sign(s, if i.note.is_empty() { 34.0 } else { 26.0 }));
    }
    // (the pause is what most people look for)
    pressed(i, size, kids).chosen(i.note.is_empty())
}

/// Slower, how fast, faster.
fn pace(page: &Page, s: &Sizes, high: f32) -> Vec<Node> {
    let one = |i: &Item| {
        if i.note.is_empty() {
            return pressed(i, (s.small, high), vec![label(&i.name)]);
        }
        let words = column(vec![label(&i.name).centered(), note(&i.note).centered()]).gap(0.0).wide();
        let n = press(i.id, row(vec![words]).align(Align::Center, Align::Center)).plate(Plate::Quiet);
        units(s.pace, high, n).help(&i.help)
    };
    items(page, "pace").iter().map(one).collect()
}

/// The first line of the bar, or the two that it is where there is little room.
fn buttons(page: &Page, s: &Sizes, high: f32, spelled: bool, lines: Lines, tight: bool) -> Vec<Node> {
    let group = |kids: Vec<Node>| row(kids).gap(s.near).align(Align::Center, Align::Start);
    let mut left: Vec<Node> = items(page, "left").iter().map(|i| pressed(i, (s.side, high), vec![label(&i.name)])).collect();
    if let Some(Body::People(p)) = page.part("seen") {
        left.extend(p.rows.iter().map(|r| {
            let help = r.cells.iter().find_map(|c| if let Cell::Note(n) = c { Some(n.as_ref()) } else { None });
            // (`who`: they can choose somebody else)
            let opens = p.columns.is_empty().then(|| sign(Sign::Down, 18.0));
            let n = press(r.id, row(whose(r, if tight { 2 } else { 1 }).into_iter().chain(opens).collect()).gap(10.0).align(Align::Center, Align::Start)).plate(Plate::Button);
            units(s.whom, high, n).pad(6.0, 0.0).chosen(r.seat.is_some()).help(help.unwrap_or_default())
        }));
    }
    let play: Vec<Node> = items(page, "play").iter().map(|i| step(i, (s.step, high), spelled)).collect();
    let close: Vec<Node> = items(page, "close").iter().map(|i| pressed(i, (s.small, high), vec![sign(Sign::Cross, 30.0)])).collect();
    let line = |kids: Vec<Node>| row(kids).align(Align::Center, Align::Between).wide();
    if lines == Lines::PaceBelow {
        return vec![line(vec![group(left), group(play), group(close)])];
    }
    let pace = pace(page, s, high);
    if lines == Lines::One {
        let last = row(vec![group(pace), group(close)]).gap(s.last).align(Align::Center, Align::Start);
        return vec![line(vec![group(left), group(play), last])];
    }
    let second = line(vec![group(play), group(pace)]);
    let first = line(vec![group(left), group(close)]);
    if items(page, "play").is_empty() { vec![first] } else { vec![first, second] }
}

/// What stands over the line of time, `at` a part of it.
fn over(n: Node, at: f32, pin: f32, plate: Plate) -> Node {
    n.gap(10.0).align(Align::Center, Align::Center).plate(plate).height(Len::Units(TOLD.0)).lies((at, 0.5), (pin, 1.0), (0.0, -TOLD.1))
}

/// About as wide as these words are.
fn room_for(words: &str, room: &Room) -> f32 {
    let one = if room.screen.h < 1200.0 { 19.0 } else { 16.6 };
    // (Chinese signs are twice as wide)
    words.chars().map(|c| if c >= '\u{2e80}' { 2.0 * one } else { one }).sum()
}

/// Signs with a number are so much wider.
fn badges(page: &Page) -> f32 {
    items(page, "more").iter().filter(|i| !i.badge.is_empty()).count() as f32 * 40.0
}

/// The second line, `wide`: what is going on, and when.
fn time(page: &Page, room: &Room, s: &Sizes, lines: Lines, wide: f32, high: f32) -> Option<Node> {
    let state = items(page, "state").first()?;
    let tone = if matches!(page.part("state"), Some(Body::Items(l)) if l.chosen.is_some()) { Tone::Accent } else { Tone::Note };
    let slider = if let Some(Body::Options(all)) = page.part("time") { all.first() } else { None };
    // (its note: the longest it can be here. The line of time does not move when it changes)
    let wanted = room_for(&state.name, room).max(room_for(&state.note, room)).min(s.state);
    // (what stands beside the line of time, which needs some room itself)
    let more = items(page, "more").len() as f32;
    let ends = items(page, "end").len().saturating_sub(1) as f32 * (s.side + 12.0);
    let pace = if lines == Lines::PaceBelow { pace(page, s, high) } else { Vec::new() };
    let speed = if pace.is_empty() { 0.0 } else { s.pace_wide() + 8.0 };
    let beside = s.end + ends + 24.0 + more * (s.small + 20.0) + more.min(1.0) * 24.0 + badges(page) + speed;
    let state_wide = wanted.min((wide - beside - 200.0).max(150.0));
    let words = label(&state.name).tone(tone).lines(1).wide();
    // (in a match that others play there is more to say than there may be room for, and so it is beside large buttons)
    let words = if slider.is_some() && state_wide >= wanted { words } else { words.brief() };
    let words = if state.help.is_empty() { row(vec![words]) } else { press(state.id, row(vec![words])).plate(Plate::Quiet).pad(-4.0, 0.0).help(&state.help) };
    let first = if slider.is_some() { Len::Units(state_wide) } else { Len::Fill(1.0) };
    let mut kids = vec![words.align(Align::Center, Align::Start).width(first).height(Len::Units(high))];
    if let Some(e) = slider {
        let mut line = wusel_ui::skin::control(&e.value).id(e.id).wide().height(Len::Units(high)).off(e.off).help(&e.help);
        if let Some((_, marks)) = page.marks.iter().find(|(id, _)| *id == e.id) {
            line.marks = marks.clone();
        }
        let part = |v: &Value| if let Value::Slider { v, from, to, .. } = v { ((v - from) / (to - from).max(1.0)).clamp(0.0, 1.0) } else { 0.0 };
        let at = part(&e.value);
        let hover = items(page, "hover").first().map(|i| (i, i.place.map_or(0.0, |p| p.0)));
        // (the words over the place of the pointer go before those at the handle, where there is no room for both)
        let line_wide = wide - state_wide - beside - 2.0 * HANDLE;
        let near = hover.is_some_and(|(i, x)| {
            let words = 60.0 + 15.0 * (i.name.chars().count() + i.note.chars().count()) as f32;
            let (from, handle) = (x * (line_wide - words), at * line_wide);
            handle + 80.0 > from && handle - 80.0 < from + words
        });
        let told = items(page, "passed").first().filter(|_| !near).map(|i| over(row(vec![label(&i.name)]), at, 0.5, Plate::Key));
        let there = hover.map(|(i, x)| over(row(vec![label(&i.name).tone(Tone::Accent), note(&i.note)]), x, x, Plate::Bubble));
        let signs = row(vec![Node { kids: told.into_iter().chain(there).collect(), ..space() }.wide().tall()]).pad(HANDLE, 0.0).wide().tall();
        kids.push(stack(vec![line, signs]).wide().height(Len::Units(high)));
        // (the time at the handle has room there)
        kids.extend((!items(page, "more").is_empty() || !pace.is_empty()).then(|| units(10.0, 1.0, space())));
    }
    kids.extend(items(page, "more").iter().map(|i| units(s.small.max(if i.badge.is_empty() { 0.0 } else { 104.0 }), high, sign_button(i, i.first, room).plate(Plate::Button).least(0.0, 0.0))));
    // (after the signs, which are not always there: nothing moves)
    kids.extend((!pace.is_empty()).then(|| row(pace).gap(s.near).align(Align::Center, Align::Start)));
    let ends = items(page, "end");
    kids.extend(ends.iter().enumerate().map(|(n, i)| {
        let kids = std::iter::once(label(&i.name)).chain(i.sign.map(|s| sign(s, 28.0))).collect();
        // (the last one leads to the end, whoever plays on from here has the one before it)
        pressed(i, (if n + 1 < ends.len() { s.side } else { s.end }, high), kids).plate(Plate::Main)
    }));
    Some(row(kids).gap(s.near.max(8.0)).align(Align::Center, Align::Start).wide())
}

/// Something open over the bar and the land, `at` so far from the upper left corner of the bar.
fn open(n: Node, (x, y): (f32, f32)) -> Node {
    let left = units(x.max(0.0), 1.0, space());
    column(vec![units(1.0, y, space()), row(vec![left, n]).gap(0.0).align(Align::Start, Align::Start)]).gap(0.0).align(Align::Start, Align::Start).anchor(0.0, 0.0)
}

/// Everybody one can look at, below each other and in several columns.
fn people(p: &People, room: &Room, wide: f32, high: f32) -> (Node, f32) {
    let line = LINE.max(room.finger);
    // (as wide as the longest name needs)
    let names = p.rows.iter().flat_map(|r| &r.cells).map(|c| if let Cell::Name(n) = c { room_for(n, room) } else { 0.0 });
    let one = (90.0 + names.fold(0.0, f32::max)).clamp(290.0, 440.0).min((wide - 50.0).max(200.0));
    // (the whole map is one more than there are players; more columns where there is no room for so many of them)
    let whole = usize::from(p.rows.first().is_some_and(|r| matches!(r.cells.first(), Some(Cell::Sign(_)))));
    let low = (((high - 25.0) / (line + 5.0)) as usize).clamp(1, BELOW + whole);
    let below = low.max(p.rows.len().div_ceil((((wide - 40.0) / (one + 6.0)) as usize).max(1)));
    let each = |r: &Person| {
        let n = press(r.id, row(whose(r, 1)).gap(10.0).align(Align::Center, Align::Start)).plate(Plate::Button);
        let help = r.cells.iter().find_map(|c| if let Cell::Note(n) = c { Some(n.as_ref()) } else { None });
        units(one, line, n).pad(6.0, 0.0).chosen(r.seat.is_some()).help(help.unwrap_or_default())
    };
    let columns: Vec<Node> = p.rows.chunks(below).map(|c| column(c.iter().map(each).collect()).gap(5.0)).collect();
    let needs = columns.len() as f32 * (one + 6.0) - 6.0;
    let all = Node { id: p.id, ..row(columns) }.gap(6.0).align(Align::Start, Align::Start);
    // (only where all of them are too high there is a bar beside them)
    let tall = below.min(p.rows.len()) as f32 * (line + 5.0) - 5.0;
    let fits = tall + 30.0 <= high;
    let inside = if fits { all } else { scroll(p.id.at(1), all).width(Len::Units(needs + 34.0)).height(Len::Units((high - 30.0).max(line))) };
    (within(column(vec![inside]).plate(Plate::Sheet), 10.0, 10.0), needs + 20.0 + if fits { 0.0 } else { 34.0 })
}

/// So much room around what is inside, and no more.
fn within(n: Node, x: f32, y: f32) -> Node {
    n.rim(Sides { left: x, top: y, right: x, bottom: y })
}

/// In the middle of the land, or from there on, below what stands at the upper edge already.
fn lowered(page: &Page, n: Node, from: Option<f32>, rim: f32) -> Node {
    let (left, above) = items(page, "above").first().and_then(|i| i.place).unwrap_or_default();
    let free = units(1.0, above.max(1.0), space());
    let across = if from.is_some() { Align::Start } else { Align::Center };
    let middle = column(vec![free, n]).gap(0.0).align(across, Align::Start).wide();
    let beside = units((from.unwrap_or(left) - rim).max(1.0), 1.0, space());
    row(vec![beside, middle]).gap(0.0).align(Align::Start, Align::Start).wide().anchor(0.0, 0.0)
}

/// Who plays what from here on. A press on a line takes that settlement.
fn resume(p: &People, page: &Page, room: &Room, high: f32) -> Node {
    let choices: &[Entry] = if let Some(Body::Options(o)) = page.part("choices") { o } else { &[] };
    let one = |r: &Person| {
        let cells = r.cells.iter().zip(&p.columns).map(|(c, column)| {
            let choice = if let Cell::Press { id, .. } = c { choices.iter().find(|e| e.id == *id) } else { None };
            let mut n = choice.map_or_else(|| wusel_ui::skin::cell(c, 1, None), wusel_ui::skin::control_of);
            if let Kind::Text(t) = &mut n.kind {
                t.align = column.align;
            }
            n
        });
        press(r.id, row(cells.collect())).plate(Plate::Row).chosen(r.seat.is_some()).pad(0.0, -4.0)
    };
    let rows: Vec<Node> = p.rows.iter().map(one).collect();
    let mut kids = vec![label(&page.title).role(Role::Head), note(&page.note).lines(2)];
    let mut columns = p.columns.clone();
    // (with teams there are more of them, and the tribe would be the first to go: the page is wider then, and where there is no room for
    // that each has a little less; under fingers who plays there keeps its own, for that is a choice with a long name between two large
    // arrows)
    let needs: f32 = columns.iter().map(|c| if let Len::Units(w) = c.w { w } else { c.least } + 24.0).sum::<f32>() + 80.0;
    let wide = (room.w - 40.0).min(needs.max(1180.0));
    let narrow = match columns.len() {
        _ if wide >= needs.max(1000.0) => 0,
        n if wide >= 1000.0 && room.touch => n - 1,
        n => n,
    };
    columns[..narrow].iter_mut().filter(|c| matches!(c.w, Len::Units(_))).for_each(|c| c.w = Len::Units(c.least));
    // (the rows move where there is no room for all, what is above and below them stays)
    kids.push(table(p.id, columns, rows).height(Len::Fit).most(0.0, high));
    if let Some(Body::Story { text, .. }) = page.part("news") {
        kids.push(note(text).own(Align::Center));
    }
    let (w, h) = (button_side(room).0.max(200.0), button_side(room).1.max(58.0));
    let mut foot: Vec<Node> = Vec::new();
    for i in items(page, "foot") {
        if !foot.is_empty() {
            foot.push(space().wide());
        }
        foot.push(Node { off: i.locked, ..button(i.id, &i.name) }.least(w, h).help(&i.help));
    }
    kids.push(row(foot).align(Align::Center, Align::Start).wide());
    column(kids).gap(10.0).plate(Plate::Sheet).width(Len::Units(wide)).most(wide, high).anchor(0.5, 0.45)
}

/// Where the bar is and how large, in units.
struct Laid {
    lower: f32,
    /// In a small window it does not stand in the middle of the land but begins here, as near to the left as it may,
    /// and is as wide as it has to be.
    from: Option<f32>,
    wide: f32,
    whole: f32,
    pad: (f32, f32),
    button: f32,
    between: f32,
    sizes: Sizes,
    spelled: bool,
    lines: Lines,
}

fn laid(page: &Page, room: &Room, rim: f32) -> Laid {
    let above = items(page, "above");
    let (left, lower) = above.first().and_then(|i| i.place).unwrap_or_default();
    // (a little less than there is: whole pixels)
    let free = room.w - left.max(rim) - rim - 4.0;
    let may = above.get(1).and_then(|i| i.place).map_or(free, |p| p.0.min(free));
    let pad = if room.h < 900.0 { (16.0, 10.0) } else { PAD };
    let needed = Sizes::needed(room) + 2.0 * pad.0;
    let from = (may < needed).then(|| ((left + room.w - may) / 2.0).max(rim));
    let may = from.map_or(may, |x| needed.min(room.w - x - rim - 4.0).max(may));
    let (sizes, spelled, lines) = Sizes::of(room, may - 2.0 * pad.0);
    // (names have two lines where there is so little room)
    let button = (if from.is_some() { HIGH + 4.0 } else { HIGH }).max(room.finger);
    let wide = may.min(LARGE.line().max(sizes.line().min(may)) + 2.0 * pad.0);
    // (the time at the handle stands between the two lines)
    let between = if page.part("time").is_some() { (TOLD.0 + TOLD.1 + 4.0 - button / 2.0).max(6.0) } else { 6.0 };
    let count = if lines == Lines::Two && !items(page, "play").is_empty() { 2.0 } else { 1.0 };
    let first = pad.1 + count * button + (count - 1.0) * 8.0;
    let whole = first + if items(page, "state").is_empty() { 0.0 } else { between + button } + pad.1;
    Laid { lower, from, wide, whole, pad, button, between, sizes, spelled, lines }
}

/// How much of the upper edge the bar takes, with what stands above it. Without a bar nothing.
pub(crate) fn taken(page: &Page, room: &Room, rim: f32) -> f32 {
    let of = |l: Laid| l.lower + l.whole;
    page.part("close").map_or(0.0, |_| of(laid(page, room, rim)))
}

/// `rim`: so much is free around the page.
pub(crate) fn bar(page: &Page, room: &Room, rim: f32, high: f32) -> Option<Node> {
    if let Some(Body::People(p)) = page.part("resume") {
        return Some(resume(p, page, room, high));
    }
    if let Some(Body::Items(l)) = page.part("fold") {
        let all = l.items.iter().map(|i| {
            let mut kids: Vec<Node> = i.sign.map(|s| sign(s, 26.0)).into_iter().collect();
            kids.push(label(&i.name));
            press(i.id, row(kids).gap(8.0).align(Align::Center, Align::Center)).plate(Plate::Button).least(150.0, 0.0).help(&i.help)
        });
        return Some(lowered(page, Node { id: BAR, ..row(all.collect()) }, None, rim));
    }
    // (put away: nothing of it, not even its plate)
    page.part("close")?;
    let Laid { lower, from, wide, whole, pad: (pad_x, pad_y), button, between, sizes, spelled, lines } = laid(page, room, rim);
    let line = time(page, room, &sizes, lines, wide - 2.0 * pad_x, button);
    let lines = buttons(page, &sizes, button, spelled, lines, from.is_some());
    let mut kids = vec![column(lines).gap(8.0).wide()];
    kids.extend(line);
    let plate = within(column(kids).gap(between).align(Align::Stretch, Align::Start).plate(Plate::Panel), pad_x, pad_y);
    let mut all = vec![Node { id: BAR, ..units(wide, whole, plate) }.anchor(0.0, 0.0)];
    let rest = (high - lower - whole - 8.0).max(120.0);
    if let Some(Body::People(p)) = page.part("whose") {
        let y = pad_y + button + 4.0;
        let (n, w) = people(p, room, wide, high - lower - y - 4.0);
        let x = pad_x - 10.0 + items(page, "left").len() as f32 * (sizes.side + sizes.near);
        all.push(open(n, (x.min(wide - w - 6.0), y)));
    }
    if let Some(Body::Items(l)) = page.part("seats") {
        let w = 900.0f32.min(wide);
        let rows = Node { id: l.id, ..column(l.items.iter().enumerate().map(|(n, i)| named(i, l.chosen == Some(n))).collect()) }.gap(5.0);
        let list = column(vec![label(&page.title).lines(2), scroll(page.id.at(3), rows).height(Len::Fit)]).gap(8.0).plate(Plate::Sheet).width(Len::Units(w)).most(w, rest);
        all.push(open(list, (wide - w, whole + 4.0)));
    } else if let Some(Body::Story { text, .. }) = page.part("news") {
        let said = column(vec![note(text).lines(3).centered()]).plate(Plate::Bubble).most(wide.min(900.0), 0.0).own(Align::Center);
        let below = column(vec![units(1.0, whole + 4.0, space()), said]).gap(0.0).align(Align::Center, Align::Start).width(Len::Units(wide)).anchor(0.0, 0.0);
        all.push(below);
    }
    Some(lowered(page, stack(all).width(Len::Units(wide)), from, rim))
}
