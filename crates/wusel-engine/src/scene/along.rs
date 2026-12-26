// SPDX-License-Identifier: GPL-3.0-or-later

//! The view of somebody who watches a replay ([`crate::along`]): whose land they see, and where
//! they and the others look.

use super::{Scene, landscape};
use crate::session::Session;

impl Scene {
    /// The view that the replay asks for, if it has changed.
    pub(crate) fn follow_view(&mut self) {
        let Session::Replay(v) = &self.session else { return };
        let (view, open) = (v.views.get(self.place).copied().unwrap_or(0), v.open && self.place == 0);
        if (view, open) == (self.shown_view, self.shown_open) {
            return;
        }
        let camera = v.with(self.place).map(|_| self.camera);
        self.shown_open = open;
        self.set_view(view);
        // (whoever looks along with somebody is on the way there)
        self.camera = camera.unwrap_or(self.camera);
        if let Session::Replay(v) = &mut self.session {
            v.forget(self.place);
        }
    }

    /// The replay is here again after it was at the screen of another game: the view is set up as if
    /// somebody chose it just now.
    pub(crate) fn look_anew(&mut self) {
        self.shown_view = u8::MAX;
    }

    /// There is no replay, and nobody can go back in the match: nothing reaches into the view.
    pub fn without_bar(&mut self) {
        self.reach = [0.0; 2];
    }

    /// Before a picture. `place`: which of the people at this screen has the view; `reach`: so far
    /// to the right and down the bar of the replay reaches into it, in its pixels; `dt`: seconds since the last one.
    pub fn look_along(&mut self, place: usize, reach: [f32; 2], dt: f32) {
        (self.place, self.reach) = (place, reach.map(|v| v / self.enlarged));
        let Session::Replay(v) = &mut self.session else { return };
        let goal = v.goal(place);
        self.follow_view();
        let screen = self.ui.screen;
        let left = self.open_land(screen)[0];
        let (w, h) = (screen.0 as f32, screen.1 as f32);
        let area = [0, 0, screen.0, screen.1];
        // (in the middle of what the panel does not cover)
        let at = self.pick(left + (w - left) / 2.0, h / 2.0, screen.0, screen.1);
        let at = at.and_then(|p| Some([u16::try_from(p.x).ok()?, u16::try_from(p.y).ok()?]));
        let zoom = self.camera.zoom;
        let Session::Replay(v) = &mut self.session else { return };
        if !v.is_shared() {
            return;
        }
        let Some(eye) = goal else { return v.show_eye(place, at, area, zoom) };
        let Some(world) = v.game().s4().map(|g| &g.world) else { return };
        let to = wusel_game::grid::Pos::new(eye.at[0].into(), eye.at[1].into());
        let Some(height) = world.height.get(world.idx(to)).copied() else { return };
        let [x, y] = landscape::point_pos(to.x as u32, to.y as u32, height);
        let to = [x - left / 2.0 / self.camera.zoom, y];
        if let Some(camera) = v.glide(place, self.camera, to, eye, area, dt) {
            self.camera = camera;
            v.put(place, camera);
        }
        v.show_eye(place, at, area, self.camera.zoom);
    }
}
