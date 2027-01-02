// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers III: its name, which every edition has on its first page.

use crate::art::{self, Cut};
use std::path::{Path, PathBuf};
use wusel_formats_s3::{graphics::Graphics, picture::Picture};
use wusel_input::draw::Image;

/// Only the name in its wreath.
const NAME: Cut = Cut(306, 4, 388, 290);

/// The editions with a first page of their own, the newest first: the file, its pictures in German and in English.
const EDITIONS: [(u8, usize, usize); 3] = [(61, 1, 2), (48, 2, 3), (2, 6, 5)];

fn gfx(folder: &Path) -> PathBuf {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    all.map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("gfx"))).unwrap_or_else(|| folder.join("GFX"))
}

/// The files with its first page are there.
pub fn is_there(folder: &Path) -> bool {
    Graphics::open(&gfx(folder)).is_ok_and(|g| g.path(2).is_some())
}

fn image(p: Picture) -> Image {
    Image { w: p.width, h: p.height, rgba: p.rgba }
}

/// The first page of the newest edition that is here.
fn first_page(g: &Graphics, german: bool) -> Result<Image, String> {
    let mut why = String::new();
    for (file, de, en) in EDITIONS {
        match g.file(file).and_then(|f| f.gui(if german { de } else { en })).map(image) {
            Ok(page) if (page.w, page.h) == (800, 600) => return Ok(page),
            Ok(_) => why = format!("the first page in file {file} has another size"),
            Err(e) => why = e.to_string(),
        }
    }
    Err(why)
}

/// Its name in the wreath, as on the first page, on no ground.
pub fn logo(folder: &Path, german: bool) -> Result<Image, String> {
    let name = freed(&raw_name(folder, german)?);
    Ok(art::soft(&art::twice(&art::trimmed(&name)), 0.8, 0.8, 1.0))
}

/// The same as it is on its page, for [`crate::names`].
pub fn raw_name(folder: &Path, german: bool) -> Result<Image, String> {
    let g = Graphics::open(&gfx(folder)).map_err(|e| e.to_string())?;
    let first = first_page(&g, german)?;
    // (the tip of a helmet begins below it)
    Ok(art::crop(&first, Cut(NAME.0, NAME.1, NAME.2, 280)))
}

/// The name and its wreath without the ground they are painted on: that has the same colour from top
/// to bottom, only from left to right there are three fields with lines between them.
fn freed(i: &Image) -> Image {
    /// The field in the middle, behind most of the letters.
    const FIELD: std::ops::Range<usize> = 96..292;
    /// As much as this a colour may differ and is still the ground.
    const NEAR: i32 = 8;
    let (w, h) = (i.w as usize, i.h as usize);
    let at = |x: usize, y: usize| -> [i32; 3] { std::array::from_fn(|k| i32::from(i.rgba[(y * w + x) * 4 + k])) };
    let far = |a: [i32; 3], b: [i32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).max().unwrap_or(0);
    let letter = |[r, g, b]: [i32; 3]| b > r || r * 10 > g * 17;
    // the ground of a column is what most of it looks like
    let most = |all: &[[i32; 3]]| all.iter().copied().max_by_key(|c| all.iter().filter(|o| far(*c, **o) <= 4).count());
    let column = |x: usize| most(&(0..h).step_by(2).map(|y| at(x, y)).filter(|c| !letter(*c)).collect::<Vec<_>>());
    let mut ground: Vec<[i32; 3]> = (0..w).map(|x| column(x).unwrap_or([0; 3])).collect();
    if let Some(field) = ground.get_mut(FIELD)
        && let Some(c) = most(&*field)
    {
        field.fill(c);
    }
    let is_ground = |x: usize, y: usize| far(at(x, y), ground[x]) < NEAR;

    // what of it can be reached from outside, and what the letters enclose (the leaves have places of
    // nearly the same colour, those stay)
    let mut free = vec![false; w * h];
    let mut open: Vec<(usize, usize)> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).collect();
    open.extend((0..h).flat_map(|y| FIELD.map(move |x| (x, y))).filter(|(x, y)| *x < w && is_ground(*x, *y)));
    while let Some((x, y)) = open.pop() {
        if free[y * w + x] {
            continue;
        }
        free[y * w + x] = true;
        let next = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
        open.extend(next.into_iter().filter(|(x, y)| *x < w && *y < h && !free[*y * w + *x] && is_ground(*x, *y)));
    }

    let near_free = |x: usize, y: usize| (y.saturating_sub(4)..(y + 5).min(h)).any(|b| (x.saturating_sub(4)..(x + 5).min(w)).any(|a| free[b * w + a]));
    let mut out = i.clone();
    for y in 0..h {
        for x in 0..w {
            let (c, g) = (at(x, y), ground[x]);
            let p = &mut out.rgba[(y * w + x) * 4..][..4];
            if free[y * w + x] {
                p.fill(0);
                continue;
            }
            let mut seen = 1.0f32;
            if !letter(c) && far(c, g) <= 70 && near_free(x, y) {
                // a shadow or an edge through which the ground is seen: only what it adds to that
                let part = |k: usize| if c[k] > g[k] { (c[k] - g[k]) as f32 / (255 - g[k]).max(1) as f32 } else { (g[k] - c[k]) as f32 / g[k].max(1) as f32 };
                seen = part(0).max(part(1)).max(part(2)).clamp(0.02, 1.0);
            }
            let blue = c[2] > c[0] + 8;
            for k in 0..3 {
                let v = g[k] as f32 + (c[k] - g[k]) as f32 / seen;
                // (its dark blue was made for a light ground)
                let v = if blue { v * 1.5 + [10.0, 22.0, 46.0][k] } else { v };
                p[k] = v.round().clamp(0.0, 255.0) as u8;
            }
            p[3] = (seen * 255.0).round() as u8;
        }
    }
    out
}
