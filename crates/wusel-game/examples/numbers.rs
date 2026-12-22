//! The changeable numbers of the installed game (`WUSEL_DATA`):
//! `numbers` lists them all, `numbers fields` how often each field occurs;
//! `multiplayer` as well: with the data of network games.

use std::collections::BTreeMap;
use wusel_game::numbers::stats;
use wusel_game::rules::Rules;

fn main() -> anyhow::Result<()> {
    let data = wusel_formats::install::find().expect("needs an installation (WUSEL_DATA)");
    let asked = |word: &str| std::env::args().any(|a| a == word);
    let list = stats(&Rules::load(&data, asked("multiplayer"))?);
    if asked("fields") {
        let mut fields: BTreeMap<(String, String), usize> = BTreeMap::new();
        for s in &list {
            *fields.entry((format!("{:?}", s.subject), format!("{} ({:?})", s.field, s.unit))).or_default() += 1;
        }
        for ((subject, field), n) in fields {
            println!("{subject:9} {field:36} {n}");
        }
    } else {
        for s in &list {
            let tribe = s.tribe.map_or("-".into(), |t| t.to_string());
            println!("{tribe} {:34} {:?} {} ({}..={}) {}", s.name, s.unit, s.original, s.min, s.max, s.of);
        }
    }
    println!("{} numbers", list.len());
    Ok(())
}
