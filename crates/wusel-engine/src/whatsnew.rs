//! "What's new": after an update, the main menu shows the release notes of
//! every version since the one the player last saw (unless switched off), and
//! those of all versions whenever somebody wants to read them.
//! The notes of all releases up to this one are built in (`build.rs`); those of
//! newer ones come from the updater's check.

use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;

const HISTORY: &str = include_str!(concat!(env!("OUT_DIR"), "/history.json"));

/// What a release brought.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Release {
    pub version: String,
    /// `2026-12-24`; empty: not known.
    #[serde(default)]
    pub date: String,
    pub text: String,
    /// It came after the version the player last saw.
    #[serde(skip)]
    pub new: bool,
}

fn cache_file() -> PathBuf {
    crate::paths::user_dir().join("release-notes.json")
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
    let built_in = serde_json::from_str(HISTORY).unwrap_or_default();
    together(built_in, load(), crate::updater::VERSION, seen, next)
}

fn together(built_in: Vec<Release>, cached: BTreeMap<String, String>, current: &str, seen: Option<&str>, next: Option<&str>) -> Vec<Release> {
    use crate::updater::newer;
    let mut all = built_in;
    for (version, text) in cached {
        if !all.iter().any(|r| r.version == version) {
            all.push(Release { version, text, ..Release::default() });
        }
    }
    all.retain(|r| !newer(&r.version, next.unwrap_or(current)));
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
        let old = |v: &str| Release { version: v.into(), date: "2026-12-24".into(), text: format!("- {v}"), new: false };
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
}
