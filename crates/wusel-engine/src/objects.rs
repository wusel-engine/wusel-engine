//! Static map objects (trees, stones, plants, decorations) from the map's
//! object layer, drawn with sprite set 5.

use crate::landscape::{point_pos, TILE_W};
use crate::spots::Cells;
use crate::sprite::{Atlas, SpriteRef};
use wusel_formats::defines::{self, MAP_OBJECT_ANIMATION_JOBS, MAP_OBJECT_TYPES};
use wusel_formats::gfx::{GfxFile, is_player_colored};
use wusel_game::grid::Pos;
use wusel_ui::text::Quickly;
use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) const OBJECTS_SET: u32 = 5;

/// Caches decoded sprites in the atlas, keyed by (set, image, player).
pub struct SpriteCache {
    pub atlas: Atlas,
    map: HashMap<(u32, usize, u8), SpriteRef, Quickly>,
    hd: Option<crate::hd::Hd>,
    /// HD pictures are given out (not while the interface is drawn).
    pub finer: bool,
    /// Those of Settlers III (`crate::guise`), if they were asked for; `Some(None)`: there are none.
    pub(crate) faces: Option<Option<Box<crate::guise::Faces>>>,
    /// Our own buttons of spells: number of the sheet and how it looks.
    pub(crate) spells: HashMap<(usize, crate::guise::SpellLook), SpriteRef>,
    /// The colours of the players it is asked for.
    pub(crate) worn: crate::worn::Worn,
}

impl SpriteCache {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            atlas: Atlas::new(device),
            map: HashMap::default(),
            hd: None,
            finer: false,
            faces: None,
            spells: HashMap::new(),
            worn: Default::default(),
        }
    }

    /// With the HD graphics, if they are installed: they may be wanted during
    /// the match, too. `gfx`: the folder with the original ones.
    pub fn with_hd(gpu: &crate::gpu::Gpu, gfx: &std::path::Path) -> Self {
        let form = wusel_gpu::fine::Form::of(&gpu.device);
        // (until then they cost next to nothing: the store begins small, and
        // the threads sleep)
        let wanted = crate::options::on("hd_graphics") || crate::options::may_change_pictures() || crate::options::may_switch_pictures();
        match wanted.then(|| crate::hd::Hd::new(gfx, form, crate::options::on("hd_graphics"))).flatten() {
            Some(hd) => {
                let card = gpu.adapter.get_info().device_type;
                let budget = crate::hd::budget(crate::options::value("hd_memory"), card);
                log::info!("HD graphics: up to {} MB on the card, {form:?}", budget >> 20);
                Self { atlas: Atlas::with_fine(&gpu.device, budget), hd: Some(hd), ..Self::new(&gpu.device) }
            }
            None => Self::new(&gpu.device),
        }
    }

    /// Before the first view of a frame is drawn (`crate::hd::Hd::update`).
    pub fn begin_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scale: f32) {
        // (settlers in the colours of many players need more and more room)
        if let Some(gone) = self.atlas.make_room() {
            self.map.retain(|_, s| s.page != gone);
        }
        if let (Some(hd), Some(store)) = (&mut self.hd, self.atlas.fine()) {
            hd.update(store, device, queue, scale);
        }
    }

    /// HD pictures for the view just drawn are still to come.
    pub fn loading(&self) -> bool {
        self.hd.as_ref().is_some_and(|h| h.busy())
    }

    /// A picture of the original's interface under the pointer (`lit`: its
    /// colours by 1.4), or of a disabled control (every pixel the average of
    /// its red, green and blue).
    pub fn get_shaded(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, gfx: &GfxFile, image: usize, lit: bool) -> Option<SpriteRef> {
        let key = (gfx.number, image, if lit { 253 } else { 254 });
        if let Some(s) = self.map.get(&key) {
            return Some(*s);
        }
        let img = gfx.image_for(image, 0).ok()?;
        let mut rgba = img.rgba.clone();
        for p in rgba.chunks_mut(4) {
            let c = [p[0], p[1], p[2]].map(u32::from);
            let c = if lit { c.map(|c| (c * 7 / 5).min(255)) } else { [c.iter().sum::<u32>() / 3; 3] };
            p[..3].copy_from_slice(&c.map(|c| c as u8));
        }
        let scale = if img.half_scale() { 0.5 } else { 1.0 };
        let mut s = self.atlas.add(
            device,
            queue,
            img.width,
            img.height,
            &rgba,
            [-img.left as f32 * scale, -img.top as f32 * scale],
        );
        s.size = [img.width as f32 * scale, img.height as f32 * scale];
        self.map.insert(key, s);
        Some(s)
    }

    pub fn get(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gfx: &GfxFile,
        image: usize,
        player: u8,
    ) -> Option<SpriteRef> {
        let player = self.worn.color(player);
        if let (true, Some(hd), Some(store)) = (self.finer, &mut self.hd, self.atlas.fine()) {
            if let Some(s) = hd.get(store, gfx, image, player) {
                return Some(s);
            }
        }
        // (one picture for all players where it has nothing of their colour)
        let player = if is_player_colored(gfx.number) { player } else { 0 };
        let key = (gfx.number, image, player);
        if let Some(s) = self.map.get(&key) {
            return Some(*s);
        }
        let mut img = match gfx.image_for(image, player as usize) {
            Ok(i) => i,
            Err(e) => {
                log::warn!("gfx {} image {image}: {e}", gfx.number);
                return None;
            }
        };
        let scale = if img.half_scale() { 0.5 } else { 1.0 };
        // shadow pixels (alpha 128 from the decoder): the original's game
        // renderer darkens them by a 50 % black dither, i.e. half the
        // on-screen brightness; blending happens in linear light here, so
        // that needs ~78 % black. GUI images draw them solid black.
        let gui = matches!(gfx.number, 0 | 9 | 18 | 19 | 28 | 29 | 39 | 40);
        let shadow = if gui { 255 } else { 200 };
        if gfx.is_smooth() {
            img.mixed_as_light();
        } else {
            for p in img.rgba.chunks_mut(4) {
                if p[3] == 128 && p[0] == 0 && p[1] == 0 && p[2] == 0 {
                    p[3] = shadow;
                }
            }
        }
        let offset = [-img.left as f32 * scale, -img.top as f32 * scale];
        let mut s = if is_player_colored(gfx.number) {
            self.atlas.add_loose(device, queue, (img.width, img.height), &img.rgba, offset)
        } else {
            self.atlas.add(device, queue, img.width, img.height, &img.rgba, offset)
        };
        s.size = [img.width as f32 * scale, img.height as f32 * scale];
        self.map.insert(key, s);
        Some(s)
    }
}

pub(crate) fn is_plant(obj: u16) -> bool {
    wusel_game::crops::is_crop(obj)
        || wusel_game::crops::is_mushroom(obj)
        || obj == wusel_game::ids::object::HIVE
        || obj == wusel_game::ids::object::SHADOW_HERB
}

/// The job of a crop, mushroom or hive at its stage: 0..2 growing, 3
/// grown/full, 4 cut, 5 rotten (agave has no cut image, grapes no
/// rotten one; mushrooms rot after harvest). Hives: the plain hive
/// while new and when full, the bees while they fill it.
fn plant_job(obj: u16, stage: u8) -> Option<usize> {
    if !is_plant(obj) {
        return None;
    }
    known(obj)?.stages[usize::from(stage).min(ROTTEN)]
}

/// Animation job to show for a placed object of type `obj`.
pub(crate) fn object_job(gfx: &GfxFile, obj: usize) -> Option<usize> {
    let known = known(u16::try_from(obj).ok()?)?;
    if let Some(j) = known.grown {
        return Some(j);
    }
    let sil = gfx.sil.as_ref()?;
    let off = *sil.offsets.get(obj)?;
    (off != 0).then(|| (off as usize - 20) / 4)
}

/// The last stage of a plant.
const ROTTEN: usize = 5;

/// The jobs of a type of objects that have names.
struct Known {
    grown: Option<usize>,
    /// Of a plant, by its stage.
    stages: [Option<usize>; ROTTEN + 1],
}

/// Looked up by name once: this is asked for everything on the land in every picture, and far
/// zoomed out that is tens of thousands of trees.
fn known(obj: u16) -> Option<&'static Known> {
    static ALL: OnceLock<Vec<Option<Known>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let of = |obj: u16| {
            let name = defines::name(MAP_OBJECT_TYPES, obj.into())?;
            let grown = named_job(name, "GROWNUP");
            let stage = |stage: usize| if is_plant(obj) { stage_job(name, obj, stage as u8) } else { None };
            Some(Known { grown, stages: std::array::from_fn(stage) })
        };
        let last = MAP_OBJECT_TYPES.iter().filter_map(|e| u16::try_from(e.0).ok()).max().unwrap_or(0);
        (0..=last).map(of).collect()
    });
    all.get(usize::from(obj))?.as_ref()
}

fn named_job(name: &str, suffix: &str) -> Option<usize> {
    defines::value(MAP_OBJECT_ANIMATION_JOBS, &format!("{name}_{suffix}")).map(|j| j as usize)
}

fn stage_job(name: &str, obj: u16, stage: u8) -> Option<usize> {
    let job = |suffix: &str| named_job(name, suffix);
    if obj == wusel_game::ids::object::SHADOW_HERB {
        return job(match stage {
            0 => "GROW",
            1 | 2 => "GROWNUP",
            _ => "ROT",
        });
    }
    if obj == wusel_game::ids::object::HIVE {
        return job(if (1..3).contains(&stage) { "GROW" } else { "FULL" });
    }
    match stage {
        0..=2 => job(&format!("GROW_{:02}", stage + 1)),
        3 => job("GROWNUP"),
        4 => job("CUT").or_else(|| job("ROT")),
        _ => job("ROT").or_else(|| job("CUT")),
    }
}

pub struct PlacedSprite {
    pub sprite: SpriteRef,
    pub at: [f32; 2],
    /// Sort key: map row, then column.
    pub order: (u32, u32),
}

/// What plays once and then stays as it is: felled trees and the shadow herbs of dark
/// gardeners, as (cell, stage) → tick when the renderer saw it first. Entries of what moved on
/// are dropped.
#[derive(Default)]
pub struct TreeFalls(HashMap<(usize, u8), u32>);

/// Object type `MINESET1`: how rocks look. The types of the map file (one per size) have
/// pictures for the editor only, without a shadow.
const ROCK: usize = 41;

/// Tree stage that plays the falling animation, and the first stage of the
/// stump's disappearing (one frame per stage from there on).
const STAGE_FALLING: u8 = 4;
const STAGE_DISAPPEAR: u8 = 10;

/// Decoration objects (trees, stones, plants; `standing`: where any are) of the visible cells: rows
/// `y0..y1`, and per row the columns `x0(y)..x0(y)+cols`. `anim_tick` drives
/// the object animations (one frame per tick, phase-shifted per cell). `elsewhere`: what stands in
/// this cell is drawn by somebody else, or cannot be seen.
#[allow(clippy::too_many_arguments)]
pub fn deco_sprites(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    cache: &mut SpriteCache,
    sets: &mut Sets,
    world: &wusel_game::world::World,
    standing: &Cells<u16>,
    rows: (i32, i32),
    x0: impl Fn(i32) -> i32,
    cols: i32,
    anim_tick: u32,
    falls: &mut TreeFalls,
    elsewhere: impl Fn(Pos, usize) -> bool,
    out: &mut Vec<PlacedSprite>,
) {
    let Some(gfx) = sets.get(OBJECTS_SET) else {
        return;
    };
    let w = world.w;
    falls.0.retain(|&(i, stage), t0| {
        i < world.deco_stage.len()
            && world.deco_stage[i] == stage
            && anim_tick.wrapping_sub(*t0) < 10_000
    });
    for y in rows.0..rows.1 {
        let xs = x0(y);
        for &x in standing.row(y, xs, xs + cols) {
            let i = (y * w + x) as usize;
            let obj = world.deco[i];
            if elsewhere(Pos::new(x, y), i) {
                continue;
            }
            let stage = world.deco_stage[i];
            // a rock: one type for all, a direction for every number of stones
            let rock = wusel_game::nature::stone_size(obj);
            let kind = rock.map_or(obj as usize, |_| ROCK);
            let Some(mut job) = plant_job(obj, stage).or_else(|| object_job(gfx, kind)) else {
                continue;
            };
            let tree = wusel_game::nature::is_tree(obj);
            if tree {
                // the stage selects the job: grow 0..2, grown 3, felled 4..10
                job = job.saturating_sub(3) + stage.min(STAGE_DISAPPEAR) as usize;
            }
            let frames = gfx.frame_count(job, 0).max(1);
            let herb = obj == wusel_game::ids::object::SHADOW_HERB;
            let frame = if tree && stage == STAGE_FALLING || herb && stage != 2 {
                // falls once and stays down
                let t0 = *falls.0.entry((i, stage)).or_insert(anim_tick);
                (anim_tick.wrapping_sub(t0) as usize).min(frames - 1)
            } else if herb {
                frames - 1
            } else if tree && stage >= STAGE_DISAPPEAR {
                // the stump fades one frame per stage
                ((stage - STAGE_DISAPPEAR) as usize).min(frames - 1)
            } else if is_plant(obj) && stage != 3 {
                // growing, cut, rotten: one still image; hives buzz
                // while they grow
                if obj == wusel_game::ids::object::HIVE {
                    (anim_tick as usize) % frames
                } else {
                    0
                }
            } else {
                // one frame per tick, phase-shifted per cell
                let phase = (x * 7 + y * 13) as u32;
                ((anim_tick + phase) as usize) % frames
            };
            let Some(image) = gfx.frame(job, rock.unwrap_or(0) as usize, frame) else {
                continue;
            };
            let Some(sprite) = cache.get(device, queue, gfx, image, 0) else {
                continue;
            };
            out.push(PlacedSprite {
                sprite,
                at: point_pos(x as u32, y as u32, world.height[i]),
                order: (y as u32 * 4, x as u32),
            });
        }
    }
}

/// Object jobs of the wave slots 0–8.
const WAVE_JOBS: [usize; 9] = [525, 524, 529, 528, 527, 526, 530, 531, 532];

/// First `rand` value after `srand(seed)` of the original's C runtime.
fn crt_rand(seed: u32) -> u32 {
    (seed.wrapping_mul(214013).wrapping_add(2531011) >> 16) & 0x7FFF
}

/// Wave slot and anchor shift (world pixels, from the cell's vertex) for
/// cell (x, y) of ground type `t`, or None. `vis(dx, dy)` tells whether the
/// cell at that offset is visible enough (fog shade > 58).
fn wave_at(
    x: i32,
    y: i32,
    [width, height]: [i32; 2],
    t: u8,
    vis: impl Fn(i32, i32) -> bool,
) -> Option<(usize, [f32; 2])> {
    if x < 4 || y < 2 || x > width - 7 || y > height - 9 {
        return None;
    }
    let r = || crt_rand((y * width + x) as u32);
    let (w, shift) = match t {
        1 => {
            if x & 2 != 0 && y & 3 == 3 {
                return None;
            }
            ((r() % 5 + 4) as usize, -1.0)
        }
        2..=4 => {
            if x & 2 == 0 || y & 2 == 0 {
                return None;
            }
            let w = (r() % 6).max(2) as usize;
            if x > 3 && !vis(-3, 0) {
                return None;
            }
            (w, if w == 3 { -3.0 } else { -1.0 })
        }
        5..=7 => {
            if x & 2 == 0 || y & 3 != 3 {
                return None;
            }
            let w = (r() % 6) as usize;
            let ok = if w == 0 {
                x <= width - 13
                    && y <= height - 8
                    && (x <= 6 || vis(-6, 0))
                    && (x >= width - 8 || vis(8, 0))
                    && (y >= height - 2 || vis(0, 2))
            } else {
                (x <= 4 || vis(-4, 0))
                    && (x >= width - 3 || vis(3, 0))
                    && (y >= height - 1 || vis(0, 1))
            };
            if !ok {
                return None;
            }
            (w, -3.0)
        }
        _ => return None,
    };
    if !vis(0, 0) {
        return None;
    }
    // the routine's shifts are (−W, −H) and (−3W, −H) from its cell
    // position; measured against the original, with this port's object
    // anchor (the vertex) that lands at (0, −2) and (−2W, −2)
    Some((w, [(shift + 1.0) * TILE_W, -2.0]))
}

/// The wave at a cell of a map without fog: its job and anchor shift.
pub(crate) fn wave_job(x: i32, y: i32, size: [i32; 2], ground: u8) -> Option<(usize, [f32; 2])> {
    wave_at(x, y, size, ground, |_, _| true).map(|(slot, shift)| (WAVE_JOBS[slot], shift))
}

/// Animated foam sprites on water, with the fog value of their cell.
/// `fog(x, y)` is the displayed fog value (0..7) of a cell; `waves`: where any may be.
#[allow(clippy::too_many_arguments)]
pub fn wave_sprites(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    cache: &mut SpriteCache,
    sets: &mut Sets,
    world: &wusel_game::world::World,
    waves: &Cells<u8>,
    rows: (i32, i32),
    x0: impl Fn(i32) -> i32,
    cols: i32,
    tick: u32,
    fog: impl Fn(i32, i32) -> u8,
    out: &mut Vec<(PlacedSprite, u8)>,
) {
    let Some(gfx) = sets.get(OBJECTS_SET) else {
        return;
    };
    let (w, h) = (world.w, world.h);
    // fog shade > 58 (fog values 0..3)
    let visible = |x: i32, y: i32| fog(x, y) <= 3;
    for y in rows.0..rows.1 {
        // waves reach up to ~7 cells left and ~3 cells right of their cell
        let xs = x0(y) - 4;
        for &x in waves.row(y, xs, xs + cols + 12) {
            let i = (y * w + x) as usize;
            if world.shade[i] & 0x20 != 0 {
                continue;
            }
            let Some((w, shift)) = wave_at(x, y, [w, h], world.ground[i], |dx, dy| {
                visible(x + dx, y + dy)
            }) else {
                continue;
            };
            let job = WAVE_JOBS[w];
            let frames = gfx.frame_count(job, 0).max(1);
            let frame = (tick.wrapping_add(y as u32) as usize) % frames;
            let Some(image) = gfx.frame(job, 0, frame) else {
                continue;
            };
            let Some(sprite) = cache.get(device, queue, gfx, image, 0) else {
                continue;
            };
            let p = point_pos(x as u32, y as u32, 0);
            out.push((
                PlacedSprite {
                    sprite,
                    at: [p[0] + shift[0], p[1] + shift[1]],
                    order: (y as u32 * 4, x as u32),
                },
                fog(x, y),
            ));
        }
    }
}

/// Lazily opened sprite sets.
pub struct Sets {
    dir: std::path::PathBuf,
    open: HashMap<u32, Option<GfxFile>>,
    /// The effects of the game and of its add-ons with see-through pictures, where there are some.
    smooth: [Option<Option<GfxFile>>; 2],
}

impl Sets {
    pub fn new(dir: &std::path::Path) -> Self {
        Self {
            dir: dir.to_owned(),
            open: HashMap::new(),
            smooth: [None, None],
        }
    }

    /// Smoke, fire and the like; `addon`: those the add-ons brought.
    pub fn effects(&mut self, addon: bool) -> Option<&GfxFile> {
        let (smooth, plain) = if addon { (36, 37) } else { (4, 6) };
        let dir = &self.dir;
        let there = self.smooth[usize::from(addon)].get_or_insert_with(|| {
            GfxFile::open_smooth(dir, smooth).inspect_err(|e| log::info!("gfx set {plain} instead of {smooth}: {e}")).ok()
        });
        if there.is_none() {
            return self.get(plain);
        }
        self.smooth[usize::from(addon)].as_ref()?.as_ref()
    }

    pub fn get(&mut self, n: u32) -> Option<&GfxFile> {
        self.open
            .entry(n)
            .or_insert_with(|| match GfxFile::open(&self.dir, n) {
                Ok(g) => Some(g),
                Err(e) => {
                    log::warn!("gfx set {n}: {e}");
                    None
                }
            })
            .as_ref()
    }
}

/// First job of job group `group` (`.sil`) that has a frame in direction `dir`.
pub fn group_job(gfx: &GfxFile, group: usize, dir: usize) -> Option<usize> {
    let sil = gfx.sil.as_ref()?;
    let first = (*sil.offsets.get(group)? as usize).checked_sub(20)? / 4;
    let end = sil
        .offsets
        .iter()
        .map(|&o| o as usize)
        .filter(|&o| o > first * 4 + 20)
        .min()
        .map_or(gfx.job_count(), |o| (o - 20) / 4);
    (first..end).find(|&j| gfx.first_frame(j, dir).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crt_rand_matches_msvc() {
        // srand(1); rand() == 41, srand(0); rand() == 38 (Microsoft CRT)
        assert_eq!(crt_rand(1), 41);
        assert_eq!(crt_rand(0), 38);
    }

    #[test]
    fn waves_only_on_water_levels() {
        let all = |_: i32, _: i32| true;
        for t in [0u8, 8, 16, 48] {
            for y in 0..64 {
                for x in 0..64 {
                    assert!(wave_at(x, y, [128, 128], t, all).is_none());
                }
            }
        }
        let n = |t: u8| {
            (0..64)
                .flat_map(|y| (0..64).map(move |x| (x, y)))
                .filter(|&(x, y)| wave_at(x, y, [128, 128], t, all).is_some())
                .count()
        };
        assert!(n(1) > 0 && n(3) > 0 && n(7) > 0);
    }
}
