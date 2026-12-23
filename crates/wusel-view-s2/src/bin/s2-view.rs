// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a map of The Settlers II into a PNG file, with a settlement that has
//! everything the view can draw.
//!
//! ```text
//! s2-view --map MAPS/MISS200.WLD --shot out.png [--size 1920x1080] [--zoom 1]
//!         [--center X,Y] [--time MS] [options]
//! ```
//!
//! The game's folder comes from `WUSEL_DATA_S2` or `--data`; the map file is
//! looked up there first. X,Y is a node.
//!
//! - `--plain`: only the map, no settlement
//! - `--own`: a smaller one that shows our own buildings among the Romans'
//! - `--corner X,Y`: the settlement's upper left corner, else it is centred
//! - `--smooth`: blend enlarged pixels
//! - `--fog`: fog around the centre
//! - `--minimap FILE`: writes the small map too
//! - `--pick X,Y`: tells what is at a pixel of the picture
//! - `--bench N`: measures N frames

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::time::Instant;
use wusel_formats_s2::content::Nation;
use wusel_formats_s2::map::Map;
use wusel_gpu::{Camera, Gpu};
use wusel_view_s2::look::Looks;
use wusel_view_s2::s2look::S2Look;
use wusel_view_s2::scene::Fog;
use wusel_view_s2::{demo, minimap, view};

struct Options {
    data: PathBuf,
    map: String,
    shot: Option<PathBuf>,
    minimap: Option<PathBuf>,
    size: (u32, u32),
    zoom: f32,
    center: Option<(f32, f32)>,
    time: u32,
    plain: bool,
    own: bool,
    corner: Option<(i32, i32)>,
    smooth: bool,
    fog: bool,
    pick: Option<(f32, f32)>,
    bench: u32,
}

fn pair<T: std::str::FromStr>(text: &str, by: char) -> Result<(T, T)> {
    let both = text.split_once(by).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    both.with_context(|| format!("not two numbers: {text}"))
}

fn options() -> Result<Options> {
    let mut o = Options {
        data: std::env::var_os("WUSEL_DATA_S2")
            .and_then(|v| std::env::split_paths(&v).next())
            .unwrap_or_default(),
        map: String::new(),
        shot: None,
        minimap: None,
        size: (1920, 1080),
        zoom: 1.0,
        center: None,
        time: 0,
        plain: false,
        own: false,
        corner: None,
        smooth: false,
        fog: false,
        pick: None,
        bench: 0,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--data" => o.data = value()?.into(),
            "--map" => o.map = value()?,
            "--shot" => o.shot = Some(value()?.into()),
            "--minimap" => o.minimap = Some(value()?.into()),
            "--size" => o.size = pair(&value()?, 'x')?,
            "--zoom" => o.zoom = value()?.parse()?,
            "--center" => o.center = Some(pair(&value()?, ',')?),
            "--time" => o.time = value()?.parse()?,
            "--plain" => o.plain = true,
            "--own" => o.own = true,
            "--corner" => o.corner = Some(pair(&value()?, ',')?),
            "--smooth" => o.smooth = true,
            "--fog" => o.fog = true,
            "--pick" => o.pick = Some(pair(&value()?, ',')?),
            "--bench" => o.bench = value()?.parse()?,
            _ => bail!("unknown option {arg}"),
        }
    }
    if o.map.is_empty() {
        bail!("--map FILE is missing");
    }
    Ok(o)
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

fn main() -> Result<()> {
    let o = options()?;
    let path = wusel_formats_s2::resolve(&o.data, &o.map);
    let path = if path.exists() { path } else { o.map.clone().into() };
    let map = Map::open(&path).with_context(|| path.display().to_string())?;
    let landscape = map.landscape()?;
    let start = Instant::now();
    let look = S2Look::open(&o.data, landscape)?;
    println!("{}: {landscape:?}, graphics read in {:?}", map.header.title, start.elapsed());
    let mut scene = demo::from_map(&map, o.time)?;
    let (width, height) = (scene.land.width as i32, scene.land.height as i32);
    let centred = ((width - demo::WIDTH as i32) / 2, (height - demo::HEIGHT as i32) / 2);
    let corner = o.corner.unwrap_or(centred);
    if !o.plain {
        // Blue, red, yellow, green.
        let players = [(0, 0), (1, 2), (2, 1), (3, 5)];
        let players = players.map(|(n, color)| look.player(Nation::ALL[n], color));
        let build = if o.own { demo::quarter } else { demo::settle };
        build(&mut scene, players, corner.0, corner.1);
    }
    let (cx, cy) = o.center.unwrap_or((width as f32 / 2.0, height as f32 / 2.0));
    let camera = Camera { center: [cx * 56.0, cy * 28.0], zoom: o.zoom };
    if o.fog {
        for y in 0..scene.land.height {
            for x in 0..scene.land.width {
                let (dx, dy) = ((x as f32 - cx) * 2.0, y as f32 - cy);
                let i = scene.land.index(x, y);
                scene.land.fog[i] = match (dx * dx + dy * dy).sqrt() {
                    0.0..10.0 => Fog::Visible,
                    10.0..18.0 => Fog::Seen,
                    _ => Fog::Unseen,
                };
            }
        }
    }

    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = view::View::new(&gpu, format, Looks::new(vec![Box::new(look)]))?;
    view.smooth = o.smooth;
    if let Some(shot) = &o.shot {
        wusel_gpu::shot::render_to_png(&gpu, format, o.size, shot, |target, w, h| {
            view.draw(&gpu, target, (w, h), &scene, &camera);
        })?;
        let (pictures, memory) = view.statistics();
        println!("{}: {pictures} pictures, atlas of {} MB", shot.display(), memory >> 20);
    }
    if let Some((x, y)) = o.pick {
        view.prepare(&gpu, o.size, &scene, &camera);
        let thing = view.pick([x, y]).map(|t| scene.things[t]);
        let node = view::pick_node(&scene.land, &camera, o.size, [x, y]);
        println!("node {node:?}, {thing:?}");
    }
    if let Some(path) = &o.minimap {
        let picture = minimap::draw(&scene, view.ground(), minimap::Layers::default());
        write_png(path, width as u32 * 2, height as u32, &picture)?;
    }
    if o.bench > 0 {
        bench(&gpu, &mut view, &mut scene, camera, format, &o)?;
    }
    Ok(())
}

/// Scrolls over the map and measures, with waiting for the graphics card after
/// every frame.
fn bench(
    gpu: &Gpu,
    view: &mut view::View,
    scene: &mut wusel_view_s2::scene::Scene,
    mut camera: Camera,
    format: wgpu::TextureFormat,
    o: &Options,
) -> Result<()> {
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d { width: o.size.0, height: o.size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = target.create_view(&Default::default());
    let (mut cpu, mut all) = (Vec::new(), Vec::new());
    for i in 0..o.bench + 10 {
        let start = Instant::now();
        view.draw(gpu, &target, o.size, scene, &camera);
        let submitted = start.elapsed();
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        // The first frames load pictures.
        if i >= 10 {
            cpu.push(submitted);
            all.push(start.elapsed());
        }
        scene.time += 16;
        camera.center[0] += 9.0;
        camera.center[1] += 5.0;
    }
    cpu.sort();
    all.sort();
    let at = |v: &[std::time::Duration], part: usize| v[v.len() * part / 100];
    println!(
        "{} on {}x{} zoom {}: processor {:?} (95 %: {:?}), with graphics card {:?} (95 %: {:?})",
        gpu.name,
        o.size.0,
        o.size.1,
        o.zoom,
        at(&cpu, 50),
        at(&cpu, 95),
        at(&all, 50),
        at(&all, 95),
    );
    Ok(())
}
