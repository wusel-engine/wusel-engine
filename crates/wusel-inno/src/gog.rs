// SPDX-License-Identifier: GPL-3.0-or-later

//! What the setups of GOG do in their own way: files are cut into parts, each packed and called
//! after its checksum. The real name and the number of parts stand in the call of a function
//! that the setup would make before (`before_install`) and after each part (`after_install`).

use crate::{File, Result, broken, data, head};

/// What a call of `name` has between its brackets: `name('a', 'b', 3)`.
pub(crate) fn call(code: &str, names: &[&str]) -> Option<Vec<String>> {
    let (name, rest) = code.trim().split_once('(')?;
    if !names.contains(&name.trim()) {
        return None;
    }
    let mut all = Vec::new();
    let mut rest = rest.trim_start();
    loop {
        let mut word = String::new();
        if let Some(mut text) = rest.strip_prefix('\'') {
            loop {
                let (part, after) = text.split_once('\'')?;
                word.push_str(part);
                match after.strip_prefix('\'') {
                    // (twice: one that belongs to the text)
                    Some(more) => (text, _) = (more, word.push('\'')),
                    None => {
                        rest = after;
                        break;
                    }
                }
            }
        } else {
            let end = rest.find([',', ')'])?;
            word.push_str(rest[..end].trim());
            rest = &rest[end..];
        }
        all.push(word);
        rest = rest.trim_start();
        if let Some(more) = rest.strip_prefix(',') {
            rest = more.trim_start();
        } else {
            return rest.starts_with(')').then_some(all);
        }
    }
}

/// `#en-US#de-DE#`.
fn languages(of: &str) -> Vec<String> {
    of.split('#').map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn part(all: &[head::Data], n: u32) -> Result<Option<data::Part>> {
    // (none: a file that the setup makes itself)
    if n == u32::MAX {
        return Ok(None);
    }
    match all.get(n as usize) {
        Some(d) => Ok(Some(d.part.clone())),
        None => broken("a file without a place"),
    }
}

/// The files with their real names, put together.
pub(crate) fn join(entries: Vec<head::Entry>, all: &[head::Data]) -> Result<Vec<File>> {
    let mut files: Vec<File> = Vec::new();
    // how many parts are still to come, and whether anybody wants them
    let (mut left, mut wanted) = (0usize, false);
    for e in entries {
        let Some(mut p) = part(all, e.location)? else { continue };
        let first = call(&e.before, &["before_install", "before_install_dependency"]);
        let one = call(&e.after, &["after_install", "after_install_dependency"]);
        let mut bytes = p.bytes;
        if let Some(size) = one.as_ref().and_then(|a| a.get(2)) {
            bytes = size.parse().or_else(|_| broken("the size of a part"))?;
            p.deflated = Some(bytes);
        }
        if left > 0 && first.is_none() {
            if one.is_none() {
                return broken("a part is missing");
            }
            left -= 1;
            if let Some(f) = files.last_mut().filter(|_| wanted) {
                f.bytes = f.bytes.saturating_add(bytes);
                f.parts.push(p);
            }
            continue;
        }
        if left > 0 {
            return broken("a part is missing");
        }
        let mut name = e.name;
        if let Some(info) = &first {
            if let Some(real) = info.get(1).filter(|n| !n.is_empty()) {
                // (it stands there with or without the folder)
                name = real.clone();
            }
            left = info.get(2).and_then(|n| n.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1);
        }
        let name = name.replace('\\', "/");
        let inside = match name.strip_prefix("{app}/") {
            Some(below) => Some(below.to_string()),
            None => (first.is_some() && !name.starts_with('{')).then(|| name.clone()),
        };
        wanted = inside.is_some() && !e.not_copied;
        let Some(name) = inside.filter(|_| wanted) else { continue };
        let only = match call(&e.check, &["check_if_install", "check_if_install_dependency"]) {
            Some(c) => languages(c.first().map_or("", String::as_str)),
            None => e.languages.split_whitespace().filter(|w| !["or", "and", "not"].contains(w)).map(String::from).collect(),
        };
        files.push(File { name, bytes, languages: only, parts: vec![p] });
    }
    if left > 0 {
        return broken("a part is missing");
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls() {
        let all = |code: &str| call(code, &["before_install"]);
        let words = |w: &[&str]| Some(w.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(all("before_install('0a', '{app}\\it''s.dat', 3)"), words(&["0a", "{app}\\it's.dat", "3"]));
        assert_eq!(all(" before_install ( 'a,b)' );"), words(&["a,b)"]));
        for odd in ["", "after_install('a')", "before_install", "before_install(", "before_install('a", "before_install('a',", "before_install('a' 'b')"] {
            assert_eq!(all(odd), None, "{odd}");
        }
        assert_eq!(languages("#en-US#de-DE#"), ["en-US", "de-DE"]);
    }
}
