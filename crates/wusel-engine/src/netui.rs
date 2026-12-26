//! In-game chat and pause (multiplayer; pause also in single player).

use crate::session::{Hearers, Session};
use crate::text::{Align, TextRenderer};
use std::time::{Duration, Instant};
use winit::keyboard::{KeyCode, PhysicalKey};

/// How long a chat line stays on screen.
const SHOW: Duration = Duration::from_secs(15);
/// Where they begin, how high each is, and how many there are at most.
const CHAT: (f32, f32) = (280.0, 12.0);
const LINE: f32 = 20.0;
const LINES: usize = 6;
/// Rows of the screen for them at most, as long as they are.
const ROWS: usize = 9;
/// Its letters.
const FONT: u8 = 9;

#[derive(Default)]
pub struct NetUi {
    /// Chat line being typed (Enter opens, Enter sends, Esc cancels).
    pub input: Option<String>,
    /// What stood in it when the keyboard of a phone was put away, for the next time.
    draft: String,
    /// Whom the lines are for.
    pub to: Hearers,
    /// Who has left, and who comes back.
    pub(crate) absent: crate::absent::Absent,
    /// Why the last line was not sent, until the player has been told.
    pub refused: Option<String>,
    /// When each chat line arrived.
    times: Vec<Instant>,
    /// So many of them come from the lobby, where everybody has read them.
    pub before: usize,
    /// Single player pause.
    pub local_paused: bool,
    last_autosave: Option<Instant>,
    saving: Option<std::thread::JoinHandle<()>>,
    /// Achievements unlocked here (name), and when: shown for a while.
    pub toasts: Vec<(String, Instant)>,
}

/// Network games are saved this often (any player can host the save again).
const AUTOSAVE: Duration = Duration::from_secs(300);

/// Letters of a line.
pub const MOST: usize = 255;

/// Goes on with a line, as far as there is room.
fn write(line: &mut String, text: &str) {
    let room = MOST.saturating_sub(line.chars().count());
    line.extend(text.chars().filter(|c| !c.is_control()).take(room));
}

impl NetUi {
    /// Keyboard in game: a line that is typed. Returns true if the key was used here.
    pub fn key(&mut self, session: &mut Session, key: PhysicalKey, text: Option<&str>) -> bool {
        if let Some(line) = &mut self.input {
            match key {
                PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => {
                    let line = std::mem::take(line);
                    self.input = None;
                    if !line.trim().is_empty()
                        && let Err(why) = session.say_to(session.player(), self.to.clone(), line.trim())
                    {
                        // (what was typed is still there for others)
                        (self.refused, self.input) = (Some(why), Some(line));
                    }
                }
                PhysicalKey::Code(KeyCode::Tab) => self.next_hearers(session),
                PhysicalKey::Code(KeyCode::Escape) => self.input = None,
                PhysicalKey::Code(KeyCode::Backspace) => {
                    line.pop();
                }
                _ => {
                    write(line, text.unwrap_or(""));
                }
            }
            return true;
        }
        false
    }

    /// The next keys are a line for the others, if one may talk here.
    pub fn open_chat(&mut self, session: &Session) {
        if session.chat_allowed() {
            self.input = Some(std::mem::take(&mut self.draft));
        }
    }

    /// Nobody writes any more, but the line was not sent.
    pub fn put_aside(&mut self) {
        self.draft = self.input.take().unwrap_or_default();
    }

    /// The same, and only allies are to read it. Without any it is not sent: it must not go to
    /// everybody instead.
    pub fn open_team_chat(&mut self, session: &Session) {
        self.open_chat(session);
        if self.input.is_some() && session.is_multiplayer() {
            self.to = Hearers::Allies;
        }
    }

    /// The lines are for the next ones of those one can write to.
    pub fn next_hearers(&mut self, session: &Session) {
        let all = session.hearers(session.player());
        let at = all.iter().position(|h| *h == self.to).map_or(0, |i| i + 1);
        self.to = all[at % all.len()].clone();
    }

    /// Whom the lines are for, in words, if there is a choice.
    pub fn hearers(&self, session: &Session) -> Option<String> {
        (self.to != Hearers::All || session.hearers(session.player()).len() > 1).then(|| session.hearers_name(&self.to))
    }

    /// (The viewer of a replay has keys of its own.)
    pub fn toggle_pause(&mut self, session: &mut Session) {
        if matches!(session, Session::Replay(_)) {
        } else if session.is_multiplayer() {
            session.toggle_pause();
        } else {
            self.local_paused = !self.local_paused;
        }
    }

    /// Whether a network game is to be saved now: every few minutes.
    pub fn autosave_due(&mut self, session: &Session) -> bool {
        if session.roster().is_none() {
            return false;
        }
        let since = self.last_autosave.get_or_insert_with(Instant::now);
        let due = since.elapsed() >= AUTOSAVE && self.saving.as_ref().is_none_or(|h| h.is_finished());
        if due {
            self.last_autosave = Some(Instant::now());
        }
        due
    }

    /// Save it (in the background) to `saves/network/autosave.s4mp`. `desk`: what lists show of it.
    pub fn autosave(&mut self, session: &Session, texture_set: u32, desk: crate::savegame::Desk, by_itself: crate::savegame::ByItself) {
        let Some(roster) = session.roster() else {
            return;
        };
        let kept = session.kept();
        self.saving = Some(std::thread::spawn(move || {
            let path = crate::savegame::network_dir().join(crate::savegame::slot("autosave") + ".s4mp");
            crate::savegame::keep_older(&path);
            match kept.crew().and_then(|crew| crate::savegame::save_network_with(&path, &kept.game, &crew, texture_set, &desk, &roster)) {
                Ok(()) => {
                    by_itself.done(kept.game.seconds());
                    log::info!("autosaved {}", path.display());
                }
                Err(e) => log::warn!("autosave failed: {e:#}"),
            }
        }));
    }

    /// Whether a single player game is paused (the scene skips advancing).
    pub fn paused(&self, session: &Session) -> bool {
        self.local_paused && !session.is_multiplayer()
    }

    /// The numbers of the chat lines that are to be seen: the last ones, for a while.
    pub fn shown(&mut self, session: &Session) -> Vec<usize> {
        self.shown_of(session.chat().len())
    }

    fn shown_of(&mut self, n: usize) -> Vec<usize> {
        while self.times.len() < n {
            self.times.push(Instant::now());
        }
        let open = self.input.is_some();
        let lines: Vec<usize> = (0..n).filter(|&i| open || i >= self.before && self.times[i].elapsed() < SHOW).collect();
        lines[lines.len().saturating_sub(LINES)..].to_vec()
    }

    /// Chat lines (their numbers, and when they were said) and the one that is typed, as rows of the
    /// screen: a long one needs several.
    pub fn rows(&self, session: &Session, heard: &[(usize, Option<String>)], text: &mut TextRenderer, w: u32) -> Vec<String> {
        let room = (w as f32 - CHAT.0 - 20.0).max(100.0);
        let mut wrap = |line: String| crate::painter::wrap(&line, room, |s| text.line_width(s, FONT));
        let said = |(n, time): &(usize, Option<String>)| {
            let line = session.chat().get(*n)?;
            let time = time.as_ref().map(|t| format!("{t}  ")).unwrap_or_default();
            Some(format!("{time}{}: {}", session.sender(line), line.text))
        };
        let mut rows: Vec<String> = heard.iter().filter_map(said).flat_map(&mut wrap).collect();
        if let Some(line) = &self.input {
            let line = match &self.to {
                Hearers::All => tr!("chat-say", line = line.as_str()),
                to => format!("{}: {line}", session.hearers_name(to)),
            };
            rows.extend(wrap(line + "_"));
        }
        rows.split_off(rows.len().saturating_sub(ROWS))
    }

    /// Where so many rows stand, if there are any. `below`: so far down something else reaches.
    pub fn chat_area(rows: usize, w: u32, below: f32) -> Option<[f32; 4]> {
        (rows > 0).then(|| [CHAT.0 - 8.0, CHAT.1 - 4.0 + below, w as f32 - CHAT.0 - 4.0, rows as f32 * LINE + 8.0])
    }

    /// The rows of the chat, top centre (none if it stands elsewhere). `below`: so far down
    /// something else reaches.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        session: &Session,
        rows: &[String],
        text: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut crate::sprite::Atlas,
        batch: &mut crate::sprite::Batch,
        w: u32,
        h: u32,
        below: f32,
    ) {
        let (x, mut y) = (CHAT.0, CHAT.1 + below);
        for row in rows {
            text.draw(device, queue, atlas, batch, row, FONT, [x, y, w as f32 - x - 20.0, LINE], Align::Left, true, false);
            y += LINE;
        }
        // achievements just unlocked
        self.toasts.retain(|(_, t)| t.elapsed() < Duration::from_secs(6));
        for (i, (name, _)) in self.toasts.iter().enumerate() {
            let line = tr!("achievement-unlocked", name = name.as_str());
            text.draw(
                device,
                queue,
                atlas,
                batch,
                &line,
                1,
                [0.0, h as f32 * 0.12 + i as f32 * 30.0, w as f32, 30.0],
                Align::Center,
                true,
                false,
            );
        }
        // (the bar of the time lies there, and its buttons say so)
        if self.paused(session) && !session.is_turning() {
            text.draw(
                device,
                queue,
                atlas,
                batch,
                &tr!("game-paused"),
                1,
                [0.0, h as f32 * 0.2, w as f32, 30.0],
                Align::Center,
                true,
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line has as many letters in every language, and none too many.
    #[test]
    fn letters_of_a_line() {
        for (letter, wide) in [("a", 1), ("я", 2), ("中", 3)] {
            let mut line = letter.repeat(MOST - 1);
            write(&mut line, "\u{8}\r");
            write(&mut line, &letter.repeat(5));
            assert_eq!((line.chars().count(), line.len()), (MOST, MOST * wide));
        }
    }

    /// What was said in the lobby stands there only for whoever writes.
    #[test]
    fn lines_of_the_lobby() {
        let mut net = NetUi { before: 2, ..NetUi::default() };
        assert!(net.shown_of(2).is_empty());
        assert_eq!(net.shown_of(3), [2]);
        net.input = Some(String::new());
        assert_eq!(net.shown_of(3), [0, 1, 2]);
    }

    #[test]
    fn a_long_line_needs_several_rows() {
        let mut text = TextRenderer::new().unwrap();
        let line = "all of us attack the tower at the river from both sides ".repeat(4);
        let rows = crate::painter::wrap(&line, 300.0, |s| text.line_width(s, FONT));
        assert!(rows.len() > 3 && rows.iter().all(|r| text.line_width(r, FONT) <= 300.0), "{rows:?}");
        assert!(NetUi::chat_area(0, 800, 0.0).is_none());
        assert_eq!(NetUi::chat_area(3, 800, 10.0).unwrap()[3], 3.0 * LINE + 8.0);
    }
}
