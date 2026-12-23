//! The table of a match after N ticks: accounts <map> <ticks> [AI level]
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let path = std::path::Path::new(&a[1]);
    let map = wusel_formats::map::MapFile::open(path)?;
    let data = wusel_formats::install::find().ok_or_else(|| anyhow::anyhow!("no game files"))?;
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut g = wusel_game::game::Game::from_map_path(&map, path, rules)?;
    if let Some(level) = a.get(3) {
        for p in 2..=g.players.len() as u8 {
            g.set_ai(p, level.parse()?);
        }
    }
    for t in 0..=a[2].parse::<u32>()? {
        if t % 1000 == 0 || t.to_string() == a[2] {
            for (i, l) in g.accounts().iter().enumerate() {
                println!("{t} player {}: {l:?}", i + 1);
            }
        }
        g.step(&[]);
    }
    Ok(())
}
