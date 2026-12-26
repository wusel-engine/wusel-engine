//! The small second view of the map at the bottom of the side panel: it stays with a
//! settler, ship or vehicle, or with a place, whatever the main view shows. Only windows
//! that are high enough have it, or it lies over the land (`ui/in_land.rs`).

use wusel_game::entity::{Id, Kind};
use wusel_game::grid::Pos;

use super::{landscape, vehicle_at, Camera, Gpu, Scene};

/// Cells around the click that are searched for somebody to follow.
const REACH: usize = 2;
/// The middle of the picture, seen from the point it shows (as in the original).
const BESIDE: [f32; 2] = [-4.0, 4.0];

/// What the window shows. Its buttons are the interface's, the picture the scene's.
pub struct Window {
    /// The point it shows (world pixels).
    pub at: [f32; 2],
    pub zoom: f32,
    /// Who it stays with: id and unique number.
    pub follows: Option<(Id, u32)>,
    /// The next click on the map chooses what it shows.
    pub choosing: bool,
    /// The interface wants it to show this place, or the main view to go where it looks.
    pub wish: Option<Pos>,
    pub jump: bool,
}

impl Default for Window {
    fn default() -> Self {
        Self { at: [0.0; 2], zoom: 1.0, follows: None, choosing: false, wish: None, jump: false }
    }
}

impl Window {
    fn camera(&self) -> Camera {
        Camera { center: [self.at[0] + BESIDE[0], self.at[1] + BESIDE[1]], zoom: self.zoom }
    }
}

impl Scene {
    fn ground(&self, p: Pos) -> [f32; 2] {
        let w = &self.session.game().world;
        landscape::point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)])
    }

    /// Show this cell in the window.
    pub(super) fn window_at(&mut self, p: Pos) {
        if self.session.game().world.inside(p) {
            self.ui.window.at = self.ground(p);
            self.ui.window.follows = None;
        }
    }

    /// The click after the crosshair's: one of the player's own who stands there, or
    /// else the place itself.
    pub fn choose_for_window(&mut self, p: Pos) {
        self.ui.window.choosing = false;
        let player = self.player;
        let who = self.entity_near(p, REACH, |e| {
            e.owner == player
                && match &e.kind {
                    Kind::Settler(s) => s.visible,
                    Kind::Vehicle(_) => true,
                    _ => false,
                }
        });
        let who = who.and_then(|id| Some((id, self.session.game().entities.get(id)?.uid)));
        self.window_at(p);
        self.ui.window.follows = who;
        self.keep_up();
    }

    /// What was clicked in the interface.
    pub(super) fn turn_window(&mut self) {
        if let Some(at) = self.ui.window.wish.take() {
            self.window_at(at);
        }
        if std::mem::take(&mut self.ui.window.jump) {
            self.go_to_window();
        }
    }

    /// The main view goes where the window looks.
    pub fn go_to_window(&mut self) {
        self.camera.center = self.ui.window.at;
    }

    /// The window goes along with the one it follows: not into houses, and it stays
    /// where they have died or gone aboard.
    fn keep_up(&mut self) {
        let Some((id, uid)) = self.ui.window.follows else { return };
        let g = self.session.game();
        let Some(e) = g.entities.get(id).filter(|e| e.alive && e.uid == uid && e.owner == self.player) else {
            self.ui.window.follows = None;
            return;
        };
        let tick_f = self.tick_f();
        let at = match &e.kind {
            Kind::Vehicle(v) => vehicle_at(g, e.pos, v, tick_f).0,
            Kind::Settler(s) if s.visible => super::work::place(g, e, s, tick_f),
            _ => return,
        };
        self.ui.window.at = at;
    }

    /// The land that the window shows, to be kept up to date.
    pub(super) fn window_land(&mut self) -> Option<[f32; 4]> {
        let [_, _, w, h] = self.ui.window_rect()?;
        self.keep_up();
        let main = std::mem::replace(&mut self.camera, self.ui.window.camera());
        let rect = self.land_rect(w, h);
        self.camera = main;
        Some(rect)
    }

    /// Draw the window and what lies above it into the picture (`part` of the target)
    /// that has the main view already.
    pub(super) fn paint_window(&mut self, gpu: &Gpu, target: &wgpu::TextureView, part: [u32; 4]) {
        let Some([x, y, w, h]) = self.ui.window_rect() else { return };
        let main = (std::mem::replace(&mut self.camera, self.ui.window.camera()), std::mem::replace(&mut self.view, (w, h)));
        let (gw, gh) = main.1;
        // (the target may have other pixels than the game)
        let scaled = |v: u32, to: u32, of: u32| (u64::from(v) * u64::from(to) / u64::from(of.max(1))) as u32;
        let (x0, y0) = (scaled(x, part[2], gw), scaled(y, part[3], gh));
        let (x1, y1) = (scaled(x + w, part[2], gw).min(part[2]), scaled(y + h, part[3], gh).min(part[3]));
        let screen = self.screen;
        let seen = |v: u32, of: u32, to: u32| scaled(v, of, to).max(1);
        self.screen = (seen(x1.saturating_sub(x0), screen.0, part[2]), seen(y1.saturating_sub(y0), screen.1, part[3]));
        self.prepare_world(gpu, w, h);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = super::pass(&mut enc, target, wgpu::LoadOp::Load);
            if x1 > x0 && y1 > y0 {
                let (l, t) = (part[0] + x0, part[1] + y0);
                pass.set_viewport(l as f32, t as f32, (x1 - x0) as f32, (y1 - y0) as f32, 0.0, 1.0);
                pass.set_scissor_rect(l, t, x1 - x0, y1 - y0);
                self.paint_world(gpu, &mut pass);
            }
            pass.set_viewport(part[0] as f32, part[1] as f32, part[2] as f32, part[3] as f32, 0.0, 1.0);
            pass.set_scissor_rect(part[0], part[1], part[2], part[3]);
            let above = self.ui.above_window.min(self.ui_batch.len())..self.ui_batch.len();
            self.ui_pipe.draw_some(&mut pass, &self.sprites.atlas, &self.ui_batch, above);
        }
        gpu.queue.submit([enc.finish()]);
        (self.camera, self.view) = main;
        self.screen = screen;
    }
}
