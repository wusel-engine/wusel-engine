// SPDX-License-Identifier: GPL-3.0-or-later

//! The same moment of a match of Settlers I, II or Widelands in the pictures of the other games, without a
//! window, and how long changing them takes.
//!
//! ```text
//! looks make <map> <minutes> <savegame> [people,people…]
//! looks shot <savegame> <player> <folder> [WxH] [x,y] [+notches] <picture:option=value,option=value…>…
//! ```
//!
//! The map is one of Settlers II or Widelands (`.wmf`), or `<16 digits from 1 to 8>-<size>.s1world`
//! for one of Settlers I.
//! Computer players sit on the first places, one for each of the peoples (a number; without them one for
//! each place). The options are those that begin with `look_`, their values `original`, `s4`, `s3`,
//! `s2` or for a people `fits`, `s4-romans` …; `all=s3` is short for everything from one game, and
//! without any option a picture shows the originals. Options stay in the folder `WUSEL_HOME`.
//! `+3`: three notches of the mouse wheel nearer.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::time::Instant;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, MouseScrollDelta, TouchPhase, WindowEvent};
use wusel_engine::gpu::Gpu;
use wusel_engine::options::{self, Kind, Opt};
use wusel_engine::session::Session;
use wusel_engine::table::Play;
use wusel_engine::{savegame, shot, until_loaded};
use wusel_match::ai::{Crew, stand_in};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook};

const GROUPS: [&str; 5] = ["look_buildings", "look_settlers", "look_goods", "look_nature", "look_ground"];

fn make(map: &str, minutes: u32, to: &Path, peoples: &[u8]) -> Result<()> {
    let path = Path::new(map);
    let game = match path.extension().and_then(|e| e.to_str()) {
        Some("s1world") => GameId::S1,
        Some("wmf") => GameId::Wl,
        _ => GameId::S2,
    };
    let data = MapData::open(game, path).map_err(anyhow::Error::msg)?;
    let mut setup = Setup::for_map(&data, map, "pictures", vec![game]).map_err(anyhow::Error::msg)?;
    for (n, place) in setup.places.iter_mut().enumerate() {
        let people = if peoples.is_empty() { Some(0) } else { peoples.get(n).copied() };
        place.team = n as u8 + 1;
        place.tribe = people.map(|number| Tribe { game, number });
        place.computer = place.tribe.and_then(stand_in);
        place.closed = place.computer.is_none();
    }
    let mut m = setup.begin(&data, Some(path), &Rulebook::default(), 1).map_err(anyhow::Error::msg)?;
    let (mut crew, mut orders) = (Crew::default(), Vec::new());
    while m.tick() < minutes * 60_000 / m.tick_ms() {
        m.step(&orders);
        orders = crew.think(&m);
    }
    savegame::save(to, &m, &crew.to_bytes(), 0)
}

/// The number of a value, by the end of its name.
fn value(option: &Opt, word: &str) -> Result<i32> {
    let Kind::Choice(words) = option.kind else { bail!("{} has no words", option.key) };
    let ends = |name: &str| name == word || name.strip_suffix(word).is_some_and(|before| before.ends_with('-'));
    let at = words.iter().position(|w| ends(w.0)).with_context(|| {
        let all: Vec<_> = words.iter().map(|w| w.0).collect();
        format!("{word} is none of {all:?}")
    })?;
    Ok(at as i32)
}

fn wear(text: &str) -> Result<()> {
    for option in wusel_options::list(&[options::Game::S1, options::Game::S2, options::Game::Widelands], None) {
        if option.key.starts_with("look_") && option.key != "look_switch" {
            options::set(option.key, 0)?;
        }
    }
    for part in text.split(',').filter(|p| !p.is_empty()) {
        let (key, word) = part.split_once('=').with_context(|| format!("no value: {part}"))?;
        let keys = if key == "all" { GROUPS.to_vec() } else { vec![key] };
        for key in keys {
            let option = options::find(key).with_context(|| format!("no option {key}"))?;
            options::set(key, value(option, word)?)?;
        }
    }
    Ok(())
}

/// The most memory this program has had so far, and now, in MB (where the system tells).
fn memory() -> [u64; 2] {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    ["VmHWM", "VmRSS"].map(|name| {
        let line = status.lines().find(|l| l.starts_with(name)).unwrap_or_default();
        line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
    })
}

fn pair(text: &str, by: char) -> Option<(u32, u32)> {
    let (a, b) = text.split_once(by)?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn pictures(from: &Path, player: u8, folder: &Path, rest: &[String]) -> Result<()> {
    let mut rest = rest.iter().peekable();
    let size = rest.next_if(|r| pair(r, 'x').is_some()).and_then(|r| pair(r, 'x')).unwrap_or((1280, 800));
    let place = rest.next_if(|r| pair(r, ',').is_some()).and_then(|r| pair(r, ','));
    let notches: f32 = rest.next_if(|r| r.starts_with('+')).map_or(Ok(0.0), |r| r[1..].parse())?;
    let mut session = Some(Session::loaded(savegame::load(from, Rulebook::default())?, player));
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (mut play, mut near) = (None, notches == 0.0);
    for one in rest {
        let (name, wanted) = one.split_once(':').unwrap_or((one, ""));
        wear(wanted)?;
        let begun = Instant::now();
        if let Some(session) = session.take() {
            let mut p = Play::new(&gpu, format, session, 0, "pictures", Vec::new())?;
            if let Some((x, y)) = place {
                p.show_place(x as u16, y as u16);
            }
            play = Some(p);
        }
        let p = play.as_mut().expect("made for the first picture");
        p.finish(&gpu);
        let ready = begun.elapsed();
        if !std::mem::replace(&mut near, true) {
            let device_id = DeviceId::dummy();
            let position = PhysicalPosition::new(f64::from(size.0) / 2.0, f64::from(size.1) / 2.0);
            p.frame(0.0, size);
            p.window_event(&WindowEvent::CursorMoved { device_id, position });
            p.window_event(&WindowEvent::MouseWheel { device_id, delta: MouseScrollDelta::LineDelta(0.0, notches), phase: TouchPhase::Moved });
            for _ in 0..60 {
                p.frame(0.05, size);
            }
        }
        p.frame(0.0, size);
        let file = folder.join(format!("{name}.png"));
        // (the first time some pictures are only asked for)
        for _ in 0..2 {
            shot::render_to_png(&gpu, format, size, &file, |view, w, h| {
                until_loaded(|| {
                    p.render(&gpu, view, (w, h));
                    p.is_loading()
                })
            })?;
        }
        let [most, now] = memory();
        println!("{name}: there after {ready:.0?}; memory {now} MB, at most {most} MB");
    }
    Ok(())
}

fn main() -> Result<()> {
    env_logger::init();
    wusel_mind::play::install();
    wusel_ai_wl::register();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["make", map, minutes, to] => make(map, minutes.parse()?, Path::new(to), &[]),
        ["make", map, minutes, to, peoples] => {
            let peoples = peoples.split(',').map(str::parse).collect::<Result<Vec<u8>, _>>()?;
            make(map, minutes.parse()?, Path::new(to), &peoples)
        }
        ["shot", from, player, folder, ..] => pictures(Path::new(from), player.parse()?, Path::new(folder), &args[4..]),
        _ => bail!("looks make … or looks shot …"),
    }
}
