// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own main menu: the same for every game but for one colour and the name above its entries, which is made from the files of
//! the player's own copy when the look is made ([`Skin::pictures`]). Nothing of the games is in here. What else the menu and a
//! match show of a game's files as it is (its name, its pointer, what it has painted of its campaigns) is here, too.
//!
//! ```no_run
//! use wusel_match::GameId;
//! use wusel_skin_glass::Glass;
//! let look = Glass::new(GameId::S4, std::path::Path::new("the game's folder"), "en");
//! ```
//!
//! | Module | What |
//! |---|---|
//! | [`coat`], [`stuff`] | the look: its colours, and what it makes itself |
//! | [`calm`] | the ground of large pages, on which no pattern is seen |
//! | [`art`] | cutting, joining and enlarging pictures |
//! | [`names`] | the name of a game as large as our menu shows it |
//! | [`s1`], [`s2`], [`s3`], [`s4`], [`wl`] | what is taken from the files of each game |
#![forbid(unsafe_code)]

pub mod art;
pub mod calm;
pub mod coat;
mod names;
pub mod s1;
pub mod s2;
pub mod s3;
pub mod s4;
pub mod stuff;
pub mod wl;

pub use names::Keep;
pub use s2::world;
pub use s4::Paintings;

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_menu::usual;
use wusel_ui::{
    node::Node,
    page::Page,
    screen::Room,
    skin::{Backdrop, Skin},
    theme::Theme,
};

/// The games that have a menu, the one most people begin with first.
pub const GAMES: [GameId; 5] = [GameId::S4, GameId::S3, GameId::S2, GameId::S1, GameId::Wl];

/// The language of the pictures of the games for somebody who reads this one.
pub fn language_of(language: &str) -> &'static str {
    match language {
        "de" => "de",
        "fr" => "fr",
        _ => "en",
    }
}

/// The look of our menu for one game: see [`coat`].
pub struct Glass {
    game: GameId,
    folder: PathBuf,
    language: String,
    theme: Theme,
    /// There is a picture of its name; if not, it is written in letters.
    named: bool,
    /// See [`Glass::keeping`].
    keep: Keep,
    /// See [`Glass::worn`].
    worn: Option<Box<[Theme; 2]>>,
}

impl Glass {
    /// `folder`: where the game is, for its name. An incomplete copy has none.
    pub fn new(game: GameId, folder: &Path, language: &str) -> Glass {
        let mut theme = Theme::default();
        // our own file belongs to the program: a mistake shows in the tests
        if let Err(e) = theme.read(&coat::theme(game)) {
            log::error!("our theme for {game:?}, {e}");
        }
        let named = match game {
            GameId::S4 => s4::is_there(folder),
            GameId::S3 => s3::is_there(folder),
            GameId::S2 => s2::logo(folder, language).is_ok(),
            GameId::S1 => s1::is_there(folder),
            GameId::Wl => wl::is_there(folder),
        };
        Glass { game, folder: folder.into(), language: language.into(), theme, named, keep: |_, make| make(), worn: None }
    }

    /// Where the large name of the game is kept.
    pub fn keeping(self, keep: Keep) -> Glass {
        Glass { keep, ..self }
    }

    /// The statistics and the bar of the time over a match have its colours, too, and not those they have over every game.
    pub fn worn(self) -> Glass {
        let worn = Some(Box::new(usual::worn(&format!("{}row.line = 0\n", coat::theme(self.game)))));
        Glass { worn, ..self }
    }
}

/// The copy from whose files the name of a game is taken, of these, the one in use first: only Settlers II is often
/// incomplete.
pub fn with_name<'a>(game: GameId, copies: &'a [PathBuf], language: &str) -> Option<&'a PathBuf> {
    let has = |which: Option<&'static str>| copies.iter().find(|c| which.is_some_and(|w| s2::name_in(c, language) == Some(w)));
    let own = if language == "de" { Some(s2::NAMES[0]) } else { None };
    if game != GameId::S2 { copies.first() } else { has(own).or_else(|| has(Some(s2::NAMES[1]))).or(copies.first()) }
}

/// What changes when other files with the name of a game are there: for pictures that are kept.
pub fn name_stamp(game: GameId, folder: &Path) -> u64 {
    if game != GameId::S2 {
        return 0;
    }
    let mut h = DefaultHasher::new();
    for file in s2::NAMES {
        let about = std::fs::metadata(wusel_formats_s2::resolve(folder, file)).ok();
        about.map(|m| (m.len(), m.modified().ok())).hash(&mut h);
    }
    h.finish()
}

/// Its name as it writes it itself.
pub fn logo(game: GameId, folder: &Path, language: &str) -> Option<Image> {
    let made = match game {
        GameId::S4 => s4::logo(folder, language == "de"),
        GameId::S3 => s3::logo(folder, language == "de"),
        GameId::S2 => s2::logo(folder, language),
        GameId::S1 => s1::logo(folder, language),
        GameId::Wl => wl::logo(folder),
    };
    made.inspect_err(|e| log::info!("no name of {game:?}: {e}")).ok()
}

/// Its name as our menu shows it: free of what lies around it, and large. `keep`: see [`Keep`].
pub fn name(game: GameId, folder: &Path, language: &str, keep: Keep) -> Option<Image> {
    names::of(game, folder, language, keep).inspect_err(|e| log::info!("no name of {game:?} for our menu: {e}")).ok()
}

/// The pointer of a game, and the point of it that points.
pub struct Pointer {
    pub image: Image,
    pub at: (u32, u32),
}

/// `None`: here is nothing to make one of. (That of Settlers IV is in its
/// program, that of Settlers III is the system's arrow.)
pub fn pointer(game: GameId, folder: &Path) -> Option<Pointer> {
    let made = match game {
        GameId::S2 => s2::pointer(folder),
        GameId::S1 => s1::pointer(folder),
        GameId::Wl => wl::pointer(folder),
        GameId::S4 | GameId::S3 => return None,
    };
    let (image, at) = made.inspect_err(|e| log::info!("no pointer of {game:?}: {e}")).ok()?;
    if image.w == 0 || image.h == 0 {
        return None;
    }
    let inside = |at: i32, size: u32| at.clamp(0, size as i32 - 1) as u32;
    Some(Pointer { at: (inside(at.0, image.w), inside(at.1, image.h)), image })
}

impl Skin for Glass {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn theme_of(&self, kind: &str) -> Option<&Theme> {
        let [standing, timeline] = &**self.worn.as_ref()?;
        match kind {
            "standing" => Some(standing),
            usual::TIMELINE => Some(timeline),
            _ => None,
        }
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        coat::arrange(page, room, &self.theme, self.named)
    }

    /// The match behind the pages is seen at the right.
    fn backdrop(&self, _page: &Page) -> Backdrop {
        Backdrop::Over("coat.shade".into())
    }

    fn dark(&self) -> [u8; 3] {
        coat::dark()
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        coat::fonts()
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        coat::pictures(self.game, &self.folder, &self.language, self.keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy without the pictures of the front page gets the name from another one, in German rather than in English.
    #[test]
    fn a_name_from_another_copy() {
        let dir = std::env::temp_dir().join(format!("wusel-names-{}", std::process::id()));
        let copies = ["slim", "english", "whole"].map(|n| dir.join(n));
        for (copy, files) in copies.iter().zip([&[][..], &s2::NAMES[1..], &s2::NAMES[..]]) {
            std::fs::create_dir_all(copy.join("GFX/PICS")).unwrap();
            files.iter().for_each(|f| std::fs::write(copy.join(f), "").unwrap());
        }
        let [slim, english, whole] = &copies;
        assert_eq!(with_name(GameId::S2, &copies, "de"), Some(whole));
        assert_eq!(with_name(GameId::S2, &copies, "fr"), Some(english));
        assert_eq!(with_name(GameId::S2, &copies[..2], "de"), Some(english));
        assert_eq!(with_name(GameId::S2, &copies[..1], "de"), Some(slim));
        assert_eq!(with_name(GameId::S3, &copies, "de"), Some(slim));
        // what was kept without the name is made again when it is there
        let before = name_stamp(GameId::S2, slim);
        std::fs::write(slim.join(s2::NAMES[1]), "").unwrap();
        assert_ne!(name_stamp(GameId::S2, slim), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    use wusel_ui::theme::contrast;

    /// Where there is much to read the ground is calm, nearly opaque, and far from the letters.
    #[test]
    fn news_can_be_read() {
        for (game, text) in GAMES.iter().map(|g| (g, coat::theme(*g))) {
            let mut theme = Theme::default();
            theme.read(&text).unwrap();
            let look = theme.named.iter().find(|l| l.0 == "news").map_or(theme.look(wusel_ui::theme::Plate::Bubble), |l| &l.1);
            assert!(look.picture.is_empty() && look.fill[3] >= 0xf0, "{game:?}");
            assert!(contrast(look.fill, look.ink) >= 10.0, "{game:?}: {}", contrast(look.fill, look.ink));
            // (the version lies on the shade below the entries, see `coat`)
            for (name, look) in theme.named.iter().filter(|l| ["version", "plaque"].contains(&&*l.0) && l.1.fill[3] > 0) {
                assert!(look.fill[3] >= 0xe0 && contrast(look.fill, look.ink) >= 7.0, "{game:?}, {name}: {:?} on {:?}", look.ink, look.fill);
            }
        }
    }
}
