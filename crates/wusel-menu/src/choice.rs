// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages before the main menu are drawn with, whatever the menus look like: the town with our name, the ground
//! below it, their letters, and our own sign for each game. [`crate::before`] arranges these pages, among them the one on
//! which somebody chooses a game (kind [`KIND`]).

use std::borrow::Cow;
use wusel_ui::{draw::Pic, page::*};

/// The kind of the page.
pub const KIND: &str = "games";

/// Its letters.
pub fn fonts() -> [(String, Cow<'static, [u8]>); 2] {
    [
        ("choice-names".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/Alegreya-ExtraBold.ttf"))),
        ("choice-text".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/AlegreyaSans-Medium.ttf"))),
    ]
}

/// The town with our name, above everything else: as wide as the window, and at its lower edge as dark as the ground. It is
/// the picture of our website; `signs/town.webp` is made of that one.
/// (Large, and nobody comes back here soon.)
pub(crate) const TOWN: &str = "once.choice.town";
/// So high it is for its width, and so far down the letters of the name begin and end.
pub(crate) const SHAPE: f32 = 836.0 / 1920.0;
pub(crate) const NAME: (f32, f32) = (0.52, 0.8);
/// What lies behind the page: one dark colour. (Larger than what shares a picture with others on the card: stretched over a
/// window the edges of a small one have the colours of its neighbours.)
const DARK: &str = "choice.dark";

pub fn files() -> [(String, Cow<'static, [u8]>); 3] {
    [
        (TOWN.into(), Cow::Borrowed(include_bytes!("../signs/town.webp"))),
        (format!("{TOWN}.tiny"), Cow::Borrowed(include_bytes!("../signs/town.tiny.webp"))),
        (DARK.into(), Cow::Borrowed(include_bytes!("../signs/dark.webp"))),
    ]
}

/// The pixels of the picture (width, height, RGBA), for as long as there is nothing else behind the
/// pages of a menu; [`wusel_ui::files::cut_pixels`] gives them the shape of a window. On a phone it
/// takes a tenth of a second to read them.
pub fn land() -> Option<(u32, u32, Vec<u8>)> {
    wusel_ui::files::decode(include_bytes!("../signs/land.webp")).inspect_err(|e| log::error!("the land behind the pages: {e}")).ok()
}

/// The town belongs to the page ([`Page::about`]); one without it has the plain ground.
pub fn with_town(mut page: Page) -> Page {
    page.about = Some(About { pic: Some(TOWN.into()), ..About::default() });
    page
}

pub fn has_town(page: &Page) -> bool {
    let town = Pic::from(TOWN);
    page.about.as_ref().is_some_and(|a| a.pic == Some(town))
}

pub fn ground() -> &'static str {
    DARK
}

/// What has to be there when the page opens, by its name.
pub fn first(page: &Page) -> Vec<String> {
    has_town(page).then(|| TOWN.to_string()).into_iter().collect()
}

/// Our own sign for a game (`s2`), a WebP file, if its files have no name to show: a number, and beside it something the game
/// is known for.
pub fn drawing(game: &str) -> Option<&'static [u8]> {
    Some(match game {
        "s1" => include_bytes!("../signs/s1.webp"),
        "s2" => include_bytes!("../signs/s2.webp"),
        "s3" => include_bytes!("../signs/s3.webp"),
        "s4" => include_bytes!("../signs/s4.webp"),
        "wl" => include_bytes!("../signs/wl.webp"),
        _ => return None,
    })
}

/// What the map does while the mouse pulls it to the right: it goes with the mouse, or against it. Width, height and pixels.
pub fn drag(with: bool) -> Option<(u32, u32, Vec<u8>)> {
    let file: &[u8] = if with { include_bytes!("../signs/drag-with.webp") } else { include_bytes!("../signs/drag-against.webp") };
    wusel_ui::files::decode(file).inspect_err(|e| log::error!("a picture of the map: {e}")).ok()
}

/// The pixels of [`sign`]: width, height, straight sRGB with alpha. `here`: the game is installed;
/// the sign of another one is grey and faint.
pub fn drawn_sign(game: &str, here: bool) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h, mut rgba) = wusel_ui::files::decode(drawing(game)?).inspect_err(|e| log::error!("the sign of {game}: {e}")).ok()?;
    if !here {
        for p in rgba.chunks_exact_mut(4) {
            let grey = (u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])) / 10;
            for c in &mut p[..3] {
                *c = ((u32::from(*c) + 2 * grey) / 3) as u8;
            }
            p[3] = (u32::from(p[3]) * 55 / 100) as u8;
        }
    }
    Some((w, h, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ground goes on where the town ends, and the letters on it are light.
    #[test]
    fn the_town_ends_in_the_ground() {
        let all = files();
        assert_eq!([&*all[0].0, &*all[1].0, &*all[2].0], ["once.choice.town", "once.choice.town.tiny", "choice.dark"]);
        let (w, h, town) = wusel_ui::files::decode(&all[0].1).unwrap();
        assert!((h as f32 / w as f32 - SHAPE).abs() < 0.001);
        let dark = wusel_ui::files::decode(&all[2].1).unwrap().2;
        assert!(dark[..3].iter().all(|c| *c < 40) && dark.len() as u32 / 4 > wusel_ui::packed::SMALL * wusel_ui::packed::SMALL);
        for x in (0..w).step_by(16) {
            let at = (((h - 2) * w + x) * 4) as usize;
            assert!((0..3).all(|i| town[at + i].abs_diff(dark[i]) < 6), "{x}: {:?}", &town[at..at + 3]);
        }
        // (what stands behind the pages meanwhile has the shape of the window)
        let land = land().unwrap();
        let shapes = [(1920, 1080), (2400, 1080), (1080, 2400)].map(|s| wusel_ui::files::cut_pixels(&land, s));
        assert_eq!(shapes.map(|s| (s.0, s.1)), [(1920, 1080), (2400, 1080), (486, 1080)]);
    }

    #[test]
    fn every_game_has_a_sign_and_all_are_alike() {
        let sizes: Vec<_> = ["s1", "s2", "s3", "s4", "wl"].map(|g| wusel_ui::files::size(drawing(g).unwrap()).unwrap()).into();
        assert!(sizes.iter().all(|s| *s == sizes[0] && s.0 >= 800), "{sizes:?}");
        let (there, not) = (drawn_sign("s2", true).unwrap(), drawn_sign("s2", false).unwrap());
        let sum = |p: &[u8]| p.iter().skip(3).step_by(4).map(|a| u64::from(*a)).sum::<u64>();
        assert!(sum(&not.2) < sum(&there.2));
        assert!(drawing("s9").is_none());
    }
}
