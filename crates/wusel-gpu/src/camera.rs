//! 2D camera in world pixels.

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// World position (pixels) at the centre of the view.
    pub center: [f32; 2],
    pub zoom: f32,
}

impl Camera {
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
