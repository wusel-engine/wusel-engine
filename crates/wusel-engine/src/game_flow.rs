//! The game's course as the client sees it: what the map script posts
//! (`ScriptOutput`), the end of the game (victory or defeat of the local
//! player, `Tutorial.Exit`), autosaves and the tutorial helper's events.

use crate::landscape;
use crate::lesson::{AGAIN, NEXT};
use crate::scene::Scene;
use crate::ui::lesson_window::Way;
use crate::launch::GameResult;
use wusel_game::entity::{Activity, Id, Kind, Settler};
use wusel_game::game::Command;
use wusel_game::grid::Pos;
use wusel_game::screen::News;
use wusel_game::script::ScriptOutput;
use wusel_match::season::{self, Army, Contest};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// So many lessons there are.
const LESSONS: usize = 12;
/// Nobody waits longer for a lesson to say that it is won.
const PATIENCE: Duration = Duration::from_secs(3);

/// What is being played.
#[derive(Clone, Debug, Default)]
pub struct GameInfo {
    pub campaign: Option<(&'static str, usize)>,
    /// Tutorial number 1..12.
    pub tutorial: Option<usize>,
    pub title: String,
    pub map: Option<PathBuf>,
}

pub struct End {
    pub won: bool,
    /// The script's win/lose text name.
    pub message: Option<String>,
    /// Seconds of the match until then.
    pub second: u32,
}

#[derive(Default)]
pub struct Flow {
    pub info: GameInfo,
    pub ended: Option<End>,
    /// `Tutorial.Exit()`, the banner was clicked, or whoever was asked wants to go.
    pub exit: bool,
    /// They have been told how it ended (`home::after`): no page has to say it again.
    pub told: bool,
    /// The player has lost and knows it, but others at this screen play on.
    out: bool,
    /// The platform knows that this match was won: once is enough, whoever goes back in it.
    known: bool,
    /// Where somebody goes from a lesson that is done, and since when they want that.
    away: Option<(Way, Instant)>,
    /// Tick of the next autosave.
    next_autosave: Option<u32>,
    pub(crate) cheats: crate::cheats::Seen,
    /// What the script knows of this screen (`lesson.rs`).
    pub(crate) said: Vec<crate::lesson::Said>,
    pub(crate) gone_on: crate::lesson::GoneOn,
}

impl Flow {
    /// The match is at another time now.
    pub fn jump(&mut self) {
        (self.ended, self.out, self.away) = (None, false, None);
        self.said.clear();
    }
}

/// What a lesson is called, as in the list of all of them.
fn lesson(n: usize) -> String {
    wusel_catalog::campaigns::lesson(n as u32).show(crate::home::gather::language())
}

impl GameInfo {
    /// Derive from the game's set-up (campaign/tutorial scripts are named
    /// after their map).
    pub fn of(game: &wusel_game::game::Game) -> GameInfo {
        let setup = &game.script.setup;
        let stem = Path::new(&setup.script_name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut info = GameInfo::default();
        if setup.tutorial {
            info.tutorial = stem
                .to_ascii_lowercase()
                .strip_prefix("tutorial")
                .and_then(|n| n.parse().ok());
            info.title = info.tutorial.map_or(String::new(), lesson);
        } else if setup.campaign {
            if let Some((c, i)) = crate::campaign::of_map(Path::new(&stem)) {
                info.campaign = Some((c.id, i));
            }
        }
        info
    }
}

impl Scene {
    /// Set up the flow after the scene was created; `map` is the map file
    /// when known (new games).
    pub fn init_flow(&mut self, map: Option<&Path>) {
        let mut info = GameInfo::of(self.game());
        info.map = map.map(Path::to_path_buf);
        let texts = |ui: &crate::ui::Ui, n: &str| {
            let t = ui.text_named(n);
            if t.starts_with('<') || t == "???" {
                String::new()
            } else {
                t
            }
        };
        let mut briefing = None;
        if let Some((cid, i)) = info.campaign {
            if let Some(c) = crate::campaign::by_id(cid) {
                info.title = texts(&self.ui, &c.title_name(i));
                briefing = Some((info.title.clone(), texts(&self.ui, &c.briefing_name(i))));
            }
        } else if let Some(n) = info.tutorial {
            briefing = Some((
                info.title.clone(),
                texts(&self.ui, &format!("GUI_S4S_TTEXP{n}_TT")),
            ));
        } else if let Some(p) = map {
            if let Ok(m) = crate::launch::open_map(p) {
                let german = crate::settings::language() == wusel_formats::text::Language::GERMAN;
                let (t, goal) = crate::launch::map_description(&m, self.ui.texts_ref(), german);
                info.title = if t.is_empty() {
                    p.file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                } else {
                    t
                };
                briefing = Some((info.title.clone(), goal));
            }
        }
        if info.title.is_empty() {
            // a savegame: what it says itself, or the name of its script ("map script" if older
            // versions did not know a better one)
            let script = Path::new(&self.game().script.setup.script_name);
            let named = || script.extension().and(script.file_stem()).map(|s| s.to_string_lossy().into_owned());
            info.title = self.session.map_of_savegame().map(str::to_string).or_else(named).unwrap_or_default();
        }
        if briefing.is_none() {
            let words = self.session.words_of_savegame();
            briefing = (!words.is_empty()).then(|| (info.title.clone(), words.to_owned()));
        }
        self.ui.script.briefing = briefing;
        self.ui.script.tutorial_game = info.tutorial.is_some();
        self.flow.info = info;
        self.say_goal();
        self.recall_lesson();
        let a = self.audio.settings;
        self.audio.set_settings(crate::settings::get().audio(a));
    }

    /// What the map says of itself; nothing in campaigns and lessons, which have a briefing.
    pub(crate) fn map_words(&self) -> &str {
        let info = &self.flow.info;
        let said = self.ui.script.briefing.as_ref().filter(|_| info.campaign.is_none() && info.tutorial.is_none());
        said.map_or("", |b| b.1.trim())
    }

    /// The same where only the list of maps knew it.
    pub(crate) fn set_map_words(&mut self, words: &str) {
        if self.map_words().is_empty() && self.flow.info.campaign.is_none() && self.flow.info.tutorial.is_none() && !words.is_empty() {
            self.ui.script.briefing = Some((self.flow.info.title.clone(), words.to_owned()));
            self.say_goal();
        }
    }

    /// How this match is won, beside what the map says. (Missions and lessons say it themselves, and a contest in
    /// economy has a page with its goods.)
    fn say_goal(&mut self) {
        let info = &self.flow.info;
        let told = info.campaign.is_some() || info.tutorial.is_some() || self.game().script.setup.mode == 3;
        let said = self.ui.script.briefing.as_ref();
        self.ui.script.to_win = (!told).then(|| crate::home::lookup::to_win(&self.session, said, &info.title)).flatten();
    }

    /// Where somebody wants to go from the lesson, once it is won: the script has to say that first.
    pub(crate) fn leave_lesson(&mut self, way: Way) {
        // (somebody may choose anew while it does)
        if let Some(away) = &mut self.flow.away {
            away.0 = way;
            return;
        }
        if self.flow.ended.is_none() {
            self.tell_script(News::Button(NEXT));
        }
        self.flow.away = Some((way, Instant::now()));
    }

    /// It is time to go there.
    pub(crate) fn goes_on(&self, known: bool) -> Option<Way> {
        let (way, since) = self.flow.away?;
        (known || since.elapsed() > PATIENCE).then_some(way)
    }

    /// A lesson that is taken up again, or gone back in, has on the screen what it had.
    pub(crate) fn recall_lesson(&mut self) {
        if self.flow.info.tutorial.is_some() {
            self.ui.script.tutorial = Default::default();
            self.ui.lesson.begin(self.flow.info.tutorial.map(|n| (n, LESSONS)));
            for out in self.game().script.lesson.again() {
                self.script_output(out);
            }
        }
    }

    /// Show what the script posted since the last call, then check for the
    /// end of the game.
    pub fn after_advance(&mut self) {
        for out in self.session.take_script_output() {
            self.script_output(out);
        }
        self.answer_script();
        for text in self.net.absent.news(&self.session) {
            self.ui.push_message(text, None, false);
        }
        self.check_end();
        self.follow_cheats();
        self.measure_army();
        if self.counts() && !self.hold && !self.frozen {
            let new = crate::platform::get().progress(self);
            self.net.toasts.extend(new.into_iter().map(|n| (n, Instant::now())));
        }
        self.select_new_specialists();
        // statistics history (also while no frames are drawn)
        let g = self.session.game();
        self.ui.record_history(g);
    }

    /// In a match for a best list: what the own army is worth stands on top, and after its last minute the
    /// match is entered.
    fn measure_army(&mut self) {
        let Some(contest) = self.session.in_contest().cloned() else {
            self.ui.script.might = None;
            return;
        };
        let (own, m) = (self.own_player(), self.session.running());
        let second = m.seconds() as i64;
        if self.ui.script.might.is_none_or(|s| s.0 != second) {
            self.ui.script.might = m.s4().map(|g| (second, wusel_match::figures::might(g, own)));
            if let Some(armies) = contest.score(m, own) {
                self.enter(contest, armies);
            }
        }
    }

    /// It has been played to the end for its list; from now on it is a match like any other.
    fn enter(&mut self, contest: Contest, armies: [Army; 2]) {
        let counts = !self.session.is_again() && !self.session.running().cheats().used();
        self.session.set_contest(Contest { done: true, ..contest.clone() });
        self.ui.script.might = None;
        // (with the last minute in it, whatever happens afterwards)
        self.write_down(self.desk());
        self.replay_rec.iter_mut().for_each(|r| r.settle());
        let file = self.replay_rec.as_ref().and_then(|r| r.file()).map(Path::to_path_buf);
        let result = season::result(armies[0].might, armies[1].might);
        let text = match counts {
            true => {
                let name = self.desk().people.into_iter().next().map_or_else(String::new, |p| p.1);
                let best = crate::season::finished(contest, name, armies, file);
                if best { tr!("season-done-best", result = result) } else { tr!("season-done", result = result) }
            }
            false => tr!("season-done-not", result = result),
        };
        self.ui.push_message(text, None, false);
    }

    /// Carriers the player had made into specialists (geologists, pioneers, thieves, …) are selected
    /// once they have their tool, one after the other. Nobody is disturbed by it: whoever has
    /// selected somebody, looks at a house or places one goes on with that, and the page that is
    /// open stays, as with those who are looked for.
    fn select_new_specialists(&mut self) {
        if self.looked.is_some() {
            return;
        }
        use crate::ui::Context;
        let player = self.player;
        let g = self.session.game();
        let trade = |id: Id| g.entities.get(id).filter(|e| e.alive).and_then(|e| g.entities.settler(e.id)).map_or(0, |s| s.stype);
        let now: std::collections::BTreeSet<Id> = g
            .entities
            .iter()
            .filter(|e| e.owner == player && e.alive && matches!(&e.kind, Kind::Settler(s) if becomes_specialist(s)))
            .map(|e| e.id)
            .collect();
        let done: Vec<Id> = self.converting.difference(&now).copied().filter(|&id| wusel_game::specialists::is_specialist(trade(id))).collect();
        self.converting = now;
        if done.is_empty() || self.ui.selected_building.is_some() || matches!(self.ui.context, Context::Building { .. }) {
            return;
        }
        if let Some(ids) = joined(&self.mil.selected, &self.called, &done, trade) {
            self.called.clone_from(&ids);
            self.ui.units.clone_from(&ids);
            self.mil.selected = ids;
        }
    }

    fn cell_pos(&self, x: i32, y: i32) -> Option<Pos> {
        let p = Pos::new(x, y);
        self.game().world.inside(p).then_some(p)
    }

    pub fn center_on(&mut self, p: Pos) {
        let w = &self.game().world;
        if !w.inside(p) {
            return;
        }
        let h = w.height[w.idx(p)];
        let to = landscape::point_pos(p.x as u32, p.y as u32, h);
        self.leave_place();
        self.camera.center = to;
    }

    /// Whether somebody at this view is one of these players (nobody named: everybody).
    fn is_meant(&self, to: &[u8]) -> bool {
        to.is_empty() || self.viewer().is_none_or(|p| to.contains(&p))
    }

    fn script_output(&mut self, out: ScriptOutput) {
        match out {
            ScriptOutput::Text { name, x, y } => {
                let t = self.ui.text_named(&name);
                let pos = (x != 0 || y != 0).then(|| self.cell_pos(x, y)).flatten();
                // Game.ShowText: permanent
                self.ui.push_permanent(t, pos);
            }
            ScriptOutput::Literal(t) => {
                self.ui.push_literal(t);
            }
            ScriptOutput::Message(told) if self.is_meant(&told.to) => {
                let place = told.place.and_then(|(x, y)| self.cell_pos(x, y));
                self.ui.push_told(told.text, place, told.seconds);
            }
            ScriptOutput::Point { x, y, seconds, to } if self.is_meant(&to) => {
                if let Some(at) = self.cell_pos(x, y) {
                    self.point_out(at, seconds.clamp(1, 600) as f32);
                }
            }
            ScriptOutput::Message(_) | ScriptOutput::Point { .. } => {}
            ScriptOutput::TutorialText { name, line } => {
                // each line stays until the next ShowText for it; opening
                // the window sends the script a "reset"
                let t = self.ui.text_named(&name);
                let opening = self.ui.script.tutorial.iter().all(|t| t.is_empty());
                self.ui.script.tutorial[(line != 0) as usize] = t;
                let before = std::mem::replace(&mut self.ui.script.tutorial_names[(line != 0) as usize], name);
                if before != self.ui.script.tutorial_names[(line != 0) as usize] {
                    self.flow.gone_on.heard();
                }
                if opening {
                    self.tell_script(News::Button(AGAIN));
                }
            }
            ScriptOutput::Clock(s) => self.ui.script.clock = Some(s),
            ScriptOutput::PlayerLost(p) if self.game().gave_up(p) => {
                let name = self.session.player_names().remove(&p).unwrap_or_else(|| self.ui.player_name(self.session.game(), p));
                let text = if p == self.player { tr!("gave-up-yourself") } else { tr!("gave-up", name = name.as_str()) };
                self.ui.push_message(text, None, false);
            }
            ScriptOutput::PlayerLost(p) => {
                if p != self.own_player() {
                    let t = self
                        .ui
                        .text_named("GUI_SYS_PLAYER_DESTROYED")
                        .replace("%s", &p.to_string());
                    self.ui.push_message(t, None, false);
                }
            }
            ScriptOutput::TeamWon { team, win, lose } => {
                let me = self.game().alliance(self.own_player());
                let won = team != 0 && team == me;
                self.end(won, if won { win } else { lose });
            }
            ScriptOutput::ScreenPos(x, y) => {
                if let Some(p) = self.cell_pos(x, y) {
                    self.center_on(p);
                }
            }
            ScriptOutput::Effect { effect, sound, x, y, delay } => {
                if let Some(at) = self.cell_pos(x, y) {
                    let now = self.session.game().tick;
                    let sound = u16::try_from(sound).ok().filter(|s| *s < 109);
                    self.own_mil().show_effect(now, delay, at, effect.clamp(0, 85) as u16, sound);
                }
            }
            ScriptOutput::Sound(id) => {
                if (0..109).contains(&id) {
                    self.audio.play(id as u16);
                }
            }
            ScriptOutput::Marker(m) => {
                self.ui.lesson_points(m.map(|(x, y)| [x, y]));
            }
            ScriptOutput::WorldCursor(m) => {
                self.ui.script.world_cursor = m.and_then(|(x, y)| self.cell_pos(x, y));
            }
            ScriptOutput::Zoom(z) => {
                self.look_from(crate::ui::zoom::Reach::Original.of_slider(z.clamp(1, 99)));
            }
            ScriptOutput::PressButton(d, c) => {
                let _ = self.ui.press_control(d, c);
                self.ui.lesson_turns(d, c);
                // (only what a hand turns to takes the arrow away)
                self.ui.script.news.retain(|n| *n != News::Button(0));
            }
            ScriptOutput::EnableOnly(mask) => self.ui.script.allowed = mask,
            ScriptOutput::EnableControls(ids) => {
                if let Some(a) = self.ui.script.allowed.as_mut() {
                    a.extend(ids);
                }
            }
            ScriptOutput::SelectNextBuilding(t) => self.select_next_building(t),
            ScriptOutput::RevealMap(on) => {
                if let Some(f) = self.own_mil().fog.as_mut() {
                    f.set_reveal(on);
                }
            }
            ScriptOutput::ResetFog => {
                if self.own_mil().fog.is_some() {
                    let fog = wusel_game::fog::Fog::new(self.session.game(), self.own_player());
                    self.own_mil().fog = Some(fog);
                    self.flow.cheats.sight = false;
                }
            }
            ScriptOutput::Exit => self.flow.exit = true,
            ScriptOutput::Error(e) => {
                log::warn!("script: {e}");
                if cfg!(debug_assertions) || std::env::var_os("WUSEL_SCRIPT_ERRORS").is_some() {
                    let first = e.lines().next().unwrap_or("").to_string();
                    self.ui
                        .push_message(format!("Script error: {first}"), None, true);
                }
            }
        }
    }

    fn select_next_building(&mut self, t: i32) {
        let cur = match self.ui.context {
            crate::ui::Context::Building { id } => id,
            _ => 0,
        };
        let me = self.player;
        let ids: Vec<(wusel_game::entity::Id, Pos)> = self
            .game()
            .entities
            .iter()
            .filter(|e| e.owner == me)
            .filter(|e| matches!(&e.kind, Kind::Building(b) if b.btype as i32 == t))
            .map(|e| (e.id, e.pos))
            .collect();
        let next = ids
            .iter()
            .find(|(id, _)| *id > cur)
            .or_else(|| ids.first())
            .copied();
        if let Some((id, p)) = next {
            self.select(id);
            self.center_on(p);
        }
    }

    fn end(&mut self, won: bool, message: Option<String>) {
        if self.flow.ended.is_some() {
            return;
        }
        let text = if won {
            self.ui.text_named("GUI_SYS_GAME_WON")
        } else {
            self.ui.text_named("GUI_SYS_GAME_LOST")
        };
        self.ui.script.banner = Some(text);
        self.ui.lesson.won = won;
        self.audio.gui_sound(4);
        if won && self.counts() && !std::mem::replace(&mut self.flow.known, true) {
            let g = self.session.game();
            let me = self.own_player();
            let foes: Vec<u8> = (1..=g.players.len() as u8).filter(|&p| g.alliance(p) != g.alliance(me)).collect();
            let win = crate::platform::Win {
                campaign: self.flow.info.campaign.map(|(c, i)| {
                    crate::campaign::by_id(c).is_some_and(|c| i + 1 == c.maps.len())
                }),
                tutorial: self.flow.info.tutorial.is_some(),
                multiplayer: self.session.is_multiplayer(),
                ai_opponents: foes.iter().any(|&p| g.ai_level(p) > 0),
                hard_ai: foes.iter().any(|&p| g.ai_level(p) >= 3),
            };
            let new = crate::platform::get().won(&win);
            self.net.toasts.extend(new.into_iter().map(|n| (n, Instant::now())));
        }
        let second = self.session.running().seconds() as u32;
        self.flow.ended = Some(End { won, message, second });
    }

    /// Show the end banner (offscreen tests).
    pub fn debug_end(&mut self, won: bool) {
        self.end(won, None);
    }

    /// Victory/defeat of the local player from the game state (also after
    /// a savegame was loaded or a message was missed).
    fn check_end(&mut self) {
        if self.flow.ended.is_some() || self.session.is_back() {
            return;
        }
        let g = self.game();
        if g.script.setup.mode == 5 {
            return;
        }
        let me = self.own_player();
        let m = self.session.running();
        let r = match g.winner() {
            Some(team) => Some(team != 0 && team == g.alliance(me)),
            None if !m.defeated(me) => None,
            None if self.company.iter().all(|p| m.defeated(p.0)) => Some(false),
            None => {
                if !std::mem::replace(&mut self.flow.out, true) {
                    let text = self.ui.text_named("GUI_SYS_GAME_LOST");
                    self.ui.push_forced(text);
                }
                None
            }
        };
        if let Some(won) = r {
            self.end(won, None);
        }
    }

    /// The game is over, and the people want to go. Nobody is sent away by the end alone.
    pub fn finished(&self) -> bool {
        self.flow.exit
    }

    /// Result for the end-of-game screen (`None` = no result, e.g. a
    /// tutorial left without winning).
    pub fn result(&self) -> GameResult {
        let (won, message) = self
            .flow
            .ended
            .as_ref()
            .map_or((false, None), |e| (e.won, e.message.clone()));
        let title = self.flow.info.title.clone();
        GameResult {
            won,
            campaign: self.flow.info.campaign,
            tutorial: self.flow.info.tutorial.is_some(),
            title,
            message,
            decided: self.flow.ended.as_ref().map(|e| e.second),
        }
    }

    /// Autosave is due (single-player games, always after so many minutes of the match).
    pub fn autosave_due(&mut self) -> bool {
        // (whoever has won may play on)
        let lost = self.flow.ended.as_ref().is_some_and(|e| !e.won);
        if self.session.is_multiplayer() || lost || self.session.is_back() {
            return false;
        }
        if crate::replay::is_trial() {
            self.flow.next_autosave = None;
            return false;
        }
        let period = wusel_game::game::BEAT.minutes(crate::settings::AUTOSAVE_MINUTES);
        let tick = self.game().tick;
        let next = (*self.flow.next_autosave.get_or_insert(tick + period)).min(tick + period);
        if tick >= next {
            self.flow.next_autosave = Some(tick + period);
            return true;
        }
        false
    }

    /// The same, if it can be seen beside the panel.
    pub(crate) fn place_in_view(&self, w: u32, h: u32) -> Option<[f32; 2]> {
        let [x, y, wide, high] = self.open_land((w, h));
        self.marked_place(w, h).filter(|p| (x..x + wide).contains(&p[0]) && (y..y + high).contains(&p[1]))
    }

    /// The cell a lesson speaks of, as a point of the view.
    pub fn marked_place(&self, w: u32, h: u32) -> Option<[f32; 2]> {
        let p = self.ui.script.world_cursor?;
        self.on_picture(p, (w, h))
    }
}
/// A carrier fetches the tool that makes a specialist of him.
pub(crate) fn becomes_specialist(s: &Settler) -> bool {
    matches!(s.activity, Activity::Convert { profession, then: 0, .. } if wusel_game::specialists::is_specialist(profession))
}

/// Whom an order sends somewhere: from then on they are at work, and whoever is done later does not
/// join them.
pub(crate) fn sent_off(c: &Command) -> Option<&[Id]> {
    match c {
        Command::MoveUnits { ids, .. }
        | Command::MoveSpecialists { ids, .. }
        | Command::PioneerWay { ids, .. }
        | Command::Probe { ids, .. }
        | Command::BoardFerry { ids, .. }
        | Command::DismissSpecialists { ids, .. } => Some(ids),
        _ => None,
    }
}

/// Who is selected when these are done: with those of their trade who were `called` before them and
/// have no order yet, if nobody else is. None: the player has selected somebody, and that stays.
fn joined(selected: &[Id], called: &[Id], done: &[Id], trade: impl Fn(Id) -> u16) -> Option<Vec<Id>> {
    let of = trade(*done.first()?);
    if !selected.iter().all(|id| called.contains(id) && trade(*id) == of) {
        return None;
    }
    Some(selected.iter().chain(done.iter().filter(|id| trade(**id) == of)).copied().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Specialists who are done join each other, but take nobody else's place.
    #[test]
    fn new_specialists_disturb_nobody() {
        // geologists have numbers up to 9, pioneers up to 19, soldiers are the others
        let trade = |id: Id| match id {
            0..=9 => 49,
            10..=19 => 47,
            _ => 29,
        };
        assert_eq!(joined(&[], &[], &[1, 2], trade), Some(vec![1, 2]));
        assert_eq!(joined(&[1, 2], &[1, 2], &[3], trade), Some(vec![1, 2, 3]));
        // the player took one of them, or let them all go
        assert_eq!(joined(&[2], &[1, 2], &[3], trade), Some(vec![2, 3]));
        assert_eq!(joined(&[], &[1, 2], &[3], trade), Some(vec![3]));
        // others are selected: soldiers, a geologist the player chose, those of another trade
        assert_eq!(joined(&[30], &[1, 2], &[3], trade), None);
        assert_eq!(joined(&[4], &[1, 2], &[3], trade), None);
        assert_eq!(joined(&[1, 2], &[1, 2], &[10], trade), None);
        assert_eq!(joined(&[], &[], &[1, 10], trade), Some(vec![1]));
        assert_eq!(joined(&[], &[], &[], trade), None);
        // those who were selected have been sent off (`called` is empty then): nobody joins them
        assert_eq!(joined(&[1, 2], &[], &[3], trade), None);
    }

    /// Orders that send somebody off name them; the others leave the selection as it is.
    #[test]
    fn orders_that_send_somebody_off() {
        let to = Pos::new(5, 5);
        let ids = vec![1, 2];
        assert_eq!(sent_off(&Command::MoveSpecialists { player: 1, ids: ids.clone(), to }), Some(&ids[..]));
        assert_eq!(sent_off(&Command::MoveUnits { player: 1, ids: ids.clone(), to, flags: 0 }), Some(&ids[..]));
        assert_eq!(sent_off(&Command::PioneerWay { player: 1, ids: ids.clone(), to }), Some(&ids[..]));
        assert_eq!(sent_off(&Command::Demolish { id: 1 }), None);
        assert_eq!(sent_off(&Command::SetGroup { player: 1, group: 1, ids }), None);
    }
}
