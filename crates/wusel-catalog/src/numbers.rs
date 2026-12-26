// SPDX-License-Identifier: GPL-3.0-or-later

//! What the numbers of buildings and units ([`wusel_match::stats`]) are called
//! in the player's language, for the page where people change them. Names of
//! buildings, goods and spells come from the game's own files; what these do
//! not name, and what a number means, comes from [`CATALOGS`].
//!
//! ```no_run
//! use wusel_catalog::{Language, numbers::words};
//! use wusel_match::{GameId, Rulebook, files, stats::stats};
//!
//! let stats = stats(GameId::S2, &Rulebook::default());
//! let words = words(GameId::S2, &stats, &files::folders(GameId::S2), Language::German);
//! for s in &stats {
//!     println!("{}: {} = {}", words.title(s).unwrap_or(&s.of), words.fields[&s.field], s.original);
//! }
//! ```

use crate::{Language, files::Files, messages, texts::{S2Texts, S3Texts}};
use std::collections::HashMap;
use std::path::PathBuf;
use wusel_match::{GameId, stats::{Stat, Subject}};

/// Language tag and catalog, like [`messages::CATALOGS`].
pub const CATALOGS: [(&str, &str); 7] = [
    ("en", include_str!("../i18n/numbers/en.ftl")),
    ("de", include_str!("../i18n/numbers/de.ftl")),
    ("fr", include_str!("../i18n/numbers/fr.ftl")),
    ("es", include_str!("../i18n/numbers/es.ftl")),
    ("ru", include_str!("../i18n/numbers/ru.ftl")),
    ("zh-Hans", include_str!("../i18n/numbers/zh-Hans.ftl")),
    ("pl", include_str!("../i18n/numbers/pl.ftl")),
];

/// What to show for the numbers of one game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    /// By [`title_key`], as a building and a unit can have the same name.
    /// Those of Settlers IV are missing: its files name them by what their
    /// buttons say, which only its interface knows.
    pub titles: HashMap<String, String>,
    /// What a number is called, by [`Stat::field`].
    pub fields: HashMap<String, String>,
    /// What it means, by [`Stat::field`], or by [`help_key`] where the same word means something
    /// else for a building, a unit or a spell. See [`Words::help`].
    pub helps: HashMap<String, String>,
}

impl Words {
    pub fn title(&self, s: &Stat) -> Option<&str> {
        self.titles.get(&title_key(s)).map(String::as_str)
    }

    pub fn help(&self, s: &Stat) -> Option<&str> {
        help_of(&self.helps, s)
    }
}

/// What a number means, from [`Words::helps`].
pub fn help_of<'a>(helps: &'a HashMap<String, String>, s: &Stat) -> Option<&'a str> {
    helps.get(&help_key(s)).or_else(|| helps.get(&s.field)).map(String::as_str)
}

/// `unit:mana`.
pub fn help_key(s: &Stat) -> String {
    key_of(s.subject, &s.field)
}

/// `building:Woodcutter`.
pub fn title_key(s: &Stat) -> String {
    key_of(s.subject, &s.of)
}

pub fn key_of(subject: Subject, of: &str) -> String {
    format!("{}:{of}", kind(subject))
}

fn kind(s: Subject) -> &'static str {
    match s {
        Subject::Building => "building",
        Subject::Unit => "unit",
        Subject::Good => "good",
        Subject::Spell => "spell",
        Subject::General => "general",
    }
}

/// `folders`: all copies of the game, the one in use first; without any the
/// titles are ours, or missing.
pub fn words(game: GameId, stats: &[Stat], folders: &[PathBuf], language: Language) -> Words {
    let mut names = Names::open(game, folders, language);
    let mut out = Words::default();
    let mut goods = HashMap::new();
    for s in stats {
        let word = s.name.split('.').next().unwrap_or_default();
        let title = out.titles.get(&title_key(s)).cloned().or_else(|| names.of(s, word));
        let Some(title) = title else { continue };
        if s.subject == Subject::Good {
            goods.insert(word, title.clone());
        }
        out.titles.insert(title_key(s), title);
    }
    for field in stats.iter().map(|s| s.field.as_str()) {
        if out.fields.contains_key(field) {
            continue;
        }
        // the good or the number at the end stands inside the text
        let of_good = |key: &str, good: &str| {
            let name = goods.get(good).cloned().or_else(|| own(language, &format!("good-{good}")));
            (key.to_string(), "{ $good }", name.unwrap_or_else(|| good.to_string()))
        };
        let (key, placeholder, inside) = match field.rsplit_once('.') {
            Some(("input", good)) => of_good("input", good),
            Some(("share", good)) => of_good("share-of", good),
            Some(("promotion.mana", n)) => ("promotion-mana".to_string(), "{ $n }", n.to_string()),
            _ => (field.replace(['.', '_'], "-"), "", String::new()),
        };
        let Some(name) = own(language, &key) else { continue };
        let name = if placeholder.is_empty() { name } else { name.replace(placeholder, &inside) };
        out.fields.insert(field.to_string(), name);
        if let Some(help) = own(language, &format!("{key}-help")) {
            out.helps.insert(field.to_string(), help);
        }
    }
    for s in stats {
        let key = help_key(s);
        if out.helps.contains_key(&key) {
            continue;
        }
        if let Some(help) = own(language, &format!("{}-{}-help", kind(s.subject), s.field.replace(['.', '_'], "-"))) {
            out.helps.insert(key, help);
        }
    }
    out
}

/// What buildings, units and goods are called that have no numbers to change, by [`key_of`]:
/// the names are those of the rules, `MILL` in Settlers III, `Mill` in II and I. Those of
/// Settlers IV and Widelands are elsewhere, see [`Words::titles`].
pub fn names<'a>(game: GameId, things: impl Iterator<Item = (Subject, &'a str)>, folders: &[PathBuf], language: Language) -> HashMap<String, String> {
    let mut names = Names::open(game, folders, language);
    things.filter_map(|(subject, of)| Some((key_of(subject, of), names.look_up(subject, of, &word_of(game, subject, of))?))).collect()
}

/// Our own name for something of Settlers IV or Widelands that their files do not name:
/// `SETTLER_BREWER`, `BUILDING_EYECATCHER03`, `barbarians_ship`.
pub fn own_name(subject: Subject, of: &str, language: Language) -> Option<String> {
    let word = match of.split_once('_') {
        Some((_, word)) => word.to_lowercase().replace('_', ""),
        None => of.to_lowercase(),
    };
    let kind_of = word.trim_end_matches(|c: char| c.is_ascii_digit());
    let title = |word: &str| own(language, &format!("{}-{word}", kind(subject)));
    // (many of a kind have numbers)
    let number = || word[kind_of.len()..].parse::<u32>().ok();
    title(&word).or_else(|| Some(format!("{} {}", title(kind_of)?, number()?)))
}

/// What the names of its numbers begin with ([`Stat::name`]), also if it has none.
fn word_of(game: GameId, subject: Subject, of: &str) -> String {
    let word = of.to_lowercase().replace('_', "");
    let other = match (game, subject, word.as_str()) {
        (GameId::S3, Subject::Good, "plank") => "boards",
        (GameId::S3, Subject::Good, "trunk") => "wood",
        (GameId::S3, Subject::Good, "crop") => "grain",
        (GameId::S1 | GameId::S2, Subject::Good, "stones") => "stone",
        (GameId::S1 | GameId::S2, Subject::Good, "waterempty") => "bucket",
        // (each nation has its own)
        (GameId::S1 | GameId::S2, Subject::Good, w) if w.starts_with("shield") => "shield",
        _ => return word,
    };
    other.to_string()
}

/// Our words, without `stat-` in front of the key.
fn own(language: Language, key: &str) -> Option<String> {
    own_in(language, key).or_else(|| own_in(Language::English, key))
}

fn own_in(language: Language, key: &str) -> Option<String> {
    messages::find(&CATALOGS, language, &format!("stat-{key}")).map(str::to_string)
}

/// The names in a game's files.
struct Names {
    language: Language,
    s2: Vec<(Files, S2Texts)>,
    s3: Vec<S3Texts>,
}

impl Names {
    fn open(game: GameId, folders: &[PathBuf], language: Language) -> Self {
        let files = |is: bool| folders.iter().filter(move |_| is).map(|f| Files::new(f));
        Names {
            language,
            // (the first Settlers has the same things)
            s2: files(matches!(game, GameId::S1 | GameId::S2)).map(|f| (f, S2Texts::new(language))).collect(),
            s3: files(game == GameId::S3).map(|mut f| S3Texts::open(&mut f, language)).collect(),
        }
    }

    fn of(&mut self, s: &Stat, word: &str) -> Option<String> {
        self.look_up(s.subject, &s.of, word)
    }

    fn look_up(&mut self, subject: Subject, of: &str, word: &str) -> Option<String> {
        let key = if subject == Subject::General { "general".to_string() } else { format!("{}-{word}", kind(subject)) };
        let s2 = s2_entry(subject, of).and_then(|n| self.s2.iter_mut().find_map(|(files, texts)| texts.get(files, "NAMES", n)));
        let found = s2.or_else(|| s3_entry(subject, word).and_then(|n| self.s3.iter().find_map(|t| t.names(n))));
        found.map(|t| t.replace('\n', " ")).or_else(|| own(self.language, &key))
    }
}

/// Settlers II, file `NAMES`: goods, buildings (from 50) and jobs (from 120).
fn s2_entry(subject: Subject, of: &str) -> Option<usize> {
    const GOODS: [&str; 31] = [
        "Wood", "Boards", "Stones", "Ham", "Grain", "Flour", "Fish", "Meat", "Bread", "Water", "Beer", "Coal", "IronOre", "Gold", "Iron",
        "Coins", "Tongs", "Axe", "Saw", "PickAxe", "Hammer", "Shovel", "Crucible", "RodAndLine", "Scythe", "Cleaver", "RollingPin", "Bow",
        "Sword", "ShieldRomans", "Boat",
    ];
    const BUILDINGS: [&str; 32] = [
        "Woodcutter", "Forester", "Quarry", "Fishery", "Hunter", "Sawmill", "Farm", "PigFarm", "DonkeyBreeder", "Slaughterhouse", "Mill",
        "Bakery", "IronSmelter", "Metalworks", "Armory", "Mint", "Shipyard", "Brewery", "GoldMine", "IronMine", "CoalMine", "GraniteMine",
        "Storehouse", "HarborBuilding", "Headquarters", "Barracks", "Guardhouse", "Watchtower", "Fortress", "LookoutTower", "Well", "Catapult",
    ];
    const JOBS: [&str; 30] = [
        "Helper", "Woodcutter", "Fisher", "Forester", "Carpenter", "Stonemason", "Hunter", "Farmer", "Miller", "Baker", "Butcher", "Miner",
        "Brewer", "PigBreeder", "DonkeyBreeder", "IronFounder", "Minter", "Metalworker", "Armorer", "Builder", "Planner", "Geologist",
        "Private", "PrivateFirstClass", "Sergeant", "Officer", "General", "Scout", "Shipwright", "PackDonkey",
    ];
    let (list, first): (&[&str], usize) = match subject {
        Subject::Good => (&GOODS, 0),
        Subject::Building => (&BUILDINGS, 50),
        Subject::Unit => (&JOBS, 120),
        _ => return None,
    };
    list.iter().position(|n| *n == of).map(|n| first + n)
}

/// Settlers III, the texts of a match: it names buildings and spells, but
/// neither goods nor settlers.
fn s3_entry(subject: Subject, word: &str) -> Option<usize> {
    #[rustfmt::skip]
    const BUILDINGS: [(&str, usize); 45] = [
        ("stock", 1), ("lumberjack", 2), ("stonecutter", 3), ("sawmill", 4), ("forester", 5), ("lookouttower", 6), ("coalmine", 7),
        ("goldmine", 8), ("ironmine", 9), ("goldmelt", 10), ("ironmelt", 11), ("toolsmith", 12), ("weaponsmith", 13), ("winegrower", 14),
        ("tower", 15), ("bigtower", 16), ("mill", 17), ("castle", 18), ("barrack", 19), ("baker", 20), ("slaughterhouse", 21),
        ("distillery", 22), ("pigfarm", 23), ("farm", 24), ("fisher", 25), ("smalllivinghouse", 26), ("mediumlivinghouse", 27),
        ("biglivinghouse", 28), ("sulfurmine", 29), ("waterworks", 30), ("dockyard", 32), ("harbor", 33), ("marketplace", 34),
        ("hospital", 35), ("ricefarm", 36), ("gemsmine", 37), ("brewery", 38), ("charcoalburner", 39), ("powdermaker", 40),
        ("bigtemple", 43), ("temple", 44), ("donkeyfarm", 49), ("beekeeping", 351), ("meadbrewery", 352), ("laboratory", 353),
    ];
    #[rustfmt::skip]
    const SPELLS: [(&str, usize); 29] = [
        ("romaneye", 50), ("irrigate", 51), ("greenthumb", 52), ("defeatism", 53), ("gifts", 54), ("gilding", 55), ("cursemountain", 56),
        ("defect", 57), ("desertification", 58), ("drainmoor", 59), ("convertfood", 60), ("burnforest", 61), ("increasemorale", 63),
        ("sendfoes", 64), ("cursebowman", 65), ("meltsnow", 66), ("summonstone", 67), ("summonfish", 68), ("meltstone", 70),
        ("shield", 71), ("motivateswordsman", 72), ("callhelp", 73), ("amazoneye", 365), ("summonforest", 364), ("sendgoods", 362),
        ("callgoods", 363), ("removegold", 361), ("freezefoes", 358), ("destroyarrows", 359),
    ];
    let of = |list: &[(&str, usize)]| list.iter().find(|n| n.0 == word).map(|n| n.1);
    match subject {
        Subject::Building => of(&BUILDINGS),
        Subject::Spell => of(&SPELLS),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_match::{Rulebook, stats::stats};

    const LANGUAGES: [Language; 7] =
        [Language::English, Language::German, Language::French, Language::Spanish, Language::Russian, Language::Chinese, Language::Polish];

    #[test]
    fn every_language_has_every_word() {
        let keys = |c| messages::lines(c).map(|(k, v)| (k, v.contains("{ $good }"), v.contains("{ $n }"))).collect::<Vec<_>>();
        let english = keys(CATALOGS[0].1);
        for (tag, catalog) in CATALOGS {
            assert_eq!(keys(catalog), english, "{tag}");
            assert!(messages::lines(catalog).all(|(_, v)| !v.trim().is_empty()), "{tag}");
        }
        let mut once: Vec<&str> = english.iter().map(|k| k.0).collect();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), english.len());
    }

    /// The word for a good is that of the numbers it has.
    #[test]
    fn goods_have_the_words_of_their_numbers() {
        for game in [GameId::S1, GameId::S2, GameId::S3] {
            let stats = stats(game, &Rulebook::default());
            let goods: Vec<&Stat> = stats.iter().filter(|s| s.subject == Subject::Good).collect();
            assert!(!goods.is_empty(), "{game:?}");
            for s in goods {
                assert_eq!(Some(word_of(game, s.subject, &s.of).as_str()), s.name.split('.').next(), "{game:?} {}", s.of);
            }
        }
    }

    /// Without the game's files, too: then a title is ours or the name from
    /// the rules.
    #[test]
    fn every_number_has_a_name() {
        for (game, language) in [GameId::S2, GameId::S3].into_iter().flat_map(|g| LANGUAGES.map(|l| (g, l))) {
            let stats = stats(game, &Rulebook::default());
            let words = words(game, &stats, &[], language);
            let missing: Vec<&str> = stats.iter().filter(|s| !words.fields.contains_key(&s.field)).map(|s| s.name.as_str()).collect();
            assert_eq!(missing, Vec::<&str>::new(), "{game:?} {language:?}");
            assert!(words.fields.values().chain(words.helps.values()).all(|t| !t.contains('$')));
            let without: Vec<&str> = stats.iter().filter(|s| words.help(s).is_none()).map(|s| s.name.as_str()).collect();
            assert_eq!(without, Vec::<&str>::new(), "nobody says what it means, {game:?} {language:?}");
            let word = |s: &Stat| s.name.split('.').next().unwrap_or_default().to_string();
            let nameless = |s: &&Stat| words.title(s).is_none() && s2_entry(s.subject, &s.of).is_none() && s3_entry(s.subject, &word(s)).is_none();
            let nameless: Vec<&str> = stats.iter().filter(nameless).map(|s| s.name.as_str()).collect();
            assert_eq!(nameless, Vec::<&str>::new(), "{game:?} {language:?}");
        }
    }

    #[test]
    fn our_own_names_for_the_others() {
        let name = |subject, of| own_name(subject, of, Language::English);
        assert_eq!(name(Subject::Building, "BUILDING_EYECATCHER03").as_deref(), Some("Ornament 3"));
        assert_eq!(name(Subject::Unit, "SETTLER_BREWER").as_deref(), Some("Brewer"));
        assert_eq!(name(Subject::Unit, "barbarians_ship").as_deref(), Some("Ship"));
        assert_eq!(name(Subject::Unit, "SETTLER_NOBODY"), None);
    }

    /// No file names what a match adds.
    #[test]
    fn the_stone_mine_of_settlers_iii_has_a_name() {
        let of = |language| names(GameId::S3, std::iter::once((Subject::Building, "STONEMINE")), &[], language);
        assert_eq!(of(Language::German)["building:STONEMINE"], "Steinmine");
    }

    /// Whoever has only Settlers I has no file with names.
    #[test]
    fn the_first_settlers_have_names_without_the_second() {
        use wusel_s2::data::{BuildingType, Good, Job};
        let named = |subject, of: String| {
            let all = names(GameId::S1, std::iter::once((subject, of.as_str())), &[], Language::English);
            assert!(all.contains_key(&key_of(subject, &of)), "{subject:?} {of}");
        };
        // (nobody asks for an empty bucket, or for a building that is none)
        Good::ALL.into_iter().filter(|g| *g != Good::WaterEmpty).for_each(|g| named(Subject::Good, format!("{g:?}")));
        BuildingType::ALL.into_iter().filter(|b| *b != BuildingType::Unused).for_each(|b| named(Subject::Building, format!("{b:?}")));
        Job::ALL.into_iter().for_each(|j| named(Subject::Unit, format!("{j:?}")));
    }

    /// The numbers of Settlers IV are known only with its files, their names
    /// for ever are here.
    #[test]
    fn every_number_of_settlers_iv_has_a_name() {
        let names = include_str!("../../wusel-game/numbers.txt");
        assert!(names.lines().count() > 200);
        for name in names.lines().filter_map(|l| l.split(' ').next()) {
            // those of the whole game have no subject in front
            let fields = [name, name.split_once('.').map_or(name, |n| n.1)];
            let named = |f: &&str| f.starts_with("input.") || f.starts_with("share.") || own(Language::English, &f.replace(['.', '_'], "-")).is_some();
            assert!(fields.iter().any(|f| named(&f)), "{name}");
            let means = |f: &&str| f.starts_with("input.") || f.starts_with("share.") || f.starts_with("promotion.mana") || own(Language::English, &format!("{}-help", f.replace(['.', '_'], "-"))).is_some();
            assert!(fields.iter().any(|f| means(&f)), "nobody says what {name} means");
        }
    }

    /// The same word is a price here and a gain there.
    #[test]
    fn mana_means_something_else_for_a_temple() {
        let stats = stats(GameId::S3, &Rulebook::default());
        let words = words(GameId::S3, &stats, &[], Language::English);
        let help = |subject| words.help(stats.iter().find(|s| s.subject == subject && s.field == "mana").unwrap()).unwrap();
        assert!(help(Subject::Building).starts_with("How much mana the temple gives"));
        assert!(help(Subject::Spell).starts_with("What it takes"));
    }

    /// Its files name the spells of each tribe, not what the first of all of them is for.
    #[test]
    fn the_spells_of_settlers_iv_have_names() {
        for language in LANGUAGES {
            let names: Vec<String> = wusel_game::numbers::SPELL_WORDS.iter().filter_map(|w| own_in(language, &format!("spell-{w}"))).collect();
            assert!(names.len() == 8 && names.iter().enumerate().all(|(i, n)| n.contains(&(i + 1).to_string())), "{language:?}: {names:?}");
        }
    }

    #[test]
    fn a_good_stands_in_the_name() {
        let stats = stats(GameId::S3, &Rulebook::default());
        let words = words(GameId::S3, &stats, &[], Language::German);
        assert_eq!(words.fields["input.coal"], "Braucht: Kohle");
        assert_eq!(words.fields["promotion.mana.2"], "Mana für Beförderung 2");
        assert!(words.helps["step"].starts_with("Je kürzer"));
    }
}
