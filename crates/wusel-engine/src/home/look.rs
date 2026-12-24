// SPDX-License-Identifier: GPL-3.0-or-later

//! How the pages look: one of our looks, or the menu of an original game, made from its files.

use super::{drawn, gather};
use crate::{options, settings};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use wusel_match::{GameId, files};
use wusel_menu::{usual::Usual, world::tag};
use wusel_skin_living::Living;
use wusel_skin_oak::Oak;
use wusel_skin_original::{GAMES, Original};
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_skin_village::Village;
use wusel_ui::skin::{Plain, Skin};

/// Which look it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Which {
    /// By the number of the option `menu`. 0: the plain one, if no original game can lend its own.
    Ours(i32),
    /// Of this game, with its name in German or not.
    Original(GameId, bool),
}

/// What the player has asked for; the look follows from it and the games that are here.
#[derive(Clone, PartialEq)]
pub(super) struct Asked {
    option: i32,
    game: Option<String>,
    german: bool,
}

/// This game can lend its menu.
fn lends(g: GameId) -> bool {
    files::folder(g).is_some_and(|f| Original::is_there(g, &f))
}

/// The original game whose menu it is: of the match it lies over, else the one chosen last, else
/// the first that is here.
fn original(over: Option<GameId>) -> Option<GameId> {
    if over.is_some() {
        return over.filter(|g| lends(*g));
    }
    let kept = settings::get().original.and_then(|t| gather::game_of(&t));
    kept.into_iter().chain(GAMES).find(|g| lends(*g))
}

impl Asked {
    /// Cheap enough for every picture.
    pub fn now() -> Asked {
        match options::value("menu") {
            0 => Asked { option: 0, game: settings::get().original, german: crate::tr::language() == "de" },
            option => Asked { option, game: None, german: false },
        }
    }

    /// Looks at the disk. `over`: the game of the match that runs behind the pages.
    pub fn which(&self, over: Option<GameId>) -> Which {
        match self.option {
            0 => original(over).map_or(Which::Ours(0), |g| Which::Original(g, self.german)),
            n => Which::Ours(n),
        }
    }
}

impl Which {
    pub fn now(over: Option<GameId>) -> Which {
        Asked::now().which(over)
    }

    /// The pages show only this game.
    pub fn only(self, over: Option<GameId>) -> Option<GameId> {
        match self {
            Which::Original(g, _) => Some(g),
            Which::Ours(0) => over,
            Which::Ours(_) => None,
        }
    }

    /// For its files on the disk: another name if its pictures are others.
    pub fn name(self) -> String {
        match self {
            Which::Ours(n) => n.to_string(),
            Which::Original(g, german) => {
                let mut h = DefaultHasher::new();
                files::folder(g).hash(&mut h);
                format!("{}{}{:x}", tag(g), if german { "de" } else { "" }, h.finish() as u32)
            }
        }
    }

    /// Pixels per unit its pictures are drawn for. (Those of the games have their own size.)
    pub fn unit(self, unit: f32) -> f32 {
        if matches!(self, Which::Original(..)) { 1.0 } else { unit }
    }

    pub fn skin(self, unit: f32) -> Rc<dyn Skin> {
        match self {
            Which::Ours(1) => Rc::new(Living::new()),
            Which::Ours(2) => Rc::new(Storybook::new(unit)),
            Which::Ours(3) => Rc::new(Toybox::new("Wusel Engine", unit)),
            Which::Ours(4) => Rc::new(Village::new()),
            Which::Ours(5) => Rc::new(Oak::new()),
            Which::Original(g, german) => {
                let language = if german { "de" } else { "en" };
                match files::folder(g).and_then(|f| Original::new(g, &f, language)) {
                    Some(o) => Rc::new(o),
                    // (they are gone since then)
                    None => Which::Ours(0).skin(unit),
                }
            }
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
}

impl Look {
    pub fn new(unit: f32, over: Option<GameId>) -> Self {
        Self::of(Which::now(over), unit)
    }

    pub fn of(which: Which, unit: f32) -> Self {
        let skin = Rc::new(Usual(which.skin(unit), Some(Box::new(move || drawn::all(which, unit)))));
        Self { which, unit, skin, asked: Asked::now() }
    }

    /// Another one is wanted, or its pictures are too coarse or too fine now.
    pub fn next(&mut self, unit: f32, over: Option<GameId>) -> Option<Which> {
        let asked = Asked::now();
        let which = if asked == self.asked { self.which } else { asked.which(over) };
        self.asked = asked;
        let other = which != self.which || !(0.8..1.25).contains(&(which.unit(unit) / which.unit(self.unit)));
        other.then_some(which)
    }

    /// Games have come or gone.
    pub fn ask_again(&mut self) {
        self.asked.option = -1;
    }
}
