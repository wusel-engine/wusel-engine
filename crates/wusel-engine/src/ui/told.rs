// SPDX-License-Identifier: GPL-3.0-or-later

//! What the interface of The Settlers IV says of itself, for the page with all help: the buttons
//! that can be seen and what the game's own texts say about them, the goal and the messages.

use super::fingers::GOLD;
use super::{Context, Extra, Local, Ui};
use crate::objects::SpriteCache;
use crate::sprite::Batch;
use wusel_game::game::Game;
use wusel_game::ids::building;
use wusel_input::lookup::Asked;

/// Where the "?" stands: at the panel, between the lower one of the two buttons left of the small map
/// and the map. (Below them are the numbers: [`super::pulse`].)
pub(super) const PLACE: [f32; 4] = [43.0, 40.0, 23.0, 23.0];

/// The round piece of metal behind a "?", like those the panels of the game have, with its shadow.
/// `on`: the pointer is on it.
pub(super) fn round(side: u32, on: bool) -> Vec<u8> {
    let half = side as f32 / 2.0;
    let r = half - 1.5;
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for n in 0..side * side {
        let (x, y) = ((n % side) as f32 + 0.5 - half, (n / side) as f32 + 0.5 - half);
        let far = |x: f32, y: f32| (x * x + y * y).sqrt();
        // a pixel at an edge belongs to both sides
        let inside = |r: f32, d: f32| (r - d + 0.5).clamp(0.0, 1.0);
        let d = far(x + 0.75, y + 0.75);
        // the light comes from above on the left; the rim is round, what it holds is hollow
        let light = -(x + y) / (r * 1.42);
        let rim = 150.0 + 85.0 * light;
        let hollow = 62.0 - 24.0 * light + if on { 34.0 } else { 0.0 };
        let within = inside(r - 3.0, d);
        let grey = hollow * within + rim * (1.0 - within);
        let [red, green, blue] = [grey, grey * 0.99, grey * 1.03].map(|v| v.clamp(0.0, 255.0));
        let (body, shadow) = (inside(r, d), inside(r, far(x - 0.75, y - 0.75)) * 0.75);
        let seen = body + shadow * (1.0 - body);
        let over = |v: f32| if seen > 0.0 { (v * body / seen) as u8 } else { 0 };
        out.extend([over(red), over(green), over(blue), (seen * 255.0) as u8]);
    }
    out
}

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

    /// What lies below the letter of a "?". True: there is no letter, the picture is all of it.
    pub(super) fn draw_question(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch, e: &Extra) -> bool {
        // (drawn in twice the size: the interface may be shown larger)
        const SIDE: u32 = 56;
        let (px, py) = self.pointer;
        let on = usize::from(e.contains(px, py));
        let help = matches!(e.local, Some(Local::Help));
        if help && e.text.is_empty() {
            // (on the stone that fingers get: [`super::fingers`])
            let [x, y, w, h] = e.rect;
            let side = (w.min(h) * 0.62).round().clamp(8.0, 256.0);
            if self.mark[on].is_none_or(|m| m.0 != side as u32) {
                let n = side as u32;
                self.mark[on] = Some((n, cache.atlas.add(device, queue, n, n, &mark(n, on == 1), [0.0; 2])));
            }
            if let Some((_, s)) = &self.mark[on] {
                batch.push_rect(s, [x + ((w - side) / 2.0).round(), y + ((h - side) / 2.0).round(), side, side], [255; 4]);
            }
            return true;
        }
        let round = *self.round[on].get_or_insert_with(|| cache.atlas.add(device, queue, SIDE, SIDE, &round(SIDE, on == 1), [0.0; 2]));
        // (what stands beside the small map is of brass)
        batch.push_rect(&round, e.rect, if help { [255, 212, 138, 255] } else { [255; 4] });
        false
    }

    /// Where a text of this size about something in the panel stands, at which the pointer is: beside it, below the label
    /// at the pointer, or in the corner of the original.
    pub(super) fn place_of_explanation(&self, (px, py): (f32, f32), w: f32, h: f32) -> (f32, f32) {
        // (above the messages, where they take the whole edge)
        let left = self.screen.0 as f32 - w;
        let corner = (left, self.messages_top_at(left + 1.0).unwrap_or(self.screen.1 as f32) - h);
        if !crate::options::on("explain_beside") {
            return corner;
        }
        let columns = self.open.iter().filter_map(|d| self.container(d.container)).filter(|c| px >= f32::from(c.x) && px < f32::from(c.x) + f32::from(c.width));
        let right = columns.map(|c| f32::from(c.x) + f32::from(c.width)).fold(0.0, f32::max);
        // (a label is about 20 high and hangs below the pointer)
        let at = (right + 6.0, (py + 48.0).min(corner.1).max(0.0));
        if at.0 + w <= self.screen.0 as f32 { at } else { corner }
    }

    /// Where the panel of the chosen building is; nothing there: it is not open.
    pub fn of_house(&self) -> [f32; 4] {
        let ours = |e: &&Extra| matches!(e.local, Some(Local::Chains(Some(_))));
        let Some([bx, by, ..]) = self.extras.iter().find(ours).map(|e| e.rect) else { return [0.0; 4] };
        let all = self.open.iter().filter_map(|d| self.container(d.container)).map(|c| [c.x, c.y, c.width, c.height].map(f32::from));
        all.filter(|[x, y, w, h]| bx >= *x && bx < x + w && by >= *y && by < y + h).last().unwrap_or_default()
    }

    /// What our own buttons are called that are no more than a sign.
    pub(super) fn name_of_button(&self, local: Local) -> Option<String> {
        match local {
            Local::Chains(Some(_)) => Some(tr!("ui-chains-house")),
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
        // what was opened last comes first: that is what somebody asks about
        for d in self.open.iter().rev() {
            let Some(c) = self.container(d.container) else { continue };
            for k in &c.controls {
                let own = d.ctl.get(&k.id);
                if own.is_some_and(|s| s.hidden) || k.state & 0x08 != 0 || !super::can_be_pointed_at(k.kind) {
                    continue;
                }
                let custom = own.and_then(|s| s.tip.clone()).or_else(|| self.own_tip(d.container, k));
                let about = own.and_then(|s| s.about.clone());
                let name = custom.clone().unwrap_or_else(|| self.text_id(k.tooltip));
                let note = about.unwrap_or_else(|| if custom.is_some() { String::new() } else { self.text_id(k.tooltip_extra) });
                let at = [f32::from(c.x) + f32::from(k.x), f32::from(c.y) + f32::from(k.y), f32::from(k.width), f32::from(k.height)];
                out.see(at, scale, &name, &note);
            }
        }
        for e in self.extras.iter().filter(|e| e.clickable()) {
            let name = e.tip.clone().or_else(|| e.local.and_then(|l| self.name_of_button(l))).unwrap_or_else(|| e.text.clone());
            out.see(e.rect, scale, &name, "");
        }
        out.goal.extend(self.script.briefing.clone());
        if !self.script.goal.is_empty() {
            out.goal.push((String::new(), self.script.goal.join("\n")));
        }
        out.log = self.script.messages.iter().map(|m| (None, m.text.clone())).collect();
        out
    }
}
