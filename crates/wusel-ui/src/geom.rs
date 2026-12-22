//! Places and sizes in pixels.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Distances from the four edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

pub const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

impl Sides {
    pub const fn all(d: f32) -> Sides {
        Sides { left: d, top: d, right: d, bottom: d }
    }

    pub const fn of(x: f32, y: f32) -> Sides {
        Sides { left: x, top: y, right: x, bottom: y }
    }

    pub fn wide(&self) -> f32 {
        self.left + self.right
    }

    pub fn high(&self) -> f32 {
        self.top + self.bottom
    }

    pub fn scaled(&self, k: f32) -> Sides {
        Sides { left: self.left * k, top: self.top * k, right: self.right * k, bottom: self.bottom * k }
    }

    pub fn plus(&self, o: Sides) -> Sides {
        Sides {
            left: self.left + o.left,
            top: self.top + o.top,
            right: self.right + o.right,
            bottom: self.bottom + o.bottom,
        }
    }
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn area(&self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub fn inset(&self, s: Sides) -> Rect {
        Rect::new(self.x + s.left, self.y + s.top, (self.w - s.wide()).max(0.0), (self.h - s.high()).max(0.0))
    }

    pub fn grow(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, (self.w + 2.0 * d).max(0.0), (self.h + 2.0 * d).max(0.0))
    }

    pub fn shift(&self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// The common part; empty if there is none.
    pub fn cut(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect::new(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }

    /// Whether both share more than a rim of `slack` pixels.
    pub fn overlaps(&self, o: &Rect, slack: f32) -> bool {
        let c = self.cut(o);
        c.w > slack && c.h > slack
    }

    /// `o` lies inside, give or take `slack`.
    pub fn holds(&self, o: &Rect, slack: f32) -> bool {
        o.x >= self.x - slack
            && o.y >= self.y - slack
            && o.right() <= self.right() + slack
            && o.bottom() <= self.bottom() + slack
    }

    /// A box of this size inside: 0 left or top, 0.5 in the middle, 1 right
    /// or bottom.
    pub fn anchor(&self, w: f32, h: f32, ax: f32, ay: f32) -> Rect {
        Rect::new(self.x + (self.w - w) * ax, self.y + (self.h - h) * ay, w, h)
    }

    /// On whole pixels, so that edges are crisp and gaps equal.
    pub fn snapped(&self) -> Rect {
        let (x, y) = (self.x.round(), self.y.round());
        Rect::new(x, y, (self.right().round() - x).max(0.0), (self.bottom().round() - y).max(0.0))
    }
}

impl From<Rect> for wusel_input::feel::Rect {
    fn from(r: Rect) -> Self {
        wusel_input::feel::Rect::new(r.x, r.y, r.w, r.h)
    }
}
