// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers I: its name and its pointer.

use crate::art::{self, Cut, Fade};
use std::path::Path;
use wusel_formats_s1::{Archive, Palette, Picture, content, resolve};
use wusel_input::draw::Image;

fn open(folder: &Path, language: &str) -> Result<Archive, String> {
    let own = match language {
        "de" => "loca/SPAD.PA",
        "fr" => "loca/SPAF.PA",
        _ => "loca/SPAE.PA",
    };
    let mut why = String::new();
    for file in [own, "loca/SPAE.PA", "loca/SPAD.PA", "loca/SPAF.PA"] {
        match Archive::open(&resolve(folder, file)) {
            Ok(a) => return Ok(a),
            Err(e) => why = format!("{file}: {e}"),
        }
    }
    Err(why)
}

/// The file with its pictures is there, in some language.
pub fn is_there(folder: &Path) -> bool {
    ["loca/SPAE.PA", "loca/SPAD.PA", "loca/SPAF.PA"].iter().any(|f| resolve(folder, f).is_file())
}

fn image(p: &Picture, colours: &Palette) -> Image {
    let i = p.rgba(colours);
    Image { w: i.width, h: i.height, rgba: i.rgba }
}

/// Its pointer, twice as large, and the middle, which points.
pub fn pointer(folder: &Path) -> Result<(Image, (i32, i32)), String> {
    let all = open(folder, "en")?;
    let colours = all.palette(content::palette::GAME).map_err(|e| e.to_string())?;
    let cross = art::twice(&image(&all.picture(content::CURSOR).map_err(|e| e.to_string())?, &colours));
    let middle = (cross.w as i32 / 2, cross.h as i32 / 2);
    Ok((cross, middle))
}

/// Its name on its rock.
pub fn logo(folder: &Path, language: &str) -> Result<Image, String> {
    Ok(art::twice(&art::faded(raw_name(folder, language)?, Fade { left: 10, right: 10, top: 3, bottom: 3 })))
}

/// The same as it is in its files, for [`crate::names`].
pub fn raw_name(folder: &Path, language: &str) -> Result<Image, String> {
    let all = open(folder, language)?;
    let colours = all.palette(content::palette::GAME).map_err(|e| e.to_string())?;
    let name = all.picture(1153).map(|p| image(&p, &colours)).map_err(|e| format!("picture 1153: {e}"))?;
    Ok(art::crop(&name, Cut(38, 0, 244, 40)))
}
