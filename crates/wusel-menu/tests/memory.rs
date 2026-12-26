// SPDX-License-Identifier: GPL-3.0-or-later

//! What the menu has on the card after somebody has been on every page and has
//! scrolled through its lists: not more than a phone can spare, in every look.

use crate::{desk, looks};
use desk::{Desk, screens};
use looks::{LOOKS, wear_all};
use std::time::Instant;
use wusel_input::device::PadButton as B;
use wusel_menu::{KINDS, sample};
use wusel_skin_living::Living;
use wusel_skin_oak::Oak;
use wusel_skin_stone::Stone;
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_skin_village::Village;
use wusel_ui::{
    packed::{self, Picture},
    screen::Screen,
    skin::Skin,
};

const MB: usize = 1 << 20;
/// Everything together, and those pictures a look draws itself that wait for their page, in the
/// usual memory.
const PACKED: usize = 32 * MB;
/// (with a budget of its own for the pictures of maps, oak had 128 MB and stone 134)
const ALL: usize = 112 * MB;
const ALL_PHONE: usize = 80 * MB;

fn sizes() -> [(&'static str, Screen); 2] {
    ["desktop", "phone"].map(|n| screens().into_iter().find(|s| s.0 == n).unwrap())
}

/// On every page, up and down in its lists.
#[test]
fn a_walk_through_all_pages() {
    desk::WITH_PICTURES.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut wrong = Vec::new();
    for (size, screen) in sizes() {
        for look in LOOKS {
            let mut d = Desk::new("night", "en", screen, sample::full());
            // (this walk is quicker than anybody's: without waiting most pictures would never be
            // there, and how many are would depend on what else the machine has to do)
            d.patient = true;
            wear_all(&mut d, look, "en");
            d.plug_pad(1);
            let mut most = (0, "");
            for kind in KINDS.into_iter().filter(|k| *k != "mind") {
                d.show(kind);
                for button in [B::Down, B::Down, B::Right, B::Down, B::Down] {
                    d.push(1, button);
                    d.wait(0.6);
                }
                most = most.max((d.ui.memory().all(), kind));
            }
            let limit = if screen.touch { ALL_PHONE } else { ALL };
            let (most, page) = most;
            println!("{size} {look}: {} MB on {page}, at the end {:?}", most / MB, d.ui.memory());
            if most > limit {
                wrong.push(format!("{size} {look}: {} MB on {page}", most / MB));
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
        let looks: [(&str, Box<dyn Skin>); 6] = [
            ("living", Box::new(Living::new())),
            ("storybook", Box::new(Storybook::new(unit))),
            ("toybox", Box::new(Toybox::new("Wusel Engine", unit))),
            ("village", Box::new(Village::new())),
            ("oak", Box::new(Oak::new())),
            ("stone", Box::new(Stone::new(""))),
        ];
        for (look, skin) in looks {
            let begin = Instant::now();
            let pictures = skin.pictures();
            let drawn = begin.elapsed();
            let begin = Instant::now();
            let packed = packed::all(&pictures, 4);
            let packing = begin.elapsed();
            let (small, large): (Vec<_>, Vec<_>) = packed.iter().map(|p| &p.1).partition(|p| p.is_small());
            let raw = |all: &[&Picture]| all.iter().map(|p| (p.size().0 * p.size().1 * 4) as usize).sum::<usize>();
            let waiting: usize = large.iter().flat_map(|p| p.levels()).map(Vec::len).sum();
            let all = raw(&small) + waiting;
            let mb = |b: usize| b as f32 / MB as f32;
            println!(
                "{size} {look}: {} small ones {:.1} MB; {} others {:.1} MB, packed {:.1} MB; drawn in {drawn:.0?}, packed in {packing:.0?}",
                small.len(),
                mb(raw(&small)),
                large.len(),
                mb(raw(&large)),
                mb(waiting),
            );
            if all > PACKED {
                wrong.push(format!("{size} {look}: {} MB", all / MB));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The fonts of every look have the letters of Polish: one from another font would stand out in
/// the middle of a word.
#[test]
fn every_font_knows_polish() {
    let looks: [(&str, Box<dyn Skin>); 6] = [
        ("living", Box::new(Living::new())),
        ("storybook", Box::new(Storybook::new(1.0))),
        ("toybox", Box::new(Toybox::new("Wusel Engine", 0.06))),
        ("village", Box::new(Village::new())),
        ("oak", Box::new(Oak::new())),
        ("stone", Box::new(Stone::new(""))),
    ];
    for (look, skin) in looks {
        for (name, bytes) in skin.fonts() {
            let mut font = wusel_ui::text::Fonts::default();
            font.add(&name, bytes);
            let lacks: String = "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ„”–…".chars().filter(|c| font.lacks(*c)).collect();
            assert!(lacks.is_empty(), "{look}, {name}: {lacks}");
        }
    }
}
