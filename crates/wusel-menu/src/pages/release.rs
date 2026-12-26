// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches and replays of another release, whose rules or messages are not ours: which one they
//! need, and the way there.

use super::newest::after;
use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Errand, Out},
    world::{Needs, Way},
};
use wusel_match::setup::Problem;
use wusel_ui::{
    node::Sign,
    page::Item,
    ui::{Place, Ui},
};

impl Menu {
    /// Which release it needs, in words; and what to do, if there is no way from here.
    pub(crate) fn needs_words(&self, n: &Needs, replay: bool) -> String {
        let names = [("theirs", n.version.as_str()), ("ours", self.world.version.as_str())];
        let key = match () {
            _ if replay => "release-replay",
            _ if after(&n.version, &self.world.version) => "release-newer",
            _ => "release-older",
        };
        let which = self.tw(key, &names);
        match &n.way {
            Way::Instead(what) if !what.is_empty() => format!("{which} {what}"),
            _ => which,
        }
    }

    /// The button that goes the way: `what` is "join" or "watch".
    pub(crate) fn release_button(&self, name: &str, n: &Needs, what: &str) -> Item {
        let (key, sign) = match n.way {
            Way::Fetch => ("fetch", Sign::Down),
            Way::Update => ("update", Sign::Down),
            Way::Here | Way::Instead(_) => ("here", Sign::Flag),
        };
        let item = super::named(self.main(name, "release", Some(sign)), &self.tw(&format!("release-{key}-{what}"), &[("version", &n.version)]));
        match &n.way {
            Way::Instead(_) => Item { locked: true, help: self.needs_words(n, what == "watch").into(), ..item },
            _ => item,
        }
    }

    /// What this machine needs to go on in the room it is in.
    pub(crate) fn release_here(&self) -> Option<&Needs> {
        let machine = self.world.machine;
        let of_ours = |p: Problem| matches!(p, Problem::Release { machine: m, .. } | Problem::Scripts { machine: m } if m == machine);
        self.world.lobby.needs.as_ref().filter(|_| machine > 0 && self.world.setup.as_ref().is_some_and(|s| s.problems().into_iter().any(of_ours)))
    }

    /// Go there, or say why not.
    pub(crate) fn to_release(&mut self, ui: &mut Ui, n: &Needs, errand: Errand) {
        if let Way::Instead(_) = n.way {
            let why = self.needs_words(n, matches!(errand, Errand::Replay(_)));
            return self.error(ui, &why);
        }
        let out = Out::OtherRelease { version: n.version.clone(), errand };
        // (whoever leaves for the match of this very room does not leave the others)
        if matches!(&out, Out::OtherRelease { errand: Errand::Lobby, .. }) { self.out(out) } else { self.out_alone(ui, out) }
    }

    /// A match could not be joined because it needs another release: say so and offer the way.
    pub fn other_release(&mut self, ui: &mut Ui, n: &Needs, errand: Errand) {
        if let Way::Instead(_) = n.way {
            return self.to_release(ui, n, errand);
        }
        let go = self.release_button("release", n, if matches!(errand, Errand::Replay(_)) { "watch" } else { "join" }).name.to_string();
        let help = if n.way == Way::Update { "release-update-help" } else { "release-help" };
        let text = format!("{}\n\n{}", self.needs_words(n, false), self.t(help));
        let q = Question { text, answers: vec![self.t("cancel"), go], ..self.question("release-other", "", &[]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::OtherRelease { version: n.version.clone(), errand }])));
    }

    /// For lists: which release a line needs.
    pub(crate) fn needs_note(&self, n: Option<&Needs>) -> String {
        n.map_or(String::new(), |n| self.tw("release-needed", &[("version", &n.version)]))
    }

    /// … and what the line looks like then.
    pub(crate) fn needy(&self, item: Item, n: Option<&Needs>, replay: bool) -> Item {
        let Some(n) = n else { return item };
        let sign = match n.way {
            Way::Fetch | Way::Update => Some(Sign::Down),
            Way::Here => item.sign,
            Way::Instead(_) => Some(Sign::Lock),
        };
        Item { sign, help: self.needs_words(n, replay).into(), ..item }
    }
}
