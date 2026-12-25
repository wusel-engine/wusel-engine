// SPDX-License-Identifier: GPL-3.0-or-later

//! Setups that were made for these tests.

use crate::maker::{Entry, Maker, Pack, zlib};
use std::io::Read;
use std::path::PathBuf;
use wusel_inno::{Error, Setup};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let f = std::env::temp_dir().join(format!("wusel-inno-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        Folder(f)
    }

    /// Puts the setup there and says where.
    fn with(&self, m: &Maker, entries: &[Entry]) -> PathBuf {
        let (exe, beside) = m.make(entries);
        for (name, bytes) in beside {
            std::fs::write(self.0.join(name), bytes).unwrap();
        }
        let path = self.0.join("setup_some_game.exe");
        std::fs::write(&path, exe).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn noise(seed: u32, n: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2654435761) | 1;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        // (some of it can be packed)
        if x & 0x300 == 0 { 0 } else { x as u8 }
    };
    (0..n).map(|_| next()).collect()
}

fn all(setup: &Setup) -> Vec<(String, Vec<u8>)> {
    let mut unpack = setup.unpack();
    let mut one = |f: &wusel_inno::File| {
        let mut b = Vec::new();
        unpack.file(f).read_to_end(&mut b).unwrap();
        assert_eq!(b.len() as u64, f.bytes, "{}", f.name);
        (f.name.clone(), b)
    };
    let mut all: Vec<_> = setup.files().iter().map(&mut one).collect();
    all.sort();
    all
}

fn three() -> Vec<Entry> {
    vec![
        Entry::new("{app}\\DATA\\Größe.dat", &noise(1, 200_000)),
        Entry::new("{app}\\s.exe", b"short"),
        Entry { apart: true, ..Entry::new("{app}\\DATA\\empty.txt", b"") },
        Entry::new("{app}\\GFX\\b.bin", &noise(2, 70_001)),
        // not for the player's folder
        Entry::new("{tmp}\\redist.exe", b"some other program"),
        Entry { not_copied: true, ..Entry::new("{app}\\setup.bmp", b"a picture") },
    ]
}

fn names_of_three() -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<_> = three()[..4].iter().map(|e| (e.name[6..].replace('\\', "/"), e.bytes.clone())).collect();
    all.sort();
    all
}

#[test]
fn every_version_and_way_to_pack() {
    let versions = [[5, 3, 9], [5, 3, 10], [5, 4, 2], [5, 5, 0], [5, 5, 6], [5, 5, 7], [5, 6, 0], [5, 6, 2], [6, 0, 0], [6, 1, 0], [6, 3, 0]];
    for (n, version) in versions.into_iter().enumerate() {
        for pack in [Pack::Not, Pack::Zlib, Pack::Lzma, Pack::Lzma2] {
            let f = Folder::new(&format!("each-{n}-{pack:?}"));
            for unicode in [true, false] {
                if !unicode && version >= [6, 0, 0] {
                    continue;
                }
                let path = f.with(&Maker { unicode, ..Maker::new(version, pack) }, &three());
                assert!(Setup::is_one(&path));
                let s = Setup::open(&path).unwrap_or_else(|e| panic!("{version:?} {pack:?} {unicode}: {e}"));
                assert_eq!((s.name.as_str(), s.publisher.as_str(), s.version.as_str()), ("Some game", "GOG.com", "1.2"));
                assert_eq!(all(&s), names_of_three(), "{version:?} {pack:?} {unicode}");
                assert_eq!(s.missing(), None);
            }
        }
    }
}

#[test]
fn in_any_order_and_only_some() {
    let f = Folder::new("order");
    let s = Setup::open(&f.with(&Maker::new([5, 6, 2], Pack::Lzma2), &three())).unwrap();
    let mut unpack = s.unpack();
    for n in [3, 0, 1, 3, 2, 0] {
        let file = &s.files()[n];
        let mut b = Vec::new();
        unpack.file(file).read_to_end(&mut b).unwrap();
        assert!(names_of_three().contains(&(file.name.clone(), b)), "{}", file.name);
        // somebody stops in the middle of the next one
        let mut half = [0; 3];
        let _ = unpack.file(&s.files()[0]).read(&mut half).unwrap();
    }
}

#[test]
fn in_files_beside_it() {
    let f = Folder::new("beside");
    let m = Maker { slices: Some(50_000), ..Maker::new([5, 6, 2], Pack::Lzma) };
    let path = f.with(&m, &three());
    let s = Setup::open(&path).unwrap();
    assert_eq!((all(&s), s.missing()), (names_of_three(), None));
    // the program was given another name, and a system changed the letters of the others
    let other = f.0.join("setup (1).exe");
    std::fs::rename(&path, &other).unwrap();
    std::fs::rename(f.0.join("setup_some_game-2.bin"), f.0.join("SETUP_SOME_GAME-2.BIN")).unwrap();
    let s = Setup::open(&other).unwrap();
    assert_eq!((all(&s), s.missing()), (names_of_three(), None));
    // one was forgotten
    std::fs::remove_file(f.0.join("SETUP_SOME_GAME-2.BIN")).unwrap();
    let s = Setup::open(&other).unwrap();
    assert!(s.missing().unwrap().to_string_lossy().ends_with("-2.bin"));
    let mistakes = s.files().iter().filter(|x| std::io::copy(&mut s.unpack().file(x), &mut std::io::sink()).is_err()).count();
    assert!(mistakes > 0);
}

#[test]
fn files_of_gog_in_parts() {
    let whole = noise(7, 90_000);
    let part = |n: usize| {
        let plain = &whole[n * 30_000..][..30_000];
        let z = zlib(plain);
        let after = format!("after_install('0123456789abcdef0123456789abcdef', '{}', '{}');", z.len(), plain.len());
        Entry { after, ..Entry::new(&format!("{{app}}\\{n}"), &z) }
    };
    let begin = |name: &str, parts: usize| format!("before_install('00112233445566778899aabbccddeeff', '{name}', {parts})");
    let check = "check_if_install('#de-DE#', '', '')".to_string();
    let entries = [
        Entry { before: begin("DATA\\large.dat", 3), check, ..part(0) },
        Entry { apart: true, ..part(1) },
        part(2),
        Entry { before: begin("one.txt", 1), ..part(0) },
        Entry::new("{app}\\plain.txt", b"plain"),
    ];
    let f = Folder::new("gog");
    let s = Setup::open(&f.with(&Maker::new([5, 6, 2], Pack::Not), &entries)).unwrap();
    let large = s.files().iter().find(|f| f.name == "DATA/large.dat").unwrap();
    assert_eq!((large.bytes, &large.languages[..]), (90_000, &["de-DE".to_string()][..]));
    let want = [("DATA/large.dat", whole.clone()), ("one.txt", whole[..30_000].to_vec()), ("plain.txt", b"plain".to_vec())];
    assert_eq!(all(&s), want.map(|(n, b)| (n.to_string(), b)));
    // a part is missing
    let path = f.with(&Maker::new([5, 6, 2], Pack::Not), &entries[..2]);
    assert!(matches!(Setup::open(&path), Err(Error::Broken(_))));
}

#[test]
fn programs_get_their_jumps_back() {
    let mut program = noise(3, 0x2_8000);
    program.retain(|b| !matches!(b, 0xe8 | 0xe9));
    // one that lies over the edge between two blocks stays as it is
    program[0x2_0000 - 2..][..5].copy_from_slice(&[0xe8, 0x10, 0x20, 0, 0]);
    let mut lies = program.clone();
    for at in [100usize, 0x1_0000 - 5, 0x1_0100] {
        program[at..][..5].copy_from_slice(&[0xe8, 0x10, 0x20, 0, 0]);
        let leads = (at as u32 + 5 + 0x2010).to_le_bytes();
        lies[at..][..5].copy_from_slice(&[0xe8, leads[0], leads[1], leads[2], 0]);
    }
    let e = Entry { lies: Some(lies), ..Entry::new("{app}\\game.exe", &program) };
    let f = Folder::new("jumps");
    let s = Setup::open(&f.with(&Maker::new([5, 5, 0], Pack::Lzma), &[e])).unwrap();
    assert_eq!(all(&s), [("game.exe".to_string(), program)]);
}

#[test]
fn what_is_wrong_is_said() {
    let f = Folder::new("wrong");
    let read = |s: &Setup| std::io::copy(&mut s.unpack().file(&s.files()[0]), &mut std::io::sink());
    let one = |e: Entry| Setup::open(&f.with(&Maker::new([5, 6, 2], Pack::Lzma2), &[e])).unwrap();
    let e = || Entry::new("{app}\\a", &noise(5, 10_000));
    assert!(read(&one(e())).is_ok());
    assert!(read(&one(Entry { wrong_sum: true, ..e() })).unwrap_err().to_string().contains("not what it should be"));
    assert!(read(&one(Entry { locked: true, ..e() })).unwrap_err().to_string().contains("password"));
    // nothing of ours
    let other = f.0.join("other.exe");
    for bytes in [&b""[..], b"MZ", b"MZ and much more that is no program at all, but long enough to be read as if it was one", &noise(9, 5000)] {
        std::fs::write(&other, bytes).unwrap();
        assert!(!Setup::is_one(&other));
        assert!(matches!(Setup::open(&other), Err(Error::NotInno)));
    }
}

/// Whatever is damaged: a mistake at the most, and soon.
#[test]
fn damaged_ones_do_no_harm() {
    let f = Folder::new("damaged");
    let path = f.with(&Maker::new([5, 6, 2], Pack::Lzma2), &three());
    let good = std::fs::read(&path).unwrap();
    let mut chance = noise(11, 40_000).into_iter().map(usize::from);
    let mut n = || chance.next().unwrap() << 16 | chance.next().unwrap() << 8 | chance.next().unwrap();
    let mut read_well = 0;
    for round in 0..300 {
        let mut b = good.clone();
        match round % 3 {
            0 => b.truncate(n() % good.len()),
            // the head, where everything stands, more often
            1 => (0..1 + n() % 4).for_each(|_| b[n() % 4000] = n() as u8),
            _ => (0..1 + n() % 4).for_each(|_| b[n() % good.len()] = n() as u8),
        }
        std::fs::write(&path, &b).unwrap();
        let Ok(s) = Setup::open(&path) else { continue };
        let mut unpack = s.unpack();
        for x in s.files() {
            let mut most = unpack.file(x).take(1 << 20);
            read_well += std::io::copy(&mut most, &mut std::io::sink()).is_ok() as u32;
        }
    }
    assert!(read_well > 0);
}
