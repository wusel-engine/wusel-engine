// SPDX-License-Identifier: MIT OR Apache-2.0

//! A cup as a server runs it: signing up, the clock, and the same cup again out of what was written
//! down.

use crate::play::{Dice, cup, formats};
use kit_cup::{
    board::{Shape, Size, Title},
    choose::*,
    *,
};

fn one(n: usize) -> Entry {
    Entry::one(&format!("P{n}"), &format!("id{n}"))
}

fn game(id: &str, side: u8) -> Game {
    Game { id: id.into(), winner: Some(side), ..Game::default() }
}

/// Everything that happens goes through one door here, also what is nonsense.
struct Host {
    cup: Cup,
    log: Vec<Noted>,
    now: i64,
}

impl Host {
    fn tell(&mut self, event: Event) -> bool {
        let before = self.cup.clone();
        let ok = self.cup.apply(event.clone(), self.now).is_ok();
        if ok {
            self.log.push(Noted { at: self.now, event });
        } else {
            assert_eq!(self.cup, before, "refused, and yet something changed: {event:?}");
        }
        ok
    }

    fn pass(&mut self) {
        let due = self.cup.pass(self.now);
        self.log.extend(due.into_iter().map(|event| Noted { at: self.now, event }));
    }
}

#[test]
fn what_was_written_down_makes_the_same_cup() {
    for (k, format) in formats().into_iter().enumerate() {
        for run in 0..12u64 {
            let maps = (0..7).map(|n| format!("M{n}")).collect();
            let each = vec![Step::new(Turn::Both, Act::Pick, What::Faction)];
            let factions = ["A", "B", "C"].map(String::from).to_vec();
            let way = [Way::Chance, Way::ByTurns, Way::LoserPicks][run as usize % 3];
            let rules = Rules { format, maps, way, each, factions, check: 600, wait: 300, think: 30, ..Rules::default() };
            let mut new = Cup::new("Cup", rules, run);
            new.starts = 5000;
            let mut dice = Dice(run * 31 + k as u64 + 1);
            let mut h = Host { cup: new.clone(), log: Vec::new(), now: 1000 };
            let n = 3 + dice.below(14) as usize;
            (0..n).for_each(|k| assert!(h.tell(Event::SignUp(one(k)))));
            h.now = 4500;
            for who in 0..n as Who {
                h.tell(Event::Here { who, here: dice.below(8) > 0 });
            }
            h.now = 5000;
            h.pass();
            if !h.cup.has_begun() {
                continue; // too few were there
            }
            let mut steps = 0;
            while !h.cup.is_over() {
                h.now += dice.below(60) as i64;
                h.pass();
                for no in h.cup.ready() {
                    h.tell(Event::Call { no });
                    let side = dice.below(3) as u8;
                    match dice.below(10) {
                        0 => _ = h.tell(Event::Come { no, side, here: true }),
                        1 => _ = h.tell(Event::Leave { who: dice.below(n as u64 * 4) as Who }),
                        2 => _ = h.tell(Event::Say { no, side, winner: Some(dice.below(3) as u8) }),
                        3..6 => {
                            let from = h.cup.open(no).map(|o| o.from).unwrap_or_default();
                            let name = from.first().cloned().unwrap_or_default();
                            h.tell(Event::Choose { no, side, name });
                        }
                        6 => _ = h.tell(Event::Correct { no: dice.below(9) as No, games: vec![game("", side)], gone: [false; 2] }),
                        _ if h.cup.open(no).is_none() => _ = h.tell(Event::Report { no, game: game("", side) }),
                        _ => {}
                    }
                }
                steps += 1;
                assert!(steps < 20_000, "{format:?} {run}: it does not end");
            }
            let text = serde_json::to_string(&h.log).unwrap();
            let log: Vec<Noted> = serde_json::from_str(&text).unwrap();
            assert_eq!(new.replay(log), h.cup, "{format:?} {run}");
        }
    }
}

/// Whoever has written down a cup must get the same one after every update of this crate: what
/// chance does with a number is for good. If this fails, change the code back, not the numbers.
#[test]
fn the_draw_of_a_number_never_changes() {
    let mut all = Vec::new();
    for format in formats() {
        for seeding in [Seeding::Seeds, Seeding::Lot] {
            let maps = (0..5).map(|n| format!("M{n}")).collect();
            let mut c = cup(Rules { format, seeding, maps, best: Best::of(3), way: Way::ByTurns, ..Rules::default() }, 13, 77);
            let mut dice = Dice(5);
            let mut sum = 0xcbf2_9ce4_8422_2325u64;
            let mut add = |n: u64| sum = (sum ^ n).wrapping_mul(0x100_0000_01b3);
            while let Some(no) = c.ready().first().copied() {
                c.call(no, 1).unwrap();
                while c.open(no).is_some() {
                    c.choose_for(no, 1);
                }
                let map = c.deal(no).map.unwrap();
                add(u64::from(map.as_bytes()[1]) << 32 | u64::from(c.who(no, 0).unwrap()) << 16 | u64::from(c.who(no, 1).unwrap()));
                c.report(no, game("", dice.below(2) as u8), 1).unwrap();
            }
            c.places().iter().for_each(|p| add(u64::from(p.who)));
            all.push(sum);
        }
    }
    assert_eq!(all, KEPT, "{all:#x?}");
}

const KEPT: [u64; 20] = [
    0x15a6_023d_35d1_795c,
    0x16be_79ba_2085_3765,
    0x6000_3900_dced_d373,
    0x0799_1d3b_ab22_46a1,
    0x79d2_449e_f463_4c59,
    0xe105_c5d2_76ce_8a28,
    0x662d_6914_bc8f_4fd5,
    0x257d_bbb1_1026_9350,
    0x580a_def4_a76a_431d,
    0xf70d_0211_4e3d_6b39,
    0x7530_d6bd_3102_587d,
    0xa26e_b442_7ee2_7118,
    0x3412_411f_c65c_ee64,
    0x1278_00f8_6b4d_f7f7,
    0xc4d7_89ac_f5f1_b09a,
    0xbca4_a1c7_6185_81e9,
    0xff05_7f74_6602_b492,
    0x4bfa_5480_048a_faa5,
    0x086d_a8a3_b545_bffe,
    0x514a_a892_2989_b60e,
];

#[test]
fn signing_up_waiting_and_checking_in() {
    let mut c = Cup::new("Cup", Rules { most: 4, check: 100, ..Rules::default() }, 1);
    c.starts = 1000;
    (0..6).for_each(|n| assert_eq!(c.sign_up(one(n)), Ok(n as Who)));
    assert_eq!(c.sign_up(one(3)), Err(Refused::Twice));
    assert_eq!((c.phase(0), c.waiting()), (Phase::SignUp, vec![4, 5]));
    c.leave(1).unwrap();
    assert_eq!(c.waiting(), vec![5], "numbers stay, and whoever waited longest moves up");
    assert_eq!(c.sign_up(one(1)), Ok(6), "at the end of the line again");
    assert_eq!(c.here(0, true, 899), Err(Refused::NotNow));
    assert_eq!(c.phase(900), Phase::Check);
    assert_eq!(c.here(1, true, 900), Err(Refused::Unknown), "has left");
    for who in [0, 2, 5, 6] {
        c.here(who, true, 950).unwrap();
    }
    assert!(c.pass(999).is_empty());
    assert_eq!(c.pass(1000), vec![Event::Begin]);
    let mut order = c.order.clone();
    order.sort_unstable();
    assert_eq!((order, c.phase(1000)), (vec![0, 2, 5, 6], Phase::Running));
    assert_eq!(c.here(3, true, 1001), Err(Refused::Begun));
    assert_eq!(c.sign_up(one(9)), Err(Refused::Begun));
    while !c.is_over() {
        c.report(c.ready()[0], game("", 0), 1002).unwrap();
    }
    assert_eq!((c.places().len(), c.phase(1003)), (4, Phase::Over), "whoever was not there has no place");
}

#[test]
fn a_result_that_is_reported_twice_counts_once() {
    let mut c = cup(Rules { best: Best::of(3), ..Rules::default() }, 2, 1);
    c.report(0, game("m1", 0), 1).unwrap();
    c.report(0, game("m1", 0), 2).unwrap();
    assert_eq!(c.duel(0).unwrap().score(), [1, 0]);
    c.report(0, game("m2", 0), 3).unwrap();
    assert!(c.is_over());
    assert_eq!(c.report(0, game("m2", 0), 4), Ok(()), "the answer was lost, and it is asked again");
    assert_eq!(c.report(0, game("m3", 0), 5), Err(Refused::NotNow));
}

#[test]
fn whoever_thinks_too_long_gets_what_chance_takes() {
    let maps = (0..3).map(|n| format!("M{n}")).collect();
    let mut c = cup(Rules { maps, way: Way::ByTurns, best: Best::of(1), think: 30, wait: 300, ..Rules::default() }, 2, 1);
    c.call(0, 100).unwrap();
    assert!(c.slow(200).is_empty(), "nobody is there yet");
    c.come(0, 0, true, 110).unwrap();
    c.come(0, 1, true, 150).unwrap();
    assert_eq!((c.slow(179), c.slow(180)), (vec![], vec![0]), "from when both were there");
    c.choose(0, 0, "M1", 170).unwrap();
    assert_eq!((c.slow(199), c.slow(200)), (vec![], vec![0]), "and anew for the next step");
    assert_eq!(c.pass(200), vec![Event::ChooseFor { no: 0 }]);
    assert_eq!((c.open(0), c.duel(0).unwrap().asked), (None, 0));
    assert!(c.deal(0).map.is_some_and(|m| m != "M1") && c.pass(10_000).is_empty());
}

#[test]
fn people_do_only_what_is_theirs() {
    let c = cup(Rules::default(), 4, 1);
    let (a, b) = (c.who(0, 0).unwrap(), c.who(0, 1).unwrap());
    let come = |side| Event::Come { no: 0, side, here: true };
    assert!(c.may(a, &come(0)) && c.may(b, &come(1)) && !c.may(a, &come(1)) && !c.may(a, &come(7)));
    assert!(c.may(b, &Event::GiveUp { no: 0, gone: [false, true] }) && !c.may(b, &Event::GiveUp { no: 0, gone: [true, true] }));
    assert!(c.may(a, &Event::Leave { who: a }) && !c.may(a, &Event::Leave { who: b }));
    assert!(!c.may(a, &Event::Report { no: 0, game: game("", 0) }) && !c.may(a, &Event::Begin));
}

/// Boxes never touch, names of rounds are free, and lines go from box to box without crossing one.
#[test]
fn a_bracket_in_pixels() {
    let size = Size { wide: 200.0, high: 50.0, across: 40.0, down: 20.0, head: 30.0 };
    for format in [Format::Single, Format::Double, Format::Swiss { rounds: 0, top: 8 }] {
        for n in 2..=MOST {
            let c = cup(Rules { format, ..Rules::default() }, n, 1);
            for shape in [Shape::Long, Shape::Mirror] {
                let l = c.board(shape).lay(&size);
                let what = format!("{format:?} {n} {shape:?}");
                let all: Vec<_> = l.boxes.iter().map(|b| b.1).chain(l.heads.iter().map(|h| h.1)).collect();
                for (k, a) in all.iter().enumerate() {
                    assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.wide <= l.wide + 0.1 && a.y + a.high <= l.high + 0.1, "{what}: {a:?}");
                    let apart = |b: &board::Box| a.x + a.wide <= b.x || b.x + b.wide <= a.x || a.y + a.high <= b.y + 0.1 || b.y + b.high <= a.y + 0.1;
                    assert!(all[..k].iter().all(apart), "{what}: {a:?}");
                }
                for (line, way) in &l.lines {
                    let of = |no: No| l.boxes.iter().find(|b| b.0 == no).unwrap().1;
                    let on = |b: board::Box, p: (f32, f32)| (p.0 == b.x || p.0 == b.x + b.wide) && p.1 > b.y && p.1 < b.y + b.high;
                    assert!(on(of(line.from), way[0]) && on(of(line.to), way[way.len() - 1]), "{what}: {line:?} {way:?}");
                    for p in way.windows(2) {
                        assert!(p[0].0 == p[1].0 || p[0].1 == p[1].1, "{what}: only straight");
                        let (x, y) = ((p[0].0.min(p[1].0), p[0].0.max(p[1].0)), (p[0].1.min(p[1].1), p[0].1.max(p[1].1)));
                        for (no, b) in l.boxes.iter().filter(|b| b.0 != line.from && b.0 != line.to) {
                            let over = x.0 < b.x + b.wide && x.1 > b.x && y.0 < b.y + b.high && y.1 > b.y;
                            assert!(!over, "{what}: {line:?} runs over {no}");
                        }
                    }
                }
            }
        }
    }
}

/// What a server keeps and serves is read by others: this text is for good. Add fields, never change
/// or remove one; a new version gets a file of its own beside the old ones.
/// (`KIT_CUP_KEEP=1` writes it.)
#[test]
fn the_text_of_a_cup_never_changes() {
    let step = |turn, act| Step::new(turn, act, What::Faction);
    let rules = Rules {
        format: Format::Groups { size: 3, on: 2, twice: false, double: false },
        maps: ["Harbour", "Old mill", "Moor"].map(String::from).to_vec(),
        factions: ["Red", "Blue"].map(String::from).to_vec(),
        way: Way::LoserPicks,
        each: vec![step(Turn::Both, Act::Pick)],
        best: Best { usual: 1, semi: 3, last: 5 },
        ..Rules::default()
    };
    let mut c = Cup::new("Friday cup", rules, 42);
    c.starts = 1000;
    for n in 0..8 {
        let seed = (n < 2).then_some(n as u16 + 1);
        c.sign_up(Entry { seed, ..one(n) }).unwrap();
    }
    c.leave(7).unwrap();
    c.pass(1000);
    let mut now = 1000;
    // everything up to one semifinal, and half of the other one
    while let Some(no) = c.ready().into_iter().find(|n| !c.duel(*n).unwrap().has_begun() || c.now(*n).end == End::Running) {
        now += 60;
        c.call(no, now).unwrap();
        let semi = c.title(no) == Title::Semi;
        (0..2).for_each(|side| c.come(no, side, true, now).unwrap());
        c.choose_for(no, now);
        c.choose_for(no, now);
        if semi && c.duel(no).unwrap().spot == 1 {
            c.report(no, Game { seconds: 1800, replay: "r-1".into(), ..game("m-1", 1) }, now).unwrap();
            c.choose_for(no, now);
            c.choose(no, 0, "Red", now).unwrap();
            c.say(no, 0, Some(1), now).unwrap();
            break;
        }
        c.report(no, game(&format!("g-{no}-{now}"), 0), now).unwrap();
    }
    let page = c.page(None, Shape::Long, now);
    assert_eq!((page.seen.phase, page.cup.seed), (Phase::Running, 0));
    let text = serde_json::to_string_pretty(&(&c, &page)).unwrap() + "\n";
    let kept = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kept/cup-1.json");
    if std::env::var_os("KIT_CUP_KEEP").is_some() {
        std::fs::write(kept, &text).unwrap();
    }
    let old = std::fs::read_to_string(kept).unwrap();
    assert!(text == old, "the text of a cup is another one than before");
    let (read, seen): (Cup, Page) = serde_json::from_str(&old).unwrap();
    assert_eq!((read, seen), (c, page.clone()));
    // a page is a cup for whoever works everything out themselves
    let own: Cup = serde_json::from_str(&serde_json::to_string(&page).unwrap()).unwrap();
    assert_eq!((own.page(None, Shape::Long, now), own.version), (page, VERSION));
    let newer = old.replace("\"version\": 1", "\"version\": 2");
    assert!(serde_json::from_str::<(Cup, Page)>(&newer).is_err(), "nobody guesses what a newer one means");
}

#[test]
fn a_page_gets_everything_in_one_piece() {
    for format in formats() {
        let mut c = cup(Rules { format, best: Best::of(1), ..Rules::default() }, 13, 1);
        while !c.is_over() {
            let no = c.ready()[0];
            c.report(no, game("", 0), 1).unwrap();
            let v = c.view(Shape::Long, 1);
            assert_eq!(v.duels.iter().filter(|d| d.ready).count(), c.ready().len());
            assert!(v.board.spots.iter().all(|s| v.duels.iter().any(|d| d.no == s.no)));
        }
        let v = c.view(Shape::Mirror, 1);
        assert_eq!((v.phase, v.places.len(), v.progress.0), (Phase::Over, 13, v.progress.1));
        let text = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<View>(&text).unwrap(), v);
    }
}
