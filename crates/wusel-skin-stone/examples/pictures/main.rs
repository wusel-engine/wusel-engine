// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures of all pages in this skin: `cargo run --release --example pictures
//! -- <folder> [filter …]`. Only pictures whose name contains all filters are
//! written; without a filter that is every page, size and language, with a
//! controller and a mouse. `toolkit-…` are the toolkit's example pages,
//! `menu-…` those of the menu with its made-up world, `room-…` a match with
//! guests, `land-choosing-…` the choice of starts over a land, `first-…` the
//! page of the files as somebody new sees it. `LIVE=<file.png>` is shown behind the pages instead of
//! the painted land, `FOLK=viking` is who played last, `TWELVE=1` puts twelve people on
//! the toolkit's pages, `PARTY=5,3` so many people and other machines on those
//! of the menu, `HOUR=21` is how late it is.

#[path = "../../../wusel-ui/examples/pages/app.rs"]
#[allow(dead_code)]
mod app;
#[allow(dead_code)]
mod desk;
#[allow(dead_code)]
mod real;
#[path = "../../../wusel-ui/examples/pages/words.rs"]
#[allow(dead_code)]
mod words;

use desk::{Desk, screens};
use std::{error::Error, fs, path::PathBuf, rc::Rc, time::Instant};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::device::PadButton;
use wusel_menu::{KINDS, sample, usual::Usual};
use wusel_skin_stone::Stone;
use wusel_ui::{
    draw::List,
    geom::Rect,
    node::id,
    render::Renderer,
    screen::Screen,
    skin::Skin,
    ui::Ui,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const LANGUAGES: [&str; 7] = ["en", "de", "ru", "zh-Hans", "fr", "es", "pl"];
const TOOLKIT: [&str; 7] = ["start", "campaigns", "people", "options", "maps", "keyboard", "dialog"];
/// Of the menu: sheets that lie over a page.
const SHEETS: [&str; 5] = ["seat", "tribe", "rename", "behind", "leave"];

struct Studio {
    gpu: Gpu,
    r: Renderer,
    out: PathBuf,
    worn: Rc<dyn Skin>,
}

fn new_skin() -> Rc<dyn Skin> {
    Rc::new(Stone::new(&std::env::var("FOLK").unwrap_or_default()))
}

impl Studio {
    fn skin(&mut self) -> Rc<dyn Skin> {
        self.worn = new_skin();
        self.worn.clone()
    }

    fn take(&mut self, ui: &mut Ui, now: f64, name: &str, screen: Screen) -> Result<(), Box<dyn Error>> {
        ui.hour = std::env::var("HOUR").ok().and_then(|h| h.parse().ok()).unwrap_or(12.0);
        // the large ones are read in another thread
        let start = Instant::now();
        ui.paint(now);
        while ui.large().1 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            ui.paint(now);
        }
        let read = start.elapsed();
        self.r.take_from(&self.gpu.device, &self.gpu.queue, ui);
        let now = now + 3.0;
        let mut list = List::default();
        if ui.live() && std::env::var("LIVE").is_ok() || name.starts_with("land") {
            list.picture(id("live"), Rect::new(0.0, 0.0, screen.w, screen.h), 0.0, [255; 4]);
        }
        ui.join(0);
        let start = Instant::now();
        ui.paint(now - 1.0);
        list.append(ui.paint(now).list);
        list.hour = ui.hour;
        // as in the engine: the paint is there at once, whoever walks is on the way
        self.worn.behind(if std::env::var("LIVE").is_ok() { 1.0 } else { 0.0 });
        self.worn.alive(&mut list.clone(), now - 0.5, false);
        self.worn.alive(&mut list, now, false);
        let painted = start.elapsed();
        let size = (screen.w as u32, screen.h as u32);
        self.r.prepare(&self.gpu.device, &self.gpu.queue, size, &list, ui.fonts());
        render_to_png(&self.gpu, FORMAT, size, &self.out.join(format!("{name}.png")), |view, _, _| draw(&self.gpu, &self.r, view))?;
        let (quads, batches) = self.r.count();
        println!("{name}: {quads} quads, {batches} batches, painted in {painted:.0?}, large pictures read in {read:.0?}");
        if ui.rect(id("all of it")).is_some() {
            println!("    {name}: higher than the screen");
        }
        ui.problems().iter().for_each(|p| println!("    {p}"));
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
    let mut s = Studio { gpu, r, out, worn: new_skin() };
    for (name, n) in desk::pictures_of_campaigns() {
        let i = desk::campaign_picture(n);
        s.r.set(&s.gpu.device, &s.gpu.queue, id(name), i.w, i.h, &i.rgba);
    }
    let live = live()?;
    s.r.set(&s.gpu.device, &s.gpu.queue, id("live"), live.0, live.1, &live.2);
    let wanted = |name: &str| filter.iter().all(|f| name.contains(f.as_str()));
    for (size, screen) in screens() {
        for language in LANGUAGES {
            for input in ["pad", "mouse"] {
                let pad = input == "pad";
                for page in TOOLKIT {
                    let name = format!("toolkit-{page}-{size}-{language}-{input}");
                    if wanted(&name) {
                        let mut d = Desk::new(s.skin(), language, screen);
                        scene(&mut d, page, pad);
                        s.take(&mut d.ui, d.now, &name, screen)?;
                    }
                }
                let name = format!("land-choosing-{size}-{language}-{input}");
                if wanted(&name) {
                    let mut ui = Ui::new(Rc::new(Usual(s.skin(), None)), desk::FONTS.with(|f| f.clone()), screen);
                    ui.language = language.into();
                    ui.open(sample::choosing().page(&real::say(language)));
                    (1..20).for_each(|n| drop(ui.tick(n as f64 * 0.1)));
                    s.take(&mut ui, 2.0, &name, screen)?;
                }
                for state in sample::FIRST {
                    let name = format!("first-{state}-{size}-{language}-{input}");
                    if wanted(&name) {
                        let mut d = real::Desk::new(Some(s.skin()), language, screen, sample::first(state));
                        d.plug_pad(1);
                        d.show("files");
                        if pad {
                            d.push(1, PadButton::Down);
                        }
                        d.wait(1.0);
                        s.take(&mut d.ui, d.now, &name, screen)?;
                    }
                }
                let kinds = KINDS.iter().map(|k| ("menu", *k)).chain(["free", "people", "starts", "repeat"].map(|k| ("room", k))).chain(["free", "starts", "repeat", "result"].map(|k| ("crowd", k))).chain(KINDS.iter().map(|k| ("empty", *k)));
                for (world, page) in kinds.chain(SHEETS.map(|k| ("sheet", k))) {
                    let name = format!("{world}-{page}-{size}-{language}-{input}");
                    // that one opens only from within another page
                    if page == "mind" || !wanted(&name) {
                        continue;
                    }
                    let mut content = match world {
                        "menu" => sample::full(),
                        "empty" => sample::empty(),
                        "crowd" => sample::crowd_world(),
                        _ => sample::room_world(),
                    };
                    if let Some((here, houses)) = std::env::var("PARTY").ok().and_then(|p| p.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))) {
                        let party = sample::party(here, houses, |n| sample::PEOPLE[n % sample::PEOPLE.len()].into());
                        (content.people, content.setup, content.lobby, content.machine, content.can.people) = (party.people, party.setup, party.lobby, party.machine, 12);
                    }
                    let skin = s.skin();
                    let mut d = real::Desk::new(Some(skin), language, screen, content);
                    d.plug_pad(1);
                    if world == "sheet" {
                        sheet(&mut d, page);
                    } else {
                        d.show(page);
                    }
                    if pad {
                        d.push(1, PadButton::Down);
                    }
                    d.wait(1.0);
                    for pic in std::mem::take(&mut d.wanted) {
                        if let Some(i) = real::picture(&d, pic) {
                            s.r.set(&s.gpu.device, &s.gpu.queue, pic, i.w, i.h, &i.rgba);
                        }
                    }
                    s.take(&mut d.ui, d.now, &name, screen)?;
                }
            }
        }
    }
    Ok(())
}

/// Something that lies over a page.
fn sheet(d: &mut real::Desk, which: &str) {
    let (page, what) = match which {
        "seat" => ("free", "who:4"),
        "tribe" => ("free", "tribe:1"),
        "rename" => ("saves", "rename"),
        "behind" => ("free", "behind:rules"),
        _ => ("saves", "delete"),
    };
    d.show(page);
    d.ui.focus(0, what, 0);
    d.wait(0.4);
    if let Some(at) = d.at(what) {
        d.click_at(at);
    }
    d.wait(0.6);
}

type Pixels = (u32, u32, Vec<u8>);

fn live() -> Result<Pixels, Box<dyn Error>> {
    let Ok(file) = std::env::var("LIVE") else { return Ok((1, 1, vec![92, 124, 84, 255])) };
    let mut reader = png::Decoder::new(std::io::BufReader::new(fs::File::open(file)?)).read_info()?;
    let mut data = vec![0; reader.output_buffer_size()];
    let i = reader.next_frame(&mut data)?;
    let rgba = match i.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => return Err("the picture must have colours".into()),
    };
    Ok((i.width, i.height, rgba))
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

/// Bring the desk to what the picture shows.
fn scene(d: &mut Desk, page: &str, pad: bool) {
    // `TWELVE=1`: everybody on every page
    if page == "people" || std::env::var_os("TWELVE").is_some() {
        d.input.seats.single = false;
        d.input.seats.open = true;
        for n in 0..12 {
            d.plug_pad(n, 0x045e, 0x0b13);
        }
        d.frame();
        for n in 0..12 {
            d.push(n, PadButton::South);
        }
        d.show(page);
        // everybody somewhere else
        for n in 0..12u64 {
            for _ in 0..n % 5 {
                d.push(n, PadButton::Down);
            }
            if n % 3 == 0 {
                d.push(n, PadButton::Right);
            }
        }
        d.wait(1.0);
        return;
    }
    d.plug_pad(1, 0x045e, 0x0b13);
    d.frame();
    d.show(match page {
        "keyboard" | "dialog" => "options",
        p => p,
    });
    if pad {
        d.push(1, PadButton::Down);
        d.push(1, PadButton::Down);
    } else {
        let (x, y) = d.at(if page == "campaigns" { "s4-viking" } else { "opt-music-volume" });
        d.cursor(x - 30.0, y);
        d.cursor(x, y);
        d.cursor(x + 1.0, y);
    }
    match page {
        "keyboard" => {
            let (x, y) = d.at("search");
            if pad {
                d.push(1, PadButton::LeftStick);
                d.push(1, PadButton::South);
                d.push(1, PadButton::Right);
                d.push(1, PadButton::South);
                d.push(1, PadButton::Down);
            } else {
                d.click(x, y);
            }
        }
        "maps" => {
            d.push(1, PadButton::RightTrigger);
            d.push(1, PadButton::South);
        }
        "dialog" => _ = d.push(1, PadButton::North),
        _ => {}
    }
    d.wait(1.0);
}
