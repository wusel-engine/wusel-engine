// SPDX-License-Identifier: MIT OR Apache-2.0

//! Whole cups of every kind and size, played by people of whom it is known how strong they are.

use std::collections::{HashMap, HashSet};
use kit_cup::*;

/// Chance for the tests.
pub struct Dice(pub u64);

impl Dice {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 8) % n
    }
}

pub fn formats() -> Vec<Format> {
    vec![
        Format::Single,
        Format::Double,
        Format::Round { twice: false },
        Format::Round { twice: true },
        Format::Swiss { rounds: 0, top: 0 },
        Format::Swiss { rounds: 0, top: 8 },
        Format::Groups { size: 4, on: 2, twice: false, double: false },
        Format::Groups { size: 4, on: 2, twice: false, double: true },
        Format::Groups { size: 5, on: 3, twice: true, double: false },
        Format::Groups { size: 3, on: 1, twice: false, double: false },
    ]
}

/// A cup of so many, the first one is the best.
pub fn cup(rules: Rules, n: usize, seed: u64) -> Cup {
    let mut c = Cup::new("Cup", rules, seed);
    for k in 0..n {
        c.sign_up(Entry { seed: Some(k as u16 + 1), ..Entry::one(&format!("P{}", k + 1), "") }).unwrap();
    }
    c.begin().unwrap_or_else(|e| panic!("{n} people: {e:?}"));
    c
}

fn won(side: u8) -> Game {
    Game { winner: Some(side), ..Game::default() }
}

/// Plays until nothing is left. `who`: which side wins this game.
pub fn play(c: &mut Cup, mut who: impl FnMut(&Cup, No) -> Option<u8>) {
    let mut steps = 0;
    while !c.is_over() {
        let ready = c.ready();
        assert!(!ready.is_empty(), "nobody can play, and it is not over: {:?}", c.rules.format);
        let busy: Vec<_> = ready.iter().flat_map(|n| [c.who(*n, 0), c.who(*n, 1)]).collect();
        assert_eq!(busy.iter().collect::<HashSet<_>>().len(), busy.len(), "somebody is asked to be in two duels");
        // (all that can go on at the same time, one game of each)
        for no in ready {
            let winner = who(c, no);
            c.report(no, Game { winner, ..Game::default() }, 0).unwrap();
            steps += 1;
            assert!(steps < 100_000, "it never ends");
        }
    }
}

/// The better one always wins.
fn better(c: &Cup, no: No) -> Option<u8> {
    Some(u8::from(c.who(no, 1) < c.who(no, 0)))
}

fn sizes(f: Format) -> Vec<usize> {
    match f {
        Format::Round { twice: true } => (2..=16).collect(),
        Format::Round { .. } => (2..=24).chain([47, 128]).collect(),
        _ => (2..=MOST).collect(),
    }
}

fn everybody_has_a_place(c: &Cup, n: usize) {
    let places = c.places();
    let who: HashSet<Who> = places.iter().map(|p| p.who).collect();
    assert_eq!((who.len(), places.len()), (n, n), "{:?} {n}: {places:?}", c.rules.format);
    let mut next = 1;
    for p in &places {
        assert!(p.from == next || places.iter().any(|q| q.from == p.from && q.to == p.to && q.who != p.who), "{:?} {n}: {places:?}", c.rules.format);
        assert!(p.from <= p.to);
        if p.from >= next {
            next = p.to + 1;
        }
    }
    assert_eq!(usize::from(next) - 1, n, "{:?} {n}: {places:?}", c.rules.format);
}

#[test]
fn the_best_one_wins_every_format_in_every_size() {
    for format in formats() {
        for n in sizes(format) {
            let rules = Rules { format, best: Best { usual: 1, semi: 3, last: 5 }, ..Rules::default() };
            let mut c = cup(rules, n, 7);
            play(&mut c, better);
            assert_eq!(c.champion(), Some(0), "{format:?} {n}");
            everybody_has_a_place(&c, n);
            let places = c.places();
            // whoever is better by the draw comes in better (as far as the bracket tells)
            if matches!(format, Format::Single) {
                for p in &places {
                    assert!((p.from..=p.to).contains(&(p.who + 1)) || p.from > n.next_power_of_two() as u16 / 2, "{n}: {places:?}");
                }
            }
            if n >= 2 && !matches!(format, Format::Swiss { .. }) {
                assert_eq!(places[1].who, 1, "{format:?} {n}: {places:?}");
            }
        }
    }
}

#[test]
fn brackets_have_as_many_duels_as_they_need() {
    for n in 2..=MOST {
        for (format, third) in [(Format::Single, true), (Format::Single, false), (Format::Double, false)] {
            let mut c = cup(Rules { format, third, best: Best::of(1), ..Rules::default() }, n, 3);
            let mut lost: HashMap<Who, u32> = HashMap::new();
            let mut dice = Dice(n as u64 * 977 + 5);
            let most = if format == Format::Double { 2 } else { 1 };
            play(&mut c, |c, no| {
                let side = dice.below(2) as u8;
                let part = c.duel(no).unwrap().part;
                for s in 0..2 {
                    let before = lost.get(&c.who(no, s).unwrap()).copied().unwrap_or(0);
                    assert!(before < most || part == Part::Third, "{format:?} {n}: somebody plays who is out");
                }
                *lost.entry(c.who(no, 1 - side).unwrap()).or_default() += 1;
                Some(side)
            });
            let (over, all) = c.progress();
            assert_eq!(over, all);
            match format {
                Format::Single => assert_eq!(all, n - 1 + usize::from(third && n > 3), "{n}"),
                _ => assert!(all == 2 * n - 2 || all == 2 * n - 1, "{n}: {all}"),
            }
            // the winner has lost less often than it takes, all others as often
            let champion = c.champion().unwrap();
            assert!(lost.get(&champion).copied().unwrap_or(0) < most);
            assert!((0..n as Who).filter(|w| *w != champion).all(|w| lost[&w] >= most), "{format:?} {n}");
            everybody_has_a_place(&c, n);
        }
    }
}

/// Who fell down does not meet the one who beat them right away.
#[test]
fn nobody_meets_the_same_again_at_once() {
    for size in [8usize, 16, 32, 64, 128] {
        for run in 0..20 {
            let mut c = cup(Rules { format: Format::Double, best: Best::of(1), ..Rules::default() }, size, 1);
            let mut dice = Dice(run * 31 + size as u64);
            play(&mut c, |_, _| Some(dice.below(2) as u8));
            let mut met: HashMap<(Who, Who), u8> = HashMap::new();
            for no in 0..c.duels.len() as No {
                let (d, Some(a), Some(b)) = (c.duel(no).unwrap(), c.who(no, 0), c.who(no, 1)) else { continue };
                let pair = (a.min(b), a.max(b));
                if d.part == Part::Lower && met.contains_key(&pair) {
                    // (in the end there is nobody else left: with 32 people, everybody in the fourth round
                    // from the end has come past 24 of the first places, so two of them share some)
                    let left = c.duels.iter().filter(|x| x.part == Part::Lower).map(|x| x.round).max().unwrap() - d.round;
                    assert!(left <= 3, "{size}: again in round {} of the lower half", d.round);
                }
                met.insert(pair, 1);
            }
        }
    }
}

#[test]
fn a_swiss_table_never_repeats_a_pair() {
    for n in 2..=MOST {
        for run in 0..3 {
            let mut c = cup(Rules { format: Format::Swiss { rounds: 0, top: 0 }, best: Best::of(1), ..Rules::default() }, n, run);
            let mut dice = Dice(n as u64 * 131 + run + 1);
            play(&mut c, |_, _| if dice.below(12) == 0 { None } else { Some(dice.below(2) as u8) });
            let mut met = HashSet::new();
            let mut rested = HashSet::new();
            let mut played: HashMap<Who, u32> = HashMap::new();
            for no in 0..c.duels.len() as No {
                match (c.who(no, 0), c.who(no, 1)) {
                    (Some(a), Some(b)) => {
                        assert!(met.insert((a.min(b), a.max(b))), "{n}: {a} and {b} meet twice");
                        *played.entry(a).or_default() += 1;
                        *played.entry(b).or_default() += 1;
                    }
                    (Some(a), None) | (None, Some(a)) => {
                        assert!(rested.insert(a), "{n}: {a} rests twice");
                        *played.entry(a).or_default() += 1;
                    }
                    _ => panic!("{n}: a duel without anybody"),
                }
            }
            let rounds = c.duels.iter().map(|d| d.round).max().unwrap() as u32 + 1;
            assert!(played.len() == n && played.values().all(|p| *p == rounds), "{n}: not everybody was in every round");
            everybody_has_a_place(&c, n);
        }
    }
}

#[test]
fn everybody_plays_everybody_once_and_once_in_a_round() {
    for n in (2..=33).chain([128]) {
        for twice in [false, true] {
            let c = cup(Rules { format: Format::Round { twice }, ..Rules::default() }, n, 1);
            let mut pairs: HashMap<(Who, Who), u32> = HashMap::new();
            let mut rounds = HashSet::new();
            for no in 0..c.duels.len() as No {
                let (a, b) = (c.who(no, 0).unwrap(), c.who(no, 1).unwrap());
                *pairs.entry((a.min(b), a.max(b))).or_default() += 1;
                for w in [a, b] {
                    assert!(rounds.insert((c.duel(no).unwrap().round, w)), "{n}: {w} twice in a round");
                }
            }
            assert_eq!(pairs.len(), n * (n - 1) / 2);
            assert!(pairs.values().all(|p| *p == 1 + u32::from(twice)));
            // the best two last
            let last = c.duels.iter().rfind(|d| d.sides == [Source::Entry(0), Source::Entry(1)] || d.sides == [Source::Entry(1), Source::Entry(0)]).unwrap();
            assert_eq!(last.round, c.duels.iter().map(|d| d.round).max().unwrap(), "{n}");
        }
    }
}

#[test]
fn people_of_one_group_do_not_meet_right_away() {
    for n in 6..=MOST {
        let format = Format::Groups { size: 4, on: 2, twice: false, double: false };
        let mut c = cup(Rules { format, best: Best::of(1), ..Rules::default() }, n, 1);
        let groups = c.groups();
        let mut of: HashMap<Who, Part> = HashMap::new();
        for g in &groups {
            let rows = c.table(*g);
            assert!((2..=5).contains(&rows.len()), "{n}: a group of {}", rows.len());
            of.extend(rows.iter().map(|r| (r.who, *g)));
        }
        let mut dice = Dice(n as u64 + 77);
        play(&mut c, |_, _| Some(dice.below(2) as u8));
        if groups.len() > 2 {
            for no in (0..c.duels.len() as No).filter(|n| c.duel(*n).unwrap().part == Part::Upper && c.is_real(*n) && c.duel(*n).unwrap().round == 0) {
                let (a, b) = (c.who(no, 0).unwrap(), c.who(no, 1).unwrap());
                assert_ne!(of[&a], of[&b], "{n}: two of one group in the first round after it");
            }
        }
    }
}

/// People who do not come, give up in the middle or leave for good: the cup still ends, and
/// everybody has a place.
#[test]
fn it_goes_on_without_those_who_do_not_come() {
    for format in formats() {
        for n in (2..=24).chain([33, 64, 100]).filter(|n| !matches!(format, Format::Round { .. }) || *n <= 24) {
            for run in 0..4u64 {
                let mut c = cup(Rules { format, best: Best { usual: 1, semi: 3, last: 3 }, ..Rules::default() }, n, run);
                let mut dice = Dice(n as u64 * 7919 + run * 13 + 1);
                let mut steps = 0;
                while !c.is_over() {
                    let ready = c.ready();
                    assert!(!ready.is_empty(), "{format:?} {n}: nobody can play");
                    let no = ready[dice.below(ready.len() as u64) as usize];
                    match dice.below(12) {
                        0 => c.give_up(no, [true, false]).unwrap(),
                        1 => c.give_up(no, [false, true]).unwrap(),
                        2 if run % 2 == 0 => c.give_up(no, [true, true]).unwrap(),
                        3 => c.leave(dice.below(n as u64) as Who).unwrap(),
                        _ => c.report(no, won(dice.below(2) as u8), 0).unwrap(),
                    }
                    steps += 1;
                    assert!(steps < 50_000);
                }
                let places = c.places();
                let who: HashSet<Who> = places.iter().map(|p| p.who).collect();
                assert_eq!((places.len(), who.len()), (n, n), "{format:?} {n} {run}: {places:?}");
            }
        }
    }
}

#[test]
fn whoever_is_late_has_lost() {
    let mut c = cup(Rules { wait: 300, ..Rules::default() }, 4, 1);
    let ready = c.ready();
    assert_eq!(ready.len(), 2);
    assert!(c.late(10_000).is_empty(), "nobody was called yet");
    c.call(ready[0], 1000).unwrap();
    c.come(ready[0], 0, true, 1010).unwrap();
    assert!(c.late(1299).is_empty());
    assert_eq!(c.late(1300), vec![(ready[0], [false, true])]);
    let first = c.who(ready[0], 0);
    c.give_up(ready[0], [false, true]).unwrap();
    assert_eq!(c.now(ready[0]).winner(), first.map_or(Side::Open, Side::Is));
    assert!(c.late(99_999).is_empty());
    assert_eq!(c.report(ready[0], won(0), 0), Err(Refused::NotNow));
}

#[test]
fn only_those_who_said_they_are_there_are_drawn() {
    let mut c = Cup::new("Cup", Rules { check: 60, ..Rules::default() }, 5);
    for n in 0..6 {
        c.sign_up(Entry { here: n != 2, ..Entry::one(&format!("P{n}"), "") }).unwrap();
    }
    c.begin().unwrap();
    assert_eq!(c.order.len(), 5);
    assert!(!c.order.contains(&2) && c.entries[2].out);
    assert_eq!(c.sign_up(Entry::one("late", "")), Err(Refused::Begun));
    let mut few = Cup::new("Cup", Rules::default(), 5);
    few.sign_up(Entry::one("alone", "")).unwrap();
    assert_eq!(few.begin(), Err(Refused::Rules(Problem::People)));
}

#[test]
fn a_wrong_result_can_be_put_right() {
    let mut c = cup(Rules { best: Best::of(1), third: false, ..Rules::default() }, 8, 1);
    // seeds 1-8, 4-5, 2-7, 3-6
    for no in 0..4 {
        c.report(no, won(0), 0).unwrap();
    }
    c.report(4, won(0), 0).unwrap();
    c.report(5, won(0), 0).unwrap();
    c.report(6, won(0), 0).unwrap();
    assert!(c.is_over());
    let before = c.clone();
    // the first duel was won by the other one: what came of it was played by somebody else
    assert_eq!(c.would_clear(0, vec![won(1)], [false; 2]), vec![4, 6]);
    assert_eq!(c.would_clear(0, vec![won(0)], [false; 2]), Vec::<No>::new());
    assert_eq!(c, before, "asking changes nothing");
    c.correct(0, vec![won(1)], [false; 2], 0).unwrap();
    assert_eq!(c.ready(), vec![4]);
    assert_eq!(c.who(4, 0), Some(7));
    assert!(c.duel(5).unwrap().has_begun(), "the other half stays");
    assert_eq!(c.correct(6, vec![won(1)], [false; 2], 0), Err(Refused::NotNow));
}

#[test]
fn a_corrected_round_of_a_swiss_table_is_paired_anew_unless_the_next_one_has_begun() {
    let rules = || Rules { format: Format::Swiss { rounds: 3, top: 0 }, best: Best::of(1), ..Rules::default() };
    let mut c = cup(rules(), 8, 1);
    for no in 0..4 {
        c.report(no, won(0), 0).unwrap();
    }
    let pairs = |c: &Cup| (4..8).map(|n| (c.who(n, 0), c.who(n, 1))).collect::<Vec<_>>();
    let first = pairs(&c);
    c.correct(0, vec![won(1)], [false; 2], 0).unwrap();
    let second = pairs(&c);
    assert_ne!(first, second);
    c.report(4, won(0), 0).unwrap();
    c.correct(0, vec![won(0)], [false; 2], 0).unwrap();
    assert_eq!(pairs(&c), second, "nobody loses a duel that has begun");
}

#[test]
fn both_sides_say_who_has_won() {
    let mut c = cup(Rules { best: Best::of(3), ..Rules::default() }, 2, 1);
    assert_eq!(c.say(0, 0, Some(0), 0), Ok(false));
    assert_eq!(c.say(0, 1, Some(0), 0), Ok(true));
    assert_eq!(c.duel(0).unwrap().score(), [1, 0]);
    assert_eq!(c.say(0, 0, Some(0), 0), Ok(false));
    assert_eq!(c.say(0, 1, Some(1), 0), Ok(false));
    assert!(c.duel(0).unwrap().is_disputed());
    assert_eq!(c.duel(0).unwrap().score(), [1, 0]);
    // the second thought counts
    assert_eq!(c.say(0, 1, Some(0), 0), Ok(true));
    assert!(c.is_over());
    assert_eq!(c.say(0, 0, Some(0), 0), Err(Refused::NotNow));
}

#[test]
fn a_table_knows_a_draw_and_who_beat_whom() {
    let mut c = cup(Rules { format: Format::Round { twice: false }, best: Best::of(1), ..Rules::default() }, 4, 1);
    // 2, 3 and 4 each beat one of each other, all lose to 1 but one draw
    play(&mut c, |c, no| {
        let (a, b) = (c.who(no, 0).unwrap(), c.who(no, 1).unwrap());
        let winner = match (a.min(b), a.max(b)) {
            (0, 3) => None,
            (0, _) => Some(0),
            (1, 2) => Some(1),
            (1, 3) => Some(3),
            _ => Some(2),
        };
        winner.map(|w| u8::from(w == b))
    });
    let rows = c.table(Part::Group(0));
    assert_eq!(rows.iter().map(|r| (r.who, r.points)).collect::<Vec<_>>(), vec![(0, 5), (3, 3), (1, 2), (2, 2)]);
    assert_eq!((rows[0].won, rows[0].drawn, rows[0].lost), (2, 1, 0));
}

/// What a host writes down is the same cup when it is read again, and nonsense is refused without
/// a panic.
#[test]
fn a_cup_is_text_and_nonsense_is_no_cup() {
    for format in formats() {
        for n in [2, 5, 8, 13] {
            let mut c = cup(Rules { format, best: Best::of(3), ..Rules::default() }, n, 9);
            let mut dice = Dice(n as u64 + 1);
            for _ in 0..n {
                if let Some(no) = c.ready().first().copied() {
                    c.call(no, 5).unwrap();
                    c.report(no, won(dice.below(2) as u8), 0).unwrap();
                }
            }
            let text = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<Cup>(&text).unwrap(), c, "{format:?} {n}");
            // numbers replaced by others
            let bytes = text.as_bytes();
            for _ in 0..300 {
                let mut b = bytes.to_vec();
                for _ in 0..1 + dice.below(3) {
                    let at = dice.below(b.len() as u64) as usize;
                    if let Some(k) = (at..b.len()).find(|k| b[*k].is_ascii_digit()) {
                        b[k] = b'0' + dice.below(10) as u8;
                    }
                }
                if let Ok(mut c) = serde_json::from_slice::<Cup>(&b) {
                    let (_, _, _) = (c.places(), c.ready(), c.board(board::Shape::Mirror));
                    for no in c.ready() {
                        let _ = c.report(no, won(0), 0);
                    }
                    let _ = c.progress();
                }
            }
        }
    }
}

#[test]
fn teams_are_about_equally_strong() {
    let strength: Vec<i32> = (0..17).map(|n| n * 100).collect();
    let teams = mix(&strength, 2, 4);
    assert_eq!(teams.len(), 8);
    let sums: Vec<i32> = teams.iter().map(|t| t.iter().map(|n| strength[*n]).sum()).collect();
    assert!(sums.iter().max().unwrap() - sums.iter().min().unwrap() <= 100, "{sums:?}");
    assert!(!teams.iter().flatten().any(|n| *n == 0), "the weakest one is left over");
}
