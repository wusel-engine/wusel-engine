// SPDX-License-Identifier: GPL-3.0-or-later

//! Made-up packages, and what a patch makes of them.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use wusel_patch::{Source, apply, make};

/// Numbers that nobody can pack, always the same ones.
fn noise(seed: u64, many: usize) -> Vec<u8> {
    let mut x = seed;
    let mut next = || {
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let y = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        ((y ^ y >> 27).wrapping_mul(0x94d0_49bb_1331_11eb) >> 56) as u8
    };
    (0..many).map(|_| next()).collect()
}

/// The program of an old version, and that of the next one: something new in it, something gone,
/// something at another place, and every hundredth byte another one in a part of it.
fn programs() -> (Vec<u8>, Vec<u8>) {
    let old = noise(1, 900_000);
    let mut new = [&old[..200_000], &noise(2, 3_000), &old[200_000..400_000], &old[450_000..700_000], &old[100_000..150_000], &old[700_000..]].concat();
    new[250_000..350_000].iter_mut().step_by(100).for_each(|b| *b = b.wrapping_add(4));
    (old, new)
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let at = std::env::temp_dir().join(format!("wusel-patch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        Self(at)
    }

    fn zip(&self, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let at = self.0.join(name);
        let mut w = zip::ZipWriter::new(std::fs::File::create(&at).unwrap());
        for (path, data) in files {
            w.start_file(*path, zip::write::SimpleFileOptions::default().unix_permissions(0o755)).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
        at
    }

    fn tar(&self, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let at = self.0.join(name);
        let gz = flate2::write::GzEncoder::new(std::fs::File::create(&at).unwrap(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        for (path, data) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o755);
            b.append_data(&mut h, path, *data).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
        at
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The files in a `.tar`.
fn files(tar: &Path) -> Vec<(String, Vec<u8>)> {
    let mut a = tar::Archive::new(std::fs::File::open(tar).unwrap());
    let read = |e: io::Result<tar::Entry<std::fs::File>>| {
        let (mut e, mut data) = (e.unwrap(), Vec::new());
        io::copy(&mut e, &mut data).unwrap();
        (String::from_utf8(e.path_bytes().into_owned()).unwrap(), data)
    };
    a.entries().unwrap().map(read).collect()
}

/// An installed program with one file.
fn installed(name: &'static str, data: Vec<u8>) -> impl FnMut(&str) -> io::Result<Box<dyn Source>> {
    move |path: &str| -> io::Result<Box<dyn Source>> {
        if path != name {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(Box::new(io::Cursor::new(data.clone())))
    }
}

#[test]
fn makes_the_new_package() {
    let (old, new) = programs();
    let f = Folder::new("new");
    let small = noise(3, 500);
    let before: [(&str, &[u8]); 2] = [("top-1/wusel", &old), ("top-1/README.txt", b"read me")];
    let after: [(&str, &[u8]); 3] = [("top-2/README.txt", b"read me again"), ("top-2/wusel", &new), ("top-2/more/new", &small)];
    for (from, to) in [(f.zip("1.zip", &before), f.zip("2.zip", &after)), (f.tar("1.tar.gz", &before), f.tar("2.tar.gz", &after))] {
        let (patch, tar) = (f.0.join("patch"), f.0.join("2.tar"));
        make(&from, &to, &patch).unwrap();
        // (what is new, the changed bytes and some words about the rest)
        let size = std::fs::metadata(&patch).unwrap().len();
        assert!((3_500..12_000).contains(&size), "{size}");
        apply(&patch, &mut installed("wusel", old.clone()), &tar).unwrap();
        let made = files(&tar);
        assert_eq!(made.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), after.map(|a| a.0));
        assert!(made.iter().zip(after).all(|(m, a)| m.1 == a.1));
    }
}

/// Nothing but the very file it was made from will do, and nothing stays of what did not work.
#[test]
fn refuses_what_does_not_fit() {
    let (old, new) = programs();
    let f = Folder::new("fit");
    // (two things lie at the top: then the folder is part of the path)
    let (from, to) = (f.zip("1.zip", &[("game/wusel", &old), ("start.sh", b"#")]), f.zip("2.zip", &[("game/wusel", &new), ("start.sh", b"#!")]));
    let (patch, tar) = (f.0.join("patch"), f.0.join("2.tar"));
    make(&from, &to, &patch).unwrap();
    let refused = |patch: &Path, name, data: &[u8]| {
        let e = apply(patch, &mut installed(name, data.to_vec()), &tar).unwrap_err();
        assert!(!tar.exists());
        format!("{e:#}")
    };
    let mut other = old.clone();
    other[899_999] ^= 1;
    assert!(refused(&patch, "game/wusel", &other).contains("not the one"));
    assert!(refused(&patch, "game/wusel", &old[1..]).contains("not the one"));
    assert!(refused(&patch, "game/wusel", &new).contains("not the one"));
    refused(&patch, "wusel", &old);
    // the patch is damaged or cut off, wherever that is
    let whole = std::fs::read(&patch).unwrap();
    let bad = f.0.join("bad");
    for at in [0, 11, 14, 60, whole.len() / 2, whole.len() - 20] {
        let mut b = whole.clone();
        b[at] ^= 0x55;
        std::fs::write(&bad, &b).unwrap();
        refused(&bad, "game/wusel", &old);
        std::fs::write(&bad, &whole[..at]).unwrap();
        refused(&bad, "game/wusel", &old);
    }
    apply(&patch, &mut installed("game/wusel", old), &tar).unwrap();
    assert_eq!(files(&tar)[0], ("game/wusel".into(), new));
}

/// The very beginning is somewhere else in the old text: no step is without any bytes.
#[test]
fn begins_anywhere() {
    let f = Folder::new("begin");
    let to = f.tar("2.tar.gz", &[("top/a", &noise(7, 90_000))]);
    let mut new = Vec::new();
    io::copy(&mut flate2::read::GzDecoder::new(std::fs::File::open(&to).unwrap()), &mut new).unwrap();
    // (the whole new package lies in an old file)
    let old = [noise(8, 70_000), new.clone(), noise(9, 4_000)].concat();
    let from = f.tar("1.tar.gz", &[("top/a", &old)]);
    let (patch, tar) = (f.0.join("patch"), f.0.join("2.tar"));
    make(&from, &to, &patch).unwrap();
    assert!(std::fs::metadata(&patch).unwrap().len() < 2_000);
    apply(&patch, &mut installed("a", old), &tar).unwrap();
    assert!(std::fs::read(&tar).unwrap() == new);
}

/// A patch that somebody has thought out: no file outside the program's folder, not thousands of them at once.
#[test]
fn opens_only_what_is_in_the_folder() {
    let f = Folder::new("paths");
    let (patch, tar) = (f.0.join("patch"), f.0.join("2.tar"));
    let refused = |paths: &[&str]| {
        let old: Vec<_> = paths.iter().map(|p| format!(r#"{{"path":"{p}","size":1,"sha256":""}}"#)).collect();
        let head = format!(r#"{{"old":[{}],"size":1,"sha256":"","streams":[1,18446744073709551615,1]}}"#, old.join(","));
        let all = [&wusel_patch::MAGIC[..], &(head.len() as u32).to_le_bytes()[..], head.as_bytes()].concat();
        std::fs::write(&patch, all).unwrap();
        let mut opened = 0;
        let mut open = |_: &str| -> io::Result<Box<dyn Source>> {
            opened += 1;
            Err(io::ErrorKind::NotFound.into())
        };
        let e = apply(&patch, &mut open, &tar).unwrap_err();
        assert!(!tar.exists());
        (opened, format!("{e:#}"))
    };
    for path in ["/dev/zero", "../a", "a/../../b"] {
        let (opened, why) = refused(&[path]);
        assert!(opened == 0 && why.contains("bad path"), "{why}");
    }
    assert_eq!(refused(&["a"; 65]).0, 0);
    assert_eq!(refused(&["a/b"]).0, 1);
    refused(&[]);
}

/// Nothing in common, nothing large, and the same once more.
#[test]
fn goes_to_the_ends() {
    let f = Folder::new("ends");
    let (one, two, none) = (noise(5, 70_000), noise(6, 80_000), vec![0; 300_000]);
    for (from, to) in [(&one, &two), (&one, &one), (&none, &one), (&one, &none), (&none, &none)] {
        let (a, b) = (f.tar("1.tar.gz", &[("top/a", from)]), f.tar("2.tar.gz", &[("top/a", to)]));
        let (patch, tar) = (f.0.join("patch"), f.0.join("2.tar"));
        make(&a, &b, &patch).unwrap();
        apply(&patch, &mut installed("a", from.clone()), &tar).unwrap();
        assert!(files(&tar)[0].1 == *to);
    }
    let (a, b) = (f.zip("1.zip", &[("top/a", b"1")]), f.zip("2.zip", &[("top/a", b"2")]));
    let (patch, tar) = (f.0.join("patch"), f.0.join("2.tar"));
    make(&a, &b, &patch).unwrap();
    apply(&patch, &mut |_| Err(io::ErrorKind::NotFound.into()), &tar).unwrap();
    assert_eq!(files(&tar)[0].1, b"2");
}
