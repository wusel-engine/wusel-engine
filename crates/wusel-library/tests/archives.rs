// SPDX-License-Identifier: GPL-3.0-or-later

//! Archives made to do harm, and old ones with odd names.

use crate::common;
use common::*;
use std::io::Write;
use std::path::Path;
use wusel_library::download::{Stop, Watch};
use wusel_library::entry::Keep;
use wusel_library::unpack::{FileKind, Limits, Unpacked, contents_of, kind_of, unpack};
use wusel_library::{Error, Foreign};

/// Unpacks into an empty folder; what lies outside of it must not change.
fn open_with(archive: &[u8], keep: &[Keep], limits: Limits) -> Result<Vec<Unpacked>, Error> {
    let outside = Folder::new();
    let file = outside.file("a.zip", archive);
    let to = outside.0.join("deep/er");
    std::fs::create_dir_all(&to).unwrap();
    let watch = Watch { stop: &Stop::default(), progress: &|_, _| {} };
    let result = unpack(&file, &to, keep, limits, &watch);
    let files = outside.files();
    assert!(files.iter().all(|f| f == "a.zip" || f.starts_with("deep/er/")), "{files:?}");
    if let Ok(list) = &result {
        assert_eq!(files.len(), list.len() + 1);
        for f in list {
            let data = std::fs::read(to.join(&f.name)).unwrap();
            assert_eq!((data.len() as u64, sha256(&data)), (f.bytes, f.sha256.clone()), "{}", f.name);
        }
    }
    result
}

fn open(archive: &[u8]) -> Result<Vec<Unpacked>, Error> {
    open_with(archive, &[], Limits::MAPS)
}

fn names(archive: &[u8]) -> Vec<String> {
    open(archive).unwrap().into_iter().map(|f| f.name).collect()
}

fn is_unsafe<T: std::fmt::Debug>(result: Result<T, Error>) -> bool {
    matches!(result, Err(Error::UnsafeArchive(_)))
}

/// Changes bytes in an archive, in the list at its end and before the files.
fn patch(mut archive: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut n = 0;
    for i in 0..archive.len() - from.len() {
        if archive[i..].starts_with(from) {
            archive[i..i + to.len()].copy_from_slice(to);
            n += 1;
        }
    }
    assert!(n >= 2, "found {n} times");
    archive
}

#[test]
fn a_good_one() {
    let archive = zip(&[
        ("Mein Paket/Große Karte.MAP", b"one"), ("Mein Paket/liesmich.TXT", b"two"), ("setup.exe", b"MZ"),
        ("bild.png", b"x"), ("Mein Paket/script.lua", b"three"), ("noending", b"x"), (".hidden", b"x"),
    ]);
    assert_eq!(names(&archive), ["mein-paket/grosse-karte.map", "mein-paket/liesmich.txt", "mein-paket/script.lua"]);
}

#[test]
fn names_that_leave_the_folder() {
    for bad in [
        "../x.map", "a/../../x.map", "/x.map", "//server/share/x.map", "C:\\x.map", "C:x.map", "..\\x.map", "a\\..\\..\\x.map",
        "\\x.map", "a/./x.map", "x.map:stream.map", "a/b/c/d/e/f/g/h/i/j/k/l/m/x.map",
    ] {
        // a good file before it does not help
        assert!(is_unsafe(open(&zip(&[("good.map", b"1"), (bad, b"evil")]))), "{bad}");
    }
    // with a zero inside: a system that stops there would write "x.map"
    let zero = patch(zip(&[("xyzab.txt.map", b"1")]), b"xyzab.txt.map", b"xyzab\0txt.map");
    assert!(is_unsafe(open(&zero)));
}

#[test]
fn odd_names_become_safe() {
    let archive = zip(&[
        ("con.map", b"1"), ("NUL.txt", b"2"), ("a b\u{202e}pam.map", b"3"), ("\u{1b}[31m.map", b"4"), ("....map", b"5"),
        ("  .map", b"6"), ("$(rm -rf).map", b"7"), ("-rf.map", b"8"),
    ]);
    for name in names(&archive) {
        let (stem, ending) = name.rsplit_once('.').unwrap();
        assert!(!stem.is_empty() && !["con", "nul"].contains(&stem) && !stem.starts_with(['-', '.']), "{name}");
        assert!(stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_.".contains(&b)), "{name}");
        assert!(["map", "txt"].contains(&ending));
    }
    // the same name twice, and names that differ only in case
    assert_eq!(names(&zip(&[("A.map", b"1"), ("a.MAP", b"2"), ("a!.map", b"3")])), ["a.map", "a-2.map", "a-3.map"]);
    // German letters from Windows and from DOS, without a word about it
    let old = |letter: u8| patch(zip(&[("K#nig.map", b"1")]), b"K#nig.map", &[b"K", &[letter][..], b"nig.map"].concat());
    assert_eq!(names(&old(0xf6)), ["konig.map"]);
    assert_eq!(names(&old(0x94)), ["konig.map"]);
}

#[test]
fn links_and_special_files() {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    w.add_symlink("link.map", "/etc/passwd", options).unwrap();
    let archive = w.finish().unwrap().into_inner();
    assert!(is_unsafe(open(&archive)));
    // a named pipe, a device: other bits at the same place
    for kind in [0o010000u32, 0o020000, 0o060000, 0o140000] {
        let mut a = archive.clone();
        let at = a.windows(4).position(|w| w == b"PK\x01\x02").unwrap() + 38;
        a[at..at + 4].copy_from_slice(&((kind | 0o644) << 16).to_le_bytes());
        assert!(is_unsafe(open(&a)), "{kind:o}");
    }
    // a link among files nobody wants is no harm: it is not unpacked
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    w.add_symlink("link", "/etc", options).unwrap();
    w.start_file("link/x.map", options).unwrap();
    w.write_all(b"1").unwrap();
    assert_eq!(names(&w.finish().unwrap().into_inner()), ["link/x.map"]);
}

#[test]
fn encrypted() {
    let mut archive = zip(&[("a.map", b"1")]);
    let first = archive.windows(4).position(|w| w == b"PK\x03\x04").unwrap() + 6;
    let list = archive.windows(4).position(|w| w == b"PK\x01\x02").unwrap() + 8;
    archive[first] |= 1;
    archive[list] |= 1;
    assert_eq!(open(&archive), Err(Error::Encrypted));
}

#[test]
fn bombs() {
    let zeros = vec![0u8; 40 << 20];
    let bomb = zip(&[("a.map", &zeros)]);
    assert!(bomb.len() < 100_000);
    assert!(is_unsafe(open(&bomb)), "a file over the limit");
    // each one is small enough, but not all of them
    let part = &zeros[..20 << 20];
    let many: Vec<(String, &[u8])> = (0..14).map(|i| (format!("{i}.map"), part)).collect();
    let many: Vec<(&str, &[u8])> = many.iter().map(|(n, d)| (n.as_str(), *d)).collect();
    assert!(is_unsafe(open(&zip(&many))));
    // within the limits, but far more than any map packs
    assert!(is_unsafe(open(&zip(&many[..1]))));
    // the archive says that it is small
    let real = zip(&[("a.map", &zeros[..8 << 20])]);
    let lie = patch(real, &(8u32 << 20).to_le_bytes(), &100u32.to_le_bytes());
    let limits = Limits { files: 5, bytes: 4 << 20, file: 4 << 20, packed: 64 << 20 };
    let result = open_with(&lie, &[], limits);
    assert!(matches!(result, Err(Error::UnsafeArchive(_) | Error::BrokenArchive(_))), "{result:?}");
    // too many files
    let crowd: Vec<String> = (0..501).map(|i| format!("{i}.map")).collect();
    let crowd: Vec<(&str, &[u8])> = crowd.iter().map(|n| (n.as_str(), &b"1"[..])).collect();
    assert!(is_unsafe(open(&zip(&crowd))));
    assert_eq!(open(&zip(&crowd[..500])).unwrap().len(), 500);
}

#[test]
fn broken_ones() {
    let good = zip(&[("a.map", &[7u8; 5000]), ("b.map", b"2")]);
    for end in (0..good.len()).step_by(7) {
        assert!(open(&good[..end]).is_err(), "cut at {end}");
    }
    // any single byte wrong: an error or other files, never a panic
    for i in 0..good.len() {
        for bit in [1u8, 0x80] {
            let mut bad = good.clone();
            bad[i] ^= bit;
            _ = open(&bad);
        }
    }
    // the check number of a file
    let data = b"some text that is stored as it is";
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    w.start_file("a.map", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
    w.write_all(data).unwrap();
    let mut stored = w.finish().unwrap().into_inner();
    let at = stored.windows(data.len()).position(|w| w == data).unwrap();
    stored[at] ^= 1;
    assert!(matches!(open(&stored), Err(Error::BrokenArchive(_))));
}

#[test]
fn only_the_wanted_parts() {
    let archive = zip(&[
        ("game-1.0/data/tribes/a.png", b"1"), ("game-1.0/data/Case.lua", b"2"), ("game-1.0/COPYING", b"3"),
        ("game-1.0/src/main.cc", b"4"), ("game-1.0/COPYING.old", b"5"), ("game-1.0/data-old/x", b"6"),
    ]);
    let keep = |from: &str, to: &str| Keep { from: from.into(), to: to.into() };
    let parts = [keep("game-1.0/data/", "data/"), keep("game-1.0/COPYING", "COPYING")];
    let files = open_with(&archive, &parts, Limits::DATA).unwrap();
    let list: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(list, ["data/tribes/a.png", "data/Case.lua", "COPYING"]);
    // the number does not depend on the archive
    let other = zip(&[("x/COPYING", b"3"), ("x/data/Case.lua", b"2"), ("x/new", b""), ("x/data/tribes/a.png", b"1")]);
    let again = open_with(&other, &[keep("x/data/", "data/"), keep("x/COPYING", "COPYING")], Limits::DATA).unwrap();
    assert_eq!(contents_of(&files), contents_of(&again));
    let changed = zip(&[("x/COPYING", b"3"), ("x/data/Case.lua", b"9"), ("x/data/tribes/a.png", b"1")]);
    let changed = open_with(&changed, &[keep("x/data/", "data/"), keep("x/COPYING", "COPYING")], Limits::DATA).unwrap();
    assert_ne!(contents_of(&files).sha256, contents_of(&changed).sha256);
    // here names are kept, so bad ones are refused and not put right
    for bad in ["g/../x", "g/a:b", "g/con", "g/x ", "g/x.", "g/a\\b/../c", "g/-\u{1}"] {
        assert!(is_unsafe(open_with(&zip(&[(bad, b"1")]), &[keep("g/", "data/")], Limits::DATA)), "{bad}");
    }
    let twice = zip(&[("g/a", b"1"), ("g/A", b"2")]);
    assert!(is_unsafe(open_with(&twice, &[keep("g/", "data/")], Limits::DATA)));
}

#[test]
fn seven_zip_is_no_less_careful() {
    let good = seven_zip(&[("Mein Paket/Große Karte.MAP", b"one"), ("setup.exe", b"MZ"), ("Mein Paket/x.lua", &[5u8; 3000]), ("leer.txt", b"")]);
    assert_eq!(names(&good), ["mein-paket/grosse-karte.map", "mein-paket/x.lua", "leer.txt"]);
    for bad in ["../x.map", "a/../../x.map", "/x.map", "C:\\x.map", "..\\x.map", "a/b/c/d/e/f/g/h/i/j/k/l/m/x.map"] {
        assert!(is_unsafe(open(&seven_zip(&[("good.map", b"1"), (bad, b"evil")]))), "{bad}");
    }
    // zeros without end, one file after the other
    let zeros = vec![0u8; 40 << 20];
    assert!(is_unsafe(open(&seven_zip(&[("a.map", &zeros)]))));
    assert!(is_unsafe(open(&seven_zip(&[("a.map", &zeros[..20 << 20])]))));
    assert!(is_unsafe(open(&seven_zip(&[("a.map", b"1"), ("film.bik", &zeros)]))), "what is not wanted has to be unpacked, too");
    let crowd: Vec<String> = (0..501).map(|i| format!("{i}.map")).collect();
    let crowd: Vec<(&str, &[u8])> = crowd.iter().map(|n| (n.as_str(), &b"1"[..])).collect();
    assert!(is_unsafe(open(&seven_zip(&crowd))));
    // cut off or with a wrong byte: an error or other files, never a panic
    for end in (0..good.len()).step_by(3) {
        assert!(open(&good[..end]).is_err(), "cut at {end}");
    }
    for i in 6..good.len() {
        for bit in [1u8, 0x80] {
            let mut bad = good.clone();
            bad[i] ^= bit;
            _ = open(&bad);
        }
    }
}

#[test]
fn what_a_file_is() {
    let folder = Folder::new();
    let kind = |data: &[u8]| kind_of(&folder.file("x", data)).unwrap();
    assert_eq!(kind(b"PK\x03\x04rest"), FileKind::Zip);
    assert_eq!(kind(b"MZ\x90\0"), FileKind::Foreign(Foreign::Program));
    assert_eq!(kind(b"Rar!\x1a\x07"), FileKind::Foreign(Foreign::Rar));
    assert_eq!(kind(b"7z\xbc\xaf\x27\x1c"), FileKind::Foreign(Foreign::SevenZip));
    assert_eq!(kind(b""), FileKind::Other);
    assert_eq!(kind(b"WORLD_V1.0"), FileKind::Other);
    assert!(kind_of(Path::new("/nowhere/at/all")).is_err());
}
