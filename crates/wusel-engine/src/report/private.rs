// SPDX-License-Identifier: GPL-3.0-or-later

//! What a report does not say: who somebody is, where their files are, where their machine can be
//! reached. (As a crash report, see [`crate::crash::clean`].)

use std::net::Ipv6Addr;

/// Text that the program wrote.
pub fn clean(text: &str) -> String {
    let known = crate::crash::without_own(text);
    let short: Vec<String> = known.split('\n').map(|line| without_ip6(&last_names_only(&marked(line)))).collect();
    crate::crash::clean(&short.join("\n"))
}

/// Where paths begin that are not in the home folder.
const ROOTS: [&str; 20] = [
    "/home/", "/root/", "/mnt/", "/media/", "/run/", "/srv/", "/opt/", "/tmp/", "/var/", "/usr/", "/etc/", "/snap/", "/data/", "/storage/", "/sdcard/",
    "/Users/", "/Volumes/", "/Applications/", "/Library/", "/private/",
];

/// `D:/a/b` and `/mnt/a/b` begin with `<dir>` as those in the home folder do.
fn marked(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut skip = 0;
    for (i, c) in line.char_indices() {
        if i < skip {
            continue;
        }
        let rest = &line[i..];
        let drive = c.is_ascii_alphabetic() && rest[1..].starts_with(":/");
        let begins = (drive || ROOTS.iter().any(|r| rest.starts_with(r))) && !line[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || "/._-<>~…".contains(c));
        // (a place in the source: its last part says too little, and it is cut elsewhere)
        let word = if begins { rest.split(char::is_whitespace).next().unwrap_or("") } else { "" };
        let code = ["crates/wusel-", "/registry/src/", "/git/checkouts/", "/library/"].iter().any(|s| word.contains(s));
        if begins && !code {
            out.push_str("<dir>/");
            // (the root's "/" or "D:/" is said)
            skip = i + if drive { 3 } else { 1 };
        } else {
            out.push(c);
        }
    }
    out
}

/// The folders below somebody's own one tell about them as well: `<dir>/…/last` is what stays of a
/// path. It may hold spaces, so it goes on to what cannot be in the name of a file, or to the end of
/// the line (rather a word too much than a folder left).
fn last_names_only(line: &str) -> String {
    const OWN: &str = "<dir>/";
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(from) = rest.find(OWN).map(|n| n + OWN.len()) {
        let (before, path) = rest.split_at(from);
        let end = [": ", "\"", "<", ">", "|", "*", "?", "' ", "', ", "')", "'.", ", <", "; ", " -> "].iter().filter_map(|e| path.find(e)).min();
        let (path, after) = path.split_at(end.unwrap_or(path.len()));
        out.push_str(before);
        match path.rfind('/') {
            // (a folder with a "/" at its end)
            Some(n) if n + 1 == path.len() && !path[..n].contains('/') => out.push_str(path),
            Some(n) if n + 1 == path.len() => out.extend(["…", &path[path[..n].rfind('/').unwrap_or(0)..]]),
            Some(n) => out.extend(["…", &path[n..]]),
            None => out.push_str(path),
        }
        rest = after;
    }
    out + rest
}

/// Text that somebody wrote: they may name whom they like, but nobody means the folder of theirs that
/// comes along with an error message.
pub fn own_words(text: &str) -> String {
    let mut out = text.to_owned();
    for k in ["HOME", "USERPROFILE"] {
        let Ok(home) = std::env::var(k) else { continue };
        for h in [home.replace('\\', "/"), home] {
            if h.len() > 3 {
                out = out.replace(&h, "~");
            }
        }
    }
    for k in ["USER", "USERNAME", "LOGNAME"] {
        if let Some(user) = std::env::var(k).ok().filter(|u| u.len() >= 2) {
            out = replace_word(&out, &user, "<user>");
        }
    }
    out
}

/// `word` where it is not part of a longer one.
pub fn replace_word(text: &str, word: &str, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(word).filter(|_| !word.is_empty()) {
        let inside = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let end = i + word.len();
        let part = inside(rest[..i].chars().next_back()) || inside(rest[end..].chars().next());
        out.push_str(&rest[..i]);
        out.push_str(if part { word } else { with });
        rest = &rest[end..];
    }
    out + rest
}

fn without_ip6(line: &str) -> String {
    if line.matches(':').count() < 2 {
        return line.to_owned();
    }
    let is_part = |c: char| c.is_ascii_hexdigit() || c == ':' || c == '.';
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(from) = rest.find(is_part) {
        let mut end = rest[from..].find(|c| !is_part(c)).map_or(rest.len(), |n| from + n);
        // ("::" is in every path of Rust, "wrong::accounts" holds "::acc", and "1.000" is no address)
        let word = rest[from..end].trim_end_matches(':');
        let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let alone = !letter(rest[..from].chars().next_back()) && !letter(rest[end..].chars().next());
        let is_address = alone && word.len() > 4 && word.matches(':').count() >= 2 && word.parse::<Ipv6Addr>().is_ok();
        out.push_str(&rest[..from]);
        if is_address {
            // (the name of the network's card may stand behind it)
            if rest[end..].starts_with('%') {
                end = rest[end + 1..].find(|c: char| !c.is_alphanumeric()).map_or(rest.len(), |n| end + 1 + n);
            }
            out.push_str("<ip>");
        } else {
            out.push_str(&rest[from..end]);
        }
        rest = &rest[end..];
    }
    out + rest
}

/// The bytes of a match with these names taken out, each with as many other letters: as a text of
/// the match, and as one in a recipe. Everything else stays where it is.
pub(crate) fn without_names(data: &mut [u8], names: &[String]) -> bool {
    let mut found = false;
    for name in names.iter().filter(|n| n.len() >= 2) {
        let bytes = name.as_bytes();
        let text = [&(bytes.len() as u64).to_le_bytes()[..], bytes].concat();
        found |= blank(data, &text, 8, bytes.len());
        let quoted = [b"\"", bytes, b"\""].concat();
        found |= blank(data, &quoted, 1, bytes.len());
    }
    found
}

/// Every `what` in `data`, of which `most` bytes from `from` on become x.
fn blank(data: &mut [u8], what: &[u8], from: usize, most: usize) -> bool {
    let (first, mut at, mut found) = (what[0], 0, false);
    while let Some(n) = data[at..].iter().position(|b| *b == first) {
        at += n;
        if data[at..].starts_with(what) {
            data[at + from..at + from + most].fill(b'x');
            (at, found) = (at + what.len(), true);
        } else {
            at += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_the_new_kind_go() {
        assert_eq!(without_ip6("from [2001:db8::ff00:42:8329]:47625, wgpu::hal at 12:34:56"), "from [<ip>]:47625, wgpu::hal at 12:34:56");
        assert_eq!(without_ip6("wusel_net::udp: joining fe80::1%eth0"), "wusel_net::udp: joining <ip>");
        for code in ["[INFO wusel_warpzone::accounts] ready", "a::b::c::dead_ends", "wgpu_core::device::face"] {
            assert_eq!(without_ip6(code), code);
        }
    }

    #[test]
    fn only_the_last_name_of_a_path_stays() {
        for (line, wanted) in [
            ("data: <dir>/Games of Ann/The Settlers/s2-he", "data: <dir>/…/s2-he"),
            ("could not read <dir>/Ann/a b/x.map: not found", "could not read <dir>/…/x.map: not found"),
            ("<dir>/saves/1.sav, <dir>/Ann/more/2.sav", "<dir>/…/1.sav, <dir>/…/2.sav"),
            ("open \"<dir>/Ann/x\" and \"<dir>/y\"", "open \"<dir>/…/x\" and \"<dir>/y\""),
            ("in <dir>/Ann/maps/", "in <dir>/…/maps/"),
            ("in <dir>/maps/", "in <dir>/maps/"),
            ("in <dir>", "in <dir>"),
        ] {
            assert_eq!(last_names_only(line), wanted);
        }
    }

    #[test]
    fn paths_with_spaces_are_cut_as_well() {
        for (line, wanted) in [
            ("could not open D:\\Games of Ann\\a b\\x y.map: not found", "could not open <dir>/…/x y.map: not found"),
            ("data: /mnt/Ann's disk/The Settlers/s2", "data: <dir>/…/s2"),
            ("[C:/Ann/x.sav] at 1:2", "[<dir>/…/x.sav] at 1:2"),
            ("see https://warpzone.gg/data/x, a/data/b and 12:/", "see https://warpzone.gg/data/x, a/data/b and 12:/"),
            ("at /home/ann/w/crates/wusel-game/src/x.rs:10:5", "at crates/wusel-game/src/x.rs:10:5"),
        ] {
            assert_eq!(clean(line), wanted);
        }
    }

    #[test]
    fn whole_words_only() {
        assert_eq!(replace_word("ann: /x/ann/y annals ann_x ann", "ann", "<user>"), "<user>: /x/<user>/y annals ann_x <user>");
    }

    #[test]
    fn somebodys_own_words_stay() {
        assert_eq!(own_words("Player 2 took my castle at 10.0.0.1"), "Player 2 took my castle at 10.0.0.1");
        if let Some(home) = std::env::var("HOME").ok().filter(|h| h.len() > 3) {
            assert_eq!(own_words(&format!("no {home}/maps/a.map")), "no ~/maps/a.map");
        }
    }

    #[test]
    fn names_leave_a_match_and_nothing_moves() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug, Clone)]
        struct State(u32, String, Vec<u8>, String);
        let of = |name: &str, author: &str| State(7, name.into(), vec![1, 2, 3], format!("{{\"author\":\"{author}\",\"plan\":[\"Anna's farm\"]}}"));
        let mut data = bincode::serialize(&of("Anna", "Anna")).unwrap();
        assert!(without_names(&mut data, &["Anna".into(), "Zoë".into()]));
        assert_eq!(bincode::deserialize::<State>(&data).unwrap(), of("xxxx", "xxxx"));
        assert!(!without_names(&mut data, &["Anna".into()]));
    }
}
