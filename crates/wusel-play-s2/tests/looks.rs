// SPDX-License-Identifier: GPL-3.0-or-later

//! Other options while a match runs, above all the pictures of another game: nothing else of the
//! match changes, and the way back leads to where one was.

mod common;

use common::*;
use std::time::Instant;
use wusel_input::device::PadButton;
use wusel_input::key::Key;
use wusel_play_s2::options::Options;
use wusel_play_s2::{Out, Style};
use wusel_s2::State;
use wusel_s2::data::BuildingType;
use wusel_s2::opening::build_near_headquarters;
use wusel_ui_s2::game::{Action, Point};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::window::Window;

/// Both games are here, and two people.
fn desk(options: Options) -> Option<Desk> {
    desk_of(&[Some(0), None], options)
}

fn desk_of(seats: &[Option<u8>], options: Options) -> Option<Desk> {
    let (s2, s4) = (folders().into_iter().next()?, folder4()?);
    Some(Desk::with(gpu()?, s2, Some(s4), settlement(), seats, options, (1600, 700)))
}

fn settlement() -> State {
    use BuildingType::*;
    let mut state = wild(3);
    for player in 0..3 {
        for typ in [Woodcutter, Forester, Sawmill, Farm, Well, Storehouse, Barracks, CoalMine, Fishery, Mill] {
            build_near_headquarters(&mut state, player, typ);
        }
    }
    (0..3000).for_each(|_| state.step());
    state.take_notes();
    state
}

fn options() -> Options {
    let mut options = Options::recommended();
    options.ui.look_switch = true;
    options
}

/// Everything from Settlers IV.
fn all_four() -> Options {
    use Style::*;
    let mut options = options();
    options.styles = [SettlersFour, SettlersFour, SettlersFour, SettlersFour, SettlersFour, SettlersTwo];
    options
}

/// How much of the picture is another one, in percent.
fn change(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count() * 400 / a.len()
}

#[test]
fn to_settlers_four_and_back() {
    let Some(mut desk) = desk(options()) else { return };
    // Windows are open, and a road is being built.
    let state = desk.state.clone();
    let home = Point { x: HOMES[0].x, y: HOMES[0].y };
    for window in [Window::House(home), Window::MainMenu] {
        desk.table.open(&state, 0, window);
    }
    desk.wait(1.0);
    let known = |desk: &Desk| {
        let place = desk.table.place(0);
        format!("{:?} {:?} {:?}", place.eye, place.ui.windows(), desk.table.place(1).eye)
    };
    let (before, there) = (desk.draw("looks-before"), known(&desk));
    let state = desk.state.clone();
    let mut last = Vec::new();
    for round in 0..3 {
        let begun = Instant::now();
        desk.table.set_options(&desk.gpu, &state, all_four());
        let asked = begun.elapsed();
        desk.table.finish_looks(&desk.gpu);
        let opened = begun.elapsed();
        let (first, second) = (desk.milliseconds(), desk.milliseconds());
        eprintln!("to Settlers IV, time {}: {asked:.1?} to ask, all there after {opened:.1?}, picture {first:.1} ms, the next {second:.1} ms", round + 1);
        let four = desk.draw("looks-four");
        assert!(change(&before, &four) > 50, "only {} % is different", change(&before, &four));
        assert!(last.is_empty() || last == four, "the second time it looks different");
        last = four;
        assert!(known(&desk) == there, "a view or a window is not where it was");
        let begun = Instant::now();
        desk.table.set_options(&desk.gpu, &state, options());
        let asked = begun.elapsed();
        desk.table.finish_looks(&desk.gpu);
        eprintln!("and back: {asked:.1?} to ask, picture {:.1} ms", desk.milliseconds());
        assert!(desk.draw("looks-back") == before, "the way back leads elsewhere");
    }
    // The match goes on, and the old pictures are to be seen until the others are there.
    desk.table.set_options(&desk.gpu, &state, all_four());
    desk.wait(0.5);
}

/// Only what belongs to it changes; a mixture is possible.
#[test]
fn a_mixture() {
    let Some(mut desk) = desk(options()) else { return };
    let before = desk.draw("looks-one");
    let mut mixed = options();
    mixed.styles[0] = Style::SettlersFour;
    let state = desk.state.clone();
    desk.table.set_options(&desk.gpu, &state, mixed);
    desk.table.finish_looks(&desk.gpu);
    let houses = desk.draw("looks-houses");
    let part = change(&before, &houses);
    assert!((1..40).contains(&part), "{part} % for the houses alone");
    desk.table.set_options(&desk.gpu, &state, options());
    desk.table.finish_looks(&desk.gpu);
    assert!(desk.draw("looks-one") == before);
}

/// In a window nobody waits for the pictures: the old ones stay until the others are there, and
/// then those are complete.
#[test]
fn nothing_stands_still() {
    let Some(mut desk) = desk(options()) else { return };
    let quiet = (0..20).map(|_| desk.milliseconds()).fold(0.0, f32::max);
    let before = desk.draw("smooth-before");
    let state = desk.state.clone();
    for (way, options) in [("there", all_four()), ("back", options()), ("there again", all_four())] {
        desk.table.set_options(&desk.gpu, &state, options);
        let begun = Instant::now();
        let mut longest = (0.0, 0);
        let mut pictures = 0;
        while desk.table.is_changing_looks() {
            let took = desk.milliseconds();
            pictures += 1;
            if took > longest.0 {
                longest = (took, pictures);
            }
            assert!(begun.elapsed().as_secs() < 30, "the others never come");
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        let all = begun.elapsed();
        let first = (0..3).map(|_| desk.milliseconds()).collect::<Vec<_>>();
        eprintln!("{way}: {all:.1?}, {pictures} pictures, the longest {:.1} ms (number {}), with the others {first:.1?} ms; before {quiet:.1} ms", longest.0, longest.1);
        let now = desk.draw("smooth-now");
        desk.table.finish_looks(&desk.gpu);
        assert!(desk.draw("smooth-complete") == now, "something was missing");
        assert_eq!(change(&before, &now) > 50, way != "back");
    }
}

/// The key and the button ask for it, if the player wants them to.
#[test]
fn a_key_and_a_button() {
    let Some(mut desk) = desk_of(&[Some(0)], options()) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).iter().filter(|o| matches!(o, Out::SwitchLook)).count();
    asked(&mut desk);
    desk.key(Key::F7);
    assert_eq!(asked(&mut desk), 1);
    let state = desk.state.clone();
    desk.table.open(&state, 0, Window::MainMenu);
    desk.wait(0.5);
    let button = |act: &Act| matches!(act, Act::Game(Action::SwitchLook));
    let at = desk.at_control(0, button);
    desk.click(at);
    assert_eq!(asked(&mut desk), 1);

    let mut without = options();
    without.ui.look_switch = false;
    desk.table.set_options(&desk.gpu, &state, without);
    desk.wait(0.1);
    assert!(desk.find_control(0, button).is_none());
    desk.key(Key::F7);
    assert_eq!(asked(&mut desk), 0);
}

/// The way to the settings: a key and a button as the option says, for fingers the button.
#[test]
fn the_settings() {
    let Some(mut desk) = desk_of(&[Some(0)], options()) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).iter().filter(|o| matches!(o, Out::Settings)).count();
    let button = |act: &Act| matches!(act, Act::Game(Action::Settings));
    let with = |settings, touch_settings| {
        let mut options = options();
        (options.ui.settings, options.ui.touch_settings) = (settings, touch_settings);
        options
    };
    let state = desk.state.clone();
    desk.table.set_options(&desk.gpu, &state, with(true, false));
    desk.table.open(&state, 0, Window::MainMenu);
    desk.wait(0.5);
    let at = desk.at_control(0, button);
    desk.draw("settings-menu");
    asked(&mut desk);
    desk.click(at);
    assert_eq!(asked(&mut desk), 1);

    // the choice of a controller comes by there, too
    desk.plug(1);
    let reached = (0..25).any(|n| {
        (0..4).for_each(|_| desk.press(1, PadButton::East));
        desk.press(1, PadButton::North);
        desk.wait(0.1);
        (0..n / 5).for_each(|_| desk.press(1, PadButton::Down));
        (0..n % 5).for_each(|_| desk.press(1, PadButton::Right));
        desk.press(1, PadButton::South);
        desk.wait(0.1);
        asked(&mut desk) == 1
    });
    assert!(reached, "not with a controller");
    (0..4).for_each(|_| desk.press(1, PadButton::East));
    desk.unplug(1);

    desk.table.set_options(&desk.gpu, &state, with(false, true));
    desk.wait(0.1);
    assert!(desk.find_control(0, button).is_none(), "the mouse has no button of its own");
    desk.tap((800.0, 650.0));
    desk.table.open(&state, 0, Window::MainMenu);
    desk.wait(0.1);
    let at = desk.at_control(0, button);
    desk.tap(at);
    assert_eq!(asked(&mut desk), 1);

    desk.table.set_options(&desk.gpu, &state, with(false, false));
    desk.wait(0.1);
    assert!(desk.find_control(0, button).is_none());
}

/// Other options apply at once, too.
#[test]
fn everything_else() {
    let Some(mut desk) = desk(options()) else { return };
    let state = desk.state.clone();
    desk.table.place_mut(0).eye.zoom = 0.4;
    desk.table.set_options(&desk.gpu, &state, Options::vanilla());
    desk.table.finish_looks(&desk.gpu);
    desk.wait(0.1);
    assert_eq!(desk.table.place(0).eye.zoom, 1.0, "the original knows two sizes");
    let vanilla = desk.draw("looks-vanilla");
    let fresh = Desk::with(gpu().unwrap(), folders().remove(0), None, desk.state.clone(), &[Some(0), None], Options::vanilla(), desk.size);
    let (own, new) = (desk.table.shared(), fresh.table.shared());
    assert!(own.options == new.options);
    desk.table.set_options(&desk.gpu, &state, options());
    desk.table.finish_looks(&desk.gpu);
    assert!(desk.draw("looks-again") != vanilla);
}
