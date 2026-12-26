// SPDX-License-Identifier: GPL-3.0-or-later

//! The table with the game's pictures: other states, windows, sizes, seats.

use crate::common;
use common::*;
use wusel_input::device::PadButton;
use wusel_play_s2::options::{Language, Options};
use wusel_play_s2::{Mode, Seat, Style};
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::BuildingType;
use wusel_s2::object::Kind;
use wusel_s2::opening::build_near_headquarters;
use wusel_ui_s2::game::Point;
use wusel_ui_s2::window::Window;
use wusel_view_s2::scene::Fog;

/// A small settlement after some minutes.
fn settlement(frames: u32) -> State {
    use BuildingType::*;
    let mut state = wild(3);
    for player in 0..3 {
        for typ in [Woodcutter, Forester, Sawmill, Farm, Well, Storehouse, Barracks, CoalMine, Fishery, Mill] {
            build_near_headquarters(&mut state, player, typ);
        }
    }
    (0..frames).for_each(|_| state.step());
    state.take_notes();
    state
}

fn desk(state: State, seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Option<Desk> {
    let folder = folders().into_iter().next()?;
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
    let Some(mut desk) = desk(settlement(3000), &seats, Options::recommended(), size) else { return };
    let saved = desk.state.save().unwrap();
    desk.wait(60.0);
    let home = Point { x: HOMES[0].x, y: HOMES[0].y };
    let state = desk.state.clone();
    for window in [Window::House(home), Window::World(0), Window::Post] {
        desk.table.open(&state, 0, window);
    }
    desk.wait(1.0);
    desk.draw("before");

    desk.state = State::load(&saved).unwrap();
    desk.table.reset(&desk.state);
    let fresh = Desk::new(gpu().unwrap(), folders().remove(0), desk.state.clone(), &seats, Options::recommended(), size);
    for viewer in 0..2 {
        let (a, b) = (&desk.table.shared().viewers[viewer].eyes, &fresh.table.shared().viewers[viewer].eyes);
        assert!(format!("{:?}", a.scene.land) == format!("{:?}", b.scene.land), "viewer {viewer}");
    }
    // It goes on with the windows that were open.
    desk.wait(2.0);
    assert_eq!(desk.table.place(0).ui.windows().len(), 3);
    desk.draw("after");

    // Another match altogether: things that windows are about are not there.
    desk.state = meadow();
    desk.table.reset(&desk.state);
    desk.wait(2.0);
    desk.draw("other");
}

/// A frame older than the last: the client forgot to tell.
#[test]
fn an_older_state() {
    let Some(mut desk) = desk(settlement(500), &[Some(0)], Options::vanilla(), (800, 600)) else { return };
    let old = desk.state.clone();
    desk.wait(20.0);
    desk.state = old;
    desk.wait(0.2);
    let mut other = Desk::new(gpu().unwrap(), folders().remove(0), desk.state.clone(), &[Some(0)], Options::vanilla(), (800, 600));
    other.frame();
    assert_eq!(desk.table.shared().viewers[0].eyes.scene.land.roads, other.table.shared().viewers[0].eyes.scene.land.roads);
}

/// Every window opens and draws, on a desk and in a small view.
#[test]
fn all_windows() {
    let state = settlement(4000);
    let of = |wanted: fn(&Kind) -> bool| {
        let mut all = state.objects().filter(|(_, o)| wanted(&o.kind)).map(|(_, o)| Point { x: o.pos.x, y: o.pos.y });
        all.next().unwrap()
    };
    use Window::*;
    let mut windows = vec![
        MainMenu, Distribution, Transport, Tools, Stock, Buildings, Productivity, Military, Statistics, Merchandise,
        Post, Map, GameMenu, Save, Load, EndGame, Keyboard, Music, Diplomacy, World(0),
        Node(of(|k| matches!(k, Kind::Flag(_)))),
        Node(Point { x: 0, y: 0 }),
        House(of(|k| matches!(k, Kind::Site(_) | Kind::Building(_)))),
    ];
    for (_, object) in state.objects() {
        if matches!(&object.kind, Kind::Building(b) if b.node.player == 0) {
            windows.push(House(Point { x: object.pos.x, y: object.pos.y }));
        }
    }
    println!("{} windows", windows.len());
    for (seats, size) in [(1, (1280, 720)), (12, (1920, 1080))] {
        let players: Vec<_> = (0..seats).map(|i| (i % 4 != 3).then_some((i % 4) as u8)).collect();
        let Some(mut desk) = desk(state.clone(), &players, Options::recommended(), size) else { return };
        for (i, &window) in windows.iter().enumerate() {
            for seat in 0..seats {
                desk.table.place_mut(seat).ui.close_all();
                desk.table.open(&state, seat, window);
            }
            desk.frame();
            let (w, h) = desk.size;
            // Without files: only that it does not fail.
            let pixels = desk.draw(&format!("window-{seats}-{i}"));
            assert_eq!(pixels.len(), (w * h * 4) as usize);
        }
    }
}

/// Windows of all shapes with any number of people: every view shows land.
#[test]
fn sizes_and_seats() {
    let state = settlement(2000);
    let folders = folders();
    let sizes = [(640, 480), (1280, 720), (1920, 1080), (2400, 1080), (1080, 1920), (3440, 1440)];
    std::thread::scope(|s| {
        for (n, folder) in folders.iter().take(2).enumerate() {
            let state = &state;
            s.spawn(move || {
                let Some(gpu) = gpu() else { return };
                let mut desk = Desk::new(gpu, folder.clone(), state.clone(), &[Some(0)], Options::recommended(), sizes[0]);
                for (i, &size) in sizes.iter().enumerate() {
                    for count in [1, 2, 3, 4, 8, 12] {
                        let seats = (0..count).map(|i| Seat { player: Some(i as u8 % 3), name: String::new() });
                        desk.table.set_seats(&desk.gpu, &desk.state, seats.collect()).unwrap();
                        desk.size = size;
                        desk.frame();
                        let pixels = desk.draw(&format!("size-{n}-{i}-{count}"));
                        for seat in 0..count {
                            let area = desk.table.place(seat).area;
                            assert!(area.x + area.w <= size.0 && area.y + area.h <= size.1);
                            let (w, h) = (area.w / 2, area.h / 3);
                            let middle = cut(&pixels, size.0, [area.x + w / 2, area.y + h, w, h]);
                            let green = middle.iter().filter(|[r, g, b]| g > r && g > b).count();
                            assert!(green * 5 > middle.len(), "{size:?}, {count} seats, seat {seat}: no land");
                        }
                    }
                }
            });
        }
    });
}

/// The interface gets larger and smaller, the land behind it stays as it is.
#[test]
fn another_size_of_the_interface() {
    let size = (1920, 1080);
    let Some(mut desk) = desk(settlement(1500), &[Some(0)], Options::recommended(), size) else { return };
    let mut seen = Vec::new();
    for (percent, scale) in [(100, 2), (75, 1), (150, 3), (200, 4), (100, 2)] {
        desk.table.set_options(&desk.gpu, Options { panel_size: percent, ..Options::recommended() });
        desk.frame();
        assert_eq!(desk.table.place(0).ui.scale(), scale, "{percent} %");
        let land = cut(&desk.draw(&format!("interface-{percent}")), size.0, [300, 200, 400, 500]);
        let camera = desk.table.views()[0].camera;
        let nodes = [(400.0, 300.0), (700.0, 650.0)].map(|(x, y)| desk.table.node_at(&desk.state, 0, x, y));
        assert!(nodes.iter().all(Option::is_some), "{percent} %: {nodes:?}");
        seen.push((percent, land, (camera.center, camera.zoom), nodes));
    }
    for (percent, land, camera, nodes) in &seen[1..] {
        assert_eq!((camera, nodes), (&seen[0].2, &seen[0].3), "{percent} %");
        // (some things move)
        let other = land.iter().zip(&seen[0].1).filter(|(a, b)| a != b).count();
        assert!(other * 20 < land.len(), "{percent} %: {other} of {} pixels are others", land.len());
    }
}

/// People see what their player sees and no more.
#[test]
fn fog() {
    let Some(mut desk) = desk(settlement(1500), &[Some(0), None], Options::recommended(), (1600, 450)) else { return };
    desk.frame();
    desk.draw("fog");
    let viewers = &desk.table.shared().viewers;
    let unseen = |i: usize| viewers[i].eyes.scene.land.fog.iter().filter(|f| **f == Fog::Unseen).count();
    assert!(unseen(0) > SIZE.count() / 3);
    assert_eq!(unseen(1), 0);
    for viewer in viewers {
        let land = &viewer.eyes.scene.land;
        assert!(viewer.eyes.scene.things.iter().all(|t| land.fog[land.index(t.x, t.y)] != Fog::Unseen));
    }
}

/// Orders the rules refuse are explained, or not, as in the options.
#[test]
fn refusals() {
    for (options, lines) in [(Options::vanilla(), 0), (Options::recommended(), 1)] {
        let Some(mut desk) = desk(settlement(10), &[Some(0)], options, (800, 600)) else { return };
        let command = Command::Build { building: BuildingType::Farm, at: HOMES[0] };
        let why = desk.state.command(0, &command).unwrap_err();
        desk.table.refused(0, &command, why);
        assert_eq!(desk.table.place(0).lines.len(), lines);
        desk.wait(20.0);
        assert!(desk.table.place(0).lines.is_empty());
    }
}

/// The map moves at the window's edge, but not before the mouse was there.
#[test]
fn edge_of_the_window() {
    let Some(mut desk) = desk(settlement(10), &[Some(0)], Options::recommended(), (800, 600)) else { return };
    let center = desk.table.place(0).eye.center;
    desk.wait(1.0);
    assert_eq!(desk.table.place(0).eye.center, center);
    desk.mouse((0.0, 300.0));
    desk.wait(0.5);
    let moved = desk.table.place(0).eye.center;
    assert!(moved[0] < center[0] - 20.0 && moved[1] == center[1], "{center:?} {moved:?}");
    desk.table.window_event(&winit::event::WindowEvent::Focused(false));
    desk.wait(0.5);
    assert_eq!(desk.table.place(0).eye.center, moved);
}

/// Somebody comes and goes while the match is running.
#[test]
fn coming_and_going() {
    let Some(mut desk) = desk(settlement(100), &[Some(0)], Options::recommended(), (1280, 720)) else { return };
    let seat = |player| Seat { player, name: String::new() };
    let state = desk.state.clone();
    desk.table.open(&state, 0, Window::Stock);
    desk.table.set_seats(&desk.gpu, &desk.state, vec![seat(Some(0)), seat(Some(1))]).unwrap();
    desk.wait(0.1);
    assert_eq!(desk.table.place(0).ui.windows(), [Window::Stock]);
    desk.plug(1);
    desk.press(1, PadButton::South);
    desk.table.set_seats(&desk.gpu, &desk.state, vec![seat(Some(0))]).unwrap();
    desk.wait(0.1);
    assert_eq!(desk.table.place(0).area.size(), (1280, 720));
    desk.table.mode(Mode { paused: true, ..Mode::default() });
    desk.table.message("Hello");
    desk.table.banner(Some("Waiting for somebody"));
    desk.frame();
    desk.draw("paused");
}

/// The other look, and texts in another language.
#[test]
fn settlers_four_look() {
    let list = std::env::var_os("WUSEL_DATA").unwrap_or_default();
    let s4 = std::env::split_paths(&list).find(|p| p.is_dir());
    let (Some(folder), Some(gpu), Some(s4)) = (folders().into_iter().next(), gpu(), s4) else { return };
    let mut options = Options::recommended().with_style(Style::SettlersFour);
    options.language = Language::German;
    let state = settlement(3000);
    let plain = Desk::new(gpu, folder.clone(), state.clone(), &[Some(0)], options.clone(), (1280, 720)).draw("s2");
    let mut desk = Desk::with(common::gpu().unwrap(), folder, Some(s4), state, &[Some(0)], options, (1280, 720));
    assert_ne!(plain, desk.draw("s4"));
}

/// A match behind other pages: the land around some building, and nothing
/// that belongs to a player.
#[test]
fn only_the_land() {
    let size = (900, 600);
    let Some(mut desk) = desk(settlement(3000), &[None], Options::recommended(), size) else { return };
    let with = desk.draw("watched");
    let sights = desk.table.sights(&desk.state);
    assert!(sights.len() >= HOMES.len(), "{sights:?}");
    let home = desk.state.pos(desk.state.players[1].warehouses[0]);
    let land = desk.table.place(0).land(desk.table.shared());
    let (at, whole) = (land.place(home.x as i32, home.y as i32), land.size());
    assert!(sights.contains(&at));
    for (center, zoom) in [(at, 1.5), ([at[0] + whole[0], at[1] - whole[1]], 2.0)] {
        desk.table.show_land(center, zoom);
        desk.wait(0.2);
        let (x, y) = desk.table.screen(0, home);
        assert!((x - 450.0).abs() < 1.0 && (y - 300.0).abs() < 1.0, "{x} {y}");
    }
    // as large as it was said to be, also in the first picture on another screen, where the
    // interface is larger
    desk.table.show_land(at, 1.5);
    let near = desk.table.place(0).near;
    _ = desk.table.frame(&desk.state, [], 0.0, 0.0, (2700, 1800));
    assert!(desk.table.place(0).near > near);
    assert_eq!(desk.table.place(0).camera().zoom, 1.5);
    desk.table.show_land(at, 1.5);
    desk.wait(0.2);
    let without = desk.draw("land");
    // the bar at the bottom is gone
    let bar = [400, 560, 100, 30];
    assert_ne!(cut(&with, size.0, bar), cut(&without, size.0, bar));
}
