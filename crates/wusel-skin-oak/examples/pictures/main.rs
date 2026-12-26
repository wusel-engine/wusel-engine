// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures of all pages in this skin: `cargo run --release --example pictures
//! -- <folder> [filter …]`. Only pictures whose name contains all filters are
//! written; without a filter that is every page, size and language, with a
//! controller and a mouse. `toolkit-…` are the toolkit's example pages,
//! `menu-…` those of the menu with its made-up world, `empty-…` with nearly
//! nothing in it, `first-…` the first day, `room-…` a match with
//! guests, `party-…` so many people here and so many machines elsewhere.
//! `LIVE=<file.png>` is shown behind the boards as if it were a match, instead of our own land;
//! `HOUR=21` is the time of day; `PIECES=<folder>` takes newer pictures of the
//! pieces from there and `THEME=<file>` another theme, without building
//! anything; `TWELVE=1` puts twelve people on the toolkit's pages.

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

use desk::{Blind, Desk, oak, screens};
use std::{error::Error, fs, path::PathBuf, rc::Rc, time::Instant};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::device::PadButton;
use wusel_menu::{KINDS, sample};
use wusel_skin_oak::pieces;
use wusel_ui::{
    draw::List,
    geom::Rect,
    node::{Node, id},
    render::Renderer,
    screen::{Measures, Screen},
    skin::Skin,
    tree::{Lay, Tree},
    ui::Ui,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const LANGUAGES: [&str; 7] = ["en", "de", "fr", "es", "ru", "zh-Hans", "pl"];
const TOOLKIT: [&str; 7] = ["start", "campaigns", "people", "options", "maps", "keyboard", "dialog"];
/// People here, and other machines.
const PARTIES: [(&str, usize, u32); 5] = [("2-0", 2, 0), ("4-3", 4, 3), ("12-3", 12, 3), ("12-30", 12, 30), ("5-1", 5, 1)];
/// Of the menu: sheets that lie over a page.
const SHEETS: [&str; 5] = ["seat", "tribe", "rename", "behind", "leave"];

struct Studio {
    gpu: Gpu,
    r: Renderer,
    out: PathBuf,
    /// The pictures of the skin are there.
    /// Files to be taken in place of them.
    newer: Vec<PathBuf>,
}

impl Studio {
    /// The skin without its pictures: they are all there.
    fn skin(&self) -> Rc<dyn Skin> {
        Rc::new(Blind(oak()))
    }

    /// A page of the menu, once everything on it is there.
    fn shoot(&mut self, d: &mut real::Desk, name: &str, screen: Screen) -> Result<(), Box<dyn Error>> {
        d.ui.hour = hour().unwrap_or(d.ui.hour);
        d.wait(1.0);
        for pic in std::mem::take(&mut d.wanted) {
            if let Some(i) = real::picture(d, pic) {
                self.r.set(&self.gpu.device, &self.gpu.queue, pic, i.w, i.h, &i.rgba);
            }
        }
        let node = d.skin.arrange(&d.menu.shown(), &d.ui.room());
        self.take(&mut d.ui, d.now, name, screen, node)
    }

    fn take(&mut self, ui: &mut Ui, now: f64, name: &str, screen: Screen, node: Option<Node>) -> Result<(), Box<dyn Error>> {
        for (pic, i) in ui.take_pictures() {
            self.r.set(&self.gpu.device, &self.gpu.queue, pic, i.w, i.h, &i.rgba);
        }
        for f in std::mem::take(&mut self.newer) {
            let file = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Some((pic, i)) = pieces::read(&file, &fs::read(&f)?) {
                self.r.set(&self.gpu.device, &self.gpu.queue, id(&pic), i.w, i.h, &i.rgba);
            }
        }
        let mut list = List::default();
        if ui.live() {
            list.picture(id("live"), Rect::new(0.0, 0.0, screen.w, screen.h), 0.0, [255; 4]);
        }
        ui.join(0);
        let start = Instant::now();
        let mut page = ui.paint(now).list.clone();
        let look = oak();
        look.behind(if std::env::var_os("LIVE").is_some() { 1.0 } else { 0.0 });
        look.alive(&mut page, now, false);
        list.append(&page);
        let painted = start.elapsed();
        let size = (screen.w as u32, screen.h as u32);
        self.r.prepare(&self.gpu.device, &self.gpu.queue, size, &list, ui.fonts());
        render_to_png(&self.gpu, FORMAT, size, &self.out.join(format!("{name}.png")), |view, _, _| draw(&self.gpu, &self.r, view))?;
        let (quads, batches) = self.r.count();
        println!("{name}: {quads} quads, {batches} batches, painted in {painted:.0?}");
        if ui.rect(id("all of it")).is_some() {
            println!("    {name}: higher than the screen");
        }
        if let (Some(node), true) = (node, std::env::var_os("WHY").is_some()) {
            why(node, screen, ui);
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
    let newer = std::env::var("PIECES").ok().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.path());
    let newer = newer.filter(|f| f.extension().is_some_and(|e| e == "webp")).collect();
    let mut s = Studio { gpu, r, out, newer };
    for (name, n) in desk::pictures_of_campaigns() {
        let i = desk::campaign_picture(n);
        s.r.set(&s.gpu.device, &s.gpu.queue, id(name), i.w, i.h, &i.rgba);
    }
    // here everything is there from the beginning
    for (name, i) in oak().pictures() {
        s.r.set(&s.gpu.device, &s.gpu.queue, id(&name), i.w, i.h, &i.rgba);
    }
    for (name, file) in oak().files() {
        let (w, h, rgba) = wusel_ui::files::decode(&file)?;
        s.r.set(&s.gpu.device, &s.gpu.queue, id(&name), w, h, &rgba);
    }
    let live = live()?;
    s.r.set(&s.gpu.device, &s.gpu.queue, id("live"), live.0, live.1, &live.2);
    let wanted = |name: &str| filter.iter().all(|f| f.split('+').any(|f| name.contains(f)));
    for (size, screen) in screens() {
        for language in LANGUAGES {
            for input in ["pad", "mouse"] {
                let pad = input == "pad";
                for page in TOOLKIT {
                    let name = format!("toolkit-{page}-{size}-{language}-{input}");
                    if wanted(&name) {
                        let mut d = Desk::new(s.skin(), language, screen);
                        scene(&mut d, page, pad);
                        s.take(&mut d.ui, d.now, &name, screen, None)?;
                    }
                }
                for (many, here, houses) in PARTIES {
                    for page in ["start", "people"] {
                        let name = format!("party-{page}-{many}-{size}-{language}-{input}");
                        if wanted(&name) {
                            let skin = s.skin();
                            let mut d = real::Desk::new(Some(skin), language, screen, sample::party(here, houses, |n| sample::PEOPLE[n % 16].into()));
                            crowd(&mut d, here, page);
                            s.shoot(&mut d, &name, screen)?;
                        }
                    }
                }
                let kinds = KINDS.iter().flat_map(|k| [("menu", *k), ("empty", *k)]).chain(["free", "people"].map(|k| ("room", k))).chain(["files", "welcome"].map(|k| ("first", k)));
                for (world, page) in kinds.chain(SHEETS.map(|k| ("sheet", k))) {
                    let name = format!("{world}-{page}-{size}-{language}-{input}");
                    // that one opens only from within another page
                    if page == "mind" || !wanted(&name) {
                        continue;
                    }
                    let content = match world {
                        "menu" => sample::full(),
                        "empty" => sample::empty(),
                        "first" => sample::first("found"),
                        _ => sample::room_world(),
                    };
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
                    s.shoot(&mut d, &name, screen)?;
                }
            }
        }
    }
    Ok(())
}

/// What makes a page so high: from the page down, always the highest part.
fn why(node: Node, screen: Screen, ui: &mut Ui) {
    let skin = oak();
    let mut fonts = ui.fonts().clone();
    let m = Measures::new(&screen, skin.theme(), &mut fonts);
    let mut t = Tree::new(node);
    let mut lay = Lay { t: &mut t, fonts: &mut fonts, th: skin.theme(), m: &m };
    lay.wanted((m.area.w, m.area.h));
    let (mut i, w) = (0, m.area.w);
    println!("    room for {}", m.area.h);
    loop {
        let h = lay.height(i, w);
        let (kids, n) = (lay.t.items[i].kids.clone(), &lay.t.items[i].node);
        println!("    {h} {:?} {:?} pad {:?} gap {:?}", n.h, std::mem::discriminant(&n.kind), n.pad, n.gap);
        let all: Vec<f32> = kids.iter().map(|k| lay.height(*k, w)).collect();
        println!("        {all:?}");
        let Some(next) = (0..kids.len()).max_by(|a, b| all[*a].total_cmp(&all[*b])) else { break };
        i = kids[next];
    }
}

/// The time of day that was asked for.
fn hour() -> Option<f32> {
    std::env::var("HOUR").ok()?.parse().ok()
}

/// So many people, each with a controller and at something else.
fn crowd(d: &mut real::Desk, here: usize, page: &str) {
    (d.input.seats.single, d.input.seats.open) = (false, true);
    (0..here as u64).for_each(|n| d.plug_pad(n));
    d.frame();
    (0..here as u64).for_each(|n| _ = d.push(n, PadButton::South));
    d.show(page);
    for n in 0..here as u64 {
        (0..n % 5).for_each(|_| _ = d.push(n, PadButton::Down));
        (0..n % 3).for_each(|_| _ = d.push(n, PadButton::Right));
    }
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
