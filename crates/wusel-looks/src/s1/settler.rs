// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers. The archive has complete choreographies for every work: the way to the tree and
//! back, the blows of a fight. They are as long as the first game's work took; here the middle
//! is left out or repeated until they last as long as the work does.

use super::{S1Look, id, same};
use crate::look::*;
use wusel_formats_s1::Archive;
use wusel_formats_s1::animation::Phase;
use wusel_formats_s1::content::{SETTLER_SHADOW, effect};
use wusel_formats_s1::settler::{self, look};
use wusel_formats_s2::content::Job;

/// Entries of the arms, whose pictures say where the head goes.
const ARMS: std::ops::Range<usize> = 1850..2500;
/// Milliseconds of a picture in the choreographies: everybody works faster than in the first
/// game.
const PICTURE: u32 = 60;
/// Half of the distance between two who fight.
const APART: f32 = 6.0;

pub fn heads(archive: &Archive) -> Vec<(i8, i8)> {
    let head = |entry: usize| match archive.entry(entry) {
        Some(data) if !data.is_empty() => archive.picture(entry).map_or((0, 0), |p| p.head),
        _ => (0, 0),
    };
    ARMS.map(head).collect()
}

/// Numbers of animations.
mod act {
    pub const DIG: [usize; 2] = [87, 88];
    pub const FELL: usize = 116;
    pub const PLANT: usize = 121;
    pub const CUT_STONE: usize = 123;
    /// To the left and to the right.
    pub const FISH: [usize; 2] = [131, 132];
    pub const PULL_IN: [usize; 2] = [133, 134];
    pub const SOW: usize = 135;
    pub const MOW: usize = 136;
    pub const SEARCH: usize = 141;
    pub const JUMP: usize = 142;
    /// Ten for the one on the left, ten for the other.
    pub const FIGHT: [usize; 2] = [147, 157];
    pub const DIE: [usize; 2] = [169, 174];
}

impl S1Look {
    pub(super) fn draw_settler(
        &self,
        what: &SettlerInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let good = what.carrying.map(|g| same::good(g).ok_or(())).transpose().ok()?;
        let job = match what.person {
            Person::Carrier { .. } => Job::Helper,
            Person::Worker(job) => job,
            Person::Boat => {
                let look = good.map_or(look::SAILOR_IN_BOAT, settler::sailor_with);
                let step = match what.pose {
                    Pose::Walk { cycle } => step(cycle),
                    _ => 3,
                };
                return self.figure(look, what.direction as u8 * 8 + step, [0.0; 2], out);
            }
            Person::Donkey => return None,
        };
        let outfit = same::outfit(job)?;
        let walks = match good {
            None => outfit.walks,
            Some(good) => {
                same::with_own_good(job, good).unwrap_or_else(|| settler::carrier_with(good))
            }
        };
        let direction = what.direction as u8 * 8;
        match what.pose {
            Pose::Stand => self.figure(walks, direction, [0.0; 2], out),
            Pose::Walk { cycle } => self.figure(walks, direction + step(cycle), [0.0; 2], out),
            Pose::Idle { number, progress } => {
                // Looks round, or scratches his head.
                let frame = match number % 2 {
                    0 => [0, 1, 2, 3, 4, 5, 4, 3, 2, 1][progress.step(10) as usize],
                    _ => [6, 7, 8, 9][(progress.done / 150 % 4) as usize],
                };
                self.figure(look::IDLE_CARRIER, frame, [0.0; 2], out)
            }
            Pose::Work(work, progress) => self.work(outfit, work, progress, what.direction, out),
            Pose::Fight { left, act, progress } => {
                self.fight(same::rank(job)?, left, act, progress, at, out)
            }
        }
    }

    /// The parts of a settler. The feet are at `x`, `y`.
    fn figure(&self, look: settler::Look, frame: u8, [x, y]: [f32; 2], out: &mut Parts) -> Option<()> {
        let parts = settler::parts(look, frame)?;
        out.shadow(id(SETTLER_SHADOW)).at(x, y);
        out.push(id(parts.body)).at(x, y);
        out.push(id(parts.arms)).at(x, y);
        if let Some(head) = parts.head {
            let (dx, dy) = self.heads.get(parts.arms - ARMS.start).copied().unwrap_or_default();
            out.push(id(head)).at(x + dx as f32, y + dy as f32);
        }
        Some(())
    }

    /// The part of an animation that is due, stretched in the middle.
    fn phase(&self, animation: usize, progress: Progress) -> Option<Phase> {
        // Stored backwards: the counter runs down.
        let all = self.animations.sequences.get(animation)?;
        let count = all.len();
        let wanted = (progress.length / PICTURE).max(1) as usize;
        let now = ((progress.done / PICTURE) as usize).min(wanted - 1);
        let half = count / 2;
        let from_start = if now < half.min(wanted / 2) {
            now
        } else if wanted - now <= half {
            count - (wanted - now)
        } else {
            // Longer than the animation: the eight pictures before the middle once more.
            half.saturating_sub(8) + (now - half) % 8.min(half.max(1))
        };
        all.get(count.checked_sub(1 + from_start)?).copied()
    }

    fn work(
        &self,
        outfit: same::Outfit,
        work: Work,
        progress: Progress,
        direction: Direction,
        out: &mut Parts,
    ) -> Option<()> {
        // Everybody looks to one of two sides here.
        let right = matches!(
            direction,
            Direction::East | Direction::SouthEast | Direction::NorthEast
        ) as usize;
        let mut works = outfit.works;
        let phase = match work {
            Work::Chop => {
                // Goes to the tree, chops, and watches it fall.
                let chopping = progress.length * 7 / 10;
                if progress.done >= chopping {
                    let back = Progress::new(progress.done - chopping, progress.length - chopping);
                    let x = -10.0 * ((1.0 - back.fraction()) / 0.4).min(1.0);
                    let frame = if x > -10.0 { step(-x / 10.0) } else { 0 };
                    return self.figure(outfit.walks, frame, [x, 0.0], out);
                }
                self.phase(act::FELL, Progress::new(progress.done, chopping))?
            }
            Work::Quarry => self.phase(act::CUT_STONE, progress)?,
            Work::Plant => self.phase(act::PLANT, progress)?,
            Work::Sow => {
                works = look::FARMER_SOWS;
                self.phase(act::SOW, progress)?
            }
            Work::Harvest => self.phase(act::MOW, progress)?,
            Work::Fish { caught } => {
                let pulls = progress.length * 8 / 10;
                if progress.done < pulls {
                    self.phase(act::FISH[right], Progress::new(progress.done, pulls))?
                } else {
                    if caught {
                        works = look::FISHER_CATCH;
                    }
                    let rest = Progress::new(progress.done - pulls, progress.length - pulls);
                    self.phase(act::PULL_IN[right], rest)?
                }
            }
            Work::Dig => self.phase(act::SEARCH, progress)?,
            Work::Cheer => {
                let all = &self.animations.sequences[act::JUMP];
                all[all.len() - 1 - (progress.done / PICTURE) as usize % all.len()]
            }
            Work::Level => self.phase(act::DIG[right], progress)?,
            Work::Build { side } => {
                // Only the blows: the view leads him from place to place.
                let first = if side < 0 { 0x80 } else { 0x88 };
                let frame = first + (progress.done / PICTURE % 8) as u8;
                return self.figure(works, frame, [0.0; 2], out);
            }
            Work::BuildShip => {
                let frame = 0x80 + (progress.done / PICTURE % 8) as u8;
                return self.figure(works, frame, [0.0; 2], out);
            }
            Work::Shoot | Work::Gut => return None,
        };
        let look = if phase.frame < 0x80 { outfit.walks } else { works };
        self.figure(look, phase.frame, [phase.x as f32, phase.y as f32], out)
    }

    fn fight(
        &self,
        rank: usize,
        left: bool,
        what: Fight,
        progress: Progress,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let side = !left as usize;
        let place = [if left { -APART } else { APART }, 0.0];
        let look = [look::KNIGHT_ATTACKS, look::KNIGHT_DEFENDS][side][rank];
        let ready = [0x80, 0xc0][side];
        match what {
            Fight::StepApart => {
                let x = place[0] * progress.fraction();
                let to = if left { Direction::West } else { Direction::East };
                let frame = to as u8 * 8 + step(progress.fraction());
                self.figure(look::KNIGHT[rank], frame, [x, 0.0], out)
            }
            Fight::Attack | Fight::Parry(_) => {
                // The archive has ten bouts, each with a part for both: they began together.
                let began = at.time.wrapping_sub(progress.done) / 50;
                let bout = began.wrapping_mul(0x9e37_79b1).rotate_left(7) as usize % 10;
                let all = &self.animations.sequences[act::FIGHT[side] + bout];
                let phase = all[all.len() - 1 - progress.step(all.len() as u32) as usize];
                self.figure(look, phase.frame, place, out)?;
                let flash = progress.step(8);
                if left && bout < 8 && (4..7).contains(&flash) {
                    out.push(id(effect::FIGHT + flash as usize - 4)).at(0.0, -12.0);
                }
                Some(())
            }
            Fight::Hit { .. } => self.figure(look, ready, place, out),
            Fight::Die => {
                let all = &self.animations.sequences[act::DIE[side]];
                let phase = all[all.len() - 1 - progress.step(all.len() as u32) as usize];
                self.figure(look::KNIGHT_DIES, phase.frame, place, out)
            }
        }
    }
}

/// Eight pictures make a cycle.
fn step(cycle: f32) -> u8 {
    (cycle.max(0.0) * 8.0) as u8 & 7
}
