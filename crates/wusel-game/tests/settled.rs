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

#[test]
fn everybody_begins_with_a_quarter_of_the_strength() {
    let begin = |quarter: bool, players: usize| match_of(&vec![0; players], Tweaks { quarter_strength: quarter, ..Tweaks::default() });
    let first = |g: &Game| g.strength_parts(1).unwrap()[0];
    for players in 2..=8 {
        let Some(g) = begin(true, players) else { return };
        assert_eq!(first(&g), 64, "{players} players");
        let Some(g) = begin(false, players) else { return };
        assert_eq!(first(&g), 768 / (players as i32 + 4), "{players} players, as before");
    }
    // What is built counts on top of it, and soldiers fight with it.
    let (Some(mut new), Some(mut old)) = (begin(true, 2), begin(false, 2)) else { return };
    for g in [&mut new, &mut old] {
        g.step(&[]);
    }
    assert!(new.offence(1) < old.offence(1), "{} and {}", new.offence(1), old.offence(1));
    let made_of: i32 = new.strength_parts(1).unwrap().iter().sum();
    assert!((new.offence(1) - made_of).abs() <= 2, "{} is {made_of}", new.offence(1));
    // A map that says itself how strong somebody is means the same as before.
    for percent in [10, 40, 100, 150] {
        for g in [&mut new, &mut old] {
            g.mil.players[0].strength_override = percent;
            g.recompute_strength();
        }
        assert_eq!((new.offence(1), new.defence(1)), (old.offence(1), old.defence(1)), "{percent} %");
    }
}
