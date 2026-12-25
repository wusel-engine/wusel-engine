// SPDX-License-Identifier: GPL-3.0-or-later

//! Small round signs over houses that stand still or go first, the same in all games. The
//! pictures are made here; where one shows a tool or a good, that comes from the game.

use std::collections::BTreeMap;

/// What a sign says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sign {
    /// The player stopped it.
    Stopped,
    /// Nobody is free to work there.
    NoWorker,
    /// This tool is missing: its picture goes on the sign, see [`ROOM`].
    NoTool(u8),
    /// A tower where nobody is, and nobody is on the way.
    NoSoldier,
    /// A tower that waits for more soldiers, and nobody comes.
    MoreSoldiers,
    /// It is served first.
    First,
    /// This good is missing.
    Missing(u8),
    /// There is enough of what it makes, or no room for more.
    Full,
    /// Nothing to work with is found around it.
    Nothing,
    NoOrders,
}

/// The part of a sign's width that the picture of a good can have, in the middle.
pub const ROOM: f32 = 0.66;

/// So many houses are asked for one picture.
pub const AT_ONCE: usize = 16;

/// Which signs a player wants to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Which {
    #[default]
    None,
    /// See [`Sign::is_important`].
    Important,
    All,
}

impl Which {
    pub fn shows(self, sign: Sign) -> bool {
        match self {
            Self::None => false,
            Self::Important => sign.is_important(),
            Self::All => true,
        }
    }

    /// All of them for as long as the player wants it, if there are to be any.
    pub fn or_all(self, all: bool) -> Self {
        if all && self != Self::None { Self::All } else { self }
    }

    /// The one sign of a house: why it stands still, or that it is served first.
    pub fn of(self, reason: Option<Sign>, first: bool) -> Option<Sign> {
        let first = first.then_some(Sign::First);
        reason.filter(|s| self.shows(*s)).or(first.filter(|s| self.shows(*s)))
    }
}

/// Width of a sign on the screen, for a land that is drawn in `zoom` of its size. `unit`: how
/// large the interface is drawn. Nothing: the houses are too small for signs.
pub fn side(zoom: f32, unit: f32) -> Option<u32> {
    // (even numbers only: every width is a picture of its own)
    (zoom >= 0.3).then(|| ((24.0 * zoom).clamp(14.0 * unit, 28.0 * unit) / 2.0).round() as u32 * 2)
}

const RED: [u8; 3] = [236, 74, 58];
const YELLOW: [u8; 3] = [242, 192, 62];
const GREEN: [u8; 3] = [112, 208, 88];
const DARK: [u8; 3] = [34, 38, 48];

impl Sign {
    /// It does not go away by itself, or the player wanted it so. The others come and go while
    /// a house waits for something.
    pub fn is_important(self) -> bool {
        matches!(self, Self::Stopped | Self::NoWorker | Self::NoTool(_) | Self::NoSoldier | Self::First)
    }

    /// The number of the good to be shown on it.
    pub fn good(self) -> Option<u8> {
        match self {
            Self::NoTool(good) | Self::Missing(good) => Some(good),
            _ => None,
        }
    }

    fn color(self) -> [u8; 3] {
        match self {
            Self::First => GREEN,
            s if s.is_important() => RED,
            _ => YELLOW,
        }
    }

    /// Distance to the edge of what is drawn on it, for places from -1 to 1.
    fn shape(self, x: f32, y: f32) -> f32 {
        let line = |[ax, ay]: [f32; 2], [bx, by]: [f32; 2]| {
            let (px, py, dx, dy) = (x - ax, y - ay, bx - ax, by - ay);
            let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (px - dx * t).hypot(py - dy * t)
        };
        match self {
            // as on a player for music
            Self::Stopped => ((x.abs() - 0.22).abs() - 0.11).max(y.abs() - 0.4),
            // a head and shoulders
            Self::NoWorker => {
                let head = x.hypot(y + 0.24) - 0.22;
                let body = ((x / 0.44).hypot((y - 0.44) / 0.4) - 1.0) * 0.4;
                head.min(body.max(y - 0.44))
            }
            // a sword
            Self::NoSoldier | Self::MoreSoldiers => {
                let blade = line([-0.4, 0.4], [0.4, -0.4]) - 0.09;
                blade.min(line([-0.42, -0.02], [0.02, 0.42]) - 0.09)
            }
            // two arrow heads that point up
            Self::First => {
                let head = |top: f32| line([-0.38, top + 0.36], [0.0, top]).min(line([0.38, top + 0.36], [0.0, top])) - 0.1;
                head(-0.4).min(head(0.0))
            }
            // a full box
            Self::Full => {
                let all = (x.abs() - 0.42).max(y.abs() - 0.36);
                let gap = (y + 0.12).abs() - 0.05;
                all.max(-gap)
            }
            // a circle that is crossed out
            Self::Nothing => ((x.hypot(y) - 0.38).abs() - 0.08).min(line([-0.27, 0.27], [0.27, -0.27]) - 0.07),
            Self::NoOrders => [-0.38, 0.0, 0.38].iter().map(|at| (x - at).hypot(y) - 0.13).fold(f32::MAX, f32::min),
            Self::NoTool(_) | Self::Missing(_) => f32::MAX,
        }
    }

    /// `side` x `side` pixels, RGBA.
    pub fn picture(self, side: u32) -> Vec<u8> {
        let soft = 2.0 / side.max(1) as f32;
        let part = |d: f32| (0.5 - d / soft).clamp(0.0, 1.0);
        let mix = |a: [f32; 3], b: [u8; 3], t: f32| std::array::from_fn(|i| a[i] + (f32::from(b[i]) - a[i]) * t);
        let color = self.color();
        let mut out = Vec::with_capacity((side * side * 4) as usize);
        for py in 0..side {
            for px in 0..side {
                let at = |p: u32| (p as f32 + 0.5) * soft - 1.0;
                let (x, y) = (at(px), at(py));
                let far = x.hypot(y);
                // black outside, then the ring, then the ground with the sign
                let mut c: [f32; 3] = [0.0; 3];
                c = mix(c, color, part(far - 0.92));
                c = mix(c, DARK, part(far - 0.76));
                c = mix(c, color, part(self.shape(x, y)));
                out.extend(c.map(|v| v.round() as u8));
                out.push((255.0 * part(far - 1.0 + soft)).round() as u8);
            }
        }
        out
    }
}

/// The signs of the houses in view. To find out why one stands still takes a while, so only a
/// few are asked in every picture, one after the other.
#[derive(Debug, Clone)]
pub struct Watch<Id> {
    known: BTreeMap<Id, Option<Sign>>,
    /// The house that was asked last.
    last: Option<Id>,
}

impl<Id> Default for Watch<Id> {
    fn default() -> Self {
        Self { known: BTreeMap::new(), last: None }
    }
}

impl<Id: Copy + Ord> Watch<Id> {
    /// `seen`: the houses in view, in any order; new ones among them are asked first. `most`: so
    /// many at once.
    pub fn look(&mut self, seen: &[Id], most: usize, mut ask: impl FnMut(Id) -> Option<Sign>) {
        let mut seen = seen.to_vec();
        seen.sort_unstable();
        self.known.retain(|id, _| seen.binary_search(id).is_ok());
        let new = seen.iter().filter(|id| !self.known.contains_key(id));
        let begin = self.last.map_or(0, |last| seen.partition_point(|id| *id <= last));
        let turn = seen[begin..].iter().chain(&seen[..begin]).filter(|id| self.known.contains_key(id));
        let next: Vec<Id> = new.chain(turn).take(most).copied().collect();
        for id in next {
            self.known.insert(id, ask(id));
            self.last = Some(id);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (Id, Sign)> + '_ {
        self.known.iter().filter_map(|(id, sign)| Some((*id, (*sign)?)))
    }

    pub fn clear(&mut self) {
        self.known.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: [Sign; 7] = [Sign::Stopped, Sign::NoWorker, Sign::NoSoldier, Sign::First, Sign::Full, Sign::Nothing, Sign::NoOrders];

    /// Round, and no two alike even without their colours.
    #[test]
    fn told_apart() {
        let light = |s: Sign| -> Vec<bool> { (0..24 * 24).map(|i| s.shape((i % 24) as f32 / 12.0 - 1.0, (i / 24) as f32 / 12.0 - 1.0) < 0.0).collect() };
        for (i, a) in PLAIN.iter().enumerate() {
            let picture = a.picture(24);
            assert_eq!(picture.len(), 24 * 24 * 4);
            assert_eq!((picture[3], picture[(12 * 24 + 12) * 4 + 3]), (0, 255), "{a:?}");
            let here = light(*a);
            let filled = here.iter().filter(|l| **l).count();
            assert!((20..200).contains(&filled), "{a:?}: {filled}");
            for b in &PLAIN[i + 1..] {
                assert!(here.iter().zip(light(*b)).filter(|(a, b)| **a != *b).count() > 20, "{a:?} {b:?}");
            }
        }
        assert_eq!(Sign::NoTool(3).good(), Some(3));
        assert!(Sign::NoTool(3).is_important() && !Sign::Missing(3).is_important());
        assert!(Sign::NoSoldier.is_important() && !Sign::MoreSoldiers.is_important());
    }

    #[test]
    fn one_sign_for_a_house() {
        let missing = Some(Sign::Missing(1));
        assert_eq!(Which::None.of(Some(Sign::Stopped), true), None);
        assert_eq!(Which::Important.of(missing, false), None);
        assert_eq!(Which::Important.of(missing, true), Some(Sign::First));
        assert_eq!(Which::Important.of(Some(Sign::NoTool(2)), true), Some(Sign::NoTool(2)));
        assert_eq!(Which::All.of(missing, true), missing);
        assert_eq!([Which::None, Which::Important, Which::All].map(|w| w.or_all(true)), [Which::None, Which::All, Which::All]);
        assert_eq!(Which::Important.or_all(false), Which::Important);
        assert_eq!([0.2, 0.3, 1.0, 4.0].map(|z| side(z, 1.0)), [None, Some(14), Some(24), Some(28)]);
        assert_eq!(side(1.0, 2.0), Some(28));
    }

    /// Everybody has a turn, new ones first, and who is gone is forgotten.
    #[test]
    fn a_few_at_a_time() {
        let mut watch = Watch::default();
        let mut asked = Vec::new();
        let all: Vec<u32> = (0..10).collect();
        for _ in 0..5 {
            watch.look(&all, 4, |id| {
                asked.push(id);
                (id % 2 == 0).then_some(Sign::Stopped)
            });
        }
        assert_eq!(asked.len(), 20);
        assert_eq!(asked[..10], all[..], "the new ones first");
        assert!(all.iter().all(|id| asked.iter().filter(|a| *a == id).count() == 2), "{asked:?}");
        assert_eq!(watch.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 2, 4, 6, 8]);
        watch.look(&[8, 9, 11], 1, |id| {
            assert_eq!(id, 11);
            Some(Sign::First)
        });
        assert_eq!(watch.iter().collect::<Vec<_>>(), [(8, Sign::Stopped), (11, Sign::First)]);
    }
}
