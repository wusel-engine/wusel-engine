// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages beside those that lead into a match: settings, campaigns, maps to download, what became of reports.

use crate::desk::Desk;
use wusel_match::GameId;
use wusel_menu::{Out, sample, world::*};
use wusel_ui::{
    page::{Body, Cell, Entry, Value},
    screen::Screen,
    ui::What,
};

const HD: Screen = Screen { w: 1920.0, h: 1080.0, safe: wusel_ui::geom::Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 };

fn desk(w: World) -> Desk {
    let mut d = Desk::new("paper", "en", HD, w);
    d.wait(0.5);
    d
}

fn entries(d: &Desk) -> Vec<Entry> {
    let page = d.menu.shown();
    if let Some(Body::Options(all)) = page.part("main") { all.to_vec() } else { Vec::new() }
}

fn names(d: &Desk) -> Vec<String> {
    entries(d).iter().map(|e| d.menu.name_of(e.id).to_string()).collect()
}

fn line(d: &Desk, name: &str) -> Entry {
    entries(d).into_iter().find(|e| *d.menu.name_of(e.id) == *name).unwrap_or_else(|| panic!("no {name}: {:?}", names(d)))
}

fn option(key: &str, games: &[GameId], kind: OptKind, presets: Option<[i32; 3]>, value: i32) -> Opt {
    let like = sample::full().options.iter().find(|o| !o.rule).cloned().unwrap();
    Opt { key: key.into(), games: games.to_vec(), kind, presets, value, rule: false, lobby: false, off: None, lacks: None, peoples: Vec::new(), row: Vec::new(), ..like }
}

fn words(all: &[&str]) -> OptKind {
    OptKind::Choice(all.iter().map(|n| Named::is(n, n)).collect())
}

/// The options that the line about the pictures of Settlers IV and the control for sounds are made of.
fn settings() -> World {
    let mut w = sample::full();
    let s4 = [GameId::S4];
    w.options.extend([
        option("hd_graphics", &[], words(&["off", "small", "full"]), None, 0),
        option("hd_ground", &s4, OptKind::Switch, None, 0),
        option("sharpen", &s4, words(&["off", "light", "strong", "hd", "hd-strong"]), Some([0, 4, 4]), 0),
        option("soft_pictures", &s4, OptKind::Switch, Some([0, 1, 1]), 0),
        option("overview", &s4, words(&["classic", "modern", "folded"]), Some([0, 1, 1]), 0),
        option("zoom_to_pointer", &[], OptKind::Switch, Some([0, 0, 0]), 0),
        option("fx_volume", &[], OptKind::Amount { from: 0, to: 100, step: 5, unit: "%".into() }, None, 65),
    ]);
    let of = |name: &str, keys: &[&str]| OptTab { name: name.into(), first: vec![(String::new(), keys.iter().map(|k| k.to_string()).collect())], more: Vec::new() };
    w.groups = vec![of("general", &["language"]), of("sound", &["fx_volume"]), of("steering", &["zoom_to_pointer"]), of("s4", &["overview", "hd_graphics"])];
    w
}

fn open(w: World, group: usize) -> Desk {
    let mut d = desk(w);
    d.show("options");
    d.say("category", What::Choose(group));
    d
}

fn at(e: &Entry) -> usize {
    if let Value::Choice { at, .. } = &e.value { *at } else { panic!("no choice") }
}

/// A sound is turned off beside its control, and is as loud as before when it is turned on again.
#[test]
fn a_sound_is_turned_off_and_on() {
    let mut d = open(settings(), 1);
    let now = |d: &Desk| d.menu.world.options.iter().find(|o| o.key == "fx_volume").unwrap().value;
    assert!(line(&d, "opt:fx_volume").mute.is_some());
    d.say("mute:fx_volume", What::Press);
    assert_eq!(now(&d), 0);
    d.say("mute:fx_volume", What::Press);
    assert_eq!(now(&d), 65);
    d.say("opt:fx_volume", What::Slide(72.0));
    assert_eq!(now(&d), 72, "any number can be typed");
    // (it was off when the program began)
    let mut w = settings();
    w.options.iter_mut().filter(|o| o.key == "fx_volume").for_each(|o| o.value = 0);
    let mut d = open(w, 1);
    d.say("mute:fx_volume", What::Press);
    assert!(now(&d) > 0);
}

/// One line has the pictures of Settlers IV. What it sets has no line beside it, and the search leads to it.
#[test]
fn the_pictures_of_settlers_iv_in_one_line() {
    let mut d = open(settings(), 3);
    assert_eq!((names(&d)[..2].to_vec(), at(&line(&d, "graphic-steps"))), (vec!["opt:overview".to_string(), "graphic-steps".into()], 0));
    let all = |d: &Desk| {
        let w = &d.menu.world;
        ["hd_graphics", "hd_ground", "sharpen", "soft_pictures"].map(|k| w.options.iter().find(|o| o.key == k).map(|o| if o.presets.is_some() { w.presets[w.preset].value(o) } else { o.value }).unwrap())
    };
    for (step, values) in [(2, [2, 1, 4, 1]), (1, [2, 1, 3, 1]), (0, [0, 0, 0, 0])] {
        d.say("graphic-steps", What::Choose(step));
        assert_eq!((all(&d), at(&line(&d, "graphic-steps"))), (values, step));
    }
    // (an older version may have left the old pictures sharper: to choose the first step again ends that)
    let sharpen = d.menu.world.options.iter().find(|o| o.key == "sharpen").cloned().unwrap();
    let w = &mut d.menu.world;
    w.presets[w.preset].set(&sharpen, 2);
    d.menu.refresh(&mut d.ui);
    assert_eq!((all(&d), at(&line(&d, "graphic-steps"))), ([0, 0, 2, 0], 0));
    d.say("graphic-steps", What::Choose(0));
    assert_eq!(all(&d), [0, 0, 0, 0]);
    d.say("search", What::Text("opt-sharpen".into()));
    assert_eq!(names(&d), ["head:count", "graphic-steps"]);
}

/// Without the pictures in HD the line says how large they are and asks, and the program loads them.
#[test]
fn pictures_in_hd_are_offered_where_they_are_chosen() {
    let with = |finer: Fetch| Getting { done: vec!["s4".into()], finer: Some(finer), finer_bytes: 2_159_913_124, ..Getting::default() };
    let fetched = |d: &Desk| [true, false].map(|on| d.asked(|o| *o == Out::Fetch { finer: true, on }));
    let browsed = |d: &Desk| d.asked(|o| matches!(o, Out::Browser(_)));
    let asked = || {
        let mut w = settings();
        let fine = w.sources.iter().find(|s| s.browser.is_some()).unwrap().id.clone();
        w.sources.iter_mut().for_each(|s| (s.waits, s.busy) = (None, None));
        w.options.iter_mut().filter(|o| o.key == "hd_graphics").for_each(|o| (o.lacks, o.value) = (Some(fine.clone()), 2));
        w.getting = with(Fetch::Away);
        let mut d = open(w, 3);
        let l = line(&d, "graphic-steps");
        assert!(at(&l) == 0 && l.note.contains("2.2"), "{}", l.note);
        d.say("graphic-steps", What::Choose(2));
        d.wait(0.3);
        assert!(d.ui.is_open("message") && d.reads("2.2 GB") && fetched(&d) == [0, 0]);
        d
    };
    // (not now: the old pictures stay)
    let mut d = asked();
    d.click("answer:0");
    d.wait(0.3);
    assert_eq!((fetched(&d), browsed(&d), at(&line(&d, "graphic-steps"))), ([0, 0], 0, 0));
    // yes: the line says how far it is, and keeps the step
    let mut d = asked();
    d.click("answer:2");
    d.wait(0.3);
    assert_eq!((fetched(&d), browsed(&d)), ([1, 0], 0));
    d.menu.getting(&mut d.ui, with(Fetch::Coming(0.4)));
    let l = line(&d, "graphic-steps");
    assert!(at(&l) == 2 && l.note.contains("40"), "{}", l.note);
    // another step meanwhile asks nothing, and the first one does without them after all
    d.say("graphic-steps", What::Choose(1));
    assert_eq!((fetched(&d), at(&line(&d, "graphic-steps")), d.ui.is_open("message")), ([1, 0], 1, false));
    d.say("graphic-steps", What::Choose(0));
    assert_eq!((fetched(&d), at(&line(&d, "graphic-steps"))), ([1, 1], 0));
    // they do not come: it is said here, too
    let mut d = asked();
    d.click("answer:2");
    d.wait(0.3);
    d.menu.getting(&mut d.ui, with(Fetch::Coming(0.3)));
    d.menu.getting(&mut d.ui, with(Fetch::Failed("no net".into())));
    d.wait(0.4);
    assert!(d.ui.is_open("message") && d.reads("no net") && at(&line(&d, "graphic-steps")) == 0);
    d.click("answer:1");
    assert_eq!((fetched(&d), browsed(&d)), ([2, 0], 0));
}

/// What the wheel does is asked for Settlers IV, and the interface of a match is a list that begins with ours.
#[test]
fn the_wheel_and_the_interface_of_a_match() {
    for (only, there) in [(None, true), (Some(GameId::S4), true), (Some(GameId::S2), false)] {
        let mut w = settings();
        w.only = only;
        let mut d = desk(w);
        d.show("options");
        d.say("category", What::Choose(2));
        assert_eq!(names(&d).contains(&"opt:zoom_to_pointer".to_string()), there, "{only:?}");
    }
    let d = open(settings(), 3);
    let Value::Choice { names, .. } = line(&d, "opt:overview").value else { panic!("no list") };
    assert!(&*names[0] == "modern" && names.last().unwrap().starts_with("classic"), "{names:?}");
}

/// The menu of Settlers IV with a collection that may be loaded, one campaign that may be, too, and a page for the rest.
fn places_with_maps() -> World {
    let mut w = sample::original(GameId::S4);
    let source = |id: &str, group, press: bool| Source {
        id: id.into(),
        group,
        games: vec!["s4".into()],
        name: format!("Place {id}"),
        about: "Maps to play on.".into(),
        people: vec!["A. Player".into()],
        licence: press.then(|| "CC0".into()),
        page: Some(format!("https://{id}.example/maps/")),
        press,
        on: true,
        ..Source::default()
    };
    w.sources = vec![source("many", Group::Maps, true), source("saga", Group::Campaigns, true), source("old", Group::Maps, false)];
    let offer = |id: &str, from: &str, kind, title: &str, by: &str, players| Offer {
        id: id.into(),
        kind,
        title: title.into(),
        authors: vec![by.into()],
        tag: "s4".into(),
        players,
        bytes: 1 << 20,
        press: true,
        from: Some(from.into()),
        ..Offer::default()
    };
    w.library = vec![
        offer("many/bay", "many", OfferKind::Map, "Bay", "Zora", 2),
        offer("many/hill", "many", OfferKind::Map, "Hill", "Alma", 4),
        offer("many/wood", "many", OfferKind::Map, "Wood", "Bert", 2),
        offer("saga/one", "saga", OfferKind::Campaign, "Saga", "Carla", 0),
    ];
    w
}

fn rows(d: &Desk) -> Vec<String> {
    let page = d.menu.shown();
    if let Some(Body::Items(all)) = page.part("list") { all.items.iter().map(|i| i.name.to_string()).collect() } else { Vec::new() }
}

fn buttons(d: &Desk) -> Vec<String> {
    let page = d.menu.shown();
    if let Some(Body::Items(all)) = page.part("act") { all.items.iter().map(|i| d.menu.name_of(i.id).to_string()).collect() } else { Vec::new() }
}

/// "Download maps" lists the places; only what may be loaded is, and never without a question.
#[test]
fn where_maps_are_from() {
    let mut d = desk(places_with_maps());
    d.show("maps");
    d.say("sources", What::Press);
    d.wait(0.3);
    assert_eq!((d.menu.page(), rows(&d)), ("map-sources", vec!["Place many".into(), "Place saga".into(), "Place old".into()]));
    // a collection: one by one, or all of it after a question
    assert_eq!(buttons(&d), ["list", "load"]);
    let loads = |d: &Desk| d.asked(|o| matches!(o, Out::Download(_)));
    d.say("load", What::Press);
    d.wait(0.3);
    assert!(loads(&d) == 0 && d.reads("https://many.example/maps/") && d.reads("3.0 MB"), "{:?}", d.texts());
    d.click("answer:0");
    assert_eq!(loads(&d), 0);
    d.say("load", What::Press);
    d.wait(0.3);
    d.click("answer:1");
    assert_eq!(loads(&d), 3);
    // one thing alone has one button
    d.choose("source:saga");
    assert_eq!(buttons(&d), ["load"]);
    // what we may not load is on its page, and after that in the downloads
    d.choose("source:old");
    assert_eq!(buttons(&d)[0], "page");
    d.say("page", What::Press);
    assert_eq!(d.asked(|o| *o == Out::Web("https://old.example/maps/".into())), 1);
    assert_ne!(buttons(&d)[0], "page");
    assert_eq!(d.menu.hand_for().as_deref(), Some("old"));
    // a part of them
    d.say("source-what", What::Choose(2));
    assert_eq!(rows(&d), ["Place saga"]);
    d.say("source-what", What::Choose(0));
    d.say("search", What::Text("nobody has this".into()));
    assert!(rows(&d).is_empty());
}

/// Single maps are loaded with one press, and can be removed again.
#[test]
fn single_maps_of_a_place() {
    let mut d = desk(places_with_maps());
    d.show("map-sources");
    d.say("list", What::Press);
    d.wait(0.3);
    assert_eq!((d.menu.page(), rows(&d)), ("library", vec!["Bay".into(), "Hill".into(), "Wood".into()]));
    d.say("library-players", What::Choose(2));
    assert_eq!(rows(&d), ["Bay", "Wood"]);
    d.say("library-players", What::Choose(0));
    d.say("sort:by", What::Press);
    assert_eq!(rows(&d), ["Hill", "Wood", "Bay"]);
    d.say("search", What::Text("zora".into()));
    assert_eq!(rows(&d), ["Bay"]);
    d.say("download", What::Press);
    assert_eq!(d.asked(|o| *o == Out::Download("many/bay".into())), 1);
    d.menu.world.library[0].state = OfferState::Here { map: Some("/maps/bay.map".into()), newer: false, own: false };
    d.menu.refresh(&mut d.ui);
    assert_eq!(buttons(&d)[..2], ["play", "remove"]);
    d.say("remove", What::Press);
    d.wait(0.3);
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Remove("many/bay".into())), 1);
}

/// All of a pack is loaded only after a question: what the list shows of it, and no more.
#[test]
fn a_pack_of_a_place() {
    let mut w = places_with_maps();
    for (n, pack) in ["Spring", "Spring", "Winter"].into_iter().enumerate() {
        w.library[n].group = pack.into();
    }
    let mut d = desk(w);
    d.show("map-sources");
    d.say("list", What::Press);
    d.wait(0.3);
    d.say("library-group", What::Choose(1));
    assert_eq!(rows(&d), ["Bay", "Hill"]);
    let loads = |d: &Desk| d.asked(|o| matches!(o, Out::Download(_)));
    d.say("download-all", What::Press);
    d.wait(0.3);
    assert!(loads(&d) == 0 && d.reads("2.0 MB"), "{:?}", d.texts());
    d.click("answer:1");
    assert_eq!(loads(&d), 2);
}

/// Why something could not be loaded stands at its source.
#[test]
fn a_place_says_what_went_wrong() {
    let mut w = places_with_maps();
    w.library[1].state = OfferState::Failed("There is no room.".into());
    let mut d = desk(w);
    d.show("map-sources");
    let page = d.menu.shown();
    let Some(Body::Story { text, .. }) = page.part("story") else { panic!("no story") };
    assert!(text.contains("There is no room."), "{text}");
}

/// What somebody has reported is listed with what became of it, and what waits can be taken back.
#[test]
fn what_became_of_my_reports() {
    let mut d = desk(sample::full());
    d.show("my-reports");
    assert_eq!(rows(&d), ["A carrier stands still", "The fisher walks over the water", "The music is silent after loading", "A button that shows all warehouses"]);
    assert_eq!(buttons(&d), ["report", "report-drop"]);
    d.say("mine:4711", What::Press);
    d.wait(0.3);
    assert!(d.reads("Number 4711") && d.reads("Being worked on"), "{:?}", d.texts());
    assert_eq!(buttons(&d), ["report"]);
    d.say("mine:4630", What::Press);
    d.wait(0.3);
    assert!(d.reads("Done since version 0.5.2140"), "{:?}", d.texts());
    d.say("report", What::Press);
    assert_eq!(d.asked(|o| *o == Out::AskReport), 1);
    // from the page where one is written there is a way to it
    d.show("report");
    d.say("my-reports", What::Press);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "my-reports");
    // and without any it says what belongs here
    d.menu.world.report.mine.clear();
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(rows(&d).is_empty() && d.reads("No reports yet"));
    d.show("options");
    assert!(!names(&d).contains(&"my-reports".to_owned()));
}

fn ours(game: GameId) -> Desk {
    desk(sample::original(game))
}

fn tabs(d: &Desk) -> Vec<String> {
    let page = d.menu.shown();
    if let Some(Body::Pick(k)) = page.part("tabs") { k.names.iter().map(|n| n.to_string()).collect() } else { Vec::new() }
}

/// In our own menus the first press on a mission shows it, the second leads to it; what is seldom needed is behind "More …".
#[test]
fn missions_in_our_menus() {
    let mut d = ours(GameId::S4);
    d.menu.open_campaign(&mut d.ui, "s4:dark");
    d.wait(0.3);
    assert!(tabs(&d).len() > 1, "the campaigns beside it: {:?}", tabs(&d));
    d.say("behind:campaign-rest", What::Press);
    d.wait(0.3);
    assert!(d.ui.is_open("behind") && d.at("open-all").is_some() && d.at("keep-progress").is_some());
    d.click("open-all");
    d.wait(0.3);
    d.click("answer:1");
    assert_eq!(d.asked(|o| matches!(o, Out::OpenAnyway { campaign, .. } if campaign == "s4:dark")), 1);
    d.say("mission:2", What::Press);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "campaign");
    d.say("mission:2", What::Press);
    d.wait(0.3);
    assert_eq!(d.menu.page(), "briefing");
}

/// The profile, the friends and the account are tabs of one page.
#[test]
fn a_profile_with_tabs() {
    let mut d = ours(GameId::S4);
    d.menu.world.online.service = Service::On;
    d.show("profile");
    let all = tabs(&d);
    assert_eq!(all.len(), 3, "{all:?}");
    d.say("profile-tab", What::Choose(1));
    assert_eq!((d.menu.page(), tabs(&d)), ("profile", all.clone()));
    let friend = d.menu.world.online.friends[0].id.clone();
    d.say(&format!("friend:{friend}"), What::Press);
    assert_eq!(d.menu.page(), "profile");
    d.say("profile-tab", What::Choose(2));
    assert_eq!((d.menu.page(), d.asked(|o| *o == Out::LookAccount)), ("profile", 1));
}

/// Without the internet the page says so, and what can be played all the same.
#[test]
fn no_connection() {
    let mut d = ours(GameId::S4);
    d.show("online");
    d.say("net", What::Choose(0));
    let net = &mut d.menu.world.online;
    (net.service, net.state) = (Service::On, Net::Failed("away".into()));
    net.rooms.clear();
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("No connection to the internet"), "{:?}", d.texts());
    let before = d.asked(|o| *o == Out::Look(true));
    d.click("look-again");
    assert_eq!(d.asked(|o| *o == Out::Look(true)), before + 1);
}

/// "Load" is the same page in our menus of all games: the maps and what was saved of them in one list, and recordings beside it.
#[test]
fn loading_in_our_menus() {
    for game in [GameId::S3, GameId::S4] {
        let mut d = ours(game);
        d.show("saves");
        d.wait(0.3);
        let page = d.menu.shown();
        assert!(page.part("tabs").is_none() && page.part("folders").is_none(), "{game:?}");
        assert!(page.part("list").is_some() && page.item("replays".into()).is_some(), "{game:?}");
        let own = d.menu.world.saves.iter().find(|s| s.games.contains(&game) && s.build.is_none() && !s.elsewhere);
        let (map, row) = own.map(|s| (format!("folder:{}", s.map), format!("save:{}", s.id))).expect("a savegame");
        // (they are shown map by map)
        d.say(&map, What::Press);
        d.wait(0.3);
        d.say(&row, What::Press);
        seldom_needed(&mut d, "save-rest");
        d.show("replays");
        d.wait(0.3);
        assert_eq!(d.menu.page(), "replays");
        assert!(d.menu.shown().part("tabs").is_none(), "{game:?}");
        seldom_needed(&mut d, "replay-rest");
    }
}

/// In the menu of one game, matches of the others are not there: nobody has to take back a filter that nobody has set.
#[test]
fn nothing_saved_of_this_game() {
    let mut w = sample::original(GameId::S4);
    w.options.iter_mut().filter(|o| o.key == "guests").for_each(|o| o.value = 0);
    w.saves.retain(|s| !s.games.is_empty() && !s.games.contains(&GameId::S4));
    w.replays.retain(|r| !r.games.is_empty() && !r.games.contains(&GameId::S4));
    assert!(!w.saves.is_empty());
    let mut d = desk(w);
    for (page, says) in [("saves", "No savegames yet"), ("replays", "No replays yet")] {
        d.show(page);
        d.wait(0.3);
        assert!(d.reads(says) && !d.reads("Nothing found"), "{page}: {:?}", d.texts());
    }
}

/// Beside the button of the page there is only the way to all the others; nothing there is locked without a word, and deleting asks.
fn seldom_needed(d: &mut Desk, rest: &str) {
    let behind = format!("behind:{rest}");
    d.wait(0.3);
    let count = |p: &wusel_ui::page::Page| if let Some(Body::Items(l)) = p.part("act") { l.items.len() } else { 0 };
    assert_eq!(count(&d.menu.shown()), 2, "{rest}: {:?}", d.texts());
    assert!(d.at(&*behind).is_some() && d.at("delete").is_none(), "{rest}: {:?}", d.texts());
    d.click(&behind);
    d.wait(0.3);
    for name in ["rename", "delete"] {
        assert!(d.at(name).is_some(), "{rest} {name}: {:?}", d.texts());
    }
    d.click("delete");
    d.wait(0.3);
    assert!(d.at("rename").is_none() && d.at("answer:0").is_some(), "{rest}: {:?}", d.texts());
    d.say_on("message", "", What::Back);
    d.wait(0.3);
}

/// The list of maps shows those with a sea, those without, or those with a star, and only what lies in our own folder (or was
/// loaded and came alone) can be deleted, after a question.
#[test]
fn maps_with_a_sea_a_star_or_no_future() {
    let mut w = sample::original(GameId::S4);
    w.maps_folder = Some("/maps/mine".into());
    let here = w.maps.iter().position(|m| m.game == GameId::S4 && m.path().is_some() && !m.single_player && m.needs.is_none()).expect("a map");
    let mine = std::path::PathBuf::from("/maps/mine/valley.wuselmap");
    (w.maps[here].what, w.maps[here].own, w.maps[here].name) = (wusel_catalog::What::File(mine.clone()), true, wusel_catalog::Text::Game("Mine".into()));
    let theirs = w.maps.iter().find(|m| m.game == GameId::S4 && !m.own && !m.single_player && m.needs.is_none() && !w.origins.contains_key(m.path().unwrap_or(&mine))).cloned().expect("one of the game");
    let mut d = desk(w);
    d.show("maps");
    d.say("folders", What::Choose(tabs(&d).iter().position(|t| t == "Multiplayer").unwrap_or(0)));
    let all = rows(&d).len();
    let mut count = |n: usize| {
        d.say("map-sea", What::Choose(n));
        rows(&d).len()
    };
    let (with, without, any) = (count(1), count(2), count(0));
    assert!(with > 0 && without > 0 && with + without <= all && any == all, "{with} + {without} of {all}");

    // the row is chosen, then "More …"
    let behind = |d: &mut Desk, path: &std::path::Path, what: &str| {
        let row = format!("map:{}", path.display());
        if d.menu.shown().part("list").is_some_and(|b| matches!(b, Body::Items(l) if l.chosen.is_none_or(|n| l.items[n].id != wusel_ui::node::id(&row)))) {
            d.say(&row, What::Press);
        }
        assert_eq!(d.menu.page(), "maps");
        d.say("behind:map-rest", What::Press);
        d.wait(0.3);
        let there = d.at(what).is_some();
        if there { d.click(what) } else { d.say_on("behind", "", What::Back) }
        there
    };
    assert!(behind(&mut d, &mine, "star"));
    d.say("map-from", What::Choose(5));
    assert_eq!(rows(&d), ["Mine"]);
    assert!(d.menu.world.memory.stars.contains("/maps/mine/valley.wuselmap"));
    d.say("map-from", What::Choose(0));
    assert!(!behind(&mut d, theirs.path().unwrap(), "delete"), "a map of the game can be deleted");
    assert!(behind(&mut d, &mine, "delete"));
    let asked = |d: &Desk| d.asked(|o| matches!(o, Out::DeleteMap(p) if *p == mine));
    assert_eq!(asked(&d), 0, "without a question");
    d.click("answer:1");
    assert_eq!(asked(&d), 1);
}

/// The page of all rules of a match on the first map of a game, in our menus.
fn rules_of_a_match(game: GameId, guest: bool) -> Desk {
    let mut w = sample::original(game);
    w.options.extend([
        Opt { rule: true, lobby: true, ..option("match_speed", &[], OptKind::Switch, Some([0, 0, 0]), 0) },
        Opt { rule: true, ..option("quiet_rule", &[], OptKind::Switch, Some([0, 0, 0]), 0) },
    ]);
    // (the sample has no map of the first game: one of another is taken for it)
    let of = |game: GameId| w.maps.iter().find(|m| m.game == game && m.needs.is_none()).cloned();
    let mut map = of(game).or_else(|| of(GameId::S4)).expect("a map");
    map.game = game;
    let mut s = sample::setup(&map);
    s.set_options(vec![("match_speed".into(), 1), ("quiet_rule".into(), 1)]);
    s.called = wusel_match::setup::RulesName { id: wusel_options::BUILTIN[wusel_options::RECOMMENDED].into(), name: String::new(), changed: true };
    (w.setup, w.machine) = (Some(s), guest.into());
    let mut d = desk(w);
    d.show("match-rules");
    d.wait(0.5);
    d
}

/// Whoever joins reads what the match is like, with what has no line on the host's page, and can change nothing of it.
#[test]
fn guests_read_the_rules() {
    for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4] {
        let mut d = rules_of_a_match(game, true);
        let all = entries(&d);
        for name in ["opt:match_speed", "opt:quiet_rule"] {
            let e = line(&d, name);
            assert!(e.off && e.changed, "{game:?}: {name}");
        }
        assert!(d.menu.shown().part("act").is_none(), "{game:?}: there is nothing to take over");
        let open = ["starts", "repeat", "modes", "people", "online", "duel"];
        let wrong: Vec<_> = all.iter().filter(|e| !e.off && !matches!(e.value, Value::Head) && !open.contains(&&*d.menu.name_of(e.id))).map(|e| e.name.to_string()).collect();
        assert!(wrong.is_empty(), "{game:?}: {wrong:?}");
        let before = d.menu.world.setup.clone();
        d.say("opt:quiet_rule", What::Press);
        d.say("opt:match_speed", What::Switch(false));
        assert!(d.menu.world.setup == before, "{game:?}");
    }
    // the host's page stays as short as it is
    let d = rules_of_a_match(GameId::S4, false);
    assert!(!names(&d).contains(&"opt:quiet_rule".to_owned()), "{:?}", names(&d));
}

/// A secret match needs the keys of two teams at least. On the short page of Settlers IV, where its option has to stand, too, it
/// is grey as long as everybody is in one team, and says why; one that is on can always be turned off again. A lock in the
/// room tells everybody of it.
#[test]
fn a_secret_match_needs_two_teams() {
    let room = |value: i32, one_team: bool, page: &str| {
        let mut w = World { only: Some(GameId::S4), ..sample::room_world() };
        w.options.push(Opt { rule: true, lobby: true, ..option("secret_match", &[], OptKind::Switch, Some([0, 0, 0]), 0) });
        let s = w.setup.as_mut().unwrap();
        s.options.push(("secret_match".into(), value));
        if one_team {
            s.places.iter_mut().for_each(|p| p.team = 1);
        }
        let mut d = desk(w);
        d.show(page);
        d.wait(0.5);
        d
    };
    for (value, one_team, off) in [(0, false, false), (0, true, true), (1, true, false)] {
        let e = line(&room(value, one_team, "match-rules"), "opt:secret_match");
        assert_eq!((e.off, e.help.contains("needs people in at least two teams")), (off, off), "{value} {one_team}: {}", e.help);
    }
    assert!(room(0, false, "free").at("secret").is_none());
    let mut d = room(1, false, "free");
    assert!(d.reads("Secret match"), "{:?}", d.texts());
    d.say("secret", What::Press);
    d.wait(0.3);
    assert!(d.at("answer:0").is_some(), "nothing says what the lock means");
}

/// In our menus nothing says that what is being tried out is hidden: the economy of Widelands stands among the rules of a match
/// of Settlers II, and that several people lead one side is there for each of the older games as soon as somebody joins.
#[test]
fn rules_that_others_have_too() {
    for game in [GameId::S1, GameId::S2, GameId::S3] {
        let mut d = rules_of_a_match(game, false);
        d.menu.world.options.push(option("experimental", &[], OptKind::Switch, None, 0));
        d.menu.world.people.extend(sample::room_world().people.into_iter().take(2));
        d.menu.refresh(&mut d.ui);
        d.wait(0.3);
        let all = names(&d);
        assert!(all.contains(&"shared".to_owned()), "{game:?}: {all:?}");
        assert_eq!(all.contains(&"economy".to_owned()), game == GameId::S2, "{game:?}: {all:?}");
    }
}

/// Four players can be seen at once where the page has room for them: their list does not move inside of itself.
#[test]
fn all_players_of_a_new_match() {
    let mut w = sample::original(GameId::S4);
    let map = w.maps.iter().find(|m| m.game == GameId::S4 && m.players == 4 && m.needs.is_none()).cloned().expect("a map for four");
    w.setup = Some(sample::setup(&map));
    let mut d = Desk::new("night", "en", Screen::new(1280.0, 800.0), w);
    d.wait(0.5);
    d.show("free");
    d.wait(0.5);
    let page = d.menu.shown();
    let Some(Body::People(all)) = page.part("people") else { panic!("no players: {:?}", d.texts()) };
    let names: Vec<String> = all.rows.iter().filter_map(|r| r.cells.iter().find_map(|c| if let Cell::Press { name, .. } = c { Some(name.to_string()) } else { None })).collect();
    assert_eq!(names.len(), 4, "{names:?}");
    for name in &names {
        let (there, seen) = (names.iter().filter(|n| *n == name).count(), d.texts().iter().filter(|t| *t == name).count());
        assert!(seen >= there, "{name}: {seen} of {there}, {:?}", d.texts());
    }
}

/// Where a screen is held upright or small, the button that turns a sound off stands beside its control, too.
#[test]
fn a_sound_is_turned_off_on_a_phone() {
    for screen in [Screen::new(1024.0, 768.0), Screen::new(1080.0, 2400.0).touched(15.7)] {
        // (the paper of the other tests arranges this page itself; the looks of the program do not)
        let mut d = Desk::new("night", "en", screen, settings());
        d.wait(0.5);
        d.show("options");
        d.say("category", What::Choose(1));
        d.wait(0.5);
        let now = |d: &Desk| d.menu.world.options.iter().find(|o| o.key == "fx_volume").unwrap().value;
        let (off, set) = (d.ui.rect("mute:fx_volume".into()).expect("the button"), d.ui.rect("opt:fx_volume".into()).expect("its control"));
        assert!(off.x + off.w <= set.x + 1.0 && set.w > off.w, "{off:?} {set:?}");
        d.click("mute:fx_volume");
        assert_eq!(now(&d), 0, "{screen:?}");
        d.click("mute:fx_volume");
        assert_eq!(now(&d), 65, "{screen:?}");
    }
}

/// After a match our menus tell on one short page how everybody did and what comes next; all numbers are behind "More …", and the
/// way back from them leads to that page.
#[test]
fn after_a_match_in_our_menus() {
    for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4] {
        let mut d = ours(game);
        d.show("result");
        d.wait(0.5);
        let r = d.menu.world.result.clone().unwrap();
        let groups: Vec<String> = r.groups.iter().map(|g| g.name.clone()).collect();
        assert_eq!((tabs(&d), buttons(&d)), (groups.clone(), ["next", "watch", "behind:after-rest"].map(String::from).to_vec()), "{game:?}");
        assert!(r.players.iter().all(|p| d.reads(&p.name)) && d.reads("Victory"), "{game:?}: {:?}", d.texts());
        // another tab has other numbers
        let of = |g: usize| r.groups[g].all.iter().find(|f| !f.part).unwrap().name.clone();
        assert!(d.reads(&of(0)) && groups.len() > 1, "{game:?}");
        d.say("group", What::Choose(1));
        assert!(d.reads(&of(1)), "{game:?}: {:?}", d.texts());
        // all numbers, and back
        d.say("behind:after-rest", What::Press);
        d.wait(0.3);
        assert!(d.ui.is_open("behind") && d.at("again").is_some() && d.at("start").is_some());
        d.click("after-all");
        d.wait(0.5);
        assert!(!d.ui.is_open("behind") && tabs(&d) != groups, "{game:?}");
        assert!(!buttons(&d).contains(&"behind:after-rest".to_string()), "{game:?}: {:?}", buttons(&d));
        d.say("", What::Back);
        assert_eq!((d.menu.page(), tabs(&d)), ("result", groups), "{game:?}");
        d.click("next");
        assert_eq!(d.asked(|o| matches!(o, Out::Next)), 1, "{game:?}");
    }
    // in the menu for all games it is as it was
    let mut d = desk(sample::full());
    d.show("result");
    assert!(!buttons(&d).contains(&"behind:after-rest".to_string()));
}

/// The same lies over the match as a window: play once more, look at it again, leave. To close it is to stay.
#[test]
fn after_a_match_over_the_land() {
    let after = |mission: bool, won: bool, again: bool| {
        let mut d = ours(GameId::S4);
        d.menu.world.over = Some(GameId::S4);
        d.menu.world.ended = Some(Ended { mission });
        if let Some(r) = &mut d.menu.world.result {
            (r.won, r.again, r.rewatch) = (Some(won), again, true);
        }
        d.show("result");
        d.wait(0.5);
        d
    };
    let mut d = after(false, false, true);
    assert_eq!(buttons(&d), ["again", "watch", "away", "behind:after-rest"]);
    assert!(d.menu.statistics_window(&d.ui).is_some(), "it can be moved");
    // (where there is room for one button only, the others are behind "…")
    let press = |d: &mut Desk, name: &str| {
        if d.at(name).is_none() {
            d.click("behind:*");
            assert!(d.ui.is_open("behind") && d.at(name).is_some(), "{name}: {:?}", d.texts());
        }
        d.click(name);
        if d.ui.is_open("behind") {
            d.say_on("behind", "", What::Back);
        }
    };
    press(&mut d, "watch");
    assert_eq!(d.asked(|o| matches!(o, Out::Rewatch(0))), 1);
    press(&mut d, "again");
    assert_eq!(d.asked(|o| matches!(o, Out::Again)), 1);
    d.click("back");
    press(&mut d, "away");
    assert_eq!([false, true].map(|leave| d.asked(|o| *o == Out::Ended { leave })), [1, 1]);
    // nobody offers what cannot be: then the first is to stay
    assert_eq!(buttons(&after(false, true, false)), ["stay", "watch", "away", "behind:after-rest"]);
    // a mission that is won: on to the next one
    assert_eq!(buttons(&after(true, true, true)), ["away", "watch", "behind:after-rest"]);
}

/// The beaten of a secret match can look at it, but not before it has gone on for 15 minutes.
#[test]
fn the_beaten_look_on_later() {
    let beaten = |may: bool, own: bool| {
        let mut d = if own { ours(GameId::S4) } else { desk(sample::full()) };
        d.menu.world.ended = Some(Ended { mission: false });
        if let Some(r) = &mut d.menu.world.result {
            (r.won, r.again, r.rewatch, r.later) = (Some(false), false, false, Some(may));
        }
        d.show("result");
        d.wait(0.5);
        if d.at("watch").is_none() {
            d.click("behind:*");
        }
        d.click("watch");
        d.asked(|o| matches!(o, Out::Rewatch(0)))
    };
    for own in [true, false] {
        assert_eq!([true, false].map(|may| beaten(may, own)), [1, 0], "its own menu: {own}");
    }
}
