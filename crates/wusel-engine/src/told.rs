// SPDX-License-Identifier: GPL-3.0-or-later

//! What the scripts of maps and modes ([`wusel_match::script`]) say to whoever sits here, in
//! their language: messages, places to look at, and lines for goals, clocks and points.

use crate::replay::clock;
use crate::tr;
use std::collections::BTreeMap;
use wusel_match::{Match, Order};
use wusel_match::script::state::{GoalState, Note};

/// Something new for one view.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Line { text: String, at: Option<[u16; 2]>, is_error: bool },
    Look([u16; 2]),
    /// A sign there.
    Point([u16; 2]),
}

/// Remembers what was told already.
#[derive(Default)]
pub struct Ear {
    after: u32,
}

impl Ear {
    /// What has come since the last time for these viewers (`None`: somebody who only watches,
    /// and hears what is said to anybody), with the number of the viewer.
    pub fn listen(&mut self, m: &Match, viewers: &[Option<u8>], names: impl Fn() -> BTreeMap<u8, String>) -> Vec<(usize, Told)> {
        let after = std::mem::replace(&mut self.after, m.tick()).min(m.tick());
        let mut news = m.script_news(after).peekable();
        if news.peek().is_none() {
            return Vec::new();
        }
        let (names, language) = (names(), tr::language());
        let mut all: Vec<(usize, Told)> = Vec::new();
        for note in news {
            for (n, viewer) in viewers.iter().enumerate() {
                let is_for = |p: u8| viewer.is_none_or(|v| v == p);
                let told = match note {
                    Note::Say { player, text, at } if is_for(*player) => {
                        Told::Line { text: text.read(&language, &|p| crate::goal::name(m, &names, p)), at: *at, is_error: false }
                    }
                    Note::Look { player, at } if *viewer == Some(*player) => Told::Look(*at),
                    Note::Point { player, at } if is_for(*player) => Told::Point(*at),
                    // (everybody at the screen sees it, once)
                    Note::Error { script, text } if n == 0 => Told::Line { text: format!("{script}: {text}"), at: None, is_error: true },
                    _ => continue,
                };
                // (a watcher does not need to read twice what was said to two)
                if !all.contains(&(n, told.clone())) {
                    all.push((n, told));
                }
            }
        }
        all
    }
}

/// Mistakes in the programs of the computer players that think here, as lines with their names.
pub fn faults(session: &mut crate::session::Session) -> Vec<String> {
    let new = session.take_faults();
    let m = session.running();
    new.into_iter().map(|(player, text)| format!("{}: {text}", crate::goal::name(m, &BTreeMap::new(), player))).collect()
}

/// A question of a script that waits for an answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// For [`answer`].
    pub id: u64,
    pub who: String,
    pub text: String,
    pub answers: Vec<String>,
    /// Seconds that are left.
    pub left: Option<u32>,
}

/// What `me` is asked now; one after the other.
pub fn asked(m: &Match, me: Option<u8>, names: &BTreeMap<u8, String>) -> Option<Asked> {
    let (scripts, me) = m.scripts().zip(me)?;
    let mut all = (0u64..).zip(scripts.all()).flat_map(|(n, s)| s.questions().map(move |(id, q)| (n << 32 | u64::from(id), q)));
    let (id, q) = all.find(|(_, q)| q.player == me)?;
    let language = tr::language();
    let read = |text: &wusel_match::script::texts::Say| text.read(&language, &|p| crate::goal::name(m, names, p));
    let left = |end: u64| u32::try_from(end.saturating_sub(m.script_time()).div_ceil(1000)).unwrap_or(u32::MAX);
    Some(Asked {
        id,
        who: q.who.as_ref().map(read).unwrap_or_default(),
        text: read(&q.text),
        answers: q.answers.iter().map(|(_, text)| text.as_ref().map_or_else(|| tr!("page-ok"), read)).collect(),
        left: q.ends.map(left),
    })
}

/// The order that answers it.
pub fn answer(question: u64, choice: u8) -> Order {
    Order::Answer { script: (question >> 32) as u8, question: question as u32, choice }
}

/// Goals, clocks and points as short lines, for `me` or somebody who only watches.
pub fn lines(m: &Match, me: Option<u8>, names: &BTreeMap<u8, String>) -> Vec<String> {
    let Some(scripts) = m.scripts() else { return Vec::new() };
    let (now, language) = (m.script_time(), tr::language());
    let read = |text: &wusel_match::script::texts::Say| text.read(&language, &|p| crate::goal::name(m, names, p));
    let is_for = |players: &[u8]| me.is_none_or(|me| players.contains(&me));
    let mut out = Vec::new();
    for s in scripts.all() {
        for (_, c) in s.clocks().filter(|(_, c)| is_for(&c.players)) {
            let time = clock(c.left_at(now).div_ceil(1000));
            let text = read(&c.text);
            out.push(if text.is_empty() { time } else { format!("{text} – {time}") });
        }
        for (_, g) in s.goals().filter(|(_, g)| !g.hidden && is_for(&g.players)) {
            let text = read(&g.text);
            out.push(match g.state {
                GoalState::Done => tr!("ui-goal-done", text = text.as_str()),
                GoalState::Failed => tr!("ui-goal-failed", text = text.as_str()),
                GoalState::Open if g.of > 1 => format!("{text}: {}/{}", g.now, g.of),
                GoalState::Open => text,
            });
        }
        for (_, points) in s.scores().filter(|(_, s)| !s.hidden) {
            out.push(read(&points.text));
            // (some matches keep the numbers of others secret until the end)
            let is_open = |t: &[u8]| me.is_none_or(|me| t.iter().all(|p| m.shows_statistics(me, *p)));
            let mut all: Vec<(f64, &Vec<u8>)> = points.points.iter().zip(scripts.teams()).filter_map(|(p, t)| Some(((*p)?, t))).filter(|(_, t)| is_open(t)).collect();
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (n, (number, team)) in (1..).zip(all).filter(|(n, (_, t))| *n <= 3 || me.is_some_and(|me| t.contains(&me))) {
                let who: Vec<String> = team.iter().map(|p| crate::goal::name(m, names, *p)).collect();
                out.push(format!("{n}. {}: {number}", who.join(", ")));
            }
        }
    }
    out
}
