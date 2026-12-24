// SPDX-License-Identifier: GPL-3.0-or-later
//! All pages of the menu in this skin, with a lot of data, with nearly none,
//! and in a room with guests, on every screen: nothing is cut or forgotten,
//! everything can be reached.

#[path = "../../wusel-ui/examples/pages/app.rs"]
#[allow(dead_code)]
mod app;
#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../examples/pictures/real.rs"]
#[allow(dead_code)]
mod real;
#[path = "../../wusel-ui/examples/pages/words.rs"]
#[allow(dead_code)]
mod words;

use desk::screens;
use real::Desk;
use std::time::{Duration, Instant};
use wusel_input::device::PadButton as B;
use wusel_match::setup::Device;
use wusel_menu::{KINDS, sample, usual, world::{Local, World}};
use wusel_ui::{node::id, screen::Screen};

const WORLDS: [(&str, fn() -> World); 3] = [("full", sample::full), ("empty", sample::empty), ("room", sample::room_world)];
const LANGUAGES: [&str; 4] = ["en", "de", "ru", "zh-Hans"];

fn kinds(world: &str) -> Vec<&'static str> {
    KINDS.into_iter().filter(|k| *k != "mind" && (world != "room" || ["free", "people"].contains(k))).collect()
}

/// One thread per size, one page after the other.
fn everywhere(worlds: &[&str], languages: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for (world, make) in WORLDS.iter().filter(|w| worlds.contains(&w.0)) {
                    for language in languages {
                        let mut d = Desk::new(None, language, screen, make());
                        d.plug_pad(1);
                        for kind in kinds(world) {
                            d.show(kind);
                            out.extend(check(&mut d, kind).into_iter().map(|p| format!("{kind} {world} {size} {language}: {p}")));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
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
    everywhere(&["full"], &LANGUAGES, |d, _| whole(d));
}

#[test]
fn nothing_is_cut_where_there_is_nothing() {
    everywhere(&["empty"], &LANGUAGES, |d, _| whole(d));
}

#[test]
fn nothing_is_cut_in_a_room() {
    everywhere(&["room"], &LANGUAGES, |d, _| whole(d));
}

#[test]
fn everything_can_be_reached_with_a_stick() {
    everywhere(&["full", "empty", "room"], &["de", "zh-Hans"], |d, _| {
        d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")).collect()
    });
}

/// Every part of every page is there or behind a button.
#[test]
fn nothing_is_forgotten() {
    everywhere(&["full", "empty", "room"], &["de"], |d, kind| {
        if kind == "files" {
            // (the same in all looks, see `wusel_menu::first`)
            return Vec::new();
        }
        let all = d.menu.shown();
        let Some(n) = d.skin.arrange(&all, &d.ui.room()) else { return vec!["not arranged".into()] };
        usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}")).collect()
    });
}

/// So many people at this screen, with names of one letter and of twenty: each
/// of them has a place on the start page, and nothing else moves for that.
#[test]
fn everybody_has_a_place() {
    const NAMES: [[&str; 3]; 2] = [["A", "Bo", "Eva"], ["Maximiliane Wasserma", "Bartholomaeus Schmid", "Wolkenschiebermeiste"]];
    let wrong: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = screens()
            .into_iter()
            .map(|(size, screen)| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    for language in LANGUAGES {
                        let mut stones = None;
                        for (long, names) in NAMES.iter().enumerate() {
                            for many in [1usize, 2, 4, 5, 8, 12] {
                                let mut world = sample::full();
                                let device = |n| if n == 0 { Device::Mouse } else { Device::Controller };
                                world.people = (0..many).map(|n| Local { seat: n, name: names[n % 3].into(), device: device(n) }).collect();
                                let mut d = Desk::new(None, language, screen, world);
                                d.show("start");
                                let at = format!("{size} {language}, {many} people{}", if long > 0 { " with long names" } else { "" });
                                out.extend(whole(&mut d).into_iter().map(|p| format!("{at}: {p}")));
                                // the stones stay where they are
                                let now = ["continue", "options"].map(|n| d.at(n));
                                if *stones.get_or_insert(now) != now {
                                    out.push(format!("{at}: the page has moved"));
                                }
                            }
                        }
                    }
                    out
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

/// Whatever is pressed, on pages and sheets.
#[test]
fn a_walk_by_chance() {
    everywhere(&["full", "room"], &["de"], |d, kind| {
        let mut n = kind.len() as u64 * 7919;
        let mut out: Vec<String> = Vec::new();
        for step in 0..60 {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let b = [B::Down, B::Right, B::Up, B::Left, B::South, B::South, B::Down, B::North, B::RightBumper, B::East][(n >> 33) as usize % 10];
            d.push(1, b);
            if step % 12 == 11 {
                d.wait(0.5);
                out.extend(d.ui.problems().into_iter().map(|p| format!("then on {}: {p}", d.menu.page())));
            }
        }
        out.dedup();
        out
    });
}

/// Laid out and painted again, as after every change.
#[test]
fn a_page_takes_less_than_a_millisecond() {
    if cfg!(debug_assertions) {
        return;
    }
    let mut slow = Vec::new();
    for kind in kinds("full") {
        let mut d = Desk::new(None, "en", Screen::new(1920.0, 1080.0), sample::full());
        d.show(kind);
        let page = d.menu.shown();
        let mut best = Duration::MAX;
        for _ in 0..30 {
            d.ui.set(kind, page.clone());
            d.now += 1.0;
            let t = Instant::now();
            d.ui.tick(d.now);
            d.ui.paint(d.now);
            best = best.min(t.elapsed());
        }
        println!("{kind}: {best:.0?}");
        if best >= Duration::from_millis(1) {
            slow.push(format!("{kind}: {best:.0?}"));
        }
    }
    assert!(slow.is_empty(), "{slow:?}");
}
