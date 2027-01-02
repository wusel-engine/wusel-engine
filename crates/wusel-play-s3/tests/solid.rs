// SPDX-License-Identifier: GPL-3.0-or-later

//! The land in 3D below the same marks, panel and orders. Here without anybody's models: only the land itself, with
//! the painted ground of The Settlers IV (`WUSEL_DATA`) and grey pictures as ours.

use crate::common;
use common::*;
use std::path::Path;
use std::sync::Arc;
use wusel_input::device::{EventKind, KEYBOARD, MouseButton};
use wusel_input::key::Key;
use wusel_play_s3::{Detail, Find, Options, Seat, Solid, trial};
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::People;
use wusel_s3::state::{Options as Rules, State};
use wusel_view_3d::free::Files;
use wusel_view_3d::view::Sources;

const WINDOW: (u32, u32) = (1000, 700);
const SIZE: (i32, i32) = (200, 160);

/// A picture of one colour.
fn grey() -> Vec<u8> {
    let mut file = Vec::new();
    let mut picture = png::Encoder::new(&mut file, 64, 64);
    picture.set_color(png::ColorType::Rgba);
    picture.write_header().unwrap().write_image_data(&[128, 128, 128, 255].repeat(64 * 64)).unwrap();
    file
}

/// The painted ground, and nothing that stands on it. They are found at once.
fn bare(fourth: &Path) -> Option<Find> {
    let picture = grey();
    let files = Files::new(move |name| name.starts_with("ground/").then(|| picture.clone()));
    let sources: Arc<Sources> = Sources::new(Vec::new(), fourth, files).into();
    Some(Arc::new(move || Ok(sources.clone())))
}

fn options(solid: bool) -> Options {
    Options { solid, edge_scroll: false, more_keys: true, ..Options::recommended() }
}

/// All four peoples after a minute.
fn land() -> State {
    let mut state = trial::meadow(SIZE, &[People::Roman, People::Egyptian, People::Asian, People::Amazon], Rules::default());
    let mut builders = trial::Builders::new(&mut state, 0);
    while state.now < 60_000 {
        builders.go_on(&mut state);
        state.step();
    }
    state.take_notices();
    state
}

/// A desk where the land is seen in 3D.
fn solid(seats: &[Option<u8>], size: (u32, u32)) -> Option<Desk> {
    let find = bare(&folder4()?);
    let mut desk = Desk::new(gpu()?, folder()?, land(), seats, options(true), size);
    desk.table.set_solid(find);
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    desk.frame();
    Some(desk)
}

/// The ground gets sharper from picture to picture: the last one of them.
fn sharpest(desk: &mut Desk, name: &str) -> Vec<u8> {
    let mut picture = desk.draw(name);
    while desk.table.is_loading() {
        picture = desk.draw(name);
    }
    picture
}

/// How many of the pixels are others.
fn differs(a: &[u8], b: &[u8]) -> f32 {
    let others = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 24));
    others.count() as f32 / (a.len() / 4) as f32
}

/// The middle button pulls the view round, so many pixels in all. (The pointer goes back after each picture.)
fn turn(desk: &mut Desk, (x, y): (f32, f32)) {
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

/// The same way to and from: who points at where a node is has that node or, behind a hill, one before it.
fn points_right(desk: &mut Desk, what: &str) {
    let place = desk.table.place(0);
    let (area, panel) = (place.area, place.ui.panel_width() as f32);
    let mut aims = Vec::new();
    for (x, y) in (0..SIZE.1).step_by(3).flat_map(|y| (0..SIZE.0 - 1).step_by(5).map(move |x| (x, y))) {
        let (at, next) = (desk.at_point(0, Pos::new(x, y)), desk.at_point(0, Pos::new(x + 1, y)));
        // (towards the horizon they are too small for that)
        let wide = (next.0 - at.0).hypot(next.1 - at.1);
        let inside = at.0 > area.x as f32 + panel + 40.0 && at.0 < (area.x + area.w) as f32 - 40.0;
        if inside && at.1 > area.y as f32 + 40.0 && at.1 < (area.y + area.h) as f32 - 40.0 && next.0 >= 0.0 && wide > 10.0 {
            aims.push(((x, y), at));
        }
    }
    assert!(aims.len() >= 8, "{what}: {} nodes", aims.len());
    let mut wrong = Vec::new();
    for &((x, y), at) in &aims {
        desk.mouse(at);
        let node = desk.table.place(0).pointed(desk.table.shared());
        if node != Some((x as u16, y as u16)) {
            wrong.push(((x, y), node));
        }
    }
    assert!(wrong.len() * 5 <= aims.len(), "{what}: {wrong:?} of {}", aims.len());
}

#[test]
fn nothing_of_it_is_there_without_the_option() {
    let (Some(folder), Some(fourth), Some(gpu)) = (folder(), folder4(), gpu()) else { return };
    let mut plain = Desk::new(gpu.clone(), folder.clone(), land(), &[Some(0)], options(false), WINDOW);
    let before = plain.draw("solid-plain");
    assert_eq!(plain.table.solid(), Solid::Off);
    // Models alone do nothing, and neither does the wish alone
    plain.table.set_solid(bare(&fourth));
    plain.table.finish_solid(&plain.gpu, &plain.state);
    assert_eq!(plain.table.solid(), Solid::Off);
    assert!(plain.draw("solid-plain") == before);
    let mut wish = Desk::new(gpu, folder, land(), &[Some(0)], options(true), WINDOW);
    wish.table.finish_solid(&wish.gpu, &wish.state);
    assert_eq!(wish.table.solid(), Solid::Off);
    assert!(wish.draw("solid-plain") == before);
}

#[test]
fn the_flat_picture_stays_until_it_is_there() {
    let (Some(folder), Some(fourth), Some(gpu)) = (folder(), folder4(), gpu()) else { return };
    let mut desk = Desk::new(gpu, folder, land(), &[Some(0)], options(true), WINDOW);
    let flat = desk.draw("solid-flat");
    // What cannot be read is no reason to see nothing
    desk.table.set_solid(bare(Path::new("nowhere")));
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert!(matches!(desk.table.solid(), Solid::Failed(_)), "{:?}", desk.table.solid());
    assert!(desk.draw("solid-flat") == flat);
    desk.table.set_solid(bare(&fourth));
    assert_eq!(desk.table.solid(), Solid::Coming);
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    let there = sharpest(&mut desk, "solid-on");
    assert!(differs(&flat, &there) > 0.4, "{}", differs(&flat, &there));
    // And back, at once
    desk.table.set_options(&desk.state, options(false));
    desk.table.finish_looks();
    assert_eq!(desk.table.solid(), Solid::Off);
    assert!(differs(&desk.draw("solid-back"), &flat) < 0.01);
    desk.table.set_options(&desk.state, options(true));
    assert_eq!(desk.table.solid(), Solid::On);
    assert!(differs(&sharpest(&mut desk, "solid-again"), &there) < 0.05);
}

/// How much there is to be seen changes in the middle of a match.
#[test]
fn it_shows_more_or_less() {
    let Some(mut desk) = solid(&[Some(0)], WINDOW) else { return };
    for (wanted, known) in [(Some(3), None), (None, Some(1)), (Some(0), None)] {
        desk.table.set_solid_detail(Detail { wanted, known, memory: 0 });
        desk.frame();
        assert_eq!(desk.table.solid(), Solid::On, "{wanted:?} {known:?}");
        desk.table.finish_solid(&desk.gpu, &desk.state);
        desk.draw("solid-detail");
        assert_eq!(desk.table.solid(), Solid::On, "{wanted:?} {known:?}");
    }
}

#[test]
fn one_points_at_what_one_sees() {
    let Some(mut desk) = solid(&[Some(0)], WINDOW) else { return };
    points_right(&mut desk, "from above");
    let home = desk.state.players[0].start;
    let before = desk.at_point(0, home);
    turn(&mut desk, (240.0, 30.0));
    desk.draw("solid-turned");
    assert_ne!(desk.at_point(0, home), before);
    points_right(&mut desk, "turned");
    // A click alone puts it back
    desk.mouse((500.0, 350.0));
    desk.button(MouseButton::Middle, true);
    desk.button(MouseButton::Middle, false);
    desk.wait(1.5);
    let back = desk.at_point(0, home);
    assert!((before.0 - back.0).abs() < 2.0 && (before.1 - back.1).abs() < 2.0, "{before:?} {back:?}");
}

#[test]
fn whoever_walks_sees_from_there_and_comes_back() {
    let Some(mut desk) = solid(&[Some(0)], WINDOW) else { return };
    let from = desk.table.place(0).me.eye.center;
    desk.key_with(Key::ControlLeft, Key::KeyW);
    desk.wait(1.5);
    let on_foot = desk.draw("solid-walks");
    for down in [true, false] {
        desk.table.input.devices.window(KEYBOARD, EventKind::Key { key: Key::ArrowUp, ch: None, down, repeat: false });
        desk.wait(1.0);
    }
    assert_ne!(desk.table.place(0).me.eye.center, from);
    assert!(differs(&desk.draw("solid-walked"), &on_foot) > 0.1);
    desk.key_with(Key::ControlLeft, Key::KeyW);
    desk.wait(1.5);
    points_right(&mut desk, "up again");
}

/// Soldiers within a frame are chosen, and go where somebody points, also with the view turned round.
#[test]
fn orders_go_where_one_points() {
    let Some(mut desk) = solid(&[Some(0)], WINDOW) else { return };
    turn(&mut desk, (600.0, 0.0));
    desk.wait(0.5);
    let soldier = desk.state.movables.iter().find(|m| m.player == 0 && m.visible && m.kind.is_soldier()).map(|m| (m.id, m.pos));
    let Some((id, pos)) = soldier else { return eprintln!("skipped: nobody has a soldier outside") };
    desk.table.show_place(pos.xy().0 as u16, pos.xy().1 as u16);
    desk.wait(0.5);
    let at = desk.at_point(0, desk.state.movables.get(id).unwrap().pos);
    desk.drag((at.0 - 60.0, at.1 - 70.0), (at.0 + 60.0, at.1 + 50.0));
    desk.wait(0.3);
    desk.draw("solid-chosen");
    assert!(!desk.table.place(0).me.selection.is_empty());
    let to = (at.0 + 90.0, at.1 - 60.0);
    desk.mouse(to);
    let wanted = desk.table.place(0).pointed(desk.table.shared()).unwrap();
    desk.click_with(MouseButton::Right, to);
    let wanted = Pos::new(wanted.0.into(), wanted.1.into());
    let goes = desk.orders.iter().any(|order| match order {
        (0, Command::Move { to, .. } | Command::MoveAs { to, .. }) => to.distance(wanted) <= 1,
        _ => false,
    });
    assert!(goes, "nobody goes to {wanted:?}: {:?}", desk.orders);
}

/// Each has their own way of looking, and who comes later gets theirs while the match goes on.
#[test]
fn several_people_look_in_their_own_way() {
    let Some(mut desk) = solid(&[Some(0), None], (1600, 700)) else { return };
    let seat = |player| Seat { player, name: String::new() };
    desk.table.set_seats(&desk.state, vec![seat(Some(0)), seat(None), seat(Some(1))]).unwrap();
    desk.frame();
    desk.draw("solid-three");
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    desk.draw("solid-three");
}

/// A savegame is loaded while it is seen in 3D.
#[test]
fn another_state_is_another_land() {
    let Some(mut desk) = solid(&[Some(0)], WINDOW) else { return };
    let other = trial::meadow((SIZE.0 + 20, SIZE.1 + 10), &[People::Asian, People::Amazon], Rules::default());
    desk.state = other;
    desk.table.reset(&desk.state);
    desk.frame();
    desk.draw("solid-other-coming");
    desk.table.finish_solid(&desk.gpu, &desk.state);
    assert_eq!(desk.table.solid(), Solid::On);
    desk.frame();
    desk.draw("solid-other");
    points_right(&mut desk, "in the other land");
}
