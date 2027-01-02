//! Before a building of one's own is pulled down the panel asks, with the page and the words of
//! the game. A tower with enemies about cannot be pulled down.

use super::{Ui, UiEvent};
use wusel_game::entity::Id;
use wusel_game::game::Command;

/// The page with the question.
pub(super) const PAGE: usize = 43;

/// How the option `ask_crush` counts.
mod ask {
    pub const ALWAYS: i32 = 0;
    pub const TWICE: i32 = 1;
    pub const LAST: i32 = 2;
    pub const NEVER: i32 = 3;
}

/// What is asked, and about which building.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Question {
    pub id: Id,
    /// That it is the last tower, and what follows.
    last: bool,
    /// It is to be built again in its place, and whether the last towers go with all that are.
    anew: Option<bool>,
}

/// What is asked first about a building, `last` being the last tower.
fn first(id: Id, last: bool, option: i32) -> Option<Question> {
    match option {
        ask::NEVER => None,
        ask::LAST => last.then_some(Question { id, last, anew: None }),
        ask::TWICE => Some(Question { id, last: false, anew: None }),
        _ => Some(Question { id, last, anew: None }),
    }
}

/// What is asked after a yes.
fn next(q: Question, last: bool, option: i32) -> Option<Question> {
    (option == ask::TWICE && last && !q.last).then_some(Question { last, ..q })
}

/// What was chosen before "always", in the file of what is remembered.
const BEFORE: &str = "ask_crush_before";

/// The choice after `now` when a key switches between "always" and what somebody had before it: without
/// that, the last tower.
fn other(now: i32, before: Option<i32>) -> i32 {
    match (now, before) {
        (ask::ALWAYS, Some(v @ ask::TWICE..=ask::NEVER)) => v,
        (ask::ALWAYS, _) => ask::LAST,
        _ => ask::ALWAYS,
    }
}

/// A key switches whether the panel always asks: what it is now, for a line on the screen. `None`: the match is
/// as the original.
pub(crate) fn turn_asking() -> Option<String> {
    use crate::{options, remembered};
    let o = options::find("ask_crush").filter(|_| !options::forced_vanilla())?;
    let now = options::value(o.key);
    let v = other(now, remembered::get(BEFORE).as_i64().and_then(|v| i32::try_from(v).ok()));
    // (it counts once: whoever takes "always" in the settings later had something else before)
    remembered::set(BEFORE, if now == ask::ALWAYS { serde_json::Value::Null } else { now.into() });
    options::choose([(o.key, v)]);
    let choice = options::label(o, options::value(o.key));
    Some(tr!("ask-crush-now", choice = &choice))
}

impl Ui {
    /// The button for pulling down the building of the panel.
    pub(super) fn crush(&mut self) -> UiEvent {
        let ctx = &self.snap.ctx;
        if ctx.besieged {
            return UiEvent::Clicked;
        }
        match first(ctx.id, ctx.last_tower, crate::options::value("ask_crush")) {
            Some(q) => self.ask_crush(q),
            None => self.pull_down(),
        }
        UiEvent::Clicked
    }

    fn ask_crush(&mut self, q: Question) {
        self.question = Some(q);
        self.snap.ctx.container = PAGE;
        self.close_slot(6);
        self.close_slot(3);
        self.open_container(PAGE);
        self.word_question();
    }

    fn pull_down(&mut self) {
        self.commands.push(Command::Demolish { id: self.snap.ctx.id });
        self.close_context();
    }

    /// Before the building of the panel, and those chosen with it, are torn down to be built again: whether the
    /// panel asks. Asked already, the same key is a yes. `last`: the last towers go with them.
    pub fn ask_anew(&mut self, last: bool) -> bool {
        let Some(id) = self.building_shown() else { return false };
        if self.question.is_some_and(|q| q.anew.is_some() && q.id == id) && self.is_open(PAGE) {
            return self.answer_crush(true).is_some();
        }
        let q = first(id, last, crate::options::value("ask_crush"));
        if let Some(q) = q {
            self.ask_crush(Question { anew: Some(last), ..q });
        }
        q.is_some()
    }

    /// That it was a yes, once.
    pub fn take_anew(&mut self) -> bool {
        std::mem::take(&mut self.anew)
    }

    /// Whether the panel asks about this building; its own page waits meanwhile.
    pub(super) fn asks_about(&mut self, id: Id) -> bool {
        self.question = self.question.filter(|q| q.id == id && self.is_open(PAGE));
        self.question.is_some()
    }

    fn word_question(&mut self) {
        let Some(q) = self.question else { return };
        let words = self.text_by_name(if q.last { "GUI_WARN_TOWER_LAST_CRUSH" } else { "GUI_QRY_CRUSH_BLD" });
        // (so many of them are chosen together)
        let words = if self.houses > 1 { format!("{words} (×{})", self.houses) } else { words };
        let place = self.container(PAGE).and_then(|p| p.controls.iter().find(|k| k.kind == 21)).map(|k| k.id);
        if let Some(k) = place {
            self.set_text(PAGE, k, words);
        }
    }

    /// The answer to the question, if one is asked. After a no the building has its page again.
    pub fn answer_crush(&mut self, yes: bool) -> Option<UiEvent> {
        let q = self.question.take().filter(|_| self.is_open(PAGE))?;
        // (what is built again leaves out those with enemies about by itself)
        if !yes || q.anew.is_none() && self.snap.ctx.besieged {
            // (the enemies may have come while it was asked)
            self.close_slot(2);
        } else if let Some(q) = next(q, q.anew.unwrap_or(self.snap.ctx.last_tower), crate::options::value("ask_crush")) {
            self.ask_crush(q);
        } else if q.anew.is_some() {
            // (whoever has all that are chosen does it)
            self.close_slot(2);
            self.anew = true;
        } else {
            self.pull_down();
        }
        Some(UiEvent::Clicked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All questions about a building, each answered with yes.
    fn asked(last: bool, option: i32) -> Vec<bool> {
        let mut q = first(7, last, option);
        std::iter::from_fn(|| {
            let now = q?;
            q = next(now, last, option);
            Some(now.last)
        })
        .collect()
    }

    #[test]
    fn how_often_it_asks() {
        // the original: always once, with other words at the last tower
        assert_eq!((asked(false, 0), asked(true, 0)), (vec![false], vec![true]));
        assert_eq!((asked(false, ask::TWICE), asked(true, ask::TWICE)), (vec![false], vec![false, true]));
        assert_eq!((asked(false, ask::LAST), asked(true, ask::LAST)), (vec![], vec![true]));
        assert_eq!((asked(false, ask::NEVER), asked(true, ask::NEVER)), (vec![], vec![]));
    }

    /// A key goes to "always" and back to what was chosen, or to the last tower.
    #[test]
    fn always_and_back() {
        for v in [ask::TWICE, ask::LAST, ask::NEVER] {
            assert_eq!(other(v, None), ask::ALWAYS);
            assert_eq!(other(ask::ALWAYS, Some(v)), v);
        }
        for odd in [None, Some(ask::ALWAYS), Some(-1), Some(4)] {
            assert_eq!(other(ask::ALWAYS, odd), ask::LAST, "{odd:?}");
        }
    }

    /// A click on the land closes the pages of the menu but not those for building; the last
    /// tower is asked about in the game's words, and after a no its page is there again (with
    /// the installed game only).
    #[test]
    fn the_panel_asks_and_goes_back() {
        use wusel_game::{game::Game, ids::building, rules::Rules};
        let Some(dir) = wusel_formats::install::find() else { return };
        let Ok(map) = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
        let rules = std::sync::Arc::new(Rules::load(&dir, false).unwrap());
        let mut g = Game::from_map(&map, rules.clone()).unwrap();
        for _ in 0..50 {
            g.step(&[]);
        }
        let mut ui = Ui::new(&dir, g.players[0].tribe, rules.names()).unwrap();
        let sound = crate::audio::Settings::default();
        ui.open_tab(2, 0);
        assert!(!ui.is_open(9));
        ui.land_clicked();
        assert!(ui.is_open(9));
        ui.open_tab(0, 2);
        let page = ui.pages[&ui.bar];
        ui.land_clicked();
        assert!(ui.is_open(page) && page != 9);

        assert_eq!(ui.context_container(&g, 0, building::TOOLSMITH, false), 19);

        let tower = g.mil.towers.iter().find(|(id, t)| t.occupied && g.entities.get(**id).is_some_and(|e| e.owner == 1)).map(|(id, _)| *id).unwrap();
        ui.show_building(tower);
        ui.update(&g, 1, &sound);
        let own = ui.snap.ctx.container;
        assert!(ui.is_open(own) && own != PAGE);
        ui.ask_crush(Question { id: tower, last: true, anew: None });
        ui.update(&g, 1, &sound);
        assert!(ui.is_open(PAGE) && !ui.is_open(own));
        let words = ui.text_by_name("GUI_WARN_TOWER_LAST_CRUSH");
        let page = ui.dialog(PAGE).unwrap();
        assert!(!words.is_empty() && page.ctl.values().any(|k| k.text.as_ref() == Some(&words)));
        assert!(ui.press_on_panel(&["GUI_Q_NO_TT"]).is_some());
        ui.update(&g, 1, &sound);
        assert!(ui.is_open(own) && !ui.is_open(PAGE) && ui.take_commands().is_empty());
        // to be built again: a yes pulls nothing down by itself, and the page stays
        for answer in ["GUI_Q_NO_TT", "GUI_Q_YES_TT"] {
            ui.ask_crush(Question { id: tower, last: false, anew: Some(false) });
            ui.update(&g, 1, &sound);
            assert!(ui.is_open(PAGE) && ui.press_on_panel(&[answer]).is_some());
            assert_eq!([ui.take_anew(), ui.take_anew()], [answer == "GUI_Q_YES_TT", false]);
            ui.update(&g, 1, &sound);
            assert!(ui.is_open(own) && !ui.is_open(PAGE) && ui.take_commands().is_empty());
        }
        ui.ask_crush(Question { id: tower, last: true, anew: Some(true) });
        assert!(ui.ask_anew(true) && ui.take_anew(), "the key once more is a yes");
        ui.update(&g, 1, &sound);
        // with another building first and all towers beside it the last ones go, too
        let towers: Vec<Id> = g.mil.towers.iter().filter(|(id, t)| t.occupied && g.entities.get(**id).is_some_and(|e| e.owner == 1)).map(|(id, _)| *id).collect();
        let other = g.entities.iter().find(|e| e.alive && e.owner == 1 && !towers.contains(&e.id) && g.entities.building(e.id).is_some()).map(|e| e.id);
        if let Some(other) = other {
            ui.show_building(other);
            ui.update(&g, 1, &sound);
            assert!(!ui.snap.ctx.last_tower);
            ui.others = towers.clone();
            ui.update(&g, 1, &sound);
            assert_eq!(ui.snap.ctx.last_tower, g.last_towers(&towers));
            ui.others.clear();
            ui.show_building(tower);
            ui.update(&g, 1, &sound);
        }
        ui.ask_crush(Question { id: tower, last: true, anew: None });
        assert!(ui.press_on_panel(&["GUI_Q_YES_TT"]).is_some());
        assert!(matches!(ui.take_commands()[..], [Command::Demolish { id }] if id == tower));
        assert!(ui.is_open(9));
    }
}
