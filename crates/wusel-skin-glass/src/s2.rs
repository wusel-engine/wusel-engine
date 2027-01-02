// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers II: its name, its pointer, and its picture of the world.

use crate::art::{self, Cut};
use std::path::Path;
use wusel_formats_s2::{Archive, Palette, Picture, content, lbm::Lbm, resolve};
use wusel_input::draw::Image;

fn image(p: &Picture, colours: &Palette) -> Image {
    let i = p.rgba(colours);
    Image { w: i.width, h: i.height, rgba: i.rgba }
}

/// Its pointer, and the point that points.
pub fn pointer(folder: &Path) -> Result<(Image, (i32, i32)), String> {
    let say = |e: wusel_formats_s2::Error| e.to_string();
    let colours = Palette::open(&resolve(folder, content::PALETTE)).map_err(say)?;
    let own = Archive::open(&resolve(folder, content::RESOURCE_ARCHIVE)).map_err(say)?;
    let hand = own.picture_named(content::resource::CURSOR).ok_or("no picture of it")?;
    Ok((image(hand, &colours), (hand.origin_x.into(), hand.origin_y.into())))
}

/// The pictures with its name: in German, and for all others.
pub const NAMES: [&str; 2] = ["GFX/PICS/SETUP900.LBM", "GFX/PICS/SETUP901.LBM"];

/// The picture with its name that this copy has for a language: not every edition has the German one.
pub fn name_in(folder: &Path, language: &str) -> Option<&'static str> {
    let from = usize::from(language != "de");
    NAMES[from..].iter().copied().find(|f| resolve(folder, f).is_file())
}

/// Its name. (The English and the French first page have none, but another picture has it.)
pub fn logo(folder: &Path, language: &str) -> Result<Image, String> {
    let file = name_in(folder, language).ok_or("no picture with the name")?;
    let l = Lbm::open(&resolve(folder, file)).map_err(|e| e.to_string())?;
    let all = image(&l.picture, &l.palette);
    // (what stands below the name is not part of it)
    let name = art::crop(&all, Cut(0, 0, all.w, all.h * if file == NAMES[0] { 53 } else { 65 } / 100));
    Ok(art::twice(&art::trimmed(&name)))
}

/// Its picture of the world on the sea behind it, for the Mission CD's campaign, and a camp at each of
/// these places. `size`: of what is shown of the page, `at`: where the picture begins on it.
pub fn world(folder: &Path, (size, at): ((u16, u16), (u16, u16)), camps: &[(u16, u16)]) -> Result<Image, String> {
    let open = |file: &str| {
        let l = Lbm::open(&resolve(folder, file)).map_err(|e| format!("{file}: {e}"))?;
        Ok::<_, String>(image(&l.picture, &l.palette))
    };
    let (mut page, mut land) = (open("GFX/PICS/SETUP990.LBM")?, open("GFX/PICS/WORLD.LBM")?);
    // (bright red is what is not land)
    for p in land.rgba.chunks_exact_mut(4).filter(|p| p[0] > 200 && p[1] < 8 && p[2] < 8) {
        p[3] = 0;
    }
    // (on its own page it lies at 64, 70)
    let more = (64 - i32::from(at.0), 70 - i32::from(at.1));
    page = art::crop(&page, Cut(more.0, more.1, size.0.into(), size.1.into()));
    art::put(&mut page, &land, (at.0.into(), at.1.into()));
    let colours = Palette::open(&resolve(folder, content::PALETTE)).map_err(|e| e.to_string())?;
    let io = Archive::open(&resolve(folder, content::IO_ARCHIVE)).map_err(|e| e.to_string())?;
    if let Some(camp) = io.picture(content::io::CAMP).map(|p| image(p, &colours)) {
        for (x, y) in camps {
            let at = (i32::from(*x) - camp.w as i32 / 2, i32::from(*y) - camp.h as i32 / 2);
            art::put(&mut page, &camp, at);
        }
    }
    Ok(art::twice(&page))
}
