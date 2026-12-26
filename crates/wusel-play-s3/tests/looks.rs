// SPDX-License-Identifier: GPL-3.0-or-later

//! Other options while a match runs, above all the pictures of another game: nothing else of the
//! match changes, and the way back leads to where one was.

use crate::common;
use common::*;
use std::time::Instant;
use wusel_input::device::{MouseButton, PadButton};
use wusel_input::key::Key;
use wusel_play_s3::options::{Options, Style};
use wusel_play_s3::{Files, Guise, Mode, Out, trial};
use wusel_s3::kinds::{BuildingKind, People};
use wusel_s3::state::{Options as Rules, State};
use wusel_ui_s3::game::{Action, Standing, Sums};
use wusel_ui_s3::item::Act;
use wusel_ui_s3::pages::Page;

const OWN: [People; 4] = [People::Roman, People::Egyptian, People::Asian, People::Amazon];

fn settlement(peoples: &[People]) -> State {
    let mut state = trial::meadow((230, 180), peoples, Rules::default());
    let mut builders = trial::Builders::new(&mut state, 0);
    while state.now < 6 * 60_000 {
        builders.go_on(&mut state);
        state.step();
    }
    state.take_notices();
    state
}

/// Both games are here, and two people.
fn desk(options: Options, guises: &[Option<Guise>]) -> Option<Desk> {
    desk_of(&[Some(0), None], &OWN, options, guises)
}

fn desk_of(
    seats: &[Option<u8>],
    peoples: &[People],
    options: Options,
    guises: &[Option<Guise>],
) -> Option<Desk> {
    let files = Files { s3: folder()?, s4: Some(folder4()?) };
    Some(Desk::dressed(gpu()?, files, settlement(peoples), seats, options, (1600, 700), guises))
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
    options.styles = [SettlersFour, SettlersFour, SettlersFour, SettlersFour, SettlersFour, SettlersThree];
    options
}

/// How much of the picture is another one, in percent.
fn change(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count() * 400 / a.len()
}

/// `guises`: some have a tribe of Settlers IV already.
fn to_and_fro(peoples: &[People], guises: &[Option<Guise>], name: &str) {
    let Some(mut desk) = desk_of(&[Some(0), None], peoples, options(), guises) else { return };
    let house = desk.state.buildings.iter().find(|b| b.player == 0 && b.kind != BuildingKind::Tower).map(|b| b.id);
    assert!(house.is_some());
    desk.table.place_mut(0).show(Page::Stock);
    desk.wait(1.0);
    let known = |desk: &Desk| [0, 1].map(|i| format!("{:?} {:?}", desk.table.place(i).me.eye, desk.table.place(i).ui.page()));
    let (before, there) = (desk.draw(&format!("{name}-before")), known(&desk));
    let state = desk.state.clone();
    let mut last = Vec::new();
    for round in 0..3 {
        let begun = Instant::now();
        desk.table.set_options(&state, all_four());
        let asked = begun.elapsed();
        desk.table.finish_looks();
        let opened = begun.elapsed();
        let (first, second) = (desk.milliseconds(), desk.milliseconds());
        eprintln!("{name}: to Settlers IV, time {}: {asked:.1?} to ask, all there after {opened:.1?}, picture {first:.1} ms, the next {second:.1} ms", round + 1);
        let four = desk.draw(&format!("{name}-four"));
        assert!(change(&before, &four) > 40, "only {} % is different", change(&before, &four));
        assert!(last.is_empty() || last == four, "the second time it looks different");
        last = four;
        assert!(known(&desk) == there, "a view or a page is not where it was");
        let begun = Instant::now();
        desk.table.set_options(&state, options());
        let asked = begun.elapsed();
        desk.table.finish_looks();
        eprintln!("{name}: and back: {asked:.1?} to ask, picture {:.1} ms", desk.milliseconds());
        assert!(desk.draw(&format!("{name}-back")) == before, "the way back leads elsewhere");
    }
    // The match goes on, and the old pictures are to be seen until the others are there.
    desk.table.set_options(&state, all_four());
    desk.wait(0.5);
}

#[test]
fn to_settlers_four_and_back() {
    to_and_fro(&OWN, &[], "looks");
}

/// Whoever chose a tribe before the match keeps it, and the others follow the option.
#[test]
fn with_a_guise() {
    to_and_fro(&OWN, &[Some(Guise::Mayan), None, Some(Guise::Roman)], "guises");
}

/// A people of Settlers IV has no other pictures than its own.
#[test]
fn with_a_guest() {
    to_and_fro(&[People::Roman, People::Viking, People::Asian, People::Trojan], &[], "guest");
}

/// In a window nobody waits for the pictures: the old ones stay until the others are there, and
/// then those are complete.
#[test]
fn nothing_stands_still() {
    let Some(mut desk) = desk(options(), &[]) else { return };
    desk.table.place_mut(0).show(Page::Stock);
    desk.wait(0.5);
    let quiet = (0..20).map(|_| desk.milliseconds()).fold(0.0, f32::max);
    let before = desk.draw("smooth-before");
    let state = desk.state.clone();
    for (way, options) in [("there", all_four()), ("back", options()), ("there again", all_four())] {
        desk.table.set_options(&state, options);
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
        desk.table.finish_looks();
        assert!(desk.draw("smooth-complete") == now, "something was missing");
        assert_eq!(change(&before, &now) > 40, way != "back");
    }
}

/// The key and the button ask for it, if the player wants them to.
#[test]
fn a_key_and_a_button() {
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, options(), &[]) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).iter().filter(|o| matches!(o, Out::SwitchLook)).count();
    asked(&mut desk);
    desk.key(Key::F7);
    assert_eq!(asked(&mut desk), 1);
    desk.table.place_mut(0).show(Page::System);
    desk.wait(0.5);
    let button = |act: &Act| matches!(act, Act::Game(Action::SwitchLook));
    let at = desk.at_control(0, button);
    desk.click(at);
    assert_eq!(asked(&mut desk), 1);
    desk.draw("looks-menu");

    let mut without = options();
    without.ui.look_switch = false;
    let state = desk.state.clone();
    desk.table.set_options(&state, without);
    desk.wait(0.1);
    assert!(!desk.has_control(0, button));
    desk.key(Key::F7);
    assert_eq!(asked(&mut desk), 0);
}

/// How the match stands: a button and a key, both only with the option. The client gives the
/// numbers while somebody reads them.
#[test]
fn the_statistics() {
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, options(), &[]) else { return };
    let button = |act: &Act| matches!(act, Act::Show(Page::Standing));
    let state = desk.state.clone();
    for on in [false, true] {
        let mut options = options();
        options.ui.statistics = on;
        desk.table.set_options(&state, options);
        desk.key(Key::F8);
        assert_eq!(desk.table.reads_standing(), on);
        if on {
            desk.key(Key::F8);
            assert!(!desk.table.reads_standing());
        }
        desk.table.place_mut(0).show(Page::System);
        desk.wait(0.5);
        assert_eq!(desk.has_control(0, button), on);
        if !on {
            desk.table.place_mut(0).show(Page::System);
        }
    }
    let at = desk.at_control(0, button);
    desk.click(at);
    assert!(desk.table.reads_standing());
    let leaf = |act: &Act| matches!(act, Act::First(1));
    assert!(!desk.has_control(0, leaf));
    let table = |name: &str| Sums { name: name.into(), columns: vec!["Land".into()], rows: vec![([200, 0, 0], "Anna".into(), vec!["7".into()])] };
    desk.table.client().standing = Some(Standing { tables: vec![table("One"), table("Two")], courses: Vec::new() }.into());
    desk.wait(0.1);
    let at = desk.at_control(0, leaf);
    desk.click(at);
    assert!(desk.table.reads_standing());
}

/// The key for the production chains leads to the building that is selected.
#[test]
fn the_production_chains() {
    let with = |chains| {
        let mut options = options();
        options.ui.chains = chains;
        options
    };
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, with(true), &[]) else { return };
    let asked = |desk: &mut Desk| -> Vec<Option<String>> {
        let chains = |o| if let Out::Chains { house, .. } = o { Some(house) } else { None };
        std::mem::take(&mut desk.outs).into_iter().filter_map(chains).collect()
    };
    asked(&mut desk);
    desk.key_with(Key::ShiftLeft, Key::F1);
    assert_eq!(asked(&mut desk), [None]);
    let own = desk.state.buildings.iter().find(|b| b.player == 0 && b.is_finished()).map(|b| (b.id, b.kind.name().to_string()));
    let (id, name) = own.expect("a building");
    desk.table.place_mut(0).me.selection.choose_building(id);
    desk.wait(0.1);
    desk.key_with(Key::ShiftLeft, Key::F1);
    assert_eq!(asked(&mut desk), [Some(name)]);

    let state = desk.state.clone();
    desk.table.set_options(&state, with(false));
    desk.key_with(Key::ShiftLeft, Key::F1);
    assert_eq!(asked(&mut desk), []);
}

/// The key for the page that compares everybody, and nothing without the option.
#[test]
fn the_statistics_of_the_match() {
    let with = |standing| {
        let mut options = options();
        options.ui.standing = standing;
        options
    };
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, with(true), &[]) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).into_iter().filter(|o| matches!(o, Out::Standing)).count();
    asked(&mut desk);
    desk.key_with(Key::ShiftLeft, Key::F8);
    assert_eq!(asked(&mut desk), 1);
    let state = desk.state.clone();
    desk.table.set_options(&state, with(false));
    desk.key_with(Key::ShiftLeft, Key::F8);
    assert_eq!(asked(&mut desk), 0);
}

/// Whoever plays alone finds the panel for trying things in the game menu, and nobody else does.
#[test]
fn a_way_to_the_simulation() {
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, options(), &[]) else { return };
    let button = |act: &Act| matches!(act, Act::All(all) if all.contains(&Act::Game(Action::TryThings)));
    desk.table.place_mut(0).show(Page::System);
    for tries in [false, true] {
        desk.table.mode(Mode { tries, ..Mode::default() });
        desk.wait(0.5);
        assert_eq!(desk.find_control(0, button).is_some(), tries);
    }
    desk.outs.clear();
    desk.click(desk.at_control(0, button));
    desk.wait(0.5);
    assert!(desk.outs.iter().any(|o| matches!(o, Out::TryThings)), "{:?}", desk.outs);
    assert!(desk.find_control(0, button).is_none());
}

/// Something of the client lies beside the page of a building: what happens on it is for the client, all
/// else for the match, and the client learns which building is selected.
#[test]
fn beside_the_page_of_a_building() {
    use wusel_input::cover::What;
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, options(), &[]) else { return };
    let asked = |desk: &mut Desk| -> Vec<What> {
        std::mem::take(&mut desk.outs).into_iter().filter_map(|o| if let Out::Covered { seat: 0, done } = o { Some(done.what) } else { None }).collect()
    };
    let state = desk.state.clone();
    assert_eq!(desk.table.house(&state, 0), None);
    let own = state.buildings.iter().find(|b| b.player == 0 && b.is_finished()).map(|b| (b.id, b.kind.name().to_string()));
    let (id, name) = own.expect("a building");
    desk.table.place_mut(0).me.selection.choose_building(id);
    desk.wait(0.3);
    let (of, [x, y, w, h]) = desk.table.house(&state, 0).expect("its page");
    assert_eq!(of, name);
    assert!(w > 50.0 && h > 50.0, "{w} x {h}");
    // right of the page, over the land, where a click would choose something else
    let at = (x + w + 60.0, y + 60.0);
    desk.table.lay_over(0, Some([at.0 - 50.0, at.1 - 50.0, 100.0, 100.0]));
    desk.click(at);
    assert_eq!(asked(&mut desk), [What::Moved, What::Click { down: true }, What::Click { down: false }]);
    desk.click_with(MouseButton::Right, at);
    assert!(asked(&mut desk).iter().all(|w| *w == What::Moved), "no order is given through it");
    desk.key(Key::Escape);
    assert_eq!(asked(&mut desk), [What::Back]);
    assert_eq!(desk.table.house(&state, 0).map(|h| h.0), Some(name), "the match has heard of nothing");
    desk.table.lay_over(0, None);
    desk.key(Key::Escape);
    assert_eq!(asked(&mut desk), []);
}

/// The help tells what the buttons do that can be seen, and which building is selected.
#[test]
fn all_help() {
    let with = |help| {
        let mut options = options();
        options.ui.help = help;
        options
    };
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, with(true), &[]) else { return };
    let asked = |desk: &mut Desk| -> Vec<Box<wusel_input::lookup::Asked>> {
        let help = |o| if let Out::Help(asked) = o { Some(asked) } else { None };
        std::mem::take(&mut desk.outs).into_iter().filter_map(help).collect()
    };
    asked(&mut desk);
    desk.key(Key::F1);
    let all = asked(&mut desk);
    assert_eq!(all.len(), 1);
    assert!(all[0].seen.len() > 8 && all[0].player == Some(1), "{:?}", all[0].seen);
    assert!(all[0].seen.iter().all(|s| s.at[2] > 0.0 && s.at[3] > 0.0 && !s.name.is_empty()));
    let own = desk.state.buildings.iter().find(|b| b.player == 0 && b.is_finished()).map(|b| (b.id, b.kind.name().to_string()));
    let (id, name) = own.expect("a building");
    desk.table.place_mut(0).me.selection.choose_building(id);
    desk.wait(0.1);
    let at = desk.at_control(0, |act: &Act| matches!(act, Act::Game(Action::Help)));
    desk.click(at);
    let all = asked(&mut desk);
    assert_eq!((all.len(), all[0].house.clone()), (1, Some(name)));

    let state = desk.state.clone();
    desk.table.set_options(&state, with(false));
    desk.wait(0.1);
    assert!(!desk.has_control(0, |act: &Act| matches!(act, Act::Game(Action::Help))));
    desk.key(Key::F1);
    assert_eq!(asked(&mut desk), []);
}

/// The way to the settings: a key and a button as the option says, for fingers the button.
#[test]
fn the_settings() {
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, options(), &[]) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).iter().filter(|o| matches!(o, Out::Settings)).count();
    let button = |act: &Act| matches!(act, Act::Game(Action::AllSettings));
    let with = |settings, touch_settings| {
        let mut options = options();
        (options.ui.all_settings, options.ui.touch_settings) = (settings, touch_settings);
        options
    };
    let state = desk.state.clone();
    // (the same key with the keys of the original, and F11 is that for the full screen)
    let mut original = with(true, false);
    original.keys = Default::default();
    desk.table.set_options(&state, original);
    asked(&mut desk);
    desk.key_with(Key::ShiftLeft, Key::F12);
    assert_eq!(asked(&mut desk), 1);
    desk.table.set_options(&state, with(true, false));
    desk.key(Key::F11);
    assert_eq!(asked(&mut desk), 0);
    desk.key_with(Key::ShiftLeft, Key::F12);
    assert_eq!(asked(&mut desk), 1);
    desk.table.place_mut(0).show(Page::System);
    desk.wait(0.5);
    let at = desk.at_control(0, button);
    desk.draw("settings-menu");
    desk.click(at);
    assert_eq!(asked(&mut desk), 1);

    // the choice of a controller comes by there, too
    desk.plug(1);
    let reached = (0..20).any(|n| {
        (0..4).for_each(|_| desk.press(1, PadButton::East));
        desk.table.place_mut(0).show(Page::System);
        (0..n / 2).for_each(|_| desk.press(1, PadButton::Down));
        (0..n % 2).for_each(|_| desk.press(1, PadButton::Right));
        desk.press(1, PadButton::South);
        desk.wait(0.1);
        asked(&mut desk) == 1
    });
    assert!(reached, "not with a controller");
    (0..4).for_each(|_| desk.press(1, PadButton::East));
    desk.unplug(1);

    desk.table.set_options(&state, with(false, true));
    desk.wait(0.1);
    assert!(!desk.has_control(0, button), "the mouse has no button of its own");
    desk.key_with(Key::ShiftLeft, Key::F12);
    assert_eq!(asked(&mut desk), 0);
    desk.tap((800.0, 650.0));
    desk.table.place_mut(0).show(Page::System);
    desk.wait(0.1);
    let at = desk.at_control(0, button);
    desk.tap(at);
    assert_eq!(asked(&mut desk), 1);

    desk.table.set_options(&state, with(false, false));
    desk.wait(0.1);
    assert!(!desk.has_control(0, button));
}

/// The way to the makers of the program: a key, and a button whose page is gone before the picture
/// is taken.
#[test]
fn a_report() {
    let with = |report| {
        let mut options = options();
        options.ui.report = report;
        options
    };
    let Some(mut desk) = desk_of(&[Some(0)], &OWN, with(true), &[]) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).iter().filter(|o| matches!(o, Out::Report { player: Some(0), .. })).count();
    let button = |act: &Act| matches!(act, Act::All(all) if all.contains(&Act::Game(Action::Report)));
    asked(&mut desk);
    desk.key_with(Key::ControlLeft, Key::F11);
    assert_eq!(asked(&mut desk), 1);
    desk.table.place_mut(0).show(Page::System);
    desk.wait(0.5);
    let at = desk.at_control(0, button);
    desk.draw("report-menu");
    desk.click(at);
    assert_eq!(asked(&mut desk), 1);
    desk.wait(0.5);
    assert!(!desk.has_control(0, button), "the menu is still open");

    let state = desk.state.clone();
    desk.table.set_options(&state, with(false));
    desk.table.place_mut(0).show(Page::System);
    desk.wait(0.5);
    assert!(!desk.has_control(0, button));
}

/// Other options apply at once, too.
#[test]
fn everything_else() {
    let Some(mut desk) = desk(options(), &[]) else { return };
    let state = desk.state.clone();
    desk.table.place_mut(0).me.eye.zoom = 0.4;
    desk.table.place_mut(0).me.own.messages = 3;
    desk.table.set_options(&state, Options::vanilla());
    desk.wait(0.1);
    let me = &desk.table.place(0).me;
    assert_eq!(me.eye.zoom, 1.0, "the original knows one size");
    assert_eq!(me.own.messages, 3, "what somebody set in the game's own window stays");
    assert!(desk.table.shared().options == Options::vanilla());
}
