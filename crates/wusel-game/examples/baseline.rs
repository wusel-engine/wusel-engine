//! Proof that a change of the engine does not change the game:
//! `baseline write <file>` plays fixed scenarios and stores a hash of the
//! game state every `EVERY` ticks, `baseline check <file>` plays them again
//! and reports the first tick that differs. The state is hashed in save
//! layout `FORMAT`, whatever the current one is, so the hashes stay
//! comparable when types change. Optional last argument: only scenarios
//! whose name contains it.
//!
//! The scenarios need an installation (`WUSEL_DATA`); the file holds
//! nothing but names, ticks and hashes.

use serde_reflection::{ContainerFormat, Registry};
use std::sync::Arc;
use wusel_formats::map::MapFile;
use wusel_game::entity::Kind;
use wusel_game::game::{Command, Game};
use wusel_game::grid::Pos;
use wusel_game::rules::Rules;
use wusel_game::save_layout;

/// The layout the hashes are made in. Never change it: it is what makes old
/// and new files comparable.
const FORMAT: u32 = 4;
const EVERY: u32 = 100;

struct Scenario {
    name: &'static str,
    map: &'static str,
    ticks: u32,
    /// A computer player on every seat; otherwise player 1 gets scripted
    /// orders and the map's own set-up decides about the others.
    ai: bool,
}

const SCENARIOS: &[Scenario] = &[
    Scenario { name: "campaign-orders", map: "Map/Campaign/roman01.map", ticks: 12_000, ai: false },
    Scenario { name: "dark-tribe", map: "Map/Campaign/dark01.map", ticks: 12_000, ai: false },
    Scenario { name: "trojan-orders", map: "Map/Campaign/AO_trojan01.map", ticks: 12_000, ai: false },
    Scenario { name: "islands-ai", map: "Map/Multiplayer/Islands.map", ticks: 30_000, ai: true },
    Scenario { name: "marathon-ai", map: "Map/Multiplayer/Marathon.map", ticks: 30_000, ai: true },
    Scenario { name: "random-ai", map: "random", ticks: 40_000, ai: true },
];

fn hash(g: &Game, cur: &Registry, old: &Registry) -> u64 {
    let mut body = bincode::serialize(g).expect("serialize game");
    if wusel_game::SAVE_FORMAT != FORMAT {
        body = save_layout::HISTORY.convert(&body, cur, old).expect("convert to the baseline's layout");
    }
    body.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

/// `reg` with every renamed field under its name of layout `FORMAT` (the
/// conversion goes by name, here from new to old).
fn old_names(mut reg: Registry) -> Registry {
    for &(ty, old, new) in save_layout::HISTORY.renames {
        if let Some(ContainerFormat::Struct(fields)) = reg.get_mut(ty) {
            for f in fields.iter_mut().filter(|f| f.name == new) {
                f.name = old.into();
            }
        }
    }
    reg
}

/// Player 1's orders: buildings all around the start (most places are
/// refused, which is part of the test), settlers, tools and marches.
fn orders(g: &Game, start: Pos, t: u32) -> Vec<(u8, Command)> {
    let mut v = Vec::new();
    if t % 25 == 0 {
        let k = (t / 25) as i32;
        let at = start.offset((k * 7) % 61 - 30, (k * 11) % 53 - 26);
        v.push((1, Command::Build { player: 1, btype: (1 + k % 50) as u16, at }));
    }
    if t % 500 == 0 {
        v.push((1, Command::WantSpecialists { player: 1, stype: 2 + (t / 500 % 2) as u16, delta: 1 }));
        v.push((1, Command::SetToolOrder { player: 1, good: wusel_game::ids::good::HAMMER, count: 3 }));
        let ids: Vec<_> = g
            .entities
            .iter()
            .filter(|e| e.alive && e.owner == 1 && matches!(e.kind, Kind::Settler(_)))
            .map(|e| e.id)
            .take(80)
            .collect();
        let to = start.offset((t / 100 % 40) as i32 - 20, 12);
        v.push((1, Command::MoveUnits { player: 1, ids, to, flags: (t / 500 % 4) as u8 }));
    }
    v
}

fn run(s: &Scenario, data: &std::path::Path, rules: Arc<Rules>) -> anyhow::Result<Vec<(u32, u64)>> {
    let (map, path) = if s.map == "random" {
        let p = wusel_game::randmap::Params { seed: 4711, size: 768, players: 8, ..Default::default() };
        anyhow::ensure!(p.valid(), "random map parameters");
        let path = data.join("Map/User").join(wusel_game::randmap::name_of(&p));
        (MapFile::parse(wusel_game::randmap::generate(&p))?, path)
    } else {
        let path = data.join(s.map);
        (MapFile::open(&path)?, path)
    };
    let mut g = Game::from_map_path(&map, &path, rules)?;
    // the baseline is older than the names of maps without a script
    if g.script.setup.script.is_none() {
        g.script.setup.script_name = "map script".into();
    }
    if s.ai {
        for p in 1..=g.players.len() as u8 {
            g.set_ai(p, 2);
        }
    }
    let start = g
        .entities
        .iter()
        .find(|e| e.alive && e.owner == 1)
        .map(|e| e.pos)
        .unwrap_or(Pos::new(g.world.w / 2, g.world.h / 2));
    let cur = old_names(save_layout::HISTORY.current().registry());
    let old = save_layout::HISTORY.layouts.iter().find(|l| l.format == FORMAT).expect("baseline layout").registry();
    let mut out = vec![(0, hash(&g, &cur, &old))];
    for t in 1..=s.ticks {
        let cmds = if s.ai { Vec::new() } else { orders(&g, start, t) };
        g.step(&cmds);
        if t % EVERY == 0 {
            out.push((t, hash(&g, &cur, &old)));
        }
    }
    let alive = g.entities.iter().filter(|e| e.alive).count();
    println!("{}: size {}×{}, {} players, {} ticks, {alive} entities", s.name, g.world.w, g.world.h, g.players.len(), s.ticks);
    Ok(out)
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let usage = "baseline write|check <file> [scenario]";
    let (mode, file) = (a.first().expect(usage).as_str(), a.get(1).expect(usage));
    anyhow::ensure!(matches!(mode, "write" | "check"), "{usage}");
    let only = a.get(2).map(String::as_str).unwrap_or("");
    let data = wusel_formats::install::find().expect("needs an installation (WUSEL_DATA)");
    let rules = Arc::new(Rules::load(&data, false)?);
    let list: Vec<&Scenario> = SCENARIOS.iter().filter(|s| s.name.contains(only)).collect();
    let results: Vec<_> = std::thread::scope(|sc| {
        let jobs: Vec<_> = list
            .iter()
            .map(|s| {
                let (rules, data) = (rules.clone(), &data);
                sc.spawn(move || run(s, data, rules))
            })
            .collect();
        jobs.into_iter().map(|j| j.join().expect("scenario panicked")).collect()
    });
    if mode == "write" {
        let mut text = String::new();
        for (s, r) in list.iter().zip(results) {
            for (t, h) in r? {
                text += &format!("{} {t} {h:016x}\n", s.name);
            }
        }
        std::fs::write(file, text)?;
        println!("wrote {file}");
        return Ok(());
    }
    let stored = std::fs::read_to_string(file)?;
    let mut bad = 0;
    for (s, r) in list.iter().zip(results) {
        let want: Vec<&str> = stored.lines().filter(|l| l.split(' ').next() == Some(s.name)).collect();
        let got: Vec<String> = r?.iter().map(|(t, h)| format!("{} {t} {h:016x}", s.name)).collect();
        match want.iter().zip(&got).find(|(w, g)| *w != g) {
            Some((_, g)) => {
                bad += 1;
                println!("DIFFERENT {}: first at tick {}", s.name, g.split(' ').nth(1).unwrap_or("?"));
            }
            None if want.len() != got.len() || want.is_empty() => {
                bad += 1;
                println!("DIFFERENT {}: {} samples stored, {} played", s.name, want.len(), got.len());
            }
            None => println!("same {} ({} samples)", s.name, got.len()),
        }
    }
    anyhow::ensure!(bad == 0, "{bad} scenario(s) differ");
    Ok(())
}
