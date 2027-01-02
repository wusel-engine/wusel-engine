// SPDX-License-Identifier: GPL-3.0-or-later

//! What a lesson sees of the screen and shows there.

use crate::common;
use common::*;
use wusel_play_s2::lesson::Looked;
use wusel_play_s2::options::{Options, Places};
use wusel_play_s2::out::Out;
use wusel_ui_s2::game::{Action, Lesson, Point};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::window::Window;

fn lesson(done: usize, at: Option<Point>) -> Lesson {
    Lesson {
        id: done as u64 + 1,
        title: "Lesson".into(),
        tasks: vec!["Look".into(), "Build".into()],
        done,
        text: "So and so.".into(),
        at,
        show: "Show me".into(),
        ways: if done == 2 { vec!["Next".into(), "Again".into()] } else { Vec::new() },
    }
}

fn desk() -> Option<Desk> {
    let options = Options { edge_scroll: false, places: Places::Off, ..Options::recommended() };
    Some(Desk::new(gpu()?, folders().into_iter().next()?, meadow(), &[Some(0)], options, (1024, 768)))
}

/// Whether the colour of the arrow is anywhere in the picture.
fn shows_arrow(pixels: &[u8]) -> bool {
    let close = |p: &[u8]| p.iter().zip([80u8, 220, 255]).all(|(a, b)| a.abs_diff(b) <= 3);
    pixels.chunks(4).filter(|p| close(&p[..3])).count() > 60
}

#[test]
fn what_somebody_looks_at() {
    let Some(mut desk) = desk() else { return };
    let first = desk.table.outlook(0).unwrap();
    let looked = |desk: &Desk| desk.table.looked(&desk.state, 0, first);
    assert_eq!(looked(&desk), Looked::default());
    desk.table.scroll(0, [400.0, 0.0]);
    desk.frame();
    assert_eq!(looked(&desk), Looked { moved: true, ..Looked::default() });
    desk.table.place_mut(0).eye.zoom *= 1.3;
    assert!(looked(&desk).zoomed);
    let state = desk.state.clone();
    desk.table.open(&state, 0, Window::Map);
    assert!(looked(&desk).map && !looked(&desk).store);
    desk.table.open(&state, 0, Window::House(Point { x: HOMES[0].x, y: HOMES[0].y }));
    assert!(looked(&desk).store && !looked(&desk).aid);
    desk.table.place_mut(0).aid = Some(true);
    assert!(looked(&desk).aid);
}

#[test]
fn an_arrow_leads_to_the_place() {
    let Some(mut desk) = desk() else { return };
    assert!(!shows_arrow(&desk.draw("no-lesson")));
    // far away: it is at the edge
    let there = Point { x: HOMES[1].x, y: HOMES[1].y };
    desk.table.client().lesson = Some(lesson(1, Some(there)));
    desk.wait(0.5);
    assert_eq!(desk.table.place(0).ui.windows(), [Window::Lesson]);
    assert!(shows_arrow(&desk.draw("lesson-far")));
    // "Show me" goes there
    let at = desk.at_control(0, |act| *act == Act::Game(Action::GoTo(there)));
    desk.click(at);
    desk.frame();
    let (x, y) = desk.at_node(0, HOMES[1]);
    assert!((x - 512.0).abs() < 60.0 && (y - 384.0).abs() < 60.0, "{x}, {y}");
    assert!(shows_arrow(&desk.draw("lesson-near")));
    // over: no arrow, and the client hears where somebody wants to go
    desk.table.client().lesson = Some(lesson(2, None));
    desk.wait(0.5);
    assert!(!shows_arrow(&desk.draw("lesson-over")));
    let at = desk.at_control(0, |act| *act == Act::Game(Action::Lesson(1)));
    desk.outs.clear();
    desk.click(at);
    desk.frame();
    assert!(desk.outs.contains(&Out::Lesson(1)), "{:?}", desk.outs);
}
