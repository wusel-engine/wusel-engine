//! Local split screen (couch mode): 2–4 players on one machine, each with
//! their own view, cursor and selection, either on their own tribes or on
//! one tribe together (archon). The first view is the window's scene
//! (`Running::scene`, which owns the session); the others are scenes of
//! their own that borrow the session while they are drawn or handle input
//! (`with_session`). Controllers go to the views in the order they are
//! first used; keyboard and mouse drive the view under the mouse.

use crate::scene::Scene;
use crate::session::Session;

/// Pointer state of a view (main.rs keeps the active view's in `Running`).
#[derive(Default)]
pub struct Input {
    pub drag: Option<(f64, f64)>,
    pub cursor: (f64, f64),
    pub press: Option<(f64, f64)>,
    pub right: Option<(f64, f64)>,
    pub building: Option<usize>,
}

/// A further player's view.
pub struct View {
    pub scene: Scene,
    pub input: Input,
    /// The scene of the game this view belongs to (`Scene::uid`).
    pub primary: u64,
}

/// The views' rectangles (x, y, w, h) in a `w`×`h` window: two side by
/// side, three or four in a 2×2 grid.
pub fn rects(n: usize, w: u32, h: u32) -> Vec<[u32; 4]> {
    let (hw, hh) = (w / 2, h / 2);
    match n {
        0 | 1 => vec![[0, 0, w, h]],
        2 => vec![[0, 0, hw, h], [hw, 0, w - hw, h]],
        _ => [[0, 0, hw, hh], [hw, 0, w - hw, hh], [0, hh, hw, h - hh], [hw, hh, w - hw, h - hh]]
            .into_iter()
            .take(n.min(4))
            .collect(),
    }
}

/// The view under a window point.
pub fn view_at(n: usize, w: u32, h: u32, x: f64, y: f64) -> usize {
    rects(n, w, h)
        .iter()
        .position(|r| {
            x >= r[0] as f64 && y >= r[1] as f64 && x < (r[0] + r[2]) as f64 && y < (r[1] + r[3]) as f64
        })
        .unwrap_or(0)
}

/// A stand-in session for a view that does not hold the game right now.
fn stand_in(game: &wusel_game::game::Game, me: u8) -> Session {
    Session::Local {
        game: Box::new(game.clone().into()),
        pending: Vec::new(),
        me,
    }
}

/// Views for the players `players` (the second view on) of the game in
/// `primary`.
pub fn make_views(
    gpu: &crate::gpu::Gpu,
    format: wgpu::TextureFormat,
    primary: &Scene,
    players: &[u8],
    zoom: f32,
) -> Vec<View> {
    let mut out = Vec::new();
    for &p in players.iter().take(3) {
        let session = stand_in(primary.game(), p);
        match Scene::with_sprites(gpu, format, session, primary.texture_set, None, zoom, Some(primary)) {
            Ok(mut scene) => {
                scene.player = p;
                // one sound for the whole screen: the first view's
                scene.audio.mute(true);
                if let Some(start) = primary.game().players.get(p as usize - 1).map(|pl| pl.start) {
                    scene.center_on(start);
                }
                out.push(View {
                    scene,
                    input: Input::default(),
                    primary: primary.uid,
                });
            }
            Err(e) => log::warn!("split screen view for player {p}: {e:#}"),
        }
    }
    if !out.is_empty() {
        log::info!("split screen: {} views", out.len() + 1);
    }
    out
}

/// Run `f` on view `v` with the game's session lent to it.
pub fn with_session<R>(primary: &mut Scene, v: &mut Scene, f: impl FnOnce(&mut Scene) -> R) -> R {
    std::mem::swap(&mut primary.session, &mut v.session);
    let r = f(v);
    std::mem::swap(&mut primary.session, &mut v.session);
    r
}

/// Advance the game, following it tick by tick in every view.
pub fn advance(primary: &mut Scene, views: &mut [View], ms: f32) {
    let mut mils: Vec<(u8, &mut crate::mil_view::MilView)> =
        views.iter_mut().map(|v| (v.scene.player, &mut v.scene.mil)).collect();
    primary.advance_views(ms, &mut mils);
}

/// Draw every view into its part of the target.
pub fn render(
    gpu: &crate::gpu::Gpu,
    target: &wgpu::TextureView,
    w: u32,
    h: u32,
    primary: &mut Scene,
    views: &mut [View],
) {
    let rects = rects(views.len() + 1, w, h);
    let zoom = views.iter().fold(primary.camera.zoom, |z, v| z.max(v.scene.camera.zoom));
    primary.begin_frame(gpu, zoom);
    primary.render_in(gpu, target, rects[0], true);
    for (v, r) in views.iter_mut().zip(&rects[1..]) {
        let hints = primary.hints;
        v.scene.land_pipe.follow(&gpu.device, &primary.land_pipe);
        primary.lend_sprites(&mut v.scene);
        with_session(primary, &mut v.scene, |s| {
            s.hints = hints;
            s.render_in(gpu, target, *r, false)
        });
        primary.lend_sprites(&mut v.scene);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_cover_the_window() {
        for n in 1..=4 {
            let r = rects(n, 1281, 721);
            assert_eq!(r.len(), n);
            let area: u32 = r.iter().map(|r| r[2] * r[3]).sum();
            if n != 3 {
                assert_eq!(area, 1281 * 721, "{n} views");
            }
            for (i, q) in r.iter().enumerate() {
                assert_eq!(view_at(n, 1281, 721, q[0] as f64 + 1.0, q[1] as f64 + 1.0), i);
            }
        }
    }
}
