// SPDX-License-Identifier: GPL-3.0-or-later

//! The map several times side by side, for more players than it has places: a picture that shows it
//! at once, and how many can play. The land itself is made in `wusel_match::repeat`.

use crate::{menu::Menu, words::plain, world::*};
use std::rc::Rc;
use wusel_catalog::{Layout, MapEntry};
use wusel_match::{
    repeat::{Repeat, gigabytes},
    setup::{Problem, Setup},
};
use wusel_ui::{
    draw::Color,
    node::{Field, Plot, Sign, plot},
    page::*,
    ui::{Event, Ui, What},
};

/// More copies than this are seen without lines between them.
const LINES: usize = 64;
const LINE: Color = [255, 255, 255, 150];

impl Menu {
    /// The map of the match in the list here, if this machine has it. Another one
    /// of the same name is another map.
    pub(crate) fn map_here(&self, s: &Setup) -> Option<&MapEntry> {
        let (_, path) = self.world.same_map.as_ref().filter(|(sum, _)| *sum != 0 && *sum == s.map.checksum)?;
        self.world.maps.iter().find(|m| m.path() == Some(path.as_path()))
    }

    /// What is seen of the map of the match.
    pub fn match_picture(&self, s: &Setup) -> Option<Picture> {
        let path = || Some(self.map_here(s)?.path()?.into());
        if !s.repeat.is_once() {
            let Repeat { across, down, mirrored, .. } = s.repeat;
            let path = if self.world.host() { None } else { Some(path()?) };
            return Some(Picture::Repeated { map: s.map.name.clone(), path, across, down, mirrored });
        }
        // (what is made from a key can be seen by whoever has the game)
        let keyed = || self.key_of(s).map(|k| Picture::Map(k.path()));
        self.at.free.shown.clone().filter(|_| self.world.host()).or_else(|| path().map(Picture::Map)).or_else(keyed)
    }

    /// The key of the map of the match, if it is made of one.
    fn key_of(&self, s: &Setup) -> Option<wusel_mapkeys::MapKey> {
        let key = s.map.name.strip_prefix("RD_").filter(|_| self.key_games().contains(&s.map.game))?;
        key.parse().ok().filter(|k| super::key::game_of(k) == s.map.game)
    }

    /// `16 players`: how many have room.
    pub(crate) fn room_line(&self, s: &Setup) -> String {
        let open = s.places.iter().filter(|p| !p.closed).count();
        self.tw("map-players", &[("n", &open.to_string())])
    }

    /// `2 × 2: 16 players`
    fn repeat_line(&self, s: &Setup) -> String {
        let (r, players) = (&s.repeat, self.room_line(s));
        if r.is_once() { players } else { format!("{} × {}: {players}", r.across, r.down) }
    }

    /// Whether the land is more than this device can bear, in words. Too much memory for one of
    /// the machines is more than a hint: [`Problem::Memory`].
    pub(crate) fn too_large(&self, s: &Setup) -> Option<String> {
        let (cost, device) = (s.cost(), &self.world.power);
        if let Some(p) = s.too_large(&s.repeat) {
            return self.memory_words(s, "repeat-memory", &p);
        }
        // (nearly all of it: other programs may have taken some)
        if device.memory > 0 && u64::from(cost.memory) * 10 > u64::from(device.memory) * 8 {
            let own = Problem::Memory { machine: self.world.machine, need: cost.memory, have: device.memory };
            return self.memory_words(s, "repeat-memory", &own);
        }
        (cost.load * 100 > device.speed.max(1) * 60).then(|| self.t("repeat-slow"))
    }

    pub(crate) fn memory_words(&self, s: &Setup, key: &str, p: &Problem) -> Option<String> {
        let Problem::Memory { machine, need, have } = p else { return None };
        let other = s.machines.iter().find(|m| m.number == *machine && *machine != self.world.machine);
        let name = other.map_or_else(|| self.t("this-device"), |m| m.name.clone());
        Some(self.tw(key, &[("need", &gigabytes(*need)), ("name", &name), ("have", &gigabytes(*have))]))
    }

    fn repeat_plot(&self, s: &Setup) -> Plot {
        let r = &s.repeat;
        let Some((w, h)) = r.sides() else { return Plot::default() };
        let l = Layout::new(s.map.game, w, h);
        let mut out = Plot { pic: self.match_picture(s).and_then(|p| self.pic(p)), ratio: l.aspect(), ..Plot::default() };
        if r.copies() > 1 && r.copies() <= LINES {
            for (x, y) in (0..r.down).flat_map(|y| (0..r.across).map(move |x| (x, y))) {
                for corners in l.corners(x * r.size.0, y * r.size.1, r.size.0, r.size.1) {
                    out.fields.push(Field { corners, color: LINE, hollow: true, ..Field::default() });
                }
            }
        }
        out
    }

    pub(crate) fn repeat(&self) -> Page {
        let title = self.t("repeat");
        let mut p = Page::new("repeat", "repeat", &title);
        let Some(s) = self.world.setup.as_ref().filter(|s| s.can_repeat()) else {
            return p.with("story", Body::Story { title: title.into(), text: plain(&self.t("map-reading")).into(), pic: None });
        };
        let (host, r) = (self.world.host(), &s.repeat);
        let mut note = vec![self.repeat_line(s)];
        if !r.is_once() {
            note.extend(self.too_large(s));
            note.extend(r.script.then(|| self.t("repeat-script")));
        }
        // why the lists end where they do
        if host && s.too_large(r).is_none() {
            let more = [Repeat { across: r.across + 1, ..r.clone() }, Repeat { down: r.down + 1, ..r.clone() }];
            note.extend(more.iter().find_map(|m| self.memory_words(s, "repeat-memory-end", &s.too_large(m)?)));
        }
        p = p.note(&note.join(". ").replace("..", ".").replace("。.", "。"));
        let (id, picture) = (self.id("land"), self.repeat_plot(s));
        p = p.with("main", Body::Own(Rc::new(move |_| plot(id, picture.clone()).fill())));
        let entry = |name: &str, key: &str, value: Value| {
            let help = self.t(&format!("{key}-help"));
            let help = if host { help } else { format!("{help} {}", self.t("host-decides")) };
            Entry { off: !host, ..Entry::new(self.id(name), &self.t(key), &help, value) }
        };
        // the list goes on as far as there are coordinates and memory, a little beyond what is
        // chosen
        let times = |now: u16, fits: &dyn Fn(u16) -> Repeat| {
            let names = (1..=(now + 4).max(8)).take_while(|n| *n <= now || s.can_be_repeated(&fits(*n)));
            Value::Choice { names: names.map(|n| n.to_string().into()).collect(), at: usize::from(now) - 1 }
        };
        let mut rules = vec![
            Entry { off: !host || r.as_needed, ..entry("across", "repeat-across", times(r.across, &|n| Repeat { across: n, ..r.clone() })) },
            Entry { off: !host || r.as_needed, ..entry("down", "repeat-down", times(r.down, &|n| Repeat { down: n, ..r.clone() })) },
        ];
        if Repeat::can_mirror(s.map.game) {
            rules.push(entry("mirrored", "repeat-mirrored", Value::Switch(r.mirrored)));
        }
        rules.push(entry("as-needed", "repeat-as-needed", Value::Switch(r.as_needed)));
        p = p.with("list", Body::Options(rules.into()));
        p = p.with("act", Body::Items(Items::new("repeat-act", vec![self.main("done", "starts-done", Some(Sign::Check))])));
        if host {
            let mut more = vec![self.small("one-more", "computer-more", Some(Sign::Computer))];
            if !r.is_once() || r.as_needed {
                more.push(self.small("once", "repeat-once", Some(Sign::Cross)));
            }
            p = p.with("more", self.small_items("repeat-more", more));
        }
        p.with("help", Body::Explain(2)).first("across")
    }

    pub(crate) fn on_repeat(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let host = self.world.host();
        let mut times = |f: &dyn Fn(&mut Repeat)| {
            self.change(|s| {
                let mut r = s.repeat.clone();
                f(&mut r);
                s.set_repeat(r.across, r.down, r.mirrored);
            });
        };
        match (&e.what, name) {
            (What::Press, "done") => self.back(ui),
            (What::Choose(n), "across") if host => times(&|r| r.across = *n as u16 + 1),
            (What::Choose(n), "down") if host => times(&|r| r.down = *n as u16 + 1),
            (What::Switch(on), "mirrored") if host => times(&|r| r.mirrored = *on),
            (What::Switch(on), "as-needed") if host => {
                let on = *on;
                self.change(|s| s.set_repeat_as_needed(on));
            }
            (What::Press, "once") if host => self.change(|s| {
                s.set_repeat_as_needed(false);
                s.set_repeat(1, 1, false);
            }),
            (What::Press, "one-more") if host => self.one_more(ui),
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Another computer player; the land grows if it is to.
    pub(crate) fn one_more(&mut self, ui: &mut Ui) {
        let mut done = false;
        self.change(|s| done = s.add_computer(None));
        if !done {
            let memory = self.world.setup.as_ref().and_then(|s| self.memory_words(s, "repeat-memory-end", &s.cannot_grow()?));
            ui.notify(&memory.unwrap_or_else(|| self.t("computer-no-place")), 4.0);
        }
    }

    /// After every change of the match: the places to begin are on other land now.
    pub(crate) fn mend_repeat(&mut self, before: &Setup) {
        let same = |a: &Repeat, b: &Repeat| (a.across, a.down, a.mirrored) == (b.across, b.down, b.mirrored);
        // (another game's tribes need more or less room there)
        if self.world.setup.as_ref().is_some_and(|s| !same(&s.repeat, &before.repeat) || s.rules() != before.rules()) {
            self.forget_land();
        }
    }
}
