// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws sketches the way a person would, makes maps from them and puts both
//! side by side, to look at and to measure:
//!
//! `cargo run --release --example sketches -- <folder> [game=s2] [name …] [close=loose] [size=1024] [seeds=3] [set:water=70]`

mod sheets;

use sheets::{Pen, SHEETS};
use std::path::Path;
use std::time::Instant;
use wusel_map::doc::Game;
use wusel_map::picture::Picture;
use wusel_mapgen::sketch::{CELL, Close, Sketch};
use wusel_mapgen::{Generator, Preview, Recipe, settings};

/// The sheet as it looks in the editor.
fn draw(sketch: &Sketch, game: Game, side: usize) -> Picture {
    let grid = sketch.grid(game);
    let (w, h) = sketch.size();
    let lean = game.has_rings();
    let full = i32::from(w) * CELL + if lean { i32::from(h) * CELL / 2 } else { 0 };
    let height = side * usize::from(h) * 222 / (full as usize);
    let mut rgb = vec![24u8; side * height * 3];
    for y in 0..height {
        for x in 0..side {
            let at = (x as i32 * full / side as i32 - if lean { i32::from(h) * CELL / 2 } else { 0 }, y as i32 * full / side as i32);
            let is_off = !lean && (at.0 < 0 || at.0 >= i32::from(w) * CELL);
            if let Some(i) = sketch.cell(&grid, at).filter(|_| !is_off) {
                rgb[(y * side + x) * 3..][..3].copy_from_slice(&sketch.get(i).color());
            }
        }
    }
    // where the flags stand, in the colours the map has for them
    let mut starts: Vec<(usize, usize, u8)> = Vec::new();
    for (_, i) in sketch.starts() {
        let (x, y) = sketch.place(&grid, i);
        // (a sheet without an edge goes on at its other side)
        let x = if lean { x + i32::from(h) * CELL / 2 } else { x.rem_euclid(full) } as usize;
        starts.push((x * side / full as usize, y.max(0) as usize * side / full as usize, 0));
    }
    Preview { picture: Picture { width: side, height, rgb }, starts }.with_starts()
}

/// As large as the sheet beside it.
fn fit(p: Picture, width: usize, height: usize) -> Picture {
    let at = |x: usize, y: usize| (y * p.height / height * p.width + x * p.width / width) * 3;
    let rgb = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).flat_map(|(x, y)| [0, 1, 2].map(|k| p.rgb[at(x, y) + k])).collect();
    Picture { width, height, rgb }
}

fn beside(list: &[Picture]) -> Picture {
    let gap = 8;
    let height = list.iter().map(|p| p.height).max().unwrap_or(1);
    let width = list.iter().map(|p| p.width + gap).sum::<usize>();
    let mut rgb = vec![255u8; width * height * 3];
    let mut left = 0;
    for p in list {
        for y in 0..p.height {
            rgb[(y * width + left) * 3..][..p.width * 3].copy_from_slice(&p.rgb[y * p.width * 3..][..p.width * 3]);
        }
        left += p.width + gap;
    }
    Picture { width, height, rgb }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().ok_or("which folder?")?;
    std::fs::create_dir_all(folder)?;
    let value = |key: &str| args.iter().skip(1).find_map(|a| a.strip_prefix(key)?.strip_prefix('='));
    let names: Vec<&String> = args.iter().skip(1).filter(|a| !a.contains('=')).collect();
    let close = value("close").and_then(Close::from_key).unwrap_or_default();
    let seeds: usize = value("seeds").map_or(Ok(1), str::parse)?;
    let side = value("side").map_or(Ok(460), str::parse)?;
    for game in settings::GAMES.into_iter().filter(|g| value("game").is_none_or(|v| v == g.prefix())) {
        for (name, players, how) in SHEETS.iter().filter(|s| names.is_empty() || names.iter().any(|n| *n == s.0)) {
            let mut pictures = Vec::new();
            for n in 0..seeds {
                let mut recipe = Recipe::new(game, &format!("{name} {n}"));
                recipe.set("players", *players)?;
                if let Some(size) = value("size") {
                    recipe.set_text("size", size)?;
                }
                for (id, value) in args.iter().filter_map(|a| a.strip_prefix("set:")?.split_once('=')) {
                    recipe.set_text(id, value)?;
                }
                let mut sketch = Sketch::for_recipe(&recipe);
                sketch.close = close;
                how(&mut Pen { sketch: &mut sketch, game });
                if n == 0 {
                    pictures.push(draw(&sketch, game, side));
                }
                recipe.sketch = Some(sketch);
                let begin = Instant::now();
                let mut g = Generator::new(&recipe)?;
                while g.step() {}
                let (width, height) = (pictures[0].width, pictures[0].height);
                pictures.push(fit(g.preview(side, true, false).with_starts(), width, height));
                let map = g.finish()?;
                let time = begin.elapsed().as_millis();
                let kept: Vec<String> = map.kept.iter().map(|(p, all, good)| format!("{} {}%", p.key(), good * 100 / all.max(&1))).collect();
                let check = wusel_map::check::check(&map.doc);
                let errors = check.iter().filter(|p| p.severity == wusel_map::check::Severity::Error).count();
                println!(
                    "{:3} {name:12} {time:5} ms  code {:4}  differ {:3} (land {:?})  errors {errors} steep {}  {}  {:?}",
                    game.prefix(),
                    recipe.code("0.5.0").len(),
                    map.report.difference,
                    map.report.difference_of(wusel_mapgen::Good::Land).unwrap_or(0),
                    wusel_map::heights::too_steep(&map.doc).len(),
                    kept.join(", "),
                    map.troubles.iter().map(|t| t.what).collect::<Vec<_>>(),
                );
                map.notes.iter().for_each(|n| println!("      {n}"));
            }
            let file = Path::new(folder).join(format!("{}-{name}.png", game.prefix()));
            std::fs::write(file, beside(&pictures).png()?)?;
        }
    }
    Ok(())
}
