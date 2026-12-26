// SPDX-License-Identifier: GPL-3.0-or-later

//! Making maps: a new one, one of the generator's, or one that is there.

use super::List;
use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_catalog::Land;
use wusel_match::{
    GameId,
    repeat::{gigabytes, longest_sides, memory_here, memory_of},
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

pub struct Editor {
    pub recent: List,
    game: usize,
    size: (u32, u32),
    players: u8,
    ground: usize,
    /// Somebody has chosen something for a new map.
    pub touched: bool,
}

impl Default for Editor {
    fn default() -> Editor {
        Editor { recent: List::default(), game: 0, size: (128, 128), players: 2, ground: 0, touched: false }
    }
}

/// Smallest and largest side, and the steps between them.
fn sides(g: GameId) -> (u32, u32, u32) {
    let (_, longest) = longest_sides(g);
    match g {
        GameId::S4 | GameId::S3 => (128, longest, 64),
        _ => (32, longest, 16),
    }
}

/// The files of Settlers III and IV have room for square maps only.
fn is_square(g: GameId) -> bool {
    matches!(g, GameId::S3 | GameId::S4)
}

/// As in `Land::ALL`. Names for ever: they are in `Out::NewMap`.
const GROUNDS: [&str; 6] = ["green", "desert", "winter", "swamp", "wasteland", "dark"];

/// What a whole map of the game can be made of, by number: in Settlers II
/// nobody can walk on a swamp, and only Settlers IV has a Dark Tribe's land.
fn grounds(g: GameId) -> Vec<usize> {
    let has = |name: &str| match name {
        "swamp" => g != GameId::S2,
        "dark" => g == GameId::S4,
        _ => true,
    };
    (0..GROUNDS.len()).filter(|n| has(GROUNDS[*n])).collect()
}

impl Menu {
    /// Games the editor can make maps for here.
    fn editor_games(&self) -> Vec<GameId> {
        self.own_first(self.world.have().into_iter().filter(|g| *g != GameId::S1))
    }

    /// What was chosen for a new map, to keep it.
    pub(crate) fn new_map_now(&self) -> NewMap {
        let (ed, games) = (&self.at.editor, self.editor_games());
        let game = games.get(ed.game).or(games.first()).map_or("", |g| tag(*g));
        NewMap { game: game.into(), width: ed.size.0, height: ed.size.1, players: ed.players, ground: GROUNDS[ed.ground].into() }
    }

    pub(crate) fn new_map_like(&mut self, n: &NewMap) {
        let game = self.editor_games().iter().position(|g| tag(*g) == n.game);
        let ed = &mut self.at.editor;
        // (the page keeps the sizes within what the game can have)
        (ed.game, ed.size, ed.players) = (game.unwrap_or(0), (n.width, n.height), n.players.clamp(1, 20));
        (ed.ground, ed.touched) = (GROUNDS.iter().position(|g| *g == n.ground).unwrap_or(0), true);
    }

    fn recent_items(&self) -> Items {
        self.kept("recent-list", &self.at.editor.recent, || {
            let make = |r: &Recent| Item {
                badge: badge(tag(r.game)).into(),
                note: r.when.as_str().into(),
                pic: self.pic(Picture::Map(r.path.clone())),
                ..Item::new(self.id(&format!("recent:{}", r.path.display())), &self.recent_name(r))
            };
            self.world.recent.iter().filter(|r| self.shows(r.game)).map(make).collect()
        })
    }

    pub(crate) fn editor(&self) -> Page {
        let items = self.recent_items();
        let mut main = vec![self.button("new-map", "new-map", Some(Sign::Plus), Rank::Main)];
        if self.world.can.generator {
            main.push(self.button("generator", "generator-start", Some(Sign::Dice), Rank::Main));
        }
        main.push(self.button("maps", "maps-edit", Some(Sign::Search), Rank::Main));
        let mut p = Page::new("editor", "editor", &self.t("editor")).with("main", Body::Items(Items::new("editor-main", main)));
        if items.items.is_empty() {
            p = p.with("story", self.empty("recent-none", "recent-none-text"));
        } else {
            let seen = self.seen_row(&items, &self.at.editor.recent).and_then(|n| self.recent_named(&n));
            p = p.with("list", Body::Items(items));
            if let Some(r) = seen {
                let text = plain(&format!("{}\n{}", self.t(&format!("game-{}", tag(r.game))), r.when));
                p = p.with("story", Body::Story { title: self.recent_name(r).into(), text: text.into(), pic: self.pic(Picture::Map(r.path.clone())) });
            }
            p = p.with("act", Body::Items(Items::new("editor-act", vec![self.main("open", "maps-open", Some(Sign::Check))])));
        }
        p.with("help", Body::Explain(2)).first("new-map")
    }

    fn recent_name(&self, r: &Recent) -> String {
        if r.is_copy { self.tw("recent-copy", &[("name", &r.name)]) } else { r.name.clone() }
    }

    fn recent_named(&self, name: &str) -> Option<&Recent> {
        let path = name.strip_prefix("recent:")?;
        self.world.recent.iter().find(|r| r.path.display().to_string() == path)
    }

    pub(crate) fn new_map(&self) -> Page {
        let (ed, games) = (&self.at.editor, self.editor_games());
        let p = Page::new("new-map", "new-map", &self.t("new-map"));
        let Some(game) = games.get(ed.game).or(games.first()).copied() else {
            return p.with("story", self.empty("editor-no-game", "files-how"));
        };
        let (from, to, step) = sides(game);
        let side = |v: u32| Value::Slider { v: v.clamp(from, to) as f32, from: from as f32, to: to as f32, step: step as f32, unit: " ".into() };
        let high = if is_square(game) { ed.size.0 } else { ed.size.1 };
        let memory = self.memory_of_land(game, (ed.size.0.clamp(from, to), high.clamp(from, to)));
        let entry = |name: &str, v: Value| {
            let help = if matches!(name, "new-size" | "new-width" | "new-height") { memory.clone() } else { None };
            Entry::new(self.id(name), &self.t(name), &help.or_else(|| self.known(&format!("{name}-help"), &[])).unwrap_or_default(), v)
        };
        let names = games.iter().map(|g| self.t(&format!("game-{}", tag(*g))).into()).collect();
        let grounds = grounds(game);
        let ground_names = grounds.iter().map(|n| self.cat(&Land::ALL[*n].text()).into()).collect();
        let mut entries = vec![
            entry("new-game", Value::Choice { names, at: ed.game.min(games.len() - 1) }),
            entry(if is_square(game) { "new-size" } else { "new-width" }, side(ed.size.0)),
            entry("new-height", side(ed.size.1)),
            entry("new-players", Value::Slider { v: ed.players as f32, from: 1.0, to: most_players(game) as f32, step: 1.0, unit: " ".into() }),
            entry("new-ground", Value::Choice { names: ground_names, at: grounds.iter().position(|n| *n == ed.ground).unwrap_or(0) }),
        ];
        if is_square(game) {
            entries.remove(2);
        }
        let mut act = vec![self.main("create", "create", Some(Sign::Check))];
        if has_sketches(game) {
            act.push(self.small("sketch", "sketch", Some(Sign::Brush)));
        }
        p.with("main", Body::Options(entries.into()))
            .with("act", Body::Items(Items::new("new-map-act", act)))
            .with("help", Body::Explain(2))
    }

    /// For land larger than the originals knew: what a match on it takes, and what is there.
    pub(crate) fn memory_of_land(&self, game: GameId, size: (u32, u32)) -> Option<String> {
        if size.0.max(size.1) <= longest_sides(game).0 {
            return None;
        }
        let (need, have) = (memory_of(game, size), memory_here());
        let mut text = self.tw("land-memory", &[("need", &gigabytes(need))]);
        if have > 0 {
            text = format!("{text} {}", self.tw("land-memory-here", &[("have", &gigabytes(have))]));
        }
        Some(text)
    }

    pub(crate) fn on_editor(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let game = {
            let games = self.editor_games();
            games.get(self.at.editor.game).or(games.first()).copied()
        };
        let ed = &mut self.at.editor;
        ed.touched |= name.starts_with("new-") && name != "new-map";
        match (&e.what, name) {
            (What::Choose(n), "new-game") => ed.game = *n,
            (What::Choose(n), "new-ground") => ed.ground = game.and_then(|g| grounds(g).get(*n).copied()).unwrap_or(0),
            (What::Slide(v), "new-width" | "new-size") => ed.size.0 = v.round() as u32,
            (What::Slide(v), "new-height") => ed.size.1 = v.round() as u32,
            (What::Slide(v), "new-players") => ed.players = v.round().clamp(1.0, 20.0) as u8,
            (What::Press, "create" | "sketch") => {
                let Some(game) = game else { return };
                let (from, to, _) = sides(game);
                let high = if is_square(game) { ed.size.0 } else { ed.size.1 };
                let (width, height) = (ed.size.0.clamp(from, to), high.clamp(from, to));
                let ground = if grounds(game).contains(&ed.ground) { ed.ground } else { 0 };
                let (players, ground) = (ed.players.min(most_players(game)), GROUNDS[ground].into());
                self.out(if name == "sketch" { Out::NewSketch { game, width, height, players } } else { Out::NewMap { game, width, height, players, ground } });
            }
            (What::Press, "maps") => {
                self.at.maps.for_editor = true;
                self.open(ui, "maps");
            }
            (What::Press, "generator") => {
                self.at.generator.for_editor = true;
                self.open(ui, "generator");
                if self.at.generator.recipe.game == GameId::S1 {
                    self.generator_for(self.editor_games().first().copied().unwrap_or_default());
                }
            }
            (What::Press, _) if name == "open" || name.starts_with("recent:") => {
                let items = self.recent_items();
                if name != "open" && !self.choose_row("editor", &items, name) {
                    return;
                }
                let row = self.chosen_row(&items, &self.at.editor.recent);
                if let Some(path) = row.and_then(|n| Some(self.recent_named(&n)?.path.clone())) {
                    self.out(Out::EditMap(path));
                }
            }
            _ => _ = self.follow(ui, e, name),
        }
    }
}

/// Games the generator makes land for.
fn has_sketches(g: GameId) -> bool {
    matches!(g, GameId::S2 | GameId::S3 | GameId::S4)
}

fn most_players(g: GameId) -> u8 {
    match g {
        GameId::S4 => 8,
        GameId::S3 => 20,
        _ => 7,
    }
}
