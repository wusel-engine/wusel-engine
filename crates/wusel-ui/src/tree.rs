//! A page as a flat list, and the size and place of everything in it.
//!
//! Widths come first, from the inside out (`natural`, `least`), then heights
//! for a width, then places from the outside in. Places are without
//! scrolling: moving a window needs no new layout.

use crate::{
    geom::{Rect, Sides},
    node::{Align, Id, Kind, Len, Node, Rows},
    parts,
    scene::{Board, part_boards},
    screen::Measures,
    text::{Fonts, Laid, Quickly, Style},
    theme::{Plate, Role, Theme},
};
use std::{collections::HashMap, rc::Rc};

pub const NONE: usize = usize::MAX;

pub struct Item {
    pub node: Node,
    pub parent: usize,
    pub kids: Rc<[usize]>,
    /// Ornaments, which need no room.
    pub floats: Vec<usize>,
    pub rect: Rect,
    pub pad: Sides,
    /// Left out: there was no room for its column.
    pub gone: bool,
    pub off: bool,
    pub owner: Option<usize>,
    /// The nearest group and window around it.
    pub group: usize,
    pub window: usize,
    /// What is marked when this has the focus: itself or what holds it.
    pub target: usize,
    /// The other way round: whose focus is shown here.
    pub mark: usize,
    pub laid: Option<Rc<Laid>>,
    /// Of windows: the visible part and how large the whole is.
    pub view: Rect,
    pub size: (f32, f32),
    /// On a scene: what else belongs to it, polygons on the screen.
    pub area: Vec<(f32, f32)>,
    /// Of open choices: where each option begins, and the end.
    pub parts: Vec<f32>,
    /// Of tabs over the whole width: they reach its ends, with the button pictures on the outer two.
    pub edge: bool,
    /// Of `Rows`: next to each other, distance of rows, the rows in view.
    pub cols: usize,
    pub step: (f32, f32),
    pub rows: HashMap<usize, Tree, Quickly>,
    natural: f32,
    least: f32,
    heights: [(f32, f32); 2],
    /// Of a row: the widths of its children, for this width of its own.
    widths: Option<(f32, Rc<[f32]>)>,
}

#[derive(Default)]
pub struct Tree {
    pub items: Vec<Item>,
    pub by_id: HashMap<Id, usize, Quickly>,
    /// Ids used twice; a mistake of the page.
    pub twice: Vec<Id>,
    /// `Item::pad` is known; like the sizes it stays as long as the tree.
    padded: bool,
    /// The children of all that have none.
    none: Rc<[usize]>,
}

pub fn is_control(k: &Kind) -> bool {
    match k {
        Kind::Switch(_) | Kind::Slider { .. } | Kind::Field { .. } | Kind::Choice { .. } | Kind::Keys { .. } | Kind::Plot(_) => true,
        Kind::Chart(c) => c.reads,
        Kind::Rows(r) => r.count > 0,
        Kind::Carousel { stops, .. } => !stops.is_empty(),
        _ => false,
    }
}

/// A node and everything in it.
fn count(n: &Node) -> usize {
    1 + n.kids.iter().map(count).sum::<usize>()
}

impl Item {
    /// Somebody can go there (perhaps only to read why it cannot be used).
    pub fn can_focus(&self) -> bool {
        (self.node.press || is_control(&self.node.kind)) && !self.gone && (!self.off || !self.node.help.is_empty())
    }

    pub fn is_window(&self) -> bool {
        matches!(self.node.kind, Kind::Scroll { .. } | Kind::Rows(_) | Kind::Table(_) | Kind::Places(_))
    }

    pub fn inner(&self) -> Rect {
        self.rect.inset(self.pad)
    }
}

impl Tree {
    pub fn new(root: Node) -> Tree {
        Tree::default().again(root)
    }

    /// Another page in the memory of this one: the items of a long page are
    /// large together, and fetching that much anew after every change takes
    /// longer than filling it.
    pub fn again(self, root: Node) -> Tree {
        let Tree { mut items, mut by_id, mut twice, none, .. } = self;
        (items.clear(), by_id.clear(), twice.clear());
        // (a long page is not moved again and again while it grows)
        items.reserve(count(&root));
        let mut t = Tree { items, by_id, twice, padded: false, none };
        t.add(root, NONE);
        for i in 0..t.items.len() {
            if !t.items[i].node.holds {
                continue;
            }
            let some = |t: &Tree, which: fn(&Item) -> bool| t.inside(i).find(|j| *j != i && which(&t.items[*j]));
            // (one that is off belongs to its row as well, which says why)
            if let Some(j) = some(&t, Item::can_focus).or_else(|| some(&t, |x| x.node.press || is_control(&x.node.kind))) {
                t.items[j].target = i;
                if t.items[j].node.help.is_empty() {
                    t.items[j].node.help = t.items[i].node.help.clone();
                }
            }
        }
        for i in 0..t.items.len() {
            if t.items[i].node.press || is_control(&t.items[i].node.kind) {
                if t.items[i].node.id.is_none() {
                    let auto = Id(u64::MAX - i as u64);
                    t.items[i].node.id = auto;
                    t.by_id.insert(auto, i);
                }
                let at = t.items[i].target;
                t.items[at].mark = i;
            }
        }
        t
    }

    fn add(&mut self, mut node: Node, parent: usize) -> usize {
        let i = self.items.len();
        let kids = std::mem::take(&mut node.kids);
        let up = self.items.get(parent);
        let group = match up {
            Some(p) if p.node.group => parent,
            Some(p) => p.group,
            None => NONE,
        };
        let window = match up {
            Some(p) if p.is_window() => parent,
            Some(p) => p.window,
            None => NONE,
        };
        let off = node.off || up.is_some_and(|p| p.off);
        let owner = node.owner.or(up.and_then(|p| p.owner));
        if !node.id.is_none() && self.by_id.insert(node.id, i).is_some() {
            self.twice.push(node.id);
        }
        self.items.push(Item {
            node,
            parent,
            kids: self.none.clone(),
            floats: Vec::new(),
            rect: Rect::default(),
            pad: Sides::default(),
            gone: false,
            off,
            owner,
            group,
            window,
            target: i,
            mark: NONE,
            laid: None,
            view: Rect::default(),
            size: (0.0, 0.0),
            area: Vec::new(),
            parts: Vec::new(),
            edge: false,
            cols: 1,
            step: (0.0, 0.0),
            rows: HashMap::default(),
            natural: f32::NAN,
            least: f32::NAN,
            heights: [(f32::NAN, 0.0); 2],
            widths: None,
        });
        let mut inside = Vec::with_capacity(kids.len());
        for k in kids {
            let floats = k.float.is_some();
            let j = self.add(k, i);
            if floats { self.items[i].floats.push(j) } else { inside.push(j) }
        }
        if !inside.is_empty() {
            self.items[i].kids = inside.into();
        }
        i
    }

    /// An item and everything in it: they follow each other.
    pub fn inside(&self, i: usize) -> std::ops::RangeInclusive<usize> {
        let mut last = i;
        while let Some(k) = self.items[last].kids.last().max(self.items[last].floats.last()) {
            last = *k;
        }
        i..=last
    }

    pub fn find(&self, id: Id) -> Option<usize> {
        self.by_id.get(&id).copied()
    }

    pub fn is_inside(&self, mut i: usize, outer: usize) -> bool {
        while i != NONE {
            if i == outer {
                return true;
            }
            i = self.items[i].parent;
        }
        false
    }
}

/// Room for a button picture next to a text.
impl Tree {
    /// A button with nothing but a sign has its button picture at its corner.
    pub fn only_sign(&self, i: usize) -> bool {
        self.items[i].node.hint_over || matches!(self.items[i].kids[..], [k] if matches!(self.items[k].node.kind, Kind::Sign(..)))
    }
}

/// Room for a button picture beside something.
pub fn hint_room(m: &Measures) -> f32 {
    m.hint + m.px(10.0)
}

/// Widths for things in a row. Each: least, natural, share of the rest (0:
/// none), most.
pub fn share(all: f32, of: &[(f32, f32, f32, f32)]) -> Vec<f32> {
    let least: f32 = of.iter().map(|o| o.0).sum();
    let natural: f32 = of.iter().map(|o| o.1.max(o.0)).sum();
    if natural > all {
        let t = if natural > least { ((all - least) / (natural - least)).max(0.0) } else { 0.0 };
        return of.iter().map(|o| o.0 + (o.1.max(o.0) - o.0) * t).collect();
    }
    let mut w: Vec<f32> = of.iter().map(|o| o.1.max(o.0)).collect();
    let mut open: Vec<usize> = (0..of.len()).filter(|i| of[*i].2 > 0.0).collect();
    let mut rest = all - of.iter().filter(|o| o.2 <= 0.0).map(|o| o.1.max(o.0)).sum::<f32>();
    while !open.is_empty() {
        let shares: f32 = open.iter().map(|i| of[*i].2).sum();
        let part = |i: usize| rest * of[i].2 / shares;
        // whoever needs more, or may not have as much, is settled first
        let settled = open.iter().copied().find(|i| part(*i) < w[*i]).map(|i| (i, w[i]));
        let settled = settled.or_else(|| open.iter().copied().find(|i| part(*i) > of[*i].3).map(|i| (i, of[i].3)));
        match settled {
            Some((i, wide)) => {
                w[i] = wide;
                rest -= wide;
                open.retain(|o| *o != i);
            }
            None => {
                for i in &open {
                    w[*i] = part(*i);
                }
                break;
            }
        }
    }
    w
}

/// The same in whole pixels, without losing any: a text gets exactly the
/// width its lines were counted for.
fn whole(of: Vec<f32>) -> Vec<f32> {
    let mut end = 0.0f32;
    let cut = |w: f32| {
        let from = end.round();
        end += w;
        end.round() - from
    };
    of.into_iter().map(cut).collect()
}

/// Where a column of a grid begins and how wide it is, in whole pixels.
fn cell(n: usize, cols: usize, w: f32, gap: f32) -> (f32, f32) {
    let at = |n: usize| (n as f32 * (w + gap) / cols as f32).floor();
    (at(n), at(n + 1) - at(n) - gap)
}

/// Things so high one after the other in so many columns, the highest of which is as low as it can be:
/// how many stand in each, and how high that one is.
fn newspaper(hs: &[f32], cols: usize, gap: f32) -> (Vec<usize>, f32) {
    let fill = |most: f32| {
        let (mut all, mut n, mut h, mut highest) = (Vec::new(), 0, 0.0f32, 0.0f32);
        for x in hs {
            let more = if n > 0 { h + gap + x } else { *x };
            if n > 0 && more > most {
                all.push(n);
                (n, h) = (1, *x);
            } else {
                (n, h) = (n + 1, more);
            }
            highest = highest.max(h);
        }
        all.push(n);
        (all, highest)
    };
    // the height is that of some of them in a row: tried from the lowest
    let least = hs.iter().copied().fold(0.0, f32::max);
    let whole = hs.iter().sum::<f32>() + gap * hs.len().saturating_sub(1) as f32;
    let (mut low, mut high) = (least, whole);
    while high - low > 0.5 {
        let middle = (low + high) / 2.0;
        if fill(middle).0.len() <= cols { high = middle } else { low = middle }
    }
    fill(high + 0.01)
}

/// Where the columns of a table are, and which of them.
struct TableWay {
    at: Vec<(f32, f32)>,
    shown: Vec<bool>,
    /// The first column stands above the others, in so much room.
    above: bool,
    room: f32,
    left: f32,
    bar: f32,
    row_gap: f32,
    titled: bool,
}

pub struct Lay<'a> {
    pub t: &'a mut Tree,
    pub fonts: &'a mut Fonts,
    pub th: &'a Theme,
    pub m: &'a Measures,
}

/// A paragraph is not wider than this if nobody asks for it.
const PARAGRAPH: f32 = 720.0;
/// From one mark of `Kind::Steps` to the next.
pub const STEP: f32 = 19.0;
/// So many things in a window are worth not to be measured twice.
const MUCH: usize = 200;
/// How high a line has to be at least, by the size of its letters.
const TIGHT: f32 = 1.1;
/// Beside the names of tabs that hardly fit side by side.
const TIGHT_TAB: f32 = 9.0;

impl Lay<'_> {
    fn kids(&self, i: usize) -> Rc<[usize]> {
        self.t.items[i].kids.clone()
    }

    fn gap(&self, i: usize) -> f32 {
        self.t.items[i].node.gap.map_or(self.m.gap, |g| self.m.px(g))
    }

    /// Between the edge of everything and what is in it.
    fn pads(&mut self) {
        if std::mem::replace(&mut self.t.padded, true) {
            return;
        }
        for i in 0..self.t.items.len() {
            let it = &self.t.items[i];
            let n = &it.node;
            let mut p = n.pad.scaled(self.m.k);
            if let Some(l) = self.th.box_of(n) {
                if !n.tight {
                    p = p.plus(Sides::of(l.pad_x, l.pad_y).scaled(self.m.k));
                }
                p.bottom += self.m.px(l.depth);
            }
            if let Some(letters) = n.heads {
                let row = self.m.px(self.th.look(Plate::Row).pad_x);
                p.left += row;
                p.right += row + self.m.bar + self.m.px(8.0) + if letters { self.m.finger.max(self.m.px(48.0)) } else { 0.0 };
            }
            if n.key.is_some() && !matches!(n.kind, Kind::Choice { .. }) && !self.t.only_sign(i) {
                p.right += hint_room(self.m);
                // a name in the middle stays there
                if it.kids.len() == 1 && matches!(&self.t.items[it.kids[0]].node.kind, Kind::Text(x) if x.align == 0.5) {
                    p.left += hint_room(self.m);
                }
            }
            self.t.items[i].pad = Sides { left: p.left.round(), top: p.top.round(), right: p.right.round(), bottom: p.bottom.round() };
        }
    }

    /// The whole page into a rectangle.
    pub fn run(&mut self, at: Rect) {
        self.pads();
        if !self.t.items.is_empty() {
            self.place(0, at);
        }
    }

    /// The size a sheet wants, at most `most`.
    pub fn wanted(&mut self, most: (f32, f32)) -> (f32, f32) {
        self.pads();
        let w = match self.t.items[0].node.w {
            Len::Units(u) => self.m.px(u),
            Len::Part(p) => most.0 * p,
            Len::Fill(_) => most.0,
            Len::Fit => self.natural(0),
        };
        let w = w.min(most.0);
        (w, if matches!(self.t.items[0].node.h, Len::Fill(_)) { most.1 } else { self.height(0, w).min(most.1) })
    }

    fn limit_w(&self, i: usize, w: f32) -> f32 {
        let n = &self.t.items[i].node;
        let w = if n.most_w > 0.0 { w.min(self.m.px(n.most_w)) } else { w };
        let w = w.max(self.m.px(n.least_w));
        if n.thumb { w.max(self.m.finger) } else { w }
    }

    /// Lies over a chart and tells the numbers of a moment: it comes and goes, so nothing is measured or
    /// moved for it.
    fn is_over_chart(&self, i: usize) -> bool {
        let it = &self.t.items[i];
        let Some(up) = self.t.items.get(it.parent).filter(|_| it.node.plate == Some(Plate::Bubble)) else { return false };
        matches!(up.node.kind, Kind::Stack) && up.kids.first().is_some_and(|k| *k != i && matches!(self.t.items[*k].node.kind, Kind::Chart(_)))
    }

    fn limit_h(&self, i: usize, h: f32) -> f32 {
        let it = &self.t.items[i];
        let h = if it.node.most_h > 0.0 { h.min(self.m.px(it.node.most_h)) } else { h };
        let h = h.max(self.m.px(it.node.least_h));
        if it.node.thumb && !matches!(it.node.h, Len::Units(_)) {
            return h.max(self.m.finger);
        }
        // a control that belongs to a row is pressed with it
        let pressed = (it.node.press || it.node.holds || is_control(&it.node.kind)) && it.target == i;
        if pressed && !matches!(it.node.h, Len::Units(_)) { h.max(self.m.target) } else { h }
    }

    fn style(&self, r: Role) -> crate::text::Style {
        self.m.styles[r as usize]
    }

    fn style_of(&self, t: &crate::node::Text) -> crate::text::Style {
        let s = self.style(t.role);
        if t.times == 1.0 { s } else { crate::text::Style { size: (s.size * t.times).round().max(s.min), ..s } }
    }

    /// Of an open choice: the widths of its options.
    pub fn options(&mut self, i: usize) -> Vec<f32> {
        let Kind::Choice { names, .. } = &self.t.items[i].node.kind else { return Vec::new() };
        let names = names.clone();
        let (s, pad) = (self.style(Role::Label), self.m.px(self.th.look(Plate::Tab).pad_x));
        names.iter().map(|n| (self.fonts.widths(n, false, &s).0 + 2.0 * pad).max(self.m.finger)).collect()
    }

    /// The same in this much room: a little closer together if they do not fit otherwise. `None`: not
    /// even then.
    fn options_in(&mut self, i: usize, room: f32) -> Option<Vec<f32>> {
        let ws = self.options(i);
        let all: f32 = ws.iter().sum();
        if ws.is_empty() || all <= room + 0.5 {
            return (!ws.is_empty()).then_some(ws);
        }
        let spare = 2.0 * (self.m.px(self.th.look(Plate::Tab).pad_x) - self.m.px(TIGHT_TAB)).max(0.0);
        let least: Vec<f32> = ws.iter().map(|w| (w - spare).max(self.m.finger).min(*w)).collect();
        let needs: f32 = least.iter().sum();
        let part = (room - needs) / (all - needs).max(0.1);
        (needs <= room).then(|| least.iter().zip(&ws).map(|(l, w)| l + (w - l) * part).collect())
    }

    /// What a choice needs around its options.
    fn choice_rim(&self, i: usize) -> f32 {
        let tabs = matches!(self.t.items[i].node.kind, Kind::Choice { tabs: true, .. });
        let hints = match (tabs, self.t.items[i].node.key.is_some()) {
            (true, _) => 2.0,
            (_, true) => 1.0,
            _ => 0.0,
        };
        2.0 * self.m.px(self.th.look(Plate::Strip).pad_x) + hints * hint_room(self.m)
    }

    /// Widths of a control: least and natural.
    fn control(&mut self, i: usize) -> (f32, f32) {
        let m = self.m;
        match &self.t.items[i].node.kind {
            Kind::Switch(_) => (m.px(self.th.switch.w).max(m.finger), m.px(self.th.switch.w).max(m.finger)),
            Kind::Slider { unit, .. } => {
                let number = if unit.is_empty() { 0.0 } else { m.px(crate::parts::NUMBER) };
                (m.px(170.0) + number, m.px(300.0) + number)
            }
            Kind::Field { .. } => (m.px(200.0), m.px(440.0)),
            Kind::Keys { .. } => (m.px(200.0), m.px(380.0)),
            Kind::Choice { names, open, .. } => {
                let (names, open) = (names.clone(), *open);
                let s = self.style(Role::Label);
                let rim = self.choice_rim(i);
                let widest = names.iter().map(|n| self.fonts.widths(n, false, &s).0).fold(0.0, f32::max);
                // (beside the name two arrows, or the sign at the end of the field)
                let beside = if crate::parts::drops(&self.t.items[i], self.th) { m.px(56.0) } else { 2.0 * m.finger };
                let closed = widest + beside + m.px(24.0) + rim;
                let least = (widest * s.min / s.size).ceil() + beside + rim;
                let all = if open { self.options(i).iter().sum::<f32>() + rim } else { closed };
                (least.min(all), all)
            }
            _ => (0.0, 0.0),
        }
    }

    /// The width it likes best.
    pub fn natural(&mut self, i: usize) -> f32 {
        if self.t.items[i].natural.is_nan() {
            let w = match self.t.items[i].node.w {
                Len::Units(u) => self.m.px(u),
                _ => self.natural_in(i) + self.t.items[i].pad.wide(),
            };
            let mut w = self.limit_w(i, w);
            if self.t.items[i].can_focus() && !self.t.items[i].node.slim {
                w = w.max(self.m.finger);
            }
            self.t.items[i].natural = w;
        }
        self.t.items[i].natural
    }

    fn natural_in(&mut self, i: usize) -> f32 {
        let m = self.m;
        let kids = self.kids(i);
        let gaps = self.gap(i) * kids.len().saturating_sub(1) as f32;
        match &self.t.items[i].node.kind {
            Kind::Row { .. } => kids.iter().map(|k| self.natural(*k)).sum::<f32>() + gaps,
            Kind::Stack => kids.iter().filter(|k| !self.is_over_chart(**k)).copied().collect::<Vec<_>>().into_iter().map(|k| self.natural(k)).fold(0.0, f32::max),
            Kind::Column | Kind::Scroll { .. } => kids.iter().map(|k| self.natural(*k)).fold(0.0, f32::max),
            Kind::Grid { least, most, .. } | Kind::Flow { least, most } => {
                let n = kids.len().min(*most).max(1) as f32;
                m.px(*least) * n + self.gap(i) * (n - 1.0)
            }
            Kind::Text(x) => {
                let x = x.clone();
                let w = self.fonts.widths(&x.text, x.rich, &self.style_of(&x)).0 + 1.0;
                if x.lines == 1 { w } else { w.min(m.px(PARAGRAPH)) }
            }
            Kind::Hint { text, .. } => {
                let text = text.clone();
                hint_room(m) * 1.6 + self.fonts.widths(&text.text, false, &self.style(text.role)).0 + 1.0
            }
            Kind::More { word, mouse, touch } => {
                let (word, mouse, touch) = (word.clone(), mouse.clone(), touch.clone());
                let mut w = |text: &Rc<str>| self.fonts.width(text, false, &m.styles[Role::Note as usize]) + 1.0;
                (hint_room(m) * 1.6 + w(&word)).max(w(&mouse)).max(w(&touch))
            }
            Kind::Picture { .. } | Kind::Sign(..) | Kind::Disc { .. } => m.px(64.0),
            Kind::Space => 0.0,
            Kind::Progress(_) => m.px(200.0),
            Kind::Steps { of, .. } => m.px(STEP * f32::from(*of).min(20.0)),
            Kind::Chart(_) | Kind::Plot(_) => m.px(600.0),
            Kind::Explain { .. } => m.px(PARAGRAPH),
            Kind::Rows(r) => {
                let w = if r.card_w > 0.0 { r.card_w * 4.0 } else { 600.0 };
                m.px(w)
            }
            Kind::Carousel { .. } => m.px(900.0),
            Kind::Places(_) => m.px(600.0),
            Kind::Scene(_) => m.area.w,
            Kind::Table(_) => {
                let cols = self.columns(i, true);
                cols.iter().map(|c| c.1).sum::<f32>() + self.table_rim(i)
            }
            _ => self.control(i).1,
        }
    }

    /// The width it can live with.
    fn least(&mut self, i: usize) -> f32 {
        if self.t.items[i].least.is_nan() {
            let w = match self.t.items[i].node.w {
                Len::Units(u) => self.m.px(u),
                _ => self.least_in(i) + self.t.items[i].pad.wide(),
            };
            let mut w = self.limit_w(i, w);
            if self.t.items[i].can_focus() && !self.t.items[i].node.slim {
                w = w.max(self.m.finger);
            }
            self.t.items[i].least = w;
        }
        self.t.items[i].least
    }

    fn least_in(&mut self, i: usize) -> f32 {
        let m = self.m;
        let kids = self.kids(i);
        match &self.t.items[i].node.kind {
            Kind::Row { turns: false } => {
                let kept: Vec<usize> = kids.iter().copied().filter(|k| !self.t.items[*k].node.spare).collect();
                let gaps = self.gap(i) * kept.len().saturating_sub(1) as f32;
                kept.into_iter().map(|k| self.least(k)).sum::<f32>() + gaps
            }
            Kind::Scroll { across: true } => m.px(120.0),
            Kind::Stack => kids.iter().filter(|k| !self.is_over_chart(**k)).copied().collect::<Vec<_>>().into_iter().map(|k| self.least(k)).fold(0.0, f32::max),
            Kind::Row { .. } | Kind::Column | Kind::Scroll { .. } => {
                kids.iter().map(|k| self.least(*k)).fold(0.0, f32::max)
            }
            Kind::Grid { .. } | Kind::Flow { .. } => kids.iter().map(|k| self.least(*k)).fold(0.0, f32::max),
            Kind::Text(_) if self.t.items[i].node.whole || self.t.items[i].node.begun => 0.0,
            Kind::Text(x) => {
                let x = x.clone();
                let s = self.style_of(&x);
                let (whole, word) = self.fonts.widths(&x.text, x.rich, &s);
                let w = match x.lines {
                    1 => whole,
                    // (every line but the last is full up to the word that did not fit)
                    n if n > 1 && self.t.items[i].node.roomy => ((whole + (n - 1) as f32 * word) / n as f32).max(word).min(whole),
                    _ => word,
                };
                let w = (w * s.min / s.size).ceil() + 1.0;
                // it moves past if there is less
                if self.t.items[i].node.brief { w.min(m.px(60.0)) } else { w }
            }
            Kind::Hint { .. } | Kind::More { .. } => self.natural_in(i),
            Kind::Picture { .. } | Kind::Sign(..) => m.px(24.0),
            // (its number is about three quarters as high)
            Kind::Disc { .. } => m.px(35.0),
            Kind::Space => 0.0,
            Kind::Progress(_) | Kind::Steps { .. } => m.px(60.0),
            Kind::Chart(_) | Kind::Plot(_) => m.px(240.0),
            Kind::Explain { .. } => m.px(160.0),
            Kind::Rows(r) => m.px(if r.card_w > 0.0 { r.card_w } else { 240.0 }),
            Kind::Carousel { .. } => m.px(320.0),
            Kind::Places(_) => m.px(240.0),
            Kind::Scene(_) => m.area.w,
            Kind::Table(_) => {
                let Kind::Table(c) = &self.t.items[i].node.kind else { return 0.0 };
                let c = c.clone();
                // (the first column may stand above the others)
                let above = c.len() > 1 && c[0].above;
                let cols = self.columns(i, !above);
                let kept = |from: usize| cols.iter().zip(&c).skip(from).filter(|(_, c)| c.drop == 0).map(|(w, _)| w.0).sum::<f32>();
                let kept = if above { (kept(1) - self.m.gap).max(cols[0].0) } else { kept(0) };
                kept + self.table_rim(i)
            }
            _ => self.control(i).0,
        }
    }

    /// A control, or one with the button beside it that takes a change back ([`Node::thumb`]).
    fn sets(&self, i: usize) -> bool {
        let it = &self.t.items[i];
        is_control(&it.node.kind) || matches!(it.node.kind, Kind::Row { turns: false }) && it.kids.iter().any(|k| self.t.items[*k].node.thumb)
    }

    /// Whether a turning row stands upright at this width.
    fn turned(&mut self, i: usize, w: f32) -> bool {
        if !matches!(self.t.items[i].node.kind, Kind::Row { turns: true }) {
            return false;
        }
        // controls may be narrower than they like (and a finger may need more than something likes)
        let kids: Vec<usize> = self.kids(i).iter().copied().filter(|k| !self.t.items[*k].node.spare).collect();
        let gaps = self.gap(i) * kids.len().saturating_sub(1) as f32;
        let late = self.t.items[i].node.late;
        let of = |s: &mut Self, k: usize| if late || s.sets(k) { s.least(k) } else { s.natural(k).max(s.least(k)) };
        kids.iter().map(|k| of(self, *k)).sum::<f32>() + gaps > w + 0.5
    }

    fn row_kids(&self, i: usize) -> Vec<usize> {
        self.t.items[i].kids.iter().copied().filter(|k| !self.t.items[*k].gone).collect()
    }

    /// Of the children of a row, for its inner width.
    fn row_widths(&mut self, i: usize, w: f32) -> Rc<[f32]> {
        if let Some((known, ws)) = &self.t.items[i].widths
            && *known == w
        {
            return ws.clone();
        }
        let mut kids = self.row_kids(i);
        // (what is left out changes with the width, and is noted there)
        let same = !kids.iter().any(|k| self.t.items[*k].node.spare) && kids.len() == self.t.items[i].kids.len();
        // leave out what is spare, the last first, until the rest fits
        loop {
            let gaps = self.gap(i) * kids.len().saturating_sub(1) as f32;
            let Some(last) = kids.iter().rposition(|k| self.t.items[*k].node.spare) else { break };
            let of = |s: &mut Self, k: usize| if let Len::Part(p) = s.t.items[k].node.w { s.least(k).max(p * w) } else { s.least(k) };
            if kids.iter().map(|k| of(self, *k)).sum::<f32>() + gaps <= w + 0.5 {
                break;
            }
            self.t.items[kids.remove(last)].gone = true;
        }
        // where the one that fills the row was left out, the others take its room
        let fills = kids.len() == self.t.items[i].kids.len() || kids.iter().any(|k| matches!(self.t.items[*k].node.w, Len::Fill(_)));
        let gaps = self.gap(i) * kids.len().saturating_sub(1) as f32;
        let mut of = Vec::with_capacity(kids.len());
        for k in &kids {
            let n = &self.t.items[*k].node;
            let most = if n.most_w > 0.0 { self.m.px(n.most_w) } else { f32::INFINITY };
            let (grow, part) = match n.w {
                Len::Fill(g) => (g, None),
                Len::Part(p) if fills => (0.0, Some(p * w)),
                Len::Part(p) => (p, None),
                _ => (0.0, None),
            };
            let (mut least, natural) = (self.least(*k), self.natural(*k));
            // what stands beside a control keeps its line: the control gets narrower first (in a row
            // that turns late everything may get narrower, and so may what has a part of the row or is
            // only begun)
            let n = &self.t.items[*k].node;
            let keeps = part.is_none() && !n.begun && !self.sets(*k);
            if keeps && matches!(self.t.items[i].node.kind, Kind::Row { turns: true }) && !self.t.items[i].node.late {
                least = least.max(natural);
            }
            of.push(match part {
                // (words have at least the room of the longest one)
                Some(p) if matches!(self.t.items[*k].node.kind, Kind::Text(_)) => (p.max(least), p.max(least), 0.0, most),
                Some(p) => (p, p, 0.0, most),
                None => (least, natural.max(least), grow, most),
            });
        }
        let ws: Rc<[f32]> = whole(share(w - gaps, &of)).into();
        if same {
            self.t.items[i].widths = Some((w, ws.clone()));
        }
        ws
    }

    /// Of a child in a column or stack, for the width there is.
    fn across(&mut self, i: usize, k: usize, w: f32) -> f32 {
        let n = &self.t.items[k].node;
        let align = n.own.unwrap_or(self.t.items[i].node.align);
        let cap = if n.most_w > 0.0 { self.m.px(n.most_w).min(w) } else { w };
        match n.w {
            Len::Fill(_) => cap,
            // (a part of the row is all of it where the row stands upright)
            Len::Part(_) if matches!(self.t.items[i].node.kind, Kind::Row { .. }) => cap,
            Len::Part(p) => (p * w).round(),
            Len::Units(u) => self.m.px(u).min(w),
            Len::Fit if align == Align::Stretch => cap,
            // under its name a control takes the whole row
            Len::Fit if matches!(self.t.items[i].node.kind, Kind::Row { .. }) && (matches!(n.kind, Kind::Slider { .. } | Kind::Choice { .. }) || matches!(n.kind, Kind::Row { .. }) && self.sets(k)) => cap,
            Len::Fit => self.natural(k).min(w),
        }
    }

    /// Height for an outer width.
    pub fn height(&mut self, i: usize, w: f32) -> f32 {
        for (known, h) in self.t.items[i].heights {
            if known == w {
                return h;
            }
        }
        let h = match self.t.items[i].node.h {
            Len::Units(u) => self.m.px(u),
            _ => {
                let p = self.t.items[i].pad;
                self.height_in(i, (w - p.wide()).max(0.0)) + p.high()
            }
        };
        let h = self.limit_h(i, h);
        let hs = &mut self.t.items[i].heights;
        *hs = [(w, h), hs[0]];
        h
    }

    /// The children that stand below each other: a row that stands upright does without what is
    /// spare.
    fn below(&mut self, i: usize) -> Vec<usize> {
        if matches!(self.t.items[i].node.kind, Kind::Row { .. }) {
            for k in self.row_kids(i) {
                self.t.items[k].gone = self.t.items[k].node.spare;
            }
            return self.row_kids(i);
        }
        self.kids(i).to_vec()
    }

    fn upright(&mut self, i: usize, w: f32) -> f32 {
        let kids = self.below(i);
        let gaps = self.gap(i) * kids.len().saturating_sub(1) as f32;
        let mut h = gaps;
        for &k in kids.iter() {
            let kw = self.across(i, k, w);
            h += self.height(k, kw);
        }
        h
    }

    fn height_in(&mut self, i: usize, w: f32) -> f32 {
        let m = self.m;
        let kids = self.kids(i);
        let turned = self.turned(i, w);
        let node = &self.t.items[i].node;
        // (somebody says how low it may get where others need the room)
        if matches!(node.kind, Kind::Table(_) | Kind::Chart(_) | Kind::Scroll { across: false }) && matches!(node.h, Len::Fill(_)) && node.least_h > 0.0 {
            return m.px(node.least_h);
        }
        match &node.kind {
            Kind::Row { .. } if turned => self.upright(i, w),
            Kind::Row { .. } => {
                let ws = self.row_widths(i, w);
                self.row_kids(i).iter().zip(ws.iter()).map(|(k, kw)| self.height(*k, *kw)).fold(0.0, f32::max)
            }
            Kind::Column => self.upright(i, w),
            Kind::Stack => {
                let mut h = 0.0f32;
                for &k in kids.iter() {
                    if self.is_over_chart(k) {
                        continue;
                    }
                    let kw = self.across(i, k, w);
                    h = h.max(self.height(k, kw));
                }
                h
            }
            Kind::Grid { .. } => {
                let (cols, gap) = self.grid(i, w);
                let hs: Vec<f32> = kids.iter().enumerate().map(|(n, k)| self.height(*k, cell(n % cols, cols, w, gap).1)).collect();
                let rows = hs.chunks(cols).map(|r| r.iter().copied().fold(0.0, f32::max));
                rows.sum::<f32>() + gap * kids.len().div_ceil(cols).saturating_sub(1) as f32
            }
            Kind::Flow { .. } => self.flow(i, w).2,
            // enough to see that there is something, and not more than there is (very much is always
            // more, and is not measured for that)
            Kind::Scroll { across } if matches!(self.t.items[i].node.h, Len::Fill(_)) => {
                let across = *across;
                let some = kids.first().filter(|k| !across && self.t.inside(**k).end() - **k <= MUCH);
                let all = some.map_or(f32::INFINITY, |k| self.height(*k, w));
                all.min(2.0 * m.target)
            }
            Kind::Scroll { .. } => kids.first().map_or(0.0, |k| self.height(*k, w)),
            Kind::Text(x) => {
                let x = x.clone();
                let s = self.style_of(&x);
                match x.lines {
                    1 => (s.size * s.line).ceil(),
                    n if self.t.items[i].node.begun => self.fonts.begin(&x.text, &s, w, n).h,
                    n => {
                        let h = self.fonts.lay(&x.text, x.rich, &s, w, n).h;
                        if self.t.items[i].node.steady { h.max((s.size * s.line).ceil() * n as f32) } else { h }
                    }
                }
            }
            Kind::Hint { text, .. } => {
                let s = self.style(text.role);
                m.hint.max((s.size * s.line).ceil())
            }
            // (beside a text that is at least as high)
            Kind::More { .. } => {
                let s = self.style(Role::Note);
                (s.size * s.line).ceil()
            }
            Kind::Picture { .. } | Kind::Sign(..) | Kind::Disc { .. } => m.px(64.0),
            Kind::Space => 0.0,
            Kind::Progress(_) | Kind::Steps { .. } => m.px(14.0),
            Kind::Chart(_) => m.px(180.0),
            Kind::Plot(p) => (w / if p.ratio > 0.0 { p.ratio } else { 4.0 / 3.0 }).min(m.px(150.0)),
            Kind::Explain { lines } => {
                let s = self.style(Role::Body);
                (s.size * s.line).ceil() * *lines as f32
            }
            Kind::Rows(r) if matches!(self.t.items[i].node.h, Len::Fill(_)) => {
                (if r.card_w > 0.0 { 1.0 } else { 2.0 }) * m.px(r.row_h).max(if r.dense { 1.0 } else { m.target })
            }
            Kind::Rows(_) => self.rows_size(i, w).1,
            Kind::Carousel { .. } => m.px(320.0),
            Kind::Places(_) => m.px(260.0),
            Kind::Scene(_) => m.area.h,
            Kind::Table(_) if self.t.items[i].node.shows_all() => self.table_height(i, w),
            Kind::Table(_) => {
                let rows = kids.len().saturating_sub(1).min(2) as f32;
                (rows + 1.0) * m.target
            }
            Kind::Switch(_) => m.px(self.th.switch.h),
            // inside a row it leaves room for the row's edge
            _ if self.t.items[i].target != i => (m.target - self.t.items[self.t.items[i].target].pad.high()).max(m.px(46.0)),
            _ => m.target,
        }
    }

    /// Columns and the gap of a grid.
    fn grid(&mut self, i: usize, w: f32) -> (usize, f32) {
        let Kind::Grid { least, most, even } = self.t.items[i].node.kind else { return (1, 0.0) };
        let (gap, kids) = (self.gap(i), self.kids(i));
        let n = if even { most } else { kids.len() };
        // no column narrower than what stands in it
        let least = kids.iter().fold(self.m.px(least), |w, k| w.max(self.least(*k)));
        let cols = (((w + gap) / (least + gap)) as usize).clamp(1, most.min(n).max(1));
        (cols, gap)
    }

    /// Of a [`Kind::Flow`]: how many columns, how many children stand in each of them, and the height
    /// of the highest.
    fn flow(&mut self, i: usize, w: f32) -> (usize, Vec<usize>, f32) {
        let Kind::Flow { least, most } = self.t.items[i].node.kind else { return (1, Vec::new(), 0.0) };
        let (gap, kids) = (self.gap(i), self.kids(i));
        let least = kids.iter().fold(self.m.px(least), |w, k| w.max(self.least(*k)));
        let fit = (((w + gap) / (least + gap)) as usize).clamp(1, most.min(kids.len()).max(1));
        let mut with = |cols: usize| {
            let one = cell(0, cols, w, gap).1;
            let hs: Vec<f32> = kids.iter().map(|k| self.height(*k, one)).collect();
            let (ends, h) = newspaper(&hs, cols, gap);
            ((cols, ends, h), hs.into_iter().fold(0.0, f32::max))
        };
        let (mut best, mut highest) = with(fit);
        // (wider ones, if more of them do not help: that is so where a single child is as high as
        // everything. To measure all children in other widths takes time)
        while best.0 > 1 && best.2 <= highest + 0.5 {
            let (less, h) = with(best.0 - 1);
            if less.2 > best.2 {
                break;
            }
            (best, highest) = (less, h);
        }
        best
    }

    /// Columns, height of everything, and distance from one row (or card)
    /// to the next.
    fn rows_size(&self, i: usize, w: f32) -> (usize, f32, (f32, f32)) {
        let Kind::Rows(r) = &self.t.items[i].node.kind else { return (1, 0.0, (w, 1.0)) };
        let Rows { count, row_h, card_w, dense, .. } = *r;
        let gap = self.gap(i);
        let cols = if card_w > 0.0 { (((w + gap) / (self.m.px(card_w) + gap)) as usize).max(1) } else { 1 };
        let step = ((w + gap) / cols as f32, self.m.px(row_h).max(if dense { 1.0 } else { self.m.target }) + gap);
        (cols, count.div_ceil(cols) as f32 * step.1 - gap, step)
    }

    // ---- places ----

    /// How far along the free room things begin, and what is added between.
    fn justify(a: Align, rest: f32, n: usize) -> (f32, f32) {
        let rest = rest.max(0.0);
        match a {
            Align::Center => ((rest / 2.0).floor(), 0.0),
            Align::End => (rest, 0.0),
            Align::Between if n > 1 => (0.0, rest / (n - 1) as f32),
            _ => (0.0, 0.0),
        }
    }

    /// All sizes are whole pixels, so what was made for a place may need a few more than it has: at
    /// most one for each. They come out of the gaps.
    fn squeezed(rest: f32, gap: f32, n: usize) -> f32 {
        if n > 1 && gap >= 2.0 && rest < 0.0 && -rest <= n as f32 { rest / (n - 1) as f32 } else { 0.0 }
    }

    pub fn place(&mut self, i: usize, at: Rect) {
        let at = at.snapped();
        self.t.items[i].rect = at;
        self.place_kids(i);
        for k in self.t.items[i].floats.clone() {
            let Some(f) = self.t.items[k].node.float else { continue };
            let (w, h) = (self.t.items[k].node.w, self.t.items[k].node.h);
            let w = match w {
                Len::Units(u) => self.m.px(u),
                Len::Part(p) => at.w * p,
                Len::Fill(_) => at.w,
                Len::Fit => self.natural(k),
            };
            let h = match h {
                Len::Units(u) => self.m.px(u),
                Len::Part(p) => at.h * p,
                Len::Fill(_) => at.h,
                Len::Fit => self.height(k, w),
            };
            let x = at.x + at.w * f.at.0 - w * f.pin.0 + f.by.0 * self.m.k;
            let y = at.y + at.h * f.at.1 - h * f.pin.1 + f.by.1 * self.m.k;
            self.place(k, Rect::new(x, y, w, h));
        }
    }

    fn place_kids(&mut self, i: usize) {
        let inner = self.t.items[i].inner();
        let kids = self.kids(i);
        let turned = self.turned(i, inner.w);
        match &self.t.items[i].node.kind {
            Kind::Row { .. } if turned => self.place_column(i, inner),
            Kind::Row { .. } => {
                let ws = self.row_widths(i, inner.w);
                let kids = self.row_kids(i);
                let gap = self.gap(i);
                let rest = inner.w - ws.iter().sum::<f32>() - gap * kids.len().saturating_sub(1) as f32;
                let (mut x, more) = Lay::justify(self.t.items[i].node.justify, rest, kids.len());
                let more = more + Lay::squeezed(rest, gap, kids.len());
                x += inner.x;
                for (k, w) in kids.into_iter().zip(ws.iter().copied()) {
                    let n = &self.t.items[k].node;
                    let align = n.own.unwrap_or(self.t.items[i].node.align);
                    let h = match n.h {
                        Len::Fill(_) => inner.h,
                        Len::Part(p) => inner.h * p,
                        _ if align == Align::Stretch => inner.h,
                        _ => self.height(k, w).min(inner.h),
                    };
                    let ay = match align {
                        Align::Center => 0.5,
                        Align::End => 1.0,
                        _ => 0.0,
                    };
                    self.place(k, Rect::new(x, inner.y + ((inner.h - h) * ay).floor(), w, h));
                    x += w + gap + more;
                }
            }
            Kind::Column => self.place_column(i, inner),
            Kind::Stack => {
                // (a bubble over a chart stands beside the moment somebody looks at)
                let looked = kids.first().and_then(|k| match &self.t.items[*k].node.kind {
                    Kind::Chart(c) => c.at.map(|x| (c.clone(), x)),
                    _ => None,
                });
                let looked = looked.map(|(c, x)| (parts::chart(&c, inner, self.m, self.fonts).area, x));
                // (of several bubbles the first one that has room, or else the last)
                let says: Vec<usize> = kids.iter().copied().filter(|k| self.is_over_chart(*k)).collect();
                let has_room = |s: &mut Self, k: usize| {
                    let w = s.natural(k);
                    // (at one side of that moment, or it would lie over its line)
                    let wide = looked.map_or(inner.w, |(field, x)| parts::room_beside(field.x + x * field.w, s.m.px(18.0), inner));
                    w <= wide + 0.5 && s.height(k, w) <= inner.h + 0.5
                };
                let shown = says.iter().copied().find(|k| has_room(self, *k)).or(says.last().copied());
                for k in says {
                    self.t.items[k].gone = Some(k) != shown;
                }
                for &k in kids.iter() {
                    if self.t.items[k].gone {
                        continue;
                    }
                    let w = self.across(i, k, inner.w);
                    // `fill` means both ways; `Fit` is as large as needed
                    let w = if matches!(self.t.items[k].node.w, Len::Fit) { self.natural(k).min(inner.w) } else { w };
                    let h = match self.t.items[k].node.h {
                        Len::Fill(_) => inner.h,
                        Len::Part(p) => inner.h * p,
                        _ => self.height(k, w).min(inner.h),
                    };
                    let (ax, ay) = self.t.items[k].node.anchor;
                    let mut at = inner.anchor(w, h, ax, ay);
                    if let (Some((field, x)), Some(Plate::Bubble)) = (&looked, self.t.items[k].node.plate) {
                        let (x, gap) = (field.x + x * field.w, self.m.px(18.0));
                        at.x = parts::beside(x, gap, w, inner).floor();
                        // (nor over the words of the marks and the times, if it has room between them)
                        let gap = self.m.px(6.0);
                        let low = if h + 2.0 * gap <= field.h { field.bottom() - gap } else { inner.bottom() };
                        at.y = at.y.max(field.y + gap).min(low - h).max(inner.y).floor();
                    }
                    self.place(k, at);
                }
            }
            Kind::Grid { .. } => {
                let (cols, gap) = self.grid(i, inner.w);
                let mut y = inner.y;
                for r in kids.chunks(cols) {
                    let mut h = 0.0f32;
                    for (n, k) in r.iter().enumerate() {
                        h = h.max(self.height(*k, cell(n, cols, inner.w, gap).1));
                    }
                    for (n, k) in r.iter().enumerate() {
                        let (x, w) = cell(n, cols, inner.w, gap);
                        self.place(*k, Rect::new(inner.x + x, y, w, h));
                    }
                    y += h + gap;
                }
            }
            Kind::Flow { .. } => {
                let (cols, all, _) = self.flow(i, inner.w);
                let (gap, mut kids) = (self.gap(i), kids.iter());
                for (n, many) in all.into_iter().enumerate() {
                    let (x, w) = cell(n, cols, inner.w, gap);
                    let mut y = inner.y;
                    for k in kids.by_ref().take(many) {
                        let h = self.height(*k, w);
                        self.place(*k, Rect::new(inner.x + x, y, w, h));
                        y += h + gap;
                    }
                }
            }
            Kind::Scroll { across } => {
                let across = *across;
                self.t.items[i].view = inner;
                let Some(&k) = kids.first() else { return };
                let (mut w, mut h) = (inner.w, inner.h);
                if across {
                    w = self.natural(k).max(inner.w);
                } else {
                    let beside = inner.w - self.m.bar - self.m.px(8.0);
                    // with very much in it, it is measured beside the bar at once: what is far too
                    // long there does not fit without the bar either
                    let much = self.t.inside(k).end() - k > MUCH;
                    let long = if much { self.height(k, beside) } else { 0.0 };
                    h = if long > inner.h * 1.5 { long } else { self.height(k, inner.w) };
                    if h > inner.h + 0.5 || self.th.bar_stays && self.t.items[i].node.steady {
                        (w, h) = (beside, self.height(k, beside));
                    }
                }
                self.t.items[i].size = (w, h);
                // (a short text begins where a long one does)
                let own = across || matches!(self.t.items[k].node.kind, Kind::Text(_));
                self.place(k, Rect::new(inner.x, inner.y, w, h.max(if own { 0.0 } else { inner.h })));
            }
            Kind::Rows(r) => {
                let (strip, steady) = (if r.letters.len() > 1 { self.m.finger.max(self.m.px(48.0)) } else { 0.0 }, r.steady);
                let mut w = inner.w - strip;
                let (mut cols, mut h, mut step) = self.rows_size(i, w);
                if steady || h > inner.h + 0.5 {
                    w -= self.m.bar + self.m.px(8.0);
                    (cols, h, step) = self.rows_size(i, w);
                }
                let it = &mut self.t.items[i];
                (it.view, it.size, it.cols, it.step) = (Rect { w, ..inner }, (w, h), cols, step);
                it.rows.clear();
            }
            Kind::Table(_) => self.place_table(i, inner),
            Kind::Places(_) => self.place_places(i, inner),
            Kind::Scene(_) => self.place_scene(i, inner),
            Kind::Text(x) if self.t.items[i].node.begun => {
                let x = x.clone();
                let s = self.style_of(&x);
                let mut laid = self.fonts.begin(&x.text, &s, inner.w, x.lines);
                while laid.h > inner.h + 1.0 && laid.lines.len() > 1 {
                    laid = self.fonts.begin(&x.text, &s, inner.w, laid.lines.len() as u16 - 1);
                }
                self.t.items[i].laid = Some(laid);
            }
            Kind::Text(x) => {
                let x = x.clone();
                let s = self.style_of(&x);
                let mut laid = self.fonts.lay(&x.text, x.rich, &s, inner.w, x.lines);
                if x.lines == 1 && laid.size * TIGHT > inner.h && laid.size > s.min {
                    // a line lower than the letters are high: smaller letters
                    let size = (inner.h / TIGHT).floor().clamp(s.min, laid.size);
                    laid = self.fonts.lay(&x.text, x.rich, &Style { size, ..s }, inner.w, 1);
                }
                if x.lines != 1 && laid.h > inner.h + 1.0 {
                    // smaller, until the height is enough as well
                    let mut s = s;
                    while s.size > s.min && laid.h > inner.h + 1.0 {
                        s.size -= 1.0;
                        laid = self.fonts.lay(&x.text, x.rich, &s, inner.w, x.lines);
                    }
                    if laid.h > inner.h + 1.0 {
                        let lines = ((inner.h + 1.0) / laid.line_h).max(1.0) as u16;
                        laid = self.fonts.lay(&x.text, x.rich, &s, inner.w, lines);
                    }
                }
                self.t.items[i].gone |= self.t.items[i].node.whole && (!laid.fits || laid.w > inner.w + 0.5);
                self.t.items[i].laid = Some(laid);
            }
            Kind::Choice { open, .. } => {
                let open = *open;
                let room = inner.w - self.choice_rim(i);
                let mut parts = Vec::new();
                self.t.items[i].edge = false;
                if let Some((from, w, n)) = if open { self.even_tabs(i, inner) } else { None } {
                    parts.extend((0..=n).map(|k| (from + w * k as f32).round()));
                } else if let Some(ws) = if open { self.options_in(i, room) } else { None } {
                    let more = ((room - ws.iter().sum::<f32>()) / ws.len() as f32).max(0.0);
                    let mut x = inner.x + self.m.px(self.th.look(Plate::Strip).pad_x);
                    for w in ws {
                        parts.push(x.round());
                        x += w + more;
                    }
                    parts.push(x.round());
                }
                self.t.items[i].parts = parts;
            }
            _ => {}
        }
    }

    /// Tabs that stand over the whole width of something are all equally wide, if their names have
    /// room so: where the first begins, their width and how many there are.
    fn even_tabs(&mut self, i: usize, inner: Rect) -> Option<(f32, f32, usize)> {
        let n = &self.t.items[i].node;
        if !matches!((&n.kind, n.w), (Kind::Choice { tabs: true, .. }, Len::Fill(_))) {
            return None;
        }
        let ws = self.options(i);
        let widest = ws.iter().copied().fold(0.0, f32::max);
        let (n, strip, pad) = (ws.len(), self.m.px(self.th.look(Plate::Strip).pad_x), self.m.px(self.th.look(Plate::Tab).pad_x));
        let (all, less) = (inner.w - 2.0 * strip, inner.w - self.choice_rim(i));
        if n == 0 {
            return None;
        }
        // (a button picture lies beside the name of the first and of the last: only those need room for it, and it can
        // be a little smaller there)
        let ends = ws[0].max(ws[n - 1]);
        if (ends - 2.0 * pad + 2.0 * (0.55 * self.m.hint + self.m.px(8.0))).max(widest) <= all / n as f32 {
            self.t.items[i].edge = true;
            return Some((inner.x + strip, all / n as f32, n));
        }
        (widest <= less / n as f32).then(|| (inner.x + strip, less / n as f32, n))
    }

    fn place_column(&mut self, i: usize, inner: Rect) {
        let kids = self.below(i);
        let gap = self.gap(i);
        let mut of = Vec::with_capacity(kids.len());
        let mut ws = Vec::with_capacity(kids.len());
        for k in kids.iter() {
            let w = self.across(i, *k, inner.w);
            let h = self.height(*k, w);
            let n = &self.t.items[*k].node;
            let most = if n.most_h > 0.0 { self.m.px(n.most_h) } else { f32::INFINITY };
            of.push(match n.h {
                // a turned row's children keep their own height
                Len::Fill(g) if matches!(self.t.items[i].node.kind, Kind::Column) => (h, h, g, most),
                Len::Part(p) => (inner.h * p, inner.h * p, 0.0, most),
                // a window is as high as what is in it, and lower where others need the room
                Len::Fit if matches!(n.kind, Kind::Scroll { across: false }) => (h.min(2.0 * self.m.target), h, 0.0, most),
                Len::Fit if n.shows_all() => (h.min(3.0 * self.m.target), h, 0.0, most),
                _ => (h, h, 0.0, most),
            });
            ws.push(w);
        }
        let hs = whole(share(inner.h - gap * kids.len().saturating_sub(1) as f32, &of));
        let rest = inner.h - hs.iter().sum::<f32>() - gap * kids.len().saturating_sub(1) as f32;
        let column = matches!(self.t.items[i].node.kind, Kind::Column);
        let justify = if column { self.t.items[i].node.justify } else { Align::Start };
        let (mut y, more) = Lay::justify(justify, rest, kids.len());
        let more = more + Lay::squeezed(rest, gap, kids.len());
        y += inner.y;
        for ((&k, w), h) in kids.iter().zip(ws).zip(hs) {
            let align = self.t.items[k].node.own.unwrap_or(self.t.items[i].node.align);
            let ax = match align {
                Align::Center if column => 0.5,
                Align::End => 1.0,
                _ => 0.0,
            };
            self.place(k, Rect::new(inner.x + ((inner.w - w) * ax).floor(), y, w, h));
            y += h + gap + more;
        }
    }

    // ---- tables ----

    fn table_rim(&self, i: usize) -> f32 {
        let it = &self.t.items[i];
        let pad = it.kids.get(1).map_or(0.0, |r| self.t.items[*r].pad.wide());
        let n = match &it.node.kind {
            Kind::Table(c) => c.len(),
            _ => 1,
        };
        pad + self.m.gap * n.saturating_sub(1) as f32 + self.m.bar + self.m.px(8.0)
    }

    /// Least and natural width of every column. `one_line`: none is narrower than its title.
    fn columns(&mut self, i: usize, one_line: bool) -> Vec<(f32, f32)> {
        let Kind::Table(cols) = &self.t.items[i].node.kind else { return Vec::new() };
        let fixed: Vec<(Len, f32)> = cols.iter().map(|c| (c.w, c.least)).collect();
        let mut out = vec![(0.0f32, 0.0f32); fixed.len()];
        let mut titles = vec![0.0f32; fixed.len()];
        for r in self.kids(i).iter() {
            for (c, k) in self.kids(*r).iter().enumerate().take(out.len()) {
                let (l, n) = (self.least(*k), self.natural(*k));
                out[c] = (out[c].0.max(l), out[c].1.max(n));
            }
        }
        // the titles are never cut
        let first = if one_line { self.kids(i).first().copied() } else { None };
        for (c, k) in first.map(|r| self.kids(r)).unwrap_or_default().iter().enumerate().take(fixed.len()) {
            titles[c] = self.natural(*k);
        }
        for ((o, title), (w, least)) in out.iter_mut().zip(titles).zip(fixed) {
            let least = self.m.px(least);
            *o = match w {
                Len::Units(u) => (self.m.px(u).max(title), self.m.px(u).max(title)),
                _ => (o.0.max(least).max(title), o.1.max(least).max(o.0)),
            };
        }
        out
    }

    /// With all of its rows.
    fn table_height(&mut self, i: usize, w: f32) -> f32 {
        let Some(way) = self.table_way(i, Rect::new(0.0, 0.0, w, 0.0)) else { return 0.0 };
        let kids = self.kids(i);
        let first = usize::from(!way.titled);
        let hs: f32 = kids.iter().enumerate().skip(first).map(|(n, r)| self.table_row(&way, n, *r).0).sum();
        hs + way.row_gap * kids.len().saturating_sub(first + 1) as f32
    }

    /// How high a row is, and how much of that has what stands on a line of its own (its title says nothing there).
    fn table_row(&mut self, way: &TableWay, n: usize, r: usize) -> (f32, f32) {
        let cells = self.kids(r);
        let head = match cells.first() {
            Some(k) if way.above && n > 0 => {
                let least = if self.t.items[*k].can_focus() { self.m.target } else { 0.0 };
                self.height(*k, way.room).max(least)
            }
            _ => 0.0,
        };
        let mut h = 0.0f32;
        for (c, k) in cells.iter().enumerate().take(way.at.len()) {
            if way.shown[c] {
                h = h.max(self.height(*k, way.at[c].1));
            }
        }
        h += self.t.items[r].pad.high();
        let least = if n == 0 { 0.0 } else { self.m.px(self.t.items[r].node.least_h).max(self.m.target) };
        (h.max(least) + head, head)
    }

    fn table_way(&mut self, i: usize, inner: Rect) -> Option<TableWay> {
        let Kind::Table(cols) = &self.t.items[i].node.kind else { return None };
        let cols = cols.clone();
        let mut sizes = self.columns(i, true);
        let kids = self.kids(i);
        let row_pad = kids.get(1).map_or(Sides::default(), |r| self.t.items[*r].pad);
        let gap = self.m.gap;
        let bar = self.m.bar + self.m.px(8.0);
        let room = inner.w - row_pad.wide() - bar;
        let mut shown = vec![true; cols.len()];
        let kept: Vec<f32> = cols.iter().zip(&sizes).filter(|(c, _)| c.drop == 0).map(|(_, s)| s.0).collect();
        let above = cols.first().is_some_and(|c| c.above) && cols.len() > 1 && kept.iter().sum::<f32>() + gap * kept.len().saturating_sub(1) as f32 > room;
        // (where the columns begin, how much they have together, and what is between them)
        let (mut from, mut wide, mut gap) = (inner.x + row_pad.left, room, gap);
        if above {
            shown[0] = false;
            // a title may take two lines there; then the gaps become smaller, at last the edges of the row
            sizes = self.columns(i, false);
            let kept: Vec<f32> = cols.iter().zip(&sizes).skip(1).filter(|(c, _)| c.drop == 0).map(|(_, s)| s.0).collect();
            let least = kept.iter().sum::<f32>();
            gap = ((room - least) / kept.len().saturating_sub(1).max(1) as f32).floor().clamp(0.0, gap);
            let edge = ((least - room) / 2.0).ceil().clamp(0.0, row_pad.left.min(row_pad.right).max(0.0));
            (from, wide) = (from - edge, wide + 2.0 * edge);
        }
        let widths = loop {
            let of: Vec<(f32, f32, f32, f32)> = (0..cols.len())
                .filter(|c| shown[*c])
                .map(|c| {
                    let grow = if let Len::Fill(g) = cols[c].w { g } else { 0.0 };
                    (sizes[c].0, sizes[c].1, grow, f32::INFINITY)
                })
                .collect();
            let w = wide - gap * of.len().saturating_sub(1) as f32;
            let worst = (0..cols.len()).filter(|c| shown[*c] && cols[*c].drop > 0).max_by_key(|c| cols[*c].drop);
            match worst {
                Some(c) if of.iter().map(|o| o.0).sum::<f32>() > w => shown[c] = false,
                _ => break share(w, &of),
            }
        };
        let mut x = from;
        let mut at = vec![(0.0, 0.0); cols.len()];
        let mut next = widths.into_iter();
        for c in 0..cols.len() {
            if shown[c]
                && let Some(w) = next.next()
            {
                at[c] = (x, w);
                x += w + gap;
            }
        }
        let row_gap = self.t.items[i].node.gap.map_or(self.m.px(6.0), |g| self.m.px(g));
        let titled = cols.iter().any(|c| !c.title.is_empty());
        Some(TableWay { at, shown, above, room, left: row_pad.left, bar, row_gap, titled })
    }

    fn place_table(&mut self, i: usize, inner: Rect) {
        let Some(way) = self.table_way(i, inner) else { return };
        let kids = self.kids(i);
        let (mut y, mut view) = (inner.y, inner);
        for (n, r) in kids.iter().enumerate() {
            if n == 0 && !way.titled {
                for j in self.t.inside(*r) {
                    self.t.items[j].gone = true;
                }
                continue;
            }
            let cells = self.kids(*r);
            let pad = self.t.items[*r].pad;
            let (h, head) = self.table_row(&way, n, *r);
            let TableWay { at, shown, room, left, .. } = &way;
            self.t.items[*r].rect = Rect::new(inner.x, y, inner.w - way.bar, h);
            for (c, k) in cells.iter().enumerate() {
                let alone = c == 0 && head > 0.0;
                let here = c < at.len() && shown[c];
                for j in self.t.inside(*k) {
                    self.t.items[j].gone = !here && !alone;
                }
                if alone {
                    self.place(*k, Rect::new(inner.x + left, y + pad.top, *room, head));
                } else if here {
                    let high = h - pad.high() - head;
                    let ch = self.height(*k, at[c].1).min(high);
                    let ch = if self.t.items[*k].can_focus() { high } else { ch };
                    let cy = y + pad.top + head + ((high - ch) / 2.0).floor();
                    self.place(*k, Rect::new(at[c].0, cy, at[c].1, ch));
                }
            }
            y += h + way.row_gap;
            if n == 0 {
                view = Rect::new(inner.x, y, inner.w, (inner.bottom() - y).max(0.0));
            }
        }
        let it = &mut self.t.items[i];
        it.view = view;
        it.size = (view.w, y - way.row_gap - view.y);
        // the titles stay where they are
        for j in self.t.inside(kids[0]) {
            self.t.items[j].window = self.t.items[i].window;
        }
    }

    // ---- free places ----

    fn place_places(&mut self, i: usize, inner: Rect) {
        let Kind::Places(p) = &self.t.items[i].node.kind else { return };
        let p = p.clone();
        let size = p.size.map_or((inner.w, inner.h), |s| (self.m.px(s.0).max(inner.w), self.m.px(s.1).max(inner.h)));
        let whole = Rect::new(inner.x, inner.y, size.0, size.1);
        let kids = self.kids(i);
        let mut at = Vec::with_capacity(kids.len());
        for (k, (u, v)) in kids.iter().zip(p.at.iter().copied()) {
            let w = self.natural(*k).min(inner.w * 0.6).max(self.least(*k).min(inner.w));
            let h = self.height(*k, w).min(inner.h);
            let (x, y) = (whole.x + u * whole.w - p.pin.0 * w, whole.y + v * whole.h - p.pin.1 * h);
            at.push(Rect::new(x, y, w, h));
        }
        if p.spread {
            spread(&mut at, whole, self.m.px(8.0));
        }
        for (&k, r) in kids.iter().zip(at) {
            self.place(k, r);
        }
        for (&k, area) in kids.iter().zip(&p.areas) {
            if let Some(j) = self.t.inside(k).find(|j| self.t.items[*j].node.press) {
                self.t.items[j].area = area.iter().map(|(u, v)| (whole.x + u * whole.w, whole.y + v * whole.h)).collect();
            }
        }
        let it = &mut self.t.items[i];
        (it.view, it.size) = (inner, size);
    }
}

impl Lay<'_> {
    fn place_scene(&mut self, i: usize, inner: Rect) {
        let Kind::Scene(set) = &self.t.items[i].node.kind else { return };
        let set = set.clone();
        let Some(l) = set.scene.layouts.get(set.layout) else { return };
        let c = l.cover(self.m.screen);
        let (mut boards, mut whose, mut fixed) = (Vec::new(), Vec::new(), Vec::new());
        for (&k, name) in self.kids(i).iter().zip(&set.at) {
            let shown = l.places.iter().find(|p| crate::node::id(&p.name).at(1) == *name).and_then(|p| p.shows);
            if let Some(r) = shown.or_else(|| l.room_for(*name)) {
                let at = c.rect(r).cut(&inner).snapped();
                if shown.is_none() {
                    fixed.push(at);
                }
                self.place(k, at);
                continue;
            }
            let Some((p, at)) = l.place(*name).and_then(|p| Some((p, p.at?))) else { continue };
            let most = if p.most > 0.0 { self.m.px(p.most) } else { inner.w * 0.6 };
            let w = self.natural(k).min(most).max(self.least(k).min(inner.w));
            let h = self.height(k, w).min(inner.h);
            let (x, y) = c.point(at);
            let away = |e: usize| p.line.map_or((0.0, 0.0), |l| ((l[e].0 - at.0) * c.k, (l[e].1 - at.1) * c.k));
            boards.push(Board { at: Rect::new(x - p.pin.0 * w, y - p.pin.1 * h, w, h), line: [away(0), away(1)] });
            whose.push(k);
            let shows = p.shows.filter(|_| p.area.is_empty()).map(|r| vec![(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())]);
            let area = shows.unwrap_or_else(|| p.area.clone()).into_iter().map(|a| c.point(a)).collect();
            if let Some(j) = self.t.inside(k).find(|j| self.t.items[*j].node.press || is_control(&self.t.items[*j].node.kind)) {
                self.t.items[j].area = area;
            }
        }
        part_boards(&mut boards, &fixed, inner, self.m.px(8.0));
        for (k, b) in whose.into_iter().zip(boards) {
            self.place(k, b.at);
        }
    }
}

/// Push boxes apart until none covers another, all inside `whole`, moving
/// them as little as possible.
pub fn spread(at: &mut [Rect], whole: Rect, gap: f32) {
    let keep = |r: &mut Rect| {
        r.x = r.x.min(whole.right() - r.w).max(whole.x);
        r.y = r.y.min(whole.bottom() - r.h).max(whole.y);
    };
    at.iter_mut().for_each(keep);
    for round in 0..200 {
        let mut moved = false;
        for a in 0..at.len() {
            for b in a + 1..at.len() {
                let (p, q) = (at[a].grow(gap / 2.0), at[b].grow(gap / 2.0));
                let c = p.cut(&q);
                if c.w <= 0.1 || c.h <= 0.1 {
                    continue;
                }
                moved = true;
                let (pc, qc) = (p.center(), q.center());
                // the shorter way out; the other one now and then, or three
                // in a corner push each other forever
                let sideways = (c.w < c.h) != (round % 7 == 6);
                if sideways {
                    let d = c.w / 2.0 * if pc.0 <= qc.0 { 1.0 } else { -1.0 };
                    at[a].x -= d;
                    at[b].x += d;
                } else {
                    let d = c.h / 2.0 * if pc.1 <= qc.1 { 1.0 } else { -1.0 };
                    at[a].y -= d;
                    at[b].y += d;
                }
                keep(&mut at[a]);
                keep(&mut at[b]);
            }
        }
        if !moved {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_of_a_newspaper() {
        assert_eq!(newspaper(&[10.0, 10.0, 10.0, 10.0], 2, 2.0), (vec![2, 2], 22.0));
        assert_eq!(newspaper(&[30.0, 10.0, 10.0, 10.0], 2, 0.0), (vec![1, 3], 30.0));
        assert_eq!(newspaper(&[5.0, 5.0, 40.0], 3, 0.0), (vec![2, 1], 40.0));
        assert_eq!(newspaper(&[7.0], 1, 9.0), (vec![1], 7.0));
        assert_eq!(newspaper(&[], 1, 9.0).1, 0.0);
    }

    #[test]
    fn room_is_shared() {
        let inf = f32::INFINITY;
        // the rest goes to whoever wants it
        assert_eq!(share(100.0, &[(10.0, 20.0, 0.0, inf), (10.0, 10.0, 1.0, inf)]), [20.0, 80.0]);
        // two that grow are equal although one has the longer name
        assert_eq!(share(100.0, &[(5.0, 40.0, 1.0, inf), (5.0, 10.0, 1.0, inf)]), [50.0, 50.0]);
        // unless it needs more
        assert_eq!(share(100.0, &[(5.0, 70.0, 1.0, inf), (5.0, 10.0, 1.0, inf)]), [70.0, 30.0]);
        // a limit gives the rest to the others
        assert_eq!(share(100.0, &[(0.0, 0.0, 1.0, 20.0), (0.0, 0.0, 1.0, inf)]), [20.0, 80.0]);
        // too narrow: everybody gives in as far as they can
        assert_eq!(share(60.0, &[(20.0, 40.0, 0.0, inf), (20.0, 60.0, 1.0, inf)]), [26.666668, 33.333336]);
        assert_eq!(share(10.0, &[(20.0, 40.0, 0.0, inf)]), [20.0]);
        // in whole pixels nothing is lost, and what was whole stays as it is
        assert_eq!(whole(vec![100.4, 50.0, 100.6]), [100.0, 50.0, 101.0]);
        assert_eq!(whole(vec![33.4; 5]).iter().sum::<f32>(), 167.0);
        assert_eq!([0, 1, 2].map(|n| cell(n, 3, 100.0, 8.0)), [(0.0, 28.0), (36.0, 28.0), (72.0, 28.0)]);
        assert_eq!([0, 1, 2].map(|n| cell(n, 3, 101.0, 8.0)), [(0.0, 28.0), (36.0, 28.0), (72.0, 29.0)]);
    }

    /// A setting that is off is as high as the others, and whoever goes there can read why.
    #[test]
    fn what_is_off_says_why() {
        use crate::node::{id, label, switch, turning};
        for (off, help) in [(false, ""), (false, "Why"), (true, "Why"), (true, "")] {
            let row = Node { holds: true, ..turning(vec![label("Name"), switch(true).id("one")]) }.off(off).help(help);
            let t = Tree::new(row);
            let i = t.find(id("one")).unwrap();
            assert_eq!((t.items[i].target, t.items[0].mark), (0, i), "{off} {help:?}");
            assert_eq!(&*t.items[i].node.help, help);
            assert_eq!(t.items[i].can_focus(), !off || !help.is_empty(), "{off} {help:?}");
        }
    }

    /// What an item has besides stands in its line, half as high as it is and before the lock, so that the locks are below
    /// each other; on anything else it lies at the upper edge.
    #[test]
    fn a_mark_is_in_its_line() {
        use crate::node::{Align, Sign, id, label, press, row, sign};
        let marked = |kids| {
            let mut n = press("one", row(kids));
            n.mark(&[(id("one"), Sign::Play)].into());
            n
        };
        let means = |n: &Node| n.kids.iter().map(|k| k.means == id("one")).collect::<Vec<_>>();
        for (line, there) in [(marked(vec![label("Name")]), vec![false, true]), (marked(vec![label("Name"), sign(Sign::Lock, 32.0)]), vec![false, true, false])] {
            assert_eq!(means(&line), there);
            assert!(line.kids[1].float.is_none() && line.kids[1].own == Some(Align::Center));
        }
        let mut card = press("one", crate::node::column(vec![label("Name")]));
        card.mark(&[(id("one"), Sign::Play)].into());
        assert!(means(&card) == [false, true] && card.kids[1].float.is_some());
    }

    #[test]
    fn twelve_flags_on_one_spot_move_apart() {
        let whole = Rect::new(0.0, 0.0, 800.0, 500.0);
        let mut at: Vec<Rect> = (0..12).map(|i| Rect::new(380.0 + i as f32, 240.0, 150.0, 60.0)).collect();
        spread(&mut at, whole, 8.0);
        for (i, a) in at.iter().enumerate() {
            assert!(whole.holds(a, 0.5), "{a:?}");
            assert!(at[i + 1..].iter().all(|b| !a.overlaps(b, 1.0)), "{at:?}");
        }
    }
}
