//! The Dark Tribe as a tribe of its own (`Tweaks::dark_full`): the temple it
//! must not lose, farms, slaves, gardeners, its fighters and its manakopter.

use crate::numbers::{changed, rules};
use std::sync::Arc;
use wusel_formats::install;
use wusel_game::dark::{self, bt, full, play, set};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::Game;
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const DARK: u8 = 1;
const ROMANS: u8 = 2;

/// A free game of these tribes on a map for several, everybody of `kind`
/// (1 people, 2 and 3 computers).
fn free_game(rules: Arc<Rules>, tribes: &[u8], kind: u8, full: bool) -> Option<Game> {
    let map = wusel_game::randmap::open_map(&install::find()?.join("Map/Multiplayer/Rush Me.map")).ok()?;
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 2;
    setup.dark_full = full;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    Some(Game::from_map_with(&map, rules, setup).unwrap())
}

fn houses(g: &Game, player: u8, btype: u16) -> Vec<Id> {
    let is = |k: &Kind| matches!(k, Kind::Building(b) if b.btype == btype);
    g.entities.iter().filter(|e| e.alive && e.owner == player && is(&e.kind)).map(|e| e.id).collect()
}

#[test]
fn what_it_costs_can_be_changed() {
    let Some(rules) = rules() else { return };
    let rules = changed(&rules, &[("3/slave.played.mana", 7), ("3/mushroomfarm.played.mana", 31), ("3/manacopter.played.mana", 200)]);
    let Some(g) = free_game(rules, &[3, 0], 1, true) else { return };
    assert!(g.dark_full(DARK) && g.dark_playable(DARK) && !g.dark_full(ROMANS));
    assert_eq!(g.dark_unit_price(DARK, dark::SLAVE), Some((7, 28)));
    assert_eq!(g.dark_unit_price(DARK, dark::DARK_GARDENER), Some((100, 42)));
    assert_eq!((g.dark_price(DARK, bt::MUSHROOM_FARM), g.dark_price(DARK, bt::KOPTER_HALL), g.dark_price(DARK, bt::FORTRESS)), (31, 100, 150));
    assert_eq!(g.kopter_requirements(DARK), (0, 0, 200));
    assert!(full::UNITS.iter().all(|&u| g.dark_makes(DARK, u, bt::DARK_TEMPLE) && g.dark_makes(DARK, u, bt::FORTRESS)));
    assert_eq!(g.dark_menu(DARK), set::FULL_MENU);
}

#[test]
fn matches_from_before_keep_their_towers() {
    let Some(rules) = rules() else { return };
    let Some(g) = free_game(rules, &[3, 0], 1, false) else { return };
    assert!(g.dark_playable(DARK) && !g.dark_full(DARK));
    assert_eq!((houses(&g, DARK, set::TEMPLE).len(), houses(&g, DARK, bt::DARK_TEMPLE).len()), (1, 0));
    assert_eq!(g.dark_unit_price(DARK, dark::BOWMAN), play::unit_price(dark::BOWMAN));
    assert_eq!(g.dark_price(DARK, set::TOWER), set::house(set::TOWER).unwrap().mana);
    assert!(g.dark_may_build(DARK, set::CAMP) && !g.dark_may_build(DARK, bt::DARK_TEMPLE));
}
