//! Tower/castle slot occupation over time: towers <map> <ticks> <every>
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let map = wusel_formats::map::MapFile::open(std::path::Path::new(&a[1]))?;
    let data = wusel_formats::install::find().unwrap();
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut g = wusel_game::game::Game::from_map(&map, rules)?;
    let n: u32 = a.get(2).map(|s| s.parse().unwrap()).unwrap_or(0);
    let every: u32 = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(500);
    for t in 0..=n {
        if t % every == 0 {
            for (id, tw) in &g.mil.towers {
                let e = g.entities.get(*id).unwrap();
                if e.owner != 1 { continue; }
                let occ: Vec<String> = tw.slots.iter().map(|&s| {
                    if s == 0 { "-".into() } else {
                        let se = g.entities.get(s).unwrap();
                        let vis = match &se.kind { wusel_game::entity::Kind::Settler(st) => st.visible, _ => false };
                        format!("{s}{}{}", if s == tw.guard {"G"} else {""}, if vis {"v"} else {""})
                    }
                }).collect();
                println!("t{t} tower {id} occ {} slots {}", tw.occupied, occ.join(" "));
            }
        }
        g.step(&[]);
    }
    Ok(())
}
