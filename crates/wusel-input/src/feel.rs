//! How controllers feel in a strategy game: round dead zones, a pointer
//! that gets faster and slows down near things to click, round menus, lists
//! that speed up. Times are seconds, places are pixels.

use crate::devices::Rumble;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    /// 0 inside.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let dx = (self.x - x).max(x - self.x - self.w).max(0.0);
        let dy = (self.y - y).max(y - self.y - self.h).max(0.0);
        dx.hypot(dy)
    }
}

/// A stick's push after its dead zone: 0 inside, then rising to 1 a little
/// before the rim. Round, so that slanted pushes keep their direction.
pub fn shape(x: f32, y: f32, dead: f32) -> (f32, f32) {
    const RIM: f32 = 0.95;
    let r = x.hypot(y);
    let dead = dead.clamp(0.0, 0.9);
    if r <= dead {
        return (0.0, 0.0);
    }
    let out = ((r - dead) / (RIM - dead)).min(1.0);
    (x / r * out, y / r * out)
}

/// Finds a stick's dead zone while nobody touches it.
#[derive(Clone, Copy, Debug, Default)]
pub struct RestTest {
    most: f32,
}

impl RestTest {
    pub fn sample(&mut self, x: f32, y: f32) {
        self.most = self.most.max(x.hypot(y));
    }

    /// `None` if the stick was moved or is worn out beyond help.
    pub fn dead_zone(&self) -> Option<f32> {
        (self.most < 0.45).then_some((self.most + 0.05).max(0.08))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerFeel {
    /// Heights of the view per second at full push.
    pub speed: f32,
    /// How much faster it gets while fully pushed (0.6: 60 %).
    pub gain: f32,
    /// Seconds until that is reached.
    pub ramp: f32,
    /// Speed on a target (1: no slowing down).
    pub on_target: f32,
    /// How far from a target it begins, in heights of the view.
    pub near: f32,
}

impl Default for PointerFeel {
    fn default() -> Self {
        PointerFeel { speed: 1.0, gain: 0.7, ramp: 0.6, on_target: 0.45, near: 0.02 }
    }
}

/// A player's pointer, kept inside their view.
#[derive(Clone, Debug, Default)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    area: Rect,
    /// 0 to 1: how long the stick has been fully pushed.
    run: f32,
}

impl Pointer {
    pub fn area(&self) -> Rect {
        self.area
    }

    /// The view changed: the pointer keeps its place in it.
    pub fn set_area(&mut self, area: Rect) {
        if area == self.area {
            return;
        }
        let old = self.area;
        let part = |v: f32, from: f32, size: f32| if size > 0.0 { (v - from) / size } else { 0.5 };
        let (px, py) = (part(self.x, old.x, old.w), part(self.y, old.y, old.h));
        self.area = area;
        self.place(area.x + px * area.w, area.y + py * area.h);
    }

    pub fn place(&mut self, x: f32, y: f32) {
        let a = self.area;
        self.x = x.clamp(a.x, a.x + (a.w - 1.0).max(0.0));
        self.y = y.clamp(a.y, a.y + (a.h - 1.0).max(0.0));
    }

    /// A mouse of its own moved.
    pub fn shove(&mut self, dx: f32, dy: f32) {
        self.place(self.x + dx, self.y + dy);
    }

    /// A stick pushes for `dt` seconds. `targets`: things to click nearby.
    /// Returns whether the pointer moved.
    pub fn push(&mut self, (dx, dy): (f32, f32), dt: f32, feel: &PointerFeel, targets: &[Rect]) -> bool {
        let r = dx.hypot(dy).min(1.0);
        if r <= 0.0 {
            self.run = 0.0;
            return false;
        }
        self.run = if r > 0.9 { (self.run + dt / feel.ramp.max(0.01)).min(1.0) } else { 0.0 };
        let h = self.area.h.max(1.0);
        // small pushes are for aiming
        let speed = feel.speed * h * r * r * (1.0 + feel.gain * self.run);
        let near = (feel.near * h).max(1.0);
        // whoever is in full flight wants to get past
        let slow = feel.on_target + (0.8 - feel.on_target).max(0.0) * self.run;
        let before = (self.x, self.y);
        // in small steps, or a fast pointer would jump over a target
        let steps = (speed * dt / (near * 0.5)).ceil().clamp(1.0, 64.0);
        for _ in 0..steps as u32 {
            let d = targets.iter().map(|t| t.distance(self.x, self.y)).fold(f32::MAX, f32::min);
            let k = slow + (1.0 - slow) * (d / near).min(1.0);
            let step = speed * k * dt / steps;
            self.place(self.x + dx / r * step, self.y + dy / r * step);
        }
        before != (self.x, self.y)
    }
}

/// A round menu: slice 0 is at the top, the others follow clockwise; with
/// two rings the outer one needs a full push.
#[derive(Clone, Debug)]
pub struct Radial {
    slices: usize,
    rings: usize,
    chosen: Option<(usize, usize)>,
    /// When the stick came back to the middle.
    left: Option<f64>,
}

impl Radial {
    /// Letting go of the stick and of the button that holds the menu open
    /// never happens at the same time: the choice stays this long.
    const REMEMBER: f64 = 0.25;

    pub fn new(slices: usize, rings: usize) -> Radial {
        Radial { slices: slices.max(1), rings: rings.clamp(1, 2), chosen: None, left: None }
    }

    /// Ring and slice.
    pub fn chosen(&self) -> Option<(usize, usize)> {
        self.chosen
    }

    /// The direction of the stick, or of a pointer from the middle (1: rim).
    pub fn point(&mut self, x: f32, y: f32, now: f64) -> Option<(usize, usize)> {
        let r = x.hypot(y);
        if r < if self.chosen.is_some() { 0.25 } else { 0.4 } {
            let left = *self.left.get_or_insert(now);
            if now - left >= Radial::REMEMBER {
                self.chosen = None;
            }
            return self.chosen;
        }
        self.left = None;
        let turn = x.atan2(-y).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        let at = turn * self.slices as f32;
        let mut slice = at.round() as usize % self.slices;
        let mut ring = if self.rings == 2 && r > 0.8 { 1 } else { 0 };
        if let Some((old_ring, old)) = self.chosen {
            // the edge between two slices belongs to the one chosen already
            let off = (at - old as f32).rem_euclid(self.slices as f32);
            if off.min(self.slices as f32 - off) < 0.62 {
                slice = old;
            }
            if self.rings == 2 && (0.7..0.9).contains(&r) {
                ring = old_ring;
            }
        }
        self.chosen = Some((ring, slice));
        self.chosen
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RepeatFeel {
    /// Seconds before the first repetition.
    pub delay: f32,
    /// Between the first ones, and at most.
    pub every: f32,
    pub fastest: f32,
}

impl Default for RepeatFeel {
    fn default() -> Self {
        RepeatFeel { delay: 0.4, every: 0.14, fastest: 0.045 }
    }
}

/// Repeats a held button, faster and faster in long lists.
#[derive(Clone, Copy, Debug)]
pub struct Repeater {
    next: f64,
    every: f32,
}

impl Repeater {
    pub fn start(now: f64, feel: &RepeatFeel) -> Repeater {
        Repeater { next: now + feel.delay as f64, every: feel.every }
    }

    /// Repetitions due by now.
    pub fn due(&mut self, now: f64, feel: &RepeatFeel) -> u32 {
        let mut n = 0;
        while now >= self.next {
            n += 1;
            self.next += self.every.max(0.01) as f64;
            self.every = (self.every * 0.92).max(feel.fastest);
            if n == 4 {
                // after a hitch: no burst of steps the player did not see
                self.next = now + self.every as f64;
                break;
            }
        }
        n
    }
}

/// The marked entry changed.
pub const TICK: Rumble = Rumble { strong: 0.0, weak: 0.25, seconds: 0.03 };
/// Something was done: a building placed, an order given.
pub const DONE: Rumble = Rumble { strong: 0.0, weak: 0.5, seconds: 0.08 };
/// That does not work here.
pub const REFUSED: Rumble = Rumble { strong: 0.5, weak: 0.0, seconds: 0.12 };
/// The player's own are under attack.
pub const ALARM: Rumble = Rumble { strong: 0.8, weak: 0.4, seconds: 0.4 };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_zone_is_round_and_the_rim_is_full() {
        assert_eq!(shape(0.1, 0.1, 0.15), (0.0, 0.0));
        let (x, y) = shape(0.12, 0.12, 0.15);
        assert!(x > 0.0 && (x - y).abs() < 1e-6);
        // the direction stays the same
        let (x, y) = shape(0.3, 0.6, 0.15);
        assert!((y / x - 2.0).abs() < 1e-4);
        let (x, _) = shape(-0.96, 0.0, 0.15);
        assert!((x + 1.0).abs() < 1e-6);
    }

    #[test]
    fn rest_test_suggests_a_dead_zone() {
        let mut t = RestTest::default();
        t.sample(0.02, -0.03);
        assert_eq!(t.dead_zone(), Some(0.086055514));
        t.sample(0.2, 0.0);
        assert_eq!(t.dead_zone(), Some(0.25));
        t.sample(0.9, 0.0);
        assert_eq!(t.dead_zone(), None);
    }

    fn pointer() -> Pointer {
        let mut p = Pointer::default();
        p.set_area(Rect::new(0.0, 0.0, 4000.0, 1000.0));
        p.place(100.0, 500.0);
        p
    }

    fn fly(p: &mut Pointer, push: f32, seconds: f32, targets: &[Rect]) -> f32 {
        let from = p.x;
        let n = (seconds * 60.0).round() as u32;
        for _ in 0..n {
            p.push((push, 0.0), 1.0 / 60.0, &PointerFeel::default(), targets);
        }
        p.x - from
    }

    #[test]
    fn pointer_accelerates_and_stays_inside() {
        let mut p = pointer();
        let first = fly(&mut p, 1.0, 0.3, &[]);
        let second = fly(&mut p, 1.0, 0.3, &[]);
        assert!(second > first * 1.2, "{first} {second}");
        // half a push is a quarter of the speed
        let half = fly(&mut pointer(), 0.5, 1.0, &[]);
        assert!((half - 250.0).abs() < 5.0, "{half}");
        fly(&mut p, 1.0, 10.0, &[]);
        assert_eq!(p.x, 3999.0);
    }

    #[test]
    fn the_speed_does_not_depend_on_the_frame_rate() {
        let go = |hz: f32| {
            let mut p = pointer();
            for _ in 0..hz as u32 {
                p.push((0.6, 0.0), 1.0 / hz, &PointerFeel::default(), &[Rect::new(200.0, 480.0, 40.0, 40.0)]);
            }
            p.x
        };
        assert!((go(30.0) - go(240.0)).abs() < 4.0, "{} {}", go(30.0), go(240.0));
    }

    #[test]
    fn pointer_slows_down_on_targets() {
        let button = [Rect::new(90.0, 480.0, 400.0, 40.0)];
        let on = fly(&mut pointer(), 0.5, 0.5, &button);
        let off = fly(&mut pointer(), 0.5, 0.5, &[]);
        assert!((on / off - 0.45).abs() < 0.02, "{on} {off}");
        // a small target is not jumped over, even in one long frame
        let mut p = pointer();
        let feel = PointerFeel { on_target: 0.1, ..Default::default() };
        p.push((0.85, 0.0), 0.1, &feel, &[Rect::new(130.0, 490.0, 10.0, 20.0)]);
        let mut free = pointer();
        free.push((0.85, 0.0), 0.1, &feel, &[]);
        assert!(p.x < free.x - 10.0, "{} {}", p.x, free.x);
    }

    #[test]
    fn a_new_view_keeps_the_place() {
        let mut p = pointer();
        p.place(2000.0, 250.0);
        p.set_area(Rect::new(100.0, 100.0, 200.0, 100.0));
        assert_eq!((p.x, p.y), (200.0, 125.0));
    }

    #[test]
    fn radial_picks_and_remembers() {
        let mut r = Radial::new(8, 1);
        assert_eq!(r.point(0.1, 0.1, 0.0), None);
        assert_eq!(r.point(0.0, -1.0, 0.1), Some((0, 0)));
        assert_eq!(r.point(1.0, 0.0, 0.2), Some((0, 2)));
        assert_eq!(r.point(0.0, 1.0, 0.3), Some((0, 4)));
        assert_eq!(r.point(-0.7, -0.7, 0.4), Some((0, 7)));
        // just over the edge to slice 0: still 7; further: 0
        let at = |slices: f32| {
            let a = slices / 8.0 * std::f32::consts::TAU;
            (a.sin(), -a.cos())
        };
        let (x, y) = at(7.55);
        assert_eq!(r.point(x, y, 0.5), Some((0, 7)));
        let (x, y) = at(7.7);
        assert_eq!(r.point(x, y, 0.6), Some((0, 0)));
        // let go: kept for a moment, then nothing
        assert_eq!(r.point(0.0, 0.0, 0.7), Some((0, 0)));
        assert_eq!(r.point(0.0, 0.0, 0.8), Some((0, 0)));
        assert_eq!(r.point(0.0, 0.0, 1.0), None);
    }

    #[test]
    fn radial_rings() {
        let mut r = Radial::new(6, 2);
        assert_eq!(r.point(0.0, -0.6, 0.0), Some((0, 0)));
        assert_eq!(r.point(0.0, -0.85, 0.0), Some((0, 0)));
        assert_eq!(r.point(0.0, -1.0, 0.0), Some((1, 0)));
        assert_eq!(r.point(0.0, -0.75, 0.0), Some((1, 0)));
        assert_eq!(r.point(0.0, -0.6, 0.0), Some((0, 0)));
    }

    #[test]
    fn lists_speed_up() {
        let feel = RepeatFeel::default();
        let mut r = Repeater::start(0.0, &feel);
        let mut per_second = [0; 4];
        for i in 0..240 {
            let now = i as f64 / 60.0;
            per_second[now as usize] += r.due(now, &feel);
        }
        assert!(per_second[0] >= 4 && per_second[0] <= 7, "{per_second:?}");
        assert!(per_second[3] >= 20 && per_second[3] <= 23, "{per_second:?}");
        // after a hitch of five seconds
        assert!(r.due(9.0, &feel) <= 4);
        assert_eq!(r.due(9.0, &feel), 0);
    }
}
