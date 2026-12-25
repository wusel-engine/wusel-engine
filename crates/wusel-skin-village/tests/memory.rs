// SPDX-License-Identifier: GPL-3.0-or-later
//! What this look has on the card, with its large pictures read as in the
//! program: not more than a phone can spare.

use crate::desk;
use desk::{Desk, screens};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
use wusel_input::device::PadButton as B;
use wusel_menu::{KINDS, sample};
use wusel_skin_village::Village;
use wusel_ui::art::on_the_card;

const MB: usize = 1 << 20;
/// Boards and small things, there for as long as the menu is.
const DRAWN: usize = 40 * MB;
/// Those and the large pictures of a page, with what is kept of the last ones.
const ALL: usize = 100 * MB;
const ALL_PHONE: usize = 80 * MB;

/// Until everything that is seen has been read.
fn read(d: &mut Desk) {
    let begin = Instant::now();
    loop {
        d.wait(0.1);
        if !d.ui.large().1 {
            return;
        }
        assert!(begin.elapsed().as_secs() < 60, "a picture is still being read");
        std::thread::sleep(Duration::from_millis(3));
    }
}

#[test]
fn a_walk_through_all_pages() {
    let drawn: usize = wusel_skin_village::frame_sizes().iter().map(|f| on_the_card(f.1 as f32, f.2 as f32)).sum();
    println!("drawn: {} MB", drawn / MB);
    assert!(drawn < DRAWN, "{} MB of boards", drawn / MB);
    let mut wrong = Vec::new();
    for (size, limit) in [("desktop", ALL), ("phone", ALL_PHONE)] {
        let screen = screens().into_iter().find(|s| s.0 == size).unwrap().1;
        for hour in [12.0, 18.75, 22.0] {
            let mut d = Desk::with(Rc::new(Village::new()), false, "en", screen, sample::full());
            d.ui.hour = hour;
            d.plug_pad(1);
            let mut most = (0, "");
            for kind in ["start"].iter().chain(&KINDS).filter(|k| **k != "mind") {
                d.show(kind);
                read(&mut d);
                // what lights up, and the settler on his way
                for button in [B::Down, B::Right, B::Down] {
                    d.push(1, button);
                    read(&mut d);
                }
                most = most.max((d.ui.large().0, kind));
            }
            let all = drawn + most.0;
            println!("{size} at {hour}: {} MB, {} of them large pictures on {}", all / MB, most.0 / MB, most.1);
            if all > limit {
                wrong.push(format!("{size} at {hour}: {} MB on {}", all / MB, most.1));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
