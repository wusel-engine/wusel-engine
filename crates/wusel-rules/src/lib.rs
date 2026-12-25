// SPDX-License-Identifier: GPL-3.0-or-later

//! Which rules this program plays by, as one number per game.
//!
//! Two releases can play together, and show each other's replays, when the numbers of the games
//! in the match are the same. The numbers are made while this crate is compiled, from the sources
//! of the rules (see [`read`]): they change when a rule changes and stay when only menus,
//! pictures, texts or sound do, and they are the same for every system, for a source archive as
//! for a checkout, and for every program built from the same sources.
//!
//! Two things are not in them, because all releases have them in common: the compiler's version
//! and its settings. The rules only calculate with whole numbers and sort by keys that differ.
//! The *data* of the original games is not in them either: editions differ, and a match finds
//! that out by itself.

pub mod read;

/// By tag: `s2` (Settlers I too), `s3`, `s4`, `wl`, `mixed` for what holds several games in one
/// match together, and `script` for the scripts of maps and modes.
pub const NUMBERS: [(&str, u64); 6] = include!(concat!(env!("OUT_DIR"), "/numbers.rs"));

/// Of one tag.
pub fn number(tag: &str) -> Option<u64> {
    NUMBERS.iter().find(|n| n.0 == tag).map(|n| n.1)
}

/// So that people can compare it: `4f1c·9a02`.
pub fn short(number: u64) -> String {
    format!("{:04x}·{:04x}", number >> 48, number >> 32 & 0xffff)
}

/// One word for all that a match needs whose parts have these tags, to compare as it is:
/// `s4-0123456789abcdef`, `mixed.s2.s4-…`. `number` knows the number of a tag; `None` if one is
/// missing.
pub fn word(parts: &[&str], number: impl Fn(&str) -> Option<u64>) -> Option<String> {
    let numbers = parts.iter().map(|p| number(p)).collect::<Option<Vec<u64>>>()?;
    let all = match numbers[..] {
        [] => return None,
        [one] => one,
        _ => numbers.iter().fold(0xcbf2_9ce4_8422_2325, |h: u64, n| n.to_le_bytes().iter().fold(h, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))),
    };
    Some(format!("{}-{all:016x}", parts.join(".")))
}

/// A [`word`] for a service that brings people together who have never talked to each other: whoever
/// has the same one can play together. So it also says which messages both understand (`oldest`:
/// the oldest protocol, `OLDEST` in `wusel-net`): `s4-0123456789abcdef.19`.
pub fn stamp(word: &str, oldest: u32) -> String {
    format!("{word}.{oldest}")
}

/// All stamps of this program: every game alone, Settlers IV first, then all that can be played
/// together on one map (always on the ground of Settlers IV).
pub fn stamps(oldest: u32) -> Vec<String> {
    const OTHERS: [&str; 3] = ["s2", "s3", "wl"];
    let alone = ["s4", "s3", "s2", "wl"].map(|p| vec![p]);
    let mixed = (1..1 << OTHERS.len()).map(|set: usize| {
        let mut parts = vec!["mixed", "s4"];
        parts.extend(OTHERS.iter().enumerate().filter(|(n, _)| set >> n & 1 == 1).map(|(_, p)| p));
        parts.sort_unstable();
        parts
    });
    alone.into_iter().chain(mixed).filter_map(|p| Some(stamp(&word(&p, number)?, oldest))).collect()
}

#[cfg(test)]
mod tests {
    use super::read::{ASIDE, Code, Part, read, tokens};
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn hash(source: &str) -> u64 {
        Code::read(source).hash
    }

    #[test]
    fn what_was_built_in_is_what_is_there() {
        let now: Vec<(&str, u64)> = read(&root()).unwrap().iter().map(|p| (p.tag, p.number())).collect();
        assert_eq!(now, super::NUMBERS);
        let mut all: Vec<u64> = now.iter().map(|n| n.1).collect();
        all.dedup();
        assert_eq!(all.len(), 6);
    }

    #[test]
    fn stamps_for_services() {
        let all = super::stamps(19);
        // four games, and seven ways to put others beside Settlers IV
        assert_eq!(all.len(), 11);
        assert!(all[0].starts_with("s4-") && all[10].starts_with("mixed.s2.s3.s4.wl-"), "{all:?}");
        let of_a_service = |s: &String| s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b));
        assert!(all.iter().all(|s| s.ends_with(".19") && of_a_service(s)), "{all:?}");
        assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), 11);
        assert!(super::stamps(99999).iter().all(of_a_service));
    }

    #[test]
    fn remarks_and_tests_do_not_count() {
        let one = "fn a() -> u32 { 1 + 2 }\n";
        let same = "/// Adds.\r\n#[doc(hidden)] fn a()\r\n  -> u32 { /* a /* b */ c */ 1 + 2 } // sum\r\n\
                    #[cfg(test)]\r\nmod tests { fn b(x: &'a str) -> char { '}' } }\r\n#[cfg(test)] mod more;\r\n"
            .replace("#[doc(hidden)] ", "");
        assert_eq!(hash(one), hash(&same));
        assert_eq!(Code::read(&same).tests, ["more"]);
        for other in ["fn a() -> u32 { 1 + 3 }", "fn a() -> u32 { 1 - 2 }", "fn a() -> u64 { 1 + 2 }", "fn a() -> u32 { 12 }", "#[test] fn a() -> u32 { 1 + 2 }"] {
            assert_ne!(hash(one), hash(other), "{other}");
        }
        assert_ne!(hash("fn a(x: &[u8]) -> bool { b & &c }"), hash("fn a(x: &[u8]) -> bool { b && c }"));
        assert_ne!(hash(r#"const A: &str = "a  b";"#), hash(r#"const A: &str = "a b";"#));
        assert_ne!(hash(r#"const A: &str = "a // b";"#), hash(r#"const A: &str = "a // c";"#));
    }

    #[test]
    fn only_the_test_goes() {
        // whatever follows an item of a test still counts
        let tests = [
            "use super::{a, b::{c, d}};",
            "fn a<T>(x: [u8; 2]) -> Vec<(u8, u8)> { if x { ';' } else { \"}\" } }",
            "#[derive(Debug)] pub(crate) struct A { x: u8, }",
            "const X: [u8; 2] = [1, 2];",
            "impl A { fn b() {} }",
        ];
        for t in tests {
            assert_eq!(hash(&format!("fn x() {{}} #[cfg(test)] {t} fn y() {{}}")), hash("fn x() {} fn y() {}"), "{t}");
        }
        let of = |t: &str| hash(&format!("struct A {{ a: u8, {t} b: u8 }}"));
        assert_eq!(of("#[cfg(test)] pub seen: Vec<u8>,"), of(""));
        assert_ne!(of("seen: Vec<u8>,"), of(""));
        assert_eq!(hash("struct A { a: u8, #[cfg(test)] b: u8 } fn x() {}"), hash("struct A { a: u8, } fn x() {}"));
    }

    #[test]
    fn signs_and_strings() {
        let t = |s: &'static str| tokens(s).unwrap();
        assert_eq!(t("a&&b & &c"), ["a", "&&", "b", "&", "&", "c"]);
        assert_eq!(t(r##"r#"a"b"# b'"' '"' '\'' '\u{1F}' 'a 'é' b"\"" r"\" x"##), [r##"r#"a"b"#"##, "b'\"'", "'\"'", r"'\''", r"'\u{1F}'", "'a", "'é'", r#"b"\"""#, r#"r"\""#, "x"]);
        assert_eq!(t("a / b //c\n/ d"), ["a", "/", "b", "/", "d"]);
        for broken in ["fn a( {", "\"a", "/* a", "}", "a ` b"] {
            assert!(tokens(broken).is_none(), "{broken}");
        }
    }

    #[test]
    fn files_that_are_included() {
        let c = Code::read(r#"const A: &str = include_str!("../data/a.txt"); const B: &[u8] = include_bytes!(concat!("a", "b"));"#);
        assert_eq!(c.tables[0].as_deref(), Ok("../data/a.txt"));
        assert!(c.tables[1].is_err() && c.tables.len() == 2);
    }

    fn part<'a>(all: &'a [Part], tag: &str) -> &'a Part {
        all.iter().find(|p| p.tag == tag).unwrap()
    }

    #[test]
    fn the_rules_are_in_and_nothing_else() {
        let all = read(&root()).unwrap();
        let has = |tag: &str, end: &str| part(&all, tag).files.keys().any(|f| f.ends_with(end));
        for (tag, _) in super::NUMBERS.iter().filter(|n| !["mixed", "script"].contains(&n.0)) {
            assert!(has(tag, "wusel-match/src/lib.rs") && has(tag, "wusel-match/src/ai.rs"), "{tag}");
            assert!(has(tag, "wusel-layout/Cargo.toml") && has(tag, "bincode 1.3.3"), "{tag}");
            for f in part(&all, tag).files.keys() {
                assert!(!f.contains("/tests") && !f.contains("/examples/") && !f.contains("/bin/") && !f.contains("/layouts/"), "{tag}: {f}");
                for not in ["wusel-engine", "wusel-menu", "wusel-ui", "wusel-net", "wusel-options", "wusel-map", "wusel-ai", "wusel-rules", "wusel-match/src/mixed/", "wusel-match/src/script/"] {
                    assert!(!f.contains(not), "{tag}: {f}");
                }
            }
        }
        for (tag, file) in [
            ("s4", "wusel-game/data/tribes/romans.txt"),
            ("s4", "wusel-haul/src/lib.rs"),
            ("s3", "wusel-haul/src/near.rs"),
            ("s4", "wusel-formats/src/gfx.rs"),
            ("s3", "wusel-s3/data/buildings-roman.txt"),
            ("s3", "wusel-formats-s3/data/movables.txt"),
            ("wl", "wusel-wl/src/script/prelude.lua"),
            ("wl", "wusel-lua/src/prelude.lua"),
            // (it plays on the maps of Settlers II, too, so whoever reads them otherwise plays otherwise)
            ("wl", "wusel-wl/src/from_s2.rs"),
            ("wl", "wusel-formats-s2/src/map.rs"),
            ("wl", "wusel-formats-s2/src/terrain.rs"),
            ("mixed", "wusel-match/src/mixed/mod.rs"),
            ("script", "wusel-match/src/script/api.rs"),
            ("script", "wusel-match/src/words.rs"),
            ("script", "wusel-lua/src/vm.rs"),
        ] {
            assert!(has(tag, file), "{tag}: {file}");
        }
        // One game's rules are not another one's.
        assert!(!has("s4", "wusel-s3/src/lib.rs") && !has("s3", "wusel-game/src/lib.rs") && !has("s2", "wusel-wl/src/lib.rs"));
        // How many threads work, pictures, sound and the setting up of a match do not count.
        assert!(super::NUMBERS.iter().all(|(tag, _)| !has(tag, "wusel-threads/src/pool.rs")) && has("s4", "wusel-threads/src/pieces.rs"));
        for (tag, file) in [("s4", "wusel-formats/src/sound.rs"), ("s3", "wusel-formats-s3/src/graphics.rs"), ("s4", "wusel-match/src/setup.rs"), ("s3", "wusel-match/src/options.rs")] {
            assert!(root().join("crates").join(file).exists() && !has(tag, file), "{tag}: {file}");
        }
    }

    /// A list of things that are not there any more helps nobody.
    #[test]
    fn everything_aside_is_there() {
        for a in ASIDE {
            assert!(root().join(format!("crates/{}/src/{}.rs", a.of, a.module)).exists() || root().join(format!("crates/{}/src/{}", a.of, a.module)).is_dir(), "{}: {}", a.of, a.module);
            assert!(!a.why.is_empty());
        }
    }

    #[test]
    fn what_is_aside_counts_when_it_is_needed() {
        let named = |s: &str| Code::read(s).named.into_iter().map(|(a, b, c)| format!("{a}|{b}|{c}")).collect::<Vec<_>>();
        assert_eq!(named("use crate::setup::{Tribe, Setup as S};"), ["|setup|Setup", "|setup|Tribe"]);
        assert_eq!(named("use wusel_match::{ai, setup};"), ["wusel-match|setup|*"]);
        assert_eq!(named("fn a() { wusel_s3::load::start(1) }"), ["wusel-s3|load|start"]);
        assert_eq!(named("fn a(setup: u8) { b(setup, options) }"), Vec::<String>::new());
        assert_eq!(named("use wusel_formats::{map::{self, X}, sound::Y};"), ["wusel-formats|sound|Y"]);
        assert_eq!(named("use crate::options::*;"), ["|options|*"]);
    }
}
