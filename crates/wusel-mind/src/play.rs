// SPDX-License-Identifier: GPL-3.0-or-later

//! From a recipe to a computer player of a match ([`wusel_match::ai`]).

use crate::mind::Mind;
use crate::recipe::Recipe;
use crate::s2::{self, S2Eyes, S2Hands};
use crate::s4::{self, S4Eyes, S4Hands};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::Arc;
use wusel_match::ai::{About, Ai, Brain, Cheat, Computer, Gift, Lasting, Seat, tribes_of};
use wusel_match::setup::DARK_TRIBE;
use wusel_match::{GameId, Match, Order};

/// Games in which minds can play.
pub const GAMES: [GameId; 2] = [GameId::S4, GameId::S2];

/// A computer player made of a recipe.
pub struct Made {
    about: About,
    recipe: Recipe,
    /// Empty: part of the program.
    text: String,
}

impl Made {
    /// `None`: none of its games can be played with it.
    pub fn new(recipe: Recipe) -> Option<Made> {
        let text = recipe.to_text();
        Made::with(recipe, text)
    }

    /// One of the engine's own styles.
    pub fn built_in(recipe: Recipe) -> Option<Made> {
        Made::with(recipe, String::new())
    }

    fn with(recipe: Recipe, text: String) -> Option<Made> {
        let games: Vec<GameId> = recipe.game_ids().into_iter().filter(|g| GAMES.contains(g)).collect();
        let cheats = recipe.cheats();
        let possible = |c: &Cheat| Cheat::GIFTS.contains(c) || *c == Cheat::Sight || games.contains(&GameId::S4);
        let about = About {
            id: recipe.id.clone(),
            name: recipe.name.clone(),
            author: recipe.author.clone(),
            text: recipe.about.clone(),
            // (the Dark Tribe too, where the match has it)
            tribes: tribes_of(&games).into_iter().chain(games.contains(&GameId::S4).then_some(DARK_TRIBE)).collect(),
            levels: ["easy", "normal", "hard"].map(String::from).to_vec(),
            choices: Cheat::ALL.into_iter().filter(|c| possible(c) && !cheats.contains(c)).collect(),
            cheats: cheats.into_iter().filter(possible).map(|c| (1, c)).collect(),
            original: false,
        };
        (!about.tribes.is_empty()).then_some(Made { about, recipe, text })
    }

    pub fn its_recipe(&self) -> &Recipe {
        &self.recipe
    }
}

impl Ai for Made {
    fn about(&self) -> &About {
        &self.about
    }

    fn recipe(&self) -> String {
        self.text.clone()
    }

    fn gifts(&self) -> Vec<Gift> {
        self.about.cheats.iter().filter_map(|c| self.recipe.gift(c.1)).collect()
    }

    fn has_tempers(&self) -> bool {
        true
    }

    fn begin(&self, seat: Seat, m: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Player::new(&self.recipe, seat, m, memory))
    }
}

/// For [`wusel_match::ai::set_maker`]: the computer player of a recipe that came with a seat,
/// from whomever. It cannot pass for one of the engine's own.
pub fn make(text: &str) -> Option<Arc<dyn Ai>> {
    let (recipe, _) = Recipe::read(text).ok()?;
    if !recipe.has_own_id() {
        return None;
    }
    // the seat shows exactly the text that was sent
    Some(Arc::new(Made::with(recipe, text.to_owned())?))
}

/// The computer player against which others are measured, at a level from 1 to 3: in Settlers IV
/// that of its rules, in Settlers II the one that does the work for minds.
pub fn usual(game: GameId, level: u8) -> Computer {
    match game {
        GameId::S2 => Computer::new(S2_USUAL, level.clamp(1, 3) + 1),
        _ => Computer::new(wusel_match::ai::S4_OWN, level),
    }
}

const S2_USUAL: &str = "aijh";

/// It need not be registered already.
pub(crate) fn know_the_usual() {
    if wusel_match::ai::find(&Computer::new(S2_USUAL, 1)).is_none() {
        wusel_ai_s2::register();
    }
}

/// Once, when the program starts: recipes that come with a match work, and the engine's own
/// styles can be chosen. (Those of the player are registered as the store reads them.)
pub fn install() {
    wusel_match::ai::set_maker(make);
    know_the_usual();
    for style in crate::styles::all() {
        if let Some(made) = Made::built_in(style) {
            wusel_match::ai::register(made);
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Memory {
    mind: Vec<u8>,
    body: Vec<u8>,
}

/// What does the work, by game.
enum Body {
    S4(RefCell<s4::Body>),
    S2(Box<RefCell<s2::Body>>),
    /// Nobody can play this.
    None,
}

/// One seat in a running match.
pub struct Player {
    mind: Mind,
    body: Body,
    second: Option<u32>,
    knocked: Option<u32>,
}

/// Seconds of a match at normal speed.
pub fn seconds(m: &Match) -> u32 {
    (u64::from(m.tick()) * u64::from(m.tick_ms()) / 1000) as u32
}

impl Player {
    pub fn new(recipe: &Recipe, seat: Seat, m: &Match, memory: Option<&[u8]>) -> Player {
        let memory = memory.and_then(|b| bincode::deserialize::<Memory>(b).ok());
        let mut mind = Mind::new(recipe, seat.level, seat.seed, seconds(m));
        mind.temper = seat.temper;
        let mut body: &[u8] = &[];
        if let Some(memory) = &memory {
            mind.remember(&memory.mind);
            body = &memory.body;
        }
        let body = match m.game_of(seat.player) {
            GameId::S4 => Body::S4(RefCell::new(s4::Body::new(seat.player, seat.level, seat.sees_all, body))),
            GameId::S2 => Body::S2(Box::new(RefCell::new(s2::Body::new(seat, m, body)))),
            _ => Body::None,
        };
        Player { mind, body, second: None, knocked: None }
    }

    pub fn mind(&mut self) -> &mut Mind {
        &mut self.mind
    }
}

impl Brain for Player {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        let now = seconds(m);
        // the mind once a second, the work every tick
        let new = self.second != Some(now);
        self.second = Some(now);
        match &self.body {
            Body::S4(body) => {
                let Some(game) = m.s4().filter(|_| new) else { return Vec::new() };
                if !body.borrow().is_ready(game) {
                    // wake the computer player of the rules; over a network that takes a moment
                    if self.knocked.is_none_or(|t| t + 5 <= now) {
                        self.knocked = Some(now);
                        return vec![body.borrow().wake()];
                    }
                    return Vec::new();
                }
                body.borrow_mut().look(game, now);
                self.mind.think(now, &mut S4Eyes { game, body }, &mut S4Hands { game, body });
                body.borrow_mut().take_orders()
            }
            Body::S2(body) => {
                if new {
                    body.borrow_mut().look(m, now);
                    self.mind.think(now, &mut S2Eyes { m, body }, &mut S2Hands { m, body });
                }
                body.borrow_mut().work(m)
            }
            Body::None => Vec::new(),
        }
    }

    fn memory(&self) -> Vec<u8> {
        let body = match &self.body {
            Body::S4(b) => b.borrow().memory(),
            Body::S2(b) => b.borrow().memory(),
            Body::None => Vec::new(),
        };
        bincode::serialize(&Memory { mind: self.mind.memory(), body }).unwrap_or_default()
    }

    fn lasting(&self) -> Option<Lasting> {
        self.mind.lasting()
    }

    fn recall(&mut self, lasting: &Lasting) {
        self.mind.recall(lasting);
    }

    fn plans(&self, m: &Match) -> Vec<String> {
        let mut lines = self.mind.plans(seconds(m));
        if let Body::S2(b) = &self.body {
            lines.extend(b.borrow().plans(m));
        }
        lines
    }

    fn faults(&mut self) -> Vec<String> {
        self.mind.take_faults()
    }
}
