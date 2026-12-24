// SPDX-License-Identifier: GPL-3.0-or-later

//! A question of a script with its answers, in a window like the one of the tutorial: at the
//! bottom, right of the panel. The answers are pressed like the lines of that one.

use super::{Ui, UiEvent};
use crate::objects::SpriteCache;
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use crate::told::Asked;
use std::time::{Duration, Instant};

/// Nobody means what lies there since a moment ago.
const TOO_SOON: Duration = Duration::from_millis(500);

pub(super) struct Shown {
    asked: Asked,
    since: Instant,
    /// Answered: it is gone as soon as the match knows.
    done: bool,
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
        let s = self.script.asked.as_mut()?;
        let choice = s.answers.iter().position(|r| inside(*r, (x, y)));
        let Some(choice) = choice.filter(|_| s.since.elapsed() >= TOO_SOON) else { return Some(UiEvent::Clicked) };
        s.done = true;
        Some(UiEvent::Answer { question: s.asked.id, choice: choice as u8 })
    }

    pub(super) fn draw_question(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch, white: &SpriteRef, bottom: f32) {
        let Some(s) = self.script.asked.as_ref().filter(|s| !s.done) else { return };
        let a = s.asked.clone();
        // (the width of the tutorial's window)
        let [x, _, w, _] = self.tutorial_rect();
        let w = w.min(self.screen.0 as f32 - x);
        let room = w - 16.0;
        let mut lines: Vec<(String, u8)> = Vec::new();
        if !a.who.is_empty() || a.left.is_some() {
            // (the time stands at its end)
            lines.push((self.shortened(&a.who, 6, room - 60.0), 6));
        }
        lines.extend(self.wrap_lines(device, queue, cache, &a.text, 11, room).into_iter().map(|l| (l, 11)));
        // (as high as a finger needs it)
        let row = if self.touch { 34.0 } else { 24.0 };
        let text: f32 = lines.iter().map(|l| TextRenderer::line_height(l.1)).sum();
        let h = 6.0 + text + 6.0 + row * a.answers.len() as f32 + 4.0;
        let window = [x, (bottom - h).max(0.0).round(), w, h];
        batch.push_rect(white, window, [0, 0, 0, 160]);
        let mut y = window[1] + 6.0;
        for (line, font) in &lines {
            let high = TextRenderer::line_height(*font);
            self.text.draw(device, queue, &mut cache.atlas, batch, line, *font, [x + 8.0, y, room, high], Align::Left, false, false);
            y += high;
        }
        if let Some(left) = a.left {
            let time = format!("{}:{:02}", left / 60, left % 60);
            let font = if left <= 10 { 13 } else { 6 };
            self.text.draw(device, queue, &mut cache.atlas, batch, &time, font, [x + 8.0, window[1] + 6.0, room, TextRenderer::line_height(font)], Align::Right, false, false);
        }
        y += 6.0;
        let mut answers = Vec::new();
        for (n, answer) in (1..).zip(&a.answers) {
            let r = [x + 1.0, y, w - 2.0, row];
            let over = inside(r, self.pointer);
            if over {
                batch.push_rect(white, r, [255, 255, 255, 28]);
            }
            let font = if over { 13 } else { 14 };
            let line = self.shortened(&format!("{n}. {answer}"), font, room - 12.0);
            self.text.draw(device, queue, &mut cache.atlas, batch, &line, font, [x + 20.0, y, room - 12.0, row], Align::Left, true, false);
            answers.push(r);
            y += row;
        }
        if let Some(s) = &mut self.script.asked {
            (s.window, s.answers) = (window, answers);
        }
    }
}
