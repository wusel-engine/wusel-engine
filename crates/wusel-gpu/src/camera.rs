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
