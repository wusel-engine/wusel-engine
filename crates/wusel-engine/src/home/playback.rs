// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar of somebody who watches a replay or a running match on the screens of Settlers II
//! and III: at the upper edge, in the look of the menu. (The scene of Settlers IV has its own,
//! `netui`.)

use super::{Look, fonts, screen};
use crate::gpu::Gpu;
use crate::replay::{Control, Viewer};
use wgpu::TextureView;
use winit::event::{ElementState, TouchPhase, WindowEvent};
use winit::keyboard::PhysicalKey;
use wusel_input::devices::Devices;
use wusel_input::input::Input;
use wusel_ui::geom::Rect;
use wusel_ui::node::{Id, id};
use wusel_ui::page::{Body, Entry, Item, Items, Page, Value};
use wusel_ui::render::Renderer;
use wusel_ui::ui::{Ui, What};

const PAGE: Id = id("playback");
const TIME: Id = id("time");
/// Seconds a slider has to rest before the match jumps there.
const REST: f64 = 0.15;
/// Seconds the buttons stay when the pointer has left them.
const LINGER: f64 = 2.5;

pub struct Playback {
    ui: Ui,
    look: Look,
    input: Input,
    paint: Renderer,
    clock: f64,
    /// Where the bar is.
    panels: Vec<Rect>,
    pointer: (f32, f32),
    /// The mouse button went down there; it goes up there, too.
    pressed: bool,
    /// Fingers that began there.
    fingers: Vec<u64>,
    /// When somebody was there last: the buttons are only shown then, so that more of the land
    /// is seen.
    used: f64,
    /// Where the slider was pulled to, and when.
    goal: Option<(f32, f64)>,
    /// The page as it was made last.
    shown: Option<(Vec<(Control, String)>, String, u64, u64)>,
}

fn id_of(c: Control) -> Id {
    match c {
        Control::Back => id("back-30"),
        Control::Slower => id("slower"),
        Control::Pause => id("pause"),
        Control::Faster => id("faster"),
        Control::Forward => id("forward-30"),
        Control::View => id("view"),
        Control::PlayOn => id("play-on"),
        Control::Seat(p) => id("seat").at(p.into()),
        Control::Start => id("start"),
        Control::Cancel => id("cancel"),
    }
}

impl Playback {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let size = screen((1280, 720));
        let look = Look::new(size.unit(), None);
        let mut ui = Ui::new(look.skin.clone(), fonts(), size);
        ui.language = crate::tr::language();
        let bindings = super::controls::of_pages(&super::controls::Keys::new().changes);
        Self {
            ui,
            look,
            input: Input::new(Devices::simulated(), bindings, crate::touch::is_phone()),
            paint: Renderer::new(&gpu.device, format),
            clock: 0.0,
            panels: Vec::new(),
            pointer: (-1.0, -1.0),
            pressed: false,
            fingers: Vec::new(),
            used: LINGER,
            goal: None,
            shown: None,
        }
    }

    fn is_over(&self, (x, y): (f32, f32)) -> bool {
        self.panels.iter().any(|p| x >= p.x && x < p.right() && y >= p.y && y < p.bottom())
    }

    /// The system's pointer is on the bar.
    pub fn has_pointer(&self) -> bool {
        self.pressed || self.is_over(self.pointer)
    }

    /// Whether the event was for the bar alone. `start`: becomes true if the match is to go on
    /// with the seats that were chosen.
    pub fn window_event(&mut self, v: &mut Viewer, event: &WindowEvent, start: &mut bool) -> bool {
        let ours = match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (position.x as f32, position.y as f32);
                self.pressed
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = (-1.0, -1.0);
                false
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } => {
                self.pressed = self.is_over(self.pointer);
                self.pressed
            }
            WindowEvent::MouseInput { .. } => std::mem::take(&mut self.pressed),
            WindowEvent::MouseWheel { .. } => return self.is_over(self.pointer),
            WindowEvent::Touch(t) => {
                let at = (t.location.x as f32, t.location.y as f32);
                if t.phase == TouchPhase::Started && self.is_over(at) {
                    self.fingers.push(t.id);
                }
                let ours = self.fingers.contains(&t.id);
                if matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    self.fingers.retain(|f| *f != t.id);
                }
                if !ours {
                    return false;
                }
                true
            }
            // (it only has keys of its own: arrows and the like belong to the land)
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else { return false };
                let Some(control) = v.key(key) else { return false };
                if event.state == ElementState::Pressed && !event.repeat {
                    self.used = self.clock;
                    *start |= v.press(control);
                }
                return true;
            }
            _ => false,
        };
        self.input.devices.window_event(event);
        ours
    }

    /// Before the frame of the match. Whether it is to go on with the chosen seats.
    pub fn frame(&mut self, v: &mut Viewer, dt: f32, size: (u32, u32)) -> bool {
        self.clock += f64::from(dt);
        if screen(size) != self.ui.screen() {
            self.ui.set_screen(screen(size));
        }
        let unit = self.ui.screen().unit();
        if let Some(which) = self.look.next(unit, None) {
            self.look = Look::of(which, unit);
            self.ui.wear(self.look.skin.clone());
        }
        let mut start = false;
        for e in self.ui.run(&mut self.input, self.clock) {
            match e.what {
                What::Press => {
                    if let Some(c) = v.controls().into_iter().find(|c| id_of(*c) == e.id) {
                        start |= v.press(c);
                    }
                }
                What::Slide(to) if e.id == TIME => self.goal = Some((to, self.clock)),
                _ => {}
            }
        }
        // (going there takes a moment: the match is computed from its last known state)
        if let Some((to, _)) = self.goal.filter(|(_, at)| self.clock - at > REST && !self.pressed) {
            self.goal = None;
            v.go_to(to as u64);
        }
        self.show(v);
        self.ui.take_sounds();
        self.panels = self.ui.panels();
        start
    }

    fn show(&mut self, v: &Viewer) {
        let (at, length) = v.time();
        let at = self.goal.map_or(at, |(to, _)| to as u64);
        if self.has_pointer() || v.paused || v.ended || v.seats.is_some() || self.ui.screen().touch {
            self.used = self.clock;
        }
        let open = self.clock - self.used < LINGER;
        let controls = v.controls().into_iter().filter(|_| open).map(|c| (c, v.label(c))).collect();
        let now = Some((controls, v.status(), at, length));
        if now == self.shown {
            return;
        }
        self.shown = now;
        let Some((controls, status, at, length)) = &self.shown else { return };
        let item = |(c, name): &(Control, String)| Item::new(id_of(*c), name);
        let (seats, buttons): (Vec<_>, Vec<_>) = controls.iter().partition(|(c, _)| matches!(c, Control::Seat(_)));
        let mut page = Page::new(PAGE, "land", &tr!("resume-title"));
        let value = match v.is_live() {
            true => Value::Head,
            false => Value::Slider { v: *at as f32, from: 0.0, to: (*length).max(1) as f32, step: 1.0, unit: "".into() },
        };
        let time = Entry { id: TIME, name: status.as_str().into(), help: "".into(), value, changed: false, off: v.seats.is_some() };
        page = page.with("time", Body::Options([time].into()));
        if !seats.is_empty() {
            page = page.with("seats", Body::Items(Items::new("seats", seats.into_iter().map(item).collect())));
        }
        if !buttons.is_empty() {
            page = page.with("play", Body::Items(Items::new("play", buttons.into_iter().map(item).collect())));
        }
        if self.ui.page().is_none() { self.ui.open(page) } else { self.ui.set(PAGE, page) }
    }

    pub fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32)) {
        let mut list = self.ui.paint(self.clock).list.clone();
        self.look.skin.alive(&mut list, self.clock, self.ui.calm);
        self.paint.take_from(&gpu.device, &gpu.queue, &mut self.ui);
        self.paint.prepare(&gpu.device, &gpu.queue, size, &list, self.ui.fonts());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("playback"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            self.paint.draw(&mut pass);
        }
        gpu.queue.submit([enc.finish()]);
    }
}
