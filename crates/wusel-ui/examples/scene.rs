//! A scene as it will look, and with everything drawn in that is else not to
//! be seen: areas, lines of the boards, places to stand, roads, ways of the
//! focus, boxes and what must never be cut off.
//!
//! `cargo run --release --example scene -- <file.scene> <pictures> <out> [word …]`
//!
//! `<pictures>`: a folder with WebP and PNG files, called as in the scene. In
//! `<out>` there will be a PNG for each layout and for each size. Words:
//! `1920x1080` (a size, several are possible; else that of each layout),
//! `hour=21`, `at=play` (the focus is there; `at=all`: everything is lit),
//! `plain` (nothing drawn in), `theme=<file>`, `measure` (no pictures: how long
//! it takes until something and everything is there, and what a minute costs).
//!
//! Colours: areas and lines of boards yellow, boxes blue, places to stand and
//! roads green, ways of the focus white (dashed: only from one side), paths of
//! what moves orange, what must be seen red.

use std::{error::Error, fs, path::Path, rc::Rc};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{Color, List},
    files::Bytes,
    geom::{DIRS, Rect},
    node::{Node, id},
    page::{Body, Item, Items, Page},
    render::Renderer,
    scene::{Cover, Layout, Scene},
    screen::{Room, Screen},
    skin::{self, Backdrop, Go, Skin},
    text::Fonts,
    theme::Theme,
    ui::Ui,
};

const YELLOW: Color = [255, 214, 40, 255];
const BLUE: Color = [70, 170, 255, 255];
const GREEN: Color = [90, 230, 90, 255];
const ORANGE: Color = [255, 130, 30, 255];
const RED: Color = [255, 50, 50, 255];
const WHITE: Color = [255; 4];

struct Shown {
    theme: Theme,
    scene: Rc<Scene>,
    files: Vec<(String, Bytes)>,
    small: Vec<(String, Image)>,
}

impl Skin for Shown {
    fn theme(&self) -> &Theme {
        &self.theme
    }
    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        skin::scene(&self.scene, page, room, &self.theme, |i| skin::item_button(i, room))
    }
    fn backdrop(&self, _: &Page) -> Backdrop {
        Backdrop::Scene(self.scene.clone())
    }
    fn go(&self, _: &str, _: &str) -> Go {
        Go::Cut
    }
    fn files(&self) -> Vec<(String, Bytes)> {
        self.files.clone()
    }
    fn pictures(&self) -> Vec<(String, Image)> {
        self.small.clone()
    }
}

fn png(path: &Path) -> Result<Image, Box<dyn Error>> {
    let mut d = png::Decoder::new(std::io::BufReader::new(fs::File::open(path)?));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info()?;
    let mut data = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut data)?;
    data.truncate(i.buffer_size());
    let rgba = match i.color_type {
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => data,
    };
    Ok(Image { w: i.width, h: i.height, rgba })
}

/// Everything a page on this layout can have: an entry for each place, a part
/// for each box.
fn page(l: &Layout) -> Page {
    let named = |n: &str| Item { help: n.into(), ..Item::new(n, n) };
    let entries = l.places.iter().filter(|p| p.at.is_some()).map(|p| named(&p.name)).collect();
    let mut page = Page::new("scene", "scene", "head").back("Back").with("entries", Body::Items(Items::new("entries", entries)));
    for (name, _) in l.boxes.iter().filter(|b| !["head", "hints", "rest"].contains(&&*b.0)) {
        // a part is found by its slot, which is a name for good
        let slot: &'static str = Box::leak(name.clone().into_boxed_str());
        page = page.with(slot, Body::Items(Items::new(slot, vec![named(name)])));
    }
    page
}

struct Pen<'a> {
    list: &'a mut List,
    cover: Cover,
    thick: f32,
}

impl Pen<'_> {
    fn line(&mut self, a: (f32, f32), b: (f32, f32), c: Color, dashed: bool) {
        let (a, b) = (self.cover.point(a), self.cover.point(b));
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        let steps = (long / self.thick * 1.5).ceil().max(1.0);
        for n in (0..=steps as u32).filter(|n| !dashed || n / 8 % 2 == 0) {
            let t = n as f32 / steps;
            self.dot((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), self.thick, c);
        }
    }

    /// On the screen.
    fn dot(&mut self, (x, y): (f32, f32), d: f32, c: Color) {
        self.list.fill(Rect::new(x - d / 2.0, y - d / 2.0, d, d), d / 2.0, c);
    }

    fn way(&mut self, all: &[(f32, f32)], c: Color, closed: bool) {
        for w in all.windows(2) {
            self.line(w[0], w[1], c, false);
        }
        if let (true, Some(a), Some(b)) = (closed, all.last(), all.first()) {
            self.line(*a, *b, c, false);
        }
    }

    fn frame(&mut self, r: Rect, c: Color) {
        self.way(&[(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())], c, true);
    }
}

fn draw_in(l: &Layout, pen: &mut Pen, ui: &Ui) {
    pen.frame(l.keep, RED);
    for (_, r) in &l.boxes {
        pen.frame(*r, BLUE);
    }
    for m in &l.moving {
        pen.way(&m.path.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), ORANGE, false);
    }
    for r in &l.roads {
        let stand = |n: &str| l.place(id(n)).and_then(|p| p.stand).map(|p| (p.0, p.1));
        let through = r.through.iter().map(|p| (p.0, p.1));
        pen.way(&stand(&r.ends[0]).into_iter().chain(through).chain(stand(&r.ends[1])).collect::<Vec<_>>(), GREEN, false);
    }
    for p in &l.places {
        if p.area.len() > 2 {
            pen.way(&p.area, YELLOW, true);
        }
        if let Some([a, b]) = p.line {
            pen.line(a, b, YELLOW, false);
        }
        if let Some(s) = p.stand {
            let at = pen.cover.point((s.0, s.1));
            pen.dot(at, pen.thick * 4.0, GREEN);
        }
        // from the middle of one to the middle of the other, a little aside so
        // that both ways can be seen
        let middle = |n: &str| ui.rect(id(n)).map(|r| ((r.center().0 - pen.cover.x) / pen.cover.k, (r.center().1 - pen.cover.y) / pen.cover.k));
        let ways: Vec<_> = DIRS.iter().zip(&p.ways).filter_map(|(d, to)| Some((d, l.place(id(to))?, middle(&p.name)?, middle(to)?))).collect();
        for (d, to, a, b) in ways {
            let back = to.ways[wusel_ui::scene::opposite(*d) as usize] == p.name;
            pen.line(a, b, WHITE, !back);
            let tip = pen.cover.point((a.0 + (b.0 - a.0) * 0.8, a.1 + (b.1 - a.1) * 0.8));
            pen.dot(tip, pen.thick * 3.0, WHITE);
        }
    }
}

/// Seconds of work of this process so far, in all threads.
fn worked() -> f64 {
    let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let field = |n: usize| stat.rsplit(')').next().and_then(|s| s.split_whitespace().nth(n)).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (field(11) + field(12)) / 100.0
}

/// Draws as a program would, whenever something is due, into a picture.
fn measure(gpu: &Gpu, shown: Shown, fonts: Fonts, (w, h): (f32, f32), hour: f32) -> Result<(), Box<dyn Error>> {
    use std::time::{Duration, Instant};
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("measured"),
        size: wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let (begun, before) = (Instant::now(), worked());
    let l = shown.scene.nearest(Rect::new(0.0, 0.0, w, h));
    let content = page(&shown.scene.layouts[l]);
    let mut steps = Vec::new();
    let mut ui = Ui::new(Rc::new(shown), fonts, Screen::new(w, h));
    ui.hour = hour;
    steps.push(("toolkit", begun.elapsed()));
    let mut r = Renderer::new(&gpu.device, format);
    steps.push(("renderer", begun.elapsed()));
    ui.open(content);
    ui.join(0);
    let mut frame = |ui: &mut Ui| -> (bool, f64) {
        let now = begun.elapsed().as_secs_f64();
        ui.tick(now);
        r.take_from(&gpu.device, &gpu.queue, ui);
        let f = ui.paint(now);
        let (again, next, changed) = (f.again, f.next, f.changed);
        if changed {
            let mut list = List::default();
            list.append(f.list);
            r.prepare(&gpu.device, &gpu.queue, (w as u32, h as u32), &list, ui.fonts());
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("measured"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
        (again, if again { 1.0 / 60.0 } else { next })
    };
    frame(&mut ui);
    let first = begun.elapsed();
    let work = worked() - before;
    // everything is there when all large pictures have been read
    while ui.large().1 && begun.elapsed().as_secs() < 10 {
        std::thread::sleep(Duration::from_millis(4));
        frame(&mut ui);
    }
    let all = begun.elapsed();
    let settle = begun.elapsed().as_secs_f64() + 2.0;
    while begun.elapsed().as_secs_f64() < settle {
        let (_, next) = frame(&mut ui);
        std::thread::sleep(Duration::from_secs_f64(next.clamp(0.004, 0.25)));
    }
    let mut costs = Vec::new();
    for calm in [false, true] {
        ui.calm = calm;
        let (from, work, mut drawn) = (Instant::now(), worked(), 0);
        while from.elapsed().as_secs() < 8 {
            let (_, next) = frame(&mut ui);
            drawn += 1;
            std::thread::sleep(Duration::from_secs_f64(next.clamp(0.004, 0.25)));
        }
        costs.push((100.0 * (worked() - work) / from.elapsed().as_secs_f64(), f64::from(drawn) / from.elapsed().as_secs_f64()));
    }
    let mb = ui.large().0 as f64 / 1e6;
    println!("{w}x{h}: first picture after {:.0} ms, everything after {:.0} ms, large pictures {mb:.0} MB", first.as_secs_f64() * 1e3, all.as_secs_f64() * 1e3);
    let steps: Vec<String> = steps.iter().map(|(n, t)| format!("{n} ready at {:.0} ms", t.as_secs_f64() * 1e3)).collect();
    println!("  {}; {:.0} ms of work until the first picture", steps.join(", "), work * 1e3);
    println!("  moving: {:.1} % of a core, {:.0} looks a second; calm: {:.1} %, {:.0} looks a second", costs[0].0, costs[0].1, costs[1].0, costs[1].1);
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, folder, out, words @ ..] = &args[..] else { return Err("scene <file.scene> <pictures> <out> [1920x1080] [hour=21] [at=play] [plain] [theme=file]".into()) };
    let word = |k: &str| words.iter().find_map(|w| w.strip_prefix(k));
    let hour: f32 = word("hour=").map_or(Ok(12.0), str::parse)?;
    let name = Path::new(file).file_stem().and_then(|n| n.to_str()).unwrap_or("scene").to_string();
    let scene = Rc::new(Scene::read(&name, &fs::read_to_string(file)?)?);
    for p in scene.check() {
        println!("{p}");
    }
    let mut theme = Theme::default();
    if let Some(t) = word("theme=") {
        theme.read(&fs::read_to_string(t)?)?;
    }
    let (mut files, mut small) = (Vec::new(), Vec::new());
    for e in fs::read_dir(folder)? {
        let path = e?.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
        match path.extension().and_then(|e| e.to_str()) {
            Some("webp") => files.push((stem, fs::read(&path)?.into())),
            Some("png") => small.push((stem, png(&path)?)),
            _ => {}
        }
    }
    let known = |n: &str| files.iter().any(|f| f.0 == n) || small.iter().any(|f| f.0 == n);
    for p in scene.pictures().into_iter().filter(|p| !p.is_empty() && !known(p)) {
        println!("no picture {p}");
    }
    fs::create_dir_all(out)?;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let fonts = || -> Result<Fonts, Box<dyn Error>> {
        let mut f = Fonts::default();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        for (name, file) in [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf")] {
            f.add(name, fs::read(dir.join(file))?);
        }
        Ok(f)
    };
    let asked: Vec<(f32, f32)> = words.iter().filter_map(|w| w.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))).collect();
    let sizes: Vec<(f32, f32)> = if asked.is_empty() { scene.layouts.iter().map(|l| l.size).collect() } else { asked };
    if words.iter().any(|w| w == "measure") {
        for (w, h) in sizes {
            // the same with nothing to read, to compare
            let none = Shown { theme: theme.clone(), scene: scene.clone(), files: Vec::new(), small: small.clone() };
            println!("without pictures:");
            measure(&gpu, none, fonts()?, (w, h), hour)?;
            let shown = Shown { theme: theme.clone(), scene: scene.clone(), files: files.clone(), small: small.clone() };
            measure(&gpu, shown, fonts()?, (w, h), hour)?;
        }
        return Ok(());
    }
    for (w, h) in sizes {
        let screen = Screen::new(w, h);
        let shown = Shown { theme: theme.clone(), scene: scene.clone(), files: files.clone(), small: small.clone() };
        let mut ui = Ui::new(Rc::new(shown), fonts()?, screen);
        ui.hour = hour;
        let whole = Rect::new(0.0, 0.0, w, h);
        let l = &scene.layouts[scene.choose(&ui.room()).unwrap_or_else(|| scene.nearest(whole))];
        println!("{w}x{h}: layout {}", l.name);
        ui.open(page(l));
        ui.join(0);
        match word("at=") {
            Some("all") => {
                for (seat, p) in l.places.iter().filter(|p| p.at.is_some()).take(12).enumerate() {
                    ui.join(seat);
                    ui.focus(seat, &*p.name, 0);
                }
            }
            Some(p) => ui.focus(0, p, 0),
            None => {}
        }
        let mut r = Renderer::new(&gpu.device, format);
        let mut list = List::default();
        // the pictures come from a thread
        for n in 1..300 {
            let now = n as f64 / 30.0;
            ui.tick(now);
            let f = ui.paint(now);
            let ready = n > 60 && !f.again;
            if ready || n == 299 {
                list.append(f.list);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        r.take_from(&gpu.device, &gpu.queue, &mut ui);
        if !words.iter().any(|w| w == "plain") {
            draw_in(l, &mut Pen { list: &mut list, cover: l.cover(whole), thick: (h / 360.0).max(2.0) }, &ui);
        }
        let size = (w as u32, h as u32);
        r.prepare(&gpu.device, &gpu.queue, size, &list, ui.fonts());
        let evening = if word("hour=").is_some() { format!("-{hour}") } else { String::new() };
        let path = Path::new(out).join(format!("{name}-{}-{w}x{h}{evening}.png", l.name));
        render_to_png(&gpu, format, size, &path, |view, _, _| {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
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
        })?;
        for p in ui.problems() {
            println!("{w}x{h}: {p}");
        }
        println!("{}", path.display());
    }
    Ok(())
}
