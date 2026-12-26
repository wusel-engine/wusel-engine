//! What a page looks like as a plain list of commands, for any renderer.

use crate::{
    geom::{Rect, Sides},
    node::Id,
    text::Glyph,
};
use std::ops::Range;

/// Straight sRGB with alpha.
pub type Color = [u8; 4];

/// A picture by name; the renderer knows its pixels.
pub type Pic = Id;

pub const WHITE: Color = [255, 255, 255, 255];
pub const CLEAR: Color = [0, 0, 0, 0];

pub fn faded(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], (c[3] as f32 * a.clamp(0.0, 1.0)).round() as u8]
}

pub fn mixed(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)).round() as u8)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub at: Rect,
    /// At the top and at the bottom.
    pub fill: Color,
    pub fill2: Color,
    pub radius: f32,
    /// The rim, to the inside.
    pub line: f32,
    pub line_color: Color,
    /// The edge fades over this many pixels to both sides: shadows.
    pub soft: f32,
    /// Mist: all of it is thick, and it ends in billows of about this size
    /// that reach out by `soft`. It has no `line`, and only the first colour.
    pub billow: f32,
}

/// Counts for everything until the matching `Pop`, on top of what counts
/// already.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// Scaled around the origin first, then moved.
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
    pub alpha: f32,
    /// In the coordinates inside this state.
    pub clip: Option<Rect>,
    pub clip_radius: f32,
}

impl Default for State {
    fn default() -> Self {
        State { scale: 1.0, dx: 0.0, dy: 0.0, alpha: 1.0, clip: None, clip_radius: 0.0 }
    }
}

/// How near things on a scene are: the red of a picture, from black (far) to
/// white.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behind {
    pub pic: Pic,
    /// Which part of it lies where the sprite is, 0 to 1.
    pub part: Rect,
    /// Of the sprite itself, 0 to 255.
    pub near: f32,
}

/// How letters are made, see `theme::Letters`; in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Made {
    /// At the top of the line, at `middle` of its height, and at the bottom.
    pub ink: [Color; 3],
    pub middle: f32,
    pub bevel: f32,
    pub upper: Color,
    pub lower: Color,
    pub lip: f32,
    pub lip_color: Color,
    pub halo: f32,
    pub halo_color: Color,
}

/// How the middle of a frame is filled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tile {
    /// It keeps its size: cut off or repeated instead of stretched.
    pub x: bool,
    pub y: bool,
    /// Where it begins, 0 to 1.
    pub from: (f32, f32),
    /// It is added to what is there.
    pub light: bool,
    /// Over so many pixels of the picture its parts pass over into each other.
    pub joint: f32,
    /// What is between the edges gets darker towards them, by so much (0 to 1). Not with a `joint`.
    pub dusk: f32,
    /// The size `edge` belongs to, if the picture is there in another one.
    pub size: Option<(f32, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Shape(Shape),
    /// With round ends.
    Line { from: (f32, f32), to: (f32, f32), width: f32, color: Color },
    /// Glyphs of the list. With `outline` they are drawn that much thicker.
    Text { glyphs: Range<u32>, color: Color, outline: f32 },
    /// `part`: of the picture, 0 to 1.
    Picture { pic: Pic, at: Rect, part: Rect, radius: f32, tint: Color },
    /// The same for something that moves on a scene. `light`: it is added to
    /// what is there. `behind`: things that are nearer hide it.
    Sprite { pic: Pic, at: Rect, part: Rect, tint: Color, light: bool, behind: Option<Behind> },
    /// The glyphs of one line that are more than flat: the line is between
    /// `top` and `top + high`.
    Letters { glyphs: Range<u32>, top: f32, high: f32, made: Made },
    /// Corners keep their size, edges and middle are stretched. `edge` in
    /// pixels of the picture, drawn `scale` times as large.
    Nine { pic: Pic, at: Rect, edge: Sides, scale: f32, tint: Color, tile: Tile },
    Push(State),
    Pop,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub cmds: Vec<Cmd>,
    pub glyphs: Vec<Glyph>,
    /// For [`Skin::alive`](crate::skin::Skin::alive), when no page is on its way: where everything
    /// with an id lies on the uppermost page, the last over the others, what whoever moved last
    /// is at, and the hour of the day.
    pub places: Vec<(Id, Rect)>,
    pub focus: Option<(Id, Rect)>,
    pub hour: f32,
}

/// Everything that counts for one command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
    pub alpha: f32,
    pub clip: Rect,
    pub clip_radius: f32,
}

impl Flat {
    pub fn rect(&self, r: Rect) -> Rect {
        Rect::new(r.x * self.scale + self.dx, r.y * self.scale + self.dy, r.w * self.scale, r.h * self.scale)
    }
}

const ALL: Rect = Rect::new(-1e6, -1e6, 2e6, 2e6);

impl List {
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.glyphs.clear();
        self.places.clear();
        self.focus = None;
    }

    pub fn place(&self, of: Id) -> Option<Rect> {
        self.places.iter().rev().find(|p| p.0 == of).map(|p| p.1)
    }

    pub fn shape(&mut self, s: Shape) {
        let seen = s.fill[3] > 0 || s.fill2[3] > 0 || (s.line > 0.0 && s.line_color[3] > 0);
        if seen && !s.at.is_empty() {
            self.cmds.push(Cmd::Shape(s));
        }
    }

    pub fn fill(&mut self, at: Rect, radius: f32, color: Color) {
        self.shape(Shape { at, fill: color, fill2: color, radius, ..Shape::default() });
    }

    pub fn ring(&mut self, at: Rect, radius: f32, line: f32, color: Color) {
        self.shape(Shape { at, radius, line, line_color: color, ..Shape::default() });
    }

    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Color) {
        self.cmds.push(Cmd::Line { from, to, width, color });
    }

    /// Four corners, one after the other. What stands askew is made of strips.
    pub fn quad(&mut self, c: [(f32, f32); 4], color: Color) {
        let (top, bottom) = c.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        // from where to where it goes at this height
        let across = |y: f32| {
            let sides = (0..4).filter_map(|i| {
                let (a, b) = (c[i], c[(i + 1) % 4]);
                let inside = (a.1.min(b.1)..=a.1.max(b.1)).contains(&y) && (a.1 - b.1).abs() > 0.01;
                inside.then(|| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
            });
            sides.fold((f32::MAX, f32::MIN), |(l, r), x| (l.min(x), r.max(x)))
        };
        let askew = (0..4).any(|i| {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            (a.0 - b.0).abs() > 0.5 && (a.1 - b.1).abs() > 0.5
        });
        let step = if askew { ((bottom - top) / 160.0).max(1.0).ceil() } else { (bottom - top).max(1.0) };
        let mut y = top.round();
        while y < bottom {
            let h = step.min(bottom - y);
            let (l, r) = across(y + h / 2.0);
            if r > l {
                self.fill(Rect::new(l, y, r - l, h), 0.0, color);
            }
            y += step;
        }
    }

    pub fn picture(&mut self, pic: Pic, at: Rect, radius: f32, tint: Color) {
        self.cmds.push(Cmd::Picture { pic, at, part: Rect::new(0.0, 0.0, 1.0, 1.0), radius, tint });
    }

    /// Every picture it needs.
    pub fn pictures(&self) -> impl Iterator<Item = Pic> + '_ {
        self.cmds.iter().flat_map(|c| match c {
            Cmd::Picture { pic, .. } | Cmd::Nine { pic, .. } => [Some(*pic), None],
            Cmd::Sprite { pic, behind, .. } => [Some(*pic), behind.map(|b| b.pic)],
            _ => [None, None],
        }).flatten()
    }

    pub fn push(&mut self, s: State) {
        self.cmds.push(Cmd::Push(s));
    }

    pub fn pop(&mut self) {
        self.cmds.push(Cmd::Pop);
    }

    pub fn clip(&mut self, r: Rect) {
        self.push(State { clip: Some(r), ..State::default() });
    }

    /// There is mist: the wind moves it from picture to picture.
    pub fn is_windy(&self) -> bool {
        self.cmds.iter().any(|c| matches!(c, Cmd::Shape(s) if s.billow > 0.0))
    }

    /// Everything of another list, after this.
    pub fn append(&mut self, o: &List) {
        let base = self.glyphs.len() as u32;
        self.glyphs.extend_from_slice(&o.glyphs);
        self.cmds.extend(o.cmds.iter().map(|c| match c {
            Cmd::Text { glyphs, color, outline } => {
                Cmd::Text { glyphs: glyphs.start + base..glyphs.end + base, color: *color, outline: *outline }
            }
            Cmd::Letters { glyphs, top, high, made } => {
                Cmd::Letters { glyphs: glyphs.start + base..glyphs.end + base, top: *top, high: *high, made: *made }
            }
            c => c.clone(),
        }));
    }

    /// The part of the picture that it covers. (Letters lie on something, so they do not count.)
    pub fn bounds(&self) -> Option<Rect> {
        let mut all: Option<Rect> = None;
        self.each(|c, flat| {
            let (at, more) = match c {
                Cmd::Shape(s) => (s.at, s.soft + s.billow),
                Cmd::Picture { at, .. } | Cmd::Sprite { at, .. } | Cmd::Nine { at, .. } => (*at, 0.0),
                Cmd::Line { from, to, width, .. } => {
                    let (x, y) = (from.0.min(to.0), from.1.min(to.1));
                    (Rect::new(x, y, (from.0 - to.0).abs(), (from.1 - to.1).abs()), *width)
                }
                _ => return,
            };
            let r = flat.rect(at.grow(more)).cut(&flat.clip);
            if flat.alpha > 0.0 && !r.is_empty() {
                all = Some(all.map_or(r, |a| {
                    let (x, y) = (a.x.min(r.x), a.y.min(r.y));
                    Rect::new(x, y, a.right().max(r.right()) - x, a.bottom().max(r.bottom()) - y)
                }));
            }
        });
        all
    }

    /// Every command that draws, with what counts for it.
    pub fn each(&self, mut f: impl FnMut(&Cmd, &Flat)) {
        let mut stack = vec![Flat { scale: 1.0, dx: 0.0, dy: 0.0, alpha: 1.0, clip: ALL, clip_radius: 0.0 }];
        for c in &self.cmds {
            let top = stack[stack.len() - 1];
            match c {
                Cmd::Push(s) => {
                    let mut n = Flat {
                        scale: top.scale * s.scale,
                        dx: top.dx + s.dx * top.scale,
                        dy: top.dy + s.dy * top.scale,
                        alpha: top.alpha * s.alpha,
                        ..top
                    };
                    if let Some(c) = s.clip {
                        let new = n.rect(c);
                        // a round corner inside a round corner: the new one wins
                        n.clip = top.clip.cut(&new);
                        n.clip_radius = if n.clip == new || s.clip_radius > 0.0 { s.clip_radius * n.scale } else { top.clip_radius };
                    }
                    stack.push(n);
                }
                Cmd::Pop => {
                    if stack.len() > 1 {
                        stack.pop();
                    }
                }
                c => f(c, &top),
            }
        }
    }
}
