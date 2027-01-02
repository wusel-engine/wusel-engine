// SPDX-License-Identifier: GPL-3.0-or-later

//! Before a match begins: the first time old matches are in the way, the player says from when on
//! they may go. Until then none goes (`replay::space`).

use super::{Home, waiting};
use crate::replay::space::{self, Asked};
use crate::{dates, replay, settings};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use wusel_menu::{Out, Question};

const ID: &str = "old-matches";

/// What the answers set, in their order. The first one is no answer yet: with the next start of the
/// program they are asked again.
const ANSWERS: [Option<u32>; 4] = [None, Some(0), Some(90), Some(30)];

/// Once in every program.
static ASKED: AtomicBool = AtomicBool::new(false);

/// Whether that question came since the program was started.
pub(super) fn has_asked() -> bool {
    ASKED.load(Relaxed)
}

/// Something else is asked about what was saved: this waits for the next start.
pub(super) fn not_now() {
    ASKED.store(true, Relaxed);
}

#[derive(Default)]
pub(super) struct Old {
    /// What they wanted to do, until they have answered.
    then: Option<Out>,
}

impl Home {
    /// `true`: a match is about to begin, and there is something to say first. It begins after that.
    pub(super) fn asks_limits(&mut self, out: &Out) -> bool {
        let begins = matches!(out, Out::Continue | Out::Mission { .. } | Out::Load(_) | Out::Start(_) | Out::Season(wusel_menu::SeasonStep::Play { .. }));
        // (the others in a room do not wait for it)
        if !begins || ASKED.load(Relaxed) || self.rooms.room.is_some() || !replay::recording() {
            return false;
        }
        let Some(asked) = space::asks() else { return false };
        ASKED.store(true, Relaxed);
        self.old = Old { then: Some(out.clone()) };
        self.menu.ask(&mut self.ui, question(asked));
        true
    }

    /// `false`: that was not the question.
    pub(super) fn limits_answered(&mut self, id: &str, answer: usize) -> bool {
        if id != ID {
            return false;
        }
        if let Some(Some(days)) = ANSWERS.get(answer) {
            settings::update(|s| s.match_days = Some(*days));
        }
        if let Some(out) = self.old.then.take() {
            self.serve(out);
        }
        true
    }
}

fn question(Asked { limits, bytes, oldest }: Asked) -> Question {
    let date = dates::day(dates::day_at(oldest));
    let text = tr!("match-old-text", size = waiting::needed(bytes).as_str(), room = limits.bytes / 1_000_000_000, date = date.as_str());
    let days = |d: u32| if d == 0 { tr!("opt-match-days-never") } else { tr!(&format!("opt-match-days-{d}")) };
    let answers = ANSWERS.iter().map(|a| a.map_or_else(|| tr!("match-old-later"), days)).collect();
    Question { id: ID.into(), title: tr!("match-old"), text, answers, ..Question::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each answer is a choice of the option, and has a name.
    #[test]
    fn every_answer_can_be_set() {
        let limits = space::Limits { days: 30, bytes: 5_000_000_000 };
        let q = question(Asked { limits, bytes: 1_234_000_000, oldest: 1_790_000_000 });
        assert!(ANSWERS.iter().flatten().all(|d| space::DAYS.contains(d)) && q.answers.len() == ANSWERS.len());
        for (n, a) in q.answers.iter().enumerate() {
            assert!(!a.starts_with("opt-") && !a.starts_with("match-") && !q.answers[..n].contains(a), "{a}");
        }
        assert!(!q.text.starts_with("match-"), "{}", q.text);
    }
}
