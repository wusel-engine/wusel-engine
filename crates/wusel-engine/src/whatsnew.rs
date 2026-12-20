//! "What's new": after an update, the main menu shows the release notes of
//! every version since the one the player last saw (unless switched off).
//! The notes come from the releases (cached by the updater's check, so
//! they are there offline too); this version's own notes are built in.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// This version's notes, given to the build (`WUSEL_NOTES`).
const OWN_NOTES: Option<&str> = option_env!("WUSEL_NOTES");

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

/// The notes to show now: versions after `seen` up to this one, newest
/// first, as (version, text). Empty on the very first start.
pub fn pending(seen: Option<&str>) -> Vec<(String, String)> {
    let Some(seen) = seen else { return Vec::new() };
    let current = crate::updater::VERSION;
    if !crate::updater::newer(current, seen) {
        return Vec::new();
    }
    let mut notes = load();
    if let Some(n) = OWN_NOTES.filter(|n| !n.trim().is_empty()) {
        notes.insert(current.to_string(), n.to_string());
    }
    let mut v: Vec<(String, String)> = notes
        .into_iter()
        .filter(|(ver, _)| crate::updater::newer(ver, seen) && !crate::updater::newer(ver, current))
        .collect();
    v.sort_by(|a, b| if crate::updater::newer(&a.0, &b.0) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater });
    if v.is_empty() {
        v.push((current.to_string(), tr!("whatsnew-no-notes")));
    }
    v
}

/// Release notes as plain lines: list marks become bullets, headings and
/// links lose their markup.
pub fn plain(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("<!--"))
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
    let list = pending(seen.as_deref());
    if list.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for (v, text) in &list {
        if list.len() > 1 {
            lines.push(tr!("whatsnew-version", version = v.as_str()));
        }
        lines.extend(plain(text));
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
        let t = "## What's new\n\n- Faster **map** loading\n* Fixed `x`\n<!-- hidden -->\nPlain line";
        assert_eq!(plain(t), vec!["What's new", "• Faster map loading", "• Fixed x", "Plain line"]);
    }
}
