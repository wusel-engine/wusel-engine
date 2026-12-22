//! Rectangles in the interface's own pixels.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub const fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub fn center(self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub fn moved(self, dx: i32, dy: i32) -> Self {
        rect(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// Smaller by `d` on every side.
    pub fn inset(self, d: i32) -> Self {
        rect(self.x + d, self.y + d, self.w - 2 * d, self.h - 2 * d)
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// The common part; empty when there is none.
    pub fn cut(self, o: Self) -> Self {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        rect(
            x,
            y,
            (self.right().min(o.right()) - x).max(0),
            (self.bottom().min(o.bottom()) - y).max(0),
        )
    }

    pub fn overlaps(self, o: Self) -> bool {
        !self.cut(o).is_empty()
    }

    pub fn holds(self, o: Self) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }

    /// Smallest rectangle around both; an empty one does not count.
    pub fn around(self, o: Self) -> Self {
        if self.is_empty() {
            return o;
        }
        if o.is_empty() {
            return self;
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        rect(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }

    /// Moved so that it lies inside `area`, or at its top left if too large.
    pub fn kept_in(mut self, area: Self) -> Self {
        self.x = self.x.min(area.right() - self.w).max(area.x);
        self.y = self.y.min(area.bottom() - self.h).max(area.y);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles() {
        let a = rect(10, 10, 20, 10);
        assert!(a.contains(10, 10) && !a.contains(30, 10));
        assert_eq!(a.cut(rect(25, 5, 20, 10)), rect(25, 10, 5, 5));
        assert!(!a.overlaps(rect(30, 10, 5, 5)));
        assert_eq!(a.around(rect(0, 0, 0, 0)), a);
        assert_eq!(rect(-5, 90, 20, 20).kept_in(rect(0, 0, 100, 100)), rect(0, 80, 20, 20));
    }
}
