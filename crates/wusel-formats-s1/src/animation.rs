// SPDX-License-Identifier: GPL-3.0-or-later

//! The settlers' animations: which picture is shown when, and where.
//!
//! A settler has the number of an animation and a counter that runs down to
//! 0, one per tick (1/100 s).

use crate::{Result, invalid, map::Direction, reader::Reader};

const COUNT: usize = 200;
const TABLE: usize = COUNT * 4;
/// Ticks that a phase is shown.
pub const PHASE_TICKS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phase {
    /// Which picture of the settler's look, see [`crate::settler::parts`].
    pub frame: u8,
    /// Where the settler's feet are, in pixels from the settler's map point.
    pub x: i8,
    pub y: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Animations {
    /// In the order they are stored: the counter runs from the last to the
    /// first. Some are empty.
    pub sequences: Vec<Vec<Phase>>,
}

impl Animations {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.u32_be()? as usize != data.len() {
            return invalid("table of animations with a wrong length");
        }
        let body = &data[4..];
        let mut offsets = Vec::with_capacity(COUNT + 1);
        for _ in 0..COUNT {
            offsets.push(r.u32_be()? as usize);
        }
        offsets.push(body.len());
        if offsets[0] < TABLE || offsets.windows(2).any(|w| w[0] > w[1] || (w[1] - w[0]) % 3 != 0) {
            return invalid("animations overlap");
        }
        let phase = |b: &[u8]| Phase { frame: b[0], x: b[1] as i8, y: b[2] as i8 };
        let sequence = |w: &[usize]| body[w[0]..w[1]].chunks_exact(3).map(phase).collect();
        Ok(Self { sequences: offsets.windows(2).map(sequence).collect() })
    }

    /// Duration of an animation in ticks.
    pub fn ticks(&self, animation: usize) -> u32 {
        self.sequences.get(animation).map_or(0, |s| s.len() as u32 * PHASE_TICKS)
    }

    /// What to show when the counter has this value.
    pub fn phase(&self, animation: usize, counter: u32) -> Option<Phase> {
        self.sequences.get(animation)?.get((counter / PHASE_TICKS) as usize).copied()
    }
}

/// Animation of walking to the next point that is `climb` higher (-4 to 4).
pub fn walking(direction: Direction, climb: i32) -> Option<usize> {
    let climb = usize::try_from(climb + 4).ok().filter(|&c| c < 9)?;
    Some(direction as usize * 9 + climb)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut f = (4 + TABLE as u32 + 9).to_be_bytes().to_vec();
        for i in 0..COUNT as u32 {
            // the first has two phases, the last one, all others none
            let offset = TABLE as u32 + if i == 0 { 0 } else { 6 };
            f.extend(offset.to_be_bytes());
        }
        f.extend([0x81, 0xFF, 2, 0x82, 0, 0, 3, 0, 0]);
        f
    }

    #[test]
    fn table() {
        let a = Animations::parse(&sample()).unwrap();
        assert_eq!((a.ticks(0), a.ticks(1), a.ticks(199), a.ticks(200)), (16, 0, 8, 0));
        assert_eq!(a.phase(0, 7), Some(Phase { frame: 0x81, x: -1, y: 2 }));
        assert_eq!(a.phase(0, 8).map(|p| p.frame), Some(0x82));
        assert_eq!((a.phase(0, 16), a.phase(1, 0), a.phase(200, 0)), (None, None, None));
    }

    #[test]
    fn damaged() {
        let f = sample();
        for n in 0..f.len() {
            assert!(Animations::parse(&f[..n]).is_err(), "{n}");
        }
        for n in 0..f.len() - 9 {
            let mut f = f.clone();
            f[n] ^= 0xFF;
            assert!(Animations::parse(&f).is_err(), "{n}");
        }
    }

    #[test]
    fn walking_numbers() {
        assert_eq!(walking(Direction::Right, -4), Some(0));
        assert_eq!(walking(Direction::UpRight, 4), Some(53));
        assert_eq!((walking(Direction::Left, 5), walking(Direction::Left, -5)), (None, None));
    }
}
