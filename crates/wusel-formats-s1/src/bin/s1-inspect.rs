// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks into the data files of The Settlers I.

use std::error::Error;
use std::path::{Path, PathBuf};
use wusel_formats_s1::{
    Archive, Game, Image, Language, Map, Picture,
    archive::{Kind, kind},
    content::{SETTLER_SHADOW, palette},
    game::SOUNDS,
    ground,
    map::Size,
    mission,
    palette::PLAYER_BASES,
    settler,
    sound::Music,
};

const USAGE: &str = "\
usage: s1-inspect <game folder> <command> [--language de|en|fr] [--player 0-3]

  list                                 entries of the archive
  export <folder> [<first> [<last>]]   pictures as PNG
  settler <look> <animation> <out.png> all phases of an animation (look: hexadecimal)
  map <world> <out.png>                a world, one pixel per cell
  land <world> <column> <row> <width> <height> <out.png>
                                       a piece of a world as the game draws it
  sounds <folder>                      sounds as WAV, music as MIDI
  texts                                texts of the language
  save <0-9>                           summary of a saved game

A world is a number of 16 digits with its size, like 8667715887436237/3, or the
password of a mission.";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut language = Language::English;
    let mut player = 0;
    let mut words = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--language" => language = Language::from_code(&args.next().ok_or(USAGE)?),
            "--player" => player = args.next().ok_or(USAGE)?.parse()?,
            _ => words.push(a),
        }
    }
    if player >= PLAYER_BASES.len() {
        return Err(USAGE.into());
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let [folder, command @ ..] = &words[..] else { return Err(USAGE.into()) };
    let game = Game::open(Path::new(folder))?;
    match command {
        ["list"] => list(&game.archive(language)?),
        ["export", folder, range @ ..] => {
            let (first, last) = match range {
                [] => (1, usize::MAX),
                [one] => (one.parse()?, one.parse()?),
                [first, last] => (first.parse()?, last.parse()?),
                _ => return Err(USAGE.into()),
            };
            export(&game.archive(language)?, Path::new(folder), first..=last, player)
        }
        ["settler", look, animation, out] => {
            let look = settler::Look::from_str_radix(look, 16)?;
            phases(&game.archive(language)?, look, animation.parse()?, player, Path::new(out))
        }
        ["map", world, out] => {
            let picture = ground::small_map(&world_of(world)?)?;
            save_picture(&game.archive(language)?, &picture, palette::GAME, Path::new(out))
        }
        ["land", world, column, row, width, height, out] => {
            let archive = game.archive(language)?;
            let corner = ground::pixel(column.parse()?, row.parse()?, 0);
            let size = (width.parse()?, height.parse()?);
            let picture = ground::draw(&archive, &world_of(world)?, corner, size)?;
            save_picture(&archive, &picture, palette::GAME, Path::new(out))
        }
        ["sounds", folder] => sounds(&game, Path::new(folder)),
        ["texts"] => {
            for (name, text) in game.texts(language)?.by_name {
                println!("{name:20} {text}");
            }
            Ok(())
        }
        ["save", slot] => summary(&game, slot.parse()?),
        _ => Err(USAGE.into()),
    }
}

fn world_of(text: &str) -> Result<Map> {
    if let Some(m) = mission::by_password(text) {
        return Ok(Map::generate(m.map, Size::MISSION));
    }
    let (number, size) = text.split_once('/').ok_or("not a password, and no size given")?;
    Ok(Map::generate(number.parse()?, Size::new(size.parse()?)?))
}

fn list(archive: &Archive) -> Result<()> {
    for n in archive.numbers() {
        let size = archive.entry(n).map_or(0, <[u8]>::len);
        match kind(n) {
            Some(Kind::Picture(_)) => {
                let p = archive.picture(n)?;
                println!("{n:5} {:?} {}x{} at {},{}", p.kind, p.width, p.height, p.x, p.y);
            }
            Some(other) => println!("{n:5} {other:?} {size} bytes"),
            None => println!("{n:5} unknown, {size} bytes"),
        }
    }
    Ok(())
}

fn export(
    archive: &Archive,
    folder: &Path,
    range: std::ops::RangeInclusive<usize>,
    player: usize,
) -> Result<()> {
    std::fs::create_dir_all(folder)?;
    let mut count = 0;
    for n in archive.numbers().filter(|n| range.contains(n)) {
        if !matches!(kind(n), Some(Kind::Picture(_))) {
            continue;
        }
        let mut picture = archive.picture(n)?;
        if settler::is_body(n) {
            picture = picture.recolored(PLAYER_BASES[player]);
        }
        if picture.pixels.is_empty() {
            continue; // PNG knows no empty pictures
        }
        save_picture(archive, &picture, palette::of(n), &folder.join(format!("{n:04}.png")))?;
        count += 1;
    }
    println!("{count} pictures");
    Ok(())
}

fn save_picture(archive: &Archive, picture: &Picture, palette: usize, out: &Path) -> Result<()> {
    write_png(&picture.rgba(&archive.palette(palette)?), out)
}

fn write_png(image: &Image, out: &Path) -> Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(out)?);
    let mut enc = png::Encoder::new(file, image.width, image.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&image.rgba)?;
    Ok(())
}

/// All phases of an animation side by side, the first one shown first. The
/// settler moves only half as far as in the game, to stay in the own field.
fn phases(
    archive: &Archive,
    look: settler::Look,
    animation: usize,
    player: usize,
    out: &Path,
) -> Result<()> {
    const CELL: i32 = 48;
    const COLUMNS: usize = 16;
    let animations = archive.animations()?;
    let sequence = animations.sequences.get(animation).ok_or("no such animation")?;
    let rows = sequence.len().div_ceil(COLUMNS).max(1);
    let height = u16::try_from(CELL as usize * rows)?;
    let mut sheet = Picture::empty((CELL as usize * COLUMNS) as u16, height)?;
    sheet.pixels.fill(Some(23)); // grass, so that shadows show
    let shadow = archive.picture(SETTLER_SHADOW)?;
    for (i, phase) in sequence.iter().rev().enumerate() {
        let x = (i % COLUMNS) as i32 * CELL + CELL / 2 + phase.x as i32 / 2;
        let y = (i / COLUMNS) as i32 * CELL + CELL * 3 / 4 + phase.y as i32 / 2;
        let parts = settler::parts(look, phase.frame).ok_or("the look has no such frame")?;
        sheet.draw(&shadow, x, y);
        sheet.draw(&settler::figure(archive, parts, player)?, x, y);
    }
    save_picture(archive, &sheet, palette::GAME, out)
}

fn sounds(game: &Game, folder: &Path) -> Result<()> {
    std::fs::create_dir_all(folder)?;
    for n in SOUNDS {
        std::fs::write(folder.join(format!("{n:02}.wav")), game.sound(n)?.to_wav())?;
    }
    for music in Music::ALL {
        let name: PathBuf = format!("{music:?}.mid").into();
        std::fs::write(folder.join(name), game.music(music)?)?;
    }
    Ok(())
}

fn summary(game: &Game, slot: usize) -> Result<()> {
    let name = game.saves()?.get(slot).cloned().flatten();
    let save = game.save(slot)?;
    println!("{} after {} minutes", name.unwrap_or_default(), save.time / 6000);
    println!("world {}/{}", save.map_number, save.map.size.number());
    for (i, (party, player)) in save.parties.iter().zip(&save.players).enumerate() {
        if player.plays {
            let houses = save.buildings.iter().flatten().filter(|b| b.player as usize == i);
            let (done, all) = houses.fold((0, 0), |(d, a), b| (d + b.finished as u32, a + 1));
            println!("player {i}: {party:?}, {done} of {all} buildings finished");
        }
    }
    let count = |n: usize, what| println!("{n} {what}");
    count(save.settlers.iter().flatten().count(), "settlers");
    count(save.flags.iter().flatten().count(), "flags");
    count(save.stocks.iter().flatten().count(), "stocks");
    let fresh = Map::generate(save.map_number, save.map.size);
    let changed = fresh.cells.iter().zip(&save.map.cells).filter(|(a, b)| a != b).count();
    println!("{changed} of {} cells changed since the start", fresh.cells.len());
    Ok(())
}
