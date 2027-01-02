//! From a laid out page to commands.

use crate::{
    art::Art,
    draw::{Cmd, Color, List, Made, Pic, Shape, State, Tile, WHITE, faded, mixed},
    geom::{Rect, Sides},
    node::*,
    parts,
    screen::Measures,
    scroll::Scroll,
    text::{Fonts, Laid, Style},
    theme::{Look, Plate, Role, Theme, Tint, Token, contrast, ink_on},
    tree::{Lay, NONE, STEP, Tree},
};
use std::{collections::HashMap, rc::Rc};
use wusel_input::action::Action;

/// Somebody is here.
#[derive(Clone, Copy, Debug)]
pub struct Here {
    pub seat: usize,
    pub id: Id,
    pub index: usize,
    /// Since when, and how far that is shown, 0 to 1.
    pub since: f64,
    pub t: f32,
    /// With a pointer, and where that is. They see it themselves: only what can be pressed there
    /// answers, and there is no ring.
    pub points: Option<(f32, f32)>,
}

/// Something is held down.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub id: Id,
    pub index: usize,
    /// Of the time it has to be held.
    pub part: f32,
}

/// Somebody types here.
#[derive(Clone, Debug)]
pub struct Typed {
    pub seat: usize,
    pub id: Id,
    pub text: String,
    pub caret: usize,
    /// With the keyboard on the screen.
    pub board: bool,
    /// The next letter takes the place of all.
    pub marked: bool,
    /// From this letter to the caret, or from there to this one, the text is marked.
    pub from: usize,
    /// Somebody has a controller: the field has a sign for the keyboard on the screen.
    pub sign: bool,
    /// How far the text was moved when it was painted last (`Written::moved`).
    pub moved: f32,
}

/// A line of a field somebody types in: where each of its letters begins, and where the last one ends.
#[derive(Clone, Debug)]
pub struct Written {
    pub id: Id,
    /// The number of its first letter in the text.
    pub first: usize,
    pub at: Rect,
    pub begins: Vec<f32>,
    /// How far the text is moved so that the caret is seen: pixels in a line, lines where there are many.
    pub moved: f32,
}

impl Written {
    /// The letter somebody points at: before it, or behind it if they are closer to its end.
    pub fn letter(&self, x: f32) -> usize {
        let near = |a: &f32, b: &f32| (a - x).abs().total_cmp(&(b - x).abs());
        self.first + self.begins.iter().enumerate().min_by(|a, b| near(a.1, b.1)).map_or(0, |b| b.0)
    }
}

#[derive(Clone, Copy)]
struct Ink {
    ink: Color,
    note: Color,
    /// Text that is too long moves here, since then.
    since: Option<f64>,
    /// How the box wants its names made.
    made: Option<usize>,
    /// Of the button around it.
    state: Stage,
}

#[derive(Clone, Copy, Default)]
struct Stage {
    focus: f32,
    chosen: bool,
    off: bool,
}

/// What a box is besides its look.
#[derive(Clone, Copy, Default)]
struct Own {
    /// Chooses among pictures of the same kind.
    seed: u64,
    paint: Option<Color>,
}

fn times(a: Color, b: Color) -> Color {
    std::array::from_fn(|i| (a[i] as u16 * b[i] as u16 / 255) as u8)
}

pub struct Painter<'a> {
    pub th: &'a Theme,
    pub m: &'a Measures,
    pub fonts: &'a mut Fonts,
    pub art: &'a mut Art,
    pub out: List,
    /// So many commands lie below everything else: the ground and all mist,
    /// which reaches under its neighbours and must not veil their words.
    ground: usize,
    /// How much of what is painted now is seen.
    seen: f32,
    /// Comes last: rings and badges lie over their neighbours.
    late: List,
    /// And the numbers over all rings.
    badges: List,
    pub scrolls: &'a HashMap<Id, Scroll>,
    /// Which stop of a carousel is in the middle, on its way.
    pub slides: &'a mut HashMap<Id, f32>,
    pub here: Vec<Here>,
    pub held: Vec<Held>,
    pub typed: Vec<Typed>,
    /// Who points at which plot without a pointer, where, and whether they hold something.
    pub crosses: Vec<(usize, Id, (f32, f32), bool)>,
    /// More than one person: everybody has their colour.
    pub several: bool,
    /// Whose button pictures are shown.
    pub hint_seat: usize,
    pub now: f64,
    pub dt: f32,
    pub calm: bool,
    /// It has to be painted again although nothing happens.
    pub again: bool,
    /// Buttons mean what they mean while typing.
    pub typing: bool,
    pub help: Rc<str>,
    pub asks: Asks,
    /// There is a place for the help, but it is too long for it.
    pub unexplained: bool,
    pub clip: Rect,
    /// What is painted now can be moved sideways.
    sideways: bool,
    /// How the next names are made.
    made: Option<usize>,
    /// How far the evening has come.
    pub dusk: f32,
    /// Every text painted: what, where, how large, whether all of it is seen.
    pub texts: Vec<Painted>,
    /// What has a ring around it, for tests.
    pub ringed: Vec<Rect>,
    /// Where the letters of fields are that somebody types in, to point at them.
    pub written: Vec<Written>,
}

/// How somebody hears more than the help says (`Page::told`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Asks {
    /// There is no more.
    #[default]
    Nothing,
    Mouse,
    Touch,
    Buttons,
}

/// A text on the screen, for tests.
#[derive(Clone, Debug)]
pub struct Painted {
    pub text: Rc<str>,
    pub at: Rect,
    pub size: f32,
    pub fits: bool,
}

const MOVE: f32 = 70.0;
const WAIT: f64 = 1.2;

impl<'a> Painter<'a> {
    /// With nobody there; the rest can be set.
    pub fn new(
        (th, m): (&'a Theme, &'a Measures),
        fonts: &'a mut Fonts,
        art: &'a mut Art,
        scrolls: &'a HashMap<Id, Scroll>,
        slides: &'a mut HashMap<Id, f32>,
        now: f64,
    ) -> Painter<'a> {
        Painter {
            th,
            m,
            fonts,
            art,
            out: List::default(),
            ground: 0,
            seen: 1.0,
            late: List::default(),
            badges: List::default(),
            scrolls,
            slides,
            here: Vec::new(),
            held: Vec::new(),
            typed: Vec::new(),
            crosses: Vec::new(),
            several: false,
            hint_seat: 0,
            now,
            dt: 0.0,
            calm: true,
            again: false,
            written: Vec::new(),
            typing: false,
            help: "".into(),
            asks: Asks::Nothing,
            unexplained: false,
            clip: m.screen,
            sideways: false,
            made: None,
            dusk: 0.0,
            texts: Vec::new(),
            ringed: Vec::new(),
        }
    }

    pub fn run(&mut self, t: &mut Tree) {
        let l = self.th.look(Plate::Page);
        let ink = Ink { ink: l.ink, note: l.note, since: Some(self.now.min(0.0)), made: None, state: Stage::default() };
        if !t.items.is_empty() {
            self.item(t, 0, 0.0, 0.0, ink, None);
        }
        for l in [std::mem::take(&mut self.late), std::mem::take(&mut self.badges)] {
            self.out.append(&l);
        }
    }

    // ---- boxes ----

    fn tint(base: Color, to: Option<Color>, t: f32) -> Color {
        match to {
            Some(c) if base[3] == 0 => faded(c, t),
            Some(c) => mixed(base, c, t),
            None => base,
        }
    }

    /// The colours of a box in its state.
    fn look(&self, l: &Look, focus: f32, chosen: bool, down: bool) -> Look {
        let mut l = l.clone();
        let keeps = !l.picture_chosen.is_empty() && l.picture_focus.is_empty();
        if self.dusk > 0.0 {
            l.ink = Self::tint(l.ink, l.ink_evening, self.dusk);
            l.note = Self::tint(l.note, l.note_evening, self.dusk);
        }
        for (on, own) in [(chosen, &l.letters_chosen), (focus > 0.5, &l.letters_focus), (down, &l.letters_down)] {
            if on && !own.is_empty() {
                l.letters = own.clone();
            }
        }
        let mut apply = |x: &Tint, t: f32| {
            l.fill = Self::tint(l.fill, x.fill, t);
            l.fill2 = Self::tint(l.fill2, x.fill, t);
            l.ink = Self::tint(l.ink, x.ink, t);
            l.note = Self::tint(l.note, x.note.or(x.ink), t);
            l.line_color = Self::tint(l.line_color, x.line_color, t);
        };
        if chosen {
            apply(&self.th.chosen, 1.0);
        }
        // (what keeps its picture for "chosen" keeps its ink, too)
        if focus > 0.0 && !(chosen && keeps) {
            apply(&self.th.focus, focus);
        }
        if down {
            apply(&self.th.down, 1.0);
        }
        l
    }

    /// A picture of a frame, if it is there: how far it can be seen, and the
    /// size of its file.
    fn frame_picture(&mut self, name: &str, variants: f32, seed: u64) -> Option<(Pic, f32, Option<(f32, f32)>)> {
        let own = (variants >= 1.0).then(|| id(&format!("{name}.{}", 1 + seed % variants as u64)));
        for pic in own.into_iter().chain([id(name)]) {
            if self.art.known.contains_key(&pic) {
                return Some((pic, 1.0, None));
            }
            if self.art.files.has(pic) {
                let seen = self.art.look(pic, self.now, 2.0 * self.th.quick)?;
                self.again |= seen.moves();
                // (its tiny version has no edges to speak of)
                return seen.of.last().filter(|p| p.0 == pic).map(|p| (pic, p.1, Some(seen.size)));
            }
        }
        self.art.want(id(name));
        None
    }

    /// Picture frames, if the skin has some that are there.
    fn frame(&mut self, at: Rect, l: &Look, p: Plate, own: Own, focus: f32, chosen: bool, down: bool) -> bool {
        if l.picture.is_empty() && l.picture_focus.is_empty() && l.picture_chosen.is_empty() && l.picture_down.is_empty() {
            return false;
        }
        let th = self.th;
        // a state has its own picture or its colour
        let of = |name: &String, t: &Tint| if name.is_empty() { (l.picture.clone(), t.fill.unwrap_or(WHITE)) } else { (name.clone(), WHITE) };
        // (a layer for it says enough)
        let plain = !chosen || l.over.iter().any(|x| !x.picture.is_empty() && x.when == "chosen");
        let rest = if plain { (l.picture.clone(), WHITE) } else { of(&l.picture_chosen, &th.chosen) };
        let mut all = vec![(rest, 1.0)];
        if down {
            all = vec![(of(&l.picture_down, &th.down), 1.0)];
        } else if focus > 0.0 && !l.picture_focus.is_empty() {
            // from one into the other
            all.push(((l.picture_focus.clone(), WHITE), focus));
            if focus >= 1.0 {
                all.remove(0);
            }
        } else if focus > 0.5 && (plain || l.picture_chosen.is_empty()) {
            // (what has a picture for "chosen" keeps it)
            all = vec![(of(&l.picture_focus, &th.focus), 1.0)];
        }
        let dusk = l.evening.map_or(WHITE, |e| mixed(WHITE, e, self.dusk));
        // (as large as a page: its own ground, if that is there)
        let wide = !l.wide.is_empty() && at.w >= l.wide_from * self.m.k && at.h >= l.wide_from * self.m.k / 2.0;
        let bleed = if p == Plate::Page { 0.0 } else { l.shadow * self.m.k };
        // the shadow is part of the picture and lies outside
        let (at, edge, scale) = (at.grow(bleed), l.edges.unwrap_or(Sides::all(l.edge)), l.edge_scale * self.m.k);
        let begins = Id(own.seed).at(1).0;
        let part = |n: u64| (n & 0xffff) as f32 / 65535.0;
        let tile = Tile {
            x: matches!(&*l.repeat, "x" | "both"),
            y: matches!(&*l.repeat, "y" | "both"),
            from: (part(begins), part(begins >> 16)),
            joint: l.joint,
            ..Tile::default()
        };
        let mut done = false;
        for ((name, tint), t) in all {
            if name.is_empty() {
                continue;
            }
            let ground = if wide && name == l.picture { self.frame_picture(&l.wide, 0.0, 0) } else { None };
            // (it begins at the corner, where it goes on from what belongs to the edge)
            let tile = if ground.is_some() { Tile { from: (0.0, 0.0), joint: 0.0, dusk: l.wide_dusk, ..tile } } else { tile };
            let (edge, scale) = match ground {
                Some(_) => (
                    if l.wide_edge > 0.0 { Sides::all(l.wide_edge) } else { edge },
                    if l.wide_scale > 0.0 { l.wide_scale * self.m.k } else { scale },
                ),
                None => (edge, scale),
            };
            let Some((pic, seen, size)) = ground.or_else(|| self.frame_picture(&name, l.variants, own.seed)) else { continue };
            let tint = faded(times(tint, dusk), t * seen);
            self.out.cmds.push(Cmd::Nine { pic, at, edge, scale, tint, tile: Tile { size, ..tile } });
            done = true;
        }
        if !done {
            return false;
        }
        for x in l.over.iter().filter(|x| !x.picture.is_empty()) {
            let t = match &*x.when {
                "focus" => focus,
                "rest" => 1.0 - focus,
                "chosen" => f32::from(chosen),
                _ => 1.0,
            };
            if t <= 0.0 {
                continue;
            }
            let Some((pic, seen, size)) = self.frame_picture(&x.picture, l.variants, own.seed) else { continue };
            let tint = own.paint.filter(|_| x.paint).unwrap_or(x.tint);
            let tint = if x.light { tint } else { times(tint, dusk) };
            self.out.cmds.push(Cmd::Nine { pic, at, edge, scale, tint: faded(tint, t * seen), tile: Tile { size, light: x.light, ..tile } });
        }
        true
    }

    /// A box that ends in billows. Near the edge of the screen it goes on
    /// behind it: nobody sees where it stops.
    fn mist(&mut self, at: Rect, l: &Look) {
        let (soft, s) = (l.soft * self.m.k, self.m.screen);
        let out = |gap: f32| if gap < soft * 0.6 { gap.max(0.0) + soft } else { 0.0 };
        let (x, y) = (at.x - out(at.x - s.x), at.y - out(at.y - s.y));
        let (r, b) = (at.right() + out(s.right() - at.right()), at.bottom() + out(s.bottom() - at.bottom()));
        let at = Rect::new(x, y, r - x, b - y);
        let radius = (l.radius * self.m.k).min(at.h / 2.0).min(at.w / 2.0);
        let shape = Shape { at, fill: l.fill, fill2: l.fill, radius, soft, billow: l.billow * self.m.k, ..Shape::default() };
        let state = State { alpha: self.seen, clip: Some(self.clip), ..State::default() };
        self.out.cmds.splice(self.ground..self.ground, [Cmd::Push(state), Cmd::Shape(shape), Cmd::Pop]);
        self.ground += 3;
    }

    pub fn plate(&mut self, at: Rect, p: Plate, focus: f32, chosen: bool, down: bool) -> Look {
        self.boxed(at, (p, self.th.look(p)), Own::default(), focus, chosen, down)
    }

    fn boxed(&mut self, at: Rect, (p, l): (Plate, &Look), own: Own, focus: f32, chosen: bool, down: bool) -> Look {
        let l = self.look(l, focus, chosen, down);
        let m = self.m;
        if l.billow > 0.0 {
            self.mist(at, &l);
        }
        if self.frame(at, &l, p, own, focus, chosen, down) || l.billow > 0.0 {
            return l;
        }
        let depth = m.px(l.depth);
        let body = Rect { h: at.h - depth, ..at };
        let radius = (l.radius * m.k).min(body.h / 2.0).min(body.w / 2.0);
        if l.soft > 0.0 {
            let soft = l.soft * m.k;
            self.out.shape(Shape { at: body.grow(soft * 0.35), fill: l.fill, fill2: l.fill2, radius: radius + soft, soft, ..Shape::default() });
            return l;
        }
        if l.shadow > 0.0 && l.fill[3] > 200 {
            let s = l.shadow * m.k;
            let at = at.shift(0.0, s * 0.35);
            self.out.shape(Shape { at, fill: l.shadow_color, fill2: l.shadow_color, radius, soft: s, ..Shape::default() });
        }
        if depth > 0.0 {
            self.out.fill(at, radius, l.depth_color);
        }
        let line = if l.line > 0.0 { (l.line * m.k).round().max(1.0) } else { 0.0 };
        self.out.shape(Shape { at: body, fill: l.fill, fill2: l.fill2, radius, line, line_color: l.line_color, ..Shape::default() });
        if l.stripe[3] > 0 {
            self.stripes(body.grow(-line), l.stripe);
        }
        l
    }

    /// Slanting stripes, as wide as what is between them.
    fn stripes(&mut self, at: Rect, color: Color) {
        let wide = self.m.px(18.0).max(4.0);
        self.out.clip(at);
        let mut x = at.x - at.h;
        while x < at.right() {
            self.out.line((x - wide, at.bottom() + wide), (x + at.h + wide, at.y - wide), wide / std::f32::consts::SQRT_2, color);
            x += wide * 2.0;
        }
        self.out.pop();
    }

    /// The marks of everybody who is at the same thing.
    fn rings(&mut self, at: Rect, radius: f32, who: &[Here]) {
        // whoever is out of sight has a number at the edge (`outside`)
        let seen = at.cut(&self.clip);
        if who.is_empty() || seen.h < at.h * 0.4 || seen.w < at.w * 0.4 {
            return;
        }
        let m = self.m;
        let ringed: Vec<Here> = who.iter().filter(|h| h.points.is_none()).copied().collect();
        if ringed.is_empty() {
            if self.several {
                self.tokens(at, who);
            }
            return;
        }
        self.ringed.push(at);
        // a skin may show the focus by its frames alone, but not whose it is
        if self.th.ring <= 0.0 && !self.several {
            return;
        }
        let line = if self.th.ring > 0.0 { m.px(self.th.ring) } else { m.px(4.0) }.max(2.0);
        let edge = (line / 4.0).round().max(1.0);
        self.late.clip(self.clip.grow(line * 1.5 + m.px(self.th.ring_gap)));
        let mut out = m.px(self.th.ring_gap);
        if self.ring_picture(at, &ringed) {
            self.late.pop();
            if self.several {
                self.tokens(at, who);
            }
            return;
        }
        let most = if self.several && !self.th.token.rings { 0 } else { 3 };
        for h in ringed.iter().take(most) {
            let color = if self.several { self.th.seats[h.seat % 12] } else { self.th.ring_color };
            // it closes in from a little outside
            let r = at.grow(out + line + (1.0 - h.t) * line * 1.5);
            let round = radius + out + line;
            if self.th.ring_edge[3] > 0 {
                self.late.ring(r.grow(edge), round + edge, line + 2.0 * edge, faded(self.th.ring_edge, h.t));
            }
            self.late.ring(r, round, line, faded(color, h.t));
            out += line + edge;
        }
        if self.several {
            self.tokens(at, who);
        }
        if self.th.confirm_badge && ringed.iter().any(|h| h.seat == self.hint_seat) {
            let px = m.hint;
            if let Some((pic, w, h)) = self.art.hint(Action::Confirm, self.typing, px, self.th.dark_hints) {
                self.late.picture(pic, Rect::new(at.right() - w * 0.75, at.bottom() - h * 0.45, w, h).snapped(), 0.0, WHITE);
            }
        }
        self.late.pop();
    }

    /// Under a pointer: a look that marks the focus by its ring alone has nothing else that answers.
    fn glow(&mut self, at: Rect, radius: f32, t: f32, own: Option<&Look>) {
        let answers = self.th.focus.fill.is_some() || own.is_some_and(|l| !l.picture_focus.is_empty());
        if self.th.ring > 0.0 && self.th.ring_color[3] > 0 && !answers {
            self.out.fill(at, radius, faded(self.th.ring_color, 0.16 * t));
        }
    }

    /// The skin's frame around the focus. Whether there is one.
    fn ring_picture(&mut self, at: Rect, who: &[Here]) -> bool {
        let th = self.th;
        if th.ring_picture.is_empty() {
            return false;
        }
        let Some((pic, seen, size)) = self.frame_picture(&th.ring_picture, 0.0, 0) else { return false };
        let seat = format!("{}.seat", th.ring_picture);
        let seat = if self.several { self.frame_picture(&seat, 0.0, 0) } else { None };
        let t = who.iter().map(|h| h.t).fold(0.0, f32::max) * seen;
        let own = who.first().filter(|_| self.several).map(|h| th.seats[h.seat % 12]);
        let (at, scale) = (at.grow(self.m.px(th.ring_gap)), th.ring_scale * self.m.k);
        let edge = th.ring_edges.unwrap_or(Sides::all(0.0));
        let tint = own.filter(|_| seat.is_none()).unwrap_or(WHITE);
        self.late.cmds.push(Cmd::Nine { pic, at, edge, scale, tint: faded(tint, t), tile: Tile { size, ..Tile::default() } });
        if let (Some((pic, seen, size)), Some(c)) = (seat, own) {
            self.late.cmds.push(Cmd::Nine { pic, at, edge, scale, tint: faded(c, t * seen), tile: Tile { size, ..Tile::default() } });
        }
        true
    }

    /// Width and height of a token: its number can be read.
    fn token_size(&self) -> (f32, f32) {
        token_size(&self.th.token, self.m)
    }

    /// The tokens of everybody at `at`: in one row, in two, and with "+3" for
    /// those there is no room for. All of them are on the screen.
    fn tokens(&mut self, at: Rect, who: &[Here]) {
        let (m, t) = (self.m, self.th.token.clone());
        let (w, h) = self.token_size();
        let reach = if t.rise < 0.9 { h * t.rise } else { h * 2.0 + 2.0 };
        self.badges.clip(self.clip.grow(reach.max(m.px(24.0))));
        let (places, shown) = token_places(&t, (w, h), at, who.len(), m.screen);
        for (n, to) in places.into_iter().enumerate() {
            match who.get(n).filter(|_| n < shown) {
                Some(h) => self.seat_badge(to, h.seat),
                None => self.badge(to, [40, 40, 44, 255], WHITE, &format!("+{}", who.len() - shown)),
            }
        }
        self.badges.pop();
    }

    fn seat_badge(&mut self, at: Rect, seat: usize) {
        self.badge(at, self.th.seats[seat % 12], self.th.seat_inks[seat % 12], &(seat + 1).to_string());
    }

    fn badge(&mut self, at: Rect, color: Color, ink: Color, says: &str) {
        let at = at.snapped();
        let t = &self.th.token;
        let pic = id(&t.picture);
        if !t.picture.is_empty() && self.art.known.contains_key(&pic) {
            self.badges.picture(pic, at, 0.0, color);
            let rim = id(&format!("{}.rim", t.picture));
            if self.art.known.contains_key(&rim) {
                self.badges.picture(rim, at, 0.0, WHITE);
            }
        } else {
            if !t.picture.is_empty() {
                self.art.want(pic);
            }
            self.badges.fill(at.grow(1.5), at.h, [255, 255, 255, 230]);
            self.badges.fill(at, at.h, color);
        }
        let s = self.small(says);
        let middle = at.shift((t.number_x - 0.5) * at.w, (t.number_y - 0.5) * at.h);
        std::mem::swap(&mut self.out, &mut self.badges);
        self.lay_down(&s, middle, 0.5, 0.5, ink, Role::Note);
        std::mem::swap(&mut self.out, &mut self.badges);
    }

    fn small(&mut self, says: &str) -> Rc<Laid> {
        let mut s = self.m.styles[Role::Note as usize];
        s.size = s.min;
        s.chain = self.m.styles[Role::Label as usize].chain;
        self.fonts.lay(&Rc::from(says), false, &s, f32::INFINITY, 1)
    }

    // ---- text ----

    fn lay_down(&mut self, l: &Laid, at: Rect, ax: f32, ay: f32, color: Color, role: Role) {
        let from = self.out.glyphs.len() as u32;
        let top = (at.y + (at.h - l.h) * ay).round();
        for line in &l.lines {
            let x = (at.x + (at.w - line.w).max(0.0) * ax).round();
            self.out.glyphs.extend(l.glyphs[line.from..line.to].iter().map(|g| crate::text::Glyph { x: g.x + x, y: g.y + top, ..*g }));
        }
        let to = self.out.glyphs.len() as u32;
        if from == to {
            return;
        }
        if let Some(x) = self.made.and_then(|n| self.th.letters.get(n)).filter(|x| l.size >= x.least * self.m.k - 0.5) {
            // the edges of smaller letters are finer, too
            let k = self.m.k;
            let ink = x.ink.map_or(color, |c| faded(c, color[3] as f32 / 255.0));
            let made = Made {
                ink: [x.top.map_or(ink, |c| faded(c, color[3] as f32 / 255.0)), ink, x.bottom.map_or(ink, |c| faded(c, color[3] as f32 / 255.0))],
                middle: x.middle.clamp(0.01, 0.99),
                bevel: x.bevel * k,
                upper: x.upper,
                lower: x.lower,
                lip: x.lip * k,
                lip_color: x.lip_color,
                halo: x.halo * k,
                halo_color: x.halo_color,
            };
            let mut at = from;
            for line in &l.lines {
                let to = at + (line.to - line.from) as u32;
                // capitals reach from the line they stand on to three quarters of the size
                let base = self.out.glyphs[at as usize..to as usize].iter().map(|g| g.y).fold(f32::NAN, f32::max);
                if at < to {
                    self.out.cmds.push(Cmd::Letters { glyphs: at..to, top: base - l.size * 0.74, high: l.size * 0.76, made });
                }
                at = to;
            }
            return;
        }
        let t = &self.th.texts[role as usize];
        let k = self.m.k * l.size / (t.size * self.m.k).max(1.0);
        if t.drop > 0.0 && t.drop_color[3] > 0 {
            let d = (t.drop * k).round().max(1.0);
            self.out.push(State { dy: d, ..State::default() });
            self.out.cmds.push(Cmd::Text { glyphs: from..to, color: t.drop_color, outline: (t.outline * k).round() });
            self.out.pop();
        }
        if t.outline > 0.0 {
            self.out.cmds.push(Cmd::Text { glyphs: from..to, color: t.outline_color, outline: (t.outline * k).round().max(1.0) });
        }
        self.out.cmds.push(Cmd::Text { glyphs: from..to, color, outline: 0.0 });
    }

    /// A text that has been cut into lines, or moves past if it is too long.
    fn show(&mut self, text: &Rc<str>, l: &Laid, at: Rect, ax: f32, color: Color, role: Role, since: Option<f64>) {
        let ay = if l.lines.len() <= 1 { 0.5 } else { 0.0 };
        let fits = l.fits && l.w <= at.w + 0.5;
        let seen = self.clip.cut(&at);
        if !seen.is_empty() {
            let x = at.x + (at.w - l.w).max(0.0) * ax;
            let mut all = Rect::new(x, at.y + (at.h - l.h) * ay, l.w.min(at.w), l.h);
            if l.lines.len() == 1 {
                // the letters themselves, from the highest to the lowest: lines of text may
                // stand closer than usual
                all = all.cut(&Rect::new(x, all.y + l.h / 2.0 - 0.42 * l.size, all.w, l.size));
            }
            // above and below it is only scrolled away
            let whole = self.sideways || (all.x >= self.clip.x - 1.0 && all.right() <= self.clip.right() + 1.0);
            self.texts.push(Painted { text: text.clone(), at: all.cut(&self.clip), size: l.size, fits: fits && whole });
        }
        if l.w <= at.w + 0.5 {
            return self.lay_down(l, at, ax, ay, color, role);
        }
        // one line that is too long
        self.out.clip(at.grow(1.0));
        let more = l.w - at.w;
        let dx = match since {
            None => 0.0,
            Some(s) => {
                self.again = true;
                let way = (more / (MOVE * self.m.k)) as f64;
                let t = (self.now - s).rem_euclid(2.0 * WAIT + way);
                if self.calm {
                    // no movement: its two ends in turn
                    if t > WAIT + way / 2.0 { more } else { 0.0 }
                } else {
                    ((t - WAIT).max(0.0) as f32 * MOVE * self.m.k).min(more)
                }
            }
        };
        self.lay_down(l, Rect { x: at.x - dx, w: l.w, ..at }, 0.0, ay, color, role);
        self.out.pop();
    }

    /// Any words into a place.
    fn words(&mut self, s: &Rc<str>, role: Role, at: Rect, ax: f32, color: Color, lines: u16) {
        let l = self.fonts.lay(s, false, &self.m.styles[role as usize], at.w, lines);
        self.show(s, &l, at, ax, color, role, None);
    }

    /// How a text of this kind is made: as its box says, or as all of its kind.
    fn made_of(&self, role: Role, made: Option<usize>) -> Option<usize> {
        let name = matches!(role, Role::Title | Role::Head | Role::Label);
        made.filter(|_| name).or_else(|| self.th.letters_named(&self.th.texts[role as usize].letters))
    }

    fn tone(&self, t: Tone, ink: Ink) -> Color {
        match t {
            Tone::Ink => ink.ink,
            Tone::Note => ink.note,
            // (on a ground of its own kind it could not be read)
            Tone::Accent if contrast(self.th.accent, ink.ink) > 5.0 => ink.ink,
            Tone::Accent => self.th.accent,
            Tone::Good => self.on_other(self.th.good, ink),
            Tone::Warn => self.on_other(self.th.warn, ink),
            Tone::Seat(n) => self.th.seats[n % 12],
            Tone::Is(c) => c,
        }
    }

    /// Such a colour is made for the ground most things have: on one of the other kind it is lighter or
    /// darker, as the text there.
    fn on_other(&self, c: Color, ink: Ink) -> Color {
        if contrast(c, ink.ink) > 5.0 { mixed(c, ink.ink, 0.6) } else { c }
    }

    fn sign(&mut self, s: Sign, at: Rect, color: Color) {
        let px = at.w.min(at.h).round();
        let own = id(&format!("{}.{}", self.th.signs, parts::sign_name(s)));
        let at = at.anchor(px, px, 0.5, 0.5).snapped();
        if self.art.known.contains_key(&own) {
            return self.out.picture(own, at, 0.0, [255, 255, 255, color[3]]);
        }
        let pic = self.art.sign(s, px);
        let color = s.color().map_or(color, |c| [c[0], c[1], c[2], color[3]]);
        self.out.picture(pic, at, 0.0, color);
    }

    /// `of`: only this part of it. All of it: a frame that would cut it is filled with the land of a
    /// slanted map alone.
    fn picture(&mut self, pic: Pic, of: Option<Rect>, at: Rect, fit: Fit, radius: f32, tint: Color) {
        if pic == LIVE && !self.art.known.contains_key(&pic) {
            // (what is there instead lies below it)
            return;
        }
        let tint = if pic == LIVE { faded(tint, self.art.light) } else { tint };
        let Some(seen) = self.art.look(pic, self.now, 2.0 * self.th.quick) else {
            if self.art.files.has(pic) {
                // the look's own is there in a moment, and may be a figure without any ground
                return;
            }
            // the place of what the application was asked for is kept
            let c = faded(self.th.look(Plate::Groove).fill, 0.35);
            return self.out.fill(at, radius, c);
        };
        self.again |= seen.moves();
        let slant = if of.is_none() && fit == Fit::Cover { self.art.slants.get(&pic) } else { None };
        let land = if of.is_none() && fit == Fit::Land { self.art.slants.get(&pic) } else { None };
        let of = match land {
            Some(s) => {
                let r = s.around();
                Rect::new(r.x / seen.size.0, r.y / seen.size.1, r.w / seen.size.0, r.h / seen.size.1)
            }
            None => of.unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0)),
        };
        let (w, h) = (seen.size.0 * of.w, seen.size.1 * of.h);
        // (a frame in the shape of the picture shows the whole map)
        let (aspect, own) = (at.w / at.h.max(1.0), w / h.max(1.0));
        let of = match slant.filter(|_| (aspect / own - 1.0).abs() > 0.03) {
            Some(s) => {
                let r = s.filling(aspect);
                Rect::new(r.x / w, r.y / h, r.w / w, r.h / h)
            }
            None => of,
        };
        let (w, h) = (seen.size.0 * of.w, seen.size.1 * of.h);
        for (pic, t) in seen.of {
            let tint = faded(tint, t);
            let k = (at.w / w.max(1.0), at.h / h.max(1.0));
            if fit != Fit::Cover {
                let k = k.0.min(k.1);
                let at = at.anchor(w * k, h * k, 0.5, 0.5).snapped();
                self.out.cmds.push(Cmd::Picture { pic, at, part: of, radius, tint });
                continue;
            }
            let k = k.0.max(k.1);
            let (pw, ph) = ((at.w / (w * k)).min(1.0), (at.h / (h * k)).min(1.0));
            let part = Rect::new(of.x + of.w * (1.0 - pw) / 2.0, of.y + of.h * (1.0 - ph) / 2.0, of.w * pw, of.h * ph);
            self.out.cmds.push(Cmd::Picture { pic, at, part, radius, tint });
        }
    }

    // ---- items ----

    fn at(&self, id: Id, index: usize) -> Vec<Here> {
        self.here.iter().filter(|h| h.id == id && h.index == index && h.t > 0.0).copied().collect()
    }

    /// `row`: it is a row of this list, not something with an id of its own.
    fn item(&mut self, t: &mut Tree, i: usize, dx: f32, mut dy: f32, mut ink: Ink, row: Option<(Id, usize)>) {
        let it = &t.items[i];
        if it.gone {
            return;
        }
        let rect = it.rect.shift(dx, dy);
        if !rect.grow(self.m.px(40.0)).overlaps(&self.clip, 0.0) && !it.is_window() {
            return;
        }
        let mark = if row.is_some() { 0 } else { it.mark };
        let own = matches!(it.node.kind, Kind::Rows(_) | Kind::Carousel { .. });
        let (mut who, mut held) = (Vec::new(), None);
        if mark != NONE && !own {
            let (id, index) = row.unwrap_or((t.items[mark].node.id, 0));
            who = self.at(id, index);
            held = self.held.iter().find(|h| h.id == id && h.index == index).copied();
            ink.since = who.iter().map(|h| h.since).reduce(f64::max);
        }
        let focus = who.iter().map(|h| h.t).fold(0.0, f32::max);
        let seen = self.seen;
        let faint = it.off && t.items.get(it.parent).is_none_or(|p| !p.off);
        if faint {
            self.out.push(State { alpha: self.th.off, ..State::default() });
            self.seen *= self.th.off;
        }
        let part = it.node.fades.map(|on| (it.node.id, f32::from(on)));
        let part = part.map_or(1.0, |(id, to)| {
            let pos = self.slides.entry(id).or_insert(to);
            let way = to - *pos;
            *pos = if self.calm || way.abs() < 0.02 { to } else { *pos + way * (1.0 - (-self.dt * 14.0).exp()) };
            self.again |= *pos != to;
            *pos
        });
        if part <= 0.0 {
            // (nothing of it is to be seen)
            if faint {
                self.out.pop();
                self.seen = seen;
            }
            return;
        }
        if part < 1.0 {
            self.out.push(State { alpha: part, ..State::default() });
            self.seen *= part;
        }
        // up with the focus, down when pressed
        let depth = self.th.box_of(&it.node).map_or(0.0, |l| l.depth);
        if (mark != NONE || it.node.chosen) && !own {
            ink.state = Stage { focus, chosen: it.node.chosen, off: it.off };
        }
        if held.is_some() {
            dy += self.m.px(depth / 2.0);
        } else if focus > 0.0 && it.node.plate.is_some() {
            dy -= (self.th.lift * self.m.k * focus).round();
        }
        let rect = it.rect.shift(dx, dy);
        if !it.node.id.is_none() {
            self.out.places.push((it.node.id, rect));
        }
        let mut radius = self.m.px(8.0);
        self.floats(t, i, dx, dy, ink, false);
        let it = &t.items[i];
        if let Some(p) = it.node.plate {
            let at = if it.node.bleed { self.bled(rect) } else { rect };
            let chosen = it.node.chosen;
            let seed = row.map_or(if it.node.id.is_none() { i as u64 } else { it.node.id.0 }, |r| r.1 as u64);
            let look = self.th.box_of(&it.node).unwrap_or(self.th.look(p));
            // (without a colour of its own its text has that of what it lies on)
            let on = (look.ink[3] == 0).then(|| Look { ink: ink.ink, note: ink.note, ..look.clone() });
            let look = on.as_ref().unwrap_or(look);
            let l = self.boxed(at, (p, look), Own { seed, paint: it.node.paint }, focus, chosen, held.is_some_and(|h| h.part <= 0.0));
            (ink.ink, ink.note, ink.made) = (l.ink, l.note, self.th.letters_named(&l.letters));
            radius = (l.radius * self.m.k).min(rect.h / 2.0);
            if who.iter().any(|h| h.points.is_some()) {
                self.glow(at, radius, focus, Some(&l));
            }
        } else if who.iter().any(|h| h.points.is_some()) && (it.node.press || matches!(it.node.kind, Kind::Field { .. } | Kind::Switch(_) | Kind::Slider { .. })) {
            self.glow(rect, radius, focus, None);
        }
        if let Some(h) = held
            && h.part > 0.0
        {
            let part = Rect { w: rect.w * h.part.min(1.0), ..rect };
            self.out.push(State { clip: Some(rect), clip_radius: radius, ..State::default() });
            self.out.fill(part, 0.0, faded(self.th.accent, 0.55));
            self.out.pop();
        }
        self.content(t, i, dx, dy, ink, focus);
        self.floats(t, i, dx, dy, ink, true);
        if part < 1.0 {
            self.out.pop();
            self.seen = seen * if faint { self.th.off } else { 1.0 };
        }
        if faint {
            self.out.pop();
            self.seen = seen;
        }
        if !who.is_empty() {
            let mut body = Rect { h: rect.h - self.m.px(depth), ..rect };
            if matches!(t.items[i].node.kind, Kind::Field { .. }) {
                body = field_box(&t.items[i], t.items[i].inner().shift(dx, dy), self.m);
            }
            self.rings(body, radius, &who);
        }
    }

    /// Over the rim of the screen where it touches the safe area.
    fn bled(&self, r: Rect) -> Rect {
        let (a, s) = (self.m.area, self.m.screen);
        let x = if r.x <= a.x + 1.0 { s.x } else { r.x };
        let y = if r.y <= a.y + 1.0 { s.y } else { r.y };
        let right = if r.right() >= a.right() - 1.0 { s.right() } else { r.right() };
        let bottom = if r.bottom() >= a.bottom() - 1.0 { s.bottom() } else { r.bottom() };
        Rect::new(x, y, right - x, bottom - y)
    }

    fn kids(&mut self, t: &mut Tree, i: usize, dx: f32, dy: f32, ink: Ink) {
        for &k in t.items[i].kids.clone().iter() {
            self.item(t, k, dx, dy, ink, None);
        }
    }

    /// Chains and other ornaments under or over the rest.
    fn floats(&mut self, t: &mut Tree, i: usize, dx: f32, dy: f32, ink: Ink, over: bool) {
        for k in t.items[i].floats.clone() {
            if t.items[k].node.float.is_some_and(|f| f.over == over) {
                self.item(t, k, dx, dy, ink, None);
            }
        }
    }

    /// Something in a window: clipped, and the clip is known to what is in it.
    fn within(&mut self, view: Rect, f: impl FnOnce(&mut Self)) {
        let before = (self.clip, self.sideways);
        self.clip = before.0.cut(&view);
        // rings of the first and last row need a little more
        self.out.clip(self.clip);
        f(self);
        self.out.pop();
        (self.clip, self.sideways) = before;
    }

    fn content(&mut self, t: &mut Tree, i: usize, dx: f32, dy: f32, ink: Ink, focus: f32) {
        let m = self.m;
        let it = &t.items[i];
        let inner = it.inner().shift(dx, dy);
        let kid = it.node.id;
        let offset = self.scrolls.get(&kid).map_or((0.0, 0.0), |s| (s.at.0.round(), s.at.1.round()));
        if let (Some(a), false) = (it.node.key, matches!(it.node.kind, Kind::Choice { .. }))
            && let Some((pic, w, h)) = self.art.hint(a, self.typing, m.hint, self.th.dark_hints)
        {
            let slot = Rect::new(inner.right() + m.px(10.0), inner.y, m.hint, inner.h);
            let k = (slot.w / w).min(1.0);
            if t.only_sign(i) {
                let (r, d) = (it.rect.shift(dx, dy), m.hint);
                let corner = Rect::new(r.right() - d * 0.7, r.bottom() - d * 0.7, d, d);
                self.late.clip(self.clip);
                self.late.picture(pic, corner.anchor(w * k, h * k, 0.5, 0.5).snapped(), 0.0, WHITE);
                self.late.pop();
            } else {
                self.out.picture(pic, slot.anchor(w * k, h * k, 0.5, 0.5).snapped(), 0.0, WHITE);
            }
        }
        match &it.node.kind {
            Kind::Text(x) => {
                let color = self.tone(x.tone, ink);
                // (half a heading at the lower edge of a list looks like a mistake; half a line says that there is more)
                let (r, top, end) = (it.rect.shift(dx, dy), self.clip.y, self.clip.bottom());
                let is_cut = x.role == Role::Head && it.mark == NONE && r.y < end && r.bottom() > end + 1.0 && r.y - top > r.h;
                if let Some(l) = it.laid.clone().filter(|_| !is_cut) {
                    let (text, align, role, brief) = (x.text.clone(), x.align, x.role, it.node.brief);
                    let known = self.texts.len();
                    self.made = self.made_of(role, ink.made).filter(|_| x.tone == Tone::Ink);
                    self.show(&text, &l, inner, align, color, role, ink.since);
                    self.made = None;
                    if let Some(p) = self.texts.get_mut(known) {
                        p.fits |= brief;
                    }
                }
            }
            Kind::Picture { pic, fit, tint, radius } => {
                let (pic, fit, tint, r) = (*pic, *fit, self.tone(*tint, ink), m.px(*radius));
                let (of, [focus, chosen, off]) = (it.node.part, it.node.stages);
                let at = if it.node.bleed { self.bled(inner) } else { inner };
                let s = ink.state;
                let (seen, t) = if focus.is_none() { (false, 0.0) } else { (s.focus > 0.0, s.focus) };
                if t < 1.0 {
                    let pic = if s.off && !off.is_none() { off } else if s.chosen && !chosen.is_none() { chosen } else { pic };
                    self.picture(pic, of, at, fit, r, tint);
                }
                if seen {
                    self.picture(focus, of, at, fit, r, faded(tint, t));
                }
            }
            Kind::Sign(s, tone) => {
                let (s, c) = (*s, self.tone(*tone, ink));
                self.sign(s, inner, c);
            }
            Kind::Disc { color, text } => {
                let own = || self.th.seats[text.parse::<usize>().unwrap_or(1).max(1).wrapping_sub(1) % 12];
                let (c, text) = (color.unwrap_or_else(own), text.clone());
                let d = inner.w.min(inner.h);
                self.disc(inner.anchor(d, d, 0.5, 0.5).snapped(), c, &text, self.tone(Tone::Note, ink));
            }
            Kind::Chart(c) => {
                let c = c.clone();
                let beside = t.items.get(it.parent).filter(|p| matches!(p.node.kind, Kind::Stack)).map(|p| p.kids.clone());
                let over = beside.and_then(|all| all.iter().map(|k| &t.items[*k]).find(|x| x.node.plate == Some(Plate::Bubble) && !x.gone).map(|x| x.rect.shift(dx, dy)));
                self.chart(&c, inner, over, ink);
            }
            Kind::Plot(p) => {
                let (p, at) = (p.clone(), parts::plot(it).shift(dx, dy));
                self.plot(&p, at, it.node.id);
            }
            Kind::Progress(p) => {
                let p = p.clamp(0.0, 1.0);
                let h = inner.h.min(m.px(14.0));
                let at = inner.anchor(inner.w, h, 0.5, 0.5).snapped();
                self.groove(at, at.x + at.w * p);
            }
            Kind::Steps { done, of } => {
                let (done, of) = (*done, *of);
                self.steps(inner, done, of, ink);
            }
            Kind::Switch(on) => {
                let on = *on;
                let at = parts::switch(it, self.th, m).shift(dx, dy);
                self.switch(at, on, it.node.id);
            }
            Kind::Slider { v, from, to, step, unit } => {
                let part = parts::share_of(*v, *from, *to);
                let track = parts::track(it, m).shift(dx, dy);
                let text = format!("{}{unit}", crate::ui::digits(*v, *step, it.node.fine));
                let text: Rc<str> = if self.fonts.comma { text.replace('.', ",") } else { text }.into();
                let numbered = !unit.is_empty();
                let x = track.x + track.w * part;
                let (w, h) = (m.px(self.th.knob_w), m.px(self.th.knob_h));
                self.groove(track.grow(0.0), x);
                let marks = it.node.marks.clone();
                self.marks(&marks, track, (*from, *to));
                self.plate(Rect::new(x - w / 2.0, track.center().1 - h / 2.0, w, h).snapped(), Plate::Knob, 0.0, false, false);
                if numbered {
                    let (w, edge) = (m.px(104.0), m.px(crate::parts::NUMBER - 104.0));
                    let at = Rect::new(inner.right() - w, inner.y, w, inner.h);
                    let id = it.node.id;
                    if let Some(x) = self.typed.iter().find(|x| x.id == id).cloned() {
                        return self.number(&x, Rect::new(at.x - edge, at.y, at.w + edge, at.h));
                    }
                    // (it looks like what can be written in as soon as somebody is there)
                    let mut color = ink.ink;
                    let field = it.node.fine > 0.0 && focus > 0.5 && !it.off;
                    if field {
                        color = self.plate(Rect::new(at.x - edge, at.y, at.w + edge, at.h), Plate::Field, 0.0, false, false).ink;
                    }
                    self.words(&text, Role::Table, if field { Rect { w: at.w - edge, ..at } } else { at }, 1.0, color, 1);
                }
            }
            Kind::Choice { .. } => self.choice(t, i, dx, dy, ink),
            Kind::Field { .. } => self.field(t, i, inner, focus),
            Kind::Keys { chords, pad, waiting } => {
                let (chords, pad, waiting) = (chords.clone(), *pad, waiting.clone());
                if let Some(w) = waiting {
                    return self.words(&w, Role::Body, inner, 1.0, ink.ink, 1);
                }
                let mut x = inner.right();
                for c in chords.iter().rev() {
                    let (pic, w, h) = self.art.keys(c, pad, m.hint, self.th.dark_hints);
                    let k = ((x - inner.x) / w).min(1.0);
                    if k < 0.4 {
                        break;
                    }
                    x -= w * k;
                    self.out.picture(pic, Rect::new(x, inner.y + (inner.h - h * k) / 2.0, w * k, h * k).snapped(), 0.0, WHITE);
                    x -= m.px(16.0);
                }
                if chords.is_empty() {
                    self.words(&Rc::from("–"), Role::Body, inner, 1.0, ink.note, 1);
                }
            }
            Kind::Explain { lines } => {
                let (text, lines) = (self.help.clone(), *lines);
                if !text.is_empty() {
                    let l = self.fonts.lay(&text, false, &m.styles[Role::Body as usize], inner.w, lines);
                    let l = if l.fits { l } else { self.fonts.lay(&text, false, &m.styles[Role::Note as usize], inner.w, lines) };
                    self.unexplained = !l.fits;
                    if l.fits {
                        self.show(&text, &l, inner, 0.0, ink.ink, Role::Body, ink.since);
                    }
                }
            }
            Kind::Hint { action, text } => {
                let (a, text, color) = (*action, text.clone(), self.tone(text.tone, ink));
                if let Some((pic, w, h)) = self.art.hint(a, self.typing, m.hint, self.th.dark_hints) {
                    let room = crate::tree::hint_room(m) * 1.6 - m.px(10.0);
                    let k = (room / w).min(1.0);
                    // next to its word
                    let x = inner.x + room - w * k;
                    self.out.picture(pic, Rect::new(x, inner.y + (inner.h - h * k) / 2.0, w * k, h * k).snapped(), 0.0, WHITE);
                    let at = Rect::new(inner.x + room + m.px(10.0), inner.y, inner.w - room - m.px(10.0), inner.h);
                    self.words(&text.text, text.role, at, 0.0, color, 1);
                }
            }
            Kind::More { word, mouse, touch } => {
                let (word, mouse, touch) = (word.clone(), mouse.clone(), touch.clone());
                match self.asks {
                    Asks::Nothing => {}
                    Asks::Mouse => self.words(&mouse, Role::Note, inner, 1.0, ink.note, 1),
                    Asks::Touch => self.words(&touch, Role::Note, inner, 1.0, ink.note, 1),
                    Asks::Buttons => {
                        let w = (self.fonts.width(&word, false, &m.styles[Role::Note as usize]) + 1.0).ceil().min(inner.w);
                        let at = Rect::new(inner.right() - w, inner.y, w, inner.h);
                        self.words(&word, Role::Note, at, 1.0, ink.note, 1);
                        if let Some((pic, w, h)) = self.art.hint(Action::Details, self.typing, m.hint, self.th.dark_hints) {
                            let x = at.x - m.px(10.0) - w;
                            self.out.picture(pic, Rect::new(x, inner.y + (inner.h - h) / 2.0, w, h).snapped(), 0.0, WHITE);
                        }
                    }
                }
            }
            Kind::Scroll { .. } => {
                let view = it.view.shift(dx, dy);
                self.within(view, |p| p.kids(t, i, dx - offset.0, dy - offset.1, ink));
                self.bar(t, i, dx, dy, offset.1);
                self.outside(t, i, view, offset.1);
            }
            Kind::Table(_) => {
                let view = it.view.shift(dx, dy);
                let kids = it.kids.clone();
                self.item(t, kids[0], dx, dy, ink, None);
                self.within(view, |p| {
                    for k in &kids[1..] {
                        p.item(t, *k, dx, dy - offset.1, ink, None);
                    }
                });
                self.bar(t, i, dx, dy, offset.1);
                self.outside(t, i, view, offset.1);
            }
            Kind::Places(p) => {
                let (pic, view, size) = (p.pic, it.view.shift(dx, dy), it.size);
                let points: Vec<(f32, f32)> = p.at.clone();
                let kids = it.kids.clone();
                self.within(view, |p| {
                    p.sideways = true;
                    let whole = Rect::new(view.x - offset.0, view.y - offset.1, size.0, size.1);
                    if let Some(pic) = pic {
                        p.picture(pic, Some(Rect::new(0.0, 0.0, 1.0, 1.0)), whole, Fit::Cover, 0.0, WHITE);
                    }
                    // a thread to where it belongs, if it was pushed away
                    for (k, (u, v)) in kids.iter().zip(points) {
                        let (x, y) = (whole.x + u * whole.w, whole.y + v * whole.h);
                        let r = t.items[*k].rect.shift(dx - offset.0, dy - offset.1);
                        if !r.grow(m.px(4.0)).contains(x, y) {
                            let d = m.px(14.0);
                            p.out.fill(Rect::new(x - d / 2.0, y - d / 2.0, d, d), d, p.th.ring_edge);
                        }
                    }
                    p.kids(t, i, dx - offset.0, dy - offset.1, ink);
                });
            }
            Kind::Rows(_) => self.rows(t, i, dx, dy, ink, offset.1),
            Kind::Carousel { .. } => self.carousel(t, i, inner, ink),
            Kind::Row { .. } | Kind::Column | Kind::Stack | Kind::Grid { .. } | Kind::Flow { .. } | Kind::Scene(_) => {
                if it.node.trail {
                    self.trail(t, i, dx, dy, ink);
                }
                self.kids(t, i, dx, dy, ink);
            }
            Kind::Space => {}
        }
    }

    // ---- controls ----

    /// A way with its filled part up to `x`.
    /// `ink`: of its rim and number if it has no colour.
    fn disc(&mut self, at: Rect, color: Color, text: &Rc<str>, ink: Color) {
        let on = if color[3] == 0 {
            self.out.ring(at, at.w, (2.0 * self.m.k).round().max(1.0), faded(ink, 0.6));
            ink
        } else {
            // a rim, so that a dark colour stands out from a dark ground
            let on = ink_on(color);
            self.out.fill(at.grow(1.5), at.w, [on[0], on[1], on[2], 130]);
            self.out.fill(at, at.w, color);
            on
        };
        if text.is_empty() {
            return;
        }
        // on a small one the number is smaller, too, and one of three digits anywhere
        let s = &self.m.styles[Role::Label as usize];
        let size = s.size.min((at.h * if text.len() > 1 { 0.68 } else { 0.76 }).round());
        let s = Style { size, min: s.min.min((at.h * 0.4).round()), ..s.clone() };
        let wide = if text.len() > 2 { at.w - self.m.px(3.0) } else { at.w };
        let l = self.fonts.lay(text, false, &s, wide, 1);
        self.show(text, &l, at, 0.5, on, Role::Label, None);
    }

    /// `over`: what lies over it. A text that would be half below that is left out.
    fn chart(&mut self, c: &Chart, at: Rect, over: Option<Rect>, ink: Ink) {
        let free_of = |r: &Rect| over.is_none_or(|o| !o.overlaps(r, 0.0));
        let m = self.m;
        let s = &m.styles[Role::Note as usize];
        let f = parts::chart(c, at, m, self.fonts);
        let (area, h, d, gap) = (f.area, f.line, f.disc, m.px(10.0));
        if area.w < d || area.h < d {
            return;
        }
        let under = (h / 2.0).ceil() + 1.0;
        let place = |(x, y): (f32, f32)| (area.x + x * area.w, area.bottom() - y * area.h);
        let thin = m.px(1.0).round().max(1.0);
        let mut free = f32::INFINITY;
        for (y, text) in &c.up {
            let y = place((0.0, *y)).1.round();
            self.out.fill(Rect::new(area.x, y, area.w, thin), 0.0, faded(ink.note, 0.35));
            if y + h / 2.0 > free {
                continue;
            }
            free = y - h / 2.0;
            let at = Rect::new(at.x, y - h / 2.0, f.up, h);
            if free_of(&at) {
                self.words(text, Role::Note, at, 1.0, ink.note, 1);
            }
        }
        // (every word, or every second, every third ...: the first step with which all of them fit stands evenly)
        let along: Vec<(f32, f32, f32)> = c.along.iter().map(|(x, text)| {
            let (x, w) = (place((*x, 0.0)).0.round(), self.fonts.width(text, false, s).ceil() + 1.0);
            (x, (x - w / 2.0).min(at.right() - w), w)
        }).collect();
        let fits = |step: usize| along.iter().step_by(step).zip(along.iter().skip(step).step_by(step)).all(|(a, b)| a.1 + a.2 + gap <= b.1);
        let step = (1..along.len()).find(|step| fits(*step)).unwrap_or(along.len().max(1));
        for (n, (&(x, from, w), (_, text))) in along.iter().zip(&c.along).enumerate() {
            self.out.fill(Rect::new(x, area.bottom(), thin, gap * 0.6), 0.0, faded(ink.note, 0.6));
            if n % step == 0 {
                let at = Rect::new(from, area.bottom() + under, w, h);
                if free_of(&at) {
                    self.words(text, Role::Note, at, 0.0, ink.note, 1);
                }
            }
        }
        for (x, text) in &c.marks {
            let x = place((x.clamp(0.0, 1.0), 0.0)).0.round();
            let (on, off) = (m.px(6.0).round().max(2.0), m.px(4.0).round().max(2.0));
            let mut y = area.y;
            while y < area.bottom() {
                self.out.fill(Rect::new(x, y, m.px(1.5).round().max(1.0), on.min(area.bottom() - y)), 0.0, faded(ink.note, 0.8));
                y += on + off;
            }
            let w = (self.fonts.width(text, false, s).ceil() + 1.0).min(area.w);
            // (as wide as the whole picture: rounded, its end less its width may lie before its beginning)
            let from = (x - w / 2.0).clamp(area.x, (area.right() - w).max(area.x));
            let at = Rect::new(from, area.y - h, w, h);
            if free_of(&at) {
                self.words(text, Role::Note, at, 0.0, ink.note, 1);
            }
        }
        if c.filled {
            // (stripes from top to bottom: few of them, however many points there are)
            let wide = (area.w / 400.0).max(1.0).ceil();
            let mut from = area.x;
            while from < area.right() {
                let w = wide.min(area.right() - from);
                let x = (from + w / 2.0 - area.x) / area.w;
                let mut low = area.bottom();
                for s in &c.curves {
                    let high = place((x, s.height_at(x).unwrap_or(0.0))).1.round().min(low);
                    if low > high {
                        self.out.fill(Rect::new(from, high, w, low - high), 0.0, s.color);
                    }
                    low = high;
                }
                from += w;
            }
        }
        let look = c.at.map(|x| x.clamp(0.0, 1.0));
        if let Some(x) = look {
            self.out.fill(Rect::new(place((x, 0.0)).0.round(), area.y, thin, area.h), 0.0, ink.ink);
        }
        let rim = m.px(2.0).max(1.5);
        for c in c.curves.iter().filter(|_| !c.filled) {
            // a rim here as well
            let line = m.px(if c.strong { 5.0 } else { 3.0 }).max(2.0);
            for (width, color) in [(line + rim, mixed(ink_on(c.color), c.color, 0.3)), (line, c.color)] {
                let first = c.points.first().map(|p| [*p, *p]);
                let pairs = c.points.windows(2).map(|w| [w[0], w[1]]);
                first.into_iter().chain(pairs).for_each(|[a, b]| self.out.line(place(a), place(b), width, color));
            }
        }
        for c in c.curves.iter().filter(|_| !c.filled) {
            // (one number alone is no line: it is a dot, too)
            let alone = c.points.first().filter(|_| c.points.len() == 1).copied();
            let Some(p) = look.and_then(|x| Some((x, c.height_at(x)?))).or(alone) else { continue };
            let ((x, y), r) = (place(p), m.px(5.0).max(3.0));
            let dot = Rect::new(x - r, y - r, 2.0 * r, 2.0 * r);
            let on = ink_on(c.color);
            self.out.fill(dot.grow(rim), 2.0 * r, on);
            self.out.fill(dot, 2.0 * r, c.color);
        }
        // (of a share the middle of what it fills)
        let low = |n: usize| if c.filled { n.checked_sub(1).and_then(|n| c.curves[n].points.last()).map_or(0.0, |p| p.1) } else { f32::NAN };
        let mut ends: Vec<(f32, (f32, f32), &Curve)> = Vec::new();
        for (n, s) in c.curves.iter().enumerate() {
            let Some(&(x, high)) = s.points.last() else { continue };
            let at = place((x, if c.filled { (high + low(n)) / 2.0 } else { high }));
            ends.push((at.1, at, s));
        }
        // (where the longest curve ends, also when there is time left at the right of it)
        let right = ends.iter().map(|e| e.1.0).fold(area.x, f32::max);
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        // (the words of the marks stand right above the field: no disc on them)
        let top = if c.marks.is_empty() { area.y } else { area.y + (d / 2.0).min(area.h / 2.0) };
        let apart = (f.step / f.columns as f32).min((area.bottom() - top) / ends.len().saturating_sub(1).max(1) as f32);
        let mut least = top;
        for e in &mut ends {
            e.0 = e.0.max(least);
            least = e.0 + apart;
        }
        let mut most = area.bottom();
        for (i, (y, end, c)) in ends.iter().enumerate().rev() {
            let y = y.min(most);
            most = y - apart;
            let x = right + d * parts::CHART_GAP + (i % f.columns) as f32 * f.step;
            if !free_of(&Rect::new(x, y - d / 2.0, d + f.names, d)) {
                continue;
            }
            // (it leads to the end of its curve, also where others have pushed it away)
            if (y - end.1).abs() > d * 0.25 || x - end.0 > d {
                self.out.line(*end, (x + d / 2.0, y), thin.max(m.px(1.5)), faded(c.color, 0.7));
            }
            self.disc(Rect::new(x, y - d / 2.0, d, d).snapped(), c.color, &c.text, ink.note);
            if f.names > 0.0 {
                let at = Rect::new(x + d + gap * 0.6, y - h / 2.0, f.names - gap * 0.6, h);
                let style = m.styles[Role::Note as usize];
                let name = if self.fonts.width(&c.name, false, &style) <= at.w { c.name.clone() } else { self.beginning(&c.name, &style, at.w) };
                self.words(&name, Role::Note, at, 0.0, ink.ink, 1);
            }
        }
    }

    /// A picture with fields, discs and the crosses of people without a pointer.
    /// A page of lines: numbers beside them, letters in cells of one width.
    fn lines(&mut self, p: &Lines, at: Rect) {
        let m = self.m;
        let g = parts::Cells::new(self.fonts, self.th, m);
        // (a page of its own: letters of seven colours are not for every wood and stone)
        let dark = contrast(self.th.look(Plate::Field).ink, WHITE) < 4.0;
        let paper: Color = if dark { [0x1c, 0x1f, 0x26, 255] } else { [0xfc, 0xf8, 0xee, 255] };
        let shade = |s: Shade| -> Color {
            let (light, deep): ([u8; 3], [u8; 3]) = match s {
                Shade::Plain => ([0xe6, 0xe6, 0xe6], [0x22, 0x22, 0x22]),
                Shade::Keyword => ([0xf0, 0x9a, 0xc0], [0x9a, 0x1f, 0x63]),
                Shade::Known => ([0x8c, 0xc8, 0xff], [0x0b, 0x4f, 0x9c]),
                Shade::Text => ([0xb4, 0xd9, 0x8a], [0x2f, 0x6b, 0x12]),
                Shade::Number => ([0xf2, 0xb8, 0x72], [0x99, 0x4a, 0x00]),
                Shade::Sign => ([0xb4, 0xba, 0xc6], [0x55, 0x55, 0x55]),
                Shade::Remark => ([0x9a, 0xa3, 0xb2], [0x6b, 0x67, 0x5c]),
            };
            let [r, g, b] = if dark { light } else { deep };
            [r, g, b, 255]
        };
        self.out.fill(at, 0.0, paper);
        self.out.clip(at);
        let beside = parts::Cells::beside(p.all);
        let left = at.x + beside as f32 * g.w;
        let cap = self.fonts.cap(g.chain);
        let cells = |(from, to): (usize, usize), y: f32| Rect::new(left + from as f32 * g.w, y, (to - from.min(to)) as f32 * g.w, g.h);
        for (n, row) in p.rows.iter().enumerate() {
            let y = at.y + n as f32 * g.h;
            if row.is_here {
                self.out.fill(Rect::new(at.x, y, at.w, g.h), 0.0, faded(shade(Shade::Plain), 0.07));
            }
            for f in &row.found {
                self.out.fill(cells(*f, y), m.px(4.0), faded(shade(Shade::Number), 0.35));
            }
            if let Some(f) = row.marked {
                self.out.fill(cells(f, y), 0.0, faded(shade(Shade::Known), 0.32));
            }
            let base = (y + (g.h + cap * g.size) / 2.0).round();
            let mut write = |text: &str, x: f32, color: Color, out: &mut List| {
                let from = out.glyphs.len() as u32;
                out.glyphs.extend(self.fonts.in_cells(g.chain, text, g.size, g.w, base).into_iter().map(|l| crate::text::Glyph { x: (l.x + x).round(), ..l }));
                let to = out.glyphs.len() as u32;
                if to > from {
                    out.cmds.push(Cmd::Text { glyphs: from..to, color, outline: 0.0 });
                }
            };
            if row.number > 0 {
                let number = row.number.to_string();
                let x = at.x + (beside - 1 - number.len().min(beside - 1)) as f32 * g.w - g.w / 2.0;
                write(&number, x, if row.is_here { shade(Shade::Plain) } else { shade(Shade::Remark) }, &mut self.out);
            }
            for (cell, text, s) in &row.pieces {
                write(text, left + *cell as f32 * g.w, shade(*s), &mut self.out);
            }
            for &(from, to, is_error) in &row.wrong {
                // (a wave under it, for those who see no red either)
                let color: Color = if is_error { [0xe2, 0x3a, 0x2c, 255] } else { shade(Shade::Number) };
                let (r, up) = (cells((from, to.max(from + 1)), y), m.px(4.0).max(2.0));
                let steps = (r.w / (up * 1.5)).ceil().max(2.0) as usize;
                let point = |i: usize| (r.x + r.w * i as f32 / steps as f32, r.bottom() - m.px(3.0) - if i % 2 == 0 { 0.0 } else { up });
                (0..steps).for_each(|i| self.out.line(point(i), point(i + 1), m.px(2.5).max(1.5), color));
            }
        }
        if let Some((row, cell)) = p.caret {
            let w = m.px(3.0).max(2.0);
            self.out.fill(Rect::new((left + cell as f32 * g.w - w / 2.0).round(), at.y + row as f32 * g.h, w, g.h), 0.0, shade(Shade::Plain));
        }
        if let Some(l) = &p.popup {
            let r = Rect::new(left + l.cell as f32 * g.w, at.y + l.row as f32 * g.h, l.wide as f32 * g.w, l.all.len() as f32 * g.h);
            self.out.fill(r.grow(m.px(3.0).max(2.0)), m.px(6.0), shade(Shade::Remark));
            self.out.fill(r, m.px(4.0), mixed(paper, shade(Shade::Known), 0.08));
            for (n, (text, note, s)) in l.all.iter().enumerate() {
                let y = r.y + n as f32 * g.h;
                if l.chosen == Some(n) {
                    self.out.fill(Rect::new(r.x, y, r.w, g.h), m.px(4.0), faded(shade(Shade::Known), 0.35));
                }
                let base = (y + (g.h + cap * g.size) / 2.0).round();
                let wide = |t: &str| t.chars().map(crate::text::cells).sum::<usize>() as f32 * g.w;
                let at_right = r.right() - wide(note) - g.w / 2.0;
                for (text, x, s) in [(text, r.x + g.w / 2.0, *s), (note, at_right, Shade::Remark)] {
                    let from = self.out.glyphs.len() as u32;
                    let all = self.fonts.in_cells(g.chain, text, g.size, g.w, base);
                    self.out.glyphs.extend(all.into_iter().map(|l| crate::text::Glyph { x: (l.x + x).round(), ..l }));
                    let to = self.out.glyphs.len() as u32;
                    if to > from {
                        self.out.cmds.push(Cmd::Text { glyphs: from..to, color: shade(s), outline: 0.0 });
                    }
                }
            }
        }
        let rows = (at.h / g.h) as usize;
        if p.all > rows {
            let h = (at.h * rows as f32 / p.all as f32).max(m.px(40.0));
            let y = at.y + (at.h - h) * (p.first as f32 / (p.all - 1).max(1) as f32).min(1.0);
            self.out.fill(Rect::new(at.right() - m.bar - m.px(4.0), y, m.bar, h).snapped(), m.bar / 2.0, faded(shade(Shade::Remark), 0.6));
        }
        self.out.pop();
    }

    fn plot(&mut self, p: &Plot, at: Rect, id: Id) {
        if let Some(l) = &p.lines {
            return self.lines(l, at);
        }
        let m = self.m;
        match p.pic {
            Some(pic) => self.picture(pic, None, at, Fit::Whole, 0.0, WHITE),
            None => self.out.fill(at, 0.0, faded(self.th.look(Plate::Groove).fill, 0.35)),
        }
        let place = |(x, y): (f32, f32)| (at.x + x * at.w, at.y + y * at.h);
        self.out.clip(at);
        for f in &p.fields {
            let c = f.corners.map(place);
            if !f.hollow {
                // (whoever chooses a place wants to see the land)
                self.out.quad(c, faded(f.color, if f.chosen { 0.28 } else { 0.16 }));
            }
            let line = m.px(if f.chosen { 5.0 } else { 3.0 }).max(1.5);
            for (width, color) in [(line + m.px(2.0).max(1.5), faded(ink_on(f.color), 0.55)), (line, f.color)] {
                (0..4).for_each(|i| self.out.line(c[i], c[(i + 1) % 4], width, color));
            }
        }
        let disc = |s: &Mark| {
            let (x, y) = place(s.at);
            let d = m.px(if s.chosen { 46.0 } else { 36.0 }).max(14.0);
            Rect::new(x - d / 2.0, y - d / 2.0, d, d).snapped()
        };
        // (names make way for the numbers)
        let mut taken: Vec<Rect> = p.discs.iter().filter(|s| !s.text.is_empty()).map(disc).collect();
        for f in &p.fields {
            let c = f.corners.map(place);
            let middle = (c.iter().map(|c| c.0).sum::<f32>() / 4.0, c.iter().map(|c| c.1).sum::<f32>() / 4.0);
            if !f.text.is_empty() {
                let s = &m.styles[Role::Label as usize];
                let (w, h) = (self.fonts.width(&f.text, false, s).ceil() + m.px(20.0), (s.size * s.line).ceil() + m.px(4.0));
                // (a small field at the side has its name beside it, not cut off)
                let x = (middle.0 - w / 2.0).min(at.right() - w).max(at.x);
                // (names of neighbours go above or below each other; the last
                // resort is no name, the colour and the list still tell)
                let spot = [0.0, 1.0, -1.0, 2.0, -2.0]
                    .into_iter()
                    .map(|n| Rect::new(x, middle.1 - h / 2.0 + n * (h + m.px(4.0)), w.min(at.w), h).snapped())
                    .find(|r| r.y >= at.y && r.bottom() <= at.bottom() && !taken.iter().any(|n| n.overlaps(r, 0.0)));
                if let Some(r) = spot {
                    taken.push(r);
                    self.out.fill(r, h / 2.0, f.color);
                    self.words(&f.text, Role::Label, r, 0.5, ink_on(f.color), 1);
                }
            }
            for (x, y) in c.into_iter().filter(|_| f.handles) {
                let d = m.px(18.0).max(8.0);
                let r = Rect::new(x - d / 2.0, y - d / 2.0, d, d).snapped();
                self.out.fill(r.grow(m.px(2.0).max(1.0)), d, ink_on(f.color));
                self.out.fill(r, d, f.color);
            }
        }
        for s in &p.discs {
            let r = disc(s);
            let d = r.w;
            if s.chosen || s.wrong {
                let line = m.px(5.0).max(2.0);
                let color = if s.wrong { [226, 58, 44, 255] } else { WHITE };
                self.out.ring(r.grow(line + 2.0), d, line + 1.0, [0, 0, 0, 160]);
                self.out.ring(r.grow(line + 1.0), d, line, color);
            }
            self.disc(r, s.color, &s.text, s.color);
        }
        for (width, color) in [(m.px(9.0).max(4.5), [0, 0, 0, 150]), (m.px(5.0).max(2.5), [226, 58, 44, 255])] {
            for s in p.strokes.iter().flat_map(|s| s.windows(2)) {
                self.out.line(place(s[0]), place(s[1]), width, color);
            }
        }
        for (seat, _, c, down) in self.crosses.clone().into_iter().filter(|c| c.1 == id) {
            let (x, y) = place(c);
            let color = if self.several { self.th.seats[seat % 12] } else { WHITE };
            let (r, line) = (m.px(if down { 13.0 } else { 20.0 }).max(7.0), m.px(4.0).max(2.0));
            for (line, color) in [(line * 2.0, [0, 0, 0, 170]), (line, color)] {
                for (a, b) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    self.out.line((x + a * r * 0.35, y + b * r * 0.35), (x + a * r * 1.5, y + b * r * 1.5), line, color);
                }
            }
        }
        self.out.pop();
    }

    /// Places on a track, each as a line in its colour with a dark edge.
    fn marks(&mut self, marks: &[(f32, Color)], track: Rect, (from, to): (f32, f32)) {
        let (w, h) = (self.m.px(4.0).max(2.0), track.h + self.m.px(10.0));
        let mut last = f32::MIN;
        for (v, color) in marks.iter().filter(|(v, _)| (from..=to).contains(v) && to > from) {
            let x = (track.x + track.w * (v - from) / (to - from) - w / 2.0).round();
            // (what lies on top of each other is seen once)
            if x < last + w {
                continue;
            }
            last = x;
            let at = Rect::new(x, track.center().1 - h / 2.0, w, h).snapped();
            self.out.fill(at.grow(1.0), w / 2.0, [0, 0, 0, 160]);
            self.out.fill(at, w / 2.0, *color);
        }
    }

    fn groove(&mut self, at: Rect, x: f32) {
        self.plate(at, Plate::Groove, 0.0, false, false);
        if x > at.x + 1.0 {
            self.plate(Rect { w: x - at.x, ..at }, Plate::Level, 0.0, false, false);
        }
    }

    /// Marks beside each other, filled as far as it is done.
    fn steps(&mut self, at: Rect, done: u16, of: u16, ink: Ink) {
        let d = at.h.min(self.m.px(14.0)).round();
        let step = self.m.px(STEP).min(at.w / f32::from(of.max(1)));
        if step < d + 2.0 {
            let at = at.anchor(at.w, d, 0.5, 0.5).snapped();
            return self.groove(at, at.x + at.w * f32::from(done) / f32::from(of.max(1)));
        }
        let full = self.th.look(Plate::Level).fill;
        let y = (at.y + (at.h - d) / 2.0).round();
        for n in 0..of {
            let one = Rect::new((at.x + step * f32::from(n)).round(), y, d, d);
            if n < done {
                // (a dark rim, so that it can be told from any ground)
                self.out.fill(one.grow(1.0), d, faded([0, 0, 0, 255], 0.6));
                self.out.fill(one, d, full);
            } else {
                self.out.ring(one, d, self.m.px(2.0).max(1.0), faded(ink.note, 0.75));
            }
        }
    }

    /// Dots from the disc in one child to that in the next one, if that is beside it.
    fn trail(&mut self, t: &Tree, i: usize, dx: f32, dy: f32, ink: Ink) {
        fn disc(t: &Tree, i: usize) -> Option<Rect> {
            let it = &t.items[i];
            if matches!(it.node.kind, Kind::Disc { .. }) { Some(it.rect) } else { it.kids.iter().find_map(|k| disc(t, *k)) }
        }
        let all: Vec<Rect> = t.items[i].kids.iter().filter_map(|k| disc(t, *k)).map(|r| r.shift(dx, dy)).collect();
        let (dot, step) = (self.m.px(7.0).round().max(2.0), self.m.px(17.0));
        for pair in all.windows(2) {
            let middle = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let ((ax, ay), (bx, by)) = (middle(&pair[0]), middle(&pair[1]));
            let long = (bx - ax).hypot(by - ay);
            // (the first of the next line is no neighbour)
            if bx <= ax || long <= 1.0 {
                continue;
            }
            // none of them under a disc or what is around it
            let (from, to) = (pair[0].w * 0.62, long - pair[1].w * 0.62);
            let count = ((to - from) / step).floor();
            if count < 1.0 {
                continue;
            }
            let first = (from + to - (count - 1.0) * step) / 2.0;
            for n in 0..count as usize {
                let part = (first + n as f32 * step) / long;
                let (x, y) = (ax + (bx - ax) * part, ay + (by - ay) * part);
                let at = Rect::new(x - dot / 2.0, y - dot / 2.0, dot, dot).snapped();
                self.out.fill(at.grow(1.0), dot, faded([0, 0, 0, 255], 0.45));
                self.out.fill(at, dot, faded(ink.note, 0.9));
            }
        }
    }

    fn switch(&mut self, at: Rect, on: bool, id: Id) {
        let own = &self.th.switch;
        if !own.picture.is_empty()
            && let Some((pic, seen, _)) = self.frame_picture(&own.picture, 0.0, 0)
        {
            // on its way through the pictures between
            let (frames, to) = (own.frames.max(1.0), f32::from(on));
            let pos = self.slides.entry(id).or_insert(to);
            let way = to - *pos;
            *pos = if self.calm || way.abs() < 0.02 { to } else { *pos + way * (1.0 - (-self.dt * 16.0).exp()) };
            self.again |= *pos != to;
            let n = (*pos * (frames - 1.0)).round();
            let part = Rect::new(n / frames, 0.0, 1.0 / frames, 1.0);
            return self.out.cmds.push(Cmd::Picture { pic, at, part, radius: 0.0, tint: faded(WHITE, seen) });
        }
        self.plate(at, if on { Plate::Level } else { Plate::Groove }, 0.0, false, false);
        let rim = self.m.px(4.0);
        let d = at.h - 2.0 * rim;
        let x = if on { at.right() - rim - d } else { at.x + rim };
        let knob = Rect::new(x, at.y + rim, d, d).snapped();
        let l = self.plate(knob, Plate::Knob, 0.0, false, false);
        // not by colour alone
        let s = if on { Sign::Check } else { Sign::Cross };
        self.sign(s, knob.grow(-d * 0.2), if on { l.ink } else { faded(l.ink, 0.6) });
    }

    fn choice(&mut self, t: &Tree, i: usize, dx: f32, dy: f32, ink: Ink) {
        let m = self.m;
        let it = &t.items[i];
        let Kind::Choice { names, at, tabs, .. } = &it.node.kind else { return };
        let body = parts::choice_box(it, m).shift(dx, dy);
        let hints = match (*tabs, it.node.key) {
            (true, _) => [Some(Action::PreviousTab), Some(Action::NextTab)],
            (_, k) => [None, k],
        };
        let mut pictures = Vec::new();
        for (n, a) in hints.into_iter().enumerate() {
            if let Some(a) = a
                && let Some((pic, w, h)) = self.art.hint(a, self.typing, m.hint, self.th.dark_hints)
            {
                // (Shift and the key that is shown anyway: too wide for its place, and nobody could read it)
                if *tabs && n == 0 && w > 1.8 * m.hint {
                    continue;
                }
                // (on a tab it has what its name leaves)
                let mut beside = |from: usize, to: usize, name: &str| {
                    let wide = it.parts.get(to).zip(it.parts.get(from)).map_or(f32::INFINITY, |(b, a)| b - a);
                    (wide - self.fonts.width(name, false, &m.styles[Role::Label as usize])) / 2.0 - m.px(8.0)
                };
                let last = names.len().saturating_sub(1);
                let room = match (n, it.edge) {
                    (_, false) => m.hint,
                    (0, _) => beside(0, 1, names.first().map_or("", |n| n)),
                    _ => beside(last, last + 1, names.last().map_or("", |n| n)),
                };
                let k = (m.hint.min(room.max(0.5 * m.hint)) / w).min(1.0);
                let x = match (n, it.edge) {
                    // (both behind the tabs, one after the other)
                    (_, false) => body.right() + m.px(10.0) + pictures.len() as f32 * crate::tree::hint_room(m),
                    (0, _) => body.x + m.px(8.0).min((room - w * k).max(0.0) + m.px(4.0)),
                    _ => body.right() - m.px(8.0).min((room - w * k).max(0.0) + m.px(4.0)) - w * k,
                };
                pictures.push((pic, x, w * k, h * k));
            }
        }
        let at_height = |(x, w, h): (f32, f32, f32)| Rect::new(x, body.y + (body.h - h) / 2.0, w, h).snapped();
        // (on the tabs themselves they come after these)
        let (over, beside) = if it.edge { (pictures, Vec::new()) } else { (Vec::new(), pictures) };
        for (pic, x, w, h) in beside {
            self.out.picture(pic, at_height((x, w, h)), 0.0, WHITE);
        }
        // whoever is there with a pointer: what is under it answers, not all of them together
        let who = if it.off { Vec::new() } else { self.at(it.node.id, 0) };
        let under = |r: Rect| who.iter().filter(|h| h.points.is_some_and(|(x, y)| r.contains(x, y))).map(|h| h.t).fold(0.0, f32::max);
        let mut l = self.plate(body, Plate::Strip, 0.0, false, false);
        if l.fill[3] == 0 && l.picture.is_empty() {
            // it is written on what is under it
            (l.ink, l.note) = (ink.ink, ink.note);
        }
        if !it.parts.is_empty() {
            for (n, name) in names.iter().enumerate() {
                let r = parts::option(it, self.th, m, n).shift(dx, dy);
                let own = Own { seed: it.node.id.at(n).0, paint: None };
                // (the one that is chosen already does nothing)
                let focus = if n == *at { 0.0 } else { under(r) };
                let l = self.boxed(r, (Plate::Tab, self.th.look(Plate::Tab)), own, focus, n == *at, false);
                if focus > 0.0 {
                    self.glow(r, (l.radius * m.k).min(r.h / 2.0), focus, Some(&l));
                }
                let pad = m.px(8.0);
                self.made = self.made_of(Role::Label, self.th.letters_named(&l.letters));
                let ink = if n != *at && n < 16 && it.node.shut & 1 << n != 0 { faded(l.ink, 0.45) } else { l.ink };
                self.words(name, Role::Label, r.inset(Sides::of(pad, 0.0)), 0.5, ink, 1);
                self.made = None;
            }
            for (pic, x, w, h) in over {
                self.out.picture(pic, at_height((x, w, h)), 0.0, WHITE);
            }
            return;
        }
        if parts::drops(it, self.th) {
            return self.drop_field(names.get(*at), body, (self.th.look(Plate::Field).pad_x, under(body)), it.off);
        }
        let (left, right) = parts::arrows(it, m);
        let d = m.px(30.0);
        let middle = Rect::new(left.right() + dx, body.y, right.x - left.right(), body.h);
        for r in [left.shift(dx, dy), right.shift(dx, dy)].into_iter().chain(it.node.opens.then_some(middle)) {
            let t = under(r);
            if t > 0.0 {
                self.glow(r, m.px(8.0), t, None);
            }
        }
        for (s, r) in [(Sign::Left, left), (Sign::Right, right)] {
            self.sign(s, r.shift(dx, dy).anchor(d, d, 0.5, 0.5), l.ink);
        }
        if let Some(n) = names.get(*at) {
            let mut r = middle;
            let mut n = n.clone();
            if it.node.opens && self.th.quiet_lists {
                n = n.trim_end_matches(crate::page::SIGN_ROOM).into();
            } else if it.node.opens {
                // the sign stands in the blank behind the name, or at the end of the room for it
                let d = m.px(22.0);
                let bare = n.trim_end_matches(crate::page::SIGN_ROOM);
                let laid = self.fonts.lay(&n, false, &m.styles[Role::Label as usize], r.w, 1);
                if laid.fits && bare.len() < n.len() {
                    self.sign(Sign::Down, Rect::new(r.x + (r.w + laid.w) / 2.0 - d, r.y, d, r.h), l.note);
                } else {
                    n = bare.into();
                    let (style, less) = (&m.styles[Role::Label as usize], r.w - d - m.px(6.0));
                    let laid = self.fonts.lay(&n, false, style, less, 1);
                    // (a name that has room only without the sign is more important)
                    if laid.fits || !self.fonts.lay(&n, false, style, r.w, 1).fits {
                        r.w = less;
                        let end = if laid.fits { r.x + (r.w + laid.w) / 2.0 } else { r.right() };
                        self.sign(Sign::Down, Rect::new(end + m.px(6.0), r.y, d, r.h), l.note);
                    }
                }
            }
            self.made = self.made_of(Role::Label, self.th.letters_named(&l.letters));
            self.name(&n, r, l.ink);
            self.made = None;
        }
    }

    /// What is chosen in a field whose press opens the list of all, and the sign for that at its end.
    fn drop_field(&mut self, name: Option<&Rc<str>>, at: Rect, (pad, t): (f32, f32), off: bool) {
        let m = self.m;
        let l = self.plate(at, Plate::Field, 0.0, false, false);
        if t > 0.0 {
            self.glow(at, (l.radius * m.k).min(at.h / 2.0), t, None);
        }
        let (pad, d) = (m.px(pad), m.px(22.0));
        if !off {
            self.sign(Sign::Down, Rect::new(at.right() - pad - d, at.y, d, at.h), l.note);
        }
        let Some(name) = name else { return };
        let name: Rc<str> = name.trim_end_matches(crate::page::SIGN_ROOM).into();
        let r = at.inset(Sides { left: pad, right: pad * 0.7 + d + m.px(4.0), ..Sides::default() });
        let style = m.styles[Role::Label as usize];
        let one = self.fonts.lay(&name, false, &style, r.w, 1);
        if one.fits {
            return self.show(&name, &one, r, 0.0, l.ink, Role::Label, None);
        }
        // (a long name in two lines, if they have room above each other)
        let line = style.line.min((((at.h / 2.0).floor() - 0.01) / style.min).max(1.0));
        let two = self.fonts.lay(&name, false, &Style { size: style.min, line, ..style }, r.w, 2);
        if two.fits && two.h <= at.h + 0.5 {
            return self.show(&name, &two, r.anchor(r.w, two.h, 0.0, 0.5).snapped(), 0.0, l.ink, Role::Label, None);
        }
        self.show(&name, &one, r, 0.0, l.ink, Role::Label, None);
    }

    /// The name of what is chosen, on one line; one that is too long for that on two, if they have room
    /// above each other.
    fn name(&mut self, s: &Rc<str>, at: Rect, color: Color) {
        let style = self.m.styles[Role::Label as usize];
        let one = self.fonts.lay(s, false, &style, at.w, 1);
        if !one.fits {
            let size = style.size.min((at.h / (2.0 * style.line).max(1.0)).floor()).max(style.min);
            // (a little closer together than usual, if they have to)
            let line = style.line.min((((at.h / 2.0).floor() - 0.01) / size).max(1.0));
            let two = self.fonts.lay(s, false, &Style { size, line, ..style }, at.w, 2);
            if two.fits && two.h <= at.h + 0.5 {
                return self.show(s, &two, at.anchor(at.w, two.h, 0.5, 0.5).snapped(), 0.5, color, Role::Label, None);
            }
        }
        self.show(s, &one, at, 0.5, color, Role::Label, None);
    }

    fn field(&mut self, t: &Tree, i: usize, inner: Rect, focus: f32) {
        let m = self.m;
        let it = &t.items[i];
        let Kind::Field { text, hint, secret, .. } = &it.node.kind else { return };
        let l = self.plate(field_box(it, inner, m), Plate::Field, focus * 0.0, false, false);
        let pad = m.px(l.pad_x);
        let typed = self.typed.iter().find(|x| x.id == it.node.id).cloned();
        // (what a message asks for, such as a name, is nothing to look for)
        let sign = it.node.key == Some(Action::Search) && it.node.id != crate::node::id("text");
        let mut at = inner.inset(Sides::of(pad, 0.0));
        if sign {
            let d = m.px(30.0);
            self.sign(Sign::Search, Rect::new(at.x, at.y, d, at.h).anchor(d, d, 0.5, 0.5), l.note);
            at = at.inset(Sides { left: d + m.px(10.0), ..Sides::default() });
        }
        // (in the middle it is written as the value of a choice)
        let (mid, role) = if it.node.justify == Align::Center { (0.5, Role::Label) } else { (0.0, Role::Body) };
        let shown = |s: &str| if *secret { "•".repeat(s.chars().count()) } else { s.to_string() };
        if it.node.least_h >= crate::node::MANY_LINES && !*secret {
            at = at.inset(Sides::of(0.0, m.px(10.0)));
            let style = m.styles[Role::Body as usize];
            let most = ((at.h / (style.size * style.line).max(1.0)) as usize).max(1);
            if typed.is_none() && text.is_empty() {
                let laid = self.fonts.lay(hint, false, &style, at.w, most.min(20) as u16);
                // (where the first letter will be)
                at.h = laid.h.min(at.h);
                return self.show(hint, &laid, at, 0.0, l.note, Role::Body, None);
            }
            if typed.as_ref().is_some_and(|x| x.sign) {
                let r = parts::board(it, m).shift(inner.x - it.inner().x, inner.y - it.inner().y);
                let d = m.px(36.0);
                self.sign(Sign::Keyboard, r.anchor(d, d, 0.5, 0.5), l.note);
                at.w = (r.x - at.x).max(0.0);
            }
            let (text, caret) = typed.map_or((text.clone(), None), |x| (Rc::from(&*x.text), Some((x.from, x.caret, x.moved))));
            return self.many_lines(&text, (it.node.id, caret), at, most, l.ink);
        }
        let Some(x) = typed else {
            let empty = text.is_empty();
            let (s, c): (Rc<str>, Color) = if empty { (hint.clone(), l.note) } else { (shown(text).into(), l.ink) };
            let style = &m.styles[role as usize];
            let laid = self.fonts.lay(&s, false, style, at.w, 1);
            if laid.fits || empty {
                return self.show(&s, &laid, at, mid, c, role, None);
            }
            // people write what they like: its beginning, the rest is there while they type
            let s = self.beginning(&s, style, at.w);
            let laid = self.fonts.lay(&s, false, style, at.w, 1);
            return self.show(&s, &laid, at, mid, c, role, None);
        };
        if x.sign {
            let r = parts::board(it, m).shift(inner.x - it.inner().x, inner.y - it.inner().y);
            let d = m.px(36.0);
            self.sign(Sign::Keyboard, r.anchor(d, d, 0.5, 0.5), l.note);
            at.w = (r.x - at.x).max(0.0);
        }
        let text = shown(&x.text);
        if mid > 0.0 {
            let free = (at.w - m.px(10.0) - self.fonts.width(&text, false, &m.styles[Role::Body as usize])).max(0.0);
            at = at.inset(Sides { left: (free * mid).round(), ..Sides::default() });
        }
        self.typing_in(&text, (x.from, x.caret, x.moved), at, l.ink, it.node.id);
    }

    /// A number while somebody types it.
    fn number(&mut self, x: &Typed, r: Rect) {
        let (m, r) = (self.m, r.anchor(r.w, r.h.min(self.m.px(56.0)), 0.5, 0.5));
        let l = self.plate(r, Plate::Field, 0.0, false, false);
        let at = r.inset(Sides::of(m.px(10.0), 0.0));
        if x.marked {
            let w = self.fonts.width(&x.text, false, &m.styles[Role::Body as usize]);
            let mark = Rect { w: (w + m.px(4.0)).min(at.w), ..at.anchor(at.w, m.px(36.0), 0.0, 0.5) };
            self.out.fill(mark, m.px(4.0), faded(self.th.accent, 0.5));
        }
        self.typing_in(&x.text, (x.caret, x.caret, 0.0), at, l.ink, Id::NONE);
    }

    /// As much of a text as there is room for, and "…".
    fn beginning(&mut self, text: &str, style: &crate::text::Style, w: f32) -> Rc<str> {
        let line = text.lines().next().unwrap_or("");
        let letters: Vec<char> = line.chars().collect();
        let all = self.fonts.width(line, false, style).max(1.0);
        let mut n = letters.len().min((letters.len() as f32 * w / all) as usize + 2);
        loop {
            let head: String = letters[..n].iter().collect();
            let head = format!("{}…", head.trim_end());
            if n == 0 || self.fonts.width(&head, false, style) <= w {
                return head.into();
            }
            n -= 1;
        }
    }

    /// Text in as many lines as it needs, of which `most` are seen: with a caret those around it,
    /// else the first ones, and what is marked from there to the other number. They stay where they were as long as the caret
    /// is seen there.
    fn many_lines(&mut self, text: &str, (id, typed): (Id, Option<(usize, usize, f32)>), at: Rect, most: usize, ink: Color) {
        let caret = typed.map(|t| t.1);
        let m = self.m;
        let s = m.styles[Role::Body as usize];
        let s = crate::text::Style { min: s.size, ..s };
        let lines = self.fonts.wrap(text, &s, at.w - m.px(6.0));
        let step = s.size * s.line;
        let here = caret.map(|c| lines.iter().rposition(|l| l.0 <= c).unwrap_or(0));
        let moved = typed.map_or(0, |t| t.2 as usize).min(lines.len().saturating_sub(most));
        let from = here.map_or(0, |h| moved.clamp((h + 1).saturating_sub(most), h));
        self.out.clip(at);
        for (n, (first, line)) in lines.iter().enumerate().skip(from).take(most) {
            let row = Rect { y: at.y + (n - from) as f32 * step, h: step, ..at };
            // (the rest is there as soon as somebody writes on)
            let cut = caret.is_none() && n + 1 == from + most && lines.len() > n + 1;
            let line: Rc<str> = if cut { format!("{}…", line.trim_end()).into() } else { line.as_str().into() };
            if let Some((a, b, _)) = typed {
                self.write(id, (*first, &line), (a, b, from as f32), row, &s);
            }
            let laid = self.fonts.lay(&line, false, &s, f32::INFINITY, 1);
            self.lay_down(&laid, Rect { w: laid.w, ..row }, 0.0, 0.5, ink, Role::Body);
            if let Some(c) = caret.filter(|_| here == Some(n) && (self.calm || self.now.rem_euclid(1.0) < 0.6)) {
                let head: String = line.chars().take(c - first).collect();
                let x = self.fonts.width(&head, false, &s);
                let h = (s.size * 1.15).round();
                self.out.fill(Rect::new(at.x + x, row.y + (step - h) / 2.0, m.px(3.0).max(2.0), h).snapped(), 0.0, ink);
            }
        }
        self.out.pop();
        self.again |= caret.is_some() && !self.calm;
    }

    /// Notes where the letters of a line are, and puts a mark under those between both numbers. `at`: from where its text begins.
    fn write(&mut self, id: Id, (first, line): (usize, &str), (a, b, moved): (usize, usize, f32), at: Rect, s: &crate::text::Style) {
        let ends: Vec<usize> = line.char_indices().map(|c| c.0).chain([line.len()]).collect();
        let begins: Vec<f32> = ends.iter().map(|n| at.x + self.fonts.width(&line[..*n], false, s)).collect();
        let place = |n: usize| begins[n.clamp(first, first + begins.len() - 1) - first];
        let (from, to) = (place(a.min(b)), place(a.max(b)));
        if to > from {
            let h = (s.size * 1.3).round();
            self.out.fill(Rect::new(from, at.y + (at.h - h) / 2.0, to - from, h).snapped(), self.m.px(3.0), faded(self.th.accent, 0.5));
        }
        self.written.push(Written { id, first, at, begins, moved });
    }

    /// Text with a caret, moved so that the caret is seen, and what is marked from there to the other number. It stays where it
    /// was as long as the caret is seen there: else it would run away under the pointer of whoever marks a part.
    pub fn typing_in(&mut self, text: &str, (from, caret, moved): (usize, usize, f32), at: Rect, ink: Color, id: Id) {
        let m = self.m;
        let s = m.styles[Role::Body as usize];
        let s = crate::text::Style { min: s.size, ..s };
        let head: String = text.chars().take(caret).collect();
        // without the last space the width would be wrong
        let x = self.fonts.width(&head, false, &s);
        let laid = self.fonts.lay(&Rc::from(text), false, &s, f32::INFINITY, 1);
        let thick = m.px(3.0).max(2.0);
        let room = thick + m.px(6.0) - at.w;
        let dx = moved.min(laid.w + room).clamp((x + room).max(0.0), x.max(x + room).max(0.0));
        self.out.clip(at);
        self.write(id, (0, text), (from, caret, dx), Rect { x: at.x - dx, ..at }, &s);
        self.lay_down(&laid, Rect { x: at.x - dx, w: laid.w, ..at }, 0.0, 0.5, ink, Role::Body);
        if self.calm || self.now.rem_euclid(1.0) < 0.6 {
            let h = (s.size * 1.15).round();
            self.out.fill(Rect::new(at.x - dx + x, at.y + (at.h - h) / 2.0, thick, h).snapped(), 0.0, ink);
        }
        self.out.pop();
        self.again |= !self.calm;
    }

    // ---- windows ----

    fn bar(&mut self, t: &Tree, i: usize, dx: f32, dy: f32, at: f32) {
        if let Some((rail, grip)) = parts::bar(&t.items[i], at, self.m) {
            self.plate(rail.shift(dx, dy).snapped(), Plate::Rail, 0.0, false, false);
            self.plate(grip.shift(dx, dy).snapped(), Plate::Grip, 0.0, false, false);
        } else if self.th.bar_stays
            && let Some(rail) = parts::still_bar(&t.items[i], self.m)
        {
            self.plate(rail.shift(dx, dy).snapped(), Plate::Rail, 0.0, false, false);
        }
    }

    /// Where the others are who cannot be seen in this window.
    fn outside(&mut self, t: &Tree, i: usize, view: Rect, at: f32) {
        if !self.several {
            return;
        }
        let it = &t.items[i];
        let (mut up, mut down) = (Vec::new(), Vec::new());
        for h in &self.here {
            let y = if h.id == it.node.id {
                Some((h.index / it.cols.max(1)) as f32 * it.step.1 + it.step.1 / 2.0)
            } else {
                t.find(h.id).filter(|j| t.items[*j].window == i).map(|j| t.items[t.items[j].target].rect.center().1 - it.view.y)
            };
            match y {
                Some(y) if y < at => up.push(h.seat),
                Some(y) if y > at + it.view.h => down.push(h.seat),
                _ => {}
            }
        }
        let (d, h) = self.token_size();
        for (list, y) in [(up, view.y), (down, view.bottom() - h)] {
            for (n, seat) in list.into_iter().enumerate() {
                self.seat_badge(Rect::new(view.right() - d * (1.6 + n as f32), y, d, h), seat);
            }
        }
    }

    fn rows(&mut self, t: &mut Tree, i: usize, dx: f32, dy: f32, ink: Ink, at: f32) {
        let it = &t.items[i];
        let Kind::Rows(r) = &it.node.kind else { return };
        let (make, count, letters) = (r.row.clone(), r.count, r.letters.clone());
        let (view, cols, step, list) = (it.view.shift(dx, dy), it.cols.max(1), it.step, it.node.id);
        let gap = it.node.gap.map_or(self.m.gap, |g| self.m.px(g));
        let first = ((at - gap) / step.1).max(0.0) as usize * cols;
        let last = (((at + view.h) / step.1).ceil().max(0.0) as usize * cols).min(count);
        let mut kept = std::mem::take(&mut t.items[i].rows);
        if kept.len() > 400 {
            kept.retain(|n, _| (first..last).contains(n));
        }
        self.within(view, |p| {
            for n in first..last {
                let tree = kept.entry(n).or_insert_with(|| {
                    let mut tree = Tree::new(make(n));
                    let room = Rect::new(0.0, 0.0, step.0 - gap, step.1 - gap);
                    Lay { t: &mut tree, fonts: p.fonts, th: p.th, m: p.m }.run(room);
                    tree
                });
                let x = view.x + (n % cols) as f32 * step.0;
                let y = view.y + (n / cols) as f32 * step.1 - at;
                p.item(tree, 0, x.round(), y.round(), ink, Some((list, n)));
            }
        });
        t.items[i].rows = kept;
        self.bar(t, i, dx, dy, at);
        self.outside(t, i, view, at);
        if letters.len() > 1 {
            let strip = parts::strip(&t.items[i], self.m).shift(dx, dy);
            self.letters(strip, &letters, first, last);
        }
    }

    /// First letters from top to bottom; those in view are marked.
    fn letters(&mut self, at: Rect, of: &[(char, usize)], first: usize, last: usize) {
        let s = self.m.styles[Role::Note as usize];
        let h = (s.min * 1.25).max(at.h / of.len() as f32);
        let room = ((at.h / h) as usize).max(1);
        // not enough room: every second, third … letter
        let every = of.len().div_ceil(room);
        let l = self.th.look(Plate::Panel);
        // (as for a text with this colour: where it could not be read the others step back)
        let (ink, strong) = if contrast(self.th.accent, l.ink) > 5.0 { (faded(l.note, 0.62), l.ink) } else { (l.note, self.th.accent) };
        for (n, group) in of.chunks(every).enumerate() {
            let end = of.get((n + 1) * every).map_or(usize::MAX, |x| x.1);
            let here = group[0].1 < last && end > first;
            let y = at.y + n as f32 * at.h / of.len().div_ceil(every) as f32;
            let r = Rect::new(at.x, y, at.w, at.h / of.len().div_ceil(every) as f32);
            let text: Rc<str> = group[0].0.to_string().into();
            let style = crate::text::Style { size: s.min, ..s };
            let laid = self.fonts.lay(&text, false, &style, r.w, 1);
            self.lay_down(&laid, r, 0.5, 0.5, if here { strong } else { ink }, Role::Note);
        }
    }

    fn carousel(&mut self, t: &Tree, i: usize, inner: Rect, ink: Ink) {
        let m = self.m;
        let it = &t.items[i];
        let Kind::Carousel { stops, at } = &it.node.kind else { return };
        let who = self.at(it.node.id, 0);
        let pos = self.slides.entry(it.node.id).or_insert(*at as f32);
        let way = *at as f32 - *pos;
        *pos = if self.calm || way.abs() < 0.004 { *at as f32 } else { *pos + way * (1.0 - (-self.dt * 14.0).exp()) };
        self.again |= *pos != *at as f32;
        let pos = *pos;
        let (left, right) = parts::arrows(it, m);
        let (left, right) = (left.shift(inner.x - it.inner().x, inner.y - it.inner().y), right.shift(inner.x - it.inner().x, inner.y - it.inner().y));
        let h = inner.h - m.px(16.0);
        let w = (h * 1.25).min(inner.w - 2.0 * left.w);
        let names = m.styles[Role::Label as usize];
        let notes = m.styles[Role::Note as usize];
        let (name_h, note_h) = ((names.size * names.line).ceil(), (notes.size * notes.line).ceil());
        let mut order: Vec<usize> = (0..stops.len()).filter(|n| (*n as f32 - pos).abs() < 3.5).collect();
        order.sort_by(|a, b| (*b as f32 - pos).abs().total_cmp(&(*a as f32 - pos).abs()));
        self.within(inner.grow(m.px(12.0)), |p| {
            for n in order {
                let off = n as f32 - pos;
                let k = (1.0 - 0.16 * off.abs()).max(0.55);
                let card = Rect::new(0.0, 0.0, w, h);
                // side by side, the smaller ones closer together
                let (near, far) = (off.abs().min(1.0), (off.abs() - 1.0).max(0.0));
                let away = near * (w * 0.92 + m.px(14.0)) + far * (w * 0.76 + m.px(14.0));
                let x = inner.center().0 + away * off.signum() - w * k / 2.0;
                let y = inner.center().1 - h * k / 2.0;
                p.out.push(State { scale: k, dx: x.round(), dy: y.round(), alpha: (1.0 - 0.28 * off.abs()).max(0.0), ..State::default() });
                let front = off.abs() < 0.5;
                let clip = std::mem::replace(&mut p.clip, card.grow(1e5));
                let focus = if front { who.iter().map(|h| h.t).fold(0.0, f32::max) } else { 0.0 };
                let l = p.plate(card, Plate::Card, focus, false, false);
                let body = card.inset(Sides::of(m.px(l.pad_x), m.px(l.pad_y)));
                let pic = Rect { h: (body.h - name_h - note_h).max(0.0), ..body };
                if let Some(x) = stops[n].pic {
                    p.picture(x, None, pic, Fit::Cover, 0.0, WHITE);
                }
                let texts = p.texts.len();
                p.words(&stops[n].title, Role::Label, Rect { y: pic.bottom(), h: name_h, ..body }, 0.5, l.ink, 1);
                p.words(&stops[n].note, Role::Note, Rect { y: pic.bottom() + name_h, h: note_h, ..body }, 0.5, l.note, 1);
                // in the coordinates of a card that lies behind others
                p.texts.truncate(texts);
                p.clip = clip;
                p.out.pop();
            }
        });
        let d = m.px(44.0);
        for (s, r, there) in [(Sign::Left, left, *at > 0), (Sign::Right, right, *at + 1 < stops.len())] {
            let c = r.anchor(d * 1.4, d * 1.4, 0.5, 0.5);
            if there {
                let l = self.plate(c, Plate::Button, 0.0, false, false);
                self.sign(s, c.grow(-d * 0.3), l.ink);
            }
        }
        let _ = ink;
        let radius = m.px(self.th.look(Plate::Card).radius);
        self.rings(Rect::new(inner.center().0 - w / 2.0, inner.center().1 - h / 2.0, w, h).snapped(), radius, &who);
    }
}

pub(crate) fn token_size(t: &Token, m: &Measures) -> (f32, f32) {
    let h = m.px(t.h).max(m.styles[Role::Note as usize].min + m.px(8.0));
    (h * t.w / t.h.max(1.0), h)
}

/// How far the tokens of so many people reach above and below what they are at.
pub(crate) fn token_reach(t: &Token, m: &Measures, who: usize) -> (f32, f32) {
    let (h, two) = (token_size(t, m).1, who > t.row as usize);
    if t.rise >= 0.9 { (h * t.rise + if two { h + 2.0 } else { 0.0 }, 0.0) } else { (h * t.rise, if two { h * t.rise } else { 0.0 }) }
}

/// Where the tokens of so many people stand who are at `at`, and how many of
/// them have one: if that is not everybody, the last place is for a number.
fn token_places(t: &Token, (w, h): (f32, f32), at: Rect, who: usize, screen: Rect) -> (Vec<Rect>, usize) {
    // they may stick out a little at the ends
    let row = (((at.w + 0.6 * w) / (w + 2.0)).floor() as usize).clamp(1, (t.row as usize).max(1));
    let shown = if who > 2 * row { 2 * row - 1 } else { who };
    let all = shown + usize::from(shown < who);
    let above = t.rise >= 0.9;
    // both rows above the entry: down together at the edge of the screen
    let top = at.y - h * t.rise;
    let top = if above && all > row { top.max(screen.y + h + 2.0) } else { top };
    let place = |n: usize| {
        let (line, i) = (n / row, n % row);
        let long = (all - line * row).min(row) as f32 * (w + 2.0) - 2.0;
        let x = at.x - 0.3 * w + (at.w + 0.6 * w - long) * t.along;
        let y = match line {
            0 => top,
            _ if above => top - h - 2.0,
            _ => at.bottom() - h * (1.0 - t.rise),
        };
        let (x, y) = (x.min(screen.right() - long).max(screen.x), y.min(screen.bottom() - h).max(screen.y));
        Rect::new(x + i as f32 * (w + 2.0), y, w, h)
    };
    ((0..all).map(place).collect(), shown)
}

/// All of a field: the picture of its button lies in it, and where there is none no gap is left beside it.
fn field_box(it: &crate::tree::Item, inner: Rect, m: &Measures) -> Rect {
    let picture = if it.node.key.is_some() { crate::tree::hint_room(m).round() } else { 0.0 };
    Rect { w: inner.w + picture, ..inner }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everybody on one entry, however small it is and wherever it stands.
    #[test]
    fn twelve_tokens_have_room() {
        let screen = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        for (rise, along) in [(0.62, 1.0), (0.5, 0.0), (1.0, 0.5)] {
            let t = Token { rise, along, ..Token::default() };
            for (w, h) in [(56.0, 56.0), (120.0, 60.0), (240.0, 64.0), (700.0, 90.0)] {
                for x in [0.0, 300.0, 1920.0 - w] {
                    for y in [0.0, 20.0, 500.0, 1080.0 - h] {
                        for who in 1..=12 {
                            let (all, shown) = token_places(&t, (34.0, 34.0), Rect::new(x, y, w, h), who, screen);
                            assert!(all.iter().all(|r| screen.holds(r, 0.1)), "{x} {y} {w} {who}: {all:?}");
                            for (n, a) in all.iter().enumerate() {
                                assert!(all[n + 1..].iter().all(|b| !a.overlaps(b, 0.5)), "{x} {y} {w} {who} {rise}: {all:?}");
                            }
                            assert_eq!(all.len(), if shown < who { shown + 1 } else { who });
                            // an entry with a name on it has room for everybody
                            assert!(w < 200.0 || shown == who);
                        }
                    }
                }
            }
        }
    }
}
