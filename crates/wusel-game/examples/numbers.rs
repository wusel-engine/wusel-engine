//! The changeable numbers of the installed game (`WUSEL_DATA`):
//! `numbers` lists them all, `numbers fields` how often each field occurs;
//! `multiplayer` as well: with the data of network games; `digger.step=355`: with this change;
//! `data`: what the game's own files say then of buildings, people, vehicles and their work.

use std::collections::BTreeMap;
use wusel_game::numbers::stats;
use wusel_game::rules::Rules;

fn main() -> anyhow::Result<()> {
    let data = wusel_formats::install::find().expect("needs an installation (WUSEL_DATA)");
    let asked = |word: &str| std::env::args().any(|a| a == word);
    let changes = std::env::args().skip(1).filter_map(|a| Some((a.split_once('=')?.0.to_owned(), a.split_once('=')?.1.parse().ok()?)));
    let mut rules = Rules::load(&data, asked("multiplayer"))?.with_changes(&wusel_stats::Changes(changes.collect()));
    // (what counts now, not what it was)
    rules.forget_original();
    let list = stats(&rules);
    if asked("data") {
        fn sorted<T: std::fmt::Debug>(what: &str, tribes: &[std::collections::HashMap<i32, T>]) {
            for (tribe, all) in tribes.iter().enumerate() {
                for (id, x) in all.iter().collect::<BTreeMap<_, _>>() {
                    println!("{what} {tribe} {id} {x:?}");
                }
            }
        }
        sorted("building", &rules.data.buildings);
        sorted("settler", &rules.data.settlers);
        sorted("vehicle", &rules.data.vehicles);
        sorted("job", &rules.data.jobs);
        for (section, values) in rules.config.sections.iter().collect::<BTreeMap<_, _>>() {
            for (key, v) in values.iter().collect::<BTreeMap<_, _>>() {
                println!("config {section} {key} {v:?}");
            }
        }
    } else if asked("fields") {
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
