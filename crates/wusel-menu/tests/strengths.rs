// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers IV: how strong a computer player can be with which tribe, and the bonus at the start.

use crate::desk::Desk;
use wusel_match::{
    GameId,
    ai::{Computer, S4_OWN},
    setup::{Setup, Tribe},
};
use wusel_menu::{Out, sample, world::*};
use wusel_ui::{
    page::{Body, Item},
    screen::Screen,
    ui::{Event, What},
};

const HD: Screen = Screen { w: 1920.0, h: 1080.0, safe: wusel_ui::geom::Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 };
const ROMANS: usize = 0;
const VIKINGS: usize = 1;

/// Nobody has chosen anything yet, and experimental things are shown or not.
fn fresh(trials: i32) -> World {
    let mut w = World { memory: Memory::default(), plans: Vec::new(), ..sample::full() };
    trial(&mut w, trials);
    w
}

fn trial(w: &mut World, value: i32) {
    let like = w.options.iter().find(|o| !o.rule).cloned().unwrap();
    w.options.retain(|o| o.key != "experimental");
    w.options.push(Opt { key: "experimental".into(), value, ..like });
}

fn desk(w: World) -> Desk {
    let mut d = Desk::new("paper", "en", HD, w);
    d.wait(0.5);
    d
}

/// A match alone on a map of Settlers IV for six or more.
fn arranged(trials: i32) -> Desk {
    arranged_in(fresh(trials))
}

fn arranged_in(w: World) -> Desk {
    let mut d = desk(w);
    d.show("maps");
    let path = d.menu.world.maps.iter().find(|m| m.game == GameId::S4 && m.players >= 6 && m.needs.is_none() && !m.coop).and_then(|m| m.path()).unwrap().to_path_buf();
    d.say(&format!("map:{}", path.display()), What::Press);
    d.say("take", What::Press);
    d.wait(0.3);
    d
}

fn setup(d: &Desk) -> &Setup {
    d.menu.world.setup.as_ref().expect("a match is being arranged")
}

/// Something on the sheet of a place, or of all.
fn seat(d: &mut Desk, id: &str, what: What) {
    d.menu.event(&mut d.ui, &Event { seat: 0, page: "seat".into(), id: id.into(), index: 0, what });
    d.wait(0.1);
}

fn at(d: &mut Desk, n: u8, id: &str, what: What) {
    d.say(&format!("who:{n}"), What::Press);
    d.wait(0.2);
    seat(d, id, what);
    seat(d, "", What::Back);
    d.wait(0.2);
}

fn strength(d: &mut Desk, n: u8, level: u8) {
    at(d, n, &format!("ai:{S4_OWN}@{level}"), What::Press);
}

/// Its tribe by the line in the list: by its number, or by chance.
fn tribe(d: &mut Desk, n: u8, number: Option<usize>) {
    let tribe = number.map(|number| Tribe { game: GameId::S4, number: number as u8 });
    d.menu.world.setup.as_mut().unwrap().place_mut(n).unwrap().tribe = tribe;
    // (what a press on the line does besides is done by any change)
    let color = setup(d).place(n).unwrap().color;
    at(d, n, &format!("its-color:{color}"), What::Press);
}

fn level(d: &Desk, n: u8) -> u8 {
    setup(d).place(n).unwrap().computer.as_ref().map_or(0, |c| c.level)
}

fn bonus(d: &Desk, n: u8) -> bool {
    setup(d).has_start_goods(n).expect("a computer player of Settlers IV")
}

/// The lines about who plays at a place.
fn lines(d: &mut Desk, n: u8) -> Vec<Item> {
    d.say(&format!("who:{n}"), What::Press);
    d.wait(0.2);
    let page = d.menu.on_top().expect("a sheet");
    let Some(Body::Items(all)) = page.part("main") else { panic!("no lines") };
    let all = all.items.clone();
    seat(d, "", What::Back);
    d.wait(0.2);
    all.to_vec()
}

fn has(d: &mut Desk, n: u8, id: &str) -> bool {
    d.say(&format!("who:{n}"), What::Press);
    d.wait(0.2);
    let there = d.row(id).is_some() || d.at(id).is_some();
    seat(d, "", What::Back);
    d.wait(0.2);
    there
}

/// What the list of the places says.
fn who(d: &Desk, n: usize) -> String {
    let page = d.menu.shown();
    let Some(Body::People(all)) = page.part("people") else { panic!("nobody") };
    if let wusel_ui::page::Cell::Press { name, .. } = &all.rows[n - 1].cells[1] { name.to_string() } else { String::new() }
}

fn begun(d: &mut Desk) -> Setup {
    d.client.done.clear();
    d.say("begin", What::Press);
    d.wait(0.6);
    let begun = |o: &Out| if let Out::Start(s) | Out::TestMatch(s) = o { Some((**s).clone()) } else { None };
    d.client.done.iter().find_map(begun).expect("it begins")
}

/// "Hard" is there for Romans. The others see it, with the reason why it cannot be taken, and whoever is hard and gets another
/// tribe is normal.
#[test]
fn hard_is_for_romans() {
    let mut d = arranged(0);
    tribe(&mut d, 2, Some(ROMANS));
    strength(&mut d, 2, 3);
    assert_eq!(level(&d, 2), 3);
    let locked = |all: &[Item]| all.iter().filter(|i| i.locked).map(|i| i.name.to_string()).collect::<Vec<_>>();
    assert_eq!(locked(&lines(&mut d, 2)), [""; 0]);
    for other in VIKINGS..=4 {
        strength(&mut d, 2, 3);
        tribe(&mut d, 2, Some(ROMANS));
        strength(&mut d, 2, 3);
        assert_eq!(level(&d, 2), 3);
        tribe(&mut d, 2, Some(other));
        assert_eq!((level(&d, 2), bonus(&d, 2)), (2, false), "tribe {other}");
        let all = lines(&mut d, 2);
        assert_eq!(locked(&all), ["Hard (Wusel)"], "tribe {other}");
        assert_eq!(all.iter().position(|i| i.locked), all.iter().position(|i| &*i.name == "Normal (Original)").map(|at| at + 1));
        // nothing happens there
        at(&mut d, 2, "hard-later", What::Press);
        assert_eq!(level(&d, 2), 2);
    }
    d.say("who:2", What::Press);
    d.wait(0.3);
    assert!(d.reads("Hard is only there for the Romans so far"), "{:?}", d.texts());
}

/// A press on the sign goes round without it.
#[test]
fn the_next_strength_leaves_it_out() {
    let mut d = arranged(0);
    let mut round = |number| {
        tribe(&mut d, 2, number);
        strength(&mut d, 2, 1);
        let mut seen = Vec::new();
        for _ in 0..4 {
            d.say("strength:2", What::Press);
            d.wait(0.2);
            seen.push(level(&d, 2));
        }
        seen
    };
    assert_eq!(round(Some(ROMANS)), [2, 3, 1, 2]);
    assert_eq!(round(Some(VIKINGS)), [2, 1, 2, 1]);
    assert_eq!(round(None), [2, 3, 1, 2], "by chance");
}

/// Where chance decides on the tribe a hard one plays Romans, the others whatever comes.
#[test]
fn by_chance_a_hard_one_is_roman() {
    let mut d = arranged(0);
    d.say("computers", What::Choose(2));
    d.wait(0.2);
    let all = setup(&d).computer_places();
    assert!(all.len() > 3 && all.iter().all(|n| level(&d, *n) == 3 && setup(&d).place(*n).unwrap().tribe.is_none()));
    let s = begun(&mut d);
    let roman = Some(Tribe { game: GameId::S4, number: 0 });
    assert!(all.iter().all(|n| s.place(*n).is_some_and(|p| p.tribe == roman && p.plain_start && p.computer.as_ref().is_some_and(|c| c.level == 3))));
    // (easy ones have all the tribes)
    let mut d = arranged(0);
    d.say("computers", What::Choose(0));
    let s = begun(&mut d);
    assert!(all.iter().any(|n| s.place(*n).unwrap().tribe != roman) && all.iter().all(|n| s.place(*n).unwrap().tribe.is_some()));
}

/// The same choice for all: whoever cannot be hard is normal, and without anybody who can it is not there.
#[test]
fn hard_for_all() {
    let mut d = arranged(0);
    let all = setup(&d).computer_places();
    tribe(&mut d, all[0], Some(VIKINGS));
    let names = |d: &Desk| match d.menu.shown().part("level") {
        Some(Body::Pick(p)) => (p.names.len(), p.at),
        _ => panic!("nothing to choose"),
    };
    d.say("computers", What::Choose(2));
    d.wait(0.2);
    assert_eq!(all.iter().map(|n| level(&d, *n)).collect::<Vec<_>>(), [vec![2], vec![3; all.len() - 1]].concat());
    assert_eq!(names(&d), (3, 2));
    for n in &all {
        tribe(&mut d, *n, Some(VIKINGS));
    }
    assert!(all.iter().all(|n| level(&d, *n) == 2));
    assert_eq!(names(&d), (2, 1), "normal, as they are");
}

/// How many soldiers a hard one has until the peace is over is chosen at its place; without a peace, and for the others, there is
/// nothing to choose. It is said below who plays there, where guests read it, too.
#[test]
fn the_soldiers_of_a_hard_one_in_the_peace() {
    let mut w = fresh(0);
    w.options.extend(sample::rules_of_matches());
    let mut d = arranged_in(w);
    assert!(d.menu.world.options.iter().any(|o| o.key == "peace_time"), "a peace can be chosen");
    tribe(&mut d, 2, Some(ROMANS));
    strength(&mut d, 2, 3);
    d.say("opt:peace_time", What::Choose(0));
    assert!(!has(&mut d, 2, "most-soldiers"));
    d.say("opt:peace_time", What::Choose(1));
    assert!(has(&mut d, 2, "most-soldiers") && !has(&mut d, 3, "most-soldiers"));
    at(&mut d, 2, "most-soldiers", What::Slide(120.0));
    assert_eq!(setup(&d).most_soldiers(2), Some(120));
    d.say("who:2", What::Press);
    d.wait(0.4);
    assert!(d.reads("Most soldiers until the peace ends: 120"), "{:?}", d.texts());
    seat(&mut d, "", What::Back);
    strength(&mut d, 2, 2);
    assert!(!has(&mut d, 2, "most-soldiers") && setup(&d).most_soldiers(2).is_none());
}

/// Easy and normal begin like a person until the host gives them the bonus; a hard one never has it.
#[test]
fn a_bonus_is_chosen() {
    let mut d = arranged(0);
    let all = setup(&d).computer_places();
    assert!(all.iter().all(|n| level(&d, *n) == 2 && !bonus(&d, *n)), "nobody has it by himself");
    for l in 1..=3 {
        strength(&mut d, 2, l);
        assert!(!bonus(&d, 2), "{l}");
        assert_eq!(has(&mut d, 2, "start-goods"), l < 3, "{l}");
        assert!(!has(&mut d, 2, "cheat:start"), "one switch of that name");
    }
    strength(&mut d, 2, 1);
    at(&mut d, 2, "start-goods", What::Switch(true));
    assert!(bonus(&d, 2) && !bonus(&d, 3));
    assert_eq!([2, 3].map(|n| who(&d, n)), ["Easy (Original, bonus)", "Normal (Original)"], "it is said only where it is on");
    strength(&mut d, 2, 2);
    assert!(bonus(&d, 2), "it stays at another level");
    tribe(&mut d, 2, Some(VIKINGS));
    assert!(bonus(&d, 2), "and with another tribe");
    d.say("computers", What::Choose(2));
    d.wait(0.2);
    assert!(level(&d, 2) == 2 && bonus(&d, 2), "and if it cannot be hard");
    tribe(&mut d, 2, Some(ROMANS));
    strength(&mut d, 2, 3);
    assert!(!bonus(&d, 2));
    strength(&mut d, 2, 2);
    assert!(!bonus(&d, 2), "chosen anew");
    // all at once
    d.say("computers", What::Choose(0));
    strength(&mut d, 3, 3);
    d.say("more-rules", What::Press);
    d.say("everybody", What::Press);
    d.wait(0.2);
    d.menu.event(&mut d.ui, &Event { seat: 0, page: "everybody".into(), id: "all-bonus".into(), index: 0, what: What::Switch(true) });
    d.wait(0.2);
    let now: Vec<_> = all.iter().map(|n| (level(&d, *n), bonus(&d, *n))).collect();
    assert!(now.iter().all(|(level, bonus)| *bonus == (*level < 3)), "{now:?}, {:?}", d.menu.on_top().map(|p| p.title.to_string()));
    let s = begun(&mut d);
    assert!(all.iter().all(|n| s.has_start_goods(*n) == Some(*n != 3)));
}

/// Whoever asks for experimental things can have a hard one of each tribe.
#[test]
fn everything_with_experiments() {
    let mut d = arranged(1);
    tribe(&mut d, 2, Some(VIKINGS));
    strength(&mut d, 2, 3);
    assert!(level(&d, 2) == 3 && !bonus(&d, 2));
    let s = begun(&mut d);
    let p = s.place(2).unwrap();
    assert_eq!((p.tribe.map(|t| t.number), p.computer.as_ref().map(|c| c.level)), (Some(1), Some(3)));
}

/// What was arranged another time: the bonus that nobody had chosen goes, one that was chosen stays, and hard ones are Romans.
#[test]
fn as_last_time() {
    let mut d = arranged(0);
    at(&mut d, 2, "start-goods", What::Switch(true));
    d.menu.world.setup.as_mut().unwrap().place_mut(3).unwrap().plain_start = false;
    let memory = |d: &Desk| d.client.done.iter().rev().find_map(|o| if let Out::Remember(m) = o { Some(Memory::read(&m.to_json())) } else { None }).expect("it is kept");
    strength(&mut d, 4, 1);
    d.wait(3.0);
    let again = |change: &dyn Fn(&mut Plan)| {
        let mut w = fresh(0);
        w.memory = memory(&d);
        change(w.memory.now.as_mut().expect("a match"));
        let mut d = desk(w);
        d.show("free");
        d.wait(0.3);
        d
    };
    let same = again(&|_| {});
    assert!(bonus(&same, 2) && !bonus(&same, 4), "chosen");
    let older = again(&|p| p.bonus_chosen = false);
    assert!(setup(&older).computer_places().iter().all(|n| !bonus(&older, *n)));
    let hard = again(&|p| {
        let place = p.setup.as_mut().unwrap().place_mut(2).unwrap();
        (place.computer, place.tribe) = (Some(Computer::new(S4_OWN, 3)), Some(Tribe { game: GameId::S4, number: 1 }));
    });
    assert_eq!((level(&hard, 2), setup(&hard).place(2).unwrap().tribe.map(|t| t.number)), (2, Some(1)));
}

/// The match to watch: two hard Romans who begin like people, and there, too, no other tribe is hard.
#[test]
fn the_ones_to_watch() {
    let mut d = arranged(0);
    let show = |d: &mut Desk| {
        d.menu.home(&mut d.ui);
        d.wait(0.3);
        if d.at("showcase").is_none() {
            d.show("extras");
        }
        d.say("showcase", What::Press);
        d.wait(0.6);
    };
    let who = |s: &Setup| s.places.iter().filter_map(|p| p.computer.as_ref().map(|c| (c.level, p.tribe.map(|t| t.number), p.plain_start))).collect::<Vec<_>>();
    show(&mut d);
    assert_eq!(who(&begun(&mut d)), [(3, Some(0), true); 2]);
    show(&mut d);
    tribe(&mut d, 2, Some(VIKINGS));
    assert_eq!(level(&d, 2), 2);
}
