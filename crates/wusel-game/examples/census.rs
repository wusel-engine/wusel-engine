//! Settler census of a map after N ticks: census <map> <ticks>
use wusel_game::entity::Kind;
use std::collections::BTreeMap;
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let map = wusel_formats::map::MapFile::open(std::path::Path::new(&a[1]))?;
    let data = wusel_formats::install::find().unwrap();
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut g = wusel_game::game::Game::from_map(&map, rules)?;
    let n: u32 = a.get(2).map(|s| s.parse().unwrap()).unwrap_or(0);
    for _ in 0..n { g.step(&[]); }
    let mut c: BTreeMap<(u8, String), u32> = BTreeMap::new();
    for e in g.entities.iter().filter(|e| e.alive && e.owner == 1) {
        let k = match &e.kind {
            Kind::Settler(s) => format!("settler {} {:?}", s.stype, std::mem::discriminant(&s.activity)),
            Kind::Building(b) => format!("building {}", b.btype),
            _ => continue,
        };
        *c.entry((e.owner, k)).or_default() += 1;
    }
    for (k, v) in c { println!("{:?} {v}", k); }
    Ok(())
}
