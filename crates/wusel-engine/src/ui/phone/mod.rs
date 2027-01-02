// SPDX-License-Identifier: GPL-3.0-or-later

//! The interface of Settlers IV on a phone: what is in it. How it looks and where everything lies is in the
//! crate `wusel-phone`; the land below it and the orders there are `scene/phone.rs`.
//!
//! The panel of the computer stays behind it, not drawn and not touched: it keeps what is selected and open, counts,
//! and gives the orders. The pages of the phone read it and press its buttons.
//!
//! | Module | |
//! |---|---|
//! | [`deeds`] | What a button does, and which window is open |
//! | [`make`] | Pictures, names, and the small things all pages need |
//! | [`frame`] | The strip, the groups, the large buttons, what cannot wait |
//! | [`cards`] | Who or what is selected |
//! | [`build`], [`goods`], [`people`], [`numbers`], [`menu`] | The windows |
//! | [`pages`] | A page of the panel as a window: whatever has none of its own |
//! | [`pictures`] | The game's pictures |

mod build;
mod cards;
#[cfg(test)]
mod covers;
mod deeds;
mod frame;
mod goods;
mod make;
mod menu;
mod numbers;
mod pages;
mod people;
mod pictures;

use super::Ui;
use super::UiEvent;
use crate::gpu::Gpu;
use crate::objects::Sets;
use deeds::{Deed, Mode, Screen, State};
use make::Make;
use std::time::Instant;
use wusel_game::game::Game;
use wusel_phone::hand::{Out, Phone as Hand};
use wusel_phone::page::Page;
use wusel_phone::size::Glass;
use wusel_ui::draw::{Color, List};
use wusel_ui::geom::Rect;
use wusel_ui::node::{Id, id};
use wusel_ui::render::Renderer;
use wusel_ui::text::Fonts;

pub(crate) use deeds::Order;

/// So often in a second the numbers are new.
const OFTEN: f64 = 8.0;
/// Two taps within this time and distance (millimetres) are one: all of the kind.
const TWICE: (f64, f32) = (0.35, 6.0);

/// What the match knows and the panel does not.
pub(crate) struct About<'a> {
    pub running: &'a wusel_match::Match,
    pub paused: bool,
    pub may_speed: bool,
    pub may_skip: bool,
    pub may_chat: bool,
    /// Others play along who can be sent signals.
    pub has_friends: bool,
    pub watches: bool,
    /// What is written at the moment, and to whom.
    pub typing: Option<String>,
    pub hearers: Option<String>,
    /// The house in hand is shown somewhere; it can stand there.
    pub shown: bool,
    pub fits: bool,
    /// Somebody can be found who is without work.
    pub idle: bool,
}

/// What somebody wants who pressed something.
pub(crate) enum Wish {
    Event(UiEvent),
    Order(Order),
    /// Show this place of the small map: 0 to 1 from its left and its upper edge.
    Show(f32, f32),
    /// Nobody is selected any more.
    Unselect,
}

/// The small map as it is now.
#[derive(Default)]
pub(crate) struct Map {
    /// The picture, if it is a new one.
    pub picture: Option<(u32, u32, Vec<u8>)>,
    /// How large it is in its own pixels.
    pub size: (f32, f32),
    /// Dots and marks in those pixels: where, how large, and their colour.
    pub dots: Vec<([f32; 2], f32, Color)>,
    /// The edge of what one sees.
    pub frame: [[f32; 4]; 4],
}

pub(crate) struct Phone {
    glass: Glass,
    hand: Hand<Deed>,
    state: State,
    pictures: pictures::Pictures,
    paint: Option<Renderer>,
    fonts: Fonts,
    page: Page<Deed>,
    began: Instant,
    /// When the page was made, in seconds since then.
    made: Option<f64>,
    tapped: Option<(f64, f32, f32)>,
    map: Map,
    /// A finger was on it, or something rolled, when it was laid out last.
    moving: bool,
    /// The finger that moves the house in hand, and how far that is from it (pixels).
    pub held: Option<(u64, [f32; 2])>,
}

/// Under this name a window keeps how far it was scrolled.
fn name(screen: Screen) -> Id {
    let of = |name: &str, n: usize| id(name).at(n);
    match screen {
        Screen::Build(n) => of("build", n.into()),
        Screen::Numbers(n) => of("numbers", n.into()),
        Screen::Page(n) => of("page", n),
        Screen::Stock => of("goods", 0),
        Screen::Share => of("goods", 1),
        Screen::Order => of("goods", 2),
        _ => id("window"),
    }
}

/// The same large button opens both.
fn same_thumb(a: Screen, b: Screen) -> bool {
    let goods = |s| matches!(s, Screen::Stock | Screen::Share | Screen::Order);
    std::mem::discriminant(&a) == std::mem::discriminant(&b) || goods(a) && goods(b)
}

impl Phone {
    pub fn new(glass: Glass) -> Phone {
        Phone {
            glass,
            hand: Hand::default(),
            state: State::default(),
            pictures: pictures::Pictures::default(),
            paint: None,
            fonts: crate::home::fonts(),
            page: Page::default(),
            began: Instant::now(),
            made: None,
            tapped: None,
            map: Map::default(),
            moving: false,
            held: None,
        }
    }

    pub fn glass(&self) -> Glass {
        self.glass
    }

    pub fn set_glass(&mut self, glass: Glass) {
        if self.glass != glass {
            self.glass = glass;
            (self.made, self.page) = (None, Page::default());
        }
    }

    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    // ---- fingers ----

    /// A finger comes down. False: it is for the land.
    pub fn down(&mut self, finger: u64, x: f32, y: f32) -> bool {
        let now = self.now();
        self.hand.down(finger, x, y, now)
    }

    pub fn has(&self, finger: u64) -> bool {
        self.hand.has(finger)
    }

    pub fn moved(&mut self, finger: u64, x: f32, y: f32, ui: &mut Ui) -> Vec<Wish> {
        let out = self.hand.moved(finger, x, y, self.now());
        self.wishes(out, ui)
    }

    pub fn up(&mut self, finger: u64, x: f32, y: f32, ui: &mut Ui) -> Vec<Wish> {
        let out = self.hand.up(finger, x, y, self.now());
        self.wishes(out, ui)
    }

    /// What each button does, and the middle of it.
    pub fn buttons(&self) -> Vec<(String, (f32, f32))> {
        let middle = |r: Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        self.hand.laid.spots.iter().map(|s| (format!("{:?}", s.deed), middle(s.at))).collect()
    }

    /// The fingers are gone, and nothing was pressed.
    pub fn let_go(&mut self) {
        self.hand.let_go();
    }

    /// What is held down does it again.
    pub fn pass(&mut self, ui: &mut Ui) -> Vec<Wish> {
        let out = self.hand.pass(self.now());
        self.wishes(out, ui)
    }

    fn wishes(&mut self, out: Vec<Out<Deed>>, ui: &mut Ui) -> Vec<Wish> {
        let mut all = Vec::new();
        for o in out {
            match o {
                Out::Do(deed) => {
                    self.take(deed, ui, &mut all);
                    self.made = None;
                }
                Out::Map(x, y) => all.push(Wish::Show(x, y)),
            }
        }
        all
    }

    // ---- the land ----

    /// A tap beside an open window only closes it. (With a house in hand, the next one is shown there.)
    pub fn tapped_beside(&mut self, ui: &mut Ui) -> bool {
        if !self.has_window(ui) {
            return false;
        }
        let building = ui.selected_building.is_some() && matches!(self.state.window, Some(Screen::Build(_)));
        self.close(ui);
        self.made = None;
        !building
    }

    /// The signal that the next tap gives.
    pub fn take_signal(&mut self) -> Option<wusel_match::signals::Signal> {
        self.made = None;
        self.state.signal.take()
    }

    /// The second of two taps, one right after the other.
    pub fn is_second_tap(&mut self, x: f32, y: f32) -> bool {
        let now = self.now();
        let near = |(t, px, py): (f64, f32, f32)| now - t < TWICE.0 && (px - x).hypot(py - y) < self.glass.px(TWICE.1);
        let second = self.tapped.is_some_and(near);
        self.tapped = (!second).then_some((now, x, y));
        second
    }

    /// What is held with an order.
    pub fn mods(&self) -> crate::scene::hand::Mods {
        crate::scene::hand::Mods {
            shift: self.state.append,
            ctrl: self.state.mode == Mode::Patrol,
            alt: self.state.mode == Mode::Walk,
        }
    }

    pub fn is_adding(&self) -> bool {
        self.state.adding
    }

    /// So near (pixels) a finger takes hold of the house in hand.
    pub fn reach(&self) -> f32 {
        self.glass.px(8.5)
    }

    fn has_window(&self, ui: &Ui) -> bool {
        self.state.window.is_some() || ui.asks() || ui.question.is_some()
    }

    /// The button "back" of the phone: the window goes, or what the next tap would do. False: there was nothing.
    pub fn step_back(&mut self, ui: &mut Ui) -> bool {
        self.made = None;
        if self.has_window(ui) {
            self.close(ui);
            return true;
        }
        self.state.signal.take().is_some() || std::mem::take(&mut self.state.adding)
    }

    pub fn open_menu(&mut self) {
        self.made = None;
        self.open(Screen::Menu);
    }

    /// Somebody begins to write: the lines are there to see.
    pub fn show_messages(&mut self) {
        if self.state.window != Some(Screen::Messages) {
            self.made = None;
            self.state.back.clear();
            self.open(Screen::Messages);
        }
    }

    // ---- pictures ----

    /// Something happened on the land that it has to show at once.
    pub fn stale(&mut self) {
        self.made = None;
    }

    /// It is time for [`Self::build`].
    pub fn is_due(&self) -> bool {
        self.hand.is_moving() || self.moving || self.made.is_none_or(|t| self.now() - t > 1.0 / OFTEN)
    }

    /// Everything that is to be seen now, if it is not as it was a moment ago.
    pub fn build(&mut self, ui: &mut Ui, g: &Game, sets: &mut Sets, about: &About) {
        let now = self.now();
        let moving = self.hand.is_moving();
        // (once more when it has come to rest)
        let moves = std::mem::replace(&mut self.moving, moving) || moving;
        if self.made.is_none_or(|t| now - t > 1.0 / OFTEN) {
            self.made = Some(now);
            let made = Make::new(ui, g, sets, about, &mut self.pictures, &mut self.state).page();
            if made == self.page && !moves && self.hand.laid.map.is_some() {
                return;
            }
            self.page = made;
        } else if !moves {
            return;
        }
        self.hand.show(&self.page, self.glass, &mut self.fonts);
    }

    /// How much of the glass is covered at the left and at the right, in pixels.
    pub fn edges(&self) -> [f32; 2] {
        use wusel_phone::arrange::Part;
        let middle = self.glass.w / 2.0;
        let mut edges = [0.0f32; 2];
        for (part, at) in &self.hand.laid.parts {
            if matches!(part, Part::Map | Part::Thumb) {
                if at.center().0 < middle {
                    edges[0] = edges[0].max(at.right());
                } else {
                    edges[1] = edges[1].max(self.glass.w - at.x);
                }
            }
        }
        edges
    }

    pub fn set_map(&mut self, map: Map) {
        let picture = map.picture.or(self.map.picture.take());
        self.map = Map { picture, ..map };
    }

    pub fn draw(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32)) {
        let paint = self.paint.get_or_insert_with(|| Renderer::new(&gpu.device, format));
        for f in self.pictures.take_fresh() {
            paint.set(&gpu.device, &gpu.queue, f.pic, f.w, f.h, &f.rgba);
        }
        let map = id("small map");
        if let Some((w, h, rgba)) = self.map.picture.take() {
            paint.set(&gpu.device, &gpu.queue, map, w, h, &rgba);
        }
        let mut list = List::default();
        list.append(&self.hand.laid.list);
        if let Some(at) = self.hand.laid.map {
            draw_map(&mut list, at, &self.map, paint.knows(map).then_some(map), self.glass.px(0.35).max(1.0));
        }
        paint.prepare(&gpu.device, &gpu.queue, size, &list, &self.fonts);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("phone"),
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

fn draw_map(list: &mut List, at: Rect, map: &Map, picture: Option<Id>, line: f32) {
    let (kx, ky) = (at.w / map.size.0.max(1.0), at.h / map.size.1.max(1.0));
    list.clip(at);
    if let Some(picture) = picture {
        list.picture(picture, at, 0.0, wusel_ui::draw::WHITE);
    }
    for ([x, y], size, color) in &map.dots {
        let size = (size * kx).max(line);
        list.fill(Rect::new(at.x + x * kx - size / 2.0, at.y + y * ky - size / 2.0, size, size), 0.0, *color);
    }
    for (n, [x, y, w, h]) in map.frame.into_iter().enumerate().filter(|(_, r)| r[2] > 0.0 && r[3] > 0.0) {
        // (two go across, two down, and each is as thick as a line)
        let (w, h) = if n < 2 { (w * kx, line) } else { (line, h * ky) };
        list.fill(Rect::new(at.x + x * kx, at.y + y * ky, w, h), 0.0, [255, 255, 255, 230]);
    }
    list.pop();
}
