// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers IV: its name, and what it has painted of its campaigns. Its pages are pictures of 800 by 600, whose board has the
//! same moss every 324 pixels.

use crate::{
    art::{self, Cut, Fade},
    calm,
};
use std::path::{Path, PathBuf};
use wusel_formats::gfx::GfxFile;
use wusel_input::draw::Image;

/// Pixels after which the moss of the board is the same again.
const TILE: u32 = 324;

/// The files with its name are there. (In the Gold Edition they lie in an archive, and nobody may have looked into that yet:
/// it would seem as if this game had no name.)
pub fn is_there(folder: &Path) -> bool {
    wusel_formats::install::prepare_archives(folder);
    GfxFile::open(&folder.join("Gfx"), 0).is_ok_and(|g| g.len() >= 320)
}

/// One set of its pictures.
struct Source(GfxFile);

impl Source {
    fn open(folder: &Path, number: u32) -> Result<Source, String> {
        GfxFile::open(&folder.join("Gfx"), number).map(Source).map_err(|e| e.to_string())
    }

    fn get(&self, n: usize) -> Result<Image, String> {
        let i = self.0.image(n).map_err(|e| format!("picture {n}: {e}"))?;
        Ok(Image { w: i.width, h: i.height, rgba: i.rgba })
    }

    /// One that is a page of its own.
    fn whole(&self, n: usize) -> Result<Image, String> {
        self.sized(n, (800, 600))
    }

    fn sized(&self, n: usize, size: (u32, u32)) -> Result<Image, String> {
        self.get(n).and_then(|i| if (i.w, i.h) == size { Ok(i) } else { Err(format!("picture {n} has another size")) })
    }
}

/// Who tells of a campaign, on the left of the page with its missions: the campaign, the set, the page, how far they reach.
const TELLERS: [(&str, u32, usize, u32); 12] = [
    ("roman", 0, 39, 214),
    ("viking", 18, 61, 300),
    ("maya", 18, 58, 290),
    ("dark", 0, 41, 474),
    ("trojan", 28, 139, 440),
    ("ao_roman", 28, 134, 440),
    ("ao_viking", 28, 137, 450),
    ("ao_maya", 28, 133, 410),
    ("ao_settle", 28, 132, 446),
    ("md_dark", 18, 59, 262),
    ("md_conquer", 18, 61, 300),
    ("md_historical", 18, 58, 290),
];

/// The part of the page they stand on, but for how wide it is.
const TELLER: (i32, i32, u32) = (36, 122, 426);

/// Its name.
pub fn logo(folder: &Path, german: bool) -> Result<Image, String> {
    let name = art::trimmed(&raw_name(folder, german)?);
    // (its letters are so small that steps would be seen even twice as large)
    Ok(art::soft(&art::twice(&art::twice(&name)), 2.2, 1.1, 2.4))
}

/// The same as it is in its files, for [`crate::names`].
pub fn raw_name(folder: &Path, german: bool) -> Result<Image, String> {
    Source::open(folder, 0)?.get(if german { 130 } else { 131 })
}

/// Where the game has painted what its campaigns are about: the campaign, the set, the page in it
/// and the part of that page.
const PAINTED: [(&str, u32, usize, Cut); 24] = [
    ("tutorial", 0, 47, Cut(10, 20, 600, 300)),
    ("roman", 0, 254, Cut(60, 90, 500, 265)),
    ("viking", 0, 256, Cut(60, 60, 540, 290)),
    ("maya", 0, 255, Cut(40, 60, 550, 290)),
    ("dark", 0, DARK, Cut(30, 100, 600, 310)),
    ("trojan", 28, WAITS, Cut(40, 50, 560, 290)),
    ("ao_roman", 18, 59, Cut(60, 130, 420, 230)),
    ("ao_viking", 18, 61, Cut(70, 120, 620, 340)),
    ("ao_maya", 18, 58, Cut(60, 130, 600, 320)),
    ("ao_settle", 18, 57, Cut(80, 110, 640, 340)),
    ("md_dark", 18, 59, Cut(80, 130, 640, 340)),
    ("md_historical", 0, 255, Cut(320, 80, 280, 155)),
    ("md_conquer", 0, 256, Cut(360, 105, 240, 135)),
    ("md_eco", 18, 57, Cut(60, 190, 420, 230)),
    ("md_conflict", 18, 57, Cut(320, 110, 420, 230)),
    ("md_bonus", 0, 254, Cut(250, 190, 330, 180)),
    ("md2_roman", 0, 254, Cut(80, 185, 330, 180)),
    ("md2_viking", 0, 256, Cut(110, 65, 340, 190)),
    ("md2_trojan", 28, WAITS, Cut(60, 50, 420, 230)),
    ("md2_maya", 0, 255, Cut(30, 150, 330, 180)),
    ("xmd3_roman", 18, 59, Cut(60, 120, 500, 270)),
    ("xmd3_viking", 18, 61, Cut(60, 200, 420, 230)),
    ("xmd3_trojan", 28, WAITS, Cut(40, 60, 640, 340)),
    ("xmd3_maya", 18, 58, Cut(60, 130, 420, 230)),
];

/// The page with the one who serves the darkness …
const DARK: usize = 41;

/// … and that with a bar for whoever waits, of which only the figure is wanted.
const WAITS: usize = 96;

/// The paintings of the campaigns, for whoever wants several of them: the files stay open.
pub struct Paintings {
    folder: PathBuf,
    sets: Vec<(u32, Source)>,
    /// The board with nothing on it.
    plain: Option<Image>,
}

impl Paintings {
    pub fn new(folder: &Path) -> Paintings {
        Paintings { folder: folder.into(), sets: Vec::new(), plain: None }
    }

    /// `campaign`: such as `s4:roman`. An error where a file of an add-on is missing.
    pub fn get(&mut self, campaign: &str) -> Result<Image, String> {
        if let Some(of) = campaign.strip_prefix("page:") {
            return self.teller(of).or_else(|_| self.get(of));
        }
        let name = campaign.strip_prefix("s4:").unwrap_or(campaign);
        let (_, set, n, cut) = *PAINTED.iter().find(|p| p.0 == name).ok_or("nothing is painted of that")?;
        // a painting has a frame of its own, the figures stand before the moss of the board
        let painting = set == 0 && (254..=256).contains(&n);
        let s = self.set(set)?;
        let page = if painting { s.sized(n, (618, 442))? } else { s.whole(n)? };
        let page = if painting { page } else { self.on_moss(page, n)? };
        let mut i = art::crop(&page, cut);
        if n == DARK {
            for p in i.rgba.chunks_exact_mut(4) {
                for (c, night) in p.iter_mut().zip([44u16, 16, 78]) {
                    *c = ((u16::from(*c) * 58 + night * 42) / 100) as u8;
                }
            }
        }
        Ok(art::twice(&i))
    }

    /// Whoever tells of a campaign, without the board they stand on.
    fn teller(&mut self, campaign: &str) -> Result<Image, String> {
        let name = campaign.strip_prefix("s4:").unwrap_or(campaign);
        let (_, set, n, right) = *TELLERS.iter().find(|p| p.0 == name).ok_or("nobody tells of that")?;
        let page = self.set(set)?.whole(n)?;
        let page = self.on_moss(page, n)?;
        let empty = self.plain.clone().ok_or("no board")?;
        let cut = Cut(TELLER.0, TELLER.1, right - TELLER.0 as u32, TELLER.2);
        let i = art::faded(figure(art::crop(&page, cut), &art::crop(&empty, cut)), Fade::all(12));
        Ok(art::twice(&i))
    }

    fn set(&mut self, number: u32) -> Result<&Source, String> {
        let at = match self.sets.iter().position(|s| s.0 == number) {
            Some(at) => at,
            None => {
                self.sets.push((number, Source::open(&self.folder, number)?));
                self.sets.len() - 1
            }
        };
        Ok(&self.sets[at].1)
    }

    /// The figures of a page without its cartouche and without what else is on it.
    fn on_moss(&mut self, mut page: Image, n: usize) -> Result<Image, String> {
        if self.plain.is_none() {
            let s = self.set(0)?;
            let made = plain(&s.whole(42)?, &s.whole(44)?, s)?;
            self.plain = Some(made);
        }
        let plain = self.plain.as_ref().ok_or("no board")?;
        if n == WAITS {
            art::lay(&mut page, plain, Cut(420, 225, 270, 150), (420, 225), Fade::all(8));
        }
        let page = without_title(page);
        let mut all = plain.clone();
        art::put(&mut all, &page, (0, 0));
        Ok(all)
    }
}

/// Leaves, mushrooms and jewels fill what the background leaves out.
fn decorate(to: &mut Image, from: &Source) -> Result<(), String> {
    for (n, x, y) in [(190, 10, 19), (185, 769, 18), (186, 711, 212), (187, 607, 0), (188, 0, 524), (189, 0, 470), (193, 711, 579)] {
        art::put(to, &from.get(n)?, (x, y));
    }
    Ok(())
}

/// The board with nothing on it: where the cartouche and the plate are, the main menu has none.
fn plain(board: &Image, menu: &Image, source: &Source) -> Result<Image, String> {
    let mut p = board.clone();
    let mut lay = |from: &Image, c: Cut, at: (i32, i32), f: Fade| art::lay(&mut p, from, c, at, f);
    lay(menu, Cut(200, 0, 406, 94), (200, 0), Fade { top: 0, ..Fade::all(8) });
    // … but the feathers and the horns of its heroes: the same moss stands beside them
    lay(menu, Cut(524, 22, 48, 80), (200, 22), Fade::all(8));
    lay(board, Cut(150, 116, 300, 40), (366, 70), Fade::all(10));
    lay(board, Cut(150, 112, 300, 34), (200, 84), Fade::all(8));
    lay(board, Cut(150, 112, 206, 34), (404, 84), Fade::all(8));
    lay(menu, Cut(596, 490, 138, 110), (596, 490), Fade { bottom: 0, ..Fade::all(8) });
    lay(menu, Cut(490, 548, 120, 52), (490, 548), Fade { left: 6, right: 6, ..Fade::NONE });
    // (as far as the last of its dark figures reaches)
    lay(board, Cut(490 - TILE as i32, 490, 152, 60), (490, 490), Fade { bottom: 0, ..Fade::all(8) });
    // (below them the dark line is another one)
    lay(board, Cut(300, 545, 152, 13), (490, 545), Fade { top: 3, right: 6, ..Fade::NONE });
    decorate(&mut p, source)?;
    Ok(p)
}

/// Beside the heads of the figures begins the cartouche with the title: nothing is left of it.
fn without_title(mut i: Image) -> Image {
    for y in 0..106u32 {
        let from = 205 + y.saturating_sub(55) * 3 / 4;
        for x in from..i.w {
            // soft at its edge
            let seen = 1.0 - ((x - from + 1) as f32).min((106 - y) as f32) / 6.0;
            let seen = seen.max(0.0);
            if let Some(a) = i.rgba.get_mut(((y * i.w + x) * 4 + 3) as usize) {
                *a = (f32::from(*a) * seen) as u8;
            }
        }
    }
    i
}

fn ease(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// Somebody who stands before the board, without the moss around them: that is there where their page
/// is the same as the empty one. Their shadow and the light around them stay.
fn figure(mut page: Image, empty: &Image) -> Image {
    if (page.w, page.h) != (empty.w, empty.h) {
        return page;
    }
    let other = |(a, b): (&[u8], &[u8])| (0..3).map(|c| a[c].abs_diff(b[c])).max().map_or(0.0, f32::from);
    let all = page.rgba.chunks_exact(4).zip(empty.rgba.chunks_exact(4)).map(other).collect();
    // (what is dark on both is no hole in somebody)
    let all = calm::soft(all, page.w as usize, 3);
    for (c, other) in page.rgba.chunks_exact_mut(4).zip(all) {
        c[3] = (f32::from(c[3]) * ease((other - 9.0) / 16.0)) as u8;
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(w: u32, h: u32, v: u8) -> Image {
        Image { w, h, rgba: [v, v, v, 255].repeat((w * h) as usize) }
    }

    fn at(i: &Image, x: u32, y: u32) -> [u8; 4] {
        std::array::from_fn(|c| i.rgba[((y * i.w + x) * 4) as usize + c])
    }

    #[test]
    fn somebody_stands_there_without_the_moss() {
        let empty = grey(60, 60, 90);
        let mut page = empty.clone();
        for (n, c) in page.rgba.chunks_exact_mut(4).enumerate() {
            // (and the moss is not painted twice in quite the same way)
            let there = (20..40).contains(&(n % 60)) && (20..40).contains(&(n / 60));
            c[0] = if there { 200 } else { 90 + (n % 5) as u8 };
        }
        let f = figure(page.clone(), &empty);
        assert_eq!([at(&f, 30, 30), at(&f, 5, 30), at(&f, 30, 55)].map(|p| p[3]), [255, 0, 0]);
        assert_eq!(figure(page.clone(), &grey(6, 6, 90)), page);
    }
}
