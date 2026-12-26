// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of every page with made-up data and the toolkit's two demo skins:
//! `cargo run --example pictures -- <folder> [filter …]`. Only pictures whose
//! name contains all filters are written; `empty` and `room` are worlds.

#[path = "../tests/desk/mod.rs"]
mod desk;

use desk::{Desk, LANGUAGES, SKINS, pictures, screens};
use std::{error::Error, fs, path::PathBuf};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::device::PadButton;
use wusel_menu::{KINDS, sample};
use wusel_ui::{draw::List, geom::Rect, node::id, render::Renderer, ui::{Grip, What}};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    let filter: Vec<String> = args.collect();
    fs::create_dir_all(&out)?;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut r = Renderer::new(&gpu.device, format);
    let live = pictures::land(1280, 720, 1);
    r.set(&gpu.device, &gpu.queue, id("live"), live.w, live.h, &live.rgba);
    // pages, and sheets over them; `mind` comes from outside
    let scenes = KINDS.into_iter().filter(|k| !["mind"].contains(k));
    let scenes: Vec<&str> = scenes.chain(["seat", "handicap", "tribe", "everybody", "curves", "shares", "question", "typing"]).collect();
    for (size, screen) in screens() {
        for (skin, language) in SKINS.iter().flat_map(|s| LANGUAGES.map(|l| (*s, l))) {
            let name = format!("choosing-land-{skin}-{size}-{language}");
            if filter.iter().all(|f| name.contains(f.as_str())) {
                let mut ui = desk::over_land(skin, language, screen, &sample::choosing(), &sample::say(language));
                let land = pictures::land(1280, 720, 1);
                r.set(&gpu.device, &gpu.queue, id("land"), land.w, land.h, &land.rgba);
                let mut list = List::default();
                list.picture(id("land"), Rect::new(0.0, 0.0, screen.w, screen.h), 0.0, [255; 4]);
                list.append(ui.paint(2.0).list);
                let size = (screen.w as u32, screen.h as u32);
                r.prepare(&gpu.device, &gpu.queue, size, &list, ui.fonts());
                render_to_png(&gpu, format, size, &out.join(format!("{name}.png")), |view, _, _| draw(&gpu, &r, view))?;
            }
            for scene in &scenes {
                for world in ["full", "empty", "room", "crowd"] {
                    let name = format!("{scene}-{world}-{skin}-{size}-{language}");
                    if !filter.iter().all(|f| name.contains(f.as_str())) {
                        continue;
                    }
                    let make = match world {
                        "full" => sample::full,
                        "empty" => sample::empty,
                        "crowd" => sample::crowd_world,
                        _ => sample::room_world,
                    };
                    let mut d = Desk::new(skin, language, screen, make());
                    show(&mut d, scene);
                    for (pic, i) in std::mem::take(&mut d.plain) {
                        r.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
                    }
                    for (n, pic) in std::mem::take(&mut d.shown).into_iter().enumerate() {
                        let i = pictures::land(320, 200, n as u32 + 2);
                        r.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
                    }
                    let mut list = List::default();
                    if d.ui.live() {
                        list.picture(id("live"), Rect::new(0.0, 0.0, screen.w, screen.h), 0.0, [255; 4]);
                    }
                    list.append(d.ui.paint(d.now).list);
                    r.take_from(&gpu.device, &gpu.queue, &mut d.ui);
                    let size = (screen.w as u32, screen.h as u32);
                    r.prepare(&gpu.device, &gpu.queue, size, &list, d.ui.fonts());
                    render_to_png(&gpu, format, size, &out.join(format!("{name}.png")), |view, _, _| draw(&gpu, &r, view))?;
                    for p in d.ui.problems() {
                        println!("{name}: {p}");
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

fn show(d: &mut Desk, scene: &str) {
    d.plug_pad(1);
    d.frame();
    match scene {
        "seat" | "tribe" => {
            d.show("free");
            d.click(if scene == "seat" { "who:2" } else { "tribe:2" });
        }
        "handicap" => {
            d.show("free");
            d.click("who:2");
            // (their numbers one by one)
            d.say_on("seat", "handicap", What::Choose(2));
        }
        "everybody" => {
            d.show("free");
            behind(d, "everybody");
        }
        "curves" => {
            d.show("result");
            d.say("table", What::Choose(3));
        }
        "shares" => {
            d.show("result");
            d.say("subject", What::Choose(2));
            d.say("more", What::Press);
            d.say("moment", What::Point { at: (0.6, 0.5), grip: Grip::Over });
        }
        "question" => {
            d.show("saves");
            behind(d, "delete");
        }
        "typing" => {
            d.show("presets");
            behind(d, "copy");
        }
        _ => {
            d.show(scene);
            d.push(1, PadButton::Down);
        }
    }
    d.wait(1.0);
}

/// Click something that is behind another button on small screens.
fn behind(d: &mut Desk, name: &str) {
    if d.at(name).is_none_or(|at| at == (0.0, 0.0)) {
        d.click("behind:*");
    }
    d.click(name);
}
