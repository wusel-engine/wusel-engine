// SPDX-License-Identifier: GPL-3.0-or-later

//! What people do with the pages, step by step.

use crate::{desk, looks};
use desk::{Desk, screens};
use std::path::PathBuf;
use wusel_catalog::campaigns::Films;
use wusel_input::{device::PadButton as B, key::Key};
use wusel_match::{
    GameId,
    ai::{self, Cheat, Computer, Temper},
    script::state::Setting as OfMode,
    setup::{GOODS, Tribe, Wish},
};
use wusel_menu::{Errand, KINDS, Menu, Out, OwnStep, Question, SetupStep, Solid, sample, words, world::*};
use wusel_ui::{
    node::{Sign, id},
    page::{Body, Cell, Rank, Value},
    screen::Screen,
    ui::{Grip, What},
};

const HD: Screen = Screen { w: 1920.0, h: 1080.0, safe: wusel_ui::geom::Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 };

fn desk(world: World) -> Desk {
    let mut d = Desk::new("paper", "en", HD, world);
    d.plug_pad(1);
    d.wait(0.5);
    // the first push only shows where they are
    d.push(1, B::Up);
    d
}

/// The tribes in the order of their list: at home, with their own rules, by those of the map, by others.
fn listed(s: &wusel_match::setup::Setup, n: u8) -> Vec<Tribe> {
    let mut all = s.all_tribes(n);
    all.sort_by_key(|t| {
        let kin = match (t.game == s.rules(), t.is_adopted()) {
            (true, false) => 0,
            (false, false) => 1,
            (true, true) => 2,
            (false, true) => 3,
        };
        (kin, *t == wusel_match::setup::DARK_TRIBE || t.game == GameId::S2 && s.rules() != GameId::S2)
    });
    all
}

fn started(d: &Desk) -> Option<&wusel_match::setup::Setup> {
    d.client.done.iter().find_map(|o| if let Out::Start(s) = o { Some(&**s) } else { None })
}

/// Name of a place's player as the lobby shows it.
fn who(d: &Desk, n: usize) -> String {
    let page = d.menu.shown();
    let Some(Body::People(p)) = page.part("people") else { return String::new() };
    // (with others there is a sign before it that tells who is ready)
    let named = |c: &Cell| if let Cell::Press { name, .. } | Cell::Name(name) = c { Some(name.to_string()) } else { None };
    p.rows[n - 1].cells.iter().take(3).find_map(named).unwrap_or_default()
}

#[test]
fn alone_in_two_clicks() {
    let mut d = desk(sample::full());
    d.click("free");
    d.click("begin");
    let s = started(&d).expect("a match has begun");
    // whoever is here, against computer players
    assert_eq!(s.people.len(), 1);
    assert!(s.places.iter().filter(|p| p.computer.is_some()).count() >= 1, "{s:?}");
    assert!(s.players().iter().all(|n| s.place(*n).unwrap().tribe.is_some()), "all tribes are drawn");
    assert!(s.problems().is_empty());
    assert!(s.options.iter().any(|o| o.0 == "carriers" && o.1 == 1), "the rules of the preset go along: {:?}", s.options);
}

#[test]
fn the_same_with_a_controller() {
    let mut d = desk(sample::full());
    // from "continue" two down, press, and "extra" is the button of the page
    d.push(1, B::Down);
    d.push(1, B::Down);
    d.push(1, B::South);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "free");
    d.push(1, B::West);
    d.wait(0.3);
    assert!(started(&d).is_some(), "{:?}", d.client.done);
}

/// What is new is told after an update; what older versions brought can be read at any time.
#[test]
fn the_news_of_all_versions() {
    let mut d = desk(sample::full());
    d.show("news");
    d.wait(0.5);
    // two versions since the last time: both at once
    assert!(d.reads("2 new versions") && d.reads("2 versions since the last time") && d.reads("One menu for all games."));
    // which are new is said in a word, not by a sign that pushes the day away
    assert!(d.reads("0.2.41 · new") && !d.reads("0.2.9 · new"));
    let shown = d.menu.shown();
    let list = shown.parts.iter().find_map(|p| if let ("list", wusel_ui::page::Body::Items(l)) = (p.slot, &p.body) { Some(l.clone()) } else { None }).unwrap();
    assert!(list.items.iter().all(|i| i.sign.is_none()) && list.items[1..list.items.len() - 1].iter().all(|i| &*i.note == "24.12.2026"));
    // what is told is divided by the games: a line does not have to name its own any more
    assert!(d.reads("• The rings of a fisher go on over water.") && !d.reads("The Settlers IV: the rings"));
    let dots = |d: &Desk| d.ui.texts().iter().filter(|t| t.text.contains('•')).map(|t| t.text.matches('•').count()).max();
    assert!(d.ui.texts().iter().all(|t| !t.text.contains("• •")), "one dot before a point");
    assert!(dots(&d).is_some());
    d.click("news:0.2.9");
    assert!(d.reads("Version 0.2.9") && d.reads("Small fixes and improvements."));
    // one that cannot take the place of this one: where it is, and why it does not come by itself
    d.menu.world.update = Update::Closed("0.3.1".into());
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("Nothing can be written to where the program lies"));
    d.click("page");
    assert_eq!(d.asked(|o| matches!(o, Out::Web(to) if to.ends_with("/wusel-engine/releases/latest"))), 1);
    // no room for it: how much is missing
    d.menu.world.update = Update::Full("0.3.1".into(), 340 << 20);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("340.0 MB are missing") && !d.reads("To the download"));
    // at the end of the list stands what the program is
    d.click("news:about");
    assert!(d.reads("General") && d.reads("The help shows every building and good"));
    d.menu.world.update = Update::None;
    d.menu.world.news.retain(|n| n.version != "0.3.1");
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    d.click("ok");
    assert_eq!(d.asked(|o| matches!(o, Out::NewsSeen)), 1);
    // nothing is new any more, and all of it is still there
    d.show("start");
    d.wait(0.5);
    assert!(!d.menu.shown().parts.iter().any(|p| p.slot == "news"));
    d.show("options");
    d.wait(0.5);
    d.say("news", What::Press);
    assert_eq!(d.menu.page(), "news");
    assert!(d.reads("Version 0.3.0") && !d.reads("2 versions since the last time"));
}

/// After an update the start page says so; what is new is read in a small window over it.
#[test]
fn what_is_new_is_read_where_one_is() {
    let mut d = desk(sample::full());
    d.menu.world.update = Update::None;
    d.show("start");
    d.wait(0.5);
    d.click("news");
    assert_eq!(d.menu.page(), "start");
    assert!(d.reads("2 versions since the last time") && d.reads("One menu for all games.") && d.reads("Read"));
    assert_eq!(d.asked(|o| matches!(o, Out::NewsSeen)), 0);
    d.click("answer:0");
    assert_eq!(d.asked(|o| matches!(o, Out::NewsSeen)), 1);
    assert_eq!(d.menu.page(), "start");
    assert!(!d.menu.shown().parts.iter().any(|p| p.slot == "news"));
}

/// After an update that opens by itself, once. Only its button says that it was read: whoever closes
/// it in another way finds a button that says there is something new.
#[test]
fn what_is_new_opens_once_and_stays_until_it_is_read() {
    let open = |d: &Desk| d.reads("2 versions since the last time");
    let fresh = |more: World| {
        let mut d = desk(World { update: Update::None, news_opens: true, ..more });
        d.show("start");
        d.wait(0.5);
        d
    };
    for way in 0..3 {
        let mut d = fresh(sample::full());
        d.menu.tell_unread(&mut d.ui);
        d.wait(0.4);
        assert!(open(&d) && d.reads("One menu for all games."), "{:?}", d.texts());
        match way {
            0 => _ = d.push(1, B::East),
            1 => _ = d.key(Key::Escape),
            _ => d.say_on(d.menu.top(), "", What::Back),
        }
        d.wait(0.4);
        assert!(!open(&d) && d.reads("New: version"), "way {way}: {:?}", d.texts());
        assert_eq!(d.client.done.iter().filter(|o| matches!(o, Out::NewsSeen)).count(), 0, "way {way}");
        // not a second time by itself, but at its button
        d.menu.tell_unread(&mut d.ui);
        d.wait(0.4);
        assert!(!open(&d), "way {way}");
        assert_eq!(d.asked(|o| *o == Out::NewsTold), 1);
        d.click("news");
        d.wait(0.4);
        assert!(open(&d));
        d.click("answer:0");
        assert_eq!(d.asked(|o| *o == Out::NewsSeen), 1);
        d.wait(0.4);
        assert!(!open(&d) && !d.reads("New: version"));
    }
    // not when it may not, not before the first questions, and not for whoever is here for the first time
    let quiet = [
        World { news_opens: false, ..sample::full() },
        World { first: true, ..sample::full() },
        World { news: Vec::new(), ..sample::full() },
    ];
    for (n, w) in quiet.into_iter().enumerate() {
        let opens = w.news_opens || n > 0;
        let mut d = fresh(w);
        d.menu.world.news_opens = opens;
        d.menu.tell_unread(&mut d.ui);
        d.wait(0.4);
        assert_eq!((open(&d), d.asked(|o| *o == Out::NewsTold)), (false, 0), "{n}");
    }
}

/// With a controller the button beside a list takes what is shown there; a mouse on its way to
/// the button changes nothing.
#[test]
fn what_is_shown_is_taken() {
    use wusel_ui::page::Body;
    let named = |d: &Desk| {
        let page = d.menu.shown();
        let text = |slot: &str| {
            page.parts.iter().find(|p| p.slot == slot).map_or(String::new(), |p| match &p.body {
                Body::Story { title, .. } => title.to_string(),
                // (a button says it as its help, where it has no line of its own)
                Body::Items(l) if l.items[0].note.is_empty() => l.items[0].help.to_string(),
                Body::Items(l) => l.items[0].note.to_string(),
                _ => String::new(),
            })
        };
        (text("story"), text("act"))
    };
    let mut d = desk(sample::full());
    d.show("maps");
    d.wait(0.5);
    let first = named(&d).1;
    d.push(1, B::Down);
    d.push(1, B::Down);
    d.wait(0.5);
    let (shown, taken) = named(&d);
    assert_eq!(shown, taken);
    assert_ne!(first, taken, "another map");
    d.push(1, B::West);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "free");
    assert!(d.reads(&taken), "{taken}");
    // the buttons beside the presets are about the one people are at, too
    d.show("presets");
    d.wait(0.5);
    let first = named(&d).0;
    d.push(1, B::Up);
    d.wait(0.5);
    let (shown, taken) = named(&d);
    assert_eq!(shown, taken);
    assert_ne!(first, taken, "another preset");

    let mut d = desk(sample::full());
    d.show("maps");
    d.wait(0.5);
    let before = d.asked(|o| matches!(o, Out::Describe(_)));
    d.push(1, B::Down);
    d.push(1, B::Down);
    d.wait(0.5);
    assert!(d.asked(|o| matches!(o, Out::Describe(_))) > before, "the text about the map one is at");

    let mut d = desk(sample::full());
    d.show("maps");
    d.wait(0.5);
    let Some(Body::Items(l)) = d.menu.shown().part("list").cloned() else { panic!("no list") };
    let others: Vec<_> = l.items.iter().enumerate().filter(|(n, _)| Some(*n) != l.chosen).map(|(_, i)| i.id).collect();
    let first = named(&d).1;
    let (x, y) = d.ui.places().iter().find(|p| others.contains(&p.0)).expect("another map").1.center();
    d.cursor(x, y);
    d.wait(0.3);
    assert_eq!(named(&d), (first.clone(), first), "only passed on the way");
}

/// Whoever points passes other rows on the way: a page shows what was clicked, however the mouse is
/// moved. With a controller it shows what they are at.
#[test]
fn a_mouse_chooses_by_a_click() {
    let mut d = desk(sample::full());
    d.show("news");
    d.wait(0.5);
    let story = |d: &Desk| d.menu.shown().parts.iter().find_map(|p| if let Body::Story { title, .. } = &p.body { Some(title.to_string()) } else { None }).unwrap();
    let row = |d: &Desk, text: &str| d.ui.texts().iter().find(|t| t.text.starts_with(text)).expect("in view").at.center();
    let first = story(&d);
    for version in ["0.2.41", "0.2.11", "0.2.9"] {
        let (x, y) = row(&d, version);
        d.cursor(x, y);
        d.wait(0.3);
        assert_eq!(story(&d), first, "{version} was only passed");
    }
    let at = row(&d, "0.2.11");
    d.click_at(at, 0.0);
    d.wait(0.3);
    assert_eq!(story(&d), "Version 0.2.11");
    let (x, y) = row(&d, "0.2.41");
    d.cursor(x, y);
    d.wait(0.3);
    assert_eq!(story(&d), "Version 0.2.11");
    // (the first push only shows where they are)
    d.push(1, B::Down);
    d.push(1, B::Down);
    d.wait(0.3);
    assert_ne!(story(&d), "Version 0.2.11");
    // back to the mouse: what was chosen last is shown again
    let (x, y) = row(&d, "0.2.41");
    d.cursor(x, y);
    d.wait(0.3);
    assert_eq!(story(&d), "Version 0.2.11");
    // a click on a campaign leads into it at once: there the page tells before what it is about
    d.show("campaigns");
    d.wait(0.5);
    let first = story(&d);
    let names: Vec<String> = d.menu.world.campaigns.iter().filter_map(|c| Some(d.row(&format!("campaign:{}", c.id))?.2)).collect();
    let in_view = |d: &Desk, name: &str| d.ui.texts().iter().find(|t| *t.text == *name).map(|t| t.at.center());
    let other = names.iter().filter(|n| **n != first).find_map(|n| in_view(&d, n)).expect("another campaign in view");
    d.cursor(other.0, other.1);
    d.wait(0.3);
    assert_ne!(story(&d), first);
}

/// How a match is won stands on its page, unless it is won the usual way.
#[test]
fn another_goal_can_be_seen() {
    let mut world = sample::full();
    let rule = world.options.iter().find(|o| o.rule && o.lobby).cloned().unwrap();
    let goals = [Named::is("usual", "As usual"), Named::is("collectors", "Most goods")].to_vec();
    world.options.push(Opt { key: "goal".into(), games: vec![GameId::S4], kind: OptKind::Choice(goals), presets: Some([0; 3]), value: 0, ..rule });
    let mut s = sample::setup(world.maps.iter().find(|m| m.game == GameId::S4 && !m.single_player).unwrap());
    s.apply(0, Wish::Join { local: 0, name: "Anna".into(), device: Default::default() });
    world.setup = Some(s);
    let mut d = desk(world);
    d.show("free");
    d.wait(0.5);
    let note = |d: &Desk| d.menu.shown().note.to_string();
    assert!(!note(&d).contains("As usual"), "{}", note(&d));
    d.menu.world.setup.as_mut().unwrap().options.push(("goal".into(), 1));
    d.menu.refresh(&mut d.ui);
    d.wait(0.5);
    assert!(note(&d).ends_with(": Most goods"), "{}", note(&d));
    assert!(d.reads("Most goods"));
}

/// The Vikings of Settlers IV live by the rules of Settlers III: chosen like any other tribe,
/// as long as the option allows it.
#[test]
fn a_tribe_of_another_game() {
    use wusel_match::{GameId, setup::Tribe};
    let mut world = sample::full();
    let rule = world.options.iter().find(|o| o.rule && o.lobby).cloned().unwrap();
    let more = Opt { key: "more_tribes".into(), kind: OptKind::Switch, presets: Some([0, 0, 1]), value: 1, lobby: false, ..rule };
    world.options.push(Opt { games: vec![GameId::S3], ..more });
    // (somebody has asked for all of them before)
    world.options.iter_mut().filter(|o| o.key == "guests").for_each(|o| o.value = 1);
    world.preset = 2; // (Wusel)
    let mut d = desk(world);
    d.show("maps");
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S3 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    assert_eq!(d.menu.page(), "free");
    d.wait(0.5);
    let own = d.menu.world.setup.as_ref().unwrap().person(0, 0).and_then(|p| p.place).expect("a place");
    let vikings = Tribe { game: GameId::S3, number: 4 };
    let all = listed(d.menu.world.setup.as_ref().unwrap(), own);
    let at = 1 + all.iter().position(|t| *t == vikings).expect("they are offered");
    d.click(&format!("tribe:{own}"));
    d.wait(0.4);
    // (the list is longer than its window)
    d.ui.focus(0, format!("choice:{at}").as_str(), 0);
    d.wait(0.6);
    let texts = |d: &Desk| d.ui.texts().iter().map(|t| t.text.to_string()).collect::<Vec<_>>();
    assert!(d.reads("Vikings"), "{:?}", texts(&d));
    d.click(&format!("choice:{at}"));
    d.wait(0.4);
    let place = |d: &Desk| d.menu.world.setup.as_ref().unwrap().place(own).unwrap().clone();
    assert_eq!((place(&d).tribe, place(&d).guise), (Some(vikings), None));
    // (the Vikings of Settlers IV themselves can play here, too)
    assert!(all.contains(&vikings.home()));
    // (everybody sees who they are at home, and by whose rules they play)
    assert!(d.reads("IV Vikings") && d.reads("Rules of III"), "{:?}", texts(&d));
    d.click("begin");
    assert_eq!(started(&d).expect("a match has begun").place(own).unwrap().tribe, Some(vikings));
}

/// The host gives a computer player and themself a handicap; the option decides whether anybody has one.
#[test]
fn a_handicap_for_somebody() {
    use wusel_match::{GameId, Handicap};
    let mut world = sample::full();
    world.preset = 2; // (Recommended)
    let mut d = desk(world);
    d.show("maps");
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S3 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    d.wait(0.5);
    let setup = |d: &Desk| d.menu.world.setup.clone().unwrap();
    let own = setup(&d).person(0, 0).and_then(|p| p.place).expect("a place");
    let other = setup(&d).computer_places()[0];
    // one step for a computer player
    d.click(&format!("who:{other}"));
    d.wait(0.4);
    assert_eq!((setup(&d).handicap(other), d.reads("Settlers per house")), (Handicap::NONE, false));
    d.say_on("seat", "handicap", What::Choose(1));
    assert_eq!(setup(&d).handicap(other), Handicap::HARDCORE);
    assert!(who(&d, other.into()).contains("+"), "{}", who(&d, other.into()));
    // then its own numbers, beginning with those
    d.say_on("seat", "handicap", What::Choose(2));
    assert_eq!(setup(&d).handicap(other), Handicap::HARDCORE);
    d.say_on("seat", "handicap:settlers", What::Slide(-20.0));
    d.say_on("seat", "handicap:strength", What::Slide(10_000.0));
    assert_eq!(setup(&d).handicap(other), Handicap { strength: 100, health: 20, settlers: -20 });
    assert!(who(&d, other.into()).contains("+-"), "{}", who(&d, other.into()));
    d.push(1, B::East);
    // people have one as well, until nobody plays there
    d.click(&format!("who:{own}"));
    d.wait(0.4);
    d.say_on("seat", "handicap", What::Choose(1));
    assert_eq!(setup(&d).handicap(own), Handicap::HARDCORE);
    d.push(1, B::East);
    d.click(&format!("who:{other}"));
    d.wait(0.4);
    d.say_on("seat", "nobody", What::Press);
    assert_eq!(setup(&d).place(other).unwrap().handicap, Handicap::NONE);
    // without the option there is none
    let mut s = setup(&d);
    s.set_options(vec![("handicap".into(), 0)]);
    assert_eq!((s.handicap(own), s.set_handicap(own, Handicap::HARDCORE)), (Handicap::NONE, false));
}

/// Guests see who has one, and cannot change it.
#[test]
fn guests_see_the_handicap() {
    let mut w = sample::room_world();
    w.machine = 1;
    let mut d = desk(w);
    d.show("free");
    assert_eq!([1, 4].map(|n| who(&d, n)), ["Anna (handicap)", "Gudrun the Quick (hard+*)"]);
    d.click("who:4");
    d.wait(0.4);
    assert!(d.reads("Strength of soldiers +10 %, Health of soldiers +20 %"));
    d.say_on("seat", "handicap", What::Choose(0));
    assert!(!d.menu.world.setup.as_ref().unwrap().handicap(4).is_none());
}

/// A computer player of Settlers IV begins like a person, unless the host gives it the bonus that it had in the original. The
/// other games have no such switch.
#[test]
fn a_bonus_at_the_start_can_be_turned_on() {
    for game in [wusel_match::GameId::S4, wusel_match::GameId::S2] {
        let mut d = desk(sample::full());
        d.show("maps");
        let m = d.menu.world.maps.iter().find(|m| m.players >= 2 && m.game == game && !m.single_player && m.needs.is_none()).cloned().unwrap();
        let path = m.path().unwrap().display().to_string();
        d.say(&format!("map:{path}"), What::Press);
        d.say(&format!("map:{path}"), What::Press);
        d.wait(0.5);
        d.click("who:2");
        let usual = d.menu.world.setup.as_ref().unwrap().usual_computer(2).unwrap();
        d.click(&format!("ai:{}@2", usual.ai));
        let extra = |d: &Desk| d.menu.world.setup.as_ref().unwrap().has_start_goods(2);
        if game != wusel_match::GameId::S4 {
            assert_eq!(extra(&d), None);
            continue;
        }
        assert_eq!(extra(&d), Some(false));
        assert!(d.reads("It begins like a person, without a bonus"), "{:?}", d.texts());
        d.click("start-goods");
        assert_eq!(extra(&d), Some(true));
        assert!(!d.reads("It begins like a person, without a bonus"), "{:?}", d.texts());
        // it stays at another level, but not at hard
        d.click(&format!("ai:{}@1", usual.ai));
        assert_eq!(extra(&d), Some(true));
        d.click(&format!("ai:{}@3", usual.ai));
        assert_eq!(extra(&d), Some(false));
        assert!(d.at("start-goods").is_none() && d.reads("At hard there is no bonus"), "{:?}", d.texts());
    }
}

#[test]
fn another_computer_player_and_its_tribes() {
    let mut d = desk(sample::full());
    d.show("maps");
    // one for four of Settlers II
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == wusel_match::GameId::S2 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    assert_eq!(d.menu.page(), "free");
    d.wait(0.5);
    assert!(!who(&d, 2).is_empty());
    d.click("who:2");
    assert!(d.ui.is_open("seat"));
    // first the usual one at each of its levels; everybody else is one click away
    let usual = d.menu.world.setup.as_ref().unwrap().usual_computer(2).unwrap();
    // (whoever is chosen next begins at the level that was the last)
    for level in [1, 3, 2] {
        d.click(&format!("ai:{}@{level}", usual.ai));
        assert_eq!(d.menu.world.setup.as_ref().unwrap().place(2).unwrap().computer.as_ref().map(|c| (&*c.ai, c.level)), Some((&*usual.ai, level)));
    }
    assert!(!d.reads("Gudrun the Quick"));
    d.click("others");
    assert!(d.reads("Gudrun the Quick"), "{:?}", d.texts());
    d.click("ai:gudrun");
    // (to know the map is said, but it is normal for a computer player)
    assert!(who(&d, 2).contains("Gudrun the Quick") && !who(&d, 2).contains('*'), "{}", who(&d, 2));
    assert!(d.reads("It does not cheat.") && d.reads("knows the whole map") && !d.reads("Bonus:"));
    assert!(d.reads("only a behaviour of its own"));
    let s = d.menu.world.setup.clone().unwrap();
    assert_eq!(s.place(2).unwrap().computer.as_ref().unwrap().cheats, [Cheat::Sight]);
    // the tribes it can play, all of this game
    let tribes = s.tribes(2);
    assert!(!tribes.is_empty());
    d.click("its-tribe:2");
    assert_eq!(d.menu.world.setup.as_ref().unwrap().place(2).unwrap().tribe, Some(tribes[1]));
    // the strongest gets goods too: that is said as well
    d.ui.focus(0, "level", 0);
    d.wait(0.3);
    d.push(1, B::Right);
    d.wait(0.3);
    assert_eq!(d.menu.world.setup.as_ref().unwrap().place(2).unwrap().computer.as_ref().unwrap().cheats, [Cheat::Sight, Cheat::Goods]);
    assert!(d.reads("It cheats:") && d.reads("gets goods for nothing") && who(&d, 2).contains('*'), "{}", who(&d, 2));
    // one that does not cheat, unless people let it
    d.click(&format!("ai:{}@2", usual.ai));
    assert!(d.reads("It does not cheat."));
    assert!(!d.reads("only a behaviour of its own"));
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: wusel_ui::node::id("seat"), id: "temper".into(), index: 0, what: What::Choose(0) });
    d.wait(0.1);
    assert_eq!(d.menu.world.setup.as_ref().unwrap().temper(2), Temper::Peaceful);
    assert!(who(&d, 2).contains("peaceful"), "{}", who(&d, 2));
    d.click("cheat:sight");
    assert_eq!(d.menu.world.setup.as_ref().unwrap().place(2).unwrap().computer.as_ref().unwrap().cheats, [Cheat::Sight]);
    assert!(!who(&d, 2).contains('*') && d.reads("It does not cheat.") && d.reads("knows the whole map"));
    d.push(1, B::East);
    assert!(!d.ui.is_open("seat"));
    d.click("begin");
    assert!(started(&d).is_some());
}

/// How strong a computer player of Settlers IV is and what it builds are two choices: one stays when the other
/// changes.
#[test]
fn a_building_order_beside_the_level() {
    let mut d = desk(sample::room_world());
    d.show("free");
    let n = 2;
    d.click(&format!("who:{n}"));
    let now = |d: &Desk| d.menu.world.setup.as_ref().unwrap().place(n).unwrap().clone();
    let level = |d: &mut Desk, l: u8| d.click(&format!("ai:{}@{l}", ai::S4_OWN));
    let order = |d: &mut Desk, k: usize| {
        d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: wusel_ui::node::id("seat"), id: "build".into(), index: 0, what: What::Choose(k) });
        d.wait(0.1);
    };
    let is = |d: &Desk| now(d).computer.map(|c| (c.ai, c.level)).unwrap();
    level(&mut d, 3);
    assert_eq!(is(&d), (ai::S4_OWN.into(), 3));
    let page = d.menu.on_top().expect("a sheet");
    let Some(Body::Pick(pick)) = page.part("build") else { panic!("nothing to choose") };
    assert_eq!((pick.names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), pick.at), (["Original", "Wusel", "Romans test, small", "Vikings test"].map(String::from).to_vec(), 1));
    order(&mut d, 2);
    assert_eq!(is(&d), ("plan-romans".into(), 3));
    assert!(who(&d, usize::from(n)).contains("Romans test, small (hard"), "{}", who(&d, usize::from(n)));
    level(&mut d, 1);
    assert_eq!(is(&d), ("plan-romans".into(), 1));
    // one that is for Vikings plays them
    order(&mut d, 3);
    assert_eq!((is(&d), now(&d).tribe.map(|t| t.number)), (("plan-vikings-food".into(), 1), Some(1)));
    order(&mut d, 0);
    assert_eq!(is(&d), (ai::S4_CLASSIC.into(), 1));
    level(&mut d, 2);
    assert_eq!(is(&d), (ai::S4_OWN.into(), 2));
}

/// What a computer player builds by is only to choose with the other experimental things: without them there are the three, and
/// whoever plays there already.
#[test]
fn building_orders_on_trial() {
    let names = |trials: i32, plays: &str| {
        let mut world = sample::room_world();
        let like = world.options.iter().find(|o| !o.rule).cloned().unwrap();
        world.options.push(Opt { key: "experimental".into(), value: trials, ..like });
        let mut d = desk(world);
        d.show("free");
        d.menu.world.setup.as_mut().unwrap().places[1].computer = Some(Computer::new(plays, 3));
        d.click("who:2");
        let page = d.menu.on_top().expect("a sheet");
        let Some(Body::Pick(pick)) = page.part("build") else { return String::new() };
        pick.names.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")
    };
    assert_eq!(names(0, ai::S4_OWN), "");
    assert_eq!(names(1, ai::S4_OWN), "Original, Wusel, Romans test, small, Vikings test");
    assert_eq!(names(0, "plan-romans"), "");
}

/// A guest who does not have the host's computer player sees that it cheats.
#[test]
fn guests_see_who_cheats() {
    let mut w = sample::room_world();
    w.machine = 1;
    let s = w.setup.as_mut().unwrap();
    let c = s.place_mut(4).unwrap().computer.as_mut().unwrap();
    (c.ai, c.name, c.cheats) = ("not-here".into(), "Stranger".into(), vec![Cheat::Mines, Cheat::Strength, Cheat::Goods]);
    let mut d = desk(w);
    d.show("free");
    assert!(who(&d, 4).contains("Stranger") && who(&d, 4).contains('*'), "{}", who(&d, 4));
    assert!(d.menu.shown().note.contains("*\u{a0}cheats"), "the page says what the star means");
    d.click("who:4");
    assert!(d.reads("It cheats:") && d.reads("gets goods for nothing") && d.reads("its mines never run dry"));
    assert!(d.reads("Bonus:") && d.reads("its soldiers fight better"));
}

/// The choice of the strength for all has the star at the levels that cheat, with the word for it,
/// and the page says what it means.
#[test]
fn the_choice_says_which_levels_cheat() {
    let mut w = sample::room_world();
    let s = w.setup.as_mut().unwrap();
    s.places.iter_mut().filter(|p| p.computer.is_some()).for_each(|p| p.computer = Some(Computer::new("gudrun", 3)));
    let mut d = desk(w);
    d.show("free");
    let page = d.menu.shown();
    let Some(Body::Pick(p)) = page.part("level") else { panic!("no choice") };
    let marked: Vec<bool> = p.names.iter().map(|n| n.contains('*')).collect();
    assert_eq!(marked, [false, false, true], "{:?}", p.names);
    assert!(p.notes[0].is_empty() && p.notes[2].contains("cheats") && p.help.contains("cheats"), "{:?} {}", p.notes, p.help);
    assert!(page.note.contains("*\u{a0}cheats"), "{}", page.note);
}

/// Better soldiers and more at the start are a bonus. It is said, but nobody calls it cheating.
#[test]
fn a_bonus_is_no_cheating() {
    let mut w = sample::room_world();
    w.machine = 1;
    let s = w.setup.as_mut().unwrap();
    s.places.iter_mut().for_each(|p| p.computer.iter_mut().for_each(|c| c.cheats.clear()));
    let c = s.place_mut(4).unwrap().computer.as_mut().unwrap();
    (c.ai, c.name, c.cheats) = ("not-here".into(), "Stranger".into(), vec![Cheat::Strength, Cheat::Start]);
    let mut d = desk(w);
    d.show("free");
    assert!(who(&d, 4).contains("Stranger") && !who(&d, 4).contains('*'), "{}", who(&d, 4));
    assert!(!d.menu.shown().note.contains('*'), "{}", d.menu.shown().note);
    d.click("who:4");
    assert!(d.reads("Stranger (") && d.reads("bonus)"), "{:?}", d.texts());
    assert!(d.reads("It does not cheat.") && !d.reads("It cheats:"));
    // (how much more goes by its level)
    assert!(d.reads("Bonus:") && d.reads("its soldiers fight better") && d.reads("goods, ") && d.reads("soldiers more"), "{:?}", d.texts());
}

#[test]
fn a_guest_wishes_and_the_host_decides() {
    let mut w = sample::room_world();
    w.machine = 1;
    let mut d = desk(w);
    d.show("free");
    d.click("begin");
    assert!(d.asked(|o| *o == Out::Wish(Wish::Ready { local: 0, on: true })) == 1, "{:?}", d.client.done);
    assert!(started(&d).is_none());
    // leaving asks first
    d.push(1, B::East);
    d.wait(0.3);
    assert!(d.ui.is_open("message"));
    d.click("answer:0");
    assert_eq!(d.menu.page(), "free");
    // a look at the start page: the room stays
    d.push(1, B::East);
    d.wait(0.3);
    d.click("answer:1");
    assert_eq!(d.menu.page(), "start");
    assert!(d.asked(|o| *o == Out::Door(Door::Here)) == 0 && d.menu.world.setup.is_some(), "{:?}", d.client.done);
    d.show("free");
    d.push(1, B::East);
    d.wait(0.3);
    d.click("answer:2");
    assert_eq!(d.menu.page(), "start");
    assert!(d.asked(|o| *o == Out::Door(Door::Here)) == 1 && d.menu.world.setup.is_none(), "{:?}", d.client.done);
}

/// A room of two, and the guest is ready.
fn both_ready() -> World {
    let mut w = sample::room_world();
    let have = w.have();
    let s = w.setup.as_mut().unwrap();
    s.remove_machine(2);
    s.machines.iter_mut().for_each(|m| m.games = have.clone());
    s.starts = Default::default();
    s.options.clear();
    assert!(s.apply(1, Wish::Ready { local: 0, on: true }));
    assert_eq!(s.problems(), []);
    w
}

/// Whoever clicks on "Start" starts, also with others in the room, and so does one press on a controller.
#[test]
fn one_press_starts_a_room() {
    let mut d = desk(both_ready());
    d.show("free");
    let at = d.at("begin").unwrap();
    d.click_at(at, 0.05);
    d.frame();
    assert!(started(&d).is_some(), "a mouse: {:?}", d.client.done);
    let mut d = desk(both_ready());
    d.show("free");
    d.push(1, B::West);
    d.frame();
    assert!(started(&d).is_some(), "a controller: {:?}", d.client.done);
    let mut d = desk(both_ready());
    d.show("free");
    let at = d.at("begin").unwrap();
    d.tap_at(at, 0.05);
    d.frame();
    assert!(started(&d).is_some(), "a finger: {:?}", d.client.done);
    // not before the guest is ready
    let mut w = both_ready();
    w.setup.as_mut().unwrap().apply(1, Wish::Ready { local: 0, on: false });
    let mut d = desk(w);
    d.show("free");
    d.click("begin");
    assert!(started(&d).is_none() && d.menu.page() == "free");
}

/// Where the same button joins and goes on it has to be held, and says so. A mouse cannot know.
#[test]
fn going_on_from_the_people() {
    let mut d = desk(sample::full());
    d.show("people");
    d.push(1, B::West);
    d.wait(0.2);
    assert_eq!(d.menu.page(), "people");
    let told: Vec<String> = d.ui.floating().iter().map(|t| t.text.to_string()).collect();
    assert!(told.iter().any(|t| t == "Hold to confirm: On to the match"), "{told:?}");
    d.hold(1, B::West, 1.0);
    assert_ne!(d.menu.page(), "people");
    let mut d = desk(sample::full());
    d.show("people");
    let at = d.at("begin").unwrap();
    d.click_at(at, 0.05);
    d.frame();
    assert_ne!(d.menu.page(), "people");
}

/// What a closed row of rules says on the page of a match.
fn rules_said(d: &Desk) -> String {
    let page = d.menu.shown();
    let Some(Body::Options(all)) = page.part("rules") else { panic!("no rules") };
    wusel_ui::page::leading(all).expect("one of them stands for all")
}

/// How far they are from the preset they come from: the first words of its help, as no line may grow.
fn rules_noted(d: &Desk) -> String {
    let page = d.menu.shown();
    let Some(Body::Options(all)) = page.part("rules") else { panic!("no rules") };
    assert!(all[0].note.is_empty());
    all[0].help.split_once(". ").filter(|h| ["Based on ", "Nach "].iter().any(|w| h.0.starts_with(w))).map_or(String::new(), |h| h.0.to_string())
}

/// The names of all lines on the page of all other rules.
fn other_rules(d: &Desk) -> Vec<String> {
    let page = d.menu.shown();
    assert_eq!(d.menu.page(), "match-rules");
    let Some(Body::Options(all)) = page.part("main") else { panic!("no rules") };
    all.iter().map(|e| e.name.to_string()).collect()
}

/// What the line that leads there says is changed on it.
fn changed_behind(d: &Desk) -> String {
    let page = d.menu.shown();
    let Some(Body::Options(all)) = page.part("rules") else { panic!("no rules") };
    let e = all.last().unwrap();
    assert_eq!(*d.menu.name_of(e.id), *"more-rules");
    let wusel_ui::page::Value::Press(says) = &e.value else { panic!("no button") };
    says.to_string()
}

fn story(d: &Desk) -> String {
    let page = d.menu.shown();
    let Some(Body::Story { text, .. }) = page.part("story") else { panic!("no story") };
    text.to_string()
}

/// A match of The Settlers IV with the rules of Wusel, and nobody has chosen anything before.
fn first_match() -> Desk {
    let mut w = sample::full();
    (w.preset, w.presets, w.memory) = (2, w.presets[..3].to_vec(), Memory::default());
    w.options.extend(sample::rules_of_matches());
    let path = w.maps.iter().find(|m| m.game == GameId::S4 && m.players >= 4 && m.needs.is_none() && !m.coop).and_then(|m| m.path()).unwrap().to_path_buf();
    let mut d = desk(w);
    d.show("maps");
    d.say(&format!("map:{}", path.display()), What::Press);
    d.say("take", What::Press);
    assert_eq!(d.menu.page(), "free");
    d
}

/// Whoever is in the room and reads the page in this language.
fn guest_of(d: &Desk, language: &str) -> Desk {
    let mut w = sample::room_world();
    (w.machine, w.setup) = (1, d.menu.world.setup.clone());
    w.presets.truncate(3);
    w.preset = 0;
    let mut g = Desk::new("paper", language, HD, w);
    g.show("free");
    g
}

/// Everybody in a room reads the same name for the host's rules, each in their language.
#[test]
fn guests_read_what_the_rules_are_called() {
    let mut d = desk(sample::room_world());
    d.show("free");
    assert_eq!(rules_said(&d), "Rules: Friday evening");
    // only for this match
    let old = setup(&d).clone();
    d.say("opt:settlers", What::Slide(12000.0));
    assert_eq!((rules_said(&d), rules_noted(&d)), ("Rules: Own rules".into(), "Based on Friday evening: 1 change".into()));
    // (nobody else knows what is in that one)
    let g = guest_of(&d, "de");
    assert_eq!((rules_said(&g), rules_noted(&g)), ("Regeln: Eigene Regeln".into(), "Nach Friday evening".into()));
    d.say("opt:settlers", What::Slide(4000.0));
    assert_eq!(rules_said(&guest_of(&d, "en")), "Rules: Friday evening");
    // a built-in one, chosen while they are there
    d.say("rules-preset", What::Choose(0));
    assert_eq!((rules_said(&d), rules_said(&guest_of(&d, "de"))), ("Rules: Original".into(), "Regeln: Original".into()));
    // everybody knows what is different then, and can read it there
    d.say("opt:settlers", What::Slide(12000.0));
    let mut g = guest_of(&d, "en");
    assert_eq!((rules_said(&g), rules_noted(&g)), ("Rules: Own rules".into(), "Based on Original: 1 change".into()));
    let before = setup(&g).clone();
    g.say("rules-preset", What::Press);
    assert_eq!((g.menu.page(), rows(&g)), ("preset", vec!["Own rules".to_string()]));
    assert!(story(&g).contains("Most settlers: 4000 → *12000*"), "{}", story(&g));
    g.click("own-rules");
    assert_eq!((g.menu.page(), setup(&g)), ("free", &before), "there is nothing to choose for a guest");
    // a balance: with its version, because the newest one may be another where they are
    let ubo = wusel_options::balances::of("ubo").unwrap().0;
    let name = format!("Wusel (Preseason) {}", ubo.version);
    d.menu.world.presets.extend(sample::many().presets.into_iter().filter(|p| p.id == "ubo"));
    d.show("numbers");
    d.say("preset", What::Press);
    d.click("all-presets");
    d.click("preset:ubo");
    d.show("free");
    assert_eq!((rules_said(&d), rules_said(&guest_of(&d, "de"))), (format!("Rules: {name}"), format!("Regeln: {name}")));
    let called = &mut d.menu.world.setup.as_mut().unwrap().called;
    assert_eq!((called.id.clone(), called.name.clone()), (ubo.id(), name.clone()));
    // what is different from it, for everybody
    d.say("opt:settlers", What::Slide(12000.0));
    let noted = (format!("Based on {name}: 1 change"), "Rules: Own rules".to_string());
    assert_eq!((rules_noted(&d), rules_said(&d)), noted);
    let g = guest_of(&d, "en");
    assert_eq!((rules_noted(&g), rules_said(&g)), noted);
    // the arrows lead to Wusel, and back to what was there
    let stands = setup(&d).clone();
    let n = (0..9).find(|n| {
        d.say("rules-preset", What::Choose(*n));
        rules_said(&d) == "Rules: Wusel"
    });
    assert!(n.is_some() && setup(&d).changes.iter().all(|c| c.1.is_empty()), "nothing of the balance is left");
    let n = (0..9).find(|n| {
        d.say("rules-preset", What::Choose(*n));
        rules_said(&d) == "Rules: Own rules"
    });
    assert!(n.is_some());
    assert_eq!((&setup(&d).options, &setup(&d).changes), (&stands.options, &stands.changes));
    let called = &mut d.menu.world.setup.as_mut().unwrap().called;
    called.id = "ubo-9-9-9-2033-01-01".into();
    let g = guest_of(&d, "de");
    assert_eq!((rules_said(&g), rules_noted(&g)), ("Regeln: Eigene Regeln".into(), format!("Nach {name}")), "a version nobody here knows");
    // the host's release does not say it: then the first value says what it is about
    d.menu.world.setup = Some(old);
    d.menu.world.setup.as_mut().unwrap().called = Default::default();
    assert_eq!(rules_said(&guest_of(&d, "en")), "Goods at the start: Medium");
    // it comes from somebody else: no line breaks, not too long, nothing unknown
    d.menu.world.setup.as_mut().unwrap().called = wusel_match::setup::RulesName { id: "of-later".into(), name: "a\nb".repeat(40), changed: false };
    let said = rules_said(&guest_of(&d, "en"));
    assert!(said.starts_with("Rules: abab") && said.len() < 50, "{said}");
}

/// Menus, looks and handling are nobody's rules, and rules are nobody's look.
#[test]
fn the_rules_of_a_match_are_only_its_rules() {
    let mut d = first_match();
    let of_settings = |d: &Desk| d.menu.world.presets[d.menu.world.preset].id.clone();
    assert_eq!((rules_said(&d), rules_noted(&d)), ("Rules: Wusel".into(), String::new()));
    // another look, in the settings
    d.show("options");
    tab(&mut d, "Settlers IV");
    d.say("opt:hd", What::Switch(false));
    tab(&mut d, "Screen");
    d.say("opt:zoom", What::Slide(3.0));
    d.show("free");
    assert_eq!((rules_said(&d), of_settings(&d)), ("Rules: Wusel".into(), "changed-recommended".into()));
    // nor does the peace at the beginning
    d.say("opt:peace_time", What::Choose(1));
    assert_eq!(rules_said(&d), "Rules: Wusel");

    // two changes, and a page that says which
    d.say("opt:settlers", What::Slide(12000.0));
    d.say("opt:goal", What::Choose(3));
    assert_eq!((rules_said(&d), rules_noted(&d)), ("Rules: Own rules".into(), "Based on Wusel: 2 changes".into()));
    d.say("rules-preset", What::Press);
    assert_eq!((d.menu.page(), rows(&d)), ("preset", ["Original", "Wusel", "Own rules"].map(String::from).to_vec()));
    for line in ["Most settlers: 8000 → *12000*", "Goal of the match: Defeat all opponents → *Most goods in stock*"] {
        assert!(story(&d).contains(line), "{line} in {}", story(&d));
    }
    d.wait(0.3);
    d.push(1, B::South);
    assert_eq!((d.menu.page(), rules_said(&d).as_str()), ("free", "Rules: Own rules"), "the chosen one stays as it is");

    // to look at others with the arrows loses nothing
    let own = setup(&d).clone();
    d.say("rules-preset", What::Choose(0));
    assert_eq!((rules_said(&d), rules_noted(&d)), ("Rules: Original".into(), String::new()));
    let value = |d: &Desk, key: &str| setup(d).options.iter().find(|o| o.0 == key).unwrap().1;
    assert_eq!((value(&d, "carriers"), value(&d, "settlers"), value(&d, "goal"), value(&d, "peace_time")), (1, 4000, 0, 1));
    assert_eq!(of_settings(&d), "changed-recommended", "nothing of the player's own is touched");
    d.say("rules-preset", What::Choose(2));
    assert_eq!(setup(&d), &own);

    // and back: one press there, everything as it was
    d.say("rules-preset", What::Press);
    d.click("rules-back");
    assert_eq!((d.menu.page(), rules_said(&d).as_str()), ("free", "Rules: Wusel"));
    assert_eq!((value(&d, "settlers"), value(&d, "goal"), value(&d, "peace_time"), value(&d, "same_tribes")), (8000, 0, 0, 0));
    assert_eq!(of_settings(&d), "changed-recommended");

    // a rule that is changed in the settings is one for matches as well
    d.say("rules-preset", What::Press);
    d.say("all-presets", What::Press);
    d.say("search", What::Text("vanilla".into()));
    d.say("preset:vanilla", What::Press);
    // (one that is not among the few is there while it counts)
    d.say("rules-preset", What::Press);
    assert_eq!(rows(&d)[..3], ["Vanilla", "Original", "Wusel"]);
    d.show("options");
    d.say("opt:carriers", What::Switch(false));
    d.show("free");
    assert_eq!(rules_said(&d), "Rules: Vanilla", "that was chosen for this match");
    d.show("numbers");
    d.say("preset", What::Press);
    d.click("preset:recommended");
    d.show("free");
    assert_eq!(rules_said(&d), "Rules: Wusel", "a preset for everything is one for matches, too");
}

/// The balance that others made is one press away in a match, too; older ones and those of others are where all
/// versions are.
#[test]
fn a_match_with_the_balance_of_others() {
    use wusel_options::balances::{self, KEY};
    let mut d = first_match();
    d.menu.world.presets.extend(sample::many().presets.into_iter().filter(|p| balances::of(&p.id).is_some()));
    let name = |id: &str| format!("Wusel (Preseason) {}", balances::of(id).unwrap().0.version);
    let number = |d: &Desk| setup(d).changes.iter().find_map(|c| c.1.0.get(KEY).copied());
    d.say("rules-preset", What::Press);
    assert_eq!(rows(&d), ["Original".into(), "Wusel".into(), name("ubo")]);
    d.click("preset:ubo");
    assert_eq!((d.menu.page(), rules_said(&d), rules_noted(&d)), ("free", format!("Rules: {}", name("ubo")), String::new()));
    assert_eq!(number(&d), Some(balances::of("ubo").unwrap().0.number));
    assert_eq!(d.menu.world.preset, 2, "nothing of the player's own is touched");
    d.say("rules-preset", What::Press);
    // one of the many, and then it is at hand as well
    let other = balances::versions().find(|p| p.id.starts_with("community")).unwrap();
    let b = balances::of(&other.id).unwrap().0;
    d.click("all-presets");
    d.say("which", What::Choose(0));
    d.say("search", What::Text(b.date.clone()));
    d.click(&format!("preset:{}", other.id));
    assert_eq!((d.menu.page(), number(&d)), ("free", Some(b.number)));
    assert!(rules_said(&d).starts_with("Rules: Community patch"), "{}", rules_said(&d));
    d.say("rules-preset", What::Press);
    assert_eq!((rows(&d).len(), rows(&d).iter().filter(|n| n.starts_with("Community patch")).count()), (4, 1));
    d.click("preset:recommended");
    assert_eq!((rules_said(&d).as_str(), number(&d)), ("Rules: Wusel", None));
}

/// In our menus for the games the balance is a line of its own: the newest on top, the original at the bottom.
#[test]
fn the_balances_stand_in_their_order() {
    use wusel_options::balances::{self, KEY};
    let mut d = first_match();
    d.menu.world.presets.extend(sample::many().presets.into_iter().filter(|p| balances::of(&p.id).is_some()));
    d.menu.world.only = Some(GameId::S4);
    let line = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("rules") else { panic!("no rules") };
        let e = all.iter().find(|e| *d.menu.name_of(e.id) == *"rules-balance").expect("a balance");
        let wusel_ui::page::Value::Choice { names, at } = &e.value else { panic!("no choice") };
        (names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), *at, e.help.to_string())
    };
    let number = |d: &Desk| setup(d).changes.iter().find_map(|c| c.1.0.get(KEY).copied());
    let ubo = balances::of("ubo").unwrap().0;
    let names = [format!("Wusel (Preseason) {}", ubo.version), "Original (History Edition, with multiplayer bows)".into()];
    let (all, at, help) = line(&d);
    assert_eq!((&all[..], at, number(&d)), (&names[..], 1, None));
    assert!(!help.contains("formerly"), "{help}");
    d.say("rules-balance", What::Choose(0));
    let (all, at, help) = line(&d);
    assert_eq!((&all[..], at, number(&d)), (&names[..], 0, Some(ubo.number)));
    assert!(help.contains("formerly UBO"), "{help}");
    d.say("rules-balance", What::Choose(1));
    assert_eq!((line(&d).1, number(&d)), (1, None));
    // Original has no other balance
    d.say("rules-preset", What::Choose(0));
    assert_eq!(line(&d).0, names[1..]);
}

/// How a match is won: a list in which each goal says what it means, and that stays below the chosen one.
#[test]
fn a_goal_says_what_it_means() {
    let mut d = first_match();
    let goal = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("rules") else { panic!("no rules") };
        let e = all.iter().find(|e| *d.menu.name_of(e.id) == *"opt:goal").expect("a goal");
        assert!(e.note.is_empty(), "no line grows");
        (e.value.chosen().unwrap().to_string(), e.help.to_string())
    };
    assert_eq!(goal(&d).0, "Defeat all opponents");
    assert!(goal(&d).1.starts_with("The last team left wins. "), "{}", goal(&d).1);
    d.say("opt:goal", What::Press);
    d.wait(0.3);
    assert!(d.ui.is_open(id("choose").at(0)));
    for text in ["More land than all others", "Whoever has the most after 2 hours wins"] {
        assert!(d.reads(text), "{text} in {:?}", d.texts());
    }
    d.click("choice:3");
    d.wait(0.3);
    assert!(!d.ui.is_open(id("choose").at(0)));
    let says = |time: &str| format!("Every good in stock counts, and more the more work is in it. Whoever has the most points after {time} wins.");
    assert_eq!(goal(&d).0, "Most goods in stock");
    assert!(goal(&d).1.starts_with(&says("2 hours")), "{}", goal(&d).1);
    d.say("opt:goal_time", What::Choose(2));
    assert!(goal(&d).1.starts_with(&says("1 hour")), "{}", goal(&d).1);
    assert!(d.menu.shown().note.contains("Goal of the match: Most goods in stock, 1 hour"), "{}", d.menu.shown().note);
    // arrows go through them as well, and guests only read
    d.say("opt:goal", What::Choose(1));
    assert_eq!(goal(&d).0, "More land than all others");
    let mut g = guest_of(&d, "de");
    assert_eq!(goal(&g).0, "Mehr Land als alle anderen");
    g.say("opt:goal", What::Press);
    g.wait(0.3);
    assert!(!g.ui.is_open(id("choose").at(0)) && goal(&g).0 == "Mehr Land als alle anderen");
}

/// Whoever plays alone sees how strong the others are, the rules, the goods and the goal. All else is one press
/// away, and nothing that is not as usual stays unsaid.
#[test]
fn a_match_at_one_glance() {
    let lines = |d: &Desk, slot: &str| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part(slot) else { panic!("no {slot}") };
        assert!(all.iter().all(|e| slot != "rules" || e.note.is_empty()), "no line is higher than the others");
        all.iter().map(|e| d.menu.name_of(e.id).to_string()).collect::<Vec<_>>()
    };
    let first = ["rules-preset", "goods", "opt:goal", "opt:peace_time", "more-rules"];
    let mut d = first_match();
    // (as many as there are in truth: only then there is something to search)
    let like = d.menu.world.options.iter().find(|o| o.key == "settlers").cloned().unwrap();
    d.menu.world.options.extend((0..20).map(|n| Opt { key: format!("rule-{n}"), ..like.clone() }));
    d.menu.world.people.truncate(1);
    d.show("free");
    assert!(d.menu.shown().part("level").is_some() && d.menu.shown().part("open").is_none());
    assert_eq!((lines(&d, "rules"), changed_behind(&d)), (first.map(String::from).to_vec(), String::new()));
    // (this look is so large that the list may move to whoever is at it)
    d.ui.focus(0, "more-rules", 0);
    d.wait(0.4);
    let button = d.at("more-rules").expect("the way to all others");
    // everything else is there, once, and not what is beside the players
    d.click("more-rules");
    assert_eq!(d.menu.page(), "match-rules");
    let all = lines(&d, "main");
    for name in ["open", "opt:start_kind", "repeat", "opt:settlers", "plans", "generator"] {
        assert_eq!(all.iter().filter(|n| *n == name).count(), 1, "{name} in {all:?}");
    }
    assert!(first.iter().all(|n| !all.contains(&n.to_string())), "{all:?}");
    // (in Settlers IV everybody chooses their own tribe, and nobody a place on the land)
    for name in ["opt:same_tribes", "opt:start_choose", "opt:start_time", "opt:start_apart", "opt:start_secret"] {
        assert!(!all.contains(&name.to_string()), "{name} in {all:?}");
    }
    // a word finds each of them, also what is beside the players
    d.say("find-rule", What::Text("goal of the match".into()));
    assert!(lines(&d, "main").contains(&"opt:goal".into()), "{:?}", lines(&d, "main"));
    d.say("find-rule", What::Text("most settlers".into()));
    assert_eq!(lines(&d, "main").iter().filter(|n| n.starts_with("opt:")).collect::<Vec<_>>(), ["opt:settlers"]);
    d.say("opt:settlers", What::Slide(12000.0));
    d.key(Key::Escape);
    d.wait(0.5);
    // the list stays as it was, and the button says how much is different
    assert_eq!((d.menu.page(), lines(&d, "rules")), ("free", first.map(String::from).to_vec()));
    assert_eq!((changed_behind(&d).as_str(), d.at("more-rules").map(|at| at.1.round())), ("1 changed", Some(button.1.round())));
    // peace is said beside the players, and so not once more; whose tribes chance gives only if that is changed
    d.say("opt:peace_time", What::Choose(1));
    assert_eq!((lines(&d, "rules"), changed_behind(&d).as_str()), (first.map(String::from).to_vec(), "1 changed"));
    // (how people begin has a page of its own)
    d.say("opt:start_kind", What::Choose(1));
    assert_eq!(changed_behind(&d), "2 changed");
    // whoever is not alone sees who may come
    d.say("open", What::Choose(1));
    assert!(d.menu.world.together() && d.menu.shown().part("open").is_some());
    d.click("more-rules");
    assert!(!lines(&d, "main").contains(&"open".into()));
}

/// A wall and the wait for war machines stand right below the peace time, and only while there is one. Whoever searches
/// finds them without one, too.
#[test]
fn what_a_peace_brings_with_it() {
    let lines = |d: &Desk, slot: &str| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part(slot) else { panic!("no {slot}") };
        all.iter().map(|e| d.menu.name_of(e.id).to_string()).filter(|n| n.starts_with("opt:peace")).collect::<Vec<_>>()
    };
    let mut d = first_match();
    let like = d.menu.world.options.iter().find(|o| o.key == "peace_time").cloned().unwrap();
    d.menu.world.options.extend(["peace_wall", "peace_machines"].map(|key| Opt { key: key.into(), ..like.clone() }));
    // (as many as there are in truth: only then there is something to search)
    d.menu.world.options.extend((0..20).map(|n| Opt { key: format!("rule-{n}"), ..like.clone() }));
    d.show("free");
    assert_eq!(lines(&d, "rules"), ["opt:peace_time"]);
    d.say("opt:peace_time", What::Choose(1));
    assert_eq!(lines(&d, "rules"), ["opt:peace_time", "opt:peace_wall", "opt:peace_machines"]);
    d.say("opt:peace_wall", What::Choose(2));
    assert_eq!(value(&d, "peace_wall"), 2);
    d.say("opt:peace_time", What::Choose(0));
    assert_eq!((lines(&d, "rules"), value(&d, "peace_wall")), (vec!["opt:peace_time".to_string()], 2));
    d.say("more-rules", What::Press);
    assert!(lines(&d, "main").is_empty(), "{:?}", lines(&d, "main"));
    d.say("find-rule", What::Text("peace".into()));
    assert_eq!(lines(&d, "main").len(), 3, "{:?}", lines(&d, "main"));
}

/// The card of the match shows where the wall will stand, and as soon as that picture is made the page says how much
/// land each side has and who has a bad place.
#[test]
fn what_the_wall_does_to_the_map() {
    let card = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Items(all)) = page.part("map") else { panic!("no map") };
        let pic = all.items[0].pic.expect("the card has a picture");
        (pic, d.menu.picture(pic).expect("a picture of ours"))
    };
    let note = |d: &Desk| d.menu.shown().note.to_string();
    let mut d = first_match();
    let like = d.menu.world.options.iter().find(|o| o.key == "peace_time").cloned().unwrap();
    d.menu.world.options.push(Opt { key: "peace_wall".into(), ..like });
    d.menu.world.setup.as_mut().unwrap().places.iter_mut().enumerate().for_each(|(i, p)| p.team = (i % 2) as u8 + 1);
    d.show("free");
    d.say("opt:peace_time", What::Choose(1));
    assert!(matches!(card(&d).1, Picture::MapLarge(_)), "{:?}", card(&d));
    d.say("opt:peace_wall", What::Choose(1));
    let (pic, Picture::Walled(_, sides)) = card(&d) else { panic!("no wall: {:?}", card(&d)) };
    let sides: Vec<u8> = sides.iter().flatten().map(|s| s.0).collect();
    assert!(sides.contains(&1) && sides.contains(&2) && sides.iter().all(|s| *s < 3), "{sides:?}");
    assert!(!note(&d).contains("Land in peace"), "{}", note(&d));
    let part = |side, share, split| wusel_catalog::Part { side, share, split, small: false, no_stone: false };
    d.menu.world.walls.insert(pic, vec![part(1, 48, true), part(2, 52, false)]);
    d.show("free");
    assert!(note(&d).contains("Team 1 is split by the peace wall. Land in peace: Team 1 48 %, Team 2 52 %"), "{}", note(&d));
    // (another picture as soon as somebody changes the side)
    d.menu.world.setup.as_mut().unwrap().places.iter_mut().for_each(|p| p.team = 3 - p.team);
    d.show("free");
    assert!(card(&d).0 != pic && !note(&d).contains("Land in peace"), "{}", note(&d));
    // without an end of the peace only an own area has a wall
    d.say("opt:peace_wall", What::Choose(2));
    let (_, Picture::Walled(_, own)) = card(&d) else { panic!("no wall: {:?}", card(&d)) };
    assert!(own.iter().flatten().map(|s| s.0).eq(1..=own.len() as u8), "{own:?}");
    d.say("opt:peace_time", What::Choose(0));
    assert!(matches!(card(&d).1, Picture::MapLarge(_)), "{:?}", card(&d));
}

/// On a phone all of that is seen at once as well: equal buttons, two beside each other, each with its list.
#[test]
fn a_match_at_one_glance_on_a_phone() {
    let phone = Screen::new(2340.0, 1080.0).touched(16.0);
    let mut w = first_match().menu.world;
    w.people.truncate(1);
    let mut d = Desk::new("paper", "de", phone, w);
    d.show("free");
    let names = ["computers", "rules-preset", "goods", "opt:goal", "opt:peace_time", "more-rules"];
    let there = names.map(|n| d.ui.rect(id(n)).unwrap_or_else(|| panic!("{n} cannot be seen")));
    let start = d.ui.rect(id("begin")).expect("the start");
    assert!(there.iter().all(|r| r.y + r.h <= start.y && (r.h - there[0].h).abs() < 1.0), "{there:?}, {start:?}");
    assert_eq!((there[0].y, there[2].y, there[4].y), (there[1].y, there[3].y, there[5].y));
    let now = GOODS.iter().position(|g| *g == setup(&d).goods).unwrap();
    let other = (now + 1) % GOODS.len();
    let at = d.at("goods").unwrap();
    d.tap_at(at, 0.0);
    d.wait(0.5);
    let sheet = id("choose").at(0);
    assert!(d.ui.is_open(sheet));
    d.say_on(sheet, &format!("choice:{other}"), What::Press);
    d.wait(0.5);
    assert_eq!((d.ui.is_open(sheet), setup(&d).goods), (false, GOODS[other]));
    // the others open theirs, too
    for name in ["computers", "opt:goal"] {
        d.say(name, What::Press);
        assert!(d.ui.is_open(sheet), "{name}");
        d.say_on(sheet, "choice:1", What::Press);
        d.wait(0.5);
    }
    assert!(d.reads("Mehr Land als alle anderen"), "{:?}", d.texts());
}

/// The start counts whenever it is pressed: a map that is still being read is waited for, and nobody presses twice.
#[test]
fn the_start_does_not_wait_for_the_map() {
    // (nobody answers what the menu asks for until the test says so)
    let press = |d: &mut Desk, name: &str, what: What| {
        let page = id(d.menu.page());
        d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page, id: name.into(), index: 0, what });
    };
    let button = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Items(l)) = page.part("act") else { panic!("no button") };
        let i = l.items.iter().find(|i| i.id == id("begin")).expect("the start");
        (i.name.to_string(), i.note.to_string(), i.locked)
    };
    let started = |d: &Desk| d.asked(|o| matches!(o, Out::Start(_)));
    let mut d = first_match();
    let paths = d.menu.world.maps.iter().filter(|m| m.game == GameId::S4 && m.players >= 4 && m.needs.is_none() && !m.coop).filter_map(|m| m.path()).map(|p| p.display().to_string()).collect::<Vec<_>>();
    // (another one than the last time, as pressing the chosen one takes it)
    let chosen = |d: &mut Desk, n: usize| {
        let path = &paths[n];
        d.show("maps");
        d.say(&format!("map:{path}"), What::Press);
        press(d, "take", What::Press);
        assert_eq!((d.menu.page(), button(d)), ("free", ("Start".into(), String::new(), false)));
        press(d, "begin", What::Press);
        assert_eq!((d.menu.page(), d.menu.starts_soon()), ("loading", true));
        assert!(!d.menu.world.loading.title.is_empty() && started(d) == 0);
    };
    // whoever has changed their mind is back at once, and the map comes all the same
    chosen(&mut d, 1);
    press(&mut d, "", What::Back);
    assert_eq!((d.menu.page(), d.menu.starts_soon()), ("free", false));
    d.wait(0.5);
    assert_eq!((d.menu.page(), started(&d), button(&d).2), ("free", 0, false));
    // one that cannot be read leads back as well, and the page says why
    chosen(&mut d, 0);
    d.menu.take();
    d.menu.map_opened(&mut d.ui, Err("It is broken.".into()));
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.menu.starts_soon(), started(&d)), ("free", false, 0));
    assert!(d.reads("It is broken."), "{:?}", d.texts());
    // and otherwise the match begins by itself, once
    chosen(&mut d, 1);
    d.wait(0.5);
    assert_eq!((started(&d), d.menu.starts_soon()), (1, false));
}

/// The first start names a preset in the language of that day.
#[test]
fn the_preset_of_the_first_start_speaks_every_language() {
    let all = [("en", words::ENGLISH), ("de", words::GERMAN)].into_iter().chain(words::OTHERS);
    for (language, file) in all {
        let name = words::find(file, "page-manner-old", &[]).unwrap();
        assert_eq!(wusel_options::originals(&name), Some(""), "add the {language} one to ORIGINALS, and keep the old one: {name}");
    }
    let mut w = sample::full();
    for (n, name) in ["The original ones", "Celles d’origine 2", "The original ones, but slower"].into_iter().enumerate() {
        let values = [("settlers".to_string(), 7000)].into_iter().collect();
        w.presets.push(Preset { id: format!("own-first-{n}"), name: name.into(), values, ..Preset::default() });
    }
    w.preset = w.presets.len() - 3;
    let mut d = Desk::new("paper", "de", HD, w);
    d.show("free");
    assert_eq!(rules_said(&d), "Regeln: Die originalen");
    d.show("presets");
    for name in ["Die originalen", "Die originalen 2", "The original ones, but slower"] {
        let page = d.menu.shown();
        let there = page.parts.iter().any(|p| matches!(&p.body, Body::Items(l) if l.items.iter().any(|i| i.name.trim() == name)));
        assert!(there, "{name}");
    }
}

#[test]
fn a_preset_as_text() {
    let mut d = desk(sample::full());
    d.show("presets");
    d.click("preset:own-1");
    d.click("share");
    let text = d.client.clipboard.clone();
    assert!(text.starts_with("WuselPreset4-"), "{text}");

    // somebody else, with an older version that does not know everything
    let mut w = sample::full();
    w.presets.truncate(3);
    w.preset = 2;
    w.options.retain(|o| o.key != "hints");
    if let Some(o) = w.options.iter_mut().find(|o| o.key == "zoom") {
        o.kind = OptKind::Amount { from: 1, to: 5, step: 1, unit: "x".into() };
    }
    let mut d = desk(w);
    d.client.clipboard = format!("Look at this!\n> {text}\nGood night");
    d.show("presets");
    d.click("paste");
    d.wait(0.3);
    assert!(d.ui.is_open("message") && d.menu.world.presets.len() == 3, "it asks first");
    for t in ["Friday evening", "Made with version 0.3.0", "does not know: hints", "possible here: zoom"] {
        assert!(d.reads(t), "{t} in {:?}", d.ui.texts().iter().map(|t| t.text.to_string()).collect::<Vec<_>>());
    }
    d.click("answer:1");
    let p = d.menu.world.presets.last().unwrap().clone();
    assert_eq!((p.name.as_str(), p.values["zoom"], p.base), ("Friday evening", 5, 1));
    assert_eq!(p.numbers["s4"].0.len(), 2);
    assert_eq!(p.unknown["values"]["hints"], serde_json::json!(false));
    // and what was not known or not possible here goes on to the next
    d.click("share");
    assert_eq!(d.client.clipboard, text);
    let shared = wusel_share::find(&d.client.clipboard).unwrap();
    assert_eq!(shared.data["values"]["hints"], serde_json::json!(false));

    // nothing, half of it
    for (clipboard, says) in [("hello", "nothing for this game"), (&text[..text.len() / 2], "end of the text is missing")] {
        d.client.clipboard = clipboard.into();
        d.click("paste");
        d.wait(0.3);
        assert!(d.reads(says), "{says}");
        d.click("answer:0");
    }
}

/// Changing something in a built-in preset makes a copy of one's own.
#[test]
fn an_option_belongs_to_a_preset() {
    let mut w = sample::full();
    (w.preset, w.presets) = (1, w.presets[..3].to_vec());
    let mut d = desk(w);
    d.show("options");
    tab(&mut d, "Settlers IV");
    d.click("opt:hd");
    assert_eq!((d.menu.world.presets.len(), d.menu.world.preset), (4, 3));
    assert_eq!((d.menu.world.presets[3].values["hd"], d.menu.world.presets[3].id.as_str()), (0, "changed-vanilla-plus"));
    // it is saved with the change before it is used: what is not there yet cannot be used
    let done = &d.client.done;
    let id = &d.menu.world.presets[3].id;
    let saved = done.iter().position(|o| matches!(o, Out::SavePreset(p) if p.id == *id && p.values["hd"] == 0));
    let used = done.iter().position(|o| matches!(o, Out::UsePreset(p) if p == id));
    assert!(saved.is_some() && saved < used, "saved: {saved:?}, used: {used:?}");
    // one setting of the machine has nothing to do with it
    d.menu.world.preset = 0;
    d.say("search", What::Text("music".into()));
    d.say("opt:music", What::Slide(20.0));
    assert_eq!(d.asked(|o| matches!(o, Out::Set { key, value: 20 } if key == "music")), 1);
    assert_eq!(d.menu.world.presets.len(), 4);
    d.say("search", What::Text(String::new()));
    // another change of the same built-in one takes the place of the first, which can be brought back
    d.menu.world.preset = 1;
    tab(&mut d, "Keys and mouse");
    d.say("opt:repeat", What::Switch(false));
    let w = &d.menu.world;
    assert_eq!((w.presets.len(), w.preset, w.deleted.len()), (4, 3, 1));
    assert!(w.presets[3].values.contains_key("repeat") && !w.presets[3].values.contains_key("hd"));
    assert!(w.deleted[0].values.contains_key("hd") && w.deleted[0].id.starts_with("changed-vanilla-plus-"));
    // brought back it is the changed version again: there is never a second one
    d.show("presets");
    let tabs = match d.menu.shown().part("tabs") {
        Some(Body::Pick(k)) => k.names.len(),
        _ => 0,
    };
    // (the last one: what was deleted)
    d.say("which", What::Choose(tabs - 1));
    assert_eq!(rows(&d), ["Original, changed"]);
    d.say("restore", What::Press);
    let w = &d.menu.world;
    assert_eq!((w.presets.len(), w.deleted.len(), w.presets[3].id.as_str()), (4, 1, "changed-vanilla-plus"));
    assert!(w.presets[3].values.contains_key("hd") && w.deleted[0].values.contains_key("repeat"));
    d.show("options");
    // with a name it is a preset like any other, and the next change makes a new copy
    d.show("presets");
    other(&mut d, RENAME);
    type_name(&mut d, "Quick ones");
    d.menu.world.preset = 1;
    d.show("options");
    tab(&mut d, "Settlers IV");
    d.say("opt:hd", What::Switch(false));
    let w = &d.menu.world;
    let ids: Vec<(&str, &str)> = w.presets[3..].iter().map(|p| (p.name.as_str(), if p.id.starts_with("own-") { "own" } else { p.id.as_str() })).collect();
    assert_eq!(ids, [("Quick ones", "own"), ("Original, changed", "changed-vanilla-plus")]);
    // whoever takes the change back has the built-in one again
    let gone = w.deleted.len();
    d.say("opt:hd", What::Switch(true));
    let w = &d.menu.world;
    assert_eq!((w.presets.len(), w.preset, w.deleted.len()), (4, 1, gone));
    // and there is one way back for all changes at once, which can be undone
    d.say("opt:hd", What::Switch(false));
    tab(&mut d, "Keys and mouse");
    d.say("opt:repeat", What::Switch(false));
    assert_eq!(d.menu.world.presets[d.menu.world.preset].values.len(), 2);
    tab(&mut d, "General");
    assert!(d.reads("Changed: 2"));
    d.say("changes", What::Press);
    d.say("reset", What::Press);
    let w = &d.menu.world;
    assert!(!d.ui.is_open("message"));
    assert_eq!((w.presets.len(), w.preset, w.deleted.len()), (4, 1, gone + 1));
    d.show("presets");
    d.say("undo", What::Press);
    let w = &d.menu.world;
    assert_eq!((w.presets.len(), w.presets[w.preset].values.len(), w.deleted.len()), (5, 2, gone));
}

/// A built-in preset may want something that is not on this machine: its copy keeps that, and is no
/// change by itself.
#[test]
fn what_is_not_here_is_no_change() {
    let mut w = sample::full();
    (w.preset, w.presets) = (1, w.presets[..3].to_vec());
    let elsewhere = serde_json::json!({ "pointer": "hd" });
    w.presets[1].unknown.insert("values".into(), elsewhere.clone());
    let mut d = desk(w);
    d.show("options");
    tab(&mut d, "Settlers IV");
    d.say("opt:hd", What::Switch(false));
    let w = &d.menu.world;
    assert_eq!((w.presets.len(), w.preset, &w.presets[3].unknown["values"]), (4, 3, &elsewhere));
    d.say("opt:hd", What::Switch(true));
    let w = &d.menu.world;
    assert_eq!((w.presets.len(), w.preset), (3, 1), "as the built-in one again");
}

/// A name into the question that is open.
fn type_name(d: &mut Desk, name: &str) {
    assert!(d.ui.is_open("message"), "it asks for a name");
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "message".into(), id: "text".into(), index: 0, what: What::Text(name.into()) });
    d.click("answer:1");
}

/// In the sheet over the page.
fn over(d: &mut Desk, name: &str, what: What) {
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "behind".into(), id: name.into(), index: 0, what });
    d.wait(0.2);
}

/// Something from the list behind "More…".
fn other(d: &mut Desk, n: usize) {
    d.click("other");
    d.click(&format!("choice:{n}"));
}
const RENAME: usize = 1;
const COMPARE: usize = 3;
const DELETE: usize = 4;
const SEVERAL: usize = 5;
/// With several of them marked.
const GROUP_ALL: usize = 1;
/// On the page with all numbers.
const SEVERAL_NUMBERS: usize = 0;
const RESET: usize = 1;
const RESET_ALL: usize = 2;

fn rows(d: &Desk) -> Vec<String> {
    let page = d.menu.shown();
    let Some(Body::Items(l)) = page.part("list") else { return Vec::new() };
    l.items.iter().map(|i| i.name.to_string()).collect()
}

/// Whoever chooses a preset elsewhere sees three at most: the classic one, the one that counts at first,
/// and what they changed themselves. Everything else is one step further.
#[test]
fn classic_modern_and_my_own() {
    let mut w = sample::full();
    (w.preset, w.presets) = (2, w.presets[..3].to_vec());
    let mut d = desk(w);
    let open = |d: &mut Desk| {
        d.show("numbers");
        d.say("preset", What::Press);
        assert_eq!(d.menu.page(), "preset");
        rows(d)
    };
    let slots = |d: &Desk| d.menu.shown().parts.iter().map(|p| p.slot).collect::<Vec<_>>();
    assert_eq!(open(&mut d), ["Original", "Wusel"]);
    assert_eq!(slots(&d), ["list", "story", "more", "help"], "no tabs and no search");
    // a row is chosen where the page was before, with a controller as well
    d.click("all-presets");
    assert_eq!((d.menu.page(), rows(&d)), ("preset", ["Original", "Wusel"].map(String::from).to_vec()));
    assert!(slots(&d).contains(&"search"));
    d.wait(0.3);
    assert_eq!(d.ui.focused(0).map(|f| (f.id, f.index)), Some(("preset-choice".into(), 1)));
    // exactly the original is there while it counts, and for whoever looks for it
    let versions = match d.menu.shown().part("tabs") {
        Some(Body::Pick(p)) => p.names.iter().position(|n| **n == *"All versions").expect("a tab for the versions"),
        _ => panic!("no tabs"),
    };
    d.say("which", What::Choose(versions));
    assert_eq!(rows(&d), ["Vanilla"]);
    d.say("which", What::Choose(0));
    d.say("search", What::Text("vanilla".into()));
    assert_eq!(rows(&d), ["Vanilla"]);
    d.click("preset:vanilla");
    assert_eq!((d.menu.page(), d.menu.world.preset), ("numbers", 0));
    assert_eq!(open(&mut d), ["Vanilla", "Original", "Wusel"]);
    d.click("preset:recommended");
    // what is changed appears by itself, and stays when another one counts
    d.show("options");
    tab(&mut d, "Settlers IV");
    d.say("opt:hd", What::Switch(false));
    assert_eq!(open(&mut d), ["Original", "Wusel", "My own"]);
    assert!(d.reads("Wusel with 1 change"));
    d.click("preset:vanilla-plus");
    assert_eq!(open(&mut d), ["Original", "Wusel", "My own"]);
    d.click("preset:changed-recommended");
    assert_eq!(d.menu.world.presets[d.menu.world.preset].values["hd"], 0);
    // before a match as well
    d.show("free");
    let page = d.menu.shown();
    let Some(Body::Options(rules)) = page.part("rules") else { panic!("no rules") };
    let rule = rules.iter().find(|e| *d.menu.name_of(e.id) == *"rules-preset").expect("a preset");
    let wusel_ui::page::Value::Choice { names, at } = &rule.value else { panic!("no choice") };
    assert_eq!((names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), *at), (["Original", "Wusel"].map(String::from).to_vec(), 1), "a look is no rule");
    // of all, it is found by both of its names
    d.show("numbers");
    d.say("preset", What::Press);
    d.click("all-presets");
    for words in ["my own", "wusel changed"] {
        d.say("search", What::Text(words.into()));
        assert_eq!(rows(&d), ["Wusel, changed"], "{words}");
    }
    // (and Original by the one it had before)
    d.say("search", What::Text("classic".into()));
    assert_eq!(rows(&d), ["Original"]);
}

/// Exactly the original, with its mistakes and limits, is a switch that the search finds: one for
/// everything and one for the campaigns, which otherwise are as in Original or Wusel.
#[test]
fn exactly_as_the_original() {
    let id = |d: &Desk| d.menu.world.presets[d.menu.world.preset].id.clone();
    let on = |d: &Desk, name: &str| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { panic!("no options") };
        all.iter().find(|e| e.id == name.into()).map(|e| matches!(e.value, Value::Switch(true)))
    };
    let mut d = desk(sample::full());
    let before = id(&d);
    d.show("options");
    assert_eq!(on(&d, "strict"), None, "not among the first ones");
    d.say("search", What::Text("exactly as the original".into()));
    assert_eq!((on(&d, "strict"), on(&d, "strict-campaigns")), (Some(false), Some(false)));
    d.say("strict", What::Switch(true));
    assert_eq!((id(&d).as_str(), on(&d, "strict")), ("vanilla", Some(true)));
    assert_eq!(d.asked(|o| matches!(o, Out::UsePreset(p) if p == "vanilla")), 1);
    // off: what was there before
    d.say("strict", What::Switch(false));
    assert_eq!((id(&d), on(&d, "strict")), (before, Some(false)));
    // nobody has ever chosen another one: Wusel
    d.menu.world.preset = 0;
    d.menu.world.presets.iter_mut().for_each(|p| p.mark.used = 0);
    d.show("options");
    d.say("strict", What::Switch(false));
    assert_eq!(id(&d), "recommended");
    // the campaigns have their own
    d.say("strict-campaigns", What::Switch(true));
    assert_eq!((d.menu.world.campaign_preset, id(&d).as_str()), (0, "recommended"));
    let campaigns = |d: &mut Desk| {
        d.show("campaigns");
        let page = d.menu.shown();
        let pick = page.parts.iter().find_map(|p| if let Body::Pick(p) = &p.body { Some(p).filter(|p| p.id == "preset".into()) } else { None }).expect("their preset");
        (pick.names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), pick.at)
    };
    assert_eq!(campaigns(&mut d), (["Original", "Wusel", "Vanilla"].map(String::from).to_vec(), 2));
    d.say("preset", What::Choose(0));
    assert_eq!((d.menu.world.campaign_preset, campaigns(&mut d)), (1, (["Original", "Wusel"].map(String::from).to_vec(), 0)));
    d.say("preset", What::Choose(1));
    assert_eq!((d.menu.world.campaign_preset, d.asked(|o| *o == Out::CampaignPreset(2))), (2, 1));
    // a search finds both
    d.show("options");
    d.say("search", What::Text("exactly as the original".into()));
    assert_eq!((on(&d, "strict"), on(&d, "strict-campaigns")), (Some(false), Some(false)));
}

/// The arrows know a few presets, the name next to them opens all.
#[test]
fn a_preset_of_thousands() {
    let mut w = sample::many();
    w.preset = 1;
    let mut d = desk(w);
    d.show("numbers");
    let page = d.menu.shown();
    let Some(Body::Pick(few)) = page.part("preset") else { panic!("no preset") };
    assert!((8..=24).contains(&few.names.len()), "{:?}", few.names);
    assert_eq!(few.names[..2].iter().map(|n| n.to_string()).collect::<Vec<_>>(), ["Original", "Wusel"]);
    let at = |d: &Desk| d.menu.world.presets[d.menu.world.preset].name.clone();
    d.say("preset", What::Choose(5));
    let starred = at(&d);
    assert_eq!(starred, few.names[5].to_string());
    // all of them, with what they are
    d.say("preset", What::Press);
    d.click("all-presets");
    assert_eq!(d.menu.page(), "preset");
    assert_eq!(rows(&d).len(), 2004);
    // by the letters of the name, of the author, and of what it changes
    d.say("search", What::Text("zebra 101".into()));
    assert_eq!(rows(&d), ["Zebra 101"]);
    d.say("search", What::Text("somebody wide".into()));
    let found = rows(&d);
    assert!(found.len() > 20 && found.iter().all(|n| n.starts_with("Wide land")), "{found:?}");
    d.say("search", What::Text("wide land zoom".into()));
    let found = rows(&d);
    assert!((20..180).contains(&found.len()) && found.iter().all(|n| n.starts_with("Wide land")), "{found:?}");
    d.say("search", What::Text("wide land 28".into()));
    assert!(rows(&d).len() < 4 && rows(&d)[0] == "Wide land 28", "{:?}", rows(&d));
    let id = d.menu.shown().parts.iter().find_map(|p| if let Body::Items(l) = &p.body { Some(d.menu.name_of(l.items[0].id).to_string()) } else { None }).unwrap();
    d.click(&id);
    assert_eq!((d.menu.page(), at(&d).as_str()), ("numbers", "Wide land 28"));
    assert_eq!(d.asked(|o| matches!(o, Out::UsePreset(p) if *p == id["preset:".len()..])), 1);
    // what was used last is at hand now
    let page = d.menu.shown();
    let Some(Body::Pick(few)) = page.part("preset") else { panic!("no preset") };
    assert!(few.names.iter().any(|n| **n == *starred) && *few.names[few.at] == *"Wide land 28");
    d.show("numbers");
    d.say("preset", What::Press);
    d.click("all-presets");
    d.say("which", What::Choose(1));
    assert_eq!(rows(&d)[..2], ["Original", "Wusel"]);
    // (and the balance of others)
    assert_eq!(rows(&d).len(), 3);
    d.click("preset:recommended");
    assert_eq!((d.menu.page(), d.menu.world.preset), ("numbers", 2));
    // a group
    d.say("preset", What::Press);
    d.click("all-presets");
    d.say("which", What::Choose(0));
    d.say("filter:group", What::Press);
    d.click("choice:2");
    assert!((60..=100).contains(&rows(&d).len()), "{}", rows(&d).len());
    // order and filters lie over the page, and stay until somebody has seen enough
    d.show("presets");
    d.click("filters");
    over(&mut d, "filter:base", What::Choose(1));
    over(&mut d, "filter:order", What::Choose(2));
    assert!(d.ui.is_open("behind"));
    let (page, w) = (d.menu.shown(), &d.menu.world);
    let Some(Body::Items(l)) = page.part("list") else { panic!("no list") };
    let of = |i: &wusel_ui::page::Item| w.presets.iter().find(|p| format!("preset:{}", p.id) == *d.menu.name_of(i.id)).unwrap();
    assert!(l.items.len() > 600 && l.items.iter().all(|i| of(i).base == 0));
    assert!(l.items.windows(2).all(|i| of(&i[0]).mark.added >= of(&i[1]).mark.added), "the newest first");
    d.click("unfilter");
    assert_eq!(rows(&d).len(), 2004);
    // a group is found there as well, and what can be done with it
    over(&mut d, "filter:group", What::Press);
    d.click("choice:2");
    assert!((60..=100).contains(&rows(&d).len()) && d.ui.is_open("behind"));
    assert!(d.at("group-share").is_some());
    over(&mut d, "", What::Back);
    assert!(!d.ui.is_open("behind") && d.menu.page() == "presets");
    assert!(d.reads("Testing"), "the page says which one it is");
}

/// With a controller alone: to the letter one looks for, a star, and take it.
#[test]
fn a_preset_with_a_controller() {
    let mut d = desk(sample::many());
    d.plug_pad(1);
    d.show("preset");
    d.menu.world.preset = 0;
    d.menu.refresh(&mut d.ui);
    d.ui.focus(0, "preset-choice", 0);
    d.wait(0.3);
    // the triggers go from letter to letter, and held down the list goes faster and faster
    for _ in 0..9 {
        d.push(1, B::RightTrigger);
        d.wait(0.2);
    }
    d.hold(1, B::Down, 3.0);
    let at = d.ui.focused(0).map_or(0, |f| f.index);
    let name = rows(&d)[at].clone();
    assert!(at > 1000, "only at row {at}, {name}");
    d.push(1, B::South);
    d.wait(0.3);
    let w = &d.menu.world;
    assert_eq!((d.menu.page(), w.presets[w.preset].name.as_str()), ("start", name.as_str()));
}

#[test]
fn many_presets_at_once() {
    let mut d = desk(sample::many());
    d.show("presets");
    let count = |d: &Desk| d.menu.world.presets.len();
    let before = count(&d);
    d.say("search", What::Text("long winter".into()));
    let found = rows(&d).len();
    assert!(found > 100);
    other(&mut d, SEVERAL);
    d.click("all");
    assert!(d.reads(&found.to_string()));
    other(&mut d, GROUP_ALL);
    // (below the four groups there are)
    d.click("choice:4");
    type_name(&mut d, "Snow");
    let snow = |d: &Desk| d.menu.world.presets.iter().filter(|p| p.mark.groups.iter().any(|g| g == "Snow")).count();
    assert_eq!(snow(&d), found);
    // away with them, without a question, and back
    d.click("delete");
    assert_eq!((count(&d), d.menu.world.deleted.len()), (before - found, found));
    assert_eq!(d.asked(|o| matches!(o, Out::DeletePreset { kept: Some(_), .. })), found);
    d.click("undo");
    assert_eq!((count(&d), snow(&d), d.menu.world.deleted.len()), (before, found, 0));
    assert_eq!(d.asked(|o| matches!(o, Out::RestorePreset { .. })), found);
    // a whole group as one text
    d.show("presets");
    d.say("search", What::Text(String::new()));
    d.click("filters");
    over(&mut d, "filter:group", What::Press);
    // (all, friends, snow, …)
    d.click("choice:2");
    assert_eq!(rows(&d).len(), found);
    d.click("group-share");
    let text = d.client.clipboard.clone();
    assert_eq!(text.matches("WuselPreset4-").count(), found);
    // whoever has them all is told so
    d.say("paste", What::Press);
    d.wait(0.3);
    assert!(d.ui.is_open("message"));
    d.click("answer:0");
    assert_eq!(count(&d), before);
    // somebody else gets them as a group; what is there twice comes once
    let mut e = desk(sample::full());
    e.client.clipboard = format!("Hello!\n{text}\nHave fun with them\n{text}");
    e.show("presets");
    e.say("paste", What::Press);
    e.wait(0.3);
    assert!(e.ui.is_open("message") && count(&e) == 4, "it asks first");
    e.click("answer:1");
    let new = count(&e) - 4;
    assert!(new > found / 2 && new <= found, "{new} of {found}");
    assert_eq!(snow(&e), new);
    assert!(e.menu.world.presets[4..].iter().all(|p| p.mark.received && !p.name.is_empty()));
    assert_eq!(rows(&e).len(), new);
    // another name for the group, and no group
    d.say("group-rename", What::Press);
    type_name(&mut d, "Ice");
    assert_eq!((snow(&d), rows(&d).len()), (0, found));
    d.say("group-end", What::Press);
    assert!(d.menu.world.presets.iter().all(|p| !p.mark.groups.iter().any(|g| g == "Ice")) && count(&d) == before);
}

#[test]
fn a_star_and_what_is_different() {
    let mut d = desk(sample::full());
    d.show("presets");
    d.click("preset:own-1");
    d.click("star");
    assert!(d.menu.world.presets[3].mark.star);
    let story = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Story { text, .. }) = page.part("story") else { panic!("no story") };
        text.to_string()
    };
    // from what it was made from, in words
    let text = story(&d);
    assert!(text.contains("4x") && text.contains("*6x*") && text.contains("Original"), "{text}");
    // from another one
    other(&mut d, COMPARE);
    assert_eq!(d.menu.page(), "preset");
    d.say("all-presets", What::Press);
    d.say("search", What::Text("vanilla".into()));
    d.say("preset:vanilla", What::Press);
    assert_eq!(d.menu.page(), "presets");
    let text = story(&d);
    assert!(text.contains("1x") && text.contains("*6x*"), "{text}");
    assert_eq!(d.menu.world.preset, 3, "comparing uses nothing");
    d.click("compare-end");
    assert!(!story(&d).contains("1x"));
    // deleting the one in use goes back to what it was made from
    other(&mut d, DELETE);
    assert_eq!((d.menu.world.preset, d.menu.world.presets.len()), (1, 3));
    // it is still in the group of the deleted ones
    let page = d.menu.shown();
    let Some(Body::Pick(tabs)) = page.part("tabs") else { panic!("no tabs") };
    d.say("which", What::Choose(tabs.names.len() - 1));
    assert_eq!(rows(&d), ["Friday evening"]);
    d.click("restore");
    assert!(d.menu.world.presets[3].id == "own-1" && d.menu.world.presets[3].mark.star);
}

fn entries(d: &Desk) -> Vec<String> {
    let page = d.menu.shown();
    let Some(Body::Options(all)) = page.part("main") else { return Vec::new() };
    all.iter().map(|e| d.menu.name_of(e.id).to_string()).collect()
}

/// Chooses a tab of the options.
fn tab(d: &mut Desk, name: &str) {
    let at = if let Some(Body::Pick(k)) = d.menu.shown().part("tabs") { k.names.iter().position(|n| **n == *name) } else { None };
    d.say("category", What::Choose(at.unwrap_or_else(|| panic!("no tab {name}"))));
}

/// The tab that is chosen, and how many there are.
fn chosen_tab(d: &Desk) -> (String, usize) {
    if let Some(Body::Pick(k)) = d.menu.shown().part("tabs") { (k.names[k.at].to_string(), k.names.len()) } else { panic!("no tabs") }
}

/// One page for all options: each of them stands where people look for it, the few that most of them want, and the search
/// finds all others, says where they belong and sets them there and then.
#[test]
fn a_few_options_and_all_of_them() {
    let mut d = desk(sample::full());
    d.show("options");
    let slots = |d: &Desk| d.menu.shown().parts.iter().map(|p| p.slot).collect::<Vec<_>>();
    assert_eq!(slots(&d), ["main", "search", "tabs", "more"]);
    let few = ["opt:hints", "opt:updates", "opt:widelands", "news", "my-reports", "changes"];
    assert_eq!(entries(&d), few);
    assert_eq!(chosen_tab(&d), ("General".into(), 5));
    // what is about the player comes first, then each game, and it says so
    let page = d.menu.shown();
    let Some(Body::Pick(k)) = page.part("tabs") else { panic!("no places") };
    assert_eq!(k.names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), ["General", "Screen", "Keys and mouse", "Settlers II", "Settlers IV"]);
    assert_eq!(k.heads.iter().map(|(n, h)| (*n, h.to_string())).collect::<Vec<_>>(), [(0, "Me, in all games".to_string()), (3, "Interface".into())]);
    tab(&mut d, "Screen");
    assert_eq!(entries(&d), ["opt:zoom", "opt:music", "opt:effects"]);
    tab(&mut d, "Keys and mouse");
    assert_eq!(entries(&d), ["controls", "opt:repeat"]);
    tab(&mut d, "Settlers IV");
    assert!(entries(&d).contains(&"opt:hd".to_string()) && entries(&d).contains(&"my-starts".to_string()), "{:?}", entries(&d));
    // a search goes through everything, says where it is, and sets it
    let place = |d: &Desk, name: &str| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { panic!("no options") };
        all.iter().find(|e| e.id == id(name)).map(|e| e.place.to_string()).unwrap_or_else(|| panic!("no {name}: {:?}", entries(d)))
    };
    d.say("search", What::Text("shadows".into()));
    assert_eq!((entries(&d), chosen_tab(&d)), (vec!["head:count".to_string(), "opt:shadows".into()], ("Found".into(), 6)));
    assert_eq!(place(&d, "opt:shadows"), "More", "no page has it");
    d.say("search", What::Text("music".into()));
    assert_eq!(place(&d, "opt:music"), "Screen");
    d.say("opt:music", What::Slide(20.0));
    assert_eq!(d.asked(|o| matches!(o, Out::Set { key, value: 20 } if key == "music")), 1);
    // the numbers of a game, too
    d.say("search", What::Text("numbers".into()));
    d.say("values:s4", What::Press);
    assert_eq!(d.menu.page(), "numbers");
    assert!(rows(&d).len() > 10);
    // what is agreed for a match is chosen there: the search leads to it
    d.show("options");
    d.say("search", What::Text("place".into()));
    let found = entries(&d);
    let at = |name: &str| found.iter().position(|e| e == name).unwrap_or_else(|| panic!("{name} not in {found:?}"));
    // (what is called like the word comes before what only speaks of it: "Hidden places", "Choose on the land")
    assert!(at("at-match:start_secret") < at("at-match:start_choose"), "{found:?}");
    assert_eq!(place(&d, "at-match:start_secret"), "Match");
    // (without a match that is the choice of a map)
    d.say("at-match:start_secret", What::Press);
    assert_eq!(d.menu.page(), "maps");
    // nothing on the page moves while somebody types, whatever is found
    d.show("options");
    let before = slots(&d);
    d.say("search", What::Text("zzzz".into()));
    assert_eq!((entries(&d), slots(&d), chosen_tab(&d)), (vec!["head:none".to_string()], before.clone(), ("Found".into(), 6)));
    tab(&mut d, "General");
    assert_eq!((entries(&d), slots(&d)), (few.map(String::from).to_vec(), before));
    // whoever comes back does not begin with what was looked for
    d.say("search", What::Text("voices".into()));
    d.menu.open(&mut d.ui, "start");
    d.show("options");
    assert_eq!(entries(&d), few);
}

/// What is still being tried out is found, too, and one press switches it on, with the search as it was.
#[test]
fn the_search_finds_what_is_experimental() {
    let mut w = sample::full();
    let like = w.options.iter().find(|o| o.key == "guests").cloned().unwrap();
    w.options.push(Opt { key: "experimental".into(), value: 0, ..like.clone() });
    w.options.push(Opt { key: "test_versions".into(), value: 0, ..like });
    let mut d = desk(w);
    d.show("options");
    d.say("search", What::Text("opt-test-versions".into()));
    assert_eq!(entries(&d), ["head:count", "try:test_versions"]);
    assert!(d.reads("Turn on"));
    d.say("try:test_versions", What::Press);
    assert_eq!(d.asked(|o| *o == Out::Set { key: "experimental".into(), value: 1 }), 1);
    assert_eq!(entries(&d), ["head:count", "opt:test_versions"]);
}

/// What somebody changed is behind one line, each with its way back.
#[test]
fn what_is_changed_and_the_way_back() {
    let mut d = desk(sample::full());
    d.show("options");
    assert!(d.reads("Changed: 3"), "one option and two numbers");
    d.click("changes");
    assert_eq!((entries(&d), chosen_tab(&d).0), (["reset", "head:Screen", "opt:zoom", "undo:zoom", "head:numbers", "numbers:s4"].map(String::from).to_vec(), "Changed".into()));
    d.click("undo:zoom");
    assert_eq!(entries(&d), ["head:numbers", "numbers:s4"]);
    assert!(d.menu.world.presets[3].values.is_empty());
    d.click("numbers:s4");
    assert_eq!((d.menu.page(), rows(&d).len()), ("numbers", 2));
    // nothing is changed: there is no such line
    d.menu.world.preset = 1;
    d.show("options");
    assert!(!entries(&d).contains(&"changes".to_string()));
}

/// The first change makes one more line, and what was used stays where it is on the screen: whoever presses
/// the same place again takes it back, with a finger, the mouse and a pad.
#[test]
fn what_was_used_stays_where_it_is() {
    const NAME: &str = "opt:hints";
    let phone = Screen { safe: wusel_ui::geom::Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) }.touched(15.7);
    for (hand, screen) in [("finger", phone), ("mouse", Screen::new(1280.0, 720.0)), ("pad", Screen::new(1280.0, 720.0))] {
        for look in ["paper", "night"] {
            let mut w = sample::full();
            w.preset = 1;
            let mut d = Desk::new(look, "en", screen, w);
            d.plug_pad(1);
            d.show("options");
            assert!(!entries(&d).contains(&"changes".to_string()), "{hand}: nothing is changed yet");
            if hand == "pad" {
                // the first push only shows where they are
                d.push(1, B::Up);
            }
            // (with the list at its end, as whoever looks for it has it)
            d.ui.focus(0, "news", 0);
            d.wait(1.0);
            if d.ui.places().iter().all(|p| p.0 != id(NAME)) || hand == "pad" {
                d.ui.focus(0, NAME, 0);
                d.wait(1.0);
            }
            let place = d.ui.rect(id(NAME)).unwrap_or_else(|| panic!("{hand} {look}: not in sight"));
            let is_on = |d: &Desk| {
                let page = d.menu.shown();
                let Some(Body::Options(all)) = page.part("main") else { panic!("no options") };
                matches!(all.iter().find(|e| e.id == id(NAME)).map(|e| &e.value), Some(Value::Switch(true)))
            };
            let before = is_on(&d);
            for n in 1..=4 {
                // (always the same place, and at once: nobody waits)
                match hand {
                    "finger" => drop(d.tap_at((place.right() - 60.0, place.center().1), 0.0)),
                    "mouse" => drop(d.click_at((place.right() - 60.0, place.center().1), 0.0)),
                    _ => drop(d.push(1, B::South)),
                }
                d.frame();
                let now = d.ui.rect(id(NAME)).expect("it is still there");
                assert!((now.y - place.y).abs() <= 1.0, "{hand} {look}, {n}: from {place:?} to {now:?}");
                d.wait(0.6);
                let now = d.ui.rect(id(NAME)).expect("it is still there");
                assert!((now.y - place.y).abs() <= 1.0, "{hand} {look}, {n}, later: from {place:?} to {now:?}");
                assert_eq!(is_on(&d), before == (n % 2 == 0), "{hand} {look}, {n}");
                // the line stays as long as the page does
                assert!(entries(&d).contains(&"changes".to_string()), "{hand} {look}, {n}");
            }
            d.menu.open(&mut d.ui, "start");
            d.show("options");
            assert!(!entries(&d).contains(&"changes".to_string()), "{hand} {look}: nothing is changed");
        }
    }
}

/// One line sets what most people want alike.
#[test]
fn one_line_for_several() {
    let mut w = sample::full();
    w.preset = 0;
    let like = w.options.iter().find(|o| o.key == "hd").cloned().unwrap();
    let whose = || OptKind::Choice(["Original", "III", "II"].map(|n| Named::is(n, n)).to_vec());
    let of = |key: &str| Opt { key: key.into(), kind: whose(), presets: Some([0; 3]), restart: false, ..like.clone() };
    w.options.extend([of("look_houses"), of("look_people")]);
    w.together = vec![("look".into(), vec!["look_houses".into(), "look_people".into()])];
    w.groups.iter_mut().find(|g| g.name == "s4").unwrap().first[0].1.push("look".into());
    let mut d = desk(w);
    d.show("options");
    tab(&mut d, "Settlers IV");
    let line = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { panic!("no options") };
        let e = all.iter().find(|e| e.id == id("all:look")).expect("the line");
        let Value::Choice { names, at } = &e.value else { panic!("no choice") };
        (names[*at].to_string(), names.len(), e.changed)
    };
    let values = |d: &Desk| ["look_houses", "look_people"].map(|k| d.menu.world.presets[d.menu.world.preset].values.get(k).copied().unwrap_or(0));
    assert_eq!(line(&d), ("Original".into(), 3, false));
    d.say("all:look", What::Choose(2));
    assert_eq!((line(&d), values(&d)), (("II".into(), 3, true), [2, 2]));
    // one by one among all the others, and then they are not alike
    d.say("search", What::Text("look-people".into()));
    d.say("opt:look_people", What::Choose(1));
    d.say("search", What::Text(String::new()));
    assert_eq!((line(&d), values(&d)), (("mixed".into(), 4, true), [2, 1]));
    d.say("all:look", What::Choose(3));
    assert_eq!(values(&d), [2, 1], "that is no choice");
    d.say("all:look", What::Choose(0));
    assert_eq!((line(&d), d.menu.world.preset), (("Original".into(), 3, false), 0), "as the built-in one again");
}

/// A switch that is one way or the other says so.
#[test]
fn a_switch_with_words_of_its_own() {
    let mut d = desk(sample::full());
    let others = sample::say("en");
    d.menu.speak(&mut d.ui, std::rc::Rc::new(move |key, with| match key {
        "opt-hints-off" => Some("against the mouse".into()),
        "opt-hints-on" => Some("with the mouse".into()),
        _ => others(key, with),
    }));
    d.show("options");
    assert!(d.reads("against the mouse") && d.reads("with the mouse"));
    let kept = |d: &Desk| d.menu.world.presets[d.menu.world.preset].values.get("hints").copied();
    d.say("opt:hints", What::Choose(1));
    assert_eq!(kept(&d), Some(1));
    // (as in the preset this one was made from: nothing is changed)
    d.say("opt:hints", What::Choose(0));
    assert_eq!(kept(&d), None);
}

/// All other steering has a page of its own beside the keys.
#[test]
fn a_page_about_one_thing() {
    let mut d = desk(sample::full());
    d.show("options");
    tab(&mut d, "Keys and mouse");
    d.click("controls");
    d.click("topic:steering");
    // (those of one game under its number)
    assert_eq!((d.menu.page(), entries(&d)), ("topic", ["opt:zoom", "opt:repeat", "head:II", "opt:swamp"].map(String::from).to_vec()));
    d.click("opt:repeat");
    assert_eq!(d.menu.world.presets[d.menu.world.preset].values["repeat"], 0);
    d.say("search", What::Text("shadows".into()));
    assert_eq!(entries(&d), ["head:count", "opt:shadows"]);
    // over a match only what its game has
    d.say("search", What::Text(String::new()));
    d.menu.world.over = Some(GameId::S4);
    d.show("topic");
    assert_eq!(entries(&d), ["opt:zoom", "opt:repeat"]);
}

/// The program with all its options, each of them a switch, and all games.
fn with_the_table() -> World {
    use wusel_options::{GROUPS, Game, OPTIONS, TOGETHER};
    let game = |g: &Game| match g {
        Game::S1 => GameId::S1,
        Game::S2 => GameId::S2,
        Game::S3 => GameId::S3,
        Game::S4 => GameId::S4,
        Game::Widelands => GameId::Wl,
    };
    let one = |o: &wusel_options::Opt| Opt {
        key: o.key.into(),
        category: o.cat.key().into(),
        games: o.games.iter().map(game).collect(),
        kind: OptKind::Switch,
        presets: (o.in_presets() && !o.personal).then_some([0, 0, 0]),
        value: 0,
        lacks: None,
        rule: false,
        lobby: false,
        restart: false,
        off: None,
        peoples: Vec::new(),
        row: Vec::new(),
    };
    let named = |all: &[(&str, &[&str])]| all.iter().map(|(n, keys)| (n.to_string(), keys.iter().map(|k| k.to_string()).collect())).collect();
    let group = |g: &wusel_options::Group| OptTab {
        name: Game::from_name(g.name).map_or(g.name, |x| tag(game(&x))).into(),
        first: named(g.first),
        more: g.more.iter().map(|k| k.to_string()).collect(),
    };
    let mut w = sample::full();
    (w.preset, w.options, w.groups, w.together) = (0, OPTIONS.iter().map(one).collect(), GROUPS.iter().map(group).collect(), named(TOGETHER));
    w.games = ["s1", "s2", "s3", "s4", "wl"].map(|t| GameFiles { tag: t.into(), folder: Some("/games".into()), ..GameFiles::default() }).to_vec();
    // (what is still being tried out is there for whoever wants it, and Widelands)
    w.options.iter_mut().filter(|o| ["experimental", "widelands"].contains(&&*o.key)).for_each(|o| o.value = 1);
    w
}

/// Nothing is gone because no page shows it: the search finds every option of the program by its name. The pages are short,
/// and none of them has anything twice, or what nobody is asked for (`QUIET`).
#[test]
fn every_option_can_be_reached() {
    use wusel_options::{GROUPS, OPTIONS};
    let w = with_the_table();
    let mut d = desk(w);
    d.show("options");
    // (what is agreed for a match is named there, too, and so is what is still being tried out)
    let key = |n: &String| ["opt:", "at-match:", "try:"].iter().find_map(|p| n.strip_prefix(p)).map(String::from);
    let keys = |d: &Desk| entries(d).iter().filter_map(key).collect::<Vec<_>>();
    // (all but that of a match)
    assert_eq!(chosen_tab(&d).1, GROUPS.len() - 1);
    // (that one is a button of the page)
    assert!(d.at("tries").is_some());
    for (n, g) in GROUPS.iter().enumerate().take(GROUPS.len() - 1) {
        d.say("category", What::Choose(n));
        let lines = entries(&d).iter().filter(|n| !n.starts_with("head:")).count();
        assert!((1..=10).contains(&lines), "{lines} lines in {}: {:?}", g.name, entries(&d));
        let here = keys(&d);
        assert!(here.iter().enumerate().all(|(n, k)| !here[..n].contains(k)), "{}: something stands there twice: {here:?}", g.name);
        assert!(!here.iter().any(|k| wusel_options::QUIET.contains(&k.as_str())), "{}: {here:?}", g.name);
    }
    for language in ["en", "de"] {
        let path = format!("{}/../wusel-engine/i18n/{language}.ftl", env!("CARGO_MANIFEST_DIR"));
        let ftl = std::fs::read_to_string(&path).unwrap();
        let line = |l: &str| l.split_once(" = ").map(|(k, v)| (k.to_string(), v.trim().to_string()));
        let texts: std::collections::HashMap<String, String> = ftl.lines().filter_map(line).collect();
        let name = |o: &wusel_options::Opt| texts[&o.name_key()].clone();
        let names: Vec<String> = OPTIONS.iter().map(name).collect();
        let others = sample::say(language);
        d.menu.speak(&mut d.ui, std::rc::Rc::new(move |key, with| texts.get(key).cloned().or_else(|| others(key, with))));
        d.show("options");
        // (what is decided in every game it belongs to is no question any more, and nobody finds it)
        let asked = |x: &(&wusel_options::Opt, &String)| !x.0.games.iter().all(|g| wusel_options::is_decided(x.0.key, *g));
        for (o, name) in OPTIONS.iter().zip(&names).filter(|x| !asked(x)) {
            d.say("search", What::Text(name.clone()));
            assert!(!keys(&d).iter().any(|k| k == o.key), "{language}: {} is still there", o.key);
        }
        let lost = |(o, name): (&wusel_options::Opt, &String)| {
            d.say("search", What::Text(name.clone()));
            (o.key != "experimental" && !keys(&d).iter().any(|k| k == o.key)).then(|| format!("{} by {name:?}", o.key))
        };
        let lost: Vec<String> = OPTIONS.iter().zip(&names).filter(asked).filter_map(lost).collect();
        assert!(lost.is_empty(), "{language}: the search does not find {lost:?}");
    }
}

/// Whose pictures one sees is chosen for each game by itself: only the search finds it, and its sign says which game is meant.
#[test]
fn pictures_of_one_game() {
    let mut w = with_the_table();
    let whose = OptKind::Choice(["Original", "IV", "III", "II"].map(|n| Named::is(n, n)).to_vec());
    w.options.iter_mut().filter(|o| wusel_options::APART.iter().any(|a| a.0 == wusel_options::shared(&o.key))).for_each(|o| o.kind = whose.clone());
    let mut d = desk(w);
    d.show("options");
    // no page has them
    for n in 0..wusel_options::GROUPS.len() - 1 {
        d.say("category", What::Choose(n));
        assert!(!entries(&d).iter().any(|e| e.contains("look_")), "{:?}", entries(&d));
    }
    for o in wusel_options::OPTIONS.iter().filter(|o| o.key.starts_with("look_buildings")) {
        d.say("search", What::Text(o.name_key()));
        assert!(entries(&d).contains(&format!("opt:{}", o.key)), "{}: {:?}", o.key, entries(&d));
    }
    d.say("opt:look_buildings", What::Choose(2));
    d.say("opt:look_buildings_s1", What::Choose(1));
    let now = |d: &Desk, key: &str| d.menu.world.presets[d.menu.world.preset].values.get(key).copied();
    assert_eq!(["look_buildings", "look_buildings_s1", "look_buildings_s3"].map(|k| now(&d, k)), [Some(2), Some(1), None]);
    d.say("search", What::Text(String::new()));
    // what was changed, in words
    let own = format!("preset:{}", d.menu.world.presets[d.menu.world.preset].id);
    d.show("presets");
    d.choose(&own);
    let text = story(&d);
    assert!(text.contains("(I)") && text.contains("(II)") && !text.contains("(III)"), "{text}");
}

/// The start page keeps a place free for somebody else at this screen only if the option says so; who
/// is there has one in any case, and a button lets anybody in.
#[test]
fn a_free_place_if_somebody_wants_it() {
    let mut w = sample::full();
    let like = w.options.iter().find(|o| o.key == "hd").cloned().unwrap();
    w.options.push(Opt { key: "split_screen".into(), presets: Some([0, 0, 1]), ..like });
    w.preset = 0;
    w.people.truncate(1);
    let mut d = desk(w);
    let places = |d: &Desk| if let Some(Body::Party(p)) = d.menu.shown().part("people") { p.places } else { 0 };
    let button = |d: &Desk| if let Some(Body::Items(l)) = d.menu.shown().part("more") { l.items.iter().any(|i| i.id == id("people")) } else { false };
    d.show("start");
    assert_eq!((places(&d), button(&d)), (0, true), "alone there is only a button with the own name");
    d.menu.world.preset = 2;
    d.show("start");
    assert_eq!((places(&d), button(&d)), (d.menu.world.can.people, false));
}

/// The start page has what everybody needs, all else is behind one button, and every way has a sign.
#[test]
fn the_start_page_is_short() {
    let mut d = desk(sample::full());
    d.show("start");
    let items = |d: &Desk, slot: &str| if let Some(Body::Items(l)) = d.menu.shown().part(slot) { l.items.to_vec() } else { panic!("no {slot}") };
    let names = |d: &Desk, all: &[wusel_ui::page::Item]| all.iter().map(|i| d.menu.name_of(i.id).to_string()).collect::<Vec<_>>();
    let few = items(&d, "more");
    // (`quit` only where a program can be left)
    let without = |all: Vec<String>| all.into_iter().filter(|n| n != "quit").collect::<Vec<_>>();
    assert_eq!(without(names(&d, &few)), ["online", "saves", "options", "people", "extras"]);
    let aside = d.menu.shown().aside;
    d.click("extras");
    let rest = items(&d, "main");
    assert_eq!((d.menu.page(), names(&d, &rest)), ("extras", names(&d, &aside)));
    for name in ["replays", "editor", "chains", "credits"] {
        assert!(names(&d, &rest).iter().any(|n| n == name), "{name}");
    }
    assert!(few.iter().chain(&rest).all(|i| i.sign.is_some()));
    // each leads somewhere, and back again
    // (before a report is written the client takes a picture, and what is to be watched begins at once)
    for name in names(&d, &rest).into_iter().filter(|n| !["extra", "report", "discord", "showcase"].contains(&n.as_str())) {
        d.click(&name);
        assert_eq!(d.menu.page(), name);
        d.click("back");
        assert_eq!(d.menu.page(), "extras", "back from {name}");
    }
}

/// One quiet way to where players talk: among what is seldom needed, below the news while there is no new
/// version, and where nobody has a match open.
#[test]
fn the_way_to_the_others() {
    let mut w = sample::full();
    w.update = Update::None;
    w.online.rooms.clear();
    let mut d = desk(w);
    let opened = |d: &Desk| d.asked(|o| matches!(o, Out::Web(page) if page.starts_with("https://discord.gg/")));
    for (n, page) in ["extras", "news", "online"].into_iter().enumerate() {
        d.show(page);
        d.click("discord");
        assert_eq!((opened(&d), d.menu.page()), (n + 1, page));
    }
    let on = |d: &Desk| d.menu.shown().parts.iter().any(|p| matches!(&p.body, Body::Items(l) if l.items.iter().any(|i| i.id == id("discord"))));
    d.menu.world.update = Update::Ready("9.9.9".into());
    d.show("news");
    assert!(!on(&d), "a new version is what matters there");
    d.menu.world = sample::full();
    d.show("online");
    assert!(!on(&d), "there are matches to join");
}

/// What a version brought has most of the page: the list of all versions is as wide as their numbers
/// need, and on a small screen it is behind a button.
#[test]
fn the_list_of_versions_is_narrow() {
    // (in the last one there is only one column)
    for (screen, most) in [(HD, 0.4), (Screen::new(1100.0, 620.0), 0.45), (Screen::new(640.0, 700.0), 0.2)] {
        let mut d = Desk::new("paper", "en", screen, World { update: Update::None, ..sample::full() });
        d.show("news");
        d.wait(0.5);
        let page = d.menu.shown();
        let Some(Body::Story { title, .. }) = page.part("story") else { panic!("nothing to read") };
        let at = d.ui.texts().iter().find(|t| *t.text == **title).unwrap_or_else(|| panic!("no {title}")).at;
        assert!(at.x < screen.w * most, "{title} begins at {}", at.x);
        assert_eq!(d.ui.problems(), Vec::<String>::new());
    }
}

/// Over a match, and in the menu of one game, there is no tab for another one.
#[test]
fn options_of_one_game() {
    let world = || {
        let mut w = sample::full();
        w.preset = 1;
        let like = w.options.iter().find(|o| o.key == "hd").cloned().unwrap();
        let of = |key: &str, games: &[GameId]| Opt { key: key.into(), games: games.to_vec(), ..like.clone() };
        w.options.extend([of("two", &[GameId::S2]), of("three", &[GameId::S2, GameId::S3]), of("four", &[GameId::S4])]);
        let named = |keys: &[&str]| vec![(String::new(), keys.iter().map(|k| k.to_string()).collect::<Vec<_>>())];
        w.groups.iter_mut().filter(|g| g.name == "s2").for_each(|g| g.first = named(&["two", "three"]));
        w.groups.iter_mut().filter(|g| g.name == "s4").for_each(|g| g.first = named(&["four"]));
        w.groups.push(OptTab { name: "s3".into(), first: named(&["three"]), more: Vec::new() });
        w
    };
    let tabs = |d: &Desk| if let Some(Body::Pick(k)) = d.menu.shown().part("tabs") { k.names.iter().map(|n| n.to_string()).collect::<Vec<_>>() } else { panic!("no tabs") };
    let has = |d: &Desk, key: &str| entries(d).contains(&format!("opt:{key}"));
    let mut d = desk(world());
    d.show("options");
    let mine = ["General", "Screen", "Keys and mouse"];
    assert_eq!(tabs(&d), [&mine[..], &["Settlers II", "Settlers IV", "Settlers III"]].concat());
    // an option of two games is in the tabs of both
    for (name, there) in [("Settlers II", [true, true, false]), ("Settlers III", [false, true, false]), ("Settlers IV", [false, false, true])] {
        tab(&mut d, name);
        assert_eq!(["two", "three", "four"].map(|k| has(&d, k)), there, "{name}");
    }
    d.menu.world.over = Some(GameId::S4);
    d.show("options");
    assert!(d.reads("The Settlers IV"));
    assert_eq!(tabs(&d), [&["This match"], &mine[..], &["Interface"]].concat());
    // a search finds them all the same and says whose they are
    d.say("search", What::Text("opt-three".into()));
    assert!(has(&d, "three") && d.reads("More (II III)"), "{:?}", entries(&d));
    // (in the menu of one game there are no others)
    let mut w = world();
    w.only = Some(GameId::S4);
    let mut d = desk(w);
    d.show("options");
    assert_eq!(tabs(&d), [&mine[..], &["Interface"]].concat());
    d.say("category", What::Choose(1));
    assert!(!entries(&d).is_empty());
    d.say("search", What::Text("opt-three".into()));
    assert!(!has(&d, "three"));
}

/// A choice may show its values in another order than it counts them, and a game may lack one of them:
/// there it is as in the original.
#[test]
fn a_choice_in_its_own_order() {
    let world = |over| {
        let mut w = sample::full();
        (w.preset, w.presets, w.over) = (1, w.presets[..3].to_vec(), over);
        let like = w.options.iter().find(|o| o.key == "carriers").cloned().unwrap();
        let three = ["original", "balanced", "plus"].map(|v| Named::is(v, v)).to_vec();
        let row = vec![(0, Vec::new()), (2, vec![GameId::S4]), (1, Vec::new())];
        w.options.push(Opt { key: "haul".into(), games: vec![GameId::S3, GameId::S4], kind: OptKind::Choice(three), presets: Some([0, 2, 1]), value: 2, row, rule: false, ..like });
        w
    };
    let line = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { panic!("no options") };
        let e = all.iter().find(|e| e.id == id("opt:haul")).unwrap();
        let Value::Choice { names, at } = &e.value else { panic!("no choice") };
        (names.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" "), *at, e.changed)
    };
    let value = |d: &Desk| d.menu.world.presets[d.menu.world.preset].values.get("haul").copied();
    for (over, names, at, choose) in [
        (None, "original plus balanced", 1, [(2, 1), (0, 0)]),
        (Some(GameId::S4), "original plus balanced", 1, [(2, 1), (0, 0)]),
        (Some(GameId::S3), "original balanced", 0, [(1, 1), (0, 2)]),
    ] {
        let mut d = desk(world(over));
        d.show("options");
        d.say("search", What::Text("haul".into()));
        assert_eq!(line(&d), (names.into(), at, false), "{over:?}");
        for (n, v) in choose {
            d.say("opt:haul", What::Choose(n));
            // (back to the usual one of the preset: nothing is changed any more)
            let usual = v == 2;
            assert_eq!((value(&d).unwrap_or(2), line(&d)), (v, (names.into(), n, !usual)), "{over:?}: {n}");
        }
    }
}

/// From the first page of Settlers IV one gets everywhere.
#[test]
fn from_the_first_page_of_settlers_iv() {
    let mut w = sample::original(GameId::S4);
    let like = w.options.iter().find(|o| o.key == "updates").cloned().unwrap();
    w.options.retain(|o| o.key != "experimental");
    w.options.push(Opt { key: "experimental".into(), kind: OptKind::Switch, value: 1, ..like });
    let mut d = desk(w);
    d.show("start");
    assert!(d.at("continue").is_some() && d.at("showcase").is_none() && d.at("campaigns").is_none());
    assert!(["support", "report", "intro"].iter().all(|n| d.at(*n).is_none()), "they are behind the options");
    d.click("options");
    d.click("extras");
    assert_eq!(d.menu.page(), "extras");
    assert!(["report", "intro", "controls", "manual"].iter().all(|n| d.at(*n).is_some()));
    d.click("back");
    assert_eq!(d.menu.page(), "options");
    for (behind, name, page) in [
        (false, "online", "online"),
        (false, "saves", "saves"),
        (false, "options", "options"),
        (true, "campaigns", "campaigns"),
        (true, "maps", "maps"),
        (false, "people", "profile"),
    ] {
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
        if behind {
            d.click("single");
            d.wait(0.3);
            assert!(d.at("showcase").is_some(), "what can be tried out is no way on the first page");
        }
        d.click(name);
        assert_eq!(d.menu.page(), page);
    }
}

/// The pictures of the pages that somebody can open next are known before they do.
#[test]
fn the_next_pages_are_ready() {
    for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4] {
        let mut d = desk(sample::original(game));
        let ahead = d.menu.pictures_ahead();
        assert!(!ahead.is_empty(), "{game:?}");
        d.show("maps");
        let page = d.menu.shown();
        let chosen = if let Some(Body::Story { pic, .. }) = page.part("story") { *pic } else { None };
        assert!(chosen.is_none_or(|p| ahead.contains(&p)), "{game:?}: the map that is chosen at first");
        assert!(d.menu.pictures_ahead().is_empty(), "nothing is made for pages further away");
    }
}

/// The map editor of our menus is one page with a tab for each way to a map, and whoever has gone from one to the next is
/// back on the first page with one step.
#[test]
fn the_editor_has_three_tabs() {
    for game in [GameId::S2, GameId::S4] {
        let mut d = desk(sample::original(game));
        d.show("start");
        d.click("editor");
        assert_eq!(d.menu.page(), "editor", "{game:?}");
        let tab = |d: &Desk| if let Some(Body::Pick(k)) = d.menu.shown().part("folders") { (k.names.len(), k.at) } else { (0, 0) };
        let (all, _) = tab(&d);
        assert!(all >= 2, "{game:?}");
        for n in (0..all).rev() {
            d.say("editor-tabs", What::Choose(n));
            assert_eq!((d.menu.page(), tab(&d)), ("editor", (all, n)), "{game:?}");
        }
        d.click("back");
        assert_eq!(d.menu.page(), "start", "{game:?}");
    }
}

/// Before our copies are made somebody says that they have bought their games, once for all of them; whoever puts that off is
/// not asked twice.
#[test]
fn which_games_somebody_has_bought() {
    let getting = || Getting { finer: Some(Fetch::Away), finer_bytes: 2_159_913_124, ..Getting::default() };
    let world = || World { to_confirm: vec![GameId::S3, GameId::S4], getting: getting(), ..sample::original(GameId::S4) };
    let confirmed = |d: &Desk| d.asked(|o| matches!(o, Out::Confirmed(_)));
    let mut d = desk(world());
    let opening = d.menu.opening();
    assert_eq!(opening, "bought");
    d.menu.open(&mut d.ui, opening);
    d.wait(0.3);
    // (nobody has said yet that they have bought them)
    d.say("bought-ok", What::Press);
    assert_eq!((d.menu.page(), confirmed(&d)), ("bought", 0));
    d.say("bought-all", What::Switch(true));
    d.say("bought-ok", What::Press);
    assert_eq!(d.asked(|o| *o == Out::Confirmed(vec![GameId::S3, GameId::S4])), 1);
    assert!(d.menu.world.to_confirm.is_empty());
    // the copies are on their way already while one is asked about the finer pictures
    d.wait(0.4);
    assert!(d.ui.is_open("message") && d.reads("2.2 GB"), "{:?}", d.texts());
    d.click("answer:0");
    d.wait(0.4);
    assert_eq!((d.menu.page(), d.asked(|o| matches!(o, Out::Fetch { .. }))), ("bought", 0));
    // the button is the bar, for all of it
    d.menu.world.own_copies.as_mut().unwrap().now = Some(("s4".into(), 0.5));
    d.menu.getting(&mut d.ui, Getting { done: vec!["s3".into()], waits: vec!["s4".into()], ..getting() });
    d.wait(0.3);
    assert!(d.reads("Cache … 75 %") && d.reads("running … 50 %"), "{:?}", d.texts());
    d.say("bought-ok", What::Press);
    assert_eq!((d.menu.page(), confirmed(&d)), ("bought", 1));
    d.menu.world.own_copies.as_mut().unwrap().now = None;
    d.menu.getting(&mut d.ui, Getting { done: vec!["s3".into(), "s4".into()], ..getting() });
    d.wait(0.3);
    d.click("bought-ok");
    assert_eq!((d.menu.page(), d.menu.opening()), ("start", "start"));
    // (all of it would be forgotten a moment later)
    let d = desk(World { starts_over: true, unsettled: vec!["s4".into()], ..world() });
    assert_eq!(d.menu.opening(), "start");
    let mut d = desk(world());
    d.menu.open(&mut d.ui, "bought");
    d.say("bought-later", What::Press);
    assert_eq!((d.menu.page(), confirmed(&d)), ("start", 0));
    // the program remembers it, for after a match, or with another game, there is a new menu
    assert_eq!(d.asked(|o| *o == Out::PutOff), 1);
    for game in [GameId::S3, GameId::S4] {
        let after = |put_off| desk(World { put_off, ..World { to_confirm: vec![GameId::S3, GameId::S4], getting: getting(), ..sample::original(game) } });
        assert_eq!([false, true].map(|off| after(off).menu.opening()), ["bought", "start"], "{game:?}");
    }
}

/// Nobody has to wait for the copies: the next page comes while they are made.
#[test]
fn the_next_page_while_the_copies_are_made() {
    let getting = Getting { waits: vec!["s3".into(), "s4".into()], ..Getting::default() };
    let mut d = desk(World { getting, unsettled: vec!["s4".into()], preset: 2, ..sample::original(GameId::S4) });
    d.menu.open(&mut d.ui, "bought");
    d.wait(0.5);
    d.click("bought-on");
    d.wait(0.3);
    assert_eq!(d.menu.page(), "landscape");
    // the game itself begins with its own copy
    d.say("settle-ok", What::Press);
    assert_eq!(d.menu.page(), "landscape");
    d.menu.getting(&mut d.ui, Getting { done: vec!["s4".into()], waits: vec!["s3".into()], ..Getting::default() });
    d.say("settle-ok", What::Press);
    assert_eq!(d.menu.page(), "start");
}

/// Somebody has stopped the copies, or one went wrong: the line says so, and one press goes on with what is missing.
#[test]
fn copies_that_were_stopped() {
    let mut d = desk(World { getting: Getting { done: vec!["s2".into()], ..Getting::default() }, ..sample::full() });
    d.menu.open(&mut d.ui, "bought");
    d.wait(0.5);
    assert!(d.reads("not done") && d.at("bought-ok").is_some());
    d.click("bought-again");
    assert_eq!(d.asked(|o| *o == Out::Confirmed(vec![GameId::S3, GameId::S4])), 1);
    d.wait(0.3);
    assert!(!d.reads("not done") && d.at("bought-again").is_none());
    // (one that is not confirmed is not begun this way)
    let mut d = desk(World { getting: Getting::default(), to_confirm: vec![GameId::S2, GameId::S3, GameId::S4], ..sample::full() });
    d.menu.open(&mut d.ui, "bought");
    d.wait(0.3);
    assert!(d.at("bought-again").is_none() && !d.reads("not done"));
}

/// What is missing can be shown or bought from its line; without any game one can only look once more.
#[test]
fn games_that_are_not_here_yet() {
    let mut d = desk(sample::full());
    d.menu.open(&mut d.ui, "bought");
    d.wait(0.5);
    d.click("where:s1");
    assert_eq!(d.asked(|o| *o == Out::ChooseFolder("s1".into())), 1);
    let shop = d.menu.shown().part("ways").and_then(|b| if let Body::Items(l) = b { l.items.iter().find(|i| &*i.badge == "I" && !i.note.is_empty()).map(|i| i.id) } else { None }).expect("a shop");
    let shop = d.menu.name_of(shop).to_string();
    d.click(&shop);
    assert_eq!(d.asked(|o| matches!(o, Out::Web(_))), 1);
    // the things for the land in 3D are no game of their own: they lie among the sources
    d.click("where:s2-10th");
    assert_eq!(d.menu.page(), "sources");
    // (whoever comes back may have brought something)
    let looked = |d: &Desk| d.asked(|o| *o == Out::Own(OwnStep::Look));
    let before = looked(&d);
    d.click("back");
    assert_eq!((d.menu.page(), looked(&d)), ("bought", before + 1));
    // a system that shows nobody the files is asked for that first
    let mut d = desk(World { no_access: true, ..sample::full() });
    d.show("games");
    d.click("where:s1");
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.asked(|o| matches!(o, Out::ChooseFolder(_)))), ("files", 0));
    assert!(d.at("access").is_some());
    let mut d = desk(World { games: Vec::new(), getting: Getting::default(), ..sample::full() });
    d.menu.open(&mut d.ui, "bought");
    d.wait(0.5);
    assert!(d.reads("There is no game here yet") && d.menu.shown().part("sure").is_none());
    d.click("bought-ok");
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::Rescan)), ("bought", 1));
}

/// Nothing is out of reach in the menu of a game, for somebody alone and where several play: everything is on one of these
/// pages, and a button leads to each of them.
#[test]
fn everything_in_the_menu_of_a_game_can_be_reached() {
    let all = |game: GameId, alone: bool| {
        let mut w = sample::original(game);
        let like = w.options.iter().find(|o| o.key == "updates").cloned().unwrap();
        w.options.retain(|o| o.key != "experimental");
        w.options.push(Opt { key: "experimental".into(), value: 1, ..like });
        if alone {
            w.people.truncate(1);
        }
        let mut d = desk(w);
        let mut all = std::collections::BTreeSet::new();
        let mut look = |d: &Desk| {
            let page = d.menu.shown();
            let items = page.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { Some(l.items.iter()) } else { None }).flatten();
            all.extend(items.filter(|i| !i.id.is_none()).map(|i| d.menu.name_of(i.id).to_string()));
        };
        for page in ["start", "extras", "options", "profile", "maps", "saves"] {
            d.show(page);
            look(&d);
        }
        d.menu.open(&mut d.ui, "start");
        d.say("single", What::Press);
        look(&d);
        all
    };
    let wanted = [
        "tutorial", "campaigns", "maps", "generator", "online", "continue", "saves", "replays", "people", "honours", "editor", "options", "extras", "sources", "manual", "controls",
        "intro", "news", "report", "discord", "credits", "games", "quit",
    ];
    for (game, alone) in [GameId::S1, GameId::S2, GameId::S3, GameId::S4].into_iter().flat_map(|g| [(g, true), (g, false)]) {
        let there = all(game, alone);
        let missing: Vec<&str> = wanted.into_iter().filter(|n| !there.contains(*n)).collect();
        assert!(missing.is_empty(), "{game:?}, alone {alone}: {missing:?} in {there:?}");
    }
}

/// The main menu is no choice, and nothing in the settings or a search asks for one.
#[test]
fn no_option_is_about_the_main_menu() {
    for w in [sample::full(), sample::plain(), sample::original(GameId::S2), sample::original(GameId::S4)] {
        let gone = ["menu", "front_page", "menus_tidy", "menus_drawn", "menu_hour"];
        assert!(w.options.iter().all(|o| !gone.contains(&&*o.key)));
        let mut d = desk(w);
        d.show("options");
        for word in ["", "menu"] {
            d.say("search", What::Text(word.into()));
            assert!(!entries(&d).iter().any(|e| e == "menu-look" || gone.iter().any(|g| *e == format!("opt:{g}"))), "{word}: {:?}", entries(&d));
        }
    }
}

/// While no game is here the first page has the entries of a game's menu, and everything else is one page further.
#[test]
fn a_plain_first_page() {
    let ids = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Items(l)) = page.part("main") else { panic!("no entries") };
        l.items.iter().map(|i| d.menu.name_of(i.id).to_string()).collect::<Vec<_>>()
    };
    let mut d = desk(sample::plain());
    d.show("start");
    let first = ["continue", "tutorial", "single", "online", "saves", "behind:support", "options", "editor", "extras", "quit"];
    assert_eq!(ids(&d), first);
    d.click("single");
    assert_eq!((d.menu.page(), &ids(&d)[..2]), ("start", &["campaigns".to_string(), "maps".into()][..]));
    d.click("back");
    assert_eq!(ids(&d), first);
    for (name, page) in [("tutorial", "campaigns"), ("saves", "saves"), ("options", "options"), ("extras", "extras")] {
        d.click(name);
        d.wait(0.3);
        assert_eq!(d.menu.page(), page, "{name}");
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
    }
    // nothing to go on with
    let mut d = desk(sample::plain_new());
    d.show("start");
    assert_eq!(ids(&d)[0], "tutorial");
}

/// Whoever plays as in the original has no friends' list and no ladder, but others to play with.
#[test]
fn others_can_join_without_friends_and_ladder() {
    let service = Can { friends: false, ranked: false, lan: false, public: true, code: true, ..sample::full().can };
    let network = Can { public: false, code: false, lan: true, ..service };
    for (can, door) in [(service, Door::Public), (network, Door::Lan)] {
        for only in [None, Some(GameId::S4)] {
            let mut w = if let Some(g) = only { sample::original(g) } else { sample::full() };
            w.can = can;
            let mut d = desk(w);
            d.show("online");
            let page = d.menu.shown();
            let tabs = if let Some(Body::Pick(p)) = page.part("tabs") { p.names.iter().map(|n| n.to_string()).collect::<Vec<_>>() } else { Vec::new() };
            assert!(tabs.iter().all(|t| t == "Online" || t == "LAN"), "{tabs:?}: a tab for friends");
            assert!(page.part("code").is_some() && d.at("host").is_some() && d.at("ranked").is_none(), "{only:?} {door:?}");
            d.say("code", What::Text("ABCD".into()));
            d.click("join-code");
            assert_eq!(d.asked(|o| *o == Out::JoinCode("ABCD".into())), 1);
            d.show("online");
            d.click("host");
            assert_eq!((d.menu.page(), d.menu.world.lobby.door), ("free", door));
        }
    }
}

/// Help stands at the lower edge, always in the same place, and never over anything.
#[test]
fn help_in_its_place() {
    let mut d = desk(sample::full());
    d.show("options");
    tab(&mut d, "Screen");
    // (the pointer has come from afar, and is at nothing)
    d.cursor(4.0, 300.0);
    d.cursor(4.0, 700.0);
    d.wait(1.0);
    let help = |d: &Desk, text: &str| d.ui.texts().iter().find(|t| t.text.contains(text)).map(|t| t.at);
    let idle = help(&d, "counts at once").expect("something stands there from the beginning");
    let below = |d: &Desk| d.ui.rect("opt:zoom".into()).unwrap().bottom();
    assert!(idle.y > below(&d) && idle.y > 900.0);
    let (x, y) = d.at("opt:zoom").unwrap();
    d.cursor(x, y);
    d.wait(1.5);
    let zoom = help(&d, "How far you can go away").expect("its help");
    assert!((zoom.y - idle.y).abs() < 30.0 && d.ui.floating().is_empty());
    assert!(d.reads("Right click: details") && !d.reads("counts at once"));
    d.push(1, B::Down);
    assert!(!d.reads("Right click: details") && d.reads("Details"));
    // everything about it, also what the presets say
    d.push(1, B::Up);
    d.ui.focus(0, "opt:zoom", 0);
    d.push(1, B::North);
    assert!(d.ui.is_open("message") && d.ui.texts().iter().any(|t| t.text.contains("Original: ")), "{:?}", d.ui.texts());
}

/// Everything as on the first day: only the settings are ticked, one question says what goes and what
/// stays, and what went before comes back the same way.
#[test]
fn as_on_the_first_day() {
    let mut d = desk(sample::full());
    d.show("options");
    d.say("search", What::Text("as on the first day".into()));
    d.say("first-day", What::Press);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "first-day");
    assert!(d.client.done.iter().any(|o| matches!(o, Out::CountParts)));
    let on = |d: &Desk| -> Vec<bool> {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { return Vec::new() };
        all.iter().filter_map(|e| if let Value::Switch(on) = e.value { Some(on) } else { None }).collect()
    };
    assert_eq!(on(&d), [true, false, false, false, false, false]);
    d.say("part-saves", What::Switch(true));
    d.say("reset", What::Press);
    d.wait(0.5);
    assert!(d.ui.is_open("message") && d.reads("Goes: Settings and keys, Savegames") && d.reads("Stays: My own presets and templates, My computer players"), "{:?}", d.ui.texts());
    // nothing has happened yet
    assert!(!d.client.done.iter().any(|o| matches!(o, Out::FirstDay(_))));
    d.click("answer:1");
    d.wait(0.5);
    assert!(d.client.done.iter().any(|o| *o == Out::FirstDay(vec!["settings".into(), "saves".into()])), "{:?}", d.client.done);
    // with nothing ticked the button does nothing
    d.say("part-settings", What::Switch(false));
    d.say("part-saves", What::Switch(false));
    d.say("reset", What::Press);
    assert!(!d.ui.is_open("message"));
    d.say("before:before-reset-2026-12-20", What::Press);
    d.wait(0.5);
    d.click("answer:1");
    d.wait(0.5);
    assert!(d.client.done.iter().any(|o| *o == Out::BringBack("before-reset-2026-12-20".into())), "{:?}", d.client.done);
    // the search finds the way, and over a match there is none
    d.menu.open(&mut d.ui, "options");
    d.say("search", What::Text("first day".into()));
    let there = |d: &Desk| d.menu.shown().part("main").is_some_and(|b| matches!(b, Body::Options(all) if all.iter().any(|e| &*d.menu.name_of(e.id) == "first-day")));
    assert!(there(&d));
    d.menu.world.over = Some(GameId::S2);
    assert!(!there(&d));
}

/// The parts of the page with the keys: with the first key at hand, and all of them in a list.
#[test]
fn parts_of_the_keys() {
    let mut d = desk(sample::full());
    d.show("controls");
    d.push(1, B::Down);
    d.push(1, B::Up);
    assert!(d.ui.texts().iter().any(|t| t.text.contains("Press it, then the new key")));
    let has = |d: &Desk, id: &str| d.ui.rect(id.into()).is_some();
    assert!(has(&d, "key:s4:control-0") && !has(&d, "key:s4:control-14"));
    d.say("group", What::Press);
    d.wait(0.3);
    assert!(d.at("choice:2").is_some() && d.ui.texts().iter().any(|t| &*t.text == "In menus"));
    d.click("choice:1");
    d.wait(0.3);
    assert!(!has(&d, "key:s4:control-0") && has(&d, "key:s4:control-14"));
}

/// Nobody waits, neither for a page nor for a letter.
#[test]
fn thousands_of_presets_are_quick() {
    let mut d = desk(sample::many());
    let mut slow = Vec::new();
    let mut time = |what: &str, d: &mut Desk, f: &dyn Fn(&mut Desk)| {
        // (the quickest of some: others work on this machine as well)
        let mut one = |_| {
            let begin = std::time::Instant::now();
            f(d);
            begin.elapsed().as_secs_f64() * 1000.0
        };
        let first = one(0);
        let best = (1..5).map(&mut one).fold(first, f64::min);
        println!("{what}: first {first:.1} ms, best {best:.1} ms");
        if best > 100.0 {
            slow.push(format!("{what}: {best} ms"));
        }
    };
    time("open the presets", &mut d, &|d| d.menu.open(&mut d.ui, "presets"));
    for text in ["z", "ze", "zeb", "zoom", "somebody"] {
        time(&format!("search {text}"), &mut d, &|d| {
            for t in ["", text] {
                d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "presets".into(), id: "search".into(), index: 0, what: What::Text(t.into()) });
            }
        });
    }
    time("a star", &mut d, &|d| {
        d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "presets".into(), id: "star".into(), index: 0, what: What::Press });
        d.menu.take();
    });
    time("open the options", &mut d, &|d| d.menu.open(&mut d.ui, "options"));
    time("choose a preset", &mut d, &|d| d.menu.open(&mut d.ui, "preset"));
    time("a frame", &mut d, &|d| _ = d.frame());
    assert!(slow.is_empty(), "{slow:?}");
}

/// Peoples are chosen from a list with their pictures.
#[test]
fn an_option_about_a_people() {
    let mut w = sample::full();
    w.preset = 0;
    let like = w.options.iter().find(|o| o.key == "hd").cloned().unwrap();
    let tribe = |game, number| Some(Tribe { game, number });
    let look = Opt {
        key: "look".into(),
        kind: OptKind::Choice(["Whoever fits", "Dark Tribe (IV)", "Asians (III)"].map(|n| Named::is(n, n)).to_vec()),
        presets: Some([0; 3]),
        restart: false,
        peoples: vec![None, tribe(GameId::S4, 3), tribe(GameId::S3, 2)],
        row: Vec::new(),
        ..like
    };
    w.options.insert(0, look);
    let mut d = desk(w);
    d.show("options");
    d.say("search", What::Text("opt-look".into()));
    assert!(d.reads("Whoever fits"));
    let value = |d: &Desk| d.menu.world.presets[d.menu.world.preset].values.get("look").copied();
    for n in [2, 1, 0] {
        d.click("opt:look");
        d.wait(0.3);
        let page = d.menu.shown();
        assert_eq!(page.kind.as_ref(), "options", "the list lies over the page");
        d.click(&format!("choice:{n}"));
        d.wait(0.3);
        assert_eq!(value(&d), (n != 0).then_some(n), "only what is not as usual is kept");
    }
    assert!(d.reads("Whoever fits") && !d.reads("Dark Tribe (IV)"));
}

#[test]
fn a_number_and_back() {
    let mut d = desk(sample::full());
    d.menu.world.preset = 2;
    d.show("numbers");
    d.say("subject:building:BUILDING_0", What::Press);
    d.say("stat:s0.health", What::Slide(250.0));
    let changed = |d: &Desk| d.menu.world.presets[d.menu.world.preset].numbers.get("s4").map_or(0, |c| c.0.len());
    assert_eq!((d.menu.world.preset, changed(&d)), (4, 1));
    // what few people look for is one step further, and there at once for whoever does
    let there = |d: &Desk, name: &str| matches!(d.menu.shown().part("main"), Some(Body::Options(o)) if o.iter().any(|e| e.id == name.into()));
    assert!(there(&d, "stat:s0.health") && !there(&d, "stat:s0.scatter"));
    d.say("numbers-more", What::Press);
    assert!(there(&d, "stat:s0.scatter") && there(&d, "stat:s0.can_swim"));
    d.say("numbers-more", What::Press);
    d.say("search", What::Text("scatter".into()));
    assert!(there(&d, "stat:s0.scatter") && there(&d, "numbers-more") && !there(&d, "stat:s0.strength"));
    d.say("search", What::Text(String::new()));
    // the list says where something was changed
    d.say("filter:show", What::Choose(1));
    let page = d.menu.shown();
    let Some(Body::Items(l)) = page.part("list") else { panic!("no list") };
    assert_eq!(l.items.len(), 1);
    // what it means, what may be typed, what it was
    d.say("stat:s0.health", What::More);
    assert!(d.ui.is_open("behind") && d.reads("From 1 to 10000") && d.reads("In the original: 100"));
    over(&mut d, "", What::Back);
    // exactly this number
    d.say("stat:s0.health", What::Slide(317.0));
    let stat = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(o)) = page.part("main") else { return None };
        o.iter().find(|e| e.id == "stat:s0.health".into()).map(|e| (e.changed, if let Value::Slider { v, .. } = e.value { v } else { 0.0 }))
    };
    assert_eq!(stat(&d), Some((true, 317.0)));
    // the button beside it takes only this one back
    d.say("back:s0.health", What::Press);
    assert_eq!((d.menu.shown().part("list").is_none(), changed(&d)), (true, 0), "nothing is changed any more");
    d.say("filter:show", What::Choose(0));
    d.say("stat:s0.health", What::Slide(250.0));
    other(&mut d, RESET);
    assert_eq!((stat(&d), changed(&d)), (Some((false, 100.0)), 0));
    // one tribe, all tribes
    d.say("tribe", What::Choose(2));
    d.say("stat:s0.cost.boards", What::Slide(7.0));
    d.say("tribe", What::Choose(0));
    d.say("stat:s0.cost.stone", What::Slide(9.0));
    let c = d.menu.world.presets[4].numbers["s4"].0.clone();
    assert_eq!(c.into_iter().collect::<Vec<_>>(), [("1/s0.cost.boards".to_string(), 7), ("s0.cost.stone".to_string(), 9)]);
    // a line for each tribe: that of all of them opens
    let lines = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(o)) = page.part("main") else { panic!("no numbers") };
        o.iter().map(|e| d.menu.name_of(e.id).to_string()).filter(|n| n.ends_with("s0.cost.boards")).collect::<Vec<_>>()
    };
    assert_eq!(lines(&d), ["open:s0.cost.boards"]);
    d.say("open:s0.cost.boards", What::Press);
    let open = lines(&d);
    assert_eq!(open[..4], ["open:s0.cost.boards", "stat:s0.cost.boards", "stat:0/s0.cost.boards", "stat:1/s0.cost.boards"]);
    d.say("stat:0/s0.cost.boards", What::Slide(5.0));
    let boards = |d: &Desk| d.menu.world.presets[4].numbers["s4"].0.iter().filter(|c| c.0.ends_with("boards")).map(|c| (c.0.clone(), *c.1)).collect::<Vec<_>>();
    assert_eq!(boards(&d), [("0/s0.cost.boards".to_string(), 5), ("1/s0.cost.boards".to_string(), 7)]);
    // the table behind it says what each has now, and had
    d.say("open:s0.cost.boards", What::More);
    assert!(d.ui.is_open("behind") && d.reads("Original") && d.reads("Now"));
    over(&mut d, "", What::Back);
    d.say("stat:s0.cost.boards", What::Slide(4.0));
    assert_eq!(boards(&d), [("s0.cost.boards".to_string(), 4)], "one for all takes the place of those of the tribes");
    d.say("open:s0.cost.boards", What::Press);
    other(&mut d, RESET_ALL);
    d.click("answer:1");
    assert_eq!(changed(&d), 0);
}

/// All tribes of a game in one table: what they do not have in common stands first, and a value
/// opens where it can be changed.
#[test]
fn tribes_side_by_side() {
    let mut d = desk(sample::full());
    d.menu.world.preset = 2;
    d.show("numbers");
    d.say("tribe", What::Choose(1));
    d.say("subject:building:BUILDING_3", What::Press);
    d.click("compare");
    assert_eq!(d.menu.page(), "compare");
    let table = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::People(p)) = page.part("people") else { panic!("no table") };
        let text = |c: &Cell| match c {
            Cell::Press { name, .. } | Cell::Number(name) | Cell::Note(name) => name.to_string(),
            _ => String::new(),
        };
        p.rows.iter().map(|r| (d.menu.name_of(r.id).to_string(), r.cells.iter().skip(1).map(text).collect::<Vec<_>>())).collect::<Vec<_>>()
    };
    let rows = table(&d);
    assert!(rows.iter().all(|r| r.1.len() == 5), "the Dark Tribe has numbers too");
    assert_eq!((rows[0].0.as_str(), &rows[0].1[..2]), ("line:s3.cost.boards", &["5".to_string(), "6".to_string()][..]));
    assert_eq!(rows.last().unwrap().1[..2], ["20 %", "20 %"], "one for all of them");
    // one tribe
    d.say("about:1/s3.cost.boards", What::Press);
    assert!(d.ui.is_open("behind") && d.reads("In the original: 6") && d.reads("From 0 to 50"));
    over(&mut d, "stat:1/s3.cost.boards", What::Slide(9.0));
    let own = |d: &Desk| d.menu.world.presets[d.menu.world.preset].numbers.get("s4").map(|c| c.0.clone().into_iter().collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!((own(&d), table(&d)[0].1[1].as_str()), (vec![("1/s3.cost.boards".to_string(), 9)], "9 (6)"));
    over(&mut d, "", What::Back);
    // one number all of them have, wherever somebody presses
    d.say("about:1/s3.health", What::Press);
    assert!(d.reads("All tribes"));
    over(&mut d, "stat:1/s3.health", What::Slide(120.0));
    assert!(own(&d).contains(&("s3.health".to_string(), 120)));
    over(&mut d, "", What::Back);
    // another building without going back; then the lines of each tribe, for whoever wants them
    d.say("subject:building:BUILDING_0", What::Press);
    assert_eq!(table(&d)[0].1[..2], ["2", "3"]);
    d.say("about:s0.cost.boards", What::Press);
    over(&mut d, "each:s0.cost.boards", What::Press);
    assert_eq!(d.menu.page(), "numbers");
    assert!(matches!(d.menu.shown().part("main"), Some(Body::Options(o)) if o.iter().any(|e| e.id == "stat:1/s0.cost.boards".into())));
    // in Settlers II all tribes have the same
    d.say("game", What::Choose(1));
    let page = d.menu.shown();
    let offered = matches!(page.part("act"), Some(Body::Items(l)) if l.items.iter().any(|i| i.id == wusel_ui::node::id("compare")));
    assert_eq!(offered, d.menu.world.numbers[1].stats.iter().any(|s| s.tribe.is_some()));
}

/// Many numbers in one go, but nobody has to guess what that does.
#[test]
fn several_numbers_at_once() {
    let mut d = desk(sample::full());
    d.menu.world.preset = 0;
    d.show("numbers");
    d.say("search", What::Text("woodcutter".into()));
    other(&mut d, SEVERAL_NUMBERS);
    assert!(d.ui.is_open("behind") && d.reads("Nothing changes yet"));
    over(&mut d, "several:percent", What::Slide(200.0));
    assert!(d.reads("This will change") && !d.reads("Nothing changes yet"));
    let own = |d: &Desk| d.menu.world.presets[d.menu.world.preset].numbers.get("s4").map_or(0, |c| c.0.len());
    assert_eq!(own(&d), 0, "not before somebody says so");
    over(&mut d, "several-do", What::Press);
    // all costs of all woodcutters, and nothing else
    assert!(own(&d) > 4);
    let page = d.menu.world.presets[d.menu.world.preset].numbers["s4"].clone();
    assert!(page.0.keys().all(|k| k.contains(".cost.")), "{page:?}");
}

/// From nothing to something friends can have, in four steps.
#[test]
fn a_balance_of_ones_own() {
    let mut d = desk(sample::full());
    d.menu.world.preset = 2;
    d.show("preset");
    let before = d.menu.world.presets.len();
    d.click("balance");
    assert_eq!((d.menu.page(), d.menu.world.presets.len()), ("balance", before), "nothing is made by looking");
    let type_in = |d: &mut Desk, line: &str, text: &str| {
        d.say(line, What::Press);
        d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "message".into(), id: "text".into(), index: 0, what: What::Text(text.into()) });
        d.click("answer:1");
    };
    type_in(&mut d, "balance:name", "Slow winter");
    type_in(&mut d, "balance:about", "Everything takes longer.");
    // the name comes first, and whoever sits here has made it, until they say something else
    let page = d.menu.shown();
    let Some(Body::Options(o)) = page.part("main") else { panic!("no lines") };
    assert_eq!(d.menu.name_of(o[0].id).to_string(), "balance:name");
    assert!(d.reads("Anna"));
    type_in(&mut d, "balance:author", "Anna and Ben");
    d.say("balance:picture", What::Choose(1));
    // recommended first, then the original
    d.say("balance:base", What::Choose(1));
    d.click("balance:next");
    let now = |d: &Desk| d.menu.world.presets[d.menu.world.preset].clone();
    let made = now(&d);
    assert_eq!((made.name.as_str(), made.description.as_str(), made.base, made.built_in), ("Slow winter", "Everything takes longer.", 0, false));
    assert_eq!(made.author, "Anna and Ben");
    assert!(made.unknown["picture"].as_str().unwrap().starts_with("s"));
    assert_eq!(d.menu.world.presets.len(), before + 1);
    // a group of numbers opens the page with all of them, showing only these; back is here
    d.say("part:costs", What::Press);
    assert_eq!(d.menu.page(), "numbers");
    let page = d.menu.shown();
    let Some(Body::Items(l)) = page.part("list") else { panic!("no list") };
    d.say(&d.menu.name_of(l.items[0].id).to_string(), What::Press);
    // (not the same for all tribes: its line is closed at first)
    d.say("open:s0.cost.stone", What::Press);
    d.say("stat:s0.cost.stone", What::Slide(9.0));
    d.say("", What::Back);
    assert_eq!((d.menu.page(), now(&d).numbers.len()), ("balance", 1));
    assert!(d.reads("1 changed"));
    d.click("balance:next");
    assert!(d.reads("Woodcutter"), "what is different, in words");
    // whoever comes back another day goes on with it
    d.menu.home(&mut d.ui);
    d.show("numbers");
    d.click("balance");
    assert_eq!((now(&d).id == made.id, d.menu.world.presets.len()), (true, before + 1));
    assert!(d.reads("Costs and building"));
    // the page with the numbers was open before the guide: it comes over it now, and back is the guide
    d.say("part:soldiers", What::Press);
    let page = d.menu.shown();
    let leads_on = matches!(page.part("act"), Some(Body::Items(l)) if l.items.iter().any(|i| i.id == wusel_ui::node::id("balance")));
    assert_eq!((d.menu.page(), leads_on), ("numbers", false));
    d.say("", What::Back);
    assert_eq!(d.menu.page(), "balance");
    d.say("balance:step", What::Choose(3));
    d.click("balance:share");
    assert_eq!(d.asked(|o| matches!(o, Out::Copy(_))), 1);
    // what somebody only changed has no name yet: it gets one first
    d.menu.world.preset = 2;
    d.menu.home(&mut d.ui);
    d.show("numbers");
    d.say("subject:building:BUILDING_0", What::Press);
    d.say("stat:s0.health", What::Slide(250.0));
    d.click("balance");
    assert!(d.menu.shown().part("main").is_some());
    type_in(&mut d, "balance:name", "Strong houses");
    assert_eq!((now(&d).name.as_str(), now(&d).numbers.len()), ("Strong houses", 1));
}

/// A balance that others made is a preset like any other: one takes it, changes a number, takes
/// that back, and finds an older version if somebody asks for it.
#[test]
fn a_balance_of_others() {
    use wusel_options::balances::{self, Family, KEY};
    let mut w = sample::many();
    w.preset = 2;
    let mut d = desk(w);
    let id = |d: &Desk| d.menu.world.presets[d.menu.world.preset].id.clone();
    let numbers = |d: &Desk| d.menu.world.presets[d.menu.world.preset].numbers.get("s4").cloned().unwrap_or_default().0;
    let ubo = balances::of("ubo").unwrap().0;
    let name = format!("Wusel (Preseason) {}", ubo.version);
    d.show("numbers");
    d.say("preset", What::Press);
    // one press away, and nothing else of others
    assert_eq!(rows(&d)[..3], ["Original".into(), "Wusel".into(), name.clone()]);
    assert!(rows(&d).iter().all(|n| !n.contains("vNext")), "what was only tried out is not offered: {:?}", rows(&d));
    assert!(rows(&d).iter().all(|n| !n.contains("Community")), "{:?}", rows(&d));
    d.click("preset:ubo");
    assert_eq!((id(&d).as_str(), numbers(&d).into_iter().collect::<Vec<_>>()), ("ubo", vec![(KEY.to_string(), ubo.number)]));
    assert_eq!(d.asked(|o| matches!(o, Out::UsePreset(p) if p == "ubo")), 1);
    // the numbers' page says whose they are, and shows them as the usual ones
    d.show("numbers");
    // (behind "More": what the preset is called says it, too)
    let says = |d: &mut Desk, of: &str| {
        d.click("other");
        assert!(d.reads(&format!("Balance: {of}")), "{of}");
        d.key(Key::Escape);
        d.wait(0.4);
    };
    says(&mut d, &name);
    d.click("other");
    assert!(d.at("choice:1").is_some() && d.at("choice:2").is_none(), "nothing of one's own yet: several at once, and the balance");
    d.key(Key::Escape);
    d.wait(0.4);
    // a change makes a copy that knows where it comes from
    d.say("subject:building:BUILDING_0", What::Press);
    d.say("stat:s0.health", What::Slide(250.0));
    assert_eq!((id(&d).as_str(), numbers(&d).len(), numbers(&d)[KEY], numbers(&d)["s0.health"]), ("changed-ubo", 2, ubo.number, 250));
    says(&mut d, &name);
    assert!(d.reads(&format!("Balance: {name}")), "the page itself says whose it is");
    other(&mut d, RESET_ALL);
    d.click("answer:1");
    assert_eq!(numbers(&d).into_iter().collect::<Vec<_>>(), [(KEY.to_string(), ubo.number)], "the balance stays");
    // another one at the same place, and none
    other(&mut d, 1);
    assert!(d.at("choice:1").is_some() && d.at("choice:2").is_none(), "there is one, and the original below it");
    d.click("choice:1");
    assert!(!numbers(&d).contains_key(KEY));
    says(&mut d, "Original (History Edition, with multiplayer bows)");
    other(&mut d, 1);
    d.click("choice:0");
    assert_eq!(numbers(&d)[KEY], ubo.number);
    // every version is behind a tab of its own, and a search finds it from anywhere
    d.show("presets");
    let all = balances::versions().count();
    let tab = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Pick(p)) = page.part("tabs") else { panic!("no tabs") };
        p.names.iter().position(|n| **n == *"All versions").expect("no tab for the versions")
    };
    let at = tab(&d);
    d.say("which", What::Choose(at));
    assert_eq!(rows(&d).len(), all + 1, "and the original");
    d.say("which", What::Choose(0));
    let first = wusel_options::balances::versions().filter(|p| balances::of(&p.id).unwrap().0.family == Family::Ubo).last().unwrap();
    d.say("search", What::Text(format!("ubo {}", balances::of(&first.id).unwrap().0.date)));
    assert!(!rows(&d).is_empty() && rows(&d).iter().all(|n| n.contains("Wusel (Preseason)")), "{:?}", rows(&d));
    d.show("numbers");
    d.say("preset", What::Press);
    d.click("all-presets");
    d.say("which", What::Choose(0));
    d.say("search", What::Text(balances::of(&first.id).unwrap().0.date.clone()));
    d.click(&format!("preset:{}", first.id));
    assert_eq!(id(&d), first.id);
    // what counts is at hand, also if it is one of the many older ones
    d.show("numbers");
    d.say("preset", What::Press);
    assert!(rows(&d).iter().any(|n| n.contains("Wusel (Preseason)")), "{:?}", rows(&d));
}

/// A number that somebody changed on top of a balance is not as in that balance, whatever the game
/// itself has.
#[test]
fn a_number_is_compared_with_its_balance() {
    use wusel_options::balances::{KEY, of};
    let ubo = of("ubo").unwrap().0;
    let mut w = sample::many();
    let stats = &mut w.numbers.iter_mut().find(|n| n.tag == "s4").unwrap().stats;
    let mut view = stats.iter().find(|s| s.name == "s2.health").unwrap().clone();
    (view.name, view.original) = ("axewarrior1.view".into(), 40);
    let usual = ubo.changes.value(&view);
    assert_ne!(usual, view.original);
    stats.push(view);
    let numbers = wusel_stats::Changes([(KEY.to_string(), ubo.number), ("axewarrior1.view".to_string(), 40)].into());
    w.presets.push(Preset { id: "mine".into(), name: "Mine".into(), base: 2, numbers: [("s4".to_string(), numbers)].into(), ..Preset::default() });
    w.preset = 2;
    let mut d = desk(w);
    d.show("presets");
    d.click("preset:mine");
    let page = d.menu.shown();
    let Some(Body::Story { text, .. }) = page.part("story") else { panic!("no story") };
    assert!(text.contains(&format!("{usual} → *40*")), "{text}");
    assert!(!text.contains("Original"), "the balance is what it was made from: {text}");
}

/// Whoever points with a mouse sees what they are at: what can be pressed there answers, and nothing
/// has a frame around it, least of all a row of tabs. With a controller or keys the frame is there,
/// until the mouse moves again.
#[test]
fn only_buttons_and_keys_have_a_frame() {
    for skin in ["paper", "night"] {
        let mut d = Desk::new(skin, "en", HD, sample::many());
        for kind in ["start", "free", "maps", "campaigns", "options", "presets", "saves", "online", "help", "numbers"] {
            d.show(kind);
            d.wait(0.5);
            for (n, y) in (20..1080).step_by(53).enumerate() {
                for x in (n * 37 % 90 + 10..1920).step_by(90) {
                    d.cursor(x as f32, y as f32);
                    d.wait(0.02);
                    assert_eq!(d.ui.ringed(), [], "{skin} {kind} at {x}, {y}");
                }
            }
        }
        d.show("options");
        d.wait(0.5);
        d.key(Key::ArrowDown);
        d.wait(0.3);
        assert_eq!(d.ui.ringed().len(), 1, "{skin}: keys show where one is");
        d.cursor(700.0, 500.0);
        d.cursor(900.0, 560.0);
        d.wait(0.3);
        assert_eq!(d.ui.ringed(), [], "{skin}: the mouse has moved");
    }
}

/// Whoever goes through a list finds every button where it was, however much there is to say about
/// each, in every look.
#[test]
fn nothing_beside_a_list_moves() {
    let mut wrong = Vec::new();
    for look in looks::LOOKS {
        for screen in [HD, Screen::new(1366.0, 768.0), Screen::new(2560.0, 1440.0)] {
            let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::many());
            looks::wear(&mut d, look, "en");
            // one map has much to say, one nothing
            let maps: Vec<PathBuf> = d.menu.world.maps.iter().filter_map(|m| m.path().map(PathBuf::from)).collect();
            for (n, path) in maps.iter().enumerate() {
                let title = if n % 3 == 0 { "A valley with a name that is a good deal longer than that of all the others" } else { "" };
                let text = if n % 2 == 0 { "The river has two arms, and whoever holds the bridge holds the land. ".repeat(40) } else { String::new() };
                d.menu.described(&mut d.ui, path, Some(wusel_catalog::Description { title: title.into(), text, tips: String::new() }));
            }
            for kind in ["maps", "saves", "replays", "presets", "plans"] {
                d.show(kind);
                d.wait(0.5);
                let page = d.menu.shown();
                let Some(Body::Items(list)) = page.part("list") else { continue };
                let mut first: Option<Vec<(String, wusel_ui::geom::Rect)>> = None;
                for i in list.items.iter().skip(1).take(6) {
                    let name = d.menu.name_of(i.id).to_string();
                    d.say(&name, What::Press);
                    d.wait(0.5);
                    if d.menu.page() != kind {
                        break;
                    }
                    let of = |b: Option<&Body>| if let Some(Body::Items(l)) = b { l.items.iter().map(|i| i.id).collect() } else { Vec::new() };
                    let now = d.menu.shown();
                    let mut ids: Vec<_> = of(now.part("act"));
                    ids.extend(of(now.part("more")));
                    ids.extend(["behind:filter", "behind:*", "behind:act", "behind:more"].map(id));
                    let places: Vec<_> = ids.into_iter().filter_map(|i| Some((d.menu.name_of(i).to_string(), d.ui.rect(i)?))).collect();
                    match &first {
                        None => first = Some(places),
                        Some(f) if *f != places => {
                            wrong.push(format!("{look} {} × {} {kind}, {name}: {places:?} instead of {f:?}", screen.w, screen.h));
                            break;
                        }
                        Some(_) => {}
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Whoever has many to choose between presses the name and sees all of them, on a page and in a
/// sheet over it; with few of them there are only the arrows.
#[test]
fn a_long_choice_opens_a_list() {
    let mut d = desk(sample::many());
    // over the page: the filters of the maps
    d.show("maps");
    d.wait(0.3);
    d.click("behind:filter");
    d.wait(0.3);
    let at = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("filter") else { panic!("no filters") };
        let Some(Value::Choice { at, .. }) = all.iter().find(|e| e.id == id("filter:players")).map(|e| e.value.clone()) else { panic!("no choice") };
        at
    };
    assert_eq!(at(&d), 0);
    d.click("filter:players");
    let list = id("choose").at(0);
    assert!(d.ui.is_open(list) && d.ui.is_open("behind"), "the list lies over the filters");
    d.say_on(list, "choice:4", What::Press);
    assert!(!d.ui.is_open(list) && d.ui.is_open("behind") && at(&d) == 4);
    // on the page itself, wherever there is one
    let mut seen = 0;
    for kind in ["free", "generator", "duel", "options", "presets", "editor", "numbers"] {
        d.show(kind);
        d.wait(0.3);
        let page = d.menu.shown();
        let few = page.parts.iter().flat_map(|p| if let Body::Options(all) = &p.body { all.to_vec() } else { Vec::new() });
        for e in few {
            if let Value::Choice { names, .. } = &e.value {
                assert!(names.len() <= 4 || page.opens.contains(&e.id), "{kind}: {}", e.name);
                // (beside the players of a match they are buttons where there is little room)
                assert!(names.len() > 4 || kind == "free" || !page.lists.contains(&e.id), "{kind}: {}", e.name);
                seen += usize::from(page.lists.contains(&e.id));
            }
        }
    }
    assert!(seen > 0);
}

/// The list of maps begins with the one played last, otherwise with a small one for two that is won
/// as usual; whoever searches is at the first that is found.
#[test]
fn a_map_that_fits_is_chosen_first() {
    let chosen = |d: &Desk| match d.menu.shown().part("list") {
        Some(Body::Items(l)) => (l.chosen, l.items[l.chosen.expect("a map")].id),
        _ => panic!("no list"),
    };
    let row = |m: &wusel_catalog::MapEntry| id(&format!("map:{}", m.path().unwrap().display()));
    let mut w = sample::many();
    w.last_map = None;
    let maps = w.maps.clone();
    let mut d = desk(w);
    d.show("maps");
    d.wait(0.5);
    let (at, first) = chosen(&d);
    let m = maps.iter().find(|m| row(m) == first).expect("a map").clone();
    assert!(m.players == 2 && !m.asks && !m.single_player && !m.own && m.needs.is_none(), "{m:?}");
    let like = |o: &&wusel_catalog::MapEntry| o.game == m.game && o.players == 2 && !o.asks && !o.single_player && !o.own && o.needs.is_none();
    assert!(maps.iter().filter(like).all(|o| o.extent() >= m.extent()));
    assert!(at.is_some_and(|n| n > 0), "not the first of the alphabet");
    assert!(d.ui.places().iter().any(|p| p.0 == first), "and it can be seen");
    // their own choice counts, whatever comes in meanwhile
    let other = maps.iter().find(|o| o.players == 4 && o.needs.is_none()).unwrap().clone();
    d.say(&format!("map:{}", other.path().unwrap().display()), What::Press);
    d.menu.refresh(&mut d.ui);
    assert_eq!(chosen(&d).1, row(&other));
    // the last one played
    let mut w = sample::many();
    w.last_map = other.path().map(Into::into);
    let mut d = desk(w);
    d.show("maps");
    assert_eq!(chosen(&d).1, row(&other));
    d.say("search", What::Text("valley".into()));
    assert_eq!(chosen(&d).0, Some(0));
}

/// The columns of the maps say what they are, and sort the list.
#[test]
fn the_heads_of_the_maps_sort_them() {
    let mut d = desk(sample::many());
    d.show("maps");
    d.wait(0.3);
    let players = |d: &Desk| match d.menu.shown().part("list") {
        Some(Body::Items(l)) => l.items.iter().map(|i| i.cells[0].parse::<u32>().unwrap()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let by_name = players(&d);
    d.click("sort:players");
    let sorted = players(&d);
    assert!(sorted.is_sorted_by(|a, b| a >= b) && sorted != by_name, "{sorted:?}");
    d.click("sort:players");
    assert_eq!(players(&d), by_name, "once more: by name");
}

/// All five tribes stand side by side on a screen held upright too: the names go above the values.
#[test]
fn five_tribes_are_compared_on_a_screen_held_upright() {
    for language in ["en", "de", "fr", "es", "ru", "zh-Hans", "pl"] {
        for screen in [Screen::new(1080.0, 2400.0).touched(15.7), Screen::new(1600.0, 2560.0).touched(10.4)] {
            let mut d = Desk::new("paper", language, screen, sample::many());
            d.show("compare");
            d.wait(0.5);
            // (the look made for these tests has no room for a long title of the page; the village's own
            // tests look at the whole page in all languages)
            if language == "en" {
                assert_eq!(d.ui.problems(), Vec::<String>::new());
            }
            let page = d.menu.shown();
            let Some(Body::People(p)) = page.part("people") else { panic!("no table") };
            assert_eq!(p.columns.len(), 6);
            for c in &p.columns[1..] {
                let there = d.ui.texts().iter().any(|t| t.text == c.title && t.fits && t.at.x >= 0.0 && t.at.right() <= screen.w);
                assert!(there, "{language}: {} is not there", c.title);
            }
        }
    }
}

/// An option can give a game other usual numbers: the page shows them as such, and what is
/// changed lies on top.
#[test]
fn an_option_brings_its_own_numbers() {
    let mut w = sample::full();
    let mut base = wusel_stats::Changes::default();
    base.0.insert("s0.health".into(), 130);
    w.numbers.iter_mut().find(|n| n.tag == "s4").unwrap().bases = vec![("carriers".into(), base)];
    let mut d = desk(w);
    let health = |d: &mut Desk, preset: usize| {
        d.menu.world.preset = preset;
        d.show("numbers");
        d.say("subject:building:BUILDING_0", What::Press);
        d.wait(0.1);
        let page = d.menu.shown();
        let Some(Body::Options(o)) = page.part("main") else { panic!("no numbers") };
        let entry = o.iter().find(|e| e.id == "stat:s0.health".into()).unwrap();
        (entry.changed, if let Value::Slider { v, .. } = entry.value { v } else { 0.0 })
    };
    // off, on, and off again
    assert_eq!(health(&mut d, 0), (false, 100.0));
    assert_eq!(health(&mut d, 2), (false, 130.0));
    assert_eq!(health(&mut d, 0), (false, 100.0));
    assert_eq!(health(&mut d, 2), (false, 130.0));
    d.say("stat:s0.health", What::More);
    assert!(d.reads("With the options in use: 130") && !d.reads("In the original: 1"));
    over(&mut d, "", What::Back);
    // the original's value is a change here
    d.say("stat:s0.health", What::Slide(100.0));
    let c = d.menu.world.presets[d.menu.world.preset].numbers["s4"].0.clone();
    assert_eq!(c.into_iter().collect::<Vec<_>>(), [("s0.health".to_string(), 100)]);
    other(&mut d, RESET);
    let own = d.menu.world.preset;
    assert_eq!(health(&mut d, own), (false, 130.0));
}

/// The page of those who play here, opened with the only controller, with games and without any: it
/// can be used and left with that controller at once.
#[test]
fn the_page_of_players_obeys_who_opened_it() {
    for world in [sample::empty(), sample::full()] {
        let mut w = world;
        w.people.clear();
        let mut d = Desk::new("paper", "en", screens()[1].1, w);
        d.plug_pad(1);
        d.wait(0.2);
        d.show("start");
        d.push(1, B::Down);
        d.show("people");
        assert_eq!(d.asked(|o| *o == Out::Joining(true)), 1);
        let mut out = Vec::new();
        d.input.seats.invite(&d.input.devices, &mut out);
        assert_eq!(out.len(), 1, "{out:?}");
        d.wait(0.2);
        d.push(1, B::Down);
        d.hold(1, B::West, 1.0);
        d.wait(0.5);
        assert_ne!(d.menu.page(), "people", "on to the match");
        d.show("people");
        d.push(1, B::East);
        d.wait(0.5);
        assert_ne!(d.menu.page(), "people", "back");
    }
}

#[test]
fn four_at_one_screen() {
    let mut w = sample::full();
    w.people.clear();
    let mut d = Desk::new("paper", "en", HD, w);
    d.input.seats.single = false;
    d.input.seats.open = true;
    for n in 1..=4 {
        d.plug_pad(n);
    }
    d.wait(0.2);
    d.show("people");
    assert_eq!(d.asked(|o| *o == Out::Joining(true)), 1);
    for n in 1..=4 {
        d.push(n, B::South);
        d.wait(0.1);
    }
    assert_eq!(d.menu.world.people.len(), 4, "{:?}", d.menu.world.people);
    let s = d.menu.world.setup.clone().expect("a map is there for them");
    assert_eq!(s.people.len(), 4);
    // the third one chooses a tribe, the others stay where they are
    let place = s.person(0, 2).and_then(|p| p.place).expect("a place");
    // the first push after joining shows where they are
    d.push(3, B::Up);
    d.ui.focus(2, format!("tribe:{place}").as_str(), 0);
    d.wait(0.2);
    d.push(3, B::South);
    d.wait(0.4);
    assert!(d.ui.is_open(wusel_ui::node::id("choose").at(2)));
    d.push(3, B::Down);
    d.push(3, B::South);
    d.wait(0.4);
    assert!(d.menu.world.setup.as_ref().unwrap().place(place).unwrap().tribe.is_some());
    d.hold(1, B::West, 1.0);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "free");
}

#[test]
fn egyptians_with_the_economy_of_the_trojans() {
    use wusel_match::{GameId, setup::Tribe};
    let mut d = desk(sample::full());
    d.show("maps");
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S4 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    assert_eq!(d.menu.page(), "free");
    d.wait(0.5);
    let place = |d: &Desk, n: u8| d.menu.world.setup.as_ref().unwrap().place(n).unwrap().clone();
    let own = d.menu.world.setup.as_ref().unwrap().person(0, 0).and_then(|p| p.place).expect("a place");
    let (s3, s4) = (|number| Tribe { game: GameId::S3, number }, |number| Tribe { game: GameId::S4, number });
    // at first only the tribes of the map's game are there, and one line for all others
    d.click(&format!("tribe:{own}"));
    d.wait(0.4);
    assert!(!d.reads("Only other pictures …") && d.reads("Tribes from other games"));
    d.ui.focus(0, "foreign", 0);
    d.wait(0.6);
    d.click("foreign");
    d.wait(0.4);
    // the list stays open, is longer now, and nothing of the match is lost
    assert!(d.at("foreign").is_some() && d.ui.is_open(id("choose").at(0)));
    assert!(d.menu.page() == "free" && d.menu.world.setup.as_ref().is_some_and(|s| s.person(0, 0).and_then(|p| p.place) == Some(own)));
    assert_eq!(d.asked(|o| matches!(o, Out::Set { key, value: 1 } if key == "guests")), 1);
    d.key(Key::Escape);
    d.wait(0.4);
    // among all other rules it is a line of its own, by the same name; it is no rule of the match
    let rules = d.menu.world.setup.as_ref().unwrap().options.clone();
    d.say("more-rules", What::Press);
    assert!(other_rules(&d).contains(&"Tribes from other games".to_string()), "{:?}", other_rules(&d));
    d.say("opt:guests", What::Switch(false));
    assert_eq!(d.asked(|o| matches!(o, Out::Set { key, value: 0 } if key == "guests")), 1);
    d.say("opt:guests", What::Switch(true));
    assert_eq!(d.menu.world.setup.as_ref().map(|s| s.options.iter().any(|o| o.0 == "guests")), Some(false));
    assert_eq!(d.menu.world.setup.as_ref().unwrap().options.len(), rules.len());
    d.key(Key::Escape);
    d.wait(0.5);
    assert!(!rules_said(&d).contains("Own"), "{}", rules_said(&d));
    // they stand below the tribes of the map's game, each with the economy it usually has
    let s = d.menu.world.setup.clone().unwrap();
    let first = 1 + s.all_tribes(own).len();
    let egyptians = s.guises(own).iter().position(|g| *g == (s3(1), s4(4))).expect("Egyptians");
    d.click(&format!("tribe:{own}"));
    d.wait(0.4);
    // (folded to one line, as few want them)
    assert!(d.at(format!("choice:{}", first + egyptians).as_str()).is_none());
    d.ui.focus(0, "tribes-pictures", 0);
    d.wait(0.6);
    d.click("tribes-pictures");
    d.wait(0.4);
    // (the list is longer than its window)
    d.ui.focus(0, format!("choice:{}", first + egyptians).as_str(), 0);
    d.wait(0.6);
    let texts = |d: &Desk| d.ui.texts().iter().map(|t| t.text.to_string()).collect::<Vec<_>>();
    assert!(d.reads("look like Egyptians"), "{:?}", texts(&d));
    d.click(&format!("choice:{}", first + egyptians));
    assert_eq!((place(&d, own).tribe, place(&d, own).guise), (Some(s4(4)), Some(s3(1))));
    d.wait(0.4);
    assert!(d.reads("IV Trojans") && d.reads("look like Egyptians"), "{:?}", texts(&d));
    // now there is a line for every economy they can have
    d.click(&format!("tribe:{own}"));
    d.wait(0.4);
    let variants = d.menu.world.setup.as_ref().unwrap().variants(own, s3(1));
    let vikings = variants.iter().position(|v| *v == s4(1)).expect("Vikings");
    d.click(&format!("choice:{}", first + egyptians + vikings));
    assert_eq!((place(&d, own).tribe, place(&d, own).guise), (Some(s4(1)), Some(s3(1))));
    // a computer player is arranged on its own page
    let other = if own == 1 { 2 } else { 1 };
    d.click(&format!("who:{other}"));
    d.wait(0.4);
    d.click("ai:s4@2");
    let s = d.menu.world.setup.clone().unwrap();
    d.click("tribes-pictures");
    let amazons = s.guises(other).iter().position(|g| g.0 == s3(3)).expect("Amazons");
    d.click(&format!("its-tribe:{}", 1 + s.all_tribes(other).len() + amazons));
    assert_eq!((place(&d, other).tribe, place(&d, other).guise), (Some(s4(1)), Some(s3(3))));
    d.push(1, B::East);
    d.click("begin");
    let s = started(&d).expect("a match has begun");
    assert_eq!((s.place(own).unwrap().guise, s.place(other).unwrap().guise), (Some(s3(1)), Some(s3(3))));
}

/// With the option "More tribes" the Egyptians are a tribe of Settlers IV like its own.
#[test]
fn egyptians_by_their_own_rules() {
    use wusel_match::{GameId, setup::Tribe};
    let mut world = sample::full();
    world.options.iter_mut().filter(|o| o.key == "guests").for_each(|o| o.value = 1);
    let mut d = desk(world);
    d.show("maps");
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S4 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    assert_eq!(d.menu.page(), "free");
    d.menu.world.setup.as_mut().unwrap().set_options(vec![("more_tribes".into(), 1)]);
    d.wait(0.5);
    let own = d.menu.world.setup.as_ref().unwrap().person(0, 0).and_then(|p| p.place).expect("a place");
    let egyptians = Tribe { game: GameId::S4, number: 5 };
    let at = listed(d.menu.world.setup.as_ref().unwrap(), own).iter().position(|t| *t == egyptians).expect("Egyptians");
    d.click(&format!("tribe:{own}"));
    d.wait(0.4);
    // (the list begins with chance, and is longer than its window)
    d.ui.focus(0, format!("choice:{}", 1 + at).as_str(), 0);
    d.wait(0.6);
    d.click(&format!("choice:{}", 1 + at));
    d.wait(0.4);
    let place = d.menu.world.setup.as_ref().unwrap().place(own).unwrap().clone();
    assert_eq!((place.tribe, place.guise), (Some(egyptians), None));
    assert!(d.reads("Egyptians"), "{:?}", d.ui.texts().iter().map(|t| t.text.to_string()).collect::<Vec<_>>());
    d.click("begin");
    assert_eq!(started(&d).expect("a match has begun").place(own).unwrap().tribe, Some(egyptians));
}

/// The first match of all is on a map of the game itself: among those people make are smaller ones
/// where nothing can be built.
#[test]
fn the_first_map_is_the_games_own() {
    let mut w = sample::full();
    (w.setup, w.last_map, w.memory.now) = (None, None, None);
    let little = |m: &wusel_catalog::MapEntry| !m.single_player && m.needs.is_none() && (2..=4).contains(&m.players);
    let n = w.maps.iter().position(|m| m.game == GameId::S4 && little(m)).unwrap();
    let trick = wusel_catalog::MapEntry { what: wusel_catalog::What::File("/maps/s4/trick.map".into()), players: 4, width: 32, height: 32, own: true, ..w.maps[n].clone() };
    w.maps.insert(0, trick);
    let mut d = desk(w);
    d.show("free");
    let asked = d.client.done.iter().find_map(|o| match o {
        Out::OpenMap { path, .. } => Some(path.clone()),
        _ => None,
    });
    let path = asked.expect("a map is asked for");
    let map = d.menu.world.maps.iter().find(|m| m.path() == Some(&path)).unwrap();
    assert!(!map.own && little(map), "{map:?}");
}

#[test]
fn a_map_from_the_community() {
    let mut d = desk(sample::full());
    d.show("library");
    let of = |d: &Desk, id: &str| d.menu.world.library.iter().position(|o| o.id == id).unwrap();
    assert_eq!(d.asked(|o| *o == Out::Offers(false)), 1);
    // what is chosen has the button of the page
    d.choose("item:sample/0");
    d.click("download");
    assert_eq!(d.asked(|o| *o == Out::Download("sample/0".into())), 1);
    let n = of(&d, "sample/0");
    assert_eq!(d.menu.world.library[n].state, OfferState::Loading(0.0));
    // it is there: play it, though the list of maps does not know it yet
    d.menu.world.library[n].state = OfferState::Here { map: Some("/new.map".into()), newer: false, own: false };
    d.menu.refresh(&mut d.ui);
    d.click("play");
    assert_eq!(d.menu.page(), "free");
    assert_eq!(d.asked(|o| matches!(o, Out::OpenMap { path, .. } if *path == PathBuf::from("/new.map"))), 1);
    // it could not be read: that is said, and the menu goes on
    assert!(d.ui.is_open("message"));
    d.click("answer:0");
    d.push(1, B::East);
    d.wait(0.3);
    // one that nobody has allowed us to load
    d.choose("item:sample/4");
    let page = d.menu.shown();
    let Some(Body::Items(act)) = page.part("act") else { panic!() };
    assert!(act.items.iter().all(|i| i.id != "download".into()));
    assert_eq!(act.items[0].id, "page".into());
    d.click("page");
    assert_eq!(d.asked(|o| *o == Out::Web("https://maps.example/4".into())), 1);
    // that is open in the browser now: next they have the file, and it is from there
    let page = d.menu.shown();
    let Some(Body::Items(act)) = page.part("act") else { panic!() };
    assert_eq!(act.items[0].id, "downloads".into());
    assert_eq!(d.menu.hand_for().as_deref(), Some("archive"));
    d.say("file", What::Press);
    assert_eq!(d.asked(|o| *o == Out::ChooseFile(Some("archive".into()))), 1);
    // all maps of the collection at once
    d.say("collection", What::Press);
    assert_eq!(d.asked(|o| *o == Out::Web("https://archive.example/".into())), 1);
    d.click("downloads");
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::LookInDownloads)), ("sources", 1));
}

/// Models for a game are no game: without this they would be offered as the files somebody plays it
/// from, and "Play" would lead to a page that has nothing of them.
#[test]
fn pictures_for_a_game_are_not_its_files() {
    let models = |state| Offer {
        id: "s1/own-models/wild".into(),
        kind: OfferKind::Pictures,
        title: "Trees and stones".into(),
        authors: vec!["A. Painter".into()],
        tag: "s1".into(),
        press: true,
        bytes: 34 << 20,
        state,
        ..Offer::default()
    };
    let has = |d: &Desk, part: &str, name: &str| match d.menu.shown().part(part) {
        Some(Body::Items(i)) => i.items.iter().any(|i| i.id == name.into()),
        _ => panic!("no {part}"),
    };
    let mut d = desk(World { library: vec![models(OfferState::Away)], ..sample::full() });
    // the page about the games' own files does not offer them
    d.show("files");
    d.say("folder:s1", What::Press);
    assert!(!has(&d, "act", "get") && !d.reads("A. Painter"));
    // the library does
    d.show("library");
    d.choose("item:s1/own-models/wild");
    assert!(has(&d, "act", "download") && d.reads("A. Painter"));
    // they are here: they can be removed and not played, and a press on the row does nothing
    d.menu.world.library = vec![models(OfferState::Here { map: None, newer: false, own: false })];
    d.menu.refresh(&mut d.ui);
    assert!(has(&d, "act", "remove") && !has(&d, "act", "play"));
    d.say("item:s1/own-models/wild", What::Press);
    assert_eq!(d.menu.page(), "library");
    // and who made them is thanked, also when somebody has brought them along
    d.menu.world.library = vec![models(OfferState::Here { map: None, newer: false, own: true })];
    d.show("credits");
    assert!(has(&d, "list", "credit:s1/own-models/wild"));
}

/// Collections come in groups: they stand in the list like folders, until somebody looks for something.
#[test]
fn groups_of_maps() {
    let mut d = desk(sample::full());
    d.show("library");
    let rows = |d: &Desk| {
        let Some(Body::Items(list)) = d.menu.shown().part("list").cloned() else { panic!("no list") };
        list.items.iter().map(|i| i.name.to_string()).collect::<Vec<_>>()
    };
    // the title, and what is said about it
    let story = |d: &Desk| match d.menu.shown().part("story") {
        Some(Body::Story { title, text, .. }) => (title.to_string(), text.to_string()),
        _ => Default::default(),
    };
    let all = d.menu.world.library.clone();
    let of = |group: &str| all.iter().filter(|o| o.group == group).count();
    let top = rows(&d);
    assert_eq!(top[..3], ["Duels", "For patient builders", "Islands and ships"]);
    assert_eq!(top.len(), 3 + of(""));
    let (title, text) = story(&d);
    assert!(title == "Duels" && text.contains(&format!("{} maps", of("Duels"))) && text.contains("C. Collector"), "{title}: {text}");
    d.click("open-group");
    assert_eq!(rows(&d).len(), 1 + of("Duels"));
    // at its first map, and one step back are the groups
    let first = all.iter().find(|o| o.group == "Duels").unwrap();
    assert_eq!(story(&d).0, first.title);
    d.say("", What::Back);
    assert_eq!((d.menu.page(), rows(&d), story(&d).0), ("library", top.clone(), "Duels".into()));
    // a press on the row does the same, and the first row leads back
    d.say("folder:Islands and ships", What::Press);
    assert_eq!(rows(&d).len(), 1 + of("Islands and ships"));
    d.say("folder:", What::Press);
    assert_eq!(rows(&d), top);
    // whoever looks for something finds it in every group
    d.say("filter:special", What::Choose(3));
    assert_eq!(rows(&d).len(), all.iter().filter(|o| o.random).count());
    d.say("filter:special", What::Choose(2));
    assert_eq!(rows(&d).len(), all.iter().filter(|o| o.scripted).count());
    d.say("filter:special", What::Choose(0));
    d.say("filter:players", What::Choose(2));
    assert_eq!(rows(&d).len(), all.iter().filter(|o| o.players == 2).count());
    d.say("filter:players", What::Choose(0));
    d.say("filter:size", What::Choose(1));
    assert_eq!(rows(&d).len(), all.iter().filter(|o| o.class == Some(wusel_catalog::SizeClass::Small)).count());
    d.say("filter:size", What::Choose(0));
    d.say("search", What::Text("duels bay".into()));
    assert_eq!(rows(&d).len(), all.iter().filter(|o| o.group == "Duels" && o.title.contains("Bay")).count());
    d.say("search", What::Text(String::new()));
    d.click("again");
    assert_eq!(d.asked(|o| *o == Out::Offers(true)), 1);
    // the same file is here under another name
    let n = d.menu.world.library.iter().position(|o| o.id == "sample/0").unwrap();
    d.menu.world.library[n].state = OfferState::Here { map: Some("/maps/what I call it.map".into()), newer: false, own: true };
    d.menu.refresh(&mut d.ui);
    d.choose("item:sample/0");
    assert!(story(&d).1.contains("what I call it.map"), "{:?}", story(&d));
    // a list without anything special has no filter for it
    let filters = |d: &Desk| match d.menu.shown().part("filter") {
        Some(Body::Options(all)) => all.iter().map(|e| e.id).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert_eq!(filters(&d).len(), 5);
    d.menu.world.library.retain(|o| !o.scripted && !o.random && !o.single_player);
    d.menu.refresh(&mut d.ui);
    assert!(filters(&d).len() == 4 && !filters(&d).contains(&"filter:special".into()));
}

/// All maps of a group with one press: those that may be loaded and are not here.
#[test]
fn a_whole_group() {
    let mut d = desk(sample::full());
    d.show("library");
    let ids = |d: &Desk, fits: &dyn Fn(&Offer) -> bool| {
        let of = d.menu.world.library.iter().filter(|o| o.group == "Duels" && fits(o));
        of.map(|o| o.id.clone()).collect::<Vec<_>>()
    };
    let to_load = ids(&d, &|o| o.press && matches!(o.state, OfferState::Away | OfferState::Failed(_)));
    let on_page = ids(&d, &|o| o.state == OfferState::Linked);
    let there = ids(&d, &|o| matches!(o.state, OfferState::Here { .. }));
    assert!(to_load.len() > 1 && !on_page.is_empty() && !there.is_empty());
    d.click("download-all");
    assert_eq!(d.asked(|o| matches!(o, Out::Download(_))), to_load.len());
    assert!(to_load.iter().all(|id| d.asked(|o| *o == Out::Download(id.clone())) == 1));
    assert_eq!(ids(&d, &|o| o.state == OfferState::Loading(0.0)), to_load);
    assert_eq!((ids(&d, &|o| o.state == OfferState::Linked), ids(&d, &|o| matches!(o.state, OfferState::Here { .. }))), (on_page, there));
    // and the same button stops it
    d.click("stop-all");
    assert_eq!(d.asked(|o| matches!(o, Out::StopDownload(_))), to_load.len());
}

/// The list of the community comes from the web while somebody is at the page already.
#[test]
fn maps_that_arrive_later() {
    let mut d = desk(sample::full());
    let all = std::mem::take(&mut d.menu.world.library);
    d.menu.world.library = all.iter().filter(|o| o.group.is_empty()).take(1).cloned().collect();
    d.show("library");
    d.ui.focus(0, "library-list", 0);
    d.wait(0.3);
    let at = |d: &mut Desk| d.ui.focused(0).map(|s| (s.id, s.index));
    let list = wusel_ui::node::id("library-list");
    assert_eq!(at(&mut d), Some((list, 0)));
    // whoever has just come sees the top of it
    d.menu.set_library(&mut d.ui, all.clone());
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert_eq!(at(&mut d), Some((list, 0)));
    let title = |d: &Desk| match d.menu.shown().part("story") {
        Some(Body::Story { title, .. }) => title.to_string(),
        _ => String::new(),
    };
    assert_eq!(title(&d), "Duels");
    // and whoever is somewhere in it stays there
    d.push(1, B::Down);
    d.wait(0.3);
    let (before, there) = (title(&d), at(&mut d));
    assert_ne!(before, "Duels");
    d.menu.set_library(&mut d.ui, all[..all.len() - 1].to_vec());
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert_eq!((title(&d), at(&mut d)), (before, there));
}

/// The files of a free game, loaded from the page about the games.
#[test]
fn a_free_game() {
    let mut d = desk(sample::full());
    d.show("files");
    d.say("folder:wl", What::Press);
    assert!(d.reads("GPL-2.0-or-later") && d.reads("Widelands Development Team") && d.reads("310.0 MB"));
    d.click("get");
    assert_eq!(d.menu.page(), "files");
    assert_eq!(d.asked(|o| *o == Out::Download("wl/data".into())), 1);
    d.click("cancel");
    assert_eq!(d.asked(|o| *o == Out::StopDownload("wl/data".into())), 1);
    d.say("folder:s1", What::Press);
    let page = d.menu.shown();
    let Some(Body::Items(act)) = page.part("act") else { panic!() };
    assert!(act.items.iter().any(|i| i.name.contains("Ubisoft")));
    // the first press shows a game, the second does what is suggested
    assert_eq!(d.asked(|o| matches!(o, Out::ChooseFolder(_))), 0);
    d.say("folder:s1", What::Press);
    assert_eq!(d.asked(|o| *o == Out::ChooseFolder("s1".into())), 1);
}

/// Whether a game has its last patch is a line beside its folder, and nobody is stopped by it.
#[test]
fn an_older_patch_is_said_beside_the_folder() {
    let mut w = sample::full();
    let line = "Version 2.47.1300. There is a newer one: 2.50.1516.";
    w.games.iter_mut().filter(|g| g.tag == "s4").for_each(|g| g.patch = line.into());
    let mut d = desk(w);
    d.show("files");
    d.say("folder:s4", What::Press);
    assert!(d.reads(line), "{:?}", d.texts());
    assert_eq!(d.menu.page(), "files");
}

/// Widelands is an add-on for Settlers II: without that one it is not offered, and the line says why.
#[test]
fn the_free_game_needs_settlers_ii() {
    let mut w = sample::full();
    w.games.iter_mut().filter(|g| g.tag == "s2").for_each(|g| g.folder = None);
    let mut d = desk(w);
    d.show("files");
    d.say("folder:wl", What::Press);
    d.wait(0.3);
    assert!(d.reads("Needs The Settlers II") && d.at("get").is_none(), "{:?}", d.texts());
    d.say("get", What::Press);
    d.say("folder:wl", What::Press);
    assert_eq!(d.asked(|o| matches!(o, Out::Download(_))), 0);
}

/// As a client begins without any game.
fn first_start(world: &str) -> Desk {
    from_the_files(sample::first(world))
}

/// The page with the files is the first one: nothing was before it.
fn from_the_files(world: World) -> Desk {
    let phone = desk::screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let mut d = Desk::new("paper", "en", phone, World::default());
    d.menu = Menu::new(world, sample::say("en"));
    d.ui.forget_below();
    d.menu.open(&mut d.ui, "files");
    d.ui.forget_below();
    d.wait(1.0);
    d
}

/// The first start on a phone: allow it, come back, and go on.
#[test]
fn the_first_start_on_a_phone() {
    let mut d = first_start("phone");
    assert!(d.reads("Needs The Settlers II") && !d.reads("Widelands is free"));
    assert!(d.menu.shown().back.is_none(), "nothing was before it");
    // one press with a controller is enough
    d.plug_pad(1);
    d.frame();
    d.push(1, B::Up);
    d.push(1, B::South);
    assert_eq!(d.asked(|o| *o == Out::AskAccess), 1);
    // allowed, but nothing is there yet
    d.menu.world.no_access = false;
    d.menu.refresh(&mut d.ui);
    d.click("choose");
    assert_eq!(d.asked(|o| *o == Out::ChooseFolder(String::new())), 1);
    // how the files get here
    d.click("how");
    assert!(d.ui.is_open("message") && d.reads("USB"));
    d.click("answer:0");
    d.menu.world.games = sample::first("found").games;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("The Settlers III, The Settlers IV"));
    // then a tap on a game is all it takes
    d.click("go-on");
    assert_eq!(d.menu.page(), "games");
    d.click("look:s4");
    assert_eq!((d.menu.page(), d.menu.world.first), ("start", false));
    assert_eq!(d.asked(|o| *o == Out::Original(GameId::S4)) + d.asked(|o| *o == Out::Welcomed), 2);
    assert!(d.menu.shown().back.is_none());
}

/// Who taps a game has its own menu then, and nothing else is asked. That makes no preset anybody's own.
#[test]
fn the_first_choice_leads_into_the_menu_of_the_game() {
    let started = || {
        let mut d = first_start("found");
        (d.menu.world.preset, d.menu.world.campaign_preset) = (2, 2);
        d.menu.world.options = sample::full().options;
        d.menu.world.options.iter_mut().filter(|o| o.key == "hints").for_each(|o| o.key = "touch_buttons".into());
        d.menu.world.options.iter_mut().filter(|o| o.key == "touch_buttons").for_each(|o| o.presets = None);
        d.menu.world.welcome = vec!["touch_buttons".into()];
        d.menu.refresh(&mut d.ui);
        d.click("go-on");
        assert_eq!(d.menu.page(), "games");
        d
    };
    let page = started().menu.shown().clone();
    let Some(Body::Items(games)) = page.part("main") else { panic!("no games") };
    assert_eq!(games.items.iter().map(|i| &*i.badge).collect::<Vec<_>>(), ["I", "II", "III", "IV"]);
    assert!(page.part("act").is_none() && !games.items.iter().any(|i| i.id == id("quit")), "a tap on a game goes on");
    // (with a controller one press is enough: the first that is here)
    assert!(games.items[2].first && games.chosen.is_none());
    let mut d = started();
    d.click("look:s3");
    assert_eq!((d.menu.page(), d.menu.world.only), ("start", Some(GameId::S3)));
    let w = &d.menu.world;
    assert_eq!((w.presets[w.preset].built_in, w.preset, w.campaign_preset), (true, 2, 2));
    assert_eq!(d.asked(|o| matches!(o, Out::Set { .. } | Out::UsePreset(_) | Out::SavePreset(_))), 0);
    // and from there it is one press to the other games
    d.click("games");
    assert_eq!(d.menu.page(), "games");
    // what the program does by itself is one step further, and one that is missing leads to its files
    let mut d = started();
    d.click("behind:rules");
    // (only what stands on the sheet is read here)
    assert!(d.menu.world.first && d.reads("What the program does by itself"), "the name of the sheet: {:?}", d.texts());
    d.click("opt:touch_buttons");
    assert_eq!(d.asked(|o| matches!(o, Out::Set { key, .. } if key == "touch_buttons")), 1);
    d.key(Key::Escape);
    d.wait(0.5);
    // (its tile has the ways to get it instead)
    d.say("look:s1", What::Press);
    assert_eq!((d.menu.page(), d.menu.world.first), ("files", true));
}

/// Whoever comes to the menu of Settlers IV and has never said which of its grounds they want to see
/// is asked, once and with one press; whoever goes back has answered nothing.
#[test]
fn which_landscape_is_asked_once() {
    let ways = OptKind::Choice(["map", "first", "new-world", "snow"].map(|w| Named::key(w, w)).into());
    let world = |open: bool| {
        let mut w = sample::full();
        let any = w.options[0].clone();
        w.options.push(Opt { key: "ground_set".into(), kind: ways.clone(), presets: None, value: 0, rule: false, off: None, ..any });
        (w.ground_is_open, w.preset, w.grounds) = (open, 2, Grounds::There);
        w
    };
    let came = |w: World, game: &str| {
        let mut d = desk(w);
        d.show("games");
        d.click(&format!("look:{game}"));
        d.wait(0.5);
        d
    };
    let set = |n: i32| move |o: &Out| *o == Out::Set { key: "ground_set".into(), value: n };
    for n in 0..4 {
        let mut d = came(world(true), "s4");
        assert_eq!(d.menu.page(), "landscape");
        assert!(d.reads("Landscape") && d.reads("at any time") && d.menu.shown().back.is_some());
        d.click(&format!("ground:{n}"));
        d.wait(0.5);
        // (it is chosen, and the large button goes on)
        assert_eq!(d.menu.page(), "landscape");
        d.click("settle-ok");
        d.wait(0.5);
        assert_eq!((d.menu.page(), d.menu.world.ground_is_open, d.asked(set(n))), ("start", false, 1));
        // nothing leads back to it, and nobody is asked again
        d.show("games");
        d.click("look:s4");
        assert_eq!(d.menu.page(), "start");
    }
    // the way back leads to the games, and with a controller or the keyboard the first is one press away
    let mut d = came(world(true), "s4");
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.asked(set(0)), d.menu.world.ground_is_open), ("games", 0, true));
    d.click("look:s4");
    d.wait(0.5);
    assert_eq!(d.menu.page(), "landscape");
    let mut d = came(world(true), "s4");
    d.key(Key::Enter);
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.asked(set(0))), ("start", 1));
    // somebody who has chosen, another game, and everything as it was: no question
    assert_eq!(came(world(false), "s4").menu.page(), "start");
    assert_eq!(came(world(true), "s3").menu.page(), "start");
    assert_eq!(came(World { preset: 0, ..world(true) }, "s4").menu.page(), "start");
    // (nor over a match, nor where there is only one ground)
    assert_eq!(came(World { over: Some(GameId::S4), ..world(true) }, "s4").menu.page(), "start");
    assert_eq!(came(World { ground_is_open: true, grounds: Grounds::There, ..sample::full() }, "s4").menu.page(), "start");
}

/// That question is never seen without its pictures: whoever is faster waits where they are, and if
/// there are none nobody is asked, and each map stays as it was made.
#[test]
fn nobody_sees_the_landscapes_without_their_pictures() {
    let on = |grounds: Grounds| {
        let mut d = desk(World { grounds, ..one_game("found") });
        d.show("games");
        d
    };
    let untouched = |d: &Desk| d.menu.world.ground_is_open && d.asked(|o| matches!(o, Out::Set { key, .. } if key == "ground_set")) == 0;
    // the client hears in time that they are wanted
    assert!(on(Grounds::Away).menu.wants_grounds() && !on(Grounds::Coming).menu.wants_grounds());
    let mut d = on(Grounds::Coming);
    d.click("look:s4");
    d.wait(0.5);
    // (said over the page)
    let told: Vec<String> = d.ui.floating().iter().map(|t| t.text.to_string()).collect();
    assert!(d.menu.page() == "games" && d.menu.world.first && told.iter().any(|t| t.contains("One moment")), "{told:?}");
    assert_eq!(d.asked(|o| matches!(o, Out::Original(_) | Out::Welcomed)), 0);
    d.menu.grounds(&mut d.ui, Grounds::There);
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::Original(GameId::S4))), ("landscape", 1));
    // (the page asks for a picture only if it can be had)
    assert!((0..4).all(|n| d.menu.picture(Picture::Ground(n).id()).is_some()));
    // they cannot be made
    let mut d = on(Grounds::Coming);
    d.click("look:s4");
    d.menu.grounds(&mut d.ui, Grounds::Never);
    d.wait(0.5);
    assert!(d.menu.page() == "start" && untouched(&d));
    let mut d = on(Grounds::Never);
    d.click("look:s4");
    assert!(d.menu.page() == "start" && untouched(&d));
    // who takes another game meanwhile, or goes elsewhere, is not called back
    let mut d = on(Grounds::Coming);
    d.click("look:s4");
    d.click("look:s3");
    d.menu.grounds(&mut d.ui, Grounds::There);
    assert_eq!((d.menu.page(), d.menu.world.only), ("start", Some(GameId::S3)));
    // the program begins with the only game: they are there by then, or nobody is asked
    for (grounds, page) in [(Grounds::There, "landscape"), (Grounds::Coming, "start"), (Grounds::Never, "start")] {
        let d = begun(World { grounds, ..one_game("one") });
        assert_eq!(d.menu.page(), page, "{grounds:?}");
        assert!(untouched(&d));
    }
}

/// The first menu is not seen in the look of the page before it: that one stays until the client has
/// drawn the look of the game.
#[test]
fn the_first_menu_opens_in_its_own_look() {
    let on = |games: &str, page: &str| {
        let mut d = desk(World { dresses: true, grounds: Grounds::Never, ..one_game(games) });
        d.show(page);
        d
    };
    let told = |d: &Desk| d.ui.floating().iter().any(|t| t.text.contains("One moment"));
    // the only game was found on the page of the files (as with the access to them on a phone)
    let mut d = on("one", "files");
    d.menu.first_step(&mut d.ui);
    assert_eq!((d.menu.page(), d.menu.world.only), ("files", Some(GameId::S4)));
    d.menu.look_comes(&mut d.ui, true);
    d.wait(0.5);
    assert!(d.menu.page() == "files" && told(&d));
    d.menu.look_comes(&mut d.ui, false);
    assert!(d.menu.page() == "start" && d.menu.world.first);
    // one that was chosen; whoever takes another one meanwhile gets that one
    let mut d = on("found", "games");
    d.click("look:s4");
    d.menu.look_comes(&mut d.ui, true);
    d.click("look:s3");
    d.menu.look_comes(&mut d.ui, true);
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::Welcomed)), ("games", 0));
    d.menu.look_comes(&mut d.ui, false);
    d.wait(0.1);
    assert_eq!((d.menu.page(), d.menu.world.only, d.asked(|o| *o == Out::Welcomed)), ("start", Some(GameId::S3), 1));
    // the look is there already: nothing is said
    let mut d = on("found", "games");
    d.click("look:s4");
    d.menu.look_comes(&mut d.ui, false);
    assert!(d.menu.page() == "start" && !told(&d));
    // who is elsewhere by then stays there; and at the start of the program no page is there to wait on
    let mut d = on("found", "games");
    d.click("look:s4");
    d.show("help");
    d.menu.look_comes(&mut d.ui, false);
    assert_eq!(d.menu.page(), "help");
    assert_eq!(begun(World { dresses: true, grounds: Grounds::Never, ..one_game("one") }).menu.page(), "start");
}

/// A first start with these games ([`sample::first`]), all options of the first questions, and the
/// question about the ground.
fn one_game(games: &str) -> World {
    let any = sample::full().options[0].clone();
    let own = |key: &str, kind: OptKind, value: i32| Opt { key: key.into(), kind, presets: None, value, rule: false, off: None, ..any.clone() };
    let choice = |words: &[&str]| OptKind::Choice(words.iter().map(|w| Named::key(w, w)).collect());
    let mut w = sample::first(games);
    w.options = sample::full().options;
    w.options.retain(|o| o.key != "ground_set");
    w.options.push(own("ground_set", choice(&["map", "first", "new-world", "snow"]), 0));
    w.options.push(own("auto_updates", OptKind::Switch, 1));
    w.options.push(own("crash_reports", OptKind::Switch, 1));
    w.welcome = vec!["auto_updates".into(), "crash_reports".into()];
    (w.preset, w.ground_is_open, w.grounds) = (2, true, Grounds::There);
    w
}

/// As a client begins with games ([`Menu::first_step`]).
fn begun(w: World) -> Desk {
    let phone = desk::screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let mut d = Desk::new("paper", "en", phone, World::default());
    d.menu = Menu::new(w, sample::say("en"));
    d.ui.forget_below();
    d.menu.first_step(&mut d.ui);
    d.ui.forget_below();
    d.wait(1.0);
    d
}

/// With one game nobody is asked which one they want: the program begins with its menu, after the one
/// question that is about this game. What the program does by itself is a line there, and nothing of
/// it begins before somebody has gone on from there.
#[test]
fn one_game_has_its_own_menu_at_once() {
    let welcomed = |d: &Desk| d.asked(|o| *o == Out::Welcomed);
    // (as the client has settled it before the first picture)
    let mut d = begun(World { home: Some(GameId::S4), only: Some(GameId::S4), ..one_game("one") });
    assert_eq!(d.menu.page(), "landscape");
    assert_eq!(d.asked(|o| matches!(o, Out::Original(_) | Out::Set { .. } | Out::Welcomed)), 0);
    d.click("ground:2");
    d.click("settle-ok");
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.menu.world.only, welcomed(&d)), ("start", Some(GameId::S4), 0));
    assert!(d.menu.world.first && d.menu.shown().back.is_none() && d.menu.tells_own_doings());
    // the line leads to a sheet with the same as on the page with the games
    assert!(d.reads("What the program does by itself"), "{:?}", d.texts());
    d.click("behind:rules");
    d.wait(0.5);
    d.click("opt:crash_reports");
    assert_eq!(d.asked(|o| *o == Out::Set { key: "crash_reports".into(), value: 0 }), 1);
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.menu.world.first, welcomed(&d)), ("start", true, 0));
    // whoever goes on has begun, once
    d.click("options");
    d.wait(0.5);
    assert_eq!((d.menu.world.first, welcomed(&d)), (false, 1));
    d.key(Key::Escape);
    d.wait(0.5);
    // (and the line stays for this time)
    assert!(d.menu.page() == "start" && d.reads("What the program does by itself"));
    d.click("options");
    assert_eq!(welcomed(&d), 1);
    // whoever leaves at once has not
    let mut d = begun(World { ground_is_open: false, ..one_game("one") });
    assert_eq!(d.menu.page(), "start");
    d.click("quit");
    assert_eq!(welcomed(&d), 0);
}

/// Widelands alone is one game, too, and beside another one it is no choice; with two somebody has to
/// choose, and one that lacks something is told before the other one begins.
#[test]
fn which_games_are_one() {
    // (the client has not settled it here)
    let mut d = begun(one_game("free"));
    assert_eq!((d.menu.page(), d.menu.world.only, d.menu.world.first), ("start", Some(GameId::Wl), true));
    assert_eq!(d.asked(|o| *o == Out::Original(GameId::Wl)), 1);
    assert!(d.reads("What the program does by itself"));
    d = begun(one_game("both"));
    assert_eq!((d.menu.page(), d.menu.world.only), ("landscape", Some(GameId::S4)));
    d = begun(one_game("found"));
    assert_eq!((d.menu.page(), d.menu.world.first), ("games", true));
    assert_eq!(d.asked(|o| matches!(o, Out::Original(_) | Out::Set { .. })), 0);
    d.click("look:s4");
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::Welcomed)), ("landscape", 1));
    // (`Home` begins with the files then)
    let mut d = from_the_files(one_game("half"));
    d.click("go-on");
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.menu.world.only, d.menu.world.first), ("start", Some(GameId::S3), true));
}

/// On a first start the question that was answered before is not seen again on the way to the start page.
#[test]
fn the_first_question_does_not_come_back_for_a_moment() {
    let mut d = first_start("found");
    let any = sample::full().options[0].clone();
    let kind = OptKind::Choice(["map", "first", "new-world", "snow"].map(|w| Named::key(w, w)).into());
    d.menu.world.options.push(Opt { key: "ground_set".into(), kind, presets: None, value: 0, rule: false, off: None, ..any });
    (d.menu.world.ground_is_open, d.menu.world.preset, d.menu.world.grounds) = (true, 2, Grounds::There);
    d.menu.refresh(&mut d.ui);
    d.click("go-on");
    assert!(d.at("look:s4").is_some());
    d.click("look:s4");
    d.wait(1.0);
    assert_eq!(d.menu.page(), "landscape");
    d.menu.open(&mut d.ui, "start");
    for n in 0..12 {
        d.wait(0.05);
        assert!(d.at("look:s4").is_none(), "step {n}: {:?}", d.texts());
    }
    assert_eq!(d.menu.page(), "start");
    assert!(d.menu.shown().back.is_none());
}

/// The menu of an original game is chosen among those that are here; the others lead to their
/// files. Then there is only this game, and the way to another one.
#[test]
fn the_menu_of_an_original_game() {
    let mut d = desk(sample::full());
    d.show("games");
    // Settlers I is not installed: its tile does nothing, the ways to it are buttons of their own
    // (they stand in its middle, so it is pressed above them)
    let tile = d.ui.rect("look:s1".into()).expect("its tile");
    d.click_at((tile.center().0, tile.y + 12.0), 0.0);
    d.wait(0.4);
    assert_eq!((d.menu.page(), d.asked(|o| matches!(o, Out::Original(_) | Out::ChooseFolder(_)))), ("games", 0));
    d.click("where:s1");
    assert_eq!(d.asked(|o| *o == Out::ChooseFolder("s1".into())), 1);
    // that page looks the same whatever the menu looks like, and no other page does
    d.menu.open(&mut d.ui, "files");
    d.wait(0.3);
    assert_ne!(d.ui.theme().name, "before");
    d.menu.open(&mut d.ui, "games");
    d.wait(0.3);
    assert_eq!(d.ui.theme().name, "before");
    d.click("look:s4");
    d.wait(0.3);
    assert_ne!(d.ui.theme().name, "before");
    assert_eq!((d.menu.page(), d.menu.world.only), ("start", Some(GameId::S4)));
    assert_eq!(d.asked(|o| *o == Out::Original(GameId::S4)), 1);

    let mut d = desk(sample::original(GameId::S4));
    let names = |d: &Desk, slot: &str| match d.menu.shown().part(slot) {
        Some(Body::Items(i)) => i.items.iter().map(|i| i.name.to_string()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let ways = |d: &Desk| match d.menu.shown().part("main") {
        Some(Body::Items(i)) => i.items.iter().map(|i| d.menu.name_of(i.id).to_string()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    // as little as possible, and nothing is further away than two steps
    let all = ["tutorial", "single", "online", "saves", "continue", "people", "editor", "options", "quit"];
    assert_eq!(ways(&d), all);
    let single = ["campaigns", "maps", "generator", "showcase", "back"];
    d.click("single");
    d.wait(0.3);
    assert_eq!(ways(&d), single);
    d.click("campaigns");
    // first what they belong to (the lessons have their own way)
    let pack = "The Trojans and the Elixir of Power";
    assert_eq!(names(&d, "main"), ["Base game", pack]);
    d.say("pack:The Settlers IV", What::Press);
    d.wait(0.3);
    // the one played last is open, and the others of the same pack are tabs over its missions
    let tabs = |d: &Desk| match d.menu.shown().part("tabs") {
        Some(Body::Pick(p)) => (p.names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), p.at),
        _ => Default::default(),
    };
    let base = ["The Romans", "The Vikings", "The Dark Tribe"].map(String::from).to_vec();
    assert_eq!((d.menu.page(), &*d.menu.shown().title, tabs(&d)), ("campaign", "The Dark Tribe", (base.clone(), 2)));
    d.say("campaign-of", What::Choose(0));
    d.wait(0.3);
    assert_eq!((d.menu.page(), &*d.menu.shown().title, tabs(&d)), ("campaign", "The Romans", (base, 0)));
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!((d.menu.page(), names(&d, "main").len()), ("campaigns", 2));
    d.say(&format!("pack:{pack}"), What::Press);
    d.wait(0.3);
    // (it has only one: no tabs)
    assert_eq!((d.menu.page(), d.menu.shown().title.to_string(), tabs(&d).0.len()), ("campaign", format!("{pack}: Trojan campaign"), 0));
    // back is where they came from, and then the first page
    for page in ["campaigns", "start"] {
        d.key(Key::Escape);
        d.wait(0.5);
        assert_eq!(d.menu.page(), page);
    }
    assert_eq!(ways(&d), single, "one comes back to where one was");
    // random maps are beside the others; first the settings that game had itself, and ours one step further
    d.click("maps");
    let Some(Body::Pick(tabs)) = d.menu.shown().part("tabs").cloned() else { panic!("no tabs") };
    let random = tabs.names.iter().position(|n| &**n == "Random map").expect("a tab for them");
    d.say("folders", What::Choose(random));
    d.wait(0.3);
    assert_eq!(d.menu.page(), "map-key");
    d.say("key-generator", What::Choose(1));
    assert_eq!(d.menu.page(), "generator");
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "map-key");
    d.key(Key::Escape);
    d.wait(0.5);
    d.menu.home(&mut d.ui);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "start");
    for page in ["maps", "saves", "replays", "options"] {
        d.menu.open(&mut d.ui, page);
        assert!(d.menu.shown().part("game").is_none(), "{page}");
    }
    d.menu.open(&mut d.ui, "start");
    d.wait(0.3);
    // the help is a page of its own behind the options, with nothing but what somebody looks for there
    d.click("options");
    d.wait(0.3);
    d.click("extras");
    d.wait(0.3);
    assert_eq!(ways(&d), ["tutorial", "manual", "controls", "book", "report", "discord", "chains", "intro", "credits"]);
    // (without a key for the help there is no other way to these two)
    for page in ["book", "chains"] {
        d.click(page);
        assert_eq!(d.menu.page(), page);
        d.click("back");
        assert_eq!(d.menu.page(), "extras");
    }
    d.click("intro");
    assert_eq!(d.asked(|o| *o == Out::Intro(GameId::S4)), 1);
    d.menu.open(&mut d.ui, "start");
    d.wait(0.3);
    // (recordings are behind the savegames)
    d.click("saves");
    d.say("replays", What::Press);
    assert_eq!(d.menu.page(), "replays");
    d.menu.open(&mut d.ui, "start");
    d.wait(0.3);
    d.click("games");
    assert_eq!(d.menu.page(), "games");
    assert_eq!(names(&d, "main").len(), 4);
    // (where their files are is said among the options)
    d.click("options");
    d.click("sources");
    assert_eq!(d.menu.page(), "sources");

    // whoever has not played yet sees the same
    let mut d = desk(World { last: None, ..sample::original(GameId::S4) });
    assert_eq!(ways(&d)[..4], all[..4]);
    assert!(d.at("continue").is_none());
    // a new version that was there at the start comes by itself the next time; only one that came
    // later is worth a word
    let news = |d: &Desk| match d.menu.shown().part("news") {
        Some(Body::Items(i)) => i.items.last().map(|i| (i.rank == Rank::Main, i.name.to_string())),
        _ => None,
    };
    d.menu.world.update = wusel_menu::world::Update::Ready("9.9".into());
    d.menu.world.news.iter_mut().for_each(|n| n.new = false);
    for came in [false, true] {
        d.menu.world.update_came = came;
        d.menu.refresh(&mut d.ui);
        let (main, name) = news(&d).expect("which version this is");
        assert_eq!((main, name.contains("9.9")), (came, came), "{name}");
    }
    d.click("tutorial");
    assert_eq!(d.menu.page(), "campaign");
}

/// In the menu of all games the first page leads to the lessons: to those of the only game that has
/// some, or to a list of all, that of IV first.
#[test]
fn the_lessons_of_all_games() {
    let mut d = desk(sample::learning());
    d.show("start");
    d.click("tutorial");
    let list = |d: &Desk| match d.menu.shown().part("main") {
        Some(Body::Items(l)) => l.items.iter().map(|i| d.menu.name_of(i.id).to_string()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let lessons = ["campaign:s4:tutorial", "campaign:s3:tutorial", "campaign:s1:tutorial"];
    assert_eq!((d.menu.page(), list(&d)), ("campaigns", lessons.map(String::from).to_vec()));
    assert!(d.menu.shown().part("game").is_none() && d.menu.shown().part("packs").is_none());
    d.click(lessons[1]);
    assert_eq!(d.menu.page(), "campaign");
    // "Campaigns" has all of them, as before
    d.menu.open(&mut d.ui, "start");
    d.wait(0.5);
    d.click("campaigns");
    assert!(list(&d).len() > 3 && d.menu.shown().part("game").is_some());

    // whoever chose a game finds its own campaigns first, and those of the others after them
    for (home, first) in [(GameId::S3, ["s3:tutorial", "s3:roman"]), (GameId::S4, ["s4:tutorial", "s4:roman"])] {
        let mut d = desk(World { home: Some(home), ..sample::learning() });
        d.show("campaigns");
        assert_eq!(list(&d)[..2], first.map(|c| format!("campaign:{c}")));
        assert!(list(&d).contains(&"campaign:s1:tutorial".into()));
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
        d.click("tutorial");
        assert_eq!(list(&d)[0], format!("campaign:{}", first[0]));
    }

    let mut one = sample::learning();
    one.campaigns.retain(|c| !["s1:tutorial", "s3:tutorial"].contains(&&*c.id));
    let mut d = desk(one);
    d.show("start");
    d.click("tutorial");
    assert_eq!(d.menu.page(), "campaign");
    // and without any there is no way to them
    let mut d = desk(sample::full());
    d.show("start");
    assert!(d.at("tutorial").is_none());
}

/// The maps of a game are on one page: tabs for those of one player, for several and for random ones, and whose they are is
/// chosen above the list.
#[test]
fn the_maps_of_a_game_have_tabs() {
    let mut d = desk(sample::original(GameId::S4));
    let names = |d: &Desk, slot: &str| match d.menu.shown().part(slot) {
        Some(Body::Items(i)) => i.items.iter().map(|i| i.name.to_string()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let tabs = |d: &Desk, slot: &str| match d.menu.shown().part(slot) {
        Some(Body::Pick(p)) => (p.names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), p.at),
        _ => panic!("no {slot}"),
    };
    d.show("maps");
    let folders = ["Single player", "Multiplayer", "Random map"];
    assert_eq!(tabs(&d, "tabs"), (folders.map(String::from).to_vec(), 0));
    let single = names(&d, "list");
    d.say("folders", What::Choose(1));
    let several = names(&d, "list");
    assert!(!single.is_empty() && !several.is_empty() && !several.iter().any(|n| single.contains(n)));
    d.say("folders", What::Choose(2));
    assert_eq!(d.menu.page(), "map-key");
    assert_eq!(tabs(&d, "folders").1, 2);
    d.say("folders", What::Choose(0));
    assert_eq!((d.menu.page(), tabs(&d, "tabs").1), ("maps", 0));
    // whose they are is chosen above the list, and every map is one of the four
    let mut parts = Vec::new();
    for n in [1, 2, 3, 4, 0] {
        d.say("map-from", What::Press);
        d.wait(0.3);
        d.say_on(id("choose").at(0), &format!("choice:{n}"), What::Press);
        d.wait(0.3);
        assert_eq!(tabs(&d, "filter").1, n);
        parts.push(names(&d, "list"));
    }
    let all = parts.pop().unwrap();
    assert!(all == single && parts.iter().map(Vec::len).sum::<usize>() == all.len(), "{parts:?}");

    // the same in the other games, with what there is in each
    for game in [GameId::S2, GameId::S3] {
        let mut d = desk(sample::original(game));
        d.show("maps");
        let all = tabs(&d, "tabs").0;
        assert!(all.iter().all(|t| folders.contains(&t.as_str()) || t == "Maps") && all.iter().any(|t| t == "Random map"), "{game:?}: {all:?}");
        // (whoever wants a random one has it from the first page, too)
        d.menu.open(&mut d.ui, "start");
        d.wait(0.3);
        d.click("single");
        d.wait(0.3);
        d.click("generator");
        d.wait(0.3);
        assert!(d.menu.page() != "start" && d.menu.shown().part("folders").is_some(), "{game:?}");
    }
}

/// No two of the small entries of the front page of a game, which stand beside each other, have the same sign.
#[test]
fn every_entry_of_a_games_front_page_has_its_own_sign() {
    for game in GameId::ALL {
        let page = desk(sample::original(game)).menu.shown();
        let all = page.parts.iter().filter_map(|p| if let Body::Items(i) = &p.body { Some(i.items.iter()) } else { None });
        let mut signs: Vec<_> = all.flatten().filter(|i| i.rank == Rank::Small).filter_map(|i| Some((format!("{:?}", i.sign?), i.name.to_string()))).collect();
        assert!(signs.len() > 2, "{game:?}: {signs:?}");
        signs.sort();
        let twice = signs.windows(2).find(|w| w[0].0 == w[1].0);
        assert!(twice.is_none(), "{game:?}: {twice:?}");
    }
}

/// The menu of one game can have the others as guests, and send them home again.
#[test]
fn guests_from_the_other_games() {
    let mut world = sample::original(GameId::S4);
    // (an option of the client that lets tribes play in another game)
    let more = world.options.iter().find(|o| o.rule).cloned().unwrap();
    world.options.push(Opt { key: "more_tribes".into(), kind: OptKind::Switch, games: Vec::new(), presets: Some([0; 3]), value: 0, ..more });
    let mut d = desk(world);
    let sources = |d: &mut Desk| {
        d.menu.open(&mut d.ui, "campaigns");
        d.wait(0.3);
        let Some(Body::Items(i)) = d.menu.shown().part("main").cloned() else { panic!("no campaigns") };
        let tabs = d.menu.shown().part("game").is_some();
        d.menu.open(&mut d.ui, "start");
        d.wait(0.3);
        (i.items.iter().map(|i| i.badge.to_string()).collect::<Vec<_>>(), tabs)
    };
    let more_tribes = |d: &mut Desk| {
        d.menu.open(&mut d.ui, "free");
        d.wait(0.3);
        let s = d.menu.world.setup.clone().expect("a match");
        d.menu.open(&mut d.ui, "start");
        d.wait(0.3);
        s.options.iter().find(|o| o.0 == "more_tribes").map(|o| o.1)
    };
    let (own, tabs) = sources(&mut d);
    // (whose they are need not be said, and those of the add-on are one step further)
    // (Settlers IV shows what they belong to first: a number says which pack it is)
    assert!(own.len() == 2 && !tabs, "{own:?}");
    assert_eq!(more_tribes(&mut d), Some(0));

    // (the search in the settings finds the switch, and one sets it there)
    let switch = |d: &mut Desk, on: bool| {
        d.show("options");
        d.say("search", What::Text("other games".into()));
        assert!(entries(d).contains(&"opt:guests".to_string()), "{:?}", entries(d));
        d.say("opt:guests", What::Switch(on));
    };
    switch(&mut d, true);
    assert_eq!(d.asked(|o| *o == Out::Set { key: "guests".into(), value: 1 }), 1);
    assert!(d.menu.world.has_guests() && d.menu.world.only == Some(GameId::S4));
    let (all, tabs) = sources(&mut d);
    let first = all.iter().take_while(|b| *b == "IV").count();
    assert!(tabs && first == 5 && all.len() > first, "its own come first: {all:?}");
    assert_eq!(more_tribes(&mut d), Some(1), "whatever the preset says");

    switch(&mut d, false);
    assert!(!d.menu.world.has_guests());
    d.menu.open(&mut d.ui, "start");
    d.wait(0.3);
    assert_eq!(sources(&mut d), (own, false));
    assert_eq!(more_tribes(&mut d), Some(0));
}

/// With the option of the client that says whom people can play in Settlers IV.
fn with_tribes(mut world: World) -> World {
    let like = world.options.iter().find(|o| o.rule).cloned().unwrap();
    let kind = OptKind::Amount { from: 1, to: wusel_options::tribes::ALL, step: 1, unit: String::new() };
    world.options.push(Opt { key: "tribes".into(), kind, games: vec![GameId::S4], presets: Some([0; 3]), value: 0, off: None, lacks: None, rule: true, lobby: true, ..like });
    world
}

/// The host says in one sheet who can be played in a match of Settlers IV: each tribe is on or off by itself.
#[test]
fn tribes_of_a_match() {
    use wusel_match::setup::{DARK_TRIBE, Machine};
    use wusel_options::tribes::{DARK, OF_THREE, OWN, allowed};
    let mut d = desk(with_tribes(sample::full()));
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S4 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.show("maps");
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    d.wait(0.5);
    let own = d.menu.world.setup.as_ref().unwrap().person(0, 0).and_then(|p| p.place).expect("a place");
    let now = |d: &Desk| allowed(&d.menu.world.setup.as_ref().unwrap().options);
    let has = |d: &Desk| d.menu.world.setup.as_ref().unwrap().place(own).unwrap().tribe;
    // each with its name, whether it is on, whether it is locked, and what is written on it
    let tiles = |d: &Desk| {
        let page = d.menu.on_top().expect("the sheet");
        let Some(Body::Items(all)) = page.part("tiles") else { panic!("no tiles") };
        all.items.iter().map(|i| (i.name.to_string(), i.sign == Some(Sign::Check), i.locked, i.note.to_string())).collect::<Vec<_>>()
    };
    let on = |d: &Desk| tiles(d).iter().map(|t| t.1).collect::<Vec<_>>();
    let below = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::People(all)) = page.part("people") else { panic!("no players") };
        all.rows.iter().filter_map(|r| r.under.as_ref().map(|u| u.text.to_string())).collect::<Vec<_>>().join("|")
    };
    let maya = Tribe { game: GameId::S4, number: 2 };
    d.menu.world.setup.as_mut().unwrap().apply(0, Wish::Tribe { local: 0, tribe: Some(maya) });
    assert_eq!((now(&d), has(&d)), (OWN, Some(maya)));

    d.say("opt:tribes", What::Press);
    d.wait(0.3);
    let all = tiles(&d);
    assert_eq!(on(&d), [true, true, true, true, false, false, false, false, false], "{all:?}");
    assert!(all.iter().all(|t| !t.2) && all[4..8].iter().all(|t| t.3 == "Experimental") && all[8].0.contains("Dark Tribe"), "{all:?}");
    // the sheet stays open until it is done; whoever had that tribe reads why it is gone
    d.click("allow:2");
    d.click("allow:3");
    d.click("allow:5");
    assert_eq!((now(&d), has(&d)), (OWN & !(1 << 2) | DARK | 1 << 5, None));
    assert_eq!(on(&d), [true, true, false, true, true, false, false, false, true]);
    d.click("tribes-done");
    d.wait(0.3);
    assert!(d.menu.on_top().is_none() && below(&d).contains("had Mayans. The host has excluded this tribe."), "{}", below(&d));
    let offered = d.menu.world.setup.as_ref().unwrap().offered();
    assert!(offered.contains(&DARK_TRIBE) && !offered.contains(&maya));
    // "only IV" gives it back
    d.say("opt:tribes", What::Press);
    d.wait(0.3);
    d.click("tribes-own");
    assert_eq!((now(&d), has(&d), d.menu.on_top().is_some()), (OWN, Some(maya), true));
    // somebody besides the Dark Tribe stays
    for n in ["allow:3", "allow:0", "allow:1", "allow:4"] {
        d.click(n);
    }
    assert_eq!(now(&d), DARK | 1 << 2);
    d.click("allow:2");
    let told = d.ui.floating().iter().map(|t| t.text.replace('\n', " ")).collect::<Vec<_>>().join(" ");
    assert!(now(&d) == DARK | 1 << 2 && told.contains("has to stay"), "{told}");
    // none is left for chance: it says so, and nobody can begin
    d.click("allow:6");
    d.click("allow:2");
    assert_eq!((now(&d), has(&d)), (DARK | 1 << 6, None));
    d.click("tribes-done");
    d.wait(0.3);
    let begun = |d: &Desk| d.asked(|o| matches!(o, Out::Start(_)));
    d.say("begin", What::Press);
    assert_eq!(begun(&d), 0);

    // who lacks Settlers III is named, and a host without it cannot switch its tribes on
    let bruno = Machine { number: 1, name: "Bruno".into(), games: vec![GameId::S4], ..Default::default() };
    d.menu.world.setup.as_mut().unwrap().machines.push(bruno);
    d.say("opt:tribes", What::Press);
    d.wait(0.3);
    assert!(tiles(&d)[4..8].iter().all(|t| t.3 == "Bruno does not have it" && !t.2), "{:?}", tiles(&d));
    d.say("tribes-own", What::Press);
    d.menu.world.games.iter_mut().filter(|g| g.tag == "s3").for_each(|g| g.folder = None);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(tiles(&d)[4..8].iter().all(|t| t.3 == "The Settlers III is missing" && t.2), "{:?}", tiles(&d));
    d.say("allow:5", What::Press);
    assert_eq!(now(&d) & OF_THREE, 0);
}

/// What is still being tried out is offered only to whoever asks for it, whatever the preset says.
#[test]
fn experimental_things() {
    let mut world = sample::full();
    let more = world.options.iter().find(|o| o.rule).cloned().unwrap();
    let of = |key: &str, games: &[GameId], presets| Opt { key: key.into(), kind: OptKind::Switch, games: games.to_vec(), presets, value: 0, off: None, lacks: None, rule: presets.is_some(), ..more.clone() };
    world.options.extend([
        of("more_tribes", &[GameId::S3], Some([0, 0, 1])),
        of("experimental", &[], None),
    ]);
    let mut world = with_tribes(world);
    // (they stand below the tribes of the other games)
    world.options.iter_mut().filter(|o| o.key == "guests").for_each(|o| o.value = 1);
    let mut d = desk(world);
    d.show("free");
    let rules = |d: &Desk| {
        let s = d.menu.world.setup.as_ref().expect("a match");
        wusel_options::tribes::allowed(&s.options)
    };
    let own = wusel_options::tribes::OWN;
    let tribes = |d: &mut Desk| {
        d.say("tribe:1", What::Press);
        d.wait(0.3);
        assert!(d.ui.is_open(id("choose").at(0)));
        // (the last ones are further down)
        let mut all = d.texts();
        for name in (0..16).map(|n| format!("choice:{n}")).chain(["experiments".into()]) {
            d.ui.focus(0, name.as_str(), 0);
            d.wait(0.3);
            all.extend(d.texts());
        }
        all.join("|")
    };
    // (the Dark Tribe and those of Settlers III are none of them: the host allows them or does not)
    assert_eq!(rules(&d), own);
    let all = tribes(&mut d);
    assert!(all.contains("Show experimental things") && !all.contains("Dark Tribe") && !all.contains("By the rules of the map"), "{all}");
    // whoever looks for it by its name finds it, on or off, with the sign that says what it is
    let shows = |value: i32| {
        let mut d = desk(sample::full());
        let like = d.menu.world.options.iter().find(|o| o.key == "guests").cloned().unwrap();
        d.menu.world.options.push(Opt { key: "experimental".into(), value: 0, ..like.clone() });
        d.menu.world.options.push(Opt { key: "view_3d".into(), value, presets: None, ..like });
        d.show("options");
        d.say("search", What::Text("opt-view-3d".into()));
        let marked = d.menu.shown().parts.iter().any(|p| matches!(&p.body, Body::Options(all) if all.iter().any(|e| [id("opt:view_3d"), id("try:view_3d")].contains(&e.id) && matches!(e.mark, Some((Sign::Trial, _))))));
        (entries(&d).contains(&"opt:view_3d".into()), marked)
    };
    assert_eq!([shows(0), shows(1)], [(false, true), (true, true)]);
    // the quiet line says what it means, and whoever wants it has it at once
    d.click("experiments");
    assert!(d.ui.is_open("message") && !d.ui.is_open(id("choose").at(0)));
    d.click("answer:0");
    assert_eq!((rules(&d), d.asked(|o| matches!(o, Out::Set { .. }))), (own, 0));
    tribes(&mut d);
    d.click("experiments");
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Set { key: "experimental".into(), value: 1 }), 1);
    assert_eq!(rules(&d), own);
    let all = tribes(&mut d);
    assert!(!all.contains("Dark Tribe") && !all.contains("By the rules of the map") && !all.contains("Show experimental things"), "{all}");
    d.key(Key::Escape);
    d.wait(0.3);
    // once the host allows them they are there for everybody, also without the experimental things
    d.menu.world.options.iter_mut().filter(|o| o.key == "experimental").for_each(|o| o.value = 0);
    d.say("allow:5", What::Press);
    assert_eq!(rules(&d), own | 1 << 5);
    let all = tribes(&mut d);
    assert!(!all.contains("Dark Tribe") && all.contains("By the rules of the map"), "{all}");
}

/// Once the host allows it for a match, each team can have one Dark Tribe: for the others it stands there with the reason.
#[test]
fn one_dark_tribe_in_each_team() {
    use wusel_match::setup::{DARK_TRIBE, Setup};
    let mut world = with_tribes(sample::full());
    // (every match begins without it, whatever somebody's preset says)
    world.presets.iter_mut().for_each(|p| _ = p.values.insert("tribes".into(), wusel_options::tribes::ALL));
    let mut d = desk(world);
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S4 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.show("maps");
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    d.wait(0.5);
    let own = d.menu.world.setup.as_ref().unwrap().person(0, 0).and_then(|p| p.place).expect("a place");
    let other = if own == 1 { 2 } else { 1 };
    let change = |d: &mut Desk, to: &dyn Fn(&mut Setup)| {
        to(d.menu.world.setup.as_mut().unwrap());
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
    };
    // how it stands in the list of a place: whether it is taken, and why
    let it = |d: &mut Desk, n: u8| {
        d.click(&format!("tribe:{n}"));
        d.wait(0.3);
        let page = d.menu.on_top().expect("the list");
        let Some(Body::Items(all)) = page.part("main") else { panic!("no list") };
        let found = all.items.iter().find(|i| i.name.contains("Dark Tribe")).map(|i| (i.locked, i.help.to_string()));
        d.key(Key::Escape);
        d.wait(0.3);
        found
    };
    assert_eq!((it(&mut d, own), it(&mut d, other)), (None, None));
    change(&mut d, &|s| {
        s.set_options(vec![("dark_tribe".into(), 1)]);
        let computer = s.usual_computer(other);
        assert!(computer.is_some() && s.set_computer(other, computer));
        s.share_teams(1);
        assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(DARK_TRIBE) }));
    });
    assert_eq!(it(&mut d, own).map(|i| i.0), Some(false));
    let (locked, why) = it(&mut d, other).expect("it stands there");
    assert!(locked && why.contains("plays the Dark Tribe already"), "{why}");
    change(&mut d, &|s| s.share_teams(0));
    assert_eq!(it(&mut d, other).map(|i| i.0), Some(false));
    // the map has no place for its temple there
    change(&mut d, &|s| {
        s.set_options(vec![("dark_tribe".into(), 1), ("dark_full".into(), 1)]);
        s.know_size((256, 256));
    });
    assert!(d.menu.world.setup.as_ref().unwrap().asks_for_temples());
    d.menu.temples_known(&mut d.ui, &[other]);
    d.wait(0.3);
    let (locked, why) = it(&mut d, other).expect("it stands there");
    assert!(locked && why.contains("no room here"), "{why}");
    let (locked, help) = it(&mut d, own).expect("it stands there");
    assert!(!locked && help.contains("needs a lot of room"), "{help}");
    // nor here: whoever has it already is told
    let has = |d: &Desk| d.menu.world.setup.as_ref().unwrap().place(own).unwrap().tribe;
    assert_eq!(has(&d), Some(DARK_TRIBE));
    d.menu.temples_known(&mut d.ui, &[own, other]);
    d.wait(0.3);
    let told = d.ui.floating().iter().map(|t| t.text.replace('\n', " ")).collect::<Vec<_>>().join(" ");
    assert!(has(&d).is_none() && told.contains("no room here"), "{:?}: {told}", has(&d));
    change(&mut d, &|s| s.set_options(vec![("dark_tribe".into(), 0)]));
    assert_eq!((it(&mut d, own), it(&mut d, other)), (None, None));
}

/// One button shows all that is still being tried out, at the same place in the settings and beside a match, and there it
/// stands below everything else, under a band. Another press, and it is gone.
#[test]
fn one_button_for_what_is_experimental() {
    let world = |on: i32| {
        let mut w = sample::full();
        let like = w.options.iter().find(|o| o.key == "guests").cloned().unwrap();
        let rule = w.options.iter().find(|o| o.rule).cloned().unwrap();
        w.options.push(Opt { key: "experimental".into(), value: on, ..like.clone() });
        w.options.push(Opt { key: "test_versions".into(), value: 1, ..like });
        w.options.push(Opt { key: "more_tribes".into(), kind: OptKind::Switch, games: vec![GameId::S4], presets: Some([0, 0, 1]), value: 0, off: None, lacks: None, rule: true, lobby: true, ..rule });
        w.groups[0].first[0].1.insert(0, "test_versions".into());
        w
    };
    let lines = |d: &Desk, slot: &str| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part(slot) else { panic!("no lines") };
        all.iter().map(|e| d.menu.name_of(e.id).to_string()).collect::<Vec<_>>()
    };
    for (kind, slot, one) in [("options", "main", "opt:test_versions"), ("free", "rules", "opt:more_tribes")] {
        let mut d = desk(world(0));
        d.show(kind);
        let place = d.at("tries").unwrap_or_else(|| panic!("{kind}: no button"));
        // (also what is on: nobody gets a test version who has not asked for what is experimental)
        let before = lines(&d, slot);
        assert!(before.iter().all(|l| l != one && l != "head:tries"), "{kind}: {before:?}");
        d.click("tries");
        assert_eq!(d.asked(|o| *o == Out::Set { key: "experimental".into(), value: 1 }), 1);
        let after = lines(&d, slot);
        assert_eq!(after[after.len() - 2..], ["head:tries", one], "{kind}");
        assert_eq!(after[..after.len() - 2], before, "{kind}: all others stay where they are");
        let now = d.at("tries").unwrap();
        assert!((now.1 - place.1).abs() < 1.0, "{kind}: from {place:?} to {now:?}");
        d.click("tries");
        assert_eq!(lines(&d, slot), before, "{kind}");
    }
}

/// The button never moves, nor anything beside it, and what is experimental about a match is drawn below its band: also where
/// the choices stand two and two in a small window.
#[test]
fn what_is_experimental_is_drawn_below_its_band() {
    let world = |on: i32| {
        let mut w = sample::full();
        let like = w.options.iter().find(|o| o.key == "guests").cloned().unwrap();
        w.options.push(Opt { key: "experimental".into(), value: on, ..like });
        w.games = ["s2", "s4", "wl"].map(|t| GameFiles { tag: t.into(), folder: Some("/games".into()), ..GameFiles::default() }).to_vec();
        w.options.iter_mut().filter(|o| o.key == "widelands").for_each(|o| o.value = 1);
        let map = w.maps.iter().find(|m| m.game == GameId::S2).expect("a map").clone();
        w.setup = Some(sample::setup(&map));
        w
    };
    for look in ["paper", "night"] {
        let mut d = Desk::new(look, "en", Screen::new(1280.0, 720.0), world(0));
        for page in ["options", "free"] {
            d.show(page);
            d.wait(0.5);
            let off = d.ui.rect(id("tries")).unwrap_or_else(|| panic!("{look} {page}: no button"));
            assert!(off.x > d.ui.screen().w * 0.35 && off.y < d.ui.screen().h * 0.15, "{look} {page}: not at the upper right: {off:?}");
            d.click("tries");
            d.wait(0.5);
            assert_eq!(d.ui.rect(id("tries")), Some(off), "{look} {page}");
            if page == "free" {
                let band = d.ui.texts().iter().find(|t| t.text.contains("counts for all players")).map(|t| t.at).expect("the band");
                let one = d.ui.rect(id("economy")).unwrap_or_else(|| panic!("{look}: it is not in sight"));
                assert!(one.y >= band.y, "{look}: {one:?} is above {band:?}");
            }
            d.click("tries");
        }
    }
}

/// The list of tribes says by whose rules each one plays: in parts with headings, where nothing stops.
#[test]
fn tribes_by_their_rules() {
    let world = |trials: i32| {
        let mut w = sample::full();
        let like = w.options.iter().find(|o| o.key == "guests").cloned().unwrap();
        w.options.push(Opt { key: "experimental".into(), value: trials, ..like });
        w.options.iter_mut().filter(|o| o.key == "guests").for_each(|o| o.value = 1);
        w
    };
    let on_map = |trials: i32, game: GameId| {
        let mut d = desk(world(trials));
        let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == game && !m.single_player && m.needs.is_none()).cloned().unwrap();
        let path = m.path().unwrap().display().to_string();
        d.show("maps");
        d.say(&format!("map:{path}"), What::Press);
        d.say(&format!("map:{path}"), What::Press);
        assert_eq!(d.menu.page(), "free");
        d.wait(0.5);
        d
    };
    let own = |d: &Desk| d.menu.world.setup.as_ref().unwrap().person(0, 0).and_then(|p| p.place).expect("a place");
    // every line of the open list, by moving through it with a controller
    let walk = |d: &mut Desk| {
        let (mut all, mut at) = (std::collections::BTreeSet::new(), Vec::new());
        for _ in 0..30 {
            all.extend(d.texts());
            at.push(d.ui.focused(0));
            d.push(1, B::Down);
            d.wait(0.2);
        }
        // (always at a line one can press, never lost at a heading)
        assert!(at.iter().all(|s| s.is_some()), "{at:?}");
        all.into_iter().collect::<Vec<_>>().join("|")
    };
    for (game, home, guests) in [(GameId::S4, "The Settlers IV", "The Settlers III · own rules"), (GameId::S3, "The Settlers III", "The Settlers IV · own rules")] {
        // the usual list is short: those of the map, and those of the other one
        let mut d = on_map(0, game);
        let n = own(&d);
        d.click(&format!("tribe:{n}"));
        d.wait(0.4);
        let all = walk(&mut d);
        for text in [home, guests, "Show experimental things"] {
            assert!(all.contains(text), "{game:?}: {text}: {all}");
        }
        assert!(!all.contains("The Settlers II ·") && !all.contains("Only other pictures") && !all.contains("Nubians"), "{game:?}: {all}");
        // with what is still being tried out: Settlers II, too, and other pictures behind one line
        let mut d = on_map(1, game);
        d.click(&format!("tribe:{n}"));
        d.wait(0.4);
        let all = walk(&mut d);
        assert!(all.contains("Nubians") && all.contains("The Settlers II · own rules") && all.contains("Only other pictures") && !all.contains("look like"), "{game:?}: {all}");
        // whoever has one keeps it, whatever is offered, and everybody reads whose rules it brings
        let nubians = Tribe { game: GameId::S2, number: 3 };
        let mut d = on_map(0, game);
        let n = own(&d);
        assert!(d.menu.world.setup.as_mut().unwrap().apply(0, Wish::Tribe { local: 0, tribe: Some(nubians) }));
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        assert!(d.reads("II Nubians") && d.reads("Rules of II"));
        d.click(&format!("tribe:{n}"));
        d.wait(0.4);
        assert!(walk(&mut d).contains("Nubians"));
    }
}

/// Until somebody asks for the tribes of the other games there are those of the map and one line that
/// lets the others in, and out again. Whoever has one of them keeps it, and in a room the host decides.
#[test]
fn only_the_tribes_of_the_map() {
    let on_map = |mut d: Desk| {
        let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S4 && !m.single_player && m.needs.is_none()).cloned().unwrap();
        let path = m.path().unwrap().display().to_string();
        d.show("maps");
        d.say(&format!("map:{path}"), What::Press);
        d.say(&format!("map:{path}"), What::Press);
        d.wait(0.5);
        d
    };
    let names = |d: &Desk| {
        let page = d.menu.on_top().expect("the list");
        let Some(Body::Items(l)) = page.part("main") else { panic!("no list") };
        (l.items.iter().map(|i| i.name.to_string()).collect::<Vec<_>>(), l.heads.len())
    };
    let home = ["By chance", "Romans", "Vikings", "Mayans", "Trojans", "Tribes from other games"];
    let mut d = on_map(desk(sample::full()));
    let own = d.menu.world.setup.as_ref().unwrap().person(0, 0).and_then(|p| p.place).expect("a place");
    d.click(&format!("tribe:{own}"));
    assert_eq!(names(&d).0, home);
    assert_eq!(names(&d).1, 0, "nothing to tell apart");
    d.click("foreign");
    let (all, heads) = names(&d);
    assert!(all.len() > home.len() && heads >= 2 && all[..home.len()] == home, "{all:?}");
    // somebody takes one, and lets no others in: that one stays, in the match and in the list
    let egyptians = Tribe { game: GameId::S3, number: 1 };
    assert!(d.menu.world.setup.as_mut().unwrap().apply(0, Wish::Tribe { local: 0, tribe: Some(egyptians) }));
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    d.click("foreign");
    assert_eq!(d.asked(|o| matches!(o, Out::Set { key, value: 0 } if key == "guests")), 1);
    assert_eq!(d.menu.world.setup.as_ref().unwrap().place(own).unwrap().tribe, Some(egyptians));
    let (all, _) = names(&d);
    assert!(all.len() == home.len() + 1 && all.contains(&"Egyptians".to_string()), "{all:?}");

    // in a room
    let told = |d: &Desk| d.menu.world.setup.as_ref().unwrap().options.iter().any(|o| *o == ("guests".to_string(), 1));
    let mut d = on_map(desk(sample::full()));
    d.menu.world.lobby.door = Door::Lan;
    assert!(!told(&d));
    d.click(&format!("tribe:{own}"));
    d.click("foreign");
    assert!(told(&d), "the others hear of it");
    d.click("foreign");
    assert!(!told(&d));
}

/// Widelands is still being tried out as a whole: that stands in the room and at its tribes, and nothing
/// has to be turned on for it. Nothing of the kind stands at the four games of The Settlers.
#[test]
fn whole_games_on_trial() {
    assert_eq!(GameId::ALL.map(is_on_trial), GameId::ALL.map(|g| g == GameId::Wl));
    for (game, rules) in [(GameId::S2, GameId::S2), (GameId::S4, GameId::S4), (GameId::S2, GameId::Wl)] {
        let mut w = sample::full();
        let like = w.options.iter().find(|o| o.key == "guests").cloned().unwrap();
        w.options.push(Opt { key: "experimental".into(), value: 0, ..like });
        let mut d = desk(w);
        let m = d.menu.world.maps.iter().find(|m| m.players >= 2 && m.game == game && !m.single_player && m.needs.is_none()).cloned().unwrap();
        let path = m.path().unwrap().display().to_string();
        d.show("maps");
        d.say(&format!("map:{path}"), What::Press);
        d.say(&format!("map:{path}"), What::Press);
        d.wait(0.5);
        let s = d.menu.world.setup.as_mut().unwrap();
        assert!(s.set_rules(rules));
        let first = s.all_tribes(1)[0];
        assert_eq!(first.game, rules);
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        // (beside the button for what is experimental)
        assert_eq!(d.texts().iter().any(|t| t.contains("Experimental") && !t.contains("Experimental:")), rules == GameId::Wl, "{rules:?}: the map");
        assert!(d.menu.world.setup.as_mut().unwrap().apply(0, Wish::Tribe { local: 0, tribe: Some(first) }));
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        assert_eq!(d.texts().iter().any(|t| t == "Experimental"), rules == GameId::Wl, "{rules:?}: the line");
    }
}

/// Somebody who only wants to look around gets to the menu without a game.
#[test]
fn a_first_start_without_a_game() {
    let mut d = first_start("allowed");
    d.click("go-on");
    assert_eq!(d.menu.page(), "welcome");
    // "back" on the first page leaves the program, after a question
    let mut d = first_start("allowed");
    d.plug_pad(1);
    d.frame();
    d.push(1, B::Up);
    d.push(1, B::East);
    d.wait(0.3);
    assert!(d.ui.is_open("message"));
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Quit), 1);
}

/// A game that lacks something is what the page begins with; it does not count as here.
#[test]
fn a_game_that_lacks_something() {
    let mut d = first_start("broken");
    assert!(d.menu.world.have().is_empty());
    assert!(d.reads("incomplete") && d.reads("S4_Main.exe"));
    d.click("choose");
    assert_eq!(d.asked(|o| *o == Out::ChooseFolder("s4".into())), 1);
    // the system has no window for folders
    d.menu.type_folder(&mut d.ui, "s4");
    d.wait(0.3);
    assert!(d.ui.is_open("message"));
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "message".into(), id: "text".into(), index: 0, what: What::Text("/games/s4".into()) });
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Folder { tag: "s4".into(), folder: "/games/s4".into() }), 1);
}

#[test]
fn a_random_map() {
    let mut d = desk(sample::full());
    d.show("generator");
    assert_eq!(d.asked(|o| matches!(o, Out::Generate(_))), 1, "there is a picture at once");
    let last = |d: &Desk| d.client.done.iter().rev().find_map(|o| if let Out::Generate(r) = o { Some(r.clone()) } else { None }).unwrap();
    let first = last(&d);
    d.say("dial:water", What::Slide(70.0));
    assert_eq!(last(&d).values["water"], Setting::Number(70));
    // at first there are the basics only, the rest is one press away
    let tabs = |d: &Desk| if let Some(Body::Pick(p)) = d.menu.shown().part("tabs") { p.names.len() } else { 0 };
    assert_eq!(tabs(&d), 2);
    assert!(d.reads("Teams") && !d.reads("Mountains") && !d.reads("Surprise me") && !d.reads("Changed under"));
    d.say("group", What::Choose(1));
    assert!(tabs(&d) > 3 && d.reads("Mountains") && !d.reads("Teams"));
    d.say("dial:mountains", What::Slide(55.0));
    d.say("dial:mountains", What::More);
    assert!(d.reads("Mountains (kept)"));
    for _ in 0..5 {
        d.click("surprise");
        assert_eq!(last(&d).values["mountains"], Setting::Number(55), "it was kept");
    }
    assert_ne!(last(&d).seed, first.seed);
    d.say("group", What::Choose(0));
    assert_eq!(tabs(&d), 2);
    assert!(d.reads("Changed under"), "whoever sees only the basics knows that there is more");
    d.click("copy");
    let (code, recipe) = (d.client.clipboard.clone(), last(&d));
    assert!(code.starts_with("WuselMap2-"));
    for _ in 0..7 {
        d.click("undo");
    }
    assert_eq!(last(&d), first);
    d.client.clipboard = code;
    d.click("plans");
    d.click("paste");
    d.click("answer:1");
    assert_eq!((d.menu.page(), last(&d)), ("generator", recipe.clone()));
    d.say("group", What::Choose(1));
    d.click("sketch");
    let drawn = Recipe { sketch: Some("land".into()), ..recipe.clone() };
    assert_eq!(last(&d), drawn);
    d.say("group", What::Choose(0));
    d.say("dial:water", What::Slide(30.0));
    d.click("reseed");
    assert_eq!(last(&d).sketch, drawn.sketch, "another map from the same sketch");
    d.click("no-sketch");
    assert_eq!(last(&d).sketch, None);
    for _ in 0..3 {
        d.click("undo");
    }
    assert_eq!(last(&d), drawn);
    d.click("take");
    assert_eq!(d.menu.page(), "free");
    assert_eq!(d.asked(|o| *o == Out::OpenGenerated(drawn.clone())), 1);
}

/// "n" shows another random map, and with shift the one before it comes back.
#[test]
fn from_one_random_map_to_the_next() {
    let shown = |d: &Desk| {
        let of = |o: &Out| match o {
            Out::Generate(r) => Some(format!("{r:?}")),
            Out::MakeKey(k) => Some(k.to_string()),
            _ => None,
        };
        d.client.done.iter().rev().find_map(of).expect("a map")
    };
    for (page, setting, to) in [("generator", "dial:water", What::Slide(30.0)), ("map-key", "key-size", What::Choose(3))] {
        let mut d = desk(sample::full());
        d.show("generator");
        if page == "map-key" {
            d.click("map-key");
        }
        assert_eq!(d.menu.page(), page);
        let first = shown(&d);
        d.shifted(Key::KeyN);
        assert_eq!(shown(&d), first, "there is none before it");
        d.key(Key::KeyN);
        let second = shown(&d);
        d.key(Key::KeyN);
        let third = shown(&d);
        assert!(first != second && second != third);
        d.shifted(Key::KeyN);
        assert_eq!(shown(&d), second);
        d.click("undo");
        assert_eq!(shown(&d), first);
        d.click("reseed");
        assert_eq!(shown(&d), second, "the ones somebody went back from come first");
        // other settings are kept for the next map, and go with the one before
        d.say(setting, to);
        let other = shown(&d);
        d.shifted(Key::KeyN);
        assert_eq!(shown(&d), second);
        d.key(Key::KeyN);
        assert!(![first, second, third, other].contains(&shown(&d)), "a new one with these settings");
        assert_eq!(d.menu.page(), page);
    }
}

/// On the page of Settlers IV the map after one that somebody went back from is that one, whatever was changed between
/// them, and the button says whether it is or a new one. What can be pasted is offered only if it is another map, and what
/// was done stands on its button for a moment.
#[test]
fn there_and_back_on_the_page_of_four() {
    use wusel_ui::node::Sign;
    for ours in [false, true] {
        let mut d = desk(World { only: Some(GameId::S4), ..sample::maps_world() });
        d.show("maps");
        // (which of the tabs it is depends on what else there is)
        let there = (0..6).any(|n| {
            d.say("folders", What::Choose(n));
            ["map-key", "generator"].contains(&d.menu.page())
        });
        assert!(there, "no page of random maps");
        if ours {
            d.say("key-generator", What::Choose(1));
        }
        d.wait(0.3);
        assert!(d.menu.wants_clipboard());
        let shown = |d: &Desk| {
            let of = |o: &Out| match o {
                Out::Generate(r) => Some(format!("{r:?}")),
                Out::MakeKey(k) => Some(k.to_string()),
                _ => None,
            };
            d.client.done.iter().rev().find_map(of).expect("a map")
        };
        let sign = |d: &Desk, slot: &str, name: &str| match d.menu.shown().part(slot) {
            Some(Body::Items(l)) => l.items.iter().find(|i| i.id == id(name)).and_then(|i| i.sign),
            _ => None,
        };
        let first = shown(&d);
        assert_eq!(sign(&d, "act", "reseed"), Some(Sign::Dice));
        d.click("reseed");
        let second = shown(&d);
        d.say("key-players", What::Choose(2));
        d.say("dial:players", What::Choose(2));
        let third = shown(&d);
        assert!(first != second && second != third, "{ours}");
        d.click("undo");
        d.click("undo");
        assert_eq!((shown(&d), sign(&d, "act", "reseed")), (first, Some(Sign::Right)));
        d.click("reseed");
        assert_eq!((shown(&d), sign(&d, "act", "reseed")), (second, Some(Sign::Right)));
        d.click("reseed");
        assert_eq!((shown(&d), sign(&d, "act", "reseed")), (third.clone(), Some(Sign::Dice)), "that was the last one");
        d.click("reseed");
        assert_ne!(shown(&d), third);

        // the map that was copied can be pasted as soon as it is not the one that is shown, also after somebody was elsewhere
        d.click("copy");
        d.wait(2.0);
        d.menu.done_long_enough(&mut d.ui);
        assert_eq!(sign(&d, "more", "paste"), None, "it is that very map");
        let (code, copied) = (d.client.clipboard.clone(), d.client.shared.clone());
        d.menu.clipboard(&mut d.ui, &code, |_| copied.clone());
        assert_eq!(sign(&d, "more", "paste"), None, "still that map, read from the clipboard");
        d.click("reseed");
        assert_eq!(sign(&d, "more", "paste"), Some(Sign::Paste), "now it is another one");
        d.click("undo");
        assert_eq!(sign(&d, "more", "paste"), None);
        d.menu.clipboard(&mut d.ui, "", |_| None);

        // nothing of ours lies there, then a map, and it stays until it is the one that is shown
        assert_eq!(sign(&d, "more", "paste"), None);
        d.menu.clipboard(&mut d.ui, "a letter to somebody", |_| None);
        assert!(d.menu.at_clipboard().is_none() && sign(&d, "more", "paste").is_none());
        let theirs = "Try this: RD_LSGN5SF0!";
        d.client.clipboard = theirs.into();
        d.menu.clipboard(&mut d.ui, theirs, |_| None);
        assert_eq!(sign(&d, "more", "paste"), Some(Sign::Paste));
        d.click("paste");
        assert_eq!((shown(&d).as_str(), sign(&d, "more", "paste")), ("LSGN5SF0", Some(Sign::Check)));
        d.wait(2.0);
        d.menu.done_long_enough(&mut d.ui);
        assert_eq!(sign(&d, "more", "paste"), None);
        d.click("copy");
        assert_eq!((d.client.clipboard.as_str(), sign(&d, "more", "copy"), sign(&d, "more", "paste")), ("LSGN5SF0", Some(Sign::Check), None));
        d.wait(2.0);
        d.menu.done_long_enough(&mut d.ui);
        assert_eq!(sign(&d, "more", "copy"), Some(Sign::Copy));
        d.click("reseed");
        assert_eq!(sign(&d, "more", "paste"), Some(Sign::Paste), "now it is another one");
    }
}

/// The maps Settlers IV itself makes: everything is in the key.
#[test]
fn a_map_from_a_key() {
    let mut d = desk(sample::full());
    d.show("generator");
    d.click("map-key");
    assert_eq!(d.menu.page(), "map-key");
    let last = |d: &Desk| {
        let key = |o: &Out| if let Out::MakeKey(k) = o { Some(*k) } else { None };
        d.client.done.iter().rev().find_map(key).expect("there is a picture at once")
    };
    let first = last(&d);
    let of = |seed, size, land, minerals, mirror, players| wusel_mapkeys::MapKey::from(wusel_mapkeys::Key { seed, size, land, minerals, mirror, players });
    let sides = of(first.seed(), 1024, 90, 15, wusel_mapkeys::Mirror::Both, 8);
    assert_eq!(first, sides, "two teams, west against east");
    assert!(d.reads(&first.title()));
    d.click("reset");
    assert_eq!(last(&d), wusel_mapkeys::Key { seed: first.seed(), ..Default::default() }.into(), "as the original begins");
    d.click("sides");
    assert_eq!(last(&d), sides);
    d.say("key-size", What::Choose(12));
    d.say("key-land", What::Choose(8));
    d.say("key-minerals", What::Choose(2));
    d.say("key-mirror", What::Choose(1));
    d.say("key-players", What::Choose(5));
    d.say("key-seed", What::Text("520375".into()));
    assert_eq!(last(&d).to_string(), "LSGN5SF0");
    d.click("copy");
    assert_eq!(d.client.clipboard, "LSGN5SF0", "the original takes it, too");
    // larger than the original offers: a text of ours instead of its key, until somebody has one of those
    d.say("key-size", What::Choose(16));
    assert_eq!((last(&d).size(), last(&d).to_string().as_str()), (2048, "LGGN5SF04"));
    assert!(d.reads("larger than in the original") && !d.reads("or in The Settlers IV"));
    d.click("copy");
    assert_eq!(d.client.clipboard, "LGGN5SF04");
    d.say("key-text", What::Text("LSGN5SF0".into()));
    assert_eq!(last(&d).size(), 1024);
    // so have equal parts that the original does not know, and not every number of players fits
    d.say("key-mirror", What::Choose(9));
    assert_eq!((last(&d).players(), last(&d).to_string().as_str()), (6, "LSGN5SF0G"));
    assert!(d.reads("does not have these equal parts") && !d.reads("or in The Settlers IV"));
    d.say("key-mirror", What::Choose(5));
    assert_eq!(last(&d).players(), 4);
    d.say("key-text", What::Text("LSGN5SF0".into()));
    // something else can be typed, but not be played on
    d.say("key-text", What::Text("LSGN".into()));
    assert!(d.reads("no key of a map"));
    d.click("take");
    assert_eq!(d.menu.page(), "map-key");
    d.say("key-text", What::Text("rd_lsg0u650".into()));
    assert_eq!((last(&d).seed(), last(&d).players()), (170_944, 6));
    d.click("reseed");
    assert_ne!(last(&d).seed(), 170_944);
    d.client.clipboard = "Try this: RD_LSGN5SF0!".into();
    d.click("paste");
    assert_eq!(last(&d).to_string(), "LSGN5SF0");
    let asked = |d: &Desk| d.asked(|o| matches!(o, Out::Generate(_)));
    let before = asked(&d);
    d.push(1, B::East);
    assert_eq!((d.menu.page(), asked(&d)), ("generator", before + 1), "our own map is seen again");
    d.click("map-key");
    assert_eq!(last(&d).to_string(), "LSGN5SF0", "and the other one, too");
    // (teams change nothing of the map)
    let pictures = d.asked(|o| matches!(o, Out::MakeKey(_)));
    d.say("key-teams", What::Choose(1));
    assert_eq!(d.asked(|o| matches!(o, Out::MakeKey(_))), pictures);
    d.click("take");
    assert_eq!((d.menu.page(), asked(&d)), ("free", before + 1));
    let path: PathBuf = "RD_LSGN5SF0.s4world".into();
    let key: wusel_mapkeys::MapKey = "LSGN5SF0".parse().unwrap();
    assert_eq!(d.asked(|o| *o == Out::OpenKey { key, teams: 2 }), 1);
    let setup = d.menu.world.setup.as_ref().unwrap();
    assert_eq!((setup.map.name.as_str(), setup.places.len()), ("RD_LSGN5SF0", 6));
    assert_eq!(setup.places.iter().map(|p| p.team).collect::<Vec<_>>(), [1, 1, 1, 2, 2, 2], "everybody against his image");
    assert_eq!(d.menu.match_picture(setup), Some(Picture::Map(path)));
}

/// With a game chosen the random maps begin as in the menu for all of them.
#[test]
fn a_chosen_game_does_not_change_what_random_maps_begin_with() {
    use wusel_mapkeys::{Key, MapKey, Mirror};
    // (with what people play)
    let usual = Key { seed: 0, size: 1024, land: 90, minerals: 15, mirror: Mirror::Short, players: 8 };
    for (world, begins, sizes) in [(sample::original(GameId::S4), usual, 17)] {
        let mut d = desk(world);
        d.show("maps");
        let random = match d.menu.shown().part("tabs") {
            Some(Body::Pick(p)) => p.names.iter().position(|n| &**n == "Random map").expect("a tab for them"),
            _ => usize::MAX,
        };
        if random < usize::MAX {
            d.say("folders", What::Choose(random));
        } else {
            d.menu.open(&mut d.ui, "start");
            d.wait(0.3);
            d.click("single");
            d.wait(0.3);
            d.click("generator");
        }
        assert_eq!(d.menu.page(), "map-key");
        let key = d.client.done.iter().rev().find_map(|o| if let Out::MakeKey(k) = o { Some(*k) } else { None });
        let Some(MapKey::S4(key)) = key else { panic!("there is a picture at once") };
        assert_eq!(key, Key { seed: key.seed, ..begins });
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { panic!("no settings") };
        let size = all.iter().find(|e| *d.menu.name_of(e.id) == *"key-size").expect("a size");
        assert!(matches!(&size.value, Value::Choice { names, .. } if names.len() == sizes));
    }
}

/// In the menu of Settlers IV a random map is arranged with all a match on it needs, and that goes along.
#[test]
fn a_random_map_with_what_its_match_needs() {
    let mut d = desk(sample::original(GameId::S4));
    d.menu.world.memory = Default::default();
    d.show("maps");
    d.say("folders", What::Choose(2));
    assert_eq!(d.menu.page(), "map-key");
    let mode = |d: &Desk| match d.menu.shown().part("story") {
        Some(Body::Story { title, .. }) => title.to_string(),
        _ => panic!("no story"),
    };
    assert_eq!(mode(&d), "HGHG");
    d.say("key-goods", What::Choose(3));
    assert_eq!(mode(&d), "HGMG");
    d.say("key-minerals", What::Choose(0));
    assert_eq!(mode(&d), "LGMG");
    d.say("key-minerals", What::Choose(2));
    d.say("key-goods", What::Choose(2));
    assert_eq!(mode(&d), "HGLG", "many ores, few goods to begin with");
    // the land is seen, but for whoever does not want that
    let seen = |d: &Desk| matches!(d.menu.shown().part("story"), Some(Body::Story { pic: Some(_), .. }));
    d.wait(0.3);
    assert!(seen(&d));
    d.say("key-preview", What::Switch(false));
    assert!(!seen(&d));
    d.show("start");
    d.show("maps");
    d.say("folders", What::Choose(2));
    assert!(seen(&d), "it is there again the next time");
    d.say("key-goods", What::Choose(2));
    d.click("take");
    assert_eq!(d.menu.page(), "free");
    let setup = d.menu.world.setup.clone().expect("its map is there");
    let peace = setup.options.iter().find(|o| o.0 == "peace_time").map(|o| o.1);
    assert_eq!((setup.goods, peace), (1, Some(wusel_match::options::peace_time(60))));
    // nobody has played on it yet, and as soon as somebody has it is there the next time, with much of everything again
    let recent = |d: &Desk| d.menu.world.memory.random.played.len();
    assert_eq!(recent(&d), 0);
    d.say("begin", What::Press);
    d.wait(0.3);
    assert_eq!((d.asked(|o| matches!(o, Out::Start(_))), recent(&d)), (1, 1));
    d.show("maps");
    d.say("folders", What::Choose(2));
    let page = d.menu.shown();
    let Some(Body::Options(all)) = page.part("main") else { panic!("no settings") };
    let played = all.iter().find(|e| *d.menu.name_of(e.id) == *"key-played").expect("those that were played");
    assert!(!played.off && matches!(&played.value, Value::Choice { names, .. } if !names.is_empty()));
    let goods = all.iter().find(|e| *d.menu.name_of(e.id) == *"key-goods").and_then(|e| e.value.chosen()).map(|c| c.trim_end().to_string());
    assert_eq!(goods.as_deref(), Some("Many"));
    // our own generator has the same settings at the same places
    d.say("key-generator", What::Choose(1));
    assert_eq!((d.menu.page(), mode(&d)), ("generator", "HGHG".to_string()));
    let ores = |d: &Desk| match d.menu.shown().part("main") {
        Some(Body::Options(all)) => all.iter().find(|e| *d.menu.name_of(e.id) == *"dial:richness").and_then(|e| e.value.chosen()).map(|c| c.trim_end().to_string()),
        _ => None,
    };
    assert_eq!(ores(&d).as_deref(), Some("Large"));
    d.say("dial:richness", What::Choose(0));
    d.say("key-goods", What::Choose(3));
    assert_eq!((ores(&d).as_deref(), mode(&d)), (Some("Small"), "LGMG".to_string()));
}

/// In the menu of Settlers IV friends are no tab beside the matches: they narrow the list down.
#[test]
fn matches_with_friends() {
    let mut d = desk(sample::original(GameId::S4));
    d.menu.world.online.service = Service::On;
    d.show("online");
    let rooms = |d: &Desk| match d.menu.shown().part("list") {
        Some(Body::Items(l)) => l.items.len(),
        _ => 0,
    };
    d.say("net", What::Choose(0));
    d.menu.world.online.rooms.iter_mut().for_each(|r| r.friends = false);
    d.menu.refresh(&mut d.ui);
    let all = rooms(&d);
    d.say("room-known", What::Switch(true));
    assert!(rooms(&d) < all, "{} of {all}", rooms(&d));
    // whose name stands on the first page: they, and their friends beside them
    d.menu.home(&mut d.ui);
    d.wait(0.3);
    d.say("people", What::Press);
    assert_eq!(d.menu.page(), "profile");
    d.say("profile-tab", What::Choose(1));
    let friend = format!("friend:{}", d.menu.world.online.friends[0].id);
    assert!(d.menu.page() == "profile" && d.row(&friend).is_some() && d.menu.shown().part("code").is_some());
}

/// Settlers III has two settings of its own; seed and players are ours.
#[test]
fn a_map_like_those_of_settlers_iii() {
    use wusel_mapkeys::{MapKey, Mirror, s3::Key};
    let mut d = desk(sample::full());
    d.show("maps");
    d.click("map-key");
    d.say("key-seed", What::Text("77".into()));
    let last = |d: &Desk| {
        let key = |o: &Out| if let Out::MakeKey(k) = o { Some(*k) } else { None };
        d.client.done.iter().rev().find_map(key).expect("there is a picture at once")
    };
    let four = last(&d);
    assert!(matches!(four, MapKey::S4(_)));
    d.say("game", What::Choose(0));
    let MapKey::S3(first) = last(&d) else { panic!("{:?}", last(&d)) };
    assert_eq!(first, Key { seed: first.seed, ..Key::default() }, "begins as the original does");
    assert!(d.reads(&last(&d).title()));
    d.say("key-seed", What::Text("520375".into()));
    d.say("key-players", What::Choose(5));
    // (from here on everybody has an opposite)
    d.say("key-mirror", What::Choose(3));
    d.say("key-size", What::Choose(1));
    let key = Key { seed: 520_375, size: 448, mirror: Mirror::Both, players: 8 };
    assert_eq!(last(&d), key.into());
    d.click("copy");
    assert_eq!(d.client.clipboard, format!("RD_{key}"));
    d.say("game", What::Choose(1));
    assert_eq!(last(&d), four, "every game keeps its key");
    d.click("paste");
    assert_eq!(last(&d), key.into(), "a key brings its game with it");
    d.say("key-text", What::Text(Key { seed: 9, ..key }.to_string().to_lowercase()));
    assert_eq!(last(&d), Key { seed: 9, ..key }.into());
    d.click("take");
    assert_eq!(d.menu.page(), "free");
    let path = MapKey::S3(Key { seed: 9, ..key }).path();
    assert_eq!(d.asked(|o| *o == Out::OpenKey { key: Key { seed: 9, ..key }.into(), teams: 0 }), 1);
    let setup = d.menu.world.setup.as_ref().unwrap();
    assert_eq!(setup.places.len(), 8);
    assert_eq!(d.menu.match_picture(setup), Some(Picture::Map(path)));
}

/// A key is known wherever a text of ours is.
#[test]
fn a_key_is_pasted_anywhere() {
    let mut d = desk(sample::full());
    d.show("presets");
    d.client.clipboard = " LSGN5SF0\n".into();
    d.click("paste");
    d.wait(0.3);
    assert_eq!(d.menu.page(), "map-key");
    assert!(d.reads("RD_LSGN5SF0"));
}

/// The page with the small pictures: one press changes the map, and the list of numbers grows.
#[test]
fn symmetry_and_copies() {
    let mut d = desk(sample::full());
    d.show("generator");
    d.click("symmetry");
    assert_eq!(d.menu.page(), "symmetry");
    let last = |d: &Desk| d.client.done.iter().rev().find_map(|o| if let Out::Generate(r) = o { Some(r.clone()) } else { None }).unwrap();
    d.click("kind:half_turn");
    assert_eq!(last(&d).values["symmetry"], Setting::Name("half_turn".into()));
    d.say("dial:tiles_across", What::Choose(7));
    d.say("dial:tiles_across", What::Choose(11));
    d.say("dial:tiles_down", What::Choose(1));
    d.say("dial:tiles_mirrored", What::Switch(true));
    let r = last(&d);
    assert_eq!((&r.values["tiles_across"], &r.values["tiles_down"]), (&Setting::Number(12), &Setting::Number(2)));
    assert_eq!(r.values["tiles_mirrored"], Setting::On(true));
    d.click("done");
    assert_eq!(d.menu.page(), "generator");
}

#[test]
fn saves() {
    let mut d = desk(sample::full());
    // (all of one map: that is no reason for folders)
    d.menu.world.saves.iter_mut().for_each(|s| s.map = "Green Valley".into());
    d.show("saves");
    d.push(1, B::South);
    d.wait(0.2);
    assert_eq!(d.asked(|o| *o == Out::Load("save-0".into())), 1, "the newest one with one press");
    d.click("delete");
    assert_eq!(d.asked(|o| matches!(o, Out::DeleteSave(_))), 0, "it asks first");
    assert!(!d.reads("earlier courses"), "there are none");
    d.click("answer:0");
    // (more goes than the one line says)
    d.menu.world.saves[0].courses = 2;
    d.show("saves");
    d.click("delete");
    assert!(d.reads("earlier courses"));
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::DeleteSave("save-0".into())), 1);
    d.click("rename");
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "message".into(), id: "text".into(), index: 0, what: What::Text("Winter".into()) });
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::RenameSave { id: "save-0".into(), name: "Winter".into() }), 1);
    // nothing starts that is broken
    d.say("save:save-4", What::Press);
    d.say("save:save-4", What::Press);
    assert!(d.ui.is_open("message") && d.asked(|o| matches!(o, Out::Load(_))) == 1);
}

/// The menu has the maps first, and then the savegames of one.
#[test]
fn saves_of_a_map() {
    let first = |d: &Desk| match d.menu.shown().part("list") {
        Some(Body::Items(l)) => l.items.iter().map(|i| i.name.to_string()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let mut d = desk(sample::full());
    d.menu.world.saves.iter_mut().filter(|s| s.map == "Lost Islands").for_each(|s| s.written += 100_000_000);
    d.menu.world.saves[1].map = String::new();
    d.show("saves");
    let unsaved = d.menu.world.saves.iter().find(|s| s.unsaved).unwrap().name.clone();
    // what nobody has saved, the maps, the one that was played last before the other, and what is of none
    assert_eq!(first(&d), [&*unsaved, "Lost Islands", "Green Valley", "Evening 1"]);
    let title = d.menu.shown().title.to_string();
    d.say("folder:Lost Islands", What::Press);
    d.wait(0.3);
    let page = d.menu.shown();
    assert_eq!((&*page.title, d.menu.page()), ("Lost Islands", "saves"));
    let of_it = d.menu.world.saves.iter().filter(|s| s.map == "Lost Islands").count();
    assert_eq!(first(&d).len(), of_it);
    assert_eq!(d.asked(|o| matches!(o, Out::Load(_))), 0);
    d.click("load");
    assert_eq!(d.asked(|o| *o == Out::Load("save-2".into())), 1);
    // back to the maps, and only then away
    d.click("back");
    assert_eq!((d.menu.shown().title.to_string(), d.menu.page(), first(&d).len()), (title, "saves", 4));
    d.click("back");
    assert_ne!(d.menu.page(), "saves");
    // whoever searches finds those of all maps, and nobody has to have it like that
    d.show("saves");
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "saves".into(), id: "search".into(), index: 0, what: What::Text("evening".into()) });
    assert!(first(&d).len() > 20 && first(&d).iter().all(|n| n.starts_with("Evening")));
    let mut d = desk(sample::full());
    let switch = d.menu.world.options.iter().find(|o| matches!(o.kind, OptKind::Switch)).unwrap().clone();
    d.menu.world.options.push(Opt { key: "save_folders".into(), value: 0, ..switch });
    d.show("saves");
    assert_eq!(first(&d).len(), d.menu.world.saves.len());
}

/// A match writes itself down, and what it has written is savegame and replay in one: it is listed once, and
/// everything that can be done with it is beside it.
#[test]
fn a_match_is_listed_once() {
    let mut w = sample::full();
    w.saves.truncate(4);
    w.replays.truncate(3);
    for (n, s) in w.saves.iter_mut().enumerate() {
        (s.name, s.map) = (format!("Evening {n}"), "Green Valley".into());
        (s.auto, s.unsaved, s.network, s.elsewhere, s.whole) = (false, false, false, false, n < 3);
        (s.broken, s.build) = (None, None);
        // (two of three have something to watch, and the third file is of a build that says nothing of it)
        if let Some(r) = w.replays.get_mut(n).filter(|_| n < 2) {
            (r.id, r.network, r.still, r.kept, r.needs, r.parent) = (s.id.clone(), false, Still::Over, false, None, None);
        }
    }
    w.replays[1].needs = Some(Needs { version: "0.2.900".into(), way: Way::Here });
    let mut d = desk(w);
    d.show("saves");
    d.wait(0.3);
    let on = |d: &Desk, name: &str| d.menu.shown().item(name.into()).map(|i| !i.locked);
    let all = ["load", "earlier", "watch", "together", "keep", "rename", "delete"];
    assert_eq!(all.map(|b| on(&d, b)), [Some(true); 7]);
    let named = |d: &Desk, name: &str| d.menu.shown().item(name.into()).map_or(String::new(), |i| i.name.to_string());
    assert_eq!(["load", "keep"].map(|b| named(&d, b)), ["Play on", "Favourite"]);
    let people = d.menu.world.replays[0].players.join(", ");
    assert!(d.reads(&people), "{:?}", d.texts());
    d.say("earlier", What::Press);
    assert_eq!(d.asked(|o| *o == Out::StartEarlier("save-0".into())), 1);
    d.show("saves");
    d.say("watch", What::Press);
    assert_eq!(d.asked(|o| *o == Out::WatchReplay("save-0".into())), 1);
    d.show("saves");
    d.say("keep", What::Press);
    assert_eq!(d.asked(|o| *o == Out::KeepReplay { id: "save-0".into(), keep: true }), 1);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    let signs = |d: &Desk| match d.menu.shown().part("list") {
        Some(Body::Items(l)) => l.items.iter().map(|i| i.sign).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert_eq!(signs(&d), [Some(Sign::Star), None, None, None]);
    assert_eq!(named(&d, "keep"), "No longer a favourite");
    // rules that are others now: it goes on, and the release that made it shows it
    d.say("save:save-1", What::Press);
    assert_eq!(["load", "earlier", "watch", "together"].map(|b| on(&d, b)), [Some(true), Some(false), Some(true), Some(false)]);
    d.say("watch", What::Press);
    assert_eq!(d.asked(|o| *o == Out::OtherRelease { version: "0.2.900".into(), errand: Errand::Replay("save-1".into()) }), 1);
    // nothing to watch: everything stays where it is, and nothing says why
    for other in ["save:save-2", "save:save-3"] {
        d.show("saves");
        d.say(other, What::Press);
        assert_eq!(all.map(|b| on(&d, b)), [Some(true), Some(false), Some(false), Some(false), Some(false), Some(true), Some(true)], "{other}");
    }
    // the page of the replays has what is left, and whoever comes from the profile finds the match
    d.show("replays");
    d.wait(0.3);
    let names = |d: &Desk| match d.menu.shown().part("list") {
        Some(Body::Items(l)) => l.items.iter().map(|i| i.name.to_string()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert_eq!(names(&d), ["Match 3"]);
    d.show("profile");
    d.say("last:save-1", What::Press);
    d.wait(0.3);
    assert_eq!((d.menu.page(), names(&d).len()), ("saves", 4));
    d.say("watch", What::Press);
    assert_eq!(d.asked(|o| matches!(o, Out::OtherRelease { .. })), 2);
    d.show("profile");
    d.say("last:replay-2", What::Press);
    assert_eq!(d.menu.page(), "replays");
}

/// The match that runs writes itself down: the page for saving says so, and does not offer it its own file.
#[test]
fn the_match_below_is_written_down() {
    let mut w = sample::full();
    w.saves.truncate(3);
    for (n, s) in w.saves.iter_mut().enumerate() {
        (s.name, s.map) = (format!("Evening {n}"), "Green Valley".into());
        (s.auto, s.unsaved, s.network, s.elsewhere, s.whole) = (false, false, false, false, n < 2);
        (s.broken, s.build) = (None, None);
    }
    w.saving = Some(Saving { lost: String::new(), seconds: 3725, file: "save-0".into(), ..sample::saving() });
    let mut d = desk(w);
    d.menu.open_saving(&mut d.ui, false);
    d.wait(0.3);
    assert_eq!(&*d.menu.shown().note, "Green Valley · 1:02:05 · saved");
    let there = |d: &Desk, name: &str| d.menu.shown().item(name.into()).is_some();
    assert!(!d.reads("Evening 0") && d.reads("Evening 1") && d.reads("Evening 2"), "{:?}", d.texts());
    // another match is not written over (it is the first here), a savegame is
    assert!(there(&d, "load") && !there(&d, "overwrite"));
    d.say("save:save-2", What::Press);
    assert!(there(&d, "overwrite"));
}

/// The savegames of a match that runs below.
#[test]
fn saving_a_match() {
    let asked = |d: &Desk, what: Out| d.asked(|o| *o == what);
    let list = |d: &Desk| d.menu.world.saves.iter().filter(|s| !s.network && !s.elsewhere).cloned().collect::<Vec<_>>();
    let mut d = desk(sample::full());
    d.menu.world.saves.iter_mut().skip(1).step_by(2).for_each(|s| s.map = "Lost Islands".into());
    d.menu.world.saves.iter_mut().step_by(2).for_each(|s| s.map = "Green Valley".into());
    d.menu.open_saving(&mut d.ui, false);
    d.wait(0.3);
    // whoever does nothing else saves it under a new name
    d.push(1, B::South);
    assert_eq!(asked(&d, Out::SaveMatch("Green Valley - 24 Dec 20.15".into())), 1);
    let typed = |d: &mut Desk, name: &str, page: &str, text: &str| {
        d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: page.into(), id: name.into(), index: 0, what: What::Text(text.into()) });
    };
    typed(&mut d, "save-name", "saving", " Winter ");
    d.click("save");
    assert_eq!(asked(&d, Out::SaveMatch("Winter".into())), 1);
    // one that is there already is not lost without a question
    let there = list(&d).into_iter().find(|s| !s.auto && !s.unsaved).unwrap();
    typed(&mut d, "save-name", "saving", &there.name.to_uppercase());
    d.click("save");
    assert_eq!(asked(&d, Out::SaveMatch(there.name.clone())), 0);
    d.click("answer:1");
    assert_eq!(asked(&d, Out::SaveMatch(there.name.clone())), 1);
    // the one nobody has saved is the first of this map, and the other map is a press away
    assert!(d.reads("Saved automatically") && d.reads("Green Valley") && d.reads("Lost Islands"));
    let listed = |d: &Desk, name: &str| d.texts().iter().any(|t| t == name);
    assert!(listed(&d, "Evening 8") && !listed(&d, &there.name));
    d.say("save:save-6", What::Press);
    assert_eq!(asked(&d, Out::Load("save-6".into())), 0, "it was the first one: now it asks what is lost");
    assert!(d.ui.is_open("message") && d.reads("7 minutes ago"));
    d.click("answer:1");
    assert_eq!(asked(&d, Out::Load("save-6".into())), 1);
    assert!(d.menu.shown().item("overwrite".into()).is_none(), "the next one would take its place");
    assert_eq!(there.map, "Lost Islands");
    d.say("folder:Lost Islands", What::Press);
    d.wait(0.3);
    assert!(!listed(&d, "Evening 8") && listed(&d, &there.name));
    // (its first one is chosen at once)
    d.click("overwrite");
    d.click("answer:1");
    assert_eq!(asked(&d, Out::SaveMatch(there.name.clone())), 2);
    d.click("delete");
    d.click("answer:1");
    assert_eq!(asked(&d, Out::DeleteSave(there.id.clone())), 1);
    // few are not searched, and what is written about the match counts, too
    typed(&mut d, "search", "saving", "lost islands");
    assert!(d.menu.shown().item("load".into()).is_some());
    typed(&mut d, "search", "saving", "nothing like that");
    d.wait(0.3);
    assert!(d.reads("Nothing found") && d.menu.shown().item("load".into()).is_none());
    // in a network nobody can load, and theirs are others
    d.menu.world.saving = Some(Saving { network: true, can_load: false, ..sample::saving() });
    d.menu.refresh(&mut d.ui);
    typed(&mut d, "search", "saving", "");
    d.say("folder:Green Valley", What::Press);
    let shown = d.menu.shown();
    assert!(shown.item("overwrite".into()).is_some() && shown.item("load".into()).is_none());
    // whether somebody cheated is said there too
    for network in [true, false] {
        d.menu.world.saves.iter_mut().for_each(|s| s.cheated = false);
        d.menu.world.saving = Some(Saving { network, ..sample::saving() });
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        assert!(!d.reads("With cheats"));
        d.menu.world.saves.iter_mut().filter(|s| s.network == network).for_each(|s| s.cheated = true);
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        assert!(d.reads("With cheats"), "network: {network}");
    }
}

/// Another build on this machine has savegames, too: they can be loaded and, after a question that says
/// whose they are, deleted. Nothing else is done to them, and whoever saves gets one of their own.
#[test]
fn saves_of_another_build() {
    let mut d = desk(sample::full());
    let w = &mut d.menu.world;
    w.saves.truncate(3);
    let of = |s: &mut wusel_menu::world::Save, name: &str, build: Option<&str>| {
        (s.name, s.map, s.build) = (name.into(), "Green Valley".into(), build.map(Into::into));
        (s.auto, s.unsaved, s.network, s.elsewhere, s.broken) = (false, false, false, false, None);
    };
    of(&mut w.saves[0], "Winter", Some("Launcher build"));
    of(&mut w.saves[1], "Winter", None);
    of(&mut w.saves[2], "Spring", Some("Launcher build"));
    d.show("saves");
    d.wait(0.2);
    assert!(d.reads("Launcher build") && d.reads("your own savegames"));
    assert!(d.menu.shown().item("rename".into()).is_none_or(|i| i.locked));
    let signs: Vec<Option<Sign>> = match d.menu.shown().part("list") {
        Some(Body::Items(l)) => l.items.iter().map(|i| i.sign).collect(),
        _ => Vec::new(),
    };
    assert_eq!(signs, [Some(Sign::Swap), None, Some(Sign::Swap)]);
    d.click("delete");
    assert!(d.reads("belongs to another build (Launcher build)"));
    assert_eq!(d.asked(|o| matches!(o, Out::DeleteSave(_))), 0);
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::DeleteSave("save-0".into())), 1);
    d.click("load");
    assert_eq!(d.asked(|o| *o == Out::Load("save-0".into())), 1);
    // over a match
    d.menu.open_saving(&mut d.ui, false);
    d.wait(0.3);
    assert!(d.reads("Launcher build"));
    d.say("save:save-2", What::Press);
    let shown = d.menu.shown();
    assert!(["overwrite", "rename"].iter().all(|n| shown.item((*n).into()).is_none()) && shown.item("delete".into()).is_some());
    // theirs is no reason for a question, for it stays; one's own is
    let typed = |d: &mut Desk, text: &str| {
        d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "saving".into(), id: "save-name".into(), index: 0, what: What::Text(text.into()) });
    };
    typed(&mut d, "Spring");
    d.click("save");
    assert_eq!(d.asked(|o| *o == Out::SaveMatch("Spring".into())), 1);
    typed(&mut d, "Winter");
    d.click("save");
    assert_eq!(d.asked(|o| *o == Out::SaveMatch("Winter".into())), 0);
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::SaveMatch("Winter".into())), 1);
}

/// Neither a long name nor a short list moves what stands at the right end of the lines, nor the titles over it.
#[test]
fn columns_of_savegames() {
    for many in [true, false] {
        let mut d = desk(sample::full());
        let w = &mut d.menu.world;
        if !many {
            w.saves.truncate(5);
        }
        w.saves.iter_mut().step_by(2).for_each(|s| (s.auto, s.unsaved, s.name) = (false, false, "Before the whole settlement at the big river in the north was built anew ".repeat(3)));
        let when: Vec<String> = w.saves.iter().map(|s| s.when.clone()).collect();
        d.menu.open_saving(&mut d.ui, false);
        d.wait(0.3);
        let ends = |is: &dyn Fn(&str) -> bool| d.ui.texts().iter().filter(|t| is(&t.text)).map(|t| (t.at.right(), t.fits)).collect::<Vec<_>>();
        let (title, lines) = (ends(&|t| t == "Saved"), ends(&|t| when.iter().any(|w| w == t)));
        assert_eq!(title.len(), 1);
        assert!(lines.len() > 2 && lines.iter().all(|(x, fits)| *fits && (x - title[0].0).abs() < 1.5), "{title:?} {lines:?}");
    }
}

#[test]
fn leaving_a_match() {
    for (save, answer, away) in [(true, "answer:0", Away::Stay), (true, "answer:1", Away::Leave), (true, "answer:2", Away::Save), (false, "answer:1", Away::Leave)] {
        let mut d = desk(sample::full());
        d.menu.world.bare = true;
        d.menu.refresh(&mut d.ui);
        d.menu.ask_leaving(&mut d.ui, "Last saved 7 minutes ago.", save);
        d.wait(0.3);
        assert!(d.reads("Last saved 7 minutes ago.") && d.reads("Save and leave") == save);
        d.click(answer);
        assert_eq!(d.asked(|o| *o == Out::Away(away)), 1, "{answer}");
    }
}

/// Other data arrives while somebody is in the middle of a list.
#[test]
fn the_focus_stays() {
    let mut d = desk(sample::full());
    d.show("online");
    d.push(1, B::Down);
    d.push(1, B::Down);
    d.wait(0.3);
    let before = d.ui.focused(0).unwrap();
    let name = d.menu.world.online.rooms[before.index].id.clone();
    // a new match appears above
    let r = Room { id: "new".into(), name: "New".into(), ..d.menu.world.online.rooms[0].clone() };
    d.menu.world.online.rooms.insert(0, r);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    let after = d.ui.focused(0).unwrap();
    assert_eq!(d.menu.world.online.rooms[after.index].id, name);
    // and it goes away altogether
    d.menu.world.online.rooms.clear();
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.ui.focused(0).is_some());
}

#[test]
fn computer_players_of_ones_own() {
    let mut d = desk(sample::full());
    d.click("extras");
    d.click("minds");
    assert_eq!(d.menu.page(), "minds");
    d.click("share");
    assert!(d.client.clipboard.starts_with("WuselAi2-"));
    d.click("paste");
    assert!(d.ui.is_open("message") && d.reads("Old fox"));
    d.click("answer:1");
    assert_eq!(d.asked(|o| matches!(o, Out::TakeMind(m) if m.id == "mind-0")), 1);
    d.click("new");
    assert_eq!(d.asked(|o| *o == Out::NewMind), 1);

    /// An editor from outside.
    struct Editor(u32);
    impl wusel_menu::Insert for Editor {
        fn page(&self, _: &World, _: &words::Say) -> wusel_ui::page::Page {
            let items = vec![wusel_ui::page::Item::new("more", &format!("pressed {}", self.0)), wusel_ui::page::Item::new("done", "Done")];
            wusel_ui::page::Page::new("x", "x", "Editor").with("main", Body::Items(wusel_ui::page::Items::new("all", items)))
        }
        fn event(&mut self, _: &mut wusel_ui::ui::Ui, w: &mut World, e: &wusel_ui::ui::Event) -> bool {
            if e.what == What::Press && e.id == "more".into() {
                self.0 += 1;
            }
            let done = e.what == What::Press && e.id == "done".into();
            if done {
                w.minds[0].name = "New fox".into();
            }
            done
        }
    }
    d.menu.insert(&mut d.ui, Box::new(Editor(0)));
    d.wait(1.0);
    d.click("more");
    assert!(d.reads("pressed 1"));
    d.click("done");
    d.wait(0.5);
    assert_eq!(d.menu.page(), "minds");
    assert!(d.reads("New fox"));
}

#[test]
fn questions_of_the_client() {
    let mut d = desk(sample::full());
    let q = Question { id: "cloud".into(), title: "Which one?".into(), answers: vec!["Mine".into(), "The other".into()], ..Question::default() };
    d.menu.ask(&mut d.ui, q.clone());
    d.wait(0.3);
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Answer { id: "cloud".into(), answer: 1, text: String::new() }), 1);
    d.menu.ask(&mut d.ui, q);
    d.wait(0.3);
    d.push(1, B::East);
    assert_eq!(d.asked(|o| *o == Out::Answer { id: "cloud".into(), answer: 0, text: String::new() }), 1);
}

/// Typing in the chat on a real keyboard sends the line.
#[test]
fn chat() {
    let mut d = desk(sample::room_world());
    d.show("free");
    d.click("say");
    for k in [Key::KeyH, Key::KeyI, Key::Enter] {
        d.key(k);
    }
    d.wait(0.2);
    assert_eq!(d.asked(|o| *o == Out::Say("hi".into())), 1, "{:?}", d.client.done);
}

/// What the others said last can be read without opening anything, however much was said and
/// however little room there is. (With the largest letters all of it is behind a button.)
#[test]
fn what_was_said_last_can_be_read() {
    for (name, screen) in screens() {
        let mut w = sample::room_world();
        w.lobby.chat = (1..=12).map(|n| ("Bruno".to_string(), format!("This is line {n}."))).collect();
        let mut d = Desk::new("paper", "en", screen, w);
        d.show("free");
        d.wait(0.5);
        if d.ui.room().h < 640.0 {
            continue;
        }
        let seen: Vec<_> = d.ui.texts().iter().filter(|t| t.text.contains("This is line 12.")).collect();
        assert!(!seen.is_empty(), "{name}: nothing of the chat is there");
        for t in seen {
            assert!(t.text.contains("This is line 11.") && t.at.h > 1.5 * t.size, "{name}: {t:?}");
        }
    }
}

#[test]
fn the_program_sets_itself_up() {
    use wusel_menu::{SetupStep::*, world::Settled};
    let mut d = Desk::new("night", "en", screens()[2].1, sample::full());
    d.menu = Menu::new(sample::full(), sample::say("en"));
    d.menu.open(&mut d.ui, "setup");
    // everything that can be set is a line with a good answer, and there is one large button
    let set = |d: &Desk| -> Vec<&str> {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("set") else { return Vec::new() };
        let known = ["setup-folder", "setup-in-menu", "setup-on-desktop", "setup-newest", "setup-keep", "setup-stay-settings", "setup-stay-copies"];
        known.into_iter().filter(|n| all.iter().any(|e| e.id == (*n).into())).collect()
    };
    let buttons = |d: &Desk| -> Vec<(String, bool)> {
        let page = d.menu.shown();
        let Some(Body::Items(all)) = page.part("act") else { return Vec::new() };
        all.items.iter().map(|i| (d.menu.name_of(i.id).to_string(), i.rank == Rank::Main)).collect()
    };
    let last = |d: &mut Desk| std::mem::take(&mut d.client.done).into_iter().filter_map(|o| if let Out::Installing(s) = o { Some(s) } else { None }).next_back();
    assert_eq!(set(&d), ["setup-folder", "setup-in-menu", "setup-on-desktop"]);
    assert_eq!(buttons(&d), [("setup-ok".to_string(), true)]);
    d.say("setup-on-desktop", What::Switch(true));
    assert_eq!(d.menu.world.installing.as_ref().and_then(|s| s.on_desktop), Some(true));
    d.say("setup-folder", What::Press);
    assert_eq!(last(&mut d), Some(Choose));
    d.wait(0.3);
    d.click("setup-ok");
    assert_eq!(last(&mut d), Some(Install));
    // a newer version than the one in this file is offered instead of it, and nobody has to take it
    assert!(!d.reads("is out"));
    d.menu.world.installing.as_mut().unwrap().newest = Some(("99.0".into(), 90 << 20));
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("Version 99.0 is out, this file has"));
    let newest = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("set") else { panic!("no switches") };
        all.iter().find(|e| e.id == "setup-newest".into()).map(|e| (matches!(e.value, Value::Switch(true)), e.help.contains("90.0 MB"))).unwrap()
    };
    assert_eq!(newest(&d), (true, true));
    d.say("setup-newest", What::Switch(false));
    assert_eq!((newest(&d).0, d.menu.world.installing.as_ref().unwrap().takes()), (false, None));
    d.wait(0.3);
    assert!(!d.reads("is out"));
    // it is there already, and newer than this one: nothing to do, and it can be started
    let s = d.menu.world.installing.as_mut().unwrap();
    (s.newest, s.installed) = (None, Some("99.1".into()));
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("There is nothing to do") && !d.reads("Bring Wusel up to date"));
    assert_eq!(buttons(&d).last(), Some(&("setup-open".to_string(), true)));
    d.say("setup-open", What::Press);
    assert_eq!(last(&mut d), Some(Open));
    // an older one; the savegames stay unless somebody says otherwise
    d.menu.world.installing.as_mut().unwrap().installed = Some("0.1.900".into());
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(!d.reads("There is nothing to do"));
    assert_eq!(buttons(&d).last(), Some(&("setup-ok".to_string(), true)));
    d.say("setup-remove", What::Press);
    let s = d.menu.world.installing.as_mut().unwrap();
    (s.program, s.copies, s.only) = (124 << 20, 4 << 30, vec!["The Settlers III".into()]);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert_eq!(last(&mut d), None, "first a page that says what goes and what stays");
    // (of copies that cannot be made again somebody has to decide)
    assert!(d.reads("124.0 MB") && d.reads("stay as they are"), "{:?}", d.texts());
    assert_eq!(set(&d), ["setup-stay-settings", "setup-stay-copies"]);
    for (settings, copies) in [(true, true), (true, false), (false, true)] {
        d.say("setup-stay-settings", What::Switch(!settings));
        d.say("setup-stay-copies", What::Switch(!copies));
        for (answer, step) in [(0, None), (1, Some(Remove { settings, copies }))] {
            d.say("setup-ok", What::Press);
            assert_eq!(last(&mut d), None, "asked first");
            d.click(&format!("answer:{answer}"));
            assert_eq!(last(&mut d), step);
        }
    }
    d.say("setup-stay-settings", What::Switch(true));
    d.say("setup-stay-copies", What::Switch(true));
    d.say("setup-ok", What::Press);
    assert_eq!(last(&mut d), Some(Remove { settings: false, copies: false }), "nothing is lost: there is nothing to ask");
    // copies that can be made again go with the program, and the page says so
    d.menu.world.installing.as_mut().unwrap().only.clear();
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(set(&d) == ["setup-stay-settings"] && d.reads("4.0 GB"));
    d.say("setup-ok", What::Press);
    assert_eq!(last(&mut d), Some(Remove { settings: false, copies: true }));
    // nothing twice
    d.menu.world.installing.as_mut().unwrap().part = Some(0.5);
    d.say("setup-ok", What::Press);
    assert_eq!(last(&mut d), None);
    // it is done, and one press goes on with the games
    let s = d.menu.world.installing.as_mut().unwrap();
    (s.part, s.done) = (None, Some(Settled::There));
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("Installed") && d.reads("3 of 4 found"), "{:?}", d.texts());
    d.click("setup-play");
    assert_eq!(last(&mut d), Some(Play));
    d.menu.world.installing.as_mut().unwrap().done = Some(Settled::Gone);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    d.click("setup-close");
    assert_eq!(last(&mut d), Some(Close));
}

/// While it goes on each line says what is done, what runs and what comes: with a version that is loaded first, and without.
#[test]
fn what_the_program_is_doing() {
    let states = |part: f32, loads: bool| -> Vec<(bool, String)> {
        let mut w = sample::full();
        let s = w.installing.as_mut().unwrap();
        (s.part, s.newest) = (Some(part), loads.then(|| ("99.0".into(), 90 << 20)));
        let mut d = desk(w);
        d.show("setup");
        let page = d.menu.shown();
        let Some(Body::Items(rows)) = page.part("rows") else { panic!("no lines") };
        rows.items.iter().map(|i| (i.sign == Some(Sign::Check), i.note.to_string())).collect()
    };
    let (done, runs, soon) = ((true, String::new()), (false, "working …".to_string()), (false, "soon".to_string()));
    let is = |n: usize| -> Vec<(bool, String)> { (0..4).map(|i| (if i < n { &done } else if i == n { &runs } else { &soon }).clone()).collect() };
    for (part, loads, n) in [(0.0, true, 0), (0.79, true, 0), (0.85, true, 1), (0.95, true, 2), (1.0, true, 3), (0.0, false, 1), (0.5, false, 1), (0.9, false, 2), (1.0, false, 3)] {
        assert_eq!(states(part, loads), is(n), "{part}, {loads}");
    }
}

/// What did not work is tried once more, and the way back leads to where one can choose again.
#[test]
fn the_setup_that_did_not_work() {
    let broken = |full: Option<u64>| {
        let mut w = sample::full();
        let s = w.installing.as_mut().unwrap();
        (s.failed, s.full) = (Some("Nothing can be written there.".into()), full);
        let mut d = desk(w);
        d.show("setup");
        d
    };
    let mut d = broken(None);
    assert!(d.reads("Nothing can be written there.") && d.at("setup-folder").is_some());
    d.click("setup-ok");
    assert_eq!(d.asked(|o| *o == Out::Installing(SetupStep::Install)), 1);
    let mut d = broken(Some(300 << 20));
    assert!(d.reads("too little room") && d.reads("300.0 MB"), "{:?}", d.texts());
    d.click("setup-less");
    d.wait(0.3);
    assert!(d.menu.world.installing.as_ref().is_some_and(|s| s.failed.is_none() && s.full.is_none()));
    assert!(d.reads("The Settlers I to IV in one program") && d.asked(|o| matches!(o, Out::Installing(_))) == 0);
}

/// A newer version before the first page: what it brings, how far it is, and always a way past it.
#[test]
fn the_newest_comes_first() {
    let mut d = desk(sample::full());
    d.menu = Menu::new(sample::full(), sample::say("en"));
    d.menu.world.news.retain(|n| n.version != "0.3.1");
    d.menu.world.news.insert(0, News { version: "99.0".into(), lines: ["• One: boats", "• Two: rafts", "• Three", "• Four"].map(String::from).into(), ..News::default() });
    d.menu.world.update = Update::Loading("99.0".into(), 0.42);
    // the way past it is offered to whoever has waited for a while
    d.menu.world.update_waits = false;
    d.menu.open(&mut d.ui, "update");
    d.wait(0.3);
    assert!(d.at("play").is_none() && d.reads("42 %"));
    let bar = d.ui.rect(id("update-bar"));
    d.menu.world.update_waits = true;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.at("play").is_some());
    assert_eq!(d.ui.rect(id("update-bar")), bar, "nothing jumps");
    // all of it, for there is room
    assert!(d.reads("Version 99.0 is here") && ["One: boats", "Two: rafts", "Three", "Four"].iter().all(|t| d.reads(t)) && !d.reads(" more") && d.reads("42 %"));
    d.menu.world.update = Update::Ready("99.0".into());
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("starts now") && d.reads("100 %"));
    let past = |d: &mut Desk| std::mem::take(&mut d.client.done).into_iter().filter(|o| *o == Out::PlayOld).count();
    d.click("play");
    assert_eq!(past(&mut d), 1);
    d.push(1, B::East);
    assert_eq!(past(&mut d), 1, "back is the same");
    // nobody comes back to it
    d.menu.open(&mut d.ui, "start");
    d.wait(0.3);
    assert!(d.menu.page() == "start");
    // whoever did not want to wait hears nothing more of it when it is ready, but finds it
    d.menu.world.update = Update::Ready("99.0".into());
    d.menu.refresh(&mut d.ui);
    d.menu.tell_update(&mut d.ui);
    d.wait(0.3);
    assert!(!d.reads("One: boats") && d.reads("Version 99.0 is ready"));
    // one that is made to be tried says so
    d.menu.world.update = Update::Loading("99.0-3".into(), 0.42);
    d.menu.open(&mut d.ui, "update");
    d.wait(0.3);
    assert!(d.reads("Test version 99.0-3 is here"));
}

/// One that comes while somebody is in the menu: a window over the start page, once for each version.
#[test]
fn a_newer_version_says_so_once() {
    let mut d = desk(sample::full());
    let told = |d: &mut Desk, to: Update| {
        d.menu.world.update = to;
        d.menu.refresh(&mut d.ui);
        d.menu.tell_update(&mut d.ui);
        d.wait(0.4);
        d.reads("is here")
    };
    // not over another page, and not without one
    d.show("options");
    assert!(!told(&mut d, Update::Ready("99.0".into())));
    d.menu.open(&mut d.ui, "start");
    d.wait(0.5);
    assert!(!told(&mut d, Update::None));
    assert!(told(&mut d, Update::Ready("99.0".into())) && d.reads("Restart now") && d.reads("Later"));
    // (few words, however much there is)
    assert!(d.reads("and 34 more"), "{:?}", d.texts());
    d.click("answer:0");
    assert_eq!(d.asked(|o| *o == Out::RestartNow), 0);
    assert!(!told(&mut d, Update::Ready("99.0".into())));
    // with a controller, and yes
    assert!(told(&mut d, Update::Ready("99.1".into())));
    d.push(1, B::East);
    assert!(!told(&mut d, Update::Ready("99.1".into())));
    assert!(told(&mut d, Update::Ready("99.2".into())));
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::RestartNow), 1);
    // all of it in the same window, and a press beside it does not close it
    assert!(told(&mut d, Update::Ready("99.3".into())));
    d.click_at((5.0, HD.h - 5.0), 0.0);
    d.wait(0.4);
    assert!(d.reads("is here"));
    d.click("show-all");
    d.wait(0.4);
    assert!(d.reads("is here") && !d.reads("and 34 more") && d.reads("Restart now") && d.at("show-all").is_none(), "{:?}", d.texts());
    d.click("back");
    d.wait(0.4);
    assert!(!d.reads("is here"));
    assert_eq!(d.asked(|o| *o == Out::RestartNow), 1);
    // whoever wants to be asked first sees it being loaded after that
    assert!(told(&mut d, Update::There("99.4".into())) && d.reads("Load and restart"));
    d.click("answer:1");
    assert_eq!((d.asked(|o| *o == Out::LoadUpdate), d.menu.page()), (1, "update"));
}

/// No room for a newer version: a line on the start page, until somebody has read it.
#[test]
fn no_room_is_said_once() {
    let mut d = desk(sample::full());
    d.menu.world.news.clear();
    (d.menu.world.update, d.menu.world.update_came) = (Update::Full("99.0".into(), 5 << 20), true);
    d.menu.open(&mut d.ui, "start");
    d.menu.tell_update(&mut d.ui);
    d.wait(0.5);
    assert!(d.reads("Version 99.0 is there") && !d.reads("is here"));
    d.click("news");
    assert!(d.reads("5.0 MB are missing"));
    let button = if d.reads("Later") { "later" } else { "ok" };
    d.click(button);
    d.menu.open(&mut d.ui, "start");
    d.wait(0.5);
    assert!(!d.reads("Version 99.0 is there"));
    assert_eq!(d.asked(|o| matches!(o, Out::NewsSeen)), 1);
}

#[test]
fn a_copy_of_the_games() {
    use wusel_menu::OwnStep::*;
    let mut d = Desk::new("night", "en", screens()[2].1, sample::full());
    d.menu.open(&mut d.ui, "start");
    d.show("sources");
    d.click("places");
    d.say("own-copies", What::Press);
    let last = |d: &mut Desk| std::mem::take(&mut d.client.done).into_iter().filter_map(|o| if let Out::Own(s) = o { Some(s) } else { None }).next_back();
    assert_eq!(last(&mut d), Some(Look));
    let on = |d: &Desk| -> Vec<String> { d.menu.world.own_copies.as_ref().unwrap().wanted().map(|r| r.tag.clone()).collect() };
    let story = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Story { text, .. }) = page.part("story") else { panic!("no text") };
        text.to_string()
    };
    // what is so now: II is read from its copy
    d.say("own-leave", What::Press);
    assert!(story(&d).contains("The Settlers II: read from /home/anna/Wusel Engine/games"), "{}", story(&d));
    d.say("own-make", What::Press);
    // IV was begun: it goes on. The graphics lie in its copy.
    assert!(story(&d).contains("340.0 MB are there"), "{}", story(&d));
    d.say("own:s4", What::Switch(false));
    assert_eq!(on(&d), ["s3"]);
    d.say("own:hd", What::Switch(true));
    assert_eq!(on(&d), ["s3", "s4", "hd"]);
    d.say("own-ok", What::Press);
    assert_eq!(last(&mut d), Some(Make));
    d.menu.world.own_copies.as_mut().unwrap().now = Some(("s3".into(), 0.42));
    assert!(story(&d).contains("42 %"));
    d.say("own-ok", What::Press);
    assert_eq!(last(&mut d), Some(Stop));
    d.menu.world.own_copies.as_mut().unwrap().now = None;
    // no room
    d.menu.world.own_copies.as_mut().unwrap().free = Some(1 << 30);
    d.say("own-ok", What::Press);
    assert!(last(&mut d).is_none() && story(&d).contains("does not fit"), "{}", story(&d));
    // back again, after a question
    d.say("own-drop", What::Press);
    d.say("own-ok", What::Press);
    assert_eq!(last(&mut d), None);
    d.click("answer:0");
    assert_eq!(last(&mut d), None);
    d.say("own-ok", What::Press);
    d.click("answer:1");
    assert_eq!(last(&mut d), Some(Drop));
    // another edition has more than the copy: that comes along, and is said first
    let lacks = wusel_menu::world::Lacks { maps: 82, films: 18, sounds: 22, pictures: 0, texts: 14, manuals: 1, bytes: 320 << 20 };
    let c = d.menu.world.own_copies.as_mut().unwrap();
    c.rows[0].lacks = Some(lacks);
    c.rows[2].begun = 0;
    d.menu.refresh(&mut d.ui);
    d.say("own-more", What::Press);
    assert!(story(&d).contains("82 maps, 18 films, 22 sounds and voices, texts in 14 languages, 1 manual"), "{}", story(&d));
    d.say("own-ok", What::Press);
    assert_eq!(last(&mut d), Some(More));
    // nothing is copied for somebody who only looks
    d.menu.world.own_copies.as_mut().unwrap().rows.iter_mut().for_each(|r| (r.begun, r.done, r.used, r.lacks) = (0, false, false, None));
    d.say("own-leave", What::Press);
    assert!(story(&d).contains("installed in"), "{}", story(&d));
    d.say("own-ok", What::Press);
    assert_eq!((last(&mut d), d.menu.page()), (None, "places"));
}

/// Copies of an earlier version are made anew after a yes, and the button is the bar; whoever says "later" is asked at the next
/// start.
#[test]
fn copies_are_made_anew_once() {
    use wusel_menu::world::Anew;
    let world = || World { anew: Anew { games: vec!["s3".into(), "s4".into()], ..Anew::default() }, ..sample::full() };
    let asked = || {
        let mut d = desk(world());
        d.show("options");
        d.menu.tell_anew(&mut d.ui);
        assert_eq!(d.menu.page(), "options", "not away from another page");
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
        d.menu.tell_anew(&mut d.ui);
        d.wait(0.5);
        assert_eq!(d.menu.page(), "anew");
        d
    };
    let begun = |d: &Desk| d.asked(|o| *o == Out::Own(OwnStep::Anew));
    let mut d = asked();
    assert!(d.reads("Savegames, settings and your maps stay") && d.reads("The Settlers III") && d.reads("The Settlers IV"));
    d.say("anew-later", What::Press);
    d.wait(0.5);
    d.menu.tell_anew(&mut d.ui);
    assert_eq!((d.menu.page(), begun(&d)), ("start", 0));
    let mut d = asked();
    d.say("anew-ok", What::Press);
    // (the client tells how far it is)
    d.menu.world.own_copies.as_mut().unwrap().now = Some(("s3".into(), 0.42));
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("42 %"));
    d.say("anew-ok", What::Press);
    assert_eq!(begun(&d), 1);
    // the program runs once more, and then it goes on by itself
    d.menu.world.own_copies.as_mut().unwrap().waits = true;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("Close the other window"));
    d.menu.world.own_copies.as_mut().unwrap().waits = false;
    d.menu.world.anew = Anew { told: true, ..Anew::default() };
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("Everything is ready"));
    d.say("anew-ok", What::Press);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "start");
}

/// A folder with a path that is too long for the files of the games: a shorter one is proposed before anything is copied.
#[test]
fn a_folder_that_lies_too_deep() {
    let asked = || {
        let mut w = sample::full();
        w.installing.as_mut().unwrap().shorter = Some(r"D:\Wusel Engine".into());
        let mut d = desk(w);
        d.show("setup");
        d.say("setup-ok", What::Press);
        d.wait(0.4);
        assert!(d.ui.is_open("message") && d.reads("The folder lies too deep"));
        assert_eq!(d.asked(|o| matches!(o, Out::Installing(_) | Out::Folder { .. })), 0);
        d
    };
    let mut d = asked();
    d.click("answer:0");
    assert_eq!(d.asked(|o| *o == Out::Installing(SetupStep::Choose)), 1);
    let mut d = asked();
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Folder { tag: "setup".into(), folder: r"D:\Wusel Engine".into() }), 1);
}

/// Gigabytes of finer pictures for Settlers IV are loaded only after a yes, and it is asked once.
#[test]
fn the_finer_pictures_are_asked_about() {
    let with = |finer: Fetch| Getting { done: vec!["s4".into()], finer: Some(finer), finer_bytes: 2_159_913_124, ..Getting::default() };
    let fetched = |d: &Desk, on: bool| d.asked(|o| *o == Out::Fetch { finer: true, on });
    let opened = |phone: bool| {
        let mut w = World { only: Some(GameId::S4), unsettled: vec!["s4".into()], preset: 2, getting: Getting::default(), ..sample::full() };
        w.can.phone = phone;
        let mut d = desk(w);
        d.menu.open(&mut d.ui, "landscape");
        d.wait(0.3);
        d.menu.settling(&mut d.ui, Some(Settles::default()));
        d.menu.getting(&mut d.ui, with(Fetch::Away));
        d.wait(0.4);
        d
    };
    // (on a phone only whoever wants them)
    assert!(!opened(true).ui.is_open("message"));
    for (answer, yes) in [(0, false), (2, true)] {
        let mut d = opened(false);
        assert!(d.ui.is_open("message") && d.reads("2.2 GB"), "{:?}", d.texts());
        // (who made them can be looked at meanwhile)
        d.click("answer:1");
        assert!(d.ui.is_open("message") && d.asked(|o| matches!(o, Out::Web(w) if w.contains("settlers4-hd.com"))) == 1);
        d.click(&format!("answer:{answer}"));
        d.wait(0.3);
        assert_eq!((fetched(&d, true), fetched(&d, false)), (yes.into(), 0));
        d.menu.getting(&mut d.ui, with(if yes { Fetch::Coming(0.1) } else { Fetch::Away }));
        d.wait(0.3);
        assert!(!d.ui.is_open("message") && d.reads("10 %") == yes, "{:?}", d.texts());
        // whoever wants them after all, or not any more, chooses how fine it shall be
        if yes {
            d.say("graphics:0", What::Press);
            assert_eq!(fetched(&d, false), 1);
        } else {
            d.say("graphics:2", What::Press);
            d.wait(0.3);
            assert!(d.ui.is_open("message"));
        }
    }
    // they do not come: one can play without them, or try once more
    for (answer, yes) in [(0, false), (1, true)] {
        let mut d = opened(false);
        d.click("answer:2");
        d.wait(0.3);
        d.menu.getting(&mut d.ui, with(Fetch::Coming(0.3)));
        d.menu.getting(&mut d.ui, with(Fetch::Failed("no net".into())));
        d.wait(0.4);
        assert!(d.reads("The HD patch does not load") && d.reads("no net"), "{:?}", d.texts());
        d.click(&format!("answer:{answer}"));
        assert_eq!((fetched(&d, true), fetched(&d, false)), (1 + usize::from(yes), usize::from(!yes)));
    }
}

/// An option as the pages before the menu need it.
fn plain_option(w: &World, key: &str, kind: OptKind, value: i32) -> Opt {
    Opt { key: key.into(), kind, presets: None, value, rule: false, off: None, ..w.options[0].clone() }
}

/// All that Settlers IV is asked about, and it is set: which way the map goes, where the wheel zooms to, how fine the graphics
/// are, how loud it is.
#[test]
fn how_a_game_is_set_up() {
    let world = |g: GameId, t: &str| {
        let mut w = World { only: Some(g), unsettled: vec![t.into()], preset: 2, grounds: Grounds::Never, ..sample::original(g) };
        w.getting = Getting { done: vec![t.into()], finer: Some(Fetch::Here), finer_bytes: 2_159_913_124, ..Getting::default() };
        w.options.retain(|o| !["drag_land", "zoom_to_pointer", "hd_graphics", "sharpen", "music_volume", "fx_volume", "fullscreen"].contains(&&*o.key));
        let number = |to: i32| OptKind::Choice((0..=to).map(|n| Named::is(&n.to_string(), &n.to_string())).collect());
        let percent = || OptKind::Amount { from: 0, to: 100, step: 5, unit: "%".into() };
        for (key, kind, value) in [("drag_land", OptKind::Switch, 0), ("zoom_to_pointer", OptKind::Switch, 0), ("hd_graphics", number(2), 2), ("sharpen", number(4), 4), ("music_volume", percent(), 70), ("fx_volume", percent(), 0), ("fullscreen", OptKind::Switch, 1)] {
            let o = plain_option(&w, key, kind, value);
            w.options.push(o);
        }
        w
    };
    let set = |key: &str, value: i32| {
        let key = key.to_string();
        move |o: &Out| *o == Out::Set { key: key.clone(), value }
    };
    let opened = |g: GameId, t: &str| {
        let mut d = desk(world(g, t));
        d.menu.open(&mut d.ui, "landscape");
        d.wait(0.5);
        d
    };
    let mut d = opened(GameId::S4, "s4");
    // (nobody hears music before they were asked how loud it shall be)
    assert!(d.menu.is_quiet());
    d.click("drag:with");
    assert_eq!(d.asked(set("drag_land", 1)), 1);
    assert!(d.reads("70%") && !d.reads("700"), "{:?}", d.texts());
    d.click("quiet:music_volume");
    assert_eq!(d.asked(set("music_volume", 0)), 1);
    d.wait(0.3);
    assert!(d.reads("off"));
    d.click("quiet:music_volume");
    assert_eq!(d.asked(set("music_volume", 70)), 1, "as loud as it was");
    d.click("quiet:fx_volume");
    assert_eq!(d.asked(set("fx_volume", 70)), 1, "and if it never was, as loud as usual");
    d.say("loud:fx_volume", What::Slide(100.0));
    assert_eq!(d.asked(set("fx_volume", 100)), 1);
    d.wait(0.3);
    assert!(d.reads("100%") && !d.reads("1000"), "{:?}", d.texts());
    // sharp, as their makers mean them, and as the original has them
    d.click("graphics:1");
    assert_eq!((d.asked(set("sharpen", 3)), d.asked(set("hd_graphics", 2))), (1, 0));
    d.click("graphics:0");
    assert_eq!(d.asked(set("hd_graphics", 0)), 1);
    d.click("graphics:2");
    assert_eq!((d.asked(set("hd_graphics", 2)), d.asked(set("sharpen", 4))), (1, 1));
    // the pointer is chosen for whoever comes the first time, and it counts when they go on
    assert_eq!(d.asked(set("zoom_to_pointer", 1)), 0);
    d.click("settle-ok");
    d.wait(0.5);
    assert_eq!((d.asked(set("zoom_to_pointer", 1)), d.menu.page(), d.menu.is_quiet()), (1, "start", false));
    let mut d = opened(GameId::S4, "s4");
    d.click("wheel:middle");
    d.click("settle-ok");
    assert_eq!(d.asked(|o| matches!(o, Out::Set { key, .. } if key == "zoom_to_pointer")), 0);
    // the others have no wheel, no grounds and no finer pictures to choose from
    for (g, t) in [(GameId::S1, "s1"), (GameId::S2, "s2"), (GameId::S3, "s3")] {
        let mut d = opened(g, t);
        for name in ["wheel:pointer", "graphics:0", "ground:0"] {
            assert!(d.at(name).is_none(), "{t}: {name}");
        }
        for name in ["drag:with", "drag:against", "screen:full", "loud:music_volume", "loud:fx_volume", "settle-ok"] {
            assert!(d.at(name).is_some(), "{t}: {name}");
        }
    }
}

/// The first set-up asks in each game: the whole screen, or a window. It waits for the copy, and nothing leads past that.
#[test]
fn the_first_set_up_of_each_game() {
    for (g, t) in [(GameId::S1, "s1"), (GameId::S2, "s2"), (GameId::S3, "s3"), (GameId::S4, "s4")] {
        let mut w = World { only: Some(g), unsettled: vec![t.into()], preset: 2, ..sample::full() };
        w.games.iter_mut().filter(|x| x.tag == t).for_each(|x| x.folder = Some("/games/it".into()));
        w.getting = Getting::default();
        let any = w.options[0].clone();
        w.options.push(Opt { key: "fullscreen".into(), kind: OptKind::Switch, presets: None, value: 1, rule: false, off: None, ..any });
        let mut d = desk(w);
        d.menu.open(&mut d.ui, "landscape");
        d.wait(0.5);
        assert!(d.reads("Full screen") && d.reads("Window"), "{t}");
        d.say("screen:window", What::Press);
        assert_eq!(d.asked(|o| *o == Out::Set { key: "fullscreen".into(), value: 0 }), 1);
        d.menu.settling(&mut d.ui, Some(Settles { copy: Some(Fetch::Coming(0.42)), ..Settles::default() }));
        d.wait(0.3);
        assert!(d.reads("42 %") && !d.reads("wait"), "{t}");
        d.say("settle-ok", What::Press);
        d.wait(0.3);
        assert_eq!(d.menu.page(), "landscape");
        // (to another game one can go at any time, and this one asks again then)
        d.key(Key::Escape);
        d.wait(0.5);
        assert_eq!(d.menu.page(), "games");
        d.click(&format!("look:{t}"));
        d.wait(0.5);
        assert_eq!(d.menu.page(), "landscape");
        d.menu.settling(&mut d.ui, Some(Settles { copy: Some(Fetch::Here), ..Settles::default() }));
        d.wait(0.3);
        d.click("settle-ok");
        d.wait(0.5);
        assert_eq!(d.menu.page(), "start");
    }
}

/// Where everything lies, and only what somebody has ticked can go.
#[test]
fn where_it_all_is() {
    use wusel_menu::PlacesStep::*;
    let mut d = Desk::new("night", "en", screens()[2].1, sample::full());
    d.menu.open(&mut d.ui, "start");
    d.show("sources");
    d.click("places");
    let last = |d: &mut Desk| std::mem::take(&mut d.client.done).into_iter().filter_map(|o| if let Out::Places(s) = o { Some(s) } else { None }).next_back();
    assert_eq!((d.menu.page(), last(&mut d)), ("places", Some(Look)));
    d.say("place:saves", What::Press);
    assert_eq!(d.asked(|o| *o == Out::ShowFolder("/home/anna/.local/share/wusel-engine/saves".into())), 1);
    // (nobody is offered a second program beside the first)
    assert!(!entries(&d).iter().any(|e| e == "keep-beside" || e == "edition"));
    d.say("cleanup", What::Press);
    assert_eq!((d.menu.page(), last(&mut d)), ("cleanup", Some(Look)));
    let (copy, old) = ("copy:/home/anna/Wusel Engine/games/The Settlers II", "aside:/home/anna/.local/share/wusel-engine-old-2026-12-20");
    // nothing is ticked, and nothing goes
    d.say("cleanup-ok", What::Press);
    assert!(!d.ui.is_open("message"));
    d.say(&format!("spare:{copy}"), What::Switch(true));
    d.say("cleanup-ok", What::Press);
    d.wait(0.3);
    assert!(d.reads("Copy of The Settlers II (60.0 MB)") && !d.reads("Careful"));
    d.click("answer:0");
    assert_eq!(last(&mut d), None);
    // savegames are among it: that is said
    d.say(&format!("spare:{old}"), What::Switch(true));
    d.say("cleanup-ok", What::Press);
    d.wait(0.3);
    assert!(d.reads("Careful"));
    d.click("answer:1");
    assert_eq!(last(&mut d), Some(Take));
    assert_eq!(d.menu.world.places.as_ref().unwrap().ticked().iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), [copy, old]);
    // the downloads only for whoever asks for it
    d.say("spare-downloads", What::Press);
    assert_eq!((last(&mut d), d.menu.world.places.as_ref().unwrap().downloads), (Some(Look), Some(true)));
}

/// A new program, and there are settings and savegames from before: it goes on with them, unless somebody says otherwise.
#[test]
fn what_comes_along() {
    use wusel_menu::{SetupStep::Install, world::Settled};
    let mut world = sample::full();
    sample::comes_along(world.installing.as_mut().unwrap());
    let mut d = Desk::new("night", "en", screens()[2].1, world);
    d.show("setup");
    assert!(d.menu.shown().parts.iter().any(|p| matches!(&p.body, Body::Options(all) if all.iter().any(|e| e.id == "setup-keep".into()))));
    d.say("setup-keep", What::Switch(false));
    // (no page asks about games: they are copied when their menus open)
    d.say("setup-ok", What::Press);
    assert_eq!(d.asked(|o| *o == Out::Installing(Install)), 1);
    let s = d.menu.world.installing.as_mut().unwrap();
    assert!(s.afresh);
    (s.part, s.done, s.aside) = (None, Some(Settled::There), Some("/home/anna/old".into()));
    let text = match d.menu.shown().part("story") {
        Some(Body::Story { text, .. }) => text.to_string(),
        _ => panic!("no text"),
    };
    assert!(text.contains("from before: old"), "{text}");
    d.say("setup-aside", What::Press);
    assert_eq!(d.asked(|o| *o == Out::ShowFolder("/home/anna/old".into())), 1);
}

/// Whoever comes from one of the two builds there were is told once that there is one now, in every
/// look, and hears only what is true for them.
#[test]
fn there_is_only_one_now() {
    use wusel_menu::world::{OneNow, Second};
    let told = |one: OneNow| {
        let keeping = Keeping { asks_desktop: true, ..Keeping::default() };
        let mut d = desk(World { one: Some(one), news_opens: true, keeping, ..sample::full() });
        d.show("options");
        d.menu.tell_one(&mut d.ui);
        assert!(!d.ui.is_open("message"), "not over another page");
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
        d.menu.tell_one(&mut d.ui);
        d.wait(0.4);
        assert!(d.reads("There is only one Wusel Engine now"));
        assert_eq!((d.asked(|o| *o == Out::One(false)), d.asked(|o| *o == Out::One(true))), (1, 0));
        d
    };
    let mut d = told(OneNow::default());
    assert!(d.reads("replays are all there") && !d.reads("achievements") && !d.reads("copy"));
    d.click("answer:0");
    d.menu.tell_one(&mut d.ui);
    d.menu.ask_desktop(&mut d.ui);
    d.menu.tell_unread(&mut d.ui);
    assert!(!d.ui.is_open("message") && d.asked(|o| *o == Out::One(true)) == 0, "once, and nothing else after it");
    // the launcher's is not ours to take away
    let mut d = told(OneNow { achievements: true, second: Some(Second::Launcher) });
    assert!(d.reads("achievements are all there") && d.reads("Uninstall"));
    d.click("answer:0");
    assert_eq!(d.asked(|o| *o == Out::One(true)), 0);
    // another app keeps what it has, and grows old
    let d = told(OneNow { achievements: true, second: Some(Second::App) });
    assert!(d.reads("its savegames stay in it") && d.reads("gets no more updates") && !d.reads("all there"));
    // an installed one can go, if somebody wants that
    let second = OneNow { achievements: true, second: Some(Second::Installed) };
    for (press, gone) in [("answer:0", 0), ("answer:1", 1)] {
        let mut d = told(second);
        d.click(press);
        assert_eq!(d.asked(|o| *o == Out::One(true)), gone);
    }
    // not before the first questions
    let mut d = desk(World { one: Some(second), first: true, ..sample::full() });
    d.menu.open(&mut d.ui, "start");
    d.menu.tell_one(&mut d.ui);
    assert!(!d.ui.is_open("message"));
}

/// Files of a game that are not as in any edition we know: whoever goes on with them says so, and the makers of the
/// program hear of it; maps that are missing are only mentioned.
#[test]
fn odd_files_are_told() {
    use wusel_menu::world::OddFiles;
    let files = |n: usize| (0..n).map(|n| format!("GameData/file{n}.xml")).collect::<Vec<_>>();
    let odd = OddFiles { tag: "s3".into(), folder: r"C:\games\III".into(), changed: files(8), maps: vec!["Map/a.map".into()], may_go_on: true, ..OddFiles::default() };
    let told = |odd: &OddFiles| {
        let mut d = desk(World { odd: Some(odd.clone()), ..sample::full() });
        d.show("options");
        d.menu.tell_odd(&mut d.ui);
        assert!(!d.ui.is_open("message"), "not over another page");
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
        d.menu.tell_odd(&mut d.ui);
        d.wait(0.4);
        assert!(d.ui.is_open("message"));
        d
    };
    let mut d = told(&odd);
    // (a story has each `\` twice, and shows it once)
    assert!(d.reads("The Settlers III: this folder has changed files") && d.reads(r"Changed files: 8, in C:\\games\\III") && !d.reads("GameData/file") && d.reads("Map/a.map") && d.reads("afresh once"), "{:?}", d.texts());
    // all of them for whoever wants to see them
    d.click("show-all");
    assert!(d.reads("GameData/file0.xml") && d.reads("GameData/file7.xml"));
    d.click("answer:2");
    assert_eq!((d.asked(|o| *o == Out::OddTold(true)), d.asked(|o| *o == Out::AskReport)), (1, 0));
    d.menu.tell_odd(&mut d.ui);
    assert!(!d.ui.is_open("message"), "once");
    // the game has been installed afresh meanwhile
    let mut d = told(&odd);
    d.click("answer:1");
    assert_eq!((d.asked(|o| *o == Out::Rescan), d.asked(|o| matches!(o, Out::OddTold(_)))), (1, 0));
    // another copy, or the same one again when it is whole
    let mut d = told(&odd);
    d.click("answer:0");
    assert_eq!((d.menu.page(), d.asked(|o| matches!(o, Out::OddTold(_)))), ("files", 0));
    d.menu.open(&mut d.ui, "start");
    d.wait(0.5);
    d.menu.tell_odd(&mut d.ui);
    assert!(d.ui.is_open("message"), "nothing has been answered yet");
    // from 0.6 on there is no way round
    let mut d = told(&OddFiles { may_go_on: false, ..odd.clone() });
    assert!(d.at("answer:1").is_some() && d.at("answer:2").is_none());
    // one that is only missing: nobody has changed anything, and they read what does not work without it
    let less = OddFiles { changed: Vec::new(), missing: vec!["GameData/less.xml".into()], lacks: vec!["smoke"], ..odd.clone() };
    let d = told(&less);
    assert!(d.reads("is incomplete") && d.reads("Missing files: 1") && d.reads("smoke and moving parts") && d.reads("install the game again"));
    assert!(!d.reads("has changed files") && !d.reads("afresh once"));
    let mut d = told(&OddFiles { changed: files(1), ..less });
    assert!(d.reads("has changed files") && d.reads("smoke and moving parts"));
    d.click("show-all");
    assert!(d.reads("GameData/file0.xml") && d.reads("GameData/less.xml"));
    // a copy of ours that is damaged: the way out is to install the game once more, and nobody plays all the same
    let copy = OddFiles { copy: true, may_go_on: false, missing: vec!["GameData/less.xml".into()], maps: Vec::new(), ..odd.clone() };
    let damaged = || {
        let mut w = World { odd: Some(copy.clone()), ..sample::full() };
        let g = w.games.iter_mut().find(|g| g.tag == "s3").unwrap();
        (g.problem, g.broken, g.made) = (Some("It is damaged.".into()), true, true);
        let mut d = desk(w);
        d.menu.tell_odd(&mut d.ui);
        d.wait(0.5);
        d
    };
    let mut d = damaged();
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::OddTold(false))), ("missing", 1));
    assert!(d.reads("The original is missing") && d.reads("Our copy of The Settlers III is damaged") && d.reads("GOG") && !d.reads("GameData"), "{:?}", d.texts());
    d.click("missing-ok");
    assert_eq!(d.asked(|o| *o == Out::Rescan), 1);
    // the other games are there
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "games");
    d.click("look:s3");
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.asked(|o| matches!(o, Out::Original(_)))), ("missing", 0), "nobody plays with it");
    // the copy goes only after a question
    d.click("drop-copy");
    d.wait(0.5);
    assert!(d.reads("Delete the copy of The Settlers III?") && d.asked(|o| matches!(o, Out::Forget(_))) == 0);
    d.click("answer:0");
    // it is here again
    d.menu.world.games.iter_mut().filter(|g| g.tag == "s3").for_each(|g| (g.problem, g.broken) = (None, false));
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("is here again"));
    d.click("missing-ok");
    d.wait(0.5);
    assert_eq!(d.menu.page(), "games");
    let mut d = told(&OddFiles { hd: true, ..copy });
    assert!(d.reads("The HD patch is damaged") && !d.reads("Ubisoft") && d.at("answer:1").is_none());
    d.click("answer:0");
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::OddTold(false))), ("start", 1));
    // only maps: nothing is wrong with the game
    let mut d = told(&OddFiles { changed: Vec::new(), ..odd });
    assert!(d.reads("Everything else works") && !d.reads("afresh once"));
    d.click("answer:0");
    assert_eq!((d.asked(|o| *o == Out::OddTold(false)), d.asked(|o| *o == Out::AskReport)), (1, 0));
}

/// A copy of ours is damaged and the game is not here: what can be done about it. The copy goes only after a question, and only
/// if it is ours.
#[test]
fn the_original_is_missing() {
    let desk_of = |made: bool| {
        let mut w = sample::full();
        let g = w.games.iter_mut().find(|g| g.tag == "s3").unwrap();
        (g.folder, g.problem, g.broken, g.made) = (Some("/games/III".into()), Some("Install the game".into()), true, made);
        let mut d = desk(w);
        // (it opens with the game that something is wrong with)
        d.show("files");
        d
    };
    let mut d = desk_of(true);
    assert!(d.reads("Install the game") && d.reads("original missing") && d.at("choose").is_some());
    d.click("rescan");
    assert_eq!(d.asked(|o| *o == Out::Rescan), 1);
    d.click("drop-copy");
    d.wait(0.4);
    assert!(d.reads("Delete the copy of The Settlers III?") && d.reads("Savegames, settings and your own maps stay"));
    d.click("answer:0");
    let gone = |d: &Desk| d.asked(|o| *o == Out::Forget("own-copy:/games/III".into()));
    assert_eq!(gone(&d), 0);
    d.click("drop-copy");
    d.wait(0.4);
    d.click("answer:1");
    assert_eq!(gone(&d), 1);
    assert_eq!(desk_of(false).at("drop-copy"), None, "somebody has put it there");
}

/// A release that changes much: whoever has played before has to agree to begin with new settings, and nothing else is asked
/// before that. Whoever is new is not asked.
#[test]
fn everybody_begins_afresh_once() {
    let mut d = desk(World { starts_over: true, news_opens: true, ..sample::full() });
    d.show("options");
    d.menu.ask_start_over(&mut d.ui);
    assert!(!d.ui.is_open("message"), "not over another page");
    d.menu.open(&mut d.ui, "start");
    d.wait(0.5);
    for _ in 0..2 {
        d.menu.ask_start_over(&mut d.ui);
        d.menu.tell_unread(&mut d.ui);
        d.wait(0.4);
        assert!(d.reads("your settings go back") && d.reads("savegames") && d.reads("Everything as on the first day") && d.reads("big beta"));
        assert_eq!((d.at("answer:1"), d.asked(|o| *o == Out::StartOver)), (None, 0));
        // closing it is no way round
        d.say_on("message", "", What::Back);
        d.wait(0.4);
        assert!(!d.ui.is_open("message"));
    }
    d.menu.ask_start_over(&mut d.ui);
    d.wait(0.4);
    d.click("answer:0");
    assert_eq!(d.asked(|o| *o == Out::StartOver), 1);
    for w in [World { starts_over: true, first: true, ..sample::full() }, sample::full()] {
        let mut d = desk(w);
        d.menu.open(&mut d.ui, "start");
        d.menu.ask_start_over(&mut d.ui);
        assert!(!d.ui.is_open("message"));
    }
}

/// Whoever has no icon on the desktop is asked once, on the first page; "no" and "back" are answers.
#[test]
fn an_icon_on_the_desktop() {
    for (answer, on) in [("answer:0", false), ("answer:1", true)] {
        let mut d = desk(World { keeping: Keeping { asks_desktop: true, ..Keeping::default() }, ..sample::full() });
        d.show("options");
        d.menu.ask_desktop(&mut d.ui);
        assert!(!d.ui.is_open("message"));
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
        d.menu.ask_desktop(&mut d.ui);
        d.wait(0.4);
        assert!(d.ui.is_open("message"));
        d.click(answer);
        assert_eq!((d.asked(|o| *o == Out::DesktopIcon(on)), d.asked(|o| *o == Out::DesktopIcon(!on))), (1, 0));
        d.wait(0.5);
        d.menu.ask_desktop(&mut d.ui);
        assert!(!d.ui.is_open("message"));
    }
}

/// After everything was copied beside the program: asked once whether the old place may go.
#[test]
fn the_old_place() {
    let mut d = desk(World { keeping: Keeping { old: Some(("/home/anna/.local/share/wusel-engine".into(), 35 << 20)), ..Keeping::default() }, ..sample::full() });
    d.show("options");
    d.menu.tell_moved(&mut d.ui);
    assert!(!d.ui.is_open("message"));
    d.menu.open(&mut d.ui, "start");
    d.wait(0.5);
    d.menu.tell_moved(&mut d.ui);
    d.wait(0.4);
    assert!(d.reads("/home/anna/.local/share/wusel-engine") && d.reads("35.0 MB"));
    assert_eq!((d.asked(|o| *o == Out::OldPlace(false)), d.asked(|o| *o == Out::OldPlace(true))), (1, 0));
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::OldPlace(true)), 1);
    d.menu.tell_moved(&mut d.ui);
    assert!(!d.ui.is_open("message"));
}

#[test]
fn an_edition_of_ones_own() {
    use wusel_menu::EditionStep::*;
    let mut d = Desk::new("night", "en", screens()[2].1, sample::full());
    d.menu.open(&mut d.ui, "start");
    d.show("own-copies");
    d.say("own-all", What::Press);
    d.say("own-ok", What::Press);
    assert_eq!(d.menu.page(), "edition");
    let last = |d: &mut Desk| std::mem::take(&mut d.client.done).into_iter().filter_map(|o| if let Out::Edition(s) = o { Some(s) } else { None }).next_back();
    assert_eq!(last(&mut d), Some(Look));
    let on = |d: &Desk| -> Vec<String> { d.menu.world.edition.as_ref().unwrap().rows.iter().filter(|r| r.on).map(|r| r.tag.clone()).collect() };
    let story = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Story { text, .. }) = page.part("story") else { panic!("no text") };
        text.to_string()
    };
    // nobody has said yet where it goes
    d.menu.world.edition.as_mut().unwrap().folder.clear();
    d.say("edition-ok", What::Press);
    assert_eq!(last(&mut d), Some(Choose));
    d.menu.world.edition.as_mut().unwrap().folder = "/media/anna/STICK".into();
    assert!(story(&d).contains("28.0 GB free there") && story(&d).contains("do not pass it on"), "{}", story(&d));
    // the graphics are nothing without their game
    d.say("edition:hd", What::Switch(true));
    d.say("edition:s4", What::Switch(false));
    assert_eq!(on(&d), ["program", "s2", "s3", "fetched", "settings", "saves"]);
    d.say("edition:hd", What::Switch(true));
    assert!(on(&d).contains(&"s4".into()));
    d.say("edition-ok", What::Press);
    assert_eq!(last(&mut d), Some(Make { zip: false }));
    // it runs, and only this button does something
    d.menu.world.edition.as_mut().unwrap().part = Some(0.42);
    assert!(story(&d).contains("42 %"));
    d.say("edition-zip", What::Press);
    d.say("edition-ok", What::Press);
    assert_eq!(last(&mut d), Some(Stop));
    let e = d.menu.world.edition.as_mut().unwrap();
    (e.part, e.done) = (None, Some("/media/anna/STICK/Wusel Engine".into()));
    assert!(story(&d).contains("Ready: /media/anna/STICK/Wusel Engine"));
    d.say("edition-show", What::Press);
    assert_eq!(d.asked(|o| *o == Out::ShowFolder("/media/anna/STICK/Wusel Engine".into())), 1);
    // no room: not as a folder, but packed it may fit
    d.menu.world.edition.as_mut().unwrap().free = Some(1 << 30);
    d.say("edition-folder", What::Press);
    d.say("edition-ok", What::Press);
    assert!(last(&mut d).is_none() && story(&d).contains("does not fit"), "{}", story(&d));
    d.say("edition-zip", What::Press);
    d.say("edition-ok", What::Press);
    assert_eq!(last(&mut d), Some(Make { zip: true }));
    // on another computer: home with it
    let e = d.menu.world.edition.as_mut().unwrap();
    (e.back, e.folder) = (Some("/home/ben/Wusel Engine".into()), String::new());
    d.menu.refresh(&mut d.ui);
    d.say("edition-back", What::Press);
    assert!(story(&d).contains("/home/ben/Wusel Engine") && !story(&d).contains("pass it on"), "{}", story(&d));
    d.say("edition-ok", What::Press);
    assert_eq!(last(&mut d), Some(Settle));
    // nothing at all
    d.menu.world.edition.as_mut().unwrap().rows.iter_mut().for_each(|r| r.on = false);
    d.say("edition-ok", What::Press);
    assert_eq!(last(&mut d), None);
}

/// Installing is no setting, but found where people look for it.
#[test]
fn installing_is_found() {
    let mut d = desk(sample::full());
    d.show("options");
    assert!(!entries(&d).contains(&"install".to_string()));
    d.say("search", What::Text("install".into()));
    d.say("install", What::Press);
    assert_eq!(d.asked(|o| matches!(o, Out::Install)), 1);
}

#[test]
fn every_text_is_there() {
    use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
    let missing = Rc::new(RefCell::new(BTreeSet::new()));
    for language in ["en", "de"] {
        let say = sample::say(language);
        let m = missing.clone();
        let say: words::Say = Rc::new(move |key, with| {
            let found = say(key, with);
            // these may be missing
            let may = key.ends_with("-help") || key.starts_with("opt-") && key.ends_with("-more") || key.starts_with("page-ai-") || key.starts_with("opt-") && (key.ends_with("-on") || key.ends_with("-off"));
            if found.is_none() && !may {
                m.borrow_mut().insert(key.to_string());
            }
            if found.as_ref().is_some_and(|f| f.contains("{ $") || f.contains("$")) {
                m.borrow_mut().insert(format!("not filled in: {key}"));
            }
            found
        });
        for state in sample::FIRST {
            let mut d = Desk::new("night", language, screens()[2].1, sample::first(state));
            d.menu = Menu::new(sample::first(state), say.clone());
            d.menu.open(&mut d.ui, "files");
            for name in ["folder:s1", "folder:wl", "folder:s4", "how"] {
                d.say(name, What::Press);
            }
        }
        let of_iv: fn() -> World = || sample::original(GameId::S4);
        let of_ii: fn() -> World = || sample::original(GameId::S2);
        for world in [sample::full, sample::plain, sample::empty, sample::room_world, of_iv, of_ii] {
            for kind in KINDS.into_iter().filter(|k| *k != "mind") {
                let mut d = Desk::new("night", language, screens()[2].1, world());
                d.menu = Menu::new(world(), say.clone());
                d.menu.open(&mut d.ui, "start");
                d.show(kind);
            }
        }
    }
    assert!(missing.borrow().is_empty(), "{:?}", missing.borrow());
}

/// Keys in the program that are not in the files: read from the source, so
/// that texts of rare cases are found too.
#[test]
fn texts_of_rare_cases() {
    let keys = words::keys();
    let mut source = String::new();
    for f in std::fs::read_dir("src/pages").unwrap().chain(std::fs::read_dir("src").unwrap()) {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("sample.rs") {
            source.push_str(&std::fs::read_to_string(path).unwrap());
        }
    }
    let mut wrong = Vec::new();
    // self.t("…"), self.tw("…"
    for call in ["self.t(\"", "self.tw(\"", "self.empty(\"", "self.question(\""] {
        for (at, _) in source.match_indices(call) {
            let key = source[at + call.len()..].split('"').next().unwrap();
            if !key.is_empty() && !keys.contains(&format!("page-{key}").as_str()) {
                wrong.push(key.to_string());
            }
        }
    }
    assert!(wrong.is_empty(), "no text for {wrong:?}");
    // every key stands somewhere, whole or as the beginning of a made-up one
    let unused: Vec<&str> = keys
        .iter()
        .map(|k| k.strip_prefix("page-").expect("all begin with page-"))
        .filter(|k| {
            let whole = |k: &str| source.contains(&format!("\"{k}\""));
            let made = k.match_indices('-').any(|(n, _)| source.contains(&format!("\"{}-{{", &k[..n])));
            let ending = ["-help", "-pick-help", "-text", "-desc", "-note", "-ok", "-none", "-none-text", "-short"].iter().any(|e| k.strip_suffix(e).is_some_and(whole));
            !whole(k) && !made && !ending
        })
        .collect();
    assert!(unused.is_empty(), "never used: {unused:?}");
}

/// Where the table of the lobby has no room for the teams, the sheet of a
/// place has them too.
#[test]
fn teams_from_the_sheet_of_a_place() {
    let mut d = desk(sample::full());
    d.click("free");
    d.click("who:2");
    // the first push only shows where they are; and the pointer, which rests
    // on the sheet, does not count any more
    d.push(1, B::Down);
    d.ui.focus(0, "its-team", 0);
    d.wait(0.3);
    d.push(1, B::Right);
    d.wait(0.3);
    assert_eq!(d.menu.world.setup.as_ref().unwrap().place(2).unwrap().team, 1);
    // the cross closes it
    d.click_at(d.ui.rect(wusel_ui::page::BACK).unwrap().center(), 0.0);
    assert!(!d.ui.is_open("seat"));
}

/// With a hundred places nobody does it one by one: computer players, strength and teams for all.
#[test]
fn all_places_at_once() {
    let choose = |d: &mut Desk, name: &str, n: usize| {
        d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: wusel_ui::node::id("everybody"), id: name.into(), index: 0, what: What::Choose(n) });
        d.wait(0.1);
    };
    let mut d = desk(sample::full());
    d.show("free");
    d.menu.world.setup.as_mut().expect("a match").set_places(100);
    d.wait(0.1);
    d.click("more-rules");
    d.click("everybody");
    assert!(d.ui.is_open("everybody"));
    if !setup(&d).computer_places().is_empty() {
        d.click("all-empty");
    }
    let people = setup(&d).players().len();
    assert!(setup(&d).computer_places().is_empty());
    d.click("all-fill");
    let there = setup(&d).computer_places();
    assert_eq!(there.len() + people, 100);
    let level = |d: &Desk| there.iter().map(|n| setup(d).place(*n).unwrap().computer.clone().unwrap().level).collect::<Vec<_>>();
    choose(&mut d, "all-level", 0);
    assert!(level(&d).iter().all(|l| *l == 1), "{:?}", level(&d));
    choose(&mut d, "all-temper", 2);
    assert!(there.iter().all(|n| setup(&d).place(*n).unwrap().temper == Temper::Aggressive));
    assert_eq!(setup(&d).temper_of_all(), Some(Temper::Aggressive));
    // (none, 2, 3, 4 …, and before them "as chosen for each" while it is so)
    let own = |d: &Desk| usize::from(setup(d).teams_shared().is_none());
    let four = own(&d) + 3;
    choose(&mut d, "all-teams", four);
    let s = setup(&d);
    assert_eq!(s.teams_shared(), Some(4));
    for team in 1..=4 {
        assert_eq!((1..=100).filter(|n| s.place(*n).unwrap().team == team).count(), 25);
    }
    choose(&mut d, "all-teams", 0);
    assert!((1..=100).all(|n| setup(&d).place(n).unwrap().team == 0));
    d.click("all-empty");
    assert_eq!(setup(&d).players().len(), people);
    // a team for each copy of a repeated map
    let mut d = desk(sample::full());
    d.show("free");
    assert!(d.menu.world.setup.as_mut().expect("a match").set_repeat(2, 2, false));
    d.wait(0.1);
    d.click("more-rules");
    d.click("everybody");
    assert_eq!(setup(&d).copies_teamed(), Some(false));
    // (after "none")
    let copies = own(&d) + 1;
    choose(&mut d, "all-teams", copies);
    assert_eq!(setup(&d).copies_teamed(), Some(true));
}

/// On a phone most buttons of a page are behind one.
#[test]
fn a_save_is_deleted_on_a_phone() {
    let phone = desk::screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let mut d = Desk::new("paper", "en", phone, sample::full());
    d.show("saves");
    d.click("behind:*");
    assert!(d.ui.is_open("behind"));
    // the cross closes it, and nothing has happened
    d.click_at(d.ui.rect(wusel_ui::page::BACK).unwrap().center(), 0.0);
    d.wait(0.3);
    assert!(!d.ui.is_open("behind") && d.menu.page() == "saves");
    d.click("behind:*");
    d.click("delete");
    assert!(d.ui.is_open("message"));
    d.click("answer:1");
    assert_eq!(d.asked(|o| matches!(o, Out::DeleteSave(_))), 1);
}

/// A question the client takes back is gone; another one stays.
#[test]
fn questions_out_of_date() {
    let mut d = desk(sample::full());
    let q = Question { id: "cloud".into(), title: "Which one?".into(), answers: vec!["Mine".into()], ..Question::default() };
    d.menu.ask(&mut d.ui, q);
    d.menu.unask(&mut d.ui, "other");
    assert_eq!(d.menu.asking(), Some("cloud"));
    d.menu.unask(&mut d.ui, "cloud");
    d.wait(0.3);
    assert_eq!(d.menu.asking(), None);
    assert_eq!(d.at("answer:0"), None);
}

/// The match of a room begins and is still on its way: nobody leaves it by mistake.
#[test]
fn leaving_a_match_that_begins() {
    let left = |d: &Desk| d.asked(|o| *o == Out::StopLoading);
    let mut d = desk(sample::full());
    d.menu.open(&mut d.ui, "loading");
    d.wait(0.3);
    d.click("stop");
    assert_eq!((left(&d), d.ui.is_open("message")), (1, false), "anything else just stops");

    let mut world = sample::full();
    world.loading.begins = true;
    let mut d = desk(world);
    d.menu.open(&mut d.ui, "loading");
    d.wait(0.3);
    for button in [true, false] {
        if button {
            d.click("stop");
        } else {
            d.push(1, B::East);
        }
        d.wait(0.3);
        assert!(d.ui.is_open("message") && d.reads("The match is beginning"), "{:?}", d.ui.texts());
        // (it comes nearer meanwhile)
        d.menu.world.loading.part = Some(0.8);
        d.menu.refresh(&mut d.ui);
        assert!(d.ui.is_open("message"));
        d.click("answer:0");
        d.wait(0.3);
        assert_eq!((left(&d), d.menu.page()), (0, "loading"));
    }
    d.click("stop");
    d.wait(0.3);
    d.click("answer:1");
    assert_eq!(left(&d), 1);
}

/// Nobody goes back from the start: not to the first questions, the page before a match, or one
/// that a launcher has opened.
#[test]
fn the_first_page_is_the_first() {
    let mut d = Desk::new("paper", "en", HD, sample::full());
    for before in ["welcome", "loading", "online"] {
        d.menu = wusel_menu::Menu::new(sample::full(), sample::say("en"));
        d.ui.forget_below();
        d.menu.open(&mut d.ui, before);
        d.ui.forget_below();
        d.wait(0.3);
        d.menu.open(&mut d.ui, "start");
        d.wait(0.5);
        assert!(d.menu.shown().back.is_none(), "after {before}");
        assert_eq!(d.ui.back(), Some(wusel_ui::node::id("start")), "after {before}");
    }
}

/// A campaign without its game cannot be opened, and says why.
#[test]
fn without_the_game() {
    let mut world = sample::full();
    let c = world.campaigns.iter_mut().find(|c| c.game == wusel_match::GameId::S1).unwrap();
    c.installed = false;
    let id = format!("campaign:{}", c.id);
    let mut d = desk(world);
    d.click("campaigns");
    d.wait(0.5);
    d.say(&id, What::Press);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "campaigns");
    assert!(d.reads("needs the files"), "it says why");
}

/// The colours without a name are asked for, and one that looks like somebody's is not to be had.
#[test]
fn more_colours() {
    use wusel_match::GameId;
    let mut d = desk(sample::full());
    d.show("maps");
    let m = d.menu.world.maps.iter().find(|m| m.players >= 3 && m.game == GameId::S4 && !m.single_player && m.needs.is_none()).cloned().unwrap();
    let path = m.path().unwrap().display().to_string();
    d.say(&format!("map:{path}"), What::Press);
    d.say(&format!("map:{path}"), What::Press);
    d.wait(0.5);
    let own = d.menu.world.setup.as_ref().and_then(|s| s.person(0, 0)?.place).expect("a place");
    d.click(&format!("who:{own}"));
    d.wait(0.3);
    let count = |d: &Desk| match d.menu.on_top().as_ref().and_then(|p| p.part("color")) {
        Some(Body::Items(l)) => (l.items.len(), l.items.iter().filter(|i| i.locked).count()),
        _ => panic!("no colours"),
    };
    assert_eq!(count(&d).0, 21);
    d.say_on("seat", "colors-more", What::Press);
    d.wait(0.3);
    let (all, locked) = count(&d);
    assert!(all == 64 && (2..30).contains(&locked), "{all} {locked}");

    // a look may have the number pressed itself, which leads straight to them
    d.key(Key::Escape);
    d.wait(0.5);
    let color = |d: &Desk| d.menu.world.setup.as_ref().and_then(|s| s.place(own)).map(|p| p.color);
    let before = color(&d);
    d.say(&format!("color:{own}"), What::Press);
    d.wait(0.3);
    d.say_on("seat", "its-color:9", What::Press);
    d.wait(0.3);
    assert!(before != Some(9) && color(&d) == Some(9), "{before:?} {:?}", color(&d));
}

/// Friends need not know who is there.
#[test]
fn invisible_to_friends() {
    let mut d = desk(sample::full());
    d.menu.open(&mut d.ui, "online");
    d.say_on("online", "tab", What::Choose(1));
    for (n, seen) in [(2, Seen::Invisible), (1, Seen::Away), (0, Seen::Online)] {
        d.say_on("online", "seen-as", What::Press);
        d.wait(0.3);
        assert!(matches!(d.menu.on_top().as_ref().and_then(|p| p.part("main")), Some(Body::Items(l)) if l.items.len() == 3));
        d.say_on(id("choose").at(0), &format!("choice:{n}"), What::Press);
        d.wait(0.3);
        assert!(d.asked(|o| *o == Out::Seen(seen)) == 1 && d.menu.world.online.seen == Some(seen));
    }
    // the same once more changes nothing
    d.say_on("online", "seen-as", What::Press);
    d.say_on(id("choose").at(0), "choice:0", What::Press);
    assert_eq!(d.asked(|o| matches!(o, Out::Seen(_))), 3);
}

/// Missions with places on a land: a press on what belongs to one is a press on its name.
#[test]
fn a_continent_is_pressed_on_the_land() {
    let mut d = desk(sample::full());
    d.menu.open_campaign(&mut d.ui, "s2:world");
    d.wait(0.5);
    let land = d.ui.rect("mission-list".into()).expect("the land");
    let page = d.menu.shown();
    let Some(Body::Items(all)) = page.part("main") else { panic!("no missions") };
    let i = &all.items[1];
    let (from, to) = (i.outline[0], i.outline[2]);
    let at = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    let at = (land.x + land.w * at.0, land.y + land.h * at.1);
    assert!(!d.ui.rect(i.id).expect("its name").contains(at.0, at.1));
    let events = d.click_at(at, 0.0);
    assert!(events.iter().any(|e| e.id == i.id && matches!(e.what, What::Press)), "{events:?}");
}

/// A mission that is not open yet: whoever wants to play it all the same is asked first.
#[test]
fn a_mission_out_of_its_turn() {
    let mut d = desk(sample::full());
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    let locked = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Items(i)) = page.part("main") else { panic!("no missions") };
        // (the map of the fifth is missing: no question helps there)
        i.items.iter().filter(|i| i.sign == Some(Sign::Lock) && &*i.badge != "5").map(|i| i.badge.to_string()).collect::<Vec<_>>()
    };
    let played = |d: &Desk, n: &str| d.asked(|o| matches!(o, Out::Mission { mission, .. } if mission == n));
    assert_eq!(locked(&d), ["9", "10", "11", "12"]);
    d.say("mission:10", What::Press);
    d.wait(0.3);
    assert!(d.ui.is_open("message") && d.reads("Win the mission before this one first."));
    d.click("answer:0");
    assert_eq!((locked(&d).len(), played(&d, "10")), (4, 0));
    d.say("mission:10", What::Press);
    d.wait(0.3);
    d.click("answer:2");
    assert_eq!(locked(&d), ["9", "11", "12"]);
    assert_eq!(d.asked(|o| *o == Out::OpenAnyway { campaign: "s4:dark".into(), missions: vec!["10".into()] }), 1);
    // it is chosen now, but does not begin by itself, and is not won
    assert_eq!((played(&d, "10"), d.menu.page()), (0, "campaign"));
    d.click("briefing");
    assert_eq!((played(&d, "10"), d.menu.page()), (0, "briefing"));
    d.click("play");
    assert_eq!(played(&d, "10"), 1);
    assert!(d.menu.world.progress.win("s4:dark", "10").is_none());
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    d.say("mission:12", What::Press);
    d.wait(0.3);
    d.click("answer:1");
    assert!(locked(&d).is_empty());

    // whoever looks for mistakes has all of them, and nothing of that is kept
    let mut w = sample::full();
    w.can.test_match = true;
    let mut d = desk(w);
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    assert!(locked(&d).is_empty());
    d.say("mission:12", What::Press);
    d.wait(0.3);
    d.click("play");
    assert_eq!((played(&d, "12"), d.asked(|o| matches!(o, Out::OpenAnyway { .. }))), (1, 0));
}

/// A campaign that says nothing of itself but the task of its first mission (the lessons) does not say
/// that before the others, nor twice before the first.
#[test]
fn a_briefing_is_about_its_own_mission() {
    let mut world = sample::full();
    let c = world.campaigns.iter_mut().find(|c| c.id == "s4:dark").unwrap();
    for (n, m) in c.missions.iter_mut().enumerate() {
        (m.story, m.task) = (None, Some(wusel_catalog::Text::Game(format!("Lesson number {n}."))));
    }
    c.story = c.missions[0].task.clone();
    let mut d = desk(world);
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    d.say("mission:2", What::Press);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "briefing");
    assert!(d.reads("Lesson number 1.") && !d.reads("Lesson number 0."));
}

/// A lesson has nothing to choose before it: one press in the list, or on the button below, and it
/// begins, with a mouse and with a finger, in every look.
#[test]
fn a_lesson_begins_at_once() {
    let phone = screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let begun = |d: &Desk, n: &str| {
        d.asked(|o| matches!(o, Out::Mission { campaign, mission, difficulty: None } if campaign == "s4:tutorial" && mission == n))
    };
    let all = |d: &Desk| d.asked(|o| matches!(o, Out::Mission { .. }));
    for look in looks::LOOKS {
        for screen in [HD, phone] {
            let open = || {
                let mut d = Desk::new(if look == "paper" { look } else { "night" }, "de", screen, sample::learning());
                looks::wear(&mut d, look, "de");
                d.menu.open_campaign(&mut d.ui, "s4:tutorial");
                d.wait(0.5);
                d
            };
            let mut d = open();
            assert!(d.at("briefing").is_none() && d.reads("Spielen"), "{look}: {:?}", d.ui.texts());
            let at = d.at("play").unwrap_or_else(|| panic!("{look}: no button"));
            if screen.touch { d.tap_at(at, 0.0) } else { d.click_at(at, 0.0) };
            d.wait(0.3);
            assert_eq!((begun(&d, "1"), all(&d), d.menu.page()), (1, 1, "campaign"), "{look}");
            // any of them, the first of all too
            let mut d = open();
            d.click("mission:3");
            assert_eq!((begun(&d, "3"), all(&d), d.menu.page()), (1, 1, "campaign"), "{look}");
        }
    }
    // one whose map is not there says so, and begins nothing
    let mut world = sample::learning();
    world.campaigns.iter_mut().find(|c| c.id == "s4:tutorial").unwrap().missions[1].map.path = None;
    let mut d = desk(world);
    d.menu.open_campaign(&mut d.ui, "s4:tutorial");
    d.wait(0.3);
    d.say("mission:2", What::Press);
    d.wait(0.3);
    assert!(d.ui.is_open("message") && all(&d) == 0);
}

/// A lesson is "Tutorial 3 · Soldiers": on the way its number stands above it already, below it once more
/// in full.
#[test]
fn the_way_says_the_number_once() {
    let mut world = sample::learning();
    let lessons = world.campaigns.iter_mut().find(|c| c.id == "s4:tutorial").unwrap();
    for (i, m) in lessons.missions.iter_mut().enumerate() {
        m.title = wusel_catalog::Text::Game(format!("Tutorial {} · Subject {}", i + 1, i + 1));
    }
    let mut d = desk(world);
    d.menu.open_campaign(&mut d.ui, "s4:tutorial");
    d.wait(0.5);
    let all = d.texts();
    assert!(all.iter().any(|t| t == "Subject 3") && !d.reads("Tutorial 3"), "{all:?}");
    assert!(d.reads("Tutorial 1 · Subject 1"), "{all:?}");
}

/// The names of the lessons are there in languages with long words, too: the campaign's picture at the end
/// of the way makes room for them. (Polish, Spanish and Russian had only the numbers.)
#[test]
fn names_of_lessons_before_the_picture() {
    let short = ["Food", "New land", "Soldiers"];
    let long = ["Górnictwo i metal", "Sacerdotes y hechizos", "Больше поселенцев"];
    // are the names there at this width, and the picture?
    let seen = |names: [&str; 3], w: f32| {
        let mut world = sample::learning();
        let lessons = world.campaigns.iter_mut().find(|c| c.id == "s4:tutorial").unwrap();
        // (twelve, as in the game)
        lessons.missions.extend(lessons.missions.clone());
        for (i, m) in lessons.missions.iter_mut().enumerate() {
            m.id = (i + 1).to_string();
            m.title = wusel_catalog::Text::Game(format!("Tutorial {} · {}", i + 1, names[i % 3]));
        }
        let mut d = Desk::new("paper", "en", Screen { w, ..HD }, world);
        d.menu.open_campaign(&mut d.ui, "s4:tutorial");
        d.wait(0.5);
        let all = d.texts();
        let pic = d.menu.shown().about.as_ref().and_then(|a| a.pic).expect("the campaign has a picture");
        (names.iter().all(|name| all.iter().any(|t| t == name)), d.shown.contains(&pic))
    };
    // (from some width on; how wide the letters are is a matter of the look, and no page is wider than
    // the look allows)
    let widths: Vec<f32> = (0..=18).map(|n| 1200.0 + 40.0 * n as f32).collect();
    let mut pictured = false;
    for names in [short, long] {
        let all: Vec<_> = widths.iter().map(|w| (*w, seen(names, *w))).collect();
        let first = all.iter().position(|s| s.1.0).unwrap_or_else(|| panic!("a page wide enough for {names:?}: {all:?}"));
        assert!(all[first..].iter().all(|s| s.1.0), "wider and without names: {names:?}: {all:?}");
        pictured |= all[first..].iter().any(|s| s.1.1);
    }
    assert!(pictured, "the picture is never there");
    // on the usual screen the picture is there, too
    assert_eq!(seen(short, HD.w), (true, true));
}

/// Whoever presses twice where it goes on to a mission does not end in a room for guests: that button is
/// somewhere else on the next page, and can be found there.
#[test]
fn together_is_not_where_it_went_on() {
    let mut wrong = Vec::new();
    for look in looks::LOOKS {
        for (size, screen) in screens() {
            for language in ["de", "ru"] {
                let mut d = Desk::new(if look == "paper" { look } else { "night" }, language, screen, sample::many());
                looks::wear(&mut d, look, language);
                d.menu.open_campaign(&mut d.ui, "s4:dark");
                d.wait(0.5);
                let at = d.at("briefing").unwrap_or_else(|| panic!("{look} {size}: no way on"));
                d.click_at(at, 0.0);
                d.wait(0.5);
                assert_eq!(d.menu.page(), "briefing", "{look} {size}");
                if d.ui.places().iter().any(|(i, r)| *i == id("together") && r.contains(at.0, at.1)) {
                    wrong.push(format!("{look} {size} {language}: the same place"));
                }
                let page = d.menu.shown();
                let there = matches!(page.part("more"), Some(Body::Items(l)) if l.items.iter().any(|i| i.id == id("together")));
                assert!(there, "{look} {size}: nobody can come along");
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let mut d = desk(sample::many());
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    d.click("briefing");
    d.click("together");
    assert_eq!((d.asked(|o| matches!(o, Out::OpenMission { .. })), d.menu.page()), (1, "free"));
}

/// Before a mission: what to do, read aloud until somebody stops it or goes on.
#[test]
fn a_briefing() {
    let mut d = desk(sample::full());
    let speaks = |d: &Desk| d.asked(|o| matches!(o, Out::Speak(Some(_))));
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    // (the eighth has a voice and tips)
    d.say("mission:8", What::Press);
    d.wait(0.5);
    assert_eq!((d.menu.page(), speaks(&d), d.menu.world.speaking), ("briefing", 1, true));
    assert!(d.reads("Build a settlement and find out who made the paths."));
    assert!(!d.reads("A lookout tower"), "tips only if somebody asks for them");
    d.click("tips");
    assert!(d.reads("A lookout tower"));
    d.click("tips");
    assert!(!d.reads("A lookout tower"));
    // whoever leaves hears nothing more, and all of it again the next time
    d.click("back");
    d.wait(0.5);
    assert_eq!((d.menu.page(), d.menu.world.speaking), ("campaign", false));
    d.say("mission:8", What::Press);
    d.wait(0.5);
    assert_eq!((speaks(&d), d.menu.world.speaking), (2, true));
    // … unless somebody stopped it
    d.click("listen");
    assert!(!d.menu.world.speaking);
    d.click("back");
    d.wait(0.5);
    d.say("mission:8", What::Press);
    d.wait(0.5);
    assert_eq!((speaks(&d), d.menu.world.speaking), (2, false));
    d.click("listen");
    assert_eq!((speaks(&d), d.menu.world.speaking), (3, true));
    // how to play it belongs here
    assert!(["difficulty", "preset"].iter().all(|s| d.menu.shown().part(s).is_some()));
    d.click("play");
    assert_eq!(d.asked(|o| matches!(o, Out::Mission { mission, .. } if mission == "8")), 1);
    assert!(!d.menu.world.speaking);
}

/// The films of a campaign can be seen at any time: the button is beside "play", and a sign in the list
/// says which missions have one. That for the winner of a mission is there when it is won.
#[test]
fn films_of_a_campaign() {
    let mut world = sample::full();
    let c = world.campaigns.iter_mut().find(|c| c.id == "s4:dark").unwrap();
    for (n, m) in c.missions.iter_mut().enumerate() {
        m.films = Films { before: [0, 7].contains(&n), after: [1, 7].contains(&n) };
    }
    // (seven of them are won)
    let mut d = desk(world);
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    let page = d.menu.shown();
    let Some(Body::Items(l)) = page.part("main") else { panic!("no missions") };
    let marked: Vec<usize> = l.items.iter().enumerate().filter(|(_, i)| i.mark == Some(Sign::Play)).map(|(n, _)| n + 1).collect();
    assert_eq!(marked, [1, 2, 8]);
    let buttons = |d: &Desk| -> Vec<bool> {
        let page = d.menu.shown();
        let Some(Body::Items(l)) = page.part("act") else { panic!("nothing to press") };
        ["film", "film-won"].map(|b| l.items.iter().any(|i| i.id == id(b))).to_vec()
    };
    for (mission, there) in [("1", [true, false]), ("2", [false, true]), ("3", [false, false]), ("8", [true, false])] {
        d.say(&format!("mission:{mission}"), What::Press);
        d.wait(0.5);
        assert_eq!((d.menu.page(), &*buttons(&d)), ("briefing", &there[..]), "{mission}");
        for (button, won) in [("film", false), ("film-won", true)].into_iter().zip(there).filter(|x| x.1).map(|x| x.0) {
            d.click(button);
            assert_eq!(d.asked(|o| *o == Out::Film { campaign: "s4:dark".into(), mission: mission.into(), won }), 1);
            assert_eq!((d.menu.page(), d.menu.world.speaking), ("briefing", false));
        }
        d.click("back");
        d.wait(0.5);
    }
}

/// What has been won goes into a file, and comes from one.
#[test]
fn progress_as_a_file() {
    let mut d = desk(sample::full());
    d.show("campaigns");
    d.say("keep-progress", What::Press);
    let text = d.menu.world.progress.to_text();
    assert_eq!(d.asked(|o| matches!(o, Out::SaveText { text: t, .. } if *t == text)), 1);
    d.say("take-progress", What::Press);
    assert_eq!(d.asked(|o| *o == Out::ChooseFile(None)), 1);
}

// ---- where everybody begins ----

fn at_starts(kind: &str) -> Desk {
    let mut d = desk(sample::full());
    d.show("free");
    d.say("opt:start_kind", What::Choose(if kind == "areas" { 2 } else { 1 }));
    d.click("more-rules");
    d.click("starts");
    assert_eq!(d.menu.page(), "starts");
    d.wait(0.5);
    d
}

/// Where a part of the picture is on the screen.
fn on_picture(d: &mut Desk, at: (f32, f32)) -> (f32, f32) {
    let r = d.ui.sheets()[0];
    (r.x + r.w * at.0, r.y + r.h * at.1)
}

fn drag(d: &mut Desk, from: (f32, f32), to: (f32, f32)) {
    use wusel_input::device::{EventKind, MOUSE, MouseButton};
    let (a, b) = (on_picture(d, from), on_picture(d, to));
    d.cursor(a.0, a.1);
    d.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down: true });
    d.frame();
    for n in 1..=4 {
        let t = n as f32 / 4.0;
        d.cursor(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    }
    d.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down: false });
    d.frame();
    d.wait(0.2);
}

fn setup(d: &Desk) -> &wusel_match::setup::Setup {
    d.menu.world.setup.as_ref().expect("a match")
}

/// What an option of the match is set to.
fn value(d: &Desk, key: &str) -> i32 {
    setup(d).options.iter().find(|o| o.0 == key).map_or(0, |o| o.1)
}

fn places(d: &Desk) -> Vec<u8> {
    let s = setup(d);
    s.players().into_iter().filter(|n| s.place(*n).unwrap().at.is_some()).collect()
}

#[test]
fn a_match_begins_as_on_the_map() {
    let mut d = desk(sample::full());
    d.show("free");
    assert!(d.at("starts").is_none(), "there is nothing to set");
    assert_eq!(d.asked(|o| matches!(o, Out::Land)), 0);
    d.say("opt:start_kind", What::Choose(1));
    d.click("more-rules");
    assert!(d.menu.shown().parts.iter().any(|p| matches!(&p.body, Body::Options(all) if all.iter().any(|e| e.id == id("starts")))));
    assert_eq!(d.asked(|o| matches!(o, Out::Land)), 1);
}

#[test]
fn a_mouse_sets_places() {
    let mut d = at_starts("free");
    assert!(places(&d).is_empty());
    let at = on_picture(&mut d, (0.55, 0.2));
    d.click_at(at, 0.0);
    d.wait(0.2);
    // the hand goes on to the next one
    let at = on_picture(&mut d, (0.6, 0.85));
    d.click_at(at, 0.0);
    d.wait(0.2);
    assert_eq!(places(&d), [1, 2], "{:?}", setup(&d).places);
    let before = setup(&d).place(1).unwrap().at;
    // whoever is there can be moved
    drag(&mut d, (0.55, 0.2), (0.75, 0.25));
    assert!(setup(&d).place(1).unwrap().at.is_some_and(|at| Some(at) != before));
    assert!(setup(&d).problems().is_empty() || d.menu.page() == "starts");
    d.click("clear");
    assert!(places(&d).is_empty());
    d.click("settle");
    assert_eq!(places(&d), setup(&d).players());
}

#[test]
fn a_controller_sets_places() {
    let mut d = at_starts("free");
    d.ui.focus(0, "land", 0);
    d.wait(0.3);
    d.push(1, B::Up);
    d.ui.focus(0, "land", 0);
    // onto the picture, a little to the side, and there
    d.push(1, B::South);
    d.hold(1, B::Up, 1.0);
    d.push(1, B::South);
    d.wait(0.2);
    assert_eq!(places(&d), [1], "{:?}", setup(&d).places);
    // off the picture again, then off the page
    d.push(1, B::East);
    assert_eq!(d.menu.page(), "starts");
    d.push(1, B::East);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "match-rules");
    assert_eq!(places(&d), [1]);
}

#[test]
fn areas_of_teams() {
    let mut d = at_starts("areas");
    // they are there at once
    let teams = setup(&d).starts.areas.len();
    assert!(teams >= 2, "{:?}", setup(&d).starts);
    d.click("clear");
    assert!(setup(&d).starts.areas.is_empty());
    // the first team's is drawn
    drag(&mut d, (0.45, 0.2), (0.7, 0.6));
    assert_eq!(setup(&d).starts.areas.len(), 1);
    let a = setup(&d).starts.areas[0].rect;
    assert!(a.width > 20 && a.height > 40, "{a:?}");
    // … and pulled elsewhere
    drag(&mut d, (0.55, 0.4), (0.6, 0.45));
    let b = setup(&d).starts.areas[0].rect;
    assert!((a.width, a.height) == (b.width, b.height) && a.top < b.top, "{a:?} {b:?}");
    // a click makes none
    let at = on_picture(&mut d, (0.8, 0.9));
    d.click_at(at, 0.0);
    d.wait(0.2);
    assert_eq!(setup(&d).starts.areas.len(), 1);
    d.click("suggest");
    assert_eq!(setup(&d).starts.areas.len(), teams);
}

#[test]
fn guests_look_on() {
    let mut d = desk(sample::room_world());
    d.menu.world.machine = 1;
    d.show("free");
    d.click("more-rules");
    d.click("starts");
    d.wait(0.3);
    let before = setup(&d).clone();
    drag(&mut d, (0.3, 0.3), (0.6, 0.6));
    assert_eq!(*setup(&d), before);
    assert!(d.at("suggest").is_none() && d.at("clear").is_none());
}

// ---- chains of goods ----

/// The tribes of Settlers IV have the houses of III in the sample.
#[test]
fn from_house_to_house() {
    let mut d = desk(sample::full());
    d.click("extras");
    d.click("chains");
    d.wait(0.5);
    assert_eq!(d.menu.page(), "chains");
    d.click("house:MILL");
    assert!(d.reads("Miller") && d.reads("Costs to build"));
    // from the flour to those who make and need it, and to one of them
    d.click("go:thing:good:FLOUR");
    assert!(d.reads("Made by") && d.reads("Needed by") && !d.reads("Miller"));
    d.click("go:house:BAKER");
    assert!(d.reads("Costs to build"));
    assert_eq!(d.ui.focused(0).unwrap().id, "house:BAKER".into(), "its place in the chains is seen");
}

#[test]
fn houses_by_name() {
    let mut d = desk(sample::full());
    d.show("chains");
    d.say("search", What::Text("saw".into()));
    // its own name, and that of what somebody makes
    assert!(d.at("house:SAWMILL").is_some() && d.at("house:TOOLSMITH").is_some() && d.at("house:MILL").is_none());
    d.say("search", What::Text("nothing is called that".into()));
    assert!(d.reads("Nothing found"));
    d.say("search", What::Text(String::new()));
    assert!(d.at("house:FORESTER").is_some());
}

/// What somebody with a controller is at is what the details are about.
#[test]
fn chains_with_a_controller() {
    let mut d = desk(sample::full());
    d.show("chains");
    d.push(1, B::Up);
    d.ui.focus(0, "house:FORESTER", 0);
    d.wait(0.3);
    // (Settlers III: the forester has no tool, the lumberjack an axe)
    let tool = |d: &Desk| d.ui.texts().iter().any(|t| &*t.text == "Tool");
    assert!(d.reads("Who works here") && !tool(&d), "{:?}", d.texts());
    // over the tree between them
    d.push(1, B::Right);
    d.push(1, B::Right);
    d.wait(0.3);
    assert_eq!(d.ui.focused(0).unwrap().id, "house:LUMBERJACK".into());
    assert!(tool(&d), "{:?}", d.texts());
}

/// With a mouse everything on the page keeps its place, and what is said about a house stays until
/// another one is chosen.
#[test]
fn nothing_moves_on_the_chains() {
    for screen in [HD, HD.nearby()] {
        let mut d = Desk::new("paper", "en", screen, sample::full());
        d.show("chains");
        d.click("house:FORESTER");
        let all = ["house:FORESTER", "house:LUMBERJACK", "house:MILL"];
        let places = |d: &mut Desk| all.map(|h| d.at(h));
        let (before, words) = (places(&mut d), d.texts());
        let (x, y) = before[1].expect("it is there");
        d.cursor(x, y);
        d.wait(1.0);
        assert_eq!(places(&mut d), before, "pointed at");
        let more: Vec<String> = d.texts().into_iter().filter(|t| !words.contains(t)).collect();
        assert!(more.len() < 2, "only the name of what it is: {more:?}");
        d.click_at((x, y), 0.0);
        d.wait(1.0);
        assert_eq!(places(&mut d), before, "chosen");
    }
}

/// Where there is no room for the details, a house opens them.
#[test]
fn chains_on_a_small_screen() {
    let mut d = Desk::new("paper", "en", Screen::new(640.0, 360.0).touched(5.0), sample::full());
    d.show("chains");
    d.click("house:FORESTER");
    let beside = !d.ui.is_open("behind");
    assert!(beside || d.reads("Forester"), "{:?}", d.texts());
    d.click("go:thing:good:PLANK");
    assert!(d.reads("Made by"));
    if !beside {
        assert!(d.ui.is_open("behind"), "a good leads on inside of the sheet");
        d.click_at(d.ui.rect(wusel_ui::page::BACK).unwrap().center(), 0.0);
        d.wait(0.3);
        assert!(!d.ui.is_open("behind"));
    }
    assert_eq!(d.menu.page(), "chains");
}

/// "Where does this belong?" in a building's window.
#[test]
fn from_a_house_in_a_match() {
    let mut d = desk(sample::full());
    let tribe = wusel_match::setup::Tribe { game: wusel_match::GameId::S3, number: 0 };
    // the client tells the menu what the match knows before it opens the page
    let economy = wusel_chains::usual(&wusel_match::Rulebook::default(), tribe);
    let known = wusel_menu::world::Known { tribe, economy: economy.map(Into::into), names: Default::default() };
    d.menu.world.chains.learn(known);
    d.menu.open_chains(&mut d.ui, Some(tribe), Some("GOLDMELT"));
    d.wait(1.0);
    let at = d.at("house:GOLDMELT").expect("it is there");
    assert!((0.0..1080.0).contains(&at.1), "and in sight: {at:?}");
    assert!(d.reads("Melter"));
}

/// The same in a small window beside the building's own: only this house, and one way to all.
#[test]
fn beside_a_house_in_a_match() {
    for screen in [HD, HD.nearby(), Screen::new(1280.0, 720.0)] {
        let mut d = Desk::new("paper", "en", screen, sample::full());
        let tribe = Tribe { game: GameId::S3, number: 0 };
        let economy = wusel_chains::usual(&wusel_match::Rulebook::default(), tribe);
        d.menu.world.chains.learn(wusel_menu::world::Known { tribe, economy: economy.map(Into::into), names: Default::default() });
        d.menu.world.chains.tribes = vec![tribe];
        let before = d.menu.page().to_string();
        let panel = wusel_ui::geom::Rect::new(0.0, 200.0, 210.0, 400.0);
        let open = |d: &mut Desk| {
            // (in the match nobody makes a first page below it)
            d.unmade();
            d.menu.open_house(&mut d.ui, "MILL", panel);
            d.wait(0.5);
            assert!(d.ui.is_open("house"));
            assert_eq!(d.menu.page(), wusel_menu::BESIDE, "nothing but the match is below it");
        };
        open(&mut d);
        // the corn and who brings it, the flour and who gets it
        for word in ["Mill", "arm", "Flour", "Baker"] {
            assert!(d.texts().iter().any(|t| t.contains(word)), "{word}: {:?}", d.texts());
        }
        assert!(d.at("search").is_none() && d.at("house:SAWMILL").is_none(), "nothing else");
        let (x, _) = d.at("go:thing:good:FLOUR").expect("what it makes");
        assert!(x > panel.x + panel.w, "beside the panel, not over it: {x}");
        // the match goes on, and somebody chooses another building whose panel is elsewhere
        let at = d.menu.house_window(&d.ui).expect("where it is");
        let lower = wusel_ui::geom::Rect::new(panel.x, panel.y + 60.0, panel.w, panel.h - 60.0);
        assert!(d.menu.follow_house(&mut d.ui, Some("BAKER"), lower));
        d.wait(0.1);
        assert!(d.reads("Baker") && d.at("go:thing:good:BREAD").is_some(), "{:?}", d.texts());
        assert!(d.menu.house_window(&d.ui).expect("it stays").y >= at.y);
        assert!(!d.menu.follow_house(&mut d.ui, Some("NO_SUCH_HOUSE"), panel) && d.ui.is_open("house"));
        assert!(d.menu.follow_house(&mut d.ui, Some("MILL"), panel));
        assert!(d.menu.follow_house(&mut d.ui, None, panel));
        d.wait(0.1);
        assert_eq!(d.menu.house_window(&d.ui), Some(at), "as before");
        // a good leads on in the same window
        d.click("go:thing:good:FLOUR");
        assert!(d.reads("Made by") && d.ui.is_open("house"));
        d.click_at((screen.w - 5.0, screen.h - 5.0), 0.0);
        d.wait(0.5);
        assert_eq!(d.menu.page(), before, "a click beside it closes it");
        assert!(!d.ui.is_open("start"));
        open(&mut d);
        d.click("all-chains");
        d.wait(0.5);
        assert_eq!(d.menu.page(), "chains");
        assert!(!d.ui.is_open("house"));
        assert_eq!(d.ui.focused(0).unwrap().id, "house:MILL".into());
    }
}

// ---- how the games work ----

/// From the menu; one chapter leads to another, and the search finds what is in them.
#[test]
fn chapter_by_chapter() {
    let mut d = desk(sample::full());
    d.click("extras");
    d.wait(0.5);
    d.click("book");
    d.wait(0.5);
    assert_eq!(d.menu.page(), "book");
    assert!(d.reads("The first ten minutes"), "{:?}", d.texts());
    d.click("book:s4.mines");
    assert!(d.reads("Coal and stone: bread"), "{:?}", d.texts());
    d.click("go:book:s4.food");
    assert!(d.reads("How many of each") && !d.reads("Coal and stone: bread"), "{:?}", d.texts());
    assert!(stands_on(&mut d, "book:s4.food"));
    d.say("search", What::Text("geologists".into()));
    // (what is called that would come first)
    assert!(d.row("book:s4.special").is_some() && d.row("book:s4.ships").is_none());
    d.say("search", What::Text("nothing is called that".into()));
    assert!(d.reads("Nothing found"));
}

/// The first person is at this, or at the row of this name.
fn stands_on(d: &mut Desk, name: &str) -> bool {
    let row = d.row(name).map(|(list, n, _)| (list, n));
    d.ui.focused(0).is_some_and(|s| s.id == name.into() || row == Some((s.id, s.index)))
}

/// With a controller: through the list, across to what the chapter leads to, and there.
#[test]
fn chapters_with_a_controller() {
    for screen in [HD, HD.nearby(), Screen::new(1280.0, 800.0)] {
        let mut d = Desk::new("paper", "en", screen, sample::full());
        d.plug_pad(1);
        d.show("book");
        for _ in 0..20 {
            if stands_on(&mut d, "book:s4.mines") {
                break;
            }
            d.push(1, B::Down);
        }
        d.wait(0.3);
        assert!(d.reads("Coal and stone: bread"), "{screen:?}: {:?}", d.texts());
        // (the chapter is longer than the page: its ways are far below)
        d.push(1, B::Right);
        for _ in 0..40 {
            if stands_on(&mut d, "go:book:s4.food") {
                break;
            }
            let before = d.ui.focused(0);
            d.push(1, B::Down);
            if d.ui.focused(0) == before {
                d.push(1, B::Right);
            }
        }
        assert!(stands_on(&mut d, "go:book:s4.food"), "{screen:?}");
        d.push(1, B::South);
        d.wait(0.3);
        assert!(d.reads("How many of each"), "{:?}", d.texts());
        assert!(stands_on(&mut d, "book:s4.food"));
    }
}

// ---- all help over a match ----

/// As the client opens it: with what the match knows of its tribes.
fn asked_for_help(screen: Screen) -> Desk {
    let mut d = Desk::new("paper", "en", screen, sample::full());
    let tribe = Tribe { game: GameId::S3, number: 0 };
    let economy = wusel_chains::usual(&wusel_match::Rulebook::default(), tribe);
    d.menu.world.chains.learn(wusel_menu::world::Known { tribe, economy: economy.map(Into::into), names: Default::default() });
    d.menu.world.chains.tribes = vec![tribe];
    d.menu.world.lookup.as_mut().unwrap().house = Some("SAWMILL".into());
    d.plug_pad(1);
    d.wait(0.5);
    d.menu.open_help(&mut d.ui);
    d.wait(0.5);
    d
}

#[test]
fn everything_one_can_look_up() {
    let mut d = asked_for_help(HD);
    // what the match asks for comes first, then the building that was open
    d.click("look:goal:0");
    assert!(d.reads("Your own people must not starve on the way."));
    d.click("look:house:SAWMILL");
    assert!(d.reads("Sawmiller"), "{:?}", d.texts());
    d.click("look:rules");
    assert!(d.menu.shown().item(id("to-options")).is_some(), "{:?}", d.texts());
    // (the messages have a place of their own in the match, and numbers are only found)
    assert!(!d.reads("Messages") && !d.reads("Numbers"), "{:?}", d.texts());
    d.say("part", What::Choose(2));
    assert!(d.row("look:house:SAWMILL").is_some());
    d.click("look:seen:2");
    assert!(d.reads("Tears the building down."), "{:?}", d.texts());
    d.say("part", What::Choose(1));
    assert!(d.at("key:s4:control-0").is_some(), "{:?}", d.texts());
    d.say("device", What::Choose(2));
    d.click("look:finger:two");
    assert!(d.reads("The map moves along with them."));
    d.say("part", What::Choose(0));
    d.click("manual");
    assert_eq!(d.asked(|o| matches!(o, Out::Manual(_))), 1);
}

/// A goal comes first where a match has one of its own, and what somebody points at before all else
/// that is on the screen.
#[test]
fn the_help_begins_with_what_they_want_to_know() {
    let first = |change: fn(&mut wusel_menu::world::Lookup), part: usize| {
        let mut d = asked_for_help(HD);
        change(d.menu.world.lookup.as_mut().unwrap());
        d.say("part", What::Choose((part + 1) % 3));
        d.say("part", What::Choose(part));
        d.wait(0.3);
        let Some(Body::Items(l)) = d.menu.shown().part("list").cloned() else { panic!("no list") };
        (l.items[0].id, l.items[0].name.to_string(), l.items[0].note.to_string())
    };
    let (_, name, note) = first(|_| (), 0);
    assert_eq!((&*name, &*note), ("Goal of this match", "The quiet valley"));
    let (row, ..) = first(|l| (l.own_goal, l.house) = (false, None), 0);
    assert_eq!(row, id("look:book:s4.begin"));
    assert_eq!(first(|_| (), 2).0, id("look:house:SAWMILL"));
    assert_eq!(first(|l| l.pointed = true, 2).0, id("look:seen:0"));
    // what has only a name comes last, and if nothing has more there is no empty half
    let one_name = |l: &mut wusel_menu::world::Lookup| {
        l.house = None;
        l.seen[0].note.clear();
    };
    assert_eq!(first(one_name, 2).0, id("look:seen:1"));
    let mut d = asked_for_help(HD);
    let l = d.menu.world.lookup.as_mut().unwrap();
    l.house = None;
    l.seen.iter_mut().for_each(|s| s.note.clear());
    d.say("part", What::Choose(2));
    d.wait(0.3);
    assert!(d.menu.shown().part("list").is_some() && d.menu.shown().part("story").is_none(), "{:?}", d.texts());
}

/// What a map says of itself is the first thing, by its own name where the match has another goal.
#[test]
fn the_help_begins_with_the_words_of_the_map() {
    let rows = |goal: &[(&str, &str)]| {
        let mut d = asked_for_help(HD);
        let l = d.menu.world.lookup.as_mut().unwrap();
        l.goal = goal.iter().map(|(title, text)| (title.to_string(), text.to_string())).collect();
        d.say("part", What::Choose(1));
        d.say("part", What::Choose(0));
        d.wait(0.3);
        let Some(Body::Items(l)) = d.menu.shown().part("list").cloned() else { panic!("no list") };
        let names = l.items[..goal.len()].iter().map(|i| i.name.to_string()).collect::<Vec<_>>();
        d.click("look:goal:0");
        assert!(d.reads(goal[0].1), "{:?}", d.texts());
        names
    };
    let map = ("The quiet valley", "Collect 150 gold.");
    assert_eq!(rows(&[map]), ["Goal of this match"]);
    assert_eq!(rows(&[map, ("", "The last team left wins.")]), ["What it is about", "Goal of this match"]);
    assert_eq!(rows(&[("Collectors", "Who has the most wins."), map]), ["Collectors", "What it is about"]);
}

/// The button for a building tells what the building is good for, too: the building's own words only
/// once, and below a heading there is something.
#[test]
fn a_button_that_builds_tells_of_the_building() {
    let mut d = asked_for_help(HD);
    let tribe = Tribe { game: GameId::S3, number: 0 };
    let economy = wusel_chains::usual(&wusel_match::Rulebook::default(), tribe).expect("an economy");
    let far = |h: &&wusel_chains::House| !h.recipes.is_empty() && h.facts.iter().any(|f| matches!(f, wusel_chains::Fact::Radius(_)));
    let name = economy.houses.iter().find(far).expect("a house that works outside").name.clone();
    let names = [(format!("building:{name}"), "Old lodge".to_string()), (format!("about:building:{name}"), "Words of its own.".to_string())];
    let known = wusel_menu::world::Known { tribe, economy: Some(economy.into()), names: std::sync::Arc::new(names.into_iter().collect()) };
    d.menu.world.chains.learn(known);
    let seen = &mut d.menu.world.lookup.as_mut().unwrap().seen;
    seen.insert(0, Sight { name: "Old lodge".into(), note: "What the button says.".into(), pictured: false });
    d.say("part", What::Choose(2));
    d.click("look:seen:0");
    d.wait(0.3);
    assert!(d.reads("What the button says.") && !d.reads("Words of its own."), "{:?}", d.texts());
    assert!(d.reads("Good to know") && d.reads("Works up to"), "{:?}", d.texts());
}

#[test]
fn one_search_for_all_help() {
    let mut d = asked_for_help(HD);
    d.say("search", What::Text("saw".into()));
    assert!(d.row("look:house:SAWMILL").is_some());
    d.say("search", What::Text("scroll".into()));
    assert!(d.row("look:key:s4:control-0").is_some() && d.row("look:house:SAWMILL").is_none(), "{:?}", d.texts());
    d.say("search", What::Text("tears down".into()));
    assert!(d.row("look:seen:2").is_some(), "{:?}", d.texts());
    d.say("search", What::Text("carriers".into()));
    d.click("look:rule:carriers");
    assert!(d.reads("In this match"), "{:?}", d.texts());
    d.say("search", What::Text("mushroom farm".into()));
    d.click("look:book:s4.dark");
    assert!(d.reads("Against it"), "{:?}", d.texts());
    d.click("to-book");
    d.wait(0.3);
    assert_eq!(d.menu.page(), "book");
    assert!(d.reads("Against it"), "{:?}", d.texts());
    d.say("", What::Back);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "help");
    d.say("search", What::Text("nothing is called that".into()));
    assert!(d.reads("Nothing found"));
}

/// The rows lead to the pages where more is said, and back comes here.
#[test]
fn from_the_help_to_other_pages() {
    let mut d = asked_for_help(HD);
    d.click("look:house:SAWMILL");
    d.click("to-chains");
    assert_eq!(d.menu.page(), "chains");
    d.say("", What::Back);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "help");
    d.say("part", What::Choose(1));
    d.click("key:s4:control-3");
    assert_eq!(d.menu.page(), "controls");
    d.wait(0.5);
    assert_eq!(d.ui.focused(0).unwrap().id, "key:s4:control-3".into());
    d.say("", What::Back);
    d.wait(0.3);
    d.say("part", What::Choose(0));
    d.click("look:rules");
    d.click("to-options");
    assert_eq!(d.menu.page(), "options");
}

/// With a controller what somebody is at is what the text is about; on a small screen a row opens it.
#[test]
fn help_with_a_controller_and_on_a_phone() {
    let mut d = asked_for_help(HD);
    d.say("part", What::Choose(2));
    d.push(1, B::Up);
    let (list, n, _) = d.row("look:seen:0").expect("the first button");
    d.ui.focus(0, list, n);
    d.wait(0.3);
    assert!(d.reads("sorted by what it is for."), "{:?}", d.texts());
    let (list, n, _) = d.row("look:seen:1").expect("the next one");
    d.ui.focus(0, list, n);
    d.wait(0.3);
    assert!(d.reads("what they are to become."), "{:?}", d.texts());
    let mut d = asked_for_help(Screen::new(640.0, 360.0).touched(5.0));
    d.say("part", What::Choose(2));
    d.click("look:seen:2");
    assert!(d.reads("Tears the building down."), "{:?}", d.texts());
}

/// F1 on any page of the menu: what stands there, the keys, the ways to all else that explains
/// something, and the one to a report.
#[test]
fn help_in_the_menu() {
    let mut d = desk(World { lookup: None, ..sample::full() });
    d.show("options");
    d.wait(0.3);
    d.key(Key::F1);
    // (first the client keeps a picture of what is there)
    assert_eq!((d.asked(|o| *o == Out::AskHelp), d.menu.page()), (1, "options"));
    d.menu.open_help(&mut d.ui);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "help");
    assert!(d.menu.shown().parts.iter().any(|p| p.slot == "list"), "{:?}", d.texts());
    for name in ["report", "chains", "credits"] {
        assert!(d.menu.shown().item(id(name)).is_some(), "no {name}");
    }
    d.say("part", What::Choose(2));
    assert!(d.row("look:seen:0").is_some(), "{:?}", d.texts());
    d.say("part", What::Choose(1));
    assert!(d.menu.shown().item(id("report")).is_some());
    d.say("search", What::Text("mushroom farm".into()));
    assert!(d.row("look:book:s4.dark").is_some(), "{:?}", d.texts());
    // once more: it is open already
    d.key(Key::F1);
    assert_eq!(d.asked(|o| *o == Out::AskHelp), 1);
    d.click("report");
    assert_eq!(d.asked(|o| *o == Out::AskReport), 1);
    d.say("", What::Back);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "options");
}

/// What somebody has begun to write is still there after a look at the help.
#[test]
fn from_a_report_to_the_help_and_back() {
    let mut d = desk(World { lookup: None, ..sample::full() });
    d.show("report");
    d.wait(0.3);
    d.key(Key::F1);
    assert_eq!(d.asked(|o| *o == Out::AskHelp), 1);
    d.menu.open_help(&mut d.ui);
    d.wait(0.3);
    d.click("report");
    d.wait(0.3);
    assert_eq!((d.asked(|o| *o == Out::AskReport), d.menu.page()), (0, "report"));
}

/// The report is one press away, whatever is looked up, and always at the same place.
#[test]
fn every_side_of_the_help_leads_to_a_report() {
    for screen in [HD, Screen::new(640.0, 360.0).touched(5.0)] {
        let mut d = asked_for_help(screen);
        let at = d.ui.rect(id("report")).expect("the button");
        for n in 0..3 {
            d.say("part", What::Choose(n));
            d.wait(0.3);
            assert_eq!(d.ui.rect(id("report")), Some(at), "tab {n}");
            assert!(d.reads("Report a bug"), "tab {n}: {:?}", d.texts());
        }
        d.say("search", What::Text("saw".into()));
        d.wait(0.3);
        assert_eq!(d.ui.rect(id("report")), Some(at));
    }
}

/// The key for a report stands on its button for whoever has keys, and not for whoever has a controller.
#[test]
fn a_controller_is_told_no_key() {
    let key = |d: &Desk| d.menu.shown().item(id("report")).unwrap().note.to_string();
    let mut d = asked_for_help(HD);
    d.key(Key::ArrowDown);
    d.wait(0.3);
    assert!(key(&d).contains("F2"), "{:?}", d.texts());
    assert!(d.reads(&key(&d)), "{:?}", d.texts());
    d.push(1, B::Down);
    d.wait(0.3);
    assert_eq!(key(&d), "");
    d.key(Key::ArrowDown);
    d.wait(0.3);
    assert!(key(&d).contains("F2"), "{:?}", d.texts());
}

/// What did not work can be copied, and a report has it in it.
#[test]
fn what_did_not_work_goes_into_a_report() {
    let mut d = desk(sample::full());
    d.show("options");
    d.menu.error(&mut d.ui, "the disk is full");
    d.wait(0.3);
    assert!(d.reads("the disk is full") && d.reads("Try it once more."), "{:?}", d.texts());
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Copy("the disk is full".into())), 1);
    assert!(d.reads("the disk is full"), "it is gone");
    d.click("answer:2");
    assert_eq!(d.asked(|o| *o == Out::AskReport), 1);
    d.show("report");
    d.wait(0.3);
    // (what is written in a field of many lines is not among the texts of a page)
    d.click("report-send");
    let sent = reports(&d);
    assert!(sent.len() == 1 && sent[0].1.contains("the disk is full"), "{sent:?}");
}

// ---- the map several times ----

#[test]
fn the_map_several_times() {
    let mut d = desk(sample::full());
    d.show("free");
    d.click("more-rules");
    d.click("repeat");
    assert_eq!(d.menu.page(), "repeat");
    let of_map = setup(&d).places.len();
    d.say("across", What::Choose(1));
    d.say("down", What::Choose(2));
    let r = &setup(&d).repeat;
    assert_eq!((r.across, r.down, setup(&d).places.len()), (2, 3, of_map * 6));
    assert!(d.reads(&format!("2 × 3: {} players", of_map * 6)), "it says how many have room");
    let picture = d.menu.match_picture(setup(&d));
    assert!(matches!(picture, Some(Picture::Repeated { across: 2, down: 3, .. })), "{picture:?}");
    // everybody keeps the place on the first copy
    assert_eq!(setup(&d).people[0].place, Some(1));
    d.click("once");
    assert!(setup(&d).repeat.is_once() && setup(&d).places.len() == of_map);

    // the land grows with the computer players
    d.say("as-needed", What::Switch(true));
    for _ in 0..of_map * 2 {
        d.click("one-more");
        d.wait(0.1);
    }
    let s = setup(&d);
    assert!(s.repeat.copies() >= 2 && s.players().len() > of_map, "{:?}", s.repeat);
    assert!(s.players().iter().all(|n| usize::from(*n) <= s.places.len()));
    d.click("done");
    assert_eq!(d.menu.page(), "match-rules", "one step back");
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "free");
}

#[test]
fn guests_see_how_often() {
    let mut d = desk(sample::room_world());
    d.menu.world.setup.as_mut().unwrap().set_repeat(2, 2, false);
    d.menu.world.machine = 1;
    d.show("repeat");
    let before = setup(&d).clone();
    d.say("across", What::Choose(4));
    d.say("as-needed", What::Switch(true));
    assert_eq!(*setup(&d), before);
    assert!(d.at("one-more").is_none() && d.at("once").is_none());
    assert!(d.reads("2 × 2"));
}

#[test]
fn each_way_to_cheat_has_a_name() {
    for lang in ["en", "de", "fr", "es", "ru", "zh-Hans", "pl"] {
        let file = format!("{}/i18n/{lang}.ftl", env!("CARGO_MANIFEST_DIR"));
        let texts = std::fs::read_to_string(file).unwrap();
        for c in Cheat::ALL {
            let key = format!("page-cheat-{} = ", c.name());
            assert!(texts.lines().any(|l| l.starts_with(&key)), "{lang}: {key}");
        }
    }
}

// ---- modes ----

#[test]
fn modes_of_a_match() {
    let script = |d: &Desk| setup(d).places.iter().filter(|p| p.computer.as_ref().is_some_and(|c| c.ai == wusel_match::ai::SCRIPT)).count();
    let mut d = desk(sample::full());
    d.show("free");
    d.click("more-rules");
    d.click("modes");
    assert_eq!(d.menu.page(), "modes");
    assert!(d.reads("Your clock runs"), "the first one says what it is about");
    // choosing a row only shows it
    d.say("mode:waves", What::Press);
    assert!(setup(&d).modes.is_empty() && d.at("set:waves").is_none());
    d.click("take");
    assert_eq!((setup(&d).modes[0].id.as_str(), script(&d)), ("waves", 1), "its player has a place");
    d.say("set:waves", What::Slide(3.0));
    d.say("set:size", What::Choose(2));
    let m = &setup(&d).modes[0];
    assert_eq!([m.value("waves"), m.value("size")], [Some(OfMode::Number(3)), Some(OfMode::Text("large".into()))]);
    // pressing the chosen one takes it, or not any more
    d.say("mode:capital", What::Press);
    d.say("mode:capital", What::Press);
    assert_eq!(setup(&d).modes.len(), 2);
    d.say("mode:waves", What::Press);
    d.click("remove");
    assert_eq!((setup(&d).modes.len(), script(&d)), (1, 0), "the place is free again");
    d.click("done");
    assert_eq!(d.menu.page(), "match-rules", "one step back");
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "free");
    d.click("begin");
    assert_eq!(started(&d).map(|s| s.modes.len()), Some(1));
}

/// What a script lets people write, and where its own player sits.
#[test]
fn a_mode_with_words_and_a_seat() {
    let text = "mode{ name = \"Guests\", seat = { bandits = { en = \"Bandits\", de = \"Räuber\" } }, settings = {
        greeting = { default = \"Hello\", text = \"Greeting\" }, gold = { default = 2000, from = 100, to = 90000, text = \"Gold\" } } }";
    let mode = wusel_match::modes::Mode::read(wusel_match::script::state::Kind::Mode, "guests", text).unwrap();
    let mut d = desk(sample::full());
    d.menu.world.modes = vec![wusel_match::modes::Found { id: "guests".into(), is_own: false, mode: Ok(mode) }];
    d.show("maps");
    // (one with a place for somebody else, too)
    let m = d.menu.world.maps.iter().find(|m| m.players >= 4 && !m.single_player && m.needs.is_none()).unwrap();
    let path = format!("map:{}", m.path().unwrap().display());
    d.say(&path, What::Press);
    d.say(&path, What::Press);
    assert_eq!(d.menu.page(), "free");
    d.wait(0.5);
    d.click("more-rules");
    d.click("modes");
    d.click("take");
    let value = |d: &Desk, key: &str| setup(d).modes[0].value(key).unwrap();
    d.say("set:greeting", What::Text("Welcome".into()));
    assert_eq!(value(&d, "greeting"), OfMode::Text("Welcome".into()));
    for (typed, there) in [("7", 2000), ("no", 2000), ("70000", 70000), ("7000000", 70000)] {
        d.say("set:gold", What::Text(typed.into()));
        assert_eq!(value(&d, "gold"), OfMode::Number(there), "{typed}");
    }
    d.click("done");
    d.show("free");

    let seat = |d: &Desk| (1..=setup(d).places.len() as u8).find(|n| setup(d).seat_of(*n) == Some("bandits")).unwrap();
    let mine = |d: &Desk| setup(d).person(0, 0).unwrap().place;
    let (old, me) = (seat(&d), mine(&d).unwrap());
    // the player of the script to where somebody else is
    let to = (1..=setup(&d).places.len() as u8).find(|n| ![old, me].contains(n)).unwrap();
    let there = setup(&d).place(to).unwrap().computer.clone();
    d.click(&format!("who:{to}"));
    d.wait(0.4);
    d.say_on("seat", "seat:bandits", What::Press);
    assert_eq!((seat(&d), &setup(&d).place(old).unwrap().computer), (to, &there));
    d.say_on("seat", "sit", What::Press);
    assert_eq!((seat(&d), mine(&d)), (me, Some(to)), "they have changed places");
}

#[test]
fn guests_read_the_modes() {
    let mut d = desk(sample::room_world());
    d.menu.world.machine = 1;
    d.show("modes");
    assert!(d.reads("Your clock runs"));
    let before = setup(&d).clone();
    d.say("set:minutes", What::Slide(3.0));
    d.say("mode:king-of-the-hill", What::Press);
    d.say("mode:king-of-the-hill", What::Press);
    assert_eq!(*setup(&d), before);
    assert!(d.at("take").is_none() && d.at("remove").is_none() && d.at("mode:waves").is_none());
}

/// A match and a replay of another release: which one is needed, and the way there.
#[test]
fn another_release() {
    let needs = |way| Some(Needs { version: "0.2.900".into(), way });
    let mut w = sample::full();
    let fits = Room { games: vec![GameId::S4], players: 1, most: 4, needs: None, ..w.online.rooms[0].clone() };
    w.online.rooms = vec![
        Room { id: "fetch".into(), name: "A".into(), needs: needs(Way::Fetch), ..fits.clone() },
        Room { id: "words".into(), name: "B".into(), needs: needs(Way::Instead("Ask Emil.".into())), ..fits },
    ];
    w.replays = vec![Replay { id: "r".into(), needs: needs(Way::Here), ..w.replays[0].clone() }];
    let mut d = desk(w);
    d.show("online");
    // (the first line is chosen from the beginning)
    assert!(d.reads("0.2.900"));
    d.click("join");
    let to = |errand| Out::OtherRelease { version: "0.2.900".into(), errand };
    assert_eq!(d.asked(|o| *o == to(Errand::Room("fetch".into()))), 1);
    // where there is no way it is said in words
    d.say("room:words", What::Press);
    d.say("room:words", What::Press);
    assert!(d.ui.is_open("message") && d.reads("Ask Emil."));
    assert_eq!(d.asked(|o| matches!(o, Out::OtherRelease { .. } | Out::Join(_))), 1);
    d.click("answer:0");

    d.show("replays");
    d.click("watch");
    assert_eq!(d.asked(|o| *o == to(Errand::Replay("r".into()))), 1);
    assert_eq!(d.asked(|o| matches!(o, Out::WatchReplay(_))), 0);

    // the host has refused us: the same way, after a question
    let n = needs(Way::Fetch).unwrap();
    d.menu.other_release(&mut d.ui, &n, Errand::Code("192.0.2.7".into()));
    d.wait(0.5);
    assert!(d.reads("0.2.900"));
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == to(Errand::Code("192.0.2.7".into()))), 1);

    // it says which of the two is the newer one, and that ours is about to become it
    d.menu.world.version = "0.2.100".into();
    d.menu.other_release(&mut d.ui, &needs(Way::Fetch).unwrap(), Errand::Code("a".into()));
    d.wait(0.5);
    assert!(d.reads("newer release 0.2.900") && d.reads("put beside yours"));
    d.click("answer:0");
    d.menu.world.version = "0.3.1".into();
    d.menu.other_release(&mut d.ui, &needs(Way::Update).unwrap(), Errand::Code("b".into()));
    d.wait(0.5);
    assert!(d.reads("older release 0.2.900") && d.reads("becomes this release") && d.reads("Update and join"));
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == to(Errand::Code("b".into()))), 1);
}

/// The host has chosen a game whose rules are others here.
#[test]
fn another_release_in_a_room() {
    let mut w = sample::room_world();
    let game = w.setup.as_ref().unwrap().games()[0];
    w.machine = 1;
    let m = &mut w.setup.as_mut().unwrap().machines[1];
    (m.games, m.apart, m.release) = (Vec::new(), vec![game], "0.3.0".into());
    w.lobby.needs = Some(Needs { version: "0.2.900".into(), way: Way::Fetch });
    let mut d = desk(w);
    d.show("free");
    d.click("other-release");
    assert_eq!(d.asked(|o| *o == Out::OtherRelease { version: "0.2.900".into(), errand: Errand::Lobby }), 1);
    // nobody else needs anything
    d.menu.world.machine = 2;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert_eq!(d.at("other-release"), None);
}

/// Two armies: people are chosen, copied to the other side, and the fights begin, are told about
/// and are forgotten as soon as an army is another one.
#[test]
fn who_wins() {
    let mut d = desk(sample::full());
    d.click("free");
    d.say_behind("duel", What::Press);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "duel");
    let fights = |d: &Desk| {
        let all = d.client.done.iter().filter_map(|o| if let Out::Duel { armies, runs, .. } = o { Some((armies.clone(), *runs)) } else { None });
        all.collect::<Vec<_>>()
    };
    // somebody stands there already
    d.click("fight");
    d.wait(0.3);
    let first = fights(&d);
    assert_eq!(first.len(), 1);
    let (armies, runs) = &first[0];
    assert_eq!(*runs, 50);
    assert!(armies.iter().all(|a| a.men.len() == 1 && a.men[0].1 == 10 && a.strength == 100), "{armies:?}");
    // (12 of 50, and the rest had no winner)
    assert!(d.reads("50 % : 24 %"), "{:?}", d.texts());
    // more of them, and the other army the same
    let kind = armies[0].men[0].0;
    d.say(&format!("men:{kind}"), What::Slide(25.0));
    d.wait(0.3);
    assert!(!d.reads("50 % : 24 %"));
    d.say("same", What::Press);
    d.say("runs", What::Choose(0));
    d.say("fight", What::Press);
    d.wait(0.3);
    let (armies, runs) = fights(&d).pop().unwrap();
    assert_eq!((armies[0].clone(), runs), (armies[1].clone(), 10));
    assert_eq!(armies[0].men, [(kind, 25)]);
    // nobody cannot fight
    d.say("nobody", What::Press);
    d.say("fight", What::Press);
    d.wait(0.3);
    assert_eq!(fights(&d).len(), 2);
    // whoever goes away wants to know no more
    let before = d.asked(|o| *o == Out::EndDuel);
    d.push(1, B::East);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "match-rules");
    assert_eq!(d.asked(|o| *o == Out::EndDuel), before + 1);
}

/// The same match, with the panel for trying things.
#[test]
fn a_match_as_a_simulation() {
    let mut d = desk(sample::full());
    d.click("free");
    d.say_behind("simulate", What::Press);
    d.wait(0.3);
    assert_eq!(d.asked(|o| matches!(o, Out::Simulate(_))), 1);
    assert_eq!(d.asked(|o| matches!(o, Out::Start(_))), 0);
}

/// Whoever gives up is asked first; only over a match, and not among what a search finds.
#[test]
fn giving_up_asks_first() {
    let mut d = desk(sample::full());
    d.show("options");
    assert_eq!(d.at("give-up:1"), None);
    d.menu.world.may_give_up = vec![(1, "Anna".into())];
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    let gave_up = |d: &Desk| d.asked(|o| *o == Out::GiveUp(1));
    d.click("give-up:1");
    assert!(d.reads("Give up this match?"));
    d.click("answer:0");
    assert_eq!(gave_up(&d), 0);
    d.click("give-up:1");
    d.click("answer:1");
    assert_eq!(gave_up(&d), 1);
    d.say("search", What::Text("hints".into()));
    d.wait(0.3);
    assert_eq!(d.at("give-up:1"), None);
}

/// Where one opens or joins a match, a button tells of the build for matches over the internet:
/// only in a client that has the option for it, and never again once it was refused.
#[test]
fn the_offer_to_play_over_the_internet() {
    let like = |o: &Opt| Opt { key: "offer_warpzone".into(), category: "optcat-general".into(), kind: OptKind::Switch, presets: None, value: 1, off: None, ..o.clone() };
    let mut d = desk(sample::full());
    d.show("online");
    assert_eq!(d.at("offer"), None, "nobody else has it");
    let o = like(&d.menu.world.options[0]);
    d.menu.world.options.push(o);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    let web = |d: &Desk| d.asked(|o| matches!(o, Out::Web(page) if page == "https://warpzone.gg/games/wusel-engine"));
    d.click("offer");
    assert!(d.reads("rooms with a code") && d.reads("come along"));
    // later: nothing happens, and it stays
    d.click("answer:0");
    assert_eq!((web(&d), d.at("offer").is_some()), (0, true));
    d.click("offer");
    d.click("answer:2");
    assert_eq!((web(&d), d.at("offer").is_some()), (1, true));
    // from a copy that has everything beside it nothing comes along
    d.menu.world.keeping.is_beside = true;
    d.click("offer");
    assert!(d.reads("rooms with a code") && !d.reads("come along"));
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Set { key: "offer_warpzone".into(), value: 0 }), 1);
    d.wait(0.3);
    assert_eq!((web(&d), d.at("offer")), (1, None));
    // the host of a room has it too, nobody who plays alone
    let mut w = sample::room_world();
    let o = like(&w.options[0]);
    w.options.push(o);
    let mut d = desk(w);
    d.show("free");
    assert!(d.at("offer").is_some());
    d.menu.world.lobby.door = Door::Here;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert_eq!(d.at("offer"), None);
}

/// The same where the match goes on from a replay: the way back to that.
#[test]
fn going_back_to_the_replay_asks_first() {
    let mut d = desk(sample::full());
    d.show("options");
    assert_eq!(d.at("to-replay"), None);
    d.menu.world.to_replay = true;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    let went = |d: &Desk| d.asked(|o| *o == Out::ToReplay);
    d.click("to-replay");
    d.click("answer:0");
    assert_eq!(went(&d), 0);
    d.click("to-replay");
    d.click("answer:1");
    assert_eq!(went(&d), 1);
}

/// Nobody is sent away from a match that has ended: the window with the statistics says how it went, and
/// only their answer ends it. To close it is to stay.
#[test]
fn nobody_is_sent_away_after_a_match() {
    use wusel_menu::world::Ended;
    let after = |won: bool, mission: bool, to_replay: bool| {
        let mut d = desk(sample::full());
        d.menu.world.over = Some(GameId::S4);
        d.menu.world.ended = Some(Ended { mission });
        d.menu.world.to_replay = to_replay;
        if let Some(r) = &mut d.menu.world.result {
            (r.won, r.text) = (Some(won), String::new());
        }
        d.show("result");
        d.wait(0.5);
        d
    };
    let left = |d: &Desk| [false, true].map(|leave| d.asked(|o| *o == Out::Ended { leave }));

    // an older savegame knows only the last minutes of some numbers: it begins with one that has a course
    let mut d = after(true, false, false);
    let name = |d: &Desk| d.menu.curves_now().0.to_string();
    let first = name(&d);
    if let Some(r) = &mut d.menu.world.result {
        let late = r.seconds as u32 - 60;
        r.groups[0].all[0].lines.iter_mut().for_each(|l| l.1 = vec![(late, 7)]);
    }
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert_ne!(name(&d), first);

    // what a mission tells at its end stands there, and so does all that is always there
    let mut d = after(true, true, false);
    if let Some(r) = &mut d.menu.world.result {
        r.text = "The well is found, and the land is green again.".into();
    }
    d.menu.refresh(&mut d.ui);
    d.wait(0.5);
    assert!(["Victory", "The well is found", "The Dark Tribe: Winter", "1:28:41", "Victory for", "Soldiers"].iter().all(|t| d.reads(t)), "{:?}", d.texts());

    let mut d = after(false, false, false);
    assert!(["Defeat", "1:28:41", "Soldiers", "Look on", "To the menu"].iter().all(|t| d.reads(t)), "{:?}", d.texts());
    assert!([d.at("next"), d.at("again"), d.at("watch"), d.at("start"), d.at("to-replay")].iter().all(Option::is_none));
    d.click("back");
    assert_eq!((d.menu.page(), left(&d)), ("result", [1, 0]));
    d.click("stay");
    assert_eq!(left(&d), [2, 0]);
    d.click("away");
    assert_eq!(left(&d), [2, 1]);
    let d = after(true, false, false);
    assert!(d.reads("Victory") && d.reads("Play on"), "{:?}", d.texts());
    // a match that goes on from a replay: that is one more way
    let mut d = after(true, true, true);
    assert!(d.reads("To the campaign"));
    d.click("to-replay");
    assert_eq!((d.asked(|o| *o == Out::ToReplay), left(&d)), (1, [0, 0]));
}

/// Over a match that goes on they are a window that looks the same in every look; it can be moved, and
/// put back into the middle.
#[test]
fn the_statistics_of_a_running_match_are_a_window() {
    for name in desk::SKINS {
        let mut world = sample::full();
        world.over = Some(GameId::S4);
        world.window.always = Some(false);
        if let Some(r) = &mut world.result {
            (r.won, r.running, r.text) = (None, true, String::new());
        }
        let mut d = Desk::new(name, "en", HD, world);
        d.show("result");
        d.wait(0.4);
        assert_eq!(&*d.menu.shown().kind, "standing", "{name}");
        assert!(["Statistics", "Player 4", "Settlers", "Strength"].iter().all(|t| d.reads(t)), "{name}: {:?}", d.texts());
        let (window, handle) = d.menu.statistics_window(&d.ui).expect("a window");
        assert!(window.x > 20.0 && window.y > 40.0 && window.contains(handle.x, handle.y), "{name}: {window:?} {handle:?}");
        d.menu.move_statistics(&mut d.ui, (-500.0, 5000.0));
        d.wait(0.3);
        let (moved, _) = d.menu.statistics_window(&d.ui).expect("a window");
        assert!(moved.x.abs() < 2.0 && (moved.bottom() - 1080.0).abs() < 2.0, "all of it stays to be seen: {moved:?}");
        assert_eq!(d.menu.world.window.spot, Some((0.0, 1.0)));
        // (the button for the way back is only there for whoever has moved it)
        d.click("window-back");
        assert_eq!(d.asked(|o| *o == Out::WindowBack), 1);
        d.click("window-always");
        assert_eq!(d.asked(|o| *o == Out::WindowAlways(true)), 1);
        // the table tells of now, whatever somebody points at, until they press a moment
        let point = |d: &mut Desk, x: f32, grip: Grip| {
            d.say("moment", What::Point { at: (x, 0.5), grip });
            d.wait(0.3);
        };
        let chosen = |d: &mut Desk| d.at("moment-now").is_some();
        assert!(d.reads("Now") && !d.reads("44:00") && !d.reads("1:28:41"), "{name}: {:?}", d.texts());
        point(&mut d, 0.37, Grip::Over);
        assert!(d.reads("Now") && d.reads("44:00") && !chosen(&mut d), "{name}: {:?}", d.texts());
        point(&mut d, 0.37, Grip::Down);
        point(&mut d, 0.37, Grip::Cancel);
        assert!(d.reads("44:00") && chosen(&mut d), "{name}: {:?}", d.texts());
        d.click("moment-now");
        assert!(d.reads("Now") && !d.reads("44:00") && !chosen(&mut d), "{name}: {:?}", d.texts());
        // small it has the curves of one number, and a place of its own
        d.click("window-size");
        assert_eq!(d.asked(|o| *o == Out::WindowSmall(true)), 1);
        d.menu.world.window.small = true;
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        let (small, _) = d.menu.statistics_window(&d.ui).expect("a window");
        assert!(small.w < 0.5 * window.w && small.h < 0.5 * window.h && d.at("figure:land").is_none() && d.at("moment").is_some(), "{name}: {small:?}");
        assert_eq!(d.ui.problems(), Vec::<String>::new(), "{name}");
        d.menu.move_statistics(&mut d.ui, (-500.0, -500.0));
        assert_eq!((d.menu.world.window.spot, d.menu.world.window.small_spot), (Some((0.0, 1.0)), Some((0.0, 0.0))));
        // back to where it was, and the large one stays where somebody has put it
        d.menu.put_statistics_back(&mut d.ui);
        d.wait(0.3);
        assert_eq!((d.menu.world.window.spot, d.menu.world.window.small_spot), (Some((0.0, 1.0)), None));
        assert_eq!(d.at("window-back"), None, "{name}");
        assert_eq!(d.menu.statistics_window(&d.ui).expect("a window").0, small, "{name}");
        // (over what the game has at the lower edge, as far as there is room)
        let area = d.ui.measures().area;
        d.menu.world.window.clear = 0.3;
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        let (over, _) = d.menu.statistics_window(&d.ui).expect("a window");
        assert!(over.bottom() <= area.y + 0.7 * area.h + 2.0 && over.x == small.x && over.y >= area.y, "{name}: {over:?}");
        d.click("window-size");
        assert_eq!(d.asked(|o| *o == Out::WindowSmall(false)), 1);
        // (one way to close it is enough)
        assert_eq!(d.at("close"), None);
        d.click("back");
        assert_eq!(d.menu.page(), "start", "{name}");
    }
}

/// After a match one page tells it all: who won, everybody's numbers in groups, one of them in the
/// course of the match, and what everybody had at the moment somebody points at. The replay goes from
/// there.
#[test]
fn the_statistics_can_be_read_and_lead_into_the_replay() {
    let mut world = sample::full();
    if let Some(r) = &mut world.result {
        (r.text, r.rewatch) = (String::new(), true);
    }
    let mut d = desk(world);
    d.show("result");
    assert!(["Victory for Player 1", "Settlers", "Strength", "At the end", "Food"].iter().all(|t| d.reads(t)), "{:?}", d.texts());
    // (from a minute before it was decided, if nobody chose a moment)
    assert!(d.reads("Replay from 1:27:10"));
    let point = |d: &mut Desk, x: f32, grip: Grip| {
        d.say("moment", What::Point { at: (x, 0.5), grip });
        d.wait(0.3);
    };
    // (the chart shows two hours for these 5321 seconds: the numbers of the nearest minute)
    point(&mut d, 0.37, Grip::Over);
    assert!(d.reads("44:00") && !d.reads("Replay from 44:00") && d.reads("At the end"), "{:?}", d.texts());
    point(&mut d, 0.37, Grip::Cancel);
    assert!(d.reads("At the end") && !d.reads("44:00"), "{:?}", d.texts());
    point(&mut d, 0.37, Grip::Down);
    point(&mut d, 0.37, Grip::Up);
    assert!(d.reads("Replay from 44:00"));
    d.click("rewatch");
    assert_eq!(d.asked(|o| *o == Out::WatchFrom("replay-1".into(), 44 * 60)), 1);
    // another number, and without one of them
    assert_eq!(d.menu.curves_now(), ("Soldiers", vec![1, 3, 2, 4]));
    d.click("figure:land");
    assert_eq!(d.menu.curves_now(), ("Land", vec![1, 3, 2, 4]));
    d.click("score:2");
    assert_eq!(d.menu.curves_now(), ("Land", vec![1, 3, 4]));
    d.click("score:2");
    assert_eq!(d.menu.curves_now().1.len(), 4);
    // how much came in a minute is only told of what is counted
    assert_eq!(d.at("rate"), None);
    d.say("group", What::Choose(1));
    d.wait(0.3);
    assert_eq!(d.menu.curves_now().0, "Food");
    assert!(d.reads("Bread") && d.at("rate").is_some() && !d.reads("Settlers"), "{:?}", d.texts());
}

/// Of a hundred the leading ones are shown and whoever sits here, and the table leads on to the others.
#[test]
fn the_curves_of_a_crowd() {
    let mut d = desk(sample::crowd_world());
    d.show("result");
    let shown = |d: &Desk| d.menu.curves_now().1;
    let first = shown(&d);
    assert!(first.len() == 8 && first.contains(&1), "{first:?}");
    d.click("score:1");
    assert!(shown(&d).len() == 7 && !shown(&d).contains(&1));
    assert_eq!(d.at("score:40"), None);
    // (nobody is left out on the way)
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        seen.extend((1..=100).filter(|n| d.at(id(&format!("score:{n}"))).is_some()));
        if d.at("score:100").is_some() {
            break;
        }
        d.click("players:on");
        d.wait(0.3);
    }
    assert!(seen.len() == 100 && d.at("score:1").is_none(), "{seen:?}");
    // the teams have one column each
    d.say("sides", What::Choose(1));
    d.wait(0.3);
    assert!(d.reads("Team 5") && d.at("score:2").is_none(), "{:?}", d.texts());
    assert_eq!(shown(&d).len(), 8);
}

/// Whoever may cheat gets to everybody in the match, and from there to all that can be done for
/// one of them.
#[test]
fn the_page_of_players() {
    let mut d = desk(sample::full());
    d.show("options");
    assert_eq!(d.at("players"), None, "nobody may cheat there");
    d.menu.world.players = sample::somebodies();
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    d.click("players");
    d.wait(0.5);
    assert_eq!(d.menu.page(), "players");
    assert!(d.reads("Anna") && d.reads("Land: 1204"), "{:?}", d.texts());
    let did = |d: &Desk, player: u8, trick: &str| d.asked(|o| *o == Out::Trick { player, trick: trick.into() });
    // one's own: there is nobody to become, only the cheats
    assert_eq!((d.at("play"), d.at("look")), (None, None));
    d.click("tricks");
    d.wait(0.5);
    assert!(d.reads("!incubation2") && d.reads("Show the whole map"), "{:?}", d.texts());
    d.click("win");
    assert_eq!(did(&d, 1, "win"), 1);
    d.wait(0.5);
    d.click("player:2");
    d.wait(0.3);
    assert_eq!(did(&d, 2, "play"), 0, "the first press only shows them");
    d.say("player:1", What::Focus);
    let told = d.menu.shown().part("story").map(|b| if let Body::Story { title, .. } = b { title.to_string() } else { String::new() });
    assert!(told.is_some_and(|t| t.starts_with('2')), "the text is of the one whom the buttons mean");
    d.click("look");
    assert_eq!(did(&d, 2, "look"), 1);
    d.click("player:2");
    assert_eq!(did(&d, 2, "play"), 1);
    d.click("debug");
    assert_eq!(did(&d, 0, "debug"), 1);
    // a match with others, and not started with it
    d.menu.world.no_debug = true;
    d.menu.refresh(&mut d.ui);
    d.wait(0.5);
    assert_eq!(d.at("debug"), None);
}

/// Only the last answer is a yes.
#[test]
fn cheats_are_asked_for_once() {
    let mut d = desk(sample::full());
    d.menu.world.bare = true;
    d.menu.refresh(&mut d.ui);
    d.menu.ask_cheats(&mut d.ui);
    d.wait(0.5);
    assert!(d.reads("Really cheat?") && !d.reads("Campaigns"), "{:?}", d.texts());
    let said = |d: &Desk| [false, true].map(|yes| d.asked(|o| *o == Out::Cheats(yes)));
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!(said(&d), [1, 0]);
    d.menu.ask_cheats(&mut d.ui);
    d.wait(0.5);
    d.click("answer:1");
    assert_eq!(said(&d), [1, 1]);
    // whoever gives an order at a moment that is over is asked in the same way
    d.menu.ask_play_on(&mut d.ui);
    d.wait(0.5);
    assert!(d.reads("Play on from here?"), "{:?}", d.texts());
    d.click("answer:1");
    assert_eq!(said(&d), [1, 2]);
}

/// The key for other pictures asks about the land in 3D: the match goes on with either answer. Where games are
/// missing for it, it says what each is for and where it is sold.
#[test]
fn the_land_in_3d_is_asked_for() {
    let mut d = desk(sample::full());
    let source = "s2-10th".to_string();
    d.menu.world.sources.iter_mut().find(|s| !s.built_in).expect("a source").id = source.clone();
    d.menu.world.bare = true;
    d.menu.refresh(&mut d.ui);
    let said = |d: &Desk| [false, true].map(|yes| d.asked(|o| *o == Out::Solid(yes)));
    d.menu.ask_solid(&mut d.ui, Solid::Load(35));
    d.wait(0.5);
    assert!(d.reads("The land in 3D?") && d.texts().join("|").contains("35 MB"), "{:?}", d.texts());
    d.key(Key::Escape);
    d.wait(0.5);
    assert_eq!(said(&d), [1, 0]);
    d.menu.ask_solid(&mut d.ui, Solid::Ready);
    d.wait(0.5);
    assert!(!d.texts().join("|").contains(" MB"), "{:?}", d.texts());
    d.click("answer:1");
    assert_eq!(said(&d), [1, 1]);
    // what is here is from an older version
    d.menu.ask_solid(&mut d.ui, Solid::Renew(61));
    d.wait(0.5);
    assert!(d.texts().join("|").contains("61 MB") && d.reads("Later"), "{:?}", d.texts());
    d.click("answer:0");
    assert_eq!(said(&d), [2, 1]);
    // one is missing: there is one shop, and the question stays there
    d.menu.ask_solid(&mut d.ui, Solid::Buy(&source));
    d.wait(0.5);
    let shops = |d: &mut Desk| (2..9).filter(|n| d.at(&*format!("answer:{n}")).is_some()).count();
    assert_eq!((d.reads("3D needs another game"), shops(&mut d)), (true, 1), "{:?}", d.texts());
    d.click("answer:2");
    d.wait(0.5);
    assert!(d.asked(|o| matches!(o, Out::Web(page) if page.contains("10th"))) == 1 && d.reads("3D needs another game"));
    d.click("answer:0");
    d.wait(0.5);
    assert_eq!((said(&d), d.menu.world.bare), ([3, 1], false));
    // both are: whoever has one of them shows its folder
    d.menu.world.games.iter_mut().filter(|g| g.tag == "s4").for_each(|g| g.folder = None);
    d.menu.world.bare = true;
    d.menu.ask_solid(&mut d.ui, Solid::Buy(&source));
    d.wait(0.5);
    assert_eq!(shops(&mut d), 3, "{:?}", d.texts());
    d.click("answer:1");
    d.wait(0.5);
    assert_eq!((said(&d), d.menu.page(), d.menu.world.bare), ([3, 1], "sources", false));
}

/// Wherever a match is listed, everybody reads that somebody cheated in it, or may.
#[test]
fn cheats_are_told_of() {
    let full = || {
        let mut w = sample::full();
        w.saves.iter_mut().for_each(|s| s.map = "Green Valley".into());
        (w.saves[0].cheated, w.replays[0].cheated, w.online.rooms[0].cheats) = (true, true, true);
        w.result.iter_mut().for_each(|r| r.cheated = true);
        w
    };
    for (page, words) in [("saves", "With cheats"), ("replays", "With cheats"), ("result", "With cheats"), ("online", "cheats allowed")] {
        let mut d = desk(full());
        d.show(page);
        d.wait(0.3);
        assert!(d.reads(words), "{page}: {:?}", d.texts());
    }
    // before a match with others, but not where somebody plays alone
    for allowed in [false, true] {
        let mut w = sample::room_world();
        if let Some(s) = &mut w.setup {
            s.options.push(("cheats".into(), allowed.into()));
        }
        let mut d = desk(w);
        d.show("free");
        assert_eq!(d.reads("cheats allowed"), allowed, "{:?}", d.texts());
    }
}

/// What was sent last: whether it is an idea, its words, and the parts that go along.
fn reports(d: &Desk) -> Vec<(bool, String, Vec<&'static str>)> {
    let of = |o: &Out| if let Out::SendReport(w) = o { Some((w.idea, w.text.clone(), w.parts.clone())) } else { None };
    d.client.done.iter().filter_map(of).collect()
}

/// The picture has to be taken before the page is there: every way to it only asks the client.
#[test]
fn every_way_to_a_report_asks_first() {
    for (page, over) in [("extras", false), ("options", true), ("help", true)] {
        let mut d = desk(sample::full());
        if over {
            d.menu.world.over = Some(GameId::S4);
        }
        d.show(page);
        d.wait(0.3);
        d.say("report", What::Press);
        d.wait(0.3);
        assert_eq!((d.asked(|o| *o == Out::AskReport), d.menu.page()), (1, page));
    }
    // after a crash it is offered on the first page
    let mut d = desk(sample::full());
    assert!(!d.reads("ended by itself"));
    d.menu.world.report.crashed = true;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("ended by itself"), "{:?}", d.texts());
    d.click("report");
    assert_eq!(d.asked(|o| *o == Out::AskReport), 1);
}

/// Every part can be taken away by itself and all of them with one tick, and what somebody chose
/// is remembered for problems and ideas.
#[test]
fn a_report_takes_along_what_is_ticked() {
    let mut d = desk(sample::full());
    d.show("report");
    d.say("report-send", What::Press);
    assert_eq!(reports(&d), [], "nothing is said yet");
    let send = |d: &mut Desk, text: &str| {
        d.say("report-text", What::Text(text.into()));
        d.say("report-send", What::Press);
        assert_eq!(d.menu.world.report.state, Reporting::Sending);
        d.menu.world.report.state = Reporting::Writing;
        reports(d).pop().unwrap()
    };
    const ALL: [&str; 6] = ["picture", "match", "log", "system", "setup", "measured"];
    assert_eq!(send(&mut d, "  A carrier stands still. "), (false, "A carrier stands still.".into(), ALL.to_vec()));
    let tick = |d: &mut Desk, parts: &[&str]| {
        d.click("report-parts");
        d.wait(0.3);
        parts.iter().for_each(|p| d.click(&format!("part-of:{p}")));
        d.key(Key::Escape);
        d.wait(0.3);
        assert_eq!(d.menu.page(), "report");
    };
    for part in ALL {
        tick(&mut d, &[part]);
        assert_eq!(send(&mut d, "x").2, ALL.into_iter().filter(|p| *p != part).collect::<Vec<_>>());
        tick(&mut d, &[part]);
    }
    d.say("report-idea", What::Press);
    assert_eq!(send(&mut d, "A bridge"), (true, "A bridge".into(), vec!["picture", "system", "setup"]));
    tick(&mut d, &["picture", "log"]);
    assert_eq!(send(&mut d, "A bridge").2, ["log", "system", "setup"]);
    let kept = d.client.done.iter().rev().find_map(|o| if let Out::Remember(m) = o { Some((**m).clone()) } else { None }).unwrap();
    d.say("report-along", What::Switch(false));
    assert_eq!(send(&mut d, "A bridge").2, [""; 0]);

    let mut d = desk(World { memory: kept, ..sample::full() });
    d.show("report");
    assert_eq!(send(&mut d, "x").2, ALL, "a problem has its own ticks");
    d.say("report-idea", What::Press);
    assert_eq!(send(&mut d, "x").2, ["log", "system", "setup"]);
}

/// Whoever draws around something sends that with the picture, and only with it.
#[test]
fn a_report_has_what_is_circled() {
    use wusel_ui::ui::Grip;
    let mut d = desk(sample::full());
    d.show("report");
    d.click("report-circle");
    d.wait(0.3);
    let draw = |d: &mut Desk, places: &[(f32, f32)], end: Grip| {
        let mut say = |at, grip| d.say_on(id("report-look"), "report-picture", What::Point { at, grip });
        say(places[0], Grip::Over);
        say(places[0], Grip::Down);
        places.iter().for_each(|p| say(*p, Grip::Move));
        say(places[places.len() - 1], end);
    };
    let shown = |d: &Desk| d.client.done.iter().rev().find_map(|o| if let Out::Circle(r) = o { Some(r.clone()) } else { None }).unwrap_or_default();
    // around something: the ends meet
    draw(&mut d, &[(0.2, 0.2), (0.4, 0.2), (0.4, 0.4), (0.2, 0.4), (0.2, 0.25)], Grip::Up);
    let all = shown(&d);
    assert_eq!((all.len(), all[0].first(), all[0].last()), (1, Some(&(0.2, 0.2)), Some(&(0.2, 0.2))));
    // a tap is a circle around it
    draw(&mut d, &[(0.7, 0.5)], Grip::Up);
    let ring = shown(&d)[1].clone();
    assert!(ring.len() > 20 && ring.iter().all(|p| (p.0 - 0.7).abs() < 0.1 && (p.1 - 0.5).abs() < 0.1), "{ring:?}");
    // not after all, and one too many
    draw(&mut d, &[(0.1, 0.1), (0.9, 0.9)], Grip::Cancel);
    assert_eq!(shown(&d).len(), 2);
    d.say_on(id("report-look"), "report-uncircle", What::Press);
    assert_eq!(shown(&d).len(), 1);
    d.key(Key::Escape);
    d.wait(0.3);
    assert!(d.reads("Circled in the picture: 1"), "{:?}", d.texts());

    let sent = |d: &mut Desk| {
        d.say("report-text", What::Text("Here".into()));
        d.say("report-send", What::Press);
        d.menu.world.report.state = Reporting::Writing;
        d.client.done.iter().rev().find_map(|o| if let Out::SendReport(w) = o { Some(w.rings.len()) } else { None }).unwrap()
    };
    assert_eq!(sent(&mut d), 1);
    d.say("report-along", What::Switch(false));
    d.wait(0.3);
    assert_eq!((sent(&mut d), d.at("report-circle")), (0, None));
    // on a new picture there is nothing yet
    d.say("report-along", What::Switch(true));
    d.menu.new_report();
    assert_eq!(sent(&mut d), 0);
}

/// With a real finger and a real mouse, on a picture that is large enough in every window.
#[test]
fn the_picture_of_a_report_is_drawn_on_by_hand() {
    use wusel_input::device::{EventKind, TOUCH, TouchPhase};
    let phone = Screen::new(2400.0, 1080.0).touched(15.7);
    let upright = Screen::new(1080.0, 2400.0).touched(15.7);
    for (screen, finger) in [(phone, true), (upright, true), (Screen::new(1920.0, 1080.0), false), (Screen::new(1024.0, 768.0), false)] {
        let (w, h) = (screen.w, screen.h);
        let mut d = Desk::new("paper", "en", screen, sample::full());
        d.show("report");
        d.say("report-circle", What::Press);
        d.wait(0.4);
        let r = d.ui.sheets()[0];
        assert!(r.w > w * 0.8 || r.h > h * 0.66, "{w}x{h}: {r:?}");
        assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h, "{w}x{h}: {r:?}");
        let count = |d: &Desk| d.client.done.iter().rev().find_map(|o| if let Out::Circle(r) = o { Some(r.len()) } else { None }).unwrap_or(0);
        if finger {
            d.tap_at((r.x + r.w * 0.2, r.center().1), 0.0);
            d.wait(0.4);
            assert_eq!(count(&d), 1, "{w}x{h}: a tap");
            for (n, (x, y)) in [(0.3, 0.3), (0.5, 0.3), (0.5, 0.6), (0.3, 0.6), (0.3, 0.32)].into_iter().enumerate() {
                let phase = if n == 0 { TouchPhase::Down } else { TouchPhase::Move };
                d.input.devices.window(TOUCH, EventKind::Touch { finger: 1, phase, x: r.x + r.w * x, y: r.y + r.h * y });
                d.frame();
            }
            d.input.devices.window(TOUCH, EventKind::Touch { finger: 1, phase: TouchPhase::Up, x: r.x + r.w * 0.3, y: r.y + r.h * 0.32 });
            d.wait(0.4);
        } else {
            d.click_at((r.x + r.w * 0.2, r.center().1), 0.0);
            assert_eq!(count(&d), 1, "{w}x{h}: a click");
            drag(&mut d, (0.3, 0.3), (0.6, 0.6));
        }
        assert_eq!(count(&d), 2, "{w}x{h}");
        d.click("report-uncircle");
        d.wait(0.3);
        assert_eq!(count(&d), 1, "{w}x{h}: one less");
    }
}

/// Whoever plays goes on as soon as it is on its way.
#[test]
fn a_report_from_a_match_leads_back_to_it() {
    for over in [None, Some(GameId::S4)] {
        let mut d = desk(sample::full());
        d.menu.world.over = over;
        d.show("options");
        d.show("report");
        d.menu.report_leaves(&mut d.ui);
        assert_eq!(d.menu.page() == "report", over.is_none());
    }
}

/// What became of it stands there; only what was not taken is still there to be changed.
#[test]
fn a_report_says_what_became_of_it() {
    let states = [
        (Reporting::Sent { number: "4711".into(), later: false }, "Report 4711 has arrived", false),
        (Reporting::Sent { number: "4711".into(), later: true }, "large parts follow", false),
        (Reporting::Kept, "no connection now", false),
        (Reporting::Refused("too many today".into()), "too many today", true),
        (Reporting::Written("reports/a.zip".into()), "reports/a.zip", false),
    ];
    for (state, words, again) in states {
        let mut d = desk(sample::full());
        d.show("report");
        d.say("report-text", What::Text("It stopped".into()));
        d.menu.world.report.state = state;
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        assert!(d.reads(words), "{:?}", d.texts());
        d.click(if again { "report-again" } else { "report-done" });
        d.wait(0.3);
        assert_eq!(d.menu.page() == "report", again);
        d.show("report");
        d.wait(0.3);
        d.say("report-send", What::Press);
        assert_eq!(reports(&d).pop().map(|r| r.1), again.then(|| "It stopped".to_owned()));
    }
    // what waits can be thrown away
    let mut d = desk(sample::full());
    d.show("options");
    d.say("my-reports", What::Press);
    d.wait(0.3);
    let id = d.menu.world.report.mine[0].waits.clone().unwrap().0;
    d.click("report-drop");
    d.wait(0.3);
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::DropReport(id.clone())), 1);
}

/// Whoever has the file gets to it, and to the place where it is wanted.
#[test]
fn a_written_report_can_be_passed_on() {
    let file = "/home/anna/.local/share/wusel-engine/reports/a.zip";
    for phone in [false, true] {
        let mut world = sample::full();
        world.can.phone = phone;
        let mut d = desk(world);
        d.show("report");
        d.menu.world.report.state = Reporting::Written(file.into());
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        d.say("report-issues", What::Press);
        assert_eq!(d.asked(|o| matches!(o, Out::Web(page) if page.ends_with("/issues"))), 1);
        for name in ["report-folder", "report-path"] {
            assert_eq!(d.at(name).is_none(), phone, "{name}");
        }
        if !phone {
            d.say("report-folder", What::Press);
            d.say("report-path", What::Press);
            assert_eq!(d.asked(|o| *o == Out::ShowFolder(file.into())), 1);
            assert_eq!(d.asked(|o| *o == Out::Copy(file.into())), 1);
        }
        assert_eq!(d.menu.page(), "report");
    }
}

/// A bar says how far it is; where nobody knows that there is none.
#[test]
fn a_bar_only_where_something_fills_it() {
    let mut d = desk(sample::full());
    d.menu.world.loading.part = None;
    d.menu.open(&mut d.ui, "loading");
    d.wait(0.3);
    assert_eq!(d.at("bar"), None);
    d.menu.world.loading.part = Some(0.4);
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.at("bar").is_some());
}

/// Above the games stands the town with our name, but not where everything is as it was.
#[test]
fn the_choice_of_a_game_has_the_town() {
    for (preset, town) in [(0, false), (2, true)] {
        let mut world = sample::full();
        world.preset = preset;
        let mut d = desk(world);
        d.show("games");
        d.wait(0.5);
        assert_eq!(wusel_menu::choice::has_town(&d.menu.shown()), town);
        assert_eq!(d.reads("Choose a game"), !town, "{:?}", d.texts());
        assert_eq!(wusel_ui::skin::Skin::backdrop(&*desk::skin("paper"), &d.menu.shown()), wusel_ui::skin::Backdrop::Picture("choice.dark".into()));
    }
}

/// Where one chooses the game each that is here has its own name from the player's files, or a sign of
/// ours if there is none. One that is not here says where it is sold, and leads to its files.
#[test]
fn every_game_has_its_name_or_can_be_bought() {
    let mut d = desk(sample::full());
    d.show("games");
    let look = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Items(all)) = page.part("main") else { panic!() };
        all.items.iter().map(|i| (i.sign == Some(Sign::Lock), i.pic)).collect::<Vec<_>>()
    };
    assert_eq!(look(&d).iter().map(|i| i.0).collect::<Vec<_>>(), [true, false, false, false]);
    assert!(look(&d).iter().all(|(lacks, pic)| *lacks == pic.is_none()));
    let two = look(&d)[1].1.unwrap();
    assert_eq!(d.menu.picture(two), Some(Picture::Game("s2".into())));
    d.menu.no_picture(&mut d.ui, two);
    assert_eq!(d.menu.picture(look(&d)[1].1.unwrap()), Some(Picture::Sign("s2".into(), true)));
    // one shop: its page at once
    let went = |d: &Desk, to: &str| d.asked(|o| matches!(o, Out::Web(page) if page.contains(to)));
    let shop = |d: &Desk, badge: &str, name: &str| {
        let page = d.menu.shown();
        let Some(Body::Items(all)) = page.part("shops") else { panic!("no shops") };
        let i = all.items.iter().find(|i| &*i.badge == badge && i.name.contains(name)).unwrap_or_else(|| panic!("{badge}: {name}"));
        d.menu.name_of(i.id).to_string()
    };
    d.wait(0.5);
    assert!(d.reads("not found") && d.reads("Buy at"), "{:?}", d.texts());
    let of = shop(&d, "I", "Ubisoft");
    d.click(&of);
    assert_eq!((went(&d, "ubisoft.com"), d.menu.page()), (1, "games"));
    // whoever has it already says where it is
    d.click("where:s1");
    assert_eq!((d.asked(|o| *o == Out::ChooseFolder("s1".into())), d.menu.page()), (1, "games"));
    // two shops: a button for each
    d.menu.world.games.iter_mut().filter(|g| g.tag == "s3").for_each(|g| g.folder = None);
    d.menu.refresh(&mut d.ui);
    d.wait(0.5);
    for (name, to) in [("GOG", "gog.com"), ("Ubisoft", "ubisoft.com")] {
        let (of, before) = (shop(&d, "III", name), went(&d, to));
        d.click(&of);
        assert_eq!(went(&d, to), before + 1, "{name}");
    }
    // (looks that arrange the page by themselves may press the tile)
    d.say("look:s3", What::Press);
    assert_eq!(d.menu.page(), "files");
}

/// The game that somebody played last has a frame, and says so; at the first start there is none.
#[test]
fn the_game_that_was_played_last() {
    let main = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Items(all)) = page.part("main") else { panic!("no games") };
        (all.chosen, all.items.iter().position(|i| &*i.note == "played last"))
    };
    let mut d = desk(sample::original(GameId::S3));
    d.show("games");
    assert_eq!(main(&d), (Some(2), Some(2)));
    let mut d = desk(World { first: true, ..sample::original(GameId::S3) });
    d.show("games");
    assert_eq!(main(&d), (None, None));
}

/// The bar below the games: the settings, the way out, and what is new.
#[test]
fn below_the_games() {
    let mut d = desk(sample::full());
    d.menu.world.version = "0.5.1".into();
    d.menu.world.can.quit = true;
    d.show("games");
    d.wait(0.5);
    d.click("quit");
    d.wait(0.5);
    assert!(d.ui.is_open("message") && d.asked(|o| *o == Out::Quit) == 0);
    d.click("answer:0");
    d.wait(0.5);
    d.click("options");
    assert_eq!(d.menu.page(), "options");
    d.show("games");
    d.wait(0.5);
    d.click("which-version");
    assert_eq!(d.menu.page(), "news");
}

/// Savegames in the account are a switch of its page and nothing else: it shows what is kept, tells
/// the client at once, and deleting asks first. Otherwise somebody would find no way to say no.
#[test]
fn savegames_in_the_account() {
    let mut d = desk(sample::full());
    d.menu.world.online.account = Some(Account { names: vec!["Anna".into(), "Ben".into()], at: 0, keeps: Some(Keeps::default()), nameless: None });
    d.show("online");
    d.click("account");
    d.wait(0.5);
    assert_eq!(d.menu.page(), "account");
    assert!(d.client.done.contains(&Out::LookAccount), "the page shows what is true now");
    let on = |d: &Desk| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { return None };
        all.iter().find_map(|e| if let Value::Switch(on) = e.value { Some(on) } else { None })
    };
    assert_eq!(on(&d), Some(false));
    assert!(d.reads("The newest savegame, every later one"), "what is sent stands there: {:?}", d.ui.texts());
    d.say("keep-saves", What::Switch(true));
    d.say("zip-saves", What::Press);
    d.say("account-who", What::Choose(1));
    for out in [Out::KeepSaves(true), Out::ZipSaves, Out::Account(1)] {
        assert!(d.client.done.contains(&out), "{out:?}: {:?}", d.client.done);
    }
    // the harmless answer comes first
    for (answer, deleted) in [("answer:0", false), ("answer:1", true)] {
        d.say("forget-saves", What::Press);
        d.wait(0.5);
        assert!(d.ui.is_open("message") && !d.client.done.contains(&Out::ForgetSaves));
        d.click(answer);
        d.wait(0.5);
        assert_eq!(d.client.done.contains(&Out::ForgetSaves), deleted);
    }
    // no room for everything: it says so
    d.menu.world.online.account = Some(Account { names: vec!["Anna".into()], at: 0, keeps: Some(Keeps { on: true, full: true }), nameless: None });
    d.menu.refresh(&mut d.ui);
    d.wait(0.5);
    assert!(on(&d) == Some(true) && d.reads("Not every savegame had room"), "{:?}", d.ui.texts());
    // an account that cannot have them has no switch, but savegames can still be packed
    d.menu.world.online.account = Some(Account { names: vec!["Anna".into()], at: 0, keeps: None, nameless: None });
    d.menu.refresh(&mut d.ui);
    assert_eq!(on(&d), None);
    d.client.done.clear();
    d.say("zip-saves", What::Press);
    assert_eq!(d.client.done, [Out::ZipSaves]);
}

/// An account without a name takes nothing: the switch would be on, and no savegame would ever get
/// there. The page says so and asks for the name just as the page of the matches does.
#[test]
fn an_account_without_a_name() {
    let mut d = desk(sample::full());
    let nameless = Some(Nameless { about: "Run by play.example.".into(), name: "Settler1234".into() });
    let account = Account { names: vec!["Player".into()], at: 0, keeps: Some(Keeps::default()), nameless };
    d.menu.world.online.account = Some(account.clone());
    d.show("account");
    let has = |d: &mut Desk, name: &str| d.at(name).is_some();
    assert!(d.reads("Choose a name first") && !has(&mut d, "keep-saves") && !has(&mut d, "forget-saves") && has(&mut d, "zip-saves"), "{:?}", d.ui.texts());
    d.click("name-first");
    d.wait(0.5);
    assert!(d.ui.is_open("message") && d.reads("play.example") && d.reads("Your name there"));
    d.click("answer:0");
    assert!(!d.client.done.iter().any(|o| matches!(o, Out::GoOnline(_))));
    d.click("name-first");
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "message".into(), id: "text".into(), index: 0, what: What::Text("Kim".into()) });
    d.click("answer:2");
    assert!(d.client.done.contains(&Out::GoOnline("Kim".into())), "{:?}", d.client.done);
    // (whoever has it on from before can still switch it off)
    d.menu.world.online.account = Some(Account { keeps: Some(Keeps { on: true, full: false }), ..account.clone() });
    d.menu.refresh(&mut d.ui);
    d.wait(0.5);
    assert!(has(&mut d, "name-first") && has(&mut d, "keep-saves"));
    d.menu.world.online.account = Some(Account { nameless: None, ..account });
    d.menu.refresh(&mut d.ui);
    d.wait(0.5);
    assert!(!has(&mut d, "name-first") && has(&mut d, "keep-saves"));
}

/// Another device gets the account with a code: it is shown in two groups and stays while it is
/// good, and it is as easy to find where one is typed.
#[test]
fn a_code_for_another_device() {
    let mut d = desk(sample::full());
    let typed = |d: &mut Desk, text: &str| {
        let e = wusel_ui::ui::Event { seat: 0, page: "message".into(), id: "text".into(), index: 0, what: What::Text(text.into()) };
        d.menu.event(&mut d.ui, &e);
    };
    d.show("account");
    assert!(!d.client.done.contains(&Out::ShowCode), "nothing is asked for before the press");
    d.click("show-code");
    d.wait(0.5);
    assert!(d.reads("K7MW P2XQ") && d.reads("10:00") && d.reads("Enter code"), "{:?}", d.ui.texts());
    assert!(d.menu.code_left(&mut d.ui, 61));
    d.wait(0.5);
    assert!(d.reads("1:01") && !d.reads("10:00"));
    d.click("answer:1");
    d.wait(0.5);
    assert_eq!(d.client.clipboard, "K7MW P2XQ");
    assert!(d.reads("K7MW P2XQ"), "it stays there");
    // over: a new one with the same button
    assert!(!d.menu.code_left(&mut d.ui, 0));
    d.wait(0.5);
    assert!(d.reads("This code is over") && !d.reads("K7MW P2XQ"), "{:?}", d.ui.texts());
    d.click("answer:1");
    d.wait(0.5);
    assert_eq!(d.client.done.iter().filter(|o| **o == Out::ShowCode).count(), 2);
    assert!(d.reads("K7MW P2XQ"));
    d.click("answer:0");
    d.wait(0.5);
    assert!(!d.menu.code_left(&mut d.ui, 60), "nobody looks at it any more");

    // the other device: on the same page, or at the first question
    d.click("enter-code");
    d.wait(0.5);
    assert!(d.reads("Show code"));
    d.click("answer:1");
    assert!(!d.client.done.iter().any(|o| matches!(o, Out::LinkAccount(_))), "nothing was typed");
    d.click("enter-code");
    typed(&mut d, "k7mw p2xq");
    d.click("answer:1");
    assert!(d.client.done.contains(&Out::LinkAccount("k7mw p2xq".into())), "{:?}", d.client.done);
}

/// Somebody who has an account elsewhere says so where they are asked for the first time.
#[test]
fn a_code_at_the_first_question() {
    let mut d = desk(sample::full());
    let nameless = Some(Nameless { about: "Run by play.example.".into(), name: String::new() });
    d.menu.world.online.account = Some(Account { names: vec!["Player".into()], at: 0, keeps: None, nameless });
    d.show("account");
    // (there is no account yet that another device could get)
    d.click("show-code");
    d.wait(0.5);
    assert!(d.reads("Your name there") && !d.client.done.contains(&Out::ShowCode));
    d.click("answer:1");
    d.wait(0.5);
    assert!(d.reads("Show code"), "{:?}", d.ui.texts());
    d.menu.event(&mut d.ui, &wusel_ui::ui::Event { seat: 0, page: "message".into(), id: "text".into(), index: 0, what: What::Text("K7MWP2XQ".into()) });
    d.click("answer:1");
    assert!(d.client.done.contains(&Out::LinkAccount("K7MWP2XQ".into())) && !d.client.done.iter().any(|o| matches!(o, Out::GoOnline(_))));
}
