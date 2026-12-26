// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of a match between tribes of Settlers II, III and IV, without a window: each by their
//! own rules on one map, or Settlers III with players who look like Settlers IV.
//!
//! ```text
//! mixed_pictures make <map> <seat,seat…> <minutes> <savegame> [option=value …]
//! mixed_pictures shot <savegame> <player> <picture.png> [WxH] [zoom] [x,y]
//! ```
//!
//! The map is one of Settlers III or IV; a script beside it (`<map>.lua`) runs, too. A seat is
//! `s2:0`, `s3:0` or `s4:1` (game and tribe); computer players sit there, only at the first one it
//! can be a person who does nothing: `s3:0*`. `s3:1=s4:4` has the economy of the first and the
//! pictures of the second. The picture is the screen of that player, around cell x,y of the map.

use anyhow::{Context, Result, bail, ensure};
use std::path::Path;
use std::sync::Arc;
use wusel_engine::gpu::Gpu;
use wusel_engine::scene::Scene;
use wusel_engine::session::Session;
use wusel_engine::table::{Play, wanted};
use wusel_engine::{landscape, savegame, shot, until_loaded};
use wusel_match::ai::{Computer, Crew, stand_in};
use wusel_match::setup::{Device, MapData, Person, Setup, Tribe};
use wusel_match::{GameId, Rulebook, files};

fn tribe(text: &str) -> Result<Tribe> {
    let (game, number) = text.split_once(':').context("a tribe is s2:0, s3:0 or s4:0")?;
    let game = match game {
        "s2" => GameId::S2,
        "s3" => GameId::S3,
        _ => GameId::S4,
    };
    Ok(Tribe { game, number: number.parse()? })
}

type Chosen = (Tribe, Option<Tribe>, Option<Computer>);

fn seat(text: &str) -> Result<Chosen> {
    let (text, is_person) = text.strip_suffix('*').map_or((text, false), |text| (text, true));
    let (own, guise) = text.split_once('=').map_or((text, None), |(own, guise)| (own, Some(guise)));
    let (own, guise) = (tribe(own)?, guise.map(tribe).transpose()?);
    let computer = if own.game == GameId::S2 { Some(Computer::new("aijh", 2)) } else { stand_in(own) };
    ensure!(is_person || computer.is_some(), "no computer player");
    Ok((own, guise, computer.filter(|_| !is_person)))
}

fn book() -> Result<Rulebook> {
    let folder = files::folder(GameId::S4).context("no files of Settlers IV")?;
    Ok(Rulebook { s4: Some(Arc::new(wusel_game::rules::Rules::load(&folder, true)?)), wl: None })
}

fn make(map: &str, seats: &str, minutes: u32, to: &Path, options: &[&str]) -> Result<()> {
    let path = Path::new(map);
    let data = MapData::open(GameId::S4, path).or_else(|e| MapData::open(GameId::S3, path).map_err(|_| e)).map_err(anyhow::Error::msg)?;
    let seats = seats.split(',').map(seat).collect::<Result<Vec<_>>>()?;
    let games = vec![GameId::S2, GameId::S3, GameId::S4];
    let mut setup = Setup::for_map(&data, map, "pictures", games).map_err(anyhow::Error::msg)?;
    // (one of the seats may be the Dark Tribe, s4:3)
    setup.options.push(("dark_tribe".to_string(), 1));
    for option in options {
        let (key, value) = option.split_once('=').context("an option is stone_mine=1")?;
        setup.options.retain(|o| o.0 != key);
        setup.options.push((key.to_string(), value.parse()?));
    }
    let mut seats = seats.into_iter();
    for (n, place) in (1..).zip(&mut setup.places) {
        place.team = n;
        match seats.next() {
            Some((tribe, guise, computer)) => {
                (place.tribe, place.guise) = (Some(tribe), guise);
                (place.computer, place.closed) = (computer, false);
            }
            None => (place.computer, place.closed) = (None, true),
        }
        if place.computer.is_none() && !place.closed {
            let person = Person { machine: 0, local: n - 1, name: "pictures".to_string(), device: Device::Mouse, place: Some(n), ready: true };
            setup.people.push(person);
        }
    }
    setup.look_beside(data.game(), path).map_err(anyhow::Error::msg)?;
    let mut m = setup.begin(&data, Some(path), &book()?, 1).map_err(anyhow::Error::msg)?;
    let (mut crew, mut orders) = (Crew::default(), Vec::new());
    while m.tick() < minutes * 60_000 / m.tick_ms() {
        m.step(&orders);
        orders = crew.think(&m);
    }
    savegame::save(to, &m, &crew.to_bytes(), 2)
}

fn picture(from: &Path, player: u8, to: &Path, rest: &[String]) -> Result<()> {
    let pair = |i: usize, by: char| -> Option<(u32, u32)> {
        let (a, b) = rest.get(i)?.split_once(by)?;
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    let size = pair(0, 'x').unwrap_or((1280, 800));
    let zoom: f32 = rest.get(1).map_or(Ok(1.0), |z| z.parse())?;
    let saved = savegame::load(from, book()?)?;
    let texture_set = saved.texture_set;
    ensure!(saved.game.mixed().is_some() || saved.game.s3().is_some(), "only one game is played here");
    let starts: Vec<_> = saved.game.s4().into_iter().flat_map(|g| g.players.iter().map(|p| (p.start.x, p.start.y))).collect();
    println!("start positions {starts:?}");
    // a cell, which Settlers III has too, or the node of Settlers II that lies on it
    let of_s2 = saved.game.mixed().is_some_and(|m| m.plays_s2(player));
    let place = pair(2, ',').map(|(x, y)| match saved.game.mixed() {
        Some(m) if of_s2 => {
            let node = m.grid().node(wusel_game::grid::Pos::new(x as i32, y as i32));
            (node.x, node.y)
        }
        _ => (x as u16, y as u16),
    });
    if let Some(state) = saved.game.s3() {
        let places: Vec<_> = state.buildings.iter().map(|b| (b.player, b.kind, b.pos.x, b.pos.y)).collect();
        println!("buildings (player, kind, x, y) {places:?}");
    }
    let session = Session::loaded(saved, player);
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    if wanted(&session, &[]) {
        let mut t = Play::new(&gpu, format, session, texture_set, "pictures", Vec::new())?;
        if let Some((x, y)) = place {
            t.show_place(x, y);
        }
        t.frame(0.0, size);
        return shot::render_to_png(&gpu, format, size, to, |view, w, h| {
            until_loaded(|| {
                t.render(&gpu, view, (w, h));
                t.is_loading()
            })
        });
    }
    let mut scene = Scene::new(&gpu, format, session, texture_set, None, zoom)?;
    if let Some((x, y)) = pair(2, ',') {
        scene.camera.center = landscape::point_pos(x, y, 0);
    }
    shot::render_to_png(&gpu, format, size, to, |view, w, h| {
        until_loaded(|| {
            scene.render(&gpu, view, w, h);
            scene.loading()
        })
    })
}

fn main() -> Result<()> {
    env_logger::init();
    wusel_mind::play::install();
    wusel_ai_s3::register();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["make", map, seats, minutes, to, options @ ..] => make(map, seats, minutes.parse()?, Path::new(to), options),
        ["shot", from, player, to, ..] => picture(Path::new(from), player.parse()?, Path::new(to), &args[4..]),
        _ => bail!("mixed_pictures make … or shot …"),
    }
}
