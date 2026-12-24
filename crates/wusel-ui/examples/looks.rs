//! Boards, planks, chains, stones and letters that are cut, gilded or burnt,
//! all made of small pictures and a few lines of a theme file:
//! `cargo run --release --example looks -- <file.png> [hour] [width height]`.

use std::{error::Error, rc::Rc};
use wusel_gpu::{gpu::Gpu, shot::render_to_png};
use wusel_input::{
    action::{Action, Context},
    draw::Image,
    input::Out,
    mapper::{Act, Phase},
};
use wusel_ui::{
    draw::List,
    node::*,
    page::{Body, Page},
    render::Renderer,
    screen::Screen,
    skin::{Go, Plain, Skin},
    text::Fonts,
    theme::{Plate, Role, Theme},
    ui::Ui,
};

const LOOKS: &str = "
name = looks
page.ink = 2a1a0c

# a box keeps its ink with the focus: its picture is another one
focus.ink = none
focus.note = none
chosen.ink = none

# planks: three pictures of each kind, 512 long, cut to the length of an entry
button.picture = plank
button.picture_focus = plank.light
button.edges = 40 14 40 14
button.repeat = x
button.variants = 3
button.pad_x = 34
button.ink = 2c1b0d
button.letters = cut
button.letters_chosen = gilded
button.over1 = plank.gold
button.over1_when = chosen
button.evening = 8a7fa8
button.ink_evening = fff0d8

# a stone with its own four edges, its flag in the colour of the entry
look.stone.picture = stone
look.stone.edges = 46
look.stone.repeat = both
look.stone.pad_x = 36
look.stone.pad_y = 18
look.stone.ink = 3a3a3c
look.stone.letters = chiselled
look.stone.over1 = stone.rim
look.stone.over1_paint = true

look.chain.picture = chain
look.chain.edges = 0
look.chain.repeat = y

switch.picture = lever
switch.frames = 5

letters.cut.bevel = 1.6
letters.cut.upper = 0d0602d0
letters.cut.lower = 00000000
letters.cut.lip = 1.4
letters.cut.lip_color = ffe6b8a0

letters.chiselled.bevel = 2.2
letters.chiselled.upper = 000000d8
letters.chiselled.lower = ffffff30
letters.chiselled.lip = 1.8
letters.chiselled.lip_color = ffffffb0

letters.gilded.ink = e2a527
letters.gilded.top = fff4bd
letters.gilded.bottom = 8a5410
letters.gilded.middle = 0.55
letters.gilded.bevel = 1.6
letters.gilded.upper = fffbe0e0
letters.gilded.lower = 4a2600d0
letters.gilded.halo = 7
letters.gilded.halo_color = 1c0d02b0

text.head.letters = burnt
letters.burnt.ink = 2b1204
letters.burnt.halo = 6
letters.burnt.halo_color = 5a2505a0
letters.burnt.lip = 1
letters.burnt.lip_color = ffd9a070
";

/// Numbers that look like chance, 0 to 1.
fn chance(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    ((n ^ (n >> 12)) & 0xffff) as f32 / 65535.0
}

fn paint(w: u32, h: u32, of: impl Fn(f32, f32, u32, u32) -> [f32; 4]) -> Image {
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            rgba.extend(of(x as f32 + 0.5, y as f32 + 0.5, x, y).map(|c| c.clamp(0.0, 255.0) as u8));
        }
    }
    Image { w, h, rgba }
}

/// How far inside of a rounded box, in pixels.
fn inside(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (dx, dy) = ((x - w / 2.0).abs() - w / 2.0 + r, (y - h / 2.0).abs() - h / 2.0 + r);
    r - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
}

fn plank(seed: u32, light: f32) -> Image {
    let (w, h) = (512, 96);
    paint(w, h, |x, y, px, py| {
        let grain = chance(py / 2, seed) * 26.0 + chance(px / 37 + py * 31, seed) * 10.0 + ((y / 7.0 + (x / 80.0 + seed as f32).sin() * 0.8).sin() * 9.0);
        // a nail at both ends, and where a board of this kind begins
        let nail = [18.0, w as f32 - 18.0].iter().any(|n| (x - n).hypot(y - 48.0) < 5.0);
        let i = inside(x, y, w as f32, h as f32, 9.0);
        let edge = if i < 4.0 { if y < 48.0 { 26.0 } else { -44.0 } } else { 0.0 };
        let c = if nail { [70.0, 60.0, 56.0] } else { [176.0, 122.0, 66.0].map(|c| c + grain + edge + light) };
        [c[0], c[1], c[2], i * 255.0]
    })
}

fn stone(rim: bool) -> Image {
    let (w, h) = (300, 200);
    paint(w, h, |x, y, px, py| {
        let i = inside(x, y, w as f32, h as f32, 16.0);
        if rim {
            return [255.0, 255.0, 255.0, if (6.0..11.0).contains(&i) { 255.0 } else { 0.0 }];
        }
        let c = 158.0 + chance(px / 2, py / 2) * 22.0 + chance(px / 9, py / 9) * 16.0 + if i < 6.0 { if x / 300.0 + y / 200.0 < 1.0 { 34.0 } else { -40.0 } } else { 0.0 };
        [c, c, c * 1.02, i * 255.0]
    })
}

fn pictures() -> Vec<(String, Image)> {
    let mut all = vec![("stone".to_string(), stone(false)), ("stone.rim".into(), stone(true))];
    for n in 1..=3 {
        all.push((format!("plank.{n}"), plank(n, 0.0)));
        all.push((format!("plank.light.{n}"), plank(n, 34.0)));
        let gold = |x: f32, y: f32| inside(x, y, 512.0, 96.0, 9.0);
        all.push((format!("plank.gold.{n}"), paint(512, 96, |x, y, _, _| [236.0, 186.0, 62.0, if (5.0..9.0).contains(&gold(x, y)) { 255.0 } else { 0.0 }])));
    }
    // links of a chain: 36 repeats
    let link = |x: f32, y: f32| ((x - 12.0) / 7.0).hypot((y - 18.0) / 14.0);
    all.push(("chain".into(), paint(24, 36, |x, y, _, _| [94.0, 92.0, 98.0, if (0.62..1.05).contains(&link(x, y)) { 255.0 } else { 0.0 }])));
    let lever = |x: f32, y: f32, n: f32| {
        let at = 20.0 + 44.0 * n / 4.0;
        let groove = inside(x, y - 14.0, 84.0, 16.0, 8.0);
        let knob = (x - at).hypot(y - 22.0);
        if knob < 17.0 { [212.0 - knob * 4.0, 160.0 - knob * 4.0, 60.0, 255.0] } else { [52.0, 34.0, 20.0, groove.min(1.0) * 255.0] }
    };
    all.push(("lever".into(), paint(420, 44, |x, y, px, _| lever(x % 84.0, y, (px / 84) as f32))));
    all
}

fn page() -> Node {
    let plank = |name: &str, text: &str| press(name, row(vec![label(text).role(Role::Head).wide()])).plate(Plate::Button).height(Len::Units(84.0)).wide();
    let planks = ["Campaigns", "Free play", "Join others", "Settings and everything else"];
    let mut left: Vec<Node> = planks.iter().map(|t| plank(t, t)).collect();
    left.push(plank("chosen", "Chosen, gilded").chosen(true));
    left.push(plank("off", "Not yet").off(true));
    left.push(row(vec![label("A lever").wide(), switch(true).id("lever")]).gap(12.0));
    left.push(row(vec![label("and its other end").wide(), switch(false).id("lever.off")]).gap(12.0));
    let list = rows("maps", 6, 58.0, |n| press(id("map").at(n), row(vec![label(&format!("A row as a plank, {}", n + 1))])).plate(Plate::Button)).height(Len::Units(366.0));
    // two stones, one hanging from the other: chains from the upper to the lower
    let chain = |x: f32| space().look("chain").width(Len::Units(24.0)).height(Len::Units(72.0)).hangs((x, 0.0), (0.5, 1.0), (0.0, 20.0));
    let stone = |t: &str, c| column(vec![label(t).role(Role::Title).centered()]).look("stone").paint(c);
    let mut below = stone("Hangs from it", [70, 110, 220, 255]);
    below.kids.extend([chain(0.2), chain(0.8)]);
    let right = vec![stone("Chiselled", [200, 60, 50, 255]), below, head("Burnt, without a box"), list];
    row(vec![column(left).gap(6.0).width(Len::Fill(1.0)), column(right).gap(44.0).width(Len::Fill(1.1))]).gap(70.0).align(Align::Start, Align::Start).pad(60.0, 40.0).fill()
}

struct Looks(Plain);

impl Skin for Looks {
    fn theme(&self) -> &Theme {
        &self.0.theme
    }
    fn pictures(&self) -> Vec<(String, Image)> {
        self.0.pictures.clone()
    }
    fn go(&self, _: &str, _: &str) -> Go {
        Go::Cut
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("where to?")?;
    let number = |n: usize, usual: f32| args.get(n).and_then(|a| a.parse().ok()).unwrap_or(usual);
    let screen = Screen::new(number(2, 1920.0), number(3, 1080.0));
    let mut fonts = Fonts::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for (name, file) in [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf")] {
        fonts.add(name, std::fs::read(dir.join(file))?);
    }
    let looks = Looks(Plain::read(LOOKS, pictures())?);
    let mut ui = Ui::new(Rc::new(looks), fonts, screen);
    ui.hour = number(1, 12.0);
    ui.open(Page::new("looks", "own", "").with("main", Body::Own(Rc::new(|_| page()))));
    ui.join(0);
    ui.focus(0, "Free play", 0);
    // (the focus is shown to whoever uses a controller or keys)
    for phase in [Phase::Down, Phase::Up] {
        ui.take(0, &Out::Act(Act { context: Context::Menu, action: Action::Down, phase, amount: 1.0 }));
    }
    for n in 1..60 {
        ui.tick(n as f64 / 30.0);
        ui.paint(n as f64 / 30.0);
    }
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut r = Renderer::new(&gpu.device, format);
    for (pic, i) in ui.take_pictures() {
        r.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
    }
    let mut list = List::default();
    list.append(ui.paint(2.0).list);
    let size = (screen.w as u32, screen.h as u32);
    r.prepare(&gpu.device, &gpu.queue, size, &list, ui.fonts());
    render_to_png(&gpu, format, size, out.as_ref(), |view, _, _| {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let ground = wgpu::Color { r: 0.16, g: 0.11, b: 0.08, a: 1.0 };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("looks"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(ground), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        r.draw(&mut pass);
        drop(pass);
        gpu.queue.submit([enc.finish()]);
    })?;
    for p in ui.problems() {
        println!("{p}");
    }
    Ok(())
}
