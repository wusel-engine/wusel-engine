// SPDX-License-Identifier: GPL-3.0-or-later

//! The page with the players (container 58): who they are, whose side they are on, how strong a
//! computer player is (one to three steps, option `players_page`), and which of the people read
//! what one writes. Places where nobody plays are not listed, here and in the statistics.

use super::plate::Look;
use super::{Extra, Ui, UiEvent, signs};
use crate::computers;
use crate::session::{Hearers, Session};
use wusel_game::game::Game;

pub(super) const PAGE: usize = 58;
/// The page of the game among the settings, and its line for the level.
const GAME: usize = 38;
const LEVEL: u16 = 1142;
const ROWS: u16 = super::leaves::ROWS as u16;
/// The first controls of the columns, and where they stand (x, y in the row, width, height).
const NAMES: u16 = 570;
const TICKS: u16 = 579;
const COLOURS: u16 = 590;
const KINDS: u16 = 598;
const COLUMNS: [(u16, [u16; 4]); 4] =
    [(NAMES, [74, 0, 120, 20]), (TICKS, [12, 1, 20, 20]), (COLOURS, [33, 0, 20, 20]), (KINDS, [53, 0, 20, 20])];
/// Everybody, the allies and the enemies are to read it, and the line below the rows.
const ALL: u16 = 587;
const ALLIES: u16 = 588;
const ENEMIES: u16 = 589;
const LINE: u16 = 578;
/// From one row to the next, and the first one: below those three, or without them.
const STEP: u16 = 30;
const FIRST: [u16; 2] = [53, 16];

/// The signs of a computer and of a person, whose line is good.
const COMPUTER: u16 = 321;
const PERSON: u16 = 318;

/// A computer player.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rival {
    /// How strong it is among its own, from 1 to 3; 0 if all of them are alike.
    pub step: u8,
    /// With its level in words.
    pub name: String,
    /// Only the level, if there are several.
    pub level: Option<String>,
}

/// Somebody whom one can write to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reader {
    pub ally: bool,
    /// The next line is for them, too.
    pub reads: bool,
}

/// What the match knows of a place that the rules of Settlers IV do not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    pub plays: bool,
    pub computer: Option<Rival>,
    pub reader: Option<Reader>,
}

/// All of them, for player `me`, whose lines are for `to` now.
pub fn seats(session: &Session, me: u8, to: &Hearers) -> Vec<Seat> {
    let m = session.running();
    let others = if session.is_multiplayer() && session.chat_allowed() { session.others() } else { Vec::new() };
    let reads = |p: u8, ally: bool| match to {
        Hearers::All => true,
        Hearers::Allies => ally,
        Hearers::One(one) => *one == p,
        Hearers::These(all) => all.contains(&p),
    };
    let seat = |p: u8| {
        let ally = m.are_allies(me, p);
        Seat {
            plays: m.plays(p),
            computer: m.computer(p).map(|c| Rival { step: c.step().unwrap_or(0), name: computers::name(&c), level: computers::of_level(&c) }),
            reader: others.contains(&p).then(|| Reader { ally, reads: reads(p, ally) }),
        }
    };
    (1..=m.players()).map(seat).collect()
}

/// Whom the lines are for after a click on control `id`. (The last one stays: somebody has to read it.)
fn turned(seats: &[Seat], id: u16, player: Option<u8>) -> Option<Hearers> {
    let people = || (1..).zip(seats).filter_map(|(p, s)| Some((p, s.reader?)));
    match id {
        ALL => return Some(Hearers::All),
        ALLIES => return people().any(|(_, r)| r.ally).then_some(Hearers::Allies),
        _ => {}
    }
    let these: Vec<u8> = match id {
        ENEMIES => people().filter(|(_, r)| !r.ally).map(|(p, _)| p).collect(),
        _ => people().filter(|(p, r)| r.reads != (Some(*p) == player)).map(|(p, _)| p).collect(),
    };
    if these.is_empty() {
        return None;
    }
    Some(if these.len() == people().count() { Hearers::All } else { Hearers::These(these) })
}

impl Ui {
    /// A page is open that has to know who plays.
    pub fn lists_people(&self) -> bool {
        [PAGE, GAME, 28, 75].into_iter().any(|page| self.is_open(page))
    }

    /// The level of the computer players as the page of the game says it: the original's setting
    /// is about missions only. None: they are not alike, or there are none.
    pub(super) fn common_level(&self) -> Option<String> {
        let mut all = self.seats.iter().filter(|s| s.plays).filter_map(|s| s.computer.as_ref()).map(|c| c.level.as_deref());
        let first = all.next()??;
        let mut letters = first.chars();
        let begin = letters.next()?;
        all.all(|l| l == Some(first)).then(|| begin.to_uppercase().chain(letters).collect())
    }

    /// Whether there is one level to name: that of the mission, or of all computer players.
    pub(super) fn level_is_known(&self) -> bool {
        self.mission_level.is_some() || !crate::options::on("players_page") || self.common_level().is_some()
    }

    /// The places (from 0) where somebody plays.
    pub(super) fn seated(&self, g: &Game) -> Vec<usize> {
        let slots = &g.script.setup.slots;
        // (old savegames do not say)
        let plays = |at: &usize| match self.seats.get(*at) {
            Some(s) => s.plays,
            None => slots.is_empty() || slots.get(*at).is_some_and(|s| s.kind != 0),
        };
        (0..g.players.len()).filter(plays).collect()
    }

    pub(super) fn fill_people(&mut self, g: &Game) {
        let me = self.player;
        let better = crate::options::on("players_page");
        let first = self.leaf(PAGE, self.seated.len(), &[]);
        let rows: Vec<usize> = self.seated.iter().skip(first).take(usize::from(ROWS)).copied().collect();
        // (the game has pictures in eight colours: those of the statistics' page)
        let listed = self.worn.listed(rows.iter().map(|p| *p as u8));
        let people = self.seats.iter().filter_map(|s| s.reader);
        let (ally, enemy) = (people.clone().any(|r| r.ally), people.clone().any(|r| !r.ally));
        // nobody is there who reads: nothing to write with
        let quiet = better && !ally && !enemy;
        for (id, there) in [(ALL, ally || enemy), (ALLIES, ally), (ENEMIES, enemy)] {
            self.set_hidden(PAGE, id, quiet);
            self.set_disabled(PAGE, id, !there);
        }
        self.set_hidden(PAGE, LINE, quiet);
        let page = self.container(PAGE).map_or((0.0, 0.0), |c| (f32::from(c.x), f32::from(c.y)));
        let (first, step) = if self.is_modern() {
            self.plan_match(rows.len(), quiet);
            (self.modern.plan.players, super::modern::STEP)
        } else {
            (Some(FIRST[usize::from(quiet)]), STEP)
        };
        let Some(first) = first else { return };
        for i in 0..ROWS {
            let y = first + step * i;
            for (id, [x, down, w, h]) in COLUMNS {
                self.place(PAGE, id + i, [x, y + down, w, h]);
                self.set_hidden(PAGE, id + i, usize::from(i) >= rows.len());
            }
            let Some(&at) = rows.get(usize::from(i)) else { continue };
            let p = at as u8 + 1;
            let seat = self.seats.get(at).cloned().unwrap_or_default();
            let ai = seat.computer.is_some() || g.ai.players.get(at).is_some_and(|a| a.level > 0);
            // (the sign beside it says that it is a computer)
            let named = g.script.setup.names.get(at).is_some_and(|n| !n.is_empty());
            let name = match self.ai_names.get(at).filter(|n| ai && !named && !n.is_empty()) {
                Some(n) => n.clone(),
                None => self.player_name(g, p),
            };
            self.set_text(PAGE, NAMES + i, name);
            let foe = g.alliance(p) != g.alliance(me);
            let color = listed.get(usize::from(i)).copied().unwrap_or(0) as u16;
            if let Some(k) = self.ctl(PAGE, NAMES + i) {
                k.font = Some(if foe { 13 } else { 11 });
            }
            if let Some(k) = self.ctl(PAGE, COLOURS + i) {
                k.image = Some((505 + color, 0));
            }
            if let Some(k) = self.ctl(PAGE, KINDS + i) {
                k.image = Some((if ai { COMPUTER } else { PERSON }, 0));
            }
            self.set_hidden(PAGE, TICKS + i, seat.reader.is_none());
            self.set_pressed(PAGE, TICKS + i, seat.reader.is_some_and(|r| r.reads));
            // (where a person has the tick)
            if let Some(c) = seat.computer.filter(|c| better && c.step > 0) {
                let [x, down, w, h] = COLUMNS[1].1.map(f32::from);
                let place = [page.0 + x, page.1 + f32::from(y) + down, w, h];
                self.extras.push(Extra { look: Look::Level(c.step), tip: Some(c.name), ..Extra::label(place, "") });
            }
        }
    }

    /// A click on that page: whom the next lines are for.
    pub(super) fn people_action(&self, id: u16) -> Option<UiEvent> {
        let row = id.checked_sub(TICKS).filter(|i| *i < ROWS);
        if row.is_none() && !(ALL..=ENEMIES).contains(&id) {
            return None;
        }
        let player = row.and_then(|i| self.seated.get(self.sel.leaf * usize::from(ROWS) + usize::from(i))).map(|at| *at as u8 + 1);
        Some(turned(&self.seats, id, player).map_or(UiEvent::Clicked, UiEvent::WriteTo))
    }
}

/// The colours of the levels: those of the menus.
pub(super) fn colour(step: u8) -> [u8; 3] {
    [signs::EASY, signs::FAIR, signs::HARD][usize::from(step.clamp(1, 3)) - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(ally: bool, reads: bool) -> Seat {
        Seat { plays: true, reader: Some(Reader { ally, reads }), ..Seat::default() }
    }

    #[test]
    fn whom_the_lines_are_for() {
        let me = Seat { plays: true, ..Seat::default() };
        let all = |a, b, c| vec![me.clone(), reader(true, a), reader(false, b), reader(false, c)];
        let these = |all: &[u8]| Some(Hearers::These(all.to_vec()));
        assert_eq!(turned(&all(true, true, true), ENEMIES, None), these(&[3, 4]));
        assert_eq!(turned(&all(false, true, true), ALLIES, None), Some(Hearers::Allies));
        // a tick goes, comes, and the last one stays
        assert_eq!(turned(&all(true, true, true), TICKS, Some(3)), these(&[2, 4]));
        assert_eq!(turned(&all(true, false, true), TICKS, Some(3)), Some(Hearers::All));
        assert_eq!(turned(&all(false, true, false), TICKS, Some(3)), None);
        // nobody there
        assert_eq!(turned(&[me.clone(), me.clone()], ALLIES, None), None);
        assert_eq!(turned(&[me.clone(), me.clone()], ENEMIES, None), None);
    }

    /// Closed places are not listed, the steps are there, and alone there is nothing to write with
    /// (with the installed game only).
    #[test]
    fn only_who_plays_and_how_strong() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let all = std::fs::read_dir(dir.join("Map/Multiplayer")).into_iter().flatten().flatten().map(|e| e.path());
        let large = all.filter_map(|p| wusel_formats::map::MapFile::open(&p).ok()).find(|m| m.general().is_ok_and(|g| g.player_count == 8));
        let Some(map) = large else { return };
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
        let g = Game::from_map(&map, rules).unwrap();
        let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
        crate::options::EVERY.set(Some(1));
        let rival = |step| Seat { plays: true, computer: Some(Rival { step, name: format!("level {step}"), level: Some(format!("level {step}")) }), reader: None };
        let me = Seat { plays: true, ..Seat::default() };
        let look = |ui: &mut Ui, seats: Vec<Seat>| {
            ui.seats = seats;
            ui.open_tab(5, 2);
            for _ in 0..2 {
                ui.update(&g, 1, &crate::audio::Settings::default());
            }
            let shown = |ui: &Ui, id: u16| !ui.ctl_ref(PAGE, id).is_some_and(|k| k.hidden);
            let rows = (0..ROWS).filter(|i| shown(ui, NAMES + i)).count();
            let ticks = (0..ROWS).filter(|i| shown(ui, TICKS + i)).count();
            let steps: Vec<u8> = ui.extras.iter().filter_map(|e| if let Look::Level(n) = e.look { Some(n) } else { None }).collect();
            (rows, ticks, steps, shown(ui, ALL))
        };
        let empty = Seat::default();
        let alone = vec![me.clone(), rival(1), rival(2), rival(3), empty.clone(), empty.clone(), empty.clone(), empty.clone()];
        assert_eq!(look(&mut ui, alone.clone()), (4, 0, vec![1, 2, 3], false));
        // an empty place in the middle leaves no gap, and the click is about the right one
        let with = vec![me.clone(), empty.clone(), reader(true, true), empty.clone(), rival(2), reader(false, true), empty.clone(), empty.clone()];
        assert_eq!(look(&mut ui, with), (4, 2, vec![2], true));
        assert!(matches!(ui.people_action(TICKS + 1), Some(UiEvent::WriteTo(Hearers::These(all))) if all == [6]));
        // the page of the game names the level only if all have the same
        let level = |ui: &mut Ui, seats: Vec<Seat>| {
            ui.seats = seats;
            ui.open_tab(4, 2);
            ui.update(&g, 1, &crate::audio::Settings::default());
            ui.ctl_ref(GAME, LEVEL).filter(|k| !k.hidden).and_then(|k| k.text.clone())
        };
        assert_eq!(level(&mut ui, vec![me.clone(), rival(2), rival(2)]).as_deref(), Some("Level 2"));
        assert_eq!(level(&mut ui, vec![me.clone(), rival(1), rival(2)]), None);
        assert_eq!(level(&mut ui, vec![me.clone()]), None);
        // as the original has it
        crate::options::EVERY.set(Some(0));
        assert!(level(&mut ui, vec![me.clone(), rival(1), rival(2)]).is_some());
        assert_eq!(look(&mut ui, alone), (4, 0, vec![], true));
        crate::options::EVERY.set(None);
    }

    /// Three levels: three colours that are neither the red of an enemy's name nor each other's.
    #[test]
    fn levels_have_colours_of_their_own() {
        let far = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).map(|(a, b)| i32::from(a.abs_diff(b))).sum::<i32>();
        let all = [1, 2, 3].map(colour);
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| far(*a, *b) > 60) && far(*a, [254, 0, 0]) > 60, "{a:?}");
        }
    }
}
