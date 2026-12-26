// SPDX-License-Identifier: GPL-3.0-or-later

//! People at the table, by their devices only: a woodcutter with a road, by
//! mouse, by touch and by controller.

use crate::common;
use common::*;
use wusel_drawings::pointers::Sign;
use wusel_input::action::Action as Do;
use wusel_input::device::{MouseButton, PadButton, TouchPhase};
use wusel_input::key::Key;
use wusel_play_s2::Out;
use wusel_play_s2::names;
use wusel_play_s2::options::Options;
use wusel_s2::commands::Command;
use wusel_s2::data::BuildingType;
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::object::Kind;
use wusel_ui_s2::game::{Action, Building, Point};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::window::Window;

fn builds_woodcutter(act: &Act) -> bool {
    match act {
        Act::Game(Action::Build(_, building)) => *building == Building::Woodcutter,
        Act::All(all) => all.iter().any(builds_woodcutter),
        _ => false,
    }
}

fn starts_road(act: &Act) -> bool {
    matches!(act, Act::StartRoad { water: false, .. })
}

/// The site is there, and the road to it brings the builder.
fn check(desk: &mut Desk, at: Pt, home_flag: Pt) {
    let flag = desk.state.world.next(at, Dir::SE);
    let build = Command::Build { building: BuildingType::Woodcutter, at };
    assert_eq!(desk.orders[0], (0, build));
    let Some((0, Command::BuildRoad { from, route, boats: false })) = desk.orders.get(1) else {
        panic!("no road: {:?}", desk.orders);
    };
    let end = route.iter().fold(*from, |p, &d| desk.state.world.next(p, d));
    assert_eq!((*from, end), (flag, home_flag));
    assert!(desk.table.place(0).ui.road().is_none());
    for _ in 0..240 {
        desk.wait(1.0);
        let object = desk.state.object_at(at).and_then(|id| desk.state.obj(id));
        if matches!(object.map(|o| &o.kind), Some(Kind::Building(_))) {
            return;
        }
    }
    panic!("the woodcutter was not finished");
}

fn desk(seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Option<(Desk, Pt, Pt)> {
    let folder = folders().into_iter().next()?;
    let state = meadow();
    let at = free_place(&state, 0, BuildingType::Woodcutter, 5);
    let home_flag = state.world.next(HOMES[0], Dir::SE);
    Some((Desk::new(gpu()?, folder, state, seats, options, size), at, home_flag))
}

#[test]
fn by_mouse() {
    for options in [Options::vanilla(), Options::vanilla_plus(), Options::recommended()] {
        let Some((mut desk, at, home_flag)) = desk(&[Some(0)], options, (1280, 720)) else { return };
        desk.click(desk.at_node(0, at));
        assert_eq!(desk.table.place(0).ui.windows(), [Window::Node(names::point(at))]);
        // The largest houses are shown first, the huts are on their own page.
        desk.click(desk.at_control(0, |a| *a == Act::Sub(0)));
        desk.click(desk.at_control(0, builds_woodcutter));
        desk.wait(0.2);
        assert!(desk.table.place(0).ui.windows().is_empty());
        let flag = desk.state.world.next(at, Dir::SE);
        desk.click(desk.at_node(0, flag));
        desk.click(desk.at_control(0, starts_road));
        assert!(desk.table.place(0).ui.road().is_some());
        let goal = desk.at_node(0, home_flag);
        desk.mouse(goal);
        desk.frame();
        assert_eq!(desk.table.pointers(), [(Sign::Road, goal)]);
        desk.click(goal);
        desk.frame();
        assert_eq!(desk.table.pointers()[0].0, Sign::Arrow);
        check(&mut desk, at, home_flag);
        assert!(!desk.sounds.is_empty());
    }
}

/// A flag, and a road from flag to flag, with the right button alone.
#[test]
fn quick_orders_by_mouse() {
    let Some((mut desk, at, home_flag)) = desk(&[Some(0)], Options::recommended(), (1280, 720)) else { return };
    desk.mouse(desk.at_node(0, at));
    for down in [true, false] {
        desk.button(MouseButton::Right, down);
    }
    desk.wait(0.1);
    assert_eq!(desk.orders, [(0, Command::SetFlag { at })]);
    for down in [true, false] {
        desk.button(MouseButton::Right, down);
    }
    assert!(desk.table.place(0).ui.road().is_some());
    desk.click(desk.at_node(0, home_flag));
    assert!(matches!(&desk.orders[1], (0, Command::BuildRoad { from, .. }) if *from == at));
}

#[test]
fn by_touch() {
    let Some((mut desk, at, home_flag)) = desk(&[Some(0)], Options::recommended(), (2400, 1080)) else { return };
    // The first touch tells that there is no pointer.
    desk.finger(1, TouchPhase::Down, (5.0, 5.0));
    desk.finger(1, TouchPhase::Cancel, (5.0, 5.0));
    desk.tap(desk.at_node(0, at));
    desk.tap(desk.at_control(0, |a| *a == Act::Sub(0)));
    desk.tap(desk.at_control(0, builds_woodcutter));
    let flag = desk.state.world.next(at, Dir::SE);
    desk.tap(desk.at_node(0, flag));
    desk.tap(desk.at_control(0, starts_road));
    desk.tap(desk.at_node(0, home_flag));
    check(&mut desk, at, home_flag);

    // One finger moves the map, two make it larger.
    let before = desk.at_node(0, at);
    desk.finger(1, TouchPhase::Down, (1200.0, 500.0));
    (1..=20).for_each(|i| desk.finger(1, TouchPhase::Move, (1200.0 + 10.0 * i as f32, 500.0)));
    desk.finger(1, TouchPhase::Up, (1400.0, 500.0));
    let after = desk.at_node(0, at);
    assert!((after.0 - before.0 - 200.0).abs() < 40.0 && (after.1 - before.1).abs() < 2.0, "{before:?} {after:?}");
    let zoom = desk.table.place(0).eye.zoom;
    desk.finger(1, TouchPhase::Down, (1100.0, 500.0));
    desk.finger(2, TouchPhase::Down, (1300.0, 500.0));
    for i in 1..=30 {
        desk.finger(1, TouchPhase::Move, (1100.0 - 10.0 * i as f32, 500.0));
        desk.finger(2, TouchPhase::Move, (1300.0 + 10.0 * i as f32, 500.0));
    }
    desk.finger(1, TouchPhase::Up, (800.0, 500.0));
    desk.finger(2, TouchPhase::Up, (1600.0, 500.0));
    assert!(desk.table.place(0).eye.zoom > zoom * 1.5, "{zoom} {}", desk.table.place(0).eye.zoom);
}

#[test]
fn by_controller() {
    let Some((mut desk, at, home_flag)) = desk(&[Some(0)], Options::recommended(), (1280, 720)) else { return };
    desk.plug(1);
    desk.steer(0, 1, at);
    desk.press(1, PadButton::South);
    desk.wait(0.1);
    assert_eq!(desk.table.place(0).ui.windows(), [Window::Node(names::point(at))]);
    // The choice begins at the farm. Left to the pages and the huts; the
    // hunter's is below, the first of that row is the woodcutter's.
    use PadButton::{Down, Left, South};
    for button in [Left, Left, Left, South, Down, Left, Left, Left, Left, South] {
        desk.press(1, button);
    }
    desk.wait(0.2);
    let flag = desk.state.world.next(at, Dir::SE);
    desk.steer(0, 1, flag);
    desk.press(1, PadButton::West);
    assert!(desk.table.place(0).ui.road().is_some());
    desk.steer(0, 1, home_flag);
    desk.press(1, PadButton::South);
    check(&mut desk, at, home_flag);
}

/// Two people play one player, a third has their own; each has a pointer.
#[test]
fn several_people() {
    let Some((mut desk, at, _)) = desk(&[Some(0), Some(0), Some(1)], Options::recommended(), (1920, 1080)) else {
        return;
    };
    for n in 1..=3 {
        desk.plug(n);
        assert!(desk.table.place(n as usize - 1).waiting);
        desk.press(n, PadButton::South);
        assert!(!desk.table.place(n as usize - 1).waiting);
    }
    desk.wait(0.1);
    desk.steer(1, 2, at);
    desk.press(2, PadButton::South);
    desk.steer(2, 3, HOMES[1]);
    desk.press(3, PadButton::South);
    let windows = |desk: &Desk, seat: usize| desk.table.place(seat).ui.windows();
    assert_eq!(windows(&desk, 0), []);
    assert_eq!(windows(&desk, 1), [Window::Node(names::point(at))]);
    assert_eq!(windows(&desk, 2), [Window::House(Point { x: HOMES[1].x, y: HOMES[1].y })]);
    // One controller's battery is empty: the match waits, the others stay.
    desk.unplug(2);
    assert!(desk.table.place(1).lost);
    assert!(desk.outs.iter().any(|o| matches!(o, wusel_play_s2::Out::Pause(true))));
    desk.draw("several");
    desk.plug(2);
    assert!(!desk.table.place(1).lost);
}

/// A saved game needs one tap for its name, and takes another one from the letters on the
/// screen; and whoever has had enough is let go.
#[test]
fn saves_and_leaves_by_touch() {
    use wusel_play_s2::Out;
    const PHONE: (u32, u32) = (2400, 1080);
    let mut desks = Vec::new();
    desks.extend(desk(&[Some(0)], Options::recommended(), PHONE).map(|d| d.0));
    if let Some(((folder, state), gpu)) = new_land().zip(gpu()) {
        desks.push(Desk::first(gpu, folder, state, &[Some(0)], Options::recommended(), PHONE));
    }
    for mut desk in desks {
        desk.finger(1, TouchPhase::Down, (5.0, 5.0));
        desk.finger(1, TouchPhase::Cancel, (5.0, 5.0));
        let name = "The Bay - 23 Dec 21.40";
        desk.table.client().save_name = name.into();
        // The button for the main menu: the last large one in the first game, else the second one.
        let ui = &desk.table.place(0).ui;
        let ((w, h), scale) = (ui.size(), ui.scale());
        let bar = ui.look.size(wusel_ui_s2::look::Pic::Part(wusel_ui_s2::look::Part::Bar));
        let menu = match ui.look.first.is_some() {
            true => (w / 2 - 176 + 272, h - 20),
            false => ((w - bar.w) / 2 + 44 + 37 + 18, h - bar.h + 20),
        };
        let menu = (menu.0 as f32 * scale as f32, menu.1 as f32 * scale as f32);
        let to_end = |desk: &mut Desk| {
            desk.tap(menu);
            assert_eq!(desk.table.place(0).ui.windows(), [Window::MainMenu]);
            // (in the second game over the options)
            let end = Act::Open(Window::EndGame);
            if desk.find_control(0, |a| *a == end).is_none() {
                desk.tap(desk.at_control(0, |a| *a == Act::Open(Window::GameMenu)));
            }
            desk.tap(desk.at_control(0, |a| *a == end));
        };
        let saves = |a: &Act| matches!(a, Act::All(all) if all.iter().any(|a| matches!(a, Act::Game(Action::Save(_)))));
        to_end(&mut desk);
        desk.tap(desk.at_control(0, |a| *a == Act::Open(Window::Save)));
        desk.tap(desk.at_control(0, saves));
        assert_eq!(desk.outs, [Out::Save(name.into())]);
        desk.outs.clear();
        assert_ne!(desk.table.place(0).ui.windows().last(), Some(&Window::Save));

        if !desk.table.place(0).ui.windows().is_empty() {
            desk.table.place_mut(0).ui.close_all();
        }
        to_end(&mut desk);
        desk.tap(desk.at_control(0, |a| *a == Act::Open(Window::Save)));
        desk.draw("save-by-touch");
        desk.tap(desk.at_field(0));
        assert_eq!(desk.table.place(0).ui.windows().last(), Some(&Window::Letters));
        // The system's keyboard would cover them.
        assert!(!desk.table.is_typing());
        for c in ["o", "k", "2"] {
            let key = |a: &Act| matches!(a, Act::Letter(l) if l.to_string().eq_ignore_ascii_case(c));
            desk.tap(desk.at_control(0, key));
        }
        desk.draw("letters-by-touch");
        desk.tap(desk.at_control(0, |a| *a == Act::Done));
        desk.tap(desk.at_control(0, saves));
        assert!(matches!(&desk.outs[..], [Out::Save(name)] if name.eq_ignore_ascii_case("ok2")), "{:?}", desk.outs);
        desk.outs.clear();

        desk.table.place_mut(0).ui.close_all();
        to_end(&mut desk);
        let quits = |a: &Act| matches!(a, Act::All(all) if all.contains(&Act::Game(Action::Quit)));
        desk.tap(desk.at_control(0, quits));
        assert_eq!(desk.outs, [Out::Leave]);
    }
}

/// Nothing hovers over the map while a finger is used, so the places for buildings are marked
/// and have a button; in the first game's panel, too.
#[test]
fn building_places_by_touch() {
    const PHONE: (u32, u32) = (2400, 1080);
    for (options, marked) in [(Options::vanilla(), false), (Options::vanilla_plus(), true), (Options::recommended(), true)] {
        let mut desks = Vec::new();
        desks.extend(desk(&[Some(0)], options.clone(), PHONE).map(|d| d.0));
        if let Some(((folder, state), gpu)) = new_land().zip(gpu()) {
            desks.push(Desk::first(gpu, folder, state, &[Some(0)], options, PHONE));
        }
        for mut desk in desks {
            desk.finger(1, TouchPhase::Down, (5.0, 5.0));
            desk.finger(1, TouchPhase::Cancel, (5.0, 5.0));
            desk.wait(0.1);
            let ui = &desk.table.place(0).ui;
            let first = ui.look.first.is_some();
            assert_eq!(ui.aid, Some(marked));
            let ((w, h), scale) = (ui.size(), ui.scale() as f32);
            let bar = ui.look.size(wusel_ui_s2::look::Pic::Part(wusel_ui_s2::look::Part::Bar));
            let button = match first {
                true => (w / 2 - 176 - 22, h - 20),
                false => ((w - bar.w) / 2 + 44 + 2 * 37 + 18, h - bar.h + 20),
            };
            let button = (button.0 as f32 * scale, button.1 as f32 * scale);
            desk.draw("places-by-touch");
            for on in [!marked, marked] {
                desk.tap(button);
                desk.wait(0.1);
                assert_eq!(desk.table.place(0).ui.aid, Some(on));
            }
        }
    }
}

/// Two fingers zoom out until a small map is seen as a whole; as in the original they do not.
#[test]
fn zooms_out_by_touch() {
    const PHONE: (u32, u32) = (2400, 1080);
    for (options, free) in [(Options::vanilla(), false), (Options::recommended(), true)] {
        let Some(((folder, state), gpu)) = new_land().zip(gpu()) else { return };
        let mut desk = Desk::first(gpu, folder, state, &[Some(0)], options, PHONE);
        for _ in 0..6 {
            desk.finger(1, TouchPhase::Down, (300.0, 400.0));
            desk.finger(2, TouchPhase::Down, (2100.0, 400.0));
            for x in (0..=8).map(|n| 100.0 * n as f32) {
                desk.finger(1, TouchPhase::Move, (300.0 + x, 400.0));
                desk.finger(2, TouchPhase::Move, (2100.0 - x, 400.0));
                desk.frame();
            }
            desk.finger(1, TouchPhase::Up, (1100.0, 400.0));
            desk.finger(2, TouchPhase::Up, (1300.0, 400.0));
            desk.wait(0.1);
        }
        let place = desk.table.place(0);
        let seen = [2400.0, 1080.0].map(|s| s / place.eye.zoom / place.ui.scale() as f32);
        // 64 nodes each way
        let whole = seen[0] >= 2048.0 && seen[1] >= 1280.0;
        assert_eq!(whole, free, "{seen:?}");
        desk.draw(if free { "zoomed-out" } else { "zoom-of-the-original" });
    }
}

/// A castle, a woodcutter and the road to him, in the first game.
#[test]
fn the_first_game_by_mouse() {
    for options in [Options::vanilla(), Options::vanilla_plus(), Options::recommended()] {
        let Some(((folder, state), gpu)) = new_land().zip(gpu()) else { return };
        let castle = state.best_castle().unwrap();
        let mut desk = Desk::first(gpu, folder, state, &[Some(0)], options, (1280, 960));
        // The first click only looks at the place.
        desk.click(desk.at_node(0, castle));
        assert!(desk.orders.is_empty());
        desk.click(desk.at_node(0, castle));
        assert_eq!(desk.orders, [(0, Command::PlaceCastle { at: castle })]);
        desk.wait(1.0);
        desk.orders.clear();

        let at = free_place(&desk.state, 0, BuildingType::Woodcutter, 4);
        desk.click(desk.at_node(0, at));
        if desk.table.place(0).ui.windows().is_empty() {
            desk.click(desk.at_node(0, at));
        }
        assert_eq!(desk.table.place(0).ui.windows(), [Window::Node(names::point(at))]);
        let page = |a: &Act| matches!(a, Act::Sub(_));
        for _ in 0..5 {
            if desk.find_control(0, builds_woodcutter).is_none() {
                desk.click(desk.at_control(0, page));
            }
        }
        desk.click(desk.at_control(0, builds_woodcutter));
        desk.wait(0.2);
        let build = Command::Build { building: BuildingType::Woodcutter, at };
        assert_eq!(desk.orders, [(0, build)]);
        assert!(!desk.sounds.is_empty());
        desk.draw("first");
    }
}

/// All settings from the options window of the first game: with the option for everybody,
/// without it still for whoever plays with fingers and has buttons for that.
#[test]
fn settings_in_the_first_game() {
    use wusel_play_s2::Out;
    let Some(((folder, state), gpu)) = new_land().zip(gpu()) else { return };
    let mut desk = Desk::first(gpu, folder, state, &[Some(0)], Options::recommended(), (1280, 960));
    let state = desk.state.clone();
    let button = |act: &Act| matches!(act, Act::Game(Action::Settings));
    for (all, touch, finger, there) in [(true, false, false, true), (false, true, false, false), (false, true, true, true), (false, false, true, false)] {
        let mut options = Options::recommended();
        (options.ui.settings, options.ui.touch_settings) = (all, touch);
        desk.table.set_options(&desk.gpu, options);
        if finger {
            desk.finger(1, TouchPhase::Down, (5.0, 5.0));
            desk.finger(1, TouchPhase::Cancel, (5.0, 5.0));
        }
        desk.table.open(&state, 0, Window::GameMenu);
        desk.wait(0.5);
        let at = desk.find_control(0, button);
        assert_eq!(at.is_some(), there, "{all} {touch} {finger}");
        desk.draw(&format!("first-settings-{all}-{touch}-{finger}"));
        if let Some(at) = at {
            desk.outs.clear();
            if finger { desk.tap(at) } else { desk.click(at) }
            assert_eq!(desk.outs.iter().filter(|o| matches!(o, Out::Settings)).count(), 1);
        }
    }
}

/// The same with the keyboard that a phone has itself.
#[test]
fn a_name_and_a_word_with_the_keyboard_of_the_system() {
    use wusel_input::{
        device::{EventKind, KEYBOARD},
        entry::{Entry, pieces},
    };
    use wusel_play_s2::Mode;
    let Some((mut desk, ..)) = desk(&[Some(0)], Options::recommended(), (2400, 1080)) else { return };
    let write = |desk: &mut Desk, what: &str| {
        pieces(what).into_iter().for_each(|e| desk.table.input.devices.window(KEYBOARD, e));
        desk.frame();
    };
    desk.table.uses_system_keyboard(true);
    desk.finger(1, TouchPhase::Down, (5.0, 5.0));
    desk.finger(1, TouchPhase::Cancel, (5.0, 5.0));
    desk.table.client().save_name = "The Bay".into();
    desk.table.open(&desk.state, 0, Window::Save);
    desk.frame();
    assert!(desk.table.entry().is_none(), "only who taps the field writes");
    desk.tap(desk.at_field(0));
    assert_eq!(desk.table.place(0).ui.windows(), [Window::Save], "none of our letters");
    let f = desk.table.entry().expect("somebody writes");
    let at = f.at.expect("the field is somewhere");
    assert!(f.text == "The Bay" && f.most > 10 && 0.0 < at[0] && at[0] < at[1] && at[1] < 1080.0, "{f:?}");
    // a correction at the end, and a word
    let [end, erase, done] = [Entry::End, Entry::Erase, Entry::Done].map(Entry::mark);
    write(&mut desk, &format!("{end}{erase}{erase}{erase}Hill 2"));
    assert_eq!(desk.table.entry().map(|f| f.text).as_deref(), Some("The Hill 2"));
    desk.draw("save-with-the-keyboard-of-the-system");
    // it is put away: the window stays, and what is in it
    desk.table.input.devices.window(KEYBOARD, EventKind::Entry(Entry::Closed));
    desk.frame();
    assert!(desk.table.entry().is_none() && desk.outs.is_empty());
    assert_eq!(desk.table.place(0).ui.windows(), [Window::Save]);
    desk.tap(desk.at_field(0));
    let again = desk.table.entry().expect("somebody writes again");
    assert!(again.text == "The Hill 2" && again.id != f.id);
    write(&mut desk, &done.to_string());
    assert_eq!(desk.outs, [Out::Save("The Hill 2".into())]);
    desk.frame();
    assert!(desk.table.entry().is_none());
    desk.outs.clear();

    // chat, with letters that no key has
    desk.table.mode(Mode { network: true, chat: true, ..Mode::default() });
    desk.table.place_mut(0).ui.close_all();
    desk.key(Key::Enter);
    let f = desk.table.entry().expect("somebody writes");
    assert_eq!(f.text, "");
    write(&mut desk, "Schöne Grüße");
    desk.table.input.devices.window(KEYBOARD, EventKind::Entry(Entry::Closed));
    desk.frame();
    assert!(desk.table.entry().is_none() && desk.outs.is_empty(), "not sent");
    desk.key(Key::Enter);
    assert_eq!(desk.table.entry().map(|f| f.text).as_deref(), Some("Schöne Grüße"), "and not lost");
    write(&mut desk, &format!("!{done}"));
    assert_eq!(desk.outs, [Out::Say { seat: 0, text: "Schöne Grüße!".into(), team: false }]);
    desk.outs.clear();

    // the button for fingers opens the line without any key, and puts it aside again
    desk.frame();
    assert!(!desk.table.writes(0));
    desk.table.write(0);
    desk.frame();
    assert!(desk.table.writes(0) && desk.table.entry().is_some());
    write(&mut desk, "Hello");
    desk.table.write(0);
    desk.frame();
    assert!(!desk.table.writes(0) && desk.table.entry().is_none() && desk.outs.is_empty(), "put aside, not sent");
    desk.table.write(0);
    desk.frame();
    assert_eq!(desk.table.entry().map(|f| f.text).as_deref(), Some("Hello"), "and not lost");
}

/// While the key is held there is a place for the others in every picture, and then the line ends.
#[test]
fn draws_for_allies() {
    let Some((mut desk, at, _)) = desk(&[Some(0)], Options::recommended(), (1280, 720)) else { return };
    let (from, to) = (desk.at_node(0, at), desk.at_node(0, desk.state.world.next(at, Dir::W)));
    desk.mouse(from);
    desk.outs.clear();
    desk.hold_key(Key::AltLeft, true);
    desk.hold_key(Key::KeyJ, true);
    desk.mouse(to);
    desk.frame();
    desk.hold_key(Key::KeyJ, false);
    desk.hold_key(Key::AltLeft, false);
    desk.frame();
    let drawn: Vec<_> = desk.outs.iter().filter(|o| matches!(o, Out::Signal { .. } | Out::Drawn { .. })).collect();
    let place = |o: &Out| if let Out::Signal { what: Do::Draw, at, .. } = o { Some(*at) } else { None };
    let west = desk.state.world.next(at, Dir::W);
    assert_eq!(drawn.last(), Some(&&Out::Drawn { seat: 0 }), "{drawn:?}");
    assert_eq!(drawn.iter().filter(|o| ***o == Out::Drawn { seat: 0 }).count(), 1);
    assert_eq!(drawn.first().and_then(|o| place(o)), Some((at.x, at.y)), "{drawn:?}");
    assert_eq!(drawn.iter().rev().nth(1).and_then(|o| place(o)), Some((west.x, west.y)), "{drawn:?}");
    assert!(desk.orders.is_empty(), "nothing for the rules");
}
