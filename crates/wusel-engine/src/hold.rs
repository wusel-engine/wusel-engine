//! The pointer while the map is dragged with the mouse: it stands still where the hand began,
//! no edge of the screen is in the way, and when the button is let go it is there again.
//!
//! What the matches hear of the mouse meanwhile are places as if it went on and on. The system's
//! pointer is kept in the middle of the window for that (Windows, X11), or locked, and only its
//! movement counts (Wayland, macOS). Where neither works, as on some remote desktops, it runs
//! free: it is where the hand has moved it to afterwards, and at the edge of the window the land
//! goes on by itself for as long as the hand pushes there. Windows keeps it within the window
//! meanwhile: a quick hand would be on the next screen before it is put back, and there it would
//! be seen again. What is seen in its place is painted (`paint_pointer`).

use crate::{Running, hands, home};
use std::time::Instant;
use winit::dpi::PhysicalPosition;
use winit::window::{CursorGrabMode, Window};

/// Pixels of the window.
pub type At = (f64, f64);

/// The system's pointer.
pub trait System {
    fn lock(&self, on: bool) -> bool;
    /// Keep it within the window, where the system has to be asked for that.
    fn confine(&self, on: bool);
    fn put(&self, at: At) -> bool;
    fn size(&self) -> At;
    /// Where it is at this very moment, if the system says that: what is heard of it may be old.
    fn at(&self) -> Option<At>;
}

impl System for Window {
    fn lock(&self, on: bool) -> bool {
        self.set_cursor_grab(if on { CursorGrabMode::Locked } else { CursorGrabMode::None }).is_ok()
    }

    fn confine(&self, on: bool) {
        // (elsewhere the window has the hidden pointer as long as a button is down)
        #[cfg(windows)]
        {
            let window = self.inner_position().ok().filter(|_| on).map(|p| (p, self.inner_size()));
            clip::to(window.map(|(p, s)| [p.x, p.y, p.x.saturating_add_unsigned(s.width), p.y.saturating_add_unsigned(s.height)]));
        }
        #[cfg(not(windows))]
        let _ = on;
    }

    fn put(&self, at: At) -> bool {
        self.set_cursor_position(PhysicalPosition::new(at.0, at.1)).is_ok()
    }

    fn size(&self) -> At {
        let s = self.inner_size();
        (s.width.into(), s.height.into())
    }

    fn at(&self) -> Option<At> {
        #[cfg(windows)]
        {
            let (p, (x, y)) = (self.inner_position().ok()?, clip::pointer()?);
            Some((f64::from(x) - f64::from(p.x), f64::from(y) - f64::from(p.y)))
        }
        #[cfg(not(windows))]
        None
    }
}

/// Where the pointer may go, asked of Windows itself: a *hidden* one that is to stay in a window
/// (`CursorGrabMode::Confined`) is kept by winit on the one pixel in the middle of it, and then no
/// hand moves anything.
#[cfg(windows)]
mod clip {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ClipCursor(within: *const [i32; 4]) -> i32;
        fn GetCursorPos(at: *mut [i32; 2]) -> i32;
    }

    /// Where the pointer is now, in pixels of the screens.
    pub fn pointer() -> Option<(i32, i32)> {
        let mut at = [0; 2];
        // SAFETY: a POINT is these two numbers, and Windows only writes them during the call.
        (unsafe { GetCursorPos(&mut at) } != 0).then_some((at[0], at[1]))
    }

    /// Left, top, right and below, in pixels of the screens; `None`: everywhere.
    pub fn to(within: Option<[i32; 4]>) {
        let within = within.filter(|[left, top, right, below]| left < right && top < below);
        // SAFETY: a RECT is these four numbers, and Windows only reads them during the call.
        if unsafe { ClipCursor(within.as_ref().map_or(std::ptr::null(), std::ptr::from_ref)) } == 0 {
            log::info!("the pointer cannot be kept in the window: {}", std::io::Error::last_os_error());
        }
    }
}

/// After so many movements it is clear that the pointer did not go where it was put.
const LATE: u32 = 60;

/// So many places were heard without any movement of a mouse: what moves the pointer only says where
/// it is to be (a remote desktop, a tablet, a virtual machine), and does not mind where it was put.
const PLACES: u32 = 8;

/// No hand moves a mouse so far at once: this is a place, too, though Windows calls it a movement.
const PLACE: f64 = 3000.0;

/// How fast the land goes on at the edge, in heights of the window a second.
const PUSH: f64 = 1.2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Locked,
    Put,
    Free,
}

struct Held {
    way: Way,
    from: At,
    /// Where the matches think the mouse is.
    told: At,
    /// Where the system last said it is.
    seen: At,
    /// Where it was put, until it is seen there; movements heard since.
    put: Option<(At, u32)>,
    /// Where it was before it was put away from there, and how often it was back there at once.
    left: Option<At>,
    back: u32,
}

#[derive(Default)]
pub struct Hold {
    held: Option<Held>,
    /// It does not stay where it is put.
    strays: bool,
    /// Places heard since a mouse last said how far it moved.
    places: u32,
    /// The land was last pushed on then.
    pushed: Option<Instant>,
}

/// Where a hand began to drag a map with the mouse, if it does.
fn begun(r: &Running) -> Option<At> {
    let wide = |at: Option<(f32, f32)>| at.map(|(x, y)| (f64::from(x), f64::from(y)));
    if home::over::is_open(r) {
        return wide(home::over::pages(r).and_then(|h| h.holds_pointer()));
    }
    if let Some(t) = &r.table {
        return wide(t.holds_pointer());
    }
    if r.scene.is_none() {
        return wide(r.home.as_ref().and_then(|h| h.holds_pointer()));
    }
    if let Some(at) = r.beside.as_ref().and_then(|b| b.play.holds_pointer()) {
        return wide(Some(at));
    }
    let hands = std::iter::once(&r.begun).chain(r.views.iter().map(|v| &v.input.begun));
    hands.zip(&r.layout().views).find_map(|(begun, [x, y, w, h])| {
        let (at, k) = (hands::drags(begun)?, f64::from(crate::panel_size::scale_of((*w, *h))));
        Some((f64::from(*x) + at.0 * k, f64::from(*y) + at.1 * k))
    })
}

/// Holds the pointer while a hand drags a map. Where it is now, if it was let go.
pub(crate) fn look(r: &mut Running) -> Option<At> {
    match (begun(r), r.hold.from()) {
        (Some(from), None) => {
            // (hidden first: where X11 is only imitated, only then it can be put somewhere)
            r.pointer_hidden = true;
            r.window.set_cursor_visible(false);
            r.hold.begin(&*r.window, from, r.mouse);
            None
        }
        (None, Some(_)) => r.hold.end(&*r.window),
        _ => None,
    }
}

/// Where the matches have to be told again that the pointer is, because the land goes on at the edge.
pub(crate) fn push(r: &mut Running) -> Option<At> {
    let now = Instant::now();
    let since = r.hold.pushed.replace(now).map_or(0.0, |t| (now - t).as_secs_f64());
    r.hold.push(&*r.window, since.min(0.1))
}

/// A match wants the pointer somewhere.
pub(crate) fn put(r: &mut Running, at: At) {
    _ = look(r);
    if !r.hold.place(at) {
        r.window.put(at);
    }
}

fn apart(a: At, b: At) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Hold {
    /// Where the hand began.
    pub fn from(&self) -> Option<At> {
        self.held.as_ref().map(|h| h.from)
    }

    /// `now`: where the mouse is.
    pub fn begin(&mut self, sys: &impl System, from: At, now: At) {
        // (a Mac waits a moment after its pointer was put somewhere)
        let locks = cfg!(target_os = "macos") && sys.lock(true);
        let way = if locks {
            Way::Locked
        } else if self.strays && (sys.at().is_none() || self.places >= PLACES) {
            Way::Free
        } else if sys.put(now) {
            Way::Put
        } else if sys.lock(true) {
            Way::Locked
        } else {
            Way::Free
        };
        if way != Way::Locked {
            sys.confine(true);
        }
        self.held = Some(Held { way, from, told: now, seen: now, put: None, left: None, back: 0 });
        match sys.at() {
            Some(at) => self.look(sys, at),
            None => self.keep_in(sys),
        }
    }

    /// The system says where the pointer is. What the matches are told.
    pub fn moved(&mut self, sys: &impl System, at: At) -> At {
        self.places = self.places.saturating_add(1);
        let Some(h) = &mut self.held else { return at };
        if h.way == Way::Locked {
            return h.told;
        }
        if let Some(now) = sys.at() {
            self.look(sys, now);
            return self.held.as_ref().map_or(at, |h| h.told);
        }
        let Some(h) = &mut self.held else { return at };
        let mut before = h.seen;
        if let Some((put, heard)) = &mut h.put {
            // (some movements may have been on their way before it was put there)
            if apart(at, *put) < apart(at, h.seen) {
                before = *put;
                h.put = None;
            } else {
                *heard += 1;
                if *heard > LATE {
                    log::info!("the pointer does not stay where it is put");
                    (h.way, h.put, self.strays) = (Way::Free, None, true);
                }
            }
        }
        h.told = (h.told.0 + at.0 - before.0, h.told.1 + at.1 - before.1);
        h.seen = at;
        let told = h.told;
        self.keep_in(sys);
        told
    }

    /// The pointer is there at this moment. Nothing is on its way then, so every step from where it
    /// was last seen (or put) is the hand's, however quick it is and however seldom one looks.
    fn look(&mut self, sys: &impl System, now: At) {
        let mouse = self.places < PLACES;
        let Some(h) = &mut self.held else { return };
        let mut before = h.seen;
        match h.left {
            // where it was before it was put into the middle: the hand says places, no movements
            Some(left) if !mouse && apart(now, left) * 4.0 < apart(now, h.seen) => {
                before = left;
                h.back += 1;
                if h.back >= 3 {
                    log::info!("the pointer does not stay where it is put");
                    (h.way, h.left, self.strays) = (Way::Free, None, true);
                }
            }
            _ => {}
        }
        h.told = (h.told.0 + now.0 - before.0, h.told.1 + now.1 - before.1);
        h.seen = now;
        let (w, height) = sys.size();
        let middle = ((w / 2.0).floor(), (height / 2.0).floor());
        if h.way != Way::Put || apart(now, middle) <= w.min(height) / 4.0 {
            return;
        }
        if sys.put(middle) {
            h.left = Some(now);
            h.seen = sys.at().unwrap_or(middle);
        } else {
            h.way = Way::Free;
        }
    }

    /// A pointer that runs free is held up by the edge of the window: as long as a hand pushes there,
    /// the land goes on in that direction. Where the pointer is, if that has to be told again.
    pub fn push(&mut self, sys: &impl System, seconds: f64) -> Option<At> {
        let h = self.held.as_mut().filter(|h| h.way == Way::Free)?;
        let (w, height) = sys.size();
        // (not where a hand only begins at the edge)
        let side = |at: f64, from: f64, size: f64| match at {
            _ if at <= 1.0 && from - at > 8.0 => -1.0,
            _ if at >= size - 2.0 && at - from > 8.0 => 1.0,
            _ => 0.0,
        };
        let (x, y) = (side(h.seen.0, h.from.0, w), side(h.seen.1, h.from.1, height));
        if (x, y) == (0.0, 0.0) {
            return None;
        }
        let step = height * PUSH * seconds;
        h.told = (h.told.0 + x * step, h.told.1 + y * step);
        Some(h.seen)
    }

    /// Far from the middle of the window it is put back there.
    fn keep_in(&mut self, sys: &impl System) {
        let Some(h) = self.held.as_mut().filter(|h| h.way == Way::Put && h.put.is_none()) else { return };
        let (w, height) = sys.size();
        let middle = ((w / 2.0).floor(), (height / 2.0).floor());
        if apart(h.seen, middle) <= w.min(height) / 4.0 {
            return;
        }
        match sys.put(middle) {
            true => h.put = Some((middle, 0)),
            false => h.way = Way::Free,
        }
    }

    /// The mouse itself has moved. What the matches are told, if its pointer is locked.
    pub fn motion(&mut self, by: At) -> Option<At> {
        self.places = if by.0.abs() + by.1.abs() < PLACE { 0 } else { PLACES };
        let h = self.held.as_mut().filter(|h| h.way == Way::Locked)?;
        h.told = (h.told.0 + by.0, h.told.1 + by.1);
        Some(h.told)
    }

    /// A match puts the pointer somewhere: for it, it is there from now on. `false`: nothing is
    /// held, the system's own has to go there.
    pub fn place(&mut self, at: At) -> bool {
        self.held.as_mut().map(|h| h.told = at).is_some()
    }

    /// Lets go. Where the pointer is now.
    pub fn end(&mut self, sys: &impl System) -> Option<At> {
        let h = self.held.take()?;
        if h.way != Way::Locked {
            sys.confine(false);
        }
        let back = h.way != Way::Free && sys.put(h.from);
        if h.way == Way::Locked {
            sys.lock(false);
        }
        // (a locked one has not moved from where it was, near the beginning)
        Some(if back || h.way == Way::Locked { h.from } else { h.seen })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A window of 1000 by 800 pixels.
    #[derive(Default)]
    struct Fake {
        puts: bool,
        locks: bool,
        locked: Cell<bool>,
        confined: Cell<bool>,
        put: RefCell<Vec<At>>,
        /// Where the pointer is, for a system that says so.
        real: Cell<Option<At>>,
    }

    impl Fake {
        /// A mouse moves, as Windows tells it: the pointer stops at the edge.
        fn pull(&self, hold: &mut Hold, (x, y): At) -> At {
            let at = self.real.get().unwrap();
            self.real.set(Some(((at.0 + x).clamp(0.0, 999.0), (at.1 + y).clamp(0.0, 799.0))));
            hold.motion((x, y));
            hold.moved(self, at)
        }

        /// Somebody far away says where the pointer is to be, in parts of the whole screen.
        fn say(&self, hold: &mut Hold, at: At) -> At {
            self.real.set(Some(at));
            hold.motion((at.0 / 1000.0 * 65535.0, at.1 / 800.0 * 65535.0));
            hold.moved(self, at)
        }
    }

    impl System for Fake {
        fn lock(&self, on: bool) -> bool {
            if self.locks {
                self.locked.set(on);
            }
            self.locks
        }
        fn confine(&self, on: bool) {
            self.confined.set(on);
        }
        fn put(&self, at: At) -> bool {
            if self.puts || self.locked.get() {
                self.put.borrow_mut().push(at);
                self.real.set(self.real.get().map(|_| at));
            }
            self.puts || self.locked.get()
        }
        fn size(&self) -> At {
            (1000.0, 800.0)
        }
        fn at(&self) -> Option<At> {
            self.real.get()
        }
    }

    #[test]
    fn it_goes_on_past_the_edge_and_comes_back() {
        let sys = Fake { puts: true, ..Fake::default() };
        let mut hold = Hold::default();
        hold.begin(&sys, (900.0, 100.0), (905.0, 100.0));
        assert_eq!(sys.put.borrow().last(), Some(&(500.0, 400.0)), "into the middle, away from the edge");
        assert!(sys.confined.get(), "it cannot get to another screen");
        // one was on its way already, then it is seen in the middle
        assert_eq!(hold.moved(&sys, (910.0, 100.0)), (910.0, 100.0));
        assert_eq!(hold.moved(&sys, (520.0, 400.0)), (930.0, 100.0));
        let mut told = (930.0, 100.0);
        let mut at = (520.0, 400.0);
        for _ in 0..100 {
            at = (at.0 + 30.0, at.1);
            told = (told.0 + 30.0, told.1);
            assert_eq!(hold.moved(&sys, at), told);
            at = *sys.put.borrow().last().filter(|_| hold.held.as_ref().unwrap().put.is_some()).unwrap_or(&at);
        }
        assert_eq!(hold.end(&sys), Some((900.0, 100.0)));
        assert_eq!(sys.put.borrow().last(), Some(&(900.0, 100.0)));
        assert!(!sys.confined.get());
        assert_eq!(hold.moved(&sys, (7.0, 8.0)), (7.0, 8.0), "nothing is held any more");
    }

    #[test]
    fn a_match_may_say_where_it_is() {
        let sys = Fake { puts: true, ..Fake::default() };
        let mut hold = Hold::default();
        assert!(!hold.place((1.0, 1.0)));
        hold.begin(&sys, (500.0, 400.0), (500.0, 400.0));
        assert_eq!(hold.moved(&sys, (510.0, 395.0)), (510.0, 395.0));
        assert!(hold.place((500.0, 400.0)));
        assert_eq!(hold.moved(&sys, (512.0, 395.0)), (502.0, 400.0));
    }

    #[test]
    fn locked_only_its_movement_counts() {
        let sys = Fake { locks: true, ..Fake::default() };
        let mut hold = Hold::default();
        assert_eq!(hold.motion((1.0, 1.0)), None);
        hold.begin(&sys, (10.0, 20.0), (10.0, 20.0));
        assert!(sys.locked.get() && !sys.confined.get());
        assert_eq!(hold.motion((-50.0, 5.0)), Some((-40.0, 25.0)));
        assert_eq!(hold.moved(&sys, (10.0, 20.0)), (-40.0, 25.0));
        assert_eq!(hold.end(&sys), Some((10.0, 20.0)));
        assert!(!sys.locked.get());
    }

    #[test]
    fn where_it_strays_it_runs_free() {
        let sys = Fake { puts: true, ..Fake::default() };
        let mut hold = Hold::default();
        hold.begin(&sys, (900.0, 700.0), (900.0, 700.0));
        // it was put into the middle, but goes on from where it was
        for n in 1..=200 {
            let at = (900.0 - f64::from(n) * 0.5, 700.0);
            assert_eq!(hold.moved(&sys, at), at);
        }
        assert_eq!(hold.end(&sys), Some((800.0, 700.0)), "it is where the hand is");
        let tries = sys.put.borrow().len();
        hold.begin(&sys, (900.0, 700.0), (900.0, 700.0));
        assert_eq!(sys.put.borrow().len(), tries, "not tried again");
    }

    /// Few pictures a second and a quick hand: every step is longer than the way from the middle to
    /// where the pointer is put back from, and what is heard of it is old.
    #[test]
    fn a_quick_hand_is_never_held_up() {
        let sys = Fake { puts: true, real: Cell::new(Some((700.0, 500.0))), ..Fake::default() };
        let mut hold = Hold::default();
        sys.pull(&mut hold, (5.0, 0.0));
        hold.begin(&sys, (700.0, 500.0), (705.0, 500.0));
        let mut told = (705.0, 500.0);
        for n in 0..300 {
            let by = if n < 200 { (-390.0, 120.0) } else { (3.0, -350.0) };
            told = (told.0 + by.0, told.1 + by.1);
            assert_eq!(sys.pull(&mut hold, by), told, "after {n} steps");
            assert_eq!(hold.push(&sys, 0.1), None);
        }
        assert_eq!(hold.end(&sys), Some((700.0, 500.0)));
        assert_eq!(sys.real.get(), Some((700.0, 500.0)));
    }

    /// A remote desktop: the pointer is where the hand's own screen has it, wherever it was put.
    /// Nothing jumps, and at the edge the land goes on.
    #[test]
    fn places_from_far_away_push_the_land_on() {
        let sys = Fake { puts: true, real: Cell::new(Some((900.0, 400.0))), ..Fake::default() };
        let mut hold = Hold::default();
        for n in 0..10 {
            sys.say(&mut hold, (900.0 - f64::from(n), 400.0));
        }
        hold.begin(&sys, (891.0, 400.0), (891.0, 400.0));
        for n in 1..=109 {
            let at = (891.0 + f64::from(n), 400.0);
            let at = (at.0.min(999.0), at.1);
            assert_eq!(sys.say(&mut hold, at), at);
        }
        assert_eq!(hold.push(&sys, 0.5), Some((999.0, 400.0)));
        assert_eq!(hold.moved(&sys, (999.0, 400.0)), (999.0 + 480.0, 400.0));
        // back from the edge it follows the hand again
        assert_eq!(sys.say(&mut hold, (989.0, 400.0)), (989.0 + 480.0, 400.0));
        assert_eq!(hold.push(&sys, 0.5), None);
        assert_eq!(hold.end(&sys), Some((989.0, 400.0)), "it is where the hand is");
        // the next time it is not put anywhere at first, with a mouse of its own it is again
        let tries = sys.put.borrow().len();
        hold.begin(&sys, (989.0, 400.0), (989.0, 400.0));
        assert_eq!(sys.put.borrow().len(), tries);
        hold.end(&sys);
        sys.pull(&mut hold, (-1.0, 0.0));
        hold.begin(&sys, (988.0, 400.0), (988.0, 400.0));
        assert!(sys.put.borrow().len() > tries);
    }

    #[test]
    fn without_any_way_it_runs_free() {
        let sys = Fake::default();
        let mut hold = Hold::default();
        hold.begin(&sys, (900.0, 700.0), (900.0, 700.0));
        assert_eq!(hold.moved(&sys, (950.0, 790.0)), (950.0, 790.0));
        assert!(sys.confined.get(), "free, but not out of the window");
        assert_eq!(hold.end(&sys), Some((950.0, 790.0)));
        assert!(!sys.confined.get());
    }
}
