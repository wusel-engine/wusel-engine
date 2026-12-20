//! Woodcutter's hut at a cell: worker/log progress over time.
//! woodcut <map> <x> <y> <btype> <seconds>
use wusel_game::entity::Kind;
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let map = wusel_formats::map::MapFile::open(std::path::Path::new(&a[1]))?;
    let data = wusel_formats::install::find().unwrap();
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut g = wusel_game::game::Game::from_map(&map, rules)?;
    let at = wusel_game::grid::Pos::new(a[2].parse()?, a[3].parse()?);
    let btype: u16 = a[4].parse()?;
    let secs: u32 = a[5].parse()?;
    g.step(&[(1, wusel_game::game::Command::Build { player: 1, btype, at })]);
    for t in 1..=(secs * 1000 / 71) {
        g.step(&[]);
        if t % 140 == 0 {
            for e in g.entities.iter().filter(|e| e.alive && e.pos == at) {
                if let Kind::Building(b) = &e.kind {
                    let logs: u32 = b.piles.iter().filter_map(|&p| g.entities.pile(p)).map(|p| p.amount as u32).sum();
                    let site = b.site.as_ref().map(|s| (s.stage, s.work_done, s.work_total));
                    let w = g.entities.get(b.worker).map(|w| (w.pos, match &w.kind { Kind::Settler(s) => format!("{:?}", std::mem::discriminant(&s.activity)), _ => String::new() }));
                    println!("{:>4}s site {:?} worker {:?} role {:?} piles {}", t * 71 / 1000, site, w, b.role, logs);
                }
            }
        }
    }
    Ok(())
}
