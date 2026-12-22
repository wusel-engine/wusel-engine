// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of the machines of war beyond those in the settlers' tables: the
//! wheels and what they shoot. JSettlers has none of this; the places were
//! found by looking at the files.
//!
//! The first sequence of the files 12, 22 and 32 shows a machine from its six
//! sides without wheels, the second one the wheels, 36 pictures for a full
//! turn. The six sequences for shooting have the wheels in the picture, and so
//! has the Amazons' gong always.

use super::{Direction, PictureRef, Settler};

const WHEELS: u16 = 1;
const SHOTS: u16 = 8;
/// Pictures of the wheels for each side of the machine.
const FULL_TURN: u16 = 36;
/// Pictures of a stone or a ball that turns in the air.
const TUMBLING: u16 = 12;

fn file(machine: Settler) -> Option<u8> {
    Some(match machine {
        Settler::Catapult => 12,
        Settler::Ballista => 22,
        Settler::Cannon => 32,
        _ => return None,
    })
}

/// The machines' pictures begin with the one that looks to the south-west,
/// and go round clockwise.
fn side(direction: Direction) -> u16 {
    use Direction::*;
    match direction {
        SouthWest => 0,
        West => 1,
        NorthWest => 2,
        NorthEast => 3,
        East => 4,
        SouthEast => 5,
    }
}

/// The wheels to draw over a machine that stands or moves. `progress`: of the
/// walking animation, see [`super::settlers::walk_progress`]; in one of them,
/// which is two tiles, the wheels make half a turn.
pub fn wheels(machine: Settler, direction: Direction, progress: f32) -> Option<PictureRef> {
    let turned = (progress.clamp(0.0, 1.0) * (FULL_TURN / 2) as f32) as u16;
    Some(PictureRef::settler(file(machine)?, WHEELS, side(direction) * FULL_TURN + turned.min(FULL_TURN / 2 - 1)))
}

/// What a machine shot, on its way. `progress`: 0 to 1.
pub fn shot(machine: Settler, to: Direction, progress: f32) -> Option<PictureRef> {
    let progress = progress.clamp(0.0, 1.0);
    let file = file(machine)?;
    Some(if machine == Settler::Ballista {
        // rising, level, falling
        PictureRef::settler(file, SHOTS + side(to), (progress * 2.0).round() as u16)
    } else {
        // it turns over twice
        let picture = (progress * 2.0 * TUMBLING as f32) as u16 % TUMBLING;
        PictureRef::settler(file, SHOTS, picture)
    })
}
