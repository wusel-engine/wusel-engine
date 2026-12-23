// SPDX-License-Identifier: GPL-3.0-or-later

//! What windows are made of. A window is built anew for every picture, from
//! the state of the match, as a tree of [`Node`]s; [`place`] gives each its
//! rectangle, and [`Placed::paint`] draws it. Nothing is kept between pictures but what
//! a [`crate::window::Window`] remembers.
//!
//! All sizes are pixels of the interface, 34 for a button as in the original.

use crate::act::Act;
use crate::art::{Art, Image, Pen, Rect, Rgb};

pub const YELLOW: Rgb = [255, 255, 0];
pub const GREY: Rgb = [127, 127, 127];
pub const PLAIN: Rgb = [209, 209, 209];
pub const WHITE: Rgb = [238, 238, 238];
pub const LOW: Rgb = [187, 0, 0];
pub const MEDIUM: Rgb = [255, 225, 30];
pub const HIGH: Rgb = [0, 187, 0];

pub const BROWN: Rgb = [32, 19, 8];
pub const LIGHT: Rgb = [85, 63, 35];
pub const GREEN: Rgb = [3, 15, 0];
pub const TEXTURE: &str = "templates/default/wui/button.png";

/// Of letters.
pub const TEXT: f32 = 14.0;
/// Of a button, and of a tab.
pub const BUTTON: f32 = 34.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub values: Vec<(f32, f32)>,
    pub color: Rgb,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Row(f32),
    Column(f32),
    Space,
    Text { lines: Vec<String>, px: f32, bold: bool, color: Rgb, wrap: Option<f32>, align: f32 },
    Picture { image: Image, alpha: u8 },
    /// Its child is the face.
    Button { color: Option<Rgb>, down: bool },
    Tab { on: bool, last: bool },
    /// Something behind its child.
    Plate { color: Rgb, sunk: bool },
    /// Its child may be higher than it is.
    Scroll,
    /// A line of a list.
    Entry { on: bool },
    Ware { icon: Image, text: String, on: bool, badge: Option<&'static str>, color: Rgb },
    /// Percent.
    Bar { part: f32, color: Rgb, text: String },
    /// Health, and pictures of what they have learned: health, attack, defence and evasion.
    Soldier { icon: Image, levels: [Option<Image>; 4], health: f32, on: bool },
    /// Values between 0 and 1.
    Chart(Vec<Line>),
    /// A picture that is dragged on, such as the small map.
    Map(Image),
    /// Another view of the land, by the number of its window.
    World(u32),
    Swatch(Rgb),
    /// Something to write in; `on`: somebody does.
    Field { text: String, on: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: Kind,
    pub least: [f32; 2],
    /// Takes room that is left over, to the right and down.
    pub grow: [bool; 2],
    /// Where it stands beside its neighbours if there is more room across: 0 to 1.
    pub across: f32,
    pub act: Option<Act>,
    /// With the control key or the right button, and with the shift key.
    pub ctrl: Option<Act>,
    pub shift: Option<Act>,
    /// Again and again while it is held.
    pub repeat: bool,
    pub tip: Option<Box<Node>>,
    /// As scripts of campaigns call it.
    pub name: Option<String>,
    pub children: Vec<Node>,
    size: [f32; 2],
}

impl Node {
    pub fn new(kind: Kind) -> Node {
        Node {
            kind,
            least: [0.0; 2],
            grow: [false; 2],
            across: 0.0,
            act: None,
            ctrl: None,
            shift: None,
            repeat: false,
            tip: None,
            name: None,
            children: Vec::new(),
            size: [0.0; 2],
        }
    }

    pub fn with(mut self, children: Vec<Node>) -> Node {
        self.children = children;
        self
    }

    pub fn least(mut self, w: f32, h: f32) -> Node {
        self.least = [w, h];
        self
    }

    pub fn wide(mut self) -> Node {
        self.grow[0] = true;
        self
    }

    pub fn high(mut self) -> Node {
        self.grow[1] = true;
        self
    }

    pub fn center(mut self) -> Node {
        self.across = 0.5;
        self
    }

    pub fn act(mut self, act: Act) -> Node {
        self.act = Some(act);
        self
    }

    pub fn act_if(self, on: bool, act: Act) -> Node {
        if on { self.act(act) } else { self }
    }

    pub fn ctrl(mut self, act: Act) -> Node {
        self.ctrl = Some(act);
        self
    }

    pub fn shift(mut self, act: Act) -> Node {
        self.shift = Some(act);
        self
    }

    /// For a button; for what is in a tab: the name of the tab.
    pub fn called(mut self, name: impl Into<String>) -> Node {
        self.name = Some(name.into());
        self
    }

    pub fn repeats(mut self) -> Node {
        self.repeat = true;
        self
    }

    pub fn tip(self, text: impl Into<String>) -> Node {
        let text = text.into();
        if text.is_empty() { self } else { self.tip_of(wrapped(text, 300.0)) }
    }

    pub fn tip_of(mut self, node: Node) -> Node {
        self.tip = Some(Box::new(node));
        self
    }

    /// Of a text.
    pub fn color(mut self, new: Rgb) -> Node {
        match &mut self.kind {
            Kind::Text { color, .. } | Kind::Ware { color, .. } => *color = new,
            _ => {}
        }
        self
    }

    pub fn px(mut self, new: f32) -> Node {
        if let Kind::Text { px, .. } = &mut self.kind {
            *px = new;
        }
        self
    }

    pub fn plain(mut self) -> Node {
        if let Kind::Text { bold, color, .. } = &mut self.kind {
            (*bold, *color) = (false, PLAIN);
        }
        self
    }

    pub fn aligned(mut self, to: f32) -> Node {
        if let Kind::Text { align, .. } = &mut self.kind {
            *align = to;
        }
        self
    }

    /// Nothing to press: the face of a button turns grey.
    fn dim(&mut self) {
        match &mut self.kind {
            Kind::Text { color, .. } => *color = GREY,
            Kind::Picture { image, .. } => {
                if let Image::File(path) = image {
                    *image = Image::Grey(std::mem::take(path));
                }
            }
            _ => {}
        }
        self.children.iter_mut().for_each(Node::dim);
    }
}

pub fn row(gap: f32, children: Vec<Node>) -> Node {
    Node::new(Kind::Row(gap)).with(children)
}

pub fn column(gap: f32, children: Vec<Node>) -> Node {
    Node::new(Kind::Column(gap)).with(children)
}

pub fn space(w: f32, h: f32) -> Node {
    Node::new(Kind::Space).least(w, h)
}

/// Pushes its neighbours apart.
pub fn spring() -> Node {
    space(0.0, 0.0).wide()
}

pub fn text(text: impl Into<String>) -> Node {
    let kind = Kind::Text { lines: vec![text.into()], px: TEXT, bold: true, color: YELLOW, wrap: None, align: 0.0 };
    Node::new(kind)
}

/// Broken into lines.
pub fn wrapped(text: impl Into<String>, width: f32) -> Node {
    let kind = Kind::Text { lines: vec![text.into()], px: 13.0, bold: false, color: PLAIN, wrap: Some(width), align: 0.0 };
    Node::new(kind)
}

pub fn picture(image: Image) -> Node {
    Node::new(Kind::Picture { image, alpha: 255 })
}

pub fn file(path: &str) -> Node {
    picture(Image::file(path))
}

/// A square button with a picture.
pub fn button(image: Image) -> Node {
    let kind = Kind::Button { color: Some(BROWN), down: false };
    Node::new(kind).least(BUTTON, BUTTON).with(vec![picture(image)])
}

pub fn press(path: &str) -> Node {
    button(Image::file(path))
}

pub fn word_button(name: impl Into<String>) -> Node {
    let kind = Kind::Button { color: Some(LIGHT), down: false };
    Node::new(kind).least(90.0, 28.0).with(vec![text(name).aligned(0.5)])
}

impl Node {
    pub fn down(mut self, on: bool) -> Node {
        if let Kind::Button { down, .. } = &mut self.kind {
            *down = on;
        }
        self
    }

    pub fn painted(mut self, new: Rgb) -> Node {
        if let Kind::Button { color, .. } = &mut self.kind {
            *color = Some(new);
        }
        self
    }
}

pub fn plate(color: Rgb, child: Node) -> Node {
    Node::new(Kind::Plate { color, sunk: false }).with(vec![child])
}

pub fn scroll(height: f32, child: Node) -> Node {
    Node::new(Kind::Scroll).least(0.0, height).with(vec![child])
}

/// Pictures above of which one is chosen: picture, what it is and what is behind it.
pub fn tabs(all: Vec<(Image, String, Node)>, chosen: usize) -> Node {
    if all.is_empty() {
        return space(0.0, 0.0);
    }
    let chosen = chosen.min(all.len() - 1);
    let last = all.len() - 1;
    let mut heads = Vec::new();
    let mut body = None;
    for (n, (image, name, mut node)) in all.into_iter().enumerate() {
        let mut tab = Node::new(Kind::Tab { on: n == chosen, last: n == last }).least(BUTTON, BUTTON).with(vec![picture(image)]);
        tab.name = node.name.take();
        heads.push(tab.act(Act::Tab(n)).tip(name));
        if n == chosen {
            body = Some(node);
        }
    }
    heads.push(spring());
    let body = plate(BROWN, body.unwrap_or(space(0.0, 0.0))).wide().high();
    column(0.0, vec![row(0.0, heads).wide(), body])
}

/// Room around the child of a node.
fn margin(kind: &Kind) -> f32 {
    match kind {
        Kind::Plate { .. } => 4.0,
        Kind::Entry { .. } => 2.0,
        Kind::Button { .. } | Kind::Tab { .. } => 1.0,
        _ => 0.0,
    }
}

/// Of a scroll bar.
pub const BAR: f32 = 16.0;
pub const WARE: [f32; 2] = [26.0, 36.0];
pub const SOLDIER: [f32; 2] = [36.0, 36.0];

impl Node {
    fn measure(&mut self, art: &mut Art) -> [f32; 2] {
        let inner: Vec<[f32; 2]> = self.children.iter_mut().map(|c| c.measure(art)).collect();
        let along = |axis: usize, gap: f32| {
            let mut size = [0.0f32; 2];
            size[axis] = inner.iter().map(|s| s[axis]).sum::<f32>() + gap * inner.len().saturating_sub(1) as f32;
            size[1 - axis] = inner.iter().map(|s| s[1 - axis]).fold(0.0, f32::max);
            size
        };
        let own = match &mut self.kind {
            Kind::Row(gap) => along(0, *gap),
            Kind::Column(gap) => along(1, *gap),
            Kind::Text { lines, px, bold, wrap, .. } => {
                if let Some(width) = wrap.take() {
                    *lines = art.lines(&lines.join("\n"), *px, *bold, width);
                }
                let width = lines.iter().map(|l| art.width(l, *px, *bold)).fold(0.0, f32::max);
                [width.ceil() + 1.0, Art::line_height(*px) * lines.len() as f32]
            }
            Kind::Picture { image, .. } if self.least == [0.0; 2] => art.size(image),
            Kind::Map(image) if self.least == [0.0; 2] => art.size(image),
            Kind::Scroll => {
                let child = inner.first().copied().unwrap_or_default();
                [child[0] + BAR + 2.0, child[1].min(self.least[1])]
            }
            Kind::Ware { .. } => WARE,
            Kind::Soldier { .. } => SOLDIER,
            Kind::Space | Kind::Picture { .. } | Kind::Map(_) | Kind::World(_) | Kind::Chart(_) | Kind::Bar { .. } | Kind::Swatch(_) | Kind::Field { .. } => [0.0; 2],
            kind @ (Kind::Button { .. } | Kind::Tab { .. } | Kind::Plate { .. } | Kind::Entry { .. }) => {
                let m = margin(kind) * 2.0;
                let words = if matches!(kind, Kind::Button { .. }) { 8.0 } else { 0.0 };
                let child = inner.first().copied().unwrap_or_default();
                // (pictures in buttons are made to fit)
                let fits = self.children.first().is_some_and(|c| matches!(c.kind, Kind::Picture { .. })) && !matches!(kind, Kind::Plate { .. } | Kind::Entry { .. });
                if fits { [0.0; 2] } else { [child[0] + m + words, child[1] + m] }
            }
        };
        let least = if matches!(self.kind, Kind::Scroll) { [self.least[0], 0.0] } else { self.least };
        self.size = [own[0].max(least[0]), own[1].max(least[1])];
        self.size
    }

    fn put(mut self, rect: Rect, clip: Rect, scroll: &mut Scroller, out: &mut Vec<Placed>) {
        let children = std::mem::take(&mut self.children);
        if matches!(self.kind, Kind::Button { .. }) && self.act.is_none() {
            let mut all = children;
            all.iter_mut().for_each(Node::dim);
            return self.put_all(all, rect, clip, scroll, out);
        }
        self.put_all(children, rect, clip, scroll, out);
    }

    fn put_all(self, children: Vec<Node>, rect: Rect, clip: Rect, scroll: &mut Scroller, out: &mut Vec<Placed>) {
        let kind = self.kind.clone();
        if !matches!(kind, Kind::Row(_) | Kind::Column(_) | Kind::Space) || self.tip.is_some() || self.act.is_some() {
            out.push(Placed {
                rect,
                clip,
                kind: self.kind,
                act: self.act,
                ctrl: self.ctrl,
                shift: self.shift,
                repeat: self.repeat,
                tip: self.tip,
                name: self.name,
            });
        }
        match kind {
            Kind::Row(gap) => share(children, rect, clip, 0, gap, scroll, out),
            Kind::Column(gap) => share(children, rect, clip, 1, gap, scroll, out),
            Kind::Scroll => {
                let Some(child) = children.into_iter().next() else { return };
                let seen = [rect[0], rect[1], rect[2] - BAR - 2.0, rect[3]];
                scroll.most = (child.size[1] - rect[3]).max(0.0);
                scroll.offset = scroll.offset.clamp(0.0, scroll.most);
                scroll.area = Some(rect);
                let inner = [rect[0], rect[1] - scroll.offset, seen[2], child.size[1].max(rect[3])];
                let clip = [seen[0].max(clip[0]), seen[1].max(clip[1]), seen[2].min(clip[2]), seen[3].min(clip[3])];
                child.put(inner, clip, scroll, out);
            }
            _ => {
                let m = margin(&kind);
                let mut inner = [rect[0] + m, rect[1] + m, rect[2] - 2.0 * m, rect[3] - 2.0 * m];
                for child in children {
                    if matches!(kind, Kind::Button { .. } | Kind::Tab { .. }) && let Kind::Picture { .. } = child.kind {
                        // in the middle, smaller if it does not fit
                        let k = ((inner[2] - 2.0) / child.size[0].max(1.0)).min((inner[3] - 2.0) / child.size[1].max(1.0)).min(1.0);
                        let size = child.size.map(|s| (s * k).round());
                        inner = [(rect[0] + (rect[2] - size[0]) / 2.0).round(), (rect[1] + (rect[3] - size[1]) / 2.0).round(), size[0], size[1]];
                    }
                    child.put(inner, clip, scroll, out);
                }
            }
        }
    }
}

/// Next to each other along an axis.
fn share(children: Vec<Node>, rect: Rect, clip: Rect, axis: usize, gap: f32, scroll: &mut Scroller, out: &mut Vec<Placed>) {
    let used: f32 = children.iter().map(|c| c.size[axis]).sum::<f32>() + gap * children.len().saturating_sub(1) as f32;
    let hungry = children.iter().filter(|c| c.grow[axis]).count();
    let more = ((rect[2 + axis] - used).max(0.0) / hungry.max(1) as f32).floor();
    let mut at = rect[axis];
    for child in children {
        let mut r = rect;
        r[axis] = at;
        r[2 + axis] = child.size[axis] + if child.grow[axis] { more } else { 0.0 };
        if !child.grow[1 - axis] {
            let size = child.size[1 - axis].min(rect[3 - axis]);
            r[1 - axis] = (rect[1 - axis] + (rect[3 - axis] - size) * child.across).round();
            r[3 - axis] = size;
        }
        at += r[2 + axis] + gap;
        child.put(r, clip, scroll, out);
    }
}

/// The part of a list that is seen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroller {
    pub offset: f32,
    pub most: f32,
    pub area: Option<Rect>,
}

/// A node with its place, seen from the corner of the window's content.
#[derive(Clone, Debug)]
pub struct Placed {
    pub rect: Rect,
    pub clip: Rect,
    pub kind: Kind,
    pub act: Option<Act>,
    pub ctrl: Option<Act>,
    pub shift: Option<Act>,
    pub repeat: bool,
    pub tip: Option<Box<Node>>,
    pub name: Option<String>,
}

/// Lays out a tree in at least so much room. Its size, and all that there is to see from back
/// to front.
pub fn place(mut node: Node, art: &mut Art, least: [f32; 2], scroll: &mut Scroller) -> ([f32; 2], Vec<Placed>) {
    let size = node.measure(art);
    let size = [size[0].max(least[0]), size[1].max(least[1])];
    let mut out = Vec::new();
    (scroll.most, scroll.area) = (0.0, None);
    let rect = [0.0, 0.0, size[0], size[1]];
    node.put(rect, rect, scroll, &mut out);
    (size, out)
}

/// From a window's own pixels to those of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub at: [f32; 2],
    pub k: f32,
}

impl Frame {
    pub fn rect(&self, r: Rect) -> Rect {
        let (x, y) = ((self.at[0] + r[0] * self.k).round(), (self.at[1] + r[1] * self.k).round());
        let (u, v) = ((self.at[0] + (r[0] + r[2]) * self.k).round(), (self.at[1] + (r[1] + r[3]) * self.k).round());
        [x, y, u - x, v - y]
    }

    /// The other way round.
    pub fn local(&self, p: [f32; 2]) -> [f32; 2] {
        [(p[0] - self.at[0]) / self.k, (p[1] - self.at[1]) / self.k]
    }
}

pub fn holds(r: Rect, p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}

/// Light and dark edges make something stand out, or sink in.
pub fn edges(pen: &mut Pen, r: Rect, k: f32, sunk: bool) {
    let two = (2.0 * k).round().max(1.0);
    let bright = [255, 255, 255, 60];
    let black = [0, 0, 0, 255];
    let (top, left) = ([r[0], r[1], r[2], two], [r[0], r[1] + two, two, r[3] - two]);
    let (bottom, right) = ([r[0], r[1] + r[3] - two, r[2], two], [r[0] + r[2] - two, r[1], two, r[3] - two]);
    let (light, dark) = if sunk { ([bottom, right], [top, left]) } else { ([top, left], [bottom, right]) };
    dark.into_iter().for_each(|r| pen.fill(r, black));
    light.into_iter().for_each(|r| pen.fill(r, bright));
}

impl Placed {
    pub fn is_live(&self) -> bool {
        self.act.is_some() || self.ctrl.is_some() || matches!(self.kind, Kind::Map(_) | Kind::World(_))
    }

    /// `hover`: the pointer is there; `held`: and pressed.
    pub fn paint(&self, pen: &mut Pen, frame: Frame, hover: bool, held: bool) {
        let old = pen.within(frame.rect(self.clip));
        self.draw(pen, frame, hover && self.act.is_some(), held);
        pen.clip = old;
    }

    fn draw(&self, pen: &mut Pen, frame: Frame, hover: bool, held: bool) {
        let k = frame.k;
        let r = frame.rect(self.rect);
        let shine = |pen: &mut Pen| {
            if hover {
                pen.fill(r, [255, 255, 255, 22]);
            }
        };
        match &self.kind {
            Kind::Row(_) | Kind::Column(_) | Kind::Space | Kind::World(_) => {}
            Kind::Text { lines, px, bold, color, align, .. } => {
                let height = Art::line_height(*px);
                let top = self.rect[1] + (self.rect[3] - height * lines.len() as f32) / 2.0;
                for (n, line) in lines.iter().enumerate() {
                    let line = pen.art.cut(line, *px, *bold, self.rect[2] + 2.0);
                    let free = self.rect[2] - pen.art.width(&line, *px, *bold);
                    let at = frame.rect([self.rect[0] + free * align, top + height * n as f32, 0.0, 0.0]);
                    pen.text(&line, [at[0], at[1]], px * k, *bold, *color, *bold);
                }
            }
            Kind::Picture { image, alpha } => pen.image(image, r, *alpha),
            Kind::Button { color, down } => {
                if let Some(color) = color {
                    let old = pen.within(r);
                    pen.tiles(&Image::Tinted(TEXTURE, *color), r, k);
                    pen.clip = old;
                }
                shine(pen);
                edges(pen, r, k, *down != (held && hover));
            }
            Kind::Tab { on, last } => {
                let old = pen.within(r);
                pen.tiles(&Image::Tinted(TEXTURE, BROWN), r, k);
                pen.clip = old;
                shine(pen);
                let two = (2.0 * k).round().max(1.0);
                let bright = [255, 255, 255, 60];
                pen.fill([r[0], r[1], r[2], two], bright);
                pen.fill([r[0], r[1] + two, two, r[3] - two], bright);
                pen.fill([r[0] + r[2] - two, r[1], two, r[3] - two], [0, 0, 0, 255]);
                if !*on {
                    pen.fill([r[0], r[1] + r[3] - two, r[2] + if *last { two } else { 0.0 }, two], bright);
                }
            }
            Kind::Plate { color, sunk } => {
                pen.tiles(&Image::Tinted(TEXTURE, *color), r, k);
                edges(pen, r, k, *sunk);
            }
            Kind::Scroll => {}
            Kind::Entry { on } => {
                if *on {
                    pen.fill(r, [255, 255, 255, 50]);
                }
                shine(pen);
            }
            Kind::Ware { icon, text, on, badge, color } => {
                let back = if *on { "images/wui/ware_list_bg_selected.png" } else { "images/wui/ware_list_bg.png" };
                let at = |x: f32, y: f32, w: f32, h: f32| frame.rect([self.rect[0] + x, self.rect[1] + y, w, h]);
                let size = pen.art.size(icon);
                pen.image(&Image::file(back), at(0.0, 0.0, WARE[0], 24.0), 255);
                shine(pen);
                pen.image(icon, at((WARE[0] - size[0]) / 2.0, 1.0, size[0], size[1]), 255);
                if let Some(path) = badge {
                    let badge = Image::file(*path);
                    let size = pen.art.size(&badge);
                    pen.image(&badge, at(WARE[0] - size[0], 0.0, size[0], size[1]), 255);
                }
                pen.fill(at(0.0, 24.0, WARE[0], 12.0), [0, 0, 0, 255]);
                let px = if pen.art.width(text, 10.0, false) > WARE[0] - 2.0 { 8.0 } else { 10.0 };
                let left = WARE[0] - 1.0 - pen.art.width(text, px, false);
                let place = at(left, 24.0 + (12.0 - px * 1.25) / 2.0, 0.0, 0.0);
                pen.text(text, [place[0], place[1]], px * k, false, *color, false);
            }
            Kind::Bar { part, color, text } => {
                pen.fill(r, [0, 0, 0, 255]);
                let two = (2.0 * k).round().max(1.0);
                let inner = [r[0] + two, r[1] + two, r[2] - 2.0 * two, r[3] - 2.0 * two];
                pen.fill([inner[0], inner[1], inner[2] * part.clamp(0.0, 1.0), inner[3]], [color[0], color[1], color[2], 255]);
                let width = pen.art.width(text, 12.0, true) * k;
                pen.text(text, [r[0] + ((r[2] - width) / 2.0).round(), r[1] + ((r[3] - 15.0 * k) / 2.0).round()], 12.0 * k, true, WHITE, true);
            }
            Kind::Soldier { icon, levels, health, on } => {
                if *on || hover {
                    pen.fill(r, [255, 255, 255, if *on { 70 } else { 30 }]);
                }
                let at = |x: f32, y: f32, w: f32, h: f32| frame.rect([self.rect[0] + x, self.rect[1] + y, w, h]);
                let size = pen.art.size(icon);
                let small = (20.0 / size[1].max(1.0)).min(1.0);
                pen.image(icon, at((SOLDIER[0] - size[0] * small) / 2.0, 7.0, size[0] * small, size[1] * small), 255);
                // as on the land: health at the left, evasion at the right …
                let corners = [[1.0, 6.0], [SOLDIER[0] - 11.0, 6.0], [1.0, 24.0], [SOLDIER[0] - 11.0, 24.0]];
                for (level, [x, y]) in levels.iter().zip(corners) {
                    if let Some(image) = level {
                        pen.image(image, at(x, y, 10.0, 10.0), 255);
                    }
                }
                pen.fill(at(4.0, 1.0, SOLDIER[0] - 8.0, 4.0), [0, 0, 0, 255]);
                let color = if *health > 0.66 { HIGH } else if *health > 0.33 { MEDIUM } else { LOW };
                pen.fill(at(5.0, 2.0, (SOLDIER[0] - 10.0) * health, 2.0), [color[0], color[1], color[2], 255]);
            }
            Kind::Chart(lines) => {
                pen.tiles(&Image::file("images/wui/plot_area_bg.png"), r, k);
                let old = pen.within(r);
                let thick = (2.0 * k).round().max(1.0);
                for line in lines {
                    let place = |v: (f32, f32)| [r[0] + v.0 * (r[2] - 2.0), r[1] + (1.0 - v.1) * (r[3] - thick * 2.0) + thick / 2.0];
                    for pair in line.values.windows(2) {
                        let (a, b) = (place(pair[0]), place(pair[1]));
                        let steps = ((b[0] - a[0]).abs() / thick).ceil().max(1.0);
                        for n in 0..steps as u32 {
                            let y = |n: f32| a[1] + (b[1] - a[1]) * n / steps;
                            let (from, to) = (y(n as f32), y(n as f32 + 1.0));
                            let x = a[0] + (b[0] - a[0]) * n as f32 / steps;
                            let color = [line.color[0], line.color[1], line.color[2], 255];
                            pen.fill([x, from.min(to), thick, (from - to).abs() + thick], color);
                        }
                    }
                }
                pen.clip = old;
                edges(pen, r, k, true);
            }
            Kind::Map(image) => pen.image(image, r, 255),
            Kind::Field { text, on } => {
                pen.fill(r, [0, 0, 0, if *on { 200 } else { 110 }]);
                edges(pen, r, k, true);
                let old = pen.within(r);
                let height = Art::line_height(TEXT);
                let line = if *on { format!("{text}|") } else { text.clone() };
                // (its end can be seen while somebody writes)
                let more = (pen.art.width(&line, TEXT, true) - self.rect[2] + 12.0).max(0.0) * f32::from(u8::from(*on));
                let at = frame.rect([self.rect[0] + 6.0 - more, self.rect[1] + (self.rect[3] - height) / 2.0, 0.0, 0.0]);
                pen.text(&line, [at[0], at[1]], TEXT * k, true, WHITE, true);
                pen.clip = old;
            }
            Kind::Swatch(c) => {
                pen.fill(r, [0, 0, 0, 255]);
                let one = k.round().max(1.0);
                pen.fill([r[0] + one, r[1] + one, r[2] - 2.0 * one, r[3] - 2.0 * one], [c[0], c[1], c[2], 255]);
            }
        }
    }
}

/// The bar beside a list.
pub fn paint_scroller(pen: &mut Pen, s: &Scroller, frame: Frame) {
    let Some(area) = s.area.filter(|_| s.most > 0.0) else { return };
    let bar = [area[0] + area[2] - BAR, area[1], BAR, area[3]];
    pen.fill(frame.rect(bar), [0, 0, 0, 120]);
    let r = frame.rect(knob(s));
    pen.tiles(&Image::Tinted(TEXTURE, LIGHT), r, frame.k);
    edges(pen, r, frame.k, false);
}

/// What is dragged there.
pub fn knob(s: &Scroller) -> Rect {
    let area = s.area.unwrap_or_default();
    let height = (area[3] * area[3] / (area[3] + s.most)).clamp(20.0f32.min(area[3]), area[3]);
    let way = (area[3] - height) * if s.most > 0.0 { s.offset / s.most } else { 0.0 };
    [area[0] + area[2] - BAR, area[1] + way, BAR, height]
}
