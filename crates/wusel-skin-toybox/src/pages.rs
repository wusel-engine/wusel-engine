//! How the pages are arranged. Four of them look like nothing else (start,
//! campaigns, one campaign, the places of a match); the rest, and whatever
//! comes later, follows `usual`.

use crate::{
    Toybox,
    looks::{Dress, Game, color, folk_name, game, person},
    pieces::{self, AIR, FOOT_ALL, RIM},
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
    theme::{Plate, Role, ink_on},
};

const INK: Color = [0x1b, 0x12, 0x36, 255];
/// Least height of a block of its own.
const BLOCK: f32 = 84.0;
/// One line below a tile, on any screen.
const LINE_H: f32 = 35.0;
/// So much room is worth putting the builder beside the last buttons.
const BESIDE: f32 = 620.0;

pub fn arrange(skin: &Toybox, page: &Page, room: &Room) -> Node {
    let b = Build { skin, page, w: room.w, h: room.h, finger: room.finger, room };
    let own = match &*page.kind {
        "start" => b.start(),
        "campaigns" => b.campaigns(),
        "campaign" => b.campaign(),
        "people" | "free" => b.places(),
        "choose" | "seat" | "message" | "behind" => Some(b.sheet()),
        _ => None,
    };
    let mut n = own.unwrap_or_else(|| b.usual());
    held(&mut n, false);
    n
}

/// A control that stands alone gets a piece of its own around it: with one
/// person there is no ring, the piece turns white. And blocks are never
/// lower than their corners need.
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
    skin: &'a Toybox,
    page: &'a Page,
    /// Units.
    w: f32,
    h: f32,
    finger: f32,
    room: &'a Room,
}

mod party;
mod special;
mod usual;

// ---- small things ----

fn solid(c: Color, radius: f32) -> Node {
    let mut n = picture("toy.white", 1.0, 1.0).fill();
    if let Kind::Picture { tint, radius: r, .. } = &mut n.kind {
        (*tint, *r) = (Tone::Is(c), radius);
    }
    n
}

/// A drawing in two layers, one of them in somebody's colour.
fn layers(name: &str, c: Color, w: f32, h: f32) -> Node {
    let own = picture(&*format!("{name}.own"), w, h).tone(Tone::Is(c));
    stack(vec![own, picture(name, w, h)]).width(Len::Units(w)).height(Len::Units(h))
}

fn bust(d: Dress, h: f32) -> Node {
    let w = h * pieces::BUST.0 / pieces::BUST.1;
    layers(&pieces::bust_name(folk_name(d.folk), false), color(d.color), w, h)
}

fn bust_in(folk: &str, c: Color, h: f32) -> Node {
    let w = h * pieces::BUST.0 / pieces::BUST.1;
    layers(&pieces::bust_name(folk, false), c, w, h)
}

/// At this place in a stack that is as large as `all`.
fn at(n: Node, (x, y, w, h): (f32, f32, f32, f32), all: (f32, f32)) -> Node {
    let part = |x: f32, rest: f32| if rest.abs() < 0.01 { 0.0 } else { x / rest };
    n.width(Len::Units(w)).height(Len::Units(h)).anchor(part(x, all.0 - w), part(y, all.1 - h))
}

/// A settler with its feet at `x`, `y` of a stack, `h` high.
fn settler(name: &str, c: Color, (x, y, h): (f32, f32, f32), all: (f32, f32)) -> Node {
    let w = h * pieces::WHOLE.0 / pieces::WHOLE.1;
    at(layers(name, c, w, h), (x - w * 0.5, y - h * 0.982, w, h), all)
}

/// The hexagon of a game with its number.
fn token(badge: &str, size: f32) -> Option<Node> {
    let g: Game = game(badge)?;
    let hex = picture("toy.token", size, size).tone(Tone::Is(g.color));
    let number = note(badge).centered().tone(Tone::Is(g.ink)).width(Len::Units(size)).anchor(0.5, 0.5);
    Some(stack(vec![hex, number]).width(Len::Units(size)).height(Len::Units(size)))
}

/// The same in white, to stand out from the game's own colour.
fn white_token(badge: &str, size: f32) -> Option<Node> {
    let g: Game = game(badge)?;
    let ink = if g.ink == WHITE { g.color } else { INK };
    let number = note(badge).centered().tone(Tone::Is(ink)).width(Len::Units(size)).anchor(0.5, 0.5);
    Some(stack(vec![picture("toy.token", size, size), number]).width(Len::Units(size)).height(Len::Units(size)))
}

/// One token per game, or the letters as they are.
fn tokens(badge: &str, size: f32) -> Vec<Node> {
    let known: Option<Vec<Node>> = badge.split_whitespace().map(|b| token(b, size)).collect();
    match known {
        Some(all) => all,
        None => vec![label(badge).tone(Tone::Accent)],
    }
}

/// A sign of this skin, or one of the toolkit's, in the colour of the text.
enum Mark {
    Own(&'static str),
    Usual(Sign),
}

impl Mark {
    fn node(self, size: f32) -> Node {
        match self {
            Mark::Own(name) => picture(&*format!("toy.sign.{name}"), size, size).tone(Tone::Ink),
            Mark::Usual(s) => sign(s, size),
        }
    }
}

/// What the application says, unless there is a better picture for it here.
fn mark(i: &Item) -> Option<Mark> {
    const OWN: [(&str, &str); 34] = [
        ("editor", "hammer"),
        ("quit", "door"),
        ("leave", "door"),
        ("online", "net"),
        ("saves", "disk"),
        ("replays", "film"),
        ("library", "book"),
        ("sources", "book"),
        ("honours", "cup"),
        ("ranked", "cup"),
        ("chains", "chain"),
        ("to-chains", "chain"),
        ("book", "book"),
        ("to-book", "book"),
        ("extra", "heart"),
        ("credits", "people"),
        ("people", "people"),
        ("together", "people"),
        ("join", "people"),
        ("invite", "people"),
        ("play", "play"),
        ("begin", "play"),
        ("load", "play"),
        ("take", "play"),
        ("watch", "film"),
        ("maps", "map"),
        ("edit", "hammer"),
        ("new", "hammer"),
        ("folder", "folder"),
        ("files", "folder"),
        ("presets", "shield"),
        ("numbers", "anvil"),
        ("balance", "anvil"),
        ("controls", "keys"),
    ];
    if i.locked {
        return Some(Mark::Usual(Sign::Lock));
    }
    let own = OWN.iter().find(|o| id(o.0) == i.id && i.sign != Some(Sign::Check));
    own.map(|o| Mark::Own(o.1)).or(i.sign.map(Mark::Usual))
}

/// A block with a sign and a name: everything that can be done.
fn button(i: &Item) -> Node {
    let large = i.rank == Rank::Main;
    let mut kids = Vec::new();
    if let Some(p) = i.pic {
        kids.push(framed(p, 96.0, 60.0).spare());
    }
    kids.extend(tokens_of(i, 44.0));
    kids.extend(mark(i).map(|m| m.node(if large { 40.0 } else { 34.0 })));
    let name = label(&i.name).role(if large { Role::Head } else { Role::Label }).lines(2);
    let mut names = vec![name];
    if !i.note.is_empty() {
        names.push(note(&i.note).lines(3));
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

fn tokens_of(i: &Item, size: f32) -> Vec<Node> {
    if i.badge.is_empty() { Vec::new() } else { tokens(&i.badge, size) }
}

/// A picture with round corners.
fn framed(p: Pic, w: f32, h: f32) -> Node {
    let mut n = picture(p, w, h);
    if let Kind::Picture { radius, .. } = &mut n.kind {
        *radius = 14.0;
    }
    n
}

/// Something chosen in a list, to be seen under the white of the focus too.
fn dot(on: bool) -> Option<Node> {
    on.then(|| solid([0xff, 0xc4, 0x19, 255], 9.0).width(Len::Units(18.0)).height(Len::Units(18.0)))
}

/// An item as one line. `marks`: something in this list is chosen, so all
/// lines keep a place for the dot. `turns`: its name may go on below.
fn line(i: &Item, chosen: bool, marks: bool, turns: bool, columns: &[Head]) -> Node {
    let mut kids: Vec<Node> = Vec::new();
    if marks {
        kids.push(dot(chosen).unwrap_or_else(|| space().width(Len::Units(18.0)).height(Len::Units(18.0))));
    }
    kids.extend(tokens_of(i, 44.0));
    if let Some(p) = i.pic {
        kids.push(if i.map { framed(p, 84.0, 52.0).fitted(Fit::Land) } else { framed(p, 74.0, 46.0) }.spare());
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
    kids.extend(mark(i).map(|m| m.node(32.0)));
    // (behind the sign, which would push them aside)
    kids.extend(cells);
    let mut n = press(i.id, row(kids).gap(16.0)).plate(Plate::Row).chosen(chosen);
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    if marks {
        n.pad.left = -16.0;
    }
    n.help(help_of(i))
}

fn lines(l: &Items) -> Node {
    let (items, chosen, columns) = (l.items.clone(), l.chosen, l.columns(f32::MAX));
    let mut n = rows(l.id, items.len(), 74.0, move |i| line(&items[i], chosen == Some(i), chosen.is_some(), false, &columns)).gap(4.0);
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

/// Colours of a card's room and lip.
#[derive(Clone, Copy)]
struct Ground {
    room: Color,
    lip: Option<Color>,
    ink: Color,
}

const PLAIN: Ground = Ground { room: [0x4a, 0x3b, 0x80, 255], lip: None, ink: WHITE };

fn ground(badge: &str) -> Ground {
    game(badge).map_or(PLAIN, |g| Ground { room: g.color, lip: Some(g.shade), ink: g.ink })
}

fn shaded(c: Color) -> Color {
    let k = |v: u8| (v as f32 * 0.68) as u8;
    [k(c[0]), k(c[1]), k(c[2]), 255]
}

/// What stands in a card, and its coloured lip over the card's own.
fn card(id: impl Into<Id>, lip: Option<Color>, inside: Node) -> Node {
    let deep = pieces::CARD.deep;
    let mut over = vec![column(vec![inside.fill()]).pad(9.0, 0.0).fill()];
    // the column ends above the lip
    over[0].pad = Sides { left: 9.0, right: 9.0, top: 9.0, bottom: 6.0 + deep };
    if let Some(c) = lip {
        let (w, h) = (pieces::CARD.r, pieces::CARD.r + deep);
        let end = |name: &str| picture(name, w, h).tone(Tone::Is(c));
        // under the ends, so that there is no seam
        let middle = row(vec![solid(c, 0.0).wide().height(Len::Units(deep))]).pad(w - 3.0, 0.0);
        over.push(middle.width(Len::Fill(1.0)).height(Len::Units(deep)).anchor(0.0, 1.0));
        let strip = row(vec![end("toy.lip.left"), space().wide(), end("toy.lip.right")]).align(Align::End, Align::Start).gap(0.0);
        over.push(strip.width(Len::Fill(1.0)).height(Len::Units(h)).anchor(0.0, 1.0));
    }
    let mut n = press(id, stack(over)).plate(Plate::Card);
    // to the rim: the plate keeps things farther away
    n.pad = Sides { left: RIM - 14.0, right: RIM - 14.0, top: AIR + RIM - 19.0, bottom: RIM - 26.0 };
    n
}

fn round(color: Color, s: Node, size: f32) -> Node {
    stack(vec![solid(INK, size), solid(color, size).width(Len::Units(size - 8.0)).height(Len::Units(size - 8.0)).anchor(0.5, 0.5), s.anchor(0.5, 0.5)])
        .width(Len::Units(size))
        .height(Len::Units(size))
}

/// A tile: who or what it is about on the colour of its game, and its name.
/// `noted`: its note is shown elsewhere on the page. `most`: lines for the
/// names, the same for all tiles of a list. `short`: without
/// what is before the colon.
fn tile(i: &Item, chosen: bool, who: Option<Dress>, noted: bool, (most, short): (usize, bool)) -> Node {
    // what is before the colon is said by the settler and on the large card
    let named = if short { i.name.rsplit(": ").next().unwrap_or(&i.name) } else { &i.name };
    let g = ground(&i.badge);
    let mut over = vec![match i.pic.filter(|_| who.is_none()) {
        Some(p) => framed(p, 1.0, 1.0).fill(),
        None => solid(if i.locked || i.sign == Some(Sign::Lock) { PLAIN.room } else { g.room }, 18.0),
    }];
    let locked = i.locked || i.sign == Some(Sign::Lock);
    if let Some(d) = who {
        let mut b = bust(d, 112.0).anchor(0.5, 1.0);
        b.off = locked;
        over.push(b);
    } else if i.pic.is_none()
        && let Some(m) = mark(i)
    {
        over.push(m.node(64.0).tone(Tone::Is(g.ink)).anchor(0.5, 0.45));
    }
    if !i.badge.is_empty() {
        let t = white_token(&i.badge, 52.0).unwrap_or_else(|| {
            let known: Option<Vec<Node>> = i.badge.split_whitespace().map(|b| token(b, 46.0)).collect();
            match known {
                Some(all) => row(all).gap(0.0),
                None => row(vec![note(&i.badge).tone(Tone::Is(INK))]).pad(10.0, 2.0).plate(Plate::Field),
            }
        });
        over.push(at_corner(t, 0.0));
    }
    let done = color(pieces::GREEN);
    match i.sign {
        _ if locked => over.push(at_corner(round(WHITE, sign(Sign::Lock, 28.0).tone(Tone::Is(INK)), 48.0), 1.0)),
        Some(Sign::Check) => over.push(at_corner(round(done, sign(Sign::Check, 30.0).tone(Tone::Is(INK)), 48.0), 1.0)),
        _ => {}
    }
    if let Some(p) = i.progress.filter(|_| !locked) {
        over.push(column(vec![progress(p).wide()]).pad(10.0, 7.0).wide().anchor(0.0, 1.0));
    }
    let name = label(named).lines(most as u16).centered().height(Len::Units(most as f32 * LINE_H));
    let mut n = card(i.id, g.lip.filter(|_| !locked), column(vec![stack(over).fill(), name]).gap(2.0)).chosen(chosen);
    (n.hold, n.first, n.off) = (i.hold, i.first, i.locked);
    let help = if i.help.is_empty() && !noted { &i.note } else { &i.help };
    if short && !noted { n.help(&format!("{}. {help}", i.name)) } else { n.help(help) }
}

fn at_corner(n: Node, side: f32) -> Node {
    let mut c = column(vec![n]).pad(6.0, 6.0).width(Len::Fit).anchor(side, 0.0);
    c.h = Len::Fit;
    c
}

/// Around things that belong together, on an ink block of their own.
fn pill(kids: Vec<Node>) -> Node {
    row(kids).plate(Plate::Button).pad(-8.0, -5.0).gap(16.0).least(0.0, BLOCK)
}

/// In a purple tray: many things of one kind.
fn tray(kids: Vec<Node>) -> Node {
    column(kids).plate(Plate::Panel)
}

fn pick(k: &Pick) -> Node {
    let names: Vec<&str> = k.names.iter().map(|n| &**n).collect();
    let mut control = if k.tabs { tabs(k.id, &names, k.at) } else { options(&names, k.at).id(k.id) }.help(&k.help);
    control.key = k.key;
    if k.name.is_empty() || k.tabs {
        return Node { pad: Sides::of(-20.0, -5.0), ..control.plate(Plate::Button).least(0.0, BLOCK) };
    }
    let mut n = pill(vec![label(&k.name), control.least(0.0, 60.0)]);
    n.pad = Sides { left: 4.0, right: -20.0, top: -5.0, bottom: -5.0 };
    Node { holds: true, ..n }
}

fn search(b: &Body) -> Option<Node> {
    let Body::Search { id, text, hint } = b else { return None };
    let f = field(text, hint, 40).id(*id).key(Action::Search).least(300.0, BLOCK).plate(Plate::Button);
    Some(Node { pad: Sides::of(-14.0, -5.0), ..f })
}

impl Build<'_> {
    /// What a card with words about something needs at least.
    fn story_least(&self) -> f32 {
        2.0 * self.finger.max(64.0) + 50.0
    }

    /// Words about what is chosen, on a card of about this height. Where
    /// that is little, the picture goes with the words when they are read on.
    fn story(&self, slot: &str, title: &str, text: &str, pic: Option<Pic>, high: f32) -> Node {
        if slot == "story" && self.page.is_steady() {
            return self.steady_story(title, text, pic, high);
        }
        let name = id("story").at(slot.len());
        // a title of two lines, a window for the text, what is around them
        let left = high - 92.0 - 2.0 * self.finger.max(64.0) - 76.0;
        let roomy = left > if pic.is_some() { 150.0 } else { 0.0 };
        // of the map that somebody is making nothing is missing. It has what a few words leave;
        // where there are more they are scrolled to, and it has all but its name
        let made = matches!(self.page.part("main"), Some(Body::Options(_)));
        let few = high - 96.0 - 38.0 * text.lines().count().max(1) as f32;
        let h = match () {
            _ if roomy => (self.h * 0.26).min(280.0).min(left),
            _ if made && few > high * 0.5 => few.min(high * 0.62).max(90.0),
            _ if made => (high - 96.0).max(90.0),
            _ => (high * 0.4).max(90.0),
        };
        let pic = pic.map(|p| {
            let mut n = framed(p, 100.0, h).wide();
            if let (Kind::Picture { fit, .. }, true) = (&mut n.kind, made) {
                *fit = Fit::Whole;
            }
            n
        });
        let mut kids = vec![head(title).lines(2)];
        if !roomy {
            kids.splice(0..0, pic);
            if !text.is_empty() {
                kids.push(rich(text));
            }
            return column(vec![Node { ends: slot == "chat", ..scroll(name, column(kids).gap(8.0).pad(8.0, 4.0)) }.tall()]).plate(Plate::Card);
        }
        if !text.is_empty() {
            kids.push(Node { ends: slot == "chat", ..scroll(name, column(vec![rich(text)])) });
        }
        let words = column(kids).gap(8.0).pad(14.0, 6.0).fill();
        column(pic.into_iter().chain([words]).collect()).plate(Plate::Card)
    }

    /// The same beside a list: whoever goes from one to the next finds everything where it was, and only
    /// what there is to read moves.
    fn steady_story(&self, title: &str, text: &str, pic: Option<Pic>, high: f32) -> Node {
        let own = id("story").at(id(title).0 as usize);
        let how = if ["maps", "library", "plans"].contains(&&*self.page.kind) { Fit::Land } else { Fit::Cover };
        let place = |h: f32| pic.map_or_else(space, |p| framed(p, 100.0, h).fitted(how)).wide().height(Len::Units(h));
        let pictured = self.page.is_pictured();
        // a title of two lines, a window for the text, what is around them
        let left = (high - 92.0 - 2.0 * self.finger.max(64.0) - 76.0).min(self.h * 0.26).min(280.0);
        let name = head(title).lines(2).steady();
        if left < if pictured { 110.0 } else { 0.0 } {
            let pic = pictured.then(|| place((high * 0.4).max(90.0)));
            let all = column(pic.into_iter().chain([name, rich(text)]).collect()).gap(8.0).pad(8.0, 4.0);
            return column(vec![scroll(own, all).tall()]).plate(Plate::Card);
        }
        let words = column(vec![name, scroll(own, rich(text))]).gap(8.0).pad(14.0, 6.0).fill();
        column(pictured.then(|| place(left)).into_iter().chain([words]).collect()).plate(Plate::Card)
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

    fn margin(&self) -> (f32, f32) {
        let x = if self.w >= 1890.0 { 44.0 } else { 20.0 };
        (x, if self.h >= 1000.0 { 28.0 } else if self.tiny() { 6.0 } else { 12.0 })
    }

    /// The name of the page on a block that leads back.
    fn head(&self) -> Node {
        let p = self.page;
        let names = match () {
            _ if self.tiny() => column(vec![head(&p.title)]).gap(0.0),
            _ if p.note.is_empty() => column(vec![title(&p.title)]).gap(0.0),
            // no second line where there is little height
            _ if self.low() => row(vec![title(&p.title), note(&p.note).spare()]).gap(18.0),
            // (more than one line only where one would stick out; no text is smaller than 27 units on the usual screen,
            // whatever the theme says: `Screen::least`)
            _ => {
                let long = self.skin.wide(&p.note) * 27.0 > self.w - 2.0 * self.margin().0 - 130.0;
                column(vec![title(&p.title), note(&p.note).lines(if long { 3 } else { 1 })]).gap(0.0)
            }
        };
        let names = names.width(Len::Fill(1.0));
        let Some(word) = &p.back else {
            return row(vec![names]).plate(Plate::Button).width(Len::Fit);
        };
        let arrow = stack(vec![solid(color(pieces::LIP), 99.0), sign(Sign::Left, 30.0).tone(Tone::Is(WHITE)).anchor(0.4, 0.5)]);
        let arrow = arrow.width(Len::Units(56.0)).height(Len::Units(56.0));
        let n = press(BACK, row(vec![arrow, names]).gap(18.0)).key(Action::Back).help(word);
        let mut n = n.plate(Plate::Button);
        n.pad = Sides { left: -10.0, ..Sides::default() };
        n
    }

    /// The head, and what is set for the whole page beside it.
    fn top(&self, right: Vec<Node>) -> Node {
        // on a low screen it stays one row: rather without the note
        let line = if self.low() { row } else { turning };
        let mut kids = vec![self.head()];
        if !right.is_empty() {
            kids.push(line(right).gap(12.0).align(Align::Center, Align::End).wide());
        }
        let mut n = line(kids).gap(20.0).align(Align::Center, Align::Between);
        // left and right stay in this row, also if something below is nearer
        n.group = true;
        n
    }

    fn whole(&self, kids: Vec<Node>) -> Node {
        let (x, y) = self.margin();
        let gap = if self.tiny() { 6.0 } else { self.skin.theme.gap };
        let all = column(kids).gap(gap).fill().most(self.skin.theme.page_width.max(self.w * 0.9), 0.0);
        column(vec![all]).align(Align::Center, Align::Start).fill().pad(x, y)
    }

    /// Somebody who explains what everybody looks at. Always there, so that
    /// nothing jumps; without room the toolkit shows the help beside things.
    /// `wide`: room for it, which may be a part of a row.
    fn helper(&self, wide: f32) -> Option<Node> {
        let lines = self.page.parts.iter().find_map(|p| if let Body::Explain(n) = p.body { Some(n) } else { None })?;
        if self.low() {
            return None;
        }
        let who = picture("toy.guide", pieces::GUIDE.0, pieces::GUIDE.1);
        let mut kids = vec![who, explain(lines.max(2)).wide()];
        let hints: f32 = self.page.hints.iter().map(|(_, w)| self.text_w(w) + 80.0).sum();
        if self.w > 1500.0 && wide > 560.0 + hints {
            kids.extend(self.page.hints.iter().map(|(a, w)| hint(*a, w)));
        }
        let mut n = row(kids).plate(Plate::Row).gap(20.0);
        n.pad = Sides { left: -10.0, right: 0.0, top: -4.0, bottom: -5.0 };
        Some(n)
    }

    /// The name of the game, as a picture if it is the one drawn.
    fn crown(&self) -> Node {
        let s = self.skin;
        if s.logo > 0.0 && *self.page.title == *s.name {
            let k = if self.h < 700.0 { 0.6 } else if self.low() { 0.72 } else { 0.95 };
            return picture("toy.logo", s.logo * k, pieces::LOGO_H * k);
        }
        self.head()
    }
}
