// SPDX-License-Identifier: GPL-3.0-or-later

//! Names of files and folders that are safe on every system.

/// Names Windows keeps for devices, with any ending.
fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    let numbered = |s: &str| s.len() == 4 && (s.starts_with("com") || s.starts_with("lpt")) && s.as_bytes()[3].is_ascii_digit();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || numbered(&stem)
}

/// Lower-case letters, digits, `-`, `_` and dots between them; at most 60
/// characters. Empty if nothing is left.
pub fn safe(name: &str) -> String {
    let mut out = String::new();
    for c in wusel_catalog::fold(name).chars() {
        let c = if c.is_ascii_alphanumeric() || c == '_' || c == '.' { c.to_ascii_lowercase() } else { '-' };
        // no "..", no "--"
        if matches!(c, '-' | '.') && (out.is_empty() || out.ends_with(['-', '.'])) {
            continue;
        }
        out.push(c);
    }
    out.truncate(60);
    let out = out.trim_end_matches(['-', '.']).to_string();
    if is_reserved(&out) { format!("{out}_") } else { out }
}

/// A file name with its ending: the ending is kept whole when the name is
/// too long.
pub fn safe_file(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ending)) => {
            let (stem, ending) = (safe(&stem.replace('.', "-")), safe(ending));
            let stem = if stem.is_empty() { "file".to_string() } else { stem };
            if ending.is_empty() { stem } else { format!("{stem}.{ending}") }
        }
        None => safe(name),
    }
}

/// A name as people read it, with its capitals and spaces, as far as every system can keep it: for maps
/// that are called what their file is called. Empty if nothing is left of it.
pub fn readable(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let kept = c == ' ' || c.is_ascii_graphic() && !r#"<>:"/\|?*"#.contains(c);
        let plain = if kept { c.to_string() } else { wusel_catalog::fold(&c.to_string()) };
        let mut plain: String = plain.chars().filter(|p| kept || p.is_ascii_alphanumeric()).collect();
        if !kept && c.is_uppercase() && let Some(first) = plain.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        out += if plain.is_empty() && !out.ends_with('-') { "-" } else { plain.as_str() };
    }
    out.truncate(80);
    let out = out.trim_matches([' ', '.', '-']).to_string();
    match out.chars().any(|c| c.is_ascii_alphanumeric()) {
        true if is_reserved(&out) => format!("{out}_"),
        true => out,
        false => String::new(),
    }
}

/// A part of an id: like [`safe`], without dots, and not changed by it.
pub fn is_id_part(part: &str) -> bool {
    !part.is_empty() && !part.contains('.') && safe(part) == part
}

/// May this name be kept as it is? For data whose files refer to each other.
pub fn is_portable(name: &str) -> bool {
    name.is_ascii() && is_file_name(name)
}

/// Like [`is_portable`], with the letters and signs of all languages: a game
/// has maps called "Das Römerdorf".
pub fn is_file_name(name: &str) -> bool {
    let sign = |c: char| matches!(c, '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{ff}' | '\u{300}'..='\u{36f}' | '\u{2010}'..='\u{2026}');
    let fits = |c: char| match c {
        ' ' => true,
        _ if c.is_ascii() => c.is_ascii_graphic() && !r#"<>:"/\|?*"#.contains(c),
        _ => c.is_alphanumeric() || sign(c),
    };
    !name.is_empty()
        && name.len() <= 120
        && name.chars().all(fits)
        && !name.starts_with(' ')
        && !name.ends_with([' ', '.'])
        && !is_reserved(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(safe("Der Kampf um Ägypten (V 1.2)"), "der-kampf-um-agypten-v-1.2");
        assert_eq!(safe("../../etc/passwd"), "etc-passwd");
        assert_eq!(safe("CON"), "con_");
        assert_eq!(safe("lpt1.map"), "lpt1.map_");
        assert_eq!(safe("…"), "");
        assert!(safe(&"x".repeat(500)).len() == 60);
        assert_eq!(safe_file("MISS200.WLD"), "miss200.wld");
        assert_eq!(safe_file("Größe 1.2.map"), "grosse-1-2.map");
        assert_eq!(safe_file(".map"), "file.map");
        assert_eq!(safe_file(&format!("{}.map", "y".repeat(300))).len(), 64);
    }

    #[test]
    fn names_for_people() {
        for (name, right) in [
            ("B02-Rushbogi-4er", "B02-Rushbogi-4er"),
            ("K01-AL02 - Der Überfall", "K01-AL02 - Der Uberfall"),
            ("Größe 1.2", "Grosse 1.2"),
            ("raw (1)", "raw (1)"),
            ("What: a/b?", "What- a-b"),
            ("../..", ""),
            ("Карта", ""),
            ("Nul", "Nul_"),
            (" .x. ", "x"),
        ] {
            assert_eq!(readable(name), right, "{name}");
            assert!(right.is_empty() || is_portable(&format!("{right}.map")), "{name}");
        }
        assert_eq!(readable(&"x".repeat(500)).len(), 80);
    }

    #[test]
    fn parts_and_portable_names() {
        assert!(is_id_part("atlantis-lebt-01"));
        for bad in ["", "A", "a.b", "a/b", "..", "nul", "a--b", "-a", "ä"] {
            assert!(!is_id_part(bad), "{bad}");
        }
        assert!(is_portable("Along the River.wmf") && is_portable("de@latin.po") && is_portable(".hidden"));
        for bad in ["", ".", "..", "a/b", "a\\b", "c:", "nul.txt", "a.", "a ", "ä", "a\n"] {
            assert!(!is_portable(bad), "{bad}");
        }
        for good in ["Das Römerdorf.map", "Ma\u{308}andertal.map", "Крепость.map", "村庄.map", "L’île – 2.map", "a.txt"] {
            assert!(is_file_name(good), "{good}");
        }
        // with signs that turn the direction of writing, or that nobody sees
        for bad in ["", "..", "ä/b", "ä\\b", "ä:", "nul.txt", "ä.", "ä ", "ä\n", "ä\u{202e}pam.exe", "a\u{200b}", "\u{feff}a", "a\u{ad}b"] {
            assert!(!is_file_name(bad), "{bad:?}");
        }
    }
}
