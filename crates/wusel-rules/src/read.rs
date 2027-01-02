// SPDX-License-Identifier: GPL-3.0-or-later

//! How the numbers are made: from the sources of the rules themselves.
//!
//! Two programs may play together when their rules do the same with the same
//! orders. Nobody can be trusted to remember a number by hand for that, so it
//! is a checksum of everything the rules are compiled from:
//!
//! - all of `src/` of the game's rules and of every crate of ours they need
//!   ([`PARTS`]; what they need is read from their `Cargo.toml`), and of what a
//!   match of any game shares (`wusel-match`);
//! - the tables those sources include;
//! - names, versions and checksums of the foreign crates they need
//!   (`Cargo.lock`).
//!
//! Left out is only what cannot change how a match goes: comments, spaces, line
//! endings, `#[cfg(test)]`, programs in `src/bin`, and the files in [`ASIDE`],
//! each with its reason. **A new file counts by itself**, so whoever forgets
//! this list makes the number change too often, never too seldom.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The games by their tag, with the crate of their rules. The first two games share theirs.
pub const PARTS: [(&str, &str); 4] = [("s2", "wusel-s2"), ("s3", "wusel-s3"), ("s4", "wusel-game"), ("wl", "wusel-wl")];

/// What holds two games together that are played on one map: counts only for such a match, beside
/// the numbers of its games.
pub const MIXED: &str = "mixed";

/// The language of the scripts of maps and modes, and all they can say: counts only for a match
/// that has some, so a new function parts nobody else.
pub const SCRIPT: &str = "script";

/// What every match goes through, whatever is played. The crates it needs are not followed: the
/// rules are in [`PARTS`], and the rest (options, maps) is for the host, before the match begins.
const SHARED: &str = "wusel-match";
const SHARED_MIXED: &str = "src/mixed/";
/// The language itself is a crate; Widelands' scenarios need it, too.
const SCRIPT_LUA: &str = "wusel-lua";
const SHARED_SCRIPT: [&str; 2] = ["src/script/", "src/words.rs"];

/// A file that does not count, with all of a folder of the same name.
pub struct Aside {
    pub of: &'static str,
    pub module: &'static str,
    /// What others may take from it all the same. If a file that counts names anything else of it,
    /// it counts too.
    pub but: &'static [&'static str],
    pub why: &'static str,
}

const HOST: &str = "The host arranges the match; everybody else gets its finished state.";
const SEEN: &str = "Pictures and sound.";

const fn aside(of: &'static str, module: &'static str, but: &'static [&'static str], why: &'static str) -> Aside {
    Aside { of, module, but, why }
}

pub const ASIDE: &[Aside] = &[
    aside(SHARED, "setup", &["COLORS", "S2_NATIONS", "S3_PEOPLES", "WL_TRIBES", "Tribe"], HOST),
    // (`race`: the host reads the goal of the match from the options once, before it begins; from then on it is in the state)
    aside(SHARED, "options", &["race"], HOST),
    aside(SHARED, "repeat", &[], HOST),
    aside(SHARED, "same_tribes", &[], HOST),
    aside(SHARED, "one_dark", &[], HOST),
    aside(SHARED, "touched", &[], "Which games have to be installed, asked before a match begins."),
    aside(SHARED, "modes", &[], HOST),
    aside(SHARED, "starts", &[], HOST),
    aside(SHARED, "load", &[], HOST),
    aside(SHARED, "crew", &["Crew"], "Computer players think on the host's machine, and their orders travel."),
    aside(SHARED, "live", &[], "On which thread a tick is worked out, never what comes out."),
    aside(SHARED, "folders", &[], "Where the games are installed."),
    aside(SHARED, "copies", &[], "Which copies of a game are there, for the page that lists them."),
    aside(SHARED, "lends", &[], "Where music, films, texts and maps are read; a map goes to everybody as it is."),
    aside(SHARED, "tongues", &[], "In which language films and voices are."),
    aside(SHARED, "adopted", &[], "Which tribes the host may offer."),
    aside(SHARED, "again", &[], HOST),
    aside(SHARED, "guise", &[], "Whose pictures somebody has."),
    aside(SHARED, "agreed", &[], "What the clock and the menu ask; the rules are in the crates of the games."),
    aside(SHARED, "spot", &[], "What the debug view tells about a place."),
    aside(SHARED, "plans", &[], "What the debug view tells about a player."),
    aside(SHARED, "stats", &[], "Lists the numbers that can be changed, for the menu."),
    aside(SHARED, "duel", &[], "Two armies that fight beside every match, to see who would win."),
    aside(SHARED, "until", &[], "What somebody waits for who lets a match run by itself."),
    aside(SHARED, "chronicle", &["Chronicle"], "The curves at the end; no rule asks for them, and no hash."),
    aside("wusel-threads", "pool", &["each", "map"], "How many threads work, never what comes out."),
    aside("wusel-formats", "bink", &[], SEEN),
    aside("wusel-formats", "gfx", &[], SEEN),
    aside("wusel-formats", "guidat", &[], SEEN),
    aside("wusel-formats", "landtex", &[], SEEN),
    aside("wusel-formats", "sound", &[], SEEN),
    aside("wusel-formats", "sound_ids", &[], SEEN),
    aside("wusel-formats-s1", "animation", &[], SEEN),
    aside("wusel-formats-s1", "picture", &[], SEEN),
    aside("wusel-formats-s1", "settler", &[], SEEN),
    aside("wusel-formats-s1", "sound", &[], SEEN),
    aside("wusel-formats-s2", "bob", &[], SEEN),
    aside("wusel-formats-s2", "extra", &[], SEEN),
    aside("wusel-formats-s2", "font", &[], SEEN),
    aside("wusel-formats-s2", "lbm", &[], SEEN),
    aside("wusel-formats-s2", "midi", &[], SEEN),
    aside("wusel-formats-s2", "picture", &[], SEEN),
    aside("wusel-formats-s2", "shade", &[], SEEN),
    aside("wusel-formats-s2", "sound", &[], SEEN),
    aside("wusel-formats-s3", "color", &[], SEEN),
    aside("wusel-formats-s3", "gfx", &[], SEEN),
    aside("wusel-formats-s3", "graphics", &[], SEEN),
    aside("wusel-formats-s3", "picture", &[], SEEN),
    aside("wusel-formats-s3", "sound", &[], SEEN),
    aside("wusel-formats-wl", "sheet", &[], SEEN),
    aside("wusel-players", "fingers", &[], SEEN),
    aside("wusel-players", "glance", &[], SEEN),
    aside("wusel-players", "marks", &[], SEEN),
    aside("wusel-players", "ranges", &[], SEEN),
    aside("wusel-players", "signs", &[], SEEN),
    aside("wusel-players", "sites", &[], SEEN),
];

/// What one number was made from.
pub struct Part {
    pub tag: &'static str,
    /// By path (or name of a foreign crate): the checksum.
    pub files: BTreeMap<String, u64>,
    /// The folders of our crates in it.
    pub folders: BTreeSet<String>,
}

impl Part {
    pub fn number(&self) -> u64 {
        let mut h = Fnv::default();
        for (path, hash) in &self.files {
            h.part(path.as_bytes());
            h.part(&hash.to_le_bytes());
        }
        h.0
    }
}

/// FNV-1a: small, the same everywhere, and nobody has a reason to forge one of these.
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    /// With its end marked, so that `ab` `c` is not `a` `bc`.
    fn part(&mut self, bytes: &[u8]) {
        for b in (bytes.len() as u32).to_le_bytes().iter().chain(bytes) {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn of(parts: impl IntoIterator<Item = impl AsRef<[u8]>>) -> u64 {
        let mut h = Fnv::default();
        parts.into_iter().for_each(|p| h.part(p.as_ref()));
        h.0
    }
}

/// All numbers of the source tree in `root`.
pub fn read(root: &Path) -> Result<Vec<Part>, String> {
    let lock = Lock::read(&text(&root.join("Cargo.lock"))?);
    let shared = Crate::read(root, SHARED)?;
    let mut all = Vec::new();
    for (tag, first) in PARTS {
        let mut crates = vec![Crate::read(root, first)?];
        let mut at = 0;
        while at < crates.len() {
            for name in crates[at].ours.clone() {
                if !crates.iter().any(|c| c.name == name) {
                    crates.push(Crate::read(root, &name)?);
                }
            }
            at += 1;
        }
        let mut part = Part { tag, files: BTreeMap::new(), folders: BTreeSet::new() };
        let mut foreign = BTreeSet::new();
        for c in &crates {
            part.files.insert(format!("crates/{}/Cargo.toml", c.name), c.needs);
            foreign.extend(lock.behind(&c.name, &c.foreign)?);
        }
        let ours = |f: &&Source| !f.path.contains(SHARED_MIXED) && !is_of_scripts(f);
        let sources: Vec<&Source> = crates.iter().flat_map(|c| &c.sources).chain(shared.sources.iter().filter(ours)).collect();
        for s in counting(&sources) {
            part.files.insert(s.path.clone(), s.hash);
            part.files.extend(s.tables.clone());
        }
        for (name, hash) in foreign {
            part.files.insert(name, hash);
        }
        part.folders.extend(crates.iter().chain([&shared]).map(|c| format!("crates/{}", c.name)));
        all.push(part);
    }
    let between = shared.sources.iter().filter(|s| s.path.contains(SHARED_MIXED));
    let files: BTreeMap<String, u64> = between.map(|s| (s.path.clone(), s.hash)).collect();
    if files.is_empty() {
        return Err(format!("nothing in {SHARED}/{SHARED_MIXED}"));
    }
    all.push(Part { tag: MIXED, files, folders: [format!("crates/{SHARED}")].into() });
    let lua = Crate::read(root, SCRIPT_LUA)?;
    let mut files = BTreeMap::new();
    for s in lua.sources.iter().chain(shared.sources.iter().filter(is_of_scripts)) {
        files.insert(s.path.clone(), s.hash);
        files.extend(s.tables.clone());
    }
    if !files.keys().any(|f| f.contains(SHARED_SCRIPT[0])) {
        return Err(format!("nothing in {SHARED}/{}", SHARED_SCRIPT[0]));
    }
    all.push(Part { tag: SCRIPT, files, folders: [SHARED, SCRIPT_LUA].map(|c| format!("crates/{c}")).into() });
    Ok(all)
}

fn is_of_scripts(f: &&Source) -> bool {
    f.path.contains(SHARED) && SHARED_SCRIPT.iter().any(|s| f.path.contains(s))
}

/// Without those that are [`ASIDE`] and that no other one names.
fn counting<'a>(all: &[&'a Source]) -> Vec<&'a Source> {
    let mut counts: Vec<&Source> = Vec::new();
    let mut aside: Vec<(&Aside, Vec<&Source>)> = Vec::new();
    for &s in all {
        match ASIDE.iter().find(|a| s.is_of(a)) {
            None => counts.push(s),
            Some(a) => match aside.iter_mut().find(|(b, _)| std::ptr::eq(*b, a)) {
                Some((_, files)) => files.push(s),
                None => aside.push((a, vec![s])),
            },
        }
    }
    while let Some(n) = aside.iter().position(|(a, _)| counts.iter().any(|s| s.names(a))) {
        counts.extend(aside.swap_remove(n).1);
    }
    counts
}

fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map(|t| t.replace("\r\n", "\n")).map_err(|e| format!("{}: {e}", path.display()))
}

/// A table's checksum. Git may have given a text other line endings.
fn table(path: &Path) -> Result<u64, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(match std::str::from_utf8(&bytes) {
        Ok(t) if !bytes.contains(&0) => Fnv::of([t.replace("\r\n", "\n")]),
        _ => Fnv::of([bytes]),
    })
}

/// One of our crates.
struct Crate {
    name: String,
    sources: Vec<Source>,
    /// Checksum of what its `Cargo.toml` says about others and about features.
    needs: u64,
    ours: Vec<String>,
    foreign: Vec<String>,
}

impl Crate {
    fn read(root: &Path, name: &str) -> Result<Crate, String> {
        let folder = root.join("crates").join(name);
        let (mut needs, mut names) = (Vec::new(), Vec::new());
        let (mut on, mut features) = (false, false);
        for line in text(&folder.join("Cargo.toml"))?.lines().map(|l| l.split(" #").next().unwrap_or("").trim()) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                features = line == "[features]";
                on = features || line.ends_with("dependencies]") && !line.contains("dev-") && !line.contains("build-");
            }
            if on {
                needs.push(line.to_string());
                if let Some((key, _)) = line.split_once('=').filter(|_| !features) {
                    names.push(key.trim().trim_end_matches(".workspace").trim_matches('"').to_string());
                }
            }
        }
        let (ours, foreign) = names.into_iter().partition(|n: &String| n.starts_with("wusel-"));
        let mut c = Crate { name: name.into(), sources: Vec::new(), needs: Fnv::of(needs), ours, foreign };
        let mut tests = BTreeSet::new();
        let mut paths = Vec::new();
        walk(&folder.join("src"), "src", &mut paths)?;
        for path in paths {
            if path.starts_with("src/bin/") {
                continue;
            }
            if !path.ends_with(".rs") {
                // (a table: whoever includes it says so)
                continue;
            }
            let code = Code::read(&text(&folder.join(&path))?);
            let parent = path.rsplit_once('/').map_or("", |(p, _)| p);
            let stem = path.trim_end_matches(".rs");
            let inside = if ["lib", "main", "mod"].iter().any(|n| stem.ends_with(&format!("/{n}"))) { parent } else { stem };
            tests.extend(code.tests.iter().map(|t| format!("{inside}/{t}")));
            let mut tables = BTreeMap::new();
            for t in &code.tables {
                let t = t.as_ref().map_err(|e| format!("{name}/{path}: {e}"))?;
                let at = plain(&format!("{parent}/{t}"));
                tables.insert(format!("crates/{name}/{at}"), table(&folder.join(&at))?);
            }
            c.sources.push(Source { of: name.into(), module: path.clone(), path: format!("crates/{name}/{path}"), hash: code.hash, code, tables });
        }
        let is_test = |s: &Source| tests.iter().any(|t| s.module == format!("{t}.rs") || s.module.starts_with(&format!("{t}/")));
        c.sources.retain(|s| !is_test(s));
        if c.sources.is_empty() { Err(format!("no sources in {}", folder.display())) } else { Ok(c) }
    }
}

/// `src/../data/x` is `data/x`.
fn plain(path: &str) -> String {
    let mut all: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => drop(all.pop()),
            p => all.push(p),
        }
    }
    all.join("/")
}

fn walk(folder: &Path, name: &str, to: &mut Vec<String>) -> Result<(), String> {
    let wrong = |e: std::io::Error| format!("{}: {e}", folder.display());
    let mut all = Vec::new();
    for f in std::fs::read_dir(folder).map_err(wrong)? {
        let f = f.map_err(wrong)?;
        all.push((f.file_name().into_string().map_err(|n| format!("{n:?} is no name"))?, f.path()));
    }
    all.sort();
    for (n, path) in all {
        let name = format!("{name}/{n}");
        if path.is_dir() { walk(&path, &name, to)? } else { to.push(name) }
    }
    Ok(())
}

struct Source {
    of: String,
    /// From the crate's folder: `src/lib.rs`.
    module: String,
    path: String,
    hash: u64,
    code: Code,
    tables: BTreeMap<String, u64>,
}

impl Source {
    fn is_of(&self, a: &Aside) -> bool {
        self.of == a.of && (self.module == format!("src/{}.rs", a.module) || self.module.starts_with(&format!("src/{}/", a.module)))
    }

    /// Needs more of it than the names in `but`.
    fn names(&self, a: &Aside) -> bool {
        let own = |n: &str| if n.is_empty() { self.of == a.of } else { n == a.of };
        self.code.named.iter().any(|(of, module, name)| module == a.module && own(of) && !a.but.contains(&name.as_str()))
    }
}

/// What a source file says, without everything the compiler leaves out as well.
pub struct Code {
    pub hash: u64,
    /// Modules that exist only in tests.
    pub tests: Vec<String>,
    /// Files it includes, or why that cannot be told.
    pub tables: Vec<Result<String, String>>,
    /// Crate (empty: the own one), module, and what is taken from it (`*` if that is the module
    /// itself). Only modules that are [`ASIDE`] somewhere.
    pub named: BTreeSet<(String, String, String)>,
}

impl Code {
    pub fn read(source: &str) -> Code {
        let mut code = Code { hash: 0, tests: Vec::new(), tables: Vec::new(), named: BTreeSet::new() };
        let Some(all) = tokens(source) else {
            // Better a number that changes with a comment than one that misses something.
            code.hash = Fnv::of([source]);
            code.tables.push(Err("this file cannot be read, see `tokens`".into()));
            return code;
        };
        let kept = code.without_tests(&all);
        code.hash = Fnv::of(&kept);
        code.look(&kept);
        code
    }

    fn without_tests<'a>(&mut self, all: &[&'a str]) -> Vec<&'a str> {
        const TEST: [&str; 7] = ["#", "[", "cfg", "(", "test", ")", "]"];
        let mut kept = Vec::with_capacity(all.len());
        let mut at = 0;
        while at < all.len() {
            if !all[at..].starts_with(&TEST) {
                kept.push(all[at]);
                at += 1;
                continue;
            }
            at += TEST.len();
            // further attributes
            while all[at..].starts_with(&["#", "["]) {
                at = after_group(all, at + 1);
            }
            let end = after_item(all, at);
            if let Some(m) = all[at..end].iter().position(|t| *t == "mod").filter(|m| all.get(at + m + 2) == Some(&";")) {
                self.tests.push(all[at + m + 1].into());
            }
            at = end;
        }
        kept
    }

    fn look(&mut self, all: &[&str]) {
        let mut in_use = false;
        for (n, &t) in all.iter().enumerate() {
            let is_aside = ASIDE.iter().any(|a| a.module == t);
            let next = |k: usize| all.get(n + k).copied().unwrap_or("");
            match t {
                "use" => in_use = true,
                ";" => in_use = false,
                "include_str" | "include_bytes" | "include" if next(1) == "!" => {
                    let literal = next(3).strip_prefix('"').and_then(|l| l.strip_suffix('"')).filter(|l| !l.contains('\\'));
                    match literal {
                        Some(l) if next(4) == ")" || next(4) == "," => self.tables.push(Ok(l.into())),
                        // Old layouts of savegames. The format of today is a constant beside them.
                        _ if next(3) == "concat" && next(6) == "\"../layouts/\"" => {}
                        _ => self.tables.push(Err(format!("{t}! needs a plain name, or the rules' number cannot follow it"))),
                    }
                }
                _ if is_aside && next(1).starts_with("::") => {
                    let of = crate_of(all, n, in_use);
                    let more = next(1) != "::";
                    match next(2) {
                        _ if more => self.name(&of, t, "*"),
                        "{" => {
                            let (mut depth, mut fresh) = (0, true);
                            for &t2 in &all[n + 2..] {
                                match t2 {
                                    "{" => depth += 1,
                                    "}" if depth == 1 => break,
                                    "}" => depth -= 1,
                                    "," if depth == 1 => fresh = true,
                                    name if fresh => {
                                        self.name(&of, t, if name == "self" { "*" } else { name });
                                        fresh = false;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        name => self.name(&of, t, name),
                    }
                }
                // `use crate::setup;` and the like: whatever follows from it
                _ if is_aside && in_use => self.name(&crate_of(all, n, true), t, "*"),
                _ => {}
            }
        }
    }

    fn name(&mut self, of: &str, module: &str, what: &str) {
        self.named.insert((of.into(), module.into(), what.into()));
    }
}

/// Which of our crates the path belongs to that the word at `n` is part of; empty: the one it
/// stands in.
fn crate_of(all: &[&str], mut n: usize, in_use: bool) -> String {
    loop {
        if n >= 2 && all[n - 1] == "::" {
            n -= 2;
        } else if n >= 1 && in_use && ["{", ","].contains(&all[n - 1]) {
            // up to where the group opens
            let mut depth = 0;
            while n > 0 {
                n -= 1;
                match all[n] {
                    "}" => depth += 1,
                    "{" if depth == 0 => break,
                    "{" => depth -= 1,
                    _ => {}
                }
            }
            if n < 2 || all[n - 1] != "::" {
                return String::new();
            }
            n -= 2;
        } else {
            let first = all[n];
            return if first.starts_with("wusel_") { first.replace('_', "-") } else { String::new() };
        }
    }
}

const OPEN: [&str; 3] = ["(", "[", "{"];
const CLOSE: [&str; 3] = [")", "]", "}"];

/// Behind the bracket that closes the one at `at`.
fn after_group(all: &[&str], at: usize) -> usize {
    let mut depth = 0;
    for (n, t) in all.iter().enumerate().skip(at) {
        if OPEN.contains(t) {
            depth += 1;
        } else if CLOSE.contains(t) {
            depth -= 1;
            if depth <= 0 {
                return n + 1;
            }
        }
    }
    all.len()
}

/// Behind the item that begins at `at`. Where it is not sure it ends early: then something of a
/// test counts, which does no harm.
fn after_item(all: &[&str], at: usize) -> usize {
    const ITEMS: [&str; 15] =
        ["fn", "mod", "impl", "use", "const", "static", "struct", "enum", "trait", "type", "async", "unsafe", "extern", "macro_rules", "union"];
    let mut first = at;
    if all.get(first) == Some(&"pub") {
        first += 1;
        if all.get(first) == Some(&"(") {
            first = after_group(all, first);
        }
    }
    let is_item = all.get(first).is_some_and(|t| ITEMS.contains(t));
    let mut n = at;
    while n < all.len() {
        match all[n] {
            ";" => return n + 1,
            "," if !is_item => return n + 1,
            "{" => {
                let end = after_group(all, n);
                // (`use a::{b};` and `const A: B = B { c };`)
                return if all.get(end) == Some(&";") { end + 1 } else { end };
            }
            t if CLOSE.contains(&t) => return n,
            t if OPEN.contains(&t) => n = after_group(all, n),
            _ => n += 1,
        }
    }
    n
}

/// The words of a Rust source: names and numbers, strings, brackets, and signs that stand together
/// (`& &` is not `&&`). `None` if it does not look like one.
pub fn tokens(source: &str) -> Option<Vec<&str>> {
    let b = source.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
    let sign = |c: u8| b"&|=<>.-+*/%^!:?@~$".contains(&c);
    let mut all = Vec::new();
    let mut open = Vec::new();
    let mut at = 0;
    while at < b.len() {
        let from = at;
        match b[at] {
            c if c.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            b'/' if b.get(at + 1) == Some(&b'/') => {
                at += source[at..].find('\n').unwrap_or(source.len() - at);
                continue;
            }
            b'/' if b.get(at + 1) == Some(&b'*') => {
                let mut depth = 0;
                loop {
                    match b.get(at..at + 2)? {
                        b"/*" => (depth, at) = (depth + 1, at + 2),
                        b"*/" => (depth, at) = (depth - 1, at + 2),
                        _ => at += 1,
                    }
                    if depth == 0 {
                        break;
                    }
                }
                continue;
            }
            b'"' => at = after_string(b, at)?,
            b'\'' => {
                let c = source[at + 1..].chars().next()?;
                let end = at + 1 + c.len_utf8();
                if c == '\\' {
                    at = end + source.get(end..)?.chars().next()?.len_utf8();
                    at += source.get(at..)?.find('\'')? + 1;
                } else if b.get(end) == Some(&b'\'') {
                    at = end + 1;
                } else {
                    // a lifetime
                    at += 1;
                    while at < b.len() && word(b[at]) {
                        at += 1;
                    }
                }
            }
            c if word(c) => {
                while at < b.len() && word(b[at]) {
                    at += 1;
                }
                let prefix = &source[from..at];
                match (prefix, b.get(at)) {
                    ("b" | "c", Some(b'"')) => at = after_string(b, at)?,
                    ("b", Some(b'\'')) => {
                        at += if b.get(at + 1) == Some(&b'\\') { 3 } else { 2 };
                        at += source.get(at..)?.find('\'')? + 1;
                    }
                    ("r" | "br" | "cr", Some(b'"' | b'#')) => {
                        let marks = b[at..].iter().take_while(|c| **c == b'#').count();
                        if b.get(at + marks) == Some(&b'"') {
                            let end = format!("\"{}", "#".repeat(marks));
                            let inside = at + marks + 1;
                            at = inside + source[inside..].find(&end)? + end.len();
                        }
                    }
                    _ => {}
                }
            }
            c @ (b'(' | b'[' | b'{') => {
                open.push(c);
                at += 1;
            }
            c @ (b')' | b']' | b'}') => {
                let fits = matches!((open.pop()?, c), (b'(', b')') | (b'[', b']') | (b'{', b'}'));
                if !fits {
                    return None;
                }
                at += 1;
            }
            c if sign(c) => {
                while at < b.len() && sign(b[at]) && !matches!(b.get(at..at + 2), Some(b"//" | b"/*")) {
                    at += 1;
                }
            }
            b'#' | b',' | b';' => at += 1,
            _ => return None,
        }
        all.push(&source[from..at]);
    }
    open.is_empty().then_some(all)
}

/// `at` is where it opens.
fn after_string(b: &[u8], mut at: usize) -> Option<usize> {
    at += 1;
    loop {
        match b.get(at)? {
            b'\\' => at += 2,
            b'"' => return Some(at + 1),
            _ => at += 1,
        }
    }
}

/// The packages of a `Cargo.lock`.
struct Lock(Vec<Package>);

#[derive(Default)]
struct Package {
    name: String,
    version: String,
    checksum: String,
    needs: Vec<String>,
}

impl Lock {
    fn read(text: &str) -> Lock {
        let mut all: Vec<Package> = Vec::new();
        let value = |l: &str| l.split_once('=').map(|(_, v)| v.trim().trim_matches('"').to_string()).unwrap_or_default();
        for line in text.lines().map(str::trim) {
            if line == "[[package]]" {
                all.push(Package::default());
            }
            let Some(p) = all.last_mut() else { continue };
            match line {
                l if l.starts_with("name =") => p.name = value(l),
                l if l.starts_with("version =") => p.version = value(l),
                // (of a crate from a repository: its commit)
                l if l.starts_with("checksum =") || l.starts_with("source = \"git") => p.checksum = value(l),
                l if l.starts_with('"') => p.needs.push(l.trim_end_matches(',').trim_matches('"').into()),
                _ => {}
            }
        }
        Lock(all)
    }

    /// `name`, or `name version` where there are several.
    fn find(&self, need: &str) -> Option<&Package> {
        let mut words = need.split(' ');
        let (name, version) = (words.next()?, words.next());
        self.0.iter().find(|p| p.name == name && version.is_none_or(|v| p.version == v))
    }

    /// The foreign crates that `of` needs directly (`names`), and all behind them.
    fn behind(&self, of: &str, names: &[String]) -> Result<BTreeMap<String, u64>, String> {
        let first = self.find(of).map(|p| p.needs.clone()).unwrap_or_default();
        let mut open: Vec<String> = first.into_iter().filter(|n| names.iter().any(|m| n.split(' ').next() == Some(m))).collect();
        let mut all = BTreeMap::new();
        for n in names {
            if !open.iter().any(|m| m.split(' ').next() == Some(n)) {
                return Err(format!("Cargo.lock does not know that {of} needs {n}"));
            }
        }
        while let Some(n) = open.pop() {
            let p = self.find(&n).ok_or_else(|| format!("Cargo.lock has no {n}"))?;
            if all.insert(format!("{} {}", p.name, p.version), Fnv::of([&p.version, &p.checksum])).is_none() {
                open.extend(p.needs.iter().cloned());
            }
        }
        Ok(all)
    }
}
