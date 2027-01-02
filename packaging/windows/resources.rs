// SPDX-License-Identifier: GPL-3.0-or-later

//! What Windows reads from a program without starting it: its picture, its name and version, and
//! what it asks of the system. Part of the build scripts of both programs. It writes the compiled
//! form (`.res`) itself, which all linkers for Windows take, so no compiler for it is needed.

use std::path::Path;
use std::{env, fs};

const NAME: &str = "Wusel Engine";
const LANGUAGE: u16 = 0x0409;

/// `root`: the folder of the repository.
#[allow(dead_code)]
pub fn link(root: &Path) {
    link_with(root, NAME, "wusel-engine.exe", &root.join("packaging/windows/program.manifest"), &["icon.ico", "save.ico", "replay.ico", "map.ico", "match.ico"]);
}

/// For another program than the engine: what it is, the name of its file, what it asks of the system.
#[allow(dead_code)]
pub fn link_as(root: &Path, what: &str, file: &str, manifest: &Path) {
    link_with(root, what, file, manifest, &["icon.ico"]);
}

/// `icons`: its own picture, then those of the files it opens.
fn link_with(root: &Path, what: &str, file: &str, manifest: &Path, icons: &[&str]) {
    let files = root.join("packaging/windows");
    println!("cargo::rerun-if-changed={}", files.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut out = Vec::new();
    // (every file begins with an empty one)
    entry(&mut out, 0, 0, 0, &[]);
    let (icons, mut pictures) = (icons.iter().map(|name| fs::read(files.join(name)).unwrap()).collect::<Vec<_>>(), 0);
    let lists: Vec<Vec<u8>> = icons.iter().map(|file| icon(&mut out, &mut pictures, file)).collect();
    for (list, number) in lists.iter().zip(1..) {
        entry(&mut out, 14, number, LANGUAGE, list);
    }
    entry(&mut out, 16, 1, LANGUAGE, &about(&version, what, file));
    entry(&mut out, 24, 1, LANGUAGE, &fs::read(manifest).unwrap());
    let to = Path::new(&env::var("OUT_DIR").unwrap()).join("program.res");
    fs::write(&to, out).unwrap();
    println!("cargo::rustc-link-arg-bins={}", to.display());
}

fn words(out: &mut Vec<u8>, all: &[u16]) {
    all.iter().for_each(|w| out.extend(w.to_le_bytes()));
}

fn fill(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}

fn entry(out: &mut Vec<u8>, kind: u16, name: u16, language: u16, data: &[u8]) {
    fill(out);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    words(out, &[0xffff, kind, 0xffff, name, 0, 0, if kind == 0 { 0 } else { 0x1030 }, language, 0, 0, 0, 0]);
    out.extend(data);
    fill(out);
}

/// The pictures of all sizes one by one, numbered on from `last`; what comes back is the list of them.
fn icon(out: &mut Vec<u8>, last: &mut u16, file: &[u8]) -> Vec<u8> {
    let word = |at: usize| u16::from_le_bytes([file[at], file[at + 1]]);
    let long = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    let mut list = file[..6].to_vec();
    for n in 0..word(4) {
        let at = 6 + 16 * n as usize;
        let (size, from) = (long(at + 8), long(at + 12));
        *last += 1;
        entry(out, 3, *last, LANGUAGE, &file[from..from + size]);
        list.extend(&file[at..at + 12]);
        list.extend(last.to_le_bytes());
    }
    list
}

/// "Details" in the properties of the file; the name also stands in the list of running programs.
fn about(version: &str, what: &str, file: &str) -> Vec<u8> {
    let mut numbers = version.split(['.', '-', '+']).map_while(|n| n.parse::<u16>().ok()).chain([0; 4]);
    let [a, b, c, d] = std::array::from_fn(|_| numbers.next().unwrap());
    let mut fixed = Vec::new();
    for v in [0xfeef_04bd_u32, 0x1_0000, (a as u32) << 16 | b as u32, (c as u32) << 16 | d as u32, (a as u32) << 16 | b as u32, (c as u32) << 16 | d as u32, 0x3f, 0, 0x4_0004, 1, 0, 0, 0] {
        fixed.extend(v.to_le_bytes());
    }
    let texts = [
        ("CompanyName", NAME),
        ("FileDescription", what),
        ("FileVersion", version),
        ("InternalName", file.trim_end_matches(".exe")),
        ("LegalCopyright", "GPL-3.0-or-later"),
        ("OriginalFilename", file),
        ("ProductName", NAME),
        ("ProductVersion", version),
    ];
    let texts = texts.map(|(key, value)| {
        let mut text = Vec::new();
        words(&mut text, &value.encode_utf16().chain([0]).collect::<Vec<_>>());
        block(key, true, &text, &[])
    });
    let table = block("040904b0", true, &[], &texts);
    let mut language = Vec::new();
    words(&mut language, &[LANGUAGE, 1200]);
    let parts = [
        block("StringFileInfo", true, &[], &[table]),
        block("VarFileInfo", true, &[], &[block("Translation", false, &language, &[])]),
    ];
    block("VS_VERSION_INFO", false, &fixed, &parts)
}

/// A named value with others in it. Its length comes first and counts all of it.
fn block(name: &str, text: bool, value: &[u8], parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    // (texts are counted in letters)
    let length = if text { value.len() / 2 } else { value.len() };
    words(&mut out, &[0, length as u16, text as u16]);
    words(&mut out, &name.encode_utf16().chain([0]).collect::<Vec<_>>());
    fill(&mut out);
    out.extend(value);
    for p in parts {
        fill(&mut out);
        out.extend(p);
    }
    let all = (out.len() as u16).to_le_bytes();
    out[..2].copy_from_slice(&all);
    out
}
