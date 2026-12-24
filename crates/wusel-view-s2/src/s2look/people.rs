// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Settlers, donkeys and boats, walking and at work. All tables by direction
//! are in the order of [`Direction`].

use super::fights::{FIGHTERS, HIT};
use super::*;
use wusel_drawings::folk::{self, BEHIND, Beast, Part as Layer, Trade};
use wusel_drawings::sheet::Cut;
use wusel_formats_s2::content::Job;

/// The step of a walking figure that looks like standing.
const STANDING: usize = 2;

/// The basket's place while the donkey walks, by direction and step.
#[rustfmt::skip]
const DONKEY_GOOD: [[[i8; 2]; 8]; 6] = [
    [[-1, -8], [-2, -7], [-3, -7], [-2, -8], [-1, -8], [0, -7], [1, -7], [0, -8]],
    [[-3, -7], [-2, -6], [-1, -6], [-1, -7], [-2, -7], [-3, -6], [-4, -6], [-3, -7]],
    [[-3, -10], [-3, -9], [-3, -9], [-2, -10], [-1, -10], [-1, -10], [-1, -9], [-1, -10]],
    [[0, -13], [0, -12], [0, -12], [1, -13], [2, -13], [2, -12], [2, -12], [1, -13]],
    [[3, -12], [3, -11], [3, -11], [3, -12], [4, -12], [5, -11], [5, -11], [5, -12]],
    [[2, -9], [1, -8], [0, -7], [1, -8], [2, -9], [3, -8], [4, -8], [3, -9]],
];

const BOAT_GOOD: [[i8; 2]; 6] = [[-8, -5], [-7, -7], [6, -7], [11, -4], [11, 0], [-7, -1]];

/// What a bored carrier does, 3 game steps per picture.
const IDLE_THIN: [&[u16]; 5] = [
    &[1745, 1746, 1747, 1748, 1749, 1750, 1751, 1748, 1748, 1747, 1746],
    &[1752, 1753, 1754, 1755, 1756, 1757, 1758, 1754, 1753, 1752],
    &[
        1759, 1760, 1761, 1762, 1763, 1763, 1763, 1765, 1763, 1763, 1763, 1765, 1763, 1762, 1765,
        1763, 1764, 1764, 1763, 1763, 1763, 1765, 1765, 1765, 1763, 1763, 1763, 1765, 1763, 1763,
        1763, 1765, 1765, 1764, 1761,
    ],
    &[1752, 1753, 1754, 1755, 1756, 1757, 1758, 1754, 1753, 1752],
    &[
        1752, 1770, 1771, 1772, 1773, 1772, 1773, 1772, 1773, 1772, 1773, 1771, 1771, 1773, 1771,
        1771, 1771, 1771, 1770, 1752,
    ],
];
const IDLE_FAT: [&[u16]; 4] = [
    &[1726, 1727, 1728, 1729, 1730, 1730, 1729, 1728, 1727],
    &[1731, 1732, 1733, 1734, 1734, 1735, 1736, 1737, 1737, 1736, 1736, 1737],
    &[1738, 1739, 1740, 1739, 1738, 1739, 1740, 1739, 1741, 1742, 1743, 1744],
    &[1726, 1766, 1767, 1768, 1769, 1768, 1769, 1768, 1769, 1766, 1767, 1766, 1726],
];

const SHIPWRIGHT: [u16; 42] = [
    299, 300, 301, 302, 299, 300, 301, 302, 299, 300, 301, 302, 303, 303, 304, 304, 305, 305, 306,
    306, 307, 307, 299, 300, 301, 302, 299, 300, 301, 302, 308, 309, 310, 311, 312, 313, 308, 309,
    310, 311, 312, 313,
];

/// Overlay set in the bob of professions for a worker who carries what he
/// made. Everybody else uses the carriers' sets.
fn carrying_set(job: Job, good: Good) -> Option<usize> {
    Some(match (job, good) {
        (Job::Baker, Good::Bread) => 76,
        (Job::Brewer, Good::Beer) => 54,
        (Job::Butcher, Good::Meat) => 74,
        (Job::Carpenter, Good::Boards) => 62,
        (Job::Farmer, Good::Grain) => 71,
        (Job::Fisher, Good::Fish) => 70,
        (Job::Hunter, Good::Meat) => 89,
        (Job::IronFounder, Good::Iron) => 69,
        (Job::Miller, Good::Flour) => 75,
        (Job::Minter, Good::Coins) => 64,
        (Job::PigBreeder, Good::Ham) => 73,
        (Job::Shipwright, Good::Boat) => 90,
        // On the way to the ship's hull.
        (Job::Shipwright, Good::Boards) => 92,
        (Job::Stonemason, Good::Stones) => 63,
        (Job::Woodcutter, Good::Wood) => 61,
        (Job::Armorer, Good::Sword) => 56,
        (Job::Armorer, Good::ShieldRomans) => 57,
        (Job::Armorer, Good::ShieldJapanese) => 58,
        (Job::Armorer, Good::ShieldVikings) => 59,
        (Job::Armorer, Good::ShieldAfricans) => 60,
        (Job::Miner, Good::Gold) => 65,
        (Job::Miner, Good::IronOre) => 66,
        (Job::Miner, Good::Coal) => 67,
        (Job::Miner, Good::Stones) => 68,
        (Job::Metalworker, Good::Tongs) => 78,
        (Job::Metalworker, Good::Hammer) => 79,
        (Job::Metalworker, Good::Axe) => 80,
        (Job::Metalworker, Good::PickAxe) => 81,
        (Job::Metalworker, Good::Shovel) => 82,
        (Job::Metalworker, Good::Crucible) => 83,
        (Job::Metalworker, Good::RodAndLine) => 84,
        (Job::Metalworker, Good::Scythe) => 85,
        (Job::Metalworker, Good::Bow) => 86,
        (Job::Metalworker, Good::Cleaver) => 87,
        (Job::Metalworker, Good::RollingPin) => 88,
        (Job::Metalworker, Good::Saw) => 91,
        _ => return None,
    })
}

fn person(out: &mut Parts, picture: PictureId, dir: Direction, step: usize, x: f32, y: f32) {
    out.shadow(map(content::map::figure_shadow(dir, step))).at(x, y);
    out.push(picture).at(x, y);
}

/// Somebody of a profession with empty hands (but his tool).
pub(super) fn walker(
    out: &mut Parts,
    job: Job,
    nation: Nation,
    dir: Direction,
    step: usize,
    x: f32,
    y: f32,
) {
    let (set, fat) = job.bob_set(nation);
    person(out, figure(JOB, set, fat, dir, step), dir, step, x, y);
}

pub(super) fn carrier(
    out: &mut Parts,
    good: Option<Good>,
    fat: bool,
    dir: Direction,
    step: usize,
    x: f32,
    y: f32,
) {
    let picture = match good {
        Some(good) if !Good::EXTRA.contains(&good) => {
            figure(CARRIER, good.carrier_set(), fat, dir, step)
        }
        _ => figure(JOB, 0, fat, dir, step),
    };
    person(out, picture, dir, step, x, y);
    shoulder(out, good, dir, step, x, y);
}

/// The game has nobody who carries a good of the addons: it lies on his shoulder.
fn shoulder(out: &mut Parts, good: Option<Good>, dir: Direction, step: usize, x: f32, y: f32) {
    if let Some(good) = good.filter(|g| Good::EXTRA.contains(g)) {
        let [dx, dy] = on_shoulder(dir, step);
        ware(out, good, extra::Place::Donkey, x + dx, y + dy);
    }
}

fn on_shoulder(dir: Direction, step: usize) -> [f32; 2] {
    const PLACE: [[f32; 2]; 6] =
        [[-1.0, -15.0], [-3.0, -14.0], [3.0, -14.0], [1.0, -15.0], [3.0, -15.0], [-3.0, -15.0]];
    let [x, y] = PLACE[dir as usize];
    [x, if matches!(step % 4, 1 | 2) { y + 1.0 } else { y }]
}

/// Among the numbers of the trades, where the pack animals begin.
const BEASTS: usize = 64;

/// `row`: of the sheet.
fn clothes_id(who: usize, layer: usize, row: usize, step: usize) -> PictureId {
    id(OWN_FOLK, who << 8 | layer << 7 | row << 3 | step)
}

/// `None`: there is nothing to see on this side of him.
pub(super) fn clothes_image(number: usize) -> Option<Image> {
    let (who, row, step) = (number >> 8, number >> 3 & 15, number & 7);
    let sheet = match who.checked_sub(BEASTS) {
        Some(beast) => Beast::ALL.get(beast)?.sheet(),
        None => Trade::ALL.get(who)?.sheet([Layer::Dress, Layer::Tool][number >> 7 & 1]),
    };
    drawn(sheet.frame(row, step).body)
}

fn drawn(cut: Cut) -> Option<Image> {
    let p = cut.pixels;
    (p.width > 0).then_some(Image { width: p.width, height: p.height, origin: cut.origin, rgba: p.rgba, player: None })
}

/// What lies behind somebody at work, the game's own picture of him, and what lies over that.
const BACK: usize = 0;
const BODY: usize = 1;
const FRONT: usize = 2;

const MIRRORED: usize = 1 << 16;

/// `layer`: one of the three.
fn busy_id(work: u8, step: u8, mirrored: bool, layer: usize) -> PictureId {
    let side = if mirrored { MIRRORED } else { 0 };
    id(OWN_WORK, side | usize::from(work) << 8 | usize::from(step) << 2 | layer)
}

/// `game`: a picture of the game's people at work.
pub(super) fn busy_image(number: usize, game: impl Fn(usize) -> Option<Image>) -> Option<Image> {
    let step = folk::Work::all().get(number >> 8 & 255)?.step(number >> 2 & 63);
    let image = match number & 3 {
        BACK => drawn(step.behind)?,
        FRONT => drawn(step.over)?,
        _ => {
            let mut body = game(usize::from(step.picture))?;
            let (width, [x, y]) = (body.width.max(1) as usize, body.origin);
            let gone = |n: usize| step.gone.covers((n % width) as i32 - x, (n / width) as i32 - y);
            for pixels in [Some(&mut body.rgba), body.player.as_mut()].into_iter().flatten() {
                pixels.chunks_exact_mut(4).enumerate().filter(|(n, _)| gone(*n)).for_each(|(_, p)| p.fill(0));
            }
            body
        }
    };
    Some(if number & MIRRORED != 0 { mirror(image) } else { image })
}

fn mirror(mut image: Image) -> Image {
    let width = image.width.max(1) as usize;
    for pixels in [Some(&mut image.rgba), image.player.as_mut()].into_iter().flatten() {
        for row in pixels.chunks_exact_mut(width * 4) {
            let (pixels, _) = row.as_chunks_mut::<4>();
            pixels.reverse();
        }
    }
    image.origin[0] = image.width as i32 - image.origin[0];
    image
}

/// Somebody at work with what he wears and holds. He looks the same way always, as all who work
/// in the land in this game, or the other way if what he works at is there.
fn busy(work: u8, step: u8, mirrored: bool, out: &mut Parts) {
    let Some(does) = folk::Work::all().get(usize::from(work)) else { return };
    // Whoever stands on the road in the game has his shadow in a picture of its own.
    if does.pictures.iter().any(|p| IDLE_THIN[1].contains(p)) {
        out.shadow(map(content::map::figure_shadow(Direction::East, 0)));
    }
    for layer in [BACK, BODY, FRONT] {
        out.push(busy_id(work, step, mirrored, layer));
    }
}

/// The plain helper in the player's colour, with what he wears and carries behind and before him.
fn dressed(out: &mut Parts, trade: Trade, tool: bool, good: Option<Good>, dir: Direction, step: usize) {
    let layer = |out: &mut Parts, layer: Layer, behind: usize| {
        out.push(clothes_id(trade as usize, layer as usize, behind + dir as usize, step));
    };
    if tool {
        layer(out, Layer::Tool, BEHIND);
    }
    layer(out, Layer::Dress, BEHIND);
    carrier(out, good, false, dir, step, 0.0, 0.0);
    layer(out, Layer::Dress, 0);
    if tool {
        layer(out, Layer::Tool, 0);
    }
}

pub(super) fn settler(what: &SettlerInfo, out: &mut Parts) {
    if let Some(Clothes::Busy { work, step, mirrored }) = what.clothes {
        return busy(work, step, mirrored, out);
    }
    let dir = what.direction;
    let step = match what.pose {
        Pose::Walk { cycle } => (cycle.rem_euclid(1.0) * 8.0) as usize % 8,
        Pose::Idle { number, progress } => {
            let fat = matches!(what.person, Person::Carrier { fat: true });
            return idle(fat, number, progress, out);
        }
        Pose::Work(action, progress) => return working(what, action, progress, out),
        Pose::Fight { left, act, progress } => return fighting(what, left, act, progress, out),
        Pose::Stand => STANDING,
    };
    walking(what, dir, step, out);
    if let Some(load) = what.load {
        let [x, y] = match (what.clothes, what.person) {
            (Some(Clothes::Beast(beast)), _) => beast.load(dir as usize, step).map(|v| v as f32),
            (None, Person::Donkey) => DONKEY_GOOD[dir as usize][step].map(|v| v as f32),
            (None, Person::Boat) => BOAT_GOOD[dir as usize].map(|v| v as f32),
            _ => on_shoulder(dir, step),
        };
        out.push(ware_id(load, wares::Place::Basket)).at(x, y);
    }
}

/// Also whoever stands.
fn walking(what: &SettlerInfo, dir: Direction, step: usize, out: &mut Parts) {
    match what.clothes {
        Some(Clothes::Trade { trade, tool }) => return dressed(out, trade, tool, what.carrying, dir, step),
        Some(Clothes::Beast(beast)) => {
            // (the donkey's shadow fits them all)
            if let Some(shadow) = content::map::donkey(dir, step).shadow {
                out.shadow(map(shadow));
            }
            out.push(clothes_id(BEASTS + beast as usize, 0, dir as usize, step));
            if let Some(good) = what.carrying {
                let [x, y] = beast.load(dir as usize, step);
                ware(out, good, extra::Place::Donkey, x as f32, y as f32);
            }
            return;
        }
        Some(Clothes::Busy { .. }) | None => {}
    }
    match (what.person, what.carrying) {
        (Person::Donkey, good) => {
            sprite(out, MAP, content::map::donkey(dir, step), 0.0, 0.0);
            if let Some(good) = good {
                let [x, y] = DONKEY_GOOD[dir as usize][step];
                ware(out, good, extra::Place::Donkey, x as f32, y as f32);
            }
        }
        (Person::Boat, good) => {
            out.shadow(map(2048 + dir as usize % 3));
            out.push(id(BOAT, dir as usize * 8 + step));
            if let Some(good) = good {
                let [x, y] = BOAT_GOOD[dir as usize];
                ware(out, good, extra::Place::Donkey, x as f32, y as f32);
            }
        }
        (Person::Carrier { fat }, good) => carrier(out, good, fat, dir, step, 0.0, 0.0),
        (Person::Worker(Job::Helper), good) => carrier(out, good, false, dir, step, 0.0, 0.0),
        (Person::Worker(job), None) => walker(out, job, what.nation, dir, step, 0.0, 0.0),
        (Person::Worker(job), Some(good)) => {
            let (_, fat) = job.bob_set(what.nation);
            if Good::EXTRA.contains(&good) {
                walker(out, job, what.nation, dir, step, 0.0, 0.0);
                return shoulder(out, Some(good), dir, step, 0.0, 0.0);
            }
            match carrying_set(job, good) {
                Some(set) => person(out, figure(JOB, set, fat, dir, step), dir, step, 0.0, 0.0),
                None => carrier(out, Some(good), fat, dir, step, 0.0, 0.0),
            }
        }
    }
}

fn idle(fat: bool, number: u32, progress: Progress, out: &mut Parts) {
    let all: &[&[u16]] = if fat { &IDLE_FAT } else { &IDLE_THIN };
    let frames = all[number as usize % all.len()];
    let frame = (progress.done as usize / 150).min(frames.len() - 1);
    out.shadow(map(content::map::figure_shadow(Direction::East, 0)));
    out.push(work(frames[frame] as usize));
}

fn working(what: &SettlerInfo, action: Work, progress: Progress, out: &mut Parts) {
    let (nation, dir) = (what.nation, what.direction as usize);
    let mut shadow = false;
    let picture = match action {
        Work::Chop => {
            let n = progress.step(118) as usize;
            // Steps to the left of the tree and back.
            match n {
                0..10 => {
                    let x = -(n as f32);
                    return walker(out, Job::Woodcutter, nation, Direction::West, n, x, 0.0);
                }
                10..105 => {
                    let picture = if n < 82 { 24 + (n - 10) % 8 } else { 24 };
                    out.push(work(picture)).at(-9.0, 0.0);
                    return;
                }
                105..115 => {
                    let step = n - 105;
                    let x = step as f32 - 9.0;
                    return walker(out, Job::Woodcutter, nation, Direction::East, step, x, 0.0);
                }
                _ => return walker(out, Job::Woodcutter, nation, Direction::East, 1, 0.0, 0.0),
            }
        }
        Work::Quarry => 40 + progress.step(64) as usize % 8,
        Work::Plant => 48 + progress.step(36) as usize,
        Work::Sow => 132 + progress.step(88) as usize % 8,
        Work::Harvest => 140 + progress.step(88) as usize % 8,
        Work::Fish { caught } => {
            shadow = true;
            let n = progress.step(232) as usize;
            let cast = if dir < 3 { 108 + dir * 8 } else { 1566 + (dir - 3) * 8 };
            match n {
                0..16 => cast + n / 2,
                16..216 => 1590 + dir * 8 + n % 8,
                _ if caught => 1638 + dir * 8 + (n - 216) / 2,
                _ => cast + 7 - (n - 216) / 2,
            }
        }
        Work::Shoot => {
            shadow = true;
            match dir {
                0 => 219 + progress.step(13) as usize,
                _ => 1686 + (dir + 5) % 6 * 8 + progress.step(8) as usize,
            }
        }
        Work::Gut => match progress.step(45) as usize {
            n @ 0..4 => 232 + n,
            n @ 4..36 => 236 + (n - 4) % 8,
            n => 244 + n - 36,
        },
        Work::Dig => match progress.step(84) as usize {
            n @ 0..6 => 324 + n,
            n @ 6..16 => 314 + n - 6,
            n @ 16..28 => 324 + (n - 16) % 6,
            n @ 28..38 => 314 + n - 28,
            n @ 38..50 => 324 + (n - 38) % 6,
            n @ 50..60 => 314 + n - 50,
            n => 324 + (n - 60) % 6,
        },
        Work::Cheer => match progress.step(16) as usize {
            n @ 0..7 => 357 + n,
            n => 361 + [1, 0, 1, 2, 1, 0, 1, 2, 1][(n - 7).min(8)],
        },
        Work::Level => {
            #[rustfmt::skip]
            const TURN: [u16; 21] = [
                273, 273, 273, 273, 273, 274, 274, 275, 276, 276, 276, 276, 276, 276, 276, 276, 276,
                276, 277, 277, 278,
            ];
            match progress.step(69) as usize {
                n @ 0..20 => 253 + n,
                n @ 20..41 => TURN[n - 20] as usize,
                n @ 41..55 => 253 + n - 41,
                n => 253 + n - 55,
            }
        }
        Work::Build { side } => {
            let n = progress.step(28) as usize;
            match side {
                0 => 287 + n / 2 % 4,
                _ if (12..20).contains(&n) => 283 + n % 4,
                ..0 => 353 + n % 4,
                _ => 279 + n % 4,
            }
        }
        Work::BuildShip => SHIPWRIGHT[progress.step(42) as usize] as usize,
    };
    if shadow {
        out.shadow(map(content::map::figure_shadow(what.direction, 0)));
    }
    out.push(work(picture));
}

/// The frame in which a hit by a soldier of each rank shows.
const HIT_MOMENT: [u32; 5] = [4, 4, 4, 4, 6];

fn fighting(what: &SettlerInfo, left: bool, act: Fight, progress: Progress, out: &mut Parts) {
    let rank = match what.person {
        Person::Worker(job) => (job as usize).saturating_sub(Job::Private as usize).min(4),
        _ => 0,
    };
    let (nation, side) = (what.nation as usize, !left as usize);
    let fighter = &FIGHTERS[nation][rank][side];
    let away = if left { -1.0 } else { 1.0 };
    let frame = progress.step(8);
    let picture = match act {
        Fight::StepApart => {
            let job = [
                Job::Private,
                Job::PrivateFirstClass,
                Job::Sergeant,
                Job::Officer,
                Job::General,
            ][rank];
            let dir = if left { Direction::West } else { Direction::East };
            let x = away * progress.step(12) as f32;
            return walker(out, job, what.nation, dir, frame as usize, x, 0.0);
        }
        Fight::Attack => fighter.attack[frame as usize],
        Fight::Parry(how) => fighter.parry[how.min(2) as usize][frame as usize],
        Fight::Hit { by } => {
            // A white flash at the moment of the blow.
            if frame == HIT_MOMENT[by.min(4) as usize] {
                HIT[nation][rank] + side as u16
            } else {
                fighter.parry[0][0]
            }
        }
        Fight::Die => match progress.step(16) {
            0..4 => fighter.parry[0][0],
            n => {
                out.push(work(903 + n as usize - 4)).at(away * 12.0, 0.0);
                return;
            }
        },
    };
    out.push(work(picture as usize));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pictures(what: SettlerInfo) -> Vec<(u64, bool)> {
        let mut out = Parts::default();
        settler(&what, &mut out);
        out.list.iter().map(|p| (p.picture.0, p.shadow)).collect()
    }

    /// Every action, in every moment, has a picture; numbers from the ends of
    /// the actions.
    #[test]
    fn work_from_start_to_end() {
        let mut what = SettlerInfo {
            person: Person::Worker(Job::Hunter),
            nation: Nation::Romans,
            carrying: None,
            direction: Direction::East,
            pose: Pose::Stand,
            armored: false,
            clothes: None,
            load: None,
        };
        let at = |what: &mut SettlerInfo, action, done| {
            what.pose = Pose::Work(action, Progress::new(done, 1000));
            pictures(*what).last().unwrap().0 as u32
        };
        assert_eq!(at(&mut what, Work::Shoot, 0), 219);
        assert_eq!(at(&mut what, Work::Shoot, 999), 231);
        assert_eq!(at(&mut what, Work::Dig, 1000), 324 + 5);
        assert_eq!(at(&mut what, Work::Cheer, 1000), 362);
        assert_eq!(at(&mut what, Work::Level, 1000), 266);
        assert_eq!(at(&mut what, Work::Gut, 1000), 252);
        what.direction = Direction::SouthEast;
        assert_eq!(at(&mut what, Work::Shoot, 0), 1686);
        what.direction = Direction::NorthEast;
        assert_eq!(at(&mut what, Work::Fish { caught: true }, 1000), 1638 + 47);
        assert_eq!(at(&mut what, Work::Fish { caught: false }, 1000), 1566 + 16);
        for action in [Work::Chop, Work::Quarry, Work::Plant, Work::Sow, Work::BuildShip] {
            for done in 0..=1000 {
                at(&mut what, action, done);
            }
        }
    }

    #[test]
    fn carrying() {
        let mut what = SettlerInfo {
            person: Person::Worker(Job::Baker),
            nation: Nation::Vikings,
            carrying: Some(Good::Bread),
            direction: Direction::SouthWest,
            pose: Pose::Walk { cycle: 1.5 },
            armored: false,
            clothes: None,
            load: None,
        };
        let shadow = (900 + 2 * 8 + 4, true);
        assert_eq!(
            pictures(what),
            [shadow, ((JOB as u64) << 32 | 76 << 7 | 1 << 6 | 2 << 3 | 4, false)]
        );
        // The well's worker has no set of his own.
        what.person = Person::Worker(Job::Helper);
        what.carrying = Some(Good::Water);
        assert_eq!(
            pictures(what),
            [shadow, ((CARRIER as u64) << 32 | 11 << 7 | 2 << 3 | 4, false)]
        );
        what.person = Person::Donkey;
        assert_eq!(pictures(what).len(), 3);
    }

    /// Everybody whom we have drawn is there from all sides, with a shadow; the tool only while
    /// the hands are free, and at work he is one of the game's.
    #[test]
    fn clothes_of_our_own() {
        let mut what = SettlerInfo {
            person: Person::Worker(Job::Planer),
            nation: Nation::Romans,
            carrying: None,
            direction: Direction::East,
            pose: Pose::Stand,
            armored: false,
            clothes: None,
            load: None,
        };
        let ours = |what| pictures(what).into_iter().filter(|(p, _)| p >> 32 == OWN_FOLK.into()).map(|(p, _)| p as u32 as usize);
        for (direction, step) in Direction::ALL.into_iter().flat_map(|d| (0..8).map(move |s| (d, s))) {
            what.direction = direction;
            what.pose = Pose::Walk { cycle: step as f32 / 8.0 };
            for trade in Trade::ALL {
                for tool in [true, false] {
                    what.clothes = Some(Clothes::Trade { trade, tool });
                    assert_eq!(ours(what).count(), if tool { 4 } else { 2 });
                    assert!(ours(what).any(|p| clothes_image(p).is_some()), "{trade:?} {direction:?} {step}");
                    assert_eq!(pictures(what).iter().filter(|p| p.1).count(), 1);
                }
            }
            for beast in Beast::ALL {
                what.clothes = Some(Clothes::Beast(beast));
                assert!(ours(what).all(|p| clothes_image(p).is_some()));
                assert_eq!(pictures(what).len(), 2);
            }
        }
        what.clothes = Some(Clothes::Trade { trade: Trade::ClayDigger, tool: true });
        what.pose = Pose::Work(Work::Level, Progress::new(1, 2));
        assert_eq!(ours(what).count(), 0);
    }

    /// At our works he is one of the game's people between two layers of ours, whatever his pose;
    /// what is gone from the game's picture is gone from the player's colour, too.
    #[test]
    fn works_of_our_own() {
        let mut what = SettlerInfo {
            person: Person::Worker(Job::Farmer),
            nation: Nation::Romans,
            carrying: None,
            direction: Direction::East,
            pose: Pose::Work(Work::Sow, Progress::new(1, 2)),
            armored: false,
            clothes: None,
            load: None,
        };
        let square = |_| Some(Image { width: 40, height: 40, origin: [20, 35], rgba: vec![255; 6400], player: Some(vec![255; 6400]) });
        for (n, does) in folk::Work::all().iter().enumerate() {
            let digs = does.pictures[0] < 300;
            for (step, mirrored) in (0..does.pictures.len()).flat_map(|n| [(n as u8, false), (n as u8, true)]) {
                let does = format!("{} {step}", does.animation);
                what.clothes = Some(Clothes::Busy { work: n as u8, step, mirrored });
                let all = pictures(what);
                assert_eq!(all.iter().filter(|p| p.1).count(), usize::from(!digs), "{does}");
                let ours: Vec<u64> = all.iter().filter(|p| !p.1).map(|p| p.0).collect();
                assert_eq!(ours, [BACK, BODY, FRONT].map(|layer| busy_id(n as u8, step, mirrored, layer).0));
                assert!(busy_image(ours[2] as u32 as usize, square).is_some());
                let body = busy_image(ours[1] as u32 as usize, square).unwrap();
                let there = |p: &[u8]| p.chunks_exact(4).filter(|p| p[3] > 0).count();
                assert_eq!(there(&body.rgba) < 1600, digs, "{does}");
                assert_eq!(there(&body.rgba), there(body.player.as_ref().unwrap()));
            }
        }
        // (a point at the left of his foot is as far to the right of it in the mirror)
        let point = Image { width: 5, height: 1, origin: [4, 1], rgba: (0..20).collect(), player: None };
        let turned = mirror(point);
        assert_eq!((turned.origin, &turned.rgba[16..]), ([1, 1], &[0, 1, 2, 3][..]));
        what.clothes = Some(Clothes::Busy { work: 255, step: 0, mirrored: false });
        assert!(pictures(what).is_empty());
    }

    /// Whoever carries a ware that we have drawn has it once, over everything else.
    #[test]
    fn wares_of_our_own() {
        let mut what = SettlerInfo {
            person: Person::Donkey,
            nation: Nation::Romans,
            carrying: None,
            direction: Direction::East,
            pose: Pose::Stand,
            armored: false,
            clothes: None,
            load: None,
        };
        let dress = Clothes::Trade { trade: Trade::Weaver, tool: false };
        for ware in Ware::all() {
            for place in [wares::Place::Window, wares::Place::Flag, wares::Place::Basket] {
                assert!(ware_image(ware_id(ware, place).0 as u32 as usize).is_some(), "{} {place:?}", ware.name());
            }
            for clothes in [None, Some(dress), Some(Clothes::Beast(Beast::Ox))] {
                for person in [Person::Donkey, Person::Boat, Person::Carrier { fat: true }, Person::Worker(Job::Baker)] {
                    (what.person, what.clothes, what.load) = (person, clothes, None);
                    let without = pictures(what);
                    what.load = Some(ware);
                    let with = pictures(what);
                    assert_eq!(with.split_last(), Some((&(ware_id(ware, wares::Place::Basket).0, false), &without[..])));
                }
            }
        }
    }
}
