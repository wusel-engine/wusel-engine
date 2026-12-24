//! Small animals that only live on the screen: butterflies over the flowers, birds over thin
//! woods, seagulls along the coast, fish that jump where fish are, and now and then a dolphin,
//! a shark or something bigger in open water. They take no part in the game, so each player
//! sees others, and they draw from a generator of their own.

use crate::landscape;
use crate::mil_view::{Effect, fx, snd};
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::object;
use wusel_game::rng::Rand16;
use wusel_game::world::{World, flag, ground};

const BUTTERFLY: u16 = 11;
const BIRD: u16 = 14;
const GULL: u16 = 15;
/// Seagulls have a second way to fly.
const GULL_2: u16 = 16;

/// Jobs of the animals in the water (set 8).
const DOLPHIN: u16 = 25;
const MONSTER: u16 = 26;
const SHARK: u16 = 28;
const FISH: u16 = 36;

/// Side of the squares in which they are counted.
const SQUARE: i32 = 16;
/// They fly to one of the twelve cells around at distance two.
const TURNS: usize = 12;
const RING: usize = 7;
/// Screen pixels per tick.
const PACE: f32 = 100.0 / 512.0;
/// The longest animation of an animal in the water, in ticks.
const SWIM_TICKS: u32 = 25;
/// Ticks after which one may be heard again.
const QUIET: u32 = 28;
/// Kinds of resources of a cell: fish, grown trees.
const FISH_KIND: u8 = 0;
const TREE: u8 = 7;

/// One in the air, on its way between two cells.
pub struct Flyer {
    /// Picture: `EFFECT_*` id, the job in the set of effects.
    pub job: u16,
    pub from: Pos,
    pub to: Pos,
    pub start: u32,
    pub ticks: u32,
    /// Which of the 16 directions it looks to.
    pub dir: usize,
    /// Frame its wings had at `start`.
    pub frame: u32,
    turn: usize,
    heard: u32,
}

/// One in the water: it comes up once, where it is.
pub struct Swimmer {
    pub job: u16,
    pub at: Pos,
    pub dir: usize,
    pub start: u32,
}

/// What of a map they live on.
#[derive(Default)]
struct Land {
    cells: (i32, i32),
    flowers: Vec<Pos>,
    /// Squares with a few trees.
    groves: Vec<Pos>,
    coast: Vec<Pos>,
    /// Butterflies, birds, seagulls.
    amounts: [usize; 3],
    /// A fish jumps where more than so many are.
    fish: i32,
}

pub struct Critters {
    /// Cell in the middle of the screen: animals in the water come up near it.
    pub center: Option<Pos>,
    pub flyers: Vec<Flyer>,
    pub swimmers: Vec<Swimmer>,
    land: Land,
    rng: Rand16,
}

impl Default for Critters {
    fn default() -> Self {
        let rng = Rand16::new(Rand16::AMBIENT_SEED);
        Critters { center: None, flyers: Vec::new(), swimmers: Vec::new(), land: Land::default(), rng }
    }
}

fn on_map(w: &World, p: Pos) -> bool {
    p.x >= 0 && p.y >= 0 && p.x < w.w && p.y < w.h
}

fn around(p: Pos, turn: usize) -> Pos {
    let e = &Spiral::get().entries[RING + turn % TURNS];
    p.offset(e.dx as i32, e.dy as i32)
}

/// Whether one of the cells it could fly to from `p` is good, too.
fn goes_on(p: Pos, good: impl Fn(Pos) -> bool) -> bool {
    good(p) && (0..TURNS).any(|t| good(around(p, t)))
}

fn grass(w: &World, p: Pos) -> bool {
    on_map(w, p) && w.ground[w.idx(p)] >> 4 == 1
}

fn bird_ground(w: &World, p: Pos) -> bool {
    on_map(w, p) && !w.flag(p, flag::DARK) && matches!(w.ground[w.idx(p)] >> 4, 1 | 2 | 7)
}

fn open_water(w: &World, p: Pos) -> bool {
    on_map(w, p) && ground::is_water(w.ground[w.idx(p)]) && !w.flag(p, flag::WORK)
}

fn cells(square: Pos) -> impl Iterator<Item = Pos> {
    (0..SQUARE * SQUARE).map(move |i| Pos::new(square.x * SQUARE + i % SQUARE, square.y * SQUARE + i / SQUARE))
}

fn square_of(p: Pos) -> Pos {
    Pos::new(p.x / SQUARE, p.y / SQUARE)
}

impl Land {
    fn of(g: &Game) -> Land {
        let w = &g.world;
        let rules = g.rules();
        let number = |key: &str, default: i32| rules.config.int("ANIMAL_DATA", key, default).max(0);
        let (few, many) = (number("PLAIN_TREES", 1), number("LIGHT_TREES", 4));
        let (across, down) = w.squares(SQUARE);
        let at = |x: i32, y: i32| (y * across + x) as usize;
        let mut l = Land { cells: (w.w, w.h), fish: number("FISH_MIN", 2), ..Default::default() };
        let mut dry = 0;
        // per square: has water, has grass
        let mut kind = vec![(false, false); (across * down) as usize];
        for y in 0..down {
            for x in 0..across {
                let square = Pos::new(x, y);
                let mut trees = 0;
                for c in cells(square).filter(|&c| on_map(w, c)) {
                    let i = w.idx(c);
                    let water = ground::is_water(w.ground[i]);
                    dry += !water as i32;
                    kind[at(x, y)].0 |= water;
                    kind[at(x, y)].1 |= w.ground[i] >> 4 == 1;
                    trees += (w.resource[i] >> 4 == TREE) as i32;
                    let flower = (object::FLOWER1..=object::FLOWER5).contains(&w.deco[i]);
                    if flower && goes_on(c, |c| grass(w, c)) {
                        l.flowers.push(c);
                    }
                }
                if (few..many).contains(&trees) {
                    l.groves.push(square);
                }
            }
        }
        let shore = |x: i32, y: i32| {
            let inside = (0..across).contains(&x) && (0..down).contains(&y);
            inside && kind[at(x, y)] == (true, true)
        };
        for y in 0..down {
            for x in 0..across {
                let near = || wusel_game::grid::DIRS.iter().any(|d| shore(x + d.0, y + d.1));
                if shore(x, y) || (kind[at(x, y)].0 && near()) {
                    l.coast.push(Pos::new(x, y));
                }
            }
        }
        let more = (dry / 25_600).max(1) as usize;
        let amount = |key: &str| number(key, 0) as usize * more;
        l.amounts = [amount("AMOUNT_BUTTERFLY"), amount("AMOUNT_BIRDS"), amount("AMOUNT_SEAGULL")];
        l
    }

    fn gull_water(&self, w: &World, p: Pos) -> bool {
        self.coast.contains(&square_of(p)) && goes_on(p, |c| open_water(w, c))
    }
}

impl Critters {
    /// Another map, or another time in it.
    pub fn clear(&mut self) {
        *self = Critters { center: self.center, ..Default::default() };
    }

    /// After every tick of the game. `smoke` gets what vanished on dark land, `sounds` what
    /// can be heard.
    pub fn on_tick(&mut self, g: &Game, smoke: &mut Vec<Effect>, sounds: &mut Vec<(u16, Pos)>) {
        let (w, now) = (&g.world, g.tick);
        if self.land.cells != (w.w, w.h) {
            self.clear();
            self.land = Land::of(g);
        }
        self.settle(w, now);
        self.swimmers.retain(|s| now < s.start + SWIM_TICKS);
        let mut flyers = std::mem::take(&mut self.flyers);
        flyers.retain_mut(|f| {
            if now < f.start + f.ticks {
                return true;
            }
            if f.job != GULL && f.job != GULL_2 && w.flag(f.to, flag::DARK) {
                smoke.push(Effect { at: f.to, effect: fx::PUFF, start: now });
                sounds.push((snd::PUFF, f.to));
                return false;
            }
            self.fly_on(w, now, f);
            self.sing(g, now, f, sounds);
            true
        });
        self.flyers = flyers;
        if now.is_multiple_of(11) {
            self.come_up(w, now);
        }
        if now.is_multiple_of(3) {
            self.jump(w, now);
        }
    }

    /// New ones, when there are none of a kind.
    fn settle(&mut self, w: &World, now: u32) {
        let gone = |s: &Self, jobs: std::ops::Range<u16>| !s.flyers.iter().any(|f| jobs.contains(&f.job));
        if gone(self, BUTTERFLY..BIRD) {
            for _ in 0..self.land.amounts[0].min(self.land.flowers.len()) {
                let at = self.land.flowers[self.rng.modulo(self.land.flowers.len() as u32) as usize];
                let job = BUTTERFLY + self.rng.modulo(3) as u16;
                self.add(job, at, now);
            }
        }
        if gone(self, BIRD..GULL) && !self.land.groves.is_empty() {
            for _ in 0..self.land.amounts[1] {
                let square = self.land.groves[self.rng.modulo(self.land.groves.len() as u32) as usize];
                if let Some(at) = cells(square).find(|&c| goes_on(c, |c| bird_ground(w, c))) {
                    self.add(BIRD, at, now);
                }
            }
        }
        if gone(self, GULL..GULL_2 + 1) && !self.land.coast.is_empty() {
            for _ in 0..self.land.amounts[2] {
                let square = self.land.coast[self.rng.modulo(self.land.coast.len() as u32) as usize];
                if let Some(at) = cells(square).find(|&c| goes_on(c, |c| open_water(w, c))) {
                    let job = GULL + self.rng.modulo(2) as u16;
                    self.add(job, at, now);
                }
            }
        }
    }

    fn add(&mut self, job: u16, at: Pos, now: u32) {
        let ticks = self.rng.modulo(20);
        self.flyers.push(Flyer { job, from: at, to: at, start: now, ticks, dir: 0, frame: 0, turn: 0, heard: 0 });
    }

    /// It has arrived: where to now?
    fn fly_on(&mut self, w: &World, now: u32, f: &mut Flyer) {
        let at = f.to;
        let to = if f.job < BIRD {
            // butterflies flutter about
            let first = self.rng.modulo(TURNS as u32) as usize;
            let next = (0..TURNS).map(|i| around(at, first + i)).find(|&c| goes_on(c, |c| grass(w, c)));
            next.or_else(|| {
                let more = &Spiral::get().up_to(29)[RING + TURNS..];
                more.iter().map(|e| at.offset(e.dx as i32, e.dy as i32)).find(|&c| grass(w, c))
            })
        } else {
            // the others keep their course, every fourth time a little to one side
            let turned = self.rng.percent(25);
            let mut turn = f.turn;
            if turned {
                turn += if self.rng.percent(50) { 1 } else { TURNS - 1 };
                if f.job != BIRD {
                    f.job = GULL + GULL_2 - f.job;
                }
            }
            let side = if self.rng.percent(50) { 1 } else { TURNS - 1 };
            let good = |c: Pos| match f.job {
                BIRD => goes_on(c, |c| bird_ground(w, c)),
                _ => self.land.gull_water(w, c),
            };
            let way = (0..=TURNS).map(|i| turn + i * side).find(|&t| good(around(at, t)));
            f.turn = way.unwrap_or(f.turn + TURNS / 2) % TURNS;
            Some(around(at, f.turn)).filter(|&c| on_map(w, c))
        };
        f.frame += now - f.start;
        (f.from, f.to, f.start) = (at, to.unwrap_or(at), now);
        let place = |p: Pos| landscape::point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        let (a, b) = (place(f.from), place(f.to));
        let way = [b[0] - a[0], b[1] - a[1]];
        f.ticks = ((way[0].hypot(way[1]) * PACE) as u32).clamp(1, 255);
        f.dir = crate::mil_view::dir16(way).unwrap_or(f.dir);
    }

    /// One near the middle of the screen may be heard.
    fn sing(&mut self, g: &Game, now: u32, f: &mut Flyer, sounds: &mut Vec<(u16, Pos)>) {
        let name = match f.job {
            BIRD => "EFFECT_BIRD",
            GULL | GULL_2 => "EFFECT_SEAGULL1",
            _ => return,
        };
        let Some(center) = self.center.map(square_of) else { return };
        let s = square_of(f.to);
        if now < f.heard || (s.x - center.x).abs() > 1 || (s.y - center.y).abs() > 1 {
            return;
        }
        let rules = g.rules();
        let sound = rules.config.int(name, "SOUND", 0);
        let often = rules.config.int(name, "SOUND_INTERVAL", 0).clamp(0, 100);
        if sound > 0 && self.rng.percent(often as u32) {
            f.heard = now + QUIET;
            sounds.push((sound as u16, f.to));
        }
    }

    /// A random square near the middle of the screen.
    fn square_near(&mut self, reach: i32) -> Option<Pos> {
        let c = square_of(self.center?);
        let mut near = |v: i32| v - reach + self.rng.modulo(2 * reach as u32) as i32;
        Some(Pos::new(near(c.x), near(c.y)))
    }

    /// Something big in open water, away from ships.
    fn come_up(&mut self, w: &World, now: u32) {
        let Some(square) = self.square_near(4) else { return };
        let wet = |c: &Pos| on_map(w, *c) && ground::is_water(w.ground[w.idx(*c)]);
        if cells(square).filter(wet).count() <= 200 {
            return;
        }
        let (job, dir) = if self.rng.percent(1) {
            (MONSTER, 2)
        } else {
            let job = [DOLPHIN, SHARK][self.rng.modulo(2) as usize];
            (job, self.rng.modulo(6) as usize)
        };
        let mut inner = || self.rng.modulo(SQUARE as u32) as i32;
        let at = Pos::new(square.x * SQUARE + inner() + 2, square.y * SQUARE + inner() + 2);
        let near = |r: i32| (-r..=r).flat_map(move |y| (-r..=r).map(move |x| at.offset(x, y)));
        let free = near(2).all(|c| open_water(w, c) && !w.flag(c, flag::BLOCKED));
        if free && near(5).all(|c| !on_map(w, c) || w.map_obj[w.idx(c)] == 0) {
            self.swimmers.push(Swimmer { job, at, dir, start: now });
        }
    }

    /// A fish where there are many.
    fn jump(&mut self, w: &World, now: u32) {
        let Some(square) = self.square_near(2) else { return };
        let many = |c: &Pos| {
            let on = on_map(w, *c).then(|| w.resource[w.idx(*c)]);
            on.is_some_and(|r| r >> 4 == FISH_KIND && (r & 15) as i32 > self.land.fish) && !w.flag(*c, flag::DARK)
        };
        if let Some(at) = cells(square).find(many) {
            let dir = self.rng.modulo(6) as usize;
            self.swimmers.push(Swimmer { job: FISH, at, dir, start: now });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wusel_formats::{install, map::MapFile};

    /// They keep to their ground on a real map, and there are always some of each kind.
    #[test]
    fn they_live_where_they_belong() {
        let Some(dir) = install::find() else { return };
        let Ok(map) = MapFile::open(&dir.join("Map/Campaign/roman01.map")) else { return };
        let rules = Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
        let mut g = Game::from_map(&map, rules).unwrap();
        let mut c = Critters { center: Some(g.players[0].start), ..Default::default() };
        let (mut smoke, mut sounds, mut seen) = (Vec::new(), Vec::new(), [0u32; 3]);
        for _ in 0..2000 {
            g.tick += 1;
            c.on_tick(&g, &mut smoke, &mut sounds);
            for f in &c.flyers {
                assert!(on_map(&g.world, f.to) && f.dir < 16 && f.ticks < 256);
                let water = open_water(&g.world, f.to);
                match f.job {
                    BUTTERFLY..BIRD => seen[0] += (!water) as u32,
                    BIRD => seen[1] += 1,
                    _ => seen[2] += water as u32,
                }
            }
        }
        eprintln!("seen {seen:?}, {} squares of coast, {} sounds", c.land.coast.len(), sounds.len());
        let any = [!c.land.flowers.is_empty(), !c.land.groves.is_empty(), !c.land.coast.is_empty()];
        for (n, any) in seen.iter().zip(any) {
            assert_eq!(*n > 1000, any);
        }
        assert!(smoke.is_empty(), "no dark land here");
        assert!(c.swimmers.len() < 20);
    }
}
