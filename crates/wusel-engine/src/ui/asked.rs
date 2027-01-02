// SPDX-License-Identifier: GPL-3.0-or-later

//! A question of a script with its answers, in a window like the one of the tutorial: at the
//! bottom, right of the panel. The answers are pressed like the lines of that one.

use super::flat::{self, ALL, LINE, TEXT, TITLE, coat};
use super::{Ui, UiEvent};
use crate::objects::SpriteCache;
use crate::sprite::Batch;
use crate::told::Asked;
use std::time::{Duration, Instant};

/// Nobody means what lies there since a moment ago.
const TOO_SOON: Duration = Duration::from_millis(500);

pub(super) struct Shown {
    pub(super) asked: Asked,
    since: Instant,
    /// Answered: it is gone as soon as the match knows.
    pub(super) done: bool,
    /// The window and the answers in it, as they were drawn last.
    window: [f32; 4],
    answers: Vec<[f32; 4]>,
}

fn inside(r: [f32; 4], (x, y): (f32, f32)) -> bool {
    x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
}

impl Ui {
    /// What the player is asked at the moment.
    pub fn ask(&mut self, asked: Option<Asked>) {
        let Some(asked) = asked else { return self.script.asked = None };
        match &mut self.script.asked {
            Some(s) if s.asked.id == asked.id => s.asked = asked,
            s => {
                *s = Some(Shown { asked, since: Instant::now(), done: false, window: [0.0; 4], answers: Vec::new() });
                // (the bell of a message)
                self.script.sounds.push(4);
            }
        }
    }

    pub(super) fn question_hit(&self, x: f32, y: f32) -> bool {
        self.script.asked.as_ref().is_some_and(|s| !s.done && inside(s.window, (x, y)))
    }

    pub(super) fn question_click(&mut self, x: f32, y: f32) -> Option<UiEvent> {
        if !self.question_hit(x, y) {
            return None;
        }
        let choice = self.script.asked.as_ref()?.answers.iter().position(|r| inside(*r, (x, y)));
        Some(choice.and_then(|choice| self.answer_asked(choice)).unwrap_or(UiEvent::Clicked))
    }

    /// This one of its answers. Nothing if nobody can have read it yet.
    pub(super) fn answer_asked(&mut self, choice: usize) -> Option<UiEvent> {
        let s = self.script.asked.as_mut().filter(|s| !s.done && s.since.elapsed() >= TOO_SOON)?;
        s.done = true;
        Some(UiEvent::Answer { question: s.asked.id, choice: choice as u8 })
    }

    pub(super) fn draw_asked(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch, bottom: f32) {
        let Some(s) = self.script.asked.as_ref().filter(|s| !s.done) else { return };
        let a = s.asked.clone();
        // (the width of the tutorial's window)
        let [x, _, w, _] = self.tutorial_rect();
        let w = w.min(self.screen.0 as f32 - x);
        let gpu = (device, queue);
        let [side, above] = flat::PAD;
        let room = w - 2.0 * side;
        let mut lines: Vec<(String, flat::Letters)> = Vec::new();
        if !a.who.is_empty() || a.left.is_some() {
            // (the time stands at its end)
            lines.push((self.shortened(&a.who, 6, room - 60.0), TITLE));
        }
        lines.extend(flat::lines(&mut self.text, &a.text, room, TEXT).into_iter().map(|l| (l, TEXT)));
        // (as high as a finger needs it)
        let row = if self.touch { 38.0 } else { 30.0 };
        let h = 2.0 * above + LINE * lines.len() as f32 + 6.0 + (row + 4.0) * a.answers.len() as f32;
        let window = [x, (bottom - h).max(0.0).round(), w, h];
        self.draw_sign(gpu, cache, batch, window, ALL);
        let mut y = window[1] + above;
        for (line, letters) in &lines {
            self.say(gpu, cache, batch, line, *letters, if *letters == TITLE { coat().name } else { coat().ink }, [x + side, y, LINE]);
            y += LINE;
        }
        if let Some(left) = a.left {
            let time = format!("{}:{:02}", left / 60, left % 60);
            let from = x + w - side - self.text.wide(&time, TITLE.0, TITLE.1);
            self.say(gpu, cache, batch, &time, TITLE, if left <= 10 { coat().notice } else { coat().ink }, [from, window[1] + above, LINE]);
        }
        y += 6.0;
        let mut answers = Vec::new();
        for (n, answer) in (1..).zip(&a.answers) {
            let r = [x + side, y, room, row];
            self.draw_flat(gpu, cache, batch, r, false, !self.touch && inside(r, self.pointer));
            let line = self.shortened(&format!("{n}. {answer}"), 6, (room - 24.0) * 0.8);
            self.say(gpu, cache, batch, &line, TEXT, coat().ink, [x + side + 12.0, y, row]);
            answers.push(r);
            y += row + 4.0;
        }
        if let Some(s) = &mut self.script.asked {
            (s.window, s.answers) = (window, answers);
        }
    }
}
