// SPDX-License-Identifier: GPL-3.0-or-later

//! A question with a few answers, as whether the games shall be copied into one folder: the answers
//! on plates with a head each, switches below them, what the chosen one means beside them.

use super::{usual::*, *};

/// Who stands for the answers: somebody of the old games, somebody who builds, and one more.
const HEADS: [&str; 3] = ["legion", "smith", "roman"];

impl Build<'_> {
    pub(super) fn welcome(&self) -> Option<Node> {
        let mut rest = Rest::of(self.page);
        // (without the question: a page like others)
        let Some(Part { body: Body::Items(l), .. }) = rest.slot("main") else { return None };
        let Some(Part { body: Body::Story { title, text, .. }, .. }) = rest.slot("story") else { return None };
        let Some(Part { body: Body::Items(act), .. }) = rest.slot("act") else { return None };
        let rules = rest.slot("rules").and_then(|p| if let Body::Options(o) = &p.body { Some((p.slot, o)) } else { None });
        if !rest.0.is_empty() || l.items.is_empty() {
            return None;
        }
        // the question stands above its answers; beside them the chosen one with what it means
        let chosen = l.chosen.and_then(|c| l.items.get(c)).map(|i| &*i.name);
        let (chosen, told) = match chosen.and_then(|c| Some((c, text.strip_prefix(c)?.strip_prefix(':')?))) {
            Some((c, t)) => (Some(c), t.trim_start()),
            None => (None, &**text),
        };
        let (inner, body_h, n) = (self.inner(), self.body_h(0.0), l.items.len());
        let side_w = (inner * 0.34).clamp(280.0, 570.0);
        let w = inner - side_w - 20.0;
        let asked = self.lines_of(title, 41.0, w - 60.0);
        let asked_h = 48.0 * asked as f32 + 6.0;
        let rules_h = rules.map_or(0.0, |(_, o)| o.len() as f32 * (self.finger.max(60.0) + 14.0) + 46.0);
        // plates beside each other, as high as the rest leaves
        let one = (w - 44.0) / n as f32 - 8.0;
        let lines = l.items.iter().map(|i| self.lines_of(&i.name, 30.5, one - 30.0)).max().unwrap_or(1);
        let word = l.items.iter().flat_map(|i| i.name.split([' ', '\u{ad}'])).map(|t| self.skin.wide(t)).fold(0.0, f32::max) * 30.5;
        let names_h = lines as f32 * LINE_H + 30.0;
        let high = (body_h - rules_h - asked_h - 60.0).min(names_h + 340.0);
        let d = (high - names_h - 24.0).min(one - 50.0);
        let (mut gap, mut reads) = (6.0, Vec::new());
        let mut answers = vec![head(title).lines(3)];
        if word < one - 30.0 && lines <= 3 && d >= 70.0 {
            reads = HEADS.iter().take(n).flat_map(|h| self.reads(&[&format!("face.{h}")])).collect();
            let plates = l.items.iter().enumerate().map(|(k, i)| {
                let face = sized(&format!("face.{}", HEADS[k % HEADS.len()]), d, d).anchor(0.5, 0.5);
                let mut over = vec![face];
                over.extend((l.chosen == Some(k)).then(|| at_corner(seal(Sign::Check, [0x3a, 0x7a, 0x28, 255]), 1.0)));
                let name = label(&i.name).lines(lines as u16).centered().height(Len::Units(lines as f32 * LINE_H));
                let mut n = press(i.id, column(vec![stack(over).fill(), name]).gap(6.0)).plate(Plate::Card).chosen(l.chosen == Some(k)).height(Len::Units(high));
                (n.first, n.off) = (i.first, i.locked);
                n.pad = Sides { left: -2.0, right: -2.0, top: -2.0, bottom: -6.0 };
                n.help(&i.help)
            });
            answers.push(grid(100.0, n, plates.collect()).id(l.id).gap(8.0));
        } else {
            // little room: one line each, close together
            answers.extend(l.items.iter().enumerate().map(|(k, i)| line(i, l.chosen == Some(k), true, false, false).wide().height(Len::Units(54.0f32.max(self.finger)))));
            if asked > 1 {
                answers[0] = label(title).lines(3).tone(Tone::Note);
            }
            gap = 0.0;
        }
        let mut left = vec![tray(vec![column(answers).gap(gap).align(Align::Stretch, Align::Start)])];
        left.extend(rules.map(|(slot, o)| {
            let mut n = self.whole_entries(slot, o);
            n.kids.iter_mut().for_each(|k| k.h = Len::Fit);
            n
        }));
        let left = scroll("answers", column(left).gap(10.0)).width(Len::Fill(1.0)).tall();
        let mut words: Vec<Node> = chosen.map(|c| head(c).lines(2)).into_iter().collect();
        words.push(scroll("story", column(vec![rich(told)])));
        let words = column(words).gap(8.0).pad(8.0, 2.0).fill();
        let right = column(vec![tray(vec![words]).wide().tall(), self.buttons(act, 200.0)]).gap(8.0).width(Len::Units(side_w)).tall();
        let body = row(vec![left, right]).align(Align::Stretch, Align::Start).gap(20.0).fill();
        let mut all = self.whole(Vec::new(), vec![body], Vec::new(), 0.0);
        all.kids.splice(0..0, reads);
        Some(all)
    }
}
