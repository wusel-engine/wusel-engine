//! In-game chat and pause (multiplayer; pause also in single player).

use crate::replay::matches::Whole;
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
    /// The keys of a secret match, as far as they are with the player's own ([`Session::keep_keys`]).
    pub(crate) keys: Option<wusel_net::keys::Secret>,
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

/// The same as the window with the chat knows it.
pub fn audience(to: &Hearers) -> crate::ui::news::Audience {
    use crate::ui::news::Audience;
    match to {
        Hearers::All => Audience::All,
        Hearers::Allies => Audience::Allies,
        Hearers::One(_) => Audience::One,
        Hearers::These(_) => Audience::Some,
    }
}

fn across(to: &Hearers, allies: bool) -> Hearers {
    if *to == Hearers::All && allies { Hearers::Allies } else { Hearers::All }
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
                PhysicalKey::Code(KeyCode::Tab) => self.other_hearers(session),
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
        if session.may_type() {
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

    /// For everybody or for the allies, if there are any: a key that goes to and fro. (Single ones are named in the line,
    /// or chosen in front of it.)
    fn other_hearers(&mut self, session: &Session) {
        let allies = session.hearers(session.player()).contains(&Hearers::Allies);
        self.to = across(&self.to, allies);
    }

    /// The lines are for the next ones of those one can write to.
    pub fn next_hearers(&mut self, session: &Session) {
        let all = session.hearers(session.player());
        let at = all.iter().position(|h| *h == self.to).map_or(0, |i| i + 1);
        self.to = all[at % all.len()].clone();
    }

    /// There is a choice whom the lines are for.
    pub fn hearers(&self, session: &Session) -> bool {
        self.to != Hearers::All || session.hearers(session.player()).len() > 1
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

    /// Save it (in the background) to `saves/network/autosave.wuselsave`. `desk`: what lists show of it.
    pub fn autosave(&mut self, session: &Session, texture_set: u32, desk: crate::savegame::Desk, by_itself: crate::savegame::ByItself) {
        let Some(roster) = session.roster() else {
            return;
        };
        let whole = Whole { kept: session.kept(), texture_set, desk, roster: Some(roster) };
        self.saving = Some(std::thread::spawn(move || {
            let path = crate::savegame::network_path_of(&crate::savegame::slot("autosave"), &whole.kept.game);
            crate::savegame::keep_older(&path);
            match crate::savegame::save_whole(&path, &whole) {
                Ok(()) => {
                    by_itself.done(whole.kept.game.seconds());
                    log::info!("autosaved {}", path.display());
                }
                Err(e) => log::warn!("autosave failed: {e:#}"),
            }
        }));
    }

    /// Whether a single player game is paused (the scene skips advancing).
    pub fn paused(&self, session: &Session) -> bool {
        self.local_paused && !session.is_multiplayer() && session.taking_part().is_none()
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

    /// Chat lines (their numbers) and the one that is typed, as rows of the
    /// screen: a long one needs several.
    pub fn rows(&self, session: &Session, heard: &[usize], text: &mut TextRenderer, w: u32) -> Vec<String> {
        let room = (w as f32 - CHAT.0 - 20.0).max(100.0);
        let mut wrap = |line: String| crate::painter::wrap(&line, room, |s| text.line_width(s, FONT));
        let said = |n: &usize| {
            let line = session.chat().get(*n)?;
            Some(format!("{}: {}", session.sender(line), line.text))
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

    /// The rows of the chat, top centre (none if it stands elsewhere). `below`: so far down
    /// something else reaches.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        rows: &[String],
        text: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &mut crate::sprite::Atlas,
        batch: &mut crate::sprite::Batch,
        w: u32,
        below: f32,
    ) {
        let (x, mut y) = (CHAT.0, CHAT.1 + below);
        for row in rows {
            text.draw(device, queue, atlas, batch, row, FONT, [x, y, w as f32 - x - 20.0, LINE], Align::Left, true, false);
            y += LINE;
        }
    }

    /// What everybody should see in the middle of the screen, and how far down: achievements just unlocked, and that the
    /// match pauses.
    pub fn notices(&mut self, session: &Session, h: u32) -> Vec<(String, f32)> {
        let mut all = Vec::new();
        self.toasts.retain(|(_, t)| t.elapsed() < Duration::from_secs(6));
        for (i, (name, _)) in self.toasts.iter().enumerate() {
            all.push((tr!("achievement-unlocked", name = name.as_str()), h as f32 * 0.12 + i as f32 * 44.0));
        }
        // (the bar of the time lies there, and its buttons say so)
        if self.paused(session) && !session.is_turning() {
            all.push((tr!("game-paused"), h as f32 * 0.2));
        }
        all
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

    /// One press too many must not choose a single person whom nobody meant.
    #[test]
    fn tab_goes_to_and_fro() {
        assert_eq!(across(&Hearers::All, true), Hearers::Allies);
        assert_eq!(across(&Hearers::Allies, true), Hearers::All);
        assert_eq!(across(&Hearers::One(3), true), Hearers::All);
        assert_eq!(across(&Hearers::All, false), Hearers::All);
    }

    /// What was meant for one must not be read by all, also where it can reach nobody.
    #[test]
    fn a_whisper_never_becomes_a_line_for_all() {
        let mut session = crate::among::placeholder().unwrap();
        let mut net = NetUi { input: Some("/w Clara our secret".into()), ..NetUi::default() };
        assert!(net.key(&mut session, PhysicalKey::Code(KeyCode::Enter), None));
        assert!(session.chat().is_empty() && net.refused.is_some());
        assert_eq!(net.input.as_deref(), Some("/w Clara our secret"), "it can be put right");
        session.say("!w Clara our secret");
        assert!(session.chat().is_empty());
    }

    /// Enter sends what is written and closes the line, as in the original; Esc only closes it.
    #[test]
    fn a_line_is_sent_and_closed() {
        let mut session = crate::among::placeholder().unwrap();
        let mut net = NetUi::default();
        let enter = PhysicalKey::Code(KeyCode::Enter);
        assert!(!net.key(&mut session, enter, None), "that key only opens it, and somebody else asks for that");
        net.input = Some("hello".into());
        assert!(net.key(&mut session, enter, None));
        assert_eq!((net.input.as_deref(), net.refused.is_some()), (None, false));
        assert_eq!(session.chat().last().map(|l| l.text.as_str()), Some("hello"));
        // nothing written: nothing is said
        net.input = Some(" ".into());
        assert!(net.key(&mut session, enter, None) && net.input.is_none() && session.chat().len() == 1);
        net.input = Some("wait".into());
        assert!(net.key(&mut session, PhysicalKey::Code(KeyCode::Escape), None) && net.input.is_none() && session.chat().len() == 1);
    }

    #[test]
    fn a_long_line_needs_several_rows() {
        let mut text = TextRenderer::new().unwrap();
        let line = "all of us attack the tower at the river from both sides ".repeat(4);
        let rows = crate::painter::wrap(&line, 300.0, |s| text.line_width(s, FONT));
        assert!(rows.len() > 3 && rows.iter().all(|r| text.line_width(r, FONT) <= 300.0), "{rows:?}");
    }
}
