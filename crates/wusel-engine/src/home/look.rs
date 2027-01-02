// SPDX-License-Identifier: GPL-3.0-or-later

//! How the pages look: the menu of the game somebody is in, or what the program has before that.

use super::{drawn, gather, matching, seen};
use crate::{options, settings};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use wusel_match::{GameId, files, lends};
use wusel_menu::{usual::Usual, world::tag};
use wusel_skin_glass::{GAMES, Glass, language_of};
use wusel_skin_village::Village;
use wusel_ui::skin::{Plain, Skin};

/// Which look it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Which {
    /// The program is being installed, or a newer version of it comes.
    Village,
    /// The menu of this game, with its name in this language.
    Glass(GameId, &'static str),
    /// No game is here.
    Plain,
}

/// What the pages lie over.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Under {
    /// The game of the match that runs behind them.
    pub game: Option<GameId>,
    /// They belong to that match, such as its chains of goods: they are pages of its game.
    pub part: bool,
    /// They wear what the panels of its game are made of ([`matching`]), if its files are here.
    pub dressed: bool,
    /// The program has just begun, and a newer version of it comes before everything else: nobody is in the menu of a
    /// game yet, so that page has our own look, as the setup has.
    pub before: bool,
}

/// What the look follows from, with the games that are here.
#[derive(Clone, PartialEq)]
pub(super) struct Asked {
    /// The program is only being installed, or a newer version of it is coming: that has a look of its own.
    setup: bool,
    game: Option<String>,
    language: &'static str,
    guests: bool,
    /// See [`has_ours`].
    ours: bool,
    under: Under,
    /// Games have come or gone since then.
    stale: bool,
}

/// The copy of a game from whose files its name comes: another one if the one in use lacks it.
pub(super) fn with_name(g: GameId, language: &str) -> Option<PathBuf> {
    wusel_skin_glass::with_name(g, &lends::copies_of(g), language).cloned()
}

/// This game has a menu here: it needs nothing of its files, not even its name.
fn lends(g: GameId) -> bool {
    files::folder(g).is_some()
}

/// The game whose menu it is: of the match it lies over, else the one chosen last, else
/// the first that is here. The match of a guest looks like the game it is played in.
fn original(over: Option<GameId>) -> Option<GameId> {
    if over.is_some() && !options::on("guests") {
        return over.filter(|g| lends(*g));
    }
    let kept = settings::get().original.and_then(|t| gather::game_of(&t));
    kept.into_iter().chain(GAMES).find(|g| (over == Some(*g) || gather::offered(*g)) && lends(*g))
}

/// The game the player is at home in, if the others are its guests: their matches look like it as
/// far as they can.
pub(super) fn host() -> Option<GameId> {
    Which::now(Under::default()).only(Under::default()).filter(|_| options::on("guests"))
}

/// It is a part of a match of Settlers IV with our own interface.
fn has_ours(under: Under) -> bool {
    under.part && crate::flat::of(under.game).ours
}

impl Asked {
    /// Cheap enough for every picture.
    pub fn now(under: Under) -> Asked {
        Asked {
            setup: crate::setup::wanted() || under.before,
            game: settings::get().original,
            language: language_of(&crate::tr::language()),
            guests: options::on("guests"),
            ours: has_ours(under),
            under,
            stale: false,
        }
    }

    /// Looks at the disk.
    pub fn which(&self) -> Which {
        match self.setup {
            true => Which::Village,
            false => original(self.under.game).map_or(Which::Plain, |g| Which::Glass(g, self.language)),
        }
    }
}

/// A copy, and what of it may come later: a look that lacked something is not kept for good.
fn made_of(g: GameId, copy: Option<PathBuf>) -> (Option<PathBuf>, u64) {
    let stamp = copy.as_ref().map_or(0, |c| wusel_skin_glass::name_stamp(g, c));
    (copy, stamp)
}

impl Which {
    /// The menu of this game, whichever somebody is in.
    pub(super) fn of_game(g: GameId) -> Which {
        Which::Glass(g, language_of(&crate::tr::language()))
    }

    pub fn now(under: Under) -> Which {
        Asked::now(under).which()
    }

    /// The pages show only this game.
    pub fn only(self, under: Under) -> Option<GameId> {
        match self {
            Which::Glass(g, _) => Some(g),
            Which::Plain => under.game,
            Which::Village => None,
        }
    }

    /// For its files on the disk: another name if its pictures are others.
    pub fn name(self) -> String {
        match self {
            Which::Village => "village".into(),
            Which::Plain => "plain".into(),
            Which::Glass(g, language) => {
                let mut h = DefaultHasher::new();
                made_of(g, with_name(g, language)).hash(&mut h);
                format!("glass-{}{language}{:x}", tag(g), h.finish() as u32)
            }
        }
    }

    /// Pixels per unit its pictures are drawn for. (Those of the games have their own size.)
    pub fn unit(self, unit: f32) -> f32 {
        if matches!(self, Which::Glass(..)) { 1.0 } else { unit }
    }

    pub fn skin(self) -> Rc<dyn Skin> {
        self.over(false)
    }

    /// `ours`: over a match whose statistics have the colours of its menu, too.
    fn over(self, ours: bool) -> Rc<dyn Skin> {
        match self {
            Which::Village => Rc::new(Village::new()),
            Which::Glass(g, language) => match with_name(g, language) {
                Some(f) => {
                    let look = Glass::new(g, &f, language).keeping(seen::name_or_make);
                    Rc::new(if ours { look.worn() } else { look })
                }
                // (its files are gone since then)
                None => Which::Plain.skin(),
            },
            Which::Plain => {
                let night = include_str!("../../../wusel-ui/examples/pages/night.theme");
                Rc::new(Plain::read(night, Vec::new()).expect("our own theme"))
            }
        }
    }
}

/// The look of the pages, made for a screen with so many pixels per
/// unit.
pub(super) struct Look {
    pub which: Which,
    pub unit: f32,
    pub skin: Rc<dyn Skin>,
    /// What it was made for.
    asked: Asked,
    /// It is that of a match, whatever the menu looks like.
    fixed: bool,
    /// The interface was ours when it was made ([`crate::flat::is_ours`]).
    ours: bool,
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
        let skin = which.over(has_ours(under));
        let skin = Rc::new(Usual(skin, Some(Box::new(move || drawn::all(which, unit)))));
        Self { which, unit, skin, asked: Asked::now(under), fixed: false, ours: crate::flat::is_ours() }
    }

    /// That of the game below, for what lies over its match, or that of the menu where its pictures
    /// are missing.
    pub fn over(game: GameId, unit: f32) -> Self {
        // (with our own interface IV has the colours of our menus, and nothing has to be read or drawn for them)
        let ours = || Rc::new(Usual(Rc::new(Glass::new(game, Path::new(""), "en").worn()), Some(Box::new(Vec::new)))) as Rc<dyn Skin>;
        let skin = if crate::flat::of(Some(game)).ours { Some(ours()) } else { matching::skin(game) };
        match skin {
            Some(skin) => {
                let under = Under::default();
                Self { which: Which::now(under), unit, skin, asked: Asked::now(under), fixed: true, ours: crate::flat::is_ours() }
            }
            None => Self::new(unit, Under::default()),
        }
    }

    /// Another one is wanted, or its pictures are too coarse or too fine now.
    pub fn next(&mut self, unit: f32, under: Under) -> Option<Which> {
        if self.fixed {
            // (the interface can be changed while the match runs)
            let changed = self.ours != crate::flat::is_ours();
            return changed.then_some(self.which);
        }
        let asked = Asked::now(under);
        let which = if asked == self.asked { self.which } else { asked.which() };
        let worn = self.asked.ours;
        self.asked = asked;
        let other = which != self.which || worn != self.asked.ours || !(0.8..1.25).contains(&(which.unit(unit) / which.unit(self.unit)));
        other.then_some(which)
    }

    /// Games have come or gone.
    pub fn ask_again(&mut self) {
        self.asked.stale = true;
    }
}
