// SPDX-License-Identifier: GPL-3.0-or-later

//! For tests of the app from outside: the log says where on the screen everything is that can be
//! pressed, whenever that has changed. On with `WUSEL_PLACES=1`, on Android with
//! `adb shell setprop debug.wusel.places 1` before the start.
//!
//! `places campaigns: campaigns=711,540 free=1688,540 …`

use wusel_menu::Menu;
use wusel_ui::ui::Ui;

#[derive(Default)]
pub struct Places {
    /// In the last picture, and in the last line of the log.
    seen: String,
    told: String,
}

impl Places {
    pub fn wanted() -> Option<Self> {
        std::env::var_os("WUSEL_PLACES").map(|_| Self::default())
    }

    pub fn tell(&mut self, menu: &Menu, ui: &Ui) {
        let mut now = format!("{}:", menu.page());
        for (id, at) in ui.places() {
            let (name, (x, y)) = (menu.name_of(id), at.center());
            if !name.is_empty() {
                now += &format!(" {}={x:.0},{y:.0}", name.replace(' ', "_"));
            }
        }
        // (not on the way there)
        if now == self.seen && now != self.told {
            log::info!("places {now}");
            self.told.clone_from(&now);
        }
        self.seen = now;
    }
}
