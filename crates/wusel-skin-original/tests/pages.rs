// SPDX-License-Identifier: GPL-3.0-or-later
//! All pages of the menu in the look of every original game whose files are here (`WUSEL_DATA`,
//! `WUSEL_DATA_S1` …; the others are skipped), with a lot of data, with nearly none and in a room
//! with guests, on every screen: nothing is cut or forgotten, everything can be reached, and every
//! picture a page names is made.

#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;

use desk::{Desk, LANGUAGES, every_size};
use std::collections::{HashMap, HashSet};
use wusel_input::device::PadButton as B;
use wusel_match::GameId;
use wusel_menu::{
    KINDS, choice, sample, usual,
    world::{Named, Opt, OptKind, World},
};
use wusel_skin_original::GAMES;
use wusel_ui::{
    draw::Pic,
    geom::Rect,
    node::{Id, Node, id},
    page::{Body, Item, Rank},
    screen::Screen,
    ui::What,
};

fn world(name: &str, game: GameId) -> World {
    let world = match name {
        "empty" => sample::empty(),
        "first" => sample::first("found"),
        "room" => sample::room_world(),
        "many" => sample::many(),
        "untidy" => sample::untidy(game),
        _ => sample::original(game),
    };
    sample::drawn(World { only: Some(game), ..world }, desk::drawn())
}

fn kinds(world: &str) -> Vec<&'static str> {
    let of = |k: &&str| match world {
        "room" => ["free", "people"].contains(k),
        "first" => ["files", "welcome", "games"].contains(k),
        "many" => ["options", "preset", "presets"].contains(k),
        "untidy" => ["start", "campaigns", "maps"].contains(k),
        _ => *k != "mind",
    };
    let single = ["full", "untidy"].contains(&world).then_some("single");
    let maps = if world == "full" { &["random", "dials"][..] } else { &[] };
    KINDS.into_iter().filter(of).chain(single).chain(maps.iter().copied()).collect()
}

/// Which page it is.
#[derive(Clone, Copy)]
struct Of<'a> {
    world: &'a str,
    language: &'a str,
    kind: &'a str,
}

/// The pictures that a look has cut out of the files, and those that the interface has drawn itself.
struct Known<'a> {
    made: Option<&'a HashSet<Pic>>,
    drawn: HashSet<Pic>,
}

/// Every page of these worlds, for every game, in every size and language, is asked everything there
/// is to ask. It is built once for all of that: building takes longer than looking.
fn everywhere(worlds: &[&str]) {
    let mut wrong = Vec::new();
    for game in GAMES {
        let Some(folder) = desk::folder(game) else {
            eprintln!("skipped: no files of {game:?}");
            continue;
        };
        let mut made = HashMap::new();
        for language in ["en", "de"].into_iter().filter(|_| worlds.contains(&"full")) {
            let all: HashSet<Pic> = desk::sizes(game, &folder, language).iter().map(|p| p.0).collect();
            assert!(all.len() > if desk::drawn() { 8 } else { 20 }, "{game:?}: {}", all.len());
            made.insert(language, all);
        }
        wrong.extend(every_size(|size, screen| {
            let mut out = Vec::new();
            for (name, language) in worlds.iter().flat_map(|w| LANGUAGES.map(|l| (*w, l))) {
                let begin = || {
                    let mut d = Desk::new(game, &folder, language, screen, world(name, game));
                    d.plug_pad(1);
                    d
                };
                let mut d = begin();
                let mut known = Known { made: made.get(language).filter(|_| name == "full"), drawn: HashSet::new() };
                for kind in kinds(name) {
                    if name == "first" {
                        // (what somebody has answered changes the next page)
                        d = begin();
                    }
                    d.show(kind);
                    let of = Of { world: name, language, kind };
                    out.extend(asked(&mut d, of, &mut known).into_iter().map(|p| format!("{game:?} {kind} {name} {size} {language}: {p}")));
                }
            }
            out
        }));
    }
    let most = if std::env::var_os("ALL").is_some() { usize::MAX } else { 200 };
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(most).cloned().collect::<Vec<_>>().join("\n"));
}

fn asked(d: &mut Desk, of: Of, known: &mut Known) -> Vec<String> {
    let mut out = strange(d, known);
    out.extend(stands(d));
    if of.world == "full" && ALONE.contains(&of.kind) && d.menu.shown().part("game").is_some() {
        out.push("asks for a game".into());
    }
    if ["full", "untidy"].contains(&of.world) && ["start", "single"].contains(&of.kind) && ["de", "fr", "ru"].contains(&of.language) {
        out.extend(covered(d));
    }
    if ["de", "zh-Hans"].contains(&of.language) {
        out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")));
    }
    // (these are the same in all looks, see `wusel_menu::first` and `wusel_menu::before`)
    if of.language == "de" && of.kind != "files" && !wusel_menu::before::is(&d.menu.shown().kind) {
        out.extend(forgotten(d));
    }
    out.extend(goes_on(d));
    out
}

/// Nothing is cut or too small, and nothing is when somebody goes on a little.
fn whole(d: &mut Desk) -> Vec<String> {
    let mut out = stands(d);
    out.extend(goes_on(d));
    out
}

fn stands(d: &Desk) -> Vec<String> {
    let mut out = d.ui.problems();
    if d.ui.rect(id("all of it")).is_some() {
        out.push("higher than the screen".into());
    }
    out
}

fn goes_on(d: &mut Desk) -> Vec<String> {
    d.push(1, B::Down);
    d.wait(0.5);
    let mut out = d.ui.problems();
    let screen = d.ui.screen();
    let least = 18.0 * (screen.h / 720.0).min(screen.w / 1280.0).max(1.0);
    out.extend(d.ui.texts().iter().filter(|t| t.size + 0.5 < least).map(|t| format!("small text: {:?} {}", t.text, t.size)));
    out.dedup();
    out
}

/// Every part of the page is there or behind a button.
fn forgotten(d: &Desk) -> Vec<String> {
    let all = d.menu.shown();
    // (our own menus arrange most pages as all our looks do)
    let usual = || desk::drawn().then(|| usual::arrange(&all, &d.ui.room(), d.skin.theme()));
    let Some(n) = d.skin.arrange(&all, &d.ui.room()).or_else(usual) else { return vec!["not arranged".into()] };
    usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}")).collect()
}

/// The card for the last match stands beside the entries.
fn covered(d: &mut Desk) -> Vec<String> {
    let page = d.menu.shown();
    let items = page.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { Some(l.items.iter()) } else { None });
    let Some(pic) = items.flatten().find(|i| i.id == id("continue")).and_then(|i| i.pic) else { return Vec::new() };
    if !d.ui.paint(d.now).list.pictures().any(|p| p == pic) {
        // (there is no room for it: an entry like the others)
        return Vec::new();
    }
    let Some(on) = d.ui.rect(id("continue")) else { return vec!["the last match cannot be gone on with".into()] };
    let card = Rect::new(on.x, on.y - on.w * 0.5, on.w, on.h + on.w * 0.5);
    d.ui.places().into_iter().filter(|(i, r)| *i != id("continue") && r.overlaps(&card, 0.5)).map(|(i, _)| format!("the last match lies over {i:?}")).collect()
}

/// On a phone all ways into a match are in view at once, with and without a last match.
#[test]
fn a_phone_shows_every_way_into_a_match() {
    if !desk::drawn() {
        // (the originals' own pages have other places for them)
        return;
    }
    let screen = desk::screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let mut wrong = Vec::new();
    for (game, last, others) in GAMES.into_iter().flat_map(|g| [(g, true, true), (g, true, false), (g, false, true), (g, false, false)]) {
        let Some(folder) = desk::folder(game) else { continue };
        for language in LANGUAGES {
            let mut w = world("full", game);
            if !last {
                w.last = None;
            }
            if !others {
                w.people.truncate(1);
            }
            let mut d = Desk::new(game, &folder, language, screen, w);
            d.show("start");
            let page = d.menu.shown();
            let Some(Body::Items(l)) = page.part("main") else { panic!("no entries") };
            // (the way out comes after the small ones)
            let small = l.items.iter().position(|i| i.rank == Rank::Small).unwrap();
            let at = |i: &Item| d.ui.rect(i.id).unwrap();
            let right = l.items[small..].iter().map(|i| at(i).x + at(i).w).fold(0.0, f32::max);
            // (the card of the last match stands beside all of them)
            let above = l.items[..small].iter().filter(|i| at(i).x < right);
            let end = above.map(|i| at(i).y + at(i).h).fold(0.0, f32::max);
            // (what is tried out for now stands at the upper edge, beside the version)
            let next = l.items[small..].iter().filter(|i| i.sign != Some(wusel_ui::node::Sign::Trial)).map(|i| at(i).y).fold(f32::MAX, f32::min);
            if end > next {
                wrong.push(format!("{game:?} {language}, last match {last}, others {others}: {end} > {next}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Whatever the page shows of the game has been cut out of its files.
fn strange(d: &mut Desk, known: &mut Known) -> Vec<String> {
    let Some(made) = known.made else { return Vec::new() };
    let shown: Vec<Pic> = d.ui.paint(d.now).list.pictures().collect();
    // (the page where one chooses a game has boards of ours in every look)
    known.drawn.extend(choice::files().into_iter().map(|f| id(&f.0)));
    // (signs and the like are drawn by the interface itself)
    known.drawn.extend(d.ui.take_pictures().into_iter().map(|(p, _)| p));
    let strange = shown.into_iter().filter(|p| !made.contains(p) && !known.drawn.contains(p) && d.menu.picture(*p).is_none());
    strange.map(|p| format!("nobody makes {p:?}")).collect()
}

/// Pages that show nothing of the other games in the menu of one.
const ALONE: [&str; 10] = ["campaigns", "maps", "saves", "replays", "library", "generator", "map-key", "free", "plans", "options"];

#[test]
fn whole_where_there_is_much() {
    everywhere(&["full"]);
}

#[test]
fn whole_where_there_is_very_much() {
    everywhere(&["many", "untidy"]);
}

#[test]
fn whole_where_there_is_nothing() {
    everywhere(&["empty"]);
}

#[test]
fn whole_with_others() {
    everywhere(&["room"]);
}

#[test]
fn whole_on_the_first_day() {
    everywhere(&["first"]);
}

/// With guests the same pages list all games, and still nothing is cut or out of reach.
#[test]
fn guests_have_room() {
    for game in GAMES {
        let Some(folder) = desk::folder(game) else { continue };
        let wrong = every_size(|size, screen| {
            let mut out = Vec::new();
            for language in ["de", "zh-Hans"] {
                let mut d = Desk::new(game, &folder, language, screen, desk::with_guests(game));
                d.plug_pad(1);
                for kind in ["start", "games", "campaigns", "maps", "saves", "free", "options", "topic", "generator", "map-key"] {
                    d.show(kind);
                    let lost = d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")).collect::<Vec<_>>();
                    out.extend(whole(&mut d).into_iter().chain(lost).map(|p| format!("{game:?} {kind} {size} {language}: {p}")));
                    if ["campaigns", "maps"].contains(&kind) && d.menu.shown().part("game").is_none() {
                        out.push(format!("{game:?} {kind} {size}: where are the guests?"));
                    }
                }
            }
            out
        });
        assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
    }
}

/// While somebody turns the settings of a new map all of it is seen.
#[test]
fn a_new_map_stays_in_sight() {
    let mut wrong = Vec::new();
    for game in GAMES {
        let Some(folder) = desk::folder(game) else { continue };
        for (w, h) in [(1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            for language in ["en", "de"] {
                let mut d = Desk::new(game, &folder, language, Screen::new(w, h), World { only: Some(game), ..sample::maps_world() });
                for page in sample::MAP_PAGES {
                    sample::open_maps(&mut d.menu, &mut d.ui, page);
                    d.wait(1.0);
                    if d.menu.shown().part("main").is_none() {
                        // (that game has none)
                        continue;
                    }
                    let seen = sample::map_seen(&d.menu, d.ui.paint(d.now).list);
                    if !seen.is_some_and(|(part, at)| part > 0.98 && at.h > h * 0.14) {
                        wrong.push(format!("{game:?} {page:?} {w} × {h} {language}: {seen:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn found(n: &Node, of: Id) -> Option<&Node> {
    if n.id == of { Some(n) } else { n.kids.iter().find_map(|k| found(k, of)) }
}

/// The page of the random maps as Settlers IV has it, with all that is chosen there: nothing is cut in any language, and
/// the dice, a button that is only a picture, is as wide as it is high. (It has a key, whose sign takes no room from it.)
#[test]
fn the_dice_is_whole() {
    // (our own look for that game arranges the page as all the others)
    let Some(folder) = desk::folder(GameId::S4).filter(|_| !desk::drawn()) else { return };
    let of = |key: &str, any: &Opt| {
        let kind = OptKind::Choice(["original", "one"].map(|w| Named::key(w, w)).into());
        Opt { key: key.into(), kind, value: 0, rule: true, off: None, ..any.clone() }
    };
    let mut wrong = Vec::new();
    for (w, h) in [(1920.0, 1080.0), (1440.0, 1080.0), (2560.0, 1080.0)] {
        for language in LANGUAGES {
            let mut world = World { only: Some(GameId::S4), ..sample::maps_world() };
            let any = world.options[0].clone();
            world.options.retain(|o| !["goal", "peace_time"].contains(&&*o.key));
            world.options.extend(["goal", "peace_time"].map(|key| of(key, &any)));
            let mut d = Desk::new(GameId::S4, &folder, language, Screen::new(w, h), world);
            d.show("maps");
            // (which of the tabs it is depends on what else there is)
            let there = (0..6).any(|n| {
                d.say("folders", What::Choose(n));
                ["map-key", "generator"].contains(&d.menu.page())
            });
            assert!(there, "no page of random maps");
            d.wait(1.0);
            let button = d.ui.rect(id("reseed")).expect("the dice");
            let on = |r: &Rect| button.contains(r.center().0, r.center().1);
            let pictures: Vec<Rect> = d.ui.boxes().into_iter().filter(|(what, r)| what == "Picture" && on(r)).map(|b| b.1).collect();
            if !matches!(pictures[..], [p] if (p.w - p.h).abs() <= 1.0 && p.w > button.w * 0.8) {
                wrong.push(format!("{w} × {h} {language}: {pictures:?} on {button:?}"));
            }
            wrong.extend(stands(&d).into_iter().map(|p| format!("{w} × {h} {language}: {p}")));
            // (a sign is no picture, so the arrow beside it is asked how it is made)
            let all = d.skin.arrange(&d.menu.shown(), &d.ui.room()).expect("a page of its own");
            for name in ["reseed", "undo"] {
                let n = found(&all, id(name)).unwrap_or_else(|| panic!("no {name}"));
                if n.key.is_some() && !n.hint_over {
                    wrong.push(format!("{w} × {h} {language}: the sign of its key takes room from {name}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
