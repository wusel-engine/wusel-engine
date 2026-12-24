// SPDX-License-Identifier: GPL-3.0-or-later

//! What the menu has on the card after somebody has been on every page and has
//! scrolled through its lists: not more than a phone can spare, in every look.

mod desk;
mod looks;

use desk::{Desk, screens};
use looks::{LOOKS, wear};
use std::time::Instant;
use wusel_input::{device::PadButton as B, draw::Image};
use wusel_menu::{KINDS, sample};
use wusel_skin_living::Living;
use wusel_skin_oak::Oak;
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_ui::{
    draw::Pic,
    node::id,
    packed::{Packed, SMALL},
    screen::Screen,
    skin::Skin,
};

const MB: usize = 1 << 20;
/// Everything together, and those pictures a look draws itself that wait for their page, in the
/// usual memory.
const PACKED: usize = 32 * MB;
const ALL: usize = 100 * MB;
const ALL_PHONE: usize = 80 * MB;

fn sizes() -> [(&'static str, Screen); 2] {
    ["desktop", "phone"].map(|n| screens().into_iter().find(|s| s.0 == n).unwrap())
}

/// On every page, up and down in its lists.
#[test]
fn a_walk_through_all_pages() {
    let mut wrong = Vec::new();
    for (size, screen) in sizes() {
        for look in LOOKS {
            let mut d = Desk::new("night", "en", screen, sample::full());
            wear(&mut d, look, "en");
            d.plug_pad(1);
            let mut most = 0;
            for kind in KINDS.into_iter().filter(|k| *k != "mind") {
                d.show(kind);
                for button in [B::Down, B::Down, B::Right, B::Down, B::Down] {
                    d.push(1, button);
                    d.wait(0.6);
                }
                most = most.max(d.ui.memory().all());
            }
            let limit = if screen.touch { ALL_PHONE } else { ALL };
            println!("{size} {look}: {} MB, {:?}", most / MB, d.ui.memory());
            if most > limit {
                wrong.push(format!("{size} {look}: {} MB", most / MB));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// They are there for as long as the menu is: the small ones as they are, all others packed.
#[test]
fn what_a_look_draws_itself() {
    let mut wrong = Vec::new();
    for (size, screen) in sizes() {
        let unit = screen.unit();
        let looks: [(&str, Box<dyn Skin>); 4] = [
            ("living", Box::new(Living::new())),
            ("storybook", Box::new(Storybook::new(unit))),
            ("toybox", Box::new(Toybox::new("Wusel Engine", unit))),
            ("oak", Box::new(Oak::new())),
        ];
        for (look, skin) in looks {
            let begin = Instant::now();
            let (small, large): (Vec<_>, Vec<_>) = skin.pictures().into_iter().map(|(name, i)| (id(&name), i)).partition(|p| p.1.w.max(p.1.h) <= SMALL);
            let drawn = begin.elapsed();
            let bytes = |all: &[(Pic, Image)]| all.iter().map(|p| p.1.rgba.len()).sum::<usize>();
            let (few, many, n) = (bytes(&small), bytes(&large), large.len());
            let mut packed = Packed::default();
            let begin = Instant::now();
            packed.put(large);
            let all = few + packed.bytes().1;
            println!(
                "{size} {look}: {} small ones {:.1} MB; {n} others {:.1} MB, packed {:.1} MB; drawn in {drawn:.0?}, packed in {:.0?}",
                small.len(),
                few as f32 / MB as f32,
                many as f32 / MB as f32,
                packed.bytes().1 as f32 / MB as f32,
                begin.elapsed(),
            );
            if all > PACKED {
                wrong.push(format!("{size} {look}: {} MB", all / MB));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
