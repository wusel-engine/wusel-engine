// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a map or a saved match of Widelands into a PNG.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_formats_wl::map::Map;
use wusel_formats_wl::{Files, Options, load};
use wusel_gpu::shot::render_to_png;
use wusel_gpu::{Camera, Gpu};
use wusel_view_wl::{minimap, Eyes, View};
use wusel_wl::{Seat, State};

const HELP: &str = "wl-view <data folder> <map folder, .wmf file or saved state> [options]

  --out FILE        out.png
  --size WxH        1600x900
  --zoom Z          1
  --center X,Y      node in the middle; else the first player's start
  --player N        what this one sees (0: everything)
  --minutes N       let time pass first
  --tribe NAME      for maps: who starts there
  --places          show where one can build
  --soldiers        show health and levels
  --map FILE.png    the small map as well
";

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

fn main() -> Result<()> {
    let mut words = std::env::args().skip(1);
    let mut plain = Vec::new();
    let (mut out, mut size, mut zoom, mut center) = (PathBuf::from("out.png"), (1600, 900), 1.0f32, None);
    let (mut player, mut minutes, mut tribe) = (0u8, 0u32, "barbarians".to_string());
    let mut small: Option<PathBuf> = None;
    let mut show = wusel_view_wl::eyes::Show::default();
    while let Some(w) = words.next() {
        let mut value = || words.next().with_context(|| format!("{w} needs a value"));
        let pair = |v: String, by: char| -> Result<(u32, u32)> {
            let (a, b) = v.split_once(by).context("two numbers")?;
            Ok((a.parse()?, b.parse()?))
        };
        match w.as_str() {
            "--out" => out = value()?.into(),
            "--size" => size = pair(value()?, 'x')?,
            "--zoom" => zoom = value()?.parse()?,
            "--center" => center = Some(pair(value()?, ',')?),
            "--player" => player = value()?.parse()?,
            "--minutes" => minutes = value()?.parse()?,
            "--tribe" => tribe = value()?,
            "--map" => small = Some(value()?.into()),
            "--places" => show.places = true,
            "--soldiers" => show.soldiers = true,
            "--help" | "-h" => {
                print!("{HELP}");
                return Ok(());
            }
            _ => plain.push(w),
        }
    }
    let [folder, what] = &plain[..] else { bail!("{HELP}") };
    let mut files = Files::new();
    files.mount("", folder.as_ref())?;
    let data = Arc::new(load(&files, &[], &Options::default())?);
    let mut state = if what.ends_with(".wl") {
        State::load(&std::fs::read(what)?, data.clone()).map_err(anyhow::Error::msg)?
    } else {
        let mut map = Files::new();
        map.mount("map", what.as_ref())?;
        let map = Map::read(&map, "map")?;
        let t = data.tribes.iter().position(|t| t.name == tribe).context("no such tribe")?;
        let start = data.tribes[t].starting_conditions.iter().position(|c| c.script.contains("headquarters")).unwrap_or(0);
        let seat = Seat { tribe: t as u16, start: start as u16, team: 0 };
        State::new(data.clone(), &map, &vec![Some(seat); map.info.players.len()], 1).map_err(anyhow::Error::msg)?
    };
    for _ in 0..minutes * 60_000 / wusel_wl::STEP_MS {
        state.step();
    }
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = View::new(&gpu, format, Arc::new(files), &state, &[])?;
    view.patient = true;
    let mut eyes = Eyes::new(&state, view.index(), (player > 0).then_some(player));
    eyes.show = show;
    let start = state.things().find_map(|(id, _)| state.as_building(id)).map(|b| b.at);
    let (x, y) = center.map(|(x, y)| (x as i32, y as i32)).or(start.map(|p| (p.x.into(), p.y.into()))).unwrap_or_default();
    let camera = Camera { center: eyes.land.place(x, y), zoom };
    render_to_png(&gpu, format, size, &out, |target, _, _| view.draw(&gpu, target, size, &eyes, &state, &camera))?;
    println!("{}", out.display());
    if let Some(small) = small {
        let (w, h) = minimap::size(&eyes);
        let pixels = minimap::draw(&eyes, &state, view.colors(), minimap::Layers::default());
        write_png(&small, w, h, &pixels)?;
        println!("{}", small.display());
    }
    Ok(())
}
