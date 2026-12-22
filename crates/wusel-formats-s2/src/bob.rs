// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! `.BOB` files: walking settlers. A picture is put together from a body and
//! an overlay (clothes of a job, or a carried good).

use crate::{Error, Picture, Result, invalid, reader::Reader};

const FILE_HEADER: u16 = 0x01F6;
const COLOR_BLOCK: u16 = 0x01F5;
const PICTURE: u16 = 0x01F4;
const WIDTH: u16 = 32;
const ORIGIN_X: i16 = 16;

/// Number of steps of the walking animation.
pub const STEPS: usize = 8;
const BODIES: usize = 2 * 6 * STEPS;

/// Walking directions in the order of all of the game's picture tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    East,
    SouthEast,
    SouthWest,
    West,
    NorthWest,
    NorthEast,
}

impl Direction {
    pub const ALL: [Self; 6] = [
        Self::East,
        Self::SouthEast,
        Self::SouthWest,
        Self::West,
        Self::NorthWest,
        Self::NorthEast,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Link {
    overlay: u16,
    /// Moves the overlay down.
    y: i16,
}

#[derive(Debug, Clone)]
pub struct Bob {
    /// \[fat]\[direction]\[step]
    bodies: Vec<Picture>,
    /// `None` when no link uses it.
    overlays: Vec<Option<Picture>>,
    /// \[overlay set]\[step]\[fat]\[direction]
    links: Vec<Link>,
}

fn color_block<'a>(r: &mut Reader<'a>) -> Result<&'a [u8]> {
    if r.u16()? != COLOR_BLOCK {
        return invalid("bob: no colour block");
    }
    let len = r.u16()?;
    r.bytes(len as usize)
}

/// Row offsets into a colour block, and the y origin.
fn picture_rows(r: &mut Reader) -> Result<(Vec<u16>, u8)> {
    if r.u16()? != PICTURE {
        return invalid("bob: no picture");
    }
    let height = r.u8()?;
    Ok((r.u16s(height as usize)?, r.u8()?))
}

fn picture(colors: &[u8], rows: &(Vec<u16>, u8)) -> Result<Picture> {
    Ok(Picture {
        origin_x: ORIGIN_X,
        origin_y: rows.1 as i16,
        ..Picture::decode_player(WIDTH, colors, &rows.0)?
    })
}

impl Bob {
    /// A whole `.BOB` file.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.u16()? != FILE_HEADER {
            return invalid("not a BOB file");
        }
        Self::read(&mut r)
    }

    pub fn read(r: &mut Reader) -> Result<Self> {
        let colors = color_block(r)?;
        let bodies = (0..BODIES)
            .map(|_| picture(colors, &picture_rows(r)?))
            .collect::<Result<_>>()?;
        // The overlays have one colour block per direction.
        let mut colors = [&[][..]; 6];
        for c in &mut colors {
            *c = color_block(r)?;
        }
        let count = r.u16()?;
        let rows = (0..count)
            .map(|_| picture_rows(r))
            .collect::<Result<Vec<_>>>()?;
        let mut overlays = vec![None; rows.len()];
        let mut links = Vec::new();
        for i in 0..r.u16()? as usize {
            let link = Link {
                overlay: r.u16()?,
                y: r.i16()?,
            };
            let n = link.overlay as usize;
            let slot = overlays
                .get_mut(n)
                .ok_or_else(|| Error::Invalid(format!("bob: link to overlay {n}")))?;
            if slot.is_none() {
                *slot = Some(picture(colors[i % 6], &rows[n])?);
            }
            links.push(link);
        }
        Ok(Self {
            bodies,
            overlays,
            links,
        })
    }

    /// Number of overlay sets (jobs in `JOBS.BOB`, goods in `CARRIER.BOB`).
    pub fn sets(&self) -> usize {
        self.links.len() / (STEPS * 2 * 6)
    }

    pub fn body(&self, fat: bool, dir: Direction, step: usize) -> &Picture {
        &self.bodies[(fat as usize * 6 + dir as usize) * STEPS + step % STEPS]
    }

    /// The overlay and how far to move it down.
    pub fn overlay(
        &self,
        set: usize,
        fat: bool,
        dir: Direction,
        step: usize,
    ) -> Option<(&Picture, i16)> {
        let n = ((set * STEPS + step % STEPS) * 2 + fat as usize) * 6 + dir as usize;
        let link = self.links.get(n)?;
        let picture = self.overlays.get(link.overlay as usize)?.as_ref()?;
        Some((picture, link.y))
    }

    /// Body with overlay in one picture, `None` if there is no such set.
    pub fn figure(&self, set: usize, fat: bool, dir: Direction, step: usize) -> Option<Picture> {
        let (overlay, y) = self.overlay(set, fat, dir, step)?;
        Some(self.body(fat, dir, step).with_overlay(overlay, 0, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One row per picture: body in colour 1, overlay n in colour 10 + n for
    /// two pixels, the first in the player's colour.
    fn file() -> Vec<u8> {
        let mut f = vec![0xF6, 1];
        let block = |c: &[u8]| {
            let mut b = vec![0xF5, 1, c.len() as u8, 0];
            b.extend(c);
            b
        };
        f.extend(block(&[0xE0, 1]));
        for _ in 0..96 {
            f.extend([0xF4, 1, 1, 0, 0, 5]);
        }
        for d in 0..6 {
            f.extend(block(&[0x81, 1, 0xC1, 10 + d, 30]));
        }
        f.extend([6, 0]);
        for _ in 0..6 {
            f.extend([0xF4, 1, 1, 0, 0, 5]);
        }
        f.extend([96, 0]);
        for i in 0..96u8 {
            f.extend([i % 6, 0, 1, 0]);
        }
        f
    }

    #[test]
    fn figure() {
        let b = Bob::parse(&file()).unwrap();
        assert_eq!(b.sets(), 1);
        let p = b.figure(0, true, Direction::SouthWest, 7).unwrap();
        assert_eq!((p.width, p.height), (32, 2));
        assert_eq!((p.origin_x, p.origin_y), (16, 5));
        assert_eq!(p.pixel(0, 0), Some(1));
        // moved down by one
        assert_eq!(p.pixel(0, 1), Some(129));
        assert_eq!(p.pixel(1, 1), Some(12));
        assert_eq!(p.pixel(2, 1), None);
        assert_eq!(p.player.unwrap()[32], 1);
        assert!(b.figure(1, false, Direction::East, 0).is_none());
    }

    #[test]
    fn damage() {
        let f = file();
        for n in 0..f.len() {
            assert!(Bob::parse(&f[..n]).is_err(), "{n}");
            let mut g = f.clone();
            g[n] ^= 0xFF;
            let _ = Bob::parse(&g);
        }
    }
}
