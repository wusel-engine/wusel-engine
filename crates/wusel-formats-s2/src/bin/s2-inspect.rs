// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks into the data files of The Settlers II.

use std::error::Error;
use std::path::{Path, PathBuf};
use wusel_formats_s2::{
    Archive, Image, Item, Map, Palette, Picture,
    bob::Direction,
    content, lbm::Lbm,
    map::{Object, Resource},
    palette::PLAYER_RAMPS,
    resolve,
    script::Script,
    sound::Sound,
    terrain::Textures,
    text,
};

const USAGE: &str = "\
usage: s2-inspect <command> [--palette <file>] [--player 0-7]

  list <file>                          entries of an archive (LST, DAT, IDX, BOB, FNT)
  png <file> <entry> <out.png>         a picture by number or name (LBM: any entry)
  figure <bob> <set> <dir> <step> <out.png>
                                       a settler with overlay; add 'fat' for the fat body
  terrain <map> <out.png>              the textures of a map's terrains
  map <file>                           summary of a map (SWD, WLD)
  script <file>                        commands of a map script (RTX)
  text <file>                          texts (ENG, GER and so on)
  sound <file> <entry> <out>           a sound as WAV or standard MIDI

The palette is that of the game (GFX/PALETTE/PAL5.BBM) unless one is given.
The game folder is looked for above the file and in WUSEL_DATA_S2.";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Options {
    palette: Option<PathBuf>,
    player: Option<usize>,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut opt = Options { palette: None, player: None };
    let mut words = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--palette" => opt.palette = Some(args.next().ok_or(USAGE)?.into()),
            "--player" => {
                let n: usize = args.next().ok_or(USAGE)?.parse()?;
                if n >= PLAYER_RAMPS {
                    return Err(USAGE.into());
                }
                opt.player = Some(n);
            }
            _ => words.push(a),
        }
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["list", file] => list(Path::new(file)),
        ["png", file, entry, out] => png(Path::new(file), entry, Path::new(out), &opt),
        ["figure", file, set, dir, step, out] => {
            figure(Path::new(file), [set, dir, step], false, Path::new(out), &opt)
        }
        ["figure", file, set, dir, step, out, "fat"] => {
            figure(Path::new(file), [set, dir, step], true, Path::new(out), &opt)
        }
        ["terrain", file, out] => terrain(Path::new(file), Path::new(out)),
        ["map", file] => map(Path::new(file)),
        ["script", file] => {
            for c in Script::open(Path::new(file))?.commands {
                println!("{:4} {:20} {} {:?}", c.line, c.section, c.name, c.args);
            }
            Ok(())
        }
        ["text", file] => {
            for (i, t) in text::open(Path::new(file))?.iter().enumerate() {
                match t {
                    Some(t) => println!("{i:4} {t:?}"),
                    None => println!("{i:4} -"),
                }
            }
            Ok(())
        }
        ["sound", file, entry, out] => sound(Path::new(file), entry, Path::new(out)),
        _ => Err(USAGE.into()),
    }
}

fn describe(p: &Picture) -> String {
    let player = if p.player.is_some() { ", player colours" } else { "" };
    format!(
        "{:?} {}x{} origin {},{}{player}",
        p.kind, p.width, p.height, p.origin_x, p.origin_y
    )
}

fn list(file: &Path) -> Result<()> {
    let archive = Archive::open(file)?;
    println!("{} entries", archive.len());
    for (i, e) in archive.entries.iter().enumerate() {
        let Some(item) = &e.item else { continue };
        let what = match item {
            Item::Picture(p) => describe(p),
            Item::Font(f) => format!(
                "{}x{}, {} characters",
                f.width,
                f.height,
                f.glyphs.iter().flatten().count()
            ),
            Item::Bob(b) => format!("{} overlay sets", b.sets()),
            Item::Sound(Sound::Wave(w)) => format!("wave, {} bytes", w.data.len()),
            Item::Sound(Sound::Midi(m)) => format!("MIDI, {} tracks", m.tracks.len()),
            Item::Sound(Sound::XMidi(m)) => format!("XMIDI, {} tracks", m.tracks.len()),
            Item::Text(t) => format!("{} characters", t.chars().count()),
            _ => String::new(),
        };
        println!("{i:5} {:16} {:18} {what}", e.name, item.kind());
    }
    Ok(())
}

/// The game folder: the one with the common palette in it.
fn game_folder(file: &Path) -> Option<PathBuf> {
    let file = file.canonicalize().ok()?;
    let env = std::env::var_os("WUSEL_DATA_S2").unwrap_or_default();
    file.ancestors()
        .skip(1)
        .map(Path::to_owned)
        .chain(std::env::split_paths(&env))
        .find(|dir| resolve(dir, content::PALETTE).is_file())
}

fn palette(file: &Path, opt: &Options) -> Result<Palette> {
    let path = match &opt.palette {
        Some(p) => p.clone(),
        None => {
            let root = game_folder(file).ok_or("game folder not found: use --palette")?;
            resolve(&root, content::PALETTE)
        }
    };
    Ok(Palette::open(&path)?)
}

fn save(picture: &Picture, palette: &Palette, opt: &Options, out: &Path) -> Result<()> {
    let image = match opt.player {
        Some(n) => picture.rgba_player(palette, palette.player_ramp(n)),
        None => picture.rgba(palette),
    };
    println!("{}", describe(picture));
    write_png(&image, out)
}

fn write_png(image: &Image, out: &Path) -> Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(out)?);
    let mut enc = png::Encoder::new(file, image.width, image.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&image.rgba)?;
    Ok(())
}

fn png(file: &Path, entry: &str, out: &Path, opt: &Options) -> Result<()> {
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("lbm")) {
        let lbm = Lbm::open(file)?;
        let own = opt.palette.as_deref().map(Palette::open).transpose()?;
        return save(&lbm.picture, &own.unwrap_or(lbm.palette), opt, out);
    }
    let archive = Archive::open(file)?;
    let picture = match entry.parse() {
        Ok(n) => archive.picture(n),
        Err(_) => archive.picture_named(entry),
    };
    save(picture.ok_or("no picture there")?, &palette(file, opt)?, opt, out)
}

fn figure(file: &Path, numbers: [&str; 3], fat: bool, out: &Path, opt: &Options) -> Result<()> {
    let archive = Archive::open(file)?;
    let bob = archive.bob().ok_or("not a BOB file")?;
    let dir = *Direction::ALL
        .get(numbers[1].parse::<usize>()?)
        .ok_or("directions are 0-5")?;
    let picture = bob
        .figure(numbers[0].parse()?, fat, dir, numbers[2].parse()?)
        .ok_or("no such overlay set")?;
    save(&picture, &palette(file, opt)?, opt, out)
}

fn terrain(file: &Path, out: &Path) -> Result<()> {
    let map = Map::open(file)?;
    let root = game_folder(file).ok_or("game folder not found")?;
    let textures = Textures::open(&root, map.landscape()?)?;
    for t in textures.landscape.terrains() {
        println!("{:3} {:20} {:?} {:?}", t.id, t.name, t.kind, t.texture);
    }
    write_png(&textures.file.picture.rgba(&textures.file.palette), out)
}

fn map(file: &Path) -> Result<()> {
    let m = Map::open(file)?;
    let h = &m.header;
    println!("{:?} by {:?}, {}x{}", h.title, h.author, h.width, h.height);
    match m.landscape() {
        Ok(l) => println!("landscape {l:?}, {} players", h.players),
        Err(e) => println!("{e}, {} players", h.players),
    }
    for (i, p) in m.start_positions().iter().enumerate() {
        println!("  player {i}: {p:?} (header: {:?})", h.headquarters[i]);
    }
    let (mut trees, mut granite, mut other, mut unknown) = (0, 0, 0, 0);
    let (mut animals, mut harbors) = (m.extra_animals.len(), 0);
    let mut resources: Vec<(Resource, usize)> = Vec::new();
    for y in 0..h.height {
        for x in 0..h.width {
            match m.object(x, y) {
                Some(Object::Tree { .. }) => trees += 1,
                Some(Object::Granite { .. }) => granite += 1,
                Some(Object::Decoration { .. }) => other += 1,
                Some(Object::Unknown { .. }) => unknown += 1,
                Some(Object::Headquarters { .. }) | None => {}
            }
            animals += m.animal(x, y).is_some() as usize;
            harbors += m.is_harbor(x, y) as usize;
            if let Some((kind, _)) = m.resource(x, y) {
                match resources.iter_mut().find(|r| r.0 == kind) {
                    Some(r) => r.1 += 1,
                    None => resources.push((kind, 1)),
                }
            }
        }
    }
    println!("{trees} trees, {granite} granite, {other} other objects, {unknown} unknown");
    println!("{animals} animals, {harbors} places for harbours, {} areas", h.areas.len());
    println!("nodes with resources: {resources:?}");
    Ok(())
}

fn sound(file: &Path, entry: &str, out: &Path) -> Result<()> {
    let n: usize = entry.parse()?;
    let archive = Archive::open(file)?;
    let bytes = match archive.sound(n).ok_or("no sound there")? {
        Sound::Midi(m) => m.to_bytes(),
        Sound::XMidi(m) => m.to_midi(0)?.to_bytes(),
        Sound::Wave(w) => {
            let rate = if w.has_header { w.rate } else { content::sound_rate(n) };
            let block = w.channels * w.bits / 8;
            let mut v = b"RIFF".to_vec();
            v.extend((36 + w.data.len() as u32).to_le_bytes());
            v.extend(b"WAVEfmt \x10\0\0\0\x01\0");
            v.extend(w.channels.to_le_bytes());
            v.extend(rate.to_le_bytes());
            v.extend((rate * block as u32).to_le_bytes());
            v.extend(block.to_le_bytes());
            v.extend(w.bits.to_le_bytes());
            v.extend(b"data");
            v.extend((w.data.len() as u32).to_le_bytes());
            v.extend(&w.data);
            v
        }
    };
    std::fs::write(out, bytes)?;
    Ok(())
}
