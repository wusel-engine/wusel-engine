// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps made from nothing, written in the games' own formats and read again.
//! Needs no game files.

use wusel_map::brush::Brush;
use wusel_map::check;
use wusel_map::doc::*;
use wusel_map::edit::Editor;
use wusel_map::file;
use wusel_map::formats::{self, Format, Lost};
use wusel_map::grid::Symmetry;
use wusel_map::rings::Grow;
use wusel_map::tools::{Amount, Tool};

fn thing(kind: ThingKind, x: u16, y: u16, owner: u8, amount: u8) -> Thing {
    Thing { kind, name: 0, x, y, owner, amount, garrison: Vec::new(), marks: 0 }
}

fn stroke(e: &mut Editor, tool: Tool, radius: u16, (x, y): (u16, u16), to: (u16, u16)) {
    let (a, b) = (e.grid().index(x, y).unwrap(), e.grid().index(to.0, to.1).unwrap());
    e.stroke(&tool, &Brush::round(radius), a, b, 7).unwrap();
}

fn ground(id: u16) -> Tool {
    Tool::Ground { mix: vec![(id, 1)], grow: Grow::Auto }
}

fn objects(names: &[&str]) -> Tool {
    let mix = names.iter().map(|n| (n.to_string(), 1)).collect();
    Tool::Objects { mix, spacing: 2, fitting: true, replace: false }
}

/// Everything but the notes about the file it came from.
fn same(a: &Document, b: &Document) {
    assert_eq!((a.ground(), a.size(), a.landscape()), (b.ground(), b.size(), b.landscape()));
    for l in Layer::ALL.into_iter().filter(|&l| l != Layer::Object && l != Layer::Area) {
        assert!(a.full_layer(l) == b.full_layer(l), "{l:?}");
    }
    assert!((0..a.cells()).all(|i| a.object(i) == b.object(i)));
    assert_eq!(a.info(), b.info());
    let things = |d: &Document| {
        let name = |n| d.names().get(n).to_owned();
        let full = |t: &Thing| {
            let garrison: Vec<_> = t.garrison.iter().map(|g| (name(g.0), g.1)).collect();
            (t.kind, name(t.name), t.x, t.y, t.owner, t.amount, garrison)
        };
        let mut all: Vec<_> = d.things().iter().map(full).collect();
        all.sort();
        all
    };
    assert_eq!(things(a), things(b));
}

fn s4_map() -> Editor {
    let mut e = Editor::new(Document::new(Game::S4, 0, 128, 128).unwrap());
    e.set_symmetry(Symmetry::HalfTurn).unwrap();
    stroke(&mut e, ground(16), 22, (32, 64), (60, 64));
    stroke(&mut e, ground(32), 6, (25, 50), (28, 50));
    stroke(&mut e, Tool::Raise(20), 5, (25, 50), (28, 50));
    stroke(&mut e, Tool::Resource(Some(Resource::Gold), Amount::Set(12)), 9, (25, 50), (28, 50));
    stroke(&mut e, Tool::Resource(Some(Resource::Fish), Amount::Set(8)), 9, (32, 90), (40, 90));
    stroke(&mut e, objects(&["s4:tree01a", "s4:stonemine1_12"]), 6, (40, 74), (44, 74));
    let start = e.grid().index(32, 64).unwrap();
    e.place_start(0, start).unwrap();
    e
}

#[test]
fn a_new_s4_map() {
    let mut e = s4_map();
    assert!(check::is_playable(&check::check(e.doc())), "{:?}", check::check(e.doc()));
    e.place_thing("s4:bakery", thing(ThingKind::Building, 50, 64, 1, 0)).unwrap();
    e.place_thing("s4:carrier", thing(ThingKind::Settler, 52, 66, 1, 1)).unwrap();
    e.place_thing("s4:board", thing(ThingKind::Goods, 54, 66, 0, 8)).unwrap();
    e.edit_info("texts", |i| {
        i.title = "Zwei Hügel".into();
        i.texts.push(Text { kind: TextKind::Description, language: "de".into(), text: "Zwei Hügel@@Viel Glück!".into() });
        i.texts.push(Text { kind: TextKind::Tips, language: "*".into(), text: "Dig – there’s gold.".into() });
        i.script = Some(Script { game: Game::S4, language: "lua3.2".into(), source: "x = 1\r\n".into() });
        i.players[0].tribe = "s4:maya".into();
        i.players[1].name = "Åse".into();
        i.setups = vec![Setup { name: "1:1".into(), places: vec![(0, slot::HUMAN), (1, slot::OPEN)] }];
        i.start_goods = StartGoods::Many;
        i.mode = Mode::Cooperation;
    });
    let doc = e.doc();
    assert_eq!(formats::losses(doc, Format::S4), []);
    let bytes = formats::write(doc, Format::S4).unwrap();
    let again = formats::read(bytes.clone()).unwrap();
    same(doc, &again);

    // the game's own reader sees the same
    let map = wusel_formats::map::MapFile::parse(bytes).unwrap();
    assert_eq!(map.general().unwrap().size, 128);
    assert_eq!(map.players().unwrap().len(), 2);
    assert_eq!((map.buildings().unwrap().len(), map.settlers().unwrap().len(), map.piles().unwrap().len()), (2, 2, 2));
    assert_eq!(map.landscape().unwrap().tiles.len(), 128 * 128);
}

#[test]
fn a_new_s2_map() {
    let mut e = Editor::new(Document::new(Game::S2, 0, 96, 64).unwrap());
    e.set_symmetry(Symmetry::HalfTurn).unwrap();
    stroke(&mut e, ground(5), 9, (48, 32), (50, 32));
    stroke(&mut e, ground(1), 5, (20, 12), (24, 12));
    stroke(&mut e, Tool::Raise(6), 4, (20, 12), (24, 12));
    stroke(&mut e, objects(&["s2:tree_1.0", "s2:granite_1.5"]), 4, (30, 50), (34, 50));
    let start = e.grid().index(20, 32).unwrap();
    e.place_start(0, start).unwrap();
    e.place_thing("s2:sheep", thing(ThingKind::Animal, 40, 12, 0, 1)).unwrap();
    e.edit_info("title", |i| {
        i.title = "Drei Buchten".into();
        i.author = "Jemand".into();
        i.players[1].face = 4;
    });
    let doc = e.doc();
    assert_eq!(formats::losses(doc, Format::S2), []);
    let bytes = formats::write(doc, Format::S2).unwrap();
    let again = formats::read(bytes).unwrap();
    same(doc, &again);
    // the sea in the middle and the land around it
    let areas = &again.original().areas;
    assert!(areas.len() >= 2 && areas[0].0 == 1 && areas[1].0 == 2, "{areas:?}");
    assert!(areas[0].3 as usize + (areas[1].3 as usize) <= doc.cells());
    // written once more it is the same file
    let bytes = formats::write(&again, Format::S2).unwrap();
    assert_eq!(formats::write(&formats::read(bytes.clone()).unwrap(), Format::S2).unwrap(), bytes);
}

/// The game itself does not know the tribes of Settlers IV, so only a file for playing at once
/// keeps them.
#[test]
fn tribes_of_settlers_four_on_an_s3_map() {
    let mut e = Editor::new(Document::new(Game::S3, 0, 128, 128).unwrap());
    let tribes = ["s3:viking", "s3:maya", "s3:trojan", "s3:roman_4", "s3:amazon"];
    e.edit_info("tribes", |i| {
        let player = |t: &str| Player { tribe: t.into(), ..Player::default() };
        i.players = tribes.map(player).to_vec();
    });
    let doc = e.doc();
    let lost = formats::losses(doc, Format::S3);
    assert_eq!(lost.iter().find(|l| l.what == Lost::Tribes).map(|l| l.count), Some(4));
    let guests = |bytes: Vec<u8>| {
        let players = wusel_formats_s3::map::MapFile::parse(bytes).unwrap().players().unwrap();
        players.iter().map(|p| p.guest).collect::<Vec<_>>()
    };
    assert_eq!(guests(formats::for_playing(doc).unwrap()), [Some(4), Some(5), Some(6), Some(7), None]);
    assert_eq!(guests(formats::write(doc, Format::S3).unwrap()), [None; 5]);
}

/// The files have no place for the title but the first part of the description.
#[test]
fn a_changed_title_is_written() {
    let title = |texts: &[(&str, &str)], new: &str| {
        let mut e = s4_map();
        e.edit_info("texts", |i| {
            i.title = new.into();
            i.texts = texts.iter().map(|(l, t)| Text { kind: TextKind::Description, language: (*l).into(), text: (*t).into() }).collect();
        });
        assert_eq!(formats::losses(e.doc(), Format::S4), [], "{new}");
        let doc = formats::read(formats::write(e.doc(), Format::S4).unwrap()).unwrap();
        let texts: Vec<String> = doc.info().texts.iter().map(|t| format!("{} {}", t.language, t.text)).collect();
        (doc.info().title.clone(), texts)
    };
    let all = |a: &str, b: &str| vec![format!("de {a}"), format!("* {b}")];
    let old = [("de", "Zwei Hügel@Nord@Viel Glück!"), ("*", "Two Hills@@Good luck!")];
    assert_eq!(title(&old, "Drei Hügel"), ("Drei Hügel".into(), all("Drei Hügel@Nord@Viel Glück!", "Drei Hügel@@Good luck!")));
    // one of the titles is still that of the map
    assert_eq!(title(&old, "Two Hills"), ("Two Hills".into(), all(old[0].1, old[1].1)));
    // a text without a title, and no text at all
    assert_eq!(title(&[("*", "Good luck!")], "A@B"), ("A B".into(), all("A B@@", "A B@@Good luck!")));
    assert_eq!(title(&[], "Two Hills"), ("Two Hills".into(), all("Two Hills@@", "Two Hills@@")));
}

#[test]
fn what_would_be_lost() {
    let mut e = s4_map();
    e.place_thing("s2:bakery", thing(ThingKind::Building, 50, 64, 1, 0)).unwrap();
    e.edit_info("info", |i| {
        i.title = "Ω".into();
        i.author = "me".into();
        i.players.resize(10, Player::default());
        i.players[0].tribe = "s2:roman".into();
        i.texts.push(Text { kind: TextKind::Description, language: "en".into(), text: "Alpha@@The beginning".into() });
        i.texts.push(Text { kind: TextKind::Tips, language: "fr".into(), text: "eau".into() });
        i.places.push(Place { name: "gate".into(), x: 3, y: 4, radius: 5 });
    });
    stroke(&mut e, Tool::Resource(Some(Resource::Gems), Amount::Set(3)), 1, (26, 50), (26, 50));
    let lost = formats::losses(e.doc(), Format::S4);
    let find = |w: &Lost| lost.iter().find(|l| l.what == *w).map(|l| l.count);
    assert_eq!(find(&Lost::Things(Game::S2, ThingKind::Building)), Some(2));
    assert_eq!(find(&Lost::Players(8)), Some(2));
    for w in [Lost::Title, Lost::Author, Lost::Tribes, Lost::Texts, Lost::Places] {
        assert_eq!(find(&w), Some(1), "{w:?}");
    }
    assert!(find(&Lost::Resource(Resource::Gems)).is_some_and(|n| n >= 2));
    // without a description the map is called like its file
    let mut named = s4_map();
    named.edit_info("title", |i| i.title = "Ω".into());
    assert!(!formats::losses(named.doc(), Format::S4).iter().any(|l| l.what == Lost::Title));
    assert!(lost.iter().all(|l| !l.fatal && !l.to_string().is_empty()));
    // it can be written all the same, without them
    let again = formats::read(formats::write(e.doc(), Format::S4).unwrap()).unwrap();
    assert_eq!((again.info().players.len(), again.things().len()), (8, 0));

    // no way at all
    for format in [Format::S2, Format::S3, Format::Widelands] {
        assert!(formats::write(e.doc(), format).is_err());
    }
    assert!(formats::losses(e.doc(), Format::S2)[0].fatal);
    assert!(formats::losses(e.doc(), Format::Own).is_empty());
    let wide = Document::new(Game::S4, 0, 64, 128).unwrap();
    assert!(formats::write(&wide, Format::S4).is_err());
}

/// Files of every released format have to stay readable. After a change of the
/// format run this once with `WUSEL_MAP_FIXTURE=<number>` for a new file, and
/// keep the old ones.
#[test]
fn old_files_load() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files");
    if let Ok(number) = std::env::var("WUSEL_MAP_FIXTURE") {
        let mut e = s4_map();
        e.place_thing("s2:bakery", thing(ThingKind::Building, 50, 64, 1, 0)).unwrap();
        e.edit_info("info", |i| {
            i.title = "Zwei Hügel".into();
            i.texts.push(Text { kind: TextKind::Description, language: "en".into(), text: "Two hills".into() });
            i.script = Some(Script { game: Game::S4, language: "lua3.2".into(), source: "x = 1".into() });
            i.places.push(Place { name: "gate".into(), x: 3, y: 4, radius: 5 });
            i.setups.push(Setup { name: "1:1".into(), places: vec![(0, slot::HUMAN), (1, slot::OPEN)] });
        });
        std::fs::create_dir_all(&folder).unwrap();
        file::save(e.doc(), &folder.join(format!("format-{number}.wuselmap"))).unwrap();
    }
    let mut count = 0;
    for f in std::fs::read_dir(folder).unwrap() {
        let doc = file::load(&f.unwrap().path()).unwrap();
        assert_eq!((doc.ground(), doc.size()), (Game::S4, (128, 128)));
        assert_eq!(doc.games_needed(), [Game::S4, Game::S2]);
        let info = doc.info();
        assert_eq!((info.title.as_str(), info.texts[0].text.as_str()), ("Zwei Hügel", "Two hills"));
        assert_eq!((info.places[0].radius, info.setups[0].places.len()), (5, 2));
        assert_eq!(info.script.as_ref().map(|s| s.source.as_str()), Some("x = 1"));
        assert_eq!(info.players[0].start, Some((32, 64)));
        assert_eq!(doc.names().get(doc.things()[1].name), "s2:bakery");
        let gold = |i: usize| doc.resource(i) == Some((Resource::Gold, 12));
        assert!((0..doc.cells()).filter(|&i| gold(i)).count() > 20);
        assert!(check::is_playable(&check::check(&doc)));
        count += 1;
    }
    assert!(count >= 1);
}

/// The tribes of Settlers III in Settlers IV are played, but the original game does not know them.
#[test]
fn tribes_of_our_own() {
    let mut e = s4_map();
    e.edit_info("info", |i| {
        i.players[0].tribe = "s4:egyptian".into();
        i.players[1].tribe = "s4:trojan".into();
    });
    let tribes = |bytes: Vec<u8>| formats::read(bytes).unwrap().info().players.iter().map(|p| p.tribe.clone()).take(2).collect::<Vec<_>>();
    assert_eq!(tribes(formats::for_playing(e.doc()).unwrap()), ["s4:egyptian", "s4:trojan"]);
    assert_eq!(tribes(formats::write(e.doc(), Format::Own).unwrap()), ["s4:egyptian", "s4:trojan"]);
    assert_eq!(tribes(formats::write(e.doc(), Format::S4).unwrap()), ["", "s4:trojan"]);
    let lost = formats::losses(e.doc(), Format::S4);
    assert_eq!(lost.iter().find(|l| l.what == Lost::Tribes).map(|l| l.count), Some(1));
}
