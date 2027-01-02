// SPDX-License-Identifier: GPL-3.0-or-later

//! The menus as the original games had them: every page of ours in the look of
//! Settlers I, II, III or IV or of Widelands. Nothing of the games is in here: backgrounds, buttons and
//! figures are cut out of the files of the player's own copy when the look is
//! made ([`Skin::pictures`]), and pieces that repeat themselves make them as
//! wide as any screen.
//!
//! ```no_run
//! use wusel_match::GameId;
//! use wusel_skin_original::Original;
//! let look = Original::new(GameId::S4, std::path::Path::new("the game's folder"), "en").expect("its files");
//! ```
//!
//! | Module | What |
//! |---|---|
//! | [`art`] | cutting, joining and enlarging pictures |
//! | [`coat`], [`stuff`] | our own menus for them, all alike but for what they are made of |
//! | [`calm`] | the ground of large pages, on which no pattern is seen |
//! | [`board`] | what all games need: places on a page, the button of a page |
//! | [`letters`] | a font made of the small pictures the older games have for letters |
//! | [`i`], [`ii`], [`iii`], [`iv`] | Settlers I to IV |
//! | [`icon`] | the picture that the player's own edition of a game has on a desktop |
//! | [`moss`] | the calm ground of the board of Settlers IV |
//! | [`wl`] | Widelands |
#![forbid(unsafe_code)]

pub mod art;
pub mod board;
pub mod calm;
pub mod coat;
pub mod i;
pub mod icon;
pub mod ii;
pub mod iii;
pub mod iv;
pub mod letters;
pub mod moss;
mod names;
pub use names::Keep;
pub mod stuff;
pub mod wl;

pub use ii::world;
pub use iv::Paintings;

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_ui::{
    draw::List,
    node::{Node, space},
    page::Page,
    screen::Room,
    skin::{Backdrop, Skin},
    theme::Theme,
};

/// The games whose menus are here.
pub const GAMES: [GameId; 5] = [GameId::S4, GameId::S3, GameId::S2, GameId::S1, GameId::Wl];

/// The language of the pictures of the games for somebody who reads this one.
pub fn language_of(language: &str) -> &'static str {
    match language {
        "de" => "de",
        "fr" => "fr",
        _ => "en",
    }
}

pub struct Original {
    game: GameId,
    folder: PathBuf,
    language: String,
    theme: Theme,
    /// See [`ii::arrange`].
    named: bool,
    /// See [`Original::fine`].
    fine: bool,
    /// See [`Original::drawn`].
    drawn: bool,
    /// See [`Original::keeping`].
    keep: Keep,
}

impl Original {
    /// `None`: the files of this game are not in this folder.
    pub fn new(game: GameId, folder: &Path, language: &str) -> Option<Original> {
        Original::is_there(game, folder).then(|| Original::with(game, folder, language, theme_of(game)))
    }

    /// The files its look is made of are in this folder.
    pub fn is_there(game: GameId, folder: &Path) -> bool {
        match game {
            GameId::S4 => iv::is_there(folder),
            GameId::S3 => iii::is_there(folder),
            GameId::S2 => ii::is_there(folder),
            GameId::S1 => i::is_there(folder),
            GameId::Wl => wl::is_there(folder),
        }
    }

    /// With another theme file, to try one.
    pub fn with(game: GameId, folder: &Path, language: &str, text: &str) -> Original {
        let mut theme = Theme::default();
        // our own file belongs to the program: a mistake shows in the tests
        let pieces: String = stretched(game).iter().map(|p| format!("look.{p} = quiet\nlook.{p}.picture = {p}\n")).collect();
        for part in [text, &pieces] {
            if let Err(e) = theme.read(part) {
                log::error!("the theme of {game:?}, {e}");
            }
        }
        let named = game == GameId::S2 && ii::has_name(folder, language);
        Original { game, folder: folder.into(), language: language.into(), theme, named, fine: false, drawn: false, keep: |_, make| make() }
    }

    /// Finer pictures, if the player has put some into the folder of the game: those of the HD patch
    /// for Settlers IV.
    pub fn fine(self, fine: bool) -> Original {
        Original { fine, ..self }
    }

    /// Where the large name of the game above our own menu is kept.
    pub fn keeping(self, keep: Keep) -> Original {
        Original { keep, ..self }
    }

    /// Our own menu for this game in place of the one it had: see [`coat`].
    pub fn drawn(self) -> Original {
        let mut theme = Theme::default();
        if let Err(e) = theme.read(&coat::theme(self.game)) {
            log::error!("our theme for {:?}, {e}", self.game);
        }
        // (an incomplete copy has no name: then it is written in letters)
        let named = match self.game {
            GameId::S2 => ii::logo(&self.folder, &self.language).is_ok(),
            game => Original::is_there(game, &self.folder),
        };
        Original { theme, drawn: true, named, ..self }
    }
}

pub fn theme_of(game: GameId) -> &'static str {
    match game {
        GameId::S4 => iv::THEME,
        GameId::S3 => iii::THEME,
        GameId::S2 => ii::THEME,
        GameId::S1 => i::THEME,
        GameId::Wl => wl::THEME,
    }
}

/// What it is chosen by: the icon of the player's own edition ([`icon`]), or else its name ([`logo`]).
/// `copies`: where it is, the copy in use first.
pub fn emblem(game: GameId, copies: &[PathBuf], language: &str, fine: bool) -> Option<Image> {
    icon::of(game, copies).or_else(|| logo(game, copies.first()?, language, fine))
}

/// The copy from whose files the name of a game is taken, of these, the one in use first: only Settlers II is often
/// incomplete.
pub fn with_name<'a>(game: GameId, copies: &'a [PathBuf], language: &str) -> Option<&'a PathBuf> {
    let has = |which: Option<&'static str>| copies.iter().find(|c| which.is_some_and(|w| ii::name_in(c, language) == Some(w)));
    let own = if language == "de" { Some(ii::NAMES[0]) } else { None };
    if game != GameId::S2 { copies.first() } else { has(own).or_else(|| has(Some(ii::NAMES[1]))).or(copies.first()) }
}

/// What changes when other files with the name of a game are there: for pictures that are kept.
pub fn name_stamp(game: GameId, folder: &Path) -> u64 {
    if game != GameId::S2 {
        return 0;
    }
    let mut h = DefaultHasher::new();
    for file in ii::NAMES {
        let about = std::fs::metadata(wusel_formats_s2::resolve(folder, file)).ok();
        about.map(|m| (m.len(), m.modified().ok())).hash(&mut h);
    }
    h.finish()
}

/// Its name as it writes it itself. `fine`: as [`Original::fine`].
pub fn logo(game: GameId, folder: &Path, language: &str, fine: bool) -> Option<Image> {
    let made = match game {
        GameId::S4 => iv::logo(folder, language == "de", fine),
        GameId::S3 => iii::logo(folder, language == "de"),
        GameId::S2 => ii::logo(folder, language),
        GameId::S1 => i::logo(folder, language),
        GameId::Wl => wl::logo(folder),
    };
    made.inspect_err(|e| log::info!("no name of {game:?}: {e}")).ok()
}

/// Its name as our own menu for it shows it: free of what lies around it, and large. `keep`: see [`Keep`].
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
        GameId::S2 => ii::pointer(folder),
        GameId::S1 => i::pointer(folder),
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

fn stretched(game: GameId) -> &'static [&'static str] {
    match game {
        GameId::S4 => &iv::STRETCHED,
        GameId::S3 => &iii::STRETCHED,
        GameId::S2 => &ii::STRETCHED,
        GameId::S1 => &i::STRETCHED,
        GameId::Wl => &[],
    }
}

impl Skin for Original {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        if self.drawn {
            return coat::arrange(page, room, &self.theme, self.named);
        }
        match self.game {
            GameId::S4 => iv::arrange(page, room, &self.theme, self.fine),
            GameId::S3 => iii::arrange(page, room, &self.theme),
            GameId::S2 => ii::arrange(page, room, &self.theme, self.named),
            GameId::S1 => i::arrange(page, room, &self.theme),
            GameId::Wl => wl::arrange(page, room, &self.theme),
        }
    }

    /// In our own menus the match behind the pages is seen at the right.
    fn backdrop(&self, _page: &Page) -> Backdrop {
        let b = &self.theme.backdrop;
        match () {
            _ if self.drawn => Backdrop::Over("coat.shade".into()),
            _ if b.is_empty() => Backdrop::Live,
            _ => Backdrop::Picture(b.clone()),
        }
    }

    fn dark(&self) -> [u8; 3] {
        if self.drawn { coat::dark(self.game) } else { [25, 38, 48] }
    }

    /// In Settlers IV the help stands on the board like every other page.
    fn builds(&self, page: &Page) -> bool {
        self.game == GameId::S4 && !self.drawn && &*page.kind == "help"
    }

    fn alive(&self, list: &mut List, now: f64, calm: bool) -> f64 {
        if self.game == GameId::S4 && !self.drawn { iv::alive(list, now, calm) } else { f64::INFINITY }
    }

    fn frames(&self) -> bool {
        // (our own menus arrange their pages as all our looks do)
        !self.drawn
    }

    /// The page of Settlers IV ends above the help; the land of the others goes on behind it.
    fn ground(&self, _room: &Room, _high: f32) -> Option<Node> {
        (self.game == GameId::S4 && !self.drawn).then(|| space().look("below").fill().bleed())
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        if self.drawn {
            return coat::fonts();
        }
        let made = match self.game {
            GameId::S2 => ii::fonts(&self.folder),
            GameId::S1 => i::fonts(&self.folder),
            _ => Ok(Vec::new()),
        };
        let all = made.unwrap_or_else(|e| {
            log::error!("the menu of {:?} has only our letters: {e}", self.game);
            Vec::new()
        });
        all.into_iter().map(|(name, file)| (name, file.into())).collect()
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        if self.drawn {
            return coat::pictures(self.game, &self.folder, &self.language, self.keep);
        }
        let german = self.language == "de";
        let made = match self.game {
            GameId::S4 => iv::pictures(&self.folder, german, self.fine),
            GameId::S3 => iii::pictures(&self.folder, german),
            GameId::S2 => ii::pictures(&self.folder, &self.language),
            GameId::S1 => i::pictures(&self.folder, &self.language),
            GameId::Wl => wl::pictures(&self.folder),
        };
        made.unwrap_or_else(|e| {
            log::error!("the menu of {:?} has no pictures: {e}", self.game);
            Vec::new()
        })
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
        for (copy, files) in copies.iter().zip([&[][..], &ii::NAMES[1..], &ii::NAMES[..]]) {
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
        std::fs::write(slim.join(ii::NAMES[1]), "").unwrap();
        assert_ne!(name_stamp(GameId::S2, slim), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    use wusel_ui::theme::contrast;

    /// Where there is much to read the ground is calm, nearly opaque, and far from the letters: in the
    /// originals' looks and in our own menus for them.
    #[test]
    fn news_can_be_read() {
        for (game, text) in GAMES.iter().flat_map(|g| [(g, theme_of(*g).to_string()), (g, coat::theme(*g))]) {
            let mut theme = Theme::default();
            theme.read(&text).unwrap();
            let look = theme.named.iter().find(|l| l.0 == "news").map_or(theme.look(wusel_ui::theme::Plate::Bubble), |l| &l.1);
            assert!(look.picture.is_empty() && look.fill[3] >= 0xf0, "{game:?}");
            assert!(contrast(look.fill, look.ink) >= 10.0, "{game:?}: {}", contrast(look.fill, look.ink));
            // the version, read or not, lies on the picture of the start page
            // (in ours it lies on the shade below the entries, see `coat`)
            for (name, look) in theme.named.iter().filter(|l| ["version", "plaque"].contains(&&*l.0) && l.1.fill[3] > 0) {
                assert!(look.fill[3] >= 0xe0 && contrast(look.fill, look.ink) >= 7.0, "{game:?}, {name}: {:?} on {:?}", look.ink, look.fill);
            }
        }
    }
}
