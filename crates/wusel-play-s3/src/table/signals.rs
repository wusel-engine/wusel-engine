// SPDX-License-Identifier: GPL-3.0-or-later

//! What allies show each other. The client draws it on the land; here is where that is, the
//! small maps and the lines of text.

use super::Table;
use crate::seat::Around;
use wusel_players::fingers::{Area, Button};
use wusel_players::marks::Mark;
use wusel_s3::geo::Pos;
use wusel_s3::state::State;
use wusel_ui_s3::{fingers, geom::rect};
use wusel_ui_s3::game::Words;

impl Table {
    /// On the small maps of a seat from the next picture on.
    pub fn mark(&mut self, seat: usize, marks: Vec<Mark>) {
        let viewer = self.places.get(seat).and_then(|p| self.shared.viewers.get_mut(p.me.viewer));
        if let Some(v) = viewer {
            v.minis.marks = marks;
        }
    }

    /// Somebody shows this seat a place: a line, and the key for the last message leads there.
    pub fn signal(&mut self, seat: usize, text: &str, at: (u16, u16)) {
        let clock = self.shared.clock;
        if let Some(p) = self.places.get_mut(seat) {
            p.say(clock, None, Words::Plain(text.to_string()));
            p.signal = Some(at);
        }
    }

    /// Where a point is for a seat, in pixels of the land. In 3D it is where a flat picture has what is seen at the
    /// same place; what cannot be seen has none.
    pub fn spot(&self, seat: usize, (x, y): (u16, u16)) -> Option<[f32; 2]> {
        let place = self.places.get(seat)?;
        let (x, y) = Pos::new(x.into(), y.into()).xy();
        if self.shared.solid(place.me.viewer).is_some() {
            return Some(place.me.eye.to_land(place.seen(&self.shared).place(x, y)?));
        }
        Some(place.land(&self.shared).heights().place(x, y))
    }

    /// The point at one of a seat's view (pixels of the window); none under the interface.
    pub fn node_at(&self, state: &State, seat: usize, x: f32, y: f32) -> Option<(u16, u16)> {
        let p = self.places.get(seat).filter(|p| p.area.contains(x, y))?;
        let at = [x - p.area.x as f32, y - p.area.y as f32];
        if p.item_at(Around { shared: &self.shared, state, can_warp: false }, at).0 {
            return None;
        }
        p.node_below(&self.shared, at)
    }

    /// So many pixels of a seat's view are under the panel at the left.
    pub fn covered(&self, seat: usize) -> u32 {
        self.places.get(seat).map_or(0, |p| p.ui.panel_width())
    }

    /// Where somebody points, in pixels of the window.
    pub fn pointer(&self, seat: usize) -> Option<(f32, f32)> {
        self.places.get(seat).map(|p| p.pointer)
    }

    /// Somebody plays here with their fingers.
    pub fn touched(&self, seat: usize) -> bool {
        self.places.get(seat).is_some_and(|p| p.touch && !p.waiting)
    }

    /// So wide are the buttons for fingers at least that fit the interface of a seat, in pixels of
    /// the window.
    pub fn least_finger(&self, seat: usize) -> f32 {
        self.places.get(seat).map_or(0, |p| fingers::LEAST as u32 * p.ui.scale()) as f32
    }

    /// The buttons for the fingers of a seat, with their places in the window.
    pub fn set_fingers(&mut self, seat: usize, all: Vec<Button>) {
        let Some(place) = self.places.get_mut(seat) else { return };
        let (at, k) = ([place.area.x, place.area.y], place.ui.scale());
        place.ui.fingers = all.into_iter().map(|b| b.within(at, k)).collect();
    }

    /// The same for the "?", which is a button of the interface.
    pub fn set_question(&mut self, seat: usize, at: Option<Area>) {
        let Some(place) = self.places.get_mut(seat) else { return };
        let (left, top, k) = (place.area.x as i32, place.area.y as i32, place.ui.scale().max(1) as i32);
        place.ui.question = at.map(|[x, y, w, h]| rect((x - left) / k, (y - top) / k, w / k, h / k));
    }

    /// Something of the interface is at a point of a seat's view, in pixels of the window.
    pub fn is_covered(&self, state: &State, seat: usize, x: f32, y: f32) -> bool {
        let Some(p) = self.places.get(seat) else { return false };
        let at = [x - p.area.x as f32, y - p.area.y as f32];
        p.item_at(Around { shared: &self.shared, state, can_warp: false }, at).0
    }
}
