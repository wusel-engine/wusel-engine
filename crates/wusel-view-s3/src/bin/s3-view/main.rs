// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a map of The Settlers III, or everything there is, into a PNG.

mod gallery;

use anyhow::{Context, Result, bail};
use std::{path::PathBuf, time::Instant};
use wusel_formats_s3::{contents::Landscape, map::MapFile};
use wusel_gpu::{Camera, Gpu};
use wusel_view_s3::{
    SceneData, View, from_map, look::Looks, look_at, minimap, s3look::S3Look, scene,
};

const HELP: &str = "\
s3-view [options] --shot OUT.png
  --data DIR         the installation (else WUSEL_DATA_S3)
  --map FILE         a map; instead of it:
  --gallery WHAT     buildings, construction, settlers, work, goods, nature, ships, marks, machines
  --people NAME      for galleries: roman, egyptian, asian, amazon
  --center X,Y       point of the map in the middle of the picture
  --zoom Z           1 = original size
  --size WxH         size of the picture
  --time MS          game time
  --fog X,Y,R        only this circle is visible, a larger one was seen before
  --select           marks the settlers and the building in the middle
  --minimap          the small map instead
  --bench N          draws N frames while scrolling and prints how long they take
";

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

struct Options {
    data: Option<PathBuf>,
    map: Option<PathBuf>,
    gallery: Option<String>,
    people: String,
    center: Option<(i32, i32)>,
    zoom: f32,
    size: (u32, u32),
    time: u64,
    shot: Option<PathBuf>,
    fog: Option<(i32, i32, f32)>,
    select: bool,
    minimap: bool,
    bench: u32,
}

fn numbers<const N: usize>(text: &str, separator: char) -> Result<[f32; N]> {
    let list: Vec<f32> = text
        .split(separator)
        .map(|n| n.trim().parse().with_context(|| format!("{n:?} is not a number")))
        .collect::<Result<_>>()?;
    list.try_into().ok().with_context(|| format!("{N} numbers expected instead of {text:?}"))
}

fn options() -> Result<Option<Options>> {
    let mut o = Options {
        data: std::env::var_os(wusel_formats_s3::DATA_VARIABLE).map(PathBuf::from),
        map: None,
        gallery: None,
        people: "roman".into(),
        center: None,
        zoom: 1.0,
        size: (1280, 720),
        time: 0,
        shot: None,
        fog: None,
        select: false,
        minimap: false,
        bench: 0,
    };
    let mut args = std::env::args().skip(1);
    while let Some(name) = args.next() {
        let mut value = || args.next().with_context(|| format!("{name} needs a value"));
        match name.as_str() {
            "--data" => o.data = Some(value()?.into()),
            "--map" => o.map = Some(value()?.into()),
            "--gallery" => o.gallery = Some(value()?),
            "--people" => o.people = value()?,
            "--center" => {
                let [x, y] = numbers(&value()?, ',')?;
                o.center = Some((x as i32, y as i32));
            }
            "--zoom" => [o.zoom] = numbers(&value()?, ',')?,
            "--size" => {
                let [w, h] = numbers(&value()?, 'x')?;
                o.size = ((w as u32).clamp(1, 8192), (h as u32).clamp(1, 8192));
            }
            "--time" => o.time = value()?.parse()?,
            "--shot" => o.shot = Some(value()?.into()),
            "--fog" => {
                let [x, y, r] = numbers(&value()?, ',')?;
                o.fog = Some((x as i32, y as i32, r));
            }
            "--select" => o.select = true,
            "--minimap" => o.minimap = true,
            "--bench" => o.bench = value()?.parse()?,
            "--help" | "-h" => return Ok(None),
            other => bail!("unknown option {other}\n{HELP}"),
        }
    }
    Ok(Some(o))
}

fn main() -> Result<()> {
    let Some(o) = options()? else {
        print!("{HELP}");
        return Ok(());
    };
    let (mut scene, middle) = match (&o.map, &o.gallery) {
        (Some(map), _) => {
            let map = MapFile::open(map).with_context(|| format!("{}", map.display()))?;
            let scene = from_map::scene(&map)?;
            // the first player's start, else the middle
            let start = map.players().ok().and_then(|p| Some((p.first()?.start_x, p.first()?.start_y)));
            let half = (scene.land.width / 2, scene.land.height / 2);
            let (x, y) = start.filter(|s| *s != (0, 0)).unwrap_or(half);
            (scene, (x as i32, y as i32))
        }
        (None, Some(what)) => gallery::scene(what, &o.people)?,
        (None, None) => bail!("--map or --gallery is needed\n{HELP}"),
    };
    scene.time = o.time;
    if let Some((x, y, radius)) = o.fog {
        fog(&mut scene, x, y, radius);
    }
    let (x, y) = o.center.unwrap_or(middle);
    let camera = look_at(&scene, x, y, o.zoom);
    if o.select {
        select(&mut scene, &camera, o.size);
    }
    if o.minimap {
        return small_map(&scene, &camera, &o);
    }
    let data = o.data.as_deref().context("WUSEL_DATA_S3 or --data is needed")?;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let start = Instant::now();
    let looks = Looks::new(vec![Box::new(S3Look::open(data)?)]);
    let mut view = View::new(&gpu.device, &gpu.queue, FORMAT, looks)?;
    println!("look ready in {:.0} ms", start.elapsed().as_secs_f32() * 1000.0);
    if o.bench > 0 {
        bench(&gpu, &mut view, &mut scene, camera, &o);
    }
    if let Some(path) = &o.shot {
        view.prepare(&gpu.device, &gpu.queue, &scene, camera, o.size);
        wusel_gpu::shot::render_to_png(&gpu, FORMAT, o.size, path, |target, _, _| {
            draw(&gpu, &view, target);
        })?;
        println!("{} {:?}", path.display(), view.statistics());
    }
    Ok(())
}

fn draw(gpu: &Gpu, view: &View, target: &wgpu::TextureView) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("view"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        view.draw(&mut pass);
    }
    gpu.queue.submit([encoder.finish()]);
}

/// A circle that is visible, with a soft edge, inside one seen earlier.
fn fog(scene: &mut SceneData, cx: i32, cy: i32, radius: f32) {
    let land = &mut scene.land;
    let edge = |distance: f32, radius: f32| ((radius - distance) / 5.0).clamp(0.0, 1.0);
    land.fog = (0..land.height as i32)
        .flat_map(|y| (0..land.width as i32).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (dx, dy) = ((x - cx) as f32, (y - cy) as f32);
            let distance = (dx * dx + dy * dy - dx * dy).sqrt();
            let seen = edge(distance, radius * 1.4) * scene::EXPLORED as f32;
            let visible = edge(distance, radius) * (scene::VISIBLE - scene::EXPLORED) as f32;
            (seen + visible) as u8
        })
        .collect();
    land.version += 1;
}

fn select(scene: &mut SceneData, camera: &Camera, size: (u32, u32)) {
    let highest = 255.0 * scene.land.height_step;
    let third = (size.0 / 3, size.1 / 3);
    let near = |x: u16, y: u16| {
        let [px, py] = scene.land.heights().place(x as i32, y as i32);
        let [dx, dy] = [px - camera.center[0], py - camera.center[1]].map(|d| d.abs() * camera.zoom);
        dx < third.0 as f32 / 2.0 && dy < third.1 as f32 / 2.0
    };
    let visible = View::visible(camera, size, highest, scene.land.rows);
    for (i, s) in scene.settlers.iter_mut().enumerate() {
        s.selected = visible.contains(s.x as i32, s.y as i32) && near(s.x, s.y);
        s.health = 1.0 - (i % 8) as f32 / 8.0;
    }
    if let Some(b) = scene.buildings.iter_mut().find(|b| near(b.x, b.y)) {
        b.selected = true;
        scene.marks.work_area = Some((b.x, b.y, 16.0));
    }
    let [w, h] = [size.0 as f32, size.1 as f32];
    scene.marks.selection = Some([[w / 3.0, h / 3.0], [w * 2.0 / 3.0, h * 2.0 / 3.0]]);
}

fn small_map(scene: &SceneData, camera: &Camera, o: &Options) -> Result<()> {
    let start = Instant::now();
    let options = minimap::Options { viewer: 0, ..Default::default() };
    let mut map = minimap::draw(scene, options, o.size.0, o.size.1);
    println!("small map in {:.1} ms", start.elapsed().as_secs_f32() * 1000.0);
    let [x, y] = camera.center;
    let half = [1920.0 / 2.0 / o.zoom, 1080.0 / 2.0 / o.zoom];
    let area = [x - half[0], y - half[1], x + half[0], y + half[1]];
    minimap::draw_frame(&mut map, minimap::frame(&scene.land, area, o.size.0, o.size.1));
    let Some(path) = &o.shot else { return Ok(()) };
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut png = png::Encoder::new(file, map.width, map.height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(&map.rgba)?;
    Ok(())
}

/// Scrolls over the map and measures: preparing on the processor, and the
/// whole frame until the graphics card is done. The land changes all the time,
/// as in a match: paths appear and the fog moves.
fn bench(gpu: &Gpu, view: &mut View, scene: &mut SceneData, camera: Camera, o: &Options) {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d { width: o.size.0, height: o.size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = texture.create_view(&Default::default());
    let (mut prepare, mut whole) = (Vec::new(), Vec::new());
    let mut most = view.statistics();
    for i in 0..o.bench {
        scene.time += 16;
        let land = &mut scene.land;
        for n in 0..20 {
            let place = (i as usize * 20 + n) * 7919 % land.landscape.len();
            if land.landscape[place] == Landscape::Grass {
                land.landscape[place] = Landscape::Road;
            }
        }
        land.fog.resize(land.landscape.len(), scene::VISIBLE);
        for n in 0..500 {
            let place = (i as usize * 500 + n) % land.fog.len();
            land.fog[place] = scene::EXPLORED;
        }
        land.version += 1;
        let turn = i as f32 * 0.02;
        let center = [
            camera.center[0] + turn.sin() * 1500.0,
            camera.center[1] + (turn * 0.7).sin() * 800.0,
        ];
        let start = Instant::now();
        view.prepare(&gpu.device, &gpu.queue, scene, Camera { center, ..camera }, o.size);
        prepare.push(start.elapsed().as_secs_f32() * 1000.0);
        draw(gpu, view, &target);
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        whole.push(start.elapsed().as_secs_f32() * 1000.0);
        let now = view.statistics();
        most.sprites = most.sprites.max(now.sprites);
        most.pictures = now.pictures;
        most.chunks = most.chunks.max(now.chunks);
        most.all_chunks = now.all_chunks;
    }
    let line = |name: &str, mut times: Vec<f32>| {
        let first = times[0];
        times.sort_by(f32::total_cmp);
        let at = |part: f32| times[((times.len() - 1) as f32 * part) as usize];
        println!(
            "{name}: first {first:.1} ms, median {:.2} ms, 99 % below {:.2} ms, worst {:.2} ms",
            at(0.5),
            at(0.99),
            at(1.0)
        );
    };
    println!("{} frames of {}x{} on {}", o.bench, o.size.0, o.size.1, gpu.name);
    line("prepare", prepare);
    line("whole frame", whole);
    println!("at most {most:?}");
}
