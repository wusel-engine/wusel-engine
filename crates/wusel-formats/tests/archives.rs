//! The archives of the Gold Edition are unpacked once, also when many threads
//! and several programs want them at the same moment (the first start does).

use std::path::{Path, PathBuf};
use std::process::Command;
use wusel_formats::install::{prepare_archives, resolve};

const FILES: usize = 300;

fn content(n: usize) -> Vec<u8> {
    format!("file {n} ").repeat(400 + n).into_bytes()
}

/// An archive as `libarchive.rs` describes it, with nothing of the game in it.
fn archive(folder: &str) -> Vec<u8> {
    let (mut data, mut entries) = (Vec::new(), Vec::new());
    for n in 0..FILES {
        let c = content(n);
        let numbers = [data.len() as u32, c.len() as u32, c.len() as u32, 0, 0, 0];
        entries.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
        data.extend(c);
    }
    let paths = format!("{folder}\0");
    let names: String = (0..FILES).map(|n| format!("File{n}.TXT\0")).collect();
    let head = data.len() as u32;
    let numbers = [0, 0, paths.len() as u32, 1, names.len() as u32, FILES as u32];
    data.extend(numbers.iter().flat_map(|n: &u32| n.to_le_bytes()));
    data.extend(paths.bytes().chain(names.bytes()));
    data.extend(entries);
    data.extend(head.to_le_bytes());
    data
}

fn all_there(root: &Path) {
    for (folder, n) in ["Txt", "Gfx"].iter().flat_map(|f| (0..FILES).map(move |n| (f, n))) {
        let file = resolve(&root.join(folder).join(format!("File{n}.txt")));
        let read = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert_eq!(read, content(n), "{}", file.display());
    }
}

fn many_threads(root: &Path) {
    std::thread::scope(|s| {
        for _ in 0..12 {
            s.spawn(|| {
                prepare_archives(root);
                all_there(root);
            });
        }
    });
}

/// Whoever loads the rules from a folder gets what is in its archives, without opening them first.
/// (The program of `rules_open_them`.)
#[test]
fn one_that_loads() {
    if let Some(root) = std::env::var_os("WUSEL_TEST_GOLD_RULES").map(PathBuf::from) {
        // (there are no rules in this one)
        assert!(wusel_formats::gamedata::GameData::load(&root.join("GameData"), false).is_err());
        all_there(&root);
    }
}

#[test]
fn rules_open_them() {
    let base = std::env::temp_dir().join(format!("wusel-gold-rules-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("game");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("game.lib"), archive("Txt")).unwrap();
    std::fs::write(root.join("Gfx.lib"), archive("Gfx")).unwrap();
    let one = module_path!().split_once("::").map_or("one_that_loads".into(), |(_, m)| format!("{m}::one_that_loads"));
    let mut c = Command::new(std::env::current_exe().unwrap());
    let out = c.args(["--exact", &one]).env("WUSEL_TEST_GOLD_RULES", &root).env("WUSEL_HOME", base.join("home")).output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && said.contains("1 passed"), "{said}{}", String::from_utf8_lossy(&out.stderr));
    // nothing is written into the folder of the game
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
    std::fs::remove_dir_all(&base).unwrap();
}

/// One of the programs of `once_for_all`.
#[test]
fn one_program() {
    if let Some(root) = std::env::var_os("WUSEL_TEST_GOLD") {
        many_threads(&PathBuf::from(root));
    }
}

#[test]
fn once_for_all() {
    // (its name in this program, whether the file is one of its own or a part of it)
    let one = module_path!().split_once("::").map_or("one_program".into(), |(_, m)| format!("{m}::one_program"));
    let base = std::env::temp_dir().join(format!("wusel-gold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for round in 0..10 {
        let (root, home) = (base.join(format!("game{round}")), base.join(format!("home{round}")));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("game.lib"), archive("Txt")).unwrap();
        std::fs::write(root.join("Gfx.lib"), archive("Gfx")).unwrap();
        let program = || {
            // (this very program, also when a newer one has been built in its place)
            let me = if cfg!(target_os = "linux") { "/proc/self/exe".into() } else { std::env::current_exe().unwrap() };
            let mut c = Command::new(me);
            c.args(["--exact", &one]).env("WUSEL_TEST_GOLD", &root).env("WUSEL_HOME", &home);
            c.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap()
        };
        let programs: Vec<_> = (0..4).map(|_| program()).collect();
        for p in programs {
            let out = p.wait_with_output().unwrap();
            let said = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success() && said.contains("1 passed"), "{said}{}", String::from_utf8_lossy(&out.stderr));
        }
        // nothing is left but the one folder
        let left: Vec<_> = std::fs::read_dir(home.join("cache/archives")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "{left:?}");
    }
    std::fs::remove_dir_all(&base).unwrap();
}
