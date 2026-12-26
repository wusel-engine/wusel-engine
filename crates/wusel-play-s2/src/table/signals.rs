// SPDX-License-Identifier: GPL-3.0-or-later

//! What allies show each other. The client draws it on the land; here is where that is, the
//! small maps and the lines of text.

use super::Table;
use crate::seat::Around;
use wusel_players::fingers::{Area, Button};
use wusel_players::marks::Mark;
use wusel_s2::State;
use wusel_ui_s2::{fingers, geom::rect};
use wusel_view_s2::scene::Edges;
use wusel_view_s2::view;

impl Table {
    /// On the small maps of a seat from the next picture on.
    pub fn mark(&mut self, seat: usize, marks: Vec<Mark>) {
        let viewer = self.places.get(seat).and_then(|p| self.shared.viewers.get_mut(p.viewer));
        if let Some(v) = viewer {
            v.minis.marks = marks;
        }
    }

    /// Somebody shows this seat a place: a line, and the key for the last message leads there.
    pub fn signal(&mut self, seat: usize, text: &str, at: (u16, u16)) {
        let clock = self.shared.clock;
        if let Some(p) = self.places.get_mut(seat) {
            p.say(clock, text);
            p.signal = Some(at);
        }
    }

    /// Where a node is for a seat, in pixels of the land: a map without edges shows it several
    /// times, and the nearest one counts.
    pub fn spot(&self, seat: usize, (x, y): (u16, u16)) -> Option<[f32; 2]> {
        let place = self.places.get(seat)?;
        let land = place.land(&self.shared);
        let (hx, hy) = land.home(x, y);
        let at = land.place(hx, hy);
        if land.edges == Edges::Leaning {
            return Some(at);
        }
        let ([w, h], shift) = (land.size(), (i32::from(land.shift) * land.grid.width) as f32);
        let all = (-1..=1).flat_map(|j| (-1..=1).map(move |i| (i as f32, j as f32)));
        let all = all.map(|(i, j)| [at[0] + i * w - j * shift, at[1] + j * h]);
        let far = |p: &[f32; 2]| (p[0] - place.eye.center[0]).hypot(p[1] - place.eye.center[1]);
        all.min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// The node at a point of a seat's view (pixels of the window); none under a window.
    pub fn node_at(&self, state: &State, seat: usize, x: f32, y: f32) -> Option<(u16, u16)> {
        let p = self.places.get(seat).filter(|p| p.area.contains(x, y))?;
        let camera = p.camera();
        let at = [x - p.area.x as f32, y - p.area.y as f32];
        if p.has_window_at(Around { shared: &self.shared, state, can_warp: false }, at) {
            return None;
        }
        Some(view::pick_node(p.land(&self.shared), &camera, p.area.size(), at))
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

    /// So many pixels of the window at the left and right, and at the top of a seat's view, are under
    /// its frame.
    pub fn margin(&self, seat: usize) -> [u32; 2] {
        self.places.get(seat).map_or([0; 2], |p| {
            let (side, top) = p.ui.margin();
            [side, top].map(|v| v as u32 * p.ui.scale())
        })
    }

    /// The button for fingers that writes to the others: it begins a line, and pressed again it puts
    /// it aside.
    pub fn write(&mut self, seat: usize) {
        let Some(p) = self.places.get_mut(seat).filter(|_| self.shared.mode.chat) else { return };
        if p.typing.is_some() { p.put_aside() } else { p.write(false) }
    }

    /// Somebody writes to the others there.
    pub fn writes(&self, seat: usize) -> bool {
        self.places.get(seat).is_some_and(|p| p.typing.is_some())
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
}
