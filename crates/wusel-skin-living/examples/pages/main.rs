// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of all pages with a made-up world, and what they measure:
//!
//! ```text
//! cargo run --release --example pages -- shot <folder> <world.png|-> [filter …]
//! cargo run --release --example pages -- contrast <world.png|snow|night> … -- [filter …]
//! cargo run --release --example pages -- time
//! ```
//!
//! A filter is a word of the picture's name, such as `start` or `phone`.
//! `=4`, `=12` and so on: that many people; `empty`: the first start. The
//! picture of a world is only a stand-in for the running match.

#[path = "../../../wusel-menu/tests/desk/mod.rs"]
#[allow(dead_code)]
mod desk;
mod scene;
mod watched;

use desk::pictures;
use scene::{LANGUAGES, Look, kinds, paint, sit};
use std::{error::Error, fs, path::Path, time::Instant};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{Cmd, List},
    geom::Rect,
    node::id,
    render::Renderer,
    screen::Screen,
    skin::Skin,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
type Try = Result<(), Box<dyn Error>>;

fn main() -> Try {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| &**s) {
        Some("shot") if args.len() > 2 => shots(Path::new(&args[1]), &args[2], &args[3..]),
        Some("contrast") => {
            let cut = args.iter().position(|a| a == "--").unwrap_or(args.len());
            contrast(&args[1..cut], args.get(cut + 1..).unwrap_or_default())
        }
        Some("time") => time(),
        _ => Err("shot, contrast or time?".into()),
    }
}

/// Every size there is to look at.
fn screens() -> Vec<(&'static str, Screen)> {
    let mut all = desk::screens();
    all.push(("wqhd", Screen::new(2560.0, 1440.0).at_desk(1.0)));
    all.push(("uhd", Screen::new(3840.0, 2160.0).at_desk(1.0)));
    all
}

fn wanted(filter: &[String], name: &str) -> bool {
    let words: Vec<&str> = name.split('-').collect();
    filter.iter().filter(|f| !f.starts_with('=') && *f != "empty").all(|f| f.split(',').any(|f| words.contains(&f) || name == f))
}

fn look(filter: &[String]) -> Look {
    let people = filter.iter().find_map(|f| f.strip_prefix('=')?.parse().ok()).unwrap_or(1);
    Look { people, empty: filter.iter().any(|f| f == "empty"), ..Look::default() }
}

struct Studio {
    gpu: Gpu,
    r: Renderer,
}

impl Studio {
    fn new(world: &Image) -> Result<Studio, Box<dyn Error>> {
        let gpu = Gpu::new(None, Gpu::instance(None))?;
        let r = Renderer::new(&gpu.device, FORMAT);
        let mut s = Studio { gpu, r };
        for (name, i) in watched::art() {
            s.set(id(name), i);
        }
        for (name, i) in scene::colors() {
            s.set(name, &i);
        }
        s.set(id("live"), world);
        Ok(s)
    }

    fn set(&mut self, name: wusel_ui::draw::Pic, i: &Image) {
        self.r.set(&self.gpu.device, &self.gpu.queue, name, i.w, i.h, &i.rgba);
    }

    fn shot(&mut self, d: &mut desk::Desk, list: &List, path: &Path) -> Try {
        let s = d.ui.screen();
        for (pic, i) in d.ui.take_pictures().into_iter().filter(|p| !p.1.rgba.is_empty()) {
            self.set(pic, &i);
        }
        for pic in scene::shown(list) {
            if let Some(i) = scene::picture(d, pic) {
                self.set(pic, &i);
            }
        }
        let size = (s.w as u32, s.h as u32);
        self.r.prepare(&self.gpu.device, &self.gpu.queue, size, list, d.ui.fonts());
        render_to_png(&self.gpu, FORMAT, size, path, |view, _, _| draw(&self.gpu, &self.r, view))?;
        Ok(())
    }
}

fn shots(out: &Path, world: &str, filter: &[String]) -> Try {
    fs::create_dir_all(out)?;
    let mut s = Studio::new(&ground(world)?)?;
    for (size, screen) in screens() {
        for language in LANGUAGES {
            for kind in kinds() {
                for input in ["pad", "mouse"] {
                    let name = format!("{}-{size}-{}-{input}", kind.replace('-', "_"), language.replace('-', "_"));
                    if !wanted(filter, &name) {
                        continue;
                    }
                    let mut d = sit(kind, language, screen, Look { pad: input == "pad", ..look(filter) });
                    if input == "pad" {
                        d.push(1, wusel_input::device::PadButton::Down);
                        d.wait(0.5);
                    }
                    let list = paint(&mut d);
                    s.shot(&mut d, &list, &out.join(format!("{name}.png")))?;
                    println!("{name}");
                    let lost = scene::SKIN.with(|s| s.lost.take());
                    d.ui.problems().into_iter().chain(lost).for_each(|p| println!("    {p}"));
                }
            }
        }
    }
    Ok(())
}

/// A world of one colour, or a picture.
fn ground(name: &str) -> Result<Image, Box<dyn Error>> {
    let plain = |c: [u8; 4]| Image { w: 64, h: 36, rgba: c.repeat(64 * 36) };
    Ok(match name {
        "-" => pictures::land(1920, 1080, 1),
        "snow" => plain([255; 4]),
        "night" => plain([0, 0, 0, 255]),
        file => read(Path::new(file))?,
    })
}

fn read(path: &Path) -> Result<Image, Box<dyn Error>> {
    let mut r = png::Decoder::new(std::io::BufReader::new(fs::File::open(path)?)).read_info()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf)?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        c => return Err(format!("{c:?} is not supported").into()),
    };
    Ok(Image { w: info.width, h: info.height, rgba })
}

/// Every page over every ground, without its texts: how well would each text
/// be read on the worst twentieth of the pixels behind it?
fn contrast(worlds: &[String], filter: &[String]) -> Try {
    let file = std::env::temp_dir().join(format!("living-{}.png", std::process::id()));
    for world in worlds {
        let mut s = Studio::new(&ground(world)?)?;
        let (mut worst, mut count, mut sum, mut low) = (f32::MAX, 0, 0.0, Vec::new());
        for (size, screen) in [("desktop", Screen::new(1920.0, 1080.0)), ("handheld", Screen::new(1280.0, 720.0))] {
            for kind in kinds().filter(|k| wanted(filter, k)) {
                let mut d = sit(kind, "en", screen, look(filter));
                let mut list = paint(&mut d);
                // every line of text with its box
                let mut boxes: Vec<(Rect, [u8; 4])> = Vec::new();
                list.each(|c, f| {
                    // what lies below a sheet is not there to be read
                    let above = match c {
                        Cmd::Nine { at, tint, .. } if tint[3] > 100 => Some(at),
                        Cmd::Shape(s) if s.fill[3] > 60 => Some(&s.at),
                        _ => None,
                    };
                    if let Some(at) = above {
                        let a = f.rect(*at);
                        boxes.retain(|(r, _)| !(r.x >= a.x && r.y >= a.y && r.right() <= a.right() && r.bottom() <= a.bottom()));
                    }
                    let Cmd::Text { glyphs, color, .. } = c else { return };
                    let all = &list.glyphs[glyphs.start as usize..glyphs.end as usize];
                    // disabled things are meant to be faint
                    if f.alpha < 0.95 {
                        return;
                    }
                    let mut lines: Vec<(f32, Rect)> = Vec::new();
                    for g in all {
                        let (w, h) = (g.size as f32 * 0.5, g.size as f32 * 0.7);
                        let r = f.rect(Rect::new(g.x, g.y - h, w, h));
                        match lines.iter_mut().find(|l| l.0 == g.y) {
                            Some(l) => {
                                let right = l.1.right().max(r.right());
                                l.1.x = l.1.x.min(r.x);
                                l.1.w = right - l.1.x;
                            }
                            None => lines.push((g.y, r)),
                        }
                    }
                    boxes.extend(lines.into_iter().map(|l| (l.1.cut(&f.clip), *color)).filter(|b| b.0.w > 2.0 && b.0.h > 4.0));
                });
                list.cmds.retain(|c| !matches!(c, Cmd::Text { .. }));
                s.shot(&mut d, &list, &file)?;
                let i = read(&file)?;
                for (r, c) in boxes {
                    let mut all = Vec::new();
                    for y in (r.y.max(0.0) as u32)..(r.bottom().min(i.h as f32) as u32) {
                        for x in ((r.x.max(0.0) as u32)..(r.right().min(i.w as f32) as u32)).step_by(2) {
                            let at = ((y * i.w + x) * 4) as usize;
                            all.push(ratio([c[0], c[1], c[2]], [i.rgba[at], i.rgba[at + 1], i.rgba[at + 2]]));
                        }
                    }
                    if all.is_empty() {
                        continue;
                    }
                    all.sort_by(f32::total_cmp);
                    let v = all[all.len() / 20];
                    count += 1;
                    sum += v;
                    worst = worst.min(v);
                    if v < 4.5 {
                        low.push(format!("  {v:.1} {kind} {size} at {:.0},{:.0} {:.0}x{:.0} colour {c:?}", r.x, r.y, r.w, r.h));
                    }
                }
            }
        }
        let name = Path::new(world).file_stem().map_or(world.clone().into(), |s| s.to_string_lossy());
        // the mean tells worlds apart: it must not be the same for all
        println!("{name}: {count} texts, worst {worst:.1}, mean {:.3}, {} below 4.5", sum / count.max(1) as f32, low.len());
        low.iter().take(25).for_each(|l| println!("{l}"));
    }
    let _ = fs::remove_file(file);
    Ok(())
}

fn ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let light = |c: [u8; 3]| {
        let v = c.map(|v| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// How long the skin takes to put on, and each page to lay out and to paint.
fn time() -> Try {
    let mut load = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        let skin = wusel_skin_living::Living::new();
        let bytes: usize = skin.pictures().iter().map(|p| p.1.rgba.len()).sum();
        load.push((start.elapsed(), bytes));
    }
    load.sort();
    println!("put on: {:.0?} at best, {:.0?} usually, {} MB of pictures", load[0].0, load[2].0, load[0].1 >> 20);
    let mut all = Vec::new();
    for kind in kinds() {
        let mut d = sit(kind, "de", Screen::new(1920.0, 1080.0), Look::default());
        let Some(page) = scene::SKIN.with(|s| s.page.take()) else { continue };
        let mut both = Vec::new();
        for _ in 0..60 {
            // the same page again, as after every change
            let page = page.clone();
            let start = Instant::now();
            d.ui.set(page.id, page);
            d.now += 0.016;
            d.ui.paint(d.now);
            both.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        both.sort_by(f64::total_cmp);
        all.push((both[30], both[54], kind));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (half, most, kind) in all {
        println!("{kind}: {half:.2} ms, 9 of 10 below {most:.2} ms");
    }
    Ok(())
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
