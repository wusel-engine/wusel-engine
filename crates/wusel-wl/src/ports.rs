// SPDX-License-Identifier: GPL-3.0-or-later

//! The places for ports. A large land has thousands of them, and every tree that grows asks for
//! those around it.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::ops::Deref;
use wusel_s2::geometry::Pt;

/// A list of places, in the order they were made; it is saved as one.
#[derive(Clone, Debug, Default)]
pub struct Ports {
    list: Vec<Pt>,
    /// The same by row, to find one quickly.
    sorted: Vec<(u16, u16)>,
}

impl Ports {
    pub fn contains(&self, p: Pt) -> bool {
        self.sorted.binary_search(&(p.y, p.x)).is_ok()
    }

    pub fn push(&mut self, p: Pt) {
        let at = self.sorted.partition_point(|q| *q < (p.y, p.x));
        self.sorted.insert(at, (p.y, p.x));
        self.list.push(p);
    }

    /// Once, if it is there several times.
    pub fn remove(&mut self, p: Pt) {
        if let Some(i) = self.list.iter().position(|q| *q == p) {
            self.list.remove(i);
        }
        if let Ok(i) = self.sorted.binary_search(&(p.y, p.x)) {
            self.sorted.remove(i);
        }
    }
}

impl Deref for Ports {
    type Target = [Pt];

    fn deref(&self) -> &[Pt] {
        &self.list
    }
}

impl FromIterator<Pt> for Ports {
    fn from_iter<I: IntoIterator<Item = Pt>>(all: I) -> Self {
        let list: Vec<Pt> = all.into_iter().collect();
        let mut sorted: Vec<_> = list.iter().map(|p| (p.y, p.x)).collect();
        sorted.sort_unstable();
        Self { list, sorted }
    }
}

impl Serialize for Ports {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.list.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Ports {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Vec::deserialize(d)?.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_a_list() {
        let at = |x, y| Pt::new(x, y);
        let mut list = vec![at(9, 1), at(2, 7), at(5, 1), at(2, 7)];
        let mut ports: Ports = list.iter().copied().collect();
        for p in [at(1, 1), at(60000, 3), at(0, 0)] {
            ports.push(p);
            list.push(p);
        }
        ports.remove(at(2, 7));
        list.remove(1);
        ports.remove(at(3, 3));
        assert_eq!(ports[..], list[..]);
        assert!((0..12).all(|y| (0..12).all(|x| ports.contains(at(x, y)) == list.contains(&at(x, y)))));
        let bytes = bincode::serialize(&ports).unwrap();
        assert_eq!(bytes, bincode::serialize(&list).unwrap());
        let again: Ports = bincode::deserialize(&bytes).unwrap();
        assert!(again[..] == list[..] && again.sorted == ports.sorted);
    }
}
