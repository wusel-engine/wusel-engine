// SPDX-License-Identifier: GPL-3.0-or-later
//! All pages of the menu in this skin, with a lot of data, with nearly none,
//! and in a room with guests, on every screen: nothing is cut or forgotten,
//! everything can be reached.

use crate::{desk, real, worked::worked};
use desk::every_size;
use real::Desk;
use std::{
    collections::HashSet,
    rc::Rc,
    time::Duration,
};
use wusel_input::device::PadButton as B;
use wusel_menu::{KINDS, sample, usual, world::World};
use wusel_skin_oak::pieces;
use wusel_ui::{
    draw::{Cmd, Pic},
    node::id,
    page::BACK,
    screen::Screen,
    skin::Plain,
};

/// Built without optimization: it is slow then, and the tests make allowances for it.
const SLOW: bool = cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none();

const WORLDS: [(&str, fn() -> World); 4] = [("full", sample::full), ("empty", sample::empty), ("room", sample::room_world), ("first", first)];

/// Somebody comes for the first time, and there are two games.
fn first() -> World {
    sample::first("found")
}
const LANGUAGES: [&str; 7] = ["en", "de", "fr", "es", "ru", "zh-Hans", "pl"];

fn kinds(world: &str) -> Vec<&'static str> {
    let of = |k: &&str| match world {
        "room" => ["free", "people"].contains(k),
        "first" => ["files", "welcome", "games"].contains(k),
        _ => *k != "mind",
    };
    KINDS.into_iter().filter(of).collect()
}

/// Every size, one page after the other.
fn everywhere(worlds: &[&str], languages: &[&str], check: impl Fn(&mut Desk, &str) -> Vec<String> + Sync) {
    let wrong = every_size(|size, screen| {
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
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(if std::env::var_os("ALL").is_some() { usize::MAX } else { 60 }).cloned().collect::<Vec<_>>().join("\n"));
}

/// A page is whole, a stick gets everywhere on it, and every part of it is there or behind a
/// button: it is built once for all of that, which takes longer than looking.
fn all_of_it(d: &mut Desk, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    let language = d.ui.language.clone();
    if ["de", "zh-Hans"].contains(&language.as_str()) {
        out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")));
    }
    // (these are the same in all looks, see `wusel_menu::first` and `wusel_menu::before`)
    let all = d.menu.shown();
    if language == "de" && kind != "files" && !wusel_menu::before::is(&all.kind) {
        match d.skin.arrange(&all, &d.ui.room()) {
            Some(n) => out.extend(usual::forgotten(&all, &n).into_iter().map(|s| format!("forgets {s}"))),
            None => out.push("not arranged".into()),
        }
    }
    out.extend(whole(d));
    out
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
    let least = screen.least();
    out.extend(d.ui.texts().iter().filter(|t| t.size + 0.5 < least).map(|t| format!("small text: {:?} {}", t.text, t.size)));
    out.dedup();
    out
}

/// The first line of the help stays one: the button for a report stands beside the one that closes it.
#[test]
fn the_help_begins_with_one_line() {
    let wrong = every_size(|size, screen| {
        let mut out = Vec::new();
        for language in LANGUAGES {
            let mut d = Desk::new(None, language, screen, sample::full());
            d.plug_pad(1);
            d.show("help");
            let (report, close) = (d.ui.rect(id("report")).unwrap(), d.ui.rect(BACK).unwrap());
            if (report.center().1 - close.center().1).abs() > report.h / 2.0 || close.x < report.x + report.w {
                out.push(format!("{size} {language}: {report:?} {close:?}"));
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn nothing_is_cut_where_there_is_much() {
    everywhere(&["full"], &LANGUAGES, all_of_it);
}

#[test]
fn nothing_is_cut_where_there_is_nothing() {
    everywhere(&["empty"], &LANGUAGES, all_of_it);
}

#[test]
fn nothing_is_cut_on_the_first_day() {
    everywhere(&["first"], &LANGUAGES, all_of_it);
}

#[test]
fn nothing_is_cut_in_a_room() {
    everywhere(&["room"], &LANGUAGES, all_of_it);
}

/// Only what the toolkit has painted comes to the card: nothing may be seen that
/// only `alive` names.
#[test]
fn what_moves_is_on_the_page() {
    everywhere(&["full"], &["en"], |d, _| {
        let now = d.now;
        let page = d.ui.paint(now).list.clone();
        let there: HashSet<Pic> = page.pictures().collect();
        let mut out = Vec::new();
        for hour in [12.0, 22.0] {
            let mut l = page.clone();
            l.hour = hour;
            d.skin.alive(&mut l, now, false);
            out.extend(l.pictures().filter(|p| !there.contains(p)).map(|p| format!("{p:?} is not on the card at {hour}")));
        }
        out.dedup();
        out
    });
}

/// The middle of a board is never pressed to less than half its size in one
/// direction: it would be drawn from a smaller picture, blurred and beside its
/// ends.
#[test]
fn no_board_is_squeezed() {
    everywhere(&["full"], &["en"], |d, _| {
        let now = d.now;
        let mut out = Vec::new();
        for c in &d.ui.paint(now).list.cmds {
            let Cmd::Nine { pic, at, edge, scale, tile, .. } = c else { continue };
            let Some(p) = pieces::all().iter().find(|p| id(&pieces::picture(p.name)) == *pic) else {
                out.push(format!("{pic:?} is none of ours"));
                continue;
            };
            let (w, h) = (p.outer().0 * p.scale, p.outer().1 * p.scale);
            let k = scale.min(at.w / (edge.left + edge.right).max(1.0)).min(at.h / (edge.top + edge.bottom).max(1.0));
            let (x, y) = ((at.w - (edge.left + edge.right) * k) / (w - edge.left - edge.right), (at.h - (edge.top + edge.bottom) * k) / (h - edge.top - edge.bottom));
            if ["groove", "brass", "field"].contains(&p.name) {
                continue; // the same all along
            }
            // (along the grain the wood is cut, not pressed)
            for (part, cut, way) in [(x, tile.x, "across"), (y, tile.y, "down")] {
                if !cut && part < 0.4 * k {
                    out.push(format!("{} at {at:?} is pressed to {:.2} {way}", p.name, part / k));
                }
            }
        }
        out
    });
}

/// Goods between two houses of a chain stand on narrow boards: none of them may be cut.
#[test]
fn goods_of_the_chains_are_whole() {
    let goods = std::sync::atomic::AtomicUsize::new(0);
    let wrong = every_size(|size, screen| {
        let mut d = Desk::new(None, "de", screen, sample::full());
        d.show("chains");
        let now = d.now;
        let mut out = Vec::new();
        for c in &d.ui.paint(now).list.cmds {
            let Cmd::Picture { pic, at, .. } = c else { continue };
            let what = d.menu.picture(*pic).map(|p| format!("{p:?}")).unwrap_or_default();
            if !what.contains(", Good, ") {
                continue;
            }
            goods.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if at.w < at.h * 0.9 {
                out.push(format!("{size}: {what} at {at:?}"));
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(goods.into_inner() > 0, "no goods are to be seen");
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
            // (the menu of an original game never has this look)
            if d.menu.world.only.is_some() {
                break;
            }
            if step % 12 == 11 {
                d.wait(0.5);
                let wrong = d.ui.problems();
                if !wrong.is_empty() && std::env::var_os("ALL").is_some() {
                    let texts: Vec<String> = d.ui.texts().iter().map(|t| format!("{:?} {}", t.text, t.at.y)).collect();
                    out.push(format!("on {}: {}", d.menu.page(), texts.join(", ")));
                }
                out.extend(wrong.into_iter().map(|p| format!("then on {}: {p}", d.menu.page())));
            }
        }
        out.dedup();
        out
    });
}

/// Laid out and painted again, as after every change. The same page in a skin without anything
/// takes its turns in the same moments: where much else runs both are slow, and then only a page
/// is too slow that takes much longer than that one.
#[test]
fn a_page_takes_less_than_a_millisecond() {
    if SLOW {
        return;
    }
    const ENOUGH: Duration = Duration::from_millis(1);
    let mut slow = Vec::new();
    for kind in kinds("full") {
        let screen = Screen::new(1920.0, 1080.0);
        let mut both = [Desk::new(None, "en", screen, sample::full()), Desk::new(Some(Rc::new(Plain::default())), "en", screen, sample::full())];
        both.iter_mut().for_each(|d| d.show(kind));
        let pages = both.each_ref().map(|d| d.menu.shown());
        let mut best = [Duration::MAX; 2];
        for n in 0..300 {
            // (thirty tries may all meet a busy moment)
            if n >= 30 {
                if best[0] < ENOUGH {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            for ((d, page), best) in both.iter_mut().zip(&pages).zip(&mut best) {
                d.ui.set(kind, page.clone());
                d.now += 1.0;
                let t = worked();
                d.ui.tick(d.now);
                d.ui.paint(d.now);
                *best = (worked() - t).min(*best);
            }
        }
        let [own, plain] = best;
        println!("{kind}: {own:.0?}, {plain:.0?} in a skin without anything");
        if own >= ENOUGH.max((plain * 3 / 2).min(ENOUGH * 3)) {
            slow.push(format!("{kind}: {own:.0?}, {plain:.0?} in a skin without anything"));
        }
    }
    assert!(slow.is_empty(), "{slow:?}");
}

/// While somebody turns the settings of a new map all of it is seen.
#[test]
fn a_new_map_stays_in_sight() {
    let mut wrong = Vec::new();
    for (w, h) in [(1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
        for language in ["en", "de"] {
            let mut d = Desk::new(None, language, Screen::new(w, h), sample::maps_world());
            for page in sample::MAP_PAGES {
                sample::open_maps(&mut d.menu, &mut d.ui, page);
                d.wait(1.0);
                let seen = sample::map_seen(&d.menu, d.ui.paint(d.now).list);
                if !seen.is_some_and(|(part, at)| part > 0.98 && at.h > h * 0.09) {
                    wrong.push(format!("{page:?} {w} × {h} {language}: {seen:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
