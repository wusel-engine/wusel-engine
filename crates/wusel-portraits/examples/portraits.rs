// SPDX-License-Identifier: GPL-3.0-or-later

//! All tribes in one picture, with the time and the memory they take:
//! `portraits OUT.png`. The games' folders come from `WUSEL_DATA`, `WUSEL_DATA_S1` …

use std::time::Instant;
use wusel_match::GameId;
use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_portraits::{Portrait, Portraits, Thing};

const SIZE: (u32, u32) = (240, 160);
const COLUMNS: usize = 6;

/// Megabytes: now, and the most so far. (Linux only.)
fn memory() -> (u32, u32) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |key: &str| status.lines().find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse::<u32>().ok());
    (of("VmRSS:").unwrap_or(0) / 1024, of("VmHWM:").unwrap_or(0) / 1024)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args().nth(1).ok_or("portraits OUT.png")?;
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
    save(&out, &pictures)
}

fn save(out: &str, pictures: &[Portrait]) -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    let (width, height) = (w * COLUMNS, h * pictures.len().div_ceil(COLUMNS).max(1));
    let mut rgba = [90, 96, 110, 255].repeat(width * height);
    for (n, p) in pictures.iter().enumerate() {
        let (left, top) = (n % COLUMNS * w, n / COLUMNS * h);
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
