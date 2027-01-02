// SPDX-License-Identifier: GPL-3.0-or-later

//! Opens windows of a saved match of Widelands and draws them into PNGs.

use anyhow::{Context, Result, bail};
use std::sync::Arc;
use wusel_formats_wl::po::Texts;
use wusel_formats_wl::{Files, Options as Reading, load};
use wusel_gpu::Gpu;
use wusel_gpu::shot::render_to_png;
use wusel_looks::wardrobe::Folders;
use wusel_play_wl::act::{Act, Subject, Switch, Topic};
use wusel_play_wl::options::{Guise, Style};
use wusel_play_wl::second::Windows;
use wusel_play_wl::{Asked, Beside, MapLook, Options, Out, Seat, Table, Who};
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::State;
use wusel_wl::bob::{Bob, Job, Task};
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
    center X,Y      looks at a place, from the first warehouse on
    find NAME       looks at a building of this kind, whoever it belongs to, or at somebody of this
                    kind who is outside, a ferry, a ship, or anything else on the land, or a ware
    await WHO DOES [PROGRAM]
                    lets the match run until somebody of this kind works outside with this
                    animation, and goes there; at most 15 minutes
    wares           names the wares that are at flags and in somebody's hands outside
    attack          all soldiers near an enemy's house go there: the house with the most of them
    script FILE     runs a Lua file as a map's script does, to set up what is to be looked at
    ask             the match asks something, and there are goals to look at
    save FILE       keeps the state as it is now
    around N        tells what stands so many steps around there
    look WHAT       other pictures: own, or buildings settlers goods nature ground all, each with
                    =s2 =s3 =s4 or without for Widelands' own; TRIBE=NUMBER for a tribe
    film NAME WHAT  the same without waiting; tells how long the pictures take that come meanwhile

  --size WxH 1600x900   --language de   --player 1   --seats 1   --bare 1 without the interface
  --s2 --s3 --s4 FOLDER   of the other games
  --windows 1             those of Settlers II (with --s2)
  --map FILE              the map of Settlers II that the match is on
";

/// Milliseconds that this thread has had a processor: the same on a busy machine.
fn worked() -> f64 {
    let times = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    times.split(' ').next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0) / 1e6
}

/// The options with these pictures.
fn dressed(text: &str) -> Result<Options> {
    const GROUPS: [&str; 5] = ["buildings", "settlers", "goods", "nature", "ground"];
    let mut options = Options::recommended();
    for part in text.split(' ').filter(|p| !p.is_empty() && *p != "own") {
        let (what, game) = part.split_once('=').with_context(|| format!("no game: {part}"))?;
        let style = match game {
            "s2" => Style::SettlersTwo,
            "s3" => Style::SettlersThree,
            "s4" => Style::SettlersFour,
            number => {
                let guise = Guise::all().nth(number.parse()?).context("nobody has this number")?;
                options.guises.push((what.into(), guise));
                continue;
            }
        };
        match GROUPS.iter().position(|g| *g == what) {
            Some(n) => options.styles[n] = style,
            None => options = options.with_style(style),
        }
    }
    Ok(options)
}

/// Megabytes that this program has in memory.
fn memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmRSS")).unwrap_or_default();
    line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// Somebody of this kind stands outside and shows this animation, in this program if one is named.
fn works(state: &State, b: &Bob, kind: usize, animation: &str, program: Option<&str>) -> bool {
    let Job::Worker(w) = &b.job else { return false };
    let data = &state.data.workers[w.kind.index()];
    let named = |p: u16| data.programs.get(usize::from(p)).is_some_and(|p| program.is_none_or(|name| p.name == name));
    w.kind.index() == kind
        && b.walking.is_none()
        && data.object.animations.get(usize::from(b.animation)).is_some_and(|a| a.name == animation)
        && b.tasks.iter().rev().find_map(|t| if let Task::Program { program, .. } = t { Some(*program) } else { None }).is_some_and(named)
}

/// The numbers and places of the wares that somebody sees: at flags first, then those in hands.
fn outside_wares(state: &State) -> impl Iterator<Item = (usize, Pt)> + '_ {
    let kind = move |id| state.as_ware(id).map(|w| w.kind.index());
    let flags = state.things().filter_map(move |(id, _)| state.as_flag(id));
    let waiting = flags.flat_map(move |f| f.wares.iter().filter_map(move |w| Some((kind(w.ware)?, f.at))));
    let carried = state.things().filter_map(move |(id, _)| {
        let b = state.as_bob(id).filter(|b| b.walking.is_some() || state.ground[b.at].standing.is_none())?;
        let Job::Worker(w) = &b.job else { return None };
        Some((kind(w.ware?)?, b.at))
    });
    waiting.chain(carried)
}

fn main() -> Result<()> {
    let mut words = std::env::args().skip(1);
    let mut plain = Vec::new();
    let (mut size, mut language, mut player, mut seats) = ((1600u32, 900u32), String::new(), 1u8, 1usize);
    let (mut others, mut bare, mut map, mut second) = (Folders::default(), false, None, false);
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
            "--windows" => second = value()? == "1",
            "--bare" => bare = value()? == "1",
            "--map" => map = Some(MapLook::of(&wusel_formats_s2::Map::open(value()?.as_ref())?)?),
            "--s2" => others.two = Some(value()?.into()),
            "--s3" => others.three = Some(value()?.into()),
            "--s4" => others.four = Some(value()?.into()),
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
    let beside = Beside { files: Arc::new(files), texts: Arc::new(texts), folder: String::new(), who: who.collect(), others, map };
    let people = (0..seats).map(|n| Seat { player: (player > 0).then_some(player), name: format!("Player {}", n + 1) });
    // (so that its place in the windows can be seen)
    let options = Options { chains: Some("Production chains".into()), report: Some("Report a bug".into()), ..Options::recommended() };
    let windows = || Windows { language: if language.is_empty() { "en".into() } else { language.clone() }, ui: wusel_ui_s2::Options::plus(), key_help: None };
    let options = Options { second_windows: second.then(windows), ..options };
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
    let land = wusel_view_wl::Eyes::new(&state, table.index(), None).land;
    let (mut place, mut at) = (land.place(home.x.into(), home.y.into()), home);
    if bare {
        table.show_land(place, 1.0);
    }
    for step in steps.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, value) = step.split_once(' ').map_or((step, ""), |(a, b)| (a, b.trim()));
        let near = |v: &str| -> Result<Pt> {
            let (x, y) = pair(v)?;
            Ok(state.ground.size.wrap(i32::from(home.x) + x as i32, i32::from(home.y) + y as i32))
        };
        let kind = |v: &str| state.data.buildings.iter().position(|b| b.object.name == v).with_context(|| format!("no building {v}"));
        match name {
            "ask" => {
                let question = Asked {
                    id: 1,
                    who: "Livia".into(),
                    text: "The bridge is open. Shall the merchants of the north come into your land, or do the guards send them away?".into(),
                    answers: ["Let them in", "Send them away", "Ask them for a toll of ten coins first"].map(String::from).into(),
                    left: Some(83),
                };
                let lines = ["Store 20 planks: 7 of 20", "Take the castle at the bridge", "The robbers come: 3:20"];
                let all = 0..=state.players.len();
                table.client().asked = all.clone().map(|_| Some(question.clone())).collect();
                table.client().goal = all.map(|_| lines.map(String::from).into()).collect();
                frame(&mut table, &mut state);
            }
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
            "await" => {
                let mut words = value.split_whitespace();
                let (who, does, program) = (words.next().context("who?")?, words.next().context("does what?")?, words.next());
                let kind = state.data.worker(who).with_context(|| format!("no worker {who}"))?;
                let begun = state.time;
                let found = loop {
                    let there = {
                        let mut all = state.things().filter(|(_, t)| t.owner == player.max(1)).filter_map(|(id, _)| state.as_bob(id));
                        all.find(|b| works(&state, b, kind.index(), does, program)).map(|b| b.at)
                    };
                    match there {
                        Some(p) => break p,
                        None if state.time - begun > 900_000 => bail!("nobody does {value}"),
                        None => state.step(),
                    }
                };
                println!("{value}: after {} s at {},{}", (state.time - begun) / 1000, found.x, found.y);
                place = land.place(found.x.into(), found.y.into());
                at = found;
                table.show_place(at.x, at.y);
                if bare {
                    table.show_land(place, table.place(0).eye.zoom);
                }
            }
            "wares" => {
                let mut seen = std::collections::BTreeMap::new();
                for (ware, _) in outside_wares(&state) {
                    *seen.entry(state.data.wares[ware].object.name.as_str()).or_insert(0) += 1;
                }
                println!("{seen:?}");
            }
            "center" | "find" => {
                let p = match name {
                    "center" => near(value)?,
                    _ => match kind(value) {
                        Ok(kind) => state.things().find_map(|(id, _)| state.as_building(id).filter(|b| b.meant().index() == kind)).context("none there")?.at,
                        Err(_) => {
                            let outside = |b: &Bob| b.walking.is_some() || state.ground[b.at].standing.is_none();
                            let is = |b: &&Bob| match &b.job {
                                Job::Worker(w) if value == "ferry" => w.ferry.is_some(),
                                Job::Worker(w) => state.data.worker(value) == Some(w.kind) && outside(b),
                                Job::Critter(_) => false,
                                Job::Ship(_) => value == "ship",
                            };
                            state.things().filter_map(|(id, _)| state.as_bob(id)).find(is).map(|b| b.at).or_else(|| {
                                state.things().filter_map(|(id, _)| state.as_immovable(id)).find(|i| state.data.immovables[i.kind.index()].object.name == value).map(|i| i.at)
                            }).or_else(|| {
                                outside_wares(&state).find(|(ware, _)| state.data.wares[*ware].object.name == value).map(|w| w.1)
                            }).context("nobody there")?
                        }
                    },
                };
                at = p;
                place = land.place(p.x.into(), p.y.into());
                table.show_place(p.x, p.y);
                if bare {
                    table.show_land(place, table.place(0).eye.zoom);
                }
            }
            "attack" => {
                let player = player.max(1);
                let foes = state.things().filter(|(id, t)| t.owner != player && t.owner != 0 && state.attackable(*id)).map(|(id, _)| id);
                let with = |id| (id, state.attackers(player, state.ground.next(state.as_building(id).expect("a house").at, Dir::SE)));
                let (target, soldiers) = foes.map(with).max_by_key(|a| a.1.len()).filter(|a| !a.1.is_empty()).context("nobody to attack")?;
                println!("{} soldiers against {:?}", soldiers.len(), state.as_building(target).expect("a house").at);
                state.obey(player, &wusel_wl::Order::Attack { target, soldiers, take: true });
            }
            "script" => {
                let path = value.to_string();
                // (the match's own script wakes up once more and finds nothing to do)
                state.script = None;
                (0..40_000 / wusel_wl::STEP_MS).for_each(|_| state.step());
                let sources = [(path.clone(), std::fs::read_to_string(value)?)].into_iter().collect();
                state.begin_script(sources, &wusel_wl::script::Main::Shared { path }).map_err(anyhow::Error::msg)?;
                (0..4).for_each(|_| state.step());
                let trouble = state.script.as_ref().map(|s| s.trouble.join("; ")).unwrap_or_default();
                anyhow::ensure!(trouble.is_empty(), "{trouble}");
            }
            "save" => std::fs::write(value, state.save())?,
            "around" => {
                for (p, far) in state.ground.size.rings(at, value.parse()?) {
                    let Some(i) = state.ground[p].standing.and_then(|s| state.as_immovable(s.id)) else { continue };
                    println!("{},{} ({far}): {}", p.x, p.y, state.data.immovables[i.kind.index()].object.name);
                }
            }
            "look" => {
                let begun = std::time::Instant::now();
                table.set_options(&gpu, &state, dressed(value)?);
                table.finish_looks(&gpu, &state);
                println!("{value}: there after {:.0?}", begun.elapsed());
            }
            "film" => {
                let (file, look) = value.split_once(' ').context("a name and what")?;
                let path = std::path::Path::new(into).join(format!("{file}.png"));
                let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                let target = texture.create_view(&Default::default());
                let picture = |table: &mut Table, state: &mut State| {
                    let (begun, worked) = (std::time::Instant::now(), worked());
                    frame(table, state);
                    table.render(&gpu, &target, size, state);
                    _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
                    [begun.elapsed().as_secs_f64() * 1000.0, self::worked() - worked]
                };
                let most = |all: &[[f64; 2]]| [0, 1].map(|i| all.iter().map(|a| a[i]).fold(0.0, f64::max));
                table.patient(false);
                let before: Vec<_> = (0..20).map(|_| picture(&mut table, &mut state)).collect();
                let begun = std::time::Instant::now();
                table.set_options(&gpu, &state, dressed(look)?);
                let asked = begun.elapsed().as_secs_f64() * 1000.0;
                let mut all = Vec::new();
                while table.is_changing_looks() && all.len() < 3000 {
                    all.push(picture(&mut table, &mut state));
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let there = begun.elapsed();
                let after: Vec<_> = (0..20).map(|_| picture(&mut table, &mut state)).collect();
                // (milliseconds, and those of them that this thread has worked)
                println!(
                    "{look}: before {:.1?}, asked {asked:.1}, {} pictures of at most {:.1?}, changed after {there:.0?}, first {:.1?}, then {:.1?}; {} MB",
                    most(&before), all.len(), most(&all), after[0], most(&after[1..]), memory()
                );
                table.patient(true);
                render_to_png(&gpu, format, size, &path, |target, _, _| table.render(&gpu, target, size, &state))?;
            }
            "point" => table.place_mut(0).pointer = pair(value)?,
            "road" => {
                let to = near(value)?;
                let flag = state.ground.next(home, Dir::SE);
                table.act(&state, 0, Act::Road(flag));
                table.press_place(&state, 0, to);
            }
            "zoom" if bare => table.show_land(place, value.parse()?),
            "zoom" => {
                let by = value.parse::<f32>()? / table.place(0).eye.zoom;
                table.act(&state, 0, Act::ZoomBy(by));
            }
            "run" => {
                for _ in 0..(value.parse::<f32>()? * 1000.0) as u32 / wusel_wl::STEP_MS {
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
