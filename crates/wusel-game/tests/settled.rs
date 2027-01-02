//! Rules of a new match that nobody is asked about (`Tweaks`): with them, and as it was in matches
//! from before. They skip silently when the game data is not installed.
use std::sync::{Arc, OnceLock};
use wusel_formats::install;
use wusel_game::entity::{Id, Site};
use wusel_game::game::{Command, Game, Tweaks};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::fight_part;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};
use wusel_game::world::{EARTH_BUILT, cost, ground};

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

/// A place for a building of player 1.
fn place_for(g: &Game, btype: u16) -> Pos {
    let start = g.players[0].start;
    let near = Spiral::get().up_to(50).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
    near.into_iter().find(|&p| g.check_build(1, btype, p).is_some()).expect("a place for it")
}

/// The rest of the rule is tested where the ground is (`world.rs`).
#[test]
fn earth_under_buildings_stays_as_long_as_they() {
    let Some(mut g) = match_of(&[0, 0], Tweaks { lasting_ground: true, ..Tweaks::default() }) else { return };
    g.step(&[]);
    assert_eq!(g.world.kept.len(), g.world.cells());
    let at = place_for(&g, 1);
    let hut = g.place_site(1, 1, at).expect("a site");
    let earth: Vec<usize> = g.ground_of(hut).into_iter().map(|c| g.world.idx(c)).filter(|&i| g.world.ground[i] == ground::DUSTY_PATH).collect();
    assert!(!earth.is_empty() && earth.iter().all(|&i| g.world.kept[i] == EARTH_BUILT));
    // (each cell has its turn once in 2000 ticks)
    let wait = |g: &mut Game, turns: usize| (0..2000 * turns).for_each(|_| drop(g.step(&[])));
    wait(&mut g, 2);
    assert!(earth.iter().all(|&i| g.world.kept[i] == EARTH_BUILT && g.world.ground[i] != ground::GRASS));
    g.demolish(hut, true);
    wait(&mut g, 1);
    assert!(earth.iter().all(|&i| g.world.kept[i] == 0));
    wait(&mut g, 5);
    // (somebody may walk there, and a pile may lie there by now)
    let grass = earth.iter().filter(|&&i| g.world.ground[i] == ground::GRASS).count();
    assert!(2 * grass > earth.len(), "{grass} of {}", earth.len());
}

/// Only the ground of a site is levelled: nothing is brought and nobody builds until its owner wants
/// the house after all.
#[test]
fn a_site_can_be_levelled_first() {
    const HUT: u16 = 1;
    let uneven = |g: &mut Game| -> Id {
        let start = g.players[0].start;
        let mut near = Spiral::get().up_to(50).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
        let at = near.find(|&p| g.check_build(1, HUT, p).is_some_and(|c| c.cost > 1)).expect("an uneven place");
        g.place_site(1, HUT, at).expect("a site")
    };
    let site = |g: &Game, id: Id| -> Option<Site> { g.entities.building(id).expect("it stands").site.clone() };
    let there = |g: &Game, s: &Site| -> u32 { s.piles.iter().filter_map(|&p| g.entities.pile(p)).map(|p| u32::from(p.amount + p.coming)).sum() };
    let wants = |g: &Game, id: Id| site(g, id).unwrap().only_level;
    // In a match from before the order does nothing.
    let Some(mut old) = match_of(&[0, 0], Tweaks::default()) else { return };
    let id = uneven(&mut old);
    old.step(&[(1, Command::LevelOnly { id, on: true })]);
    assert!(!wants(&old, id) && !old.can_only_level(id));

    let Some(mut g) = match_of(&[0, 0], Tweaks { level_first: true, ..Tweaks::default() }) else { return };
    let id = uneven(&mut g);
    assert!(g.can_only_level(id));
    g.step(&[(1, Command::LevelOnly { id, on: true })]);
    g.step(&[(2, Command::LevelOnly { id, on: false })]);
    assert!(wants(&g, id), "another player turned it off");
    let level = (0..20_000).any(|_| {
        g.step(&[]);
        site(&g, id).unwrap().stage == 4
    });
    assert!(level, "nobody levels it");
    for _ in 0..2000 {
        g.step(&[]);
        let s = site(&g, id).unwrap();
        assert_eq!((s.stage, s.level_left, there(&g, &s), s.builders.len()), (4, 0, 0, 0));
        assert!(!g.requests.iter().flatten().any(|&b| b == id));
    }
    // After all; and then there is nothing left to level first.
    g.step(&[(1, Command::LevelOnly { id, on: false })]);
    g.step(&[(1, Command::LevelOnly { id, on: true })]);
    assert!(!wants(&g, id));
    let built = (0..20_000).any(|_| {
        g.step(&[]);
        site(&g, id).is_none()
    });
    assert!(built, "nobody builds it");
}
