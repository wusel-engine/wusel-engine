// SPDX-License-Identifier: GPL-3.0-or-later

//! An advantage or a burden for a place of the match: how the host sets it and how everybody
//! sees it. Three numbers, or "Hardcore" in one step.

use crate::menu::Menu;
use wusel_match::{Handicap, setup::Setup};
use wusel_ui::{page::*, ui::What};

/// The steps to choose from, in this order.
const NONE: usize = 0;
const HARDCORE: usize = 1;
const OWN: usize = 2;

/// Names of the three numbers in ids and texts.
const NUMBERS: [&str; 3] = ["strength", "health", "settlers"];

fn numbers(h: Handicap) -> [i8; 3] {
    [h.strength, h.health, h.settlers]
}

fn step(h: Handicap) -> usize {
    match h {
        Handicap::NONE => NONE,
        Handicap::HARDCORE => HARDCORE,
        _ => OWN,
    }
}

impl Menu {
    fn handicap_steps(&self) -> [String; 3] {
        ["handicap-none", "handicap-hardcore", "handicap-own"].map(|k| self.t(k))
    }

    /// Next to the name of a player; empty for whoever plays like everybody else.
    pub(crate) fn handicap_name(&self, h: Handicap) -> String {
        match step(h) {
            NONE => String::new(),
            HARDCORE => self.t("handicap-hardcore"),
            _ => self.t("handicap-mark"),
        }
    }

    /// "Soldiers: strength +10 %", a line for each number that is not the usual one.
    pub(crate) fn handicap_text(&self, h: Handicap) -> String {
        let line = |(name, n): (&str, i8)| format!("{} {n:+} %", self.t(&format!("handicap-{name}")));
        let lines: Vec<String> = NUMBERS.into_iter().zip(numbers(h)).filter(|x| x.1 != 0).map(line).collect();
        if lines.is_empty() { String::new() } else { format!("{}: {}", self.t("handicap"), lines.join(", ")) }
    }

    /// The host sets it in the sheet of a place.
    pub(crate) fn handicap_options(&self, s: &Setup, n: u8) -> Option<Body> {
        if !self.world.host() || !s.can_have_handicap(n) {
            return None;
        }
        let now = s.handicap(n);
        let open = step(now) == OWN || self.at.free.own_handicap == Some(n);
        let names = self.handicap_steps().iter().map(|t| t.as_str().into()).collect();
        let at = if open { OWN } else { step(now) };
        let mut entries = vec![Entry::new(self.id("handicap"), &self.t("handicap"), &self.t("handicap-help"), Value::Choice { names, at })];
        if open {
            let (from, to) = Handicap::LIMITS;
            entries.extend(NUMBERS.into_iter().zip(numbers(now)).map(|(name, v)| {
                let value = Value::Slider { v: v.into(), from: from.into(), to: to.into(), step: Handicap::STEP.into(), unit: " %".into() };
                let key = format!("handicap-{name}");
                Entry::new(self.id(&format!("handicap:{name}")), &self.t(&key), &self.t(&format!("{key}-help")), value)
            }));
        }
        Some(Body::Options(entries.into()))
    }

    /// Whether it was about the handicap.
    pub(crate) fn on_handicap(&mut self, n: u8, what: &What, name: &str) -> bool {
        let Some(mut h) = self.world.setup.as_ref().map(|s| s.handicap(n)) else { return false };
        match (what, name.strip_prefix("handicap:")) {
            (What::Choose(at), None) if name == "handicap" => {
                // (one's own begin with the numbers there are)
                self.at.free.own_handicap = (*at == OWN).then_some(n);
                h = match *at {
                    NONE => Handicap::NONE,
                    HARDCORE => Handicap::HARDCORE,
                    _ => h,
                };
            }
            (What::Slide(v), Some(number)) => {
                let v = v.round().clamp(Handicap::LIMITS.0.into(), Handicap::LIMITS.1.into()) as i8;
                match number {
                    "strength" => h.strength = v,
                    "health" => h.health = v,
                    "settlers" => h.settlers = v,
                    _ => return false,
                }
                // (the sliders stay, also while they show just what a step has)
                self.at.free.own_handicap = Some(n);
            }
            _ => return false,
        }
        self.change(|s| _ = s.set_handicap(n, h));
        true
    }

    /// In the sheet for all places: one step for every computer player.
    pub(crate) fn handicap_of_all(&self, s: &Setup) -> Option<Pick> {
        let there: Vec<Handicap> = s.computer_places().into_iter().filter(|n| s.can_have_handicap(*n)).map(|n| s.handicap(n)).collect();
        let first = *there.first()?;
        let mut names = self.handicap_steps().to_vec();
        let at = if there.iter().all(|h| *h == first) { step(first) } else { OWN };
        if at == OWN {
            names[OWN] = self.t("all-teams-own");
        } else {
            // (numbers of their own only one by one)
            names.truncate(OWN);
        }
        Some(self.pick("all-handicap", "handicap", names, at))
    }

    pub(crate) fn set_handicap_of_all(&mut self, at: usize) {
        let h = match at {
            NONE => Handicap::NONE,
            HARDCORE => Handicap::HARDCORE,
            _ => return,
        };
        self.at.free.own_handicap = None;
        self.change(|s| {
            for n in s.computer_places() {
                s.set_handicap(n, h);
            }
        });
    }
}
