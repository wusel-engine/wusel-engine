// SPDX-License-Identifier: GPL-3.0-or-later

//! What the menu has on the card after somebody has been on every page and has
//! scrolled through its lists: not more than a phone can spare, in every look.

mod desk;
mod looks;

use desk::{Desk, screens};
use looks::{LOOKS, wear};
use wusel_input::device::PadButton as B;
use wusel_menu::{KINDS, sample};
use wusel_skin_living::Living;
use wusel_skin_oak::Oak;
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_ui::{art::on_the_card, screen::Screen, skin::Skin};

const MB: usize = 1 << 20;
/// For the pictures a look draws itself, and for everything together.
const DRAWN: usize = 64 * MB;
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

/// They are all there for as long as the menu is.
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
            let mut all: Vec<_> = skin.pictures().into_iter().map(|(name, i)| (on_the_card(i.w as f32, i.h as f32), format!("{name} {}x{}", i.w, i.h))).collect();
            all.sort_by(|a, b| b.cmp(a));
            let sum: usize = all.iter().map(|a| a.0).sum();
            println!("{size} {look}: {} MB in {} pictures; {:?}", sum / MB, all.len(), all.iter().take(8).map(|a| format!("{} {:.1} MB", a.1, a.0 as f32 / MB as f32)).collect::<Vec<_>>());
            if sum > DRAWN {
                wrong.push(format!("{size} {look}: {} MB", sum / MB));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
