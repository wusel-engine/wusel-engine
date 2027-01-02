// SPDX-License-Identifier: GPL-3.0-or-later
//! Our own menus for the games: nothing is cut or covered on the pages that are made of the same blocks, and what stands on
//! several pages, or in the menu of several games, stands at the same place on all of them. No files of a game are needed.

#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;

use desk::{Desk, LANGUAGES, every_one, every_size};
use std::{path::Path, rc::Rc};
use wusel_match::GameId;
use wusel_menu::{
    sample,
    usual::{self, Usual},
    world::World,
};
use wusel_skin_glass::Glass;
use wusel_ui::{
    geom::{Rect, Sides},
    node::id,
    packed::Picture,
    page::Body,
    screen::Screen,
    skin::Skin,
    ui::What,
};

/// So many pixels may lie between two things that stand at the same place.
const FAR: f32 = 1.0;

fn worn(skin: Rc<dyn Skin>, sizes: Vec<(String, u32, u32)>) -> (Rc<dyn Skin>, Rc<dyn Skin>) {
    let pictures = move || sizes.iter().map(|(name, w, h)| (id(name), Picture::kept(*w, *h, Vec::new()).expect("a size"))).collect();
    (skin.clone(), Rc::new(Usual(skin, Some(Box::new(pictures)))))
}

/// The look of our menu for a game, and the sizes of its pictures.
fn ours(game: GameId) -> (Rc<dyn Skin>, Vec<(String, u32, u32)>) {
    let look = Glass::new(game, Path::new(""), "en");
    let sizes = look.pictures().into_iter().map(|(n, i)| (n, i.w, i.h)).collect();
    (Rc::new(look), sizes)
}

/// The windows these pages are made for, and a phone both ways.
fn windows() -> Vec<(&'static str, Screen)> {
    let lying = Screen { safe: Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) };
    let upright = Screen { safe: Sides { top: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(1080.0, 2400.0) };
    vec![
        ("1280x720", Screen::new(1280.0, 720.0)),
        ("1920x1080", Screen::new(1920.0, 1080.0)),
        ("1024x768", Screen::new(1024.0, 768.0)),
        ("1440x1080", Screen::new(1440.0, 1080.0)),
        ("phone", lying.touched(15.7)),
        ("upright phone", upright.touched(15.7)),
    ]
}

/// What is wrong with what is on the screen now.
fn wrong_with(d: &Desk) -> Vec<String> {
    let mut out = d.ui.problems();
    if d.ui.rect(id("all of it")).is_some() {
        out.push("higher than the screen".into());
    }
    if d.menu.on_top().is_none() {
        let (page, room) = (d.menu.shown(), d.ui.room());
        let all = d.skin.arrange(&page, &room).unwrap_or_else(|| usual::arrange(&page, &room, d.skin.theme()));
        out.extend(usual::forgotten(&page, &all).into_iter().map(|s| format!("forgets {s}")));
    }
    out
}

/// The pages that one goes through before a match, and those that are made of the same blocks: in every language and every size
/// nothing is cut, covers anything else or is forgotten.
#[test]
fn nothing_is_cut_or_covered_on_our_pages() {
    const PAGES: [&str; 8] = ["start", "single", "maps", "generator", "map-key", "free", "match-rules", "extras"];
    let wrong = every_one(windows(), |size, screen| {
        let mut out = Vec::new();
        for game in [GameId::S4, GameId::S3, GameId::S2, GameId::S1] {
            let (look, sizes) = ours(game);
            for language in LANGUAGES {
                let begin = |world: World| Desk::wearing(worn(look.clone(), sizes.clone()), language, screen, World { only: Some(game), ..world });
                let mut told = |d: &Desk, what: &str| out.extend(wrong_with(d).into_iter().map(|p| format!("{game:?} {what} {size} {language}: {p}")));
                let mut d = begin(sample::original(game));
                // (the random maps of the originals are only in the menus of Settlers III and IV)
                for kind in PAGES.into_iter().filter(|k| *k != "map-key" || [GameId::S3, GameId::S4].contains(&game)) {
                    d.show(kind);
                    told(&d, kind);
                }
                d.show("editor");
                for tab in 0..3 {
                    d.say("editor-tabs", What::Choose(tab));
                    told(&d, &format!("editor {tab}"));
                }
                // what is behind "More ..." of a new match
                d.show("free");
                d.say("behind:free-rest", What::Press);
                d.wait(0.5);
                told(&d, "free-rest");
                // whoever has not played yet
                let mut d = begin(World { last: None, saves: Vec::new(), ..sample::original(game) });
                d.show("start");
                told(&d, "start without a match");
                // and where others are there
                if game == GameId::S4 {
                    let mut d = begin(sample::room_world());
                    d.show("free");
                    told(&d, "lobby");
                }
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(200).cloned().collect::<Vec<_>>().join("\n"));
}

/// The same of all other pages of our own menus: campaigns, what others have made, settings, people and reports.
#[test]
fn nothing_is_cut_or_covered_beside_a_match() {
    const PAGES: [&str; 17] = [
        "campaigns", "campaign", "briefing", "online", "ranked", "profile", "people", "options", "controls", "map-sources", "library", "report", "my-reports", "duel", "honours", "minds", "credits",
    ];
    let wrong = every_one(windows(), |size, screen| {
        let mut out = Vec::new();
        for game in [GameId::S4, GameId::S3, GameId::S2, GameId::S1] {
            let (look, sizes) = ours(game);
            for language in LANGUAGES {
                let begin = || Desk::wearing(worn(look.clone(), sizes.clone()), language, screen, sample::original(game));
                let mut told = |d: &Desk, what: &str| out.extend(wrong_with(d).into_iter().map(|p| format!("{game:?} {what} {size} {language}: {p}")));
                let mut d = begin();
                for kind in PAGES {
                    d.show(kind);
                    told(&d, kind);
                }
                // (and what is behind "More …" of a savegame and of a recording)
                for (kind, rest) in [("saves", "behind:save-rest"), ("replays", "behind:replay-rest")] {
                    d.show(kind);
                    told(&d, kind);
                    d.say(rest, What::Press);
                    d.wait(0.5);
                    told(&d, rest);
                }
                d.show("profile");
                for tab in 1..3 {
                    d.say("profile-tab", What::Choose(tab));
                    told(&d, &format!("profile {tab}"));
                }
                d.show("options");
                let places = if let Some(Body::Pick(k)) = d.menu.shown().part("tabs") { k.names.len() } else { 0 };
                for tab in 0..places {
                    d.say("category", What::Choose(tab));
                    told(&d, &format!("options {tab}"));
                }
                // (nothing was reported yet)
                d.menu.world.report.mine.clear();
                d.show("my-reports");
                told(&d, "no reports");
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(200).cloned().collect::<Vec<_>>().join("\n"));
}

/// The button a page is about is always in the same corner, and equally high.
#[test]
fn the_main_button_stays_where_it_is() {
    let mut wrong = Vec::new();
    for (size, screen) in windows().into_iter().take(2) {
        let (look, sizes) = ours(GameId::S4);
        let mut d = Desk::wearing(worn(look, sizes), "de", screen, sample::original(GameId::S4));
        let mut first: Option<Rect> = None;
        for (kind, button) in [("maps", "take"), ("generator", "take"), ("map-key", "take"), ("free", "begin")] {
            d.show(kind);
            let Some(r) = d.ui.rect(id(button)) else {
                wrong.push(format!("{size} {kind}: no button"));
                continue;
            };
            let known = *first.get_or_insert(r);
            if [r.x - known.x, r.y - known.y, r.bottom() - known.bottom()].iter().any(|f| f.abs() > FAR) {
                wrong.push(format!("{size} {kind}: {r:?} instead of {known:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// In our menus for the games each entry of the first page has one place, whatever game it is, and an empty one where a game
/// has no such entry. "Single player" opens another list from the same edge on, and the way back is where the way out was (on
/// a small screen where the way to another game was). Else another button is under the pointer than the one somebody meant to
/// press.
#[test]
fn entries_stay_where_they_are() {
    const FIRST: [&str; 9] = ["tutorial", "single", "online", "saves", "editor", "options", "games", "quit", "which-version"];
    let worlds = [("full", sample::original as fn(GameId) -> World), ("new", |g| World { last: None, saves: Vec::new(), ..sample::original(g) })];
    let wrong = every_size(|size, screen| {
        let mut out = Vec::new();
        for ((name, world), language) in worlds.iter().flat_map(|w| ["de", "en", "ru"].map(|l| (w, l))) {
            let mut known: Vec<Option<Rect>> = vec![None; FIRST.len()];
            for game in [GameId::S4, GameId::S3, GameId::S2, GameId::S1] {
                let skin: Rc<dyn Skin> = Rc::new(Glass::new(game, Path::new(""), "en"));
                let mut d = Desk::wearing(worn(skin, Vec::new()), language, screen, world(game));
                // (the ways away are mere words: they begin at the same place, or end there)
                let far = |entry: &str, a: &Rect, b: &Rect| {
                    let along = match entry {
                        "games" | "back" => (a.x - b.x).abs(),
                        "quit" => (a.right() - b.right()).abs(),
                        // (a list that is longer than its room has a bar beside it)
                        _ => (a.x - b.x).abs().max((a.w - b.w).abs() - 50.0),
                    };
                    along.max((a.y - b.y).abs()) > 1.5
                };
                d.show("start");
                // (where there is no room beside them the last match is one more entry above the quiet ones, in a game that has one)
                let more = d.ui.rect(id("continue")).zip(d.ui.rect(id("options"))).is_some_and(|(c, o)| c.x < o.right());
                let mut apart = vec![None; FIRST.len()];
                for (known, entry) in (if more { &mut apart } else { &mut known }).iter_mut().zip(FIRST) {
                    let Some(r) = d.ui.rect(id(entry)) else { continue };
                    match known {
                        Some(k) if far(entry, k, &r) => out.push(format!("{game:?} {name} {size} {language} {entry}: {k:?} and {r:?}")),
                        Some(_) => {}
                        None => *known = Some(r),
                    }
                }
                let seen = if more { &apart } else { &known };
                // (in the frame of a large window the way out has a line of its own below all others)
                let framed = seen[6].zip(seen[7]).is_some_and(|(games, quit)| quit.y > games.y + 1.0);
                let [top, away, version] = if framed { [seen[1], seen[7], seen[8]] } else { [seen[0], seen[6], seen[8]] };
                d.show("single");
                for (first, other) in [(top, "campaigns"), (away, "back"), (version, "which-version")] {
                    match (first, d.ui.rect(id(other))) {
                        (Some(a), Some(b)) if !far(other, &a, &b) => {}
                        (a, b) => out.push(format!("{game:?} {name} {size} {language} {other}: {a:?} and {b:?}")),
                    }
                }
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{} times:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

/// The version stands in the lower left corner whatever there is to read, and what somebody has to read stands beside it, not over an entry.
#[test]
fn the_version_is_always_there() {
    let new = |g| World { update_came: true, update: wusel_menu::world::Update::There("9.9.9".into()), version: "0.5.1".into(), ..sample::original(g) };
    let old = |g| World { version: "0.5.1".into(), ..sample::original(g) };
    let wrong = every_size(|size, screen| {
        let mut out = Vec::new();
        for (game, language) in [GameId::S4, GameId::S2].into_iter().flat_map(|g| ["de", "ru"].map(|l| (g, l))) {
            let mut at = Vec::new();
            for world in [old(game), new(game)] {
                let skin: Rc<dyn Skin> = Rc::new(Glass::new(game, Path::new(""), "en"));
                let mut d = Desk::wearing(worn(skin, Vec::new()), language, screen, world);
                d.show("start");
                at.push(d.ui.rect(id("which-version")).map(|r| (r.right(), r.y)));
                let news = d.ui.rect(id("news"));
                let entries = ["tutorial", "single", "online", "saves", "editor", "options", "games", "quit", "which-version"];
                for r in entries.iter().filter_map(|e| Some((e, d.ui.rect(id(e))?))) {
                    if news.is_some_and(|n| n.x < r.1.right() - 1.0 && r.1.x < n.right() - 1.0 && n.y < r.1.bottom() - 1.0 && r.1.y < n.bottom() - 1.0) {
                        out.push(format!("{game:?} {size} {language}: the news lie over {}", r.0));
                    }
                }
            }
            if at.iter().any(Option::is_none) {
                out.push(format!("{game:?} {size} {language}: {at:?}"));
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{} times:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

/// What somebody goes through in the menu of a game. Not among them, for a reason: the first page and
/// what lies behind its entries ("start", "single"), whose name is the large one of the game and which
/// has no frame; and the page about the installed games ("files"), which is the first one ever seen and
/// has letters of its own size. On a phone the help has its sides where the name would be, so that more
/// of its list is seen: it is left out there.
const WALK: [&str; 16] = [
    "maps", "generator", "map-key", "free", "saves", "replays", "campaigns", "campaign", "options", "presets", "controls", "online", "honours", "players", "help", "credits",
];

/// From one page of a game's menu to the next the frame, the way back, the name and the first line below
/// it stay where they are.
#[test]
fn the_frame_stays_from_page_to_page() {
    let phone = desk::screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    let mut wrong = Vec::new();
    for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4, GameId::Wl] {
        let (look, sizes) = ours(game);
        for (size, screen) in [("desktop", wusel_ui::screen::Screen::new(1920.0, 1080.0)), ("phone", phone)] {
            let mut first: Option<Vec<(&str, f32)>> = None;
            for kind in WALK.into_iter().filter(|k| *k != "help" || size != "phone") {
                // (no match is open: over one the help is a smaller window)
                let world = World { only: Some(game), lookup: None, ..sample::original(game) };
                let mut d = Desk::wearing(worn(look.clone(), sizes.clone()), "de", screen, world);
                d.show(kind);
                let title = d.menu.shown().title.to_string();
                let boxes = d.ui.boxes();
                let of = |what: &str| boxes.iter().find(|b| b.0 == what).map(|b| b.1);
                let (Some(frame), Some(name), Some(back)) = (of("Panel"), of(&format!("Title {title:?}")), d.ui.rect(wusel_ui::page::BACK)) else {
                    wrong.push(format!("{game:?} {size} {kind}: no frame, name ({title}) or way back"));
                    continue;
                };
                let under = name.bottom().max(back.bottom());
                let all = boxes.iter().map(|b| b.1).chain(d.ui.places().into_iter().map(|p| p.1));
                let below = all.map(|r| r.y).filter(|y| *y >= under - 1.0).fold(f32::INFINITY, f32::min);
                let now = vec![
                    ("frame left", frame.x), ("frame top", frame.y), ("frame right", frame.right()), ("frame bottom", frame.bottom()),
                    ("back left", back.x), ("back top", back.y), ("back bottom", back.bottom()),
                    ("name left", name.x), ("name top", name.y), ("name bottom", name.bottom()),
                    ("first line", below),
                ];
                let before = first.get_or_insert_with(|| now.clone());
                let moved: Vec<String> = before.iter().zip(&now).filter(|(a, b)| (a.1 - b.1).abs() > FAR).map(|(a, b)| format!("{} {} instead of {}", a.0, b.1, a.1)).collect();
                if !moved.is_empty() {
                    wrong.push(format!("{game:?} {size} {kind}: {}", moved.join(", ")));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} pages move:\n{}", wrong.len(), wrong.join("\n"));
}
