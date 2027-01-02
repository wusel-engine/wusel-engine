// SPDX-License-Identifier: GPL-3.0-or-later

//! The games and where their files are: a medal for each of them, below them
//! what is to be said about one and what can be done. For whoever starts the
//! program for the first time this is the first page of all.

use super::{usual::*, *};

impl Build<'_> {
    pub(super) fn files(&self) -> Option<Node> {
        // (with very large letters: the toolkit's own, without medals)
        if self.w < 1000.0 || self.h < 560.0 {
            return None;
        }
        let Some(Body::Items(l)) = self.page.part("main") else { return None };
        let mut rest = Rest::of(self.page);
        rest.slot("main");
        // on the lintel what there is room for, the others with what can be done
        let mut top = Vec::new();
        let mut late: Vec<&Item> = Vec::new();
        let mut free = self.inner() - self.head_w() - 24.0;
        if let Some(Part { body: Body::Items(m), .. }) = rest.slot("more") {
            let whole = m.items.iter().map(|i| self.line_w(i) + 12.0).sum::<f32>() < free;
            for i in m.items.iter() {
                let w = if whole { self.line_w(i) } else { self.stands_w(i) };
                if w + 12.0 < free {
                    free -= w + 12.0;
                    top.push(button(i).width(Len::Units(w)));
                } else {
                    late.push(i);
                }
            }
        }
        let body_h = self.body_h(0.0);
        let n = l.items.len().max(1);
        let size = (self.inner() / n as f32 - 8.0, if self.low() { 146.0 } else { (body_h * 0.44).clamp(240.0, 350.0) });
        let games = l.items.iter().enumerate().map(|(n, i)| self.game(i, l.chosen == Some(n), size)).collect();
        let mut kids = vec![grid(100.0, n, games).id(l.id).gap(8.0)];
        let mut below = Vec::new();
        if let Some(Part { body: Body::Story { title, text, .. }, .. }) = rest.slot("story") {
            let words = column(vec![head(title).lines(2), scroll("story", column(vec![rich(text)]))]).gap(8.0).pad(8.0, 2.0).fill();
            below.push(tray(vec![words]).width(Len::Fill(1.25)).tall());
        }
        let mut acts: Vec<Node> = Vec::new();
        if let Some(Part { body: Body::Items(a), .. }) = rest.slot("act") {
            acts.push(self.buttons(a, 200.0));
        }
        acts.extend(late.into_iter().map(|i| button(i).wide()));
        acts.extend(rest.0.into_iter().map(opens));
        let mut acts = column(acts).gap(6.0);
        acts.pad = Sides { right: 10.0, bottom: 10.0, ..Sides::default() };
        below.push(scroll("act", acts).width(Len::Fill(1.0)).tall());
        kids.push(row(below).align(Align::Stretch, Align::Start).gap(14.0).fill());
        let mut all = self.whole(top, vec![column(kids).gap(14.0).fill()], Vec::new(), 0.0);
        all.kids.splice(0..0, self.reads(&["medals"]));
        Some(all)
    }

    /// One of them, with colours if it is there.
    fn game(&self, i: &Item, chosen: bool, (w, high): (f32, f32)) -> Node {
        let low = self.low();
        let there = !matches!(i.sign, Some(Sign::Lock | Sign::Cross));
        let tone = match i.sign {
            _ if chosen => Tone::Ink,
            Some(Sign::Check) => Tone::Good,
            Some(Sign::Cross) => Tone::Warn,
            _ => Tone::Ink,
        };
        // beside its name, or above it
        let d = if low { (w - 206.0).min(high - 30.0) } else { (w - 60.0).min(high - 128.0) };
        let mut medal = Vec::new();
        if d >= 60.0 {
            let head = self.skin.looks.known(i.id).unwrap_or("smith");
            let face = sized(&format!("medal.{head}{}", if there { ".lit" } else { "" }), d, d).anchor(0.5, 0.5);
            let mark = row(coins(&i.badge, if low { 38.0 } else { 52.0 })).gap(2.0);
            medal.push(stack(vec![face, at_corner(mark, 0.0)]).width(if low { Len::Units(d + 8.0) } else { Len::Fill(1.0) }).height(if low { Len::Fill(1.0) } else { Len::Units(d) }));
        }
        let set = |n: Node| if low && d >= 60.0 { n } else { n.centered() };
        let mut words = vec![set(label(&i.name).lines(2))];
        words.push(match i.progress {
            Some(p) => progress(p).wide(),
            // (what somebody needs for it would make it so wide that the last one has a row of its own)
            None => set(note(&i.note).lines(if i.note.chars().count() > 16 { 2 } else { 1 }).tone(tone)),
        });
        let words = column(words).gap(2.0).align(Align::Stretch, Align::Center).fill();
        let inside = if low { row(medal.into_iter().chain([words]).collect()).align(Align::Stretch, Align::Start).gap(8.0) } else { column(medal.into_iter().chain([words]).collect()).gap(4.0) };
        let mut n = press(i.id, inside.fill()).plate(Plate::Card).chosen(chosen).height(Len::Units(high));
        (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
        n.pad = Sides::of(-4.0, -4.0);
        n.help(&i.note)
    }
}
