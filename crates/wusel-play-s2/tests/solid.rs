// SPDX-License-Identifier: GPL-3.0-or-later

//! The land in 3D below the same marks, windows and orders. Here without anybody's models: only the
//! land itself, with the painted ground of The Settlers IV (`WUSEL_DATA`) and grey pictures as ours.

use crate::common;
use crate::table::cut;
use common::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_input::device::{EventKind, KEYBOARD, MouseButton, TouchPhase};
use wusel_input::key::Key;
use wusel_play_s2::{Detail, Find, Options, Seat, Solid, Style};
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::geometry::Pt;
use wusel_ui_s2::game::Point;
use wusel_ui_s2::window::Window;
use wusel_view_3d::free::Files;
use wusel_view_3d::view::Sources;

const WINDOW: (u32, u32) = (1000, 700);

/// A picture of one colour.
fn grey() -> Vec<u8> {
    let mut file = Vec::new();
    let mut picture = png::Encoder::new(&mut file, 64, 64);
    picture.set_color(png::ColorType::Rgba);
    picture.write_header().unwrap().write_image_data(&[128, 128, 128, 255].repeat(64 * 64)).unwrap();
    file
}

/// The painted ground, and nothing that stands on it.
fn bare(fourth: &Path) -> Arc<Sources> {
    let picture = grey();
    let files = Files::new(move |name| name.starts_with("ground/").then(|| picture.clone()));
    Sources::new(Vec::new(), fourth, files).into()
}

pub fn options(solid: bool) -> Options {
    Options { solid, edge_scroll: false, ..Options::recommended() }
}

fn solid(state: State, seats: &[Option<u8>], size: (u32, u32)) -> Option<Desk> {
    let sources = bare(&folder4()?);
    solid_of(sources, state, seats, size)
}

/// The same in a match of the first game.
fn first(state: State, folder: std::path::PathBuf) -> Option<Desk> {
    let sources = bare(&folder4()?);
    let mut desk = Desk::first(gpu()?, folder, state, &[Some(0)], options(true), WINDOW);
    desk.table.set_solid(found(sources));
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    desk.frame();
    Some(desk)
}

/// These are found at once.
fn found(sources: Arc<Sources>) -> Option<Find> {
    Some(Arc::new(move || Ok(sources.clone())))
}

/// A desk where the land is seen in 3D.
pub fn solid_of(sources: Arc<Sources>, state: State, seats: &[Option<u8>], size: (u32, u32)) -> Option<Desk> {
    let mut desk = Desk::new(gpu()?, folders().into_iter().next()?, state, seats, options(true), size);
    desk.table.set_solid(found(sources));
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    desk.frame();
    Some(desk)
}

/// The ground gets sharper from picture to picture: the last one of them.
pub fn sharpest(desk: &mut Desk, name: &str) -> Vec<u8> {
    let mut picture = desk.draw(name);
    while desk.table.is_loading() {
        picture = desk.draw(name);
    }
    picture
}

/// How many of the pixels are others.
pub fn differs(a: &[u8], b: &[u8]) -> f32 {
    let others = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 24));
    others.count() as f32 / (a.len() / 4) as f32
}

/// The middle button pulls the view round, so many pixels in all. (The pointer goes back after each picture.)
pub fn turn(desk: &mut Desk, (x, y): (f32, f32)) {
    const TIMES: u8 = 20;
    desk.mouse((500.0, 350.0));
    desk.button(MouseButton::Middle, true);
    for _ in 0..TIMES {
        desk.mouse((500.0 + x / f32::from(TIMES), 350.0 + y / f32::from(TIMES)));
        // The table puts the pointer back, and the system tells it of that move, too
        desk.mouse((500.0, 350.0));
    }
    desk.button(MouseButton::Middle, false);
}

/// Holds a key for so long.
pub fn hold(desk: &mut Desk, key: Key, seconds: f32) {
    for down in [true, false] {
        desk.table.input.devices.window(KEYBOARD, EventKind::Key { key, ch: None, down, repeat: false });
        desk.wait(if down { seconds } else { 0.1 });
    }
}

/// Nodes all over the view that somebody could point at there.
fn aims(desk: &mut Desk) -> Vec<(Pt, (f32, f32))> {
    let place = desk.table.place(0).area;
    let size = desk.state.world.size();
    let mut all = Vec::new();
    for p in size.points().step_by(7) {
        let at = desk.at_node(0, p);
        // (towards the horizon they are too small for that)
        let next = desk.at_node(0, Pt { x: (p.x + 1) % size.w, ..p });
        if (next.0 - at.0).hypot(next.1 - at.1) < 16.0 {
            continue;
        }
        let inside = |v: f32, from: u32, long: u32| v > from as f32 + 60.0 && v < from as f32 + long as f32 - 60.0;
        if inside(at.0, place.x, place.w) && inside(at.1, place.y, place.h) {
            all.push((p, at));
        }
    }
    all
}

/// The same way to and from: who points at where a node is has that node or, behind a hill, one before it.
pub fn points_right(desk: &mut Desk, what: &str) {
    let all = aims(desk);
    assert!(all.len() >= 8, "{what}: {} nodes", all.len());
    let mut wrong = Vec::new();
    for &(p, at) in &all {
        desk.mouse(at);
        let node = desk.table.place(0).node(desk.table.shared());
        if (node.x, node.y) != (p.x, p.y) {
            wrong.push((p, node));
        }
    }
    assert!(wrong.len() * 5 <= all.len(), "{what}: {wrong:?} of {}", all.len());
}

#[test]
fn nothing_of_it_is_there_without_the_option() {
    let (Some(folder), Some(fourth), Some(gpu)) = (folders().into_iter().next(), folder4(), gpu()) else { return };
    let mut plain = Desk::new(gpu.clone(), folder.clone(), wild(3), &[Some(0)], options(false), WINDOW);
    let before = plain.draw("solid-plain");
    assert_eq!(plain.table.solid(), Solid::Off);
    // Models alone do nothing, and neither does the wish alone
    plain.table.set_solid(found(bare(&fourth)));
    plain.table.finish_solid(&plain.gpu, &plain.state);
    assert_eq!(plain.table.solid(), Solid::Off);
    assert!(plain.draw("solid-plain") == before);
    let mut wish = Desk::new(gpu, folder, wild(3), &[Some(0)], options(true), WINDOW);
    wish.table.finish_solid(&wish.gpu, &wish.state);
    assert_eq!(wish.table.solid(), Solid::Off);
    assert!(wish.draw("solid-plain") == before);
    // Its keys and buttons do what they always did
    for desk in [&mut plain, &mut wish] {
        let from = desk.table.place(0).eye.center;
        desk.mouse((500.0, 350.0));
        desk.button(MouseButton::Middle, true);
        desk.mouse((460.0, 350.0));
        desk.button(MouseButton::Middle, false);
        assert_ne!(desk.table.place(0).eye.center, from, "the middle button drags");
    }
}

#[test]
fn the_flat_picture_stays_until_it_is_there() {
    let (Some(folder), Some(fourth), Some(gpu)) = (folders().into_iter().next(), folder4(), gpu()) else { return };
    let mut desk = Desk::new(gpu, folder, wild(3), &[Some(0)], options(true), WINDOW);
    let flat = desk.draw("solid-flat");
    // What cannot be read is no reason to see nothing
    desk.table.set_solid(found(bare(Path::new("nowhere"))));
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert!(matches!(desk.table.solid(), Solid::Failed(_)), "{:?}", desk.table.solid());
    assert!(desk.draw("solid-flat") == flat);
    // Nor is what the card does not take the end of the program
    let (sources, device) = (bare(&fourth), desk.gpu.device.clone());
    desk.table.set_solid(Some(Arc::new(move || {
        // (for nothing)
        _ = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 4, usage: wgpu::BufferUsages::empty(), mapped_at_creation: false });
        Ok(sources.clone())
    })));
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert!(matches!(desk.table.solid(), Solid::Failed(_)), "{:?}", desk.table.solid());
    desk.table.set_solid(found(bare(&fourth)));
    assert_eq!(desk.table.solid(), Solid::Coming);
    assert!(desk.draw("solid-flat") == flat);
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    let there = desk.draw("solid-on");
    assert!(differs(&flat, &there) > 0.5, "{}", differs(&flat, &there));
    // And back, at once
    desk.table.set_options(&desk.gpu, options(false));
    desk.table.finish_looks(&desk.gpu);
    assert!(differs(&desk.draw("solid-back"), &flat) < 0.01);
    desk.table.set_options(&desk.gpu, options(true));
    assert_eq!(desk.table.solid(), Solid::On);
    assert!(differs(&desk.draw("solid-again"), &there) < 0.05);
}

/// From 3D to the pictures of another game: nobody sees the game's own in between.
#[test]
fn it_stays_until_the_other_pictures_are_there() {
    let (Some(fourth), Some(second)) = (folder4(), folders().into_iter().next()) else { return };
    let mut matches = vec![(wusel_play_s2::Files { s2: second, more: Vec::new(), s3: None, s4: Some(fourth.clone()), s1: None }, wild(3))];
    let one = new_land().map(|(folder, state)| (wusel_play_s2::Files { s2: PathBuf::new(), more: Vec::new(), s3: None, s4: Some(fourth.clone()), s1: Some(folder) }, state));
    matches.extend(one);
    for (files, state) in matches {
        let Some(gpu) = gpu() else { return };
        let mut desk = Desk::of_files(gpu, files, state, &[Some(0)], options(true), WINDOW);
        desk.table.set_solid(found(bare(&fourth)));
        desk.table.finish_solid(&desk.gpu, &desk.state);
        assert_eq!(desk.table.solid(), Solid::On);
        desk.frame();
        let mut other = options(false);
        other.styles = [Style::SettlersFour, Style::SettlersFour, Style::SettlersFour, Style::SettlersFour, Style::SettlersFour, Style::Original];
        let there = desk.draw("solid-leaves");
        desk.table.set_options(&desk.gpu, other.clone());
        assert!(desk.table.is_changing_looks());
        let begun = std::time::Instant::now();
        while desk.table.is_changing_looks() {
            assert_eq!(desk.table.solid(), Solid::On);
            assert!(begun.elapsed().as_secs() < 30, "the others never come");
            desk.milliseconds();
            desk.frame();
        }
        assert_eq!(desk.table.solid(), Solid::Off);
        let flat = desk.draw("solid-left");
        assert!(differs(&there, &flat) > 0.5, "{}", differs(&there, &flat));
        // What was there before needs no time
        desk.table.set_options(&desk.gpu, Options { solid: true, ..other.clone() });
        assert_eq!(desk.table.solid(), Solid::On);
        desk.table.set_options(&desk.gpu, other);
        assert_eq!(desk.table.solid(), Solid::Off);
    }
}

/// How much there is to be seen changes in the middle of a match, and there is a picture all the time.
#[test]
fn it_shows_more_or_less() {
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    let whole = sharpest(&mut desk, "solid-whole");
    let first = desk.table.solid_level().unwrap();
    for (wanted, known, found) in [(Some(3), None, None), (None, Some(1), Some(1)), (Some(0), None, None), (None, None, Some(first))] {
        desk.table.set_solid_detail(Detail { wanted, known, memory: 0 });
        desk.frame();
        assert_eq!(desk.table.solid(), Solid::On, "{wanted:?} {known:?}");
        desk.table.finish_solid(&desk.gpu, &desk.state);
        let other = differs(&whole, &sharpest(&mut desk, &format!("solid-{}", wanted.or(known).unwrap_or(9))));
        assert_eq!((desk.table.solid(), desk.table.solid_level()), (Solid::On, found), "{wanted:?} {known:?}");
        // (bald places in the meadow are only there in the finer ones)
        let most = if wanted.or(known) == Some(first) { 0.02 } else { 0.5 };
        assert!(other < most, "{wanted:?} {known:?}: {other} are others");
    }
}

/// Where the land changes it is painted again little by little: nowhere is there nothing in the meantime.
#[test]
fn a_house_leaves_no_hole_in_the_land() {
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    let black = |picture: &[u8]| picture.chunks_exact(4).filter(|p| p[..3].iter().all(|v| *v < 8)).count();
    for wanted in 0..5 {
        desk.table.set_solid_detail(Detail { wanted: Some(wanted), known: None, memory: 0 });
        desk.frame();
        desk.table.finish_solid(&desk.gpu, &desk.state);
        let before = black(&sharpest(&mut desk, "solid-before"));
        let building = wusel_s2::data::BuildingType::Woodcutter;
        let at = free_place(&desk.state, 0, building, 2);
        desk.state.command(0, &Command::Build { building, at }).unwrap();
        let mut worst = 0;
        for i in 0..12 {
            desk.frame();
            worst = worst.max(black(&desk.draw(&format!("solid-built-{wanted}-{i}"))));
        }
        assert!(worst < before + 500, "level {wanted}: {before} black pixels, and then {worst}");
    }
}

#[test]
fn one_points_at_what_one_sees() {
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    points_right(&mut desk, "from above");
    // What the flat picture has in the middle is there, too
    let home = desk.at_node(0, HOMES[0]);
    desk.table.set_options(&desk.gpu, options(false));
    let flat = desk.at_node(0, HOMES[0]);
    desk.table.set_options(&desk.gpu, options(true));
    assert!((home.0 - flat.0).abs() < 12.0 && (home.1 - flat.1).abs() < 12.0, "{home:?} {flat:?}");

    turn(&mut desk, (240.0, 30.0));
    desk.draw("solid-turned");
    let turned = desk.at_node(0, HOMES[0]);
    points_right(&mut desk, "turned");
    // A click alone puts it back
    desk.mouse((500.0, 350.0));
    desk.button(MouseButton::Middle, true);
    desk.button(MouseButton::Middle, false);
    desk.wait(1.5);
    let back = desk.at_node(0, HOMES[0]);
    assert!((home.0 - back.0).abs() < 2.0 && (home.1 - back.1).abs() < 2.0, "{home:?} {turned:?} {back:?}");
}

#[test]
fn whoever_walks_sees_from_there_and_comes_back() {
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    let (from, home) = (desk.table.place(0).eye.center, desk.at_node(0, HOMES[0]));
    desk.key(Key::KeyW);
    desk.hold_key(Key::KeyW, true);
    desk.hold_key(Key::KeyW, false);
    desk.wait(1.5);
    let on_foot = desk.draw("solid-walks");
    // Forwards, then a look around: the place does not change by that
    hold(&mut desk, Key::ArrowUp, 1.0);
    let there = desk.table.place(0).eye.center;
    assert_ne!(there, from);
    hold(&mut desk, Key::ControlLeft, 0.1);
    desk.table.input.devices.window(KEYBOARD, EventKind::Key { key: Key::ControlLeft, ch: None, down: true, repeat: false });
    hold(&mut desk, Key::ArrowRight, 0.6);
    desk.table.input.devices.window(KEYBOARD, EventKind::Key { key: Key::ControlLeft, ch: None, down: false, repeat: false });
    desk.frame();
    assert_eq!(desk.table.place(0).eye.center, there);
    assert!(differs(&desk.draw("solid-walked"), &on_foot) > 0.1);
    desk.hold_key(Key::KeyW, true);
    desk.hold_key(Key::KeyW, false);
    desk.wait(1.5);
    let back = desk.at_node(0, HOMES[0]);
    assert_ne!(back, home);
    points_right(&mut desk, "up again");
}

#[test]
fn orders_go_where_one_points() {
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    // (turned round, everything is on the other side)
    turn(&mut desk, (600.0, 0.0));
    let home = desk.state.players[0].hq.unwrap();
    let size = desk.state.world.size();
    let near = size.around(home, 5).filter(|&p| size.distance(home, p) > 2);
    let place = desk.table.place(0).area;
    let free: Vec<Pt> = near.filter(|&p| desk.state.may_build(0, wusel_s2::data::BuildingType::Woodcutter, p).is_ok()).collect();
    let seen = free.into_iter().find(|&p| {
        let (x, y) = desk.at_node(0, p);
        (200.0..place.w as f32 - 200.0).contains(&x) && (150.0..place.h as f32 - 200.0).contains(&y)
    });
    let p = seen.expect("a place in view");
    let at = desk.at_node(0, p);
    desk.click(at);
    desk.wait(0.3);
    desk.draw("solid-window");
    let opens = desk.table.place(0).ui.windows().last().copied();
    assert_eq!(opens, Some(Window::Node(Point { x: p.x, y: p.y })));
    assert_eq!(desk.orders, Vec::<(u8, Command)>::new());
}

/// In the first game, too: a castle by pressing twice where it is to stand, and then a place for a house.
#[test]
fn the_first_game_goes_where_one_points() {
    let Some((folder, state)) = new_land() else { return };
    let castle = state.best_castle().unwrap();
    let Some(mut desk) = first(state, folder) else { return };
    points_right(&mut desk, "before the castle");
    for _ in 0..2 {
        assert_eq!(desk.orders, []);
        desk.click(desk.at_node(0, castle));
    }
    assert_eq!(desk.orders, [(0, Command::PlaceCastle { at: castle })]);
    desk.wait(1.0);
    desk.draw("solid-castle");
    points_right(&mut desk, "with the castle");
    let at = free_place(&desk.state, 0, wusel_s2::data::BuildingType::Woodcutter, 4);
    desk.click(desk.at_node(0, at));
    if desk.table.place(0).ui.windows().is_empty() {
        desk.click(desk.at_node(0, at));
    }
    assert_eq!(desk.table.place(0).ui.windows(), [Window::Node(Point { x: at.x, y: at.y })]);
}

/// Two fingers, from one pair of places to another in small steps, and up again.
fn two_fingers(desk: &mut Desk, from: [(f32, f32); 2], to: [(f32, f32); 2]) {
    const STEPS: u8 = 24;
    let fingers = [1, 2];
    for (finger, at) in fingers.into_iter().zip(from) {
        desk.finger(finger, TouchPhase::Down, at);
    }
    for step in 1..=STEPS {
        let part = f32::from(step) / f32::from(STEPS);
        for (finger, (a, b)) in fingers.into_iter().zip(from.into_iter().zip(to)) {
            desk.finger(finger, TouchPhase::Move, (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part));
        }
    }
    for (finger, at) in fingers.into_iter().zip(to) {
        desk.finger(finger, TouchPhase::Up, at);
    }
    // The view glides there. (And what follows is done with the mouse, for which everything is smaller)
    desk.wait(1.0);
    desk.mouse((500.0, 350.0));
    desk.wait(1.0);
}

#[test]
fn two_fingers_tilt_and_turn_it() {
    let around = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
    // How wide and how high a few nodes around the middle are on the screen, and which way is east
    let looks = |desk: &mut Desk| {
        let [west, east, north, south] = around.map(|(x, y): (f32, f32)| {
            desk.at_node(0, Pt { x: (HOMES[0].x as f32 + 4.0 * x) as u16, y: (HOMES[0].y as f32 + 4.0 * y) as u16 })
        });
        let long = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0).hypot(b.1 - a.1);
        (long(north, south) / long(west, east), (east.1 - west.1).atan2(east.0 - west.0))
    };
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    let (high, east) = looks(&mut desk);
    two_fingers(&mut desk, [(420.0, 450.0), (580.0, 450.0)], [(420.0, 350.0), (580.0, 350.0)]);
    let (tilted, still) = looks(&mut desk);
    assert!((tilted / high - 1.0).abs() > 0.1, "{high} {tilted}");
    assert!((still - east).abs() < 0.1, "{east} {still}");
    desk.draw("solid-tilted");
    points_right(&mut desk, "tilted by two fingers");
    two_fingers(&mut desk, [(400.0, 350.0), (600.0, 350.0)], [(430.0, 280.0), (570.0, 420.0)]);
    let (_, turned) = looks(&mut desk);
    assert!((turned - still).abs() > 0.15, "{still} {turned}");
    points_right(&mut desk, "turned by two fingers");
}

/// Each has their own way of looking, and who comes later gets theirs while the match goes on.
#[test]
fn several_people_look_in_their_own_way() {
    let size = (1600, 700);
    let Some(mut desk) = solid(wild(3), &[Some(0), None], size) else { return };
    let cut = |desk: &mut Desk, seat: usize| {
        let area = desk.table.place(seat).area;
        cut(&desk.draw("solid-two"), size.0, [area.x + 40, area.y + 40, area.w - 80, area.h - 160])
    };
    let differs = |a: &[[u8; 3]], b: &[[u8; 3]]| {
        a.iter().zip(b).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 24)).count() as f32 / a.len() as f32
    };
    // (whoever presses something first sits in the first place)
    desk.click((500.0, 350.0));
    desk.wait(0.5);
    let [mine, theirs] = [0, 1].map(|seat| cut(&mut desk, seat));
    turn(&mut desk, (400.0, 60.0));
    let [turned, still] = [0, 1].map(|seat| cut(&mut desk, seat));
    assert!(differs(&mine, &turned) > 0.1, "{}", differs(&mine, &turned));
    assert!(differs(&theirs, &still) < 0.05, "{}", differs(&theirs, &still));

    let seat = |player| Seat { player, name: String::new() };
    desk.table.set_seats(&desk.gpu, &desk.state, vec![seat(Some(0)), seat(None), seat(Some(1))]).unwrap();
    desk.frame();
    let flat = cut(&mut desk, 2);
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    let there = cut(&mut desk, 2);
    assert!(differs(&flat, &there) > 0.5, "{}", differs(&flat, &there));
}

/// Whoever sees the whole map by a cheat goes on with the same land in 3D, and nobody waits for it once more.
#[test]
fn the_whole_map_is_seen_in_3d_at_once() {
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    desk.frame();
    let black = |pixels: &[[u8; 3]]| pixels.iter().filter(|p| p.iter().all(|c| *c < 8)).count() as f32 / pixels.len() as f32;
    let middle = |desk: &mut Desk| cut(&desk.draw("solid-whole-map"), WINDOW.0, [100, 100, 800, 400]);
    let before = black(&middle(&mut desk));
    for sight in [true, false, true] {
        let cheats = wusel_play_s2::Cheats { allowed: true, on: true, sight, headquarters: false };
        desk.table.set_cheats(&desk.gpu, &desk.state, vec![cheats]).unwrap();
        desk.frame();
        assert_eq!(desk.table.solid(), Solid::On);
        let now = black(&middle(&mut desk));
        assert!(if sight { now <= before + 0.001 } else { (now - before).abs() < 0.05 }, "{now}, {before} before");
    }
}

/// A window of the land stays the flat picture it is, wherever its owner looks.
#[test]
fn the_window_of_the_land_is_the_same() {
    let Some(mut desk) = solid(wild(3), &[Some(0)], WINDOW) else { return };
    let state = desk.state.clone();
    desk.table.open(&state, 0, Window::World(0));
    turn(&mut desk, (400.0, 60.0));
    let mut looks = [true, false].map(|solid| {
        desk.table.set_options(&desk.gpu, options(solid));
        desk.table.finish_looks(&desk.gpu);
        let pixels = desk.draw("solid-observes");
        let [_, view] = desk.table.views()[..] else { panic!("no window of the land") };
        cut(&pixels, WINDOW.0, view.area)
    });
    let [solid, flat] = &mut looks;
    let other = solid.iter().zip(flat.iter()).filter(|(a, b)| a != b).count();
    assert!(solid.len() > 5000 && other * 50 < solid.len(), "{other} of {} pixels are others", solid.len());
}
