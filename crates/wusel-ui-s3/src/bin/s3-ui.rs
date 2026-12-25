//! Shows pages of the interface with made-up data in a PNG file.
//!
//! ```text
//! WUSEL_DATA_S3=<folder> s3-ui --page NAME[,NAME...]|all|list --shot out.png
//!     [--people roman|egyptian|asian|amazon] [--players N]
//!     [--size 1024x768] [--scale N] [--seat desk|couch] [--split N]
//!     [--options vanilla|plus|all] [--language en] [--font FILE[:index]]
//!     [--keys] [--turn N] [--pointer X,Y] [--click X,Y] [--drag X,Y]
//!     [--press LETTERS] [--type TEXT]
//! ```
//! Several names put several views beside each other, `all` all of them, each
//! as large as `--size` says; `--split` divides one screen of that size.
//! `--drag` holds the left button from `--pointer` to there, `--press` presses
//! the keys with these letters, `--type` writes to the other players.
//! `--font` is needed for Korean and Japanese.

use anyhow::{Context, Result, bail};
use std::{path::PathBuf, sync::Arc};
use wusel_formats_s3::contents::People;
use wusel_gpu::{Gpu, shot};
use wusel_players::fingers;
use wusel_ui_s3::{
    Options, Seat, Ui,
    art::Art,
    demo::{Demo, scenes},
    gpu::Renderer,
    input::{Button, Event, Key, Way},
    look::Fonts,
    pages::Page,
    words::Language,
};

struct Args {
    pages: String,
    people: People,
    players: u8,
    size: (u32, u32),
    scale: Option<u32>,
    shot: PathBuf,
    seat: Seat,
    options: Options,
    language: Language,
    font: Option<String>,
    keys: bool,
    turn: usize,
    pointer: Option<(f32, f32)>,
    click: bool,
    drag: Option<(u32, u32)>,
    press: String,
    typed: String,
    split: Option<u32>,
    /// So wide are the buttons for fingers, in the interface's pixels; 0: none.
    fingers: i32,
}

/// All buttons for fingers beside each other, one pressed and one switched on.
fn all_fingers(side: i32) -> Vec<fingers::Button> {
    let one = |(n, symbol): (i32, fingers::Symbol)| {
        let at = [200 + n * (side + side / 8), 60, side, side];
        fingers::Button { key: fingers::Key::Zoom, symbol, at, held: n == 4, lit: n == 2, name: format!("{symbol:?}") }
    };
    (0..).zip(fingers::Symbol::ALL).map(one).collect()
}

fn args() -> Result<Args> {
    let mut a = Args {
        pages: "resources".into(),
        people: People::Roman,
        players: 4,
        size: (1024, 768),
        scale: None,
        shot: "s3-ui.png".into(),
        seat: Seat::Desk,
        options: Options::vanilla(),
        language: Language::English,
        font: None,
        keys: false,
        turn: 0,
        pointer: None,
        click: false,
        drag: None,
        press: String::new(),
        typed: String::new(),
        split: None,
        fingers: 0,
    };
    let mut args = std::env::args().skip(1);
    while let Some(name) = args.next() {
        if name == "--keys" {
            a.keys = true;
            continue;
        }
        let v = args.next().with_context(|| format!("{name} needs a value"))?;
        let pair = |v: &str, by: char| -> Result<(u32, u32)> {
            let (x, y) = v.split_once(by).context("two numbers expected")?;
            Ok((x.parse()?, y.parse()?))
        };
        match name.as_str() {
            "--page" => a.pages = v,
            "--players" => a.players = v.parse()?,
            "--size" => a.size = pair(&v, 'x')?,
            "--scale" => a.scale = Some(v.parse()?),
            "--shot" => a.shot = v.into(),
            "--font" => a.font = Some(v),
            "--drag" => a.drag = Some(pair(&v, ',')?),
            "--press" => a.press = v,
            "--type" => a.typed = v,
            "--fingers" => a.fingers = v.parse()?,
            "--split" => a.split = Some(v.parse::<u32>()?.clamp(1, 12)),
            "--turn" => a.turn = v.parse()?,
            "--pointer" | "--click" => {
                a.pointer = pair(&v, ',').map(|(x, y)| Some((x as f32, y as f32)))?;
                a.click = name == "--click";
            }
            "--seat" => a.seat = if v == "couch" { Seat::Couch } else { Seat::Desk },
            "--people" => {
                a.people = match v.as_str() {
                    "roman" => People::Roman,
                    "egyptian" => People::Egyptian,
                    "asian" => People::Asian,
                    "amazon" => People::Amazon,
                    _ => bail!("people: roman, egyptian, asian or amazon"),
                }
            }
            "--options" => {
                a.options = match v.as_str() {
                    "vanilla" => Options::vanilla(),
                    "plus" => Options::plus(),
                    "all" => Options::all(),
                    _ => bail!("options: vanilla, plus or all"),
                }
            }
            "--language" => {
                let codes = ["de", "en", "it", "fr", "pl", "es", "ko", "ja"];
                let at = codes.iter().position(|c| *c == v).with_context(|| format!("language: one of {codes:?}"))?;
                a.language = Language::ALL[at];
            }
            _ => bail!("unknown argument {name}"),
        }
    }
    Ok(a)
}

/// A game that shows the page `name`, and the interface with it open.
fn view(a: &Args, look: &Arc<wusel_ui_s3::look::Look>, name: &str, size: (u32, u32)) -> Result<(Demo, Ui)> {
    let all = scenes();
    let found = all.iter().find(|s| s.0 == name || name.is_empty());
    let (_, page, selection) = *found.with_context(|| format!("no page {name}; try --page list"))?;
    let mut demo = Demo::new(a.people, a.players);
    demo.has_targets = a.options == Options::all();
    let mut ui = Ui::new(look.clone(), a.options, size.0, size.1, a.seat);
    ui.resize(size.0, size.1, a.seat, a.scale);
    ui.show_pointer = a.pointer.is_some();
    if a.fingers > 0 {
        ui.fingers = all_fingers(a.fingers);
    }
    ui.tick(&demo, 1);
    if page == Page::End {
        demo.finish();
    }
    demo.select(selection);
    ui.tick(&demo, 1);
    match page {
        Page::End => {}
        _ if name.is_empty() => {}
        Page::Message => ui.show_message(2),
        _ if ui.page() != Some(page) => ui.show(page),
        _ => {}
    }
    for _ in 0..a.turn {
        ui.event(&demo, Event::Key(Key::Next));
    }
    let mut events = Vec::new();
    if let Some((x, y)) = a.pointer {
        events.push(Event::Moved { x, y });
    }
    if a.click {
        events.extend([Event::Pressed(Button::Left), Event::Released(Button::Left)]);
    }
    if let Some((x, y)) = a.drag {
        events.extend([Event::Pressed(Button::Left), Event::Moved { x: x as f32, y: y as f32 }]);
    }
    if a.keys {
        if !ui.wants_keys() {
            events.push(Event::Key(Key::Bar));
        }
        events.extend([Event::Focus(Way::Down); 2]);
    }
    events.extend(a.press.chars().map(Event::Letter));
    if !a.typed.is_empty() && !ui.is_typing() {
        events.push(Event::Key(Key::ChatAll));
    }
    events.extend(a.typed.chars().map(Event::Letter));
    for e in events {
        for action in ui.event(&demo, e).actions {
            println!("{action:?}");
            demo.apply(&action);
        }
    }
    ui.tick(&demo, 2);
    Ok((demo, ui))
}

fn main() -> Result<()> {
    let a = args()?;
    let names: Vec<&str> = scenes().iter().map(|s| s.0).collect();
    if a.pages == "list" {
        names.iter().for_each(|n| println!("{n}"));
        return Ok(());
    }
    let pages: Vec<&str> = if a.pages == "all" { names } else { a.pages.split(',').collect() };
    let root = std::env::var_os("WUSEL_DATA_S3").context("WUSEL_DATA_S3 is not set")?;
    let art = Art::open(&PathBuf::from(root))?;
    let fonts = match &a.font {
        Some(font) => {
            let (file, index) = font.rsplit_once(':').unwrap_or((font, "0"));
            let data = std::fs::read(file).with_context(|| format!("cannot read {file}"))?;
            Arc::new(Fonts::with(&[(&data, index.parse()?)]))
        }
        None => Fonts::built_in(),
    };
    let look = Arc::new(art.look(a.language, fonts.clone())?);
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(&gpu.device, format, art, fonts);

    let count = a.split.unwrap_or(pages.len() as u32);
    let (columns, rows) = grid(count);
    let (one, whole) = match a.split {
        Some(_) => ((a.size.0 / columns, a.size.1 / rows), a.size),
        None => (a.size, (a.size.0 * columns, a.size.1 * rows)),
    };
    renderer.begin();
    for i in 0..count {
        let (demo, ui) = view(&a, &look, pages[i as usize % pages.len()], one)?;
        let origin = (i % columns * one.0, i / columns * one.1);
        renderer.add(&gpu.device, &gpu.queue, &ui.paint(&demo), origin, ui.scale());
        renderer.add(&gpu.device, &gpu.queue, &ui.paint_pointer(), origin, 1);
    }
    renderer.prepare(&gpu.device, &gpu.queue, whole.0, whole.1);
    shot::render_to_png(&gpu, format, whole, &a.shot, |view, _, _| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("s3-ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        // Something like grass, in place of the world.
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.06, g: 0.13, b: 0.03, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            renderer.draw(&mut pass);
        }
        gpu.queue.submit([encoder.finish()]);
    })?;
    println!("{}", a.shot.display());
    Ok(())
}

/// Columns and rows for a number of views.
fn grid(n: u32) -> (u32, u32) {
    match n {
        1 => (1, 1),
        2 => (2, 1),
        3 | 4 => (2, 2),
        5 | 6 => (3, 2),
        7..=9 => (3, 3),
        10..=12 => (4, 3),
        n => (n.div_ceil(4).max(6), n.div_ceil(n.div_ceil(4).max(6))),
    }
}
