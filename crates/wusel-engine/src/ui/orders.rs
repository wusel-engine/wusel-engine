// SPDX-License-Identifier: GPL-3.0-or-later

//! The buttons of the ring of orders (`scene/ring.rs`): the pictures the game's own pages have for
//! these orders, each on a small piece of the panels at the side.

use super::Ui;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use wusel_input::ring::Order;

/// Size of a button. The widest picture is 52 by 22.
pub const SIZE: [f32; 2] = [66.0, 44.0];
/// A page whose ground is nothing but a frame around an even ground.
const PANEL: usize = 55;
/// What the game marks a chosen picture with.
const CORNER: [u8; 4] = [255, 214, 74, 255];

/// The button of the game with the picture for an order.
fn button_of(order: Order) -> &'static str {
    match order {
        // an arrow to a cross
        Order::Then => "GUI_CT_TARGET_TT",
        // an arrow
        Order::March | Order::Walk => "GUI_CT_NEXT_TT",
        Order::Halt => "GUI_CT_STAND_TT",
        Order::Wounded => "GUI_CT_SELBAD_TT",
        Order::Patrol => "GUI_CT_PATROL_TT",
        Order::Work => "GUI_CT_WRKAR_TT",
    }
}

/// A quarter of a panel's ground for each corner of `to`, as it is, without stretching: where
/// from, in the picture's pixels, and where to.
fn quarters([w, h]: [f32; 2], [x, y, tw, th]: [f32; 4]) -> [([f32; 4], [f32; 2]); 4] {
    let (qw, qh) = (tw / 2.0, th / 2.0);
    let of = |right: bool, below: bool| {
        let from = [if right { w - qw } else { 0.0 }, if below { h - qh } else { 0.0 }, qw, qh];
        (from, [if right { x + qw } else { x }, if below { y + qh } else { y }])
    };
    [of(false, false), of(true, false), of(false, true), of(true, true)]
}

impl Ui {
    /// The picture for an order in the pages of this tribe, and the same one pressed.
    fn order_picture(&self, order: Order) -> Option<(u16, u16)> {
        let name = button_of(order);
        let mut all = self.dat.containers.iter().flatten().flat_map(|c| &c.controls);
        all.find(|k| k.image > 0 && self.tname(k.tooltip) == name).map(|k| (k.image, k.pressed_image))
    }

    /// One button around a place on the screen.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_order(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        cache: &mut SpriteCache,
        sets: &mut Sets,
        batch: &mut Batch,
        white: &SpriteRef,
        order: Order,
        (x, y): (f32, f32),
        chosen: bool,
    ) {
        let Some(gfx) = sets.get(self.set) else { return };
        let [w, h] = SIZE;
        let at = [(x - w / 2.0).round(), (y - h / 2.0).round(), w, h];
        let ground = self.container(PANEL).and_then(|c| cache.get(device, queue, gfx, c.background as usize, 0));
        if let Some(s) = ground {
            for (from, to) in quarters(s.size, at) {
                batch.push_part(&s, from, to, if chosen { [255; 4] } else { [205, 205, 205, 255] });
            }
        }
        let image = self.order_picture(order).map(|(usual, pressed)| if chosen && pressed > 0 { pressed } else { usual });
        if let Some(s) = image.and_then(|i| cache.get(device, queue, gfx, i as usize, 0)) {
            let place = [(x - s.size[0] / 2.0).round(), (y - s.size[1] / 2.0).round(), s.size[0], s.size[1]];
            batch.push_rect(&s, place, [255; 4]);
        }
        if chosen {
            // corners, as around a chosen building on the pages
            let (long, wide, off) = (9.0, 2.0, 5.0);
            for (right, below) in [(false, false), (true, false), (false, true), (true, true)] {
                let far = |on: bool, from: f32, size: f32, part: f32| if on { from + size - off - part } else { from + off };
                batch.push_rect(white, [far(right, at[0], w, long), far(below, at[1], h, wide), long, wide], CORNER);
                batch.push_rect(white, [far(right, at[0], w, wide), far(below, at[1], h, long), wide, long], CORNER);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Order; 7] = [Order::Then, Order::March, Order::Walk, Order::Halt, Order::Wounded, Order::Patrol, Order::Work];

    /// (with the installed game only)
    #[test]
    fn every_tribe_has_a_picture_for_every_order() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in (0..=4).chain(wusel_game::folk::all().iter().map(|f| f.tribe)) {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            for order in ALL {
                let known = ui.order_picture(order).is_some_and(|(usual, pressed)| usual > 0 && pressed > 0 && usual != pressed);
                assert!(known, "tribe {tribe}: {order:?}");
            }
            assert!(ui.container(PANEL).is_some_and(|c| c.background > 0), "tribe {tribe}: no panel");
        }
    }

    #[test]
    fn the_ground_has_all_four_corners() {
        let all = quarters([88.0, 345.0], [100.0, 50.0, 66.0, 44.0]);
        assert_eq!(all[0], ([0.0, 0.0, 33.0, 22.0], [100.0, 50.0]));
        assert_eq!(all[3], ([55.0, 323.0, 33.0, 22.0], [133.0, 72.0]));
    }
}
