// SPDX-License-Identifier: GPL-3.0-or-later

//! What allies show each other. The client draws it on the land; here is where that is, the
//! small maps and the lines of text.

use super::Table;
use crate::seat::Place;
use crate::solid::Seen;
use wusel_gpu::WorldView;
use wusel_players::fingers::Button;
use wusel_players::marks::Mark;
use wusel_s2::geometry::Pt;

impl Table {
    /// On the small maps of a seat from the next picture on.
    pub fn mark(&mut self, seat: usize, marks: Vec<Mark>) {
        let viewer = self.places.get(seat).and_then(|p| self.viewers.get_mut(p.viewer));
        if let Some(v) = viewer {
            v.marks = marks;
        }
    }

    /// Somebody shows this seat a place: a line, and the key for the last message leads there.
    pub fn signal(&mut self, seat: usize, text: &str, (x, y): (u16, u16)) {
        let clock = self.clock;
        if let Some(p) = self.places.get_mut(seat) {
            p.say(clock, text);
            p.signal = Some(Pt::new(x, y));
        }
    }

    /// Where a node is for a seat, in pixels of the land: the map has no edges and shows it
    /// several times, and the nearest one counts. In 3D it is where a flat picture would have it that
    /// showed it at the same point of the view; nothing if it is behind the camera.
    pub fn spot(&self, seat: usize, (x, y): (u16, u16)) -> Option<[f32; 2]> {
        let place = self.places.get(seat)?;
        let land = &self.viewers.get(place.viewer)?.eyes.land;
        if let Some(solid) = self.shown(place.viewer) {
            let at = Seen::new(place, land, &solid.played).spot(Pt::new(x, y))?;
            let (camera, size) = (place.camera(), place.area.size());
            let half = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
            return Some([0, 1].map(|i| camera.center[i] + (at[i] - half[i]) / camera.zoom));
        }
        let (at, [w, h]) = (land.place(x.into(), y.into()), land.extent());
        let all = (-1..=1).flat_map(|j| (-1..=1).map(move |i| [at[0] + i as f32 * w, at[1] + j as f32 * h]));
        let far = |p: &[f32; 2]| (p[0] - place.eye.center[0]).hypot(p[1] - place.eye.center[1]);
        all.min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// The node at a point of a seat's view (pixels of the window); none under a window and in the sky.
    pub fn node_at(&self, seat: usize, x: f32, y: f32) -> Option<(u16, u16)> {
        let p = self.places.get(seat).filter(|p| p.area.contains(x, y))?;
        let land = &self.viewers.get(p.viewer)?.eyes.land;
        let at = [x - p.area.x as f32, y - p.area.y as f32];
        if p.covers(at) {
            return None;
        }
        let node = p.node_of(land, self.shown(p.viewer).map(|s| &s.played), at)?;
        Some((node.x, node.y))
    }

    /// What every seat sees of the land.
    pub fn views(&self) -> Vec<WorldView> {
        let one = |p: &Place| {
            let area = [p.area.x, p.area.y, p.area.w, p.area.h];
            WorldView { area, camera: p.camera(), player: p.seat.player }
        };
        self.places.iter().map(one).collect()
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
        let least = |p: &Place| if p.second.is_some() { wusel_ui_s2::fingers::LEAST as f32 } else { crate::node::BUTTON };
        self.places.get(seat).map_or(0.0, |p| least(p) * p.k)
    }

    /// The button for fingers that writes to the others: it begins a line, and pressed again it puts
    /// it aside.
    pub fn write(&mut self, seat: usize) {
        let Some(p) = self.places.get_mut(seat).filter(|_| self.mode.chat) else { return };
        if p.typing.as_ref().is_some_and(|t| t.name.is_none()) { p.put_aside() } else { p.write(false) }
    }

    /// Somebody writes to the others there.
    pub fn writes(&self, seat: usize) -> bool {
        self.places.get(seat).is_some_and(|p| p.typing.as_ref().is_some_and(|t| t.name.is_none()))
    }

    /// So wide is a button for the fingers of a seat, in pixels of the window; 0: none are used.
    pub fn set_finger(&mut self, seat: usize, side: f32) {
        if let Some(place) = self.places.get_mut(seat) {
            place.finger = side;
        }
    }

    /// The buttons for the fingers of a seat, with their places in the window.
    pub fn set_fingers(&mut self, seat: usize, all: Vec<Button>) {
        if let Some(place) = self.places.get_mut(seat) {
            place.fingers = all;
        }
    }
}
