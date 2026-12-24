//! What a side has: `census <map> <ticks>` counts the first one's people and buildings at the end,
//! `census <map> <ticks> <every> [level]` tells what every side has, every so many ticks: people
//! by type | buildings | goods | sites | goods made until then. `level` is that of the map's computer players.
use std::collections::BTreeMap;
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::script::GameSetup;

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
    for t in 1..=ticks {
        g.step(&[]);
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
