// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of Settlers IV from far away: trees, stones, plants, waves and border stones as a
//! [`Crowd`] that stays on the card.
//!
//! Near, every picture puts together what stands in view. Of a large map that is half a million
//! trees when it is seen as a whole, and hardly any of them has changed since the picture before.
//! Here only the rows of the map are looked at in which something is other than it was; houses and
//! whoever moves are drawn between the rows as ever.

use crate::gpu::Gpu;
use crate::landscape::point_pos;
use crate::objects::{self, BORDER_JOB, OBJECTS_SET, Sets, Shows, TreeFalls};
use crate::spots::Spots;
use crate::worn::Worn;
use std::ops::Range;
use wusel_formats::gfx::GfxFile;
use wusel_game::fog::Fog;
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_gpu::crowd::{Crowd, One, Places, Series, Small};
use wusel_threads::pieces::Pieces;
use wusel_threads::pool;

/// Pixels of the screen for one of the land: only below this. The game's own steps end far above.
pub(crate) const BELOW: f32 = 0.2;
/// The rows of the map in as many pixels of the screen are drawn at once, before the houses and
/// people in them.
const AT_ONCE: f32 = 2.4;

/// Directions a job can have.
const DIRECTIONS: usize = 16;

/// What the card has of a job in one direction.
#[derive(Clone, Copy, Default)]
enum Job {
    #[default]
    Unknown,
    /// It has no pictures.
    Nothing,
    Has(Series),
}

/// What the rows were made from.
#[derive(Default)]
struct Seen {
    height: Pieces<u8>,
    ground: Pieces<u8>,
    shade: Pieces<u8>,
    deco: Pieces<u16>,
    deco_stage: Pieces<u8>,
    owner: Pieces<u8>,
    border: Pieces<bool>,
    fog: Vec<u8>,
    /// Whose, and which one.
    fog_version: Option<(u8, u64)>,
    /// The picture of everybody's border stones.
    stones: Vec<usize>,
    stones_in_fog: bool,
    /// The originals' foam is on the water.
    foam: bool,
}

pub(crate) struct Far {
    crowd: Crowd,
    places: Places,
    /// By job and direction.
    jobs: Vec<Job>,
    seen: Seen,
    /// The rows that are to be made anew.
    stale: Vec<bool>,
    /// There are more pictures than the card takes.
    full: bool,
    /// The rows in view, and how many of them are drawn at once.
    rows: Range<usize>,
    slice: usize,
}

/// One row: who stands there, trees that begin to fall, and jobs without pictures yet.
#[derive(Default)]
struct Row {
    all: Vec<(i32, One)>,
    falls: Vec<(usize, u8)>,
    missing: Vec<usize>,
}

/// What a row is made from.
struct Land<'a> {
    g: &'a Game,
    fog: Option<&'a Fog>,
    spots: &'a Spots,
    gfx: &'a GfxFile,
    falls: &'a TreeFalls,
    stones: &'a [usize],
    /// See [`crate::scene::fog_over`].
    stones_in_fog: bool,
    foam: bool,
    tint: fn(u8, bool) -> Option<[u8; 4]>,
}

impl Far {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            crowd: Crowd::new(device, format),
            places: Places::default(),
            jobs: Vec::new(),
            seen: Seen::default(),
            stale: Vec::new(),
            full: false,
            rows: 0..0,
            slice: 1,
        }
    }

    /// Brings the rows in view up to date. `tint`: of a cell's fog, for objects (or else for border
    /// stones). `foam`: with that of the originals. Returns whether they can be drawn from here.
    #[allow(clippy::too_many_arguments)]
    pub fn follow(
        &mut self,
        gpu: &Gpu,
        g: &Game,
        fog: Option<&Fog>,
        spots: &Spots,
        worn: &Worn,
        sets: &mut Sets,
        falls: &mut TreeFalls,
        rows: (i32, i32),
        zoom: f32,
        tint: fn(u8, bool) -> Option<[u8; 4]>,
        foam: bool,
    ) -> bool {
        let Some(gfx) = sets.get(OBJECTS_SET).filter(|_| !self.full) else { return false };
        let w = &g.world;
        let row = |y: i32| y.clamp(0, w.h) as usize;
        self.rows = row(rows.0)..row(rows.1);
        self.slice = (AT_ONCE / (crate::landscape::TILE_H * zoom)).round().max(1.0) as usize;
        if std::mem::replace(&mut self.seen.foam, foam) != foam {
            self.stale.fill(true);
        }
        self.look(g, fog, gfx, worn);
        falls.tidy(w, g.tick);
        let mut todo: Vec<usize> = self.rows.clone().filter(|&y| self.stale[y]).collect();
        // (a second time for rows with something that nobody has seen before)
        while !todo.is_empty() {
            let land = Land { g, fog, spots, gfx, falls, stones: &self.seen.stones, stones_in_fog: self.seen.stones_in_fog, foam, tint };
            let jobs = &self.jobs;
            let made = pool::map(todo.len(), |n| land.row(todo[n] as i32, jobs));
            let mut again = Vec::new();
            let mut missing = Vec::new();
            for (y, mut row) in todo.into_iter().zip(made) {
                row.falls.iter().for_each(|(cell, stage)| falls.begins(*cell, *stage, g.tick));
                if row.missing.is_empty() {
                    row.all.sort_by_key(|one| one.0);
                    self.places.set(y, row.all.into_iter().map(|one| one.1).collect());
                    self.stale[y] = false;
                } else {
                    missing.append(&mut row.missing);
                    again.push(y);
                }
            }
            missing.sort_unstable();
            missing.dedup();
            if !self.load(gpu, gfx, &missing) {
                log::info!("far land: no room for more pictures");
                self.full = true;
                self.places = Places::default();
                return false;
            }
            todo = again;
        }
        self.places.send(&gpu.device, &gpu.queue);
        true
    }

    /// The match is at another time now.
    pub fn forget(&mut self) {
        self.stale.fill(true);
    }

    /// Finds the rows in which something has changed.
    fn look(&mut self, g: &Game, fog: Option<&Fog>, gfx: &GfxFile, worn: &Worn) {
        let w = &g.world;
        let (width, height) = (w.w.max(1) as usize, w.h.max(0) as usize);
        let stones: Vec<usize> = {
            let frames = gfx.frame_count(BORDER_JOB, 0).max(1);
            (0..=g.players.len()).map(|p| worn.drawn((p.max(1) - 1) as u8) % frames).collect()
        };
        let s = &mut self.seen;
        let in_fog = crate::options::on("stones_in_fog");
        if std::mem::replace(&mut s.stones_in_fog, in_fog) != in_fog {
            self.stale.fill(true);
        }
        if self.stale.len() != height || s.deco.len() != w.deco.len() || s.stones != stones {
            self.places = Places::new(height);
            self.stale = vec![true; height];
            self.jobs.resize(gfx.job_count() * DIRECTIONS, Job::Unknown);
            s.stones = stones;
        } else {
            let stale = &mut self.stale;
            let mut row = |i: usize| stale[i / width] = true;
            s.height.differences(&w.height).for_each(|d| row(d.0));
            s.ground.differences(&w.ground).for_each(|d| row(d.0));
            s.shade.differences(&w.shade).for_each(|d| row(d.0));
            s.deco.differences(&w.deco).for_each(|d| row(d.0));
            s.deco_stage.differences(&w.deco_stage).filter(|d| w.deco[d.0] != 0).for_each(|d| row(d.0));
            s.border.differences(&g.mil.border).for_each(|d| row(d.0));
            s.owner.differences(&w.owner).filter(|d| g.mil.border[d.0]).for_each(|d| row(d.0));
        }
        s.height.clone_from(&w.height);
        s.ground.clone_from(&w.ground);
        s.shade.clone_from(&w.shade);
        s.deco.clone_from(&w.deco);
        s.deco_stage.clone_from(&w.deco_stage);
        s.border.clone_from(&g.mil.border);
        s.owner.clone_from(&w.owner);
        let version = fog.map(|f| (f.player, f.version));
        if s.fog_version == version && s.fog.len() == fog.map_or(0, |f| f.shown.len()) {
            return;
        }
        s.fog_version = version;
        let Some(fog) = fog.filter(|f| f.shown.len() == s.fog.len()) else {
            s.fog = fog.map(|f| f.shown.clone()).unwrap_or_default();
            self.stale.fill(true);
            return;
        };
        let mut both: Vec<(&mut [u8], &[u8], bool)> =
            s.fog.chunks_mut(width).zip(fog.shown.chunks(width)).map(|(was, is)| (was, is, false)).collect();
        // (some rows together: comparing one takes no time)
        let mut parts: Vec<_> = both.chunks_mut(256).collect();
        pool::each(&mut parts, |_, part| {
            for (was, is, other) in part.iter_mut().filter(|(was, is, _)| was != is) {
                was.copy_from_slice(is);
                *other = true;
            }
        });
        for (y, _) in both.iter().enumerate().filter(|(_, row)| row.2) {
            // (whether a wave is seen depends on the two rows below it)
            let reach = y.saturating_sub(2)..(y + 1).min(height);
            self.stale[reach].fill(true);
        }
    }

    /// Takes the pictures of these jobs in; `false`: there is no more room.
    fn load(&mut self, gpu: &Gpu, gfx: &GfxFile, missing: &[usize]) -> bool {
        // (as near: every direction has as many pictures as the first one)
        let images = |n: usize| {
            let (job, dir) = (n / DIRECTIONS, n % DIRECTIONS);
            (0..gfx.frame_count(job, 0).max(1)).map_while(move |frame| gfx.frame(job, dir, frame))
        };
        let all: Vec<usize> = missing.iter().flat_map(|n| images(*n)).collect();
        let mut small = pool::map(all.len(), |i| match objects::decoded(gfx, all[i], 0) {
            Some(img) => {
                let scale = if img.half_scale() { 0.5 } else { 1.0 };
                Small::of((img.width, img.height), &img.rgba, scale, [-img.left as f32 * scale, -img.top as f32 * scale])
            }
            None => Small::of((0, 0), &[], 1.0, [0.0; 2]),
        })
        .into_iter();
        for &n in missing {
            let mark = n / DIRECTIONS == BORDER_JOB;
            let series: Vec<Small> = small.by_ref().take(images(n).count()).map(|s| if mark { s.mark() } else { s }).collect();
            self.jobs[n] = if series.is_empty() {
                Job::Nothing
            } else {
                match self.crowd.add(&gpu.device, &gpu.queue, &series) {
                    Some(series) => Job::Has(series),
                    None => return false,
                }
            };
        }
        true
    }

    /// Before the pass.
    pub fn prepare(&self, gpu: &Gpu, view: [[f32; 4]; 4], zoom: f32, tick: u32, wind: u32) {
        self.crowd.look(&gpu.queue, view, zoom, tick, wind);
    }

    /// Those behind the cells of row `after` and up to those of `upto`, with other things between
    /// them: `rows` are theirs in order, `u32::MAX` above everything; `others` draws some of them.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, after: Option<i32>, upto: Option<i32>, rows: &[u32], mut others: impl FnMut(&mut wgpu::RenderPass, Range<usize>)) {
        let end = |row: i32| usize::try_from(row + 1).unwrap_or(0).clamp(self.rows.start, self.rows.end);
        let own = after.map_or(self.rows.start, end)..upto.map_or(self.rows.end, end);
        let place = |row: i32| rows.partition_point(|&r| r <= row.max(0) as u32);
        let which = after.map_or(0, place)..upto.map_or(rows.len(), place);
        for (own, which) in turns(own, which, rows, self.slice) {
            self.crowd.draw(pass, &self.places, own);
            others(pass, which);
        }
    }
}

/// In turns: so many rows of those that stay, then the others (`rows`: where they are) in them.
fn turns(own: Range<usize>, which: Range<usize>, rows: &[u32], slice: usize) -> Vec<(Range<usize>, Range<usize>)> {
    let (mut own, mut which) = (own, which);
    let mut all = Vec::new();
    while let Some(&row) = rows[which.clone()].first() {
        let next = (row as usize / slice + 1).saturating_mul(slice);
        let end = next.clamp(own.start, own.end);
        let last = if row == u32::MAX { which.end } else { which.start + rows[which.clone()].partition_point(|&r| (r as usize) < next) };
        all.push((own.start..end, which.start..last));
        (own.start, which.start) = (end, last);
    }
    all.push((own, which.end..which.end));
    all
}

impl Land<'_> {
    fn fog_at(&self, x: i32, y: i32) -> u8 {
        self.fog.map_or(0, |f| f.value(Pos::new(x, y)))
    }

    fn row(&self, y: i32, jobs: &[Job]) -> Row {
        let mut row = Row::default();
        let w: &World = &self.g.world;
        let mut add = |x: i32, job: usize, dir: usize, at: [f32; 2], one: &dyn Fn([f32; 2], Series) -> One| {
            let n = job * DIRECTIONS + dir;
            match jobs.get(n) {
                Some(Job::Has(series)) => row.all.push((x, one(at, *series))),
                Some(Job::Unknown) => row.missing.push(n),
                Some(Job::Nothing) | None => {}
            }
        };
        for &x in if self.foam { self.spots.waves.row(y, 0, w.w) } else { &[] } {
            let i = (y * w.w + x) as usize;
            if w.shade[i] & 0x20 != 0 {
                continue;
            }
            let seen = objects::wave_seen(x, y, [w.w, w.h], w.ground[i], |x, y| self.fog_at(x, y) <= 3);
            let Some(((job, shift), tint)) = seen.zip((self.tint)(self.fog_at(x, y), true)) else { continue };
            let p = point_pos(x as u32, y as u32, 0);
            add(x, job, 0, [p[0] + shift[0], p[1] + shift[1]], &|at, series| One::moving(at, tint, series, y as u32));
        }
        for &x in self.spots.objects.row(y, 0, w.w) {
            let i = (y * w.w + x) as usize;
            let stage = w.deco_stage[i];
            let look = objects::object_look(self.gfx, w.deco[i], stage, x, y);
            let Some(((job, dir, shows), tint)) = look.zip((self.tint)(crate::scene::fog_over(self.fog_at(x, y), w.deco[i], self.stones_in_fog), true)) else { continue };
            let begun = if shows == Shows::Once { self.falls.begun(i, stage) } else { None };
            if shows == Shows::Once && begun.is_none() {
                row.falls.push((i, stage));
            }
            add(x, job, dir, point_pos(x as u32, y as u32, w.height[i]), &|at, series| match shows {
                Shows::All(ahead) => One::moving(at, tint, series, ahead),
                Shows::ToAndFro(ahead) => One::to_and_fro(at, tint, series, ahead),
                Shows::InWind(ahead) => One::moving(at, tint, series, ahead).in_wind(),
                Shows::Sways(ahead) => One::to_and_fro(at, tint, series, ahead).in_wind(),
                Shows::Once => One::once(at, tint, series, begun.unwrap_or(self.g.tick)),
                Shows::Last => One::still(at, tint, series, usize::MAX),
                Shows::This(n) => One::still(at, tint, series, n),
            });
        }
        for &x in self.spots.border_stones.row(y, 0, w.w) {
            let i = (y * w.w + x) as usize;
            let owner = w.owner[i];
            if self.g.is_guest(owner) {
                continue;
            }
            let Some(tint) = (self.tint)(self.fog_at(x, y), false) else { continue };
            let stone = self.stones.get(usize::from(owner)).copied().unwrap_or(0);
            add(x, BORDER_JOB, 0, point_pos(x as u32, y as u32, w.height[i]), &|at, series| One::still(at, tint, series, stone));
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use crate::session::Session;
    use crate::shot;
    use wusel_match::{GameId, files};

    #[test]
    fn in_turns_with_houses() {
        let top = u32::MAX;
        // nobody else is there
        assert_eq!(turns(3..90, 0..0, &[], 1), [(3..90, 0..0)]);
        // row by row: those of a row stand before the trees in it
        let rows = [2, 5, 5, 9, 200, top, top];
        assert_eq!(turns(3..90, 0..7, &rows, 1), [(3..3, 0..1), (3..6, 1..3), (6..10, 3..4), (10..90, 4..5), (90..90, 5..7), (90..90, 7..7)]);
        // four rows at once
        assert_eq!(turns(3..90, 0..4, &rows, 4), [(3..4, 0..1), (4..8, 1..3), (8..12, 3..4), (12..90, 4..4)]);
        // only a part, for the things of another game between them
        assert_eq!(turns(6..8, 1..3, &rows, 4), [(6..8, 1..3), (8..8, 3..3)]);
    }

    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
    const SIZE: (u32, u32) = (960, 540);

    /// A view of the whole land, without fog.
    fn scene(gpu: &Gpu, game: Game, zoom: f32) -> Scene {
        let mut s = Scene::new(gpu, FORMAT, Session::local(game.into(), 1), 2, None, zoom).unwrap();
        s.watch_only();
        s.never_far = false;
        let w = &s.session.game().world;
        s.camera.center = point_pos(w.w as u32 / 2, w.h as u32 / 2, 0);
        s
    }

    /// However long it takes until everything in it is loaded: a busy machine has the same picture.
    fn picture(gpu: &Gpu, s: &mut Scene) -> Vec<u8> {
        shot::pixels(gpu, FORMAT, SIZE, |view, w, h| {
            s.render(gpu, view, w, h);
            while s.loading() {
                std::thread::sleep(std::time::Duration::from_millis(5));
                s.render(gpu, view, w, h);
            }
        })
        .unwrap()
    }

    /// How many dots are not the same, where the first of them is, and how far (of 255) two are apart at most.
    fn other(a: &[u8], b: &[u8]) -> Option<(usize, [usize; 2], u8)> {
        let mut others = a.chunks(4).zip(b.chunks(4)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i);
        let first = others.next()?;
        let most = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max()?;
        Some((1 + others.count(), [first % SIZE.0 as usize, first / SIZE.0 as usize], most))
    }

    /// The colours of squares of 12×12 dots, as somebody sees them who is too far away for the dots: the
    /// light of all of them together. (The mean of the numbers would call whatever is grainy darker.)
    fn squares(picture: &[u8]) -> Vec<[f32; 3]> {
        const SIDE: usize = 12;
        let wide = SIZE.0 as usize;
        let light: Vec<f32> = (0..=255u8)
            .map(|c| f32::from(c) / 255.0)
            .map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) })
            .collect();
        let shown = |l: f32| 255.0 * if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
        let square = |n: usize| {
            let (x0, y0) = (n % (wide / SIDE) * SIDE, n / (wide / SIDE) * SIDE);
            let mut sum = [0.0; 3];
            for (x, y) in (0..SIDE * SIDE).map(|i| (x0 + i % SIDE, y0 + i / SIDE)) {
                (0..3).for_each(|c| sum[c] += light[usize::from(picture[(y * wide + x) * 4 + c])] / (SIDE * SIDE) as f32);
            }
            sum.map(shown)
        };
        (0..wide / SIDE * (SIZE.1 as usize / SIDE)).map(square).collect()
    }

    /// The land looks as it does when all of it is put together for the picture, and what has
    /// changed since the picture before is as if nobody had looked before.
    #[test]
    fn as_near_and_as_new() {
        let Some(folder) = files::folder(GameId::S4) else { return };
        let Ok(rules) = wusel_game::rules::Rules::load(&folder, false) else { return };
        let Ok(map) = wusel_formats::map::MapFile::open(&folder.join("Map/Multiplayer/Rush Me.map")) else { return };
        let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else {
            eprintln!("no graphics adapter: skipped");
            return;
        };
        let game = Game::from_map(&map, std::sync::Arc::new(rules)).unwrap();
        // (no HD graphics: some figures get theirs later than the others, when all seem to be there, and two
        // pictures of the same moment are not the same)
        crate::options::EVERY.set(Some(0));
        let mut wrong = Vec::new();
        // only the trees, then the ground too
        for zoom in [0.19, 0.09] {
            let mut far = scene(&gpu, game.clone(), zoom);
            let first = picture(&gpu, &mut far);
            far.never_far = true;
            far.forget();
            // (coming nearer, and when the triangles of all the ground are there)
            let coming = picture(&gpu, &mut far);
            let mut near = picture(&gpu, &mut far);
            while !far.land.is_whole() {
                near = picture(&gpu, &mut far);
            }
            far.never_far = false;
            if let Some(dots) = other(&first, &picture(&gpu, &mut far)) {
                wrong.push(format!("{zoom}: not the same as before (dots, the first one, most): {dots:?}"));
            }
            for (what, near) in [("coming nearer", coming), ("near", near)] {
                let apart: Vec<f32> = squares(&first).iter().zip(squares(&near)).flat_map(|(a, b)| (0..3).map(move |c| (a[c] - b[c]).abs())).collect();
                let (mean, most) = (apart.iter().sum::<f32>() / apart.len() as f32, apart.iter().copied().fold(0.0, f32::max));
                println!("{zoom}, {what}: apart {mean:.2} on average, {most:.1} at most");
                if mean >= 4.0 || most >= 40.0 {
                    wrong.push(format!("{zoom}, {what}: too far apart, {mean:.2} on average, {most:.1} at most"));
                }
            }

            // some ticks later, with land raised, trees gone and others there
            let m = far.session.running_mut().unwrap();
            (0..30).for_each(|_| _ = m.step(&[]));
            let w = &mut m.s4_mut().unwrap().world;
            let trees: Vec<usize> = (0..w.cells()).filter(|i| wusel_game::nature::is_tree(w.deco[*i])).collect();
            let kind = w.deco[trees[0]];
            trees.iter().step_by(3).for_each(|i| w.deco[*i] = 0);
            for y in 0..20 {
                let i = w.idx(Pos::new(w.w / 2 + y, w.h / 2 + y));
                (w.deco[i], w.deco_stage[i], w.height[i]) = (kind, 3, w.height[i].saturating_add(40));
                w.ground_changed(i);
            }
            let later = m.s4().unwrap().clone();
            // (smoke and what else moves at a house is followed tick by tick, and nobody did: both views begin it now)
            std::mem::swap(&mut far.mil, &mut scene(&gpu, later.clone(), zoom).mil);
            // (changes of the land follow ten times a second)
            std::thread::sleep(std::time::Duration::from_millis(150));
            (0..9).for_each(|_| _ = picture(&gpu, &mut far));
            let now = picture(&gpu, &mut far);
            assert!(now != first);
            let new = picture(&gpu, &mut scene(&gpu, later, zoom));
            // (six or seven dots of half a million are one step of 255 lighter or darker, always the same ones: why
            // is not known, and nobody can see it. A tree too many or too few is far more than that.)
            if let Some(dots) = other(&now, &new).filter(|(dots, _, most)| *dots > 50 || *most > 2) {
                wrong.push(format!("{zoom}: other than as new (dots, the first one, most): {dots:?}"));
            }
        }
        crate::options::EVERY.set(None);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
