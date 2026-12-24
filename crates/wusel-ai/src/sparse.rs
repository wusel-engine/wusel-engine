// SPDX-License-Identifier: GPL-3.0-or-later

//! A value for every place of the map, most of them nothing.

/// Takes memory only for the parts of the map where something is not nothing (0, false): one
/// computer player knows a small part of a large map, and there may be many of them.
#[derive(Clone, Debug)]
pub struct Sparse<T> {
    pieces: Vec<Option<Box<[T; PIECE]>>>,
    len: usize,
}

/// Places next to each other that get their memory together.
const PIECE: usize = 32;

impl<T: Copy + Default + PartialEq> Sparse<T> {
    pub fn new(places: usize) -> Self {
        Self { pieces: vec![None; places.div_ceil(PIECE)], len: places }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, at: usize) -> T {
        debug_assert!(at < self.len);
        self.pieces[at / PIECE].as_ref().map_or_else(T::default, |piece| piece[at % PIECE])
    }

    pub fn set(&mut self, at: usize, value: T) {
        debug_assert!(at < self.len);
        let piece = &mut self.pieces[at / PIECE];
        if piece.is_some() || value != T::default() {
            piece.get_or_insert_with(|| Box::new([T::default(); PIECE]))[at % PIECE] = value;
        }
    }

    /// All that is not nothing, with its place.
    pub fn iter(&self) -> impl Iterator<Item = (usize, T)> {
        let pieces = self.pieces.iter().enumerate().filter_map(|(i, p)| Some((i * PIECE, p.as_ref()?)));
        let all = pieces.flat_map(|(first, piece)| piece.iter().enumerate().map(move |(i, v)| (first + i, *v)));
        all.filter(|(_, v)| *v != T::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_it_is_given() {
        let mut numbers = Sparse::new(1000);
        assert_eq!((numbers.len(), numbers.get(999)), (1000, 0));
        for (at, value) in [(3, 5), (999, 1), (500, 0), (3, 7), (999, 0), (40, 2)] {
            numbers.set(at, value);
        }
        assert_eq!(numbers.iter().collect::<Vec<_>>(), [(3, 7), (40, 2)]);
        assert!(numbers.pieces[500 / PIECE].is_none(), "nothing takes no memory");
    }
}
