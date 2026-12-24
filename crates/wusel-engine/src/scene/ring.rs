//! The ring of orders for a finger or a controller, and the ways of the selected units on the
//! ground. What both are is in `wusel_input::ring`; Settlers III has the same ones.

use std::time::Instant;

use wusel_game::entity::Id;
use wusel_game::grid::Pos;
use wusel_game::vehicle::Order as Drive;
use wusel_input::feel::Rect;
use wusel_input::ring::{self, Going, Order, Ring, Route};

use super::hand::Mods;
use super::{Scene, to_screen};
use crate::gpu::Gpu;
use crate::landscape;
use crate::mil_view::{SelKind, sel_kind};
use crate::minimap;
use crate::options;
use crate::text::{Align, TextRenderer};

/// The ring, open or about to be.
pub struct Open {
    ring: Ring,
    since: Instant,
    /// A controller's button holds it. It is only shown after a moment.
    pad: bool,
}

impl Open {
    fn is_shown(&self) -> bool {
        !self.pad || self.seconds() >= ring::HOLD
    }

    fn seconds(&self) -> f64 {
        self.since.elapsed().as_secs_f64()
    }
}

/// The pictures of the ring's buttons.
pub type Buttons = std::collections::HashMap<(Order, u32, bool), crate::sprite::SpriteRef>;

/// The place of "as in Settlers III" among the choices of the option.
const KEYS_OF_THREE: i32 = 1;

/// What Ctrl and Alt mean for an order, as the option says: in Settlers III Alt is the patrol and
/// Ctrl the march.
pub fn meaning(held: Mods) -> Mods {
    match options::value("order_keys") == KEYS_OF_THREE {
        true => Mods { ctrl: held.alt, alt: held.ctrl, ..held },
        false => held,
    }
}

impl Scene {
    /// The orders the selected ones can get besides the plain one.
    fn ring_orders(&self) -> Vec<Order> {
        let g = self.session.game();
        let selected = &self.mil.selected;
        let kind = selected.iter().find_map(|&id| sel_kind(g, self.player, id));
        let mut all = match kind {
            Some(SelKind::Units) => vec![Order::Then, Order::March, Order::Halt, Order::Patrol],
            Some(SelKind::Specialists) => vec![Order::Walk],
            Some(SelKind::Vehicles) => vec![Order::March, Order::Halt],
            Some(SelKind::Kopter) | None => return Vec::new(),
        };
        // (with all of them wounded it would change nothing)
        if (1..selected.len()).contains(&self.ui.wounded()) {
            all.push(Order::Wounded);
        }
        all
    }

    fn has_ring(&self) -> bool {
        let busy = self.ui.casting() || self.ui.patrol_pending() || self.ui.selected_building.is_some();
        options::on("order_ring") && !self.bare && !busy && !self.mil.selected.is_empty()
    }

    /// Whether an order at a place (game pixels) can be one of the ring: on the map or the
    /// small one.
    pub fn may_ring(&self, x: f32, y: f32) -> bool {
        let small = x < minimap::W as f32 && y < minimap::H as f32;
        self.has_ring() && (small || !self.ui.covers(x, y)) && !self.ring_orders().is_empty()
    }

    fn open_ring(&mut self, x: f32, y: f32, (w, h): (u32, u32), pad: bool) {
        let left = minimap::W as f32;
        let free = Rect::new(left, 0.0, w as f32 - left, h as f32);
        let ring = Ring::new((x, y), self.ring_orders(), free);
        self.ring = Some(Open { ring, since: Instant::now(), pad });
    }

    /// A controller's button for orders is held here.
    pub fn hold_ring(&mut self, x: f32, y: f32, size: (u32, u32)) {
        self.open_ring(x, y, size, true);
    }

    /// Before every picture. `held`: where a finger rests that may open the ring, or did;
    /// `now`: where it is.
    pub fn turn_ring(&mut self, held: Option<(f32, f32)>, now: (f32, f32), size: (u32, u32)) {
        match (&mut self.ring, held) {
            (None, Some((x, y))) => {
                if self.may_ring(x, y) {
                    self.open_ring(x, y, size, false);
                }
            }
            // a second finger came
            (Some(open), None) if !open.pad => self.ring = None,
            (Some(open), Some(_)) if !open.pad => {
                let t = open.seconds();
                open.ring.finger(now.0, now.1, t);
            }
            _ => {}
        }
        if !self.has_ring() {
            self.ring = None;
        }
    }

    /// The controller's stick points into the ring and does not move the pointer.
    pub fn rings_with_pad(&self) -> bool {
        self.ring.as_ref().is_some_and(|o| o.pad && o.is_shown())
    }

    pub fn point_ring(&mut self, x: f32, y: f32) {
        if let Some(open) = self.ring.as_mut().filter(|o| o.pad) {
            let t = open.seconds();
            open.ring.stick(x, y, t);
        }
    }

    /// The finger lifts, or the button is let go: gives the chosen order. False: there was no ring.
    pub fn close_ring(&mut self, size: (u32, u32)) -> bool {
        let Some(open) = self.ring.take() else { return false };
        let none = Mods::default();
        let held = match open.ring.chosen().filter(|_| open.is_shown()) {
            None => none,
            Some(Order::Then) => Mods { shift: true, ..none },
            Some(Order::March | Order::Walk) => Mods { alt: true, ..none },
            Some(Order::Patrol | Order::Work) => Mods { ctrl: true, ..none },
            Some(Order::Halt) => {
                self.halt();
                return true;
            }
            Some(Order::Wounded) => {
                self.ui.keep_wounded(true);
                return true;
            }
        };
        let (x, y) = open.ring.at;
        self.order_from(x, y, size, held);
        true
    }

    /// Everybody stays where they are.
    fn halt(&mut self) {
        self.stop_vehicles();
        self.ui.stand();
    }

    // ---- pictures ----

    /// Where the selected units go on the player's order.
    fn routes(&self) -> Vec<Route> {
        let g = self.session.game();
        let of = |p: Pos| (p.x, p.y);
        let route = |&id: &Id| {
            let e = g.entities.get(id).filter(|e| e.alive && e.owner == self.player)?;
            if let Some(v) = g.entities.vehicle(id) {
                let to = match v.order {
                    Drive::Move(to) => to,
                    _ => return None,
                };
                return Some(Route { from: of(e.pos), ways: vec![of(to)], going: Going::March });
            }
            let u = g.mil.units.get(&id)?;
            let to = u.dest?;
            Some(match u.patrol {
                Some(back) => Route { from: of(e.pos), ways: vec![of(to), of(back)], going: Going::Patrol },
                None => {
                    let going = if u.mode == wusel_game::military::Mode::Forced { Going::March } else { Going::Open };
                    let ways = std::iter::once(to).chain(u.queue.iter().copied()).map(of).collect();
                    Route { from: of(e.pos), ways, going }
                }
            })
        };
        ring::groups(self.mil.selected.iter().filter_map(route))
    }

    /// Dots that wander along the way of each group, and a sign at each place they go to, with
    /// numbers when there are several.
    pub(super) fn draw_routes(&mut self, gpu: &Gpu, w: u32, h: u32) {
        if !options::on("order_routes") || self.bare || self.mil.selected.is_empty() {
            return;
        }
        let routes = self.routes();
        if routes.is_empty() {
            return;
        }
        // (stands still while the game does)
        let clock = f64::from(self.tick_f()) / f64::from(wusel_game::game::TICKS_PER_SECOND);
        let white = self.white(gpu);
        let world = &self.session.game().world;
        let at = |(x, y): (i32, i32)| {
            let p = Pos::new(x, y);
            let height = if world.inside(p) { world.height[world.idx(p)] } else { 0 };
            let [x, y] = to_screen(&self.camera, w, h, landscape::point_pos(x.max(0) as u32, y.max(0) as u32, height));
            (x, y)
        };
        let seen = |(x, y): (f32, f32)| (-8.0..w as f32 + 8.0).contains(&x) && (-8.0..h as f32 + 8.0).contains(&y);
        let k = (h as f32 / 720.0).max(1.0);
        let batch = &mut self.ui_batch;
        let mut square = |(x, y): (f32, f32), size: f32, [r, g, b]: [u8; 3]| {
            let (x, y) = ((x - size / 2.0).round(), (y - size / 2.0).round());
            batch.push_rect(&white, [x - 1.0, y - 1.0, size + 2.0, size + 2.0], [0, 0, 0, 150]);
            batch.push_rect(&white, [x, y, size, size], [r, g, b, 255]);
        };
        let mut numbers = Vec::new();
        for r in &routes {
            let color = r.going.color();
            for (from, to) in ring::lines(r) {
                ring::dots(at(from), at(to), 14.0 * k, clock).filter(|d| seen(*d)).for_each(|d| square(d, (3.0 * k).round(), color));
            }
            for (n, &to) in r.ways.iter().enumerate() {
                let to = at(to);
                if seen(to) {
                    square(to, (7.0 * k).round(), color);
                    if r.ways.len() > 1 && r.going != Going::Patrol {
                        numbers.push((n + 1, to));
                    }
                }
            }
        }
        for (n, (x, y)) in numbers {
            let rect = [x + 6.0 * k, y - 18.0 * k, 30.0, TextRenderer::line_height(6) + 2.0];
            self.label(gpu, &n.to_string(), rect, Align::Left);
        }
    }

    fn label(&mut self, gpu: &Gpu, text: &str, rect: [f32; 4], align: Align) {
        self.ui.text.draw(&gpu.device, &gpu.queue, &mut self.sprites.atlas, &mut self.ui_batch, text, 6, rect, align, true, false);
    }

    /// The ring with the name of the chosen order above it.
    pub(super) fn draw_ring(&mut self, gpu: &Gpu, w: u32) {
        let Some(open) = self.ring.as_ref().filter(|o| o.is_shown()) else { return };
        let r = &open.ring;
        let (at, middle, size) = (r.at, r.middle, r.button());
        let far = r.reach + size as f32 / 2.0 + 6.0;
        let buttons: Vec<_> = r.buttons().collect();
        let name = match r.chosen() {
            None => tr!("ring-go"),
            Some(Order::Then) => tr!("ring-then"),
            Some(Order::March) => tr!("ring-march"),
            Some(Order::Walk) => tr!("ring-walk"),
            Some(Order::Halt) => tr!("ring-halt"),
            Some(Order::Wounded) => tr!("ring-wounded"),
            Some(Order::Patrol) => tr!("ring-patrol"),
            Some(Order::Work) => tr!("ring-work"),
        };
        let white = self.white(gpu);
        for (more, color) in [(1.0, [0, 0, 0, 160]), (0.0, [255, 255, 255, 255])] {
            for (a, b) in [(13.0, 2.0), (2.0, 13.0)] {
                let rect = [at.0 - a / 2.0 - more, at.1 - b / 2.0 - more, a + 2.0 * more, b + 2.0 * more];
                self.ui_batch.push_rect(&white, rect, color);
            }
        }
        for (order, (x, y), chosen) in buttons {
            let atlas = &mut self.sprites.atlas;
            let sprite = *self.ring_buttons.entry((order, size, chosen)).or_insert_with(|| {
                let i = ring::button(order, size, chosen);
                atlas.add(&gpu.device, &gpu.queue, i.w, i.h, &i.rgba, [0.0, 0.0])
            });
            let half = size as f32 / 2.0;
            self.ui_batch.push(&sprite, [(x - half).round(), (y - half).round()], [255; 4]);
        }
        let high = TextRenderer::line_height(6) + 4.0;
        let wide = self.ui.text.width(&gpu.device, &gpu.queue, &mut self.sprites.atlas, &name, 6) + 16.0;
        // (below it where the view ends)
        let top = if middle.1 - far - high >= 0.0 { middle.1 - far - high } else { middle.1 + far };
        let left = (middle.0 - wide / 2.0).clamp(0.0, (w as f32 - wide).max(0.0));
        let rect = [left.round(), top.round(), wide.round(), high];
        self.ui_batch.push_rect(&white, rect, [0, 0, 0, 170]);
        self.label(gpu, &name, rect, Align::Center);
    }
}
