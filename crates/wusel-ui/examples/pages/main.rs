//! Pictures of example pages with invented data, in several sizes, skins and
//! languages: `cargo run --release --example pages -- <folder> [filter …]`.
//! Only pictures whose name contains all filters are written.

mod app;
// the tests use more of it
#[allow(dead_code)]
mod desk;
mod paper;
mod pictures;
mod words;

use desk::{Desk, SKINS, screens};
use std::{error::Error, fs, path::PathBuf, time::Instant};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::device::PadButton;
use wusel_ui::{draw::List, geom::Rect, node::id, render::Renderer};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    let filter: Vec<String> = args.collect();
    fs::create_dir_all(&out)?;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut r = Renderer::new(&gpu.device, format);
    for (name, n) in desk::pictures_of_campaigns() {
        let i = desk::campaign_picture(n);
        r.set(&gpu.device, &gpu.queue, id(name), i.w, i.h, &i.rgba);
    }
    let live = pictures::land(1920, 1080, 1);
    r.set(&gpu.device, &gpu.queue, id("live"), live.w, live.h, &live.rgba);
    for skin in SKINS {
        for (size, screen) in screens() {
            for language in words::LANGUAGES {
                for page in ["start", "campaigns", "people", "options", "maps", "keyboard", "dialog"] {
                    for input in ["pad", "mouse"] {
                        let name = format!("{page}-{skin}-{size}-{language}-{input}");
                        if !filter.iter().all(|f| name.contains(f.as_str())) {
                            continue;
                        }
                        let mut d = Desk::new(skin, language, screen);
                        scene(&mut d, page, input == "pad");
                        for (pic, i) in d.ui.take_pictures() {
                            r.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
                        }
                        let mut list = List::default();
                        let whole = Rect::new(0.0, 0.0, screen.w, screen.h);
                        if d.ui.live() {
                            list.picture(id("live"), whole, 0.0, [255; 4]);
                        }
                        d.ui.join(0);
                        let start = Instant::now();
                        list.append(d.ui.paint(d.now).list);
                        let painted = start.elapsed();
                        let size = (screen.w as u32, screen.h as u32);
                        r.prepare(&gpu.device, &gpu.queue, size, &list, d.ui.fonts());
                        let path = out.join(format!("{name}.png"));
                        render_to_png(&gpu, format, size, &path, |view, _, _| draw(&gpu, &r, view))?;
                        let (quads, batches) = r.count();
                        println!("{name}: {quads} quads, {batches} batches, painted in {painted:.0?}");
                        for p in d.ui.problems() {
                            println!("    {p}");
                        }
                    }
                }
            }
        }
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

/// Bring the desk to what the picture shows.
fn scene(d: &mut Desk, page: &str, pad: bool) {
    if page == "people" {
        d.input.seats.single = false;
        d.input.seats.open = true;
        for n in 0..12 {
            d.plug_pad(n, 0x045e, 0x0b13);
        }
        d.frame();
        for n in 0..12 {
            d.push(n, PadButton::South);
        }
        d.show("people");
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
