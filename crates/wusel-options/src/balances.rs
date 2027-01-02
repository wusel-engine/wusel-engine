// SPDX-License-Identifier: GPL-3.0-or-later

//! Built-in presets that play with a balance others made (`wusel-balance`): what is recommended for
//! everything else, and the balance's rules and numbers.
//!
//! `ubo` is always the newest version of its kind: whoever chooses it gets what is new with an
//! update of the engine, for the next match. `ubo-4-0-6-2026-09-30` stays with that version.

use crate::{Changes, Game, Preset, RECOMMENDED};
use std::collections::BTreeMap;
pub use wusel_balance::{Balance, Family, KEY, find, unknown};

/// The balance behind a preset's id, and whether it stays with this version.
pub fn of(id: &str) -> Option<(&'static Balance, bool)> {
    let newest = Family::FOLLOWED.into_iter().find(|f| f.tag() == id).and_then(|f| wusel_balance::newest(Game::S4.name(), f));
    newest.map(|b| (b, false)).or_else(|| wusel_balance::all(Game::S4.name()).iter().find(|b| b.id() == id).map(|b| (b, true)))
}

pub fn preset(id: &str) -> Option<Preset> {
    of(id).map(|(b, _)| with(id.into(), b))
}

fn with(id: String, b: &Balance) -> Preset {
    let numbers = BTreeMap::from([(Game::S4.name().into(), Changes([(KEY.into(), b.number)].into()))]);
    Preset { id, custom: false, numbers, ..Preset::own("", RECOMMENDED) }
}

/// One of each kind that is played.
pub fn newest() -> impl Iterator<Item = Preset> {
    Family::PLAYED.into_iter().filter_map(|f| preset(f.tag()))
}

pub fn is_newest(b: &Balance) -> bool {
    Family::PLAYED.contains(&b.family) && wusel_balance::newest(Game::S4.name(), b.family).is_some_and(|n| n.number == b.number)
}

/// Every version that is offered, the newest of each kind first. What was only tried out is not among them;
/// [`of`] and [`preset`] know it all the same.
pub fn versions() -> impl Iterator<Item = Preset> {
    let all = |f| wusel_balance::all(Game::S4.name()).iter().rev().filter(move |b| b.family == f);
    Family::ALL.into_iter().filter(|f| !f.preview()).flat_map(all).map(|b| with(b.id(), b))
}

/// The balance that changed numbers of a game (`s4`) begin with, by the preset's list of them.
pub fn chosen(numbers: &BTreeMap<String, Changes>) -> Option<&'static Balance> {
    numbers.iter().find_map(|(game, c)| wusel_balance::chosen(game, c))
}

/// The changed numbers without the one that names the balance.
pub fn own_changes(changes: &Changes) -> usize {
    changes.0.keys().filter(|k| *k != KEY).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BUILTIN, OPTIONS, base_of, former, is_built_in, working, working_id};

    #[test]
    fn balances_are_presets_like_the_others() {
        assert_eq!(newest().map(|p| p.id).collect::<Vec<_>>(), ["ubo"]);
        assert_eq!(preset(crate::FIRST).map(|p| (p.base, p.custom)), Some((RECOMMENDED, false)), "a new installation begins with one of them");
        assert!(of("community").is_none() && versions().any(|p| of(&p.id).unwrap().0.family == Family::Community));
        let recommended = Preset::builtin(RECOMMENDED);
        for p in newest().chain(versions()) {
            let (b, stays) = of(&p.id).unwrap();
            assert_eq!(Preset::by_id(&p.id).as_ref(), Some(&p));
            assert!(!p.custom && is_built_in(&p.id) && !BUILTIN.contains(&p.id.as_str()));
            assert_eq!(stays, p.id != b.family.tag());
            assert!(stays || is_newest(b));
            assert_eq!(p.numbers(Game::S4).0, BTreeMap::from([(KEY.to_owned(), b.number)]));
            assert!(p.numbers(Game::S3).is_empty());
            assert!(OPTIONS.iter().filter(|o| o.in_presets()).all(|o| p.value(o) == recommended.value(o)));
            assert!(!p.has_rules_of(&recommended, &[Game::S4]) && p.has_rules_of(&recommended, &[Game::S2]));
            // a changed version of it knows where it comes from
            let id = working_id(&p.id);
            assert_eq!((working(&id), former(&format!("{id}-0000abcd"))), (Some(p.id.as_str()), Some(p.id.as_str())));
            assert_eq!((working(&p.id), former(&p.id), former(&id)), (None, None, None));
            assert!([&p.id, &id, &format!("{id}-0000abcd")].iter().all(|id| base_of(id) == Some(RECOMMENDED)));
        }
        // what was tried out is not offered, but who has it, or a match with it, keeps it
        assert!(newest().chain(versions()).all(|p| of(&p.id).unwrap().0.family != Family::UboTest));
        let tried = |b: &&Balance| b.family == Family::UboTest;
        let last = wusel_balance::all(Game::S4.name()).iter().rfind(tried).unwrap();
        for (id, number) in [("ubo-test".to_owned(), last.number)].into_iter().chain(wusel_balance::all(Game::S4.name()).iter().filter(tried).map(|b| (b.id(), b.number))) {
            let p = Preset::by_id(&id).unwrap_or_else(|| panic!("{id} is gone"));
            assert!(is_built_in(&id) && p.numbers(Game::S4).0 == BTreeMap::from([(KEY.to_owned(), number)]), "{id}");
            assert!(!is_newest(of(&id).unwrap().0), "its name says from when it is");
        }
        assert_eq!(of("ubo").unwrap().0.number, versions().next().map(|p| p.numbers(Game::S4).0[KEY]).unwrap());
    }
}
