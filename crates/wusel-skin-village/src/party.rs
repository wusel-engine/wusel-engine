// SPDX-License-Identifier: GPL-3.0-or-later
//! Everybody who plays together, at the meeting place of the village: whoever
//! is at this screen stands on a stone with a banner in their colour, guests
//! from elsewhere have put up a tent. The place never grows, whoever comes.

use crate::{
    color::{CREAM, GOLD},
    measure::*,
};
use wusel_ui::{
    draw::Color,
    node::*,
    party::{self, Guest, House, Party, Stand},
    screen::Room,
    theme::{Plate, Role, ink_on},
};

/// The colours of which there is a figure, in the order of the pictures
/// (`art/menu/village/camp.py`): those a player can have.
const FOLK: [[u8; 3]; 20] = [
    [240, 21, 21], [69, 62, 210], [0, 200, 54], [250, 238, 0], [190, 75, 255], [253, 160, 36], [33, 197, 181], [230, 255, 255], [255, 128, 190], [146, 84, 40],
    [160, 222, 96], [112, 128, 144], [150, 200, 255], [128, 0, 48], [24, 96, 48], [24, 32, 112], [216, 188, 140], [128, 128, 24], [96, 32, 120], [48, 44, 48],
];
/// Of one picture, at the size it has on the village: width, height, and
/// where the feet are.
const CELL: (f32, f32) = (117.3, 102.0);
const FOOT: (f32, f32) = (51.0, 79.5);
/// The middle of the banner's cloth, from the feet.
const CLOTH: (f32, f32) = (-27.0, -26.0);
/// Of the pictures of whoever sits at the table, and where the number is.
/// Tall ones reach over [`Table::top`].
const SEATED: (f32, f32) = (150.0, 250.0);
const SEATED_OVER: f32 = 50.0;
const SEATED_BACK: f32 = 112.0;
/// Letters of what stands below somebody, the smallest of them, how much narrower they are than
/// [`wide`] says, and what is left free beside them.
const NAME: f32 = 27.0;
const LEAST: f32 = 23.3;
const NARROW: f32 = 0.98;
const SIDE: f32 = 6.0;

/// The figure of somebody: in the colour they have chosen, else that of their
/// place (`seat.…` in the theme file has the same ones).
fn folk(g: &Guest) -> usize {
    g.chosen.map_or(g.seat % 12, |(_, c)| nearest(c))
}

/// The figure whose colour is most like this one.
fn nearest(c: Color) -> usize {
    let far = |f: &[u8; 3]| f.iter().zip(&c).map(|(a, b)| (i32::from(*a) - i32::from(*b)).pow(2)).sum::<i32>();
    (0..FOLK.len()).min_by_key(|i| far(&FOLK[*i])).unwrap_or(0)
}

/// Things at places in units, on a ground of a fixed size.
struct Ground {
    w: f32,
    h: f32,
    /// How large names and boards are written.
    size: f32,
    kids: Vec<Node>,
}

/// What is written so large.
fn role(size: f32) -> Role {
    if size > NAME { Role::Body } else { Role::Note }
}

impl Ground {
    /// `n` with its upper left corner here, moved inside if it sticks out.
    fn put(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let part = |at: f32, all: f32, one: f32| if all - one < 0.5 { 0.0 } else { (at / (all - one)).clamp(0.0, 1.0) };
        self.kids.push(n.width(Len::Units(w)).height(Len::Units(h)).anchor(part(x, self.w, w), part(y, self.h, h)));
    }

    /// A figure, a tent or an empty place with its feet here.
    fn stand(&mut self, picture_: &str, x: f32, y: f32, k: f32) {
        let (w, h) = (CELL.0 * k, CELL.1 * k);
        self.put(picture(&*format!("village.{picture_}"), w, h), x - FOOT.0 * k, y - FOOT.1 * k, w, h);
    }

    /// Somebody at this screen, their number on the banner.
    fn guest(&mut self, g: &Guest, x: f32, y: f32, k: f32) {
        let n = folk(g);
        self.stand(&format!("folk{n}"), x, y, k);
        let [r, gr, b] = FOLK[n];
        let number = label(&(g.seat + 1).to_string()).role(Role::Note).tone(Tone::Is(ink_on([r, gr, b, 255]))).centered().lines(1);
        self.put(number.wide(), x + CLOTH.0 * k - 26.0, y + CLOTH.1 * k - 17.0, 52.0, 34.0);
    }

    /// A whole name below somebody: on one line, or on two that are no wider
    /// than the place. Returns how far it reaches to the right.
    fn name(&mut self, g: &Guest, x: f32, y: f32, step: f32) -> f32 {
        let extra = 2.0 * SIDE + 30.0;
        let one = wide(&g.name, self.size) * NARROW + extra;
        let two = halved(&g.name, self.size).map(|w| w * 1.02 + 2.0 * SIDE + 4.0);
        if let Some(w) = two.filter(|w| one > 2.0 * step - 12.0 && *w <= step + 8.0) {
            // (what they play with only if there is room for it, too)
            let (w, signed) = if w + 30.0 <= step + 8.0 { (w + 30.0, true) } else { (w, false) };
            let mut kids = vec![note(&g.name).role(role(self.size)).tone(Tone::Is(CREAM)).centered().lines(2).wide()];
            if signed {
                kids.insert(0, sign(g.sign, 24.0).tone(Tone::Is(GOLD)));
            }
            self.put(row(kids).gap(6.0).align(Align::Center, Align::Start).look("name").pad(SIDE - 8.0, 0.0), x - w / 2.0, y, w, self.size * 2.0 + 10.0);
            return x + w / 2.0;
        }
        let most = 2.0 * step - 12.0;
        self.words(&g.name, Some((g.sign, GOLD)), x, y, most);
        (x + one.min(most) / 2.0).max(one.min(most))
    }

    /// Words on a small dark board, their middle here; `most` wide.
    fn words(&mut self, text: &str, before: Option<(Sign, Color)>, x: f32, y: f32, most: f32) {
        let extra = 2.0 * SIDE + if before.is_some() { 30.0 } else { 0.0 };
        // (names get smaller before they end early)
        let text = short(text, if self.size > NAME { self.size } else { LEAST }, (most - extra) / NARROW, 1);
        let w = (wide(&text, self.size) * NARROW + extra).min(most);
        let mut kids: Vec<Node> = before.into_iter().map(|(s, c)| sign(s, 24.0).tone(Tone::Is(c))).collect();
        kids.push(note(&text).role(role(self.size)).tone(Tone::Is(CREAM)).centered().lines(1).wide());
        self.put(row(kids).gap(6.0).look("name").pad(SIDE - 8.0, 0.0), x - w / 2.0, y, w, self.size + 5.0);
    }
}

/// A small sign on a dark ground: what somebody plays with, below their
/// banner, or how it is going at a tent.
fn small(s: Sign, c: Color) -> Node {
    row(vec![sign(s, 18.0).tone(Tone::Is(c))]).align(Align::Center, Align::Center).look("name").pad(-2.0, 0.0)
}

fn state(h: &House) -> Option<(Sign, Color)> {
    let c = match h.stand {
        Stand::There => return None,
        Stand::Ready => [150, 214, 110, 255],
        Stand::Loading | Stand::Away => CREAM,
        Stand::Lost => [255, 170, 110, 255],
    };
    h.stand.sign().map(|s| (s, c))
}

/// The meeting place of the village, `w` by `h` units large.
pub fn camp(p: &Party, w: f32, h: f32) -> Node {
    let mut g = Ground { w, h, size: NAME, kids: Vec::new() };
    let k = (h / 280.0).min(w / 844.0);
    if p.here.len() <= 4 && p.afar.is_empty() {
        few(p, &mut g, k);
    } else {
        many(p, &mut g, k);
    }
    whole(p, g)
}

fn whole(p: &Party, g: Ground) -> Node {
    let names: Vec<String> = p.here.iter().map(|g| g.name.to_string()).chain(p.afar.iter().map(House::label)).collect();
    let help = if names.len() > 1 { format!("{}. {}", names.join(", "), p.help) } else { p.help.to_string() };
    press(p.id, stack(g.kids).fill()).help(&help).width(Len::Units(g.w)).height(Len::Units(g.h)).rim(Default::default())
}

/// A board that says what a press does, red while somebody is there. Letters get smaller before
/// words are left out.
fn board(g: &mut Ground, text: &str, x: f32, y: f32, most: f32) {
    let text = short(text, LEAST, most - 40.0, 1);
    let w = (wide(&text, g.size) * 1.04 + 40.0).min(most);
    g.put(row(vec![label(&text).centered().lines(1).wide()]).plate(Plate::Tab), x - w / 2.0, y, w, g.size + 17.0);
}

/// The same with a second line for what is too long for one.
fn tall_board(g: &mut Ground, text: &str, x: f32, y: f32, most: f32) {
    if wide(text, LEAST) * 1.04 + 40.0 <= most {
        return board(g, text, x, y, most);
    }
    let text = short(text, g.size, most - 40.0, 2);
    g.put(row(vec![label(&text).centered().lines(2).wide()]).plate(Plate::Tab), x - most / 2.0, y, most, 2.0 * g.size + 24.0);
}

/// Up to four, large and with their whole names, then a free place.
fn few(p: &Party, g: &mut Ground, k: f32) {
    // (the fire burns between the fourth and the fifth place)
    let step = if p.here.len() < 3 { 190.0 } else { 140.0 } * k;
    let at = |i: usize| (104.0 * k + i as f32 * step, 164.0 * k + (i % 2) as f32 * (30.0 * k).max(36.0));
    let n = p.here.len();
    // one or two have room for larger letters
    g.size = if n < 3 && k >= 0.99 { 32.0 } else { NAME };
    // whoever is in front is drawn last
    for even in [0, 1] {
        for (i, x) in p.here.iter().enumerate().filter(|x| x.0 % 2 == even) {
            g.guest(x, at(i).0, at(i).1, 1.34 * k);
        }
    }
    // where the next ones can stand
    for i in n..p.places.min(4.max(n + 1)) {
        let (x, y) = at(i);
        g.stand("place", x, y, 1.34 * k);
    }
    let mut right = 0.0;
    for (i, x) in p.here.iter().enumerate() {
        right = g.name(x, at(i).0, at(i).1 + 24.0 * k, step);
    }
    if n < p.places {
        let (x, y) = at(n);
        let half = (wide(&p.join, g.size) * 1.04 + 40.0).min(2.0 * step) / 2.0;
        // beside a long name, not below it
        let x = if n % 2 == 0 { x } else { x.max(right + 8.0 + half) };
        board(g, &p.join, x, y + 22.0 * k, 2.0 * step);
    }
}

/// Twelve places in two rows that never move, and tents beside them.
fn many(p: &Party, g: &mut Ground, k: f32) {
    // (the letters keep their size where the village is small)
    let (step, line) = (92.0 * k, g.h - 80.0 - 93.0 * k);
    let half = p.places.div_ceil(2).max(1);
    let at = |s: usize| ((48.0 * k) + (s % half) as f32 * step, 80.0 * k + (s / half) as f32 * line);
    let need = |name: &str, size: f32| wide(name, size) * NARROW + 2.0 * SIDE;
    for s in 0..p.places {
        let (x, y) = at(s);
        match p.at(s) {
            Some(x_) => g.guest(x_, x, y, k),
            None => g.stand("place", x, y, k),
        }
    }
    for x in &p.here {
        let (cx, y) = at(x.seat);
        // a name goes on into the room its neighbours leave, if need be more to one side, then it
        // ends early; everybody has their number, so less than three letters say nothing
        let beside = |s: usize| step - p.at(s).map_or(0.0, |x_| need(&x_.name, NAME).min(step - 1.0)) / 2.0;
        let from = if x.seat % half > 0 { cx - beside(x.seat - 1) } else { 0.0 };
        // (the last one has the fire beside them)
        let to = cx + if x.seat % half + 1 < half { beside(x.seat + 1) } else { step / 2.0 + 6.0 };
        // (a hair too wide is better than a name cut off)
        let most = to - from + 3.0;
        if need(&x.name, LEAST) <= most || need("Mia…", NAME) <= most {
            let w = need(&x.name, NAME).min(most);
            g.words(&x.name, None, cx.min(to + 1.5 - w / 2.0).max(from - 1.5 + w / 2.0), y + 13.0 * k, most);
        }
        g.put(small(x.sign, CREAM), cx + CLOTH.0 * k - 15.0, y - 10.0 * k, 30.0, 20.0);
    }
    let left = half as f32 * step;
    let (houses, more) = p.afar_shown(if p.afar.len() <= 4 { 4 } else { 3 });
    let tents = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(i, j): (f32, f32)| (g.w - (178.0 - 119.0 * i) * k, 76.0 * k + line * j));
    for (n, at) in tents.iter().enumerate().take(houses.len()) {
        g.stand(&format!("tent{n}"), at.0, at.1, 0.9 * k);
    }
    let most = 118.0 * k;
    for (x, at) in houses.iter().zip(tents) {
        let plus = match x.people.len().saturating_sub(1) {
            0 => String::new(),
            n => format!(" +{n}"),
        };
        let whole = need(&format!("{}{plus}", x.name), LEAST) <= most + 6.0;
        let name = if whole { x.name.to_string() } else { short(&x.name, LEAST, (most - 2.0 * SIDE) / NARROW - wide(&plus, LEAST), 1) };
        g.words(&format!("{name}{plus}"), None, at.0, at.1 + 18.0 * k, if whole { most + 6.0 } else { most });
        if let Some((s, c)) = state(x) {
            g.put(small(s, c), at.0 - 48.0 * k, at.1 - 12.0 * k, 30.0, 20.0);
        }
    }
    if let Some(more) = more {
        // on two lines if it is long
        let (x, y) = (tents[3].0, tents[3].1 - 30.0 * k);
        match more.split_once(' ') {
            Some((n, word)) if wide(&more, NAME) * NARROW + 2.0 * SIDE > most => {
                g.words(n, None, x, y, most);
                // all of it or nothing: "+27" says enough
                if wide(word, NAME) * NARROW + 2.0 * SIDE <= most + 14.0 {
                    g.words(word, None, x, y + 33.0, most + 14.0);
                }
            }
            _ => g.words(&more, None, x, y, most + 8.0),
        }
    }
    let y = g.h - 44.0;
    let says = match () {
        _ if !p.says.is_empty() => p.says.to_string(),
        _ if p.here.len() < p.places => p.press.to_string(),
        _ => p.first(),
    };
    let long = |t: &str, most: f32| (wide(t, NAME) * 1.04 + 40.0).min(most);
    if p.afar.is_empty() {
        return board(g, &says, left / 2.0, y, left);
    }
    // how many are elsewhere stands whole, as far as the other board has room for it
    let count = long(&p.count, g.w - 160.0 * k);
    let here = long(&says, g.w - count - 8.0);
    board(g, &says, (left / 2.0).min(g.w - count - 8.0 - here / 2.0), y, here);
    board(g, &p.count, (g.w - 118.0 * k).min(g.w - count / 2.0), y, count);
}

/// One button for all of them, where there is no room for a place: a phone.
pub fn banner(p: &Party, w: f32, h: f32) -> Node {
    let mut g = Ground { w, h, size: NAME, kids: Vec::new() };
    let k = (h / 190.0).min(1.7);
    let (x, y) = (62.0 * k, 104.0 * k);
    match p.here.first() {
        Some(x_) => g.guest(x_, x, y, k * 1.2),
        None => g.stand("place", x, y, k * 1.2),
    }
    let left = 118.0 * k;
    // (how many there are must stand whole: smaller letters before fewer)
    let name = label(&short(&p.first(), 28.0, w - left - 44.0, 1)).role(Role::Head).centered().lines(1);
    let bw = (wide(&p.first(), 40.0) * 1.04 + 60.0).min(w - left);
    g.put(row(vec![name.wide()]).plate(Plate::Main).chosen(true), left, y - 74.0 * k, bw, 72.0);
    let below = if p.says.is_empty() { &p.count } else { &p.says };
    if !below.is_empty() {
        tall_board(&mut g, below, left + bw / 2.0, y - 74.0 * k + 76.0, w - left);
    }
    whole(p, g)
}

/// Where the places at the long table are in the picture of the inn
/// (`art/menu/village/guests.py`).
pub struct Table {
    /// Above the heads.
    pub top: f32,
    /// The middle of the first stool, from one to the next.
    first: f32,
    step: f32,
    /// Where the table begins, for the first stool.
    least: f32,
}

pub const TABLE: Table = Table { top: 880.0, first: 454.0, step: 124.3, least: 424.0 };

/// Everybody at this screen (place and colour) at the table of the inn, which
/// is drawn `k` as large as its picture: whoever is there sits with their back
/// to us and wears their number.
pub fn table(here: &[(usize, Color)], room: &Room, k: f32) -> Node {
    let (w, h) = (SEATED.0 * k, SEATED.1 * k);
    let mut g = Ground { w: room.w, h: room.h, size: NAME, kids: Vec::new() };
    // the picture begins at the edge of the screen, the page inside of it; a
    // window of 16:10 does not show all of the table: they move together
    let (left, top) = (room.screen.x, room.screen.y);
    let end = (TABLE.first + 11.0 * TABLE.step).min((room.w - left) / k - SEATED.0 / 2.0);
    let first = TABLE.first.min(end - 11.0 * TABLE.step).max(TABLE.least);
    let step = (end - first) / 11.0;
    // (in a wide window the house goes on behind the wall, and there the table has stools, too)
    for s in 0..12 {
        let x = left + (2.0 * crate::rooms::END - TABLE.first - s as f32 * TABLE.step) * k;
        if x - w / 2.0 < left + room.screen.w {
            let stool = picture("village.stool", w, h).width(Len::Units(w)).height(Len::Units(h));
            g.kids.push(stool.hangs((0.0, 0.0), (0.0, 0.0), (x - w / 2.0, top + (TABLE.top - SEATED_OVER) * k)));
        }
    }
    for s in 0..12 {
        let x = left + (first + s as f32 * step) * k;
        let who = here.iter().find(|p| p.0 == s);
        let name = who.map_or("stool".to_string(), |p| format!("back{}", nearest(p.1)));
        // down to the edge of the screen, also where a page ends before it
        let back = picture(&*format!("village.{name}"), w, h).width(Len::Units(w)).height(Len::Units(h));
        g.kids.push(back.hangs((0.0, 0.0), (0.0, 0.0), (x - w / 2.0, top + (TABLE.top - SEATED_OVER) * k)));
        if let Some((_, c)) = who {
            // the same as before their name on the board
            g.put(disc(*c, s + 1), x - 21.0, top + (TABLE.top + SEATED_BACK) * k - 21.0, 42.0, 42.0);
        }
    }
    stack(g.kids).fill()
}

/// One button on a board, for windows without the village: up to four as
/// figures, more as small flags in two rows, then who they are and a line
/// about the others.
pub fn area(p: &Party, w: f32, h: f32) -> Node {
    let high = h - 20.0;
    let n = p.here.len();
    let room = w - 32.0;
    let mut g = Ground { w: 0.0, h: high, size: NAME, kids: Vec::new() };
    let k = high / CELL.1;
    let step = 82.0 * k;
    let half = p.places.div_ceil(2).max(1);
    let flag = (high - 4.0) / 2.0;
    match n {
        // (some room for the words has to be left)
        1..=4 if n as f32 * step + 260.0 <= room => {
            g.w = n as f32 * step + 20.0 * k;
            for (i, x) in p.here.iter().enumerate() {
                g.guest(x, FOOT.0 * k + i as f32 * step, FOOT.1 * k, k);
            }
        }
        5.. if half as f32 * (flag + 6.0) + 260.0 <= room => {
            g.w = half as f32 * (flag + 6.0);
            for s in 0..p.places {
                let (x, y) = ((s % half) as f32 * (flag + 6.0), (s / half) as f32 * (flag + 4.0));
                match p.at(s) {
                    Some(x_) => g.put(party::token(x_, flag), x, y, flag, flag),
                    None => g.put(picture("village.place", flag * 1.15, flag), x, y, flag, flag),
                }
            }
        }
        0 => {}
        _ => {
            g.w = 102.0 * k;
            g.guest(&p.here[0], FOOT.0 * k, FOOT.1 * k, k);
        }
    }
    let left = room - g.w - 14.0;
    let line = if !p.says.is_empty() { &p.says } else { &p.count };
    let line = if line.is_empty() && n < p.places && n > 0 && short(&p.press, NAME, left, 1) == *p.press { &p.press } else { line };
    let lines = if line.is_empty() { 2 } else { 1 };
    // all names where they fit, else "Anna +11"
    let all: Vec<&str> = p.here.iter().map(|g| &*g.name).collect();
    let all = all.join(", ");
    let name = if n > 0 && short(&all, 30.0, left, lines) == all {
        all
    } else {
        let more = if n > 1 { format!(" +{}", n - 1) } else { String::new() };
        let first = p.here.first().map_or(&p.join, |g| &g.name);
        format!("{}{more}", short(first, 30.0, left - wide(&more, 30.0), 1))
    };
    let mut words = vec![label(&name).lines(lines)];
    if !line.is_empty() {
        words.push(note(&short(line, NAME, left, 1)).lines(1));
    }
    let words = column(words).gap(0.0).align(Align::Stretch, Align::Center).width(Len::Units(left)).tall();
    let mut kids = Vec::new();
    if g.w > 0.0 {
        kids.push(stack(g.kids).width(Len::Units(g.w)).height(Len::Units(high)));
    }
    kids.push(words);
    let names: Vec<String> = p.here.iter().map(|g| g.name.to_string()).chain(p.afar.iter().map(House::label)).collect();
    let help = if names.len() > 1 { format!("{}. {}", names.join(", "), p.help) } else { p.help.to_string() };
    press(p.id, row(kids).gap(14.0).align(Align::Center, Align::Start).fill()).plate(Plate::Button).help(&help).height(Len::Units(h)).wide().pad(4.0, 0.0)
}
