// SPDX-License-Identifier: GPL-3.0-or-later

//! A hundred players and more in every game: nobody shares the land, the colours of the sums or
//! the orders of somebody whose number is much smaller. A game without files is skipped.

use crate::common;
use common::{crowd, first_house};
use std::collections::BTreeSet;
use wusel_match::ai::Crew;
use wusel_match::{GameId, Match};

/// `players` play for `ticks` ticks on two machines, one of which loads the match in between.
fn play(game: GameId, players: usize, size: u16, ticks: u32) -> Option<Match> {
    let crowd = crowd(game, players, size)?;
    let mut a = crowd.begin(7);
    let mut b = Match::from_bytes(&a.to_bytes(), &crowd.book).unwrap();
    assert_eq!(usize::from(a.players()), players, "{game:?}");
    assert_eq!(a.state_hash(), b.state_hash(), "{game:?}: just loaded");
    let homes: BTreeSet<_> = (1..=a.players()).map(|n| first_house(&a, n).unwrap_or_else(|| panic!("{game:?}: player {n} has nothing"))).collect();
    assert_eq!(homes.len(), players, "{game:?}: everybody at a place of his own");
    let (mut crew, mut busy) = (Crew::default(), BTreeSet::new());
    for tick in 0..ticks {
        let orders = crew.think(&a);
        busy.extend(orders.iter().map(|o| o.0));
        a.step(&orders);
        b.step(&orders);
        if tick == ticks / 2 {
            assert_eq!(a.state_hash(), b.state_hash(), "{game:?}: tick {tick}");
            b = Match::from_bytes(&b.to_bytes(), &crowd.book).unwrap();
        }
    }
    assert_eq!(a.state_hash(), b.state_hash(), "{game:?}");
    let lost: Vec<u8> = (1..=a.players()).filter(|&n| a.defeated(n)).collect();
    assert!(lost.is_empty(), "{game:?}: nobody can have lost yet, but {lost:?}");
    assert!((1..=a.players()).all(|n| !a.won(n)), "{game:?}: somebody has won");
    println!("{game:?}: {players} players, {} of them gave orders, {} bytes", busy.len(), a.to_bytes().len());
    Some(a)
}

#[test]
fn settlers_1() {
    play(GameId::S1, 100, 512, 1200);
}

#[test]
fn settlers_2() {
    play(GameId::S2, 100, 256, 1200);
}

#[test]
fn settlers_3() {
    play(GameId::S3, 100, 768, 1200);
}

#[test]
fn settlers_4() {
    let Some(m) = play(GameId::S4, 100, 768, 1200) else { return };
    // the land belongs to the one whose tower stands there, whatever the number
    let g = m.s4().unwrap();
    for n in 1..=m.players() {
        let at = first_house(&m, n).unwrap();
        assert_eq!(g.world.owner_at(wusel_game::grid::Pos::new(at.0.into(), at.1.into())), n, "player {n} at {at:?}");
    }
}

#[test]
fn widelands() {
    play(GameId::Wl, 100, 512, 1200);
}

/// As many as the byte of a player's number holds.
#[test]
fn as_many_as_there_are_numbers() {
    // (one land of 1024 x 1024 has room for some 150 in III and IV)
    for (game, size) in [(GameId::S1, 512), (GameId::S2, 512), (GameId::Wl, 512), (GameId::S3, 1536), (GameId::S4, 1536)] {
        let Some(crowd) = crowd(game, wusel_match::MOST_PLAYERS, size) else { continue };
        let mut m = crowd.begin(3);
        assert_eq!(usize::from(m.players()), wusel_match::MOST_PLAYERS);
        for _ in 0..40 {
            m.step(&[]);
        }
        assert!((1..=m.players()).all(|n| first_house(&m, n).is_some() && !m.defeated(n)), "{game:?}");
        // (never the match, its bytes and the loaded one at once: what each player knows of the land
        // takes hundreds of megabytes)
        let (hash, bytes) = (m.state_hash(), m.to_bytes());
        drop(m);
        let again = Match::from_bytes(&bytes, &crowd.book).unwrap();
        drop(bytes);
        assert_eq!(hash, again.state_hash(), "{game:?}");
    }
}
