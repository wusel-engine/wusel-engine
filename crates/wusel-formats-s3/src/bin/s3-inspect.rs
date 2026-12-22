//! Looks into the data files of The Settlers III.

use std::{fs::File, io::BufWriter, path::Path, process::ExitCode};
use wusel_formats_s3::{
    Error, Result,
    contents::{self, Building, landscape, sounds, ui},
    gfx::DatFile,
    graphics::Graphics,
    map::{MapFile, Part, types},
    picture::{LayeredPicture, Picture},
    sound::SoundFile,
};

const USAGE: &str = "\
s3-inspect list FILE.dat                          what a graphics or sound file contains
s3-inspect picture FILE.dat settler SEQ FRAME OUT.png [LAYER]
                                                  LAYER: all (default), picture, player, shadow
s3-inspect picture FILE.dat gui INDEX OUT.png
s3-inspect picture FILE.dat landscape INDEX OUT.png
s3-inspect building GFX-FOLDER PEOPLE BUILDING OUT.png
                                                  e.g. ROMAN CASTLE
s3-inspect atlas GFX-FOLDER OUT.png               all ground textures in one picture
s3-inspect edition GFX-FOLDER                     which edition the graphics are from
s3-inspect map FILE.map                           summary of a map";

/// Player shown in exported pictures.
const PLAYER: u8 = 0;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["list", file] => list(Path::new(file)),
        ["picture", file, "settler", sequence, frame, out] => {
            settler(file, sequence, frame, out, "all")
        }
        ["picture", file, "settler", sequence, frame, out, layer] => {
            settler(file, sequence, frame, out, layer)
        }
        ["picture", file, "gui", index, out] => number(index)
            .and_then(|i| DatFile::open(Path::new(file))?.gui(i))
            .and_then(|p| save(&p, out)),
        ["picture", file, "landscape", index, out] => number(index)
            .and_then(|i| DatFile::open(Path::new(file))?.landscape(i))
            .and_then(|p| save(&p, out)),
        ["building", folder, people, building, out] => save_building(folder, people, building, out),
        ["atlas", folder, out] => Graphics::open(Path::new(folder))
            .and_then(|g| landscape::atlas(&*g.file(landscape::FILE)?))
            .and_then(|p| save(&p, out)),
        ["edition", folder] => edition(Path::new(folder)),
        ["map", file] => map(Path::new(file)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn number(text: &str) -> Result<usize> {
    text.parse()
        .map_err(|_| Error::Invalid(format!("{text} is not a number")))
}

fn save(picture: &Picture, out: &str) -> Result<()> {
    if picture.is_empty() {
        return Err(Error::Invalid("the picture is empty".into()));
    }
    let failed = |e: String| Error::Invalid(format!("{out}: {e}"));
    let file = File::create(out).map_err(|e| failed(e.to_string()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(&picture.rgba))
        .map_err(|e| failed(e.to_string()))?;
    println!(
        "{out}: {}x{}, offset {},{}",
        picture.width, picture.height, picture.offset_x, picture.offset_y
    );
    Ok(())
}

fn settler(file: &str, sequence: &str, frame: &str, out: &str, layer: &str) -> Result<()> {
    let file = DatFile::open(Path::new(file))?;
    let picture = file.settler(number(sequence)?, number(frame)?)?;
    let missing = || Error::NotFound(format!("{layer} layer"));
    let picture = match layer {
        "all" => picture.compose(ui::player_color(PLAYER)),
        "picture" => picture.picture,
        "player" => picture.player.ok_or_else(missing)?,
        "shadow" => picture.shadow.ok_or_else(missing)?,
        _ => return Err(missing()),
    };
    save(&picture, out)
}

fn save_building(folder: &str, people: &str, building: &str, out: &str) -> Result<()> {
    let unknown = |what: &str| Error::NotFound(format!("{what} (use names like ROMAN CASTLE)"));
    let people = contents::People::from_name(people).ok_or_else(|| unknown(people))?;
    let kind = Building::from_name(building).ok_or_else(|| unknown(building))?;
    let pictures = contents::building(people, kind).ok_or_else(|| unknown(building))?;
    let graphics = Graphics::open(Path::new(folder))?;
    let mut whole: Option<Picture> = None;
    for &part in pictures.finished {
        let part = graphics.picture(part)?.compose(ui::player_color(PLAYER));
        whole = Some(match whole {
            None => part,
            // compose() also puts any two pictures on top of each other
            Some(below) => LayeredPicture {
                picture: part,
                player: None,
                shadow: Some(below),
            }
            .compose([255; 3]),
        });
    }
    save(&whole.unwrap_or_default(), out)
}

fn list(path: &Path) -> Result<()> {
    match DatFile::open(path) {
        Ok(file) => list_graphics(&file),
        Err(error @ Error::Io { .. }) => return Err(error),
        Err(error) => match SoundFile::open(path) {
            Ok(file) => list_sounds(&file),
            Err(sound) => {
                return Err(Error::Invalid(format!(
                    "neither graphics ({error}) nor sounds ({sound})"
                )));
            }
        },
    }
    Ok(())
}

fn size(picture: &Picture) -> String {
    format!(
        "{}x{} at {},{}",
        picture.width, picture.height, picture.offset_x, picture.offset_y
    )
}

fn list_graphics(file: &DatFile) {
    println!("graphics, {:?}", file.format());
    println!("{} settler sequences", file.settler_count());
    for sequence in 0..file.settler_count() {
        let (player, shadow) = file.layers(sequence);
        let first = file
            .settler(sequence, 0)
            .map_or_else(|e| e.to_string(), |p| size(&p.picture));
        println!(
            "  {sequence:3}: {:3} pictures{}{}, first {first}",
            file.frame_count(sequence).unwrap_or(0),
            if player { ", player colour" } else { "" },
            if shadow { ", shadow" } else { "" },
        );
    }
    println!("{} landscape pictures", file.landscape_count());
    for i in 0..file.landscape_count() {
        let text = file
            .landscape(i)
            .map_or_else(|e| e.to_string(), |p| size(&p));
        println!("  {i:3}: {text}");
    }
    println!("{} interface pictures", file.gui_count());
    for i in 0..file.gui_count() {
        let text = file.gui(i).map_or_else(|e| e.to_string(), |p| size(&p));
        println!("  {i:3}: {text}");
    }
    println!("{} texts in each language", file.text_count());
    for (kind, count) in file.unknown_tables() {
        println!("unknown table of type {kind:#x} with {count} entries");
    }
}

fn list_sounds(file: &SoundFile) {
    println!("{} sounds", file.len());
    for i in 0..file.len() {
        let name = sounds::SOUNDS.iter().find(|s| s.0 as usize == i);
        let variants: Vec<_> = (0..file.variants(i))
            .map(|v| match file.sound(i, v) {
                Ok(s) => format!(
                    "{:.2} s",
                    s.samples.len() as f32 / s.channels as f32 / s.rate.max(1) as f32
                ),
                Err(e) => e.to_string(),
            })
            .collect();
        println!(
            "  {i:3} {}: {}",
            name.map_or("?", |s| s.1),
            variants.join(", ")
        );
    }
}

fn edition(folder: &Path) -> Result<()> {
    let graphics = Graphics::open(folder)?;
    println!("graphics files: {:?}", graphics.numbers());
    println!("number: {}", graphics.edition_id()?);
    match graphics.detect_edition()? {
        Some(edition) => println!("{}", edition.name()),
        None => println!("not a demo known to JSettlers: Gold Edition numbering"),
    }
    Ok(())
}

fn map(path: &Path) -> Result<()> {
    let map = MapFile::open(path)?;
    let sum = if map.checksum_ok { "ok" } else { "WRONG" };
    println!("version {:?}, checksum {sum}", map.version);
    let info = map.info()?;
    println!(
        "{} for {} players, start goods {:?}",
        if info.single_player { "mission" } else { "map" },
        info.player_count,
        info.start_goods
    );
    for (i, p) in map.players()?.iter().enumerate() {
        let people = p.people.map_or("free choice", |p| p.name());
        println!(
            "  {i}: {:?}, {people}, start {},{}",
            p.name, p.start_x, p.start_y
        );
    }
    let area = map.area()?;
    println!("{0}x{0} points", area.size);
    let count = |f: &dyn Fn(&wusel_formats_s3::map::Tile) -> bool| {
        area.tiles.iter().filter(|t| f(t)).count()
    };
    println!(
        "  {} with objects, {} with resources, {} of an unknown ground type",
        count(&|t| t.object != 0),
        count(&|t| t.resource_amount != 0),
        count(&|t| t.landscape_type().is_none()),
    );
    let buildings = map.buildings()?;
    println!("{} buildings", buildings.len());
    for b in &buildings {
        let name = types::building(b.kind).map_or("?", |k| k.name());
        println!(
            "  player {}: {name} ({}) at {},{}",
            b.player, b.kind, b.x, b.y
        );
    }
    println!(
        "{} settlers, {} stacks of goods",
        map.settlers()?.len(),
        map.stacks()?.len()
    );
    if let Some(p) = map.preview()? {
        println!("preview {}x{}", p.width, p.height);
    }
    if info.single_player {
        println!("{:?}", map.win_conditions()?.unwrap_or_default());
    }
    for (name, text) in [("quest", map.quest_text()), ("tip", map.quest_tip())] {
        let length = text.map_or(0, |t| t.chars().count());
        println!("{name} text: {length} characters");
    }
    let unknown = |p: &&Part| !(1..=12).contains(&p.kind) || matches!(p.kind, 3 | 5);
    println!(
        "{} parts not understood",
        map.parts.iter().filter(unknown).count()
    );
    Ok(())
}
