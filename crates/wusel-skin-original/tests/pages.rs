// SPDX-License-Identifier: GPL-3.0-or-later
//! All pages of the menu in the look of every original game whose files are here (`WUSEL_DATA`,
//! `WUSEL_DATA_S1` …; the others are skipped), with a lot of data, with nearly none and in a room
//! with guests, on every screen: nothing is cut or forgotten, everything can be reached, and every
//! picture a page names is made.

#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;

use desk::{Desk, LANGUAGES, every_size};
use std::collections::HashSet;
use wusel_input::device::PadButton as B;
use wusel_match::GameId;
use wusel_menu::{KINDS, sample, usual, world::World};
use wusel_skin_original::GAMES;
use wusel_ui::{
    draw::Pic,
    geom::Rect,
    node::id,
    page::Body,
    screen::Screen,
    skin::Skin,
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
    World { only: Some(game), ..world }
}

fn kinds(world: &str) -> Vec<&'static str> {
    let of = |k: &&str| match world {
        "room" => ["free", "people"].contains(k),
        "first" => ["files", "welcome", "games"].contains(k),
        "many" => ["options", "advanced", "preset", "presets"].contains(k),
        "untidy" => ["start", "campaigns", "maps"].contains(k),
        _ => *k != "mind",
    };
    let single = ["full", "untidy"].contains(&world).then_some("single");
    let maps = if world == "full" { &["random", "dials"][..] } else { &[] };
    KINDS.into_iter().filter(of).chain(single).chain(maps.iter().copied()).collect()
}

/// Every game, every size, one page after the other.
fn everywhere(worlds: &[&str], languages: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let mut wrong = Vec::new();
    for game in GAMES {
        let Some(folder) = desk::folder(game) else {
            eprintln!("skipped: no files of {game:?}");
            continue;
        };
        wrong.extend(every_size(|size, screen| {
            let mut out = Vec::new();
            for (name, language) in worlds.iter().flat_map(|w| languages.iter().map(move |l| (w, l))) {
                let mut d = Desk::new(game, &folder, language, screen, world(name, game));
                d.plug_pad(1);
                for kind in kinds(name) {
                    d.show(kind);
                    out.extend(check(&mut d, kind).into_iter().map(|p| format!("{game:?} {kind} {name} {size} {language}: {p}")));
                }
            }
            out
        }));
    }
    let most = if std::env::var_os("ALL").is_some() { usize::MAX } else { 200 };
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(most).cloned().collect::<Vec<_>>().join("\n"));
}

fn whole(d: &mut Desk) -> Vec<String> {
    let mut out = d.ui.problems();
    if d.ui.rect(id("all of it")).is_some() {
        out.push("higher than the screen".into());
    }
    d.push(1, B::Down);
    d.wait(0.5);
    out.extend(d.ui.problems());
    let screen = d.ui.screen();
    let least = 18.0 * (screen.h / 720.0).min(screen.w / 1280.0).max(1.0);
    out.extend(d.ui.texts().iter().filter(|t| t.size + 0.5 < least).map(|t| format!("small text: {:?} {}", t.text, t.size)));
    out.dedup();
    out
}

#[test]
fn nothing_is_cut_where_there_is_much() {
    everywhere(&["full", "many", "untidy"], &LANGUAGES, |d, _| whole(d));
}

#[test]
fn nothing_is_cut_where_there_is_little() {
    everywhere(&["empty", "room"], &LANGUAGES, |d, _| whole(d));
}

#[test]
fn nothing_is_cut_on_the_first_day() {
    everywhere(&["first"], &LANGUAGES, |d, kind| {
        let mut out = whole(d);
        // (whatever somebody answers, it is explained)
        for name in if ["welcome", "games"].contains(&kind) { &["manner-old", "manner-new", "manner-game"][..] } else { &[] } {
            d.say(name, What::Press);
            out.extend(whole(d));
        }
        out
    });
}

#[test]
fn everything_can_be_reached_with_a_stick() {
    everywhere(&["full", "many", "empty", "room", "first", "untidy"], &["de", "zh-Hans"], |d, _| {
        d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")).collect()
    });
}

/// Every part of every page is there or behind a button.
#[test]
fn nothing_is_forgotten() {
    everywhere(&["full", "many", "empty", "room", "first", "untidy"], &["de"], |d, kind| {
        if kind == "files" {
            // (the same in all looks, see `wusel_menu::first`)
            return Vec::new();
        }
        let all = d.menu.shown();
        // (our own menus arrange most pages as all our looks do)
        let usual = || desk::drawn().then(|| usual::arrange(&all, &d.ui.room(), d.skin.theme()));
        let Some(n) = d.skin.arrange(&all, &d.ui.room()).or_else(usual) else { return vec!["not arranged".into()] };
        usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}")).collect()
    });
}

/// The card for the last match stands beside the entries, on every screen.
#[test]
fn the_last_match_covers_nothing() {
    everywhere(&["full", "untidy"], &["de", "fr", "ru"], |d, kind| {
        if !["start", "single"].contains(&kind) {
            return Vec::new();
        }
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
    });
}

/// Whatever a page shows of the game has been cut out of its files.
#[test]
fn every_picture_is_made() {
    for game in GAMES {
        let Some(folder) = desk::folder(game) else { continue };
        for language in ["en", "de"] {
            let look = desk::look(game, &folder, language);
            let made: HashSet<Pic> = look.pictures().iter().map(|(name, _)| id(name)).collect();
            assert!(made.len() > if desk::drawn() { 8 } else { 20 }, "{game:?}: {}", made.len());
            let missing = every_size(|size, screen| {
                let (mut out, mut drawn) = (Vec::new(), HashSet::new());
                let mut d = Desk::new(game, &folder, language, screen, world("full", game));
                for kind in kinds("full") {
                    d.show(kind);
                    let now = d.now;
                    let shown: Vec<Pic> = d.ui.paint(now).list.pictures().collect();
                    // (signs and the like are drawn by the interface itself)
                    drawn.extend(d.ui.take_pictures().into_iter().map(|(p, _)| p));
                    let strange = shown.into_iter().filter(|p| !made.contains(p) && !drawn.contains(p) && d.menu.picture(*p).is_none());
                    out.extend(strange.map(|p| format!("{game:?} {kind} {size}: nobody makes {p:?}")));
                }
                out
            });
            assert!(missing.is_empty(), "{}", missing.join("\n"));
        }
    }
}

/// The menu of one game shows nothing of the others.
#[test]
fn there_is_only_this_game() {
    for game in GAMES {
        let Some(folder) = desk::folder(game) else { continue };
        let mut d = Desk::new(game, &folder, "en", desk::screens()[0].1, world("full", game));
        for kind in ["campaigns", "maps", "saves", "replays", "library", "generator", "map-key", "free", "plans", "options", "advanced"] {
            d.show(kind);
            let page = d.menu.shown();
            assert!(page.part("game").is_none(), "{game:?}: {kind} asks for a game");
        }
    }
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
                for kind in ["start", "games", "campaigns", "maps", "saves", "free", "options", "advanced", "topic", "generator", "map-key"] {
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
