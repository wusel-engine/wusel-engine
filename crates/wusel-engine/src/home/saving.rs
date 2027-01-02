// SPDX-License-Identifier: GPL-3.0-or-later

//! What is kept of a match that runs: the page over it with its savegames, and the question for
//! whoever leaves it, which says since when nothing is saved. Whoever leaves without saving finds
//! that match first among the savegames, one for each game.

use super::over::{self, Goal};
use super::{after, leave, window};
use crate::session::Session;
use crate::{Running, options, replay, savegame, table};
use std::path::Path;
use winit::event_loop::ActiveEventLoop;
use wusel_match::Match;
use wusel_menu::world::{Away, Saving};

/// Savegames have a page over the match, in place of the games' own windows.
pub(crate) fn has_page() -> bool {
    options::on("save_page")
}

/// Whoever leaves is asked, and nothing is lost that was not saved.
pub(crate) fn asks() -> bool {
    options::on("leave_asks")
}

/// A match that can be saved: no replay, and no map that is only tried.
fn is_kept(s: &Session) -> bool {
    !s.is_replay() && !replay::is_trial() && (!s.is_multiplayer() || s.roster().is_some())
}

/// Up to which second of a match there is a savegame of it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Saved {
    /// Somebody has saved it then, or it was loaded.
    pub by_hand: u64,
    /// It has saved itself then (0: never).
    pub by_itself: u64,
    /// All of it is written down in its file, and can be gone on with from there: nothing is lost.
    pub written: bool,
}

impl Saved {
    fn never(self) -> bool {
        self.by_hand == 0 && self.by_itself == 0
    }
}

/// What can be done with a match from its panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ways {
    pub save: bool,
    pub load: bool,
    /// Others play it on other machines.
    pub shared: bool,
}

pub(crate) fn ways(s: &Session) -> Ways {
    let shared = s.is_multiplayer();
    // (what somebody watches can become a savegame, too)
    Ways { save: !shared || s.roster().is_some(), load: !shared && !s.is_replay(), shared }
}

/// Its name in savegames, and up to which second it is saved.
fn told(r: &Running) -> Option<(&Session, String, Saved)> {
    match (&r.table, &r.scene) {
        (Some(t), _) => Some((&t.session, t.title.clone(), t.saved())),
        (None, Some(sc)) => Some((&sc.session, sc.flow.info.title.clone(), sc.saved())),
        _ => None,
    }
}

/// Whoever looks at what was leaves the match as it is now.
fn look_at_now(r: &mut Running) {
    if let Some(t) = r.table.as_mut() {
        t.session.leave_past();
    }
    if let Some(sc) = r.scene.as_mut() {
        sc.session.leave_past();
    }
}

/// The file of the match gets all of it as it is now, packed on a thread of its own.
pub(crate) fn write_down(r: &mut Running) {
    if let Some(t) = r.table.as_mut() {
        t.write_down();
    } else if let Some(sc) = r.scene.as_mut() {
        let desk = crate::split::desk(sc, &r.views, r.beside.as_mut());
        sc.write_down(desk);
    }
}

/// Waits until that is written: the system may end the program at any time now.
pub(crate) fn settle(r: &mut Running) {
    let recorder = match (r.table.as_mut(), r.scene.as_mut()) {
        (Some(t), _) => t.recorder(),
        (None, scene) => scene.and_then(|sc| sc.replay_rec.as_mut()),
    };
    recorder.into_iter().for_each(replay::Recorder::settle);
}

/// Whoever leaves the match finds it as it is now. Nobody waits for that.
pub(crate) fn let_go(r: &mut Running) {
    write_down(r);
    let recorder = r.table.as_mut().and_then(table::Play::take_recorder).or_else(|| r.scene.as_mut()?.replay_rec.take());
    recorder.into_iter().for_each(replay::Recorder::let_go);
}

/// So many seconds of the match nobody has saved, if they are worth a word.
fn lost(m: &Match, saved: u64) -> Option<u64> {
    Some(m.seconds().saturating_sub(saved)).filter(|s| *s > savegame::SHORT)
}

/// The same in words. (Whoever begins a match begins at its first second.)
fn in_words(lost: Option<u64>, saved: Saved) -> String {
    let Some(s) = lost else { return String::new() };
    if saved.by_itself > saved.by_hand {
        let since = (saved.by_hand + s).saturating_sub(saved.by_itself);
        return tr!("save-itself", minutes = (since / 60) as i64);
    }
    match saved.never() {
        true => tr!("save-never"),
        false => tr!("save-last", minutes = (s / 60) as i64),
    }
}

/// Opens the page with the savegames. `load`: somebody wants another match, not to save this one.
pub(crate) fn open(r: &mut Running, load: bool) {
    over::ask(r, Goal::Saves { load });
}

/// The same for whoever loads another match.
pub(super) fn with_loss(words: String, never: bool) -> String {
    let lost = if never { tr!("save-lost-all") } else { tr!("save-lost") };
    if words.is_empty() { words } else { format!("{words} {lost}") }
}

/// What the page has to know of the match.
pub(super) fn of_match(r: &Running) -> Option<Saving> {
    let file = match (&r.table, &r.scene) {
        (Some(t), _) => t.file(),
        (None, scene) => scene.as_ref().and_then(|sc| sc.replay_rec.as_ref()?.file()),
    };
    let file = file.map_or(String::new(), |f| f.display().to_string());
    told(r).map(|(session, map, saved)| Saving { file, ..of(session, map, saved) })
}

pub(super) fn of(session: &Session, map: String, saved: Saved) -> Saving {
    let m = session.running();
    let lost = lost(session.live(), saved.by_hand).filter(|_| is_kept(session) && !saved.written);
    let words = with_loss(in_words(lost, saved), saved.never());
    let ways = ways(session);
    Saving {
        games: m.games(),
        network: ways.shared,
        can_load: ways.load,
        name: if ways.save { savegame::suggest(&map) } else { String::new() },
        map,
        lost: words,
        seconds: m.seconds(),
        file: String::new(),
    }
}

/// Saves the match under this name; the match says how that went. False: it did not work.
pub(super) fn save(r: &mut Running, name: &str) -> bool {
    match r.table.is_some() {
        true => crate::table_wish(r, table::Out::Save(name.into())),
        false => {
            let said = crate::save_as(r, name);
            if let Some(b) = r.beside.as_mut() {
                b.play.message(&said);
            }
        }
    }
    told(r).is_some_and(|(s, _, saved)| s.running().seconds() == saved.by_hand)
}

/// The same under the name the page suggests, before somebody leaves.
pub(crate) fn save_now(r: &mut Running) -> bool {
    look_at_now(r);
    let name = told(r).map(|t| savegame::suggest(&t.1)).unwrap_or_default();
    save(r, &name)
}

pub(super) fn load(r: &mut Running, path: &Path) {
    match r.table.is_some() {
        true => crate::table_wish(r, table::Out::Load(path.into())),
        false => crate::load_into(r, path),
    }
}

/// What the question says, and whether the match can be saved before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Question {
    /// Empty: nothing is lost.
    pub note: String,
    pub save: bool,
}

pub(crate) fn question(session: &Session, saved: Saved) -> Question {
    if session.shows_others() {
        return Question { note: tr!("save-shows-others"), save: false };
    }
    if !is_kept(session) {
        return Question::default();
    }
    if saved.written {
        return Question { note: tr!("save-written"), save: false };
    }
    let lost = lost(session.live(), saved.by_hand);
    // (one in a network goes on without them: whoever wants to keep it saves it before. Where the
    // network is gone nothing goes on, and that savegame is all that they have)
    let ends = !session.is_multiplayer() || session.is_cut_off();
    Question { note: in_words(lost, saved), save: lost.is_some() && ends }
}

/// Whoever leaves now loses nothing, and nobody else does: a replay can be watched again.
pub(crate) fn is_free(session: &Session) -> bool {
    session.is_replay() && !session.shows_others()
}

/// The question whether to leave can be read now, wherever that is.
fn is_asked(r: &Running) -> bool {
    let views = r.scene.iter().chain(r.views.iter().map(|v| &v.scene));
    over::asks_to_leave(r) || views.into_iter().any(|sc| sc.ui.asks_to_leave())
}

/// Before each frame of a match: whoever was sent away from it is asked once, or they would sit
/// before a match in which nothing happens any more.
pub(super) fn look(r: &mut Running) {
    if r.after.cut || !asks() || r.leaving.is_some() || is_asked(r) || after::has_ended(r) {
        return;
    }
    let Some((session, _, saved)) = told(r) else { return };
    let Some(reason) = session.sent_away() else { return };
    let why = tr!("net-disconnected", reason = reason);
    let q = question(session, saved);
    let note = if q.note.is_empty() { why } else { format!("{why}\n\n{}", q.note) };
    // (after whatever else is open)
    r.after.cut = over::ask(r, Goal::Leave { closing: false, note, save: q.save });
}

/// Somebody wants to leave. False: nobody asks them, they can go.
pub(crate) fn ask(r: &mut Running) -> bool {
    if !asks() {
        return false;
    }
    if after::has_ended(r) {
        return after::ask(r);
    }
    if told(r).is_none_or(|t| is_free(t.0)) {
        return false;
    }
    let Some(q) = told(r).map(|(s, _, saved)| question(s, saved)) else { return false };
    over::ask(r, Goal::Leave { closing: false, note: q.note, save: q.save });
    true
}

/// It has ended, and nobody has played on since.
fn is_through(r: &Running) -> bool {
    after::has_ended(r) && !after::has_played_on(r)
}

/// The window is about to close. True: they are asked. Whoever closes it once more means it, and so
/// does whoever closes it instead of answering whether to leave.
pub(crate) fn ask_closing(r: &mut Running) -> bool {
    if !asks() || r.leaving.is_some() || r.exiting.is_some() || is_through(r) {
        return false;
    }
    if r.over.as_ref().is_some_and(over::Over::is_closing) || is_asked(r) {
        keep(r);
        return false;
    }
    if told(r).is_some_and(|t| t.2.written) {
        // (it is found where it was left)
        keep(r);
        return false;
    }
    let Some(q) = told(r).map(|(s, _, saved)| question(s, saved)).filter(|q| !q.note.is_empty()) else { return false };
    // (whatever else is open gives way)
    over::shut(r);
    over::ask(r, Goal::Leave { closing: true, note: q.note, save: q.save })
}

/// What they said.
pub(super) fn answered(r: &mut Running, el: &ActiveEventLoop, away: Away, closing: bool) {
    match away {
        Away::Stay => return,
        Away::Leave => keep(r),
        // (else the match says why it did not work, and goes on)
        Away::Save if save_now(r) => {}
        Away::Save => return,
    }
    match closing {
        true => crate::exit_now(r, el),
        false => away_from(r),
    }
}

/// To the menu.
pub(crate) fn away_from(r: &mut Running) {
    if r.table.is_none() {
        return crate::leave_match(r, None);
    }
    if let Some(t) = r.table.as_mut() {
        t.session.leave_ranked();
    }
    let outcome = window::outcome(r);
    let_go(r);
    let table = r.table.take();
    leave::begin(r, leave::Old { table, ..Default::default() }, None, outcome);
}

/// The match is left without saving it: it can still be found, until the next one of its game is
/// left like that.
pub(crate) fn keep(r: &mut Running) {
    if !asks() || is_through(r) {
        return;
    }
    look_at_now(r);
    let Some((session, _, saved)) = told(r) else { return };
    let m = session.running();
    if !is_kept(session) || session.is_multiplayer() || lost(m, saved.by_hand).is_none() {
        return;
    }
    let name = savegame::unsaved_slot(m);
    let path = savegame::path_of(&name, m);
    let (kept, texture_set, desk) = match (r.table.as_mut(), r.scene.as_mut()) {
        (Some(t), _) => t.kept(),
        (None, Some(sc)) => (sc.session.kept(), sc.texture_set, crate::split::desk(sc, &r.views, r.beside.as_mut())),
        _ => return,
    };
    // (a large match takes a second or more: they are on their way to the menu already, which finds
    // it as soon as it is written)
    savegame::in_background(move || {
        let done = kept.crew().and_then(|crew| savegame::save_with(&path, &kept.game, &crew, texture_set, &desk));
        match done {
            // (it stays on this machine: no account is asked to take it)
            Ok(()) => log::info!("nobody has saved it: {}", path.display()),
            Err(e) => log::warn!("the match is lost: {e:#}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_worth_a_word() {
        let saved = |by_hand, by_itself| Saved { by_hand, by_itself, written: false };
        assert_eq!(in_words(None, saved(0, 0)), "");
        assert_eq!(in_words(Some(61), saved(0, 0)), tr!("save-never"));
        assert_eq!(in_words(Some(7 * 60 + 59), saved(1, 0)), tr!("save-last", minutes = 7));
        assert_ne!(tr!("save-last", minutes = 1), tr!("save-last", minutes = 7));
        // it has saved itself since, or before that
        assert_eq!(in_words(Some(1000), saved(0, 600)), tr!("save-itself", minutes = 6));
        assert_eq!(in_words(Some(1000), saved(200, 1190)), tr!("save-itself", minutes = 0));
        assert_eq!(in_words(Some(1000), saved(700, 600)), tr!("save-last", minutes = 16));
        assert_ne!(tr!("save-itself", minutes = 0), tr!("save-itself", minutes = 1));
        assert!(saved(0, 0).never() && !saved(0, 600).never() && !saved(1, 0).never());
    }

    #[test]
    fn what_is_written_late_is_not_of_another_way() {
        let mut now = savegame::ByItself::default();
        let writing = now.clone();
        now.done(600);
        now.back_to(400);
        assert_eq!(now.at(), 400);
        writing.done(1200);
        assert_eq!(now.at(), 400, "that was the match before it went back");
        now.done(1000);
        now.back_to(1100);
        assert_eq!(now.at(), 1000);
    }
}
