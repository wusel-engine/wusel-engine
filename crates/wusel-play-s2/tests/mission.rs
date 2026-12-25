// SPDX-License-Identifier: GPL-3.0-or-later

//! Missions of the campaigns: their pages open, wait for each other, and stay
//! in the diary. Needs the game's files.

use crate::common;
use common::*;
use wusel_formats_s2::{Map, resolve};
use wusel_play_s2::options::Language;
use wusel_play_s2::{Mode, Options, Out};
use wusel_s2::State;
use wusel_s2::campaign::{self, Page, PageKind, Picture, Preset, TextFile, TextId};
use wusel_s2::data::BuildingType;
use wusel_s2::notes::Note;
use wusel_ui_s2::game::{Game, News};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::window::Window;

fn chapter(folder: &std::path::Path, campaign: &str, number: &str) -> State {
    let mission = campaign::find(campaign, number).unwrap();
    let map = Map::open(&resolve(folder, mission.map)).unwrap();
    campaign::start(&map, mission, Preset::Vanilla, 1).unwrap()
}

/// Does what the client does: a paused match gets no time.
fn obey(desk: &mut Desk) -> Vec<bool> {
    let pauses = desk.outs.drain(..).filter_map(|o| if let Out::Pause(on) = o { Some(on) } else { None });
    let pauses: Vec<bool> = pauses.collect();
    if let Some(&paused) = pauses.last() {
        desk.table.mode(Mode { paused, ..Mode::default() });
    }
    pauses
}

fn text(desk: &Desk, seat: usize) -> Option<String> {
    let shared = desk.table.shared();
    let place = desk.table.place(seat);
    shared.answers(&desk.state, place.viewpoint(shared)).mission().map(|m| m.text)
}

fn is_open(desk: &Desk, seat: usize) -> bool {
    desk.table.place(seat).ui.windows().contains(&Window::Mission)
}

fn close(desk: &mut Desk) {
    let at = desk.at_control(0, |act| *act == Act::Close);
    desk.click(at);
    desk.mouse((3.0, 300.0));
}

#[test]
fn pages_open_one_after_the_other() {
    for folder in folders().into_iter().take(2) {
        let Some(gpu) = gpu() else { return };
        let state = chapter(&folder, "s2:roman", "1");
        let options = Options { edge_scroll: false, ..Options::vanilla() };
        let mut desk = Desk::new(gpu, folder, state, &[Some(0)], options, (1024, 768));
        assert!(!is_open(&desk, 0));
        (0..4).for_each(|_| desk.frame());
        assert!(is_open(&desk, 0), "the briefing");
        assert_eq!(obey(&mut desk), [true]);
        let briefing = text(&desk, 0).unwrap();
        assert!(briefing.len() > 100, "{briefing:?}");
        desk.draw("briefing");
        close(&mut desk);
        assert!(!is_open(&desk, 0));
        assert_eq!(obey(&mut desk), [false]);

        // Two things at once.
        let id = |number| Some(TextId { file: TextFile::Chapter(1), number });
        let first = desk.state.diary().remove(0);
        let page = |number, allows| Page {
            kind: PageKind::Event,
            frame: desk.state.now(),
            text: id(number),
            hint: id(number + 1),
            allows,
            ..first.clone()
        };
        let pages = [page(2, &[BuildingType::Farm]), page(4, &[])];
        desk.notes.extend(pages.map(Note::Mission));
        desk.frame();
        let one = text(&desk, 0).unwrap();
        assert!(is_open(&desk, 0) && one != briefing);
        assert_eq!(obey(&mut desk), [true]);
        close(&mut desk);
        assert!(is_open(&desk, 0), "the next page");
        assert_ne!(text(&desk, 0).unwrap(), one);
        close(&mut desk);
        assert!(!is_open(&desk, 0));
        assert_eq!(obey(&mut desk), [false]);
        let news: Vec<_> = desk.table.letters(0).unwrap().messages().into_iter().map(|m| m.news).collect();
        assert!(matches!(news[..], [News::NewBuilding(_)]), "{news:?}");

        // All of it stands in the diary, behind the note in the post office.
        let state = desk.state.clone();
        desk.table.open(&state, 0, Window::Post);
        desk.frame();
        let at = desk.at_control(0, |act| *act == Act::Open(Window::Mission));
        desk.click(at);
        assert!(is_open(&desk, 0));
        let diary = text(&desk, 0).unwrap();
        assert!(diary.contains(&one) && diary.contains(&briefing));
        assert!(obey(&mut desk).is_empty(), "nobody has to wait for that");
        desk.draw("diary");

        // A savegame knows its own past, and does not tell it again.
        desk.table.place_mut(0).ui.close_all();
        desk.table.reset(&state);
        desk.wait(0.5);
        assert!(!is_open(&desk, 0));
        let diary = text(&desk, 0).unwrap();
        assert!(diary.contains(&briefing) && !diary.contains(&one));
    }
}

/// Only who plays the mission reads its pages; the world campaign has pictures
/// the windows cannot show, but words.
#[test]
fn whose_pages() {
    let (Some(folder), Some(gpu)) = (folders().into_iter().next(), gpu()) else { return };
    let state = chapter(&folder, "s2:world", "europe");
    let options = Options { language: Language::German, ..Options::recommended() };
    let mut desk = Desk::new(gpu, folder, state, &[Some(0), Some(1), None], options, (1600, 900));
    desk.table.mode(Mode { network: true, ..Mode::default() });
    (0..4).for_each(|_| desk.frame());
    let open = |desk: &Desk| [0, 1, 2].map(|seat| is_open(desk, seat));
    assert_eq!(open(&desk), [false; 3], "the continents begin without words");
    let won = Page {
        mission: desk.state.mission.as_ref().unwrap().id,
        kind: PageKind::Won,
        frame: desk.state.now(),
        text: Some(TextId { file: TextFile::Game, number: 581 }),
        hint: None,
        picture: Picture::Continent("EUROPE"),
        at: None,
        allows: &[],
    };
    desk.notes.push(Note::Mission(won));
    desk.frame();
    assert_eq!(open(&desk), [true, false, false]);
    assert!(text(&desk, 0).is_some_and(|t| t.len() > 20) && text(&desk, 1).is_none());
    desk.draw("continent");
    assert!(obey(&mut desk).is_empty(), "others play along");
}
