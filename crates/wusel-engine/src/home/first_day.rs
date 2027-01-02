// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything as on the first day (`fresh.rs`): how much there is of each part, and the start that
//! puts it aside or brings it back.

use super::{Act, Home, gather};
use crate::{dates, fresh, options};
use wusel_library::Kind;
use wusel_menu::world::{Aside, FirstDay, World};

/// Before somebody opens the page: there is always something to reset.
pub(super) fn offered() -> FirstDay {
    FirstDay { parts: vec![("settings".into(), 0)], before: Vec::new() }
}

fn first_day(w: &World) -> FirstDay {
    // (a platform keeps its replays itself, and the files of matches are among the savegames)
    let apart = w.replays.iter().filter(|r| !r.id.ends_with(crate::replay::matches::EXTENSION));
    let replays = if crate::platform::get().replays().is_some() { 0 } else { apart.count() };
    let presets = options::store().own().presets.iter().filter(|p| wusel_options::working(&p.0.id).is_none()).count();
    let count = |part: &str| match part {
        "presets" => presets + w.plans.len() + w.starts.len(),
        "minds" => w.minds.len(),
        "library" => gather::library_folders().scan().iter().filter(|i| matches!(i.entry.kind, Kind::Map | Kind::Campaign)).count(),
        "saves" => w.saves.len(),
        "replays" => replays,
        _ => 0,
    };
    let parts = fresh::PARTS.iter().map(|p| (p.to_string(), count(p))).filter(|(p, n)| p == "settings" || *n > 0).collect();
    let day = |when: i64| dates::day(dates::day_at(when));
    let before = fresh::earlier().into_iter().map(|e| Aside { id: e.folder, when: day(e.when), parts: e.parts.into_iter().filter(|p| fresh::PARTS.contains(&p.as_str())).collect() });
    FirstDay { parts, before: before.collect() }
}

impl Home {
    pub(super) fn count_parts(&mut self) {
        self.menu.world.first_day = first_day(&self.menu.world);
        self.menu.refresh(&mut self.ui);
    }

    /// The next start does it: until then the files are in use.
    pub(super) fn start_anew(&mut self, order: fresh::Order) {
        match fresh::order(&order) {
            Ok(()) => self.acts.push(Act::Quit),
            Err(e) => self.error(&format!("{e:#}")),
        }
    }
}
