// SPDX-License-Identifier: GPL-3.0-or-later

//! The cheats of the originals: only where the match allows them, the same for everybody who
//! follows the orders, and kept in savegames.

use wusel_match::cheats::Trick;
use wusel_match::{GameId, Match, Order, Rulebook, files};
use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};

fn s2() -> Match {
    let land = S2Ground::flat(Size::new(96, 96), Surface::MEADOW);
    let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
    let mut state = State::new(Land::S2(land), &players, Settings::default()).unwrap();
    state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
    state.into()
}

fn order(player: u8, trick: Trick) -> (u8, Order) {
    (player, Order::Cheat(trick))
}

fn headquarters(m: &Match, player: u8) -> usize {
    let g = m.s2().unwrap();
    let at = Pt::new(80, 80);
    usize::from(g.world.owner(at) == player)
}

const FAR: Trick = Trick::Headquarters { at: [80, 80] };

#[test]
fn nothing_happens_where_they_are_not_allowed() {
    let (mut quiet, mut m) = (s2(), s2());
    for t in 0..40 {
        quiet.step(&[]);
        m.step(&if t % 10 == 5 { vec![order(1, Trick::Switch(true)), order(1, Trick::Sight(true)), order(1, FAR)] } else { vec![] });
    }
    assert_eq!(quiet.state_hash(), m.state_hash());
    assert!(!m.cheats().used() && !m.cheats().on(1) && !m.cheats().sees_all(1));
}

#[test]
fn alone_they_work_once_they_are_on() {
    let mut m = s2();
    m.play_alone(true);
    m.step(&[order(1, FAR), order(1, Trick::Sight(true))]);
    assert_eq!((headquarters(&m, 1), m.cheats().sees_all(1), m.cheats().used()), (0, false, false), "they were not on");
    m.step(&[order(1, Trick::Switch(true))]);
    m.step(&[order(1, FAR), order(1, Trick::Sight(true)), order(2, Trick::Sight(true))]);
    assert_eq!((headquarters(&m, 1), m.cheats().sees_all(1), m.cheats().sees_all(2)), (1, true, false));
    // nobody (the game itself) has no cheats, and there is no third player
    m.step(&[order(0, Trick::Switch(true)), order(3, Trick::Switch(true))]);
    assert!(!m.cheats().on(3));

    // somebody who does the same has the same
    let mut again = s2();
    again.play_alone(true);
    again.step(&[]);
    let without = again.state_hash();
    again.step(&[order(1, Trick::Switch(true))]);
    again.step(&[order(1, FAR), order(1, Trick::Sight(true))]);
    again.step(&[]);
    assert_eq!(again.state_hash(), m.state_hash());
    assert_ne!(again.state_hash(), without);

    // switched off, nothing can be done, but the match remembers
    m.step(&[order(1, Trick::Switch(false))]);
    m.step(&[order(1, Trick::Headquarters { at: [16, 80] })]);
    assert_eq!(m.s2().unwrap().world.owner(Pt::new(16, 80)), 0);
    assert!(m.cheats().used() && !m.cheats().on(1));
}

/// The debug view shows somebody else's things: that is noted wherever cheats are allowed, and
/// does nothing else.
#[test]
fn looking_at_others_is_noted() {
    let look = || vec![order(1, Trick::Look)];
    let (mut quiet, mut m) = (s2(), s2());
    quiet.step(&[]);
    m.step(&look());
    assert_eq!((m.state_hash(), m.cheats().used()), (quiet.state_hash(), false), "nobody has agreed on it");
    m.agree_on_cheats(true);
    m.step(&look());
    assert_eq!((m.cheats().used(), m.cheats().on(1), m.cheats().sees_all(1)), (true, false, false));
    quiet.step(&[]);
    assert_eq!(m.s2().unwrap().hash(), quiet.s2().unwrap().hash());
    let mut alone = s2();
    alone.play_alone(true);
    alone.step(&look());
    assert!(alone.cheats().used());
}

#[test]
fn savegames_keep_them() {
    let mut m = s2();
    m.play_alone(true);
    m.step(&[order(1, Trick::Switch(true))]);
    m.step(&[order(1, Trick::Sight(true))]);
    let mut b = Match::from_bytes(&m.to_bytes(), &Rulebook::default()).unwrap();
    assert_eq!((b.cheats(), b.state_hash()), (m.cheats(), m.state_hash()));
    for m in [&mut m, &mut b] {
        m.step(&[order(1, FAR)]);
        assert_eq!(headquarters(m, 1), 1);
    }
    assert_eq!(b.state_hash(), m.state_hash());

    // it goes on over the network: they are over, but it still does not count
    b.play_alone(false);
    let before = b.s2().unwrap().hash();
    b.step(&[order(1, Trick::Switch(true)), order(1, Trick::Sight(true))]);
    assert!(b.cheats().used() && !b.cheats().on(1) && !b.cheats().sees_all(1));
    assert_ne!(before, 0);

    // the rules of the match stay with it, too
    let mut c = s2();
    c.agree_on_cheats(true);
    let mut c = Match::from_bytes(&c.to_bytes(), &Rulebook::default()).unwrap();
    c.play_alone(false);
    c.step(&[order(2, Trick::Switch(true))]);
    assert!(c.cheats().is_rule() && c.cheats().on(2) && !c.cheats().on(1));
}

/// Settlers IV (with the installed game only): a line for the script, and the end.
#[test]
fn lines_and_victory() {
    use wusel_formats::map::MapFile;
    use wusel_game::{game::Game, rules::Rules};
    let Some(dir) = files::folder(GameId::S4) else { return };
    let rules = std::sync::Arc::new(Rules::load(&dir, true).unwrap());
    let map = MapFile::open(&dir.join("Map/Multiplayer/Marathon.map")).unwrap();
    let mut m: Match = Game::from_map(&map, rules).unwrap().into();
    m.play_alone(true);
    for _ in 0..20 {
        m.step(&[]);
    }
    let at = {
        let g = m.s4().unwrap();
        g.entities.iter().find(|e| e.alive && e.owner == 1).unwrap().pos
    };
    let line = format!("Settlers.AddSettlers({}, {}, 1, 1, 7)", at.x, at.y);
    let count = |m: &Match| m.s4().unwrap().entities.iter().filter(|e| e.alive && e.owner == 1).count();
    let before = count(&m);
    m.step(&[order(1, Trick::Script(line.clone()))]);
    assert_eq!(count(&m), before, "they were not on");
    m.step(&[order(1, Trick::Switch(true))]);
    m.step(&[order(1, Trick::Script(line))]);
    assert_eq!(count(&m), before + 7);
    // a mistake and a line without an end harm nobody
    m.step(&[order(1, Trick::Script("Settlers.(".into())), order(1, Trick::Script("while 1 do end".into()))]);
    m.step(&[order(1, Trick::Win)]);
    for _ in 0..40 {
        m.step(&[]);
    }
    assert!(m.s4().unwrap().mil.winner.is_some(), "nobody has won");
}
