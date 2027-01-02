// SPDX-License-Identifier: GPL-3.0-or-later

//! The strip of the debug view ([`crate::debug_view`]) in the middle of the upper edge, in the look
//! of the game below: whose view it is, the way to the other players, and the numbers that can be
//! unfolded below it. It never has the keys, and of the mouse and of fingers only what comes down on
//! one of its buttons ([`Strip::at`]): everything else is for the match.
//!
//! There is only one bar: while that of the time ([`super::playback`]) is there, which has the players and all there
//! is to try, too, nothing is left of this one but the button for the numbers.

use super::{Look, Under, fonts, screen};
use crate::gpu::Gpu;
use std::time::Instant;
use winit::event::WindowEvent;
use wusel_input::devices::Devices;
use wusel_input::input::Input;
use wusel_match::GameId;
use wusel_ui::geom::Rect;
use wusel_ui::node::{Id, Sign, id};
use wusel_ui::page::{Body, Cell, Item, Items, Page, Part, People, Person};
use wusel_ui::render::Renderer;
use wusel_ui::ui::Ui;

const PAGE: Id = id("debug-strip");
pub const BEFORE: Id = id("debug-before");
pub const NEXT: Id = id("debug-next");
pub const TIME: Id = id("debug-time");
pub const FOLD: Id = id("debug-fold");
pub const RAW: Id = id("debug-raw");

/// What is to be read there.
#[derive(Clone, Default, PartialEq)]
pub struct Shown {
    pub plate: Option<(u8, [u8; 4])>,
    pub name: String,
    /// There are other players to look at.
    pub turns: bool,
    /// The bar of the time can be opened from here; and it is there.
    pub aids: bool,
    pub bar: bool,
    pub speed: String,
    pub open: bool,
    pub raw: bool,
    /// Each with its heading, and its lines.
    pub groups: Vec<(String, String)>,
    /// In pixels: what is above it, what is at the left, and where something begins at the right.
    pub place: [f32; 3],
}

#[derive(Default)]
pub struct Strip {
    pages: Option<Pages>,
    paint: Option<Renderer>,
}

struct Pages {
    ui: Ui,
    look: Look,
    game: GameId,
    input: Input,
    since: Instant,
    shown: Option<Shown>,
    /// What can be pressed, and where.
    places: Vec<(Id, Rect)>,
}

impl Pages {
    fn new(game: GameId, size: (u32, u32)) -> Self {
        let size = screen(size);
        let look = Look::over(game, size.unit());
        let mut ui = Ui::new(look.skin.clone(), fonts(), size);
        ui.language = crate::tr::language();
        let bindings = super::controls::of_pages(&super::controls::Keys::new().changes);
        let input = Input::new(Devices::simulated(), bindings, crate::touch::is_phone());
        Pages { ui, look, game, input, since: Instant::now(), shown: None, places: Vec::new() }
    }

    fn show(&mut self, game: GameId, size: (u32, u32), shown: Shown) {
        if screen(size) != self.ui.screen() {
            self.ui.set_screen(screen(size));
            self.shown = None;
        }
        let unit = self.ui.screen().unit();
        if self.game != game || self.look.next(unit, Under::default()).is_some() {
            (self.game, self.look) = (game, Look::over(game, unit));
            self.ui.wear(self.look.skin.clone());
        }
        if self.shown.as_ref() != Some(&shown) {
            let page = page_of(&shown, size.0 as f32, unit);
            if self.ui.page().is_none() { self.ui.open(page) } else { self.ui.set(PAGE, page) }
            self.shown = Some(shown);
        }
        self.ui.run(&mut self.input, self.since.elapsed().as_secs_f64());
        self.ui.take_sounds();
        self.ui.take_wanted();
        self.places = self.ui.places().into_iter().filter(|(id, _)| [BEFORE, NEXT, TIME, FOLD, RAW].contains(id)).collect();
    }
}

fn page_of(s: &Shown, wide: f32, unit: f32) -> Page {
    let button = |id: Id, sign: Sign, help: String| Item { sign: Some(sign), help: help.as_str().into(), ..Item::new(id, &help) };
    let items = |name: &str, all: Vec<Item>| Body::Items(Items::new(name, all));
    let mut page = Page::new(PAGE, "land", "");
    // as much to both sides of the middle, so that it covers no panel
    let [top, left, right] = s.place;
    let middle = wide / 2.0;
    let far = 2.0 * (middle - left).min(right - middle).max(0.0) / unit - 40.0;
    let room = Item { place: Some((far.max(300.0), top / unit)), ..Item::default() };
    page = page.with("room", items("debug-room", vec![room]));
    let turns = s.turns && !s.bar;
    if turns {
        page = page.with("before", items("debug-back", vec![button(BEFORE, Sign::Left, tr!("debug-before"))]));
    }
    let mut cells: Vec<Cell> = s.plate.iter().map(|(number, color)| Cell::Place { number: usize::from(*number), color: *color }).collect();
    cells.extend([Cell::Name(s.name.as_str().into()), Cell::Note(s.speed.as_str().into())]);
    let who = Person { id: id("debug-who"), seat: None, who: Default::default(), cells, under: None };
    if !s.bar {
        page = page.with("whom", Body::People(People { id: id("debug-whom"), columns: Vec::new(), rows: vec![who] }));
    }
    let mut after = Vec::new();
    if turns {
        after.push(button(NEXT, Sign::Right, tr!("debug-next")));
    }
    if s.aids && !s.bar {
        after.push(button(TIME, Sign::Gear, tr!("debug-time")));
    }
    after.push(match s.open {
        true => button(FOLD, Sign::Up, tr!("debug-fold")),
        false => button(FOLD, Sign::Down, tr!("debug-unfold")),
    });
    page = page.with("after", items("debug-after", after));
    for (title, text) in &s.groups {
        page.parts.push(Part { slot: "said", body: Body::Story { title: title.as_str().into(), text: text.as_str().into(), pic: None } });
    }
    if s.open {
        let raw = Item { sign: s.raw.then_some(Sign::Check), help: tr!("debug-raw-help").as_str().into(), ..Item::new(RAW, &tr!("debug-raw")) };
        page = page.with("also", items("debug-also", vec![raw]));
    }
    page
}

impl Strip {
    pub fn hide(&mut self) {
        self.pages = None;
    }

    pub fn is_shown(&self) -> bool {
        self.pages.is_some()
    }

    pub fn show(&mut self, game: GameId, size: (u32, u32), shown: Shown) {
        self.pages.get_or_insert_with(|| Pages::new(game, size)).show(game, size, shown);
    }

    /// The pointer has moved: a button under it looks different.
    pub fn pointed(&mut self, event: &WindowEvent) {
        if let Some(p) = &mut self.pages {
            p.input.devices.window_event(event);
        }
    }

    /// The button at this place of the window.
    pub fn at(&self, (x, y): (f32, f32)) -> Option<Id> {
        let on = |r: &Rect| x >= r.x && x < r.right() && y >= r.y && y < r.bottom();
        self.pages.as_ref()?.places.iter().find(|(_, r)| on(r)).map(|p| p.0)
    }

    pub fn render(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32)) {
        let Some(p) = &mut self.pages else { return };
        let paint = self.paint.get_or_insert_with(|| Renderer::new(&gpu.device, format));
        let now = p.since.elapsed().as_secs_f64();
        let mut list = p.ui.paint(now).list.clone();
        p.look.skin.alive(&mut list, now, p.ui.calm);
        paint.take_from(&gpu.device, &gpu.queue, &mut p.ui);
        paint.prepare(&gpu.device, &gpu.queue, size, &list, p.ui.fonts());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("debug strip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            paint.draw(&mut pass);
        }
        gpu.queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(u32, u32); 5] = [(1366, 768), (1920, 1080), (1280, 800), (2400, 1080), (3840, 2160)];

    fn shown(open: bool, name: &str) -> Shown {
        let lines = |n: usize| vec!["Saw mill 2 (12, 14) (30, 9), Fisher 1 (844, 540), Weapon smith 1 (732, 516)"; n].join("\n");
        let groups = if open { [4, 3, 6, 1].map(|n| ("A heading".to_owned(), lines(n))).to_vec() } else { Vec::new() };
        Shown { plate: Some((7, [200, 40, 40, 255])), name: name.into(), turns: true, aids: true, speed: "60×".into(), open, groups, place: [0.0, 210.0, 10_000.0], ..Shown::default() }
    }

    fn strip(size: (u32, u32), shown: Shown) -> Strip {
        let mut s = Strip::default();
        for _ in 0..3 {
            s.show(GameId::S4, size, shown.clone());
        }
        s
    }

    /// While the other bar is there, this one has nothing that is there, too: only the numbers, and how to open them.
    #[test]
    fn there_is_only_one_bar() {
        for size in SIZES {
            for open in [false, true] {
                let s = strip(size, Shown { bar: true, ..shown(open, "Player 7: Computer (normal, bonus)") });
                let pages = s.pages.as_ref().unwrap();
                let mut there: Vec<Id> = pages.places.iter().map(|p| p.0).collect();
                there.dedup();
                assert_eq!(there, if open { vec![FOLD, RAW] } else { vec![FOLD] }, "{size:?} {open}");
                assert_eq!(pages.ui.problems(), [""; 0], "{size:?} {open}");
            }
        }
    }

    /// What is not a button is for the match, also between the lines.
    #[test]
    fn only_buttons_take_a_click() {
        for size in SIZES {
            for open in [false, true] {
                let s = strip(size, shown(open, "Player 7: Computer (normal, bonus)"));
                let places = s.pages.as_ref().unwrap().places.clone();
                let mut there: Vec<Id> = places.iter().map(|p| p.0).collect();
                there.dedup();
                assert_eq!(there.len(), if open { 5 } else { 4 }, "{size:?} {open}");
                for (x, y) in (0..size.0).step_by(5).flat_map(|x| (0..size.1).step_by(5).map(move |y| (x as f32, y as f32))) {
                    let on = places.iter().find(|(_, r)| x >= r.x && x < r.right() && y >= r.y && y < r.bottom());
                    assert_eq!(s.at((x, y)), on.map(|p| p.0));
                }
                let area: f32 = places.iter().map(|(_, r)| r.w * r.h).sum();
                assert!(area < size.0 as f32 * size.1 as f32 * 0.02, "{size:?}: the buttons are small, {area}");
            }
        }
    }

    /// It stands in the middle, beside the panel at the left and below the bar.
    #[test]
    fn it_covers_nothing() {
        for size in SIZES {
            for open in [false, true] {
                let mut what = shown(open, "Player 7: Computer (normal, bonus)");
                (what.place[0], what.place[1]) = (100.0, size.0 as f32 * 0.17);
                let s = strip(size, what.clone());
                let ui = &s.pages.as_ref().unwrap().ui;
                for r in ui.panels() {
                    assert!(r.x >= what.place[1] && r.right() <= size.0 as f32 - what.place[1], "{size:?} {open}: {r:?}");
                    assert!(r.y >= 100.0 && r.bottom() <= size.1 as f32 * 0.9, "{size:?} {open}: {r:?}");
                    assert!(open || r.h < size.1 as f32 * 0.075, "folded it is one narrow line: {r:?}");
                }
                assert_eq!(ui.problems(), [""; 0], "{size:?} {open}");
            }
        }
    }
}
