//! Shows windows of the interface with made-up data in a PNG file.
//!
//! ```text
//! WUSEL_DATA_S2=<folder> s2-ui --window NAME|all|list --shot out.png
//!     [--size 1024x768] [--scale N] [--seat desk|couch] [--options vanilla|plus|all]
//!     [--language en|de|fr] [--keys] [--page N] [--pointer X,Y]
//!     [--type TEXT] [--split N] [--players N] [--addons] [--nation romans|vikings|japanese|africans]
//! ```
//! Several names separated by commas open several windows. `all` writes one
//! file for every window, with the window's name before the ending.

use anyhow::{Context, Result, bail};
use std::{path::PathBuf, sync::Arc};
use wusel_formats_s2::terrain::Landscape;
use wusel_gpu::{Gpu, shot};
use wusel_players::fingers;
use wusel_ui_s2::{
    Options, Seat, Ui,
    art::Art,
    demo::Demo,
    game::Nation,
    gpu::Renderer,
    input::{Event, Key},
    window::Window,
    words::Language,
};

struct Args {
    windows: String,
    size: (u32, u32),
    scale: Option<u32>,
    shot: PathBuf,
    seat: Seat,
    options: Options,
    language: Language,
    keys: bool,
    page: usize,
    pointer: Option<(f32, f32)>,
    /// Letters typed into the window.
    typed: String,
    /// Shows this many views in a grid, each with the next window.
    split: u32,
    /// The demo has four; more are computer players.
    players: usize,
    /// Everything the addons bring.
    addons: bool,
    nation: Nation,
    /// So wide are the buttons for fingers, in the interface's pixels; 0: none.
    fingers: i32,
}

/// All buttons for fingers beside each other, one pressed and one switched on.
fn all_fingers(side: i32) -> Vec<fingers::Button> {
    let one = |(n, symbol): (i32, fingers::Symbol)| {
        let at = [20 + n * (side + side / 8), 60, side, side];
        fingers::Button { key: fingers::Key::Zoom, symbol, at, held: n == 4, lit: n == 2, name: format!("{symbol:?}") }
    };
    (0..).zip(fingers::Symbol::ALL).map(one).collect()
}

fn args() -> Result<Args> {
    let mut a = Args {
        windows: "main".into(),
        size: (1024, 768),
        scale: None,
        shot: "s2-ui.png".into(),
        seat: Seat::Desk,
        options: Options::vanilla(),
        language: Language::English,
        keys: false,
        page: 0,
        pointer: None,
        typed: String::new(),
        split: 1,
        players: 4,
        addons: false,
        nation: Nation::Romans,
        fingers: 0,
    };
    let mut args = std::env::args().skip(1);
    while let Some(name) = args.next() {
        if name == "--keys" || name == "--addons" {
            (a.keys, a.addons) = (a.keys || name == "--keys", a.addons || name == "--addons");
            continue;
        }
        let v = args.next().with_context(|| format!("{name} needs a value"))?;
        let pair = |v: &str, by: char| -> Result<(u32, u32)> {
            let (x, y) = v.split_once(by).context("two numbers expected")?;
            Ok((x.parse()?, y.parse()?))
        };
        match name.as_str() {
            "--window" => a.windows = v,
            "--size" => a.size = pair(&v, 'x')?,
            "--scale" => a.scale = Some(v.parse()?),
            "--shot" => a.shot = v.into(),
            "--type" => a.typed = v,
            "--fingers" => a.fingers = v.parse()?,
            "--split" => a.split = v.parse::<u32>()?.clamp(1, 12),
            "--page" => a.page = v.parse()?,
            "--players" => a.players = v.parse()?,
            "--pointer" => a.pointer = pair(&v, ',').map(|(x, y)| Some((x as f32, y as f32)))?,
            "--nation" => {
                let all = [
                    ("romans", Nation::Romans),
                    ("vikings", Nation::Vikings),
                    ("japanese", Nation::Japanese),
                    ("africans", Nation::Africans),
                ];
                a.nation = all.into_iter().find(|n| n.0 == v).context("no such nation")?.1;
            }
            "--seat" => a.seat = if v == "couch" { Seat::Couch } else { Seat::Desk },
            "--options" => {
                a.options = match v.as_str() {
                    "vanilla" => Options::vanilla(),
                    "plus" => Options::plus(),
                    "all" => Options::all(),
                    _ => bail!("options: vanilla, plus or all"),
                }
            }
            "--language" => {
                a.language = match v.as_str() {
                    "en" => Language::English,
                    "de" => Language::German,
                    "fr" => Language::French,
                    _ => bail!("language: en, de or fr"),
                }
            }
            _ => bail!("unknown argument {name}"),
        }
    }
    Ok(a)
}

fn main() -> Result<()> {
    let a = args()?;
    let all = Demo::windows();
    if a.windows == "list" {
        all.iter().for_each(|w| println!("{}", w.0));
        return Ok(());
    }
    let find = |name: &str| -> Result<Window> {
        let found = all.iter().find(|w| w.0 == name);
        Ok(found.with_context(|| format!("no window {name}; try --window list"))?.1)
    };
    let root = std::env::var_os("WUSEL_DATA_S2").context("WUSEL_DATA_S2 is not set")?;
    let root = std::env::split_paths(&root).next().context("WUSEL_DATA_S2 is empty")?;
    let art = Art::open(&root, Landscape::Greenland, &Nation::ALL)?;
    let look = Arc::new(art.look(&root, a.language));
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(&gpu.device, format, Box::new(art));
    let mut demo = if a.addons { Demo::with_addons() } else { Demo::new() };
    demo.nation = a.nation;
    demo.crowd(a.players);

    // One view for every picture, or several beside each other.
    let mut shots: Vec<(PathBuf, Vec<Vec<Window>>)> = Vec::new();
    if a.windows == "all" {
        for (name, window) in &all {
            let end = a.shot.extension().unwrap_or_default().to_string_lossy().to_string();
            shots.push((a.shot.with_extension(format!("{name}.{end}")), vec![vec![*window]]));
        }
    } else {
        let windows = a.windows.split(',').map(find).collect::<Result<Vec<_>>>()?;
        let views = if a.split > 1 {
            (0..a.split as usize).map(|i| vec![windows[i % windows.len()]]).collect()
        } else {
            vec![windows]
        };
        shots.push((a.shot.clone(), views));
    }
    for (path, views) in shots {
        let (columns, rows) = grid(views.len() as u32);
        let (w, h) = (a.size.0 / columns, a.size.1 / rows);
        renderer.begin();
        for (i, windows) in views.iter().enumerate() {
            let mut ui = Ui::new(look.clone(), a.options, w, h, a.seat);
            ui.resize(w, h, a.seat, a.scale);
            ui.border = views.len() == 1;
            ui.show_pointer = a.pointer.is_some();
            ui.tick(&demo, 1);
            if a.fingers > 0 {
                ui.fingers = all_fingers(a.fingers);
            }
            for w in windows {
                ui.open(&demo, *w);
            }
            if let Some((x, y)) = a.pointer {
                ui.event(&demo, Event::Moved { x, y });
            }
            for _ in 0..a.page {
                ui.event(&demo, Event::Key(Key::Next));
            }
            for c in a.typed.chars() {
                ui.event(&demo, Event::Letter(c));
            }
            if a.keys {
                ui.event(&demo, Event::Focus(wusel_ui_s2::input::Way::Down));
            }
            let i = i as u32;
            let origin = (i % columns * w, i / columns * h);
            renderer.add(&gpu.device, &gpu.queue, &ui.paint(&demo), origin, ui.scale());
        }
        renderer.prepare(&gpu.device, &gpu.queue, a.size.0, a.size.1);
        shot::render_to_png(&gpu, format, a.size, &path, |view, _, _| {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("s2-ui"),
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
                for n in 0..renderer.layers() {
                    renderer.draw(&mut pass, n);
                }
            }
            gpu.queue.submit([encoder.finish()]);
        })?;
        println!("{}", path.display());
    }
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
        _ => (4, 3),
    }
}
