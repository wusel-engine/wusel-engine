// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of everybody who plays together, on the start page and on the page `people`, in every
//! look: `cargo run --release --example party -- <folder> [filter …]`. Only pictures whose name
//! has all filters are made; `a|b` is one or the other. A name says look, page, size, language,
//! people at this screen and other machines: `toybox-start-phone-en-12-3`. With `tokens` instead
//! of a page all people have a controller and are on the same button of the start page.

#[path = "../tests/desk/mod.rs"]
mod desk;

use desk::{Desk, pictures, screens};
use std::{collections::HashMap, error::Error, fs, path::PathBuf, rc::Rc};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::device::PadButton as B;
use wusel_menu::{sample, usual::Usual};
use wusel_skin_living::Living;
use wusel_skin_stone::Stone;
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_skin_village::Village;
use wusel_ui::{draw::List, geom::Rect, node::id, render::Renderer, skin::Skin};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const LOOKS: [&str; 7] = ["paper", "night", "living", "storybook", "toybox", "village", "stone"];

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    let filter: Vec<String> = args.collect();
    fs::create_dir_all(&out)?;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let mut skins: HashMap<(usize, u32), (Rc<dyn Skin>, Renderer)> = HashMap::new();
    for (size, screen) in screens() {
        for (n, look) in LOOKS.into_iter().enumerate() {
            for page in ["start", "people", "tokens"] {
                for language in ["en", "de", "ru"] {
                    for here in sample::PARTIES.0 {
                        for houses in sample::PARTIES.1 {
                            let name = format!("{look}-{page}-{size}-{language}-{here}-{houses}");
                            if !filter.iter().all(|f| f.split('|').any(|f| name.contains(f))) {
                                continue;
                            }
                            let unit = screen.unit();
                            let (skin, r) = skins.entry((n, (unit * 100.0) as u32)).or_insert_with(|| (wearing(look, unit), Renderer::new(&gpu.device, FORMAT)));
                            let mut d = Desk::new(if n == 0 { look } else { "night" }, language, screen, sample::party(here, houses, |n| sample::PEOPLE[n % 16].into()));
                            d.skin = skin.clone();
                            d.ui.wear(skin.clone());
                            d.menu.speak(&mut d.ui, sample::say(language));
                            show(&mut d, page, here);
                            for (pic, i) in std::mem::take(&mut d.plain) {
                                r.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
                            }
                            let mut list = List::default();
                            if d.ui.live() {
                                let land = pictures::land(1280, 720, 1);
                                r.set(&gpu.device, &gpu.queue, id("live"), land.w, land.h, &land.rgba);
                                list.picture(id("live"), Rect::new(0.0, 0.0, screen.w, screen.h), 0.0, [255; 4]);
                            }
                            list.append(d.ui.paint(d.now).list);
                            r.take_from(&gpu.device, &gpu.queue, &mut d.ui);
                            let size = (screen.w as u32, screen.h as u32);
                            r.prepare(&gpu.device, &gpu.queue, size, &list, d.ui.fonts());
                            render_to_png(&gpu, FORMAT, size, &out.join(format!("{name}.png")), |view, _, _| draw(&gpu, r, view))?;
                            for p in d.ui.problems() {
                                println!("{name}: {p}");
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn wearing(look: &str, unit: f32) -> Rc<dyn Skin> {
    match look {
        "living" => Rc::new(Usual(Rc::new(Living::new()), None)),
        "storybook" => Rc::new(Usual(Rc::new(Storybook::new(unit)), None)),
        "toybox" => Rc::new(Usual(Rc::new(Toybox::new("Wusel Engine", unit)), None)),
        "village" => Rc::new(Usual(Rc::new(Village::new()), None)),
        "stone" => Rc::new(Usual(Rc::new(Stone::new("")), None)),
        _ => desk::skin(look),
    }
}

fn show(d: &mut Desk, page: &str, here: usize) {
    if page != "tokens" {
        d.show(page);
        d.wait(1.0);
        return;
    }
    (d.input.seats.single, d.input.seats.open) = (false, true);
    for n in 1..=here as u64 {
        d.plug_pad(n);
    }
    d.frame();
    for n in 1..=here as u64 {
        d.push(n, B::South);
    }
    while d.menu.page() != "start" {
        d.push(1, B::East);
        d.wait(0.5);
    }
    for seat in 0..here {
        d.ui.focus(seat, "options", 0);
        // the first push only shows where somebody is
        d.push(seat as u64 + 1, B::Down);
    }
    d.wait(1.0);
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
