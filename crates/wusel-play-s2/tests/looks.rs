// SPDX-License-Identifier: GPL-3.0-or-later

//! Other options while a match runs, above all the pictures of another game: nothing else of the
//! match changes, and the way back leads to where one was.

use crate::common;
use common::*;
use std::time::Instant;
use wusel_input::device::PadButton;
use wusel_formats_s2::content::Nation;
use wusel_formats_s3::contents::People;
use wusel_input::key::Key;
use wusel_looks::equals::Tribe;
use wusel_looks::guise::Guise;
use wusel_play_s2::options::Options;
use wusel_play_s2::{Files, Mode, Out, Style};
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::BuildingType;
use wusel_s2::object::Kind;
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

/// Everything from another game.
fn all_from(style: Style) -> Options {
    let mut options = options();
    options.styles = [style, style, style, style, style, Style::Original];
    options
}

fn all_four() -> Options {
    all_from(Style::SettlersFour)
}

/// How much of the picture is another one, in percent.
fn change(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count() * 400 / a.len()
}

#[test]
fn to_other_games_and_back() {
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
    let mut games = vec![("looks-four", all_four())];
    if folder3().is_some() {
        games.push(("looks-three", all_from(Style::SettlersThree)));
    }
    let mut last: Vec<Vec<u8>> = Vec::new();
    for round in 0..3 {
        for (n, (name, options)) in games.iter().enumerate() {
            let begun = Instant::now();
            desk.table.set_options(&desk.gpu, options.clone());
            let asked = begun.elapsed();
            desk.table.finish_looks(&desk.gpu);
            let opened = begun.elapsed();
            let (first, second) = (desk.milliseconds(), desk.milliseconds());
            eprintln!("{name}, time {}: {asked:.1?} to ask, all there after {opened:.1?}, picture {first:.1} ms, the next {second:.1} ms", round + 1);
            let other = desk.draw(name);
            assert!(change(&before, &other) > 50, "{name}: only {} % is different", change(&before, &other));
            assert!(last.iter().take(n).all(|l| change(l, &other) > 50), "{name}: like the one before");
            match last.get(n) {
                Some(last) => assert!(*last == other, "{name}: the second time it looks different"),
                None => last.push(other),
            }
            assert!(known(&desk) == there, "a view or a window is not where it was");
        }
        let begun = Instant::now();
        desk.table.set_options(&desk.gpu, options());
        let asked = begun.elapsed();
        desk.table.finish_looks(&desk.gpu);
        eprintln!("and back: {asked:.1?} to ask, picture {:.1} ms", desk.milliseconds());
        assert!(desk.draw("looks-back") == before, "the way back leads elsewhere");
    }
    // The match goes on, and the old pictures are to be seen until the others are there.
    desk.table.set_options(&desk.gpu, all_four());
    desk.wait(0.5);
}

/// Each people can look like another one, of any game, among the pictures of any other.
#[test]
fn peoples() {
    let Some(mut desk) = desk(options()) else { return };
    if folder3().is_none() {
        return;
    }
    let mut show = |options: Options, name: &str| {
        desk.table.set_options(&desk.gpu, options);
        desk.table.finish_looks(&desk.gpu);
        desk.draw(name)
    };
    let choices = [
        Guise::Four(Tribe::Dark),
        Guise::Four(Tribe::Trojan),
        Guise::Three(People::Amazon),
        Guise::Three(People::Roman),
        Guise::Two(Nation::Japanese),
    ];
    for style in [Style::Original, Style::SettlersFour, Style::SettlersThree] {
        let before = show(all_from(style), "peoples-before");
        let mut seen = vec![before.clone()];
        for guise in choices {
            let mut options = all_from(style);
            options.guises = [Some(guise); 4];
            let now = show(options, &format!("peoples-{style:?}-{guise:?}").replace(['(', ')'], "-"));
            for other in &seen {
                let part = change(other, &now);
                assert!((1..60).contains(&part), "{style:?}, {guise:?}: {part} % is different");
            }
            seen.push(now);
        }
        assert!(show(all_from(style), "peoples-again") == before);
    }
}

/// Houses keep the manner of those who built them, whoever has them now; people and flags do not.
#[test]
fn conquered_houses() {
    let Some((s2, s4)) = folders().into_iter().next().zip(folder4()) else { return };
    let Some(gpu) = gpu() else { return };
    let mut state = settlement();
    let (builder, conqueror) = (state.players[0].nation, state.players[2].nation);
    assert_ne!(builder, conqueror);
    (state.players[0].nation, state.players[2].nation) = (conqueror, builder);
    let mut desk = Desk::with(gpu, s2, Some(s4), state, &[Some(0)], options(), (1600, 700));
    // the headquarters are in the middle
    let middle = |picture: Vec<u8>| -> Vec<u8> {
        picture.chunks(1600 * 4).skip(230).take(110).flat_map(|row| row[750 * 4..850 * 4].to_vec()).collect()
    };
    let before = middle(desk.draw("conquered-before"));
    let mut changed_for = |who| {
        let mut options = options();
        options.guises[wusel_play_s2::names::nation(who) as usize] = Some(Guise::Four(Tribe::Dark));
        desk.table.set_options(&desk.gpu, options);
        desk.table.finish_looks(&desk.gpu);
        change(&before, &middle(desk.draw(&format!("conquered-{who:?}"))))
    };
    let (houses, people) = (changed_for(builder), changed_for(conqueror));
    assert!(houses > 60 && people < 20, "{houses} % for the builders, {people} % for the conquerors");
}

/// The fire of a house is nobody's: it burns as everything else in the land does, not in the
/// manner of the first player.
#[test]
fn burning_houses() {
    let Some((s2, s4)) = folders().into_iter().next().zip(folder4()) else { return };
    let Some(gpu) = gpu() else { return };
    let mut state = settlement();
    let nation = state.players[0].nation;
    let finished = |typ: BuildingType| {
        let of_it = |k: &Kind| matches!(k, Kind::Building(b) if b.node.player == 0 && b.typ == typ);
        state.objects().find(|(_, o)| of_it(&o.kind)).map(|(_, o)| o.pos)
    };
    let at = finished(BuildingType::Sawmill).or(finished(BuildingType::Woodcutter)).expect("a house to burn");
    state.command(0, &Command::DestroyBuilding { at }).unwrap();
    (0..200).for_each(|_| state.step());
    let mut desk = Desk::with(gpu, s2, Some(s4), state, &[Some(0)], options(), (1600, 700));
    desk.table.show_place(at.x, at.y);
    let mut fire = |name, options| -> Vec<u8> {
        desk.table.set_options(&desk.gpu, options);
        desk.table.finish_looks(&desk.gpu);
        let picture = desk.draw(name);
        let (x, y) = desk.table.screen(0, at);
        let (x, y) = (x as usize - 20, y as usize - 25);
        picture.chunks(1600 * 4).skip(y).take(25).flat_map(|row| row[x * 4..(x + 40) * 4].to_vec()).collect()
    };
    let before = fire("burning", options());
    let mut own = options();
    own.guises[wusel_play_s2::names::nation(nation) as usize] = Some(Guise::Four(Tribe::Dark));
    let people = change(&before, &fire("burning-people", own));
    let all = change(&before, &fire("burning-all", all_four()));
    assert!(people < 10 && all > 60, "{people} % for its builders, {all} % for everything");
}

/// Only what belongs to it changes; a mixture is possible.
#[test]
fn a_mixture() {
    let Some(mut desk) = desk(options()) else { return };
    let before = desk.draw("looks-one");
    let mut mixed = options();
    mixed.styles[0] = Style::SettlersFour;
    desk.table.set_options(&desk.gpu, mixed);
    desk.table.finish_looks(&desk.gpu);
    let houses = desk.draw("looks-houses");
    let part = change(&before, &houses);
    assert!((1..40).contains(&part), "{part} % for the houses alone");
    desk.table.set_options(&desk.gpu, options());
    desk.table.finish_looks(&desk.gpu);
    assert!(desk.draw("looks-one") == before);
}

/// In a window nobody waits for the pictures: the old ones stay until the others are there, and
/// then those are complete.
#[test]
fn nothing_stands_still() {
    let Some(mut desk) = desk(options()) else { return };
    let mut ways = vec![("there", all_four()), ("back", options()), ("there again", all_four())];
    if folder3().is_some() {
        ways.push(("on to the third", all_from(Style::SettlersThree)));
    }
    changes_smoothly(&mut desk, "smooth", ways);
}

/// Between two whole zooms the pixels of a picture stay as crisp as on them: only where two of them
/// meet, a pixel of the screen has something of both. On the land and on what stands there.
#[test]
fn crisp_at_every_zoom() {
    for (game, desk) in [("second", desk(options())), ("first", first_desk())] {
        let Some(mut desk) = desk else { continue };
        let at = desk.table.views()[0].camera.center;
        // how many pixels of the screen look like the one beside them, in percent
        let mut alike = |zoom: f32, smooth: bool| {
            let mut wanted = options();
            wanted.smooth = smooth;
            desk.table.set_options(&desk.gpu, wanted);
            desk.table.finish_looks(&desk.gpu);
            desk.table.show_land(at, zoom);
            desk.frame();
            let picture = desk.draw(&format!("crisp-{game}-{zoom}-{smooth}"));
            // (the view of the first seat: the other half may be somebody else's)
            let rows = picture.chunks(1600 * 4).skip(150).take(300);
            let middle = rows.flat_map(|r| r[100 * 4..700 * 4].chunks(4).zip(r[101 * 4..701 * 4].chunks(4)));
            let all: Vec<bool> = middle.map(|(a, b)| a == b).collect();
            all.iter().filter(|a| **a).count() * 100 / all.len()
        };
        let (soft, crisp, whole) = (alike(2.5, true), alike(2.5, false), alike(3.0, false));
        eprintln!("{game}: alike {soft} % smooth, {crisp} % at two and a half, {whole} % at three");
        // (of five pixels for two of the picture one is shared, so that three pairs of five are not alike)
        assert!(crisp >= 30 && crisp > soft + 15 && whole > crisp, "{game}: {soft} {crisp} {whole}");
    }
}

/// Nothing dark is there at one zoom that is not there in the picture's own size: the land has no
/// gaps, wherever the pixels of the screen lie on it.
#[test]
fn no_gaps_at_any_zoom() {
    for (game, desk) in [("second", desk(options())), ("first", first_desk())] {
        let Some(mut desk) = desk else { continue };
        let at = desk.table.views()[0].camera.center;
        desk.table.set_options(&desk.gpu, options());
        desk.table.finish_looks(&desk.gpu);
        let size = desk.size;
        let (width, middle) = (size.0 as i32, [desk.table.views()[0].area[2] as i32 / 2, size.1 as i32 / 2]);
        // (nothing moves meanwhile)
        let mut seen = |zoom: f32| {
            desk.table.show_land(at, zoom);
            let _ = desk.table.frame(&desk.state, &[], 0.0, 0.0, size);
            desk.draw(&format!("gaps-{game}-{zoom}"))
        };
        let light = |p: &[u8], x: i32, y: i32| p[((y * width + x) * 4) as usize..][..3].iter().copied().max().unwrap();
        let once = seen(1.0);
        // (beside a round number the screen's pixels come nearest to the border between two of the land)
        for zoom in [1.1, 1.25, 1.5, 1.7, 2.0, 2.25, 2.4, 2.5, 2.501, 3.0, 3.001, 3.334, 3.5] {
            let now = seen(zoom);
            let foreign = |x: i32, y: i32| {
                let of = |v: i32, i: usize| middle[i] + ((v - middle[i]) as f32 / zoom).floor() as i32;
                let (u, v) = (of(x, 0), of(y, 1));
                light(&now, x, y) < 8 && (-2..=2).all(|j| (-2..=2).all(|i| light(&once, u + i, v + j) > 40))
            };
            let all = (100..size.1 as i32 - 100).flat_map(|y| (100..2 * middle[0] - 100).map(move |x| (x, y)));
            let gaps: Vec<_> = all.filter(|p| foreign(p.0, p.1)).collect();
            assert!(gaps.is_empty(), "{game}: {} black points at {zoom}, such as {:?}", gaps.len(), gaps[0]);
        }
    }
}

/// The same on the land of Settlers I.
#[test]
fn nothing_stands_still_in_the_first_game() {
    let Some(mut desk) = first_desk() else { return };
    let ways = vec![
        ("to the second", all_from(Style::SettlersTwo)),
        ("to the third", all_from(Style::SettlersThree)),
        ("to the fourth", all_four()),
        ("back", options()),
    ];
    changes_smoothly(&mut desk, "smooth-first", ways);
}

fn changes_smoothly(desk: &mut Desk, name: &str, ways: Vec<(&str, Options)>) {
    let quiet = (0..20).map(|_| desk.milliseconds()).fold(0.0, f32::max);
    let before = desk.draw(&format!("{name}-before"));
    for (way, options) in ways {
        desk.table.set_options(&desk.gpu, options);
        let begun = Instant::now();
        let (mut longest, mut work) = ((0.0, 0), 0.0_f32);
        let mut pictures = 0;
        while desk.table.is_changing_looks() {
            let took = desk.milliseconds();
            pictures += 1;
            work = work.max(desk.worked);
            if took > longest.0 {
                longest = (took, pictures);
            }
            assert!(begun.elapsed().as_secs() < 30, "the others never come");
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        let all = begun.elapsed();
        let first = (0..3).map(|_| desk.milliseconds()).collect::<Vec<_>>();
        eprintln!("{way}: {all:.1?}, {pictures} pictures, the longest {:.1} ms (number {}; the most work {work:.1} ms), with the others {first:.1?} ms; before {quiet:.1} ms", longest.0, longest.1);
        let now = desk.draw(&format!("{name}-now"));
        desk.table.finish_looks(&desk.gpu);
        assert!(desk.draw(&format!("{name}-complete")) == now, "something was missing");
        assert_eq!(change(&before, &now) > 50, way != "back");
    }
}

/// The key and the button ask for it, if the player wants them to.
#[test]
fn a_key_and_a_button() {
    let Some(mut desk) = desk_of(&[Some(0)], options()) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).iter().filter(|o| matches!(o, Out::SwitchLook)).count();
    asked(&mut desk);
    desk.key(Key::F9);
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
    desk.table.set_options(&desk.gpu, without);
    desk.wait(0.1);
    assert!(desk.find_control(0, button).is_none());
    desk.key(Key::F9);
    assert_eq!(asked(&mut desk), 0);
}

/// The key for the production chains leads to the house whose window is open.
#[test]
fn the_production_chains() {
    let with = |chains| {
        let mut options = options();
        options.ui.chains = chains;
        options
    };
    let Some(mut desk) = desk_of(&[Some(0)], with(true)) else { return };
    let asked = |desk: &mut Desk| -> Vec<Option<String>> {
        std::mem::take(&mut desk.outs).into_iter().filter_map(|o| match o {
            Out::Chains { house, .. } => Some(house),
            Out::Load(_) => panic!("F1 alone was meant"),
            _ => None,
        }).collect()
    };
    asked(&mut desk);
    desk.key_with(Key::ShiftLeft, Key::F1);
    assert_eq!(asked(&mut desk), [None]);
    let state = desk.state.clone();
    desk.table.open(&state, 0, Window::House(Point { x: HOMES[0].x, y: HOMES[0].y }));
    desk.wait(0.5);
    desk.key_with(Key::ShiftLeft, Key::F1);
    assert_eq!(asked(&mut desk), [Some("Headquarters".to_string())]);

    desk.table.set_options(&desk.gpu, with(false));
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
    let Some(mut desk) = desk_of(&[Some(0)], with(true)) else { return };
    let asked = |desk: &mut Desk| std::mem::take(&mut desk.outs).into_iter().filter(|o| matches!(o, Out::Standing)).count();
    asked(&mut desk);
    desk.key_with(Key::ShiftLeft, Key::F8);
    assert_eq!(asked(&mut desk), 1);
    desk.table.set_options(&desk.gpu, with(false));
    desk.key_with(Key::ShiftLeft, Key::F8);
    assert_eq!(asked(&mut desk), 0);
}

/// Something of the client lies beside the window of a house: what happens on it is for the client, all
/// else for the match, and the client learns which house is open.
#[test]
fn beside_the_window_of_a_house() {
    use wusel_input::cover::What;
    let Some(mut desk) = desk_of(&[Some(0)], options()) else { return };
    let asked = |desk: &mut Desk| -> Vec<What> {
        std::mem::take(&mut desk.outs).into_iter().filter_map(|o| if let Out::Covered { seat: 0, done } = o { Some(done.what) } else { None }).collect()
    };
    let home = Window::House(Point { x: HOMES[0].x, y: HOMES[0].y });
    let state = desk.state.clone();
    assert_eq!(desk.table.house(&state, 0), None);
    desk.table.open(&state, 0, home);
    desk.wait(0.5);
    let (name, [x, y, w, h]) = desk.table.house(&state, 0).expect("the open house");
    assert_eq!(name, "Headquarters");
    assert!(w > 50.0 && h > 50.0, "{w} x {h}");
    // (it may as well lie over the window itself)
    let at = (x + w / 2.0, y + h / 2.0);
    desk.table.lay_over(0, Some([x, y, w, h]));
    desk.click(at);
    assert_eq!(asked(&mut desk), [What::Moved, What::Click { down: true }, What::Click { down: false }]);
    desk.key(Key::Escape);
    assert_eq!(asked(&mut desk), [What::Back]);
    assert!(desk.table.house(&state, 0).is_some(), "the match has heard of nothing");
    // it is gone
    desk.table.lay_over(0, None);
    desk.key(Key::Escape);
    desk.wait(0.5);
    assert_eq!(asked(&mut desk), []);
    assert_eq!(desk.table.house(&state, 0), None);
}

/// The help tells what the buttons do that can be seen, and which house is open.
#[test]
fn all_help() {
    let with = |help| {
        let mut options = options();
        options.ui.help = help;
        options
    };
    let Some(mut desk) = desk_of(&[Some(0)], with(true)) else { return };
    let asked = |desk: &mut Desk| -> Vec<Box<wusel_input::lookup::Asked>> {
        let help = |o| if let Out::Help(asked) = o { Some(asked) } else { None };
        std::mem::take(&mut desk.outs).into_iter().filter_map(help).collect()
    };
    asked(&mut desk);
    desk.key(Key::F1);
    let all = asked(&mut desk);
    assert_eq!(all.len(), 1);
    let (names, bar) = (all[0].seen.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), all[0].seen.len());
    assert!((4..12).contains(&bar) && all[0].house.is_none(), "{names:?}");
    assert_eq!(all[0].player, Some(1));
    // each of the four says what it is for
    assert!(all[0].seen.iter().filter(|s| !s.note.is_empty()).count() >= 4, "{:?}", all[0].seen);
    // the button says the same, and with a window there is more
    let state = desk.state.clone();
    desk.table.open(&state, 0, Window::House(Point { x: HOMES[0].x, y: HOMES[0].y }));
    desk.wait(0.5);
    let button = |act: &Act| matches!(act, Act::Game(Action::Help));
    let at = desk.find_in_bar(0, button).expect("no button for it");
    desk.click(at);
    let all = asked(&mut desk);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].house.as_deref(), Some("Headquarters"));
    assert!(all[0].seen.len() > bar && !all[0].open.is_empty(), "{:?}", all[0].seen);
    // (what the game's own help says about the window has no place)
    let (first, others) = all[0].seen.split_first().unwrap();
    assert!(!first.note.is_empty() && first.at[2] == 0.0, "{first:?}");
    assert!(others.iter().all(|s| s.at[2] > 0.0 && s.at[3] > 0.0), "{others:?}");

    // without it the key has the original's window again
    desk.table.set_options(&desk.gpu, with(false));
    desk.wait(0.1);
    desk.key(Key::F1);
    assert_eq!(asked(&mut desk), []);
    assert!(desk.find_in_bar(0, button).is_none());
}

/// The way to the makers of the program: a key, and a button that is gone before the picture is
/// taken.
#[test]
fn a_report() {
    let with = |report| {
        let mut options = options();
        options.ui.report = report;
        options
    };
    let Some(mut desk) = desk_of(&[Some(0)], with(true)) else { return };
    let asked = |desk: &mut Desk| -> Vec<_> {
        std::mem::take(&mut desk.outs).into_iter().filter(|o| matches!(o, Out::Report { .. })).collect()
    };
    let whole = [Out::Report { player: Some(0), area: [0, 0, 1600, 700] }];
    let button = |act: &Act| matches!(act, Act::All(all) if all.contains(&Act::Game(Action::Report)));
    asked(&mut desk);
    desk.key_with(Key::ControlLeft, Key::F1);
    assert_eq!(asked(&mut desk), whole);
    let state = desk.state.clone();
    desk.table.open(&state, 0, Window::MainMenu);
    desk.wait(0.5);
    let at = desk.at_control(0, button);
    desk.draw("report-menu");
    desk.click(at);
    assert_eq!(asked(&mut desk), whole);
    desk.wait(0.1);
    assert!(desk.find_control(0, button).is_none(), "the menu is still open");

    desk.table.set_options(&desk.gpu, with(false));
    desk.table.open(&state, 0, Window::MainMenu);
    desk.wait(0.5);
    assert!(desk.find_control(0, button).is_none());
}

/// Whoever plays alone can skip a minute, with the key that does it in every game.
#[test]
fn a_minute_ahead() {
    let Some(mut desk) = desk_of(&[Some(0)], options()) else { return };
    for network in [true, false] {
        desk.table.mode(Mode { network, ..Mode::default() });
        desk.outs.clear();
        desk.key(Key::F12);
        assert_eq!(desk.outs.contains(&Out::SkipMinute), !network, "{:?}", desk.outs);
    }
}

/// Whoever plays alone finds the panel for trying things in the main window, and nobody else does.
#[test]
fn a_way_to_the_simulation() {
    let Some(desk) = desk_of(&[Some(0)], options()) else { return };
    leads_to_the_simulation(desk, Window::MainMenu);
}

/// In The Settlers I it is in the window with the options.
#[test]
fn a_way_to_the_simulation_in_the_first_game() {
    let Some(((folder, state), gpu)) = new_land().zip(gpu()) else { return };
    leads_to_the_simulation(Desk::first(gpu, folder, state, &[Some(0)], options(), (1280, 960)), Window::GameMenu);
}

fn leads_to_the_simulation(mut desk: Desk, window: Window) {
    let button = |act: &Act| matches!(act, Act::All(all) if all.contains(&Act::Game(Action::TryThings)));
    let state = desk.state.clone();
    for tries in [false, true] {
        desk.table.mode(Mode { tries, ..Mode::default() });
        desk.table.open(&state, 0, window);
        desk.wait(0.5);
        assert_eq!(desk.find_control(0, button).is_some(), tries);
    }
    desk.outs.clear();
    desk.click(desk.at_control(0, button));
    desk.wait(0.5);
    assert!(desk.outs.contains(&Out::TryThings), "{:?}", desk.outs);
    // (the window makes room for the panel)
    assert!(desk.find_control(0, button).is_none());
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
    desk.table.set_options(&desk.gpu, with(true, false));
    desk.table.open(&state, 0, Window::MainMenu);
    desk.wait(0.5);
    let at = desk.at_control(0, button);
    desk.draw("settings-menu");
    asked(&mut desk);
    desk.click(at);
    assert_eq!(asked(&mut desk), 1);

    // the choice of a controller comes by there, too (its window is wide: all in one row)
    desk.plug(1);
    let reached = (0..16).any(|n| {
        (0..4).for_each(|_| desk.press(1, PadButton::East));
        desk.press(1, PadButton::North);
        desk.wait(0.1);
        (0..n).for_each(|_| desk.press(1, PadButton::Right));
        desk.press(1, PadButton::South);
        desk.wait(0.1);
        asked(&mut desk) == 1
    });
    assert!(reached, "not with a controller");
    (0..4).for_each(|_| desk.press(1, PadButton::East));
    desk.unplug(1);

    desk.table.set_options(&desk.gpu, with(false, true));
    desk.wait(0.1);
    assert!(desk.find_control(0, button).is_none(), "the mouse has no button of its own");
    desk.tap((800.0, 650.0));
    desk.table.open(&state, 0, Window::MainMenu);
    desk.wait(0.1);
    let at = desk.at_control(0, button);
    desk.tap(at);
    assert_eq!(asked(&mut desk), 1);

    desk.table.set_options(&desk.gpu, with(false, false));
    desk.wait(0.1);
    assert!(desk.find_control(0, button).is_none());
}

/// Other options apply at once, too.
#[test]
fn everything_else() {
    let Some(mut desk) = desk(options()) else { return };
    desk.table.place_mut(0).eye.zoom = 0.4;
    desk.table.set_options(&desk.gpu, Options::vanilla());
    desk.table.finish_looks(&desk.gpu);
    desk.wait(0.1);
    assert_eq!(desk.table.place(0).eye.zoom, 1.0, "the original knows two sizes");
    let vanilla = desk.draw("looks-vanilla");
    let fresh = Desk::with(gpu().unwrap(), folders().remove(0), None, desk.state.clone(), &[Some(0), None], Options::vanilla(), desk.size);
    let (own, new) = (desk.table.shared(), fresh.table.shared());
    assert!(own.options == new.options);
    desk.table.set_options(&desk.gpu, options());
    desk.table.finish_looks(&desk.gpu);
    assert!(desk.draw("looks-again") != vanilla);
}

/// A settlement on the land of Settlers I.
fn first_settlement() -> Option<(std::path::PathBuf, State)> {
    use BuildingType::*;
    let (folder, mut state) = new_land()?;
    let place = state.best_castle().expect("room for a castle");
    state.place_castle(0, place).expect("a good place");
    (0..20).for_each(|_| state.step());
    for typ in [Woodcutter, Forester, Quarry, Sawmill, Farm, Storehouse, Barracks, Fishery, Mill, Bakery, PigFarm, Guardhouse] {
        build_near_headquarters(&mut state, 0, typ);
    }
    (0..6000).for_each(|_| state.step());
    state.take_notes();
    Some((folder, state))
}

/// All four games are here, and somebody plays the first.
fn first_desk() -> Option<Desk> {
    let ((folder, state), gpu) = first_settlement().zip(gpu())?;
    let files = Files { s2: folders().into_iter().next()?, more: Vec::new(), s3: folder3(), s4: folder4(), s1: Some(folder) };
    if files.s3.is_none() || files.s4.is_none() {
        return None;
    }
    let mut desk = Desk::of_files(gpu, files, state, &[Some(0)], options(), (1600, 900));
    desk.wait(0.5);
    Some(desk)
}

/// Settlers I with the pictures of the three others, and somebody of each game among its own.
#[test]
fn the_first_game_in_other_clothes() {
    let Some(mut desk) = first_desk() else { return };
    let before = desk.draw("first-original");
    let mut seen = vec![before.clone()];
    for style in [Style::SettlersTwo, Style::SettlersThree, Style::SettlersFour] {
        desk.table.set_options(&desk.gpu, all_from(style));
        desk.table.finish_looks(&desk.gpu);
        let now = desk.draw(&format!("first-{style:?}"));
        for other in &seen {
            assert!(change(other, &now) > 50, "{style:?}: only {} % is different", change(other, &now));
        }
        seen.push(now);
    }
    for guise in [Guise::Two(Nation::Vikings), Guise::Three(People::Asian), Guise::Four(Tribe::Mayan)] {
        let options = Options { first: Some(guise), ..options() };
        desk.table.set_options(&desk.gpu, options);
        desk.table.finish_looks(&desk.gpu);
        let now = desk.draw(&format!("first-{guise:?}").replace(['(', ')'], "-"));
        let part = change(&before, &now);
        assert!((1..60).contains(&part), "{guise:?}: {part} % is different");
    }
    desk.table.set_options(&desk.gpu, options());
    desk.table.finish_looks(&desk.gpu);
    assert!(desk.draw("first-again") == before);
}

/// Nothing the table says stands under the bar of the time (it had covered "Choose a place for your
/// castle" on phones), and without one all is where it was.
#[test]
fn messages_below_the_bar() {
    let (size, low) = ((1600, 700), 90);
    let Some(mut desk) = desk_of(&[Some(0)], options()) else { return };
    let rows = |picture: &[u8], from: usize, to: usize| picture[from * size.0 as usize * 4..to * size.0 as usize * 4].to_vec();
    let silent = desk.draw("bar-silent");
    let says = |desk: &mut Desk, on: bool| {
        desk.table.sign(on.then(|| ("Peace: 10 minutes".into(), false)));
        desk.table.banner(on.then_some("Waiting for somebody"));
        if on { desk.table.message("Choose a place") } else { desk.table.take_back("Choose a place") }
    };
    says(&mut desk, true);
    let above = desk.draw("bar-none");
    assert!(rows(&above, 0, low) != rows(&silent, 0, low), "at the upper edge");
    desk.table.keep_below(low as f32);
    let below = desk.draw("bar-there");
    assert!(rows(&below, 0, low) == rows(&silent, 0, low), "something is under the bar");
    assert!(rows(&below, low, 350) != rows(&silent, low, 350), "and it is said below");
    desk.table.keep_below(0.0);
    assert!(desk.draw("bar-gone") == above, "as before");
}
