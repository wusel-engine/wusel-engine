// SPDX-License-Identifier: GPL-3.0-or-later

//! The little the helpers have to know about a game's map.

/// A map whose places can be numbered.
pub trait Grid: Copy {
    type Place: Copy + PartialEq + std::fmt::Debug;

    fn count(self) -> usize;
    fn index(self, p: Self::Place) -> usize;
    fn place(self, index: usize) -> Self::Place;

    /// The places from 1 to `radius` steps away with their distance, ring by ring, always in
    /// the same order. On a map smaller than that a place may come twice.
    fn rings(self, center: Self::Place, radius: u32) -> impl Iterator<Item = (Self::Place, u32)>;

    /// The centre too, as the first.
    fn disc(self, center: Self::Place, radius: u32) -> impl Iterator<Item = Self::Place> {
        std::iter::once(center).chain(self.rings(center, radius).map(|(p, _)| p))
    }
}

impl Grid for wusel_s2::geometry::Size {
    type Place = wusel_s2::geometry::Pt;

    fn count(self) -> usize {
        Self::count(self)
    }

    fn index(self, p: Self::Place) -> usize {
        Self::index(self, p)
    }

    fn place(self, index: usize) -> Self::Place {
        self.point(index)
    }

    fn rings(self, center: Self::Place, radius: u32) -> impl Iterator<Item = (Self::Place, u32)> {
        Self::rings(self, center, radius)
    }
}
