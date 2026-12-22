// SPDX-License-Identifier: GPL-3.0-or-later

//! Notes about points of a large map of which only a few are needed.

use std::ops::{Index, IndexMut};

const PAGE: usize = 256;

/// One value for every point, as `vec![empty; len]` would be, but only what is written to takes
/// memory. A brush works out its surroundings dozens of times a second, and to clear several
/// megabytes each time takes longer than all the rest.
pub(crate) struct Sheet<T> {
    empty: T,
    pages: Vec<Option<Box<[T; PAGE]>>>,
}

impl<T: Copy> Sheet<T> {
    pub fn new(empty: T, len: usize) -> Self {
        Sheet { empty, pages: (0..len.div_ceil(PAGE)).map(|_| None).collect() }
    }
}

impl<T> Index<usize> for Sheet<T> {
    type Output = T;

    fn index(&self, i: usize) -> &T {
        self.pages[i / PAGE].as_ref().map_or(&self.empty, |p| &p[i % PAGE])
    }
}

impl<T: Copy> IndexMut<usize> for Sheet<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        let empty = self.empty;
        &mut self.pages[i / PAGE].get_or_insert_with(|| Box::new([empty; PAGE]))[i % PAGE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_like_a_list() {
        let mut s = Sheet::new(7u16, 1000);
        (s[3], s[999]) = (1, 2);
        s[999] += 1;
        let set: Vec<usize> = (0..1000).filter(|&i| s[i] != 7).collect();
        assert_eq!((set, s[3], s[999]), (vec![3, 999], 1, 3));
    }
}
