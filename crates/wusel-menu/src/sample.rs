// SPDX-License-Identifier: GPL-3.0-or-later

//! Made-up worlds for tests and pictures, for this crate and for skins: one
//! with a lot of everything, one with nearly nothing, and a client that
//! answers at once.

use crate::{Menu, Out, pages::TAGS, words, words::Say, world::*};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
    sync::{Arc, Once},
};
use wusel_catalog::{
    Campaign, Description, Land, MapEntry, Mission, SizeClass, Text as Words, What as Map, Win,
    campaigns::{Difficulty, Films, Kind, MissionMap},
};
use wusel_match::{
    GameId, Match, Order,
    ai::{self, About, Ai, Brain, Cheat, Computer},
    setup::{Device, Map as Place, RulesName, Setup, Tribe, Wish},
    starts::{self, Area, Rect, Spots},
};
use wusel_stats::{Changes, Stat, Subject, Unit};
use wusel_ui::{
    draw::{Cmd, List},
    geom::Rect as At,
    ui::{Event, Ui, What as Did},
};

const GAMES: [GameId; 3] = [GameId::S4, GameId::S2, GameId::S3];

/// Texts of a client for the options below: key, English, German.
const TEXTS: &[(&str, &str, &str)] = &[
    ("optcat-picture", "Picture", "Bild"),
    ("optcat-sound", "Sound", "Ton"),
    ("optcat-play", "While playing", "Beim Spielen"),
    ("optcat-rules", "Rules", "Regeln"),
    ("optcat-general", "Program", "Programm"),
    ("opt-hd", "Sharp pictures", "Scharfe Bilder"),
    ("opt-hd-desc", "Draws the HD graphics if they are installed.", "Zeichnet die HD-Grafik, wenn sie installiert ist."),
    ("opt-shadows", "Shadows", "Schatten"),
    ("opt-shadows-desc", "Softer shadows under buildings and people.", "Weichere Schatten unter Gebäuden und Menschen."),
    ("opt-zoom", "Largest zoom", "Größter Zoom"),
    ("opt-zoom-desc", "How far you can go away from the land.", "Wie weit du dich vom Land entfernen kannst."),
    ("opt-guests", "Tribes from other games", "Völker aus anderen Spielen"),
    ("opt-guests-desc", "Also offers the campaigns, maps and tribes of your other games.", "Bietet auch die Kampagnen, Karten und Völker deiner anderen Spiele an."),
    ("opt-music", "Music", "Musik"),
    ("opt-music-desc", "How loud the music is.", "Wie laut die Musik ist."),
    ("opt-effects", "Sounds", "Geräusche"),
    ("opt-effects-desc", "How loud hammers, saws and birds are.", "Wie laut Hämmer, Sägen und Vögel sind."),
    ("opt-voices", "Voices", "Stimmen"),
    ("opt-voices-desc", "Whether the settlers answer.", "Ob die Siedler antworten."),
    ("opt-repeat", "Build in a row", "Mehrmals bauen"),
    ("opt-repeat-desc", "Hold Shift to place the same building several times.", "Mit Umschalt dasselbe Gebäude mehrmals setzen."),
    ("opt-hints", "Hints about what is missing", "Hinweise, was gerade fehlt"),
    (
        "opt-hints-desc",
        "Says in a word above a building why it does not work, and shows on the map where the goods are that it waits for.",
        "Sagt über einem Gebäude in einem Wort, warum es nicht arbeitet, und zeigt auf der Karte, wo die Waren sind, auf die es wartet.",
    ),
    ("opt-speed", "Game speed", "Spielgeschwindigkeit"),
    ("opt-speed-desc", "Only when nobody else plays along.", "Nur wenn sonst niemand mitspielt."),
    ("opt-carriers", "Transport+", "Transport+"),
    ("opt-carriers-desc", "Carriers no longer jam on coal and other goods.", "Träger stauen sich nicht mehr an Kohle und anderen Waren."),
    ("opt-settlers", "Most settlers", "Höchstzahl Siedler"),
    ("opt-settlers-desc", "How many settlers a tribe can have.", "Wie viele Siedler ein Volk haben kann."),
    ("opt-swamp", "Dark land returns", "Dunkles Land kehrt zurück"),
    ("opt-swamp-desc", "Land that gardeners have healed can become dark again.", "Land, das Gärtner geheilt haben, kann wieder dunkel werden."),
    ("opt-widelands", "Widelands", "Widelands"),
    ("opt-widelands-desc", "The free game in the style of The Settlers II, as an add-on.", "Das freie Spiel im Stil von Siedler II, als Zusatz."),
    ("opt-updates", "Load new versions", "Neue Versionen laden"),
    ("opt-updates-desc", "They start the next time.", "Sie starten beim nächsten Mal."),
    ("opt-crashes", "Report crashes", "Abstürze melden"),
    ("opt-crashes-desc", "Without your name or your files.", "Ohne deinen Namen und deine Dateien."),
    ("opt-start-kind", "Start positions", "Startpositionen"),
    ("opt-start-kind-desc", "Where the settlements begin.", "Wo die Siedlungen beginnen."),
    ("opt-start-kind-map", "As on the map", "Laut Karte"),
    ("opt-start-kind-free", "Anywhere", "Überall"),
    ("opt-start-kind-areas", "Team areas", "Teamgebiete"),
    ("opt-start-choose", "Choose on the land", "Im Gelände wählen"),
    ("opt-start-choose-desc", "Everybody sees the empty land first and points at a place.", "Alle sehen zuerst das leere Land und zeigen auf einen Platz."),
    ("opt-start-time", "Time to choose", "Zeit zum Wählen"),
    ("opt-start-time-desc", "Whoever has no place by then gets a good one.", "Wer dann keinen Platz hat, bekommt einen guten."),
    ("opt-start-time-none", "No limit", "Unbegrenzt"),
    ("opt-start-time-60", "1 minute", "1 Minute"),
    ("opt-start-apart", "Distance between settlements", "Abstand der Siedlungen"),
    ("opt-start-apart-desc", "Nobody may begin nearer than this.", "Niemand darf näher beginnen."),
    ("opt-start-secret", "Hidden places", "Verdeckte Plätze"),
    ("opt-start-secret-desc", "You see only the places of your own team.", "Du siehst nur die Plätze deines eigenen Teams."),
    ("opt-handicap", "Handicap", "Handicap"),
    ("opt-handicap-desc", "An advantage or a burden for each player.", "Ein Vorteil oder eine Last für jeden Spieler."),
    ("opt-peace-time", "Peace time", "Friedenszeit"),
    (
        "opt-peace-time-desc",
        "Until this minute nobody can hurt, rob or take land from another side. A clock shows how long it lasts.",
        "Bis zu dieser Minute kann niemand einer anderen Seite schaden, sie bestehlen oder ihr Land nehmen. Eine Uhr zeigt die Restzeit.",
    ),
    ("sp-off", "Off", "Aus"),
    ("opt-peace-time-10", "10 minutes", "10 Minuten"),
    ("opt-peace-time-20", "20 minutes", "20 Minuten"),
    ("opt-same-tribes", "Choice of tribes", "Wahl der Völker"),
    (
        "opt-same-tribes-desc",
        "Everybody chooses. The same for allies or for all. Every tribe in each team: computer players take what is missing. Or chance decides and both sides are alike: whoever is opposite you gets your tribe.",
        "Jeder wählt selbst. Dasselbe für Verbündete oder alle. Alle Völker in jedem Team: Computerspieler nehmen, was fehlt. Oder der Zufall wählt, und beide Seiten sind gleich: Wer dir gegenüber ist, bekommt dein Volk.",
    ),
    ("opt-same-tribes-free", "Everybody chooses", "Jeder wählt selbst"),
    ("opt-same-tribes-team", "The same for each team", "Gleich in jedem Team"),
    ("opt-same-tribes-all", "The same for all", "Gleich für alle"),
    ("opt-same-tribes-each", "Every tribe in each team", "Jedes Volk in jedem Team"),
    ("opt-same-tribes-mirrored", "By chance, both sides alike", "Zufall, beide Seiten gleich"),
    ("opt-goal", "Goal of the match", "Spielziel"),
    ("opt-goal-desc", "How a free match is won.", "Wie ein freies Spiel gewonnen wird."),
    (
        "opt-goal-words",
        "Territorial Lord, Territorial Time, Collectors, Last one standing, the usual one, win condition",
        "Landherr, Landherr (Zeit), Sammler, Wer zuletzt steht, wie üblich, Siegbedingung",
    ),
    ("opt-goal-usual", "Defeat all opponents", "Alle Gegner besiegen"),
    ("opt-goal-usual-help", "The last team left wins.", "Das Team, das als letztes übrig bleibt, gewinnt."),
    ("opt-goal-territorial-lord", "More land than all others", "Mehr Land als alle anderen"),
    (
        "opt-goal-territorial-lord-help",
        "Whoever holds more than half of the land for 20 minutes without a break wins. Water does not count.",
        "Wer 20 Minuten ohne Unterbrechung mehr als die Hälfte des Landes hält, gewinnt. Wasser zählt nicht.",
    ),
    ("opt-goal-territorial-time", "Most land after a time", "Nach einer Zeit das meiste Land"),
    (
        "opt-goal-territorial-time-help",
        "Whoever has the most land after { $time } wins, or whoever holds more than half of it for 20 minutes without a break before that. Water does not count.",
        "Wer nach { $time } das meiste Land hat, gewinnt – oder wer vorher 20 Minuten ohne Unterbrechung mehr als die Hälfte hält. Wasser zählt nicht.",
    ),
    ("opt-goal-collectors", "Most goods in stock", "Die meisten Waren im Vorrat"),
    (
        "opt-goal-collectors-help",
        "Every good in stock counts, and more the more work is in it. Whoever has the most points after { $time } wins.",
        "Jede Ware im Vorrat zählt, und zwar umso mehr, je mehr Arbeit in ihr steckt. Wer nach { $time } die meisten Punkte hat, gewinnt.",
    ),
    ("opt-goal-most-settlers", "Most settlers", "Die meisten Siedler"),
    (
        "opt-goal-most-settlers-help",
        "All settlers and soldiers count. Whoever has the most after { $time } wins.",
        "Alle Siedler und Soldaten zählen. Wer nach { $time } die meisten hat, gewinnt.",
    ),
    ("opt-goal-last-soldier", "Last one with soldiers", "Als Letzter noch Soldaten haben"),
    (
        "opt-goal-last-soldier-help",
        "Whoever loses the last tower is not out yet: as long as there are soldiers, 10 minutes are left to take or build another one. The last team wins.",
        "Wer den letzten Turm verliert, ist noch nicht draußen: Solange es Soldaten gibt, bleiben 10 Minuten, um einen anderen zu erobern oder zu bauen. Die letzte Mannschaft gewinnt.",
    ),
    ("opt-goal-time", "Time until the goal", "Zeit bis zum Ziel"),
    (
        "opt-goal-time-desc",
        "When a match with a time is decided: Most land after a time, Most goods in stock and Most settlers. If two are even then, it goes on until one of them is ahead.",
        "Wann ein Spiel mit Zeit entschieden wird: Nach einer Zeit das meiste Land, Die meisten Waren im Vorrat und Die meisten Siedler. Haben dann zwei gleich viel, geht es weiter, bis einer vorne liegt.",
    ),
    ("opt-economy-match-120", "2 hours", "2 Stunden"),
    ("opt-economy-match-30", "30 minutes", "30 Minuten"),
    ("opt-economy-match-60", "1 hour", "1 Stunde"),
    ("quality-low", "Low", "Niedrig"),
    ("quality-medium", "Medium", "Mittel"),
    ("quality-high", "High", "Hoch"),
    ("keys-map", "On the map", "Auf der Karte"),
    ("keys-menu", "In menus", "In Menüs"),
    ("keys-game", "In a match", "In der Partie"),
    ("gen-land", "Land", "Land"),
    ("gen-goods", "What is there", "Was es gibt"),
    ("gen-players", "Players", "Spieler"),
    ("gen-looks", "Looks", "Aussehen"),
    ("stat-cost-boards", "Boards", "Bretter"),
    ("stat-cost-stone", "Stone", "Steine"),
    ("stat-work-time", "Time for one round of work", "Zeit für einen Arbeitsgang"),
];

/// The texts of this crate and of the client above, for which there are only `de` and English.
pub fn say(language: &str) -> Say {
    let de = language == "de";
    let own = if de { words::GERMAN } else { words::OTHERS.iter().find(|o| o.0 == language).map_or(words::ENGLISH, |o| o.1) };
    let client: HashMap<&str, &str> = TEXTS.iter().map(|t| (t.0, if de { t.2 } else { t.1 })).collect();
    let names = |l: &str| wusel_catalog::messages::CATALOGS.iter().find(|c| c.0 == l).map(|c| words::index(c.1));
    let (own, names) = (words::index(own), names(language).or_else(|| names("en")).unwrap_or_default());
    let language = language.to_string();
    Rc::new(move |key, with| {
        let text = |key: &str| client.get(key).or_else(|| own.get(key)).or_else(|| names.get(key));
        let form = words::numbered(&language, key, with);
        // (the client knows the keys)
        let with: Vec<_> = with.iter().copied().chain([("report", "F2")]).collect();
        Some(words::fill(form.and_then(|k| text(&k)).or_else(|| text(key))?, &with))
    })
}

// ---- computer players ----

struct Dummy(About);

struct Asleep;

impl Brain for Asleep {
    fn think(&mut self, _: &Match) -> Vec<Order> {
        Vec::new()
    }
}

impl Ai for Dummy {
    fn about(&self) -> &About {
        &self.0
    }

    fn has_tempers(&self) -> bool {
        self.0.id != "gudrun"
    }

    fn is_like_the_usual(&self) -> bool {
        self.0.id.starts_with("plan-")
    }

    fn is_on_trial(&self) -> bool {
        self.is_like_the_usual()
    }

    fn begin(&self, _: ai::Seat, _: &Match, _: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Asleep)
    }
}

/// Three more computer players for every game and two building orders of Settlers IV, once.
pub fn computers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let levels = |all: &[&str]| all.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let make = |id: &str, name: &str, author: &str, text: &str, all: &[&str], cheats: Vec<(u8, Cheat)>, choices: Vec<Cheat>, games: &[GameId]| {
            let (id, name, author, text) = (id.into(), name.into(), author.into(), text.into());
            ai::register(Dummy(About { id, name, author, text, tribes: ai::tribes_of(games), levels: levels(all), cheats, choices, original: false }));
        };
        let steps = ["easy", "normal", "hard"];
        make("bertha", "Bertha", "A. Player", "Builds a lot and hardly ever attacks.", &steps, Vec::new(), vec![Cheat::Sight, Cheat::Goods], &GAMES);
        make("gudrun", "Gudrun the Quick", "Somebody Else", "Attacks early, with everything.", &steps, vec![(1, Cheat::Sight), (3, Cheat::Goods)], Vec::new(), &GAMES);
        make("walter", "Walter", "", "Only knows Settlers II.", &["normal"], Vec::new(), Vec::new(), &[GameId::S2]);
        for (id, tribe) in [("plan-romans", None), ("plan-vikings-food", Some(1))] {
            let usual = ai::get(ai::S4_OWN).expect("the usual one").about().clone();
            let tribes = ai::tribes_of(&[GameId::S4]).into_iter().filter(|t| tribe.is_none_or(|n| t.number == n)).collect();
            ai::register(Dummy(About { id: id.into(), name: id.into(), author: String::new(), tribes, original: false, ..usual }));
        }
    });
}

// ---- worlds ----

fn words(s: &str) -> Words {
    Words::Game(s.into())
}

fn campaign(id: &str, game: GameId, title: &str, pack: Option<&str>, missions: usize, chosen: bool) -> Campaign {
    let mission = |n: usize| Mission {
        id: (n + 1).to_string(),
        title: words(["The landing", "Old stones", "Beyond the river", "The mountain pass", "Winter", "Homecoming"][n % 6]),
        story: Some(words("The ships lie on the beach and the first trees have been cut. Nobody has lived here for a long time, and yet there are paths in the forest.")),
        task: Some(words("Build a settlement and find out who made the paths.")),
        // (the eighth, which is the next one in the world with lots of everything, has both)
        tips: (n % 2 == 1).then(|| words("A lookout tower on the hill shows more than you think.")),
        speech: (n % 3 == 1).then(|| format!("/speech/{id}/{n}.mp3").into()),
        films: Films { before: n % 2 == 1, after: n % 3 == 0 },
        tribe: Some("roman".into()),
        map: MissionMap { name: format!("m{n}.map"), path: (n != 4 || missions < 8).then(|| format!("/maps/{id}/{n}.map").into()) },
        after: n.checked_sub(1).into_iter().collect(),
        place: (id == "s2:world").then_some(((40 + n as u16 * 57) % 520, (60 + n as u16 * 131) % 380)),
        outline: match id == "s2:world" {
            // (above its place)
            true => {
                let (x, y) = ((40 + n as u16 * 57) % 520, (60 + n as u16 * 131) % 380);
                vec![(x, y), (x + 20, y), (x + 20, y - 40), (x, y - 40)]
            }
            false => Vec::new(),
        },
    };
    let difficulties = if chosen { vec![Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] } else { Vec::new() };
    Campaign {
        id: id.into(),
        game,
        source: tag(game).into(),
        kind: if pack.is_some() { Kind::AddOn } else { Kind::Main },
        pack: pack.map(words),
        title: words(title),
        story: Some(words("A people looks for a new home and finds that somebody was there before.")),
        tribe: Some("roman".into()),
        difficulties,
        missions: (0..missions).map(mission).collect(),
        installed: game != GameId::S1,
        missing: Vec::new(),
    }
}

fn map(n: usize) -> MapEntry {
    const A: [&str; 12] = ["Green", "Lost", "Old", "Four", "Silent", "Great", "Broken", "Golden", "Upper", "Lonely", "Wide", "Crooked"];
    const B: [&str; 12] = ["Valley", "Islands", "River", "Mountains", "Coast", "Forest", "Bridges", "Lakes", "Plain", "Harbour", "Canyon", "Pass"];
    let game = GAMES[n % 3];
    let name = format!("{} {}{}", A[n * 7 % 12], B[(n * 5 + n / 12) % 12], if n < 144 { String::new() } else { format!(" {}", n / 144 + 1) });
    let side = [64, 128, 256, 320, 512, 768, 1024][n * 3 % 7];
    MapEntry {
        game,
        source: if n % 41 == 40 { "wl".into() } else { tag(game).into() },
        what: Map::File(format!("/maps/{}/{n}.map", tag(game)).into()),
        name: words(&name),
        titles: Vec::new(),
        author: (n % 3 == 0).then(|| "A. Player".into()),
        width: side,
        height: if n % 5 == 0 { side / 2 } else { side },
        players: [2, 4, 3, 6, 1, 8, 7][n % 7],
        land: (n % 4 > 0).then_some(Land::ALL[n % 6]),
        sea: (n % 4 > 0).then_some(n % 8 > 3),
        single_player: n % 7 == 4,
        coop: n % 19 == 0,
        asks: n % 14 == 0,
        needs: (n % 53 == 52).then(|| "the add-on “Amazons”".into()),
        new_world: n % 3 == 1 && n % 5 == 1,
        own: n % 11 == 0,
    }
}

fn option(key: &str, category: &str, kind: OptKind, presets: Option<[i32; 3]>, value: i32) -> Opt {
    Opt { key: key.into(), category: category.into(), games: Vec::new(), kind, presets, value, rule: false, lobby: false, restart: false, off: None, lacks: None, peoples: Vec::new(), row: Vec::new() }
}

fn options() -> Vec<Opt> {
    let quality = || OptKind::Choice(["low", "medium", "high"].map(|q| Named::key(q, &format!("quality-{q}"))).to_vec());
    let amount = |from, to, step, unit: &str| OptKind::Amount { from, to, step, unit: unit.into() };
    let s4 = |o: Opt| Opt { games: vec![GameId::S4], ..o };
    let choice = |all: &[&str], key: &str| OptKind::Choice(all.iter().map(|c| Named::key(c, &format!("{key}{c}"))).collect());
    let starts = |key: &str, kind: OptKind, p: [i32; 3]| Opt { rule: true, lobby: true, ..option(key, "optcat-rules", kind, Some(p), p[2]) };
    vec![
        Opt { restart: true, ..s4(option("hd", "optcat-picture", OptKind::Switch, Some([0, 1, 1]), 1)) },
        option("shadows", "optcat-picture", quality(), Some([0, 1, 2]), 2),
        option("zoom", "optcat-picture", amount(1, 8, 1, "x"), Some([1, 4, 8]), 4),
        option("music", "optcat-sound", amount(0, 100, 5, " %"), None, 60),
        option("effects", "optcat-sound", amount(0, 100, 5, " %"), None, 80),
        option("voices", "optcat-sound", OptKind::Switch, None, 1),
        option("repeat", "optcat-play", OptKind::Switch, Some([0, 1, 1]), 1),
        option("hints", "optcat-play", OptKind::Switch, Some([0, 0, 1]), 1),
        option("speed", "optcat-play", amount(50, 400, 25, " %"), Some([100, 100, 100]), 100),
        Opt { rule: true, lobby: true, ..s4(option("carriers", "optcat-rules", OptKind::Switch, Some([0, 1, 1]), 1)) },
        Opt { rule: true, lobby: true, ..option("settlers", "optcat-rules", amount(1000, 20000, 1000, " "), Some([4000, 4000, 8000]), 4000) },
        Opt { rule: true, games: vec![GameId::S2], ..option("swamp", "optcat-rules", OptKind::Switch, Some([1, 1, 0]), 0) },
        Opt { rule: true, games: vec![GameId::S3, GameId::S4], ..option("handicap", "optcat-rules", OptKind::Switch, Some([0, 0, 1]), 1) },
        starts("start_kind", choice(&["map", "free", "areas"], "opt-start-kind-"), [0, 0, 0]),
        starts("start_choose", OptKind::Switch, [0, 0, 1]),
        starts("start_time", choice(&["none", "60"], "opt-start-time-"), [0, 0, 1]),
        starts("start_apart", amount(0, 200, 5, " "), [0, 0, 20]),
        starts("start_secret", OptKind::Switch, [0, 0, 0]),
        option("guests", "optcat-general", OptKind::Switch, None, 0),
        option("widelands", "optcat-general", OptKind::Switch, None, 1),
        option("updates", "optcat-general", OptKind::Switch, None, 1),
        Opt { off: Some("Your launcher decides this.".into()), ..option("crashes", "optcat-general", OptKind::Switch, None, 1) },
    ]
}

/// What people choose for a match with others: the first rules on its page, and how it is won.
pub fn rules_of_matches() -> Vec<Opt> {
    let rule = |key: &str, games: &[GameId], names: &[(&str, &str)], usual: i32| {
        let kind = OptKind::Choice(names.iter().map(|n| Named::key(n.0, n.1)).collect());
        Opt { rule: true, lobby: true, games: games.to_vec(), ..option(key, "optcat-rules", kind, Some([0, 0, usual]), usual) }
    };
    let tribes = ["free", "team", "all", "each", "mirrored"].map(|n| (n, format!("opt-same-tribes-{n}")));
    let goals = ["usual", "territorial-lord", "territorial-time", "collectors", "most-settlers", "last-soldier"].map(|n| (n, format!("opt-goal-{n}")));
    let both = [GameId::S3, GameId::S4];
    vec![
        rule("peace_time", &[], &[("off", "sp-off"), ("10", "opt-peace-time-10"), ("20", "opt-peace-time-20")], 0),
        rule("same_tribes", &[], &tribes.each_ref().map(|n| (n.0, n.1.as_str())), 4),
        rule("goal", &both, &goals.each_ref().map(|n| (n.0, n.1.as_str())), 0),
        rule("goal_time", &both, &[("120", "opt-economy-match-120"), ("30", "opt-economy-match-30"), ("60", "opt-economy-match-60")], 0),
    ]
}

/// Lists of keys by their names.
fn named(all: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    all.iter().map(|(name, keys)| (name.to_string(), keys.iter().map(|k| k.to_string()).collect())).collect()
}

/// The tabs of the options.
fn groups() -> Vec<OptTab> {
    let of = |name: &str, first: &[(&str, &[&str])]| OptTab { name: name.into(), first: named(first), more: Vec::new() };
    let rules: [(&str, &[&str]); 2] = [("start", &["start_kind", "start_choose"]), ("players", &["guests"])];
    vec![
        of("general", &[("", &["hints", "updates", "widelands"])]),
        of("screen", &[("", &["zoom", "music", "effects"])]),
        of("steering", &[("", &["repeat"])]),
        of("s2", &[("", &["swamp"])]),
        of("s4", &[("", &["hd", "carriers"])]),
        OptTab { more: ["speed", "settlers", "handicap", "start_time", "start_apart", "start_secret"].map(String::from).to_vec(), ..of("match", &rules) },
    ]
}

/// The pages about one thing.
fn topics() -> Vec<(String, Vec<String>)> {
    named(&[("steering", &["zoom", "repeat", "swamp"])])
}

fn news() -> Vec<News> {
    let of = |version: &str, new, lines: &[&str]| News { version: version.into(), date: "24.12.2026".into(), lines: lines.iter().map(|l| format!("• {l}")).collect(), new, ..News::default() };
    let long = "The Settlers III and IV: you can set how much of a good shall lie in stock, on the page of the goods in stock or in the window of the workshop; workshops pause while there is enough.";
    // (the one that comes next brings more than any page has room for)
    let coming = [
        "The Settlers II: ships carry more goods.",
        "The Settlers IV: carriers go round the land of others again.",
        "The land glides as one piece: houses, trees and settlers no longer tremble while the view moves slowly, behind the menu and in a match. This is the same on every computer, however fast it is, and with every picture there is.",
        long,
        "The Settlers IV: a second click on a group shows where it is.",
        "Random maps: a mountain in the middle with gold and one pass up for each player.",
        "Widelands: a ship grows with each good that is brought to it.",
        "The Settlers III: at the start your settlers stand close together as in the original.",
        "The list of all campaigns shows each one as a painted card with its picture.",
    ];
    let coming: Vec<String> = (0..4).flat_map(|n| coming.map(|l| if n == 0 { l.to_string() } else { format!("{l} ({n})") })).collect();
    let coming: Vec<&str> = coming.iter().map(|l| &**l).collect();
    let mut all = vec![
        of("0.3.1", false, &coming),
        of("0.3.0", true, &["One menu for all games.", "Campaigns of all games next to each other."]),
        of("0.2.41", true, &[long, "Matches with many players begin sooner.", long, "The attack window says how many are near.", "The Settlers IV: the rings of a fisher go on over water.", long]),
    ];
    all.extend((1..12).rev().map(|n| of(&format!("0.2.{n}"), false, &["Small fixes and improvements."])));
    all
}

/// The three that are always there.
fn built_in() -> Vec<Preset> {
    let ids = ["vanilla", "vanilla-plus", "recommended"];
    ids.iter().enumerate().map(|(n, id)| Preset { id: (*id).into(), built_in: true, base: n, ..Preset::default() }).collect()
}

/// Those with a balance that others made: the newest ones, and all versions.
fn balances() -> impl Iterator<Item = Preset> {
    use wusel_options::balances::{newest, of, versions};
    newest().chain(versions()).filter_map(|p| {
        let (b, stays) = of(&p.id)?;
        let numbers = p.all_numbers().clone();
        Some(Preset { id: p.id, built_in: true, since: b.date.clone(), stays, base: 2, numbers, ..Preset::default() })
    })
}

fn numbers(game: GameId, subjects: usize) -> Numbers {
    // (the Dark Tribe of IV has numbers too)
    let tribes = if game == GameId::S4 { vec![0, 1, 2, 3, 4] } else { game.tribes().to_vec() };
    const NAMES: [&str; 10] = ["Woodcutter", "Forester", "Sawmill", "Stonecutter", "Fisher", "Hunter", "Watchtower", "Castle", "Smithy", "Mill"];
    let mut stats = Vec::new();
    let mut titles = HashMap::new();
    if game == GameId::S4 {
        let (name, unit) = (wusel_options::balances::KEY.to_string(), Unit::Balance);
        stats.push(Stat { name: name.clone(), old: &[], subject: Subject::General, of: String::new(), field: name, tribe: None, unit, original: 0, min: 0, max: 9999 });
    }
    for n in 0..subjects {
        let (of, subject) = if n % 3 == 2 { (format!("SETTLER_{n}"), Subject::Unit) } else { (format!("BUILDING_{n}"), Subject::Building) };
        titles.insert(of.clone(), format!("{}{}", NAMES[n % 10], if n < 10 { String::new() } else { format!(" {}", n / 10 + 1) }));
        let mut add = |field: &str, unit: Unit, original: i32, min: i32, max: i32, by_tribe: bool| {
            let of_tribe: Vec<Option<u8>> = if by_tribe { tribes.iter().map(|t| Some(*t)).collect() } else { vec![None] };
            for t in of_tribe {
                let original = original + t.map_or(0, |t| i32::from(t) % 2);
                stats.push(Stat { name: format!("s{n}.{field}"), old: &[], subject, of: of.clone(), field: field.into(), tribe: t, unit, original, min, max });
            }
        };
        add("cost.boards", Unit::Pieces, 2 + n as i32 % 5, 0, 50, true);
        add("cost.stone", Unit::Pieces, n as i32 % 4, 0, 50, true);
        add("work.time", Unit::Milliseconds, 12_000 + 500 * (n as i32 % 9), 100, 120_000, false);
        add("health", Unit::Points, 100, 1, 10_000, false);
        add("strength", Unit::Percent, 100, 0, 500, false);
        add("can_swim", Unit::Switch, 0, 0, 1, false);
        // (what few people look for)
        add("sight", Unit::Fields, 12, 1, 60, true);
        add("scatter", Unit::Percent, 20, 0, 100, false);
    }
    let fields = [("health", "Health"), ("strength", "Strength"), ("can_swim", "Can swim"), ("sight", "Sight"), ("scatter", "Scatter")];
    let fields = fields.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let helps = [("strength".to_string(), "How much of the usual damage a blow does.".to_string())].into();
    Numbers { tag: tag(game).into(), stats, tribes, titles, fields, helps, ..Numbers::default() }
}

/// What somebody can look up who asked beside an open window.
fn lookup() -> Lookup {
    const SEEN: [(&str, &str); 7] = [
        ("Buildings", "Everything you can build, sorted by what it is for."),
        ("Settlers", "How many there are of each profession, and what they are to become."),
        ("Demolish", "Tears the building down. A part of the material stays there and can be used again."),
        ("Work area", "Click on the land to choose where they work."),
        ("Stop work", "The people stay inside and nobody brings goods until you press it again."),
        ("Next building of this kind", ""),
        ("Priority", "Building material comes here first."),
    ];
    let numbers = numbers(GameId::S4, 40);
    let changes = Changes(BTreeMap::from([("s1.health".into(), 150), ("s2.work.time".into(), 9_500)]));
    Lookup {
        game: "s4".into(),
        open: "Sawmill".into(),
        seen: SEEN.iter().map(|(name, note)| Sight { name: (*name).into(), note: (*note).into(), pictured: true }).collect(),
        pointed: false,
        house: None,
        own_goal: true,
        map: "The quiet valley".into(),
        goal: vec![("The quiet valley".into(), "Drive the northern settlers out of the valley.\nYour own people must not starve on the way.".into())],
        rules: vec![("carriers".into(), 1), ("settlers".into(), 8000)],
        numbers: vec![(numbers, changes)],
        tables: vec![Table {
            title: "Who beats whom".into(),
            text: "So many blows a soldier takes.".into(),
            lines: vec![("Swordsman, level 1".into(), "13 blows".into()), ("Bowman, level 1".into(), "17 arrows".into())],
        }],
        manual: true,
    }
}

fn dials() -> Vec<Dial> {
    let amount = |from, to, step, unit: &str| DialKind::Amount { from, to, step, unit: unit.into() };
    let choice = |all: &[&str]| DialKind::Choice(all.iter().map(|c| Named::is(&c.to_lowercase(), c)).collect());
    let dial = |id: &str, group: &str, name: &str, help: &str, kind, usual| {
        Dial { id: id.into(), group: group.into(), name: Text::Is(name.into()), help: Text::Is(help.into()), kind, usual, kept: false }
    };
    let name = |n: &str| Setting::Name(n.into());
    vec![
        dial("size", "gen-land", "Size", "Length of each side.", amount(128, 2048, 64, " "), Setting::Number(384)),
        dial("symmetry", "gen-land", "Symmetry", "Makes parts of the map exactly equal.", choice(&["None", "Auto", "Half_turn", "Left_right", "Eight"]), name("none")),
        dial("tiles_across", "gen-land", "Copies side by side", "How often the land is there.", amount(1, 250, 1, " "), Setting::Number(1)),
        dial("tiles_down", "gen-land", "Copies below", "How often the land is there.", amount(1, 250, 1, " "), Setting::Number(1)),
        dial("tiles_mirrored", "gen-land", "Mirrored", "Every other copy is a mirror image.", DialKind::Switch, Setting::On(false)),
        dial("water", "gen-land", "Water", "How much of the map is sea.", amount(0, 90, 5, " %"), Setting::Number(35)),
        dial("shape", "gen-land", "Shape", "What the land looks like from above.", choice(&["Mainland", "Islands", "Ring", "River", "By chance"]), name("mainland")),
        dial("mountains", "gen-land", "Mountains", "How much of the land is mountain.", amount(0, 60, 5, " %"), Setting::Number(20)),
        dial("trees", "gen-goods", "Trees", "How much forest there is.", amount(0, 100, 5, " %"), Setting::Number(40)),
        dial("richness", "gen-goods", "Ore", "How long the mines last.", amount(0, 100, 1, " "), Setting::Number(50)),
        dial("fish", "gen-goods", "Fish", "Whether there is fish in the water.", DialKind::Switch, Setting::On(true)),
        dial("players", "gen-players", "Players", "How many can play on it.", amount(1, 8, 1, " "), Setting::Number(4)),
        dial("teams", "gen-players", "Teams", "How many teams there are.", amount(0, 8, 1, " "), Setting::Number(0)),
        dial("near", "gen-players", "Neighbours", "How far everybody is from the next one.", choice(&["Near", "Usual", "Far"]), name("usual")),
        dial("fair", "gen-players", "Same for everybody", "Everybody has the same land around them.", DialKind::Switch, Setting::On(true)),
        dial("season", "gen-looks", "Season", "Only how it looks.", choice(&["Summer", "Autumn", "Winter"]), name("summer")),
    ]
}

/// Two copies of one game, and one that lacks something.
fn places() -> Places {
    let home = "/home/anna/.local/share/wusel-engine";
    let lies = |id: &str, folder: &str, bytes: u64| Lies { id: id.into(), name: folder.rsplit('/').next().unwrap_or_default().into(), folder: folder.into(), bytes, ..Lies::default() };
    let spare = |kind: &str, folder: &str, bytes: u64| Lies { dear: ["aside", "data"].contains(&kind), ..lies(&format!("{kind}:{folder}"), folder, bytes) };
    Places {
        ours: vec![
            lies("program", "/opt/Wusel Engine", 124 << 20),
            lies("settings", home, 0),
            lies("saves", &format!("{home}/saves"), 35 << 20),
            lies("replays", &format!("{home}/replays"), 12 << 20),
            lies("maps", &format!("{home}/maps"), 3 << 20),
            lies("fetched", &format!("{home}/library"), 210 << 20),
            lies("copies", "/home/anna/Wusel Engine/games", 60 << 20),
            lies("launcher", "/home/anna/.local/share/warpzone/saves", 18 << 20),
        ],
        spare: vec![
            spare("copy", "/home/anna/Wusel Engine/games/The Settlers II", 60 << 20),
            spare("begun", "/home/anna/Wusel Engine/games/unfinished", 340 << 20),
            spare("old", "/home/anna/Games/wusel-engine-0.5.2700-linux-x86_64", 118 << 20),
            Lies { name: "0.5.2622".into(), ..spare("installed", "/home/anna/.local/opt/wusel-engine", 117 << 20) },
            spare("release", &format!("{home}/releases/0.5.2100"), 96 << 20),
            spare("aside", &format!("{home}-old-2026-12-20"), 34 << 20),
            spare("caches", home, 480 << 20),
        ],
        downloads: Some(false),
        ..Places::default()
    }
}

/// The setup on a computer with settings from before.
pub fn comes_along(s: &mut Installing) {
    s.before = Some(Older { folder: r"C:\Users\Anna\AppData\Roaming\wusel-engine".into(), bytes: 35 << 20 });
}

fn own_copy(tag: &str, bytes: u64, begun: u64, done: bool) -> OwnCopy {
    OwnCopy { tag: tag.into(), bytes, begun, done, used: done, on: true, ..OwnCopy::default() }
}

fn copies() -> Vec<GameCopy> {
    let copy = |tag: &str, edition: &str, languages: &str, folder: &str| GameCopy {
        tag: tag.into(),
        edition: edition.into(),
        languages: languages.into(),
        folder: folder.into(),
        ..GameCopy::default()
    };
    vec![
        GameCopy { used: true, ..copy("s2", "Gold Edition", "Deutsch", "/games/settlers2") },
        GameCopy { added: true, lends: Lends { music: true, maps: 2, ..Lends::default() }, ..copy("s2", "History Edition", "English, Français, Deutsch", "/home/anna/Settlers 2") },
        GameCopy { lacks: Some("GFX, SND".into()), ..copy("s2", "", "", "/old/S2") },
        GameCopy { used: true, ..copy("s3", "History Edition", "English, Deutsch", "/games/The Settlers 3 – History Edition with a long name") },
        GameCopy { used: true, ..copy("s4", "History Edition", "English, Deutsch, Polski", "/games/settlers4") },
    ]
}

fn origin(tag: &str) -> Origin {
    let source = match tag {
        "s2" => "free",
        "s3" => "archive",
        _ => "cup",
    };
    Origin { source: source.into(), people: vec!["A. Player".into()], licence: None, alone: None }
}

fn offers() -> Vec<Offer> {
    let make = |n: usize| {
        let kind = if n % 9 == 8 { OfferKind::Campaign } else { OfferKind::Map };
        let state = match n % 6 {
            1 => OfferState::Here { map: (kind == OfferKind::Map).then(|| format!("/maps/{}/{n}.map", tag(GAMES[n % 3])).into()), newer: n % 4 == 1, own: n % 12 == 7 },
            2 if n < 9 => OfferState::Loading(0.4),
            3 if n < 9 => OfferState::Failed("the site does not answer".into()),
            4 => OfferState::Linked,
            _ => OfferState::Away,
        };
        Offer {
            id: format!("sample/{n}"),
            kind,
            title: format!("{} {}", ["Storm over", "Return to", "The secret of", "Battle for"][n % 4], ["the Bay", "Stonefield", "the Old Bridge", "Karkas", "the Seven Hills"][n % 5]),
            authors: if n % 5 == 4 { Vec::new() } else { vec!["A. Player".into(), "Somebody Else".into()][..1 + n % 2].to_vec() },
            tag: tag(GAMES[n % 3]).into(),
            missions: if kind == OfferKind::Campaign { 7 } else { 0 },
            players: 2 + n as u8 % 6,
            size: (256, 256),
            text: "Two rivers, one bridge, and not enough stone for everybody. Whoever builds the first tower on the hill sees the others come.".into(),
            site: "maps.example".into(),
            page: format!("https://maps.example/{n}"),
            licence: (n % 3 == 0).then(|| "CC-BY-SA 4.0".into()),
            source: None,
            bytes: 200_000 + 70_000 * n as u64,
            drawn: n % 5 != 4,
            press: n % 6 != 4,
            // (what is only on its page is from one without a free licence)
            from: Some(if n % 6 == 4 { "archive".into() } else { origin(tag(GAMES[n % 3])).source }),
            state,
            group: ["", "", "Duels", "Islands and ships", "For patient builders"][n / 10 % 5].into(),
            collector: matches!(n / 10 % 5, 2 | 3).then(|| "C. Collector".into()),
            class: Some([SizeClass::Small, SizeClass::Medium, SizeClass::Large][n % 3]),
            scripted: n % 11 == 5,
            random: n % 7 == 3,
            date: (n % 2 == 0).then(|| format!("2024-0{}-1{}", 1 + n % 9, n % 10)),
            ..Offer::default()
        }
    };
    let data = Offer {
        id: "wl/data".into(),
        kind: OfferKind::Data,
        title: "Widelands".into(),
        authors: vec!["Widelands Development Team".into()],
        tag: "wl".into(),
        text: "Five tribes, four worlds and many maps of the free game.".into(),
        site: "widelands.org".into(),
        page: "https://www.widelands.org/".into(),
        licence: Some("GPL-2.0-or-later".into()),
        source: Some("https://github.com/widelands/widelands".into()),
        bytes: 310 << 20,
        press: true,
        ..Offer::default()
    };
    (0..80).map(make).chain([data]).collect()
}

/// What there is beside the games, all of it made up. `here`: some of it has been handed over.
fn sources(here: bool) -> Vec<Source> {
    let source = |id: &str, group, games: &[&str], name: &str, about: &str| Source {
        id: id.into(),
        group,
        games: games.iter().map(|g| g.to_string()).collect(),
        name: name.into(),
        about: about.into(),
        people: vec!["A. Player".into(), "Somebody Else".into()],
        page: Some(format!("https://{id}.example/")),
        steps: vec!["Open the page and download the archive.".into(), "Come back and press “My downloads”, or drop the file on this window.".into()],
        on: true,
        ..Source::default()
    };
    let part = |id: &str, title: &str, group, tag: &str, maps, bytes| Here {
        id: id.into(),
        title: title.into(),
        group,
        tag: tag.into(),
        folder: format!("/home/anna/WuselEngine/{id}").into(),
        maps,
        bytes,
        when: "23.12.2026".into(),
        ..Here::default()
    };
    let some = |all: Vec<Here>| if here { all } else { Vec::new() };
    let (pictures, maps, campaigns) = (Group::Pictures, Group::Maps, Group::Campaigns);
    let mut all = vec![
        Source { built_in: true, page: None, steps: Vec::new(), licence: Some("GPL-3.0".into()), ..source("drawings", pictures, &TAGS, "Our own drawings", "Trees, houses and people drawn for this program, for whatever a game has no picture of.") },
        Source { browser: Some(2_159_913_124), ..source("fine", pictures, &["s4"], "Fine graphics", "Buildings, settlers and trees of The Settlers IV, drawn twice as fine.") },
        Source { here: some(vec![part("winter", "Winter", pictures, "s3", 0, 41 << 20)]), ..source("winter", pictures, &["s3"], "Winter", "Snow on the land and the roofs of The Settlers III.") },
        source("ground", pictures, &["s2"], "Rusty ground", "Another ground for The Settlers II, brown as in autumn."),
        Source {
            here: some(vec![part("year-1", "Year 2005", maps, "s3", 412, 88 << 20), part("year-2", "Year 2006", maps, "s3", 388, 79 << 20), Here { watched: true, ..part("usb", "Year 2007", maps, "s3", 130, 0) }]),
            listed: true,
            note: "Many of the maps are older than their pages; some makers are not known any more.".into(),
            ..source("archive", maps, &["s3"], "The old archive", "Thousands of maps that players have made since 1998, one pack for every year.")
        },
        Source { press: true, licence: Some("GPL-3.0".into()), newer: if here { 2 } else { 0 }, here: some(vec![part("free", "Maps with a free licence", maps, "s2", 34, 9 << 20)]), ..source("free", maps, &["s2"], "Free maps", "Maps that come with a free licence, each with its author.") },
        Source { listed: true, here: some(vec![part("cup", "Cup 2024", maps, "s4", 27, 6 << 20)]), ..source("cup", maps, &["s4"], "Tournament maps", "The maps of the yearly tournament, all of them fair for both sides.") },
        Source { on: !here, here: some(vec![part("large", "Large maps", maps, "s4", 60, 21 << 20)]), ..source("large", maps, &["s4"], "Another archive with many maps", "Maps for two to eight players.") },
        Source { here: some(vec![Here { maps: 9, ..part("saga", "The long way home", campaigns, "s4", 9, 3 << 20) }]), ..source("saga", campaigns, &["s4"], "The long way home", "Nine missions about a people that looks for its island.") },
        source("rome", campaigns, &["s2"], "Rome again", "Ten missions with new land for the Romans."),
        Source { press: true, licence: Some("GPL-2.0".into()), ..source("add-ons", Group::AddOns, &["wl"], "Add-ons for Widelands", "Maps, worlds and tribes from the page of the game.") },
    ];
    if here {
        let own = |h: Here| Source { id: format!("own:{}", h.id), group: h.group, games: vec![h.tag.clone()], name: h.title.clone(), own: true, on: true, here: vec![h], ..Source::default() };
        all.push(own(part("friends", "Maps from Bruno", maps, "s2", 5, 700_000)));
        all.push(own(Here { watched: true, gone: true, ..part("stick", "Old stick", maps, "s4", 0, 0) }));
    }
    all
}

fn room(n: usize) -> Room {
    let game = GAMES[n % 3];
    Room {
        id: format!("room-{n}"),
        name: format!("{}'s match", ["Anna", "Bruno", "Clara", "Dietmar", "Emil"][n % 5]),
        map: "Green Valley".into(),
        games: if n % 4 == 3 { vec![game, GameId::S1] } else { vec![game] },
        players: 1 + n as u32 % 4,
        most: 4,
        version: if n % 6 == 5 { "0.2.900".into() } else { "0.3.0".into() },
        lan: n < 2,
        friends: n % 5 == 2,
        modded: n % 7 == 6,
        watchable: n % 2 == 0,
        running: n % 4 == 2,
        needs: (n % 3 == 2).then(|| needs(n / 3)),
        replay: n % 5 == 3,
        cheats: n % 5 == 1,
        people: if n < 2 { Vec::new() } else { ["Anna", "Bruno", "Clara with a rather long name", "Dietmar"].iter().take(1 + n % 4).map(|p| (p.to_string(), "December 2026".into())).collect() },
    }
}

fn needs(n: usize) -> Needs {
    let way = match n % 3 {
        0 => Way::Fetch,
        1 => Way::Here,
        _ => Way::Instead("Ask the host to update the game.".into()),
    };
    Needs { version: format!("0.2.90{n}"), way }
}

/// Lots of everything.
pub fn full() -> World {
    computers();
    let mut campaigns = vec![
        campaign("s4:roman", GameId::S4, "The Romans", None, 3, true),
        campaign("s4:viking", GameId::S4, "The Vikings", None, 3, true),
        campaign("s4:dark", GameId::S4, "The Dark Tribe", None, 12, true),
        campaign("s4:mission-cd", GameId::S4, "Trojan campaign", Some("The Trojans and the Elixir of Power"), 12, true),
        campaign("s2:roman", GameId::S2, "Roman campaign", None, 10, false),
        campaign("s2:world", GameId::S2, "World campaign", None, 9, false),
        campaign("s3:roman", GameId::S3, "The Romans", None, 8, false),
        campaign("s3:amazon", GameId::S3, "The Amazons", Some("Quest of the Amazons"), 8, false),
        campaign("s1:main", GameId::S1, "Missions", None, 30, false),
    ];
    campaigns[7].missing = vec!["MAP/AMAZON1.MAP".into(), "MAP/AMAZON2.MAP".into()];
    let mut progress = wusel_catalog::Progress::default();
    for m in 1..=7 {
        progress.won("s4:dark", &m.to_string(), Win::new(Some(Difficulty::Normal), None, Some(3700 + m * 100)));
    }
    progress.won("s2:roman", "1", Win::default());
    progress.last = Some("s4:dark".into());
    let when = |n: usize| format!("{:02}.12.2026 {:02}:{:02}", 21 - n % 20, 23 - n % 13, n * 7 % 60);
    let save = |n: usize| Save {
        id: format!("save-{n}"),
        name: if n % 3 == 0 { format!("The Dark Tribe, mission {}", n % 12 + 1) } else { format!("Evening {n}") },
        map: if n % 5 == 2 { "Lost Islands" } else { "Green Valley" }.into(),
        games: vec![GAMES[n % 3]],
        when: when(n),
        seconds: 300 + 977 * n as u64,
        auto: n % 3 == 0,
        network: n % 7 == 3,
        elsewhere: n % 11 == 5,
        build: (n % 13 == 9).then(|| "Launcher build".into()),
        broken: (n == 4).then(|| "The files of Settlers III are missing.".into()),
        picture: (n % 4 > 0).then(|| Picture::Save(format!("save-{n}"))),
        cheated: n % 8 == 2,
        rules: (n % 5 > 0).then(|| RulesName { id: ["recommended", "vanilla"][n % 2].into(), name: String::new(), changed: n % 5 == 3 }),
        players: (n % 5) as u8,
        unsaved: n == 6,
        whole: false,
        courses: 0,
        written: 1_760_000_000 - 7200 * n as u64,
    };
    let replay = |n: usize| Replay {
        id: format!("replay-{n}"),
        name: format!("Match {}", n + 1),
        map: "Lost Islands".into(),
        games: vec![GAMES[n % 3]],
        when: when(n),
        seconds: 1200 + 311 * n as u64,
        network: n % 2 == 0,
        players: vec!["Anna".into(), "Bruno".into(), "Bertha".into()],
        kept: n % 9 == 0,
        picture: (n % 3 > 0).then(|| Picture::Replay(format!("replay-{n}"))),
        needs: (n % 4 == 1).then(|| needs(n / 4)),
        parent: (n % 5 == 2).then(|| (when(n + 1), 754)),
        still: match n % 12 {
            4 => Still::Here,
            8 => Still::Left,
            _ => Still::Over,
        },
        cheated: n % 6 == 2,
    };
    let mut presets = built_in();
    let mut own = Preset { id: "own-1".into(), name: "Friday evening".into(), base: 1, ..Preset::default() };
    own.values.insert("zoom".into(), 6);
    own.numbers.insert("s4".into(), Changes(BTreeMap::from([("s1.cost.boards".into(), 9), ("2/s4.cost.stone".into(), 1)])));
    presets.push(own);
    let control = |n: usize| {
        let names = ["Scroll", "Build menu", "Pause", "Save", "Next soldier", "Whole map", "Attack", "Select all", "Faster", "Slower", "Chat", "Undo"];
        use wusel_input::{icon::Icon, key::Key};
        let (key, label) = [(Key::KeyA, "A"), (Key::KeyB, "B"), (Key::Space, "Space"), (Key::F5, "F5"), (Key::Tab, "Tab"), (Key::KeyM, "M")][n % 6];
        Control {
            id: format!("s4:control-{n}"),
            group: ["keys-map", "keys-game", "keys-menu"][n / 14 % 3].into(),
            name: format!("{}{}", names[n % 12], if n < 12 { String::new() } else { format!(" {}", n / 12 + 1) }),
            keys: vec![vec![Icon::Key(key, label.into())]],
            buttons: Vec::new(),
            words: [label.into(), String::new()],
            changed: n % 8 == 1,
            only_pad: false,
            clash: (n == 3).then(|| "Pause".into()),
            common: n % 14 > 9,
            others: (n == 5).then(|| "IV".into()),
        }
    };
    let friend = |n: usize, name: &str, state| Friend { id: format!("friend-{n}"), name: name.into(), since: if n == 4 { String::new() } else { "November 2025".into() }, state, away: n == 2 || n == 5 };
    let rung = |n: i32| Rung { name: format!("Player {}", n + 1), rating: 1900 - 13 * n, won: (90 - n) as u32, played: 120 };
    let files = |t: &str, edition: &str, folder: &str| GameFiles { tag: t.into(), edition: edition.into(), folder: Some(folder.into()), ..GameFiles::default() };
    let honour = |n: usize| Honour {
        id: format!("honour-{n}"),
        name: ["First house", "Master builder", "Seafarer", "Peacemaker"][n % 4].into(),
        text: ["Finish a building.", "Finish 500 buildings.", "Found a colony on another island.", "Win without a fight."][n % 4].into(),
        done: n % 3 == 0,
        progress: (n % 3 == 1).then_some(0.35),
    };
    let course = |name: &str, much: u32| {
        // some grow faster than others, and the second one loses at the end
        let at = |p: u8, minute: u32| much * (10 + minute * (6 - u32::from(p)) / 3 + minute * u32::from(p) % 7) / if p == 2 && minute > 70 { minute - 69 } else { 1 };
        let line = |p: u8| Line { who: (p, format!("Player {p}"), p - 1), points: (0..=88).map(|m| (m * 60, at(p, m))).collect() };
        Course { name: name.into(), sums: true, lines: (1..=4).map(line).collect(), ..Course::default() }
    };
    let more = |name: &str| {
        let table = |name: &str, columns: &[&str]| {
            let row = |p: u8| (p, format!("Player {p}"), p - 1, (0..columns.len() as u32).map(|c| u32::from(p) * 137 * (c + 1) % 999).collect());
            More::Table(Score { name: name.into(), columns: columns.iter().map(|c| c.to_string()).collect(), rows: (1..=4).map(row).collect() })
        };
        match name {
            "Settlers" => table("Occupations", &["Carriers", "Workers", "Specialists", "Priests"]),
            "Soldiers" => table("Kinds of soldiers", &["Swordsmen", "Archers", "Other soldiers"]),
            "Land" => More::Course(Box::new(Course { unit: "%", shares: true, ..course("Share of land", 40) })),
            "Goods" => More::Course(Box::new(course("Goods per minute", 1))),
            _ => More::Nothing,
        }
    };
    let courses = [("Settlers", 3, 1), ("Soldiers", 1, 2), ("Land", 40, 3), ("Houses", 1, 6), ("Goods", 17, 4), ("Gold", 1, 7), ("Beaten", 1, 5)];
    let courses = courses.into_iter().map(|(name, much, spare)| Course { spare, more: more(name), ..course(name, much) });
    let strength = Course { unit: "%", sums: false, spare: 8, ..course("Strength", 1) };
    let figure = |key: &'static str, name: &str, much: u32, end: u32| {
        let lines = course(name, much).lines.into_iter().map(|l| (l.who.0, l.points.into_iter().filter(|p| p.0 < 5321).chain([(5321, end * (5 - u32::from(l.who.0)))]).collect()));
        Figure { key, name: name.into(), lines: lines.collect(), ..Figure::default() }
    };
    let counted = vec![
        Figures {
            name: "Overview".into(),
            folded: false,
            all: vec![
                figure("soldiers", "Soldiers", 1, 90),
                Figure { part: true, counts: true, ..figure("trained", "Trained", 2, 190) },
                Figure { counts: true, ..figure("beaten", "Beaten", 1, 80) },
                Figure { percent: true, ..figure("strength", "Strength", 1, 30) },
                figure("settlers", "Settlers", 3, 240),
                figure("land", "Land", 40, 6200),
            ],
        },
        Figures {
            name: "Food".into(),
            folded: false,
            all: vec![Figure { counts: true, ..figure("food", "Food", 7, 410) }, Figure { part: true, counts: true, ..figure("bread", "Bread", 4, 250) }, figure("mills", "Mills", 1, 1)],
        },
    ];
    let contender = |p: u8| Contender {
        number: p,
        name: format!("Player {p}"),
        color: p - 1,
        tribe: Some(Tribe { game: GameId::S4, number: p - 1 }),
        won: p == 1,
        out: [None, Some(5290), None, Some(4000)][usize::from(p) - 1],
        here: p == 1,
        ..Contender::default()
    };
    let mind = |n: usize| Mind {
        id: format!("mind-{n}"),
        name: ["Old fox", "Bread first", "Tower friend"][n % 3].into(),
        author: if n % 2 == 0 { "A. Player".into() } else { "Somebody Else".into() },
        text: "First bread, then swords. Attacks when nobody looks.".into(),
        tribes: ai::tribes_of(&[GAMES[n % 3]]),
        cheats: if n % 3 == 1 { vec![(1, Cheat::Mines), (2, Cheat::Soldiers)] } else { Vec::new() },
        own: n % 2 == 0,
        recipe: serde_json::json!({ "id": format!("mind-{n}"), "plan": ["sawmill", "farm"] }),
    };
    World {
        version: "0.3.0".into(),
        painted: true,
        can: Can { public: true, friends: true, code: true, ranked: true, watch: true, minds: true, ..Can::default() },
        games: vec![
            GameFiles { tag: "s1".into(), ..GameFiles::default() },
            files("s2", "Gold Edition", "/games/settlers2"),
            files("s3", "History Edition", "/games/The Settlers 3 – History Edition with a long name"),
            files("s4", "History Edition", "/games/settlers4"),
        ],
        originals: GameId::ALL.to_vec(),
        commands: commands(),
        vote: Some(vote()),
        campaigns,
        progress,
        campaign_preset: 2,
        maps: (0..600).map(map).collect(),
        maps_done: true,
        people: vec![Local { seat: 0, name: "Anna".into(), device: Device::Controller }],
        last: Some(Last { title: "The Dark Tribe".into(), note: "Mission 8, 0:42:10".into(), save: Some("save-1".into()) }),
        saves: (0..120).map(save).collect(),
        saving: Some(saving()),
        replays: (0..45).map(replay).collect(),
        options: options(),
        groups: groups(),
        topics: topics(),
        presets,
        preset: 3,
        numbers: vec![numbers(GameId::S4, 60), numbers(GameId::S2, 25)],
        controls: (0..42).map(control).collect(),
        other_keys: true,
        lookup: Some(lookup().into()),
        online: Online {
            rooms: (0..14).map(room).collect(),
            friends: vec![
                friend(1, "Bruno", Presence::In(Room { name: "Bruno's match".into(), ..room(4) })),
                friend(2, "Clara", Presence::Online),
                friend(3, "Dietmar", Presence::Elsewhere("Chess".into())),
                friend(4, "Emil", Presence::Offline),
                friend(5, "Frieda", Presence::Here),
            ],
            incoming: vec![("req-1".into(), "Gustav".into())],
            outgoing: vec![("req-2".into(), "Hanna".into())],
            since: [("Gustav".into(), "December 2026".into())].into(),
            friend_code: Some("WOLF-7731".into()),
            seen: Some(Seen::Online),
            account: Some(Account { names: vec!["Anna".into()], at: 0, keeps: Some(Keeps { on: true, full: false }), nameless: None }),
            ladders: vec![
                Ladder { game: GameId::S4, own: Some((12, 1744)), rows: (0..100).map(rung).collect() },
                Ladder { game: GameId::S2, own: None, rows: (0..3).map(rung).collect() },
            ],
            ..Online::default()
        },
        library: offers(),
        copies: copies(),
        installing: Some(Installing {
            folder: r"C:\Users\Anna\AppData\Local\Programs\Wusel Engine".into(),
            in_menu: Some(true),
            on_desktop: Some(false),
            ..Installing::default()
        }),
        anew: Anew { games: vec!["s3".into(), "s4".into()], ..Anew::default() },
        own_copies: Some(OwnCopies {
            folder: "/home/anna/Wusel Engine/games".into(),
            free: Some(48 << 30),
            rows: vec![own_copy("s2", 60 << 20, 0, true), own_copy("s3", 790 << 20, 0, false), own_copy("s4", 1200 << 20, 340 << 20, false), own_copy("hd", 4700 << 20, 0, false)],
            ..OwnCopies::default()
        }),
        getting: Getting { done: ["s2", "s3", "s4"].map(String::from).into(), finer: Some(Fetch::Away), finer_bytes: 2_159_913_124, ..Getting::default() },
        places: Some(places()),
        edition: Some(Edition {
            folder: "/media/anna/STICK".into(),
            free: Some(28 << 30),
            rows: [("program", 124 << 20), ("s2", 60 << 20), ("s3", 790 << 20), ("s4", 1200 << 20), ("hd", 4700 << 20), ("fetched", 210 << 20), ("settings", 40 << 10), ("saves", 35 << 20)]
                .map(|(tag, bytes)| EditionPart { tag: tag.into(), bytes, on: tag != "hd" })
                .into(),
            ..Edition::default()
        }),
        keeping: Keeping { here: "/home/anna/.local/share/wusel-engine".into(), beside: "/opt/Wusel Engine/portable".into(), can_install: true, ..Keeping::default() },
        origins: (0..600).step_by(11).map(map).filter_map(|m| Some((m.path()?.to_path_buf(), Arc::new(origin(tag(m.game)))))).collect(),
        sources: sources(true),
        generator: Generator {
            games: vec![GameId::S4, GameId::S2, GameId::S3],
            dials: dials(),
            presets: vec![
                (Named::is("quick", "Quick"), BTreeMap::from([("size".into(), Setting::Number(256))])),
                (Named::is("sea", "Sea"), BTreeMap::from([("water".into(), Setting::Number(70)), ("shape".into(), Setting::Name("islands".into()))])),
            ],
            ..Generator::default()
        },
        minds: (0..5).map(mind).collect(),
        modes: wusel_match::modes::all(None),
        modes_folder: Some("/own/modes".into()),
        first_day: FirstDay {
            parts: [("settings", 0), ("presets", 12), ("minds", 5), ("library", 3), ("saves", 40), ("replays", 17)].map(|(p, n)| (p.into(), n)).into(),
            before: vec![Aside { id: "before-reset-2026-12-20".into(), when: "2026-12-20".into(), parts: vec!["settings".into(), "saves".into()] }],
        },
        recent: (0..5).map(|n| Recent { path: format!("/own/{n}.map").into(), name: format!("My map {}", n + 1), game: GAMES[n % 3], when: when(n), is_copy: n == 3 }).collect(),
        honours: (0..24).map(honour).collect(),
        credits: vec![Credit { name: "Everybody who tested".into(), text: "And told us what was wrong.".into(), page: None }],
        update: Update::Ready("0.3.1".into()),
        update_came: true,
        update_waits: true,
        news: news(),
        welcome: vec!["updates".into(), "crashes".into()],
        memory: Memory { last: plans(GameId::S4).into_iter().next().map(|p| Plan { id: String::new(), name: String::new(), star: false, ..p }), ..Memory::default() },
        plans: plans(GameId::S4),
        starts: vec![start(0, "Romans", &["s4-0"]), start(1, "Many swords", &["s4-1", "s4-4"])],
        start_now: Some(MyStart { id: String::new(), name: String::new(), ..start(2, "", &["s4-2"]) }),
        extra: Some(("My games".into(), "Back to the library of your games.".into())),
        loading: Loading { title: "Green Valley".into(), tip: "Foresters work for free. Build two for each woodcutter.".into(), picture: Some(Picture::Map("/maps/s4/0.map".into())), part: Some(0.6), can_stop: true, begins: false },
        result: Some(Outcome {
            won: Some(true),
            title: "The Dark Tribe: Winter".into(),
            text: "The garden is safe, and the paths in the forest have a name now.".into(),
            seconds: 5321,
            players: [1, 3, 2, 4].map(contender).into(),
            decided: Some(5290),
            courses: courses.chain([strength]).collect(),
            groups: counted,
            next: true,
            again: true,
            replay: Some("replay-1".into()),
            ..Outcome::default()
        }),
        report: crate::pages::report::sample(),
        ..World::default()
    }
}

/// The lessons of a game, in no order.
fn lessons(game: GameId) -> Campaign {
    let mut c = Campaign { kind: Kind::Tutorial, ..campaign(&format!("{}:tutorial", tag(game)), game, "Tutorial", None, 6, false) };
    c.missions.iter_mut().for_each(|m| m.after.clear());
    c
}

/// Three games that have lessons, in the menu for all games.
pub fn learning() -> World {
    let mut w = full();
    let lessons = |g: GameId| Campaign { installed: true, ..lessons(g) };
    // (not in the order in which they are shown)
    w.campaigns.splice(0..0, [GameId::S1, GameId::S3, GameId::S4].map(lessons));
    w
}

/// The same as the program has it: its first page has the entries of a game's menu.
pub fn plain() -> World {
    World { painted: false, ..learning() }
}

/// The same for one who is alone and has not played yet.
pub fn plain_new() -> World {
    let mut w = plain();
    w.people.truncate(1);
    (w.last, w.update) = (None, Update::None);
    w.honours.clear();
    w
}

/// A best list with a few people in it, and one of them sits here.
pub fn season() -> Season {
    use wusel_match::season::{Army, Entry, List, MAPS, might, result};
    let army = |[one, two, three]: [u32; 3], strength, mana| Army { soldiers: [one, two, three], strength, mana, might: might([one, two, three, 0], strength, mana) };
    let entry = |(name, tribe, first, second, at): (&str, u8, Army, Army, i64)| Entry {
        name: name.into(),
        tribe,
        result: result(first.might, second.might),
        armies: Some([first, second]),
        at,
        recording: format!("/matches/{at}.wuselmatch"),
        ..Entry::default()
    };
    let mut rows = [
        ("Ann", 0, army([36, 20, 262], 118, 310), army([40, 20, 330], 121, 420), 1),
        ("Ben", 1, army([50, 30, 240], 112, 250), army([60, 30, 300], 116, 380), 2),
        ("Cleo", 2, army([600, 40, 0], 112, 120), army([700, 60, 0], 114, 160), 3),
    ]
    .map(entry);
    rows[0].checked = true;
    rows[1].own = true;
    Season {
        board: Board { map: MAPS[0].into(), list: List::Hghg, tribe: None },
        tries: vec![rows[1].clone()],
        rows: rows.into(),
        lists: Lists::Open,
        state: Net::Ready,
        enter: None,
    }
}

/// The same in the menu of one of the original games, which has lessons.
pub fn original(game: GameId) -> World {
    let mut w = World { only: Some(game), ..full() };
    let tag = tag(game);
    w.games.iter_mut().filter(|g| g.tag == tag && g.folder.is_none()).for_each(|g| g.folder = Some("/games/settlers".into()));
    w.games.iter_mut().filter(|g| g.tag == tag).for_each(|g| (g.intro, g.manual) = (true, true));
    w.campaigns.insert(0, lessons(game));
    w.season = (game == GameId::S4).then(season);
    // (there are random maps for all of them but Widelands)
    if game != GameId::Wl && !w.generator.games.contains(&game) {
        w.generator.games.push(game);
    }
    w.plans.extend(plans(game).into_iter().filter(|_| game != GameId::S4));
    // (and somebody played it last)
    let own = w.saves.iter().find(|s| s.games.contains(&game)).map(|s| s.id.clone());
    if let Some(l) = &mut w.last {
        l.save = own;
    }
    w
}

/// What somebody sets in every match of Settlers IV.
pub fn start(n: usize, name: &str, peoples: &[&str]) -> MyStart {
    let told = [
        ("transport", "First: Coal, Iron ore, Gold ore, Iron bars, Gold bars, Boards …"),
        ("shares", "Weaponsmith: Coal 100 % · Toolsmith: Coal 20 % · Mill: Grain 80 % · Coal mine: Bread 100 %"),
        ("weapons", "Sword 70 %, Bow 30 %"),
        ("trades", "Digger 8, Builder 12 · Carriers at least 20"),
        ("tools", "Pickaxe 4, Fishing rod ∞"),
    ];
    MyStart {
        id: format!("start-{n:08x}"),
        name: name.into(),
        added: 1_760_000_000 + n as u64,
        peoples: peoples.iter().map(|p| p.to_string()).collect(),
        without: if n == 0 { BTreeSet::new() } else { ["tools".to_string()].into() },
        habits: serde_json::json!({ "carriers": 20 + n }),
        told: told.map(|(part, words)| (part.into(), words.into())).into(),
    }
}

/// Matches that somebody has given a name: on a map that is here, on one that is gone, and a random one.
fn plans(game: GameId) -> Vec<Plan> {
    let Some(first) = GAMES.iter().position(|g| *g == game) else { return Vec::new() };
    let plan = |n: usize, name: &str, star: bool| {
        let m = map(n);
        let mut s = setup(&m);
        s.apply(0, Wish::Join { local: 0, name: "Anna".into(), device: Device::Mouse });
        for place in 2..=s.places.len().min(4) as u8 {
            if let Some(c) = s.usual_computer(place) {
                s.set_computer(place, Some(c));
            }
        }
        let path = m.path().map(Into::into);
        Plan { id: format!("match-{n:08x}"), name: name.into(), star, added: 1_760_000_000 + n as u64, setup: Some(s), path, preset: "vanilla".into(), ..Plan::default() }
    };
    let gone = |p: Plan| Plan { path: Some("/maps/gone.map".into()), setup: p.setup.map(|s| Setup { map: Place { name: "Sunken Island".into(), ..s.map }, ..s }), ..p };
    let recipe = Recipe { game, seed: "alborfi42".into(), values: BTreeMap::from([("size".into(), Setting::Number(256))]), ..Recipe::default() };
    vec![
        plan(3 + first, "Friday evening", true),
        gone(plan(9 + first, "The long one with all the friends", false)),
        Plan { id: "match-000000ff".into(), name: "Many islands".into(), recipe: Some(recipe), ..Plan::default() },
    ]
}

/// The pages on which somebody makes a map: the first of them also with a group behind "more".
pub const MAP_PAGES: [(&str, usize); 3] = [("generator", 0), ("generator", 1), ("map-key", 0)];

/// As many games and groups of settings as the client has: there these pages have the least room.
pub fn maps_world() -> World {
    let mut w = full();
    let g = &mut w.generator;
    g.games = vec![GameId::S4, GameId::S3, GameId::S2, GameId::S1];
    let one = g.dials.iter().find(|d| d.id == "mountains").cloned();
    let more = one.iter().flat_map(|d| (1..=5).map(|n| Dial { id: format!("more_{n}"), group: format!("Group {n}"), ..d.clone() }));
    g.dials.extend(more);
    w
}

/// Open one of the [`MAP_PAGES`].
pub fn open_maps(menu: &mut Menu, ui: &mut Ui, (page, group): (&str, usize)) {
    menu.open(ui, page);
    if page == "generator" {
        let e = Event { seat: 0, page: menu.top(), id: "group".into(), index: 0, what: Did::Choose(group) };
        menu.event(ui, &e);
    }
}

/// How much of the picture of the new map is seen (0 to 1), and where it is.
pub fn map_seen(menu: &Menu, list: &List) -> Option<(f32, At)> {
    let mut seen: Option<(f32, At)> = None;
    list.each(|c, s| {
        if let Cmd::Picture { pic, at, part, .. } = c
            && matches!(menu.picture(*pic), Some(Picture::Generated(_)))
        {
            let at = s.rect(*at);
            let share = at.cut(&s.clip).area() / at.area().max(1.0) * part.w * part.h;
            if seen.is_none_or(|x| x.0 < share) {
                seen = Some((share, at));
            }
        }
    });
    seen
}

/// Somebody who has been collecting for years: two thousand presets, and one that is only changed for now.
pub fn many() -> World {
    let mut w = full();
    let names = ["Friday evening", "Long winter", "Bread first", "Quiet valley", "Many soldiers", "For the children", "Old days", "Wide land", "Slow and easy", "Zebra"];
    let groups = ["Friends", "Tournament", "Testing", "Weekend"];
    let day = 24 * 3600;
    let preset = |n: usize| {
        let received = n % 3 == 1;
        let mut p = Preset {
            id: format!("own-{n:08x}"),
            name: if n < 10 { names[n].into() } else { format!("{} {}", names[n * 7 % 10], n / 10 + 1) },
            author: if received { ["A. Player", "Somebody Else"][n % 2].into() } else { String::new() },
            description: if n % 5 == 0 { "For long evenings.".into() } else { String::new() },
            base: n % 3,
            ..Preset::default()
        };
        let rest = |k: usize| n * (k + 3) / (k + 1);
        for (k, o) in w.options.iter().enumerate().filter(|(k, o)| o.presets.is_some() && rest(*k) % 4 == 0) {
            let value = match &o.kind {
                OptKind::Switch => rest(k) as i32 / 4 % 2,
                OptKind::Choice(all) => (rest(k) / 4 % all.len()) as i32,
                OptKind::Amount { from, to, step, .. } => from + step * (rest(k) as i32 / 4 % ((to - from) / step + 1)),
            };
            p.set(o, value);
        }
        for (every, game, all) in [(4, "s4", 60), (9, "s2", 25)] {
            if n % every == 0 {
                let changes = (0..n % 7 + 1).map(|k| (format!("s{}.cost.boards", (n + k * 5) % all), (n + k) as i32 % 9 + 1));
                p.numbers.insert(game.into(), Changes(changes.collect()));
            }
        }
        p.mark = Mark {
            star: n % 97 == 5,
            groups: if n % 6 == 0 { vec![groups[n / 6 % 4].into()] } else { Vec::new() },
            used: if n % 11 == 3 { 1_760_000_000 + (n as u64 * 7919 % 400) * day } else { 0 },
            added: 1_700_000_000 + (n as u64 * 104_729 % 1000) * day,
            received,
        };
        p
    };
    let all: Vec<Preset> = (0..2000).map(preset).collect();
    let working = Preset { id: wusel_options::working_id(wusel_options::BUILTIN[1]), name: "Original".into(), base: 1, values: BTreeMap::from([("zoom".into(), 6), ("repeat".into(), 0)]), ..Preset::default() };
    w.presets.truncate(3);
    w.presets.push(working);
    w.presets.extend(all);
    w.presets.extend(balances());
    w
}

/// The first start: no game, no network, nothing played.
pub fn empty() -> World {
    computers();
    World {
        version: "0.3.0".into(),
        painted: true,
        can: Can { quit: false, people: 4, folders: false, library: true, ..Can::default() },
        campaigns: Vec::new(),
        maps_done: true,
        options: options().into_iter().filter(|o| o.presets.is_none()).collect(),
        groups: groups(),
        topics: topics(),
        presets: built_in(),
        originals: vec![GameId::S4],
        preset: 2,
        welcome: vec!["updates".into(), "crashes".into()],
        library_state: Net::Failed("There is no connection.".into()),
        sources: sources(false),
        saving: Some(saving()),
        start_now: Some(MyStart { id: String::new(), name: String::new(), ..start(0, "", &["s4-1"]) }),
        ..World::default()
    }
}

/// What the page with the savegames of a match knows of it.
pub fn saving() -> Saving {
    let name = "Green Valley - 24 Dec 20.15".into();
    Saving { map: "Green Valley".into(), can_load: true, name, lost: "This match was last saved 7 minutes ago.".into(), ..Saving::default() }
}

/// What people can find on the page about the games (kind `files`) as the first page of all, for
/// [`first`]: on a phone before and after the app may see the files, at a desk with and without a
/// window for folders, with a game that lacks something, while Widelands is loading, when that did
/// not work, and with games that are here.
pub const FIRST: [&str; 8] = ["phone", "allowed", "desk", "typing", "broken", "loading", "failed", "found"];

/// One of [`FIRST`], or how many games there are: `one`, `free` (only Widelands), `both` (one and
/// Widelands), `half` (one, and another one that lacks something).
pub fn first(name: &str) -> World {
    let hands = !["desk", "typing", "failed"].contains(&name);
    let can = Can { phone: hands, folders: name != "typing", people: if hands { 1 } else { 4 }, ..Can::default() };
    let game = |tag: &str, folder: &str, problem: Option<&str>| GameFiles {
        tag: tag.into(),
        edition: "History Edition".into(),
        folder: Some(format!("/storage/emulated/0/WuselEngine/{folder}").into()),
        problem: problem.map(String::from),
        ..GameFiles::default()
    };
    let why = "The file S4_Main.exe is missing. The names of buttons and texts are read from it. Copy it from the folder of the game into this one.";
    let state = match name {
        "loading" => OfferState::Loading(0.42),
        "failed" => OfferState::Failed("There is no connection.".into()),
        _ => OfferState::Away,
    };
    let library = offers().into_iter().filter(|o| o.kind == OfferKind::Data).map(|o| Offer { state: state.clone(), ..o });
    World {
        can,
        painted: true,
        first: true,
        no_access: name == "phone",
        games: match name {
            "broken" => vec![game("s4", "Settlers 4", Some(why))],
            "found" => vec![game("s3", "S3", None), game("s4", "S4", None)],
            "one" => vec![game("s4", "S4", None)],
            "free" => vec![game("wl", "Widelands", None)],
            "both" => vec![game("s4", "S4", None), game("wl", "Widelands", None)],
            "half" => vec![game("s3", "S3", None), game("s4", "S4", Some(why))],
            _ => Vec::new(),
        },
        originals: GameId::ALL.to_vec(),
        library: library.collect(),
        library_state: Net::Ready,
        ..empty()
    }
}

/// The match on a made-up map, as a client makes it from the map's file.
pub fn setup(map: &MapEntry) -> Setup {
    let names = map.game.tribes();
    let fixed = |n: u8| (map.coop && n > 2).then(|| Tribe { game: map.game, number: names[n as usize % names.len()] });
    let Words::Game(name) = &map.name else { return Setup::default() };
    let checksum = name.bytes().fold(7u64, |sum, b| sum.wrapping_mul(31) + u64::from(b));
    let map_of = Place { game: map.game, name: name.clone(), checksum };
    let mut s = Setup::new(map_of, (1..=map.players).map(fixed).collect(), "Anna", vec![map.game]);
    // (not what the machine has that makes the pictures)
    s.machines[0].memory = 0;
    s.wl = (map.game == GameId::Wl).then(Default::default);
    s.know_size((map.width as u16, map.height as u16));
    s
}

/// Land of a map somebody can begin on, with water and mountains.
pub fn land(game: GameId) -> crate::world::Land {
    let (width, height) = (128u16, 128u16);
    let room = (0..height).flat_map(|y| (0..width).map(move |x| (i32::from(x), i32::from(y))));
    let room = room.map(|(x, y)| (4..124).contains(&x) && (4..124).contains(&y) && (x - 64).pow(2) + (y - 64).pow(2) > 150).collect();
    let wraps = !matches!(game, GameId::S3 | GameId::S4);
    let spots = Spots { game, width, height, wraps, room, ..Spots::default() };
    crate::world::Land { spots: spots.into(), picture: 1 }
}

/// A room with three machines on the full world: chat, somebody without the
/// files, somebody who is not ready, a computer player that cheats.
pub fn room_world() -> World {
    let mut w = full();
    w.options.extend(rules_of_matches());
    let entry = w.maps.iter().find(|m| m.players == 6 && m.game == GameId::S4).cloned();
    let mut s = entry.map_or_else(Setup::default, |m| setup(&m));
    s.machines[0].games = w.can_play();
    s.apply(0, Wish::Join { local: 0, name: "Anna".into(), device: Device::Controller });
    for (n, name, games) in [(1, "Bruno", vec![GameId::S4]), (2, "Clara with a rather long name", vec![GameId::S2])] {
        s.machines.push(wusel_match::setup::Machine { number: n, name: name.into(), games, memory: 0, ..Default::default() });
        s.apply(n, Wish::Join { local: 0, name: name.into(), device: Device::Mouse });
    }
    s.set_computer(4, Some(Computer::new("gudrun", 3)));
    s.set_closed(6, true);
    // two teams with an area each, and some have a place already
    for (n, at) in [(1, Some((30, 40))), (2, Some((70, 90))), (3, None), (4, Some((66, 62)))] {
        if let Some(p) = s.place_mut(n) {
            (p.team, p.at) = (1 + n % 2, at);
        }
    }
    s.starts.kind = starts::Kind::Areas;
    let area = |team: u8, left: u16| Area { team, rect: Rect { left, top: 10, width: 46, height: 100 } };
    s.starts.areas = vec![area(2, 10), area(1, 70)];
    // (the preset they play with allows a handicap, so nothing is changed for this match only)
    w.presets.iter_mut().filter(|p| !p.built_in).for_each(|p| _ = p.values.insert("handicap".into(), 1));
    // the rules of the host's preset, but everybody chooses where to begin and what to be
    let p = &w.presets[w.preset];
    s.options = w.options.iter().filter(|o| o.rule && o.presets.is_some()).map(|o| (o.key.clone(), p.value(o))).collect();
    for (key, v) in [("start_kind", 2), ("start_choose", 0), ("same_tribes", 0), ("handicap", 1)] {
        s.options.iter_mut().filter(|o| o.0 == key).for_each(|o| o.1 = v);
    }
    s.set_changes(GameId::S4, p.numbers.get("s4").cloned().unwrap_or_default());
    s.called = RulesName { name: p.name.clone(), ..RulesName::default() };
    s.set_handicap(1, wusel_match::Handicap { strength: -20, health: -10, settlers: 0 });
    s.set_handicap(4, wusel_match::Handicap::HARDCORE);
    if let Some(Ok(mode)) = w.modes.iter().find(|f| f.id == "king-of-the-hill").map(|f| f.mode.clone()) {
        s.add_mode(mode);
    }
    w.land = Some(land(GameId::S4));
    w.lobby = Lobby {
        door: Door::Public,
        state: Net::Ready,
        code: Some("K7PQ".into()),
        address: Some("192.0.2.7:47625".into()),
        chat: vec![("Bruno".into(), "Hello! Give me a minute.".into()), ("Clara with a rather long name".into(), "Which tribe do you take?".into())],
        may_chat: true,
        since: vec![(0, "November 2025".into()), (1, "December 2026".into()), (2, "September 2026".into())],
        ..Lobby::default()
    };
    w.setup = Some(s);
    w
}

/// Names of people, for pictures.
pub const PEOPLE: [&str; 16] =
    ["Anna", "Bruno", "Chiara", "Dimitri", "Élodie", "Finn", "Greta", "Haruto", "Иван", "Jasper", "Kata Szabó", "小明", "Ben", "Lisa", "Tom", "Mia"];

/// So many people at this screen and so many other machines, for the area of the start page and the
/// page `people`; `name` says what the `n`th is called. Machines have one to three people and are
/// in all states; a guest's host is choosing something else.
pub fn party(here: usize, houses: u32, name: impl Fn(usize) -> String) -> World {
    const DEVICES: [Device; 3] = [Device::Mouse, Device::Controller, Device::Touch];
    let mut w = empty();
    w.can = Can { people: 12, public: true, ..Can::default() };
    w.games = vec![GameFiles { tag: "s4".into(), folder: Some("/games/settlers4".into()), ..GameFiles::default() }];
    w.people = (0..here).map(|n| Local { seat: n, name: name(n), device: if here == 1 { Device::Mouse } else { DEVICES[n.min(1)] } }).collect();
    if houses == 0 {
        return w;
    }
    let mut s = setup(&map(4));
    let host = houses > 1;
    let own = if host { 0 } else { 1 };
    s.machines = vec![wusel_match::setup::Machine { number: 0, name: name(0), games: vec![GameId::S4], memory: 0, ..Default::default() }];
    s.people.clear();
    let join = |s: &mut Setup, machine: u32, local: usize, name: String, device: Device| {
        s.apply(machine, Wish::Join { local: local as u8, name, device });
    };
    for n in 0..=houses {
        if n > 0 {
            s.machines.push(wusel_match::setup::Machine { number: n, name: name(n as usize + 11), games: vec![GameId::S4], memory: 0, ..Default::default() });
        }
        let people = if n == own { here } else { 1 + n as usize % 3 };
        for p in 0..people {
            let name = if n == own { name(p) } else { name(n as usize + 11 + p) };
            join(&mut s, n, p, name, DEVICES[(n as usize + p) % 3]);
        }
    }
    for p in s.people.iter_mut().filter(|p| p.machine % 5 == 4) {
        p.ready = true;
    }
    w.machine = own;
    let stands = [Stand::There, Stand::Loading, Stand::Away, Stand::Lost, Stand::There];
    w.lobby = Lobby {
        door: Door::Public,
        code: Some("K7PQ".into()),
        stands: (0..=houses).filter(|n| *n != own).map(|n| (n, stands[n as usize % 5])).collect(),
        chooses: true,
        ..Lobby::default()
    };
    w.setup = Some(s);
    w
}

/// Numbers of people here and of other machines to try with [`party`].
pub const PARTIES: ([usize; 6], [u32; 4]) = ([1, 2, 4, 5, 8, 12], [0, 1, 3, 30]);

/// A match of a hundred on a map that is repeated, in teams of all sizes, and what the page
/// after it says.
pub fn crowd_world() -> World {
    let mut w = room_world();
    if let Some(s) = &mut w.setup {
        s.set_repeat(6, 3, false);
        s.fill(&Computer::new("bertha", 2));
        s.share_teams(8);
        s.set_computer(77, None);
        s.set_closed(78, true);
        s.set_computer(100, Some(Computer::new("gudrun", 3)));
    }
    if let Some(r) = &mut w.result {
        r.text.clear();
        let name = |n: u8| if n == 1 { "Anna".to_string() } else { format!("Bertha {n}") };
        r.players = (1..=100)
            .map(|n| Contender { number: n, name: name(n), color: n - 1, team: (n - 1) / 13 + 1, won: n <= 13, out: (n > 40).then_some(6000 - u32::from(n)), here: n == 1, ..Contender::default() })
            .collect();
        for f in r.groups.iter_mut().flat_map(|g| &mut g.all) {
            let old = std::mem::take(&mut f.lines);
            let line = |n: u8| (n, old[usize::from(n) % old.len()].1.iter().map(|p| (p.0, p.1 * u32::from(n % 13 + 3) / 9)).collect());
            f.lines = (1..=100).map(line).collect();
        }
        for c in &mut r.courses {
            let old = std::mem::take(&mut c.lines);
            let line = |n: u8| {
                let points = old[usize::from(n) % old.len()].points.iter().map(|p| (p.0, p.1 * u32::from(n % 13 + 3) / 9)).collect();
                Line { who: (n, name(n), n - 1), points }
            };
            c.lines = (1..=100).map(line).collect();
            match &mut c.more {
                More::Nothing => {}
                More::Course(x) => x.lines.clone_from(&c.lines),
                More::Table(t) => {
                    let old = std::mem::take(&mut t.rows);
                    t.rows = (1..=100).map(|n| (n, name(n), n - 1, old[usize::from(n) % old.len()].3.clone())).collect();
                }
            }
        }
    }
    w
}

// ---- a client ----

/// Answers what [`Menu`] asks for, at once and with made-up data.
#[derive(Default)]
pub struct Client {
    pub clipboard: String,
    /// All that was asked for.
    pub done: Vec<Out>,
    pub shared: Option<Recipe>,
    count: i32,
}

impl Client {
    pub fn serve(&mut self, menu: &mut Menu, ui: &mut Ui) {
        // answers may ask for more
        for _ in 0..10 {
            let all = menu.take();
            if all.is_empty() {
                return;
            }
            for o in all {
                self.answer(menu, ui, &o);
                self.done.push(o);
            }
        }
    }

    fn answer(&mut self, menu: &mut Menu, ui: &mut Ui, o: &Out) {
        match o {
            Out::OpenMap { path, .. } => {
                let found = menu.world.maps.iter().find(|m| m.path() == Some(path)).map(setup);
                menu.map_opened(ui, found.ok_or_else(|| "This map cannot be read.".into()));
            }
            Out::OpenKey { key, teams } => {
                let side = u32::from(key.size());
                let game = crate::pages::key::game_of(key);
                let mut s = setup(&MapEntry { game, name: Words::Game(key.title()), players: key.players(), width: side, height: side, coop: false, ..map(0) });
                s.places.iter_mut().zip(key.sides(*teams)).for_each(|(p, t)| p.team = t);
                menu.map_opened(ui, Ok(s));
            }
            Out::OpenGenerated(r) => {
                let number = |id: &str, usual| if let Some(Setting::Number(n)) = r.values.get(id) { *n as u8 } else { usual };
                let (players, teams) = (number("players", 4), number("teams", 0));
                let mut s = setup(&MapEntry { players, coop: false, ..map(0) });
                if teams > 1 {
                    let team = |i: usize| (i * usize::from(teams) / usize::from(players)) as u8 + 1;
                    s.places.iter_mut().enumerate().for_each(|(i, p)| p.team = team(i));
                }
                menu.map_opened(ui, Ok(s));
            }
            Out::Speak(of) => {
                menu.world.speaking = of.is_some();
                menu.refresh(ui);
            }
            Out::OpenMission { .. } => {
                let mut s = setup(&map(1));
                s.campaign = true;
                menu.map_opened(ui, Ok(s));
            }
            Out::Land => {
                let game = menu.world.setup.as_ref().map_or(GameId::S4, |s| s.map.game);
                menu.land(ui, Ok(land(game)));
            }
            Out::Economy(tribe) => {
                // (the rules of Settlers IV need its files)
                let book = wusel_match::Rulebook::default();
                let other = Tribe { game: GameId::S3, number: tribe.number % 4 };
                let economy = wusel_chains::usual(&book, *tribe).or_else(|| wusel_chains::usual(&book, other));
                menu.world.chains.learn(Known { tribe: *tribe, economy: economy.map(Into::into), names: Default::default() });
                menu.refresh(ui);
            }
            Out::Describe(path) => {
                let d = Description { title: String::new(), text: "A quiet valley with two rivers. Stone is rare in the north.".into(), tips: String::new() };
                menu.described(ui, path, Some(d));
            }
            Out::Generate(_) => {
                let g = &mut menu.world.generator;
                (g.picture, g.fairness) = (g.picture + 1, Some(93));
                g.facts = vec![("Land".into(), "61 %".into()), ("Players".into(), "4".into())];
                menu.refresh(ui);
            }
            Out::MakeKey(key) => {
                let g = &mut menu.world.generator;
                (g.picture, g.fairness) = (g.picture + 1, None);
                g.facts = vec![("Size".into(), format!("{0} × {0}", key.size())), ("Players".into(), key.players().to_string())];
                menu.refresh(ui);
            }
            Out::Surprise(r, kept) => {
                self.count += 1;
                let seed = if kept.contains("seed") { r.seed.clone() } else { format!("chance {}", self.count) };
                let mut r = Recipe { seed, ..r.clone() };
                for d in menu.world.generator.dials.iter().filter(|d| !kept.contains(&d.id)) {
                    if let DialKind::Amount { from, to, .. } = d.kind {
                        r.values.insert(d.id.clone(), Setting::Number(from + self.count % (to - from)));
                    }
                }
                menu.recipe(r);
            }
            // somebody draws, and comes back
            Out::Sketch(r) => menu.recipe(Recipe { sketch: Some("land".into()), ..r.clone() }),
            Out::OtherGame(r, game) => menu.recipe(Recipe { game: *game, ..r.clone() }),
            Out::CopyRecipe(r) => {
                self.clipboard = wusel_share::encode(wusel_share::Kind::Map, "0.3.0", &serde_json::json!({ "seed": r.seed }));
                self.shared = Some(r.clone());
            }
            Out::ReadRecipe(_) => {
                let r = self.shared.clone().ok_or_else(|| "This is no map.".to_string());
                menu.recipe_read(ui, r.map(|r| (r, vec!["The size is smaller.".into()])));
            }
            Out::Duel { runs, .. } => {
                let tally = wusel_match::duel::Tally { runs: *runs, wins: [runs / 2, runs / 4], left: [u64::from(runs * 3), u64::from(*runs)], seconds: u64::from(runs * 95), error: None };
                menu.world.duel = Some(Fights { tally, all: *runs, over: true });
                menu.refresh(ui);
            }
            // (the sample has one list: of another tribe or another time there is nobody)
            Out::Season(crate::SeasonStep::Look(board)) if menu.world.season.is_some() => {
                let all = season();
                menu.world.season = Some(if all.board == *board { all } else { Season { board: board.clone(), rows: Vec::new(), tries: Vec::new(), ..all } });
                menu.refresh(ui);
            }
            Out::ShowCode => menu.show_code(ui, "K7MWP2XQ", 600),
            Out::Copy(text) | Out::SaveText { text, .. } => self.clipboard.clone_from(text),
            Out::Paste => menu.pasted(ui, &self.clipboard.clone()),
            Out::ReadMind(v) => {
                let found = menu.world.minds.iter().find(|m| m.recipe == *v).cloned();
                menu.mind_read(ui, found.ok_or_else(|| "This is no computer player.".into()));
            }
            Out::Listen { id, .. } => {
                menu.world.listening = Some(id.clone());
                menu.refresh(ui);
            }
            _ => {}
        }
    }
}

/// Eight people over a land, some of them ready, with an area for each of two teams.
pub fn choosing() -> crate::choosing::Choosing {
    use crate::choosing::{Chooser, Choosing};
    use wusel_ui::node::{Field, Mark, Plot};
    let names = ["Anna", "Mercutio Maximilian", "Gudrun the Quick", "Bo", "Philippa", "Lu", "Kim", "Someone with a long name"];
    let color = |n: usize| crate::menu::color(n as u8);
    let people = names.iter().enumerate().map(|(n, name)| Chooser {
        player: n as u8 + 1,
        name: name.to_string(),
        color: color(n),
        placed: n % 3 != 2,
        ready: n % 3 == 1,
    });
    let field = |left: f32, n: usize| Field {
        corners: [(left, 0.1), (left + 0.3, 0.1), (left + 0.3, 0.8), (left, 0.8)],
        color: color(n),
        ..Field::default()
    };
    let mark = |n: usize| Mark { at: (0.15 + 0.1 * n as f32, 0.3 + 0.05 * n as f32), color: color(n), text: (n + 1).to_string().into(), chosen: n == 0, wrong: false };
    let seen = Field { corners: [(0.1, 0.2), (0.5, 0.2), (0.5, 0.5), (0.1, 0.5)], color: [255; 4], hollow: true, ..Field::default() };
    let lines = [("Bo", "I would like the valley in the west."), ("Anna", "Then I take the coast. Whoever needs coal has to go around the lake, there is none in the south.")];
    Choosing {
        left: Some(85),
        people: people.collect(),
        me: Some(1),
        ready: (3, 8),
        note: crate::choosing::Note::Point,
        mini: Plot { ratio: 1.4, fields: vec![field(0.1, 0), field(0.6, 1), seen], discs: (0..6).map(mark).collect(), ..Plot::default() },
        chat: Some(lines.map(|(n, l)| (n.into(), l.into())).to_vec()),
        writing: None,
        host: false,
        pad: false,
    }
}

/// Somebody wants cheats in a match with others.
pub fn vote() -> Vote {
    let of = |player: u8, name: &str, color, yes| Voter { player, color, name: name.into(), yes };
    let people = vec![of(1, "Ben", [47, 158, 91, 255], true), of(2, "Anna", [229, 72, 77, 255], false), of(4, "Somebody with a long name", [79, 143, 247, 255], true)];
    Vote { by: "Ben".into(), seconds: 27, people }
}

/// What can be typed into the chat of a match that somebody plays alone.
pub fn commands() -> Vec<Command> {
    let of = |key, word, also, cheat| Command { key, word, also, cheat };
    vec![
        of("help", "help", "", false),
        of("ff", "ff", "/lose  /surrender", false),
        of("delete", "delete", "", false),
        of("cheats", "cheats", "", false),
        of("win", "win", "", true),
        of("skip", "skip 5m", "", true),
        of("skipto", "skipto 45m", "", true),
        of("gs", "gs 2", "", true),
        of("sm", "sm 1", "", true),
        of("kill", "kill 3", "", true),
        of("aioff", "aioff 3", "", true),
        of("aion", "aion 3", "", true),
        of("attack", "attack me", "", true),
    ]
}

/// Everybody in a match, as over one that somebody plays alone.
pub fn somebodies() -> Vec<Somebody> {
    let of = |player: u8, name: &str, game, number, tricks: &[(&'static str, &str)]| Somebody {
        player,
        name: name.into(),
        tribe: Some(Tribe { game, number }),
        color: player - 1,
        computer: player > 1,
        own: player == 1,
        about: vec!["Land: 1204 · Buildings: 41".into(), "Settlers: 188 · Soldiers: 37".into()],
        tricks: tricks.iter().map(|(name, word)| (*name, (*word).into())).collect(),
    };
    let four = [("switch", "!incubation2"), ("goods", "!Goods.AddPileEx(x, y, good, n)"), ("settlers", "!Settlers.AddSettlers(x, y, player, type, n)"), ("soldiers", "")];
    let own: Vec<_> = four.into_iter().chain([("sight", "Ctrl+F8"), ("win", "!win"), ("lose", "")]).collect();
    let other: Vec<_> = [("play", "Ctrl+2"), ("look", "")].into_iter().chain(four).chain([("win", "!win"), ("lose", "")]).collect();
    vec![of(1, "[DEBUG] Anna", GameId::S4, 0, &own), of(2, "Computer player", GameId::S4, 1, &other), of(3, "Hard one", GameId::S3, 2, &[("look", ""), ("goods", "")])]
}
