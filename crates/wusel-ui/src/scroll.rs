//! A window on something larger: following the focus, wheel, stick, and
//! fingers with momentum.

use crate::geom::Rect;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    /// What the upper left corner of the window shows now.
    pub at: (f32, f32),
    /// Where it is going.
    pub to: (f32, f32),
    /// Pixels per second after a flick.
    pub speed: (f32, f32),
}

/// How quickly the window follows and a flick dies away, per second.
const FOLLOW: f32 = 16.0;
const REST: f32 = 3.2;

fn ease(at: f32, to: f32, dt: f32) -> f32 {
    let next = at + (to - at) * (1.0 - (-dt * FOLLOW).exp());
    if (to - next).abs() < 0.5 { to } else { next }
}

impl Scroll {
    /// Stay inside: `view` the window, `size` the whole.
    pub fn limit(&mut self, view: Rect, size: (f32, f32)) {
        let most = ((size.0 - view.w).max(0.0), (size.1 - view.h).max(0.0));
        for p in [&mut self.at, &mut self.to] {
            *p = (p.0.clamp(0.0, most.0), p.1.clamp(0.0, most.1));
        }
    }

    /// By a finger: at once.
    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.at = (self.at.0 + dx, self.at.1 + dy);
        self.to = self.at;
        self.speed = (0.0, 0.0);
    }

    /// By wheel or stick: soon.
    pub fn push(&mut self, dx: f32, dy: f32) {
        self.to = (self.to.0 + dx, self.to.1 + dy);
        self.speed = (0.0, 0.0);
    }

    /// The lower end stays in sight while something comes there, unless somebody has moved away from it.
    /// `before`: how far down it was at the last time, nothing at the first. `most`: how far it is now.
    pub fn keep_end(&mut self, before: Option<f32>, most: f32) {
        match before {
            None => (self.at.1, self.to.1) = (most, most),
            Some(b) if self.to.1 >= b - 1.0 => self.to.1 = most,
            _ => {}
        }
    }

    /// Show `r`, a part of the whole, with `rim` around it if possible.
    pub fn show(&mut self, r: Rect, view: Rect, rim: f32) {
        let one = |to: f32, from: f32, len: f32, room: f32| {
            let rim = rim.min(((room - len) / 2.0).max(0.0));
            if len >= room { from } else { to.min(from - rim).max(from + len + rim - room) }
        };
        self.to = (one(self.to.0, r.x, r.w, view.w), one(self.to.1, r.y, r.h, view.h));
        self.speed = (0.0, 0.0);
    }

    /// Some time passes; false if everything rests. `calm`: jump instead.
    pub fn pass(&mut self, dt: f32, calm: bool, view: Rect, size: (f32, f32)) -> bool {
        let before = *self;
        if self.speed != (0.0, 0.0) {
            self.to = (self.to.0 + self.speed.0 * dt, self.to.1 + self.speed.1 * dt);
            self.at = self.to;
            let k = (-dt * REST).exp();
            self.speed = (self.speed.0 * k, self.speed.1 * k);
            if self.speed.0.hypot(self.speed.1) < 20.0 {
                self.speed = (0.0, 0.0);
            }
        }
        self.limit(view, size);
        self.at = if calm { self.to } else { (ease(self.at.0, self.to.0, dt), ease(self.at.1, self.to.1, dt)) };
        if self.speed != (0.0, 0.0) && self.at == before.at && dt > 0.0 {
            // at the end of the list
            self.speed = (0.0, 0.0);
        }
        *self != before || self.at != self.to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect::new(0.0, 0.0, 100.0, 300.0);
    const ALL: (f32, f32) = (100.0, 5000.0);

    #[test]
    fn what_was_said_last_stays_in_sight() {
        let mut s = Scroll::default();
        s.keep_end(None, 300.0);
        assert_eq!((s.at.1, s.to.1), (300.0, 300.0));
        s.keep_end(Some(300.0), 340.0);
        assert_eq!((s.at.1, s.to.1), (300.0, 340.0));
        // whoever reads further up is left there
        s.push(0.0, -100.0);
        s.keep_end(Some(340.0), 380.0);
        assert_eq!(s.to.1, 240.0);
    }

    #[test]
    fn it_follows_and_comes_to_rest() {
        let mut s = Scroll::default();
        s.show(Rect::new(0.0, 1000.0, 100.0, 50.0), VIEW, 60.0);
        let mut n = 0;
        while s.pass(0.016, false, VIEW, ALL) {
            n += 1;
            assert!(n < 100);
        }
        assert_eq!(s.at.1, 1000.0 + 50.0 + 60.0 - 300.0);
        s.show(Rect::new(0.0, 1000.0, 100.0, 50.0), VIEW, 60.0);
        assert!(!s.pass(0.016, false, VIEW, ALL));
    }

    #[test]
    fn a_flick_runs_out_and_stops_at_the_end() {
        let mut s = Scroll { speed: (0.0, 2000.0), ..Scroll::default() };
        while s.pass(0.016, false, VIEW, ALL) {}
        assert!((400.0..900.0).contains(&s.at.1), "{}", s.at.1);
        s.speed = (0.0, 1e6);
        while s.pass(0.016, false, VIEW, ALL) {}
        assert_eq!(s.at.1, 4700.0);
    }
}
