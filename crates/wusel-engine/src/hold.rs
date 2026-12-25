//! The pointer while the map is dragged with the mouse: it stands still where the hand began,
//! no edge of the screen is in the way, and when the button is let go it is there again.
//!
//! What the matches hear of the mouse meanwhile are places as if it went on and on. The system's
//! pointer is kept in the middle of the window for that (Windows, X11), or locked, and only its
//! movement counts (Wayland, macOS). Where neither works, as on some remote desktops, it runs
//! free: it stops at the edge, and is where the hand has moved it to afterwards. Windows keeps it
//! within the window meanwhile: a quick hand would be on the next screen before it is put back, and
//! there it would be seen again. What is seen in its place is painted (`paint_pointer`).

use crate::{Running, hands, home, upscale};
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
}

/// Where the pointer may go, asked of Windows itself: a *hidden* one that is to stay in a window
/// (`CursorGrabMode::Confined`) is kept by winit on the one pixel in the middle of it, and then no
/// hand moves anything.
#[cfg(windows)]
mod clip {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ClipCursor(within: *const [i32; 4]) -> i32;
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
}

#[derive(Default)]
pub struct Hold {
    held: Option<Held>,
    /// It does not stay where it is put.
    strays: bool,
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
    hands.zip(&r.layout().views).find_map(|(begun, [x, y, _, h])| {
        let (at, k) = (hands::drags(begun)?, f64::from(upscale::factor(*h)));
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
        } else if self.strays {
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
        self.held = Some(Held { way, from, told: now, seen: now, put: None });
        self.keep_in(sys);
    }

    /// The system says where the pointer is. What the matches are told.
    pub fn moved(&mut self, sys: &impl System, at: At) -> At {
        let Some(h) = &mut self.held else { return at };
        if h.way == Way::Locked {
            return h.told;
        }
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
            }
            self.puts || self.locked.get()
        }
        fn size(&self) -> At {
            (1000.0, 800.0)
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
