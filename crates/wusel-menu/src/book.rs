// SPDX-License-Identifier: GPL-3.0-or-later

//! The book: how each game works, in words of our own. Its texts are in `book/<language>.txt`, in
//! the order in which they are shown:
//!
//! ```text
//! # s4.mines            a chapter: game and name, below it its title
//! Mines
//! A line of text. {mines.other} is the number the rules have now (`wusel_stats::Stat::name`).
//! = Finds               a heading
//! * Bread               one of several points
//! Small tower | 37      a name and what stands for it
//! ```
//!
//! What belongs to a chapter beside its words is in [`CHAPTERS`]. A new one needs its text in all
//! six languages; `tests/book.rs` says what is missing.

use wusel_stats::Subject;

/// What a chapter has beside its words.
pub struct Chapter {
    pub id: &'static str,
    /// Its picture: a thing of the game, by its name in the rules.
    pub pic: (Subject, &'static str),
    /// The buildings it is about, by their names in the rules.
    pub houses: &'static [&'static str],
    /// Other chapters about the same.
    pub see: &'static [&'static str],
}

impl Chapter {
    /// `s4`.
    pub fn tag(&self) -> &'static str {
        self.id.split_once('.').map_or("", |i| i.0)
    }
}

/// A line of a chapter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Text(&'static str),
    Head(&'static str),
    Point(&'static str),
    Pair(&'static str, &'static str),
}

/// The words of a chapter.
#[derive(Clone, Debug)]
pub struct Words {
    pub id: &'static str,
    pub title: &'static str,
    pub parts: Vec<Part>,
}

const TEXTS: [(&str, &str); 1] = [("en", include_str!("../book/en.txt"))];

/// The book in this language (as in [`crate::words`]); in English if it has none.
pub fn words(language: &str) -> &'static [Words] {
    static ALL: std::sync::OnceLock<Vec<(&str, Vec<Words>)>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| TEXTS.iter().map(|(l, text)| (*l, read(text))).collect());
    all.iter().find(|a| a.0 == language).unwrap_or(&all[0]).1.as_slice()
}

fn read(text: &'static str) -> Vec<Words> {
    let mut out: Vec<Words> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(id) = line.strip_prefix("# ") {
            out.push(Words { id, title: "", parts: Vec::new() });
            continue;
        }
        let Some(last) = out.last_mut() else { continue };
        let part = match line.split_once(' ') {
            _ if last.title.is_empty() => {
                last.title = line;
                continue;
            }
            Some(("=", head)) => Part::Head(head),
            Some(("*", point)) => Part::Point(point),
            _ => line.split_once(" | ").map_or(Part::Text(line), |(name, value)| Part::Pair(name, value)),
        };
        last.parts.push(part);
    }
    out
}

/// A text with the numbers in place of their names; `None`: one of them is not known.
pub fn filled(text: &str, number: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, more)) = rest.split_once('{') {
        let (name, after) = more.split_once('}')?;
        out.push_str(before);
        out.push_str(&number(name)?);
        rest = after;
    }
    out.push_str(rest);
    Some(out)
}

/// The numbers a text names.
pub fn numbers(text: &str) -> impl Iterator<Item = &str> {
    text.split('{').skip(1).filter_map(|t| t.split_once('}')).map(|t| t.0)
}

const fn chapter(
    id: &'static str,
    pic: (Subject, &'static str),
    houses: &'static [&'static str],
    see: &'static [&'static str],
) -> Chapter {
    Chapter { id, pic, houses, see }
}

use Subject::{Building as B, Unit as U};

/// All chapters, in the order of the texts.
#[rustfmt::skip]
pub const CHAPTERS: &[Chapter] = &[
    chapter("s4.begin", (B, "BUILDING_RESIDENCESMALL"), &["BUILDING_WOODCUTTERHUT", "BUILDING_FORESTERHUT", "BUILDING_SAWMILL", "BUILDING_STONECUTTERHUT"], &["s4.build", "s4.wood", "s4.people"]),
    chapter("s4.tribes", (B, "BUILDING_BIGTEMPLE"), &[], &["s4.soldiers", "s4.machines", "s4.dark"]),
    chapter("s4.land", (B, "BUILDING_GUARDTOWERSMALL"), &["BUILDING_GUARDTOWERSMALL", "BUILDING_GUARDTOWERBIG", "BUILDING_CASTLE"], &["s4.attack", "s4.special"]),
    chapter("s4.build", (U, "SETTLER_BUILDER"), &[], &["s4.wood", "s4.people", "s4.carry"]),
    chapter("s4.carry", (U, "SETTLER_CARRIER"), &["BUILDING_STORAGEAREA"], &["s4.people", "s4.trade"]),
    chapter("s4.wood", (B, "BUILDING_SAWMILL"), &["BUILDING_WOODCUTTERHUT", "BUILDING_FORESTERHUT", "BUILDING_SAWMILL", "BUILDING_STONECUTTERHUT", "BUILDING_STONEMINE"], &["s4.build", "s4.mines"]),
    chapter("s4.food", (B, "BUILDING_BAKERY"), &["BUILDING_GRAINFARM", "BUILDING_MILL", "BUILDING_WATERWORKHUT", "BUILDING_BAKERY", "BUILDING_FISHERHUT", "BUILDING_HUNTERHUT", "BUILDING_ANIMALRANCH", "BUILDING_SLAUGHTERHOUSE"], &["s4.mines"]),
    chapter("s4.mines", (B, "BUILDING_COALMINE"), &["BUILDING_COALMINE", "BUILDING_IRONMINE", "BUILDING_GOLDMINE", "BUILDING_STONEMINE", "BUILDING_SULFURMINE"], &["s4.food", "s4.metal", "s4.special"]),
    chapter("s4.metal", (B, "BUILDING_SMELTIRON"), &["BUILDING_SMELTIRON", "BUILDING_SMELTGOLD", "BUILDING_TOOLSMITH", "BUILDING_WEAPONSMITH"], &["s4.mines", "s4.soldiers"]),
    chapter("s4.people", (B, "BUILDING_RESIDENCEMEDIUM"), &["BUILDING_RESIDENCESMALL", "BUILDING_RESIDENCEMEDIUM", "BUILDING_RESIDENCEBIG"], &["s4.carry", "s4.special"]),
    chapter("s4.soldiers", (B, "BUILDING_BARRACKS"), &["BUILDING_BARRACKS", "BUILDING_WEAPONSMITH", "BUILDING_HEALERHUT"], &["s4.strength", "s4.attack", "s4.machines"]),
    chapter("s4.strength", (B, "BUILDING_EYECATCHER03"), &[], &["s4.ornaments", "s4.soldiers"]),
    chapter("s4.attack", (B, "BUILDING_CASTLE"), &["BUILDING_GUARDTOWERSMALL", "BUILDING_GUARDTOWERBIG", "BUILDING_CASTLE", "BUILDING_LOOKOUTTOWER"], &["s4.strength", "s4.land", "s4.machines"]),
    chapter("s4.special", (U, "SETTLER_GEOLOGIST"), &[], &["s4.mines", "s4.land", "s4.dark"]),
    chapter("s4.magic", (B, "BUILDING_SMALLTEMPLE"), &["BUILDING_SMALLTEMPLE", "BUILDING_BIGTEMPLE"], &["s4.tribes"]),
    chapter("s4.trade", (B, "BUILDING_MARKETPLACE"), &["BUILDING_MARKETPLACE", "BUILDING_DONKEYRANCH"], &["s4.ships", "s4.carry"]),
    chapter("s4.ships", (B, "BUILDING_SHIPYARDA"), &["BUILDING_SHIPYARDA", "BUILDING_PORTA"], &["s4.trade"]),
    chapter("s4.machines", (B, "BUILDING_VEHICLEHALL"), &["BUILDING_VEHICLEHALL", "BUILDING_AMMOMAKERHUT", "BUILDING_SULFURMINE"], &["s4.attack"]),
    chapter("s4.ornaments", (B, "BUILDING_EYECATCHER02"), &["BUILDING_EYECATCHER01"], &["s4.strength", "s4.metal"]),
    chapter("s4.dark", (B, "BUILDING_MUSHROOMFARM"), &["BUILDING_MUSHROOMFARM"], &["s4.special", "s4.attack"]),
];

/// The chapter of this name.
pub fn find(id: &str) -> Option<&'static Chapter> {
    CHAPTERS.iter().find(|c| c.id == id)
}

/// The chapter a building belongs to: the first that is about it.
pub fn about(tag: &str, house: &str) -> Option<&'static Chapter> {
    CHAPTERS.iter().find(|c| c.tag() == tag && c.houses.contains(&house))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_a_text_is_read() {
        let all = read("# s4.a\nTitle\nText with {x}.\n= Head\n* One\nName | 5 {y}\n\n# s4.b\nOther\n");
        assert_eq!(all.iter().map(|w| (w.id, w.title)).collect::<Vec<_>>(), [("s4.a", "Title"), ("s4.b", "Other")]);
        assert_eq!(all[0].parts, [Part::Text("Text with {x}."), Part::Head("Head"), Part::Point("One"), Part::Pair("Name", "5 {y}")]);
        assert_eq!(numbers("a {x} b {y}").collect::<Vec<_>>(), ["x", "y"]);
        let known = |n: &str| (n == "x").then(|| "7".to_owned());
        assert_eq!(filled("Text with {x}.", known).as_deref(), Some("Text with 7."));
        assert_eq!(filled("{y}", known), None);
    }

    /// Every language has all chapters in the same order, with the same numbers in them, and each of
    /// them is told in as many parts.
    #[test]
    fn every_chapter_in_every_language() {
        let of = |w: &Words| {
            let texts = |p: &Part| match *p {
                Part::Text(t) | Part::Head(t) | Part::Point(t) => vec![t],
                Part::Pair(a, b) => vec![a, b],
            };
            let mut all: Vec<&str> = w.parts.iter().flat_map(texts).flat_map(numbers).collect();
            all.sort_unstable();
            let kinds: Vec<_> = w.parts.iter().map(std::mem::discriminant).collect();
            (w.id, all, kinds)
        };
        let ids: Vec<&str> = CHAPTERS.iter().map(|c| c.id).collect();
        for (language, _) in TEXTS {
            assert_eq!(words(language).iter().map(|w| w.id).collect::<Vec<_>>(), ids, "{language}");
            for (theirs, ours) in words(language).iter().zip(words("en")) {
                assert_eq!(of(theirs), of(ours), "{language}");
            }
        }
        for c in CHAPTERS {
            assert!(c.see.iter().all(|s| find(s).is_some_and(|o| o.tag() == c.tag() && o.id != c.id)), "{}: {:?}", c.id, c.see);
        }
    }
}
