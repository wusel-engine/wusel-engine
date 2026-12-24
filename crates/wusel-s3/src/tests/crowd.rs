// SPDX-License-Identifier: GPL-3.0-or-later

//! Far more players than the original has. More than 64 of them, since sets of players once were
//! words with a bit for each.

use super::*;

const ACROSS: i32 = 12;
const COUNT: i32 = ACROSS * 10;
const FAR: i32 = 56;

fn home(player: u8) -> Pos {
    at(i32::from(player) % ACROSS * FAR + FAR / 2, i32::from(player) / ACROSS * FAR + FAR / 2)
}

/// Everybody has a tower. The first and the last are a team.
fn crowd() -> State {
    let land = S3Ground::new(ACROSS * FAR, COUNT / ACROSS * FAR, 1, |_| Tile::default());
    let last = COUNT as u8 - 1;
    let player = |p: u8| Player::new(People::ALL[usize::from(p) % People::COUNT], if p == last { 0 } else { p });
    let options = Options { treaties: true, ..Default::default() };
    let mut s = State::new(land, (0..=last).map(player).collect(), options, 7);
    s.with(|w| (0..=last).for_each(|p| _ = settle(w, p, home(p))));
    s
}

#[test]
fn a_hundred_and_twenty_players() {
    let mut s = crowd();
    let last = COUNT as u8 - 1;
    run(&mut s, 6);
    check(&mut s);
    let sees = |s: &State, player, at| s.read().unwrap().view(player, at) == View::Visible;
    for player in 0..=last {
        assert_eq!(s.with(|w| w.g.owner(home(player))), Some(Some(player)));
        // everybody's sight is looked after, not only that of the first
        assert!(sees(&s, player, home(player)), "{player}");
        assert!(!s.players[usize::from(player)].lost);
        assert_eq!(s.read().unwrap().same_team(0, player), player == 0 || player == last);
    }
    // two with high numbers become friends, and nobody else does
    let (a, b) = (70, 102);
    assert!(!sees(&s, a, home(b)));
    s.apply(a, &Command::SetAlly { player: b, on: true }).unwrap();
    assert!(s.read().unwrap().offers_alliance(a, b) && !s.read().unwrap().offers_alliance(a, b - 64));
    s.apply(b, &Command::SetAlly { player: a, on: true }).unwrap();
    let friends: Vec<u8> = (0..=last).filter(|&p| s.read().unwrap().same_team(a, p)).collect();
    assert_eq!(friends, [a, b]);
    run(&mut s, 5);
    assert!(sees(&s, a, home(b)) && sees(&s, b, home(a)) && !sees(&s, a, home(b - 64)));
    // saved with everything, and it goes on alike
    let mut copy = State::load(&s.save()).unwrap();
    assert_eq!(copy.hash(), s.hash());
    run(&mut copy, 2);
    run(&mut s, 2);
    assert_eq!(copy.hash(), s.hash());
}

/// Who is left wins together, even if one is the first and the other the last of all.
#[test]
fn the_last_team_of_many() {
    let mut s = crowd();
    let last = COUNT as u8 - 1;
    run(&mut s, 6);
    s.with(|w| {
        for id in w.s.buildings.ids::<BuildingId>() {
            if w.s.buildings.get(id).is_some_and(|b| b.player != 0 && b.player != last) {
                w.destroy_building(id, None);
            }
        }
    });
    run(&mut s, 11);
    for player in 0..=last {
        let p = &s.players[usize::from(player)];
        assert_eq!((p.won, p.lost), if player == 0 || player == last { (true, false) } else { (false, true) }, "{player}");
    }
}
