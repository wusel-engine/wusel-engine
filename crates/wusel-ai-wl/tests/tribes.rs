// SPDX-License-Identifier: GPL-3.0-or-later

//! The Steward builds up a town with every tribe. Needs the data files of Widelands
//! (`WUSEL_DATA_WL`); without them there is nothing to test.

use std::path::PathBuf;
use wusel_match::ai::{Computer, Crew};
use wusel_match::setup::{MapData, Setup, Tribe, WL_TRIBES};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_wl::STEP_MS;
use wusel_wl::state::What;

const MINUTE: u32 = 60_000 / STEP_MS;

fn map() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("WUSEL_DATA_WL")?).join("maps/Crater.wmf");
    path.exists().then_some(path)
}

fn begin(tribes: [Option<u8>; 2], seed: u64) -> Option<Match> {
    let path = map()?;
    let data = MapData::open(GameId::Wl, &path).expect("the map opens");
    let mut setup = Setup::for_map(&data, "Crater", "test", vec![GameId::Wl]).expect("a setup");
    for (place, tribe) in setup.places.iter_mut().zip(tribes) {
        place.closed = tribe.is_none();
        place.tribe = tribe.map(|number| Tribe { game: GameId::Wl, number });
        place.computer = tribe.map(|_| Computer::new("wl-steward", 3));
    }
    Some(setup.begin(&data, Some(&path), &Rulebook::default(), seed).expect("the match begins"))
}

fn play(m: &mut Match, crew: &mut Crew, minutes: u32) -> usize {
    let mut refused = 0;
    let mut orders: Vec<(u8, Order)> = Vec::new();
    for _ in 0..minutes * MINUTE {
        let tick = m.tick();
        m.step(&orders);
        refused += m.refused(tick).count();
        orders = crew.think(m);
    }
    refused
}

#[test]
fn every_tribe_grows() {
    wusel_ai_wl::register();
    std::thread::scope(|s| {
        for tribe in 0..WL_TRIBES.len() as u8 {
            s.spawn(move || {
                let Some(mut m) = begin([Some(tribe), None], 7) else { return };
                let mut crew = Crew::default();
                let refused = play(&mut m, &mut crew, 25);
                let plans = crew.plans(1, &m).unwrap();
                assert!(plans.iter().any(|l| l.starts_with("wants")) && plans.iter().any(|l| l.contains(" attacks")), "{plans:?}");
                let state = m.wl().expect("a match of Widelands");
                let done = state.things().filter(|(id, _)| state.as_building(*id).is_some_and(|b| b.site().is_none())).count();
                let made: u32 = state.players[1].produced.iter().sum();
                let name = WL_TRIBES[usize::from(tribe)];
                assert!(done >= 20, "{name}: only {done} houses");
                assert!(made >= 80, "{name}: only {made} goods");
                assert!(refused <= 3, "{name}: {refused} orders were not possible");
            });
        }
    });
}

/// All machines of a network game have to think the same, also after loading.
#[test]
fn thinks_the_same_again() {
    wusel_ai_wl::register();
    let Some(mut a) = begin([Some(0), Some(3)], 11) else { return };
    let mut b = begin([Some(0), Some(3)], 11).expect("the same");
    let (mut x, mut y) = (Crew::default(), Crew::default());
    for minute in 1..=6 {
        play(&mut a, &mut x, 1);
        play(&mut b, &mut y, 1);
        assert_eq!(a.state_hash(), b.state_hash(), "minute {minute}");
    }
    assert_eq!(x.to_bytes(), y.to_bytes(), "what they remember");
}

/// Nobody looks through the whole map and at everybody's things: what is found instead is the same.
#[test]
fn own_things_and_land_are_found_without_the_others() {
    wusel_ai_wl::register();
    let Some(mut m) = begin([Some(1), Some(2)], 5) else { return };
    let mut crew = Crew::default();
    for minute in 0..15 {
        play(&mut m, &mut crew, 1);
        let s = m.wl().expect("a match of Widelands");
        for player in 1..=2 {
            let own = s.things().filter(|(_, t)| t.owner == player && matches!(t.what, What::Flag(_) | What::Building(_)));
            let own: Vec<_> = own.map(|t| t.0.number).collect();
            let found: Vec<_> = s.flags_and_buildings(player).iter().map(|t| t.0.number).collect();
            assert!(own.len() > 1 && own == found, "minute {minute}, player {player}: {} things, {} found", own.len(), found.len());
            let land: Vec<_> = s.ground.size.points().filter(|p| s.ground[*p].owner == player).collect();
            assert!(land == s.land_of(player).collect::<Vec<_>>(), "minute {minute}, player {player}: {} nodes", land.len());
        }
    }
}
