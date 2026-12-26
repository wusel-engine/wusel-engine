// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures of all pages in this skin: `cargo run --release --example pictures
//! -- <folder> [filter …]`. Only pictures whose name contains one of the filters are
//! written; without a filter that is every page, size and language, with a
//! controller. `menu-…` is the menu with its made-up world, `room-…` a match
//! with guests, `sheet-…` what lies over a page. `HOUR=21`: in the evening.
//!
//! `-- memory [size] [language]`: how much memory a running menu takes, going
//! through all its pages, twice, with everything given to the card as the
//! program does it.

#[path = "../tests/desk/mod.rs"]
mod desk;

use desk::{Desk, screens};
use std::{collections::HashMap, error::Error, fs, path::PathBuf, time::Instant};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::{device::PadButton, draw::Image};
use wusel_map::{doc::Game, picture::{Layout, render}};
use wusel_mapgen::{Generator, Recipe};
use wusel_menu::{KINDS, sample};
use wusel_ui::{draw::{List, Pic}, geom::Rect, node::id, render::Renderer, screen::Screen};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const LANGUAGES: [&str; 7] = ["en", "de", "es", "fr", "ru", "zh-Hans", "pl"];
/// Sheets that lie over a page.
const SHEETS: [&str; 5] = ["seat", "tribe", "rename", "behind", "leave"];

struct Studio {
    gpu: Gpu,
    r: Renderer,
    out: PathBuf,
    maps: Maps,
}

/// Pictures of maps as the program draws them, of a few made by chance.
#[derive(Default)]
struct Maps(HashMap<u32, Image>);

impl Maps {
    fn of(&mut self, d: &Desk, pic: Pic) -> Option<Image> {
        use wusel_menu::world::Picture::*;
        let p = d.menu.picture(pic)?;
        let map = matches!(p, Mission(..) | Map(_) | Repeated { .. } | Land(_) | Offer(_) | Generated(_) | Save(_) | Replay(_));
        let n = id(&format!("{p:?}")).0 as u32 % 6;
        // (whole ones as in the lists, a slanted land with nothing beside it)
        let layout = if matches!(p, Mission(..) | Save(_) | Replay(_)) { Layout::Square } else { Layout::Slanted };
        let n = n * 2 + (layout == Layout::Slanted) as u32;
        map.then(|| self.0.entry(n).or_insert_with(|| made(n / 2, layout).unwrap_or(Image { w: 0, h: 0, rgba: Vec::new() })).clone()).filter(|i| i.w > 0)
    }
}

fn made(n: u32, layout: Layout) -> Option<Image> {
    let set = |r: &mut Recipe, key: &str, v| r.set(key, wusel_mapgen::settings::Value::Number(v)).ok();
    let mut r = Recipe::new(Game::S4, ["amber falcon", "green valley", "quiet harbour", "seven hills", "old mill", "north wind"][n as usize % 6]);
    set(&mut r, "players", 4)?;
    set(&mut r, "size", 256)?;
    let mut g = Generator::new(&r).ok()?;
    while g.step() {}
    let p = render(&g.finish().ok()?.doc, 512, layout);
    let mut rgba: Vec<u8> = p.rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    if layout == Layout::Slanted {
        for (y, line) in rgba.chunks_exact_mut(p.width * 4).enumerate() {
            let (x, land) = ((p.height - 1 - y) / 2, p.width - p.height / 2);
            line.chunks_exact_mut(4).enumerate().filter(|(n, _)| *n < x || *n >= x + land).for_each(|(_, c)| c[3] = 0);
        }
    }
    Some(Image { w: p.width as u32, h: p.height as u32, rgba })
}

impl Studio {
    fn take(&mut self, d: &mut Desk, name: &str, screen: Screen) -> Result<(), Box<dyn Error>> {
        let begin = Instant::now();
        d.wait(0.3);
        // large pictures are read in another thread
        while d.ui.large().1 && begin.elapsed().as_secs() < 60 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            d.frame();
            self.r.take_from(&self.gpu.device, &self.gpu.queue, &mut d.ui);
        }
        let read = begin.elapsed();
        d.wait(1.0);
        self.r.take_from(&self.gpu.device, &self.gpu.queue, &mut d.ui);
        for pic in std::mem::take(&mut d.wanted) {
            if let Some(i) = self.maps.of(d, pic).or_else(|| desk::picture(d, pic)) {
                self.r.set(&self.gpu.device, &self.gpu.queue, pic, i.w, i.h, &i.rgba);
                d.ui.picture(pic, i.w as f32, i.h as f32);
            }
        }
        d.wait(0.8);
        let mut list = List::default();
        if d.ui.live() {
            list.picture(id("live"), Rect::new(0.0, 0.0, screen.w, screen.h), 0.0, [255; 4]);
        }
        d.ui.join(0);
        let start = Instant::now();
        list.append(d.ui.paint(d.now).list);
        let painted = start.elapsed();
        let size = (screen.w as u32, screen.h as u32);
        self.r.prepare(&self.gpu.device, &self.gpu.queue, size, &list, d.ui.fonts());
        render_to_png(&self.gpu, FORMAT, size, &self.out.join(format!("{name}.png")), |view, _, _| draw(&self.gpu, &self.r, view))?;
        println!("{name}: painted in {painted:.0?}, pictures read in {read:.0?}, {} MB on the card", d.ui.large().0 >> 20);
        d.ui.problems().iter().for_each(|p| println!("    {p}"));
        if std::env::var_os("RECTS").is_some() {
            for n in ["continue", "campaigns", "free", "ranked", "saves", "options", "online", "replays", "honours", "minds", "editor", "sources", "extra", "credits", "quit", "news", "people"] {
                println!("    {n}: {:?}", d.ui.rect(wusel_ui::node::id(n)));
            }
        }
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1).peekable();
    if args.next_if(|a| a == "memory").is_some() {
        return memory(&args.next().unwrap_or("desktop".into()), &args.next().unwrap_or("en".into()));
    }
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    let filter: Vec<String> = args.collect();
    fs::create_dir_all(&out)?;
    let hour = std::env::var("HOUR").ok().and_then(|h| h.parse().ok());
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let r = Renderer::new(&gpu.device, FORMAT);
    let mut s = Studio { gpu, r, out, maps: Maps::default() };
    let live = desk::pictures::land(1280, 720, 1);
    s.r.set(&s.gpu.device, &s.gpu.queue, id("live"), live.w, live.h, &live.rgba);
    for (size, screen) in screens() {
        for language in LANGUAGES {
            let kinds = KINDS.iter().map(|k| ("menu", *k)).chain(["free", "people", "modes"].map(|k| ("room", k)));
            let kinds = kinds.chain(["free", "people", "repeat", "result"].map(|k| ("crowd", k)));
            let crowds = CROWDS.iter().flat_map(|c| [(c.0, "start"), (c.0, "people")]);
            for (world, page) in kinds.chain(SHEETS.map(|k| ("sheet", k))).chain(crowds) {
                let name = format!("{world}-{page}-{size}-{language}");
                // that one opens only from within another page
                if page == "mind" || (!filter.is_empty() && !filter.iter().any(|f| name.contains(f.as_str()))) {
                    continue;
                }
                let crowd = CROWDS.iter().find(|c| c.0 == world);
                let content = match crowd {
                    Some(("long", here, houses)) => sample::party(*here, *houses, |n| format!("{}tta Wintersberger", name_of(n))),
                    Some((_, here, houses)) => sample::party(*here, *houses, name_of),
                    None if world == "menu" => sample::full(),
                    None if world == "crowd" => sample::crowd_world(),
                    None => sample::room_world(),
                };
                let mut d = Desk::new(true, language, screen, content);
                d.ui.hour = hour.unwrap_or(d.ui.hour);
                d.plug_pad(1);
                if world == "sheet" { sheet(&mut d, page) } else { d.show(page) }
                d.push(1, PadButton::Down);
                s.take(&mut d, &name, screen)?;
            }
        }
    }
    Ok(())
}

/// A line of `/proc/self/status`, in megabytes.
fn status(line: &str) -> usize {
    let all = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let at = all.lines().find_map(|l| l.strip_prefix(line)).unwrap_or_default();
    at.split_whitespace().next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0) >> 10
}

/// What the driver holds for this program, in megabytes (Linux; one client is
/// named by several open files).
fn on_card() -> usize {
    let mut clients = std::collections::BTreeMap::new();
    for f in fs::read_dir("/proc/self/fdinfo").into_iter().flatten().flatten() {
        let text = fs::read_to_string(f.path()).unwrap_or_default();
        let value = |k: &str| text.lines().filter(|l| l.starts_with(k)).filter_map(|l| l.split_whitespace().nth(1)?.parse::<usize>().ok()).sum::<usize>();
        if text.contains("drm-client-id") {
            clients.insert(value("drm-client-id"), value("drm-resident-"));
        }
    }
    clients.values().sum::<usize>() >> 10
}

fn memory(size: &str, language: &str) -> Result<(), Box<dyn Error>> {
    let line = |what: &str, ui: usize| {
        println!("{what:<12} {:>4} MB, of it own {:>4}, at most {:>4}; card {:>4}, large pictures {ui:>3}", status("VmRSS:"), status("RssAnon:"), status("VmHWM:"), on_card());
    };
    let screen = screens().into_iter().find(|s| s.0 == size).ok_or("no such size")?.1;
    line("empty", 0);
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let mut r = Renderer::new(&gpu.device, FORMAT);
    line("card", 0);
    let mut d = Desk::new(true, language, screen, sample::full());
    d.ui.hour = std::env::var("HOUR").ok().and_then(|h| h.parse().ok()).unwrap_or(d.ui.hour);
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screen"),
        size: wgpu::Extent3d { width: screen.w as u32, height: screen.h as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    for page in KINDS.iter().chain(&KINDS).filter(|k| **k != "mind") {
        d.show(page);
        for n in 0..200 {
            d.frame();
            r.take_from(&gpu.device, &gpu.queue, &mut d.ui);
            let mut list = List::default();
            list.append(d.ui.paint(d.now).list);
            r.prepare(&gpu.device, &gpu.queue, (screen.w as u32, screen.h as u32), &list, d.ui.fonts());
            draw(&gpu, &r, &view);
            _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            if n > 10 && !d.ui.large().1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        line(page, d.ui.large().0 >> 20);
        d.menu.open(&mut d.ui, "start");
    }
    Ok(())
}

/// So many people at this screen, so many other machines.
const CROWDS: [(&str, usize, u32); 6] = [("long", 2, 0), ("four", 4, 0), ("seven", 7, 0), ("three-afar", 3, 1), ("nine-afar", 9, 3), ("all", 12, 30)];

fn name_of(n: usize) -> String {
    ["Anna", "Ben", "Clara", "David", "Emil", "Frieda", "Gustav", "Hannah", "Ida", "Jonas", "Klara", "Leo"].get(n % 12).copied().unwrap_or("Mia").into()
}

/// Something that lies over a page.
fn sheet(d: &mut Desk, which: &str) {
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
