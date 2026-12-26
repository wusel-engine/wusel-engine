// SPDX-License-Identifier: GPL-3.0-or-later

//! The table with the game's pictures: other states, pages, sizes, seats.

use crate::common;
use common::*;
use wusel_input::device::PadButton;
use wusel_play_s3::letters::News;
use wusel_play_s3::options::{Language, Options};
use wusel_play_s3::{Files, Guise, Mode, Out, Seat, trial};
use wusel_players::{ranges::Show as Rings, signs, sites::Palette};
use wusel_s3::battle;
use wusel_s3::command::Command;
use wusel_s3::geo::{Pos, rings};
use wusel_s3::ground::Ground;
use wusel_s3::kinds::{BuildingKind, MovableKind, People, Priority};
use wusel_s3::state::{Options as Rules, State};
use wusel_ui_s3::game::{Action, Counted, Game as _, Selection};
use wusel_ui_s3::item::Act;
use wusel_ui_s3::kinds::House;
use wusel_ui_s3::pages::{Mode as Aim, Page};
use wusel_view_s3::scene::{EXPLORED, UNEXPLORED};

const SIZE: (i32, i32) = (230, 180);

fn meadow() -> State {
    trial::meadow(SIZE, &[People::Roman, People::Egyptian, People::Asian, People::Amazon], Rules::default())
}

/// A settlement after some minutes.
fn settlement(minutes: u32, war: usize) -> State {
    let mut state = meadow();
    let mut builders = trial::Builders::new(&mut state, war);
    while state.now < minutes * 60_000 {
        builders.go_on(&mut state);
        state.step();
    }
    state.take_notices();
    state
}

fn desk(state: State, seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Option<Desk> {
    let folder = folder()?;
    Some(Desk::new(gpu()?, folder, state, seats, options, size))
}

/// The part of a picture that belongs to a seat, or a part of that.
fn cut(pixels: &[u8], width: u32, [x, y, w, h]: [u32; 4]) -> Vec<[u8; 3]> {
    let at = |x: u32, y: u32| ((y * width + x) * 4) as usize;
    let rows = y..y + h;
    rows.flat_map(|y| (x..x + w).map(move |x| at(x, y))).map(|i| [pixels[i], pixels[i + 1], pixels[i + 2]]).collect()
}

/// After a savegame was loaded, everything looks as if it had always been so.
#[test]
fn another_state() {
    let size = (1600, 450);
    let seats = [Some(0), None];
    let Some(mut desk) = desk(settlement(4, 0), &seats, Options::recommended(), size) else { return };
    let saved = desk.state.save();
    desk.play(60);
    desk.table.place_mut(0).show(Page::Stock);
    let chosen = desk.state.movables.iter().find(|m| m.player == 0 && m.visible).unwrap().id;
    let state = desk.state.clone();
    desk.table.place_mut(0).me.selection.choose(&state, vec![chosen], false);
    desk.wait(0.5);
    desk.draw("before");

    desk.state = State::load(&saved).unwrap();
    desk.table.reset(&desk.state);
    let fresh = Desk::new(gpu().unwrap(), folder().unwrap(), desk.state.clone(), &seats, Options::recommended(), size);
    for viewer in 0..2 {
        let (a, b) = (&desk.table.shared().viewers[viewer].eyes, &fresh.table.shared().viewers[viewer].eyes);
        let (a, b) = (&a.scene.land, &b.scene.land);
        assert!(a.fog == b.fog && a.heights == b.heights && a.landscape == b.landscape && a.owner == b.owner, "viewer {viewer}");
    }
    // It goes on with the page that was open.
    desk.wait(1.0);
    assert_eq!(desk.table.place(0).ui.page(), Some(Page::Stock));
    desk.draw("after");

    // Another match altogether: things that pages are about are not there.
    desk.state = trial::meadow((130, 110), &[People::Asian], Rules::default());
    desk.table.reset(&desk.state);
    desk.wait(1.0);
    assert!(desk.table.place(0).me.selection.is_empty());
    let land = &desk.table.shared().viewers[desk.table.place(0).me.viewer].eyes.scene.land;
    assert_eq!((land.width, land.height), (130, 110));
    desk.draw("other");
}

/// A state older than the last: the client forgot to tell.
#[test]
fn an_older_state() {
    let Some(mut desk) = desk(settlement(2, 0), &[Some(0)], Options::vanilla(), (800, 600)) else { return };
    let old = desk.state.clone();
    desk.play(60);
    desk.state = old;
    // The table compares the land little by little: what has just changed may come later.
    desk.wait(1.0);
    let owners = |desk: &Desk| -> Vec<Option<u8>> {
        let ground = desk.state.land().unwrap();
        let points = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| Pos::new(x, y)));
        points.map(|p| ground.owner(p)).collect()
    };
    let before = owners(&desk);
    desk.wait(2.5);
    let now = owners(&desk);
    let other = Desk::new(gpu().unwrap(), folder().unwrap(), desk.state.clone(), &[Some(0)], Options::vanilla(), (800, 600));
    let land = |desk: &Desk| desk.table.shared().viewers[0].eyes.scene.land.clone();
    let (seen, a, b) = (land(&desk).fog, land(&desk).owner, land(&other).owner);
    let differ: Vec<_> = (0..a.len()).filter(|&i| seen[i] > EXPLORED && before[i] == now[i] && a[i] != b[i]).map(|i| (i % SIZE.0 as usize, i / SIZE.0 as usize, a[i], b[i])).collect();
    assert!(differ.is_empty(), "{} points: {:?}", differ.len(), &differ[..differ.len().min(9)]);
}

/// Messages and numbers go into a savegame and come back.
#[test]
fn memory() {
    let options = Options::recommended();
    let Some(mut desk) = desk(settlement(0, 60), &[Some(0), Some(1)], options.clone(), (1600, 450)) else { return };
    let mut builders = trial::Builders::default();
    builders.is_war = true;
    let letters = |desk: &Desk, player: usize| desk.table.shared().desks[player].letters.list().to_vec();
    let fights = |desk: &Desk| (0..2).filter(|&p| letters(desk, p).iter().any(|l| l.news == News::Attacked)).count();
    for _ in 0..1200 {
        for _ in 0..10 {
            builders.go_on(&mut desk.state);
            desk.state.step();
        }
        desk.news.extend(desk.state.take_notices());
        desk.frame();
        if fights(&desk) == 2 {
            break;
        }
    }
    assert_eq!(fights(&desk), 2, "a war without a message");
    desk.draw("war");
    let memory = desk.table.memory();
    assert_eq!(memory.len(), 2);
    let state = State::load(&desk.state.save()).unwrap();
    let mut other = Desk::new(gpu().unwrap(), folder().unwrap(), state, &[Some(0), Some(1)], options, (1600, 450));
    other.table.remember(&other.state, &memory);
    for player in 0..2 {
        assert_eq!(format!("{:?}", letters(&desk, player)), format!("{:?}", letters(&other, player)));
    }
    assert_eq!(other.table.memory(), memory);
    other.table.remember(&other.state, &[(0, "{nonsense\nmade x".into()), (99, String::new())]);
    other.frame();
}

/// Every page opens and draws, on a desk and in a small view.
#[test]
fn all_pages() {
    let state = settlement(20, 0);
    use Page::*;
    let mut pages: Vec<Page> = Page::TABS.iter().flatten().copied().collect();
    pages.extend([Selected, Crush, Message, Players, System, Quit, Saves, Settings, Letters, Map, End]);
    // Each kind of building, and each kind of unit.
    let mut houses: Vec<_> = state.buildings.iter().filter(|b| b.player < 3).map(|b| (b.player, b.kind, b.is_finished(), b.id)).collect();
    houses.sort_by_key(|h| (h.1, h.2));
    houses.dedup_by_key(|h| (h.1, h.2));
    println!("{} pages, {} buildings", pages.len(), houses.len());
    assert!(houses.len() >= 15);
    std::thread::scope(|s| {
        for (seats, size) in [(1, (1280, 720)), (12, (1920, 1080))] {
            let (state, pages, houses) = (&state, &pages, &houses);
            s.spawn(move || {
                let players: Vec<_> = (0..seats).map(|i| (i % 4 != 3).then_some((i % 4) as u8)).collect();
                let Some(mut desk) = desk(state.clone(), &players, Options::recommended(), size) else { return };
                for (i, &page) in pages.iter().enumerate() {
                    (0..seats).for_each(|seat| desk.table.place_mut(seat).show(page));
                    desk.frame();
                    let pixels = desk.draw(&format!("page-{seats}-{i:02}"));
                    assert_eq!(pixels.len(), (size.0 * size.1 * 4) as usize);
                }
                for (i, &(player, kind, _, id)) in houses.iter().enumerate() {
                    for seat in 0..seats {
                        if desk.table.place(seat).me.seat.player == Some(player) {
                            let place = desk.table.place_mut(seat);
                            place.me.selection.choose_building(id);
                            place.show(Selected);
                        }
                    }
                    desk.frame();
                    if seats == 1 && player == 0 {
                        assert_eq!(desk.table.place(0).ui.page(), Some(Selected), "{kind:?}");
                    }
                    if seats == 1 || i % 4 == 0 {
                        desk.draw(&format!("house-{seats}-{i:02}-{}", kind.name()));
                    }
                }
            });
        }
    });
}

/// Pages of units: soldiers, specialists, mages, ships, donkeys.
#[test]
fn units() {
    // (without a war, in which all of them may fall)
    let mut state = settlement(2, 0);
    use MovableKind::*;
    for kind in [Pioneer, Geologist, Thief] {
        trial::train(&mut state, 0, kind, 2);
    }
    let Some(mut desk) = desk(state, &[Some(0)], Options::recommended(), (1024, 768)) else { return };
    desk.wait(0.5);
    let own: Vec<_> = desk.state.movables.iter().filter(|m| m.player == 0 && m.visible && m.kind.is_controllable()).collect();
    let mut groups: Vec<Vec<_>> = vec![own.iter().map(|m| m.id).collect()];
    for kind in [Pioneer, Geologist, Thief] {
        let some: Vec<_> = own.iter().filter(|m| m.kind == kind).map(|m| m.id).collect();
        assert!(!some.is_empty(), "no {kind:?}");
        groups.push(some);
    }
    groups.push(own.iter().filter(|m| m.kind.is_soldier()).map(|m| m.id).collect());
    for (i, ids) in groups.into_iter().enumerate() {
        let state = desk.state.clone();
        let place = desk.table.place_mut(0);
        place.me.selection.choose(&state, ids, false);
        place.show(Page::Selected);
        desk.wait(0.2);
        assert!(!desk.table.place(0).me.selection.is_empty());
        desk.draw(&format!("units-{i}"));
    }
}

/// Machines of war have a page of their own, and with soldiers around only those are chosen.
#[test]
fn machines() {
    let mut state = settlement(2, 0);
    let army = state.movables.iter().filter(|m| m.player == 0 && m.visible && m.kind.is_soldier()).map(|m| m.id);
    let army: Vec<_> = army.take(3).collect();
    assert_eq!(army.len(), 3);
    for &id in &army[..2] {
        state.movables.get_mut(id).unwrap().kind = MovableKind::Catapult;
    }
    for (n, is_own) in [(2, true), (3, false)] {
        // The rules must not go on, as they would for the third picture: these
        // two still think like soldiers.
        let Some(mut desk) = desk(state.clone(), &[Some(0)], Options::recommended(), (1024, 768)) else { return };
        desk.table.place_mut(0).me.selection.choose(&state, army[..n].to_vec(), false);
        desk.table.place_mut(0).show(Page::Selected);
        desk.frame();
        let selection = desk.table.place(0).me.answers(desk.table.shared(), &desk.state).selection();
        assert_eq!(matches!(selection, Selection::Machines { count: 2, ammo: Some(0) }), is_own, "{selection:?}");
        assert_eq!(matches!(&selection, Selection::Settlers(s) if s[0].count == 1), !is_own, "{selection:?}");
        desk.draw(&format!("machines-{n}"));
    }
}

/// Tribes of both games beside each other: each player has their own pictures, and a machine
/// without the files of Settlers IV shows the peoples whose economy it is.
#[test]
fn guises() {
    let (Some(s3), Some(s4)) = (folder(), folder4()) else { return };
    let state = settlement(6, 0);
    let guises = [None, Some(Guise::Trojan), None, Some(Guise::Viking)];
    let picture = |s4: Option<_>| {
        let files = Files { s3: s3.clone(), s4 };
        let (seats, options) = ([Some(1), Some(0)], Options::recommended());
        let mut desk = Desk::dressed(gpu()?, files, state.clone(), &seats, options, (1600, 800), &guises);
        let shared = desk.table.shared();
        let lent: Vec<bool> = (0..4).map(|p| shared.lent_to(Some(p)).iter().any(|l| l.is_some())).collect();
        let name = format!("guises-{}", lent.contains(&true));
        Some((lent, desk.draw(&name)))
    };
    let Some((with, mixed)) = picture(Some(s4)) else { return };
    let Some((without, plain)) = picture(None) else { return };
    assert_eq!(with, [false, true, false, true]);
    assert_eq!(without, [false; 4]);
    // The Egyptians on the left are Trojans now, land and houses; the Romans stay Romans.
    let differ = |x: u32| {
        let of = |p: &[u8]| cut(p, 1600, [x, 0, 800, 800]);
        of(&mixed).iter().zip(of(&plain)).filter(|(a, b)| **a != *b).count()
    };
    let (trojans, romans) = (differ(0), differ(800));
    println!("{trojans} and {romans} pixels differ");
    assert!(trojans > 40_000 && romans * 4 < trojans, "{trojans} and {romans}");
}

/// Windows of all shapes with any number of people: every view shows land.
#[test]
fn sizes_and_seats() {
    let state = settlement(5, 0);
    let sizes = [(640, 480), (1280, 720), (1920, 1080), (2400, 1080), (1080, 1920), (3440, 1440)];
    std::thread::scope(|s| {
        for sizes in [&sizes[..3], &sizes[3..]] {
            let state = &state;
            s.spawn(move || {
                let Some(mut desk) = desk(state.clone(), &[Some(0)], Options::recommended(), sizes[0]) else { return };
                for &size in sizes {
                    for count in [1, 2, 3, 4, 8, 12] {
                        let seats = (0..count).map(|i| Seat { player: Some(i as u8 % 4), name: String::new() });
                        desk.table.set_seats(&desk.state, seats.collect()).unwrap();
                        desk.size = size;
                        desk.frame();
                        let pixels = desk.draw(&format!("size-{}x{}-{count}", size.0, size.1));
                        for seat in 0..count {
                            let area = desk.table.place(seat).area;
                            assert!(area.x + area.w <= size.0 && area.y + area.h <= size.1);
                            // The right half: the panel is on the left.
                            let (w, h) = (area.w / 3, area.h / 3);
                            let middle = cut(&pixels, size.0, [area.x + area.w / 2, area.y + h, w, h]);
                            // Something is drawn in each view: a tiny one may show only a house
                            // or the edge of the fog, a very wide one much unknown land.
                            let colours: std::collections::HashSet<_> = middle.iter().collect();
                            let black = middle.iter().filter(|[r, g, b]| r.max(g).max(b) < &12).count();
                            let all = middle.len();
                            assert!(colours.len() > 50 && black * 20 < all * 17, "{size:?}, {count} seats, seat {seat}: {} colours, {black} of {all}", colours.len());
                        }
                    }
                }
            });
        }
    });
}

/// People see what their player sees and no more.
#[test]
fn fog() {
    let Some(mut desk) = desk(settlement(3, 0), &[Some(0), None], Options::recommended(), (1600, 450)) else { return };
    desk.frame();
    desk.draw("fog");
    let viewers = &desk.table.shared().viewers;
    let land = &viewers[0].eyes.scene.land;
    let unseen = land.fog.iter().filter(|f| **f == UNEXPLORED).count();
    assert!(unseen > (SIZE.0 * SIZE.1) as usize / 3, "{unseen}");
    assert!(viewers[1].eyes.scene.land.fog.iter().all(|f| *f > EXPLORED));
    let scene = &viewers[0].eyes.scene;
    assert!(!scene.settlers.is_empty());
    assert!(scene.settlers.iter().all(|s| land.fog(s.x as i32, s.y as i32) > EXPLORED));
    assert!(scene.nature.iter().all(|n| land.fog(n.x as i32, n.y as i32) > UNEXPLORED));
}

/// Orders the rules refuse are explained, or not, as in the options.
#[test]
fn refusals() {
    for (options, lines) in [(Options::vanilla(), 0), (Options::recommended(), 1)] {
        let Some(mut desk) = desk(meadow(), &[Some(0)], options, (800, 600)) else { return };
        let command = Command::Build { kind: BuildingKind::Lumberjack, at: desk.state.players[1].start };
        let why = desk.state.apply(0, &command).unwrap_err();
        desk.outs.clear();
        desk.table.refused(0, &command, why);
        desk.frame();
        assert_eq!(desk.table.place(0).me.chat.len(), lines);
        assert!(desk.outs.iter().any(|o| matches!(o, Out::Sound { seat: 0, .. })));
        desk.wait(20.0);
        assert!(desk.table.place(0).me.chat.is_empty());
    }
}

/// The map moves at the window's edge, but not before the mouse was there.
#[test]
fn edge_of_the_window() {
    let Some(mut desk) = desk(meadow(), &[Some(0)], Options::recommended(), (800, 600)) else { return };
    let center = desk.table.place(0).me.eye.center;
    desk.wait(0.5);
    assert_eq!(desk.table.place(0).me.eye.center, center);
    desk.mouse((799.0, 300.0));
    desk.wait(0.5);
    let moved = desk.table.place(0).me.eye.center;
    assert!(moved[0] > center[0] + 20.0 && moved[1] == center[1], "{center:?} {moved:?}");
    desk.table.window_event(&winit::event::WindowEvent::Focused(false));
    desk.wait(0.5);
    assert_eq!(desk.table.place(0).me.eye.center, moved);
    // The land does not wrap: the view stops at its edge.
    desk.table.window_event(&winit::event::WindowEvent::Focused(true));
    desk.mouse((790.0, 300.0));
    desk.mouse((799.0, 300.0));
    desk.wait(20.0);
    let end = desk.table.place(0).me.eye.center;
    desk.wait(1.0);
    assert_eq!(desk.table.place(0).me.eye.center, end);
    desk.draw("edge");
}

/// Somebody comes and goes while the match is running.
#[test]
fn coming_and_going() {
    let Some(mut desk) = desk(settlement(1, 0), &[Some(0)], Options::recommended(), (1280, 720)) else { return };
    let seat = |player| Seat { player, name: String::new() };
    desk.table.place_mut(0).show(Page::Stock);
    desk.table.set_seats(&desk.state, vec![seat(Some(0)), seat(Some(1))]).unwrap();
    desk.wait(0.1);
    // A small view shows the map first.
    assert!(desk.table.place(0).ui.is_small() && desk.table.place(0).ui.page().is_none());
    desk.plug(1);
    desk.press(1, PadButton::South);
    desk.table.set_seats(&desk.state, vec![seat(Some(0))]).unwrap();
    desk.wait(0.1);
    assert_eq!((desk.table.place(0).area.w, desk.table.place(0).area.h), (1280, 720));
    desk.table.mode(Mode { paused: true, ..Mode::default() });
    desk.table.message("Hello");
    desk.table.banner(Some("Waiting for somebody"));
    desk.frame();
    desk.draw("paused");
}

/// Texts in other languages.
#[test]
fn languages() {
    let state = settlement(1, 0);
    let mut before = Vec::new();
    for language in [Language::English, Language::German, Language::Polish] {
        let options = Options { language, ..Options::recommended() };
        let Some(mut desk) = desk(state.clone(), &[Some(0)], options, (1280, 720)) else { return };
        desk.table.place_mut(0).show(Page::Settings);
        desk.frame();
        let pixels = desk.draw(&format!("language-{language:?}"));
        assert_ne!(before, pixels);
        before = pixels;
    }
}

/// A match behind other pages: the land around some building, and nothing
/// that belongs to a player.
#[test]
fn only_the_land() {
    let size = (900, 600);
    let Some(mut desk) = desk(settlement(6, 0), &[None], Options::recommended(), size) else { return };
    let with = desk.draw("watched");
    let sights = desk.table.sights(&desk.state);
    assert!(!sights.is_empty());
    // one that is not at the edge of the map: the view ends there
    let inside = |p: &wusel_s3::geo::Pos| (60..SIZE.0 - 60).contains(&p.xy().0) && (50..SIZE.1 - 50).contains(&p.xy().1);
    let home = desk.state.buildings.iter().filter(|b| b.phase == wusel_s3::building::Phase::Finished).map(|b| b.pos).find(inside).unwrap();
    let (x, y) = home.xy();
    let at = desk.table.place(0).land(desk.table.shared()).heights().place(x, y);
    assert!(sights.contains(&at));
    desk.table.show_land(at, 1.5);
    desk.wait(0.2);
    let (x, y) = desk.table.screen(0, home);
    assert!((x - 450.0).abs() < 1.0 && (y - 300.0).abs() < 1.0, "{x} {y}");
    let without = desk.draw("land");
    // the panel at the left is gone
    let panel = [10, 200, 60, 60];
    assert_ne!(cut(&with, size.0, panel), cut(&without, size.0, panel));
}

/// How many pixels of two pictures are different.
fn different(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count()
}

/// What is told over the land: signs over houses, what a tower can hit, where a building can
/// stand in clear colours, and the bar that counts.
#[test]
fn told_over_the_land() {
    let mut state = settlement(8, 0);
    let houses: Vec<_> = state.buildings.iter().filter(|b| b.player == 0 && b.is_finished()).map(|b| (b.id, b.kind)).collect();
    let work: Vec<_> = houses.iter().filter(|h| !h.1.is_military()).map(|h| h.0).collect();
    // (not every house takes orders of this kind)
    let mut wanted = vec![Priority::High, Priority::Stopped];
    for &building in &work {
        let Some(&priority) = wanted.last() else { break };
        if state.apply(0, &Command::SetPriority { building, priority }).is_ok() {
            wanted.pop();
        }
    }
    assert!(wanted.is_empty());
    let plain = Options { house_signs: signs::Which::None, ranges: Rings::None, ..Options::recommended() };
    let all = Options { house_signs: signs::Which::All, ranges: Rings::Soldiers, ..Options::recommended() };
    let Some(mut desk) = desk(state.clone(), &[Some(0)], plain.clone(), (1280, 800)) else { return };
    // Everything stands still, so that only what is told makes the pictures different.
    desk.wait(0.5);
    let begin = desk.state.clone();
    let without = desk.draw("land-plain");
    desk.table.set_options(&begin, all.clone());
    desk.wait(0.5);
    // (every picture asks a few houses)
    desk.draw("land-signs");
    let signs = desk.draw("land-signs");
    let seen: Vec<_> = desk.table.place(0).signs.iter().collect();
    println!("{seen:?}");
    assert!(seen.iter().any(|s| s.1 == signs::Sign::Stopped) && seen.len() >= 2);
    assert!(different(&without, &signs) > 500);

    // All towers in view, with the key for it.
    desk.table.place_mut(0).all_signs = true;
    desk.wait(0.2);
    assert!(different(&signs, &desk.draw("land-all-towers")) > 300);
    desk.table.place_mut(0).all_signs = false;

    let tower = houses.iter().find(|h| h.1.is_military()).unwrap().0;
    let own = desk.table.place_mut(0);
    own.me.selection.choose_building(tower);
    own.show(Page::Selected);
    desk.wait(0.2);
    let with = desk.draw("land-tower");
    desk.table.set_options(&begin, plain);
    desk.wait(0.2);
    assert!(different(&with, &desk.draw("land-tower-plain")) > 300);

    for (i, palette) in [None, Some(Palette::Clear), Some(Palette::Blind)].into_iter().enumerate() {
        desk.table.set_options(&begin, Options { site_colors: palette, ..all.clone() });
        for (what, house) in [("lumberjack", wusel_formats_s3::contents::Building::Lumberjack), ("tower", wusel_formats_s3::contents::Building::Tower)] {
            let aim = Act::Mode(Aim::Build(House(house)));
            let page = (0..4).map(Page::Build).find(|&page| {
                desk.table.place_mut(0).show(page);
                desk.wait(0.1);
                desk.has_control(0, |a| *a == aim)
            });
            assert!(page.is_some(), "{what} is on no page");
            desk.click(desk.at_control(0, |a| *a == aim));
            desk.mouse((760.0, 420.0));
            desk.wait(0.2);
            // (the sites are found for the picture)
            desk.draw(&format!("land-{what}-{i}"));
            assert_eq!(desk.table.place(0).dots.is_empty(), palette.is_none());
        }
    }

    let goods = Counted::all().filter(|c| matches!(c, Counted::Good(_))).take(3);
    desk.table.client().counters = Some([Counted::Carriers, Counted::Diggers, Counted::Builders].into_iter().chain(goods).collect());
    desk.wait(0.3);
    desk.draw("land-bar");
    // The right button on a number: from one of those it counts to the next.
    let mut seen = Vec::new();
    for _ in 0..3 {
        desk.table.place_mut(0).todo.push(Action::Find(Counted::Carriers));
        desk.wait(0.1);
        seen.push(desk.table.place(0).me.eye.middle());
    }
    seen.dedup();
    assert!(seen.len() > 1, "always the same place: {seen:?}");
    desk.click(desk.at_control(0, |a| *a == Act::Counting));
    desk.draw("land-bar-list");
}

/// Soldiers by rank, and what a spell will reach.
#[test]
fn told_of_an_army() {
    let mut state = settlement(2, 60);
    let near = rings(state.players[0].start, 9, 14).filter(|&p| !state.land().unwrap().is_blocked(p)).step_by(7).take(2);
    for at in near.collect::<Vec<_>>() {
        battle::enlist(&mut state, 0, MovableKind::Mage, at).unwrap();
    }
    state.players[0].mana.amount = 5000;
    for size in [(1280, 800), (720, 540)] {
        let Some(mut desk) = desk(state.clone(), &[Some(0)], Options::recommended(), size) else { return };
        desk.table.place_mut(0).show(Page::Army);
        desk.wait(0.5);
        let recruits = desk.draw(&format!("army-{}-recruits", size.0));
        desk.click(desk.at_control(0, |a| *a == Act::Ranks));
        assert!(different(&recruits, &desk.draw(&format!("army-{}-ranks", size.0))) > 500);
        let mages: Vec<_> = desk.state.movables.iter().filter(|m| m.player == 0 && m.kind == MovableKind::Mage).map(|m| m.id).collect();
        assert!(!mages.is_empty());
        let now = desk.state.clone();
        let own = desk.table.place_mut(0);
        own.me.selection.choose(&now, mages, false);
        own.show(Page::Selected);
        desk.wait(0.3);
        desk.draw(&format!("army-{}-mage", size.0));
        desk.click(desk.at_control(0, |a| matches!(a, Act::Mode(Aim::Miracle(_)))));
        desk.mouse((size.0 as f32 * 0.6, size.1 as f32 * 0.45));
        desk.wait(0.2);
        desk.draw(&format!("army-{}-spell", size.0));
        // Who hits from a distance has a ring, too.
        let free = rings(desk.state.players[0].start, 6, 12).filter(|&p| !desk.state.land().unwrap().is_blocked(p)).step_by(5).take(5);
        let bowmen = free.collect::<Vec<_>>().into_iter().filter_map(|at| battle::enlist(&mut desk.state, 0, MovableKind::Bowman1, at));
        let bowmen: Vec<_> = bowmen.collect();
        assert!(!bowmen.is_empty());
        let now = desk.state.clone();
        desk.table.set_options(&now, Options { ranges: Rings::Soldiers, ..Options::recommended() });
        let own = desk.table.place_mut(0);
        own.show(Page::Stock);
        own.me.selection.choose(&now, bowmen, false);
        desk.wait(0.2);
        desk.draw(&format!("army-{}-bowmen", size.0));
        // Somebody attacks: red rings on the small map.
        let attacks = |desk: &Desk| desk.table.shared().letters(Some(0)).attacks(desk.state.now).count();
        assert_eq!(attacks(&desk), 0);
        let home = desk.state.players[0].start;
        let near = rings(home, 12, 20).filter(|&p| !desk.state.land().unwrap().is_blocked(p)).step_by(9).take(8);
        for at in near.collect::<Vec<_>>() {
            battle::enlist(&mut desk.state, 1, MovableKind::Swordsman1, at);
        }
        for _ in 0..30 {
            if attacks(&desk) > 0 {
                break;
            }
            desk.play(1);
        }
        assert!(attacks(&desk) > 0, "nobody was attacked");
        let own = desk.table.place_mut(0);
        own.show(if own.ui.is_small() { Page::Map } else { Page::Stock });
        desk.wait(0.4);
        desk.draw(&format!("army-{}-attacked", size.0));
    }
}
