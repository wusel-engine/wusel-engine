// SPDX-License-Identifier: GPL-3.0-or-later

//! How the pages look: one of our looks, or the menu of an original game, made from its files.

use super::{drawn, gather, matching};
use crate::{options, settings};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use wusel_match::{GameId, files};
use wusel_menu::{usual::Usual, world::tag};
use wusel_skin_living::Living;
use wusel_skin_oak::Oak;
use wusel_skin_original::{GAMES, Original, language_of};
use wusel_skin_stone::{Stone, folk_of};
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_skin_village::Village;
use wusel_ui::skin::{Plain, Skin};

/// Its number in the option `menu`.
pub const VILLAGE: i32 = 4;

/// Which look it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Which {
    /// By the number of the option `menu`. 0: the plain one, if no original game can lend its own.
    Ours(i32),
    /// Number 6, built by the masons of the people somebody played last.
    Stone(&'static str),
    /// Of this game, with its name in one of its own languages. `true`: with finer pictures, if the
    /// player has them.
    Original(GameId, &'static str, bool),
    /// Our own menu for this game, with its name in this language.
    Drawn(GameId, &'static str),
}

/// What the pages lie over.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Under {
    /// The game of the match that runs behind them.
    pub game: Option<GameId>,
    /// They belong to that match, such as its chains of goods: they are pages of its game, whatever
    /// the menu looks like.
    pub part: bool,
    /// They wear what the panels of its game are made of ([`matching`]), if its files are here.
    pub dressed: bool,
}

/// What the player has asked for; the look follows from it and the games that are here.
#[derive(Clone, PartialEq)]
pub(super) struct Asked {
    option: i32,
    game: Option<String>,
    language: &'static str,
    folk: &'static str,
    guests: bool,
    fine: bool,
    drawn: bool,
    under: Under,
}

/// The pictures of the HD patch are wanted, in matches and so in the menu, too.
pub(super) fn fine() -> bool {
    options::value("hd_graphics") > 0
}

/// The people somebody played last.
fn played() -> String {
    settings::get().last_tribe.unwrap_or_default()
}

/// This game can lend its menu: ours for it needs nothing of its files, not even its name.
fn lends(g: GameId) -> bool {
    files::folder(g).is_some_and(|f| options::on("menus_drawn") || Original::is_there(g, &f))
}

/// The original game whose menu it is: of the match it lies over, else the one chosen last, else
/// the first that is here. The match of a guest looks like the game it is played in.
fn original(over: Option<GameId>) -> Option<GameId> {
    if over.is_some() && !options::on("guests") {
        return over.filter(|g| lends(*g));
    }
    let kept = settings::get().original.and_then(|t| gather::game_of(&t));
    kept.into_iter().chain(GAMES).find(|g| lends(*g))
}

/// The game the player is at home in, if the others are its guests: their matches look like it as
/// far as they can.
pub(super) fn host() -> Option<GameId> {
    Which::now(Under::default()).only(Under::default()).filter(|_| options::on("guests"))
}

impl Asked {
    /// Cheap enough for every picture.
    pub fn now(under: Under) -> Asked {
        // (the setup is made for this one, whatever the program looks like later)
        let option = if crate::setup::wanted() { VILLAGE } else { options::value("menu") };
        let plain = Asked { option, game: None, language: "", folk: if option == 6 { folk_of(&played()) } else { "" }, guests: false, fine: false, drawn: false, under };
        if option != 0 && !under.part {
            return plain;
        }
        let game = if option == 0 { settings::get().original } else { None };
        Asked { game, language: language_of(&crate::tr::language()), guests: options::on("guests"), fine: fine(), drawn: options::on("menus_drawn"), ..plain }
    }

    /// Looks at the disk.
    pub fn which(&self) -> Which {
        let of = |g: GameId| match self.drawn {
            true => Which::Drawn(g, self.language),
            false => Which::Original(g, self.language, self.fine && g == GameId::S4 && crate::hd::folder().is_some()),
        };
        if self.option != 0
            && self.under.part
            && let Some(g) = self.under.game.filter(|g| lends(*g))
        {
            return of(g);
        }
        match self.option {
            0 => original(self.under.game).map_or(Which::Ours(0), of),
            6 => Which::Stone(self.folk),
            n => Which::Ours(n),
        }
    }
}

impl Which {
    pub fn now(under: Under) -> Which {
        Asked::now(under).which()
    }

    /// The pages show only this game.
    pub fn only(self, under: Under) -> Option<GameId> {
        match self {
            // (the menu itself has another look)
            Which::Original(..) | Which::Drawn(..) if under.part && options::value("menu") != 0 => None,
            Which::Original(g, ..) | Which::Drawn(g, _) => Some(g),
            Which::Ours(0) => under.game,
            Which::Ours(_) | Which::Stone(_) => None,
        }
    }

    /// For its files on the disk: another name if its pictures are others.
    pub fn name(self) -> String {
        match self {
            Which::Ours(n) => n.to_string(),
            Which::Stone(folk) => folk.into(),
            Which::Original(g, language, fine) => {
                let mut h = DefaultHasher::new();
                files::folder(g).hash(&mut h);
                format!("{}{language}{}{:x}", tag(g), if fine { "-fine-" } else { "" }, h.finish() as u32)
            }
            Which::Drawn(g, language) => {
                let mut h = DefaultHasher::new();
                files::folder(g).hash(&mut h);
                format!("drawn-{}{language}{:x}", tag(g), h.finish() as u32)
            }
        }
    }

    /// Pixels per unit its pictures are drawn for. (Those of the games have their own size.)
    pub fn unit(self, unit: f32) -> f32 {
        if matches!(self, Which::Original(..) | Which::Drawn(..)) { 1.0 } else { unit }
    }

    pub fn skin(self, unit: f32) -> Rc<dyn Skin> {
        match self {
            Which::Ours(1) => Rc::new(Living::new()),
            Which::Ours(2) => Rc::new(Storybook::new(unit)),
            Which::Ours(3) => Rc::new(Toybox::new("Wusel Engine", unit)),
            Which::Ours(VILLAGE) => Rc::new(Village::new()),
            Which::Ours(5) => Rc::new(Oak::new()),
            Which::Stone(_) => Rc::new(Stone::new(&played())),
            Which::Original(g, language, fine) => {
                match files::folder(g).and_then(|f| Original::new(g, &f, language)) {
                    Some(o) => Rc::new(o.fine(fine)),
                    // (they are gone since then)
                    None => Which::Ours(0).skin(unit),
                }
            }
            // (it needs nothing of what an old menu was made of)
            Which::Drawn(g, language) => match files::folder(g).map(|f| Original::with(g, &f, language, "")) {
                Some(o) => Rc::new(o.drawn()),
                None => Which::Ours(0).skin(unit),
            },
            Which::Ours(_) => {
                let night = include_str!("../../../wusel-ui/examples/pages/night.theme");
                Rc::new(Plain::read(night, Vec::new()).expect("our own theme"))
            }
        }
    }
}

/// The look the player has chosen, made for a screen with so many pixels per
/// unit.
pub(super) struct Look {
    pub which: Which,
    pub unit: f32,
    pub skin: Rc<dyn Skin>,
    /// What it was made for.
    asked: Asked,
    /// It is that of a match, whatever the menu looks like.
    fixed: bool,
}

impl Look {
    pub fn new(unit: f32, under: Under) -> Self {
        match under.game.filter(|_| under.dressed) {
            Some(game) => Self::over(game, unit),
            None => Self::of(Which::now(under), unit, under),
        }
    }

    /// Its pictures are its own, and nothing has to be drawn for it.
    pub fn is_fixed(&self) -> bool {
        self.fixed
    }

    pub fn of(which: Which, unit: f32, under: Under) -> Self {
        let skin = Rc::new(Usual(which.skin(unit), Some(Box::new(move || drawn::all(which, unit)))));
        Self { which, unit, skin, asked: Asked::now(under), fixed: false }
    }

    /// That of the game below, for what lies over its match, or that of the menu where its pictures
    /// are missing.
    pub fn over(game: GameId, unit: f32) -> Self {
        match matching::skin(game) {
            Some(skin) => {
                let under = Under::default();
                Self { which: Which::now(under), unit, skin, asked: Asked::now(under), fixed: true }
            }
            None => Self::new(unit, Under::default()),
        }
    }

    /// Another one is wanted, or its pictures are too coarse or too fine now.
    pub fn next(&mut self, unit: f32, under: Under) -> Option<Which> {
        if self.fixed {
            return None;
        }
        let asked = Asked::now(under);
        let which = if asked == self.asked { self.which } else { asked.which() };
        self.asked = asked;
        let other = which != self.which || !(0.8..1.25).contains(&(which.unit(unit) / which.unit(self.unit)));
        other.then_some(which)
    }

    /// Games have come or gone.
    pub fn ask_again(&mut self) {
        self.asked.option = -1;
    }
}
