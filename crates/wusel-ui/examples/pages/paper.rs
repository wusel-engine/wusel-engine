//! A skin as a module: a book on a wooden table. It has frames that are
//! pictures, its own font, and its own arrangement of three pages; every
//! other page, sheet and list gets the usual one in its looks.

use super::pictures;
use std::{borrow::Cow, sync::LazyLock};
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{Pic, State},
    geom::Rect,
    node::*,
    packed::{self, Picture},
    page::*,
    screen::Room,
    skin::*,
    theme::{Plate, Theme},
};

pub struct Paper {
    theme: Theme,
}

/// They are always the same: painted and packed once for all who wear it.
static PICTURES: LazyLock<Vec<(String, Image)>> = LazyLock::new(drawn);
static PACKED: LazyLock<Vec<(Pic, Picture)>> = LazyLock::new(|| packed::all(&PICTURES, 4));

const LOOK: &str = include_str!("paper.theme");

impl Paper {
    pub fn new() -> Paper {
        let mut t = Theme::default();
        // the file belongs to the program: a mistake shows in the tests
        if let Err(e) = t.read(LOOK) {
            eprintln!("paper.theme, {e}");
        }
        Paper { theme: t }
    }
}

/// Two pages of a book next to each other, or one where there is no room.
fn book(page: &Page, room: &Room, left: Vec<Node>, right: Vec<Node>) -> Node {
    let small = room.w < 1250.0;
    let mut kids = vec![column(left).fill()];
    if !small && !right.is_empty() {
        kids.push(column(right).fill());
    }
    let mut all = vec![row(kids).gap(90.0).fill()];
    all.extend(hints(page));
    let edge = if small { (0.0, 0.0) } else { (30.0, 14.0) };
    column(vec![column(all).plate(Plate::Panel).fill()]).fill().pad(edge.0, edge.1)
}

impl Paper {
    fn start(&self, page: &Page, room: &Room) -> Option<Node> {
        let Some(Body::Items(l)) = page.part("main") else { return None };
        let (small, main): (Vec<&Item>, Vec<&Item>) = l.items.iter().partition(|i| i.rank == Rank::Small);
        if room.w < 1250.0 || room.h < 520.0 + 4.0 * room.finger.max(84.0) {
            return None;
        }
        let mut left = vec![title(&page.title), space()];
        left.extend(main.iter().map(|i| {
            let mut n = item_button(i, room).plate(Plate::Quiet).least(0.0, 84.0);
            n.first = i.first;
            n
        }));
        left.push(space());
        left.push(row(small.iter().map(|i| item_button(i, room).plate(Plate::Quiet)).collect()));
        let right = vec![picture("painting", 10.0, 10.0).fill(), explain(3)];
        Some(book(page, room, left, right))
    }

    fn campaigns(&self, page: &Page, room: &Room) -> Option<Node> {
        let (Some(Body::Items(l)), Some(Body::Pick(game))) = (page.part("main"), page.part("game")) else { return None };
        let left = vec![heading(page, vec![]), pick(game), item_lines(l, 0.0)];
        let story = scroll("story", part(page.part("story")?, room));
        Some(book(page, room, left, vec![story]))
    }

    fn options(&self, page: &Page, room: &Room) -> Option<Node> {
        let (Some(tabs), Some(search)) = (page.part("tabs"), page.part("search")) else { return None };
        let (Body::Pick(tabs), Some(Body::Pick(preset))) = (tabs, page.part("preset")) else { return None };
        if room.w < 1250.0 || room.h < 640.0 {
            return None;
        }
        // the parts are bookmarks on the left page
        let marks = pick_items(tabs, |_, name| row(vec![label(name).wide()]));
        let mut left = vec![heading(page, vec![]), part(search, room)];
        left.push(scroll("marks", column(marks).gap(8.0)));
        left.push(explain(5));
        let right = vec![pick(preset), part(page.part("main")?, room)];
        let mut all = vec![row(vec![column(left).width(Len::Fill(2.0)).tall(), column(right).width(Len::Fill(3.0)).tall()]).gap(80.0).fill()];
        all.extend(hints(page));
        Some(column(vec![column(all).plate(Plate::Panel).fill()]).fill().pad(30.0, 14.0))
    }
}

impl Skin for Paper {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        match &*page.kind {
            "start" => self.start(page, room),
            "campaigns" => self.campaigns(page, room),
            "options" => self.options(page, room),
            _ => None,
        }
    }

    fn go(&self, _from: &str, _to: &str) -> Go {
        Go::Own(0)
    }

    /// A leaf turns: the new page is uncovered from the outer edge.
    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        if go != Go::Own(0) {
            return motion(go, t, leaving, back, screen);
        }
        let t = t * t * (3.0 - 2.0 * t);
        // the uncovered part grows from the right, on the way back from the left
        let new = if back { Rect::new(0.0, 0.0, screen.w * t, screen.h) } else { Rect::new(screen.w * (1.0 - t), 0.0, screen.w * t, screen.h) };
        let old = if back { Rect::new(screen.w * t, 0.0, screen.w * (1.0 - t), screen.h) } else { Rect::new(0.0, 0.0, screen.w * (1.0 - t), screen.h) };
        State { clip: Some(if leaving { old } else { new }), ..State::default() }
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        vec![("slab".into(), Cow::Borrowed(include_bytes!("../../assets/Bitter-ExtraBold.ttf")))]
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        PICTURES.clone()
    }

    fn packed(&self) -> Vec<(Pic, Picture)> {
        PACKED.clone()
    }
}

fn drawn() -> Vec<(String, Image)> {
    let ink = [74.0, 46.0, 28.0];
    let red = [150.0, 30.0, 22.0];
    vec![
        ("table".into(), pictures::wood(960, 600)),
        ("book".into(), pictures::paper(900, 600)),
        ("painting".into(), pictures::land(640, 480, 4)),
        ("slip".into(), pictures::slip([240.0, 226.0, 192.0], ink, 1.6)),
        ("slip.focus".into(), pictures::slip([255.0, 206.0, 104.0], red, 3.0)),
        ("slip.chosen".into(), pictures::slip([98.0, 38.0, 28.0], [226.0, 180.0, 90.0], 1.6)),
        ("slip.down".into(), pictures::slip([226.0, 160.0, 60.0], red, 3.0)),
        ("groove".into(), pictures::slip([196.0, 172.0, 128.0], ink, 1.0)),
        ("seal".into(), pictures::seal()),
    ]
}
