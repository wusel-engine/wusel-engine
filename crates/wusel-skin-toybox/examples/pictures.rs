//! Pictures of pages in this skin:
//! `cargo run --release --example pictures -- <folder> <backgrounds> [filter …]`.
//! `backgrounds` is a folder with `<kind>.png` or `any.png`, a stand-in for the
//! match behind the pages. Only pictures whose name has all filters are made;
//! `a|b` is one or the other. `menu-…` are the real pages, `page-…` those of
//! the toolkit's example, which have texts in more languages.

#[path = "../../wusel-ui/examples/pages/app.rs"]
#[allow(dead_code)]
mod app;
#[path = "../../wusel-ui/examples/pages/desk.rs"]
#[allow(dead_code)]
mod desk;
#[path = "../../wusel-ui/examples/pages/paper.rs"]
#[allow(dead_code)]
mod paper;
#[path = "../../wusel-ui/examples/pages/pictures.rs"]
#[allow(dead_code)]
mod pictures;
#[path = "../tests/real/mod.rs"]
mod real;
#[path = "../../wusel-ui/examples/pages/words.rs"]
#[allow(dead_code)]
mod words;

use desk::Desk;
use std::{collections::HashMap, error::Error, fs, path::Path, rc::Rc, time::Instant};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::{device::PadButton as B, draw::Image};
use wusel_ui::{draw::List, geom::Rect, node::id, render::Renderer, screen::Screen, text::Fonts, ui::Ui};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Colours the pages ask for as pictures.
const COLORS: [[u8; 4]; 8] = [
    [224, 50, 43, 255],
    [36, 104, 240, 255],
    [27, 130, 60, 255],
    [255, 196, 25, 255],
    [132, 50, 220, 255],
    [255, 138, 31, 255],
    [34, 199, 219, 255],
    [255, 111, 175, 255],
];

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, behind, filter @ ..] = &args[..] else { return Err("where to, and what is behind?".into()) };
    let (out, behind) = (Path::new(out), Path::new(behind));
    fs::create_dir_all(out)?;
    let wanted = |name: &str| filter.iter().all(|f| f.split('|').any(|f| name.contains(f)));
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let fonts = real::fonts();
    let mut skins = HashMap::new();
    for (size, screen) in real::sizes() {
        for language in real::LANGUAGES {
            let mut studio = Studio { gpu: &gpu, skins: &mut skins, fonts: &fonts, behind, screen };
            for page in ["start", "campaigns", "people", "options", "maps", "keyboard", "dialog"] {
                for input in ["pad", "mouse", "twelve"] {
                    let name = format!("page-{page}-{size}-{language}-{input}");
                    if wanted(&name) && (input != "twelve" || ["people", "start"].contains(&page)) {
                        let mut d = Desk::new("paper", language, screen);
                        d.ui.wear(studio.skin().0.clone());
                        scene(&mut d, page, input);
                        studio.shoot(&mut d.ui, d.now, page, &out.join(name))?;
                    }
                }
            }
            for (scene, page, _) in real::scenes() {
                for (input, pad) in [("pad", true), ("mouse", false)] {
                    let name = format!("menu-{scene}-{size}-{language}-{input}");
                    if !wanted(&name) {
                        continue;
                    }
                    let mut d = real::Desk::scene(studio.skin().0.clone(), studio.fonts.clone(), language, screen, &scene, pad);
                    // what the client would draw: maps, missions
                    for (n, pic) in d.ui.take_wanted().into_iter().enumerate() {
                        if d.menu.picture(pic).is_some() {
                            let i = pictures::land(320, 200, n as u32 % 12);
                            studio.put(pic, &i);
                            d.ui.picture(pic, i.w as f32, i.h as f32);
                        }
                    }
                    for (pic, i) in d.menu.take_pictures() {
                        studio.put(pic, &i);
                        d.ui.picture(pic, i.w as f32, i.h as f32);
                    }
                    d.wait(0.5);
                    studio.shoot(&mut d.ui, d.now, page, &out.join(name))?;
                }
            }
        }
    }
    Ok(())
}

type Skins = HashMap<u32, (Rc<real::Watched>, Renderer)>;

struct Studio<'a> {
    gpu: &'a Gpu,
    /// One for every number of pixels per unit.
    skins: &'a mut Skins,
    fonts: &'a Fonts,
    behind: &'a Path,
    screen: Screen,
}

impl Studio<'_> {
    fn skin(&mut self) -> &mut (Rc<real::Watched>, Renderer) {
        let (detail, gpu) = (self.screen.unit(), self.gpu);
        self.skins.entry((detail * 100.0) as u32).or_insert_with(|| {
            let begin = Instant::now();
            let skin = Rc::new(real::Watched::new(detail));
            println!("skin for {detail:.2} pixels per unit in {:.0?}", begin.elapsed());
            let mut r = Renderer::new(&gpu.device, FORMAT);
            for (name, n) in desk::pictures_of_campaigns() {
                let i = desk::campaign_picture(n);
                r.set(&gpu.device, &gpu.queue, id(name), i.w, i.h, &i.rgba);
            }
            (skin, r)
        })
    }

    fn put(&mut self, pic: wusel_ui::draw::Pic, i: &Image) {
        let gpu = self.gpu;
        self.skin().1.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
    }

    fn shoot(&mut self, ui: &mut Ui, now: f64, page: &str, to: &Path) -> Result<(), Box<dyn Error>> {
        let screen = self.screen;
        for (pic, i) in ui.take_pictures() {
            self.put(pic, &i);
        }
        for (n, c) in COLORS.iter().enumerate() {
            self.put(id(&format!("color:{n}")), &Image { w: 8, h: 8, rgba: c.repeat(64) });
        }
        let mut list = List::default();
        let live = [format!("{page}.png"), "any.png".into()].iter().find_map(|p| read(&self.behind.join(p)).ok());
        if let Some(i) = live {
            self.put(id("live"), &i);
            let k = (screen.w / i.w as f32).max(screen.h / i.h as f32);
            let (w, h) = (i.w as f32 * k, i.h as f32 * k);
            list.picture(id("live"), Rect::new((screen.w - w) / 2.0, (screen.h - h) / 2.0, w, h), 0.0, [255; 4]);
        }
        // again from the beginning, as after a change of the window
        ui.set_screen(Screen { w: screen.w - 2.0, ..screen });
        ui.paint(now);
        let start = Instant::now();
        ui.set_screen(screen);
        ui.paint(now);
        let painted = start.elapsed();
        list.append(&ui.paint(now).list);
        let size = (screen.w as u32, screen.h as u32);
        let gpu = self.gpu;
        let (_, r) = self.skin();
        r.prepare(&gpu.device, &gpu.queue, size, &list, ui.fonts());
        render_to_png(gpu, FORMAT, size, &to.with_extension("png"), |view, _, _| draw(gpu, r, view))?;
        let (quads, batches) = r.count();
        println!("{}: {quads} quads, {batches} batches, laid out and painted in {painted:.0?}", to.file_name().unwrap_or_default().display());
        for p in ui.problems() {
            println!("    {p}");
        }
        Ok(())
    }
}

fn read(p: &Path) -> Result<Image, Box<dyn Error>> {
    let mut r = png::Decoder::new(fs::File::open(p)?).read_info()?;
    let mut data = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut data)?;
    let step = if i.color_type == png::ColorType::Rgba { 4 } else { 3 };
    let rgba = data.chunks_exact(step).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    Ok(Image { w: i.width, h: i.height, rgba })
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
fn scene(d: &mut Desk, page: &str, input: &str) {
    if input == "twelve" {
        d.input.seats.single = false;
        d.input.seats.open = true;
        for n in 0..12 {
            d.plug_pad(n, 0x045e, 0x0b13);
        }
        d.frame();
        for n in 0..12 {
            d.push(n, B::South);
        }
        d.show(page);
        for n in 0..12u64 {
            for _ in 0..n % 5 {
                d.push(n, B::Down);
            }
            if n % 3 == 0 {
                d.push(n, B::Right);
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
    if input == "pad" {
        d.push(1, B::Down);
        d.push(1, B::Down);
    } else {
        let (x, y) = d.at(match page {
            "campaigns" => "s4-viking",
            "start" => "free",
            _ => "opt-music-volume",
        });
        d.cursor(x - 30.0, y);
        d.cursor(x, y);
        d.cursor(x + 1.0, y);
    }
    match page {
        "keyboard" => {
            let (x, y) = d.at("search");
            if input == "pad" {
                for b in [B::LeftStick, B::South, B::Right, B::South, B::Down] {
                    d.push(1, b);
                }
            } else {
                d.click(x, y);
            }
        }
        "dialog" => _ = d.push(1, B::North),
        _ => {}
    }
    d.wait(1.0);
}
