// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody who clicks, scrolls and types without any sense in a running match, on the pages or in
//! the map editor, to find what a window cannot bear. The same seed does the same things.

use super::Home;
use crate::gpu::Gpu;
use crate::keys::{Keys, Rules};
use crate::scene::hand::Mods;
use crate::split::{self, Screen};
use crate::table::Play;
use crate::{debug_ui_event, shot, upscale};
use anyhow::Result;
use std::path::{Path, PathBuf};
use wusel_input::device::{EventKind, KEYBOARD, MOUSE, MouseButton, PAD_AXES, PAD_BUTTONS, PadButton, TOUCH, TouchPhase};
use wusel_input::devices::{Devices, Found, Handle, Raw, Source, Unit};
use wusel_input::key::{KEYS, Key};

const FRAME: f32 = 1.0 / 60.0;

struct Dice(u64);

fn mods(dice: &mut Dice) -> Mods {
    Mods::new(dice.of(3) == 0, dice.of(3) == 0, dice.of(4) == 0)
}

impl Dice {
    fn of(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }

    fn part(&mut self) -> f32 {
        self.of(10_000) as f32 / 10_000.0
    }

    /// Often close to the last place, where a window may have opened.
    fn place(&mut self, last: (f32, f32), size: (f32, f32)) -> (f32, f32) {
        let far = [0.0, 40.0, 200.0, 200.0][self.of(4)];
        let near = |dice: &mut Self, at: f32, whole: f32| (at + (dice.part() * 2.0 - 1.0) * far).clamp(0.0, whole - 1.0);
        match far {
            0.0 => (self.part() * (size.0 - 1.0), self.part() * (size.1 - 1.0)),
            _ => (near(self, last.0, size.0), near(self, last.1, size.1)),
        }
    }
}

/// What can be clicked on.
trait Toy {
    /// `None`: there is nothing to do any more.
    fn devices(&mut self) -> Option<&mut Devices>;
    fn seats(&self) -> usize;
    fn frame(&mut self, dice: &mut Dice) -> Result<()>;
    /// Nothing can be clicked on yet.
    fn waits(&self) -> bool {
        false
    }
    fn picture(&mut self, to: &Path) -> Result<()>;
}

struct AtTable<'a> {
    play: &'a mut Play,
    gpu: &'a Gpu,
    format: wgpu::TextureFormat,
    size: (u32, u32),
}

impl Toy for AtTable<'_> {
    fn devices(&mut self) -> Option<&mut Devices> {
        self.play.devices()
    }
    fn seats(&self) -> usize {
        self.play.seats.len()
    }
    fn frame(&mut self, dice: &mut Dice) -> Result<()> {
        self.play.frame(FRAME, self.size);
        if self.play.paused() {
            self.play.pause(dice.of(20) > 0);
        }
        Ok(())
    }
    fn picture(&mut self, to: &Path) -> Result<()> {
        shot::render_to_png(self.gpu, self.format, self.size, to, |view, w, x| self.play.render(self.gpu, view, (w, x)))
    }
}

/// The pages and the map editor.
struct AtHome<'a> {
    home: &'a mut Home,
    gpu: &'a Gpu,
    format: wgpu::TextureFormat,
    size: (u32, u32),
}

impl Toy for AtHome<'_> {
    fn devices(&mut self) -> Option<&mut Devices> {
        if self.home.desk().is_some() {
            return self.home.desk().map(|d| &mut d.input.devices);
        }
        Some(&mut self.home.input.devices)
    }
    fn seats(&self) -> usize {
        1
    }
    fn frame(&mut self, _: &mut Dice) -> Result<()> {
        // (a match that would begin does not)
        self.home.frame(FRAME, self.size);
        let clock = self.home.clock;
        self.home.ui.paint(clock);
        Ok(())
    }
    fn waits(&self) -> bool {
        self.home.menu.page() == "loading"
    }
    fn picture(&mut self, to: &Path) -> Result<()> {
        println!("on page {}", self.home.menu.page());
        self.home.take_fresh(self.gpu, std::time::Duration::from_secs(5));
        shot::render_to_png(self.gpu, self.format, self.size, to, |view, w, x| self.home.render(self.gpu, view, (w, x)))
    }
}

/// `shot.png` becomes `shot-2.png`.
fn numbered(file: &str, n: usize) -> PathBuf {
    let path = Path::new(file);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem}-{n}.png"))
}

fn pad(n: usize) -> Handle {
    Handle(Source::Fed, n as u64)
}

/// The windows of Settlers I to III and Widelands.
pub fn table(play: &mut Play, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32), seed: u64, steps: usize, file: &str) -> Result<()> {
    run(&mut AtTable { play, gpu, format, size }, size, seed, steps, file)
}

/// The pages, or the map editor if a map is open.
pub fn home(home: &mut Home, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32), seed: u64, steps: usize, file: &str) -> Result<()> {
    run(&mut AtHome { home, gpu, format, size }, size, seed, steps, file)
}

/// With several seats everybody has a controller, and the mouse goes where it wants.
fn run(t: &mut dyn Toy, size: (u32, u32), seed: u64, steps: usize, file: &str) -> Result<()> {
    let mut dice = Dice(seed);
    let whole = (size.0 as f32, size.1 as f32);
    let seats = t.seats();
    let press = |d: &mut Devices, n: usize, button: PadButton| {
        for down in [true, false] {
            d.feed(pad(n), Raw::Event(EventKind::Pad { button, down }));
        }
    };
    if seats > 1 {
        for n in 0..seats {
            let unit = Unit::Port(format!("usb-{n}"));
            let found = Found { name: format!("pad {n}"), vendor: 0x45e, product: 0xb12, unit, order: n as u32, ..Found::default() };
            if let Some(d) = t.devices() {
                d.feed(pad(n), Raw::Plugged(found));
                press(d, n, PadButton::Menu);
            }
            t.frame(&mut dice)?;
        }
    }
    let mut at = (whole.0 / 2.0, whole.1 / 2.0);
    let pictures = 4;
    let mut patience = 500;
    for step in 1..=steps {
        // a large map takes some seconds (a match that would begin does not, so not for ever)
        while patience > 0 && t.waits() {
            patience -= 1;
            t.frame(&mut dice)?;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let who = dice.of(seats);
        // out of the dark, back to where something can be done
        if step % 40 == 0 && let Some(d) = t.devices() {
            for down in [true, false] {
                d.window(KEYBOARD, EventKind::Key { key: Key::Home, ch: None, down, repeat: false });
            }
            if seats > 1 {
                press(d, who, PadButton::Down);
            }
        }
        let what = dice.of(if seats > 1 { 40 } else { 20 });
        let to = dice.place(at, whole);
        let Some(d) = t.devices() else { break };
        match what {
            0..12 => {
                let button = [MouseButton::Left, MouseButton::Left, MouseButton::Left, MouseButton::Left, MouseButton::Right, MouseButton::Middle][dice.of(6)];
                d.window(MOUSE, EventKind::Cursor { x: to.0, y: to.1, dx: to.0 - at.0, dy: to.1 - at.1 });
                d.window(MOUSE, EventKind::Button { button, down: true });
                at = to;
                if what == 0 {
                    let to = dice.place(at, whole);
                    d.window(MOUSE, EventKind::Cursor { x: to.0, y: to.1, dx: to.0 - at.0, dy: to.1 - at.1 });
                    at = to;
                }
                d.window(MOUSE, EventKind::Button { button, down: false });
            }
            12 => d.window(MOUSE, EventKind::Wheel { dx: 0.0, dy: dice.of(9) as f32 - 4.0 }),
            13 => {
                let finger = dice.of(2) as u64;
                let phase = [TouchPhase::Down, TouchPhase::Move, TouchPhase::Up, TouchPhase::Cancel][dice.of(4)];
                d.window(TOUCH, EventKind::Touch { finger, phase, x: to.0, y: to.1 });
            }
            14 => {
                let text = ["a", "ß", "7", "-", "Ж", "中", " "][dice.of(7)];
                d.window(KEYBOARD, EventKind::Text(text.into()));
            }
            15..20 => {
                let key = if dice.of(8) == 0 { Key::Escape } else { KEYS[dice.of(KEYS.len())].0 };
                for down in [true, false] {
                    d.window(KEYBOARD, EventKind::Key { key, ch: key.us_char(), down, repeat: false });
                }
            }
            20..34 => press(d, who, PAD_BUTTONS[dice.of(PAD_BUTTONS.len())]),
            _ => {
                let axis = PAD_AXES[dice.of(PAD_AXES.len())];
                let value = [0.0, 1.0, -1.0, 0.5][dice.of(4)];
                d.feed(pad(who), Raw::Event(EventKind::Axis { axis, value }));
            }
        }
        for _ in 0..1 + dice.of(4) {
            t.frame(&mut dice)?;
        }
        if step % (steps / pictures).max(1) == 0 {
            t.picture(&numbered(file, step / (steps / pictures).max(1)))?;
        }
    }
    Ok(())
}

/// How large the first view is for the game, which can be drawn larger on the screen.
pub fn view_of(s: &Screen, size: (u32, u32)) -> (u32, u32) {
    let [_, _, w, h] = split::layout(s.views.len() + 1, s.beside.as_ref(), size.0, size.1).views[0];
    upscale::game_size((w, h), crate::panel_size::scale_of((w, h)))
}

/// The first view of Settlers IV, and what is beside it.
pub fn scene(s: &mut Screen, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32), seed: u64, steps: usize, file: &str) -> Result<()> {
    let mut dice = Dice(seed);
    let (w, h) = view_of(s, size);
    let whole = (w as f32, h as f32);
    let mut at = (whole.0 / 2.0, whole.1 / 2.0);
    // (whatever can have a key)
    let keys = Keys::new(Rules::now(crate::options::on("game_speed")), &Default::default());
    let all = keys.all();
    let pictures = 4;
    for step in 1..=steps {
        let to = dice.place(at, whole);
        let what = dice.of(20);
        let sc = &mut s.scene;
        (sc.cursor, at) = (to, to);
        sc.ui.mouse_move(to.0, to.1);
        match what {
            0..14 => {
                if sc.ui.covers(to.0, to.1) {
                    let e = sc.ui.click(to.0, to.1);
                    debug_ui_event(sc, e);
                    let to = if what == 0 { dice.place(at, whole) } else { to };
                    sc.ui.mouse_move(to.0, to.1);
                    let e = sc.ui.mouse_up(to.0, to.1);
                    debug_ui_event(sc, e);
                } else {
                    sc.click(to.0, to.1, (w, h), mods(&mut dice), None);
                }
            }
            14 => {
                let to = dice.place(at, whole);
                sc.select_units_in([at.0, at.1, to.0, to.1], (w, h), dice.of(3) == 0);
            }
            15 | 16 => sc.right_click(to.0, to.1, (w, h), mods(&mut dice)),
            17 => sc.camera.zoom = (sc.camera.zoom * 1.15f32.powi(dice.of(9) as i32 - 4)).clamp(0.05, 8.0),
            18 => {
                let n = 1 + dice.of(9) as u8;
                if dice.of(2) == 0 { sc.assign_group(n) } else { sc.select_group(n) }
            }
            _ => {
                sc.ui.type_text(["a", "ß", "7", "Ж"][dice.of(4)]);
                sc.act(&keys, all[dice.of(all.len())]);
            }
        }
        for _ in 0..1 + dice.of(4) {
            s.advance(FRAME * 1000.0);
            s.frame(FRAME, size);
        }
        s.scene.ui_frame();
        if step % (steps / pictures).max(1) == 0 {
            let to = numbered(file, step / (steps / pictures).max(1));
            shot::render_to_png(gpu, format, size, &to, |view, w, x| s.render(gpu, view, w, x))?;
        }
    }
    Ok(())
}
