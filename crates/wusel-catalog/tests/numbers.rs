// SPDX-License-Identifier: GPL-3.0-or-later

//! What the numbers of buildings and units are called, with the installed
//! games (`WUSEL_DATA_S2`, `WUSEL_DATA_S3`).

use wusel_catalog::{Language, numbers};
use wusel_match::{GameId, Rulebook, files, stats::stats};

#[test]
fn names_come_from_the_games() {
    for (game, variable) in [(GameId::S2, "WUSEL_DATA_S2"), (GameId::S3, "WUSEL_DATA_S3")] {
        if std::env::var_os(variable).is_none_or(|v| v.is_empty()) {
            eprintln!("skipped: {variable} is not set");
            continue;
        }
        let stats = stats(game, &Rulebook::default());
        for language in [Language::English, Language::German, Language::French, Language::Russian, Language::Chinese, Language::Polish] {
            let words = numbers::words(game, &stats, &files::folders(game), language);
            let title = |name: &str| {
                let s = stats.iter().find(|s| s.name == name).unwrap();
                words.title(s).unwrap_or_default()
            };
            for s in &stats {
                assert!(words.title(s).is_some_and(|t| !t.is_empty() && !t.contains(['\n', '$'])), "{game:?} {language:?} {}", s.name);
            }
            // building and settler are not the same
            let (house, person) = if game == GameId::S2 { ("woodcutter.cost.boards", "woodcutter.time") } else { ("mill.cost.boards", "miller.step") };
            println!("{game:?} {language:?}: {} | {} | {}", title(house), title(person), words.fields["cost.boards"]);
            if language == Language::German {
                let mut all: Vec<_> = words.titles.iter().map(|(k, t)| format!("{k}={t}")).collect();
                all.sort();
                println!("{}", all.join(", "));
            }
            let german = language == Language::German;
            assert_eq!(title(house).contains("hle") || title(house).contains("Holzf"), german, "{}", title(house));
        }
    }
}
