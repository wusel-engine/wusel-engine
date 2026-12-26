// SPDX-License-Identifier: GPL-3.0-or-later

//! What is new, by game. A line of the notes begins with the game it is about ("The Settlers IV: …",
//! "《工人物语4》：…"); one about several games or none is about the program as a whole.

use crate::{words::plain, world::News};
use wusel_match::GameId;

/// The order of the parts below what is about everything.
const ORDER: [GameId; 5] = [GameId::S4, GameId::S3, GameId::S2, GameId::S1, GameId::Wl];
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
        [game] => {
            let mut rest = rest.trim_start().chars();
            (Some(game), rest.next().map(|c| c.to_uppercase().chain(rest).collect()).unwrap_or_default())
        }
        _ => whole(),
    }
}

/// What a line about something put right says, in the languages of the notes: that it is "no longer" so
/// or right "again". Two pieces: the second comes after the first.
const PUT_RIGHT: [(&str, &str); 24] = [
    ("no longer", ""),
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

/// The notes of some versions as one text for `Body::Story`: with a heading for each game, first the
/// one whose menu this is, then what is about the whole program. `name`: the heading of a part.
pub(crate) fn told(news: &[&News], only: Option<GameId>, name: impl Fn(Option<GameId>) -> String) -> String {
    let bullet = |l: &String| l.starts_with("• ");
    // (written by hand, with headings of its own)
    let (listed, written): (Vec<&News>, Vec<&News>) = news.iter().copied().partition(|n| n.lines.iter().all(bullet));
    let mut lines: Vec<&String> = Vec::new();
    for l in listed.iter().flat_map(|n| &n.lines) {
        if !lines.contains(&l) {
            lines.push(l);
        }
    }
    let of: Vec<(Option<GameId>, String)> = lines.iter().map(|l| about(l.trim_start_matches("• "))).collect();
    let mut order: Vec<Option<GameId>> = only.map(Some).into_iter().chain([None]).chain(ORDER.map(Some)).collect();
    order.retain(|g| of.iter().any(|o| o.0 == *g));
    let mut seen = Vec::new();
    order.retain(|g| !seen.contains(g) && { seen.push(*g); true });
    let mut parts = Vec::new();
    if order.len() < 2 {
        parts.extend((!lines.is_empty()).then(|| lines.iter().map(|l| plain(l)).collect::<Vec<_>>().join("\n")));
    } else {
        parts.extend(order.iter().map(|g| {
            let points = of.iter().filter(|o| o.0 == *g).map(|o| format!("• {}", plain(&o.1)));
            [format!("*{}*", plain(&name(*g)))].into_iter().chain(points).collect::<Vec<_>>().join("\n")
        }));
    }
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
    fn the_parts_and_their_order() {
        let news = |version: &str, lines: &[&str]| News { version: version.into(), lines: lines.iter().map(|l| l.to_string()).collect(), ..News::default() };
        let name = |g: Option<GameId>| g.map_or("Wusel Engine".into(), |g| format!("{g:?}"));
        let new = news("0.5.3", &["• Settlers III: smoke", "• One menu", "• Settlers IV: a * b"]);
        let old = news("0.5.2", &["• Settlers IV: rings", "• One menu"]);
        // the newest first, and what two versions say only once
        assert_eq!(told(&[&new, &old], None, name), "*Wusel Engine*\n• One menu\n\n*S4*\n• A \\* b\n• Rings\n\n*S3*\n• Smoke");
        assert!(told(&[&new, &old], Some(GameId::S3), name).starts_with("*S3*\n• Smoke\n\n*Wusel Engine*"));
        // one part needs no heading, and what was written by hand stays as it is
        assert_eq!(told(&[&old, &news("0.5.1", &["All games", "• Settlers IV: all"])], Some(GameId::S1), name), "*Wusel Engine*\n• One menu\n\n*S4*\n• Rings\n\n*0.5.1*\nAll games\n• Settlers IV: all");
        assert_eq!(told(&[&news("0.5.0", &["• Settlers IV: rings"])], None, name), "• Settlers IV: rings");
        assert_eq!(told(&[], None, name), "");
    }
}
