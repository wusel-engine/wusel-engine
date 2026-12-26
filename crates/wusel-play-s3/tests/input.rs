// SPDX-License-Identifier: GPL-3.0-or-later

//! People at the table, by their devices only: a woodcutter's house and an
//! army, by mouse, by touch and by controller.

use crate::common;
use common::*;
use wusel_drawings::pointers::Sign;
use wusel_input::action::Action as Do;
use wusel_input::controls::Controls;
use wusel_input::device::{MouseButton, PadButton, TouchPhase};
use wusel_input::key::Key;
use wusel_play_s3::{Mode as Time, Options, Out, trial};
use wusel_s3::arena::MovableId;
use wusel_s3::command::Command;
use wusel_s3::geo::{Pos, rings};
use wusel_s3::kinds::{BuildingKind, MovableKind, People};
use wusel_s3::movable::units::Mode;
use wusel_s3::state::{Options as Rules, State};
use wusel_ui_s3::item::Act;
use wusel_ui_s3::kinds::House;
use wusel_ui_s3::pages::{Mode as Aim, Page};

const LUMBERJACK: House = House(wusel_formats_s3::contents::Building::Lumberjack);

fn meadow() -> State {
    trial::meadow((160, 128), &[People::Roman, People::Egyptian], Rules::default())
}

fn desk(seats: &[Option<u8>], options: Options, size: (u32, u32)) -> Option<Desk> {
    let folder = folder()?;
    Some(Desk::new(gpu()?, folder, meadow(), seats, options, size))
}

/// A place for the house that is in the view, away from its edges.
fn site(desk: &Desk, seat: usize) -> Pos {
    let home = desk.state.players[desk.table.place(seat).me.seat.player.unwrap() as usize].start;
    let reader = desk.state.read().unwrap();
    let area = desk.table.place(seat).area;
    let left = desk.table.place(seat).ui.panel_width() as f32;
    let in_view = |p: Pos| {
        let (x, y) = desk.at_point(seat, p);
        let (x, y) = (x - area.x as f32, y - area.y as f32);
        x > left + 60.0 && y > 60.0 && x < area.w as f32 - 60.0 && y < area.h as f32 - 120.0
    };
    let mut places = rings(home, 8, 30).filter(|&p| in_view(p));
    places.find(|&p| reader.can_build(0, BuildingKind::Lumberjack, p)).expect("no place for the house")
}

/// The house was ordered near a place, and is built.
fn check_house(desk: &mut Desk, at: Pos) {
    let built = desk.orders.iter().find_map(|(player, c)| match c {
        Command::Build { kind: BuildingKind::Lumberjack, at } if *player == 0 => Some(*at),
        _ => None,
    });
    let there = built.unwrap_or_else(|| panic!("no house: {:?}", desk.orders));
    assert!(there.distance(at) <= 3, "{there:?} {at:?}");
    assert_eq!(desk.refused, 0);
    let is_done = |desk: &Desk| desk.state.buildings.iter().any(|b| b.pos == there && b.is_finished());
    for _ in 0..60 {
        if is_done(desk) {
            return;
        }
        desk.play(10);
    }
    panic!("the house was not finished");
}

fn soldiers(desk: &Desk) -> Vec<(MovableId, Pos)> {
    let own = desk.state.movables.iter().filter(|m| m.player == 0 && m.kind.is_soldier() && m.visible);
    own.map(|m| (m.id, m.pos)).collect()
}

/// Corners of the window around all soldiers.
fn corners(desk: &Desk) -> ((f32, f32), (f32, f32)) {
    let all: Vec<(f32, f32)> = soldiers(desk).iter().map(|s| desk.at_point(0, s.1)).collect();
    let of = |f: fn(f32, f32) -> f32, by: fn(&(f32, f32)) -> f32| all.iter().map(by).reduce(f).unwrap();
    let from = (of(f32::min, |p| p.0) - 30.0, of(f32::min, |p| p.1) - 60.0);
    (from, (of(f32::max, |p| p.0) + 30.0, of(f32::max, |p| p.1) + 30.0))
}

fn check_army(desk: &mut Desk, target: Pos, mode: Option<Mode>) {
    let all: Vec<MovableId> = soldiers(desk).iter().map(|s| s.0).collect();
    let found = desk.orders.iter().rev().find_map(|(_, c)| match c {
        Command::Move { movables, to } if mode.is_none() => Some((movables.clone(), *to)),
        Command::MoveAs { movables, to, mode: m } if Some(*m) == mode => Some((movables.clone(), *to)),
        _ => None,
    });
    let (who, to) = found.unwrap_or_else(|| panic!("nobody was sent: {:?}", desk.orders));
    assert_eq!(who.len(), all.len());
    assert!(to.distance(target) <= 2, "{to:?} {target:?}");
    assert_eq!(desk.refused, 0);
    let away = |desk: &Desk| soldiers(desk).iter().map(|s| s.1.distance(target) as u32).sum::<u32>();
    let before = away(desk);
    desk.play(8);
    assert!(away(desk) < before, "nobody goes there");
}

/// Free land in the view, away from the soldiers.
fn target(desk: &Desk) -> Pos {
    let home = desk.state.players[0].start;
    let land = desk.state.land().unwrap();
    use wusel_s3::ground::Ground;
    let area = desk.table.place(0).area;
    let mut places = rings(home, 13, 26).filter(|&p| {
        let (x, y) = desk.at_point(0, p);
        let left = desk.table.place(0).ui.panel_width() as f32 + 40.0;
        !land.is_blocked(p) && x > left && y > 40.0 && x < area.w as f32 - 40.0 && y < area.h as f32 - 120.0
    });
    places.find(|&p| soldiers(desk).iter().all(|s| s.1.distance(p) > 6)).expect("no free land in the view")
}

#[test]
fn by_mouse() {
    for options in [Options::vanilla(), Options::vanilla_plus(), Options::recommended()] {
        let Some(mut desk) = desk(&[Some(0)], options.clone(), (1280, 900)) else { return };
        // As in the original no page is open at first.
        assert_eq!(desk.table.place(0).ui.page(), None);
        desk.click(desk.at_control(0, |a| matches!(a, Act::Show(Page::Build(_)))));
        assert_eq!(desk.table.place(0).ui.page(), Some(Page::Build(0)));
        let at = site(&desk, 0);
        desk.click(desk.at_control(0, |a| *a == Act::Mode(Aim::Build(LUMBERJACK))));
        assert_eq!(desk.table.place(0).ui.mode(), Some(Aim::Build(LUMBERJACK)));
        desk.mouse(desk.at_point(0, at));
        desk.draw(&format!("placing-{}", options.placement_preview as u8));
        desk.click(desk.at_point(0, at));
        // The right button ends placing, if one goes on.
        desk.click_with(MouseButton::Right, desk.at_point(0, at));
        assert_eq!(desk.table.place(0).ui.mode(), None);
        assert_eq!(desk.orders.len(), 1);
        let (from, to) = corners(&desk);
        desk.drag(from, to);
        assert_eq!(desk.table.place(0).me.selection.movables().len(), soldiers(&desk).len());
        desk.wait(0.1);
        assert_eq!(desk.table.place(0).ui.page(), Some(Page::Selected));
        let goal = target(&desk);
        desk.click_with(MouseButton::Right, desk.at_point(0, goal));
        check_army(&mut desk, goal, None);
        desk.draw(&format!("army-{}", options.placement_preview as u8));
        check_house(&mut desk, at);
        // Nothing is chosen on the grass.
        let grass = desk.at_point(0, target(&desk));
        desk.click(grass);
        assert!(desk.table.place(0).me.selection.is_empty());
        // The right button moves the view, too, and sends nobody.
        let orders = desk.orders.len();
        let before = desk.table.place(0).me.eye.center;
        desk.mouse((800.0, 400.0));
        desk.button(MouseButton::Right, true);
        (1..10).for_each(|i| desk.mouse((800.0 + 10.0 * i as f32, 400.0)));
        desk.button(MouseButton::Right, false);
        let after = desk.table.place(0).me.eye.center;
        assert!(after[0] > before[0] + 50.0, "{before:?} {after:?}");
        assert_eq!(desk.orders.len(), orders);
        assert!(desk.outs.iter().any(|o| matches!(o, wusel_play_s3::Out::Sound { .. })));
    }
}

/// What a pointer says that shows what a click does.
#[test]
fn what_the_pointer_says() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (1280, 900)) else { return };
    let grass = desk.at_point(0, target(&desk));
    let says = |desk: &mut Desk, at: (f32, f32)| {
        desk.mouse(at);
        desk.frame();
        let all = desk.table.pointers(&desk.state);
        assert_eq!((all.len(), all[0].1), (1, at));
        all[0].0
    };
    assert_eq!(says(&mut desk, grass), Sign::Arrow);
    desk.click(desk.at_control(0, |a| matches!(a, Act::Show(Page::Build(_)))));
    let house = desk.at_control(0, |a| *a == Act::Mode(Aim::Build(LUMBERJACK)));
    desk.click(house);
    assert_eq!(says(&mut desk, grass), Sign::Build);
    assert_eq!(says(&mut desk, house), Sign::Arrow, "over a page");
    desk.click_with(MouseButton::Right, grass);
    let (from, to) = corners(&desk);
    desk.drag(from, to);
    desk.wait(0.1);
    assert_eq!(says(&mut desk, grass), Sign::Attack);
    desk.button(MouseButton::Right, true);
    (1..10).for_each(|i| desk.mouse((grass.0 + 10.0 * i as f32, grass.1)));
    assert_eq!(desk.table.pointers(&desk.state)[0].0, Sign::Scroll);
    desk.button(MouseButton::Right, false);
}

/// A key that somebody has given to a building, and the working areas of all of them.
#[test]
fn by_key() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (1280, 900)) else { return };
    let at = site(&desk, 0);
    desk.mouse(desk.at_point(0, at));
    desk.key_with(Key::ControlLeft, Key::KeyU);
    assert_eq!(desk.table.place(0).ui.mode(), None);
    desk.table.set_controls(Controls::parse("s3.keys.match.s3_place_lumberjack = Ctrl+'u'"));
    desk.key_with(Key::ControlLeft, Key::KeyU);
    assert_eq!(desk.table.place(0).ui.mode(), Some(Aim::Build(LUMBERJACK)));
    desk.click(desk.at_point(0, at));
    desk.click_with(MouseButton::Right, desk.at_point(0, at));
    check_house(&mut desk, at);
    desk.key_with(Key::ShiftLeft, Key::KeyK);
    assert!(desk.table.place(0).areas);
    desk.draw("areas");
}

/// A house by clicking on its picture, then its page and its work area.
#[test]
fn a_building_by_mouse() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (1280, 900)) else { return };
    // The rules look at the woods first.
    desk.wait(2.0);
    let at = trial::build(&mut desk.state, 0, BuildingKind::Lumberjack).unwrap();
    for _ in 0..60 {
        if desk.state.buildings.iter().any(|b| b.pos == at && b.is_finished()) {
            break;
        }
        desk.play(10);
    }
    let id = desk.state.buildings.iter().find(|b| b.pos == at).unwrap().id;
    desk.table.place_mut(0).me.eye.look_at((at.x as u16, at.y as u16));
    desk.frame();
    let (x, y) = desk.at_point(0, at);
    desk.click((x - 8.0, y - 20.0));
    assert_eq!(desk.table.place(0).me.selection.building(), Some(id));
    desk.wait(0.1);
    desk.draw("house");
    desk.click(desk.at_control(0, |a| matches!(a, Act::Mode(Aim::WorkArea(_)))));
    let there = at.plus((6, 6));
    desk.mouse(desk.at_point(0, there));
    desk.draw("work-area");
    desk.click(desk.at_point(0, there));
    let last = desk.orders.last().cloned();
    let Some((0, Command::SetWorkCenter { building, center })) = last else { panic!("{last:?}") };
    assert!(building == id && center.distance(there) <= 1, "{center:?} {there:?}");
}

#[test]
fn by_touch() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (2400, 1080)) else { return };
    // The first touch tells that there is no pointer.
    desk.finger(1, TouchPhase::Down, (1200.0, 5.0));
    desk.finger(1, TouchPhase::Cancel, (1200.0, 5.0));
    desk.wait(0.1);
    assert!(desk.table.place(0).ui.is_small());
    desk.draw("touch");
    // The button of the building menus is in the strip at the lower edge.
    desk.tap(desk.at_control(0, |a| matches!(a, Act::Show(Page::Build(_)))));
    desk.draw("touch-menu");
    desk.tap(desk.at_control(0, |a| *a == Act::Mode(Aim::Build(LUMBERJACK))));
    assert_eq!(desk.table.place(0).ui.mode(), Some(Aim::Build(LUMBERJACK)));
    let at = site(&desk, 0);
    desk.tap(desk.at_point(0, at));
    desk.draw("touch-placing");
    if desk.table.place(0).ui.mode().is_some() {
        // Two fingers at once: enough of these houses.
        for (n, x) in [(1, 900.0), (2, 1100.0)] {
            desk.finger(n, TouchPhase::Down, (x, 500.0));
        }
        for (n, x) in [(1, 900.0), (2, 1100.0)] {
            desk.finger(n, TouchPhase::Up, (x, 500.0));
        }
        desk.wait(0.6);
    }
    assert_eq!(desk.table.place(0).ui.mode(), None);
    // A frame: hold, then draw it.
    let (from, to) = corners(&desk);
    desk.finger(1, TouchPhase::Down, from);
    desk.wait(0.7);
    for i in 1..=10 {
        let part = i as f32 / 10.0;
        desk.finger(1, TouchPhase::Move, (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
    }
    desk.draw("touch-frame");
    desk.finger(1, TouchPhase::Up, to);
    assert_eq!(desk.table.place(0).me.selection.movables().len(), soldiers(&desk).len());
    // Hold and lift: go there.
    let goal = target(&desk);
    desk.finger(1, TouchPhase::Down, desk.at_point(0, goal));
    desk.wait(0.7);
    desk.finger(1, TouchPhase::Up, desk.at_point(0, goal));
    check_army(&mut desk, goal, None);
    check_house(&mut desk, at);

    // One finger moves the map, two make it larger.
    let before = desk.at_point(0, at);
    desk.finger(1, TouchPhase::Down, (1200.0, 500.0));
    (1..=20).for_each(|i| desk.finger(1, TouchPhase::Move, (1200.0 + 10.0 * i as f32, 500.0)));
    desk.finger(1, TouchPhase::Up, (1400.0, 500.0));
    let after = desk.at_point(0, at);
    assert!((after.0 - before.0 - 200.0).abs() < 40.0 && (after.1 - before.1).abs() < 2.0, "{before:?} {after:?}");
    let zoom = desk.table.place(0).me.eye.zoom;
    desk.finger(1, TouchPhase::Down, (1100.0, 500.0));
    desk.finger(2, TouchPhase::Down, (1300.0, 500.0));
    for i in 1..=30 {
        desk.finger(1, TouchPhase::Move, (1100.0 - 10.0 * i as f32, 500.0));
        desk.finger(2, TouchPhase::Move, (1300.0 + 10.0 * i as f32, 500.0));
    }
    desk.finger(1, TouchPhase::Up, (800.0, 500.0));
    desk.finger(2, TouchPhase::Up, (1600.0, 500.0));
    let after = desk.table.place(0).me.eye.zoom;
    assert!(after > zoom * 1.5, "{zoom} {after}");
}

/// The views of a phone are there with the first picture: nothing moves away under the first tap.
#[test]
fn the_first_tap_on_a_phone() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (2400, 1080)) else { return };
    assert!(!desk.table.place(0).touch);
    desk.table.input.set_phone(true);
    desk.frame();
    assert!(desk.table.place(0).touch);
    desk.draw("first-tap");
    assert!(!desk.table.place(0).ui.show_pointer);
    desk.tap(desk.at_control(0, |a| matches!(a, Act::Show(Page::Build(_)))));
    let house = desk.at_control(0, |a| *a == Act::Mode(Aim::Build(LUMBERJACK)));
    // its keyboard is one on the screen, or the button "back"
    desk.key(Key::F15);
    assert!(desk.table.place(0).touch);
    desk.tap(house);
    assert_eq!(desk.table.place(0).ui.mode(), Some(Aim::Build(LUMBERJACK)));
}

#[test]
fn by_controller() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (1280, 720)) else { return };
    use PadButton::*;
    desk.plug(1);
    desk.press(1, East);
    desk.wait(0.1);
    assert!(desk.table.place(0).ui.is_small());
    desk.draw("pad");
    // The menu opens with a choice; the woodcutter's house is somewhere in it.
    desk.press(1, North);
    desk.wait(0.1);
    assert_eq!(desk.table.place(0).ui.page(), Some(Page::Build(0)));
    desk.draw("pad-menu");
    let is_there = |desk: &Desk| desk.table.place(0).ui.mode() == Some(Aim::Build(LUMBERJACK));
    'found: for down in 0..6 {
        for right in 0..6 {
            (0..down).for_each(|_| desk.press(1, Down));
            (0..right).for_each(|_| desk.press(1, Right));
            desk.press(1, South);
            desk.wait(0.1);
            if is_there(&desk) {
                break 'found;
            }
            // Another house, or a page: back to the map and again.
            for _ in 0..4 {
                desk.press(1, East);
            }
            desk.press(1, North);
            desk.wait(0.1);
        }
    }
    assert!(is_there(&desk), "the house was not found");
    let at = site(&desk, 0);
    desk.steer(0, 1, 6.0, |d| d.at_point(0, at));
    desk.draw("pad-placing");
    desk.press(1, South);
    desk.press(1, East);
    desk.wait(0.6);
    assert_eq!(desk.table.place(0).ui.mode(), None);
    // A frame with the button held.
    // The last of them are below the window: it moves while the frame is drawn.
    desk.look(1, (0.0, -1.0), |d| corners(d).1.1 > 750.0);
    desk.look(1, (-1.0, 0.0), |d| corners(d).0.0 > 20.0);
    desk.steer(0, 1, 8.0, |d| corners(d).0);
    desk.hold(1, South, true);
    desk.steer(0, 1, 8.0, |d| corners(d).1);
    desk.draw("pad-frame");
    desk.hold(1, South, false);
    assert_eq!(desk.table.place(0).me.selection.movables().len(), soldiers(&desk).len());
    desk.press(1, East);
    assert!(desk.table.place(0).me.selection.is_empty());
    // Or with one button. Then they go without fighting on the way.
    desk.press(1, LeftBumper);
    desk.wait(0.5);
    assert_eq!(desk.table.place(0).me.selection.movables().len(), soldiers(&desk).len());
    let goal = target(&desk);
    desk.steer(0, 1, 6.0, |d| d.at_point(0, goal));
    desk.draw("pad-army");
    desk.hold(1, RightTrigger, true);
    desk.press(1, West);
    desk.hold(1, RightTrigger, false);
    check_army(&mut desk, goal, Some(Mode::Walk));
    check_house(&mut desk, at);
}

/// Two people play one player, a third has their own; each has a pointer.
#[test]
fn several_people() {
    let Some(mut desk) = desk(&[Some(0), Some(0), Some(1)], Options::recommended(), (1920, 1080)) else { return };
    for n in 1..=3 {
        desk.plug(n);
        assert!(desk.table.place(n as usize - 1).waiting);
        desk.press(n, PadButton::South);
        assert!(!desk.table.place(n as usize - 1).waiting);
    }
    desk.wait(0.6);
    // The tower of each, by its picture.
    for (seat, player) in [(1, 0), (2, 1)] {
        let home = desk.state.players[player].start;
        let up = 30.0 * desk.table.place(seat).me.eye.enlargement();
        desk.steer(seat, seat as u64 + 1, 6.0, |d| {
            let (x, y) = d.at_point(seat, home);
            (x, y - up)
        });
        desk.press(seat as u64 + 1, PadButton::South);
    }
    let owner = |desk: &Desk, seat: usize| {
        let id = desk.table.place(seat).me.selection.building();
        id.and_then(|id| desk.state.buildings.get(id)).map(|b| b.player)
    };
    desk.draw("several");
    assert_eq!([0, 1, 2].map(|seat| owner(&desk, seat)), [None, Some(0), Some(1)]);
    // One controller's battery is empty: the match waits, the others stay.
    desk.unplug(2);
    assert!(desk.table.place(1).lost);
    assert!(desk.outs.iter().any(|o| matches!(o, wusel_play_s3::Out::Pause(true))));
    desk.plug(2);
    assert!(!desk.table.place(1).lost);
}

/// Units that are not soldiers, by the keyboard and the pages.
#[test]
fn a_specialist_works() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (1280, 900)) else { return };
    assert!(trial::train(&mut desk.state, 0, MovableKind::Pioneer, 1));
    desk.wait(0.2);
    let who = desk.state.movables.iter().find(|m| m.kind == MovableKind::Pioneer).unwrap().id;
    let state = desk.state.clone();
    let kind = wusel_formats_s3::contents::Settler::Pioneer;
    let all = wusel_ui_s3::game::Reach::All;
    desk.table.ask(&state, 0, wusel_ui_s3::game::Action::SelectKind { kind, reach: all });
    desk.wait(0.1);
    assert_eq!(desk.table.place(0).me.selection.movables(), [who]);
    desk.mouse(desk.at_point(0, target(&desk)));
    desk.frame();
    assert_eq!(desk.table.pointers(&desk.state)[0].0, Sign::Dig);
    let task = Act::Game(wusel_ui_s3::game::Action::Do(wusel_ui_s3::game::Task::TakeLand));
    desk.click(desk.at_control(0, |a| *a == task));
    assert!(desk.orders.contains(&(0, Command::Work { movables: vec![who], at: None })), "{:?}", desk.orders);
}

/// Whoever plays alone can skip a minute.
#[test]
fn a_minute_ahead() {
    let Some(mut desk) = desk(&[Some(0)], Options::vanilla(), (1280, 900)) else { return };
    for network in [true, false] {
        desk.table.mode(Time { network, ..Time::default() });
        desk.key(Key::F9);
        assert_eq!(desk.outs.contains(&Out::SkipMinute), !network, "{:?}", desk.outs);
    }
}

/// The units that went somewhere with the last order of this kind.
fn sent(desk: &Desk, wanted: impl Fn(&Command) -> Option<Pos>) -> Option<Pos> {
    desk.orders.iter().rev().find_map(|(_, c)| wanted(c))
}

/// A held finger opens the ring; sliding to one of its sides gives that order for the place where
/// the finger came down.
#[test]
fn the_ring_by_touch() {
    use wusel_input::ring::Order;
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (2400, 1080)) else { return };
    desk.table.input.set_phone(true);
    desk.wait(0.1);
    let (from, to) = corners(&desk);
    desk.finger(1, TouchPhase::Down, from);
    desk.wait(0.7);
    assert!(desk.table.place(0).ring.is_none(), "nobody is selected");
    (1..=4).for_each(|i| desk.finger(1, TouchPhase::Move, (from.0 + (to.0 - from.0) * i as f32 / 4.0, from.1 + (to.1 - from.1) * i as f32 / 4.0)));
    desk.finger(1, TouchPhase::Up, to);
    let count = soldiers(&desk).len();
    assert_eq!(desk.table.place(0).me.selection.movables().len(), count);
    let goal = target(&desk);
    let slide = |desk: &mut Desk, order: Order, name: &str| {
        let at = desk.at_point(0, goal);
        desk.finger(1, TouchPhase::Down, at);
        desk.wait(0.7);
        let open = desk.table.place(0).ring.as_ref().expect("no ring");
        let (middle, reach) = (open.ring.middle, open.ring.reach);
        let (_, button, _) = open.ring.buttons().find(|b| b.0 == order).unwrap_or_else(|| panic!("no {order:?}"));
        let by = (button.0 - middle.0, button.1 - middle.1);
        for i in 1..=5 {
            desk.finger(1, TouchPhase::Move, (at.0 + by.0 * i as f32 / 5.0, at.1 + by.1 * i as f32 / 5.0));
        }
        let chosen = desk.table.place(0).ring.as_ref().unwrap().ring.chosen();
        assert_eq!(chosen, Some(order), "{reach}");
        desk.draw(&format!("ring-{name}"));
        desk.finger(1, TouchPhase::Up, (at.0 + by.0, at.1 + by.1));
        assert!(desk.table.place(0).ring.is_none());
    };
    slide(&mut desk, Order::March, "march");
    check_army(&mut desk, goal, Some(Mode::Walk));
    slide(&mut desk, Order::Patrol, "patrol");
    check_army_order(&desk, goal, Mode::Patrol);
    desk.wait(0.3);
    desk.draw("routes-patrol");
    // the plain order, and then one more place
    desk.finger(1, TouchPhase::Down, desk.at_point(0, goal));
    desk.wait(0.7);
    desk.finger(1, TouchPhase::Up, desk.at_point(0, goal));
    slide(&mut desk, Order::Then, "then");
    let then = sent(&desk, |c| if let Command::MoveFurther { movables, to } = c { (movables.len() == count).then_some(*to) } else { None });
    assert!(then.is_some_and(|p| p.distance(goal) <= 2), "{then:?}");
    desk.wait(0.3);
    desk.draw("routes-two");
    slide(&mut desk, Order::Halt, "halt");
    assert!(matches!(desk.orders.last(), Some((0, Command::Halt { movables })) if movables.len() == count));
    // a second finger: nothing at all
    let before = desk.orders.len();
    let at = desk.at_point(0, goal);
    desk.finger(1, TouchPhase::Down, at);
    desk.wait(0.7);
    desk.finger(2, TouchPhase::Down, (at.0 + 200.0, at.1));
    assert!(desk.table.place(0).ring.is_none());
    desk.finger(1, TouchPhase::Up, at);
    desk.finger(2, TouchPhase::Up, (at.0 + 200.0, at.1));
    assert_eq!(desk.orders.len(), before);
    assert_eq!(desk.refused, 0);
}

fn check_army_order(desk: &Desk, goal: Pos, wanted: Mode) {
    let there = sent(desk, |c| match c {
        Command::MoveAs { to, mode, .. } if *mode == wanted => Some(*to),
        _ => None,
    });
    assert!(there.is_some_and(|p| p.distance(goal) <= 2), "{there:?} {goal:?}");
}

/// The same with the button for orders held and the stick; pressed shortly it is the plain order.
#[test]
fn the_ring_by_controller() {
    use wusel_input::ring::Order;
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (1280, 720)) else { return };
    use PadButton::*;
    desk.plug(1);
    desk.press(1, East);
    desk.press(1, LeftBumper);
    desk.wait(0.5);
    let goal = target(&desk);
    desk.steer(0, 1, 6.0, |d| d.at_point(0, goal));
    desk.press(1, West);
    check_army(&mut desk, goal, None);
    let at = desk.table.place(0).pointer;
    let open = |desk: &mut Desk, way: (f32, f32)| {
        desk.hold(1, West, true);
        assert!(!desk.table.place(0).ring.as_ref().unwrap().is_shown(desk.table.shared().clock));
        desk.wait(0.4);
        (0..3).for_each(|_| desk.stick(1, way));
    };
    // left and a little up: there and back again
    open(&mut desk, (-0.95, -0.3));
    assert_eq!(desk.table.place(0).ring.as_ref().unwrap().ring.chosen(), Some(Order::Patrol));
    assert_eq!(desk.table.place(0).pointer, at, "the pointer stays");
    desk.draw("ring-pad");
    desk.hold(1, West, false);
    desk.stick(1, (0.0, 0.0));
    check_army_order(&desk, goal, Mode::Patrol);
    // the other thumb takes it back
    let before = desk.orders.len();
    open(&mut desk, (0.0, -1.0));
    desk.press(1, East);
    assert!(desk.table.place(0).ring.is_none());
    desk.hold(1, West, false);
    desk.stick(1, (0.0, 0.0));
    assert_eq!(desk.orders.len(), before);
    assert_eq!(desk.table.place(0).me.selection.movables().len(), soldiers(&desk).len(), "they stay selected");
    assert_eq!(desk.refused, 0);
}

/// Chat with a finger: the keyboard that a phone has itself, none of our letters.
#[test]
fn a_word_with_the_keyboard_of_the_system() {
    use wusel_input::{
        device::{EventKind, KEYBOARD},
        entry::{Entry, pieces},
    };
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (2400, 1080)) else { return };
    desk.table.uses_system_keyboard(true);
    desk.table.input.set_phone(true);
    desk.table.mode(Time { network: true, chat: true, ..Time::default() });
    // (with the first picture the views become those of a phone)
    desk.frame();
    desk.table.place_mut(0).ui.show(Page::Players);
    desk.frame();
    assert!(desk.table.entry().is_none());
    desk.tap(desk.at_control(0, |a| *a == Act::Write));
    assert_ne!(desk.table.place(0).ui.page(), Some(Page::Letters));
    let f = desk.table.entry().expect("somebody writes");
    let at = f.at.expect("the line is somewhere");
    assert!(f.text.is_empty() && 540.0 < at[0] && at[0] < at[1] && at[1] < 1080.0, "{f:?}");
    let write = |desk: &mut Desk, what: &str| {
        pieces(what).into_iter().for_each(|e| desk.table.input.devices.window(KEYBOARD, e));
        desk.frame();
    };
    // (a tap makes a sound too)
    let said = |desk: &Desk| -> Vec<String> {
        desk.outs.iter().filter_map(|o| if let Out::Say { text, .. } = o { Some(text.to_string()) } else { None }).collect()
    };
    let [end, erase, done] = [Entry::End, Entry::Erase, Entry::Done].map(Entry::mark);
    write(&mut desk, "Schone");
    write(&mut desk, &format!("{end}{erase}{erase}{erase}öne Grüße"));
    desk.draw("chat-with-the-keyboard-of-the-system");
    desk.table.input.devices.window(KEYBOARD, EventKind::Entry(Entry::Closed));
    desk.frame();
    assert!(desk.table.entry().is_none());
    assert!(said(&desk).is_empty(), "not sent");
    desk.tap(desk.at_control(0, |a| *a == Act::Write));
    assert_eq!(desk.table.entry().map(|f| f.text).as_deref(), Some("Schöne Grüße"), "and not lost");
    write(&mut desk, &done.to_string());
    assert_eq!(said(&desk), ["Schöne Grüße"]);
    desk.frame();
    assert!(desk.table.entry().is_none());
}

/// While the key is held there is a point for the others in every picture, and then the line ends.
#[test]
fn draws_for_allies() {
    let Some(mut desk) = desk(&[Some(0)], Options::recommended(), (1280, 900)) else { return };
    let at = site(&desk, 0);
    let (x, y) = desk.at_point(0, at);
    desk.mouse((x, y));
    desk.outs.clear();
    desk.hold_key(Key::AltLeft, true);
    desk.hold_key(Key::KeyJ, true);
    desk.mouse((x + 60.0, y));
    desk.frame();
    desk.hold_key(Key::KeyJ, false);
    desk.hold_key(Key::AltLeft, false);
    desk.frame();
    let drawn: Vec<_> = desk.outs.iter().filter(|o| matches!(o, Out::Signal { .. } | Out::Drawn { .. })).collect();
    let place = |o: &Out| if let Out::Signal { what: Do::Draw, at, .. } = o { Some(*at) } else { None };
    assert_eq!(drawn.iter().filter(|o| matches!(o, Out::Drawn { seat: 0 })).count(), 1);
    assert!(matches!(drawn.last(), Some(Out::Drawn { seat: 0 })), "{drawn:?}");
    let (first, last) = (drawn.first().and_then(|o| place(o)), drawn.iter().rev().nth(1).and_then(|o| place(o)));
    let (Some(first), Some(last)) = (first, last) else { panic!("{drawn:?}") };
    assert!(last.0 > first.0 && last.1 == first.1, "{first:?} {last:?}");
}
