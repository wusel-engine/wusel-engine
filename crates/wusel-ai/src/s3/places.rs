// Copyright (c) 2015 - 2017
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Places in the order of their rows, to find the nearest one quickly.

use serde::{Deserialize, Serialize};
use wusel_s3::geo::Pos;

/// Every place once at most.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Places(Vec<Pos>);

fn key(p: Pos) -> (i16, i16) {
    (p.y, p.x)
}

impl FromIterator<Pos> for Places {
    fn from_iter<I: IntoIterator<Item = Pos>>(places: I) -> Self {
        let mut all: Vec<Pos> = places.into_iter().collect();
        all.sort_unstable_by_key(|&p| key(p));
        all.dedup();
        Self(all)
    }
}

impl Places {
    /// Adds a place that comes after all others, row by row from left to right. Any other is
    /// left out.
    pub fn push(&mut self, p: Pos) {
        if self.0.last().is_none_or(|&last| key(last) < key(p)) {
            self.0.push(p);
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<Pos> {
        self.0.get(index).copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = Pos> {
        self.0.iter().copied()
    }

    /// The nearest place that fits and is closer than `radius`. `fits` is only asked for
    /// places that would be closer than those before.
    pub fn nearest(&self, center: Pos, radius: i32, mut fits: impl FnMut(Pos) -> bool) -> Option<Pos> {
        let rows = |p: Pos| (i32::from(p.y) - i32::from(center.y)).abs();
        let (mut best, mut closest) = (None, radius);
        let middle = self.0.partition_point(|&p| key(p) < key(center));
        let (mut before, mut after) = (self.0[..middle].iter().rev().peekable(), self.0[middle..].iter().peekable());
        loop {
            // no place is closer than its row
            let up = before.peek().map(|&&p| rows(p)).filter(|&d| d < closest);
            let down = after.peek().map(|&&p| rows(p)).filter(|&d| d < closest);
            let next = match (up, down) {
                (None, None) => return best,
                (Some(u), Some(d)) if u > d => after.next(),
                (Some(_), _) => before.next(),
                (None, Some(_)) => after.next(),
            };
            if let Some(&p) = next
                && p.distance(center) < closest
                && fits(p)
            {
                (best, closest) = (Some(p), p.distance(center));
            }
        }
    }
}
