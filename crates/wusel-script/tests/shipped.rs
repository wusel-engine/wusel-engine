//! Every shipped script parses: `Script/**/*.txt` and the chunk-16 script
//! of every map (needs the game data; skipped without it).

use wusel_formats::{install, map::MapFile};
use std::path::{Path, PathBuf};

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, ext, out);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
            out.push(p);
        }
    }
}

#[test]
fn all_script_files_parse() {
    let Some(d) = install::find() else {
        eprintln!("no game data; skipped");
        return;
    };
    let mut files = Vec::new();
    walk(&d.join("Script"), "txt", &mut files);
    assert!(files.len() > 100, "found {} scripts", files.len());
    let mut bad = Vec::new();
    for f in &files {
        let src = std::fs::read(f).unwrap();
        if let Err(e) = wusel_script::parser::parse(&src) {
            bad.push(format!("{}:{}: {}", f.display(), e.line, e.msg));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn all_map_scripts_parse() {
    let Some(d) = install::find() else {
        eprintln!("no game data; skipped");
        return;
    };
    let mut maps = Vec::new();
    walk(&d.join("Map"), "map", &mut maps);
    walk(&d.join("Map"), "edm", &mut maps);
    let mut with_script = 0;
    let mut bad = Vec::new();
    for m in &maps {
        let Ok(mf) = MapFile::open(m) else { continue };
        let Some(c) = mf.chunk(16) else { continue };
        let Ok(mut src) = mf.unpack(c) else { continue };
        if let Some(z) = src.iter().position(|&b| b == 0) {
            src.truncate(z);
        }
        let trimmed = String::from_utf8_lossy(&src).trim().to_string();
        if src.len() < 4 || (trimmed.starts_with('$') && trimmed.ends_with('$')) {
            continue; // no script, or a redirect to Script\<dir>\
        }
        with_script += 1;
        if let Err(e) = wusel_script::parser::parse(&src) {
            bad.push(format!("{}:{}: {}", m.display(), e.line, e.msg));
        }
    }
    eprintln!(
        "{} maps, {} with a chunk-16 script",
        maps.len(),
        with_script
    );
    assert!(with_script > 50);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
