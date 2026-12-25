//! Fifty at once (the option `fifty_at_once`): where carriers become diggers, builders, special
//! people or soldiers, a third pair of arrows stands left of those for five. An arrow that is held
//! goes on by itself, faster and faster.

use super::plate::Look;
use super::{Extra, Held, Local, UiEvent, Ui};
use std::time::{Duration, Instant};
use wusel_game::ids::settler;

const MANY: i32 = 50;
/// The game's arrow for one, three times, seven lines apart, and where the first one stands.
const UP: Look = Look::Thrice(122, 120, -3.0);
const DOWN: Look = Look::Thrice(121, 119, -9.0);
/// The pages, and where these arrows stand on them.
const PAGES: [(usize, u16); 3] = [(30, 55), (32, 55), (SOLDIERS, 38)];
/// The bar for soldiers is so narrow that its own arrows move together: how much they count, and
/// where they stand without and with these.
const SOLDIERS: usize = 48;
const CLOSER: [(i32, u16, u16); 3] = [(0, 12, 10), (5, 53, 66), (1, 92, 94)];

/// An arrow that is held.
pub(super) struct Hold {
    next: Instant,
    pause: Duration,
    /// It has counted by itself.
    went: bool,
    /// One of ours: its page and how much it counts.
    many: Option<(usize, i32)>,
}

impl Hold {
    fn new(many: Option<(usize, i32)>) -> Self {
        Self { next: Instant::now() + Duration::from_millis(400), pause: Duration::from_millis(200), went: false, many }
    }

    /// Whether it counts again now.
    fn due(&mut self, now: Instant) -> bool {
        if now < self.next {
            return false;
        }
        let fastest = Duration::from_millis(if self.many.is_some() { 120 } else { 35 });
        (self.next, self.went) = (now + self.pause, true);
        self.pause = self.pause.mul_f32(0.88).max(fastest);
        true
    }
}

pub(super) fn on() -> bool {
    crate::options::on("fifty_at_once")
}

impl Ui {
    /// The arrows for fifty on the pages that are open.
    pub(super) fn add_fifty(&mut self) {
        let on = on();
        self.move_closer(on);
        for (c, x) in PAGES {
            let Some(page) = self.container(c).filter(|_| on && self.is_open(c)) else { continue };
            let (x, y) = (page.x + x, page.y);
            // (they can be pressed when those for five can)
            let five = |k: &wusel_formats::guidat::Control| match Self::step_of(self.tname(k.tooltip)) {
                Some((by @ (5 | -5), None)) => Some((by.signum() * MANY, k.y, self.ctl_ref(c, k.id).is_some_and(|s| s.disabled))),
                _ => None,
            };
            let all: Vec<(i32, u16, bool)> = page.controls.iter().filter_map(five).collect();
            for (by, down, off) in all {
                let (look, tip) = if by > 0 { (UP, tr!("ui-fifty-more")) } else { (DOWN, tr!("ui-fifty-less")) };
                let rect = [f32::from(x), f32::from(y + down), 26.0, 28.0];
                self.extras.push(Extra { look, off, tip: Some(tip), ..Extra::local(rect, "", Local::Many { page: c, by }) });
            }
        }
    }

    fn move_closer(&mut self, on: bool) {
        let Some(page) = self.dat.containers.get_mut(SOLDIERS).and_then(Option::as_mut) else { return };
        for k in &mut page.controls {
            let name = self.tooltip_names.get(usize::from(k.tooltip)).map_or("", |n| super::tables::plain(n));
            let Some((by, all)) = Self::step_of(name) else { continue };
            let by = if all.is_some() { 0 } else { by.abs() };
            if let Some(&(_, apart, closer)) = CLOSER.iter().find(|p| p.0 == by && (k.x == p.1 || k.x == p.2)) {
                k.x = if on { closer } else { apart };
            }
        }
    }

    /// Fifty more or fewer, but no more than there are carriers for, and no fewer than there are.
    pub(super) fn many(&mut self, page: usize, by: i32) -> Option<UiEvent> {
        let trade = match page {
            SOLDIERS => None,
            30 => Some(self.sel.spec),
            _ => [None, Some(settler::DIGGER), Some(settler::BUILDER)][usize::from(self.sel.basic.min(2))],
        };
        let snap = &self.snap;
        let wanted: i32 = snap.want.values().map(|&n| i32::from(n).max(0)).sum();
        let ordered: i32 = snap.recruit.iter().filter(|&&n| n < 100).map(|&n| i32::from(n)).sum();
        let by = match trade {
            Some(_) if by > 0 => by.min(snap.free as i32 - wanted).max(0),
            Some(t) => {
                let there = snap.people.get(&t).copied().unwrap_or(0) as i32 + i32::from(snap.want.get(&t).copied().unwrap_or(0));
                by.max(-there).min(0)
            }
            None if page == SOLDIERS && by > 0 => by.min(snap.spare as i32 - ordered).max(0),
            None => by,
        };
        if by == 0 {
            return Some(UiEvent::Clicked);
        }
        if page == SOLDIERS { self.recruit_step(by, None) } else { self.settlers_step(page, by, None) }
    }

    /// An arrow was pressed: if it stays so, it goes on by itself.
    pub(super) fn hold(&mut self, many: Option<(usize, i32)>) {
        self.hold = on().then(|| Hold::new(many));
    }

    /// It was let go. `true`: it has counted often enough.
    pub(super) fn let_go(&mut self) -> bool {
        self.hold.take().is_some_and(|h| h.went)
    }

    pub(super) fn go_on(&mut self) {
        let (x, y) = self.pointer;
        let button = match self.held {
            Some(Held::Extra([l, t, w, h])) if x >= l && y >= t && x < l + w && y < t + h => None,
            Some(Held::Button(c, id)) => match self.control_at(x, y).filter(|(at, k)| (*at, k.id) == (c, id)) {
                Some(there) => Some(there),
                None => return,
            },
            Some(Held::Extra(_)) => return,
            _ => return self.hold = None,
        };
        let Some(hold) = self.hold.as_mut() else { return };
        let many = hold.many;
        if hold.due(Instant::now()) {
            match (button, many) {
                (Some((c, k)), _) => drop(self.action(c, &k)),
                (None, Some((page, by))) => drop(self.many(page, by)),
                (None, None) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_goes_faster_and_faster() {
        let start = Instant::now();
        let mut hold = Hold::new(None);
        let count = |hold: &mut Hold, from: u64, to: u64| (from..to).filter(|&ms| hold.due(start + Duration::from_millis(ms))).count();
        // A click is one click.
        assert_eq!(count(&mut hold, 0, 380), 0);
        assert!(!hold.went);
        let (first, second, third) = (count(&mut hold, 380, 1400), count(&mut hold, 1400, 2400), count(&mut hold, 2400, 3400));
        assert!(hold.went && first >= 5 && second > first && third > second && third <= 30, "{first} {second} {third}");
    }
}
