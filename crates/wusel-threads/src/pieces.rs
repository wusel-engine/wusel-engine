// SPDX-License-Identifier: GPL-3.0-or-later

//! Long lists that are copied often.
//!
//! A match is copied for every tick that is worked out while the last one is shown, and for every
//! savegame. The land of a large map is millions of numbers, of which a tick changes few. So
//! [`Pieces`] is a list in pieces that its copies share until one of them changes something there.
//! It is saved as a `Vec` is, to the byte.

use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::SerializeSeq};
use std::ops::{Index, IndexMut};
use std::sync::Arc;

/// A list whose copies share what is the same in them. `SIZE` items are a piece, a power of two:
/// many where little changes, few where many places change in every tick.
pub struct Pieces<T, const SIZE: usize = 1024> {
    /// The last one is filled up with copies of the list's last item, so that all are equally long.
    pieces: Vec<Arc<[T; SIZE]>>,
    len: usize,
}

impl<T, const SIZE: usize> Clone for Pieces<T, SIZE> {
    fn clone(&self) -> Self {
        Pieces { pieces: self.pieces.clone(), len: self.len }
    }
}

impl<T, const SIZE: usize> Default for Pieces<T, SIZE> {
    fn default() -> Self {
        Pieces { pieces: Vec::new(), len: 0 }
    }
}

impl<T: Clone, const SIZE: usize> Pieces<T, SIZE> {
    /// `len` times the same: all pieces are one.
    pub fn of(item: T, len: usize) -> Self {
        if len == 0 {
            return Pieces::default();
        }
        let piece = piece(vec![item; SIZE]);
        Pieces { pieces: vec![piece; len.div_ceil(SIZE)], len }
    }

    /// Makes all items the same.
    pub fn fill(&mut self, item: T) {
        *self = Pieces::of(item, self.len);
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        if i < self.len { Some(&mut self[i]) } else { None }
    }

    /// Goes through all items to change them; nothing is shared afterwards.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.pieces.iter_mut().flat_map(|p| Arc::make_mut(p).iter_mut()).take(self.len)
    }

    /// One item more.
    pub fn push(&mut self, item: T) {
        if self.len % SIZE == 0 {
            self.pieces.push(piece(vec![item; SIZE]));
            self.len += 1;
        } else {
            self.len += 1;
            let last = self.len - 1;
            self[last] = item;
        }
    }

    pub fn to_vec(&self) -> Vec<T> {
        let mut all = Vec::with_capacity(self.pieces.len() * SIZE);
        self.pieces.iter().for_each(|p| all.extend_from_slice(&p[..]));
        all.truncate(self.len);
        all
    }
}

impl<T: Clone + PartialEq, const SIZE: usize> Pieces<T, SIZE> {
    /// Like writing to it, but what is the same already stays shared.
    #[inline]
    pub fn set(&mut self, i: usize, item: T) {
        if self[i] != item {
            self[i] = item;
        }
    }

    /// Every item becomes what `join` makes of it and its partner in `other`. Of two that are the
    /// same it has to make the same.
    pub fn join(&mut self, other: &Self, join: impl Fn(&T, &T) -> T) {
        for (a, b) in self.pieces.iter_mut().zip(&other.pieces) {
            if !Arc::ptr_eq(a, b) && a.iter().zip(b.iter()).any(|(x, y)| join(x, y) != *x) {
                Arc::make_mut(a).iter_mut().zip(b.iter()).for_each(|(x, y)| *x = join(x, y));
            }
        }
    }

    /// Shares the pieces with `other` that are the same there.
    pub fn share(&mut self, other: &Self) {
        // (what the last piece is filled up with does not matter)
        let own = |n: usize| if self.len == other.len { (self.len - n * SIZE).min(SIZE) } else { SIZE };
        for (n, (a, b)) in self.pieces.iter_mut().zip(&other.pieces).enumerate() {
            if !Arc::ptr_eq(a, b) && a[..own(n)] == b[..own(n)] {
                *a = b.clone();
            }
        }
    }

    /// Where two lists differ: the place, and the items of both.
    pub fn differences<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = (usize, &'a T, &'a T)> {
        let pieces = self.pieces.iter().zip(&other.pieces).enumerate().filter(|(_, (a, b))| !Arc::ptr_eq(a, b));
        let items = pieces.flat_map(|(n, (a, b))| a.iter().zip(b.iter()).enumerate().map(move |(i, (a, b))| (n * SIZE + i, a, b)));
        let len = self.len.min(other.len);
        items.filter(move |(i, a, b)| *i < len && a != b)
    }
}

impl<T, const SIZE: usize> Pieces<T, SIZE> {
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn get(&self, i: usize) -> Option<&T> {
        if i < self.len { Some(&self[i]) } else { None }
    }

    pub fn iter(&self) -> Iter<'_, T, SIZE> {
        Iter { rest: [].iter(), pieces: self.pieces.iter(), left: self.len }
    }

    /// How many pieces two lists have in common.
    pub fn shared_with(&self, other: &Self) -> usize {
        self.pieces.iter().zip(&other.pieces).filter(|(a, b)| Arc::ptr_eq(a, b)).count()
    }
}

/// `items` are as many as a piece has.
fn piece<T, const SIZE: usize>(items: Vec<T>) -> Arc<[T; SIZE]> {
    let items: Box<[T; SIZE]> = items.into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!("a whole piece"));
    Arc::from(items)
}

/// An index past the end is a mistake like in every list. (Past the end of the last piece's items,
/// that is: the check costs time in what is read most of all.)
impl<T, const SIZE: usize> Index<usize> for Pieces<T, SIZE> {
    type Output = T;

    #[inline]
    fn index(&self, i: usize) -> &T {
        debug_assert!(i < self.len, "item {i} of {}", self.len);
        &self.pieces[i / SIZE][i % SIZE]
    }
}

impl<T: Clone, const SIZE: usize> IndexMut<usize> for Pieces<T, SIZE> {
    #[inline]
    fn index_mut(&mut self, i: usize) -> &mut T {
        debug_assert!(i < self.len, "item {i} of {}", self.len);
        &mut Arc::make_mut(&mut self.pieces[i / SIZE])[i % SIZE]
    }
}

impl<T: Clone, const SIZE: usize> From<Vec<T>> for Pieces<T, SIZE> {
    fn from(all: Vec<T>) -> Self {
        all.into_iter().collect()
    }
}

impl<T: Clone, const SIZE: usize> FromIterator<T> for Pieces<T, SIZE> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let mut items = items.into_iter();
        let (mut pieces, mut len) = (Vec::new(), 0);
        loop {
            let mut new: Vec<T> = Vec::with_capacity(SIZE);
            new.extend(items.by_ref().take(SIZE));
            len += new.len();
            let Some(last) = new.last().cloned() else { break };
            let whole = new.len() == SIZE;
            new.resize(SIZE, last);
            pieces.push(piece(new));
            if !whole {
                break;
            }
        }
        Pieces { pieces, len }
    }
}

pub struct Iter<'a, T, const SIZE: usize> {
    rest: std::slice::Iter<'a, T>,
    pieces: std::slice::Iter<'a, Arc<[T; SIZE]>>,
    left: usize,
}

impl<'a, T, const SIZE: usize> Iterator for Iter<'a, T, SIZE> {
    type Item = &'a T;

    #[inline]
    fn next(&mut self) -> Option<&'a T> {
        self.left = self.left.checked_sub(1)?;
        if let Some(item) = self.rest.next() {
            return Some(item);
        }
        self.rest = self.pieces.next()?.iter();
        self.rest.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<T, const SIZE: usize> ExactSizeIterator for Iter<'_, T, SIZE> {}

impl<'a, T, const SIZE: usize> IntoIterator for &'a Pieces<T, SIZE> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T, SIZE>;

    fn into_iter(self) -> Iter<'a, T, SIZE> {
        self.iter()
    }
}

impl<T: PartialEq, const SIZE: usize> PartialEq for Pieces<T, SIZE> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len
            && (self.shared_with(other) == self.pieces.len() || self.iter().eq(other.iter()))
    }
}

impl<T: Eq, const SIZE: usize> Eq for Pieces<T, SIZE> {}

impl<T: PartialEq, const SIZE: usize> PartialEq<Vec<T>> for Pieces<T, SIZE> {
    fn eq(&self, other: &Vec<T>) -> bool {
        self.len == other.len() && self.iter().eq(other)
    }
}

impl<T: std::fmt::Debug, const SIZE: usize> std::fmt::Debug for Pieces<T, SIZE> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self).finish()
    }
}

impl<T: Serialize, const SIZE: usize> Serialize for Pieces<T, SIZE> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut all = s.serialize_seq(Some(self.len))?;
        for item in self {
            all.serialize_element(item)?;
        }
        all.end()
    }
}

impl<'de, T: Deserialize<'de> + Clone, const SIZE: usize> Deserialize<'de> for Pieces<T, SIZE> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Vec::deserialize(d).map(Pieces::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 256;
    type List<T> = Pieces<T, SIZE>;

    #[test]
    fn like_a_list() {
        for len in [0, 1, 5, SIZE - 1, SIZE, SIZE + 1, 3 * SIZE + 7] {
            let list: Vec<u32> = (0..len as u32).map(|n| n * 7).collect();
            let mut pieces = List::from(list.clone());
            assert_eq!((pieces.len(), pieces.iter().len(), pieces.to_vec()), (len, len, list.clone()));
            assert_eq!(pieces, list);
            assert_eq!(pieces.get(len), None);
            assert!((0..len).all(|i| pieces[i] == list[i] && pieces.get(i) == Some(&list[i])));
            assert_eq!(bincode::serialize(&pieces).unwrap(), bincode::serialize(&list).unwrap());
            assert_eq!(bincode::deserialize::<List<u32>>(&bincode::serialize(&list).unwrap()).unwrap(), pieces);
            pieces.iter_mut().for_each(|n| *n += 1);
            assert!(pieces.iter().zip(&list).all(|(a, b)| *a == b + 1));
            pieces.fill(3);
            assert_eq!(pieces, vec![3; len]);
        }
    }

    #[test]
    fn copies_share_what_is_the_same() {
        let mut a = List::of(0u8, 10 * SIZE + 1);
        a[0] = 1;
        let b = a.clone();
        assert_eq!(a.shared_with(&b), 11);
        a[5 * SIZE + 3] = 9;
        assert_eq!((a.shared_with(&b), a[5 * SIZE + 3], b[5 * SIZE + 3]), (10, 9, 0));
        assert_ne!(a, b);
        a[5 * SIZE + 3] = 0;
        assert_eq!(a, b);
        // what is one's own already is not copied again
        let at: *const u8 = &a[5 * SIZE];
        a[5 * SIZE + 4] = 7;
        assert_eq!(at, &a[5 * SIZE] as *const u8);
    }

    #[test]
    fn what_is_the_same_stays_shared() {
        let a: Pieces<u32, SIZE> = (0..3 * SIZE as u32).collect();
        let mut b = a.clone();
        b.set(5, 5);
        assert_eq!(b.shared_with(&a), 3);
        b.set(5, 6);
        assert!(b.shared_with(&a) == 2 && b[5] == 6 && a[5] == 5);
    }

    #[test]
    fn two_lists() {
        let dark = List::of(0u8, 4 * SIZE + 5);
        let (mut a, mut b) = (dark.clone(), dark.clone());
        (a[3], a[2 * SIZE + 1], b[2 * SIZE + 2], b[4 * SIZE + 4]) = (1, 2, 4, 8);
        assert_eq!(a.differences(&b).map(|(i, a, b)| (i, *a, *b)).collect::<Vec<_>>(), [(3, 1, 0), (2 * SIZE + 1, 2, 0), (2 * SIZE + 2, 0, 4), (4 * SIZE + 4, 0, 8)]);
        a.join(&b, |x, y| x | y);
        assert_eq!([3, 2 * SIZE + 1, 2 * SIZE + 2, 4 * SIZE + 4].map(|i| a[i]), [1, 2, 4, 8]);
        assert_eq!((a.shared_with(&dark), a.differences(&b).count()), (2, 2));
        // the same without having it from there
        let mut c = List::from(a.to_vec());
        c.share(&a);
        assert_eq!(c.shared_with(&a), 5);
    }

    #[test]
    fn one_more() {
        let (mut a, mut list) = (List::default(), Vec::new());
        for n in 0..2 * SIZE as u32 + 3 {
            a.push(n);
            list.push(n);
        }
        assert_eq!(a, list);
        a.push(5);
        assert_eq!((a.len(), a[list.len()]), (list.len() + 1, 5));
    }
}
