// SPDX-License-Identifier: GPL-3.0-or-later

//! The panels of another player: whoever watches, or looks around with the debug view, sees what
//! that one would see, down to the stone the panels are cut from.

use super::{Ui, tables};
use std::path::Path;
use wusel_formats::gamedata::Names;

impl Ui {
    /// From now on these are the panels of this tribe. What belongs to the people at the screen
    /// (volumes, saves, the size of the window) and to the match as a whole stays.
    pub fn of_tribe(&mut self, game_dir: &Path, tribe: u8, names: &Names) -> anyhow::Result<()> {
        if tribe == self.tribe {
            return Ok(());
        }
        let mut new = Ui::new(game_dir, tribe, names)?;
        macro_rules! keep {
            ($($field:ident),*) => { $(std::mem::swap(&mut new.$field, &mut self.$field);)* };
        }
        keep!(worn, text, screen, touch, pointer, view_center, zoom_wish, minimap_mask, above_window, window);
        keep!(label, audio, audio_cur, audio_saved, saves, map_title, commands, ai_names);
        keep!(script, glance, news, history, player, players, seats, grey_pics, small_pics, white);
        keep!(pulse, pulse_hidden, bar_tells_time, bar_below);
        // (whoever compares two players has the same page before them)
        let (bar, page) = (self.bar, self.pages.get(&self.bar).copied());
        let tab = tables::MAIN_TABS.iter().find(|t| t.1 == bar);
        if let (Some((name, ..)), Some(page), false) = (tab, page, self.dark)
            && new.container(page).is_some()
        {
            new.press_tooltip(0, name);
            new.open_bar(bar, page);
        }
        *self = new;
        Ok(())
    }

    /// Nothing that somebody else was told, or had in hand.
    pub fn forget_player(&mut self) {
        self.close_context();
        self.leave_modes();
        self.unchoose();
        (self.question, self.anew) = (None, false);
        self.script.messages.clear();
        self.script.unread = None;
    }
}
