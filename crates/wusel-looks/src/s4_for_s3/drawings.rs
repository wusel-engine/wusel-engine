// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own drawings for what a tribe of Settlers IV lacks in the economy of Settlers III. They
//! are asked first; until one exists, something else stands in, and [`stand_ins`] lists it.
//!
//! The drawings come one after another, so they are looked for by the names of
//! [`wusel_drawings::Kind`] and [`wusel_drawings::Manner`], or of the people's
//! [`Job`](wusel_drawings::people::Job): a new one is shown as soon as it is in the crate.

use super::goods::ware;
use super::table::{self, Found};
use crate::equals::Tribe;
use std::fmt::Debug;
use wusel_drawings::Art;
use wusel_drawings::people::{self, Person};
use wusel_drawings::small::{self, Small};
use wusel_formats_s3::contents::{Building, Good, Settler};

/// The name of the manner in which a tribe's buildings are drawn.
pub fn manner(tribe: Tribe) -> &'static str {
    match tribe {
        Tribe::Roman | Tribe::Dark => "S4Romans",
        Tribe::Viking => "S4Vikings",
        Tribe::Mayan => "S4Mayans",
        Tribe::Trojan => "S4Trojans",
    }
}

fn is_named(thing: &impl Debug, name: &str) -> bool {
    format!("{thing:?}") == name
}

/// The drawing of a building and its number in [`wusel_drawings::all`].
pub fn find(wanted: &str, tribe: Tribe) -> Option<(u32, &'static Art)> {
    let mut all = (0..).zip(wusel_drawings::all());
    all.find(|(_, a)| is_named(&a.kind, wanted) && is_named(&a.manner, manner(tribe)))
}

/// Somebody and his number in [`people::all`].
pub fn figure(wanted: &str, tribe: Tribe) -> Option<(u32, &'static Person)> {
    let mut all = (0..).zip(people::all());
    all.find(|(_, p)| is_named(&p.tribe, manner(tribe)) && is_named(&p.job, wanted))
}

/// Something that is shown in place of what a tribe lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandIn {
    pub tribe: Tribe,
    /// What the rules of Settlers III call it.
    pub thing: String,
    /// What is shown, and why.
    pub shown: &'static str,
    pub note: &'static str,
    /// Under which name a drawing of our own is looked for.
    pub wanted: &'static str,
}

/// Goods of a tribe that Settlers IV does not know, and what we call them.
fn lacks(tribe: Tribe) -> &'static [(Good, &'static str)] {
    match tribe {
        Tribe::Roman | Tribe::Dark => &[(Good::Gems, "Gems"), (Good::Spear, "MedicBag")],
        Tribe::Viking => &[(Good::Gems, "Gems")],
        Tribe::Mayan => &[(Good::Gems, "Gems"), (Good::CannonAmmo, "PowderCharge")],
        Tribe::Trojan => &[(Good::Gems, "Gems"), (Good::BallistaAmmo, "ArrowBundle")],
    }
}

/// Everything that still waits for a drawing.
pub fn stand_ins() -> Vec<StandIn> {
    let mut all = Vec::new();
    for tribe in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan] {
        let mut add = |thing: String, found: Found| {
            if !found.wanted.is_empty() {
                let Found { name, note, wanted, .. } = found;
                all.push(StandIn { tribe, thing, shown: name, note, wanted });
            }
        };
        for &kind in Building::ALL {
            let found = table::building(kind, None, tribe);
            if find(found.wanted, tribe).is_none() {
                add(format!("building {kind:?}"), found);
            }
        }
        for &kind in Settler::ALL {
            let found = table::settler(kind, tribe);
            if figure(found.wanted, tribe).is_none() {
                add(format!("settler {kind:?}"), found);
            }
        }
        for (good, wanted) in lacks(tribe) {
            let ours = ware(*good, tribe, true);
            let drawn = |w| {
                small::find(Small::Pile(w)).is_some() && small::find(Small::Carried(w)).is_some() && small::icon(w, 24).is_some()
            };
            if !ours.is_some_and(drawn) {
                let name = table::good(*good, tribe).unwrap_or_default();
                add(format!("good {good:?}"), Found { name, tribe, note: "another good", wanted });
            }
        }
        if small::find(Small::GemSign).is_none() {
            add("sign for gems".into(), Found { name: "EMPTY", tribe, note: "no gems in Settlers IV", wanted: "GemSign" });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what the drawing jobs have to work off:
    /// `cargo test --release -p wusel-looks stand_ins -- --nocapture`.
    #[test]
    fn stand_ins_of_settlers_four_in_the_economy_of_three() {
        let all = stand_ins();
        println!("{} stand-ins of Settlers IV's tribes in the economy of Settlers III:", all.len());
        for s in &all {
            let StandIn { tribe, thing, shown, note, wanted } = s;
            println!("{tribe:?}: {thing} is {shown} ({note}); wanted: {wanted}, {}", manner(*tribe));
        }
        // There is a drawing for everything: nothing may be added to the list unnoticed.
        assert!(all.is_empty(), "{}", all.len());
    }

    #[test]
    fn figures_are_wanted_by_real_names() {
        use wusel_drawings::people::Job as J;
        let ranks = [1, 2, 3].map(J::Pikeman);
        let jobs = [J::Charburner, J::Grower, J::Alchemist, J::AmmunitionMaker];
        let names: Vec<_> = jobs.iter().chain(&ranks).map(|j| format!("{j:?}")).collect();
        for tribe in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan] {
            for &kind in Settler::ALL {
                let wanted = table::settler(kind, tribe).wanted;
                assert!(wanted.is_empty() || names.iter().any(|n| n == wanted), "{wanted}");
            }
        }
    }

    #[test]
    fn drawings_are_found_by_their_names() {
        let (n, art) = (0..).zip(wusel_drawings::all()).next().expect("a drawing");
        assert!(is_named(&art.kind, &format!("{:?}", art.kind)));
        assert_eq!(n, 0);
        assert!(find("Nothing of the kind", Tribe::Roman).is_none());
        assert!(find("", Tribe::Roman).is_none());
    }
}
