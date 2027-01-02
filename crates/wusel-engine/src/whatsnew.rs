//! "What's new": after an update, the main menu shows the release notes of
//! every version since the one the player last saw (unless switched off), and
//! those of all versions whenever somebody wants to read them.
//! What is built in (`build.rs`) begins with a collection of everything up to the
//! version it is named after (`changes.json`); each release since then adds its own
//! notes. Nothing of that comes from the network, only the notes of newer
//! versions do, with the updater's check.

use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;
use wusel_menu::telling::{Change, Kind, Part, change};

const HISTORY: &str = include_str!(concat!(env!("OUT_DIR"), "/history.json"));

/// What a release brought.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Release {
    pub version: String,
    /// `2026-12-24`; empty: not known.
    #[serde(default)]
    pub date: String,
    /// All of it as one text, a line for each point.
    #[serde(default)]
    pub text: String,
    /// The same in other languages, by their tags (`de`), as far as somebody has translated it.
    #[serde(default)]
    pub words: BTreeMap<String, String>,
    /// The same point by point; empty: only the text is known.
    #[serde(default)]
    pub lines: Vec<Line>,
    /// It came after the version the player last saw.
    #[serde(skip)]
    pub new: bool,
}

/// One point of what a release brought.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Line {
    /// In English. Without a `part` it begins with the game it is about, if it is about one.
    text: String,
    #[serde(default)]
    words: BTreeMap<String, String>,
    /// `wusel`, `s1` … `s4`, `wl`, `3d`
    part: Option<String>,
    /// `new`, `fixed`, `other`
    kind: Option<String>,
    /// In the language of the reader, once that is known.
    #[serde(skip)]
    said: Option<String>,
}

impl Line {
    /// As the menu shows it. What it is about is found in the English words.
    pub fn change(&self) -> Change {
        let said = self.said.as_ref().unwrap_or(&self.text);
        change(&self.text, said, self.part.as_deref().and_then(Part::of), self.kind.as_deref().and_then(Kind::of))
    }
}

fn cache_file() -> PathBuf {
    crate::paths::user_dir().join("release-notes.json")
}

/// As it is built in, of the release that is ready to be installed.
fn next_file() -> PathBuf {
    crate::paths::user_dir().join(NEXT)
}

/// What a release calls the file with the notes of all releases.
pub const NEXT: &str = "whats-new.json";

/// Keep the history a newer release has with it, in all languages.
pub fn cache_history(json: &[u8]) -> anyhow::Result<()> {
    serde_json::from_slice::<Vec<Release>>(json)?;
    std::fs::create_dir_all(crate::paths::user_dir())?;
    Ok(std::fs::write(next_file(), json)?)
}

fn load() -> BTreeMap<String, String> {
    std::fs::read(cache_file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

/// Keep the notes of the releases in `list` (the releases API's answer).
pub fn cache_notes(list: &serde_json::Value) {
    let mut notes = load();
    for r in list.as_array().into_iter().flatten() {
        if let (Some(tag), Some(body)) = (r["tag_name"].as_str(), r["body"].as_str()) {
            notes.insert(tag.trim_start_matches('v').to_string(), body.to_string());
        }
    }
    if let Some(d) = cache_file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(cache_file(), serde_json::to_vec(&notes).unwrap_or_default());
}

/// The notes of all releases, newest first. `seen`: the version the player last
/// saw, `None` on the very first start (then nothing is new). `next`: a version
/// that is ready to be installed.
pub fn all(seen: Option<&str>, next: Option<&str>) -> Vec<Release> {
    use crate::updater::{VERSION, newer as is_newer};
    let mut known: Vec<Release> = serde_json::from_str(HISTORY).unwrap_or_default();
    known.iter_mut().for_each(|r| r.version = counted(&r.version, VERSION));
    let newer: Vec<Release> = std::fs::read(next_file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
    known.extend(newer.into_iter().filter(|r| is_newer(&r.version, VERSION)));
    // (older notes that were kept are in the collection)
    let mut cached = load();
    cached.retain(|v, _| is_newer(v, VERSION));
    let mut all = together(known, cached, VERSION, seen, next);
    all.iter_mut().for_each(|r| r.speak(&crate::tr::language()));
    all
}

/// The name of something built in: the collection may already be called after the version that comes
/// next. What is in it is here, so until then it goes by the number that counts now.
fn counted(version: &str, current: &str) -> String {
    if !crate::updater::newer(version, current) {
        return version.into();
    }
    current.split(['.', '-']).take(2).collect::<Vec<_>>().join(".")
}

impl Release {
    /// From now on `text` is in this language, if there is one of it.
    fn speak(&mut self, language: &str) {
        if let Some(text) = self.words.remove(language) {
            self.text = text;
        }
        for line in &mut self.lines {
            line.said = line.words.remove(language);
        }
    }
}

fn together(built_in: Vec<Release>, cached: BTreeMap<String, String>, current: &str, seen: Option<&str>, next: Option<&str>) -> Vec<Release> {
    use crate::updater::{is_test, newer};
    let mut all = built_in;
    for (version, text) in cached {
        if !all.iter().any(|r| r.version == version) {
            all.push(Release { version, text, ..Release::default() });
        }
    }
    all.retain(|r| !newer(&r.version, next.unwrap_or(current)));
    // (what a test version brought is told again by the next finished one)
    let finished = all.iter().map(|r| r.version.clone()).filter(|v| !is_test(v)).reduce(|a, b| if newer(&b, &a) { b } else { a });
    all.retain(|r| !is_test(&r.version) || finished.as_ref().is_none_or(|f| newer(&r.version, f)));
    let updated = seen.is_some_and(|s| newer(current, s));
    if updated && !all.iter().any(|r| r.version == current) {
        all.push(Release { version: current.into(), text: tr!("whatsnew-no-notes"), ..Release::default() });
    }
    for r in &mut all {
        r.new = updated && seen.is_some_and(|s| newer(&r.version, s)) && !newer(&r.version, current);
    }
    all.sort_by(|a, b| if newer(&a.version, &b.version) { Ordering::Less } else if newer(&b.version, &a.version) { Ordering::Greater } else { Ordering::Equal });
    all
}

/// Release notes as plain lines: list marks become bullets, headings and
/// links lose their markup, remarks about a release's files are left out.
pub fn plain(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("<!--") && !(l.starts_with('_') && l.ends_with('_')))
        .map(|l| {
            let l = l.trim_start_matches('#').trim();
            let l = match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
                Some(rest) => format!("• {rest}"),
                None => l.to_string(),
            };
            l.replace("**", "").replace('`', "")
        })
        .collect()
}

/// The question the menu shows (or none), and remembers the version as seen.
pub fn question() -> Option<crate::menu::Question> {
    let seen = crate::settings::last_seen_version();
    crate::settings::set_last_seen_version(crate::updater::VERSION);
    if !crate::settings::changelog_on() {
        return None;
    }
    let list: Vec<Release> = all(seen.as_deref(), None).into_iter().filter(|r| r.new).collect();
    if list.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for r in &list {
        if list.len() > 1 {
            lines.push(tr!("whatsnew-version", version = r.version.as_str()));
        }
        lines.extend(plain(&r.text));
    }
    // the dialog has room for a dozen lines
    if lines.len() > 12 {
        lines.truncate(11);
        lines.push(tr!("whatsnew-more"));
    }
    Some(crate::menu::Question {
        id: "whatsnew",
        title: tr!("whatsnew-title", version = crate::updater::VERSION),
        text: lines.join("\n"),
        choices: vec![crate::menu::Choice {
            answer: 0,
            label: tr!("whatsnew-ok"),
            key: crate::menu::QuestionKey::Enter,
            button: Some(crate::input::PadButton::South),
        }],
    })
}

/// The update is ready: restart now or later?
pub fn restart_question(version: &str) -> crate::menu::Question {
    crate::menu::Question {
        id: "update",
        title: tr!("update-ready-title"),
        text: tr!("update-ready", version = version),
        choices: vec![
            crate::menu::Choice {
                answer: 0,
                label: tr!("update-restart"),
                key: crate::menu::QuestionKey::Enter,
                button: Some(crate::input::PadButton::South),
            },
            crate::menu::Choice {
                answer: 1,
                label: tr!("update-later"),
                key: crate::menu::QuestionKey::Esc,
                button: Some(crate::input::PadButton::East),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_become_lines() {
        let t = "## What's new\n\n- Faster **map** loading\n* Fixed `x`\n<!-- hidden -->\nPlain line\n_The package was not tried._";
        assert_eq!(plain(t), vec!["What's new", "• Faster map loading", "• Fixed x", "Plain line"]);
    }

    #[test]
    fn all_versions_and_which_are_new() {
        let old = |v: &str| Release { version: v.into(), date: "2026-12-24".into(), text: format!("- {v}"), ..Release::default() };
        let built_in = || vec![old("0.5.9"), old("0.5.10"), old("0.4.300"), old("0.3.3")];
        let cached = BTreeMap::from([("0.5.10".to_string(), "other".to_string()), ("0.5.12".into(), "- next".into())]);
        let told = |v: &[Release]| v.iter().map(|r| (r.version.clone(), r.new)).collect::<Vec<_>>();
        let is = |all: &[(&str, bool)]| all.iter().map(|(v, n)| (v.to_string(), *n)).collect::<Vec<_>>();
        // two versions since the last time; one that is not here yet is not told
        let v = together(built_in(), cached.clone(), "0.5.10", Some("0.4.300"), None);
        assert_eq!(told(&v), is(&[("0.5.10", true), ("0.5.9", true), ("0.4.300", false), ("0.3.3", false)]));
        assert_eq!(v[0].text, "- 0.5.10");
        // … until it is ready
        let v = together(built_in(), cached.clone(), "0.5.10", Some("0.5.10"), Some("0.5.12"));
        assert_eq!(told(&v)[..2], is(&[("0.5.12", false), ("0.5.10", false)]));
        // test versions: each one says what it brought, until the finished one says all of it
        let tests = BTreeMap::from(["0.5.10-1", "0.5.10-2", "0.5.9-4", "0.5.12"].map(|v| (v.to_string(), format!("- {v}"))));
        let v = together(built_in(), tests.clone(), "0.5.10-2", Some("0.5.10"), None);
        assert_eq!(told(&v)[..4], is(&[("0.5.10-2", true), ("0.5.10-1", true), ("0.5.10", false), ("0.5.9", false)]));
        let v = together(built_in(), tests, "0.5.12", Some("0.5.10-1"), None);
        assert_eq!(told(&v)[..3], is(&[("0.5.12", true), ("0.5.10", false), ("0.5.9", false)]));
        // the first start: all can be read, nothing is new
        assert!(together(built_in(), cached, "0.5.10", None, None).iter().all(|r| !r.new));
        // a build without notes
        assert_eq!(told(&together(Vec::new(), BTreeMap::new(), "0.5.10", Some("0.5.9"), None)), is(&[("0.5.10", true)]));
        assert!(together(Vec::new(), BTreeMap::new(), "0.5.10", Some("0.5.10"), None).is_empty());
    }

    #[test]
    fn the_history_can_be_read() {
        serde_json::from_str::<Vec<Release>>(HISTORY).expect("history.json");
    }

    /// The collection of everything so far: in all languages, and every letter can be drawn.
    #[test]
    fn the_collection_is_whole() {
        let file = include_str!("../changes.json");
        let all: Vec<Release> = serde_json::from_str(file).unwrap();
        let [one] = &all[..] else { panic!("one entry") };
        let font = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).unwrap();
        let fonts = [font(include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf")), font(include_bytes!("../../../assets/fonts/NotoSansSC-Subset.otf"))];
        let lacks: String = file.chars().filter(|c| !c.is_whitespace() && fonts.iter().all(|f| f.lookup_glyph_index(*c) == 0)).collect();
        assert_eq!(lacks, "", "the fonts lack these");
        for line in &one.lines {
            assert!(line.part.as_deref().and_then(Part::of).is_some() && line.kind.as_deref().and_then(Kind::of).is_some(), "{line:?}");
            for (language, _) in crate::tr::CATALOGS {
                let said = if language == "en" { Some(&line.text) } else { line.words.get(language) };
                assert!(said.is_some_and(|s| !s.trim().is_empty() && !s.contains(['\n', '*'])), "{language}: {}", line.text);
            }
        }
        for part in ["wusel", "s1", "s2", "s3", "s4", "3d"] {
            for kind in ["new", "fixed", "other"] {
                assert!(one.lines.iter().any(|l| l.part.as_deref() == Some(part) && l.kind.as_deref() == Some(kind)), "{part}: nothing {kind}");
            }
        }
    }

    #[test]
    fn the_collection_goes_by_the_number_that_counts() {
        assert_eq!(counted("0.6", "0.5.5540"), "0.5");
        assert_eq!(counted("0.6", "0.5.5540-3"), "0.5");
        assert_eq!(counted("0.6", "0.6.5600"), "0.6");
        assert_eq!(counted("0.6.5600", "0.6.5600"), "0.6.5600");
    }

    #[test]
    fn a_line_knows_what_it_is_about() {
        let json = r#"[{"version": "0.6.1", "lines": [
            {"text": "Settlers IV: towers no longer burn", "words": {"de": "Die Siedler IV: Türme brennen nicht mehr"}},
            {"text": "Ships swim", "kind": "other"},
            {"text": "Roads", "part": "s1", "kind": "new", "words": {"de": "Straßen"}}]}]"#;
        let mut all: Vec<Release> = serde_json::from_str(json).unwrap();
        all[0].speak("de");
        let is = |part, kind, text: &str| Change { part, kind, text: text.into() };
        use wusel_match::GameId::{S1, S4};
        let told: Vec<Change> = all[0].lines.iter().map(Line::change).collect();
        assert_eq!(told, [is(Part::Game(S4), Kind::Fixed, "Türme brennen nicht mehr"), is(Part::All, Kind::Other, "Ships swim"), is(Part::Game(S1), Kind::New, "Straßen")]);
    }

    #[test]
    fn in_the_language_of_the_reader() {
        let json = r#"[{"version": "0.5.9", "date": "2026-12-24", "text": "- New", "words": {"de": "- Neu"}}, {"version": "0.5.8", "text": "- Old"}]"#;
        let said = |language: &str| {
            let mut all: Vec<Release> = serde_json::from_str(json).unwrap();
            all.iter_mut().for_each(|r| r.speak(language));
            all.into_iter().map(|r| r.text).collect::<Vec<_>>()
        };
        assert_eq!(said("de"), ["- Neu", "- Old"]);
        assert_eq!(said("fr"), ["- New", "- Old"]);
    }

    /// The files with the translations: `history.sh` puts them into the history.
    #[test]
    fn translations_can_be_used() {
        use serde_json::Value;
        const FILES: [(&str, &str); 6] = [
            ("de", include_str!("../../../.github/release-notes/words/de.json")),
            ("es", include_str!("../../../.github/release-notes/words/es.json")),
            ("fr", include_str!("../../../.github/release-notes/words/fr.json")),
            ("ru", include_str!("../../../.github/release-notes/words/ru.json")),
            ("zh-Hans", include_str!("../../../.github/release-notes/words/zh-Hans.json")),
            ("pl", include_str!("../../../.github/release-notes/words/pl.json")),
        ];
        for (language, _) in crate::tr::CATALOGS {
            assert!(language == "en" || FILES.iter().any(|f| f.0 == language), "no file for {language}");
        }
        let font = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).unwrap();
        let latin = font(include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf"));
        let chinese = font(include_bytes!("../../../assets/fonts/NotoSansSC-Subset.otf"));
        for (language, file) in FILES {
            let drawn = |c: char| c.is_whitespace() || latin.lookup_glyph_index(c) != 0 || chinese.lookup_glyph_index(c) != 0;
            assert_eq!(file.chars().filter(|c| !drawn(*c)).collect::<String>(), "", "{language}: the fonts lack these");
            let all: BTreeMap<String, Value> = serde_json::from_str(file).unwrap_or_else(|e| panic!("{language}: {e}"));
            for (line, said) in all {
                // a line, or a whole version by its number: a few lines about it
                let a_version = line.split('.').all(|n| n.parse::<u32>().is_ok());
                let lines: Vec<&str> = match &said {
                    Value::String(s) if !a_version => vec![s],
                    Value::Array(all) if a_version => all.iter().filter_map(Value::as_str).collect(),
                    _ => panic!("{language}: {line}: {said}"),
                };
                assert!(!lines.is_empty() && lines.iter().all(|l| !l.trim().is_empty() && !l.contains('\n') && !l.starts_with(['-', '*', '#', ' '])), "{language}: {line}");
            }
        }
    }
}
