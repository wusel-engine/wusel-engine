// SPDX-License-Identifier: GPL-3.0-or-later

//! The picture of the bracket: nothing over each other, everything there, lines where somebody goes.

use crate::play::{Dice, cup, formats, play};
use wusel_cup::{
    board::{Shape, Title},
    *,
};

#[test]
fn every_duel_has_a_place_of_its_own() {
    for format in formats() {
        for n in 2..=MOST {
            if n > 24 && matches!(format, Format::Round { .. }) {
                continue;
            }
            let c = cup(Rules { format, ..Rules::default() }, n, 1);
            for shape in [Shape::Long, Shape::Mirror] {
                let b = c.board(shape);
                let what = format!("{format:?} {n} {shape:?}");
                let real: Vec<No> = (0..c.duels.len() as No).filter(|n| !c.duel(*n).unwrap().part.is_table() && c.is_real(*n)).collect();
                assert_eq!(b.spots.len(), real.len(), "{what}");
                assert!(real.iter().all(|n| b.spot(*n).is_some()), "{what}");
                for (k, s) in b.spots.iter().enumerate() {
                    assert!(s.x >= 0.0 && s.x < b.wide && s.y >= 0.0 && s.y <= b.high - 0.99, "{what}: {s:?}");
                    for t in &b.spots[..k] {
                        assert!(s.x != t.x || (s.y - t.y).abs() > 0.99, "{what}: {s:?} on {t:?}");
                    }
                }
                for l in &b.lines {
                    let (from, to) = (b.spot(l.from).unwrap(), b.spot(l.to).unwrap());
                    assert!(from.x != to.x, "{what}: {l:?}");
                    assert!(shape == Shape::Mirror || from.x < to.x, "{what}: {l:?}");
                }
                // no name of a round stands on a duel or on another name
                for (k, h) in b.heads.iter().enumerate() {
                    assert!(b.heads[..k].iter().all(|g| g.x != h.x || (g.y - h.y).abs() > 0.99), "{what}: {h:?}");
                }
                assert!(b.wide <= 20.0 && b.high <= MOST as f32 + 2.0, "{what}: {} x {}", b.wide, b.high);
            }
        }
    }
}

#[test]
fn rounds_have_names() {
    let c = cup(Rules::default(), 13, 1);
    let b = c.board(Shape::Long);
    let titles: Vec<Title> = b.heads.iter().map(|h| h.title).collect();
    assert!([Title::Last(16), Title::Quarter, Title::Semi, Title::Final, Title::Third].iter().all(|t| titles.contains(t)) && titles.len() == 5, "{titles:?}");
    // five first duels, and three people who begin later
    assert_eq!(b.heads.iter().find(|h| h.title == Title::Last(16)).unwrap().x, 0.0);
    let c = cup(Rules { format: Format::Double, ..Rules::default() }, 8, 1);
    let titles: Vec<Title> = c.board(Shape::Long).heads.iter().map(|h| h.title).collect();
    for t in [Title::Upper(1), Title::Upper(2), Title::UpperFinal, Title::Lower(1), Title::Lower(3), Title::LowerFinal, Title::Final, Title::Decider] {
        assert!(titles.contains(&t), "{t:?} in {titles:?}");
    }
}

/// The final is in the middle and both semifinals beside it at the same height.
#[test]
fn a_bracket_from_both_sides() {
    for n in 4..=MOST {
        let c = cup(Rules::default(), n, 1);
        let b = c.board(Shape::Mirror);
        let last = b.heads.iter().find(|h| h.title == Title::Final).unwrap();
        let semis: Vec<_> = b.spots.iter().filter(|s| c.title(s.no) == Title::Semi).collect();
        assert_eq!((semis[0].y, semis[1].y), (last.y, last.y), "{n}");
        assert_eq!((semis[0].x + semis[1].x) / 2.0, last.x, "{n}");
    }
}

/// What a line says is what happens: the winner is on that side.
#[test]
fn lines_lead_to_where_the_winner_goes() {
    for format in formats() {
        for n in 2..=20 {
            let mut c = cup(Rules { format, ..Rules::default() }, n, 1);
            let mut dice = Dice(n as u64);
            play(&mut c, |_, _| Some(dice.below(2) as u8));
            for l in c.board(Shape::Long).lines {
                if c.now(l.to).end != End::Void && c.duel(l.to).unwrap().only.is_none() {
                    assert_eq!(c.now(l.from).winner(), c.now(l.to).sides[usize::from(l.side)], "{format:?} {n}: {l:?}");
                }
            }
            // the way of somebody is what they have played
            for who in 0..n as Who {
                let way = c.way(who);
                assert!(!way.is_empty() && way.iter().all(|no| c.side_of(*no, who).is_some()));
                assert_eq!(c.next_of(who), None, "it is over");
            }
        }
    }
}
