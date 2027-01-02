// SPDX-License-Identifier: GPL-3.0-or-later

//! What is new, by game, and there by kind: new, put right, other. A line of the notes begins with the game it is about ("The Settlers IV: …",
//! "《工人物语4》：…"); one about several games or none is about the program as a whole. 3D is a part of its own.

use crate::{
    words::plain,
    world::{News, tag},
};
use wusel_match::GameId;

/// What a change is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The whole program, or several games.
    All,
    Game(GameId),
    /// The view in 3D.
    Deep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    New,
    Fixed,
    Other,
}

/// One point of what a version brought, as it reads below a heading with its part and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub part: Part,
    pub kind: Kind,
    pub text: String,
}

/// The order of the parts and of the kinds in each.
const PARTS: [Part; 7] = [Part::All, Part::Game(GameId::S1), Part::Game(GameId::S2), Part::Game(GameId::S3), Part::Game(GameId::S4), Part::Game(GameId::Wl), Part::Deep];
const KINDS: [Kind; 3] = [Kind::New, Kind::Fixed, Kind::Other];

impl Part {
    /// As the files call it: `wusel`, `s4`, `3d`.
    pub fn of(name: &str) -> Option<Part> {
        PARTS.into_iter().find(|p| match p {
            Part::All => name == "wusel",
            Part::Game(g) => name == tag(*g),
            Part::Deep => name == "3d",
        })
    }
}

impl Kind {
    pub fn of(name: &str) -> Option<Kind> {
        KINDS.into_iter().find(|k| k.tag() == name)
    }

    pub fn tag(self) -> &'static str {
        match self {
            Kind::New => "new",
            Kind::Fixed => "fixed",
            Kind::Other => "other",
        }
    }
}

/// A line of the notes: what it is about and its kind, if nobody has said that, tell its English
/// words; `said` is what the player reads.
pub fn change(english: &str, said: &str, part: Option<Part>, kind: Option<Kind>) -> Change {
    let text = match part {
        Some(_) => said.to_string(),
        None if is_deep(english) => match said.split_once([':', '：']) {
            Some((front, rest)) if front.trim() == "3D" => capital(rest),
            _ => said.to_string(),
        },
        None => about(said).1,
    };
    let guessed = || if is_deep(english) { Part::Deep } else { about(english).0.map_or(Part::All, Part::Game) };
    let kind = kind.unwrap_or(if put_right(english) { Kind::Fixed } else { Kind::New });
    Change { part: part.unwrap_or_else(guessed), kind, text }
}

/// Whether an English line is about the view in 3D.
fn is_deep(line: &str) -> bool {
    line.starts_with("3D") || [" in 3D", "3D view"].iter().any(|w| line.contains(w))
}

/// A text that stood behind a colon.
fn capital(rest: &str) -> String {
    let mut rest = rest.trim_start().chars();
    rest.next().map(|c| c.to_uppercase().chain(rest).collect()).unwrap_or_default()
}

const ROMAN: [(&str, GameId); 4] = [("I", GameId::S1), ("II", GameId::S2), ("III", GameId::S3), ("IV", GameId::S4)];
const CHINESE: &str = "工人物语";

/// The game a line is about, and the line as it reads below a heading with the name of this game.
fn about(line: &str) -> (Option<GameId>, String) {
    let whole = || (None, line.to_string());
    let Some((front, rest)) = line.split_once([':', '：']) else { return whole() };
    let (mut games, mut more) = (Vec::new(), false);
    let settlers = ["Settlers", "Siedler", CHINESE].iter().any(|n| front.contains(n));
    if !settlers && !front.contains("Widelands") {
        return whole();
    }
    // digits and letters without a space between them, as in "工人物语4", are words of their own
    let spaced: String = front.replace(CHINESE, " ").chars().flat_map(|c| if ('1'..='4').contains(&c) { vec![' ', c, ' '] } else { vec![c] }).collect();
    for word in spaced.split(|c: char| c.is_whitespace() || "《》,.„“”\"()（），、".contains(c)).filter(|w| !w.is_empty()) {
        let digit = word.parse::<usize>().ok().and_then(|n| ROMAN.get(n.wrapping_sub(1)));
        match ROMAN.iter().find(|r| r.0 == word).or(digit) {
            Some(r) if settlers => games.push(r.1),
            _ if word == "Widelands" => games.push(GameId::Wl),
            _ if ["The", "Die", "Settlers", "Siedler"].contains(&word) => {}
            _ => more = true,
        }
    }
    games.dedup();
    match games[..] {
        // (what stands beside the name, such as "on Windows", belongs to what is told)
        [game] if more => (Some(game), line.to_string()),
        [game] => (Some(game), capital(rest)),
        _ => whole(),
    }
}

/// What a line about something put right says, in the languages of the notes: that it is "no longer" so
/// or right "again". Two pieces: the second comes after the first.
const PUT_RIGHT: [(&str, &str); 29] = [
    ("no longer", ""),
    ("no more ", ""),
    (" again", ""),
    ("any more", ""),
    ("Small fixes", ""),
    ("nicht mehr", ""),
    (" wieder ", ""),
    (" wieder.", ""),
    ("kein", " mehr"),
    ("behobene Fehler", ""),
    ("Fehlerbehebungen", ""),
    (" ne ", " plus"),
    (" n'", " plus"),
    (" n’", " plus"),
    ("à nouveau", ""),
    ("de nouveau", ""),
    ("Petites corrections", ""),
    (" ya no ", ""),
    ("de nuevo", ""),
    ("Pequeñas correcciones", ""),
    ("już nie", ""),
    ("znowu", ""),
    ("znów", ""),
    ("Drobne poprawki", ""),
    ("больше не", ""),
    ("снова", ""),
    ("Небольшие исправления", ""),
    ("不再", ""),
    ("小修复", ""),
];

/// Whether a line is about something that was wrong before, as far as its words tell.
fn put_right(line: &str) -> bool {
    PUT_RIGHT.iter().any(|(first, then)| line.split_once(first).is_some_and(|(_, rest)| rest.contains(then)))
}

/// The most important first: what is about the games somebody plays (`mine`) or about the whole
/// program, then the others; of each what is new before what was put right, and there a line about one
/// of their games before one about everything. What is left equal stays in its order, the newest first.
pub(crate) fn sort(lines: &mut [&String], mine: impl Fn(GameId) -> bool) {
    lines.sort_by_cached_key(|l| {
        let game = about(l.trim_start_matches("• ")).0;
        (game.is_some_and(|g| !mine(g)), put_right(l), game.is_none())
    });
}

/// It is about the whole program or about one of these games.
pub(crate) fn is_shown(line: &str, shown: impl Fn(GameId) -> bool) -> bool {
    about(line.trim_start_matches("• ")).0.is_none_or(shown)
}

/// The notes of some versions as one text for `Body::Story`: with a heading for each kind of change of
/// each part, first the game whose menu this is, then what is about the whole program. `shown`: the
/// games it speaks of, `name`: the heading.
pub(crate) fn told(news: &[&News], only: Option<GameId>, shown: impl Fn(GameId) -> bool, name: impl Fn(Part, Kind) -> String) -> String {
    let point = |l: &String| l.strip_prefix("• ").map(|l| change(l, l, None, None));
    // (written by hand, with headings of its own)
    let (listed, written): (Vec<&News>, Vec<&News>) = news.iter().copied().partition(|n| !n.changes.is_empty() || n.lines.iter().all(|l| l.starts_with("• ")));
    let mut changes: Vec<Change> = Vec::new();
    for n in listed {
        let all = if n.changes.is_empty() { n.lines.iter().filter_map(point).collect() } else { n.changes.clone() };
        for c in all {
            if !changes.contains(&c) && !matches!(c.part, Part::Game(g) if !shown(g)) {
                changes.push(c);
            }
        }
    }
    let first = only.map(Part::Game);
    let order = first.into_iter().chain(PARTS.into_iter().filter(|p| Some(*p) != first));
    let mut groups = Vec::new();
    for (part, kind) in order.flat_map(|p| KINDS.map(|k| (p, k))) {
        let points: Vec<String> = changes.iter().filter(|c| (c.part, c.kind) == (part, kind)).map(|c| format!("• {}", plain(&c.text))).collect();
        if !points.is_empty() {
            groups.push((part, kind, points.join("\n")));
        }
    }
    let mut parts: Vec<String> = match &groups[..] {
        // (nothing to keep apart)
        [(Part::All, _, points)] => vec![points.clone()],
        all => all.iter().map(|(part, kind, points)| format!("*{}*\n{points}", plain(&name(*part, *kind)))).collect(),
    };
    let several = news.len() > 1;
    parts.extend(written.iter().map(|n| {
        let head = several.then(|| format!("*{}*", plain(&n.version)));
        head.into_iter().chain(n.lines.iter().map(|l| plain(l))).collect::<Vec<_>>().join("\n")
    }));
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_which_game_it_is_about() {
        let is = |line: &str, game: Option<GameId>, rest: &str| assert_eq!(about(line), (game, rest.to_string()), "{line}");
        is("The Settlers IV: the rings go on over water", Some(GameId::S4), "The rings go on over water");
        is("Settlers III: smoke", Some(GameId::S3), "Smoke");
        is("Die Siedler I: Straßen", Some(GameId::S1), "Straßen");
        is("The Settlers II : les routes", Some(GameId::S2), "Les routes");
        is("《工人物语4》：圆圈", Some(GameId::S4), "圆圈");
        is("工人物语3：烟", Some(GameId::S3), "烟");
        is("《工人物语 IV》：圆圈", Some(GameId::S4), "圆圈");
        is("Widelands: trees", Some(GameId::Wl), "Trees");
        // more than the name: nothing is lost
        is("Settlers IV on Windows: dragging", Some(GameId::S4), "Settlers IV on Windows: dragging");
        is("Neue Option für Die Siedler IV: Ringe", Some(GameId::S4), "Neue Option für Die Siedler IV: Ringe");
        // several, none, or something that only looks like it
        for line in [
            "The Settlers III and IV: signs",
            "Die Siedler II, III und Widelands: Karten",
            "《工人物语3》和《工人物语4》：标志",
            "Widelands mit den Bildern von Die Siedler II: Häuser",
            "One menu for all games",
            "New option: rings",
            "In a match I can: wait",
        ] {
            is(line, None, line);
        }
    }

    #[test]
    fn the_most_important_first() {
        let lines = [
            "• The Settlers II: boats",
            "• The Settlers IV: carriers go round the land of others again.",
            "• One menu",
            "• The menu no longer trembles",
            "• The Settlers IV: larger maps",
            "• Widelands: trees no longer fall",
            "• The Settlers IV: rings",
        ]
        .map(String::from);
        let sorted = |mine: &[GameId]| {
            let mut all: Vec<&String> = lines.iter().collect();
            sort(&mut all, |g| mine.contains(&g));
            all.into_iter().map(|l| lines.iter().position(|x| x == l).unwrap()).collect::<Vec<_>>()
        };
        assert_eq!(sorted(&[GameId::S4]), [4, 6, 2, 1, 3, 0, 5]);
        assert_eq!(sorted(&[GameId::S2]), [0, 2, 3, 4, 6, 1, 5]);
        // the same in the other languages
        for l in ["Die Karte zittert nicht mehr", "Ziehen geht wieder unter Windows", "La carte ne tremble plus", "El mapa ya no tiembla", "Карта больше не дрожит", "地图不再抖动", "Kleine Fehlerbehebungen und Verbesserungen."] {
            assert!(put_right(l), "{l}");
        }
        for l in ["Die Karte zeigt mehr", "La carte montre plus de détails", "Es gibt größere Karten", "地图更大"] {
            assert!(!put_right(l), "{l}");
        }
    }

    #[test]
    fn a_change_has_a_part_and_a_kind() {
        let is = |english: &str, said: &str, part: Part, kind: Kind, text: &str| assert_eq!(change(english, said, None, None), Change { part, kind, text: text.into() }, "{english}");
        is("Settlers III: no more lines", "Die Siedler III: keine Linien mehr", Part::Game(GameId::S3), Kind::Fixed, "Keine Linien mehr");
        is("One menu", "Ein Menü", Part::All, Kind::New, "Ein Menü");
        is("3D: softer light", "3D：光线更柔和", Part::Deep, Kind::New, "光线更柔和");
        // (which game it is about would be lost)
        is("Settlers IV: houses stand on slopes in 3D", "Die Siedler IV: Häuser stehen in 3D am Hang", Part::Deep, Kind::New, "Die Siedler IV: Häuser stehen in 3D am Hang");
        // whoever wrote it knew better than its words
        assert_eq!(change("Roads no longer end", "Roads no longer end", Some(Part::Game(GameId::S1)), Some(Kind::Other)).kind, Kind::Other);
        assert_eq!(["wusel", "s1", "s4", "wl", "3d", "s9"].map(Part::of), [Some(Part::All), Some(Part::Game(GameId::S1)), Some(Part::Game(GameId::S4)), Some(Part::Game(GameId::Wl)), Some(Part::Deep), None]);
        assert_eq!(["new", "fixed", "other", ""].map(Kind::of), [Some(Kind::New), Some(Kind::Fixed), Some(Kind::Other), None]);
    }

    #[test]
    fn the_parts_and_their_order() {
        let news = |version: &str, lines: &[&str]| News { version: version.into(), lines: lines.iter().map(|l| l.to_string()).collect(), ..News::default() };
        let name = |p: Part, k: Kind| match p {
            Part::All => format!("Wusel {k:?}"),
            Part::Game(g) => format!("{g:?} {k:?}"),
            Part::Deep => format!("3D {k:?}"),
        };
        let new = news("0.5.3", &["• Settlers IV: a * b", "• 3D: light", "• One menu", "• Settlers III: smoke", "• Settlers IV: towers no longer burn"]);
        let old = news("0.5.2", &["• Settlers IV: rings", "• One menu"]);
        // the newest first, and what two versions say only once
        assert_eq!(
            told(&[&new, &old], None, |_| true, name),
            "*Wusel New*\n• One menu\n\n*S3 New*\n• Smoke\n\n*S4 New*\n• A \\* b\n• Rings\n\n*S4 Fixed*\n• Towers no longer burn\n\n*3D New*\n• Light"
        );
        assert!(told(&[&new, &old], Some(GameId::S3), |_| true, name).starts_with("*S3 New*\n• Smoke\n\n*Wusel New*"));
        // what was written by hand stays as it is
        assert_eq!(told(&[&old, &news("0.5.1", &["All games", "• Settlers IV: all"])], Some(GameId::S1), |_| true, name), "*Wusel New*\n• One menu\n\n*S4 New*\n• Rings\n\n*0.5.1*\nAll games\n• Settlers IV: all");
        // nothing to keep apart: no heading
        assert_eq!(told(&[&news("0.5.0", &["• One menu"])], None, |_| true, name), "• One menu");
        assert_eq!(told(&[], None, |_| true, name), "");
        assert!(!told(&[&new, &old], None, |g| g != GameId::S3, name).contains("Smoke"));
        // one that comes with its parts
        let sorted = News { changes: vec![Change { part: Part::Deep, kind: Kind::Other, text: "Cards".into() }], lines: vec!["Whatever".into()], ..News::default() };
        assert_eq!(told(&[&sorted], None, |_| true, name), "*3D Other*\n• Cards");
    }
}
