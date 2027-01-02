// SPDX-License-Identifier: GPL-3.0-or-later

//! Fingers on the glass. Each of them belongs to what it came down on, until it lifts; the land gets
//! those that came down beside everything.

use crate::arrange::{Laid, lay};
use crate::page::Page;
use crate::size::Glass;
use std::collections::HashMap;
use wusel_ui::geom::Rect;
use wusel_ui::node::Id;
use wusel_ui::scroll::Scroll;
use wusel_ui::text::Fonts;

/// Seconds until a button that is held repeats, and then between two times: first and at last.
const HOLD: f64 = 0.4;
const EVERY: [f64; 2] = [0.2, 0.04];
/// A finger that moves this far scrolls, in millimetres, and how far it may leave a button.
const MOVES: f32 = 2.0;
const SLACK: f32 = 2.5;

#[derive(Clone, Debug, PartialEq)]
pub enum Out<D> {
    Do(D),
    /// A place on the small map, 0 to 1 from its upper left corner.
    Map(f32, f32),
}

#[derive(Clone, Debug)]
enum On<D> {
    Button {
        deed: D,
        at: Rect,
        repeats: bool,
        scrolls: bool,
        /// When it does it next, and how often it has.
        next: f64,
        times: u32,
    },
    Map,
    Inside,
    /// A panel that does nothing there.
    Nothing,
}

#[derive(Clone, Debug)]
struct Finger<D> {
    id: u64,
    on: On<D>,
    from: (f32, f32),
    last: (f32, f32),
    /// When it moved last, and how quickly, for what goes on after it lifts.
    when: f64,
    speed: f32,
}

/// The interface between two pictures.
#[derive(Clone, Debug)]
pub struct Phone<D> {
    pub laid: Laid<D>,
    glass: Option<Glass>,
    fingers: Vec<Finger<D>>,
    scrolls: HashMap<Id, Scroll>,
    now: f64,
}

impl<D> Default for Phone<D> {
    fn default() -> Self {
        Phone { laid: Laid::default(), glass: None, fingers: Vec::new(), scrolls: HashMap::new(), now: 0.0 }
    }
}

impl<D: Clone + PartialEq> Phone<D> {
    /// What there is now.
    pub fn show(&mut self, page: &Page<D>, glass: Glass, fonts: &mut Fonts) {
        self.glass = Some(glass);
        let down: Vec<D> = self.fingers.iter().filter_map(|f| f.pressed()).cloned().collect();
        let name = page.window.as_ref().map(|w| w.name);
        let at = name.and_then(|n| self.scrolls.get(&n)).map_or(0.0, |s| s.at.1);
        self.laid = lay(page, glass, fonts, &down, at);
        // (it has become shorter)
        if let Some(i) = self.laid.inside {
            let most = (i.high - i.at.h).max(0.0);
            if at > most {
                let s = self.scrolls.entry(i.name).or_default();
                s.limit(i.at, (0.0, i.high));
                self.laid = lay(page, glass, fonts, &down, s.at.1);
            }
        }
    }

    fn mm(&self) -> f32 {
        self.glass.map_or(1.0, |g| g.mm)
    }

    /// A finger comes down. False: it is for the land.
    pub fn down(&mut self, id: u64, x: f32, y: f32, now: f64) -> bool {
        self.fingers.retain(|f| f.id != id);
        let spot = self.laid.spots.iter().rev().find(|s| s.at.contains(x, y));
        let on = if let Some(s) = spot {
            On::Button { deed: s.deed.clone(), at: s.at, repeats: s.repeats, scrolls: s.scrolls, next: now + HOLD, times: 0 }
        } else if self.laid.map.is_some_and(|m| m.contains(x, y)) {
            On::Map
        } else if self.laid.inside.is_some_and(|i| i.at.contains(x, y)) {
            On::Inside
        } else if self.laid.covers(x, y) {
            On::Nothing
        } else {
            return false;
        };
        if let Some(s) = self.laid.inside.filter(|i| i.at.contains(x, y)).and_then(|i| self.scrolls.get_mut(&i.name)) {
            s.speed = (0.0, 0.0);
        }
        self.fingers.push(Finger { id, on, from: (x, y), last: (x, y), when: now, speed: 0.0 });
        true
    }

    /// It is one that did not come down on the land.
    pub fn has(&self, id: u64) -> bool {
        self.fingers.iter().any(|f| f.id == id)
    }

    pub fn moved(&mut self, id: u64, x: f32, y: f32, now: f64) -> Vec<Out<D>> {
        let (mm, laid) = (self.mm(), &self.laid);
        let Some(f) = self.fingers.iter_mut().find(|f| f.id == id) else { return Vec::new() };
        let far = (x - f.from.0).hypot(y - f.from.1) > MOVES * mm;
        let dy = f.last.1 - y;
        let dt = (now - f.when).max(1e-3) as f32;
        (f.last, f.when) = ((x, y), now);
        if far && matches!(f.on, On::Button { scrolls: true, times: 0, .. }) {
            f.on = On::Inside;
        }
        match f.on {
            On::Inside => {
                if let Some(i) = laid.inside {
                    f.speed = f.speed * 0.6 + dy / dt * 0.4;
                    let s = self.scrolls.entry(i.name).or_default();
                    s.drag(0.0, dy);
                    s.limit(i.at, (0.0, i.high));
                }
                Vec::new()
            }
            On::Map => laid.on_map(x, y).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    pub fn up(&mut self, id: u64, x: f32, y: f32, now: f64) -> Vec<Out<D>> {
        let mm = self.mm();
        let Some(n) = self.fingers.iter().position(|f| f.id == id) else { return Vec::new() };
        let f = self.fingers.remove(n);
        match f.on {
            On::Button { deed, at, times: 0, .. } if at.grow(SLACK * mm).contains(x, y) => vec![Out::Do(deed)],
            On::Map => self.laid.on_map(x, y).into_iter().collect(),
            On::Inside if now - f.when < 0.1 => {
                if let Some(s) = self.laid.inside.and_then(|i| self.scrolls.get_mut(&i.name)) {
                    s.speed = (0.0, f.speed);
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// The system has taken all fingers away.
    pub fn let_go(&mut self) {
        self.fingers.clear();
    }

    /// Before every picture: what is held goes on, and what was pushed comes to rest.
    pub fn pass(&mut self, now: f64) -> Vec<Out<D>> {
        let dt = (now - self.now).clamp(0.0, 0.1) as f32;
        self.now = now;
        if let Some(i) = self.laid.inside
            && !self.fingers.iter().any(|f| matches!(f.on, On::Inside))
            && let Some(s) = self.scrolls.get_mut(&i.name)
        {
            s.pass(dt, false, i.at, (0.0, i.high));
        }
        let mut out = Vec::new();
        let (spots, fingers) = (&self.laid.spots, &mut self.fingers);
        for f in fingers {
            let On::Button { deed, repeats: true, next, times, .. } = &mut f.on else { continue };
            // (a picture that took long does not make up for it, and the button may be gone by now)
            if now >= *next && spots.iter().any(|s| s.repeats && s.deed == *deed) {
                out.push(Out::Do(deed.clone()));
                *times += 1;
                *next = now + (EVERY[0] * 0.85f64.powi(*times as i32)).max(EVERY[1]);
            }
        }
        out
    }

    /// Another window of this name begins at its top.
    pub fn from_top(&mut self, name: Id) {
        self.scrolls.remove(&name);
    }

    /// Something moves by itself.
    pub fn is_moving(&self) -> bool {
        !self.fingers.is_empty() || self.scrolls.values().any(|s| s.speed != (0.0, 0.0) || s.at != s.to)
    }
}

impl<D> Finger<D> {
    fn pressed(&self) -> Option<&D> {
        match &self.on {
            On::Button { deed, .. } => Some(deed),
            _ => None,
        }
    }
}

impl<D> Laid<D> {
    fn on_map(&self, x: f32, y: f32) -> Option<Out<D>> {
        let m = self.map?;
        Some(Out::Map(((x - m.x) / m.w).clamp(0.0, 1.0), ((y - m.y) / m.h).clamp(0.0, 1.0)))
    }
}
