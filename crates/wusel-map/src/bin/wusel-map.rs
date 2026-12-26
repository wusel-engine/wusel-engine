// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks at map files, checks them, converts them and draws pictures.

use std::path::Path;
use std::process::ExitCode;
use wusel_map::check::{self, Severity};
use wusel_map::doc::{Document, Layer, ThingKind};
use wusel_map::fair::{self, Good};
use wusel_map::file;
use wusel_map::formats::{self, Format};
use wusel_map::land::Lands;
use wusel_map::picture::{self, Layout};
use wusel_map::repeat::{self, Repeat};
use wusel_map::{Error, Result};

const HELP: &str = "\
usage: wusel-map <command> <map> [...]

  info <map>...                    what is on the map
  check <map>...                   errors, warnings and fairness
  convert <map> <new file>         .wuselmap or that of its game (.map, .edm,
                                   .swd, .wld, .wmf)
          [--lossy]                even if something gets lost
  picture <map> <new .png>         the whole map from above
          [--side <points>]        length of the longer side, 512 if not given
          [--slanted]              as in the game instead of as a square
  repeat <map> <new .png or map> <2x2>   the map several times side by side
          [--mirrored]             every other one as a mirror image (Settlers II)
          [--side <points>] [--slanted]   for a picture

Maps of Settlers II, III and IV, of Widelands and of the editor can be read, and the worlds of
Settlers I by their number: 8667715887436237-3.s1world.";

fn main() -> ExitCode {
    let mut args: Vec<String> = Vec::new();
    for a in std::env::args_os().skip(1) {
        match a.into_string() {
            Ok(a) => args.push(a),
            Err(_) => {
                eprintln!("the file name cannot be read as text");
                return ExitCode::FAILURE;
            }
        }
    }
    match run(&args) {
        Ok(good) if good => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<bool> {
    let usage = || Error::Invalid(HELP.into());
    let (command, rest) = args.split_first().ok_or_else(usage)?;
    let files: Vec<&String> = rest.iter().filter(|a| !a.starts_with("--")).collect();
    match (command.as_str(), files.as_slice()) {
        ("info" | "check", [_, ..]) => {
            let mut good = true;
            for f in &files {
                if files.len() > 1 {
                    println!("{f}");
                }
                let result = if command == "info" { info(Path::new(f)).map(|()| true) } else { problems(Path::new(f)) };
                match result {
                    Ok(g) => good &= g,
                    Err(e) => {
                        eprintln!("{f}: {e}");
                        good = false;
                    }
                }
            }
            Ok(good)
        }
        ("convert", [from, to]) => {
            convert(Path::new(from), Path::new(to), rest.iter().any(|a| a == "--lossy")).map(|()| true)
        }
        ("picture", [from, to, side @ ..]) if side.len() < 2 => {
            let wanted = side.first().map_or(Some(512), |s| s.parse().ok());
            let side = wanted.filter(|s| (16..=8192).contains(s));
            let side = side.ok_or_else(|| Error::Invalid("the side must be 16 to 8192 points".into()))?;
            let layout = if rest.iter().any(|a| a == "--slanted") { Layout::Slanted } else { Layout::Square };
            let doc = formats::open(Path::new(from))?;
            std::fs::write(to, picture::render(&doc, side, layout).png()?)?;
            Ok(true)
        }
        ("repeat", [from, to, times, side @ ..]) if side.len() < 2 => {
            let (across, down) = times.split_once('x').and_then(|(a, d)| Some((a.parse().ok()?, d.parse().ok()?))).ok_or_else(usage)?;
            let repeat = Repeat { mirrored: rest.iter().any(|a| a == "--mirrored"), ..Repeat::new(across, down) };
            let doc = formats::open(Path::new(from))?;
            let begun = std::time::Instant::now();
            let new = repeat::document(&doc, repeat)?;
            let (w, h) = new.doc.size();
            let players = new.doc.info().players.iter().filter(|p| p.start.is_some()).count();
            println!("{w}×{h}, {players} starts, {:?}, {} ms", new.joined, begun.elapsed().as_millis());
            if to.ends_with(".png") {
                let side = side.first().map_or(Ok(1024), |s| s.parse()).map_err(|_| usage())?;
                let layout = if rest.iter().any(|a| a == "--slanted") { Layout::Slanted } else { Layout::Square };
                std::fs::write(to, picture::render(&new.doc, side, layout).png()?)?;
            } else {
                std::fs::write(to, formats::for_playing(&new.doc)?)?;
            }
            Ok(true)
        }
        _ => Err(usage()),
    }
}

fn info(path: &Path) -> Result<()> {
    let doc = formats::open(path)?;
    let (w, h) = doc.size();
    let i = doc.info();
    println!("game      {}, landscape {}", doc.ground().prefix(), doc.landscape());
    println!("size      {w}×{h}");
    if !i.title.is_empty() || !i.author.is_empty() {
        println!("title     {} ({})", i.title, i.author);
    }
    let needed: Vec<&str> = doc.games_needed().iter().map(|g| g.prefix()).collect();
    println!("needs     {}", needed.join(", "));
    println!("kind      {:?}, start goods {:?}, {} choices of teams", i.mode, i.start_goods, i.setups.len());
    for (n, p) in i.players.iter().enumerate() {
        let start = p.start.map_or("no start".to_owned(), |(x, y)| format!("start {x},{y}"));
        println!("player {:<2} {start} {} {}", n + 1, p.tribe, p.name);
    }
    let objects = doc.layer(Layer::Object).iter().filter(|&&o| o != 0).count();
    let count = |k| doc.things().iter().filter(|t| t.kind == k).count();
    println!(
        "on it     {objects} natural objects, {} buildings, {} settlers, {} vehicles, {} piles of goods, {} animals",
        count(ThingKind::Building),
        count(ThingKind::Settler),
        count(ThingKind::Vehicle),
        count(ThingKind::Goods),
        count(ThingKind::Animal)
    );
    let lands = Lands::of(&doc);
    println!("land      {} parts, the largest has {} points", lands.sizes.len(), lands.sizes.first().unwrap_or(&0));
    println!("texts     {}, script {}", i.texts.len(), i.script.as_ref().map_or("none", |s| &s.language));
    Ok(())
}

fn problems(path: &Path) -> Result<bool> {
    let doc = formats::open(path)?;
    let list = check::check(&doc);
    for p in &list {
        let kind = if p.severity == Severity::Error { "error  " } else { "warning" };
        let place = p.places.first().map_or(String::new(), |(x, y)| format!(" (at {x},{y})"));
        let fix = if p.fix.is_some() { " [can be repaired]" } else { "" };
        println!("{kind} {p}{place}{fix}");
    }
    if let Some(f) = fair::fairness(&doc) {
        println!("fairness {} of 100", f.score);
        for s in f.starts {
            let goods = Good::ALL.iter().zip(s.goods).map(|(g, n)| format!("{g:?} {n}"));
            println!("  player {:<2} {:>3}: {}", s.player + 1, s.score, goods.collect::<Vec<_>>().join(", "));
        }
    }
    Ok(check::is_playable(&list))
}

fn convert(from: &Path, to: &Path, lossy: bool) -> Result<()> {
    let doc: Document = formats::open(from)?;
    let ending = to.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let format = match ending.as_str() {
        file::EXTENSION => Format::Own,
        "map" | "edm" => Format::for_game(doc.ground()).filter(|f| *f != Format::S2).unwrap_or(Format::S4),
        "swd" | "wld" => Format::S2,
        "wmf" => Format::Widelands,
        _ => return Err(Error::Invalid(format!("unknown kind of file: .{ending}"))),
    };
    let lost = formats::losses(&doc, format);
    for l in &lost {
        eprintln!("lost: {l}");
    }
    if !lost.is_empty() && !lossy {
        return Err(Error::Invalid("nothing written; --lossy writes it all the same".into()));
    }
    file::save_bytes(&formats::write(&doc, format)?, to)
}
