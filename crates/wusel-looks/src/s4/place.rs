// SPDX-License-Identifier: GPL-3.0-or-later

//! How large a building of Settlers IV is on the land of Settlers II, and
//! where it stands.
//!
//! Settlers IV draws everything about 2.2 times as large as Settlers II:
//! settlers, huts and houses alike. So **one picture pixel covers half a land
//! pixel**, for every thing. With the land enlarged twice, Settlers IV
//! pictures then have their own size and stay sharp. Only buildings that would
//! be wider or higher than the room their size has in Settlers II shrink a
//! little more ([`room`]); mostly castles, farms and ranches with their yards.
//! The widths come from the distance between building sites, 112 land pixels
//! in a row, and from the original pictures (huts 27-82, houses 38-98, castles
//! 88-117, mines 63-84, harbours 87-100 wide).

use wusel_formats_s2::content::Size;

/// Land pixels per picture pixel, for everything of Settlers IV.
pub const SCALE: f32 = 0.5;

/// Widest, highest and how far the front corner reaches below the node, in
/// land pixels.
pub fn room(size: Size) -> [f32; 3] {
    match size {
        Size::Hut => [82.0, 86.0, 17.0],
        Size::House => [96.0, 100.0, 19.0],
        Size::Castle => [122.0, 134.0, 21.0],
        Size::Mine => [70.0, 84.0, 17.0],
        Size::Harbor => [112.0, 130.0, 24.0],
    }
}

/// Middle of the original's pictures: castles also fill the nodes to the left
/// and above.
fn middle(size: Size) -> f32 {
    match size {
        Size::Castle | Size::Harbor => -9.0,
        _ => 0.0,
    }
}

/// A picture put on a node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub scale: f32,
    /// Where the picture's origin lies, in land pixels from the node.
    pub origin: [f32; 2],
}

impl Place {
    /// `bounds`: visible part of the picture around its origin (left, top,
    /// right, bottom); `door` in picture pixels from the origin.
    pub fn new(size: Size, bounds: [i32; 4], door: [f32; 2]) -> Self {
        Self::fit(size, bounds, door, SCALE)
    }

    /// The same for pictures of another size: `largest` is the scale of what has room enough.
    pub fn fit(size: Size, bounds: [i32; 4], door: [f32; 2], largest: f32) -> Self {
        let [left, top, right, bottom] = bounds.map(|v| v as f32);
        let [width, height, below] = room(size);
        let scale =
            largest.min(width / (right - left).max(1.0)).min(height / (bottom - top).max(1.0));
        // Moved so that the door comes nearer to the way to the flag, which
        // leaves the node to the lower right. As far as there is room.
        const PLAY: f32 = 9.0;
        let center = middle(size) - (left + right) / 2.0 * scale;
        let y = below - bottom * scale;
        let door = [center + door[0] * scale, y + door[1] * scale];
        let free = ((width - (right - left) * scale) / 2.0 + PLAY / 2.0).clamp(0.0, PLAY);
        let x = center + (door[1].clamp(0.0, 14.0) - door[0]).clamp(-free, free);
        Self { scale, origin: [x, y] }
    }

    /// Land position of a point of the picture.
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [self.origin[0] + x * self.scale, self.origin[1] + y * self.scale]
    }

    /// The door's place on the land. Never so low or far to the right that
    /// somebody would have to walk back to the flag.
    pub fn door(&self, door: [f32; 2]) -> [f32; 2] {
        let [x, y] = self.at(door[0], door[1]);
        [x.min(20.0), y.clamp(-20.0, 18.0)]
    }
}

/// Pixels from a cell to another in Settlers IV's pictures.
pub fn cell(x: f32, y: f32) -> [f32; 2] {
    [(x - y / 2.0) * 24.0, y * 12.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_buildings_keep_half_size() {
        // A woodcutter's hut: 153x140 pixels.
        let p = Place::new(Size::Hut, [-65, -99, 88, 41], [0.0, 24.0]);
        assert_eq!(p.scale, 0.5);
        assert_eq!(p.at(0.0, 41.0)[1], room(Size::Hut)[2]);
    }

    #[test]
    fn large_ones_shrink_to_their_room() {
        // A castle: 309x336 pixels.
        let p = Place::new(Size::Castle, [-147, -227, 162, 109], [-72.0, 48.0]);
        let (left, right) = (p.at(-147.0, 0.0)[0], p.at(162.0, 0.0)[0]);
        assert!(p.scale < 0.5 && (right - left) <= 126.01, "{p:?}");
        // Neighbours in a row are 112 apart: hardly more than their yards meet.
        assert!((right - left) - 112.0 < 15.0);
        // The door was on the left, the building moved to the right.
        assert!(left > -9.0 - 63.0);
    }

    #[test]
    fn doors_lie_before_the_flag() {
        for x in [-100.0, 0.0, 100.0] {
            for y in [-20.0, 30.0, 100.0] {
                let p = Place::new(Size::House, [-90, -120, 90, 60], [x, y]);
                let [dx, dy] = p.door([x, y]);
                assert!(dx <= 20.0 && dy <= 18.0, "{dx} {dy}");
            }
        }
    }

    #[test]
    fn cells() {
        assert_eq!(cell(1.0, 0.0), [24.0, 0.0]);
        assert_eq!(cell(1.0, 1.0), [12.0, 12.0]);
        assert_eq!(cell(0.0, 1.0), [-12.0, 12.0]);
    }
}
