// SPDX-License-Identifier: GPL-3.0-or-later

//! Opens windows of a saved match of Widelands and draws them into PNGs.

use anyhow::{Context, Result, bail};
use std::sync::Arc;
use wusel_formats_wl::po::Texts;
use wusel_formats_wl::{Files, Options as Reading, load};
use wusel_gpu::Gpu;
use wusel_gpu::shot::render_to_png;
use wusel_play_wl::act::{Act, Subject, Switch, Topic};
use wusel_play_wl::{Beside, Options, Out, Seat, Table, Who};
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::State;
use wusel_wl::diary::{Diary, Look};

const HELP: &str = "wl-table <data folder> <saved state> <folder for pictures> <steps> [options]

  Steps, with ; between them:
    open NAME       a window: main map show speed statistics small-map messages objectives players
                    stock wares buildings soldiers general help
    place X,Y       presses a place, from the first warehouse on
    building NAME   opens the window of a building of this kind
    build NAME      puts up a site of this kind near the warehouse, with a road, and opens its window
    tab N  value N  mark N  about NAME       in the topmost window
    show NAME       places names status levels
    watch X,Y       an observation window
    point X,Y       moves the pointer (pixels of the picture)
    road X,Y        begins a road at the warehouse's flag and goes on to there
    zoom Z  run SECONDS  close  shot NAME

  --size WxH 1600x900   --language de   --player 1   --seats 1
";

fn main() -> Result<()> {
    let mut words = std::env::args().skip(1);
    let mut plain = Vec::new();
    let (mut size, mut language, mut player, mut seats) = ((1600u32, 900u32), String::new(), 1u8, 1usize);
    while let Some(w) = words.next() {
        let mut value = || words.next().with_context(|| format!("{w} needs a value"));
        match w.as_str() {
            "--size" => {
                let v = value()?;
                let (a, b) = v.split_once('x').context("WxH")?;
                size = (a.parse()?, b.parse()?);
            }
            "--language" => language = value()?,
            "--player" => player = value()?.parse()?,
            "--seats" => seats = value()?.parse()?,
            _ => plain.push(w),
        }
    }
    let [folder, saved, into, steps] = &plain[..] else { bail!("{HELP}") };
    let mut files = Files::new();
    files.mount("", folder.as_ref())?;
    let texts = Texts::read(&files, &language);
    let translate = |m: &wusel_formats_wl::lua::Message| texts.message(m);
    let data = Arc::new(load(&files, &[], &Reading { translate: Some(&translate), ..Default::default() })?);
    let mut state = State::load(&std::fs::read(saved)?, data).map_err(anyhow::Error::msg)?;
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let who = (0..state.players.len() - 1).map(|n| Who { name: format!("Player {}", n + 1), color: wusel_view_wl::scene::color(n), computer: false });
    let beside = Beside { files: Arc::new(files), texts: Arc::new(texts), folder: String::new(), who: who.collect() };
    let people = (0..seats).map(|n| Seat { player: (player > 0).then_some(player), name: format!("Player {}", n + 1) });
    // (so that its place in the windows can be seen)
    let options = Options { chains: Some("Production chains".into()), ..Options::recommended() };
    let mut table = Table::new(&gpu, format, &state, beside, people.collect(), options)?;
    table.patient(true);
    let mut diary = Diary::default();
    for n in 0..=60 {
        let counts = (0..state.players.len()).map(|p| std::array::from_fn(|c| (n * (p + 1) + c * 7) as u32)).collect();
        diary.add(Look { time: state.time * n as u32 / 60, counts, wares: Vec::new() });
    }
    table.client().diary = Arc::new(diary);
    let home = state.things().find_map(|(id, t)| state.as_building(id).filter(|b| b.warehouse().is_some() && t.owner == player.max(1))).map(|b| b.at).context("no warehouse")?;
    let pair = |v: &str| -> Result<(f32, f32)> {
        let (a, b) = v.split_once(',').context("two numbers")?;
        Ok((a.trim().parse()?, b.trim().parse()?))
    };
    let frame = |table: &mut Table, state: &mut State| {
        let notes = state.take_notes();
        for out in table.frame(state, &notes, 0.05, 0.0, size) {
            match out {
                Out::Order { player, order } => println!("{player}: {order:?} -> {}", state.obey(player, &order)),
                Out::Sound(_) => {}
                other => println!("{other:?}"),
            }
        }
    };
    frame(&mut table, &mut state);
    for step in steps.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, value) = step.split_once(' ').map_or((step, ""), |(a, b)| (a, b.trim()));
        let near = |v: &str| -> Result<Pt> {
            let (x, y) = pair(v)?;
            Ok(state.ground.size.wrap(i32::from(home.x) + x as i32, i32::from(home.y) + y as i32))
        };
        let kind = |v: &str| state.data.buildings.iter().position(|b| b.object.name == v).with_context(|| format!("no building {v}"));
        match name {
            "open" => {
                let topic = match value {
                    "main" => Topic::MainMenu,
                    "map" => Topic::MapMenu,
                    "show" => Topic::ShowMenu,
                    "speed" => Topic::SpeedMenu,
                    "statistics" => Topic::StatisticsMenu,
                    "small-map" => Topic::SmallMap,
                    "messages" => Topic::Messages,
                    "objectives" => Topic::Objectives,
                    "players" => Topic::Players,
                    "stock" => Topic::Stock,
                    "wares" => Topic::WareStatistics,
                    "buildings" => Topic::BuildingStatistics,
                    "soldiers" => Topic::SoldierStatistics,
                    "general" => Topic::Statistics,
                    "help" => Topic::Encyclopedia,
                    "economy" => Topic::Economy(state.ground.flag(state.ground.next(home, Dir::SE)).context("no flag")?),
                    _ => bail!("no window {value}"),
                };
                table.act(&state, 0, Act::Open(topic));
            }
            "place" => {
                let p = near(value)?;
                let [x, y] = table.screen(0, p);
                table.place_mut(0).pointer = (x, y);
                table.press_place(&state, 0, p);
            }
            "watch" => {
                let p = near(value)?;
                table.act(&state, 0, Act::Watch(p));
            }
            "building" => {
                let kind = kind(value)?;
                let own = |(id, t): (wusel_wl::Id, &wusel_wl::state::Thing)| state.as_building(id).filter(|b| b.meant().index() == kind && (player == 0 || t.owner == player)).map(|_| id);
                let id = state.things().find_map(own).context("none there")?;
                table.act(&state, 0, Act::Open(Topic::Building(id)));
            }
            "tab" | "value" | "mark" | "about" => {
                let act = match name {
                    "tab" => Act::Tab(value.parse()?),
                    "value" => Act::Value(value.parse()?),
                    "mark" => Act::Mark(value.parse()?),
                    _ => Act::Subject(Subject::Building(wusel_formats_wl::model::BuildingId(kind(value)? as u16))),
                };
                let id = table.place(0).windows.last().context("no window")?.id;
                table.act_in(&state, 0, id, act);
            }
            "show" => {
                let switch = match value {
                    "places" => Switch::Places,
                    "names" => Switch::Names,
                    "status" => Switch::Status,
                    _ => Switch::Soldiers,
                };
                table.act(&state, 0, Act::Toggle(switch));
            }
            "point" => table.place_mut(0).pointer = pair(value)?,
            "road" => {
                let to = near(value)?;
                let flag = state.ground.next(home, Dir::SE);
                table.act(&state, 0, Act::Road(flag));
                table.press_place(&state, 0, to);
            }
            "zoom" => {
                let by = value.parse::<f32>()? / table.place(0).eye.zoom;
                table.act(&state, 0, Act::ZoomBy(by));
            }
            "run" => {
                for _ in 0..value.parse::<u32>()? * 1000 / wusel_wl::STEP_MS {
                    state.step();
                    if state.time.is_multiple_of(5000) {
                        frame(&mut table, &mut state);
                    }
                }
            }
            // a site where there is room next to the pointer's place, with its window
            "build" => {
                let kind = wusel_formats_wl::model::BuildingId(kind(value)? as u16);
                let at = state.ground.region(home, 14).find(|p| state.obey(player.max(1), &wusel_wl::Order::Build { at: *p, kind })).context("no room")?;
                let id = state.thing_at(at).context("nothing there")?.0;
                let flag = state.ground.next(at, Dir::SE);
                let from = state.ground.next(home, Dir::SE);
                let road = wusel_play_wl::seat::Road::new(from);
                if let Some(dirs) = road.way(&state, player.max(1), flag) {
                    println!("road: {}", state.obey(player.max(1), &wusel_wl::Order::Road { from, dirs, waterway: false }));
                }
                table.act(&state, 0, Act::Open(Topic::Building(id)));
            }
            "close" => {
                let id = table.place(0).windows.last().context("no window")?.id;
                table.place_mut(0).close(id);
            }
            "shot" => {
                frame(&mut table, &mut state);
                let path = std::path::Path::new(into).join(format!("{value}.png"));
                render_to_png(&gpu, format, size, &path, |target, _, _| table.render(&gpu, target, size, &state))?;
                println!("{}", path.display());
            }
            _ => bail!("no step {name}"),
        }
        frame(&mut table, &mut state);
    }
    Ok(())
}
