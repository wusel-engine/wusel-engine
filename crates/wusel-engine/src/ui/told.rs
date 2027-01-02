// SPDX-License-Identifier: GPL-3.0-or-later

//! What the interface of The Settlers IV says of itself, for the page with all help: the buttons
//! that can be seen and what the game's own texts say about them, the goal and the messages.

use super::fingers::GOLD;
use super::{Context, Extra, Local, Ui, tables};
use crate::objects::SpriteCache;
use crate::sprite::Batch;
use wusel_game::game::Game;
use wusel_formats::guidat::Control;
use wusel_game::ids::building;
use wusel_input::lookup::Asked;

/// Where the "?" for all help stands: at the panel, beside the upper one of the two buttons left of the small
/// map, in the middle between that and the map's slanting frame, and as high as the button.
pub(super) const PLACE: [f32; 4] = [47.0, 9.0, 30.0, 30.0];

/// A "?" of gold with a dark line around it, for the button as large as a finger. `on`: the pointer
/// or a finger is on it.
pub(super) fn mark(side: u32, on: bool) -> Vec<u8> {
    let [light, middle, dark, edge] = [GOLD.light, GOLD.middle, GOLD.dark, GOLD.edge].map(|c| c.map(f32::from));
    let pixel = 2.0 / side as f32;
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for n in 0..side * side {
        let (x, y) = (((n % side) as f32 + 0.5) * pixel - 1.0, ((n / side) as f32 + 0.5) * pixel - 1.0);
        let d = question(x, y);
        // the light comes from above on the left, and the edges are round
        let slope = [question(x + pixel, y) - question(x - pixel, y), question(x, y + pixel) - question(x, y - pixel)];
        let long = slope[0].hypot(slope[1]).max(1e-6);
        let lit = -(0.6 * slope[0] + 0.8 * slope[1]) / long * (1.0 + d / 0.11).clamp(0.0, 1.0) - 0.25 * y;
        let (to, part) = if lit > 0.0 { (light, lit.min(1.0)) } else { (dark, (-lit).min(1.0)) };
        let within = (0.5 - d / pixel).clamp(0.0, 1.0);
        let more = if on { 1.15 } else { 1.0 };
        let c: [f32; 3] = std::array::from_fn(|i| edge[i] * (1.0 - within) + (middle[i] * (1.0 - part) + to[i] * part) * more * within);
        let seen = (0.5 - (d - 0.05) / pixel).clamp(0.0, 1.0);
        out.extend([c[0], c[1], c[2], seen * 255.0].map(|v| v.clamp(0.0, 255.0) as u8));
    }
    out
}

/// A "?" with the metal of the signs of the message window ([`super::signs`]): lit from above on the left,
/// and with a hard shadow like the buttons beside it. `on`: the pointer is on it.
fn relief(side: u32, on: bool) -> Vec<u8> {
    const LIGHT: [f32; 3] = [242.0, 217.0, 164.0];
    const MIDDLE: [f32; 3] = [226.0, 170.0, 52.0];
    const DARK: [f32; 3] = [102.0, 76.0, 24.0];
    const EDGE: [f32; 3] = [24.0, 16.0, 8.0];
    // (so much of the square, and the rest is for the shadow)
    const SIZE: f32 = 0.84;
    let bold = |x: f32, y: f32| question(x, y) - 0.06;
    let pixel = 2.0 / side as f32 / SIZE;
    let inside = |d: f32| (0.5 - d / pixel).clamp(0.0, 1.0);
    let more = if on { 1.12 } else { 1.0 };
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for n in 0..side * side {
        let [x, y] = [n % side, n / side].map(|v| ((v as f32 + 0.5) * 2.0 / side as f32 - 1.0 + (1.0 - SIZE) * 0.75) / SIZE);
        let d = bold(x, y);
        let slope = [bold(x + pixel, y) - bold(x - pixel, y), bold(x, y + pixel) - bold(x, y - pixel)];
        let long = slope[0].hypot(slope[1]).max(1e-6);
        let lit = -(0.6 * slope[0] + 0.8 * slope[1]) / long * (1.15 + d / 0.12).clamp(0.0, 1.0) * 1.25 - 0.3 * y;
        let (to, part) = if lit > 0.0 { (LIGHT, lit.min(1.0)) } else { (DARK, (-lit).min(1.0)) };
        let within = inside(d);
        let body = inside(d - 0.05);
        // (as if it stood out of the stone)
        let shadow = [0.35, 0.7, 1.0].map(|far| inside(bold(x - 0.32 * far, y - 0.26 * far) - 0.05)).into_iter().fold(0.0, f32::max);
        let seen = body + shadow * (1.0 - body);
        let c: [f32; 3] = std::array::from_fn(|i| {
            let v = EDGE[i] * (1.0 - within) + (MIDDLE[i] * (1.0 - part) + to[i] * part) * more * within;
            if seen > 0.0 { v * body / seen } else { 0.0 }
        });
        out.extend([c[0], c[1], c[2], seen * 255.0].map(|v| v.clamp(0.0, 255.0) as u8));
    }
    out
}

/// Line by line: what begins above the middle of the first in a line belongs to it.
fn in_reading_order(all: &[Control]) -> Vec<&Control> {
    let mut left: Vec<&Control> = all.iter().collect();
    left.sort_by_key(|k| (k.y, k.x));
    let mut out = Vec::with_capacity(left.len());
    while let Some(first) = left.first() {
        let middle = first.y.saturating_add(first.height / 2);
        let end = left.iter().position(|k| k.y > middle).unwrap_or(left.len());
        let mut line: Vec<&Control> = left.drain(..end).collect();
        line.sort_by_key(|k| k.x);
        out.extend(line);
    }
    out
}

/// Distance to the edge of a "?", negative within. It goes from -1 to 1 both ways.
fn question(x: f32, y: f32) -> f32 {
    let from = y + 0.38;
    // three quarters of a ring with round ends
    let ring = (x.hypot(from) - 0.38).abs();
    let bow = if x < 0.0 && from > 0.0 { (x + 0.38).hypot(from).min(x.hypot(from - 0.38)) } else { ring };
    let stem = x.hypot(y - y.clamp(0.0, 0.26));
    (bow.min(stem) - 0.15).min(x.hypot(y - 0.74) - 0.17)
}

impl Ui {
    /// The button, if the options have one.
    pub(super) fn help_button(&mut self) {
        if crate::options::may_ask_for_help() {
            // (for fingers it lies over the land, and is a picture: no letter is that large)
            let large = self.help_at.map(|at| Extra::local(at.map(|v| v as f32), "", Local::Help));
            let times = self.map_times();
            let button = large.unwrap_or_else(|| Extra::local(PLACE.map(|v| (v * times).round()), "?", Local::Help));
            self.extras.push(Extra { tip: self.name_of_button(Local::Help), ..button });
        }
    }

    /// The "?" for all help.
    pub(super) fn draw_question(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch, e: &Extra) {
        // (drawn in twice the size: the interface may be shown larger)
        const LARGE: u32 = 2 * PLACE[2] as u32;
        let (px, py) = self.pointer;
        let on = usize::from(e.contains(px, py));
        let [x, y, w, h] = e.rect;
        if e.text.is_empty() {
            // (on the stone that fingers get: [`super::fingers`])
            let side = (w.min(h) * 0.62).round().clamp(8.0, 256.0);
            if self.mark[on].is_none_or(|m| m.0 != side as u32) {
                let n = side as u32;
                self.mark[on] = Some((n, cache.atlas.add(device, queue, n, n, &mark(n, on == 1), [0.0; 2])));
            }
            if let Some((_, s)) = &self.mark[on] {
                batch.push_rect(s, [x + ((w - side) / 2.0).round(), y + ((h - side) / 2.0).round(), side, side], [255; 4]);
            }
            return;
        }
        let sign = *self.relief[on].get_or_insert_with(|| cache.atlas.add(device, queue, LARGE, LARGE, &relief(LARGE, on == 1), [0.0; 2]));
        batch.push_rect(&sign, [x, y, w, h], [255; 4]);
    }

    /// The kind of the chosen building, and where its panel is. Nothing: that is not open.
    pub fn house(&self) -> Option<(u16, [f32; 4])> {
        let ctx = &self.snap.ctx;
        let here = self.building_shown() == Some(ctx.id) && ctx.container != super::crush::PAGE && self.is_open(ctx.container);
        let page = self.container(ctx.container).filter(|_| here && crate::options::may_open_chains())?;
        Some((building::canonical(ctx.btype), [page.x, page.y, page.width, page.height].map(f32::from)))
    }

    /// What our own buttons are called that are no more than a sign.
    pub(super) fn name_of_button(&self, local: Local) -> Option<String> {
        match local {
            Local::Help => Some(tr!("ui-help")),
            _ => None,
        }
    }

    /// `area`: the part of the window that this is drawn in, `scale` times as large as it counts.
    pub fn asked(&self, g: &Game, area: [u32; 4], scale: f32) -> Asked {
        let mut out = Asked { player: (self.player > 0).then_some(self.player), area, ..Asked::default() };
        if let Context::Building { id } = self.context
            && let Some(b) = g.entities.building(id)
        {
            out.open = self.building_name(b.btype);
            out.house = super::rule_name(building::plain(b.btype));
        }
        // the page that is open comes first, and then what leads to others or is always there
        let stays = |c: usize| c == 0 || [tables::OVERVIEW, tables::WINDOW].contains(&c) || tables::MAIN_TABS.iter().any(|t| t.1 == c);
        let mut open: Vec<_> = self.open.iter().rev().filter_map(|d| Some((d, self.page(d.container)?))).collect();
        open.sort_by_key(|(d, _)| stays(d.container));
        for (d, c) in open {
            for k in in_reading_order(&c.controls) {
                let own = d.ctl.get(&k.id);
                if own.is_some_and(|s| s.hidden) || k.state & 0x08 != 0 || !super::can_be_pointed_at(k.kind) {
                    continue;
                }
                let custom = own.and_then(|s| s.tip.clone()).or_else(|| self.own_tip(d.container, k));
                let about = self.facts(g, d.container, k).or_else(|| own.and_then(|s| s.about.clone()));
                let name = custom.clone().unwrap_or_else(|| self.text_id(k.tooltip));
                let note = about.unwrap_or_else(|| if custom.is_some() { String::new() } else { self.text_id(k.tooltip_extra) });
                let at = [f32::from(c.x) + f32::from(k.x), f32::from(c.y) + f32::from(k.y), f32::from(k.width), f32::from(k.height)];
                out.see(at, scale, &name, &note);
            }
        }
        // (whoever reads this has found the "?")
        for e in self.extras.iter().filter(|e| (e.clickable() || e.about.is_some()) && !matches!(e.local, Some(Local::Help))) {
            if let (Some(Local::TryThings), Some(tip)) = (e.local, &e.tip) {
                out.see(e.rect, scale, &e.text, tip);
                continue;
            }
            let name = e.tip.clone().or_else(|| e.local.and_then(|l| self.name_of_button(l))).unwrap_or_else(|| e.text.clone());
            out.see(e.rect, scale, &name, e.about.as_deref().unwrap_or(""));
        }
        out.goal.extend(self.script.briefing.clone());
        if !self.script.goal.is_empty() {
            out.goal.push((String::new(), self.script.goal.join("\n")));
        }
        out.own_goal = self.script.tutorial_game || !self.script.goal.is_empty();
        out.point((area[0] as f32 + self.pointer.0 * scale, area[1] as f32 + self.pointer.1 * scale));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sign beside the small map is whole with its shadow, and it is seen when the pointer is on it.
    #[test]
    fn the_sign_for_help_fits_its_place() {
        const SIDE: u32 = 2 * PLACE[2] as u32;
        let (plain, lit) = (relief(SIDE, false), relief(SIDE, true));
        let edge = |n: u32| n % SIDE == 0 || n / SIDE == 0 || n % SIDE == SIDE - 1 || n / SIDE == SIDE - 1;
        assert!((0..SIDE * SIDE).filter(|n| edge(*n)).all(|n| plain[(n * 4 + 3) as usize] < 128));
        let bright = |p: &[u8]| p.iter().map(|v| u32::from(*v)).sum::<u32>();
        assert!(bright(&lit) > bright(&plain));
        // gold, not grey
        let of = |i: usize| plain.chunks(4).map(|p| u32::from(p[i])).sum::<u32>();
        assert!(of(0) * 10 > of(2) * 13);
    }
}
