use super::*;
use crate::ai::{self, Computer};
use crate::setup::{Device, Map};

/// A land with room everywhere but on a border and in a lake.
pub(super) fn spots(game: GameId, w: u16, h: u16) -> Spots {
    let wraps = matches!(game, GameId::S1 | GameId::S2 | GameId::Wl);
    let lake = |x: u16, y: u16| x.abs_diff(w / 2) < w / 8 && y.abs_diff(h / 2) < h / 8;
    let edge = |x: u16, y: u16| !wraps && (x < 8 || y < 8 || x + 8 >= w || y + 8 >= h);
    let room = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| !lake(x, y) && !edge(x, y));
    let squares = usize::from(w.div_ceil(SQUARE)) * usize::from(h.div_ceil(SQUARE));
    Spots { game, width: w, height: h, wraps, room: room.collect(), worth: vec![100; squares], own: vec![None; 12] }
}

/// The host's person on the first place, computer players on the others.
pub(super) fn setup(game: GameId, players: usize, teams: &[u8]) -> Setup {
    let map = Map { game, name: "Test".into(), checksum: 0 };
    let mut s = Setup::new(map, vec![None; players], "Host", GameId::ALL.to_vec());
    s.apply(0, Wish::Join { local: 0, name: "Host".into(), device: Device::Mouse });
    for n in 2..=players as u8 {
        let tribe = crate::setup::Tribe { game, number: 0 };
        s.places[usize::from(n) - 1].computer = Some(ai::stand_in(tribe).unwrap_or(Computer::new(ai::S4_OWN, 1)));
    }
    for (p, team) in s.places.iter_mut().zip(teams) {
        p.team = *team;
    }
    s.starts.kind = Kind::Free;
    s
}

pub(super) const GAMES: [(GameId, u16, u16); 5] =
    [(GameId::S1, 128, 128), (GameId::S2, 160, 128), (GameId::Wl, 128, 192), (GameId::S3, 384, 384), (GameId::S4, 448, 448)];

#[test]
fn everybody_gets_a_place() {
    for (game, w, h) in GAMES {
        let spots = spots(game, w, h);
        for players in [1, 2, 5, 8] {
            let mut s = setup(game, players, &[1, 1, 2, 2]);
            let mut again = s.clone();
            s.settle(&spots, 5).unwrap();
            for n in s.players() {
                let at = s.place(n).unwrap().at.unwrap();
                assert_eq!(s.may_start(&spots, n, at), Ok(()), "{game:?}: {n} of {players}");
                assert_eq!(s.nearest_start(&spots, n, at), Some(at));
            }
            again.settle(&spots, 5).unwrap();
            assert_eq!(s, again, "the same seed");
            let before = s.clone();
            s.settle(&spots, 6).unwrap();
            assert_eq!(s, before, "nobody has to move");
        }
        // far from each other
        let mut s = setup(game, 2, &[]);
        s.settle(&spots, 1).unwrap();
        let between = spots.distance(s.places[0].at.unwrap(), s.places[1].at.unwrap());
        assert!(between > u32::from(w.min(h)) / 3, "{game:?}: {between}");
    }
}

#[test]
fn too_narrow() {
    let spots = spots(GameId::S2, 64, 64);
    let mut s = setup(GameId::S2, 4, &[]);
    s.starts.apart = 500;
    s.settle(&spots, 1).unwrap();
    assert!((14..64).contains(&s.starts.apart), "{}", s.starts.apart);
    let nothing = Spots { room: vec![false; spots.room.len()], ..spots };
    let before = setup(GameId::S2, 4, &[]);
    let mut s = before.clone();
    assert!(s.settle(&nothing, 1).is_err());
    assert_eq!(s, before);
    assert_eq!(s.nearest_start(&nothing, 1, (3, 3)), None);
}

#[test]
fn why_not() {
    for (game, w, h) in GAMES {
        let spots = spots(game, w, h);
        let mut s = setup(game, 3, &[1, 1, 2]);
        assert_eq!(s.may_start(&spots, 1, (w / 2, h / 2)), Err(No::Room));
        assert_eq!(s.may_start(&spots, 1, (w, h)), Err(No::Room), "beyond the map");
        let corner = (w / 8, h / 8);
        s.places[1].at = Some(corner);
        assert_eq!(s.may_start(&spots, 1, (corner.0 + 3, corner.1)), Err(No::Near(2)));
        assert_eq!(s.may_start(&spots, 2, (corner.0 + 3, corner.1)), Ok(()), "his own place is not in his way");
        let near = s.nearest_start(&spots, 1, corner).unwrap();
        assert_eq!(spots.distance(near, corner), u32::from(home(game).apart));
        // the lake: out of it on the shortest way
        let shore = s.nearest_start(&spots, 1, (w / 2, h / 2)).unwrap();
        assert!(spots.has_room(shore) && spots.distance(shore, (w / 2, h / 2)) <= u32::from(w.max(h)) / 8 + 1);
        // areas
        s.starts.kind = Kind::Areas;
        s.starts.areas = vec![Area { team: 1, rect: Rect { left: 0, top: 0, width: w / 2, height: h } }];
        assert_eq!(s.may_start(&spots, 1, (w - w / 8, h / 8)), Err(No::Area));
        assert_eq!(s.may_start(&spots, 1, (w / 8, h - h / 8)), Ok(()));
        assert_eq!(s.may_start(&spots, 3, (w / 8, h - h / 8)), Err(No::Area), "land of the others");
        assert_eq!(s.may_start(&spots, 3, (w - w / 8, h / 8)), Ok(()), "without an area");
    }
}

/// Slow and simple against quick.
#[test]
fn the_nearest_is_the_nearest() {
    for (game, w, h) in [(GameId::S1, 64, 64), (GameId::S2, 64, 40), (GameId::S4, 80, 64)] {
        let spots = spots(game, w, h);
        let odd = |n: Node| (n.0 * 7 + n.1 * 13) % 11 == 0;
        for at in [(0, 0), (w - 1, h - 1), (w / 2, h / 2), (3, h - 2), (w - 2, 1)] {
            let all = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|n| spots.has_room(*n) && odd(*n));
            let slow = all.map(|n| (spots.distance(at, n), n)).min().map(|b| b.1);
            assert_eq!(spots.nearest(at, odd), slow, "{game:?} from {at:?}");
        }
    }
}

#[test]
fn rectangles_across_the_edges() {
    let around = Rect { left: 60, top: 60, width: 8, height: 8 };
    let s2 = spots(GameId::S2, 64, 64);
    for (node, inside) in [((61, 61), true), ((2, 62), true), ((1, 3), true), ((4, 62), false), ((63, 4), false), ((59, 0), false)] {
        assert_eq!(s2.inside(&around, node), inside, "{node:?}");
    }
    // a world of Settlers I goes on half a world to the side
    let s1 = spots(GameId::S1, 64, 64);
    assert!(s1.inside(&around, (62, 63)) && !s1.inside(&around, (62, 0)));
    assert!(s1.inside(&around, (30, 0)) && s1.inside(&around, (34, 3)));
    // here the land ends
    let s4 = spots(GameId::S4, 64, 64);
    assert!(s4.inside(&around, (62, 63)) && !s4.inside(&around, (2, 62)));
}

#[test]
fn areas_for_everybody() {
    for (game, w, h) in GAMES {
        let spots = spots(game, w, h);
        for (teams, count) in [(&[1u8, 1, 2, 2][..], 2), (&[1, 2, 3, 1, 2, 3], 3), (&[1, 2, 3, 4], 4), (&[1, 1, 0, 0, 0], 4), (&[0; 7], 7)] {
            let mut s = setup(game, teams.len(), teams);
            s.starts.kind = Kind::Areas;
            s.suggest_areas(&spots);
            let areas = s.starts.areas.clone();
            assert_eq!(areas.len(), count, "{game:?} {teams:?}");
            let room = |r: &Rect| (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|n| spots.has_room(*n) && spots.inside(r, *n)).count();
            let rooms: Vec<usize> = areas.iter().map(|a| room(&a.rect)).collect();
            let (least, most) = (rooms.iter().min().unwrap(), rooms.iter().max().unwrap());
            assert!(least * 2 > *most, "{game:?} {teams:?}: {rooms:?} {areas:?}");
            for y in 0..h {
                for x in 0..w {
                    assert!(areas.iter().filter(|a| spots.inside(&a.rect, (x, y))).count() <= 1, "two at {x}, {y}");
                }
            }
            s.settle(&spots, 3).unwrap();
            for n in s.players() {
                assert_eq!(s.may_start(&spots, n, s.place(n).unwrap().at.unwrap()), Ok(()));
            }
        }
    }
}

#[test]
fn secrets() {
    let spots = spots(GameId::S4, 448, 448);
    let mut s = setup(GameId::S4, 4, &[1, 2, 1, 2]);
    s.places[1].computer = None;
    s.add_machine(1, "Guest");
    s.apply(1, Wish::Join { local: 0, name: "Guest".into(), device: Device::Touch });
    s.add_machine(2, "Watches");
    s.settle(&spots, 9).unwrap();
    let seen = |s: &Setup, machine| s.seen_by(machine).places.iter().map(|p| p.at.is_some()).collect::<Vec<_>>();
    assert_eq!(seen(&s, 1), [true; 4]);
    s.starts.secret = true;
    assert_eq!(seen(&s, 0), [true, false, true, false]);
    assert_eq!(seen(&s, 1), [false, true, false, true]);
    assert_eq!(seen(&s, 2), [false; 4]);
}

#[test]
fn computers_first() {
    let spots = spots(GameId::S2, 128, 128);
    let mut s = setup(GameId::S2, 4, &[]);
    s.settle_computers(&spots, 2).unwrap();
    assert_eq!(s.places.iter().map(|p| p.at.is_some()).collect::<Vec<_>>(), [false, true, true, true]);
    let theirs = s.places[1..].to_vec();
    s.settle(&spots, 3).unwrap();
    assert!(s.places[0].at.is_some() && s.places[1..] == theirs);
}
