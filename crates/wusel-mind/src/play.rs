// SPDX-License-Identifier: GPL-3.0-or-later

//! From a recipe to a computer player of a match ([`wusel_match::ai`]).

use crate::mind::Mind;
use crate::recipe::Recipe;
use crate::s4::{Body, S4Eyes, S4Hands};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::Arc;
use wusel_match::ai::{About, Ai, Brain, Cheat, Gift, Seat, tribes_of};
use wusel_match::{GameId, Match, Order};

/// Games in which minds can play.
pub const GAMES: [GameId; 1] = [GameId::S4];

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
            tribes: tribes_of(&games),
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

/// Once, when the program starts: recipes that come with a match work, and the engine's own
/// styles can be chosen. (Those of the player are registered as the store reads them.)
pub fn install() {
    wusel_match::ai::set_maker(make);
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

/// One seat in a running match.
pub struct Player {
    mind: Mind,
    body: RefCell<Body>,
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
        let mut body: &[u8] = &[];
        if let Some(memory) = &memory {
            mind.remember(&memory.mind);
            body = &memory.body;
        }
        Player { mind, body: RefCell::new(Body::new(seat.player, seat.level, seat.sees_all, body)), second: None, knocked: None }
    }

    pub fn mind(&mut self) -> &mut Mind {
        &mut self.mind
    }
}

impl Brain for Player {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        let now = seconds(m);
        let Some(game) = m.s4().filter(|_| self.second != Some(now)) else { return Vec::new() };
        self.second = Some(now);
        if !self.body.borrow().is_ready(game) {
            // wake the computer player of the rules; over a network that takes a moment
            if self.knocked.is_none_or(|t| t + 5 <= now) {
                self.knocked = Some(now);
                return vec![self.body.borrow().wake()];
            }
            return Vec::new();
        }
        self.body.borrow_mut().look(game, now);
        let body = &self.body;
        self.mind.think(now, &mut S4Eyes { game, body }, &mut S4Hands { game, body });
        self.body.borrow_mut().take_orders()
    }

    fn memory(&self) -> Vec<u8> {
        bincode::serialize(&Memory { mind: self.mind.memory(), body: self.body.borrow().memory() }).unwrap_or_default()
    }
}
