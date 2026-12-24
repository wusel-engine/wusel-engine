//! The zoom of the main view on the slider above the small map: from 0 (far away, a step of
//! the map is 14 pixels wide) to 100 (near, 72 pixels).

use crate::landscape::TILE_W;

const FAR: f32 = 14.0;
const NEAR: f32 = 72.0;

/// The zoom at a place of the slider. Where a whole number is as good, it is one: the pictures
/// are sharp then.
pub fn of_slider(value: i32) -> f32 {
    let whole = [1.0, 2.0, 3.0].into_iter().find(|z| to_slider(*z) == value);
    whole.unwrap_or((FAR + (NEAR - FAR) * value.clamp(0, 100) as f32 / 100.0) / TILE_W)
}

pub fn to_slider(zoom: f32) -> i32 {
    ((zoom * TILE_W - FAR) / (NEAR - FAR) * 100.0).round().clamp(0.0, 100.0) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        assert_eq!([0.05, 1.0, 2.0, 3.0, 8.0].map(to_slider), [0, 17, 59, 100, 100]);
        assert_eq!([17, 59, 100].map(of_slider), [1.0, 2.0, 3.0]);
        assert!((of_slider(0) - 14.0 / 24.0).abs() < 1e-6);
        assert!((0..=100).all(|v| to_slider(of_slider(v)) == v));
    }
}
