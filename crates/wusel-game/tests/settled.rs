//! Rules of a new match that nobody is asked about (`Tweaks`): with them, and as it was in matches
//! from before. They skip silently when the game data is not installed.
use std::sync::{Arc, OnceLock};
use wusel_formats::install;
use wusel_game::game::{Game, Tweaks};
use wusel_game::military::fight_part;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const ARCHERS: [u16; 3] = [32, 33, 34];

/// None: the game is not here.
fn rules() -> Option<Arc<Rules>> {
    static R: OnceLock<Option<Arc<Rules>>> = OnceLock::new();
    R.get_or_init(|| Some(Arc::new(Rules::load(&install::find()?, false).expect("the game's files")))).clone()
}

/// A match of people on a random map.
fn match_of(tribes: &[u8], tweaks: Tweaks) -> Option<Game> {
    let players = tribes.len().max(2);
    let p = Params { seed: 7, size: 256.max(64 * players as u32), players: players as u32, ..Params::default() };
    let map = map_for_path(std::path::Path::new(&name_of(&p))).expect("a random map");
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 3;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind: 1 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    let mut g = Game::from_map_with(&map, rules()?, setup).expect("a match");
    g.tweaks = tweaks;
    Some(g)
}

#[test]
fn archers_of_all_tribes_shoot_equally_fast() {
    let ticks = |alike: bool, tribe: u8, stype: u16| {
        let g = match_of(&[0, 0], Tweaks { archers_alike: alike, ..Tweaks::default() })?;
        Some(g.attack_frames(tribe, stype, fight_part(stype, false), 0).1)
    };
    let Some(romans) = ticks(false, 0, 32) else { return };
    for tribe in [0, 1, 2, 4] {
        for stype in ARCHERS {
            assert_eq!(ticks(true, tribe, stype), Some(romans), "tribe {tribe}, {stype}");
        }
    }
    assert_eq!(ticks(true, 3, 32), Some(romans), "the Dark Tribe");
    // As before: everybody as long as his pictures last.
    assert_ne!(ticks(false, 2, 32), Some(romans), "Mayas in the original");
    assert_ne!(ticks(false, 3, 32), Some(romans), "the Dark Tribe in the original");
    // Who strikes does it as before.
    let sword = |alike: bool| {
        let g = match_of(&[0, 0], Tweaks { archers_alike: alike, ..Tweaks::default() })?;
        Some([0, 1, 2, 4].map(|tribe| g.attack_frames(tribe, 29, fight_part(29, false), 0).1))
    };
    assert_eq!(sword(true), sword(false));
}
