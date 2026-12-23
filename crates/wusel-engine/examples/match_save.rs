//! A match of computer players of Settlers IV as a savegame, for pictures with
//! `wusel-engine --load <file> --shot <png>`: `match_save <map|RD_key> <tribes, e.g. 3,0> <minutes>
//! <file.sav>` (0 Romans, 1 Vikings, 2 Maya, 3 Dark Tribe, 4 Trojans).
use std::path::Path;
use wusel_game::game::Game;
use wusel_game::script::{GameSetup, Slot};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let [_, map, tribes, minutes, out] = &a[..] else { anyhow::bail!("<map> <tribes> <minutes> <file.sav>") };
    let map = wusel_game::randmap::open_map(Path::new(map))?;
    let tribes = tribes.split(',').map(str::parse).collect::<Result<Vec<u8>, _>>()?;
    let data = wusel_formats::install::find().expect("no files of Settlers IV");
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 2;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind: 3 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes;
    setup.tribes.resize(setup.slots.len(), 0);
    let textures = if map.general()?.mcd2_textures() { 41 } else { 2 };
    let mut g = Game::from_map_with(&map, rules, setup)?;
    g.tweaks.sturdy_computers = true;
    g.tweaks.make_way = true;
    (0..minutes.parse::<u32>()? * 60 * wusel_game::game::TICKS_PER_SECOND).for_each(|_| g.step(&[]));
    wusel_engine::savegame::save(Path::new(out), &g.into(), &[], textures)
}
