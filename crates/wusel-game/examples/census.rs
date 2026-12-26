//! What a side has: `census <map> <ticks>` counts the first one's people and buildings at the end,
//! `census <map> <ticks> <every> [level]` tells what every side has, every so many ticks: people
//! by type | buildings | goods | sites | goods made until then. `level` is that of the map's computer players.
//!
//! `CENSUS_BUILD="10:2:98,80 …"`: the first side begins house 2 at 98,80 in tick 10, and so on; each step of
//! its sites is told. What the map's script says with `dbg.stm` is printed, too.
use std::collections::BTreeMap;
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::Pos;
use wusel_game::script::{GameSetup, ScriptOutput};

type Counts = [BTreeMap<u16, u32>; 4];

fn count(g: &Game, side: u8) -> Counts {
    let mut all = Counts::default();
    for e in g.entities.iter().filter(|e| e.alive && e.owner == side) {
        let (list, what, n) = match &e.kind {
            Kind::Settler(s) => (0, s.stype, 1),
            Kind::Building(b) => (if b.site.is_none() { 1 } else { 3 }, b.btype, 1),
            Kind::Pile(p) if p.amount > 0 => (2, p.good.into(), p.amount.into()),
            _ => continue,
        };
        *all[list].entry(what).or_default() += n;
    }
    all
}

/// The first side's houses and how far each is: levelling 2 to 4, building 5, ready 0; then diggers, builders and
/// what lies there.
fn sites(g: &Game) -> BTreeMap<Id, (u16, Pos, u8, String)> {
    let mut all = BTreeMap::new();
    for e in g.entities.iter().filter(|e| e.alive && e.owner == 1) {
        if let Kind::Building(b) = &e.kind {
            let (stage, now) = b.site.as_ref().map_or((0, String::new()), |s| {
                let lie = s.piles.map(|p| g.entities.pile(p).map_or(0, |p| p.amount));
                (s.stage, format!("diggers {} builders {} cost {:?} used {:?} lie {lie:?}", s.diggers.len(), s.builders.len(), s.cost, s.consumed))
            });
            all.insert(e.id, (b.btype, e.pos, stage, now));
        }
    }
    all
}

/// `tick:type:x,y …`
fn orders(text: &str) -> anyhow::Result<Vec<(u32, u16, Pos)>> {
    text.split_whitespace()
        .map(|o| {
            let v = o.split([':', ',']).map(str::parse).collect::<Result<Vec<i32>, _>>()?;
            anyhow::ensure!(v.len() == 4, "{o}: tick:type:x,y");
            Ok((v[0] as u32, v[1] as u16, Pos::new(v[2], v[3])))
        })
        .collect()
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let number = |i: usize| a.get(i).map(|s| s.parse::<u32>()).transpose();
    let map = wusel_game::randmap::open_map(std::path::Path::new(&a[1]))?;
    let data = wusel_formats::install::find().expect("no files of Settlers IV");
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut setup = GameSetup::from_map(&map);
    if let Some(level) = number(4)? {
        setup.slots.iter_mut().filter(|s| s.kind > 1).for_each(|s| s.kind = level as u8 + 1);
    }
    let mut g = Game::from_map_with(&map, rules, setup)?;
    let sides = 1..=g.players.len() as u8;
    let (ticks, every) = (number(2)?.unwrap_or(0), number(3)?);
    let build = orders(&std::env::var("CENSUS_BUILD").unwrap_or_default())?;
    let mut before = sites(&g);
    for t in 1..=ticks {
        let now = build.iter().filter(|o| o.0 == t);
        let now: Vec<_> = now.map(|&(_, btype, at)| (1, Command::Build { player: 1, btype, at })).collect();
        g.step(&now);
        for said in g.script.outbox.drain(..) {
            if let ScriptOutput::Literal(said) = said {
                println!("{said}");
            }
        }
        if !build.is_empty() {
            let after = sites(&g);
            for (id, (btype, at, stage, now)) in &after {
                if before.get(id).is_none_or(|b| b.2 != *stage) {
                    println!("t {t} house {btype} at {},{} stage {stage} {now}", at.x, at.y);
                }
            }
            before = after;
        }
        if every.is_some_and(|n| t == 1 || t % n.max(1) == 0) {
            for p in sides.clone() {
                let lists = count(&g, p).map(|l| l.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" "));
                let made = g.players[usize::from(p) - 1].produced.iter().enumerate().filter(|(_, n)| **n > 0);
                println!("t {t} p{p} {} | {}", lists.join(" | "), made.map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" "));
            }
        }
    }
    if every.is_none() {
        let names = ["person", "building", "good", "site"];
        for (name, list) in names.into_iter().zip(count(&g, 1)) {
            list.into_iter().for_each(|(k, n)| println!("{name} {k}: {n}"));
        }
    }
    Ok(())
}
