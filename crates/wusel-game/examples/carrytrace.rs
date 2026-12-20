//! Trace one carrier carrying a good: per tick the step and animation state
//! (debugging animation stutter). `carrytrace <map> <good-name> [ticks]`
fn main() -> anyhow::Result<()> {
    use wusel_game::entity::Kind;
    let a: Vec<String> = std::env::args().collect();
    let path = std::path::PathBuf::from(&a[1]);
    let good = wusel_formats::defines::value(wusel_formats::defines::GOODS, &a[2]).expect("good") as u8;
    let ticks: u32 = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(6000);
    let map = wusel_formats::map::MapFile::open(&path)?;
    let data = wusel_formats::install::find().unwrap();
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules)?;
    for p in 1..=g.players.len() as u8 {
        g.set_ai(p, 2);
    }
    let mut who = None;
    let mut lines = 0;
    for _ in 0..ticks {
        g.step(&[]);
        if who.is_none() {
            who = g.entities.iter().find(|e| matches!(&e.kind, Kind::Settler(s) if s.stype == wusel_game::ids::settler::CARRIER && s.carrying == good && s.step_ticks > 0 && g.tick - s.step_start < 2)).map(|e| e.id);
        }
        let Some(id) = who else { continue };
        let Some(e) = g.entities.get(id) else { break };
        let Kind::Settler(s) = &e.kind else { break };
        println!("t{} pos {:?} from {:?} dir {} step {}+{} anim {}@{} carry {} act {:?}", g.tick, e.pos, s.from, s.dir, s.step_start, s.step_ticks, s.anim, s.anim_start, s.carrying, std::mem::discriminant(&s.activity));
        lines += 1;
        if lines > 300 { break }
    }
    Ok(())
}
