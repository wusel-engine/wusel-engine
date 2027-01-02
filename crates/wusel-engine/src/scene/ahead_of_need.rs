// SPDX-License-Identifier: GPL-3.0-or-later

//! Nobody sees a picture come: before a match begins everything for its first picture is there, and
//! whatever else it can show is loaded before it is needed. Where something is missing all the same
//! the picture waits a moment for it (`crate::hd::Wait`).

use super::alike::Alike;
use super::{Draw, Scene, Whose, vehicle_set};
use crate::gpu::Gpu;
use crate::hd::Wait;
use crate::objects::{self, OBJECTS_SET};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use wusel_game::{folk, nature};

/// So much more of the land than the view is looked at for what may be seen next, in each direction.
const AROUND: f32 = 1.6;
/// So often, in pictures.
const OFTEN: u32 = 20;
/// Farther away things are small, and there are too many of them.
const NEAR_ENOUGH: f32 = 0.35;
/// So long the first picture waits for the HD ground.
const GROUND: Duration = Duration::from_secs(3);
/// With less memory than this for a match (MB) the pictures of other tribes are read when they are seen.
const ROOMY: u32 = 2500;

#[derive(Default)]
pub(super) struct Need {
    /// Somebody plays here: [`Scene::make_ready`] was there.
    patient: bool,
    /// The land in the last picture.
    last: Option<[f32; 4]>,
    pictures: u32,
}

impl Need {
    /// `shared`: others play along.
    fn wait(&mut self, land: [f32; 4], shared: bool) -> Wait {
        if !self.patient {
            return Wait::Not;
        }
        match self.last.replace(land) {
            Some(last) if share(last, land) >= 0.5 => Wait::Little,
            _ if shared => Wait::Shared,
            _ => Wait::Jump,
        }
    }
}

/// How much of `now` was already in `last`.
fn share(last: [f32; 4], now: [f32; 4]) -> f32 {
    let side = |k: usize| (last[k + 2].min(now[k + 2]) - last[k].max(now[k])).max(0.0) / (now[k + 2] - now[k]).max(1.0);
    side(0) * side(1)
}

/// The graphics of these tribes, in the order in which they are needed: `own` first.
fn sets_of(own: u8, others: impl IntoIterator<Item = u8>) -> Vec<u32> {
    let of = |tribe: u8| [10 + u32::from(folk::kin(tribe)), 20 + u32::from(folk::kin(tribe)), vehicle_set(tribe)];
    // (goods, missiles and effects, animals; then effects of the add-ons, pearls)
    let all = of(own).into_iter().chain([3, 6, 8]).chain(others.into_iter().flat_map(of)).chain([37, 7]);
    let mut seen = BTreeSet::new();
    all.filter(|set| seen.insert(*set)).collect()
}

impl Scene {
    /// The things in the view, with all that belongs to them: what is missing is waited for, as long as that goes.
    pub(super) fn gather_in_time(&mut self, gpu: &Gpu, size: (u32, u32), view: [[f32; 4]; 4]) -> Vec<Draw> {
        let wait = if self.in_window { Wait::Not } else { self.need.wait(self.land_rect(size.0, size.1), self.session.is_shared()) };
        if !self.in_window {
            self.look_around(gpu, size);
        }
        self.gather_waiting(gpu, size, view, wait)
    }

    fn gather_waiting(&mut self, gpu: &Gpu, size: (u32, u32), view: [[f32; 4]; 4], wait: Wait) -> Vec<Draw> {
        self.sprites.begin_view(wait);
        loop {
            let draws = self.gather(gpu, size, view);
            if !self.sprites.wait(gpu) {
                return draws;
            }
        }
    }

    /// Now and then: what is beside the view is loaded, too, before somebody goes there or sees more of the land.
    fn look_around(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
        self.need.pictures = self.need.pictures.wrapping_add(1);
        let (moving, standing) = (self.need.pictures.is_multiple_of(OFTEN), self.need.pictures % OFTEN == OFTEN / 2);
        if !self.need.patient || !(moving || standing) || self.zoom() < NEAR_ENOUGH || !self.sprites.look_ahead(true, moving) {
            return;
        }
        let camera = self.camera;
        self.camera.zoom /= AROUND;
        if moving {
            self.dynamic(gpu);
        } else {
            let (rows, xmin, cols) = self.visible_cells(w, h);
            self.spots.follow(self.session.game());
            let whose = Whose::of(self.session.running(), &mut self.sprites);
            self.standing(gpu, &whose, rows, &xmin, cols, &mut Vec::new());
        }
        self.camera = camera;
        self.sprites.look_ahead(false, false);
    }

    /// A match begins: the graphics of everybody in it are read, and in HD loaded in the background.
    fn expect_pictures(&mut self) {
        let m = self.session.running();
        let whose = Whose::of(m, &mut self.sprites);
        let g = self.session.game();
        // (who has nothing at the beginning is not there)
        let owners: BTreeSet<u8> = g.entities.iter().filter(|e| e.alive).map(|e| e.owner).collect();
        let there = |p: u8| p != 0 && !g.is_guest(p) && whose.get(p).is_none();
        let tribes: BTreeSet<u8> = owners.into_iter().filter(|p| there(*p)).map(|p| g.tribe_of(p)).collect();
        // (somebody who looks on has no tribe)
        let own = Some(g.tribe_of(self.player)).filter(|_| there(self.player)).or_else(|| tribes.first().copied()).unwrap_or_default();
        let mut objects: BTreeSet<u16> = g.world.deco.iter().copied().filter(|&o| o != 0).collect();
        // (heaps get smaller, and sooner or later somebody sows)
        let heaps = objects.iter().any(|&o| nature::stone_size(o).is_some());
        objects.extend((0..1024).filter(|&o| heaps && nature::stone_size(o).is_some() || objects::is_plant(o)));
        let roomy = !(1..ROOMY).contains(&wusel_map::memory::here());
        // (and of those they look like)
        let alike = Alike::now();
        let with = |tribe: u8| [tribe, alike.tribe(tribe)];
        let sets = sets_of(own, with(own).into_iter().skip(1).chain(tribes.into_iter().filter(|_| roomy).flat_map(with)));
        let read: Vec<u32> = sets.iter().copied().chain([OBJECTS_SET]).collect();
        self.sets.open_all(&read);
        let images = self.sets.get(OBJECTS_SET).map(|gfx| objects::pictures_of(gfx, objects)).unwrap_or_default();
        self.sprites.expect(images.into_iter().map(|i| (OBJECTS_SET, i)).collect(), sets);
    }

    /// Before the first picture, in a part of the window of this size: everything for it is to be there. Only of the
    /// first view of a window, which has the sprites for all of them: `first`.
    pub(crate) fn make_ready(&mut self, gpu: &Gpu, part: (u32, u32), first: bool) {
        self.need.patient = true;
        if first {
            self.expect_pictures();
        }
        let (w, h) = self.fit((part.0.max(1), part.1.max(1)));
        self.view = (w, h);
        let solid = crate::options::wants_solid() && crate::options::on("view_3d");
        if crate::options::hides_world() || solid {
            return;
        }
        self.wear();
        if first {
            self.begin_frame(gpu, self.zoom());
            let begun = Instant::now();
            while self.land_pipe.loading() && begun.elapsed() < GROUND {
                std::thread::sleep(Duration::from_millis(2));
                self.land_pipe.update(&gpu.device, &gpu.queue);
            }
        }
        let (camera, screen) = self.on_screen(w, h);
        self.need.last = Some(self.land_rect(w, h));
        self.sprites.finer = true;
        self.gather_waiting(gpu, (w, h), camera.matrix(screen.0, screen.1), Wait::First);
        self.sprites.finer = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_jump_waits_for_long() {
        let mut need = Need::default();
        let at = |x: f32, half: f32| [x - half, -half, x + half, half];
        assert_eq!(need.wait(at(0.0, 100.0), false), Wait::Not, "nobody plays");
        need.patient = true;
        assert_eq!(need.wait(at(0.0, 100.0), false), Wait::Jump);
        assert_eq!(need.wait(at(30.0, 100.0), false), Wait::Little);
        assert_eq!(need.wait(at(30.0, 115.0), false), Wait::Little, "a step of the wheel");
        assert_eq!(need.wait(at(30.0, 60.0), false), Wait::Little, "nearer: everything was in it");
        assert_eq!(need.wait(at(900.0, 60.0), false), Wait::Jump);
        assert_eq!(need.wait(at(900.0, 120.0), false), Wait::Jump, "four times the land");
        assert_eq!(need.wait(at(0.0, 120.0), true), Wait::Shared, "the others do not stand still for that");
        assert_eq!(need.wait(at(10.0, 120.0), true), Wait::Little);
    }

    #[test]
    fn the_own_tribe_comes_first() {
        assert_eq!(sets_of(1, []), [11, 21, 31, 3, 6, 8, 37, 7]);
        // (the Dark Tribe has the first tribe's vehicles)
        assert_eq!(sets_of(0, [0, 3, 4]), [10, 20, 30, 3, 6, 8, 13, 23, 14, 24, 34, 37, 7]);
    }
}
