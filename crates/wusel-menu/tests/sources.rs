// SPDX-License-Identifier: GPL-3.0-or-later

//! The page "Games and add-ons", step by step: which copy of a game is used,
//! handing over what somebody has downloaded, and the ways to it from
//! everywhere else.

use crate::desk::Desk;
use std::path::PathBuf;
use wusel_input::device::PadButton as B;
use wusel_menu::{Out, sample, world::*};
use wusel_ui::{
    page::{Body, Items, Page, Value},
    screen::Screen,
    ui::What,
};

const HD: Screen = Screen { w: 1920.0, h: 1080.0, safe: wusel_ui::geom::Sides { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }, mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 };

/// On the page.
fn desk(world: World) -> Desk {
    let mut d = Desk::new("paper", "en", HD, world);
    d.show("sources");
    d
}

fn items<'a>(page: &'a Page, part: &str) -> &'a Items {
    match page.part(part) {
        Some(Body::Items(i)) => i,
        _ => panic!("no {part}"),
    }
}

/// Title and text of what is seen.
fn story(d: &Desk) -> (String, String) {
    match d.menu.shown().part("story") {
        Some(Body::Story { title, text, .. }) => (title.to_string(), text.to_string()),
        _ => panic!("no story"),
    }
}

fn has(d: &Desk, part: &str, id: &str) -> bool {
    let page = d.menu.shown();
    page.part(part).is_some() && items(&page, part).items.iter().any(|i| i.id == id.into())
}

/// Open the part of the page with this name.
fn tab(d: &mut Desk, name: &str) {
    let page = d.menu.shown();
    let Some(Body::Pick(p)) = page.part("tabs") else { panic!("no tabs") };
    let n = p.names.iter().position(|o| **o == *name).unwrap_or_else(|| panic!("no {name}"));
    d.say("tab", What::Choose(n));
}

#[test]
fn which_copy_of_a_game() {
    let mut d = desk(sample::full());
    // three copies of II are told apart; one of IV says all in its own row
    assert!(has(&d, "list", "copy:0") && has(&d, "list", "copy:1") && has(&d, "list", "copy:2"));
    assert!(!has(&d, "list", "copy:3") && !has(&d, "list", "copy:4"));
    d.click("copy:0");
    assert!(!has(&d, "act", "use-copy"), "it is in use already");
    d.click("copy:1");
    assert!(d.reads("/home/anna/Settlers 2") && d.reads("is read from this one: music, 2 maps."));
    d.click("use-copy");
    let folder = PathBuf::from("/home/anna/Settlers 2");
    assert_eq!(d.asked(|o| *o == Out::UseCopy { tag: "s2".into(), folder: folder.clone() }), 1);
    // the folder was named by hand, so it can be forgotten
    d.click("forget-copy");
    assert_eq!(d.asked(|o| *o == Out::ForgetCopy(folder.clone())), 1);
    // with a part missing it is of no use
    d.click("copy:2");
    assert!(d.reads("GFX, SND"));
    assert!(!has(&d, "act", "use-copy") && !has(&d, "act", "forget-copy"));
}

/// Its makers keep a list of their maps: one can search it.
#[test]
fn the_list_of_a_collection() {
    let mut d = desk(sample::full());
    d.menu.show_source(&mut d.ui, "ground");
    assert!(!has(&d, "act", "list"));
    d.menu.show_source(&mut d.ui, "archive");
    d.click("list");
    assert_eq!(d.menu.page(), "library");
    let page = d.menu.shown();
    let Some(Body::Pick(game)) = page.part("game") else { panic!("no games") };
    assert_ne!(game.at, 0, "only those of its game");
}

#[test]
fn handing_over_a_file() {
    let mut d = desk(sample::empty());
    // nothing is searched before somebody asks for it
    assert_eq!(d.asked(|o| *o == Out::LookInDownloads), 0);
    d.menu.world.can = Can { files: true, folders: true, downloads: true, ..d.menu.world.can.clone() };
    d.menu.refresh(&mut d.ui);
    // (the only one of its kind, so it is chosen at once)
    tab(&mut d, "Campaigns");
    assert!(d.reads("How to get it") && d.reads("have nothing to do with us") && d.reads("A. Player"));
    // first its page, then its file: the file belongs to what is shown
    let first = |d: &Desk| items(&d.menu.shown(), "act").items[0].id;
    assert_eq!(first(&d), "page".into());
    d.click("page");
    assert_eq!(d.asked(|o| *o == Out::Web("https://saga.example/".into())), 1);
    assert_eq!(first(&d), "downloads".into());
    d.click("file");
    assert_eq!(d.asked(|o| *o == Out::ChooseFile(Some("saga".into()))), 1);
    assert_eq!(d.menu.hand_for().as_deref(), Some("saga"));
    d.click("hand-folder");
    assert_eq!(d.asked(|o| *o == Out::ChooseShelf(Some("saga".into()))), 1);
    // a large one takes a while
    d.menu.world.handing = Some(("saga.zip".into(), 0.4));
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("saga.zip"));
    d.click("stop-handing");
    assert_eq!(d.asked(|o| *o == Out::StopHanding), 1);
    // done: the page shows it
    d.menu.world.handing = None;
    d.menu.world.sources = sample::full().sources;
    let mut others = sample::full().campaigns;
    let mut own = others.iter().rfind(|c| c.source == "s4").expect("a campaign of IV").clone();
    (own.id, own.title, own.pack) = ("library:saga".into(), wusel_catalog::Text::Game("The long way home".into()), None);
    others.push(own);
    d.menu.world.campaigns = others;
    d.menu.handed(&mut d.ui, "Added", "The long way home: 9 missions", Some("saga"));
    d.wait(0.4);
    assert!(d.ui.is_open("message") && d.reads("9 missions"));
    d.click("answer:0");
    assert_eq!(first(&d), "show".into());
    d.click("show");
    assert_eq!(d.menu.page(), "campaigns");
    // it begins at that campaign, not at the first of the game
    d.wait(0.4);
    assert_eq!(story(&d).0, "The long way home");
}

/// Somebody drops a file on another page: the answer leads here.
#[test]
fn a_file_dropped_elsewhere() {
    let mut d = Desk::new("paper", "en", HD, sample::full());
    d.say("free", What::Press);
    assert_eq!(d.menu.page(), "free");
    assert_eq!(d.menu.hand_for(), None);
    d.menu.handed(&mut d.ui, "Added", "Cup 2024: 27 maps", Some("cup"));
    d.wait(0.4);
    // it can wait
    d.click("answer:0");
    assert_eq!(d.menu.page(), "free");
    d.menu.handed(&mut d.ui, "Added", "Cup 2024: 27 maps", Some("cup"));
    d.wait(0.4);
    d.click("answer:1");
    assert_eq!(d.menu.page(), "sources");
    assert!(d.reads("Tournament maps"));
}

#[test]
fn looking_in_the_downloads() {
    let mut d = desk(sample::full());
    let found = |name: &str, here| Found { name: name.into(), what: "Maps".into(), tag: "s3".into(), source: Some("archive".into()), bytes: 5 << 20, here, path: format!("/home/anna/Downloads/{name}").into() };
    d.menu.world.can.downloads = true;
    d.menu.refresh(&mut d.ui);
    d.click("downloads");
    assert_eq!(d.asked(|o| *o == Out::LookInDownloads), 1);
    assert!(d.reads("Looking through your downloads"));
    d.menu.world.downloads.state = Net::Ready;
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    assert!(d.reads("Nothing found"));
    d.menu.world.downloads.files = vec![found("2008.zip", false), found("2009.zip", false), found("2005.zip", true)];
    d.menu.refresh(&mut d.ui);
    d.wait(0.3);
    d.click("found:1");
    assert!(d.reads("The old archive"));
    d.click("take");
    let one = Out::HandOver { files: vec!["/home/anna/Downloads/2009.zip".into()], source: Some("archive".into()), copy: false };
    assert_eq!(d.asked(|o| *o == one), 1);
    // the list stays open: often there is more to take
    d.menu.world.downloads.files[1].here = true;
    d.menu.handed(&mut d.ui, "Added", "2009.zip: 130 maps", Some("archive"));
    d.wait(0.4);
    d.click("answer:0");
    d.click("found:0");
    assert!(!has(&d, "act", "take-all"), "there is only one left");
    d.menu.world.downloads.files.push(found("2010.zip", false));
    d.menu.refresh(&mut d.ui);
    d.click("take-all");
    assert_eq!(d.asked(|o| matches!(o, Out::HandOver { files, source: None, .. } if files.len() == 2)), 1);
    // what is here is not taken twice
    d.click("found:2");
    assert!(!has(&d, "act", "take"));
}

#[test]
fn switching_off_and_removing() {
    let mut d = desk(sample::full());
    d.menu.show_source(&mut d.ui, "archive");
    d.wait(0.4);
    d.click("switch");
    assert_eq!(d.asked(|o| *o == Out::Switch { source: "archive".into(), on: false }), 1);
    assert!(d.reads("switched off"));
    d.click("switch");
    assert_eq!(d.asked(|o| *o == Out::Switch { source: "archive".into(), on: true }), 1);
    // our own copy: only after a question
    d.click("part:year-1");
    d.click("remove");
    assert!(d.ui.is_open("message") && d.reads("Year 2005"));
    d.click("answer:0");
    assert_eq!(d.asked(|o| matches!(o, Out::Forget(_))), 0);
    d.click("remove");
    d.click("answer:1");
    assert_eq!(d.asked(|o| *o == Out::Forget("year-1".into())), 1);
    // a folder of theirs is only forgotten, and that is what the button says
    d.click("part:usb");
    assert!(d.reads("Forget it") && d.reads("/home/anna/WuselEngine/usb"));
    d.click("copy");
    assert_eq!(d.asked(|o| matches!(o, Out::HandOver { copy: true, files, .. } if files.len() == 1)), 1);
    // several maps that belong together can be a campaign, hundreds are none
    d.click("part:year-2");
    assert!(!has(&d, "act", "campaign"));
    let archive = d.menu.world.sources.iter_mut().find(|s| s.id == "archive").unwrap();
    archive.here.iter_mut().find(|h| h.id == "year-2").unwrap().maps = 12;
    d.menu.refresh(&mut d.ui);
    d.wait(0.4);
    d.click("campaign");
    assert_eq!(d.asked(|o| *o == Out::IsCampaign { id: "year-2".into(), yes: true }), 1);
    // a drive that is not plugged in
    d.menu.show_source(&mut d.ui, "own:stick");
    d.wait(0.4);
    assert!(d.reads("folder is gone") && d.reads("not plugged in"));
}

/// The maps of one source, and from a map back to where it is from.
#[test]
fn maps_and_their_source() {
    let mut d = desk(sample::full());
    d.menu.show_source(&mut d.ui, "cup");
    d.wait(0.4);
    d.click("show");
    assert_eq!(d.menu.page(), "maps");
    let count = |d: &Desk| items(&d.menu.shown(), "list").items.len();
    let of_cup = d.menu.world.origins.values().filter(|o| o.source == "cup").count();
    assert!(of_cup > 0);
    assert_eq!(count(&d), of_cup);
    let about = story(&d).1;
    assert!(about.contains("From: Tournament maps") && about.contains("A. Player") && !about.contains("your own"), "{about}");
    let first = items(&d.menu.shown(), "list").items[0].name.to_string();
    // switched off meanwhile: nothing is left of the choice
    d.menu.world.sources.iter_mut().find(|s| s.id == "cup").unwrap().on = false;
    d.menu.refresh(&mut d.ui);
    assert!(count(&d) > of_cup);
    d.menu.world.sources.iter_mut().find(|s| s.id == "cup").unwrap().on = true;
    d.menu.refresh(&mut d.ui);
    assert_eq!((count(&d), &*items(&d.menu.shown(), "list").items[0].name), (of_cup, &*first));
    d.click("behind:map-rest");
    d.wait(0.3);
    d.click("source");
    assert_eq!(d.menu.page(), "sources");
    assert!(d.reads("The maps of the yearly tournament"));
}

/// From graphics to the options of their game, whatever somebody looked at there before.
#[test]
fn graphics_lead_to_their_options() {
    let mut d = desk(sample::full());
    d.menu.world.sources.iter_mut().find(|s| s.id == "winter").unwrap().games = vec!["s4".into()];
    for before in [0, 1] {
        d.show("options");
        d.say("category", What::Choose(before));
        d.menu.show_source(&mut d.ui, "winter");
        d.wait(0.4);
        d.click("look");
        assert_eq!(d.menu.page(), "options");
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { panic!("{before:?}: no options") };
        let there = |key: &str| all.iter().any(|e| e.id == key.into());
        assert!(there("opt:hd") && there("opt:carriers") && !there("opt:music"), "{before:?}");
    }
}

/// Whatever is missing leads here, to the right place.
#[test]
fn what_is_missing_leads_here() {
    // a campaign without its game
    let mut w = sample::full();
    w.games.retain(|g| g.tag != "s1");
    let mut d = desk(w);
    d.show("campaigns");
    d.say("campaign:s1:main", What::Press);
    d.say("campaign:s1:main", What::Press);
    assert!(d.ui.is_open("message"));
    d.click("answer:1");
    assert_eq!(d.menu.page(), "sources");
    assert_eq!(d.asked(|o| matches!(o, Out::OpenMission { .. })), 0);
    // an option without the graphics it needs
    let hd = d.menu.world.options.iter_mut().find(|o| o.key == "hd").expect("an option of the display");
    let key = format!("opt:{}", hd.key);
    hd.lacks = Some("fine".into());
    d.show("options");
    let page = d.menu.shown();
    let Some(Body::Pick(tabs)) = page.part("tabs") else { panic!("no tabs") };
    let entry = (0..tabs.names.len()).find_map(|n| {
        d.say("category", What::Choose(n));
        let page = d.menu.shown();
        let Some(Body::Options(all)) = page.part("main") else { return None };
        all.iter().find(|e| e.id == key.as_str().into()).cloned()
    });
    assert!(matches!(entry.expect("the option is on the page").value, Value::Press(_)));
    d.say(&key, What::Press);
    assert_eq!(d.menu.page(), "sources");
    assert!(d.reads("Fine graphics"));
    // as long as no game is here: the simple page for the first start
    let mut d = desk(sample::empty());
    d.menu.show_source(&mut d.ui, "s4");
    assert_eq!(d.menu.page(), "files");
}

/// Nothing but a controller.
#[test]
fn with_a_controller() {
    let mut d = Desk::new("paper", "en", HD, sample::full());
    d.plug_pad(1);
    d.wait(0.5);
    d.show("sources");
    d.push(1, B::Up);
    // every row can be reached, and its first button pressed
    let rows = items(&d.menu.shown(), "list").items.len();
    for _ in 0..rows + 2 {
        d.push(1, B::Down);
        d.wait(0.1);
    }
    d.push(1, B::East);
    d.wait(0.5);
    assert_eq!(d.menu.page(), "start");
}
