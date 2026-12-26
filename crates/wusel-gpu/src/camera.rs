//! 2D camera in world pixels.

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// World position (pixels) at the centre of the view.
    pub center: [f32; 2],
    pub zoom: f32,
}

impl Camera {
    /// Moved by less than a pixel of the screen, to where those of the land meet them: whatever
    /// lies on the land keeps its distance to it then while the view glides. Without that each
    /// picture is rounded by itself, now this one and now that, and all of it trembles.
    pub fn on_pixels(self, (width, height): (u32, u32)) -> Camera {
        let on = |c: f32, size: u32| {
            let half = size as f32 / 2.0;
            ((c * self.zoom - half).round() + half) / self.zoom
        };
        Camera { center: [on(self.center[0], width), on(self.center[1], height)], ..self }
    }

    /// A place of the land moved to where a pixel of the screen begins, for a view that is
    /// [`Self::on_pixels`]. It does not depend on where the view is: one that lies between two
    /// pixels goes to the same of them all the time.
    pub fn whole(&self, place: [f32; 2]) -> [f32; 2] {
        place.map(|v| (v * self.zoom).round() / self.zoom)
    }

    /// Column-major matrix mapping world pixels to clip space.
    pub fn matrix(&self, width: u32, height: u32) -> [[f32; 4]; 4] {
        let sx = 2.0 * self.zoom / width as f32;
        let sy = -2.0 * self.zoom / height as f32;
        [
            [sx, 0.0, 0.0, 0.0],
            [0.0, sy, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-self.center[0] * sx, -self.center[1] * sy, 0.0, 1.0],
        ]
    }
}

/// Pixels of the screen for one of the land: with fewer nobody recognizes anything, and there is
/// so much to draw that a phone no longer keeps up.
const LEAST: f32 = 0.25;

/// How far out a view may zoom: as far as `low`, or further until all of the `land` (in its
/// pixels) is in the view (in the screen's). Zooms here are times `scale`.
pub fn farthest(low: f32, scale: f32, view: (u32, u32), land: [f32; 2]) -> f32 {
    let whole = (view.0 as f32 / land[0]).min(view.1 as f32 / land[1]);
    low.min(whole.max(LEAST) / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Something on the land, and the land below it: how far they are apart on the screen while the
    /// view glides by parts of a pixel.
    #[test]
    fn everything_glides_together() {
        for (zoom, size) in [(1.0, (1920, 1080)), (1.2, (1920, 1080)), (1.6, (2561, 1441)), (0.83, (1366, 768)), (2.4, (3840, 2160))] {
            let view = |n: usize| Camera { center: [5003.3 + n as f32 * 0.13, 2417.7 - n as f32 * 0.07], zoom };
            let on_screen = |c: Camera, p: [f32; 2]| [(p[0] - c.center[0]) * zoom + size.0 as f32 / 2.0, (p[1] - c.center[1]) * zoom + size.1 as f32 / 2.0];
            let first = view(0).on_pixels(size);
            for p in [[5010.0, 2400.0], [4877.25, 2533.5], [5210.7, 2391.1]] {
                let before = on_screen(first, p);
                for n in 1..90 {
                    let now = view(n).on_pixels(size);
                    assert!([0, 1].iter().all(|i| (now.center[*i] - view(n).center[*i]).abs() * zoom < 0.51), "{now:?}");
                    // the land and what is on it: whole pixels, for all of it the same
                    let moved = [0, 1].map(|i| on_screen(now, p)[i] - before[i]);
                    assert!(moved.iter().all(|m| (m - m.round()).abs() < 0.02), "{zoom} {n}: {moved:?}");
                    let stands = on_screen(now, now.whole(p));
                    let below = on_screen(now, p);
                    assert!(stands.iter().all(|v| (v - v.round()).abs() < 0.02), "{zoom} {n}: {stands:?}");
                    let apart = [0, 1].map(|i| (stands[i] - below[i]) - (on_screen(first, first.whole(p))[i] - before[i]));
                    assert!(apart.iter().all(|v| v.abs() < 0.02), "{zoom} {n}: {apart:?}");
                }
                assert_eq!(first.on_pixels(size).center.map(|v| (v * 100.0).round()), first.center.map(|v| (v * 100.0).round()));
            }
        }
    }

    #[test]
    fn zooms_out_until_the_map_is_seen() {
        let phone = (2400, 1080);
        // half as far as the limit would be enough for this one
        assert_eq!(farthest(0.25, 3.0, phone, [2048.0, 1280.0]), 0.25);
        assert_eq!(farthest(0.25, 4.0, phone, [3584.0, 1792.0]), 1080.0 / 1792.0 / 4.0);
        // a large one is never seen as a whole
        assert_eq!(farthest(0.25, 4.0, phone, [14336.0, 7168.0]), LEAST / 4.0);
        // the limit counts where it is lower
        assert_eq!(farthest(0.125, 1.0, phone, [14336.0, 7168.0]), 0.125);
    }
}
