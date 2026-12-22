// SPDX-License-Identifier: GPL-3.0-or-later

//! Folders, zip archives and the text files of add-ons and maps.

use std::io::Write;

use flate2::{Compression, Crc, write::DeflateEncoder};
use wusel_formats_wl::Files;
use wusel_formats_wl::files::clean;
use wusel_formats_wl::ini::Ini;

/// An archive like other programs make them, every second file deflated.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (i, (name, bytes)) in files.iter().enumerate() {
        let packed = match i % 2 {
            0 => bytes.to_vec(),
            _ => {
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(bytes).unwrap();
                encoder.finish().unwrap()
            }
        };
        let mut crc = Crc::new();
        crc.update(bytes);
        let at = out.len() as u32;
        // Version, flags, method, time, sums and sizes, length of the name.
        let mut head = vec![20, 0, 0, 0, (i % 2 * 8) as u8, 0, 0, 0, 0, 0];
        head.extend(crc.sum().to_le_bytes());
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((bytes.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(packed);
        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(&head);
        directory.extend([0; 10]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (at, count) = (out.len() as u32, files.len() as u16);
    let size = directory.len() as u32;
    out.extend(directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

#[test]
fn archives() {
    let long = "a line that repeats itself\n".repeat(1000);
    let bytes = zip(&[
        ("elves.wad/addon", b"[global]\n"),
        ("elves.wad/tribes/log/init.lua", long.as_bytes()),
        ("elves.wad/tribes/log/idle_0.png", b"0"),
        ("elves.wad/tribes/log/idle_1.png", b"1"),
        ("elves.wad/tribes/log/idle_3.png", b"3"),
    ]);
    let mut files = Files::new();
    files.mount_zip("addons/elves.wad", bytes.clone()).unwrap();
    // The folder around everything does not count.
    assert_eq!(files.read("addons/elves.wad/addon").unwrap(), b"[global]\n");
    assert_eq!(
        files
            .read_text("addons/elves.wad/tribes/log/init.lua")
            .unwrap(),
        long
    );
    let list = files.list("addons/elves.wad");
    let names: Vec<_> = list.iter().map(|e| (&*e.name, e.folder)).collect();
    assert_eq!(names, [("addon", false), ("tribes", true)]);
    let numbered = files.numbered("addons/elves.wad/tribes/log/idle_?.png");
    assert_eq!(numbered.len(), 2);
    assert!(files.read("addons/elves.wad/nothing").is_err());

    // Damaged archives are errors, or their files are.
    let mut errors = 0;
    for at in 0..bytes.len() {
        for change in [0x00, 0x7f, 0xff] {
            let mut bad = bytes.clone();
            bad[at] = change;
            let mut files = Files::new();
            if files.mount_zip("", bad).is_err() {
                errors += 1;
                continue;
            }
            for entry in files.list("tribes/log") {
                errors += u32::from(files.read(&format!("tribes/log/{}", entry.name)).is_err());
            }
        }
    }
    assert!(errors > 100, "{errors}");
    for end in 0..bytes.len() {
        assert!(
            Files::new().mount_zip("", bytes[..end].to_vec()).is_err(),
            "{end}"
        );
    }
}

#[test]
fn paths_stay_inside() {
    assert_eq!(clean("a/./b//../c").as_deref(), Some("a/c"));
    for path in ["../a", "a/../../b", "a\\b", "C:/a", "a/\0"] {
        assert_eq!(clean(path), None, "{path}");
    }
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tiny/data");
    let mut files = Files::new();
    files.mount("data", &folder).unwrap();
    assert!(files.exists("data/world/init.lua"));
    for path in [
        "data/../../addons/camp.wad/addon",
        "/etc/passwd",
        "data//../../../x",
    ] {
        assert!(!files.exists(path) && files.read(path).is_err(), "{path}");
    }
    // Later folders hide files of earlier ones.
    let other = [("world/init.lua".to_string(), b"new".to_vec())];
    files.mount_memory("data", other.into()).unwrap();
    assert_eq!(files.read("data/world/init.lua").unwrap(), b"new");
    assert!(files.exists("data/world/trees/init.lua"));
}

#[test]
fn text_files() {
    let text = "# made by hand\n[global]\nname=_\"A name\"\ndescr=_ \"with a space\"\n\
        number=\"12\"\nplain = 7 # seven\nempty=\nyes=\"true\"\nno=0\n\n\
        [long]\ntext=_''First line \"\n_\"second line''\nafter=1\n";
    let ini = Ini::parse(text).unwrap();
    let global = ini.section("global").unwrap();
    assert_eq!(global.get("name"), Some("A name"));
    assert_eq!(global.get("descr"), Some("with a space"));
    assert_eq!(
        (global.int("number"), global.int("plain")),
        (Some(12), Some(7))
    );
    assert_eq!(
        (global.flag("yes"), global.flag("no"), global.flag("name")),
        (Some(true), Some(false), None)
    );
    assert_eq!((global.get("empty"), global.get("none")), (Some(""), None));
    let long = ini.section("long").unwrap();
    assert_eq!(long.get("text"), Some("First line second line"));
    assert_eq!(long.int("after"), Some(1));
    for wrong in ["[global", "word", "text=''no end\n\"x\""] {
        assert!(Ini::parse(wrong).is_err(), "{wrong}");
    }
}
