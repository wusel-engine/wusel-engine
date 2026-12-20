//! Which sites a computer player places when: `aitrace <map|RD_key> [ticks]`.
fn main() -> anyhow::Result<()> {
    use wusel_game::entity::Kind;
    let a: Vec<String> = std::env::args().collect();
    let map = wusel_game::randmap::open_map(std::path::Path::new(&a[1]))?;
    let ticks: u32 = a.get(2).map_or(6000, |s| s.parse().unwrap());
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&wusel_formats::install::find().unwrap(), false)?);
    let mut g = wusel_game::game::Game::from_map(&map, rules)?;
    {
        let s = g.players[0].start;
        let (mut trees, mut spots) = (0, 0);
        for e in wusel_game::grid::Spiral::get().up_to(40) {
            let c = s.offset(e.dx as i32, e.dy as i32);
            if !g.world.inside(c) || g.world.owner[g.world.idx(c)] != 1 { continue }
            if g.world.resource[g.world.idx(c)] >> 4 == 7 { trees += 1 }
            if g.check_build(1, 1, c).is_some() {
                let near = wusel_game::grid::Spiral::get().up_to(8).iter().filter(|f| { let q = c.offset(f.dx as i32, f.dy as i32); g.world.inside(q) && g.world.resource[g.world.idx(q)] >> 4 == 7 }).count();
                if near >= 5 { spots += 1 }
            }
        }
        println!("start {s:?}: own trees {trees}, woodcutter spots with >=5 trees within 8: {spots}");
    }
    g.set_ai(1, 2);
    let mut seen = std::collections::BTreeSet::new();
    let mut done = std::collections::BTreeSet::new();
    for _ in 0..ticks {
        g.step(&[]);
        for e in g.entities.iter().filter(|e| e.alive && e.owner == 1) {
            if let Kind::Building(b) = &e.kind {
                let st = g.stock(1);
                if seen.insert(e.id) {
                    println!("t{} site {} at {:?} (boards {} stone {} logs {})", g.tick, b.btype, e.pos, st[7], st[32], st[22]);
                }
                if b.site.is_none() && done.insert(e.id) && g.tick > 1 {
                    println!("t{}   done {}", g.tick, b.btype);
                }
            }
        }
    }
    let mut fin = std::collections::BTreeMap::new();
    for e in g.entities.iter().filter(|e| e.alive && e.owner == 1) {
        if let Kind::Building(b) = &e.kind { if b.site.is_none() { *fin.entry(b.btype).or_insert(0) += 1; } }
    }
    println!("SUMMARY finished {fin:?} logs made {} boards made {} stone made {}", g.players[0].produced[22], g.players[0].produced[7], g.players[0].produced[32]);
    Ok(())
}
