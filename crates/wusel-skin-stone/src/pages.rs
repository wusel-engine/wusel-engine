// SPDX-License-Identifier: GPL-3.0-or-later

//! How the pages are built. Some of them look like nothing else (start,
//! campaigns, one campaign, the places of a match, the files of the games); the rest, and whatever
//! comes later, follows `usual`.

use crate::{
    Stone,
    chisel::{WALL_WIDE, column_of, mark},
    looks,
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_ui::{
    draw::{Color, Pic, WHITE},
    geom::Sides,
    node::*,
    page::*,
    screen::Room,
    skin,
    theme::{Plate, Role, contrast},
};

/// Least height of a stone of its own.
const BLOCK: f32 = 76.0;
/// One line below a picture, on any screen.
const LINE_H: f32 = 34.0;
/// Dark letters, and those on dark ground.
const DARK: Color = [0x2a, 0x0c, 0x08, 255];

/// What is written on a cloth or a disc of this colour, which is a little
/// darker than the colour itself because of its folds and shadows.
fn ink_of(c: Color) -> Color {
    let seen = [0, 1, 2, 3].map(|n| if n < 3 { (c[n] as f32 * 0.84) as u8 } else { 255 });
    if contrast(WHITE, seen) >= contrast(DARK, seen) { WHITE } else { DARK }
}

pub fn arrange(skin: &Stone, page: &Page, room: &Room) -> Option<Node> {
    let b = Build { skin, page, w: room.w, h: room.h, finger: room.finger, room };
    let own = match &*page.kind {
        "start" => b.start(),
        "campaigns" => b.campaigns(),
        "campaign" => b.campaign(),
        "people" | "free" => b.places(),
        "welcome" => b.welcome(),
        "files" => return b.files().map(finished),
        "choose" | "seat" | "message" | "behind" => Some(b.sheet()),
        _ => None,
    };
    Some(finished(own.unwrap_or_else(|| b.usual())))
}

fn finished(mut n: Node) -> Node {
    held(&mut n, false);
    n
}

/// A control that stands alone gets a stone of its own around it: with one
/// person there is no ring, the stone gets its paint. And stones are never
/// lower than their edges need.
fn held(n: &mut Node, inside: bool) {
    let control = matches!(n.kind, Kind::Choice { .. } | Kind::Field { .. } | Kind::Slider { .. } | Kind::Switch(_) | Kind::Keys { .. });
    if control && !inside && n.plate.is_none() {
        n.plate = Some(Plate::Row);
    }
    if matches!(n.plate, Some(Plate::Button | Plate::Main)) && n.press && matches!(n.h, Len::Fit) {
        n.least_h = n.least_h.max(BLOCK);
    }
    let inside = inside || n.holds;
    n.kids.iter_mut().for_each(|k| held(k, inside));
}

struct Build<'a> {
    skin: &'a Stone,
    page: &'a Page,
    /// Units.
    w: f32,
    h: f32,
    finger: f32,
    room: &'a Room,
}

mod campaigns;
mod files;
mod party;
mod places;
mod start;
mod usual;
mod welcome;

// ---- small things ----

/// Something the chisel puts there.
fn piece(what: &str) -> Node {
    picture(mark(what), 1.0, 1.0).fill()
}

fn sized(what: &str, w: f32, h: f32) -> Node {
    piece(what).width(Len::Units(w)).height(Len::Units(h))
}

fn tinted(n: Node, c: Color) -> Node {
    n.tone(Tone::Is(c))
}

/// At this place in a stack that is as large as `all`.
fn at(n: Node, (x, y, w, h): (f32, f32, f32, f32), all: (f32, f32)) -> Node {
    let part = |x: f32, rest: f32| if rest.abs() < 0.01 { 0.0 } else { x / rest };
    n.width(Len::Units(w)).height(Len::Units(h)).anchor(part(x, all.0 - w), part(y, all.1 - h))
}

/// A button without a frame of its own: what stands in it is painted when
/// somebody is at it.
fn painted(i: &Item, inside: Node) -> Node {
    let mut n = press(i.id, inside).plate(Plate::Page);
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(help_of(i))
}

/// A glazed coin with a few letters, such as the number of a game.
fn coin(text: &str, color: Color, size: f32) -> Node {
    let ink = ink_of(color);
    let word = note(text).centered().tone(Tone::Is(ink)).width(Len::Units(size)).anchor(0.5, 0.5);
    stack(vec![tinted(piece("coin"), color), word]).width(Len::Units(size)).height(Len::Units(size))
}

/// One coin per game, or the letters as they are.
fn coins(badge: &str, size: f32) -> Vec<Node> {
    let known: Option<Vec<Node>> = badge.split_whitespace().map(|b| looks::game(b).map(|c| coin(b, c, size))).collect();
    match known {
        Some(all) => all,
        None => vec![label(badge)],
    }
}

fn coins_of(i: &Item, size: f32) -> Vec<Node> {
    if i.badge.is_empty() { Vec::new() } else { coins(&i.badge, size) }
}

/// A sign of this skin, or one of the toolkit's, in the colour of the text.
#[derive(Clone, Copy)]
enum Mark {
    Own(&'static str),
    Usual(Sign),
}

impl Mark {
    fn node(self, size: f32) -> Node {
        match self {
            Mark::Own(name) => picture(&*format!("mark:{name}"), size, size).tone(Tone::Ink),
            Mark::Usual(s) => sign(s, size),
        }
    }
}

/// What the application says, unless there is a better one here.
fn mark_of(i: &Item) -> Option<Mark> {
    const OWN: [(&str, &str); 37] = [
        ("editor", "editor"),
        ("quit", "quit"),
        ("leave", "quit"),
        ("online", "join"),
        ("join", "join"),
        ("saves", "load"),
        ("load", "load"),
        ("replays", "replays"),
        ("watch", "replays"),
        ("library", "maps"),
        ("sources", "library"),
        ("maps", "maps"),
        ("minds", "minds"),
        ("options", "options"),
        ("honours", "honours"),
        ("ranked", "crown"),
        ("chains", "chain"),
        ("to-chains", "chain"),
        ("book", "library"),
        ("extra", "library"),
        ("credits", "thanks"),
        ("people", "people"),
        ("together", "people"),
        ("invite", "people"),
        ("play", "play"),
        ("begin", "play"),
        ("take", "play"),
        ("edit", "editor"),
        ("new", "editor"),
        ("folder", "folder"),
        ("files", "folder"),
        ("presets", "shield"),
        ("numbers", "anvil"),
        ("balance", "anvil"),
        ("controls", "keys"),
        ("rename", "feather"),
        ("ship", "ship"),
    ];
    if i.locked {
        return Some(Mark::Usual(Sign::Lock));
    }
    let own = OWN.iter().find(|o| id(o.0) == i.id && i.sign != Some(Sign::Check));
    own.map(|o| Mark::Own(o.1)).or(i.sign.map(sign_of))
}

/// Devices are drawn like everything else here.
fn sign_of(s: Sign) -> Mark {
    match s {
        Sign::Mouse => Mark::Own("mouse"),
        Sign::Pad => Mark::Own("pad"),
        Sign::Touch => Mark::Own("finger"),
        Sign::Wait => Mark::Own("replays"),
        s => Mark::Usual(s),
    }
}

/// A stone with a sign and a name: everything that can be done.
fn button(i: &Item) -> Node {
    let large = i.rank == Rank::Main;
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        kids.push(framed(p, 96.0, 60.0).spare());
    }
    kids.extend(coins_of(i, 44.0));
    kids.extend(mark_of(i).map(|m| m.node(if large { 38.0 } else { 32.0 })));
    let mut names = vec![label(&i.name).role(if large { Role::Head } else { Role::Label }).lines(2)];
    if !i.note.is_empty() {
        names.push(note(&i.note).lines(4));
    }
    // a little air, for names that shrink to fit are not measured exactly
    kids.push(column(names).gap(0.0).pad(0.0, 2.0).wide());
    let mut n = press(i.id, row(kids).gap(14.0)).plate(if large { Plate::Main } else { Plate::Button });
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(&i.help)
}

/// Its help, unless that is what stands on it anyway.
fn help_of(i: &Item) -> &str {
    if i.help == i.note { "" } else { &i.help }
}

/// A picture with corners that are not quite sharp.
fn framed(p: Pic, w: f32, h: f32) -> Node {
    let mut n = picture(p, w, h);
    if let Kind::Picture { radius, .. } = &mut n.kind {
        *radius = 5.0;
    }
    n
}

/// A map or another picture of which nothing may be missing.
fn plan(p: Pic, w: f32, h: f32) -> Node {
    let mut n = framed(p, w, h);
    if let Kind::Picture { fit, .. } = &mut n.kind {
        *fit = Fit::Whole;
    }
    n
}

/// The land of a map of the games with this badge. That of Settlers III and IV stands askew, 1.73
/// times as wide as high, in pictures of 4 to 3: nothing is seen above and below it.
fn land(p: Pic, badge: &str, w: f32, h: f32) -> Node {
    let n = plan(p, w, h);
    if matches!(badge, "III" | "IV") { n.part(0.0, 0.115, 1.0, 0.77) } else { n }
}

/// A picture in a line of a list.
const THUMB: (f32, f32) = (88.0, 54.0);

/// An item as one line. `marks`: something in this list is chosen, so all
/// lines keep a place for its sign. `pics`: others have a picture, so the names of all begin at
/// the same place. `turns`: its name may go on below.
fn line(i: &Item, chosen: bool, marks: bool, pics: bool, turns: bool, columns: &[Head]) -> Node {
    let mut kids: Vec<Node> = Vec::new();
    if marks {
        kids.push(if chosen { sign(Sign::Check, 26.0) } else { space().width(Len::Units(26.0)).height(Len::Units(26.0)) });
    }
    kids.extend(coins_of(i, 44.0));
    if let Some(p) = i.pic {
        // (a picture has edges like all of them)
        let how = if i.map { Fit::Land } else { Fit::Cover };
        kids.push(framed(p, THUMB.0, THUMB.1).fitted(how).spare());
    } else if pics {
        kids.push(space().width(Len::Units(THUMB.0)).height(Len::Units(THUMB.1)).spare());
    }
    let name = label(&i.name).lines(if turns { 2 } else { 1 }).wide();
    kids.push(if columns.is_empty() { name } else { name.brief() });
    if let Some(p) = i.progress {
        kids.push(progress(p).width(Len::Units(150.0)).spare());
    }
    let cells = skin::cells(i, columns);
    if cells.is_none() && !i.note.is_empty() {
        kids.push(note(&i.note).right().spare());
    }
    kids.extend(mark_of(i).map(|m| m.node(30.0)));
    // (behind the sign, which would push them aside)
    kids.extend(cells);
    let mut n = press(i.id, row(kids).gap(16.0)).plate(Plate::Row).chosen(chosen);
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    if marks {
        n.pad.left = -6.0;
    }
    n.help(help_of(i))
}

fn lines(l: &Items) -> Node {
    let (items, chosen, columns) = (l.items.clone(), l.chosen, l.columns(f32::MAX));
    let pics = items.iter().any(|i| i.pic.is_some());
    let mut n = rows(l.id, items.len(), 72.0, move |i| line(&items[i], chosen == Some(i), chosen.is_some(), pics, false, &columns)).gap(4.0);
    if let (true, Kind::Rows(r)) = (l.sorted, &mut n.kind) {
        r.letters = letters(l.items.iter().map(|i| &*i.name));
    }
    skin::headed(l, f32::MAX, 0.0, with_ids(n, l))
}

fn with_ids(mut n: Node, l: &Items) -> Node {
    if let Kind::Rows(r) = &mut n.kind {
        r.ids = l.items.iter().map(|i| i.id).collect();
        r.chosen = l.chosen;
        r.steady |= !l.titles.is_empty();
    }
    n
}

/// A tile: a picture or a head (which, and how large), and its name. `noted`: its note is shown
/// elsewhere on the page. `most`: lines for the names, the same for all tiles
/// of a list. `short`: without what is before the colon.
fn tile(i: &Item, chosen: bool, head: Option<(&str, f32)>, noted: bool, (most, short): (usize, bool)) -> Node {
    // what is before the colon is said by the head and on the large card
    let named = if short { i.name.rsplit(": ").next().unwrap_or(&i.name) } else { &i.name };
    let locked = i.locked || i.sign == Some(Sign::Lock);
    let mut over = Vec::new();
    match (head, i.pic) {
        (Some((h, d)), _) => {
            // (bare stone as long as it cannot be played)
            let mut medal = sized(&format!("medal.{h}{}", if locked { "" } else { ".lit" }), d, d).anchor(0.5, 0.5);
            medal.off = locked;
            over.push(medal);
        }
        (None, Some(p)) => over.push(framed(p, 1.0, 1.0).fill()),
        _ => over.extend(mark_of(i).map(|m| m.node(72.0).anchor(0.5, 0.5))),
    }
    if !i.badge.is_empty() {
        over.push(at_corner(row(coins(&i.badge, 46.0)).gap(2.0), 0.0));
    }
    let ok = [0x3a, 0x7a, 0x28, 255];
    match i.sign {
        _ if locked => over.push(at_corner(seal(Sign::Lock, [0x6a, 0x5a, 0x4a, 255]), 1.0)),
        Some(Sign::Check) => over.push(at_corner(seal(Sign::Check, ok), 1.0)),
        _ => {}
    }
    // (an empty groove says nothing)
    if let Some(p) = i.progress.filter(|p| !locked && *p > 0.0) {
        over.push(column(vec![progress(p).wide()]).pad(6.0, 4.0).wide().anchor(0.0, 1.0));
    }
    let name = label(named).lines(most as u16).centered().height(Len::Units(most as f32 * LINE_H));
    let inside = column(vec![stack(over).fill(), name]).gap(6.0);
    let mut n = press(i.id, inside).plate(Plate::Card).chosen(chosen);
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    n.pad = Sides { left: -2.0, right: -2.0, top: -2.0, bottom: -6.0 };
    let help = if i.help.is_empty() && !noted { &i.note } else { &i.help };
    if short && !noted { n.help(&format!("{}. {help}", i.name)) } else { n.help(help) }
}

/// What the frame of a tile takes of its width.
const EDGE: f32 = 22.0;

/// A map: its picture with nothing missing, its name (in one line, or in as many as all of them
/// have room for), and how many can play. `drawn`: the picture was made here, see [`land`].
fn map_tile(i: &Item, chosen: bool, (one, most): (bool, usize), drawn: bool) -> Node {
    let mut over = Vec::new();
    match i.pic {
        Some(p) => over.push(land(p, if drawn { &i.badge } else { "" }, 1.0, 1.0).fill()),
        None => over.push(Mark::Own("maps").node(72.0).anchor(0.5, 0.5)),
    }
    // (where maps of Settlers III and IV leave a corner free)
    if !i.badge.is_empty() {
        over.push(at_corner(row(coins(&i.badge, 40.0)).gap(2.0), 0.0));
    }
    if i.locked || i.sign.is_some() {
        over.extend(mark_of(i).map(|m| at_corner(m.node(34.0), 1.0)));
    }
    if let Some(p) = i.progress {
        over.push(column(vec![progress(p).wide()]).pad(6.0, 4.0).wide().anchor(0.0, 1.0));
    }
    // (what a short name leaves goes to the picture)
    let lines = if one { 1 } else { most };
    let name = label(&i.name).lines(lines as u16).centered().height(Len::Units(lines as f32 * LINE_H));
    let mut kids = vec![stack(over).fill(), name];
    if !i.note.is_empty() {
        kids.push(note(&i.note).lines(1).centered());
    }
    let mut n = press(i.id, column(kids).gap(2.0)).plate(Plate::Card).chosen(chosen);
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    n.pad = Sides { left: -6.0, right: -6.0, top: 0.0, bottom: -6.0 };
    n.help(help_of(i))
}

/// A sign on a coin.
fn seal(s: Sign, c: Color) -> Node {
    stack(vec![tinted(sized("coin", 46.0, 46.0), c), sign(s, 26.0).tone(Tone::Is(WHITE)).anchor(0.5, 0.5)]).width(Len::Units(46.0)).height(Len::Units(46.0))
}

/// The sign of an entry on a round of glazed clay, each in its own colour.
fn glazed(m: Mark, d: f32) -> Node {
    const COLORS: [(&str, Color); 12] = [
        ("join", [0x2c, 0x62, 0xa8, 255]),
        ("load", [0x9a, 0x5a, 0x12, 255]),
        ("options", [0x2a, 0x72, 0x70, 255]),
        ("quit", [0x54, 0x42, 0x3a, 255]),
        ("replays", [0x74, 0x44, 0x86, 255]),
        ("editor", [0x4c, 0x7c, 0x26, 255]),
        ("library", [0x5c, 0x4a, 0x98, 255]),
        ("maps", [0x2c, 0x62, 0xa8, 255]),
        ("minds", [0xa8, 0x4a, 0x1c, 255]),
        ("honours", [0xa8, 0x7a, 0x14, 255]),
        ("people", [0x2a, 0x72, 0x70, 255]),
        ("thanks", [0xa8, 0x2c, 0x2c, 255]),
    ];
    let c = if let Mark::Own(n) = &m { COLORS.iter().find(|c| c.0 == *n).map(|c| c.1) } else { None };
    let c = c.unwrap_or([0x62, 0x50, 0x46, 255]);
    let on = m.node(d * 0.62).tone(Tone::Is([255, 246, 224, 255])).anchor(0.5, 0.5);
    stack(vec![tinted(sized("coin", d, d), c), on]).width(Len::Units(d)).height(Len::Units(d))
}

/// A die on pale clay, where chance decides.
fn die(d: f32) -> Node {
    let on = sign(Sign::Dice, d * 0.66).tone(Tone::Is(DARK)).anchor(0.5, 0.5);
    stack(vec![tinted(sized("coin", d, d), [0xee, 0xe0, 0xba, 255]), on]).width(Len::Units(d)).height(Len::Units(d))
}

fn at_corner(n: Node, side: f32) -> Node {
    let mut c = column(vec![n]).width(Len::Fit).anchor(side, 0.0);
    c.h = Len::Fit;
    c
}

/// Around things that belong together, on a stone of their own.
fn pill(kids: Vec<Node>) -> Node {
    row(kids).plate(Plate::Button).pad(-8.0, -6.0).gap(16.0).least(0.0, BLOCK)
}

/// On a plate of marble: many things of one kind.
fn tray(kids: Vec<Node>) -> Node {
    column(kids).plate(Plate::Panel)
}

fn pick(k: &Pick) -> Node {
    let names: Vec<&str> = k.names.iter().map(|n| &**n).collect();
    let mut control = if k.tabs { tabs(k.id, &names, k.at) } else { options(&names, k.at).id(k.id) }.help(&k.help);
    control.key = k.key;
    if k.name.is_empty() || k.tabs {
        return Node { pad: Sides::of(-14.0, -4.0), ..control.plate(Plate::Button).least(0.0, BLOCK) };
    }
    let mut n = pill(vec![label(&k.name), control.least(0.0, 60.0)]);
    n.pad = Sides { left: 0.0, right: -14.0, top: -4.0, bottom: -4.0 };
    Node { holds: true, ..n }
}

fn search(b: &Body) -> Option<Node> {
    let Body::Search { id, text, hint } = b else { return None };
    let f = field(text, hint, 40).id(*id).key(Action::Search).least(300.0, BLOCK).plate(Plate::Button);
    Some(Node { pad: Sides::of(-14.0, -4.0), ..f })
}

impl Build<'_> {
    /// What a card with words about something needs at least.
    fn story_least(&self) -> f32 {
        2.0 * self.finger.max(64.0) + 50.0
    }

    /// Words about what is chosen, on a card of about this size. Where
    /// that is little, the picture goes with the words when they are read on.
    fn story(&self, slot: &str, title: &str, text: &str, pic: Option<Pic>, (wide, high): (f32, f32)) -> Node {
        if slot == "story" && self.page.is_steady() {
            return self.steady_story(title, text, pic, (wide, high));
        }
        let name = id("story").at(slot.len());
        // (no line ends within a size: "384 × 384")
        let text = &*text.replace(" × ", "\u{a0}×\u{a0}");
        // a title of two lines, a window for the text, what is around them
        let left = high - 92.0 - 2.0 * self.finger.max(64.0) - 70.0;
        // more of it for the picture if the words are few
        let w = wide - 52.0;
        let lines: usize = text.lines().map(|l| self.lines_of(l, 28.0, w).max(1)).sum();
        let words = 38.0 * lines as f32 + 20.0;
        // (a window for so few would be higher than they are)
        let few = pic.is_some() && words < 2.0 * self.finger.max(64.0);
        let left = if few { left.max(high - 48.0 * self.lines_of(title, 41.0, w).min(2) as f32 - words - 62.0) } else { left };
        let roomy = left > if pic.is_some() { 150.0 } else { 0.0 };
        // (half of a low card: the words are read on, a picture is looked at)
        let h = if roomy { (self.h * 0.26).min(280.0).min(left) } else { (high * 0.5).max(90.0) };
        let word = title.split([' ', '\u{ad}']).map(|t| self.skin.wide(t)).fold(0.0, f32::max) * 43.0;
        // the name in one line over both, and a picture as large as that leaves
        let below = high - 48.0 - 60.0;
        // (the words need so much room beside it)
        let fits = |part: f32| {
            let lines: usize = text.lines().map(|l| self.lines_of(l, 28.0, w * (1.0 - part) - 34.0).max(1)).sum();
            let word = text.split([' ', '\n']).map(|t| self.skin.wide(t)).fold(0.0, f32::max) * 28.0;
            word.max(150.0) < w * (1.0 - part) - 34.0 && 38.0 * lines as f32 <= below + 1.0
        };
        let part = [0.68, 0.62, 0.57, 0.52].into_iter().find(|p| fits(*p));
        let badge = self.page.parts.iter().find_map(|x| if let Body::Items(l) = &x.body { l.items.iter().find(|i| pic.is_some() && i.pic == pic) } else { None });
        let badge = badge.filter(|_| &*self.page.kind == "maps").map_or("", |i| &i.badge);
        let beside = pic.zip(part).filter(|_| !roomy && below > 150.0 && w > 460.0 && self.lines_of(title, 41.0, w) == 1);
        if let Some((p, part)) = beside {
            let pic = land(p, badge, w * part, 100.0).tall();
            // (where not all of "4 players · 384 × 384 · Green land" fits in a line, each has its own)
            let beside = w * (1.0 - part) - 34.0;
            let one = |l: &str| if self.lines_of(l, 28.0, beside) > 1 { l.replace(" · ", "\n") } else { l.into() };
            let parted = text.lines().map(one).collect::<Vec<String>>().join("\n");
            let all: usize = parted.lines().map(|l| self.lines_of(l, 28.0, beside).max(1)).sum();
            let words = rich(if 38.0 * all as f32 <= below + 1.0 { &parted } else { text });
            let words = column(vec![words]).width(Len::Fill(1.0)).tall().align(Align::Stretch, Align::Center);
            let both = row(vec![pic, words]).gap(18.0).align(Align::Stretch, Align::Start).fill();
            return column(vec![head(title), both]).gap(10.0).plate(Plate::Panel).pad(6.0, 0.0);
        }
        if let Some(p) = pic.filter(|_| !roomy && w * 0.56 - 60.0 > word.max(200.0) && high > 200.0) {
            // low, but wide: the words beside the picture
            let mut words = vec![head(title).lines(2)];
            words.extend((!text.is_empty()).then(|| rich(text)));
            let words = scroll(name, column(words).gap(8.0).pad(4.0, 2.0)).width(Len::Fill(1.0)).tall();
            let pic = land(p, badge, w * 0.44, 100.0).tall();
            return column(vec![row(vec![pic, words]).gap(12.0).align(Align::Stretch, Align::Start).fill()]).plate(Plate::Panel).pad(-6.0, -4.0);
        }
        let pic = pic.map(|p| land(p, badge, 100.0, h).wide());
        let mut kids = vec![head(title).lines(2)];
        if !roomy {
            kids.splice(0..0, pic);
            if !text.is_empty() {
                kids.push(rich(text));
            }
            return column(vec![Node { ends: slot == "chat", ..scroll(name, column(kids).gap(8.0).pad(6.0, 4.0)) }.tall()]).plate(Plate::Panel).pad(-6.0, -4.0);
        }
        if !text.is_empty() {
            kids.push(if few { rich(text) } else { Node { ends: slot == "chat", ..scroll(name, column(vec![rich(text)])) } });
        }
        let words = column(kids).gap(8.0).pad(16.0, 8.0).fill();
        column(pic.into_iter().chain([words]).collect()).plate(Plate::Panel).pad(-4.0, -4.0)
    }

    /// The same beside a list: whoever goes from one to the next finds everything where it was, and only
    /// what there is to read moves.
    fn steady_story(&self, title: &str, text: &str, pic: Option<Pic>, (wide, high): (f32, f32)) -> Node {
        let own = id("story").at(id(title).0 as usize);
        let text = &*text.replace(" × ", "\u{a0}×\u{a0}");
        let badge = if &*self.page.kind == "maps" { self.page.parts.iter().find_map(|x| if let Body::Items(l) = &x.body { l.items.iter().find(|i| pic.is_some() && i.pic == pic) } else { None }) } else { None };
        let badge = badge.map_or("", |i| &i.badge);
        let place = |w: f32, h: f32| pic.map_or_else(space, |p| land(p, badge, w, h));
        let pictured = self.page.is_pictured();
        let words = |lines: Node| column(vec![lines, rich(text)]).gap(8.0);
        // a title of two lines, a window for the text, what is around them
        let left = (high - 92.0 - 2.0 * self.finger.max(64.0) - 76.0).min(self.h * 0.26).min(280.0);
        if left < if pictured { 110.0 } else { 0.0 } {
            // low: the words beside the picture, or below it where that is not wide either
            if pictured && wide > 520.0 && high > 200.0 {
                let words = scroll(own, words(head(title).lines(2)).pad(4.0, 2.0)).width(Len::Fill(1.0)).tall();
                let pic = place(1.0, 100.0).width(Len::Units((wide - 52.0) * 0.44)).tall();
                return column(vec![row(vec![pic, words]).gap(12.0).align(Align::Stretch, Align::Start).fill()]).plate(Plate::Panel).pad(-6.0, -4.0);
            }
            let h = (high * 0.4).max(90.0);
            let pic = pictured.then(|| place(100.0, h).wide().height(Len::Units(h)));
            let all = column(pic.into_iter().chain([words(head(title).lines(2).steady())]).collect()).gap(8.0).pad(6.0, 4.0);
            return column(vec![scroll(own, all).tall()]).plate(Plate::Panel).pad(-6.0, -4.0);
        }
        let words = column(vec![head(title).lines(2).steady(), scroll(own, rich(text))]).gap(8.0).pad(16.0, 8.0).fill();
        let pic = pictured.then(|| place(100.0, left).wide().height(Len::Units(left)));
        column(pic.into_iter().chain([words]).collect()).plate(Plate::Panel).pad(-4.0, -4.0)
    }

    fn low(&self) -> bool {
        self.h < 820.0
    }

    /// 200 % letters: every row counts.
    fn tiny(&self) -> bool {
        self.h < 640.0
    }

    fn small(&self) -> bool {
        self.w < 1250.0
    }

    /// What the columns leave, on each side.
    fn side(&self) -> f32 {
        ((self.w - WALL_WIDE) / 2.0).max(0.0) + if self.tiny() { 26.0 } else { 78.0 * column_of(self.w) + 6.0 }
    }

    /// Units between the columns.
    fn inner(&self) -> f32 {
        self.w - 2.0 * self.side()
    }

    /// Above the lintel: the cornice, and the land.
    fn sky(&self) -> f32 {
        match self.h {
            h if h >= 1060.0 => 88.0,
            h if h >= 960.0 => 62.0,
            h if h >= 820.0 => 34.0,
            h if h >= 640.0 => 8.0,
            _ => 0.0,
        }
    }

    /// The height of a control in the lintel.
    fn hold(&self) -> f32 {
        BLOCK.max(self.finger)
    }

    /// The lintel, with the name of the page and what is set for all of it.
    fn lintel(&self) -> f32 {
        let two = !self.page.note.is_empty() && !self.low();
        self.hold().max(if two { 100.0 } else { 0.0 }) + if self.tiny() { 10.0 } else if self.low() { 18.0 } else { 34.0 }
    }

    /// The help of what somebody is at has a plate in the plinth.
    fn explains(&self) -> bool {
        !self.low() && self.page.parts.iter().any(|p| matches!(p.body, Body::Explain(_)))
    }

    /// The plinth, with buttons as high as this in it.
    fn plinth(&self, high: f32) -> f32 {
        let least: f32 = if self.explains() { 116.0 } else if self.low() { 0.0 } else { 58.0 };
        if high > 0.0 { least.max(high + if self.low() { 14.0 } else { 30.0 }) } else { least }
    }

    /// Units for the page itself between lintel and plinth.
    fn body_h(&self, high: f32) -> f32 {
        self.h - self.sky() - self.lintel() - self.plinth(high) - 2.0 * self.air()
    }

    fn air(&self) -> f32 {
        if self.tiny() { 6.0 } else if self.low() { 10.0 } else { 16.0 }
    }

    /// Units the name of the page needs, with the way back.
    fn head_w(&self) -> f32 {
        let least = if self.small() { 0.0 } else { 300.0 };
        // (letters the fine font lacks come from a wider one)
        let one = |c: char| self.skin.wide(c.encode_utf8(&mut [0; 4])).max(if c > '\u{24f}' { 0.74 } else { 0.0 });
        let title = self.page.title.chars().map(one).sum::<f32>() * 62.0;
        // what stands below the name may be longer than it
        let told = if self.low() { 0.0 } else { (self.skin.wide(&self.page.note) * 27.0).min(self.inner() * 0.5) };
        title.max(told).max(least) + 190.0
    }

    /// The name of the page on its field, the way back beside it.
    fn head(&self) -> Node {
        let p = self.page;
        let high = self.hold();
        let mut kids = Vec::new();
        if let Some(word) = &p.back {
            let arrow = stack(vec![piece("back"), sign(Sign::Left, 40.0).anchor(0.46, 0.5)]).fill();
            kids.push(press(BACK, arrow).look("back").key(Action::Back).help(word).width(Len::Units(high.max(96.0))).height(Len::Units(high)));
        }
        let names = match () {
            _ if self.tiny() => vec![head(&p.title)],
            _ if self.low() || p.note.is_empty() => vec![title(&p.title).centered()],
            _ => vec![title(&p.title).centered().role(Role::Title), note(&p.note).centered()],
        };
        let least = if self.small() { 0.0 } else { 300.0 };
        let plate = column(names).gap(0.0).align(Align::Stretch, Align::Center).plate(Plate::Bar).least(least, high);
        kids.push(plate);
        row(kids).gap(20.0).align(Align::Center, Align::Start)
    }

    /// All of a page: what is set for the whole of it on the lintel, the body
    /// between the columns, buttons and the help on the plinth.
    fn whole(&self, right: Vec<Node>, body: Vec<Node>, foot: Vec<Node>, foot_h: f32) -> Node {
        let side = self.side();
        let mut top = vec![self.head()];
        if !right.is_empty() {
            top.push(row(right).gap(12.0).align(Align::Center, Align::End).wide());
        }
        let mut top = row(top).gap(20.0).align(Align::Center, Align::Between);
        // left and right stay in this row, also if something below is nearer
        top.group = true;
        let top = column(vec![top.fill()]).pad(side, 0.0).fill();
        let lintel = stack(vec![piece("lintel"), top]).width(Len::Fill(1.0)).height(Len::Units(self.lintel()));
        let body = column(body).gap(if self.tiny() { 6.0 } else { 12.0 }).fill().pad(side, self.air());
        let mut kids = vec![space().height(Len::Units(self.sky())), lintel, body];
        let plinth = self.plinth(foot_h);
        if plinth > 0.0 {
            kids.push(self.foot(foot, plinth));
        }
        let page = column(kids).gap(0.0).fill();
        let mut all = self.reads(&["land", "room", "foot", "things"]);
        if !self.low() {
            // (whoever walks there)
            all.extend(self.reads(&["crew"]));
        }
        if !self.low() && !self.small() {
            // where much of the wall stays free, a relief hangs
            let of = match &*self.page.kind {
                "ranked" | "duel" | "seasons" | "online" | "minds" | "mind" | "result" | "people" | "players" | "honours" => "ranked",
                "campaigns" | "campaign" | "briefing" | "options" | "topic" | "preset" | "presets" | "saves" | "replays" | "news" | "report" => "campaigns",
                _ => "free",
            };
            all.extend(self.reads(&["hall"]));
            all.push(picture(mark(&format!("hung.{of}")), 2.0, 2.0));
        }
        all.push(page);
        stack(all).fill().plate(Plate::Page).bleed()
    }

    /// So that the toolkit reads these pictures.
    fn reads(&self, files: &[&str]) -> Vec<Node> {
        files.iter().map(|f| picture(&*crate::sheet::file_name(self.skin.folk, f), 2.0, 2.0)).collect()
    }

    /// The plinth: whoever carries something, the help on its plate, buttons.
    fn foot(&self, buttons: Vec<Node>, high: f32) -> Node {
        let mut over = vec![piece("foot")];
        let lines = self.page.parts.iter().find_map(|p| if let Body::Explain(n) = p.body { Some(n) } else { None });
        if !self.low() {
            // they walk along its foot, before the stones and behind the plate
            over.push(at_walk(high));
        }
        let mut kids = Vec::new();
        let mut plated = false;
        if let Some(lines) = lines.filter(|_| self.explains()) {
            let mut inside = vec![explain(lines.clamp(1, 2)).wide()];
            let hints: f32 = self.page.hints.iter().map(|(_, w)| self.text_w(w) + 80.0).sum();
            if buttons.is_empty() && self.w > 1500.0 && self.w > 900.0 + 2.0 * hints {
                inside.extend(self.page.hints.iter().map(|(a, w)| hint(*a, w)));
            }
            let plate = row(inside).gap(20.0).plate(Plate::Bubble).least(0.0, 96.0);
            let plate = Node { pad: Sides::of(0.0, -8.0), ..plate };
            plated = true;
            let wide = if buttons.is_empty() { plate.width(Len::Fill(1.0)).most(1180.0, 0.0) } else { plate.wide() };
            kids.push(wide);
        }
        let alone = kids.is_empty();
        if !buttons.is_empty() {
            kids.push(if alone { turning(buttons).gap(10.0).align(Align::Center, Align::End).wide() } else { usual::in_a_row(buttons) });
        }
        let line = row(kids).gap(24.0).align(Align::Center, if alone { Align::End } else { Align::Center });
        // the plate stands on the ground, so that whoever is behind it does not go on his legs alone
        let mut line = column(vec![line.wide()]).align(Align::Stretch, if plated { Align::End } else { Align::Center }).fill();
        line.pad = Sides { left: self.side(), right: self.side(), top: 0.0, bottom: if plated { 10.0 } else if self.low() { 4.0 } else { 0.0 } };
        over.push(line);
        stack(over).width(Len::Fill(1.0)).height(Len::Units(high))
    }
}

/// The carriers' way along the foot of the plinth.
fn at_walk(high: f32) -> Node {
    let tall = high.clamp(70.0, 124.0);
    let mut n = piece("walk").height(Len::Units(tall)).anchor(0.0, 1.0);
    n.w = Len::Fill(1.0);
    n
}
