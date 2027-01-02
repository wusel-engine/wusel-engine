// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures of all pages of our menu as each game shows it, with the names from the player's own
//! copies (`WUSEL_DATA`, `WUSEL_DATA_S1` …): `cargo run --release --example pictures -- <folder>
//! [filter …]`. Only pictures whose name contains all filters are written (`a+b`: one of them).
//! `s4-menu-…` are the pages with a made-up world, `s4-empty-…` with nearly nothing in it,
//! `s4-guests-…` with the other games in it, `s4-room-…` a match with other people, `s4-first-…` the first day, `s4-sheet-…` what lies over a page.
//! `s4-match-…` are the windows over a match of Settlers IV with our own interface, for 24 players: they need no files of it.
//! `OWN=1` writes the pictures of the look itself, too. `OFF=<option>` switches an option off, such as `widelands`.

#[allow(dead_code)]
mod desk;
mod studio;
mod windows;

use desk::{Desk, LANGUAGES, screens};
use std::{error::Error, fs, path::{Path, PathBuf}};
use studio::Studio;
use wusel_gpu::shot::save;
use wusel_input::device::PadButton;
use wusel_match::GameId;
use wusel_menu::{KINDS, sample, world::tag};
use wusel_skin_glass::GAMES;
use wusel_ui::node::id;

/// Sheets that lie over a page.
const SHEETS: [&str; 6] = ["seat", "tribe", "rename", "behind", "support", "leave"];

/// A page of the menu, once everything on it is there.
fn shoot(s: &mut Studio, d: &mut Desk, to: &Path) -> Result<(), Box<dyn Error>> {
    d.wait(1.0);
    let i = s.shoot(d)?;
    save(to, (i.w, i.h), &i.rgba)?;
    println!("{}", to.file_stem().unwrap_or_default().display());
    if d.ui.rect(id("all of it")).is_some() {
        println!("    higher than the screen");
    }
    d.ui.problems().iter().for_each(|p| println!("    {p}"));
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    let filter: Vec<String> = args.collect();
    fs::create_dir_all(&out)?;
    let mut s = Studio::new()?;
    let wanted = |name: &str| filter.iter().all(|f| f.split('+').any(|f| name.contains(f)));
    for (language, (size, screen), window) in LANGUAGES.iter().flat_map(|l| screens().into_iter().flat_map(move |s| windows::WINDOWS.map(|w| (*l, s, w)))) {
        let name = format!("s4-match-{window}-{size}-{language}");
        if wanted(&name) {
            s.clear();
            s.dress(GameId::S4, Path::new(""), language);
            shoot(&mut s, &mut windows::open(window, language, screen), &out.join(format!("{name}.png")))?;
        }
    }
    for game in GAMES {
        let Some(folder) = desk::folder(game) else {
            println!("no files of {game:?}");
            continue;
        };
        s.clear();
        let start = std::time::Instant::now();
        for (name, i) in s.dress(game, &folder, "en") {
            if std::env::var_os("OWN").is_some() {
                save(&out.join(format!("own-{name}.png")), (i.w, i.h), &i.rgba)?;
            }
        }
        println!("{game:?}: its pictures were ready in {:.0?}", start.elapsed());
        let mut loaded = "en";
        for language in LANGUAGES {
            for (size, screen) in screens() {
                for input in ["mouse", "pad"] {
                    let kinds = KINDS.iter().flat_map(|k| [("menu", *k), ("empty", *k)]);
                    let kinds = kinds.chain(["games", "start", "campaigns", "maps", "free"].map(|k| ("guests", k)));
                    let kinds = kinds.chain(["free", "people"].map(|k| ("room", k))).chain(["files", "welcome", "games"].map(|k| ("first", k)));
                    let kinds = kinds.chain(["options", "preset", "presets"].map(|k| ("many", k)));
                    let kinds = kinds.chain(["single", "random", "dials"].map(|k| ("menu", k)));
                    for (world, page) in kinds.chain(SHEETS.map(|k| ("sheet", k))) {
                        let name = format!("{}-{world}-{page}-{size}-{language}-{input}", tag(game));
                        // that one opens only from within another page
                        if page == "mind" || !wanted(&name) {
                            continue;
                        }
                        // (some have words on them)
                        if loaded != language {
                            loaded = language;
                            s.dress(game, &folder, language);
                        }
                        let mut d = Desk::new(game, &folder, language, screen, world_of(world, game));
                        d.plug_pad(1);
                        if world == "sheet" {
                            sheet(&mut d, page);
                        } else {
                            d.show(page);
                        }
                        if input == "pad" {
                            d.push(1, PadButton::Down);
                        }
                        shoot(&mut s, &mut d, &out.join(format!("{name}.png")))?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn world_of(name: &str, game: GameId) -> wusel_menu::world::World {
    let world = match name {
        "empty" => sample::empty(),
        "first" => sample::first("found"),
        "room" => sample::room_world(),
        "many" => sample::many(),
        "guests" => desk::with_guests(game),
        _ => sample::original(game),
    };
    let mut world = wusel_menu::world::World { only: Some(game), ..world };
    let off = std::env::var("OFF").unwrap_or_default();
    world.options.iter_mut().filter(|o| o.key == off).for_each(|o| o.value = 0);
    world
}

/// Something that lies over a page.
fn sheet(d: &mut Desk, which: &str) {
    let (page, what) = match which {
        "seat" => ("free", "who:4"),
        "tribe" => ("free", "tribe:1"),
        "behind" => ("free", "behind:rules"),
        "support" => ("start", "behind:support"),
        // (the others of a savegame, "rename" and "delete")
        _ => ("saves", "behind:save-rest"),
    };
    d.show(page);
    d.ui.focus(0, what, 0);
    let then = (what == "behind:save-rest").then_some(if which == "rename" { "rename" } else { "delete" });
    for what in std::iter::once(what).chain(then) {
        d.wait(0.4);
        if let Some(at) = d.at(what) {
            d.click_at(at);
        }
    }
    d.wait(0.6);
}
