// SPDX-License-Identifier: GPL-3.0-or-later

//! Nothing gets lost in silence: whatever is not the same after a map was written in the format of
//! its game and read again, [`formats::losses`] has said before.

use wusel_map::doc::{Document, Game, Info, Layer, Mode, Place, Player, Resource, Script, Setup, StartGoods, Text, TextKind, Thing, ThingKind};
use wusel_map::edit::Editor;
use wusel_map::formats::{self, Format};
use wusel_map::names;

const SIDE: u16 = 64;

fn new(game: Game) -> Editor {
    let mut e = Editor::new(Document::new(game, 0, SIDE, SIDE).unwrap());
    e.edit_info("test", |i| {
        i.title = "Test".into();
        i.players = vec![Player { start: Some((20, 20)), ..Player::default() }, Player { start: Some((40, 40)), ..Player::default() }];
    });
    e
}

/// What a text says: the files of Settlers IV have the title of the map in front of each
/// description, there is no other place for it.
fn body<'a>(t: &'a Text, title: &str) -> &'a str {
    match t.text.split_once('@') {
        Some((first, rest)) if t.kind == TextKind::Description && first.trim() == title.trim() => rest.strip_prefix('@').unwrap_or(rest),
        _ => &t.text,
    }
}

/// What somebody sees of the map, by kinds of things; the numbers of names do not matter.
fn seen(doc: &Document) -> Vec<(&'static str, Vec<String>)> {
    let layer = |l: Layer| doc.full_layer(l).iter().enumerate().filter(|v| *v.1 != 0).map(|(i, v)| format!("{i} {v}")).collect::<Vec<_>>();
    let objects = (0..doc.cells()).filter(|i| !doc.object(*i).is_empty()).map(|i| format!("{i} {}", doc.object(i))).collect();
    let resources = |v: &u16| Resource::read(*v).filter(|r| r.1 > 0);
    let resources = doc.full_layer(Layer::Resource).iter().enumerate().filter_map(|(i, v)| Some(format!("{i} {:?}", resources(v)?))).collect();
    let mut things: Vec<String> = doc
        .things()
        .iter()
        .map(|t| {
            let mut men: Vec<String> = t.garrison.iter().map(|g| format!("{} {}", doc.names().get(g.0), g.1)).collect();
            men.sort();
            // (piles are nobody's, and only guard houses are held)
            let owner = if t.kind == ThingKind::Goods { 0 } else { t.owner };
            let amount = if t.kind == ThingKind::Goods { t.amount } else { u8::from(t.amount > 0 && !men.is_empty()) };
            format!("{:?} {} at {},{} of {owner} × {amount} with {men:?}", t.kind, doc.names().get(t.name), t.x, t.y)
        })
        .collect();
    things.sort();
    let i: &Info = doc.info();
    let players = |f: &dyn Fn(&Player) -> String| i.players.iter().map(f).collect::<Vec<_>>();
    let there: Vec<(&Text, &str)> = i.texts.iter().map(|t| (t, body(t, &i.title))).filter(|t| !t.1.trim().is_empty()).collect();
    // (the only one of its kind is there for everybody, and so is the English one)
    let language = |t: &Text| {
        let same: Vec<&Text> = there.iter().map(|o| o.0).filter(|o| o.kind == t.kind).collect();
        let for_all = same.len() == 1 || t.language == "en" && !same.iter().any(|o| o.language == "*");
        if for_all { "*".to_string() } else { t.language.clone() }
    };
    let mut texts: Vec<String> = there.iter().map(|&(t, says)| format!("{:?} {} {says}", t.kind, language(t))).collect();
    texts.sort();
    // what the lobby offers anyway
    let usual = |s: &&Setup| s.name.is_empty() && s.places.iter().enumerate().all(|(n, p)| (usize::from(p.0), p.1) == (n, 0));
    let goods = if i.start_goods == StartGoods::Default { StartGoods::Medium } else { i.start_goods };
    vec![
        ("height", layer(Layer::Height)),
        ("owner", layer(Layer::Owner)),
        ("dark", layer(Layer::Dark)),
        ("animal", layer(Layer::Animal)),
        ("harbour", layer(Layer::Harbour)),
        ("objects", objects),
        ("resources", resources),
        ("things", things),
        ("starts", players(&|p| format!("{:?}", p.start))),
        ("tribes", players(&|p| p.tribe.clone())),
        ("names", players(&|p| p.name.clone())),
        ("teams", i.setups.iter().filter(|s| !usual(s)).map(|s| format!("{} {:?}", s.name, s.places)).collect()),
        ("author", vec![i.author.clone()]),
        ("goods", vec![format!("{goods:?}")]),
        ("mode", vec![format!("{:?}", i.mode)]),
        ("texts", texts),
        ("script", i.script.iter().map(|s| s.source.clone()).collect()),
        ("places", i.places.iter().map(|p| format!("{p:?}")).collect()),
    ]
}

type Change = Box<dyn Fn(&mut Editor)>;

fn info(change: impl Fn(&mut Info) + 'static) -> Change {
    Box::new(move |e| e.edit_info("test", |i| change(i)))
}

fn cell(l: Layer, v: u16) -> Change {
    Box::new(move |e| {
        let at = e.grid().index(30, 30).unwrap();
        e.begin("test");
        e.set(l, at, v);
        e.commit();
    })
}

fn object(name: &'static str) -> Change {
    Box::new(move |e| {
        let n = e.name(name).unwrap();
        cell(Layer::Object, n)(e);
    })
}

fn thing(name: String, t: Thing, men: &'static [(&'static str, u8)]) -> Change {
    Box::new(move |e| {
        let garrison = men.iter().map(|m| (e.name(m.0).unwrap(), m.1)).collect();
        e.place_thing(&name, Thing { garrison, ..t.clone() }).unwrap();
    })
}

fn at(kind: ThingKind, owner: u8, amount: u8) -> Thing {
    Thing { kind, name: 0, x: 30, y: 30, owner, amount, garrison: Vec::new(), marks: 0 }
}

/// Everything somebody can do to a map in the editor, one at a time.
fn changes(game: Game) -> Vec<(String, Change)> {
    let mut all: Vec<(String, Change)> = vec![
        ("nothing".into(), Box::new(|_| {})),
        ("height 20".into(), cell(Layer::Height, 20)),
        ("height 300".into(), cell(Layer::Height, 300)),
        ("land".into(), cell(Layer::Owner, 1)),
        ("dark land".into(), cell(Layer::Dark, 1)),
        ("an animal".into(), cell(Layer::Animal, 1)),
        ("a harbour".into(), cell(Layer::Harbour, 1)),
        ("a tree of another game".into(), object(if game == Game::S4 { "s2:tree_1" } else { "s4:tree01a" })),
        ("a name".into(), info(|i| i.players[0].name = "Anna".into())),
        ("a long name".into(), info(|i| i.players[0].name = "Anna who has a very long name, longer than there is room".into())),
        ("a title in Chinese".into(), info(|i| i.title = "两条河".into())),
        ("an author".into(), info(|i| i.author = "Anna".into())),
        ("no start".into(), info(|i| i.players[1].start = None)),
        ("twenty players".into(), info(|i| i.players = vec![Player { start: Some((9, 9)), ..Player::default() }; 20])),
        ("teams".into(), info(|i| i.setups = vec![Setup { name: "Two against two".into(), places: vec![(1, 1), (1, 2)] }])),
        ("eleven choices of teams".into(), info(|i| i.setups = vec![Setup { name: "One".into(), places: vec![(1, 0), (2, 0)] }; 11])),
        ("a mission".into(), info(|i| i.mode = Mode::Mission)),
        ("together".into(), info(|i| i.mode = Mode::Cooperation)),
        ("few goods".into(), info(|i| i.start_goods = StartGoods::Few)),
        ("many goods".into(), info(|i| i.start_goods = StartGoods::Many)),
        ("a script".into(), info(|i| i.script = Some(Script { game: Game::Widelands, language: "lua5.3".into(), source: "print(1)".into() }))),
        ("a place with a name".into(), info(|i| i.places = vec![Place { name: "Ford".into(), x: 3, y: 4, radius: 2 }])),
    ];
    for language in ["*", "en", "de", "fr"] {
        for kind in [TextKind::Description, TextKind::Tips] {
            let text = Text { kind, language: language.into(), text: "Two rivers\nand a ford".into() };
            all.push((format!("a text, {kind:?} {language}"), info(move |i| i.texts = vec![text.clone()])));
        }
    }
    let texts = ["en", "de"].map(|l| Text { kind: TextKind::Tips, language: l.into(), text: format!("Look for the ford ({l})") });
    all.push(("texts in two languages".into(), info(move |i| i.texts = texts.to_vec())));
    for other in ["s4:maya", "s4:dark", "s3:roman", "s3:amazon", "s2:nubian", "wl:empire"] {
        all.push((format!("the tribe {other}"), info(move |i| i.players[0].tribe = other.into())));
    }
    for r in Resource::ALL {
        all.push((format!("{r:?}"), cell(Layer::Resource, r.value(5))));
        all.push((format!("much {r:?}"), cell(Layer::Resource, r.value(wusel_map::tools::most(game, r).clamp(1, 255) as u8))));
    }
    for from in [Game::S3, Game::S4] {
        for kind in ThingKind::ALL {
            for owner in [0, 1] {
                let number = if kind == ThingKind::Vehicle && from == Game::S3 { 43 } else { 1 };
                let name = names::thing(from, kind, number);
                all.push((format!("{name}, {kind:?} of {owner}"), thing(name, at(kind, owner, 1), &[])));
            }
        }
    }
    if matches!(game, Game::S3 | Game::S4) {
        all.push(("many boards".into(), thing(names::thing(game, ThingKind::Goods, 1), at(ThingKind::Goods, 0, 8), &[])));
    }
    let towers: [(&str, u8, &'static [(&'static str, u8)]); 5] = [
        ("soldiers", 1, &[("s3:swordsman_1", 2), ("s3:bowman_3", 1)]),
        ("other soldiers", 1, &[("s4:swordsman_01", 2), ("s4:bowman_03", 1)]),
        ("many soldiers", 1, &[("s3:swordsman_1", 40)]),
        ("nobody inside", 0, &[]),
        ("a baker inside", 1, &[("s3:baker", 1), ("s4:baker", 1)]),
    ];
    for (what, amount, men) in towers {
        let tower = names::thing(game, ThingKind::Building, if game == Game::S4 { 46 } else { 15 });
        all.push((format!("a tower with {what}"), thing(tower, at(ThingKind::Building, 1, amount), men)));
    }
    all
}

#[test]
fn nothing_gets_lost_in_silence() {
    let mut silent = Vec::new();
    for game in Game::ALL {
        let Some(format) = Format::for_game(game) else { continue };
        let read = |doc: &Document| formats::read(formats::write(doc, format).unwrap()).unwrap();
        let usual = seen(&read(new(game).doc()));
        let clean = seen(new(game).doc());
        let always = formats::losses(new(game).doc(), format);
        assert!(always.is_empty(), "{game:?}: a new map loses {always:?}");
        for (what, change) in changes(game) {
            let mut e = new(game);
            change(&mut e);
            let doc = e.doc();
            let losses = formats::losses(doc, format);
            if losses.iter().any(|l| l.fatal) {
                continue;
            }
            let again = seen(&read(doc));
            // (some formats fill in what was not said, for every map alike)
            let other: Vec<String> = seen(doc)
                .into_iter()
                .zip(again)
                .zip(clean.iter().zip(&usual))
                .filter(|((a, b), (c, u))| a.1 != b.1 && !(a.1 == c.1 && b.1 == u.1))
                .map(|((a, b), _)| format!("{}: {:?} is now {:?}", a.0, a.1, b.1))
                .collect();
            if !other.is_empty() && losses.is_empty() {
                silent.push(format!("{game:?}, {what}: {}", other.join("; ")));
            }
            let words: Vec<String> = losses.iter().map(|l| l.to_string()).collect();
            println!("{game:?} | {what} | {} | {}", if other.is_empty() { "kept" } else { "lost" }, words.join(", "));
        }
    }
    assert!(silent.is_empty(), "lost in silence:\n{}", silent.join("\n"));
}

/// A script for this engine means nothing to the game itself: its file goes without it, and that is said.
#[test]
fn a_script_of_our_own_stays_here() {
    let mut e = new(Game::S4);
    let source = "players:say(\"hello from here\")";
    e.edit_info("test", |i| i.script = Some(Script { game: Game::S4, language: Script::OWN.into(), source: source.into() }));
    assert!(formats::losses(e.doc(), Format::S4).iter().any(|l| l.what == formats::Lost::Script));
    let file = formats::write(e.doc(), Format::S4).unwrap();
    let again = formats::read(file).unwrap();
    assert!(again.info().script.as_ref().is_none_or(|s| !s.source.contains("hello")), "{:?}", again.info().script);
}
