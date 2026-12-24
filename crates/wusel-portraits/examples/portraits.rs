// SPDX-License-Identifier: GPL-3.0-or-later

//! All tribes in one picture, with the time and the memory they take: `portraits OUT.png`. Or
//! everything whose numbers can be changed in one game, as it is for one tribe or for whoever has
//! it: `portraits OUT.png s4 [TRIBE]`. The games' folders come from `WUSEL_DATA`,
//! `WUSEL_DATA_S1` …

use std::time::Instant;
use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_match::stats::{Subject, stats};
use wusel_match::{GameId, Rulebook, files};
use wusel_portraits::{Portrait, Portraits, Thing};

const SIZE: (u32, u32) = (240, 160);
const SMALL: (u32, u32) = (96, 64);

/// Megabytes: now, and the most so far. (Linux only.)
fn memory() -> (u32, u32) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |key: &str| status.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse::<u32>().ok());
    (of("VmRSS:").unwrap_or(0) / 1024, of("VmHWM:").unwrap_or(0) / 1024)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("portraits OUT.png [s1|s2|s3|s4 [TRIBE]]")?;
    if let Some(name) = args.get(1) {
        let game = GameId::ALL.into_iter().find(|g| format!("{g:?}").eq_ignore_ascii_case(name)).ok_or("no such game")?;
        return subjects(out, game, args.get(2).map(|t| t.parse()).transpose()?);
    }
    let mut all: Vec<Tribe> = GameId::ALL.into_iter().flat_map(|game| game.all_tribes().map(move |number| Tribe { game, number })).collect();
    all.push(DARK_TRIBE);
    println!("begin: {:?} MB", memory());
    let mut portraits = Portraits::default();
    let (begun, mut pictures) = (Instant::now(), Vec::new());
    for tribe in all {
        let now = Instant::now();
        let p = portraits.get(tribe, &Thing::Tribe);
        let framed = p.as_ref().map(|p| p.framed(SIZE.0, SIZE.1));
        println!("{tribe:?}: {:?}, {:.1?}", p.map(|p| (p.width, p.height)), now.elapsed());
        pictures.extend(framed);
    }
    println!("{} pictures in {:.1?}, {:?} MB", pictures.len(), begun.elapsed(), memory());
    portraits.close();
    println!("closed: {:?} MB", memory());
    save(out, &pictures, SIZE, 6)
}

fn subjects(out: &str, game: GameId, tribe: Option<u8>) -> Result<(), Box<dyn std::error::Error>> {
    let mut book = Rulebook::default();
    if game == GameId::S4 {
        let folder = files::folder(game).ok_or("the game is not here")?;
        book.s4 = Some(wusel_game::rules::Rules::load(&folder, false)?.into());
    }
    let mut all: Vec<Thing> = Vec::new();
    for s in stats(game, &book).iter().filter(|s| tribe.is_none() || s.tribe.is_none() || s.tribe == tribe) {
        let thing = match s.subject {
            Subject::Building => Thing::Building(s.of.clone()),
            Subject::Unit => Thing::Unit(s.of.clone()),
            Subject::Good => Thing::Good(s.of.clone()),
            Subject::Spell | Subject::General => continue,
        };
        if !all.contains(&thing) {
            all.push(thing);
        }
    }
    println!("begin: {:?} MB", memory());
    let mut portraits = Portraits::default();
    let (begun, mut pictures) = (Instant::now(), Vec::new());
    for thing in &all {
        let now = Instant::now();
        let p = portraits.find(game, tribe, thing);
        let size = p.as_ref().map(|p| (p.width, p.height));
        println!("{} {thing:?}: {size:?}, {:.1?}", pictures.len(), now.elapsed());
        let none = Portrait { width: SMALL.0, height: SMALL.1, rgba: [255, 0, 255, 255].repeat((SMALL.0 * SMALL.1) as usize) };
        pictures.push(p.map_or(none, |p| p.framed(SMALL.0, SMALL.1)));
    }
    println!("{} pictures in {:.1?}, {:?} MB", pictures.len(), begun.elapsed(), memory());
    portraits.close();
    println!("closed: {:?} MB", memory());
    save(out, &pictures, SMALL, 12)
}

fn save(out: &str, pictures: &[Portrait], size: (u32, u32), columns: usize) -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = (size.0 as usize, size.1 as usize);
    let (width, height) = (w * columns, h * pictures.len().div_ceil(columns).max(1));
    let mut rgba = [90, 96, 110, 255].repeat(width * height);
    for (n, p) in pictures.iter().enumerate() {
        let (left, top) = (n % columns * w, n / columns * h);
        for (i, new) in p.rgba.chunks_exact(4).enumerate() {
            let at = ((top + i / w) * width + left + i % w) * 4;
            let a = u32::from(new[3]);
            (0..3).for_each(|c| rgba[at + c] = ((u32::from(new[c]) * a + u32::from(rgba[at + c]) * (255 - a)) / 255) as u8);
        }
    }
    let mut encoder = png::Encoder::new(std::fs::File::create(out)?, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(&rgba)?;
    Ok(())
}
