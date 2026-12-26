// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures of all pages in the look of the original games, from the files of the player's own
//! copies (`WUSEL_DATA`, `WUSEL_DATA_S1` …): `cargo run --release --example pictures -- <folder>
//! [filter …]`. Only pictures whose name contains all filters are written (`a+b`: one of them).
//! `s4-menu-…` are the pages with a made-up world, `s4-empty-…` with nearly nothing in it,
//! `s4-guests-…` with the other games in it, `s4-room-…` a match with other people, `s4-first-…` the first day, `s4-sheet-…` what lies over a page.
//! `THEME=<file>` takes another theme without building anything, `CUTS=1` writes the pieces cut out
//! of the game's files, too.

#[allow(dead_code)]
mod desk;

use desk::{Desk, LANGUAGES, screens};
use std::{error::Error, fs, path::PathBuf};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::device::PadButton;
use wusel_match::GameId;
use wusel_menu::{KINDS, sample, world::tag};
use wusel_skin_original::GAMES;
use wusel_ui::{draw::List, node::id, render::Renderer, screen::Screen, skin::Skin};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Sheets that lie over a page.
const SHEETS: [&str; 6] = ["seat", "tribe", "rename", "behind", "support", "leave"];

struct Studio {
    gpu: Gpu,
    r: Renderer,
    out: PathBuf,
}

impl Studio {
    /// A page of the menu, once everything on it is there.
    fn shoot(&mut self, d: &mut Desk, name: &str, screen: Screen) -> Result<(), Box<dyn Error>> {
        d.wait(1.0);
        for pic in std::mem::take(&mut d.wanted) {
            if let Some(i) = desk::picture(d, pic) {
                self.r.set(&self.gpu.device, &self.gpu.queue, pic, i.w, i.h, &i.rgba);
            }
        }
        for (pic, i) in d.ui.take_pictures() {
            self.r.set(&self.gpu.device, &self.gpu.queue, pic, i.w, i.h, &i.rgba);
        }
        let mut list = List::default();
        let mut page = d.ui.paint(d.now).list.clone();
        d.skin.alive(&mut page, d.now, false);
        list.append(&page);
        let size = (screen.w as u32, screen.h as u32);
        self.r.prepare(&self.gpu.device, &self.gpu.queue, size, &list, d.ui.fonts());
        render_to_png(&self.gpu, FORMAT, size, &self.out.join(format!("{name}.png")), |view, _, _| draw(&self.gpu, &self.r, view))?;
        println!("{name}");
        if d.ui.rect(id("all of it")).is_some() {
            println!("    higher than the screen");
        }
        d.ui.problems().iter().for_each(|p| println!("    {p}"));
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    let filter: Vec<String> = args.collect();
    fs::create_dir_all(&out)?;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let r = Renderer::new(&gpu.device, FORMAT);
    let mut s = Studio { gpu, r, out };
    let wanted = |name: &str| filter.iter().all(|f| f.split('+').any(|f| name.contains(f)));
    for game in GAMES {
        let Some(folder) = desk::folder(game) else {
            println!("no files of {game:?}");
            continue;
        };
        // (a renderer keeps the letters it has drawn, and each game has others under the same number)
        s.r = Renderer::new(&s.gpu.device, FORMAT);
        let start = std::time::Instant::now();
        for (name, i) in desk::look(game, &folder, "en").pictures() {
            s.r.set(&s.gpu.device, &s.gpu.queue, id(&name), i.w, i.h, &i.rgba);
            if std::env::var_os("CUTS").is_some() {
                let file = fs::File::create(s.out.join(format!("cut-{name}.png")))?;
                let mut e = png::Encoder::new(file, i.w, i.h);
                e.set_color(png::ColorType::Rgba);
                e.write_header()?.write_image_data(&i.rgba)?;
            }
        }
        println!("{game:?}: its pictures were ready in {:.0?}", start.elapsed());
        let mut loaded = "en";
        for language in LANGUAGES {
            for (size, screen) in screens() {
                for input in ["mouse", "pad"] {
                    let kinds = KINDS.iter().flat_map(|k| [("menu", *k), ("empty", *k)]);
                    let kinds = kinds.chain(["games", "start", "campaigns", "maps", "free"].map(|k| ("guests", k)));
                    let kinds = kinds.chain(["free", "people"].map(|k| ("room", k))).chain(["files", "welcome", "games"].map(|k| ("first", k)));
                    let kinds = kinds.chain(["options", "advanced", "preset", "presets"].map(|k| ("many", k)));
                    let kinds = kinds.chain(["start", "maps", "random", "single"].map(|k| ("untidy", k))).chain(["single", "random", "dials"].map(|k| ("menu", k)));
                    for (world, page) in kinds.chain(SHEETS.map(|k| ("sheet", k))) {
                        let name = format!("{}-{world}-{page}-{size}-{language}-{input}", tag(game));
                        // that one opens only from within another page
                        if page == "mind" || !wanted(&name) {
                            continue;
                        }
                        // (some have words on them)
                        if loaded != language {
                            loaded = language;
                            for (name, i) in desk::look(game, &folder, language).pictures() {
                                s.r.set(&s.gpu.device, &s.gpu.queue, id(&name), i.w, i.h, &i.rgba);
                            }
                        }
                        let mut d = Desk::new(game, &folder, language, screen, world_of(world, game));
                        d.plug_pad(1);
                        if world == "sheet" {
                            sheet(&mut d, page);
                        } else {
                            d.show(page);
                        }
                        if input == "pad" {
                            d.push(1, PadButton::Down);
                        }
                        s.shoot(&mut d, &name, screen)?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn world_of(name: &str, game: GameId) -> wusel_menu::world::World {
    let world = match name {
        "empty" => sample::empty(),
        "first" => sample::first("found"),
        "room" => sample::room_world(),
        "many" => sample::many(),
        "untidy" => sample::untidy(game),
        "guests" => desk::with_guests(game),
        _ => sample::original(game),
    };
    wusel_menu::world::World { only: Some(game), ..world }
}

/// Something that lies over a page.
fn sheet(d: &mut Desk, which: &str) {
    let (page, what) = match which {
        "seat" => ("free", "who:4"),
        "tribe" => ("free", "tribe:1"),
        "rename" => ("saves", "rename"),
        "behind" => ("free", "behind:rules"),
        "support" => ("start", "behind:support"),
        _ => ("options", "reset"),
    };
    d.show(page);
    d.ui.focus(0, what, 0);
    d.wait(0.4);
    if let Some(at) = d.at(what) {
        d.click_at(at);
    }
    d.wait(0.6);
}

fn draw(gpu: &Gpu, r: &Renderer, view: &wgpu::TextureView) {
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("pages"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    });
    r.draw(&mut pass);
    drop(pass);
    gpu.queue.submit([enc.finish()]);
}
