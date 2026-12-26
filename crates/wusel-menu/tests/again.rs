// SPDX-License-Identifier: GPL-3.0-or-later

//! What was chosen last is there again after the program has been started anew, and matches with a
//! name.

use crate::desk;
use desk::Desk;
use wusel_match::{GameId, setup::Setup};
use wusel_menu::{Out, sample, world::*};
use wusel_ui::{
    page::{Body, Value},
    screen::Screen,
    ui::{Event, What},
};

const HD: Screen = Screen { w: 1920.0, h: 1080.0, safe: wusel_ui::geom::Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 };

fn desk(world: World) -> Desk {
    let mut d = Desk::new("paper", "en", HD, world);
    d.wait(0.5);
    d
}

/// A world where nobody has chosen anything yet.
fn fresh() -> World {
    World { memory: Memory::default(), plans: Vec::new(), ..sample::full() }
}

/// What the client was asked to keep, as it comes back from the disk.
fn kept(d: &Desk) -> Memory {
    let last = d.client.done.iter().rev().find_map(|o| if let Out::Remember(m) = o { Some(m.to_json()) } else { None });
    // (nothing new: what was there stays)
    Memory::read(&last.unwrap_or_else(|| d.menu.world.memory.to_json()))
}

fn plans(d: &Desk) -> Vec<Plan> {
    d.menu.world.plans.iter().map(|p| Plan { id: p.id.clone(), ..Plan::read(&p.to_json()).expect("it can be read again") }).collect()
}

/// What is on the disk when the program starts anew.
fn later(d: &Desk) -> World {
    let w = &d.menu.world;
    World { memory: kept(d), plans: plans(d), presets: w.presets.clone(), preset: w.preset, ..sample::full() }
}

fn restart(d: &Desk) -> Desk {
    let mut d = desk(later(d));
    // (chance does not say the same every day)
    d.menu = d.menu.seeded(8);
    d
}

fn setup(d: &Desk) -> Setup {
    d.menu.world.setup.clone().expect("a match is being arranged").to_keep()
}

fn change(d: &mut Desk, what: &[(&str, What)]) {
    for (name, w) in what {
        d.say(name, w.clone());
    }
}

/// A match that is not as usual in any way.
fn arranged() -> Desk {
    let mut d = desk(fresh());
    d.show("maps");
    // a map of Settlers IV with four players or more
    let path = d.menu.world.maps.iter().find(|m| m.game == GameId::S4 && m.players >= 6 && m.needs.is_none() && !m.coop).and_then(|m| m.path()).unwrap().to_path_buf();
    let row = format!("map:{}", path.display());
    d.say(&row, What::Press);
    d.say("take", What::Press);
    assert_eq!(d.menu.page(), "free");
    change(&mut d, &[("goods", What::Choose(2)), ("opt:carriers", What::Switch(false)), ("rules-preset", What::Choose(0)), ("opt:settlers", What::Slide(9000.0))]);
    d.say("who:4", What::Press);
    let closed = Event { seat: 0, page: "seat".into(), id: "closed".into(), index: 0, what: What::Press };
    d.menu.event(&mut d.ui, &closed);
    d.wait(0.2);
    d
}

fn read(d: &Desk, slot: &str) -> String {
    let page = d.menu.shown();
    match page.part(slot) {
        Some(Body::Story { title, text, .. }) => format!("{title}\n{text}"),
        Some(Body::Items(l)) => l.items.iter().map(|i| i.name.to_string()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// The notices over the page.
fn told(d: &Desk) -> String {
    d.ui.floating().iter().map(|t| t.text.to_string()).collect::<Vec<_>>().join("\n")
}

fn answer(d: &mut Desk, name: Option<&str>) {
    let mut say = |id: &str, what: What| d.menu.event(&mut d.ui, &Event { seat: 0, page: "message".into(), id: id.into(), index: 0, what });
    if let Some(n) = name {
        say("text", What::Text(n.into()));
    }
    say("answer:1", What::Press);
    d.wait(0.3);
}

#[test]
fn a_free_game_after_a_restart() {
    let d = arranged();
    let before = setup(&d);
    assert!(before.places[3].closed && before.goods == 3, "{before:?}");
    let mut d = restart(&d);
    d.show("free");
    assert_eq!(setup(&d), before);
    assert!(d.reads("As last time"), "{:?}", d.texts());
    // nobody opens a room by looking at a page
    assert_eq!(d.asked(|o| matches!(o, Out::Door(_))), 0);

    // or begin anew
    d.say("clean", What::Press);
    let clean = setup(&d);
    assert!(clean.places.iter().all(|p| !p.closed) && clean.goods != 3, "{clean:?}");
    assert!(!d.reads("As last time"));
    // and that is remembered, too
    let mut d = restart(&d);
    d.show("free");
    assert_eq!(setup(&d), clean);
}

/// Whoever has chosen the menu of one original game does not find a match of another in it.
#[test]
fn the_menu_of_one_game_remembers_only_its_own() {
    let d = arranged();
    let kept = kept(&d);
    let last = kept.now.clone();
    for (game, own) in [(GameId::S4, true), (GameId::S2, false)] {
        let w = later(&d);
        let mut d = desk(World { memory: Memory { last: last.clone(), ..kept.clone() }, presets: w.presets, preset: w.preset, ..sample::original(game) });
        d.show("free");
        assert_eq!((setup(&d).map.game, setup(&d) == setup(&arranged()), d.reads("As last time")), (game, own, own));
        d.say("plans", What::Press);
        assert_eq!(read(&d, "list").contains("As last time"), own, "{}", read(&d, "list"));
    }
}

#[test]
fn the_match_played_last_on_one_press() {
    let mut d = arranged();
    let before = setup(&d);
    d.say("begin", What::Press);
    assert_eq!(d.asked(|o| matches!(o, Out::Start(_))), 1, "{:?}", d.texts());
    d.say("plans", What::Press);
    d.say("plan:clean", What::Press);
    d.say("take", What::Press);
    assert_eq!(d.menu.page(), "free");
    d.say("goods", What::Choose(0));
    let mut d = restart(&d);
    d.show("free");
    assert_ne!(setup(&d), before);
    d.say("plans", What::Press);
    assert!(read(&d, "list").starts_with("As last time\nStart afresh"), "{}", read(&d, "list"));
    d.say("take", What::Press);
    assert_eq!((d.menu.page(), setup(&d)), ("free", before));
}

#[test]
fn its_map_is_gone() {
    let d = arranged();
    let before = setup(&d);
    let mut w = later(&d);
    let gone = w.memory.now.as_ref().unwrap().path.clone();
    w.maps.retain(|m| m.path() != gone.as_deref());
    let mut d = desk(w);
    d.show("free");
    let now = setup(&d);
    assert_ne!(now.map, before.map);
    assert!(told(&d).contains("is not here any more"), "{:?}", told(&d));
    // the rules are not about the map
    assert_eq!(now.options, before.options);
    assert!(now.players().len() > 1, "somebody to play against");
}

#[test]
fn guests_stay_in_the_room() {
    let d = arranged();
    let plan = kept(&d).now.unwrap();
    let mut w = sample::room_world();
    w.plans = vec![Plan { id: "match-00000001".into(), name: "Friday".into(), ..plan }];
    let mut d = desk(w);
    d.show("free");
    d.say("plans", What::Press);
    d.say("plan:match-00000001", What::Press);
    d.say("take", What::Press);
    let s = d.menu.world.setup.as_ref().unwrap();
    assert_eq!(s.machines.len(), 3, "{:?}", s.machines);
    assert_eq!(s.people.len(), 3);
    assert!(s.people.iter().all(|p| p.place.is_some()), "everybody has a place: {:?}", s.people);
    assert_eq!((s.goods, s.places[3].closed), (3, true));
}

#[test]
fn a_match_with_a_name() {
    let mut d = arranged();
    let before = setup(&d);
    d.say("plans", What::Press);
    d.say("save", What::Press);
    answer(&mut d, Some("Friday evening"));
    d.say("save", What::Press);
    answer(&mut d, Some("Friday evening"));
    let names = |d: &Desk| d.menu.world.plans.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&d), ["Friday evening", "Friday evening 2"]);
    assert_eq!(d.asked(|o| matches!(o, Out::SavePlan(_))), 2);

    // it is there the next time, and arranges everything as it was
    let mut d = restart(&d);
    d.show("free");
    d.say("clean", What::Press);
    d.say("plans", What::Press);
    let first = format!("plan:{}", d.menu.world.plans[0].id);
    d.say(&first, What::Press);
    d.say("star", What::Press);
    assert!(d.menu.world.plans[0].star);
    d.say("rename", What::Press);
    answer(&mut d, Some("Every Friday"));
    assert_eq!(names(&d), ["Every Friday", "Friday evening 2"]);
    d.say("search", What::Text("every".into()));
    assert_eq!(read(&d, "list"), "Every Friday");
    d.say("take", What::Press);
    assert_eq!((d.menu.page(), setup(&d)), ("free", before));
    assert!(d.menu.world.plans[0].used > 0);

    // one can go, but not by accident
    d.say("plans", What::Press);
    let second = format!("plan:{}", d.menu.world.plans[1].id);
    d.say(&second, What::Press);
    d.say("delete", What::Press);
    assert_eq!(names(&d).len(), 2);
    answer(&mut d, None);
    assert_eq!(names(&d), ["Every Friday"]);
    assert_eq!(d.asked(|o| matches!(o, Out::DeletePlan(_))), 1);
}

/// What is set in a match gets a name and belongs to its people; every people has one at most.
#[test]
fn a_start_of_their_own() {
    let now = |n: usize, people: &str| Some(MyStart { id: String::new(), name: String::new(), ..sample::start(n, "", &[people]) });
    let mut d = desk(World { starts: Vec::new(), start_now: now(1, "s4-1"), over: Some(GameId::S4), ..sample::full() });
    let on = |d: &Desk, name: &str| {
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { panic!("{:?}", d.texts()) };
        let e = all.iter().find(|e| e.id == name.into()).unwrap_or_else(|| panic!("no {name}"));
        if let Value::Switch(on) = e.value { on } else { panic!("{name} is no switch") }
    };
    // over the match it is among the first things
    d.show("options");
    assert!(d.reads("My start"), "{:?}", d.texts());
    d.say("my-starts", What::Press);
    assert!(d.menu.page() == "my-starts" && d.reads("No start of your own yet"), "{:?}", d.texts());
    d.say("keep", What::Press);
    answer(&mut d, None);
    assert_eq!(d.menu.world.starts.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Vikings"]);
    assert!(on(&d, "start-for:s4-1") && !on(&d, "start-for:s4-0") && on(&d, "start-part:tools"));

    // the next one for the same people takes its place there
    d.menu.world.start_now = now(2, "s4-1");
    d.say("keep", What::Press);
    answer(&mut d, Some("Many swords"));
    let of = |d: &Desk, n: usize| d.menu.world.starts[n].peoples.iter().cloned().collect::<Vec<_>>().join(" ");
    assert_eq!((of(&d, 0), of(&d, 1)), (String::new(), "s4-1".into()));
    assert!(on(&d, "start-for:s4-1"), "the new one is shown");
    d.say("group", What::Choose(0));
    assert!(!on(&d, "start-for:s4-1"));
    d.say("start-for:s4-0", What::Switch(true));
    d.say("start-part:tools", What::Switch(false));
    assert!(!on(&d, "start-part:tools") && d.menu.world.starts[0].without.contains("tools"));
    d.say("start-for:s4-1", What::Switch(true));
    assert_eq!((of(&d, 0), of(&d, 1)), ("s4-0 s4-1".into(), String::new()));

    // what is set now goes into the one that is shown
    d.say("again", What::Press);
    answer(&mut d, None);
    assert_eq!(d.menu.world.starts[0].habits, d.menu.world.starts[1].habits);
    // the client has all of it
    let last = d.client.done.iter().rev().find_map(|o| if let Out::SaveStart(s) = o { Some((**s).clone()) } else { None });
    assert_eq!(last.as_ref(), Some(&d.menu.world.starts[0]));

    d.say("rename", What::Press);
    answer(&mut d, Some("Mine"));
    d.say("delete", What::Press);
    assert!(d.reads("Mine"));
    answer(&mut d, None);
    assert_eq!((d.menu.world.starts.len(), d.asked(|o| matches!(o, Out::DeleteStart(_)))), (1, 1));

    // ten of them are enough
    d.menu.world.starts = (0..MOST_STARTS).map(|n| sample::start(n, &format!("Start {n}"), &[])).collect();
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    d.say("keep", What::Press);
    assert!(!d.ui.is_open("message"), "{:?}", d.texts());
    assert!(d.reads("There are ten already"), "{:?}", d.texts());

    // without the game it is nowhere
    let mut d = desk(World { games: Vec::new(), over: None, ..sample::full() });
    d.show("options");
    d.say("search", What::Text("my start".into()));
    assert!(!d.reads("My start"), "{:?}", d.texts());
}

#[test]
fn a_match_as_text() {
    let mut d = arranged();
    let before = setup(&d);
    d.say("plans", What::Press);
    d.say("save", What::Press);
    answer(&mut d, Some("Friday evening"));
    d.say("share", What::Press);
    let text = d.client.clipboard.clone();
    assert!(text.contains("WuselMatch"), "{text}");
    assert!(!text.contains("/maps/"), "{text}");

    // somebody else, who plays with another preset
    let mut o = desk(World { preset: 0, people: vec![Local { seat: 0, name: "Bruno".into(), device: Default::default() }], ..fresh() });
    o.client.clipboard = text;
    o.show("free");
    o.say("plans", What::Press);
    o.say("paste", What::Press);
    assert!(o.reads("Friday evening"), "{:?}", o.texts());
    assert!(!o.reads("Anna"), "who played there is nobody's business");
    answer(&mut o, None);
    let p = o.menu.world.plans[0].clone();
    assert!(p.received && p.path.is_none() && p.setup.as_ref().unwrap().people.iter().all(|p| p.name.is_empty()), "{p:?}");
    o.say("take", What::Press);
    let now = setup(&o);
    assert_eq!((&now.map, &now.places, &now.goods), (&before.map, &before.places, &before.goods));
    let rules = |s: &Setup| s.options.iter().cloned().collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(rules(&now), rules(&before));
    assert_eq!(o.menu.world.preset, 0, "the own preset stays");
    assert_eq!(now.people[0].name, "Bruno");
}

fn dial(d: &Desk, id: &str) -> f32 {
    let page = d.menu.shown();
    let Some(Body::Options(all)) = page.part("main") else { panic!("no settings") };
    match all.iter().find(|e| e.id == format!("dial:{id}").as_str().into()).map(|e| e.value.clone()) {
        Some(Value::Slider { v, .. }) => v,
        _ => panic!("{id} is no slider here"),
    }
}

fn seed(d: &Desk) -> String {
    d.client.done.iter().rev().find_map(|o| if let Out::Generate(r) = o { Some(r.seed.clone()) } else { None }).unwrap()
}

#[test]
fn a_random_map() {
    let mut d = desk(fresh());
    d.show("generator");
    d.say("dial:size", What::Slide(640.0));
    d.wait(0.2);
    // (whoever pulls a slider has not finished yet)
    d.say("dial:size", What::Focus);
    let first = seed(&d);
    let mut d = restart(&d);
    d.show("generator");
    assert_eq!(dial(&d, "size"), 640.0);
    assert_ne!(seed(&d), first, "another map with the same settings");

    // unless it is pinned
    d.say("locks", What::Press);
    for (id, what) in [("lock:seed", What::Switch(true)), ("", What::Back)] {
        d.menu.event(&mut d.ui, &Event { seat: 0, page: "behind".into(), id: id.into(), index: 0, what });
    }
    d.wait(0.2);
    let pinned = seed(&d);
    d.say("surprise", What::Press);
    assert_eq!(seed(&d), pinned);
    let mut d = restart(&d);
    d.show("generator");
    assert_eq!(seed(&d), pinned);

    // its settings with a name, for this page
    let size = dial(&d, "size");
    d.say("plans", What::Press);
    assert_eq!(read(&d, "list"), "");
    d.say("save", What::Press);
    answer(&mut d, Some("Large"));
    assert!(d.menu.world.plans[0].setup.is_none());
    d.menu.open(&mut d.ui, "generator");
    d.say("dial:size", What::Slide(128.0));
    d.say("plans", What::Press);
    d.say("take", What::Press);
    assert_eq!((d.menu.page(), dial(&d, "size")), ("generator", size));

    // the match on it is arranged again on the same map
    d.say("take", What::Press);
    assert_eq!(d.menu.page(), "free");
    let made = seed(&d);
    let mut d = restart(&d);
    d.show("free");
    let again = d.client.done.iter().find_map(|o| if let Out::OpenGenerated(r) = o { Some(r.seed.clone()) } else { None });
    assert_eq!(again, Some(made), "{:?}", d.client.done);
}

/// A match on a random map proposes peace at the beginning, the longer the easier the computer
/// players are. Whoever chooses another time has the last word, also after a restart.
#[test]
fn peace_on_a_random_map() {
    use wusel_match::options::peace_time;
    let with_options = |mut w: World| {
        let like = w.options.iter().find(|o| o.key == "start_secret").unwrap().clone();
        let times = (0..10).map(|n| Named::is(&n.to_string(), &format!("time {n}"))).collect();
        w.options.push(Opt { key: "peace_time".into(), kind: OptKind::Choice(times), presets: Some([0; 3]), ..like.clone() });
        w.options.push(Opt { key: "random_peace".into(), kind: OptKind::Switch, presets: Some([0, 0, 1]), rule: false, lobby: false, ..like });
        w
    };
    let peace = |d: &Desk| setup(d).options.iter().find(|o| o.0 == "peace_time").unwrap().1;
    let level = |d: &mut Desk, n: usize| {
        d.say("everybody", What::Press);
        for (id, what) in [("all-level", What::Choose(n)), ("", What::Back)] {
            d.menu.event(&mut d.ui, &Event { seat: 0, page: "everybody".into(), id: id.into(), index: 0, what });
        }
        d.wait(0.3);
        assert_eq!(setup(d).strongest(), Some(n as u8));
    };
    let random = |d: &mut Desk| {
        d.show("generator");
        d.say("take", What::Press);
        assert_eq!(d.menu.page(), "free");
    };
    let mut d = desk(World { preset: 2, ..with_options(fresh()) });
    random(&mut d);
    for (n, minutes) in [(0, 90), (2, 45), (1, 60)] {
        level(&mut d, n);
        assert_eq!(peace(&d), peace_time(minutes), "{n}");
        // (that is said on the page, not only among the rules, and it is no change of the preset)
        let note = d.menu.shown().note.to_string();
        assert!(note.contains(&format!("time {}", peace_time(minutes))), "{note}");
        assert!(!setup(&d).called.changed, "{:?}", setup(&d).called);
    }
    let again = |d: &Desk| {
        let mut d = desk(with_options(later(d)));
        d.show("free");
        d
    };
    // after a restart it is still only proposed
    let mut d = again(&d);
    assert_eq!(peace(&d), peace_time(60));
    level(&mut d, 0);
    assert_eq!(peace(&d), peace_time(90));
    // somebody chooses: no peace at all, too
    for own in [1, 0] {
        d.say("opt:peace_time", What::Choose(own));
        level(&mut d, 2);
        random(&mut d);
        assert_eq!(peace(&d), own as i32);
        d = again(&d);
        level(&mut d, 0);
        assert_eq!(peace(&d), own as i32);
    }
    // another preset begins anew, and Vanilla proposes nothing
    for (id, wanted) in [("vanilla", 0), ("recommended", peace_time(90))] {
        d.say("rules-preset", What::Press);
        assert_eq!(d.menu.page(), "preset");
        d.say(&format!("preset:{id}"), What::Press);
        assert_eq!(d.menu.page(), "free");
        assert_eq!((&*d.menu.world.presets[d.menu.world.preset].id, peace(&d)), (id, wanted));
    }
    // nor does a map that is no random one
    let path = d.menu.world.maps.iter().find(|m| m.game == GameId::S4 && m.players >= 3 && m.needs.is_none() && !m.coop).and_then(|m| m.path()).unwrap().to_path_buf();
    d.show("maps");
    d.say(&format!("map:{}", path.display()), What::Press);
    d.say("take", What::Press);
    assert_eq!((d.menu.page(), peace(&d)), ("free", 0));
}

/// A new match of Settlers IV begins with as many goods as the preset says, until somebody chooses.
#[test]
fn goods_at_the_start() {
    let with_option = |mut w: World| {
        let like = w.options.iter().find(|o| o.key == "start_secret").unwrap().clone();
        let words = ["map", "few", "medium", "many"].map(|n| Named::is(n, n)).to_vec();
        w.options.push(Opt { key: "usual_goods".into(), kind: OptKind::Choice(words), presets: Some([0, 3, 3]), games: vec![GameId::S4], rule: false, lobby: false, ..like });
        w
    };
    let on_a_map = |d: &mut Desk, game: GameId| {
        let mut maps = d.menu.world.maps.iter().filter(|m| m.game == game && m.players >= 2 && m.needs.is_none() && !m.coop);
        let path = maps.next().and_then(|m| m.path()).unwrap().to_path_buf();
        d.show("maps");
        d.say(&format!("map:{}", path.display()), What::Press);
        d.say("take", What::Press);
        assert_eq!(d.menu.page(), "free");
        setup(d).goods
    };
    let preset = |d: &mut Desk, id: &str| {
        d.say("rules-preset", What::Press);
        // (Vanilla+ is not among the few that are there at once)
        d.say("all-presets", What::Press);
        d.say(&format!("preset:{id}"), What::Press);
        assert_eq!((d.menu.page(), &*d.menu.world.presets[d.menu.world.preset].id), ("free", id));
    };
    let again = |d: &Desk| {
        let mut d = desk(with_option(later(d)));
        d.show("free");
        d
    };
    let mut d = desk(World { preset: 0, ..with_option(fresh()) });
    let of_map = on_a_map(&mut d, GameId::S4);
    assert_ne!(of_map, 3, "Vanilla: what the map says");
    let of_other = on_a_map(&mut d, GameId::S3);
    for (id, wanted) in [("vanilla-plus", 3), ("recommended", 3), ("vanilla", of_map)] {
        // (whoever has not chosen gets what the other preset says)
        on_a_map(&mut d, GameId::S4);
        preset(&mut d, id);
        assert_eq!(setup(&d).goods, wanted, "{id}");
        d = again(&d);
        assert_eq!(setup(&d).goods, wanted, "{id} after a restart");
        assert_eq!(on_a_map(&mut d, GameId::S3), of_other, "another game");
    }
    // somebody chooses: that stays, with another preset and after a restart
    preset(&mut d, "recommended");
    assert_eq!(on_a_map(&mut d, GameId::S4), 3);
    for own in [0, 1] {
        d.say("goods", What::Choose(own));
        for id in ["vanilla-plus", "vanilla", "recommended"] {
            preset(&mut d, id);
            assert_eq!(setup(&d).goods, own as u8 + 1, "{id}");
        }
        d = again(&d);
        assert_eq!(setup(&d).goods, own as u8 + 1);
    }
    // a match from before this was known: what is not the map's number was chosen
    let other = if of_map == 1 { 2 } else { 1 };
    for (goods, wanted) in [(of_map, 3), (other, other)] {
        let mut w = with_option(later(&d));
        let plan = w.memory.now.as_mut().unwrap();
        plan.goods_chosen = None;
        plan.setup.as_mut().unwrap().goods = goods;
        let mut d = desk(w);
        d.show("free");
        assert_eq!(setup(&d).goods, wanted, "{goods}");
    }
}

/// The random maps of the originals have no file and stand in no list.
#[test]
fn a_map_from_a_key() {
    let mut d = desk(fresh());
    d.show("generator");
    d.say("map-key", What::Press);
    d.say("take", What::Press);
    let key = |d: &Desk| d.client.done.iter().rev().find_map(|o| if let Out::OpenKey { key, .. } = o { Some(*key) } else { None });
    let made = key(&d).expect("it is opened");
    let mut d = restart(&d);
    d.show("free");
    assert_eq!((key(&d), setup(&d).map.name), (Some(made), made.title()));
}

#[test]
fn lists_as_they_were_left() {
    let mut d = desk(fresh());
    d.show("maps");
    d.say("game", What::Choose(2));
    let game = d.menu.shown().part("game").map(|b| if let Body::Pick(p) = b { p.at } else { 0 });
    d.say("filter:players", What::Choose(2));
    d.say("search", What::Text("valley".into()));
    let mut d = restart(&d);
    d.show("maps");
    let page = d.menu.shown();
    assert_eq!(page.part("game").map(|b| if let Body::Pick(p) = b { p.at } else { 0 }), game);
    let Some(Body::Options(filters)) = page.part("filter") else { panic!("no filters") };
    let players = filters.iter().find(|e| e.id == "filter:players".into()).unwrap();
    assert!(matches!(players.value, Value::Choice { at: 2, .. }), "players of a map");
    let Some(Body::Search { text, .. }) = page.part("search") else { panic!("no search") };
    assert!(text.is_empty(), "whoever comes back wants to see what there is");
    // a game of which there is nothing any more hides nothing
    let mut w = World { memory: kept(&d), ..sample::full() };
    w.maps.retain(|m| m.game == GameId::S4);
    let mut d = desk(w);
    d.show("maps");
    assert!(!read(&d, "list").is_empty());
}

/// Only what somebody chooses is written, and only once.
#[test]
fn looking_changes_nothing() {
    let mut d = desk(sample::full());
    for page in ["free", "maps", "presets", "saves"] {
        d.show(page);
        d.wait(1.0);
    }
    assert_eq!(d.asked(|o| matches!(o, Out::Remember(_))), 0, "{:?}", d.client.done);
}
