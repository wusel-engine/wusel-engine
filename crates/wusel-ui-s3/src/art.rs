//! Pictures and texts from the player's own copy of the game.

use crate::{
    fingers,
    game::Color,
    geom::Rect,
    kinds::House,
    look::{CLOTH, Fonts, Look, Pic, PicSize, STONE, Size, Texts, Thing, panel},
    words::{Language, Word},
};
use std::{collections::HashMap, path::Path, sync::Arc};
use wusel_formats_s3::{
    Error, Result,
    contents::{People, PictureRef, ui},
    gfx::DatFile,
    graphics::Graphics,
    picture::{LayeredPicture, Picture},
};

/// Files with pictures of the interface: menus, common buttons, each people's.
const FILES: [u8; 5] = [3, 14, 24, 34, 44];
/// The table at the end of the match, from the menus' pictures.
const MENU_PICTURES: [u16; 1] = [crate::pages::end::TABLE];
const PANEL_FILE: u8 = 4;

/// Draws a [`Thing`] as the look with a number shows it, as large as fits
/// into width x height pixels.
pub type Lender = std::sync::Arc<dyn Fn(u8, Thing, u32, u32) -> Option<Picture> + Send + Sync>;

pub struct Art {
    graphics: Graphics,
    /// For players whose things look different from their people's own.
    pub lender: Option<Lender>,
}

impl Art {
    /// `root`: the game's folder, with `GFX` in it.
    pub fn open(root: &Path) -> Result<Self> {
        let folder = [root.join("GFX"), root.join("gfx"), root.join("Gfx")];
        let folder = folder.iter().find(|f| f.is_dir());
        let folder = folder.ok_or_else(|| Error::NotFound("folder GFX of The Settlers III".into()))?;
        Ok(Self { graphics: Graphics::open(folder)?, lender: None })
    }

    /// The sizes of all pictures, and the texts in `language`.
    pub fn look(&self, language: Language, fonts: Arc<Fonts>) -> Result<Look> {
        let mut sizes = HashMap::new();
        let mut add = |link: PictureRef, p: &Picture| {
            let (w, h) = (p.width as i32, p.height as i32);
            sizes.insert(Pic::File(link), PicSize { w, h, ox: p.offset_x, oy: p.offset_y });
        };
        for n in FILES {
            let file = self.graphics.file(n)?;
            for index in 0..file.gui_count() {
                // Some places in the files are empty.
                if let Ok(p) = file.gui(index) {
                    add(PictureRef::gui(n, index as u16), &p);
                }
            }
        }
        let mut one = |link: PictureRef| -> Result<()> {
            add(link, &plain(self.graphics.picture(link)?));
            Ok(())
        };
        for index in MENU_PICTURES {
            one(PictureRef::gui(2, index))?;
        }
        let file = self.graphics.file(PANEL_FILE)?;
        for sequence in 0..file.settler_count() {
            for frame in 0..file.frame_count(sequence)? {
                one(PictureRef::settler(PANEL_FILE, sequence as u16, frame as u16))?;
            }
        }
        for &people in People::ALL {
            for house in (0..4).flat_map(|tab| House::menu(tab, people, None)) {
                for link in house.pictures(people) {
                    one(link)?;
                }
            }
        }
        let texts = Texts {
            game: self.texts(8, language)?,
            menus: self.texts(9, language)?,
            settings: self.texts(99, language)?,
        };
        Ok(Look { sizes, fonts, texts, language })
    }

    /// What the game calls its buildings; where a kind has several names, all of them.
    pub fn names_of_houses(root: &Path, language: Language) -> Result<Vec<(House, String)>> {
        let texts = Self::open(root)?.texts(8, language)?;
        let name = |house: House| {
            if house == House::STONE_MINE {
                return Word::StoneMine.get(language).to_string();
            }
            let mut names: Vec<&str> = Vec::new();
            for &people in People::ALL.iter().filter(|p| house.is_of(**p)) {
                let name = texts.get(usize::from(house.name(people))).map_or("", |t| t.trim());
                if !name.is_empty() && !names.contains(&name) {
                    names.push(name);
                }
            }
            names.join(" / ")
        };
        Ok(House::all().chain([House::STONE_MINE]).map(|house| (house, name(house))).filter(|n| !n.1.is_empty()).collect())
    }

    fn texts(&self, file: u8, language: Language) -> Result<Vec<String>> {
        let file: Arc<DatFile> = self.graphics.file(file)?;
        let coding = match language.code_page() {
            1250 => encoding_rs::WINDOWS_1250,
            949 => encoding_rs::EUC_KR,
            932 => encoding_rs::SHIFT_JIS,
            _ => encoding_rs::WINDOWS_1252,
        };
        let text = |n| {
            let bytes = file.text(language, n).unwrap_or_default();
            // Line ends are written out.
            coding.decode_without_bom_handling(bytes).0.replace("\\n", "\n").replace('\r', "")
        };
        Ok((0..file.text_count()).map(text).collect())
    }

    /// A picture's pixels. `None` when the files do not have it.
    pub fn image(&self, pic: Pic) -> Option<Picture> {
        Some(match pic {
            Pic::White => Picture { width: 1, height: 1, rgba: vec![255; 4], ..Picture::default() },
            Pic::File(link) => plain(self.graphics.picture(link).ok()?),
            Pic::Colored(link, color) => colored(self.graphics.picture(link).ok()?, color),
            Pic::Panel { size, extra } => {
                stretched(&plain(self.graphics.picture(ui::PANEL.sized(size as u8)).ok()?), size, extra)
            }
            Pic::PanelEdge { size, extra } => {
                let link = ui::PANEL_RIGHT_BORDER.sized(size as u8);
                stretched(&plain(self.graphics.picture(link).ok()?), size, extra)
            }
            Pic::Cloth => mirrored(&plain(self.graphics.picture(ui::PANEL.sized(1)).ok()?), CLOTH)?,
            Pic::Stone => {
                let link = PictureRef::gui(2, crate::pages::end::TABLE);
                mirrored(&plain(self.graphics.picture(link).ok()?), STONE)?
            }
            Pic::Magnifier(size) => {
                let link = ui::MINIMAP_BUILDINGS.normal.sized(size as u8);
                magnifier(plain(self.graphics.picture(link).ok()?))
            }
            Pic::Slab => mirrored(&plain(self.graphics.picture(fingers::STONE).ok()?), fingers::FACE)?,
            Pic::Symbol(symbol, side) => fingers::image(symbol, side, |link| Some(plain(self.graphics.picture(link).ok()?))),
            Pic::Arrow(percent) => {
                let arrow = crate::look::arrow(percent);
                Picture { width: arrow.size.0, height: arrow.size.1, rgba: arrow.rgba, ..Picture::default() }
            }
            Pic::Lent { look, thing, w, h } => self.lender.as_ref()?(look, thing, w as u32, h as u32)?,
        })
    }

}

/// Without shadow; what is in a player's colour is red as in the files' icons.
fn plain(p: LayeredPicture) -> Picture {
    colored(p, ui::player_color(0))
}

fn colored(mut p: LayeredPicture, color: Color) -> Picture {
    p.shadow = None;
    if p.player.is_none() { p.picture } else { p.compose(color) }
}

fn row(p: &Picture, y: usize) -> &[u8] {
    let w = p.width as usize * 4;
    p.rgba.get(y * w..(y + 1) * w).unwrap_or_default()
}

/// The panel with `extra` more rows. They are the rows around the middle of the
/// page, going back up and down again, so that no seam is seen.
fn stretched(p: &Picture, size: Size, extra: u16) -> Picture {
    let page = panel(size).page;
    let cut = ((page.y + page.h * 3 / 5) as usize).min(p.height as usize);
    // Not up to where the page begins.
    let most = (page.h * 2 / 5) as usize;
    let mut rows: Vec<usize> = (0..cut).collect();
    let mut left = extra as usize;
    while left > 0 {
        let there = left.div_ceil(2).min(most).min(cut);
        let back = (left / 2).min(there);
        if there == 0 {
            break;
        }
        rows.extend((cut - there..cut).rev());
        rows.extend(cut - back..cut);
        left -= there + back;
    }
    rows.extend(cut..p.height as usize);
    let rgba = rows.iter().flat_map(|&y| row(p, y)).copied().collect();
    Picture { width: p.width, height: rows.len() as u32, rgba, ..Picture::default() }
}

/// A piece of a picture, then the same mirrored to the right and downwards:
/// can be repeated without seams.
fn mirrored(p: &Picture, piece: Rect) -> Option<Picture> {
    if piece.right() > p.width as i32 || piece.bottom() > p.height as i32 {
        return None;
    }
    let (w, h) = (piece.w as usize, piece.h as usize);
    let mut rgba = Vec::with_capacity(w * h * 16);
    for y in (0..h).chain((0..h).rev()) {
        let line = row(p, piece.y as usize + y);
        for x in (0..w).chain((0..w).rev()) {
            let at = (piece.x as usize + x) * 4;
            rgba.extend_from_slice(line.get(at..at + 4)?);
        }
    }
    Some(Picture { width: 2 * w as u32, height: 2 * h as u32, rgba, ..Picture::default() })
}

/// A stone button with a magnifier in place of what is on it.
fn magnifier(mut p: Picture) -> Picture {
    const RIM: usize = 3;
    /// Points in each pixel that are looked at, in both directions.
    const FINE: usize = 4;
    let (w, h) = (p.width as usize, p.height as usize);
    if w <= 2 * RIM + 1 || h <= 2 * RIM || p.rgba.len() < w * h * 4 {
        return p;
    }
    // Bare stone: in each row from what is at the left to what is at the right.
    for y in RIM..h - RIM {
        let at = |x: usize| (y * w + x) * 4;
        let (from, to) = (at(RIM - 1), at(w - RIM));
        for x in RIM..w - RIM {
            for c in 0..4 {
                let (a, b) = (p.rgba[from + c] as usize, p.rgba[to + c] as usize);
                let part = x + 1 - RIM;
                let whole = w + 1 - 2 * RIM;
                p.rgba[at(x) + c] = ((a * (whole - part) + b * part) / whole) as u8;
            }
        }
    }
    let high = h as f32;
    let (left, top) = (w as f32 / 2.0 - 0.09 * high, 0.41 * high);
    let (glass, rim) = (0.19 * high, 0.28 * high);
    let color = |x: f32, y: f32| {
        let (dx, dy) = (x - left, y - top);
        let far = dx.hypot(dy);
        // Along the handle, which goes down to the right, and across it.
        let (along, across) = ((dx + dy) / 2f32.sqrt(), (dx - dy).abs() / 2f32.sqrt());
        match () {
            _ if far < glass && dx + dy < -glass * 0.7 => Some([235, 245, 255]),
            _ if far < glass => Some([150, 190, 225]),
            _ if far < rim => Some([70, 45, 10]),
            _ if along > 0.0 && along < 0.62 * high && across < 0.08 * high => Some([120, 70, 20]),
            _ => None,
        }
    };
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let at = (y * w + x) * 4;
            let mut sum = [0usize; 3];
            for n in 0..FINE * FINE {
                let part = |n: usize| (n as f32 + 0.5) / FINE as f32;
                let found = color(x as f32 + part(n % FINE), y as f32 + part(n / FINE));
                let under = [p.rgba[at], p.rgba[at + 1], p.rgba[at + 2]];
                let c = found.unwrap_or(under);
                (0..3).for_each(|i| sum[i] += c[i] as usize);
            }
            (0..3).for_each(|i| p.rgba[at + i] = (sum[i] / (FINE * FINE)) as u8);
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32) -> Picture {
        let rgba = (0..h).flat_map(|y| (0..w).flat_map(move |x| [x as u8, (y / 256) as u8, y as u8, 255]));
        Picture { width: w, height: h, rgba: rgba.collect(), ..Picture::default() }
    }

    #[test]
    fn panel_grows_without_seams() {
        for size in Size::ALL {
            let p = picture(8, panel(size).main_height as u32);
            for extra in [0, 1, 2, 59, 60, 119, 191, 400] {
                let s = stretched(&p, size, extra);
                assert_eq!(s.height, p.height + extra as u32);
                assert_eq!(s.rgba.len(), (s.width * s.height * 4) as usize);
                let y = |n: u32| s.pixel(0, n).map(|c| c[1] as i32 * 256 + c[2] as i32).expect("inside");
                for n in 1..s.height {
                    assert!((y(n) - y(n - 1)).abs() <= 1, "{size:?} +{extra} at {n}");
                }
                assert_eq!(y(s.height - 1), p.height as i32 - 1);
            }
        }
    }

    #[test]
    fn a_magnifier_on_stone() {
        let plate = Picture { width: 18, height: 15, rgba: [120, 130, 140, 255].repeat(18 * 15), ..Picture::default() };
        let m = magnifier(plate.clone());
        assert_eq!((m.width, m.height, m.rgba.len()), (18, 15, plate.rgba.len()));
        // The edge stays, in the middle there is something.
        assert!((0..18).all(|x| m.pixel(x, 0) == plate.pixel(x, 0)) && m.pixel(8, 6) != plate.pixel(8, 6));
        // Too small for one: as it was.
        assert_eq!(magnifier(picture(6, 6)).rgba, picture(6, 6).rgba);
    }

    #[test]
    fn mirrors() {
        let m = mirrored(&picture(20, 20), Rect { x: 2, y: 3, w: 4, h: 5 }).expect("fits");
        assert_eq!((m.width, m.height), (8, 10));
        assert_eq!(m.pixel(0, 0), m.pixel(7, 9));
        assert_eq!(m.pixel(3, 4), m.pixel(4, 5));
        assert!(mirrored(&picture(20, 20), Rect { x: 18, y: 3, w: 4, h: 5 }).is_none());
    }
}
