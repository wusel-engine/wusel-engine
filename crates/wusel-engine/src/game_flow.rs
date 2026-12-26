//! The game's course as the client sees it: what the map script posts
//! (`ScriptOutput`), the end of the game (victory or defeat of the local
//! player, `Tutorial.Exit`), autosaves and the tutorial helper's events.

use crate::landscape;
use crate::lesson::AGAIN;
use crate::scene::Scene;
use crate::launch::GameResult;
use wusel_game::entity::Kind;
use wusel_game::grid::Pos;
use wusel_game::screen::News;
use wusel_game::script::ScriptOutput;
use std::path::{Path, PathBuf};
use std::time::Instant;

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
    /// Tick of the next autosave.
    next_autosave: Option<u32>,
    pub(crate) cheats: crate::cheats::Seen,
    /// What the script knows of this screen (`lesson.rs`).
    pub(crate) said: Vec<crate::lesson::Said>,
}

impl Flow {
    /// The match is at another time now.
    pub fn jump(&mut self) {
        (self.ended, self.out) = (None, false);
        self.said.clear();
    }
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
            info.title = tr!("flow-tutorial", n = info.tutorial.unwrap_or(0));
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
            info.title = texts(
                &self.ui,
                &if n == 12 {
                    "GUI_S4S_TTORIAL_12_TT".to_string()
                } else {
                    format!("GUI_S4S_TTORIAL{n}_TT")
                },
            );
            briefing = Some((
                info.title.clone(),
                texts(&self.ui, &format!("GUI_S4S_TTEXP{n}_TT")),
            ));
        } else if let Some(p) = map {
            if let Ok(m) = wusel_match::setup::random::settlers_iv(p) {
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
        self.ui.script.briefing = briefing;
        self.ui.script.tutorial_game = info.tutorial.is_some();
        self.flow.info = info;
        self.recall_lesson();
        let a = self.audio.settings;
        self.audio.set_settings(crate::settings::get().audio(a));
    }

    /// A lesson that is taken up again, or gone back in, has on the screen what it had.
    pub(crate) fn recall_lesson(&mut self) {
        if self.flow.info.tutorial.is_some() {
            self.ui.script.tutorial = Default::default();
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
        if self.counts() && !self.hold && !self.frozen {
            let new = crate::platform::get().progress(self);
            self.net.toasts.extend(new.into_iter().map(|n| (n, Instant::now())));
        }
        self.select_new_specialists();
        // statistics history (also while no frames are drawn)
        let g = self.session.game();
        self.ui.record_history(g);
    }

    /// A carrier the player had made into a specialist (geologist, pioneer,
    /// thief, …) is selected once he has his tool, like in the original.
    fn select_new_specialists(&mut self) {
        if self.looked.is_some() {
            return;
        }
        use wusel_game::entity::{Activity, Kind};
        let player = self.player;
        let g = self.session.game();
        let now: std::collections::BTreeSet<wusel_game::entity::Id> = g
            .entities
            .iter()
            .filter(|e| e.owner == player && e.alive)
            .filter(|e| {
                matches!(&e.kind, Kind::Settler(s) if matches!(s.activity,
                    Activity::Convert { profession, then: 0, .. }
                        if wusel_game::specialists::is_specialist(profession)))
            })
            .map(|e| e.id)
            .collect();
        let done: Vec<wusel_game::entity::Id> = self
            .converting
            .difference(&now)
            .copied()
            .filter(|&id| {
                g.entities.get(id).is_some_and(|e| {
                    e.alive
                        && matches!(&e.kind, Kind::Settler(s)
                            if wusel_game::specialists::is_specialist(s.stype))
                })
            })
            .collect();
        self.converting = now;
        // (whoever places a house meanwhile goes on with it)
        if !done.is_empty() && self.ui.selected_building.is_none() {
            self.mil.selected = done;
            self.ui.units = self.mil.selected.clone();
            self.ui.show_units();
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
                self.ui.script.tutorial_names[(line != 0) as usize] = name;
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
            ScriptOutput::Effect { sound, x, y, .. } => {
                // visual effects are not drawn yet; their sound is played
                if (0..109).contains(&sound) {
                    if let Some(p) = self.cell_pos(x, y) {
                        let (w, h) = self.view_size();
                        let (camera, (w, h)) = self.on_screen(w, h);
                        let view = crate::audio::View::new(&camera, w, h);
                        let g = self.session.game();
                        self.audio.play_at_cell(g, &view, sound as u16, p);
                    }
                }
            }
            ScriptOutput::Sound(id) => {
                if (0..109).contains(&id) {
                    self.audio.play(id as u16);
                }
            }
            ScriptOutput::Marker(m) => {
                self.ui.script.marker = m.map(|(x, y)| [x, y]);
            }
            ScriptOutput::WorldCursor(m) => {
                self.ui.script.world_cursor = m.and_then(|(x, y)| self.cell_pos(x, y));
            }
            ScriptOutput::Zoom(z) => {
                self.look_from(crate::ui::zoom::Reach::Original.of_slider(z.clamp(1, 99)));
            }
            ScriptOutput::PressButton(d, c) => {
                let _ = self.ui.press_control(d, c);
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

    /// Autosave is due (single-player games, every N game minutes).
    pub fn autosave_due(&mut self) -> bool {
        // (whoever has won may play on)
        let lost = self.flow.ended.as_ref().is_some_and(|e| !e.won);
        if self.session.is_multiplayer() || lost || self.session.is_back() {
            return false;
        }
        let m = crate::settings::get().autosave_minutes;
        if m == 0 || crate::replay::is_trial() {
            self.flow.next_autosave = None;
            return false;
        }
        // ticks per game minute: 60 s / 0.071 s
        let period = (m as f32 * 60.0 / 0.071) as u32;
        let tick = self.game().tick;
        let next = (*self.flow.next_autosave.get_or_insert(tick + period)).min(tick + period);
        if tick >= next {
            self.flow.next_autosave = Some(tick + period);
            return true;
        }
        false
    }

    /// The cell a lesson speaks of, as a point of the view.
    pub fn marked_place(&self, w: u32, h: u32) -> Option<[f32; 2]> {
        let p = self.ui.script.world_cursor?;
        let wd = &self.game().world;
        let at = landscape::point_pos(p.x as u32, p.y as u32, wd.height[wd.idx(p)]);
        let cam = &self.camera;
        Some([(at[0] - cam.center[0]) * cam.zoom + w as f32 / 2.0, (at[1] - cam.center[1]) * cam.zoom + h as f32 / 2.0])
    }
}
