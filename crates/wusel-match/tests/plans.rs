// SPDX-License-Identifier: GPL-3.0-or-later

//! What the debug view tells about the computer player that is a part of the rules of Settlers IV
//! (with the installed game only).

use wusel_formats::map::MapFile;
use wusel_game::{game::Game, rules::Rules};
use wusel_match::ai::{Computer, S4_OWN};
use wusel_match::{GameId, Match, files};

#[test]
fn the_own_computer_player_tells_its_plans() {
    let Some(dir) = files::folder(GameId::S4) else { return };
    let rules = std::sync::Arc::new(Rules::load(&dir, false).unwrap());
    let map = MapFile::open(&dir.join("Map/Multiplayer/Marathon.map")).unwrap();
    let mut m: Match = Game::from_map(&map, rules).unwrap().into();
    m.set_computer(1, Some(Computer::new(S4_OWN, 3)));
    let before = m.state_hash();
    assert_eq!(m.own_plans(2), Vec::<String>::new(), "people play there");
    let (mut looks, mut sites) = (0, 0);
    for _ in 0..40 {
        for _ in 0..200 {
            m.step(&[]);
        }
        let hash = m.state_hash();
        let plans = m.own_plans(1);
        assert!(plans[0].starts_with("base ("), "{plans:?}");
        looks += usize::from(plans.iter().any(|l| l.starts_with("looks for places") || l.starts_with("planned: ")));
        sites += m.sites(1).len();
        assert_eq!(m.state_hash(), hash);
    }
    assert!(looks > 0 && sites > 0, "{looks} {sites}: {:?}", m.own_plans(1));
    assert_ne!(before, m.state_hash());
    // by the names of the game's own files
    assert!(m.sites(1).iter().all(|s| s.chars().next().unwrap().is_ascii_uppercase()), "{:?}", m.sites(1));
}
