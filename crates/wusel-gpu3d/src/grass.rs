// SPDX-License-Identifier: GPL-3.0-or-later

//! High grass around the eye, patch by patch: it grows beside the pictures, and again where the land
//! has changed.

use std::ops::Range;
use std::sync::mpsc;

use wusel_gpu::gpu::Gpu;
use wusel_land::{Land, Shape, Tuft};

use crate::View;
use crate::draw::Count;
use crate::land::{index_buffer, vertex_buffer};
use crate::quick::Table;

/// Further away than these parts of where the last tuft stands a tuft has fewer blades (as in `land.wgsl`).
const FEWER: [f32; 2] = [0.22, 0.45];
/// Side of a patch of grass, in units.
const PATCH: f32 = 12.0;

/// Where a patch of grass is, in sides of one.
type Patch = (i32, i32);

fn middle(patch: Patch) -> [f32; 2] {
    [(patch.0 as f32 + 0.5) * PATCH, (patch.1 as f32 + 0.5) * PATCH]
}

struct Grown {
    tufts: wgpu::Buffer,
    count: u32,
    /// When it was last in a picture
    seen: u32,
    /// The land has changed since
    old: bool,
}

pub(crate) struct Grass {
    /// Height of high grass, and how far away the last tuft stands
    high: f32,
    reach: f32,
    /// Is it to be seen?
    pub on: bool,
    patches: Table<Patch, Grown>,
    grower: Grower,
    /// Those of a tuft, and where the ones for near, further and far tufts are
    blades: (wgpu::Buffer, [Range<u32>; 3]),
    looks: u32,
    /// What the next picture shows: patch, how many of its tufts, which blades
    shown: Vec<(Patch, u32, usize)>,
}

impl Grass {
    /// With at most `most` tufts on a unit.
    pub fn new(gpu: &Gpu, land: &Land, high: f32, reach: f32, most: f32) -> Grass {
        // Two sides of the lower half, one of the upper; and two for a flower
        let blade = |b: u32| [0, 1, 2, 2, 1, 3, 2, 3, 4].map(|i| b * 5 + i);
        let mut blades: Vec<u32> = Vec::new();
        let kinds = [7, 4, 2].map(|count| {
            let from = blades.len() as u32;
            blades.extend((0..count).flat_map(blade));
            if count > 2 {
                blades.extend([0, 1, 2, 2, 1, 3].map(|i| 7 * 5 + i));
            }
            from..blades.len() as u32
        });
        Grass {
            high,
            reach,
            on: true,
            patches: Table::default(),
            grower: Grower::new(land.clone(), most),
            blades: (index_buffer(gpu, bytemuck::cast_slice(&blades)), kinds),
            looks: 0,
            shown: Vec::new(),
        }
    }

    /// The same happens to the land as somewhere else.
    pub fn follow(&self, change: impl FnOnce(&mut Land) + Send + 'static) {
        // (if nobody is there any more, no grass grows either)
        let _ = self.grower.ask.send(Job::Change(Box::new(change)));
    }

    /// The land is another one around a place, so far to each side.
    pub fn change(&mut self, shape: &Shape, place: [f32; 2], far: [f32; 2]) {
        let on = |patch: Patch| {
            let way = shape.way(place, middle(patch));
            (0..2).all(|i| way[i].abs() < far[i] + PATCH / 2.0)
        };
        self.patches.iter_mut().filter(|(patch, _)| on(**patch)).for_each(|(_, grown)| grown.old = true);
        // (they may have begun to grow before that)
        self.grower.asked.iter_mut().filter(|(patch, _)| on(**patch)).for_each(|(_, old)| *old = true);
    }

    /// Finds out what of it a view shows, and lets grow what is missing. `ground`: how high it is about there.
    pub fn look(&mut self, gpu: &Gpu, view: &View, ground: impl Fn([f32; 2]) -> f32) {
        self.looks += 1;
        self.shown.clear();
        let [x, y, z, near] = view.eye;
        if near <= 0.0 || self.high <= 0.0 || !self.on {
            return;
        }
        let reach = self.reach;
        let around = (reach / PATCH).ceil() as i32;
        let (px, pz) = ((x / PATCH).floor() as i32, (z / PATCH).floor() as i32);
        let radius = PATCH * 0.75;
        let mut wanted = Vec::new();
        for key in (-around..=around).flat_map(|i| (-around..=around).map(move |k| (px + i, pz + k))) {
            let middle = middle(key);
            if (middle[0] - x).hypot(middle[1] - z) - radius >= reach {
                continue;
            }
            let ground = ground(middle);
            let away = (middle[0] - x).hypot(middle[1] - z).hypot(ground - y) - radius;
            if away < reach && view.sees([middle[0], ground + self.high / 2.0, middle[1]], radius * 1.6) {
                wanted.push((away, key));
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        // (the first picture waits for all of it)
        let first = self.patches.is_empty();
        let all = || wanted.iter().map(|w| w.1);
        let missing = all().filter(|key| !self.patches.contains_key(key));
        let old = all().filter(|key| self.patches.get(key).is_some_and(|p| p.old));
        for (key, tufts, old) in self.grower.grow(missing.chain(old), first) {
            let buffer = vertex_buffer(gpu, if tufts.is_empty() { &[0; 20] } else { bytemuck::cast_slice(&tufts) });
            self.patches.insert(key, Grown { tufts: buffer, count: tufts.len() as u32, seen: self.looks, old });
        }
        for (away, key) in wanted {
            let Some(patch) = self.patches.get_mut(&key) else { continue };
            patch.seen = self.looks;
            // As many as the shader does not leave out
            let t = ((away - reach * 0.25) / (reach * 0.75)).clamp(0.0, 1.0);
            let share = 1.0 - t * t * (3.0 - 2.0 * t);
            let shown = (patch.count as f32 * share).ceil() as u32;
            if shown > 0 {
                let fewer = FEWER.iter().filter(|part| away > *part * reach).count();
                self.shown.push((key, shown, fewer));
            }
        }
        if self.patches.len() > 1500 {
            let old = self.looks.saturating_sub(300);
            self.patches.retain(|_, patch| patch.seen >= old);
        }
    }

    /// Has all of it grown that the last picture could show?
    pub fn settled(&self) -> bool {
        self.grower.asked.is_empty() && !self.shown.iter().any(|(patch, ..)| self.patches[patch].old)
    }

    /// Tells how much that is.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> Count {
        let mut count = Count::default();
        pass.set_index_buffer(self.blades.0.slice(..), wgpu::IndexFormat::Uint32);
        for (key, shown, fewer) in &self.shown {
            pass.set_vertex_buffer(0, self.patches[key].tufts.slice(..));
            pass.draw_indexed(self.blades.1[*fewer].clone(), 0, 0..*shown);
            count.one(self.blades.1[*fewer].len() as u32, *shown);
        }
        count
    }

    /// Triangles of the last picture.
    pub fn triangles(&self) -> u32 {
        self.shown.iter().map(|(_, n, fewer)| n * self.blades.1[*fewer].len() as u32 / 3).sum()
    }
}

/// For the one who lets grass grow, one after the other.
enum Job {
    Grow(Patch),
    Change(Box<dyn FnOnce(&mut Land) + Send>),
}

/// Lets grass grow beside the pictures: a patch takes a while. It has the land for itself, so nobody waits for the other.
struct Grower {
    ask: mpsc::Sender<Job>,
    told: mpsc::Receiver<(Patch, Vec<Tuft>)>,
    /// What is still to come, and whether the land has changed there since it was asked for
    asked: Table<Patch, bool>,
}

impl Grower {
    /// With at most so many tufts on a unit.
    fn new(mut land: Land, most: f32) -> Grower {
        let (ask, jobs) = mpsc::channel();
        let (tell, told) = mpsc::channel();
        // (it ends when nobody can ask any more)
        std::thread::spawn(move || {
            for job in jobs {
                let patch = match job {
                    Job::Grow(patch) => patch,
                    Job::Change(change) => {
                        change(&mut land);
                        land.touched();
                        continue;
                    }
                };
                if tell.send((patch, land.tufts(patch, PATCH, most))).is_err() {
                    break;
                }
            }
        });
        Grower { ask, told, asked: Table::default() }
    }

    /// Those that are done, and whether they are old already. The next ones are to be these, the most
    /// important first; `all`: it takes until they are done, too.
    fn grow(&mut self, missing: impl Iterator<Item = Patch>, all: bool) -> Vec<(Patch, Vec<Tuft>, bool)> {
        /// Not more at once: until it is their turn others may matter more
        const ASKED: usize = 24;
        /// Not more for one picture
        const DONE: usize = 16;
        for patch in missing {
            if self.asked.len() >= ASKED && !all {
                break;
            }
            if self.asked.contains_key(&patch) {
                continue;
            }
            // (nobody is there to do it only if that has failed, and then there is no grass)
            if self.ask.send(Job::Grow(patch)).is_err() {
                return Vec::new();
            }
            self.asked.insert(patch, false);
        }
        let done: Vec<_> = if all { self.told.iter().take(self.asked.len()).collect() } else { self.told.try_iter().take(DONE).collect() };
        done.into_iter().map(|(patch, tufts)| (patch, tufts, self.asked.remove(&patch).unwrap_or(false))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_land::{Cover, Ground};

    #[test]
    fn grass_grows_on_the_land_as_it_is_now() {
        let shape = Shape { columns: 20, rows: 20, field: 2.0, round: None };
        let mut land = Land::new(shape, vec![1.0; 400], Cover::Nodes(vec![Ground::Meadow; 400]), &[]);
        let mut grower = Grower::new(land.clone(), 4.0);
        let before = grower.grow([(1, 1)].into_iter(), true);
        assert_eq!(before, [((1, 1), land.tufts((1, 1), PATCH, 4.0), false)]);
        assert!(!before[0].1.is_empty());
        let raise = |land: &mut Land| land.raise(&[((9, 9), 3.0)]);
        raise(&mut land);
        grower.ask.send(Job::Change(Box::new(raise))).unwrap();
        let after = grower.grow([(1, 1)].into_iter(), true);
        assert_eq!(after, [((1, 1), land.tufts((1, 1), PATCH, 4.0), false)]);
        assert_ne!(before, after);
    }
}
