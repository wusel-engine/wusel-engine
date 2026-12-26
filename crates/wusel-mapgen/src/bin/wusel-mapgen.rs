// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes random maps on the command line, and measures maps.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;
use wusel_map::doc::{Document, Game};
use wusel_map::formats::{self, Format};
use wusel_mapgen::measure::measure;
use wusel_mapgen::settings::{Kind, about};
use wusel_mapgen::{Generator, Good, Recipe, presets, sum, words};

const HELP: &str = "\
wusel-mapgen new [options] [setting=value …]   make a map
    --game s1|s2|s3|s4|wl  the game (s4)
    --preset <id>        begin with a preset
    --recipe <file>      begin with a recipe: a file, or a text with a code
    --seed <words>       the seed; without it a new one is made up
    --surprise           change everything that is not locked
    --lock <id,id…>      settings \"--surprise\" leaves alone
    --out <file>         write the map: .map, .swd, .wuselmap, .wmf, or .json
                         for the recipe
    --picture <png>      write a picture (--side <pixels>, --slanted, --ores)
    --quick              only the picture, as fast as possible
wusel-mapgen settings [s1|s2|s3|s4|wl]         all settings with their limits
wusel-mapgen presets                           all presets
wusel-mapgen code <file or text>               show what a code says
wusel-mapgen measure <map> …                   count what is on maps
";

type Failure = Box<dyn std::error::Error>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or(&[]);
    let done = match args.first().map(String::as_str) {
        Some("new") => new(rest),
        Some("settings") => settings(rest.first().map_or("s4", String::as_str)),
        Some("presets") => {
            for p in presets::presets() {
                println!("{:16} {}: {}", p.id, p.name, p.text);
            }
            Ok(())
        }
        Some("code") => code(&rest.join(" ")),
        Some("measure") => measure_all(rest),
        _ => {
            print!("{HELP}");
            Ok(())
        }
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn read_recipe(text: &str) -> Result<Recipe, Failure> {
    let text = std::fs::read_to_string(text).unwrap_or_else(|_| text.to_owned());
    let (recipe, notes) = Recipe::from_text(&text)?;
    notes.iter().for_each(|n| eprintln!("{n}"));
    Ok(recipe)
}

fn new(args: &[String]) -> Result<(), Failure> {
    let mut options: BTreeMap<&str, &str> = BTreeMap::new();
    let mut changes = Vec::new();
    let mut args = args.iter().map(String::as_str);
    while let Some(a) = args.next() {
        match a {
            "--surprise" | "--slanted" | "--ores" | "--quick" => {
                options.insert(a, "");
            }
            "--game" | "--preset" | "--recipe" | "--seed" | "--lock" | "--out" | "--picture" | "--side" => {
                options.insert(a, args.next().ok_or_else(|| format!("{a} needs a value"))?);
            }
            _ if a.starts_with("--") => return Err(format!("unknown option {a}").into()),
            _ => changes.push(a.split_once('=').ok_or_else(|| format!("\"{a}\": setting=value is wanted"))?),
        }
    }
    // the only chance that does not come from the recipe
    let chance = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos() as u64;
    let seed = words(chance);
    let seed = options.get("--seed").copied().unwrap_or(&seed);
    let game = options.get("--game").copied().unwrap_or("s4");
    let game = Game::from_prefix(game).ok_or("no such game")?;
    let mut recipe = match (options.get("--recipe"), options.get("--preset")) {
        (Some(r), _) => read_recipe(r)?,
        (None, Some(id)) => {
            let p = presets::presets().iter().find(|p| p.id == *id).ok_or("no such preset")?;
            p.recipe(game, seed)
        }
        _ => Recipe::new(game, seed),
    };
    for id in options.get("--lock").iter().flat_map(|l| l.split(',')) {
        recipe.lock(id, true);
    }
    if options.contains_key("--surprise") {
        recipe.surprise(chance);
    }
    if options.contains_key("--seed") {
        recipe.seed = seed.to_owned();
    }
    for (id, value) in changes {
        recipe.set_text(id, value)?;
    }

    let side = options.get("--side").map_or(Ok(400), |s| s.parse())?;
    let (slanted, ores) = (options.contains_key("--slanted"), options.contains_key("--ores"));
    let begin = Instant::now();
    if options.contains_key("--quick") {
        let p = wusel_mapgen::preview(&recipe, side, slanted, ores)?;
        eprintln!("{} ms", begin.elapsed().as_millis());
        if let Some(file) = options.get("--picture") {
            std::fs::write(file, p.with_starts().png()?)?;
        }
        return Ok(());
    }
    let mut g = Generator::new(&recipe)?;
    loop {
        let (done, all, text) = g.progress();
        let at = Instant::now();
        let more = g.step();
        eprintln!("{:2}/{all} {text}: {} ms", done + 1, at.elapsed().as_millis());
        if !more {
            break;
        }
    }
    let picture = options.get("--picture").map(|f| (f, g.preview(side, slanted, ores)));
    let map = g.finish()?;
    eprintln!("done after {} ms", begin.elapsed().as_millis());
    if let Some((file, p)) = picture {
        std::fs::write(file, p.with_starts().png()?)?;
    }
    println!("{}: {} players, sum {:016x}", recipe.name(), map.report.goods.len(), sum(&map.doc));
    map.notes.iter().for_each(|n| println!("  {n}"));
    print!("{:10}", "");
    (0..map.report.goods.len()).for_each(|p| print!("{:>8}", p + 1));
    println!("    differ");
    for good in Good::ALL {
        if let Some(d) = map.report.difference_of(good) {
            print!("{:10}", good.name());
            map.report.goods.iter().for_each(|g| print!("{:>8}", g[good as usize]));
            println!("{d:8} %");
        }
    }
    let problems = wusel_map::check::check(&map.doc);
    problems.iter().for_each(|p| println!("{:?}: {p}", p.severity));
    if let Some(file) = options.get("--out").map(PathBuf::from) {
        let data = match file.extension().and_then(|e| e.to_str()) {
            Some("json") => recipe.to_text().into_bytes(),
            Some("wmap" | "wuselmap") => formats::write(&map.doc, Format::Own)?,
            _ => formats::write(&map.doc, Format::for_game(map.doc.ground()).ok_or("no such format")?)?,
        };
        std::fs::write(&file, data)?;
    }
    println!("{}", recipe.code(env!("CARGO_PKG_VERSION")));
    Ok(())
}

fn settings(game: &str) -> Result<(), Failure> {
    let game = Game::from_prefix(game).ok_or("no such game")?;
    let mut group = None;
    for s in about(game) {
        if group != Some(s.group) {
            group = Some(s.group);
            println!("[{}]", s.group.name());
        }
        let limits = match &s.kind {
            Kind::Choice { options, .. } => options.iter().map(|o| o.0).collect::<Vec<_>>().join(", "),
            Kind::Amount { min, max, .. } => format!("{min} to {max}"),
            Kind::Switch => "yes, no".into(),
        };
        println!("  {} = {}  ({}: {limits})", s.id, s.default, s.text);
    }
    Ok(())
}

fn code(text: &str) -> Result<(), Failure> {
    let recipe = read_recipe(text)?;
    print!("{}", recipe.to_text());
    println!("{}", recipe.code(env!("CARGO_PKG_VERSION")));
    Ok(())
}

/// Values of many maps side by side: of all maps the value a share of them
/// stays below.
fn measure_all(files: &[String]) -> Result<(), Failure> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let all = std::sync::Mutex::new(BTreeMap::<&'static str, Vec<i64>>::new());
    let one = |file: &String| match formats::open(file.as_ref()) {
        Ok(doc) => {
            let doc: Document = doc;
            for (k, v) in measure(&doc) {
                all.lock().unwrap_or_else(|e| e.into_inner()).entry(k).or_default().push(v);
            }
        }
        Err(e) => eprintln!("{file}: {e}"),
    };
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(f) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    one(f);
                }
            });
        }
    });
    println!("{:22}{:>8}{:>8}{:>8}{:>8}{:>8}", "of 100 maps below", 5, 25, 50, 75, 95);
    for (name, mut v) in all.into_inner().unwrap_or_else(|e| e.into_inner()) {
        v.sort_unstable();
        print!("{name:22}");
        for p in [5, 25, 50, 75, 95] {
            print!("{:>8}", v[(v.len() - 1) * p / 100]);
        }
        println!();
    }
    Ok(())
}
