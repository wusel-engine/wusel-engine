// SPDX-License-Identifier: GPL-3.0-or-later

//! A complete installation made of tiny files.

use std::fs;
use std::path::{Path, PathBuf};
use wusel_formats_s1::{Game, Language, content::Building, game::SOUNDS, sound::Music};

const MIDI: &[u8] = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x04\0\xFF\x2F\0";

/// An archive in which only the sawmill's entry is filled, with this colour.
fn archive(color: u8) -> Vec<u8> {
    let (count, entry) = (4000u32, Building::Sawmill.picture());
    let picture = [1, 0, 1, 0, 1, 0, 0xFF, 0xFF, 0, 0, 0, 1, color];
    let start = 8 + count * 8;
    let mut f = (start + picture.len() as u32).to_le_bytes().to_vec();
    f.extend(count.to_le_bytes());
    f.resize(start as usize, 0);
    f[entry * 8..entry * 8 + 4].copy_from_slice(&(picture.len() as u32).to_le_bytes());
    f[entry * 8 + 4..entry * 8 + 8].copy_from_slice(&start.to_le_bytes());
    f.extend(picture);
    f
}

fn build(name: &str) -> (PathBuf, Vec<PathBuf>) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    let mut files = vec![
        // small and capital letters as they come
        ("LOCA/spad.pa".to_owned(), archive(1)),
        ("LOCA/SPAE.PA".to_owned(), archive(2)),
        ("LOCA/SPAF.PA".to_owned(), archive(3)),
        ("LOCA/GER.TXT".to_owned(), b"TEXT1=\"JA\"\r\n".to_vec()),
        ("LOCA/eng.txt".to_owned(), b"TEXT1=\"YES\"\r\n".to_vec()),
        ("LOCA/fre.txt".to_owned(), b"TEXT1=\"OUI\"\r\n".to_vec()),
    ];
    files.extend(SOUNDS.map(|n| (format!("snd/{n:02}.snd"), vec![128, n as u8])));
    files.extend(Music::ALL.map(|m| (m.file().to_owned(), MIDI.to_vec())));
    for folder in ["LOCA", "snd"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    let paths = files.iter().map(|(name, _)| root.join(name)).collect::<Vec<_>>();
    for (path, (_, data)) in paths.iter().zip(files) {
        fs::write(path, data).unwrap();
    }
    (root, paths)
}

#[test]
fn reads_everything() {
    let (root, _) = build("complete");
    let game = Game::open(&root).unwrap();
    for (language, color, text) in
        [(Language::German, 1, "JA"), (Language::English, 2, "YES"), (Language::French, 3, "OUI")]
    {
        let archive = game.archive(language).unwrap();
        let picture = archive.picture(Building::Sawmill.picture()).unwrap();
        assert_eq!((picture.x, &picture.pixels[..]), (-1, &[Some(color)][..]));
        assert!(archive.picture(Building::Castle.picture()).is_err());
        assert_eq!(game.texts(language).unwrap().get("TEXT1"), Some(text));
    }
    assert_eq!(game.sound(88).unwrap().samples, [128, 88]);
    assert!(game.sound(3).is_err());
    assert_eq!(game.music(Music::Game).unwrap(), MIDI);
    assert!(game.saves().unwrap().iter().all(Option::is_none));
    assert!(game.save(0).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn names_every_missing_or_damaged_file() {
    let (root, paths) = build("incomplete");
    for path in paths {
        let hidden = path.with_extension("hidden");
        fs::rename(&path, &hidden).unwrap();
        let error = Game::open(&root).unwrap_err().to_string().to_lowercase();
        let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(error.contains(&name) && error.contains("missing"), "{name}: {error}");
        fs::rename(&hidden, &path).unwrap();
    }
    let game = Game::open(&root).unwrap();
    fs::write(root.join("LOCA/SPAE.PA"), &archive(2)[..20_000]).unwrap();
    fs::write(root.join("snd/music_1.midi"), &MIDI[..20]).unwrap();
    let error = game.archive(Language::English).unwrap_err().to_string();
    assert!(error.contains("loca/SPAE.PA"), "{error}");
    assert!(game.music(Music::Game).is_err());
    fs::remove_dir_all(root).unwrap();
}
