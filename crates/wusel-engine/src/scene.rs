//! What is on screen: the landscape and the live game.

use crate::ahead::Ahead;
use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::disguise;
use crate::guise::{self, Brush, Spot, Whose};
use crate::landscape::{self, LandscapeMesh, LandscapePipeline};
use crate::objects::{self, Sets, SpriteCache};
use crate::session::Session;
use wusel_gpu::Other as _;
use wusel_gpu::stays::Stays;
use crate::sprite::{Batch, SpritePipeline, SpriteRef};
use self::alike::{Alike, Fit};
use anyhow::{Context, Result};
use wusel_formats::install;
use wusel_formats::map::{Landscape, Tile};
use wusel_game::dark::set::look;
use wusel_game::entity::{Entity, Id, Kind};
use wusel_game::game::{Command, Game, BEAT};
use wusel_game::grid::Pos;
use wusel_game::world::World;
use wusel_input::speed::{self, Pace, RANGE};
use wusel_match::{GameId, Match};
use wusel_players::sites::{self, Palette};

mod alike;
mod along;
mod ahead_of_need;
mod area;
mod back;
mod boats;
mod castle;
mod depth;
mod extra;
mod eye;
mod first;
pub mod hand;
mod damage;
mod house_signs;
mod hulls;
mod large_map;
mod like;
mod many;
mod marks;
mod near_work;
pub(crate) mod phone;
mod preview;
pub mod ring;
mod signals;
mod solid;
mod solid_marks;
mod steer;
mod stops;
mod strongest;
mod ways;
pub(crate) mod stuck;
pub mod window;
pub(crate) mod work;

/// Where a building's composite takes its worker's settler patch.
struct WorkerSlot {
    building: Id,
    /// Index in the draw list (before the building's later overlays).
    index: usize,
    order: (u32, u32),
}

/// One sprite to draw this frame (optionally only its bottom part).
pub(crate) struct Draw {
    pub sprite: SpriteRef,
    pub at: [f32; 2],
    pub order: (u32, u32),
    pub fraction: f32,
    pub tint: [u8; 4],
}

/// The order of the pearls that mark places: above people, trees, houses and ships, below what flies
/// over them.
const PEARLS: (u32, u32) = (u32::MAX, 1);

/// Where in the sweep over the cells something is drawn, as one number: 30 bits of the row, 32 of
/// the column, 2 of the layer.
fn place_in_sweep((row, x): (u32, u32)) -> u64 {
    let (x, layer) = match row % 4 {
        _ if row == u32::MAX => (x, 0),
        3 => (u32::MAX, 3),
        layer => (x, layer.min(1)),
    };
    u64::from(row / 4) << 34 | u64::from(x) << 2 | u64::from(layer)
}

/// Sprite tint for a fog value; None = not drawn.
fn fog_tint(v: u8) -> Option<[u8; 4]> {
    fog_tint_at(v, true)
}

/// Sprite tint for a cell's fog value: the grey s of the fog value,
/// multiplied in display space (so linear (s/255)^2.2); entities
/// (settlers, buildings, vehicles, border stones) are drawn only at fog <
/// 3, deco objects and piles up to fog 5.
fn fog_tint_at(v: u8, deco: bool) -> Option<[u8; 4]> {
    // (worked out once: every sprite of every picture asks)
    static LIGHT: std::sync::OnceLock<[u8; 6]> = std::sync::OnceLock::new();
    let limit = if deco { 6 } else { 3 };
    if v >= limit {
        return None;
    }
    let light = LIGHT.get_or_init(|| {
        std::array::from_fn(|v| {
            let s = f32::from(crate::landscape::FOG_SHADE[v]) / 255.0;
            (s.powf(2.2) * 255.0).round() as u8
        })
    });
    let l = light[usize::from(v)];
    Some([l, l, l, 255])
}

/// What stands on a field in this cell, if its owner looks like a people of Settlers III.
fn planted(w: &World, whose: &Whose, i: usize) -> Option<wusel_looks::s3_for_s4::Plant> {
    let object = Some(w.deco[i]).filter(|&o| objects::is_plant(o))?;
    wusel_looks::s3_for_s4::plant(object, w.deco_stage[i], whose.get(w.owner[i])?)
}

/// The clock of the wind, as fast as a match at normal speed: 14 a second.
fn gusts(ms: f64) -> u32 {
    (ms * 0.014) as u32
}

/// The fog over what grows and lies on a field. With the option `stones_in_fog` a stone that can be
/// quarried is never darker than at the third step, wherever somebody has been.
pub(crate) fn fog_over(v: u8, object: u16, stones: bool) -> u8 {
    let stone = stones && v < 7 && wusel_game::nature::stone_size(object).is_some();
    if stone { v.min(3) } else { v }
}

fn object_tint(v: u8, object: u16, stones: bool) -> Option<[u8; 4]> {
    fog_tint(fog_over(v, object, stones))
}

/// The landscape to draw; the fog value goes into gfx bits 3–5 of each
/// cell.
fn landscape_of(w: &World, fog: Option<&wusel_game::fog::Fog>) -> Landscape {
    Landscape {
        w: w.w as u32,
        h: w.h as u32,
        tiles: (0..w.cells()).map(|i| tile_of(w, fog, i)).collect(),
    }
}

fn tile_of(w: &World, fog: Option<&wusel_game::fog::Fog>, i: usize) -> Tile {
    Tile {
        height: w.height[i],
        terrain: w.ground[i],
        sub: w.shade[i],
        flags: 0x40 | fog.map_or(0, |f| (f.shown[i].min(7)) << 3),
    }
}

/// Vehicle gfx: set 30 + tribe (the Dark Tribe has none: Roman set), first
/// job of each vehicle type (groups 0, 1, 10, 19, 28, 37).
pub(crate) fn vehicle_set(tribe: u8) -> u32 {
    match wusel_game::folk::kin(tribe) {
        3 => 30,
        t => 30 + u32::from(t),
    }
}

/// The picture of a cart until its donkey has come.
const CART_BUILD: usize = 46;

pub fn vehicle_job(vtype: u8) -> usize {
    [0usize, 1, 10, 19, 28, 37][(vtype as usize).min(5)]
}

/// Share of a vehicle under construction that is built (0..1).
pub fn vehicle_progress(
    g: &Game,
    e: &wusel_game::entity::Entity,
    v: &wusel_game::vehicle::Vehicle,
) -> f32 {
    if v.ready() {
        return 1.0;
    }
    let total = g
        .vehicle_info(e.tribe, v.vtype)
        .map_or(2, |i| (i.boards + i.iron).max(1)) as f32;
    (1.0 - (v.need[0] as f32 + v.need[1] as f32) / total).clamp(0.0, 1.0)
}

/// Interpolated world pixel of a vehicle.
fn vehicle_at(g: &Game, pos: Pos, v: &wusel_game::vehicle::Vehicle, tick_f: f32) -> ([f32; 2], f32) {
    let w = &g.world;
    let hpos = |p: Pos| landscape::point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
    let (a, b) = (hpos(v.from), hpos(pos));
    let t = if v.step_ticks == 0 || !w.inside(v.from) {
        1.0
    } else {
        ((tick_f - v.step_start as f32) / v.step_ticks as f32).clamp(0.0, 1.0)
    };
    let row = v.from.y as f32 + (pos.y - v.from.y) as f32 * t;
    ([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], row)
}

/// After the whole sweep, among themselves in the order of the cells they belong to.
fn deferred(p: Pos) -> (u32, u32) {
    (u32::MAX, p.y as u32 * 65536 + p.x as u32)
}

/// Butterflies, birds and seagulls are above everything on land and water: only that
/// makes them look as if they flew high. `p`: where they come from.
fn above_all(p: Pos) -> (u32, u32) {
    let (row, x) = deferred(p);
    (row, 1 << 31 | x)
}

/// Vehicles are sorted at their centre cell (the one holding their id); for what lies beside a
/// ship see [`depth`].
fn vehicle_order(p: Pos) -> (u32, u32) {
    (p.y as u32 * 4 + 1, p.x as u32)
}

/// The draw order of a house's footbridge and of who works on it: in the row that the picture's lower
/// edge is in. Who stands below that is before it, as is a ship there.
fn bridge_order(house: Pos, bridge: Option<&SpriteRef>) -> (u32, u32) {
    // (below it there is water to be seen, and a shadow)
    const WET: f32 = 15.0;
    let down = bridge.map_or(0.0, |b| (b.offset[1] + b.size[1] - WET) / landscape::TILE_H);
    ((house.y + down.max(0.0) as i32) as u32 * 4 + 2, house.x as u32)
}

/// `DONKEY_STAND`: a donkey with nothing to do.
const DONKEY_STANDS: usize = 337;

/// Sprites of one vehicle: body (moving, firing or under construction) and
/// the bow wave of moving ships (job). Frame of an animated building patch
/// at game tick `tick`: one step per game tick, Roman and Viking buildings
/// every 3rd. Frame of a walking settler: frame 0 is the standing pose,
/// shown only when he stands; while he walks the frame steps once per tick
/// through 1..N−1, continuing across steps.
fn walk_frame(age: usize, frames: usize) -> usize {
    if frames <= 1 {
        0
    } else {
        1 + age % (frames - 1)
    }
}

/// Idle carriers pass the time: about once in a minute or two one of them sniffs, reads the
/// paper … Only to look at, the game knows nothing of it. (Animation, tick it began at.)
pub(crate) fn pastime(g: &Game, e: &wusel_game::entity::Entity, s: &wusel_game::entity::Settler, tick: u32) -> Option<(u16, u32)> {
    const EVERY: u32 = 1125;
    if s.stype != wusel_game::ids::settler::CARRIER
        || !matches!(s.activity, wusel_game::entity::Activity::Idle)
        || s.strike
        || s.anim != 0
        || s.carrying != 0
        || tick < s.step_start + s.step_ticks as u32
    {
        return None;
    }
    let idle = tick.checked_sub(s.idle_since)?;
    let round = idle / EVERY;
    let draw = (e.uid ^ round.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
    let begin = s.idle_since + round * EVERY + 300 + (draw >> 8) % 600;
    let rules = g.rules();
    let anim = rules.names().g(["C_IDLE1", "C_IDLE2", "C_IDLE3"][(draw >> 24) as usize % 3]);
    // (a step meanwhile ends it)
    let playing = begin >= s.step_start && (begin..begin + rules.frames(e.tribe, anim, s.dir as i32)).contains(&tick);
    (anim > 0 && playing).then_some((anim as u16, begin))
}

/// `WUSEL_DEBUG_TRACE_ID`: log how this settler is drawn, frame by frame.
fn trace_id() -> Option<u32> {
    static T: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var("WUSEL_DEBUG_TRACE_ID").ok()?.parse().ok())
}

/// House kinds whose role draws the piles marked `patch` with the building
/// (pile patches of the composite) instead of on their own cells; the
/// production, gather and barrack roles create all their piles as plain
/// cell piles.
fn patch_piles_kind(kind: i32) -> bool {
    use wusel_game::ids::house;
    matches!(
        kind,
        house::WORKUP
            | house::ANIMALRANCH
            | house::WORKSHOP
            | house::MINE
            | house::FARM
            | house::STORAGE
            | house::TRADE
            | house::SMALLTEMPLE
    )
}

/// House kinds whose role draws its worker as a settler patch of the
/// building while he works around it at virtual positions.
fn patch_worker_kind(kind: i32) -> bool {
    use wusel_game::ids::house;
    matches!(
        kind,
        house::SIMPLE
            | house::WORKUP
            | house::ANIMALRANCH
            | house::PRODUCTION
            | house::WORKSHOP
            | house::MINE
            | house::SMALLTEMPLE
    )
}

/// Pixel offset of a pile that is drawn as a pile patch of its finished
/// building (relative to the building's anchor), None for a cell pile.
fn pile_patch(g: &Game, pos: Pos, p: &wusel_game::entity::Pile) -> Option<(i32, i32)> {
    if p.building == 0 {
        return None;
    }
    let be = g.entities.get(p.building)?;
    let Kind::Building(b) = &be.kind else {
        return None;
    };
    if b.site.is_some() {
        return None;
    }
    let rules = g.rules();
    let info = rules.data.buildings.get(be.tribe as usize)?.get(&(b.btype as i32))?;
    if !patch_piles_kind(info.house_kind) {
        return None;
    }
    info.piles
        .iter()
        .find(|slot| slot.patch && be.pos.offset(slot.offset.0, slot.offset.1) == pos)
        .map(|slot| slot.pixel_offset)
}

/// The building whose composite draws this settler: its worker while he
/// is at a virtual position relative to the building.
fn worker_patch(
    g: &Game,
    id: Id,
    s: &wusel_game::entity::Settler,
) -> Option<Id> {
    s.vpos?;
    let wusel_game::entity::Activity::Job(run) = &s.activity else {
        return None;
    };
    let be = g.entities.get(run.building)?;
    let Kind::Building(b) = &be.kind else {
        return None;
    };
    if b.site.is_some() || b.worker != id || run.anchor != be.pos {
        return None;
    }
    let rules = g.rules();
    let info = rules.data.buildings.get(be.tribe as usize)?.get(&(b.btype as i32))?;
    patch_worker_kind(info.house_kind).then_some(run.building)
}


/// Overlays of a finished building: soldiers seated on a military
/// building, then the mini flag (civil, animated) or the standard with
/// the owner's emblem (military buildings and castles). `people`: whose
/// pictures of Settlers III it has; then only goods and worker are left to do. `alike`: whose
/// look the tribes have otherwise.
#[allow(clippy::too_many_arguments)]
fn building_overlays(
    sprites: &mut SpriteCache,
    sets: &mut Sets,
    gpu: &Gpu,
    g: &Game,
    e: &wusel_game::entity::Entity,
    b: &wusel_game::entity::Building,
    at: [f32; 2],
    order: (u32, u32),
    tint: [u8; 4],
    selected: bool,
    people: Option<wusel_formats_s3::contents::People>,
    alike: Alike,
    moving: &crate::moving::Moving,
    out: &mut Vec<Draw>,
    worker_slots: &mut Vec<WorkerSlot>,
) {
    use wusel_game::ids::house;
    use wusel_game::entity::RoleState;
    let Some(info) = g.building_info(e.tribe, b.btype) else {
        return;
    };
    let pusher = |out: &mut Vec<Draw>, sprite: SpriteRef, off: (i32, i32)| {
        out.push(Draw {
            sprite,
            at: [at[0] + off.0 as f32, at[1] + off.1 as f32],
            order,
            fraction: 1.0,
            tint,
        });
    };
    let mut push = |sprite: SpriteRef, off: (i32, i32)| pusher(out, sprite, off);
    let military = matches!(info.house_kind, house::MILITARY | house::CASTLE);
    let tower = g.mil.towers.get(&e.id);
    // parts of the house that move
    let mut patch_sprites: Vec<(i32, SpriteRef)> = Vec::new();
    let rules = g.rules();
    let other = if people.is_none() { alike.house(&rules.data, sets, e.tribe, b.btype) } else { None };
    let shown = other.as_ref().map_or(&info, |o| o.info);
    let fit = other.as_ref().map_or(Fit::OWN, |o| o.fit);
    let set = other.as_ref().map_or_else(|| look(e.tribe, b.btype).tribe, |o| o.tribe);
    if let (None, Some(gfx)) = (people, sets.get(10 + u32::from(set))) {
        let mut show = |slot: i32, picture: usize| {
            if let Some(sp) = sprites.get(&gpu.device, &gpu.queue, gfx, picture, e.owner.saturating_sub(1)) {
                patch_sprites.push((slot, fit.sized(sp)));
            }
        };
        let layer = |job: i32| gfx.layer_frames(usize::try_from(job).ok()?);
        if b.btype == wusel_game::dark::bt::MUSHROOM_FARM {
            // open for spores, the spores flow in, the sphere grows
            use wusel_game::dark::FarmPhase::{Flow, Open};
            for p in &info.patches {
                let Some((farm, (first, frames))) = g.dark.farms.get(&e.id).zip(layer(p.job)) else { continue };
                let runs = |phase| (farm.phase == phase).then(|| (g.tick - farm.since) as usize % frames);
                let shown = match p.slot {
                    0 => runs(Open),
                    1 => runs(Flow),
                    _ => (usize::from(farm.sphere) % (frames + 1)).checked_sub(1),
                };
                if let Some(frame) = shown {
                    show(p.slot, first + frame);
                }
            }
        } else {
            let mut frames = |job: i32| layer(job).map_or(1, |l| l.1);
            let evenly = b.btype == wusel_game::ids::building::MILL;
            let parts = if other.is_some() {
                moving.alike(e, b, &info, shown, set, g.tick, &mut frames)
            } else if evenly {
                moving.evenly(e, b, &info, set, g.tick, &mut frames)
            } else {
                moving.parts(e, b, &info, set, g.tick, &mut frames)
            };
            for p in parts {
                if let Some((first, _)) = layer(p.job) {
                    show(p.slot, first + p.frame);
                }
            }
        }
    }
    patch_sprites.sort_by_key(|(slot, _)| *slot);
    for (_, sp) in patch_sprites.iter().filter(|(slot, _)| (0..=3).contains(slot)) {
        push(*sp, fit.at((0, 0)));
    }
    // pile patches: goods on the building's `patch` piles
    if let Some(gfx) = sets.get(3) {
        for &pid in &b.piles {
            let Some(pe) = g.entities.get(pid) else { continue };
            let Kind::Pile(p) = &pe.kind else { continue };
            if p.amount == 0 {
                continue;
            }
            let Some(off) = pile_patch(g, pe.pos, p) else { continue };
            if let Some(people) = people {
                let at = [at[0] + off.0 as f32, at[1] + off.1 as f32];
                let spot = Spot { at, order, tint, color: 0 };
                if Brush::new(sprites, gpu, out).is_some_and(|mut b| b.stack(spot, people, p.good, p.amount)) {
                    continue;
                }
            }
            let Some(image) = gfx.frame(wusel_game::folk::good_like(p.good) as usize, (p.amount.clamp(1, 8) - 1) as usize, 0)
            else {
                continue;
            };
            if let Some(sp) = sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) {
                pusher(out, sp, off);
            }
        }
    }
    // settler patch: the worker at a virtual position comes here; the one of slot 20
    // (shipyards) stands on the pier, see below
    let on_pier = info.patch_settler_slot == 20;
    if !on_pier {
        worker_slots.push(WorkerSlot { building: e.id, index: out.len(), order });
    }
    let mut push = |sprite: SpriteRef, off: (i32, i32)| pusher(out, sprite, off);
    // tower soldiers: settler patch = slot index, idle frame 0 facing the
    // slot direction; bowmen move while they shoot or throw stones; the door
    // guard stands on the map instead. A tower that was taken stays as it was built, those in it
    // look like their own people
    if let (true, None, Some(t)) = (military, people, tower) {
        for (i, &sid) in t.slots.iter().enumerate() {
            if sid == 0 || sid == t.guard {
                continue;
            }
            let (Some(se), Some(spot)) = (g.entities.get(sid), shown.soldiers.get(i).or(info.soldiers.get(i))) else {
                continue;
            };
            let Kind::Settler(st) = &se.kind else { continue };
            let like = alike.soldier(sets, se.tribe, st.stype);
            let Some(gfx) = sets.get(20 + u32::from(like)) else { continue };
            let shooting = (st.anim > 0).then_some((usize::from(st.anim), usize::from(st.dir)));
            let (job, dir, frame) = match shooting.filter(|&(job, dir)| gfx.first_frame(job, dir).is_some()) {
                Some((job, dir)) => (job, dir, g.tick.saturating_sub(st.anim_start) as usize % gfx.frame_count(job, dir).max(1)),
                None => {
                    let dir = spot.direction.rem_euclid(6) as usize;
                    let Some(job) = objects::group_job(gfx, wusel_game::folk::moves_like(st.stype) as usize, dir) else {
                        continue;
                    };
                    (job, dir, 0)
                }
            };
            let Some(image) = gfx.frame(job, dir, frame) else { continue };
            if let Some(sp) = sprites.get(&gpu.device, &gpu.queue, gfx, image, e.owner.saturating_sub(1)) {
                push(sp, fit.at(spot.offset));
            }
        }
    }
    for (_, sp) in patch_sprites.iter().filter(|(slot, _)| *slot >= 5) {
        push(*sp, fit.at((0, 0)));
    }
    // patch 4 is the footbridge of a port or shipyard: it lies farther down than the house
    let later: Vec<SpriteRef> = patch_sprites
        .iter()
        .filter(|(slot, _)| *slot == 4)
        .map(|(_, sp)| *sp)
        .collect();
    let inhabited = if military {
        tower.is_some_and(|t| t.occupied)
    } else {
        matches!(
            info.house_kind,
            house::SIMPLE
                | house::WORKUP
                | house::ANIMALRANCH
                | house::PRODUCTION
                | house::WORKSHOP
                | house::GATHER
                | house::MINE
                | house::FARM
                | 9 // LOOKOUTTOWER
                | house::TRADE
                | house::SMALLTEMPLE
        ) && b.worker != 0
            && !matches!(b.role, RoleState::NeedWorker | RoleState::WorkerComing)
    };
    if inhabited && people.is_none() {
        draw_flag(sprites, sets, gpu, g, e, b, military, fit.at(shown.miniflag), &mut push);
    }
    // smoke over the chimney, steam over the oven
    if let (None, Some(gfx)) = (people, sets.effects(false)) {
        let way = |job| (0..gfx.directions()).find(|&d| gfx.first_frame(job, d).is_some()).unwrap_or(0);
        let frames = |job| gfx.frame_count(job, way(job));
        let smoke = match &other {
            Some(o) => moving.smoke_alike(&rules.data, e, o.tribe, g.tick, frames).map(|(job, frame, off)| (job, frame, fit.at(off))),
            None => moving.smoke(e, g.tick, frames),
        };
        if let Some((job, frame, off)) = smoke
            && let Some(image) = gfx.frame(job, way(job), frame)
            && let Some(sp) = sprites.get(&gpu.device, &gpu.queue, gfx, image, 0)
        {
            push(sp, off);
        }
    }
    if selected {
        out.extend(frame_round(sprites, sets, gpu, at, order, tint));
    }
    let on_bridge = bridge_order(e.pos, later.first());
    for sp in later {
        out.push(Draw {
            sprite: sp,
            at: fit.place(at),
            order: on_bridge,
            fraction: 1.0,
            tint,
        });
    }
    if on_pier {
        worker_slots.push(WorkerSlot { building: e.id, index: out.len(), order: on_bridge });
    }
}

/// The frame round the chosen house (picture 28 of the signs): the last of its pictures.
fn frame_round(sprites: &mut SpriteCache, sets: &mut Sets, gpu: &Gpu, at: [f32; 2], order: (u32, u32), tint: [u8; 4]) -> Option<Draw> {
    let sprite = sprites.get(&gpu.device, &gpu.queue, sets.get(7)?, 28, 0)?;
    Some(Draw { sprite, at, order, fraction: 1.0, tint })
}

/// What there is to see of a building site, and how much of it, from below.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SitePart {
    Scaffold(f32),
    House(f32),
    /// Round the chosen one.
    Frame,
}

/// The parts of a site, those behind first. The first half of the work raises the scaffold, the
/// second half the finished building over it: nothing stands before the builders worked. The frame
/// is there from the beginning (as in the original): so one sees which one is chosen.
fn site_parts(site: &wusel_game::entity::Site, chosen: bool) -> Vec<SitePart> {
    let done = if site.stage >= 5 { site.work_done as f32 / site.work_total.max(1) as f32 } else { 0.0 };
    let scaffold = (done > 0.0).then_some(SitePart::Scaffold((2.0 * done).min(1.0)));
    let house = (done > 0.5).then_some(SitePart::House(2.0 * done - 1.0));
    [scaffold, house, chosen.then_some(SitePart::Frame)].into_iter().flatten().collect()
}

/// Mini flag or standard + emblem of an inhabited building.
#[allow(clippy::too_many_arguments)]
fn draw_flag(
    sprites: &mut SpriteCache,
    sets: &mut Sets,
    gpu: &Gpu,
    g: &Game,
    e: &wusel_game::entity::Entity,
    b: &wusel_game::entity::Building,
    military: bool,
    miniflag: (i32, i32),
    push: &mut impl FnMut(SpriteRef, (i32, i32)),
) {
    let (obj, dir, frame) = if military {
        let obj = match wusel_game::folk::kin(e.tribe) {
            0 => 541,
            1 => 543,
            2 | 4 => 542,
            // the Dark Tribe has none of its own
            _ => 541,
        };
        (obj, 0, 0)
    } else {
        // one global frame counter, one step per game tick
        let c = sprites.worn.drawn(e.owner.saturating_sub(1));
        (544 + c, usize::from(!b.working), g.tick as usize % 12)
    };
    let Some(gfx) = sets.get(5) else { return };
    // 541… are job numbers of set 5 (OBJECT_STANDARTE_*_OBJECT, OBJECT_FLAG0n_OBJECT)
    let job = obj;
    let frames = gfx.frame_count(job, dir).max(1);
    let Some(image) = gfx.frame(job, dir, frame % frames) else {
        return;
    };
    let Some(flag) = sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
        return;
    };
    push(flag, miniflag);
    if military {
        // emblem: the owner's logo (set 1), placed at the standard's
        // top-left minus the logo's own hotspot
        let Some(logos) = sets.get(1) else { return };
        let idx = 2 * sprites.worn.drawn(e.owner.saturating_sub(1));
        if let Some(logo) = sprites.get(&gpu.device, &gpu.queue, logos, idx, 0) {
            let off = (
                miniflag.0 + flag.offset[0] as i32,
                miniflag.1 + flag.offset[1] as i32,
            );
            push(logo, off);
        }
    }
}

/// The sprites of a vehicle; returns which picture of its set it is drawn with.
#[allow(clippy::too_many_arguments)]
fn vehicle_draws(
    sprites: &mut SpriteCache,
    sets: &mut Sets,
    gpu: &Gpu,
    g: &Game,
    e: &wusel_game::entity::Entity,
    v: &wusel_game::vehicle::Vehicle,
    tick_f: f32,
    tint: [u8; 4],
    out: &mut Vec<Draw>,
) -> Option<usize> {
    use wusel_game::vehicle::vt;
    let gfx = sets.get(vehicle_set(e.tribe))?;
    let base = vehicle_job(v.vtype);
    let dir = v.dir as usize % 6;
    let moving = (tick_f - v.step_start as f32) < v.step_ticks as f32;
    let since_fire = tick_f - v.fired as f32;
    let (mut job, mut frame) = (base, 0usize);
    let mut dir = dir;
    let mut fraction = 1.0;
    let turning = v.ready().then(|| v.turn_sub_at(tick_f.max(0.0) as u32)).flatten();
    if let Some(sub) = turning {
        // turn sprite of the sub-direction
        let (letter, d, f) = match sub {
            1 => (Some(4), 2, 0),
            3..=5 => (Some(5), 2, sub as usize - 3),
            7 => (Some(0), 2, 0),
            9 => (Some(1), 2, 0),
            11..=13 => (Some(2), 2, sub as usize - 11),
            15 => (Some(3), 2, 0),
            _ => (
                None,
                wusel_game::vehicle::TURN_SUB.iter().position(|&x| x == sub).unwrap_or(0),
                0,
            ),
        };
        let empty = v.vtype == vt::CART && !v.loaded();
        job = match letter {
            Some(l) if v.vtype == vt::CART => base + 2 + l + if empty { 8 } else { 0 },
            Some(l) => base + 1 + l,
            None => base + empty as usize,
        };
        dir = d;
        frame = f;
    } else if !v.ready() {
        // (a cart has no donkey before it yet)
        if v.vtype == vt::CART {
            (job, dir) = (CART_BUILD, 2);
        }
        fraction = vehicle_progress(g, e, v);
    } else if v.vtype == vt::CART {
        job = if v.loaded() { 37 } else { 38 };
        if moving {
            frame = tick_f.max(0.0) as usize;
        }
    } else if v.vtype == vt::WARMACHINE
        && v.fired > 0
        && since_fire >= 0.0
        && (since_fire as usize) < gfx.frame_count(35, dir).max(1)
    {
        job = 35;
        frame = since_fire as usize;
    } else if moving {
        // war machines animate at half rate
        let rate = if v.vtype == vt::WARMACHINE { 2 } else { 1 };
        frame = tick_f.max(0.0) as usize / rate;
    }
    let frames = gfx.frame_count(job, dir).max(1);
    let image = gfx.frame(job, dir, frame % frames)?;
    let owner = e.owner.saturating_sub(1);
    let sprite = sprites.get(&gpu.device, &gpu.queue, gfx, image, owner)?;
    let (at, _) = vehicle_at(g, e.pos, v, tick_f);
    let order = vehicle_order(e.pos);
    out.push(Draw {
        sprite,
        at,
        order,
        fraction,
        tint,
    });
    if wusel_game::vehicle::is_ship(v.vtype) && v.ready() && moving && turning.is_none() {
        let wave = base + 7;
        let n = gfx.frame_count(wave, dir).max(1);
        if let Some(img) = gfx.frame(wave, dir, tick_f.max(0.0) as usize % n) {
            if let Some(sprite) = sprites.get(&gpu.device, &gpu.queue, gfx, img, owner) {
                out.push(Draw {
                    sprite,
                    at,
                    order,
                    fraction: 1.0,
                    tint,
                });
            }
        }
    }
    Some(image)
}

/// Height of a flying manakopter above the ground (pixels).
const KOPTER_LIFT: f32 = 40.0;

/// The manakopter (dark/kopter.rs;has no own job for it): the gondola of
/// the manakopter hall's work layer (set 13,
/// `BUILDING_MANACOPTERHALL_WORK`) under the rotor of the add-on effects
/// (set 37 job 11), lifted while flying.
#[allow(clippy::too_many_arguments)]
fn kopter_draws(
    sprites: &mut SpriteCache,
    sets: &mut Sets,
    gpu: &Gpu,
    g: &Game,
    e: &wusel_game::entity::Entity,
    s: &wusel_game::entity::Settler,
    tick_f: f32,
    tint: [u8; 4],
    out: &mut Vec<Draw>,
) {
    let w = &g.world;
    let hpos = |p: Pos| landscape::point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
    if !w.inside(e.pos) {
        return;
    }
    let landed = g.dark.kopters.get(&e.id).is_none_or(|k| k.landed);
    let from = if w.inside(s.from) { s.from } else { e.pos };
    let (a, b) = (hpos(from), hpos(e.pos));
    let t = if s.step_ticks == 0 {
        1.0
    } else {
        ((tick_f - s.step_start as f32) / s.step_ticks as f32).clamp(0.0, 1.0)
    };
    let lift = if landed { 0.0 } else { KOPTER_LIFT };
    let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t - lift];
    let row = from.y as f32 + (e.pos.y - from.y) as f32 * t;
    let order = ((row * 4.0) as u32 + 3, e.pos.x as u32);
    let phase = tick_f.max(0.0) as usize;
    // the layer images are frames of the whole hall (467×403 in the HE
    // data) with the gondola at x 88..193, y 199..291: put the gondola's
    // bottom centre on the cell and the rotor's centre over the gondola
    const GONDOLA_FOOT: [f32; 2] = [140.0, 291.0];
    const GONDOLA_H: f32 = 93.0;
    let top = at[1] - GONDOLA_H + 12.0;
    if let Some(gfx) = sets.get(13) {
        if let Some((first, n)) = gfx.layer_frames(287) {
            let frame = if landed { 0 } else { phase / 2 % n.max(1) };
            if let Some(sp) = sprites.get(&gpu.device, &gpu.queue, gfx, first + frame, 0) {
                out.push(Draw {
                    sprite: sp,
                    at: [
                        at[0] - GONDOLA_FOOT[0] - sp.offset[0],
                        at[1] - GONDOLA_FOOT[1] - sp.offset[1] + 6.0,
                    ],
                    order,
                    fraction: 1.0,
                    tint,
                });
            }
        }
    }
    if let Some(gfx) = sets.get(37) {
        let n = gfx.frame_count(11, 0).max(1);
        let frame = if landed { 0 } else { phase % n };
        if let Some(img) = gfx.frame(11, 0, frame) {
            if let Some(sp) = sprites.get(&gpu.device, &gpu.queue, gfx, img, 0) {
                out.push(Draw {
                    sprite: sp,
                    at: [
                        at[0] - sp.size[0] / 2.0 - sp.offset[0],
                        top - sp.size[1] / 2.0 - sp.offset[1],
                    ],
                    order,
                    fraction: 1.0,
                    tint,
                });
            }
        }
    }
}

/// Window pixel of a world pixel.
fn to_screen(cam: &Camera, w: u32, h: u32, p: [f32; 2]) -> [f32; 2] {
    [
        (p[0] - cam.center[0]) * cam.zoom + w as f32 / 2.0,
        (p[1] - cam.center[1]) * cam.zoom + h as f32 / 2.0,
    ]
}

/// `at` moved (by under half a window pixel) so that a sprite drawn there
/// with this `offset` starts on a whole window pixel. Sprites are sampled
/// nearest-texel: at a zoom that is not a whole number, a sprite at a
/// fractional position would have different texel columns and rows doubled
/// every frame as it moves, so walking settlers (most of all a carrier's
/// striped log) seemed to wobble and stutter. An HD picture goes with the
/// original's `offset` too: with its own, the two would be rounded apart, and
/// houses would move by a pixel when the HD graphics are switched.
///
/// The view has to be on whole pixels too ([`Camera::on_pixels`]): the land below glides with it.
pub(crate) fn snap_to_pixels(cam: &Camera, at: [f32; 2], offset: [f32; 2]) -> [f32; 2] {
    let [x, y] = cam.whole([at[0] + offset[0], at[1] + offset[1]]);
    [x - offset[0], y - offset[1]]
}

/// A pass that draws into the whole of `target`.
fn pass<'a>(enc: &'a mut wgpu::CommandEncoder, target: &'a wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>, timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("main"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        timestamp_writes,
        ..Default::default()
    })
}

/// So long a picture may wait for the places of a building that was just chosen.
const PLACES_TIME: std::time::Duration = std::time::Duration::from_millis(3);

/// How far the search for places for the selected building is.
#[derive(Default)]
struct MarkerScan {
    btype: Option<u16>,
    /// Ticks in blocks, and the cells in the picture, when it began.
    epoch: u32,
    seen: [i32; 4],
    /// The next cell to look at, by its number in the picture.
    next: usize,
    done: bool,
    /// Something in the picture has not been looked at yet.
    hurry: bool,
    /// The player's houses and sites when it was last looked: whether they are built, and where.
    houses: Vec<(Pos, u16, bool)>,
}

/// So far around a house that has come or gone the places may be others than before.
const PLACES_NEAR: usize = 20;
/// So many of them are looked at in the picture in which they change. Where more go at once, as when land is lost, the
/// search that goes over all the land does it, a little in each picture.
const AT_ONCE: usize = 2;

/// The player's houses and sites.
fn houses_of(g: &wusel_game::game::Game, player: u8) -> Vec<(Pos, u16, bool)> {
    let one = |e: &wusel_game::entity::Entity| if let Kind::Building(b) = &e.kind { Some((e.pos, b.btype, b.site.is_some())) } else { None };
    let mut all: Vec<_> = g.entities.of(player).filter(|e| e.alive).filter_map(one).collect();
    all.sort_by_key(|h| (h.0.y, h.0.x, h.1, h.2));
    all
}

/// Where a house has come or gone between the two (of a site that is ready nothing more is to be seen).
fn changed_places(before: &[(Pos, u16, bool)], now: &[(Pos, u16, bool)]) -> Vec<Pos> {
    let only = |a: &[(Pos, u16, bool)], b: &[(Pos, u16, bool)]| -> Vec<Pos> {
        let there: std::collections::HashSet<(Pos, u16)> = b.iter().map(|h| (h.0, h.1)).collect();
        a.iter().filter(|h| !there.contains(&(h.0, h.1))).map(|h| h.0).collect()
    };
    let mut all = only(before, now);
    all.extend(only(now, before));
    all
}

pub struct Scene {
    pub land: LandscapeMesh,
    pub land_pipe: LandscapePipeline,
    pub camera: Camera,
    pub session: Session,
    pub(crate) sprites: SpriteCache,
    sharpen: wusel_gpu::sharpen::Sharpen,
    /// The ground of the last picture, where drawing is simple.
    stays: Option<Stays>,
    sets: Sets,
    tree_falls: objects::TreeFalls,
    /// The colours in which the player sees everybody, and what they were found for: what they are to
    /// say, whose eyes, and when (friends become enemies).
    seen: crate::worn::Worn,
    seen_for: Option<(wusel_players::color::By, Option<u8>, u32)>,
    sprite_pipe: SpritePipeline,
    pub(crate) world_version: u64,
    batch: Batch,
    /// The row of cells that each of its sprites belongs to, `u32::MAX`: above everything.
    rows: Vec<u32>,
    /// What stays where it is, as it is drawn from far away; the last picture was one of those.
    far: Option<Box<crate::far::Far>>,
    from_afar: bool,
    /// The ground of the view as well ([`crate::far_ground`]).
    ground_from_afar: bool,
    /// What is drawn now is the window's view.
    in_window: bool,
    /// Every picture is put together as near (`WUSEL_NO_FAR`, to compare the two).
    pub never_far: bool,
    /// The other games in a match with them.
    guests: Option<crate::among::Guests>,
    /// Milliseconds of game time not yet simulated.
    acc_ms: f32,
    /// Local player.
    pub player: u8,
    /// Landscape texture set (2 or 41).
    pub texture_set: u32,
    pub ui: crate::ui::Ui,
    ui_pipe: SpritePipeline,
    pub(crate) ui_batch: Batch,
    /// Cursor position (window pixels) for tooltips.
    pub cursor: (f32, f32),
    /// Placement markers for the selected building: cell → level (1..8).
    markers: std::collections::HashMap<Pos, u8>,
    marker_scan: MarkerScan,
    /// Way of the goods of the market place or port in the panel: (building,
    /// destination, tick block), cells.
    trade_route: ((u32, u32, u32), Vec<Pos>),
    view: (u32, u32),
    minimap: crate::minimap::Minimap,
    /// By its size.
    minimap_sprites: std::collections::HashMap<(u32, u32), SpriteRef>,
    large: large_map::LargeMap,
    /// The interface of a phone.
    phone: Option<Box<crate::ui::phone::Phone>>,
    /// Sound effects and music (silent until `audio.start()`).
    pub audio: crate::audio::Audio,
    /// Fog of war, missiles, angels, unit selection.
    pub mil: crate::mil_view::MilView,
    hand: hand::Hand,
    /// The ring of orders of a finger or a controller.
    ring: Option<ring::Open>,
    signs: signals::Signs,
    ear: crate::told::Ear,
    house_signs: house_signs::Signs,
    damage: damage::Damage,
    stuck: stuck::Sites,
    /// Milliseconds that the wind has blown: what sways in it does not run with the speed of the match.
    wind: f64,
    /// The same of the water, for all views of a split screen.
    pub(crate) water: f64,
    /// Who stands in front of whom in the picture, and the vehicles in it.
    depth: depth::Depth,
    hulls: Vec<hulls::Hull>,
    /// Dots for places to build, with the colours they were made for.
    site_dots: Option<(Palette, [SpriteRef; sites::STEPS])>,
    /// The ways of the selected units, and what they are drawn with: pole and cloth of a flag, rim and dot of a line.
    stops: stops::Known,
    stop_pictures: Option<[SpriteRef; 4]>,
    land_refreshed: std::time::Instant,
    /// Where something stands on the land.
    spots: crate::spots::Spots,
    white: Option<SpriteRef>,
    /// Chat and pause.
    pub net: crate::netui::NetUi,
    /// Touch screen in use: there are buttons for fingers.
    pub touch_ui: bool,
    fingers: crate::fingers::Fingers,
    /// So many pixels of the window is one of the game wide (set by the window code).
    pub stretched: f32,
    /// How large the interface is, see [`crate::panel_size`]; the pixels of the view, those of the
    /// pointer and of the camera are as large.
    pub enlarged: f32,
    /// The size of the view without that.
    screen: (u32, u32),
    /// Touch mode: one finger selects and commands units instead of
    /// panning the map (toggled by the mode button).
    pub select_mode: bool,
    /// The player's carriers on their way to become specialists (they are
    /// selected when done, game_flow.rs).
    pub converting: std::collections::BTreeSet<Id>,
    /// Those who were selected by themselves then, until they get an order.
    pub called: Vec<Id>,
    /// Script output, end of game, autosave (game_flow.rs).
    pub flow: crate::game_flow::Flow,
    /// A menu of the platform's over the game (`Overlay`).
    pub overlay: Option<Box<dyn Overlay>>,
    /// A line of the platform's at the bottom right (what it is doing).
    pub status_line: String,
    /// Held by the platform: the network is served, the game does not run.
    pub hold: bool,
    /// Left for another game: nothing runs any more.
    pub frozen: bool,
    /// Single player: times the normal speed (the `game_speed` option).
    pub speed: f32,
    pub pace: Pace,
    /// What slows it down.
    pub(crate) brake: crate::pulse::Watch,
    /// When the match was last saved or loaded, in its own seconds.
    pub saved_at: u64,
    pub by_itself: crate::savegame::ByItself,
    /// The moment the match runs to as fast as it can.
    pub ahead: Option<Ahead>,
    /// Which button hints to draw (set by the window code each frame).
    pub hints: crate::input::Hints,
    /// A finger was used last, not a mouse or a controller; the land is being dragged. (Set by
    /// the window code, too.)
    pub finger: bool,
    pub scrolling: bool,
    /// The replay being recorded (replay.rs); started on the first tick,
    /// again after a resync replaced the game state.
    pub replay_rec: Option<crate::replay::Recorder>,
    rec_started: bool,
    rec_resyncs: u32,
    /// The platform's own state for this game (achievements, …).
    pub ext: Option<Box<dyn std::any::Any>>,
    /// Replay viewer / spectator: whose view is shown (0: the whole map).
    shown_view: u8,
    /// The same without fog ([`crate::look`]).
    shown_open: bool,
    /// What somebody comes back to who looks at another player.
    pub(crate) looked: Option<crate::look::Kept>,
    /// The whole map is shown, to nobody who plays: see [`Scene::viewer`].
    pub(crate) outside: bool,
    /// See [`Scene::watch_only`].
    bare: bool,
    /// Only the interface is drawn (`options::hides_world`).
    blind: bool,
    /// The player hid the interface, for a picture or a film.
    pub only_land: bool,
    /// Who plays here, if somebody has said it.
    pub name: Option<String>,
    /// The other people at this screen, by player.
    pub company: Vec<(u8, String)>,
    /// Which of the people at this screen has the view (of a replay), and so far to the
    /// right and down the bar of that reaches into it.
    place: usize,
    reach: [f32; 2],
    /// The match is at another time than before, and the others at this screen do not know yet.
    pub(crate) jumped: bool,
    /// Tells scenes apart (split screen: the views follow one game).
    pub uid: u64,
    /// The land in 3D.
    solid: solid::Solid,
    /// Waits for what is missing, and looks around for what will be needed.
    need: ahead_of_need::Need,
}

/// The world of a scene, to be drawn in one pass with things of another game.
pub(crate) struct World4<'a> {
    scene: &'a Scene,
    gpu: &'a Gpu,
    atlas: &'a crate::sprite::Atlas,
    /// Whose rows are painted between.
    game: GameId,
}

impl World4<'_> {
    /// The own things in front of a row of cells, up to another one.
    fn cells(&self, pass: &mut wgpu::RenderPass, after: Option<i32>, upto: Option<i32>) {
        let s = self.scene;
        if let Some(far) = s.far.as_ref().filter(|_| s.from_afar) {
            let others = |pass: &mut wgpu::RenderPass, which| s.sprite_pipe.draw_some(pass, self.atlas, &s.batch, which);
            return far.draw(pass, after, upto, &s.rows, others);
        }
        let end = |row: i32| s.rows.partition_point(|&r| r <= row.max(0) as u32);
        let which = after.map_or(0, end)..upto.map_or(s.batch.len(), end);
        s.sprite_pipe.draw_some(pass, self.atlas, &s.batch, which);
    }
}

impl wusel_gpu::Other for World4<'_> {
    fn land(&self, pass: &mut wgpu::RenderPass) {
        let s = self.scene;
        let (w, h) = s.view;
        // (the view is in pixels of the interface, the land is drawn in those of the screen: they
        // differ as soon as the panel is not at its usual size)
        let (camera, screen) = s.on_screen(w, h);
        let (view, part) = (camera.matrix(screen.0, screen.1), s.land_rect(w, h));
        if s.ground_from_afar && !s.in_window {
            s.land_pipe.draw_painted(&self.gpu.queue, pass, &s.land, view, part);
        } else {
            s.land_pipe.draw(&self.gpu.queue, pass, &s.land, view, part, camera.zoom, Some(s.water));
        }
        if let Some(guests) = &s.guests {
            guests.flat(pass);
        }
    }

    /// Those of other guests as well.
    fn things(&self, pass: &mut wgpu::RenderPass, after: Option<i32>, upto: Option<i32>) {
        let cells = |row| crate::among::row_of_cells(self.game, row);
        let (after, upto) = (after.map(cells), upto.map(cells));
        match &self.scene.guests {
            Some(guests) => guests.things(pass, after, upto, |pass, after, upto| self.cells(pass, after, upto)),
            None => self.cells(pass, after, upto),
        }
    }
}

/// What takes time to load for a scene. A thread may do it.
pub struct Parts {
    player: u8,
    data: std::path::PathBuf,
    texture_set: u32,
    sprites: SpriteCache,
    sprite_pipe: SpritePipeline,
    ui_pipe: SpritePipeline,
    ui: crate::ui::Ui,
    mil: crate::mil_view::MilView,
    land: LandscapeMesh,
    land_pipe: LandscapePipeline,
    sets: Sets,
    damage: damage::Damage,
    guests: Option<crate::among::Guests>,
}

impl Parts {
    pub fn load(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        game: &Game,
        player: u8,
        texture_set: u32,
        shared: Option<&Scene>,
    ) -> Result<Self> {
        let data = install::find().context("game data not found")?;
        let gfx_dir = data.join("Gfx");
        let tex = wusel_formats::landtex::LandTextures::open(&gfx_dir, texture_set, true)?;
        let sprites = match shared {
            Some(_) => SpriteCache::new(&gpu.device),
            None => SpriteCache::with_hd(gpu, &gfx_dir),
        };
        let atlas = &shared.map_or(&sprites, |s| &s.sprites).atlas;
        let sprite_pipe = SpritePipeline::with(&gpu.device, format, atlas, crate::options::pixels());
        let ui_pipe = SpritePipeline::new(&gpu.device, format, atlas);
        let ui = crate::ui::Ui::new(&data, game.tribe_of(player), game.rules().names())?;
        let mil = crate::mil_view::MilView::new(game, player);
        let land_pipe = LandscapePipeline::new(&gpu.device, &gpu.queue, format, &tex, texture_set);
        let land = LandscapeMesh::new(&gpu.device, landscape_of(&game.world, mil.fog.as_ref()), land_pipe.soft());
        let damage = damage::Damage::load(&data);
        Ok(Self { player, data, texture_set, sprites, sprite_pipe, ui_pipe, ui, mil, land, land_pipe, sets: Sets::new(&gfx_dir), damage, guests: None })
    }

    /// The same for a match that other games may take part in. `but`: the one that has a table
    /// before this scene.
    #[allow(clippy::too_many_arguments)]
    pub fn of_match(gpu: &Gpu, format: wgpu::TextureFormat, m: &Match, player: u8, texture_set: u32, shared: Option<&Scene>, but: Option<GameId>) -> Result<Self> {
        let game = m.s4().context("no match of Settlers IV")?;
        let mut parts = Self::load(gpu, format, game, player, texture_set, shared)?;
        parts.sprites.worn = crate::worn::Worn::of(m);
        parts.ui.worn = parts.sprites.worn.clone();
        Ok(Self { guests: crate::among::Guests::of(gpu, format, m, but)?, ..parts })
    }

    /// The land will never be seen closer than this.
    pub fn seen_at(&mut self, zoom: f32) {
        self.land_pipe.seen_at(zoom);
    }
}

/// A menu of the platform's drawn over the game.
pub trait Overlay {
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        hints: crate::input::Hints,
        text: &mut crate::text::TextRenderer,
        dev: &wgpu::Device,
        q: &wgpu::Queue,
        atlas: &mut crate::sprite::Atlas,
        batch: &mut crate::sprite::Batch,
        w: u32,
        h: u32,
    );
    /// A single-player game stands still while it is open.
    fn pauses(&self) -> bool {
        true
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

static NEXT_SCENE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Scene {
    /// A text field has the keyboard (save name, chat line): the touch
    /// version shows the on-screen keyboard.
    pub fn wants_text(&self) -> bool {
        self.ui.editing_text() || self.net.input.is_some()
    }

    /// The field with it, for the keyboard of a phone; where it is in pixels of the game.
    pub fn entry(&self) -> Option<wusel_input::entry::Field> {
        use wusel_input::entry::Field;
        if self.ui.editing_text() {
            let (text, most, at) = self.ui.name_field();
            return Some(Field { id: 1, text: text.into(), most, at, ..Field::default() });
        }
        // (without the list of messages it stands at the top)
        let line = self.net.input.as_ref()?;
        Some(Field { id: 2, text: line.clone(), most: crate::netui::MOST, at: self.ui.writing_at(), ..Field::default() })
    }

    /// `texture_set`: landscape textures (2 normal, 41 Mission CD 2).
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        session: Session,
        texture_set: u32,
        center: Option<[f32; 2]>,
        zoom: f32,
    ) -> Result<Self> {
        Self::with_sprites(gpu, format, session, texture_set, center, zoom, None)
    }

    /// `shared`: a further view of a split screen, which is always drawn with
    /// that scene's sprites (`lend_sprites`).
    pub fn with_sprites(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        session: Session,
        texture_set: u32,
        center: Option<[f32; 2]>,
        zoom: f32,
        shared: Option<&Scene>,
    ) -> Result<Self> {
        let player = session.player();
        Self::of_player(gpu, format, session, player, texture_set, center, zoom, shared)
    }

    /// The same for another one of the people here than the session's first.
    #[allow(clippy::too_many_arguments)]
    pub fn of_player(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        session: Session,
        player: u8,
        texture_set: u32,
        center: Option<[f32; 2]>,
        zoom: f32,
        shared: Option<&Scene>,
    ) -> Result<Self> {
        let parts = Parts::of_match(gpu, format, session.running(), player, texture_set, shared, None)?;
        Ok(Self::of_parts(parts, session, center, zoom))
    }

    /// `parts`: made for this session's match and player.
    pub fn of_parts(parts: Parts, session: Session, center: Option<[f32; 2]>, zoom: f32) -> Self {
        crate::options::plays_four(true);
        let saved_at = session.running().seconds();
        let Parts { player, data, texture_set, sprites, sprite_pipe, ui_pipe, ui, mil, land, land_pipe, sets, damage, guests } = parts;
        let game = session.game();
        let (w, h) = (game.world.w, game.world.h);
        let c = center.unwrap_or_else(|| {
            game.players
                .get(player.saturating_sub(1) as usize)
                .map_or([w as f32 / 2.0, h as f32 / 2.0], |p| {
                    [p.start.x as f32, p.start.y as f32]
                })
        });
        // like the original, centre on the raised point (start cell height)
        let cp = Pos::new(c[0] as i32, c[1] as i32);
        let h = if game.world.inside(cp) { game.world.height[game.world.idx(cp)] } else { 0 };
        let center = landscape::point_pos(c[0] as u32, c[1] as u32, h);
        let minimap = crate::minimap::Minimap::default();
        let audio = crate::audio::Audio::new(&data, wusel_game::folk::kin(game.tribe_of(player)));
        let mut s = Self {
            land,
            land_pipe,
            camera: Camera { center, zoom },
            world_version: u64::MAX,
            session,
            sprites,
            sharpen: Default::default(),
            stays: None,
            sets,
            tree_falls: Default::default(),
            seen: Default::default(),
            seen_for: None,
            sprite_pipe,
            batch: Batch::default(),
            rows: Vec::new(),
            far: None,
            from_afar: false,
            ground_from_afar: false,
            in_window: false,
            never_far: std::env::var_os("WUSEL_NO_FAR").is_some(),
            guests,
            acc_ms: 0.0,
            player,
            texture_set,
            ui,
            ui_pipe,
            ui_batch: Batch::default(),
            cursor: (0.0, 0.0),
            markers: std::collections::HashMap::new(),
            marker_scan: MarkerScan::default(),
            trade_route: Default::default(),
            view: (1, 1),
            audio,
            minimap,
            minimap_sprites: std::collections::HashMap::new(),
            large: Default::default(),
            phone: None,
            mil,
            hand: Default::default(),
            ring: None,
            signs: Default::default(),
            ear: Default::default(),
            house_signs: Default::default(),
            damage,
            stuck: Default::default(),
            wind: 0.0,
            water: 0.0,
            depth: Default::default(),
            hulls: Vec::new(),
            site_dots: None,
            stops: Default::default(),
            stop_pictures: None,
            land_refreshed: std::time::Instant::now(),
            spots: Default::default(),
            white: None,
            net: Default::default(),
            touch_ui: cfg!(target_os = "android"),
            fingers: Default::default(),
            stretched: 1.0,
            enlarged: 1.0,
            screen: (0, 0),
            select_mode: false,
            converting: Default::default(),
            called: Default::default(),
            flow: Default::default(),
            overlay: None,
            status_line: String::new(),
            hold: false,
            frozen: false,
            speed: 1.0,
            pace: Pace::default(),
            brake: Default::default(),
            saved_at,
            by_itself: Default::default(),
            ahead: None,
            hints: crate::input::Hints::None,
            finger: cfg!(target_os = "android"),
            scrolling: false,
            replay_rec: None,
            rec_started: false,
            rec_resyncs: 0,
            ext: None,
            outside: false,
            shown_view: 0,
            shown_open: false,
            looked: None,
            bare: false,
            blind: false,
            only_land: false,
            name: None,
            company: Vec::new(),
            place: 0,
            reach: [0.0; 2],
            jumped: false,
            solid: Default::default(),
            need: Default::default(),
            uid: NEXT_SCENE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        };
        if s.session.is_replay() {
            // a replay shows the whole map
            s.outside = true;
            s.mil.fog_on = false;
            s.mil.fog = None;
        }
        let start = s.session.game().players.get(usize::from(player).saturating_sub(1)).map(|p| p.start);
        s.window_at(start.unwrap_or(cp));
        s.recall();
        s.known_talk(s.session.chat().len());
        s
    }

    /// So many lines of the chat were said before this match began.
    pub fn known_talk(&mut self, lines: usize) {
        self.net.before = lines;
        self.ui.known_talk(lines);
    }

    /// The match comes from a savegame, or was going on before this screen was there: the curves
    /// of its statistics go on, too.
    pub fn recall(&mut self) {
        let kept = self.session.take_curves();
        self.ui.recall_history(self.session.running(), self.session.game(), &kept);
    }

    /// The match, and what is loaded so far: for the same scene again.
    pub fn into_parts(self) -> Result<(Session, Parts)> {
        let data = install::find().context("game data not found")?;
        let Self { player, session, texture_set, sprites, sprite_pipe, ui_pipe, ui, mil, land, land_pipe, sets, damage, guests, .. } = self;
        Ok((session, Parts { player, data, texture_set, sprites, sprite_pipe, ui_pipe, ui, mil, land, land_pipe, sets, damage, guests }))
    }

    /// The match as it is now, for its file.
    fn whole(&self, desk: crate::savegame::Desk) -> crate::replay::matches::Whole {
        crate::replay::matches::Whole { kept: self.session.kept(), texture_set: self.texture_set, desk, roster: self.session.roster() }
    }

    /// Another match has come into the place of this one: it has its own file.
    pub(crate) fn record_anew(&mut self) {
        self.replay_rec.take().into_iter().for_each(crate::replay::Recorder::let_go);
        self.rec_started = false;
    }

    /// It is time for [`Scene::write_down`].
    pub(crate) fn wants_whole(&self) -> bool {
        let known = !self.session.is_back() && self.session.resyncs() == self.rec_resyncs;
        known && self.replay_rec.as_ref().is_some_and(|r| r.wants(self.session.running().tick()))
    }

    /// The file of the match gets all of it as it is now.
    pub(crate) fn write_down(&mut self, desk: crate::savegame::Desk) {
        self.turned();
        let Some(mut rec) = self.replay_rec.take() else { return };
        let (whole, sent) = (self.whole(desk), self.session.resyncs());
        // (the host may have sent another state than the one that the file comes to)
        match std::mem::replace(&mut self.rec_resyncs, sent) == sent {
            true => rec.whole(whole),
            false => rec.replaced(whole),
        }
        self.replay_rec = Some(rec);
    }

    /// Somebody has gone back in the match and then on from there: its file follows.
    fn turned(&mut self) {
        let Some((tick, film)) = self.session.take_turned(&mut self.saved_at) else { return };
        self.by_itself.back_to(self.session.running().seconds());
        self.replay_rec.iter_mut().for_each(|r| _ = r.turn(tick, &film));
    }

    /// Every match is written down from its beginning on.
    fn ensure_recording(&mut self) {
        if self.replay_rec.is_some() && self.session.resyncs() != self.rec_resyncs {
            self.write_down(self.desk());
        }
        if self.rec_started || self.session.is_replay() || self.hold || self.frozen {
            return;
        }
        (self.rec_started, self.rec_resyncs) = (true, self.session.resyncs());
        if !crate::replay::recording() {
            return;
        }
        let g = self.session.game();
        let mut names = self.session.player_names();
        names.insert(self.own_player(), self.name.clone().unwrap_or_else(|| crate::platform::own_name()));
        names.extend(self.company.iter().cloned());
        let m = self.session.running();
        names.iter_mut().for_each(|(p, n)| *n = m.known_as(*p, n));
        let seats: Vec<crate::replay::SeatInfo> = (1..=g.players.len() as u8)
            .map(|p| {
                let n = names.get(&p).cloned();
                let bot = n.is_none();
                (p, n, bot)
            })
            .collect();
        let map = self
            .flow
            .info
            .map
            .as_ref()
            .and_then(|m| m.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.flow.info.title.clone());
        let network = self.session.is_multiplayer();
        let header = crate::replay::Header::of(m, network, self.texture_set, &map, &seats);
        let mut desk = self.desk();
        desk.people.extend(self.company.iter().cloned());
        // (spectators get what the host writes)
        match crate::replay::Recorder::of_match(header, self.whole(desk), self.session.is_host()) {
            Ok(r) => self.replay_rec = Some(r.of(self.session.token())),
            Err(e) => log::warn!("the match is not written down: {e:#}"),
        }
    }

    /// Pixels of the screen for one of the land, however large the interface is.
    pub fn zoom(&self) -> f32 {
        self.camera.zoom * self.enlarged
    }

    /// The land is that large from now on, see [`Self::zoom`].
    pub fn look_from(&mut self, zoom: f32) {
        self.camera.zoom = zoom / self.enlarged;
    }

    /// The interface is that large from now on, and the land stays as it is.
    pub fn enlarge(&mut self, times: f32) {
        let zoom = self.zoom();
        self.enlarged = times;
        self.look_from(zoom);
    }

    /// The camera and the size of a view with so many pixels of the interface, in those of the
    /// screen: the land is drawn for them, all of it on whole ones.
    pub(crate) fn on_screen(&self, w: u32, h: u32) -> (Camera, (u32, u32)) {
        let screen = if self.enlarged == 1.0 { (w, h) } else { self.screen };
        (Camera { zoom: self.zoom(), ..self.camera }.on_pixels(screen), screen)
    }

    /// The same in pixels of the interface: for what it draws beside something on the land.
    fn over_land(&self, w: u32, h: u32) -> Camera {
        Camera { center: self.on_screen(w, h).0.center, ..self.camera }
    }

    /// Window size of the last frame.
    pub fn view_size(&self) -> (u32, u32) {
        self.view
    }

    /// Building whose footprint covers `p` (nearest hotspot within 6 cells).
    pub fn building_at(&self, p: Pos) -> Option<Id> {
        let g = self.session.game();
        let mut best: Option<(i32, Id)> = None;
        for e in g.entities.iter() {
            let Kind::Building(b) = &e.kind else { continue };
            let d = e.pos.dist(p);
            if d > 6 {
                continue;
            }
            let Some(info) = g.building_info(e.tribe, b.btype) else {
                continue;
            };
            let covers = info
                .footprint
                .cells(info.hotspot)
                .any(|(dx, dy)| e.pos.offset(dx, dy) == p);
            if covers && best.is_none_or(|x| d < x.0) {
                best = Some((d, e.id));
            }
        }
        best.map(|b| b.1)
    }

    /// Whether it is a building of the player's own.
    pub(super) fn is_own_building(&self, id: Id) -> bool {
        self.session.game().entities.get(id).is_some_and(|e| e.alive && e.owner == self.player && matches!(e.kind, Kind::Building(_)))
    }

    /// Open the context panel for building `id`. Those of others have none.
    pub fn select(&mut self, id: Id) {
        if self.is_own_building(id) {
            self.end_placing();
            self.clear_selection();
            self.ui.show_building(id);
        }
    }

    /// To a place, and the page of the building there if it is still one of ours.
    pub fn visit(&mut self, at: Pos, house: Option<Id>) {
        self.center_on(at);
        let ours = |id: &Id| self.session.game().entities.get(*id).is_some_and(|e| e.alive && e.owner == self.player);
        if let Some(id) = house.filter(ours) {
            self.select(id);
        }
    }

    /// To one of the player's own vehicles, and its page.
    pub fn show_unit(&mut self, id: Id, at: Pos) {
        self.center_on(at);
        self.set_selection(vec![id]);
    }

    /// Refresh the interface from the game state and issue the commands
    /// and settings it produced.
    pub fn ui_frame(&mut self) {
        let player = self.player;
        self.order_areas();
        self.count_houses();
        let seconds = crate::ui::script::game_seconds(self.session.game().clock());
        self.ui.pulse = crate::pulse::Pulse::now(seconds, self.session.delay(), (self.game_speed(), self.pace.short()));
        self.ui.pulse.pace = self.paced();
        self.one_of_both();
        // the interface may narrow the selection (select wounded) or take some of them in again (the wheel)
        if self.ui.units != self.mil.selected {
            self.ui.drop_gone(self.session.game(), player);
        }
        self.mil.selected = self.ui.units.clone();
        let (w, h) = self.ui.screen;
        self.ui.view_center = self.pick(w as f32 / 2.0, h as f32 / 2.0, w, h);
        self.ui.touch = self.touch_ui && !self.ui.on_phone && crate::options::on("touch_buttons");
        self.ui.tries = self.session.offers_things();
        self.lay_fingers();
        self.ui.watches = self.session.is_replay();
        self.ui.numbers_open = self.session.running().tells_all_numbers(!self.session.is_multiplayer());
        if self.ui.lists_people() {
            self.ui.seats = crate::ui::people::seats(&self.session);
        }
        self.ui.leaving = match self.ui.asks_to_leave() && crate::home::saving::asks() {
            true => crate::home::saving::question(&self.session, self.saved()),
            false => Default::default(),
        };
        self.ui.ways = crate::home::saving::ways(&self.session);
        self.ui.cut_off = self.session.is_cut_off();
        self.ui.free = crate::home::saving::is_free(&self.session);
        self.ui.ended = self.flow.ended.is_some() && !self.session.is_replay() && crate::home::after::is_wanted();
        self.ui.saved = self.saved().written.then(|| self.session.running().seconds());
        self.mil.critters.center = self.ui.view_center;
        let m = self.session.running();
        if m.race().is_some() || m.scripts().is_some() {
            let names = crate::table::names(&self.session, &crate::table::people(&self.session));
            let me = (player > 0).then_some(player);
            self.ui.script.goal = crate::goal::lines(m, me, &names, !self.session.is_multiplayer());
            self.ui.ask(crate::told::asked(m, me.filter(|_| self.looked.is_none() && !self.session.is_replay()), &names));
        }
        self.ui.moment = Some(self.session.moment());
        self.ui
            .update(self.session.game(), player, &self.audio.settings);
        self.turn_window();
        self.follow_large_map();
        if let Some(zoom) = self.ui.share_zoom(self.zoom()) {
            self.look_from(zoom);
        }
        // (many messages at once ring one bell)
        for snd in std::collections::BTreeSet::from_iter(std::mem::take(&mut self.ui.script.sounds)) {
            self.audio.gui_sound(snd as usize);
        }
        for c in self.ui.take_commands() {
            self.house_command(c);
        }
        if self.ui.take_anew() {
            self.tear_down_anew();
        }
        self.follow_houses();
        self.follow_orders();
        self.fill_towers();
        if let Some(s) = self.ui.take_audio() {
            self.audio.set_settings(s);
            // remembered for the next start (settings.cfg)
            crate::settings::update(|c| {
                c.fx = Some(s.fx);
                c.music = Some(s.music);
                c.user_mp3 = Some(s.user_mp3);
            });
        }
    }

    /// The main view on the minimap: top-left (sheared column, row) and
    /// size in cells.
    fn minimap_view(&self, w: u32, h: u32) -> ([f32; 2], [f32; 2]) {
        let cam = &self.camera;
        let (vw, vh) = (w as f32 / cam.zoom, h as f32 / cam.zoom);
        let left = cam.center[0] - vw / 2.0;
        let top = cam.center[1] - vh / 2.0;
        (
            [left / landscape::TILE_W, top / landscape::TILE_H],
            [
                (vw / landscape::TILE_W).floor(),
                (vh / landscape::TILE_H).floor(),
            ],
        )
    }

    /// Click on the minimap: the view's middle goes to that cell. Without the option `map_middle`
    /// it is the view's top-left corner, like the original, but not on the large map, which it
    /// does not have. Returns true if handled.
    pub fn minimap_click(&mut self, x: f32, y: f32) -> bool {
        if let Some(p) = self.cell_on_large_map(x, y) {
            self.center_on(p);
            if self.ui.on_phone {
                self.close_large_map();
            }
            return true;
        }
        if self.ui.on_phone {
            // (beside it; the small one has its own fingers)
            return self.close_large_map();
        }
        let map = self.ui.map_shape();
        if x >= map.w as f32 || y >= map.h as f32 {
            return false;
        }
        let Some(p) = map.cell_at(self.land_size(), x, y) else {
            return false;
        };
        if crate::options::on("map_middle") {
            self.center_on(p);
            return true;
        }
        let (w, h) = self.ui.screen;
        let tl = landscape::point_pos(p.x as u32, p.y as u32, 0);
        let z = self.camera.zoom;
        self.camera.center = [tl[0] + w as f32 / z / 2.0, tl[1] + h as f32 / z / 2.0];
        true
    }

    pub fn game(&self) -> &Game {
        self.session.game()
    }

    /// Milliseconds since the last tick of the match.
    pub fn acc_ms(&self) -> f32 {
        self.acc_ms
    }

    /// The game's time in ticks, with what has passed since the last one.
    fn tick_f(&self) -> f32 {
        let since = self.session.running().mixed().map_or(self.acc_ms, |m| m.since_s4(self.acc_ms));
        self.game().tick as f32 + since / BEAT.length()
    }

    /// A system/debug command (local games only).
    pub fn command(&mut self, c: Command) {
        self.session.command(0, c);
    }

    /// A command issued by the local player.
    pub fn player_command(&mut self, c: Command) {
        if self.looked.is_none() {
            self.note_order(&c);
        }
        if let Command::TowerCommand { id, op: wusel_game::military::TowerOp::Fill } = c
            && self.fetch_strongest(id)
        {
            return;
        }
        self.send_order(c);
    }

    /// The same for what follows from an order: nobody takes it back on its own.
    pub(super) fn send_order(&mut self, c: Command) {
        // (whoever looks at another player plays for nobody)
        if self.looked.is_none() {
            self.end_filling(&c);
            if crate::game_flow::sent_off(&c).is_some_and(|ids| ids.iter().any(|id| self.called.contains(id))) {
                self.called.clear();
            }
            if let Command::SitePriority { id } = c {
                self.hand.first.note(self.session.game(), id);
            }
            if let (Command::MoveUnits { ids, to, flags, .. }, Some(ticks)) = (&c, self.session.ticks_to_wait()) {
                self.stops.note(self.session.game(), ids, (*to, *flags), ticks);
            }
            self.session.command(self.player, c);
        }
    }

    /// The game is paused (locally, or a network game by anybody).
    pub fn paused(&self) -> bool {
        self.net.paused(&self.session) || self.session.paused_by() != 0
    }

    /// What a savegame remembers of this screen (one of Settlers IV alone: the map).
    pub fn desk(&self) -> crate::savegame::Desk {
        let player = self.own_player();
        let known = || self.session.player_names().remove(&player);
        let name = self.name.clone().or_else(known).unwrap_or_else(|| crate::platform::own_name());
        let name = self.session.running().known_as(player, &name);
        crate::savegame::Desk { map: self.flow.info.title.clone(), words: crate::map_words::kept(self.map_words()), people: vec![(player, name)], again: self.session.is_again(), curves: self.ui.kept_history(), ..Default::default() }
    }

    /// Write a savegame of a match that is played alone.
    pub fn save(&self, path: &std::path::Path) -> Result<()> {
        let (m, crew) = (self.session.to_save(), self.session.crew_memory());
        crate::savegame::save_with(path, &m, &crew, self.texture_set, &self.desk())
    }

    /// Advance the simulation by `ms` of wall-clock time.
    pub fn advance(&mut self, ms: f32) {
        self.advance_views(ms, &mut []);
    }

    /// `advance`, also following the game tick by tick for the other
    /// views of a split screen (their player and fog, `split.rs`).
    pub fn advance_views(&mut self, ms: f32, views: &mut [(u8, &mut crate::mil_view::MilView)]) {
        // (somebody may go back and forth meanwhile)
        let paused = self.net.paused(&self.session);
        if paused && !self.session.is_on_its_way() {
            // (whoever looks around meanwhile may want the fog away)
            self.follow_cheats();
            return;
        }
        if self.stands_below() {
            return;
        }
        if self.frozen {
            return;
        }
        let speed = if self.ahead.is_some() { 1.0 } else { self.game_speed() };
        if !self.hold && !paused {
            self.wind += f64::from(ms);
            self.water += f64::from(ms);
        }
        let ms = if self.hold || paused { 0.0 } else { ms * speed };
        self.turned();
        self.ensure_recording();
        // (what was is in the recording already)
        let back = self.session.is_back();
        let (mil, player, mut rec) = (&mut self.mil, self.player, self.replay_rec.as_mut().filter(|_| !back));
        let mut kept = self.looked.as_mut().map(|k| k.follower());
        self.session.advance_with(ms, &mut self.acc_ms, |m, cmds| {
            if let Some(g) = m.s4() {
                mil.on_tick(g, player);
                if let Some((own, mil)) = &mut kept {
                    mil.on_tick(g, *own);
                }
                for (p, mil) in views.iter_mut() {
                    mil.on_tick(g, *p);
                }
            }
            if let Some(r) = &mut rec {
                r.tick(cmds, m);
            }
        });
        if let Some(r) = self.replay_rec.as_mut() {
            self.session.serve_spectators(r);
        }
        if self.session.take_jumped() {
            self.jump();
            self.jumped = true;
        }
        self.after_advance();
        // (heard also while the window is not drawn)
        self.look_for_signals();
        self.listen_to_scripts();
        if self.net.autosave_due(&self.session) {
            let desk = self.desk();
            self.net.autosave(&self.session, self.texture_set, desk, self.by_itself.clone());
        }
    }

    /// Up to which second there is a savegame of it.
    pub(crate) fn saved(&self) -> crate::home::saving::Saved {
        let written = self.replay_rec.as_ref().is_some_and(|r| r.file().is_some());
        crate::home::saving::Saved { by_hand: self.saved_at, by_itself: self.by_itself.at(), written }
    }

    /// The match is at another time now: what follows it tick by tick begins anew.
    pub(crate) fn jump(&mut self) {
        let g = self.session.game();
        self.mil.jump(g, self.player);
        if let Some((own, mil)) = self.looked.as_mut().map(|k| k.follower()) {
            mil.jump(g, own);
        }
        if self.ui.units != self.mil.selected {
            self.ui.units = self.mil.selected.clone();
        }
        self.ui.history_at(self.session.running(), g);
        self.converting.clear();
        self.called.clear();
        self.recall_lesson();
        self.forget();
        // (it may be long before the end)
        if self.flow.ended.is_some() {
            self.ui.script.banner = None;
        }
        self.flow.jump();
    }

    /// The pictures of the land and what was seen of it.
    pub(crate) fn forget(&mut self) {
        self.world_version = u64::MAX;
        self.tree_falls = Default::default();
        if let Some(far) = &mut self.far {
            far.forget();
        }
        self.marker_scan = MarkerScan::default();
    }

    /// Nobody plays this match, it is only looked at: the whole map, without
    /// the interface.
    pub fn watch_only(&mut self) {
        self.bare = true;
        self.outside = true;
        self.mil.fog_on = false;
        self.mil.fog = None;
        self.world_version = u64::MAX;
    }

    /// Such a match goes on, and nothing else happens: no recording, no
    /// savegame, no achievement, no end.
    pub fn go_on_alone(&mut self, ms: f32) {
        self.water += f64::from(ms);
        let (mil, player) = (&mut self.mil, self.player);
        self.session.advance_with(ms, &mut self.acc_ms, |m, _| {
            if let Some(g) = m.s4() {
                mil.on_tick(g, player);
            }
        });
        self.session.take_script_output();
    }

    /// A single-player game stands still under the platform's menu.
    fn stands_below(&self) -> bool {
        self.overlay.as_ref().is_some_and(|o| o.pauses()) && self.session.roster().is_none()
    }

    /// The time of a frame of the window: what a fast match cannot do in time is left out.
    pub(crate) fn advance_frame(&mut self, ms: f32, views: &mut [(u8, &mut crate::mil_view::MilView)]) {
        self.session.share_speed(&mut self.speed);
        let (until, speed) = (std::time::Instant::now() + crate::ahead::slice(ms), self.game_speed());
        let (mut left, stands) = (ms, self.paused() || self.frozen || self.hold);
        loop {
            let part = if speed > 1.0 && !stands { left.min(self.session.running().beat().length() / speed) } else { left };
            self.advance_views(part, views);
            left -= part;
            if left <= 0.0 || std::time::Instant::now() >= until {
                break;
            }
        }
        // (what it waited for people who were loading it, or stood under a menu, is no slowness: it is measured anew after that)
        let stands = stands || self.stands_below() || self.session.stands();
        let m = self.session.running();
        self.pace.look(std::time::Instant::now(), m.tick(), m.beat().length(), if stands { 0.0 } else { speed });
    }

    /// How many times as fast as normal the game runs: what whoever plays alone has chosen (the
    /// `game_speed` option), or the host for everybody.
    pub fn game_speed(&self) -> f32 {
        match self.session {
            Session::Local { .. } if self.cheats_on() || crate::pace::beyond() || self.session.is_tried() => self.speed.max(RANGE.0),
            Session::Local { .. } if crate::options::on("game_speed") => self.speed.clamp(RANGE.0, RANGE.1),
            Session::Host(_) | Session::Guest(_) => crate::options::match_speed(),
            _ => 1.0,
        }
    }

    /// How fast it should be, and what slows it down. Whoever watches a replay or looks back decides
    /// that alone, and what is still being loaded has a message of its own.
    fn paced(&mut self) -> Option<crate::pulse::Paced> {
        use crate::pulse::{Brake, By};
        if crate::options::value("clock") == 0 || self.session.is_replay() || self.session.is_back() {
            self.brake = Default::default();
            return None;
        }
        let net = self.session.standing();
        let reached = self.pace.behind();
        let brake = self.brake.look(std::time::Instant::now(), reached, net);
        let (wanted, slow) = (self.game_speed(), self.session.slow());
        // (the line stays for as long as somebody is named, also while the match catches up for a moment)
        let named = slow.as_ref().map(|s| Brake { reached: brake.map_or(wanted, |b| b.reached), by: if s.own { By::Us } else { By::Others } });
        Some(crate::pulse::Paced { wanted, brake: named.or(brake), slow: slow.map(|s| s.text), net: net.map(|_| self.session.delay()) })
    }

    /// + / −: faster or slower (single player with the option `game_speed`; the host of a match with
    /// others with `host_speed`).
    pub fn change_speed(&mut self, faster: bool) -> bool {
        if self.session.is_multiplayer() {
            return self.session.set_speed(speed::next(self.game_speed(), faster));
        }
        if !matches!(self.session, Session::Local { .. }) || !crate::options::on("game_speed") {
            return false;
        }
        self.speed = crate::pace::step(self.speed, speed::next(self.speed, faster), crate::pace::beyond());
        true
    }

    /// For the debug view: how fast it is to go, also while it is only watched.
    pub fn speed_now(&self) -> Option<f32> {
        match &self.session {
            Session::Replay(v) if v.is_live() => None,
            Session::Replay(v) => Some(v.speed()),
            Session::Local { .. } => Some(self.game_speed()),
            _ => None,
        }
    }

    /// The match can go ahead by itself: nobody plays it over a network, and it is not watched
    /// while it is played.
    pub fn may_skip(&self) -> bool {
        match &self.session {
            Session::Replay(v) => !v.is_live(),
            s => !s.is_multiplayer(),
        }
    }

    /// One minute of the match passes as fast as it can, or until somebody pauses it.
    pub fn skip_minute(&mut self) -> bool {
        if !self.may_skip() {
            return false;
        }
        match &mut self.session {
            Session::Replay(v) => v.jump(60),
            _ => self.skip_ahead(crate::ahead::MINUTE),
        }
        true
    }

    /// The same for so many milliseconds, of whoever plays alone. While it still runs ahead they
    /// come on top.
    pub fn skip_ahead(&mut self, ms: u64) {
        self.net.local_paused = false;
        let m = self.session.running();
        let ahead = Ahead::more(self.ahead, m.tick(), ms);
        log::info!("ahead from tick {} to {}", m.tick(), ahead.to(m.beat()));
        self.ahead = Some(ahead);
    }

    /// How many minutes it still has to go ahead, and how much of the first of them is over.
    pub fn minutes_left(&self) -> Option<(u32, f32)> {
        let m = self.session.running();
        self.ahead.map(|a| a.left(m.tick(), m.beat()))
    }

    /// One tick of that. False: it is there, or something else is more important now.
    pub(crate) fn step_ahead(&mut self, views: &mut [(u8, &mut crate::mil_view::MilView)]) -> bool {
        let of = |s: &Session| (s.running().tick(), s.running().beat());
        let (now, tick) = of(&self.session);
        let stands = self.paused() || self.frozen || self.hold || self.flow.ended.is_some();
        if stands || self.ahead.is_none_or(|a| now >= a.to(tick)) {
            log::info!("ahead until tick {now}");
            self.ahead = None;
            return false;
        }
        self.advance_views(tick.length(), views);
        // (it cannot go on, for a reason that is known elsewhere)
        if of(&self.session).0 == now {
            self.ahead = None;
        }
        self.ahead.is_some()
    }

    pub fn normal_speed(&mut self) -> bool {
        if self.session.is_multiplayer() {
            return self.session.set_speed(1.0);
        }
        let may = matches!(self.session, Session::Local { .. }) && crate::options::on("game_speed");
        if may {
            self.speed = 1.0;
        }
        may
    }

    /// Replay viewer / spectator: show the whole map (0) or player `view`'s
    /// sight, centred on their settlement. The panels are theirs, and stay so with the whole map.
    pub fn set_view(&mut self, view: u8) {
        self.shown_view = view;
        self.outside = view == 0;
        if view > 0 && view != self.player {
            self.player = view;
            self.clear_selection();
            self.converting.clear();
            self.ui.forget_player();
            self.dress();
        }
        self.player = self.player.max(1);
        let g = self.session.game();
        self.mil = crate::mil_view::MilView::new(g, self.player);
        self.looked = None;
        // (a player of another game may have explored more than there is to be seen now)
        if self.mil.fog_on && let Some(mixed) = self.session.running().mixed().filter(|_| g.is_guest(view)) {
            self.mil.fog = crate::among::fog_of(mixed, view);
        }
        if view == 0 || self.shown_open {
            self.mil.fog_on = false;
            self.mil.fog = None;
        }
        if let Some(p) = usize::from(view).checked_sub(1).and_then(|at| g.players.get(at)) {
            let start = p.start;
            self.center_on(start);
        }
        self.world_version = u64::MAX;
    }

    /// Run `n` ticks at once (offscreen tests).
    pub fn run_ticks(&mut self, n: u32) {
        for _ in 0..n {
            self.advance(BEAT.length());
        }
    }

    /// Map cell under a window pixel.
    pub fn pick(&self, px: f32, py: f32, w: u32, h: u32) -> Option<Pos> {
        if let Some(sight) = self.solid.sight((w, h)) {
            let under = sight.under([px, py]);
            // (whoever builds means the ground, also right behind a house)
            let ground = under.node.filter(|_| under.close && self.ui.selected_building.is_some());
            return ground.or(under.house).or(under.node).map(|(x, y)| Pos::new(x.into(), y.into()));
        }
        let cam = &self.camera;
        let wx = cam.center[0] + (px - w as f32 / 2.0) / cam.zoom;
        let wy = cam.center[1] + (py - h as f32 / 2.0) / cam.zoom;
        let world = &self.game().world;
        let y0 = (wy / landscape::TILE_H) as i32;
        let mut best: Option<(f32, Pos)> = None;
        for y in (y0 - 4).max(0)..(y0 + 30).min(world.h) {
            let x0 = (wx / landscape::TILE_W + y as f32 * 0.5) as i32;
            for x in (x0 - 2).max(0)..(x0 + 3).min(world.w) {
                let p = Pos::new(x, y);
                let s = landscape::point_pos(x as u32, y as u32, world.height[world.idx(p)]);
                let d = (s[0] - wx).powi(2) + ((s[1] - wy) * 2.0).powi(2);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, p));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Visible map area: rows (y0, y1), first column of a row, column count.
    /// Whether something standing at this world pixel (its foot point) may
    /// show in the view: sprites reach up to ~300 px above it and ~200 px to
    /// the sides (buildings, ships, the manakopter's flight height).
    fn on_screen_test(&self) -> impl Fn([f32; 2]) -> bool + use<> {
        let cam = self.camera;
        let half_w = self.view.0.max(1) as f32 / 2.0 / cam.zoom;
        let half_h = self.view.1.max(1) as f32 / 2.0 / cam.zoom;
        let (x0, x1) = (cam.center[0] - half_w - 250.0, cam.center[0] + half_w + 250.0);
        let (y0, y1) = (cam.center[1] - half_h - 100.0, cam.center[1] + half_h + 400.0);
        move |p| p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1
    }

    fn visible_cells(&self, w: u32, h: u32) -> ((i32, i32), impl Fn(i32) -> i32 + use<>, i32) {
        let cam = self.camera;
        let half_w = w as f32 / 2.0 / cam.zoom;
        let half_h = h as f32 / 2.0 / cam.zoom;
        // objects stand up to ~260 px tall and terrain is lifted by height: extend the range
        let y0 = ((cam.center[1] - half_h) / landscape::TILE_H).floor() as i32 - 2;
        let y1 = ((cam.center[1] + half_h + 300.0) / landscape::TILE_H).ceil() as i32 + 2;
        let cols = ((2.0 * half_w + 200.0) / landscape::TILE_W).ceil() as i32 + 4;
        let left = cam.center[0] - half_w - 100.0;
        (
            (y0, y1),
            move |y: i32| (left / landscape::TILE_W + y as f32 * 0.5).floor() as i32 - 2,
            cols,
        )
    }

    /// The way shown on the map, looked for again now and then.
    fn update_trade_route(&mut self) {
        let g = self.session.game();
        let id = match self.ui.context {
            crate::ui::Context::Building { id } => id,
            _ => 0,
        };
        let target = if id == 0 { 0 } else { g.trade_target(id) };
        let key = match target {
            0 => (0, 0, 0),
            t => (id, t, g.tick / 256),
        };
        if key != self.trade_route.0 {
            let way = if target == 0 { Vec::new() } else { g.trade_route(id) };
            self.trade_route = (key, way);
        }
    }

    /// Look for places for the selected building in the picture: all of it as soon as it can be done
    /// when the building was just chosen or the view has moved, then again now and then.
    fn scan_markers(&mut self) {
        let begun = std::time::Instant::now();
        self.scan_some(1500);
        while self.marker_scan.hurry && !self.marker_scan.done && begun.elapsed() < PLACES_TIME {
            self.scan_some(500);
        }
    }

    /// Check up to `budget` cells of the visible area for the selected
    /// building; restarts when the selection, the view or the game tick block changes.
    fn scan_some(&mut self, budget: usize) {
        let Some(btype) = self.ui.selected_building else {
            self.markers.clear();
            self.marker_scan = MarkerScan::default();
            return;
        };
        let g = self.session.game();
        let epoch = g.tick / 16;
        // visible cell range
        let (y0, rows, left, cols) = match self.solid.sight(self.view).map(|sight| sight.near()) {
            Some(near) => (near.y, near.rows as i32, near.x as f32, near.columns as i32),
            None => {
                let (w, h) = self.view;
                let cam = &self.camera;
                let half_w = w as f32 / 2.0 / cam.zoom;
                let half_h = h as f32 / 2.0 / cam.zoom;
                let y0 = ((cam.center[1] - half_h) / landscape::TILE_H).floor() as i32 - 2;
                let y1 = ((cam.center[1] + half_h) / landscape::TILE_H).ceil() as i32 + 12;
                let cols = ((2.0 * half_w) / landscape::TILE_W).ceil() as i32 + 4;
                (y0, (y1 - y0).max(1), (cam.center[0] - half_w) / landscape::TILE_W, cols)
            }
        };
        let seen = [y0, rows, left.floor() as i32, cols];
        // whoever builds several houses sees at once where the next one can stand, also while the match pauses: first
        // around what has come or gone, then everywhere
        let player = self.player;
        let houses = houses_of(g, player);
        if self.marker_scan.btype == Some(btype) && self.marker_scan.houses != houses {
            let changed = changed_places(&self.marker_scan.houses, &houses);
            if changed.len() <= AT_ONCE {
                look_near(g, player, btype, &changed, &mut self.markers);
            }
            self.marker_scan = MarkerScan { btype: Some(btype), epoch, seen, hurry: true, ..MarkerScan::default() };
        }
        self.marker_scan.houses = houses;
        let scan = &mut self.marker_scan;
        // (a view that moves on and on is looked at to its end, then once more where it is by then)
        if scan.btype != Some(btype) {
            self.markers.clear();
            *scan = MarkerScan { btype: Some(btype), epoch, seen, hurry: true, houses: std::mem::take(&mut scan.houses), ..MarkerScan::default() };
        } else if scan.done && (scan.seen != seen || scan.epoch != epoch) {
            *scan = MarkerScan { btype: Some(btype), epoch, seen, hurry: scan.seen != seen, houses: std::mem::take(&mut scan.houses), ..MarkerScan::default() };
        }
        if scan.done {
            return;
        }
        let (rows, cols) = (rows as usize, cols as usize);
        let total = rows * cols;
        let end = (scan.next + budget).min(total);
        for k in scan.next..end {
            let (r, c) = (k / cols, k % cols);
            let y = y0 + r as i32;
            let x = (left + y as f32 * 0.5) as i32 - 2 + c as i32;
            let p = Pos::new(x, y);
            match g.check_build(player, btype, p) {
                Some(chk) => {
                    self.markers.insert(p, chk.level);
                }
                None => {
                    self.markers.remove(&p);
                }
            }
        }
        (scan.next, scan.done) = (end.max(scan.next), end >= total);
    }

    /// Select a building for placement and compute all markers at once.
    pub fn select_building(&mut self, btype: Option<u16>, view: (u32, u32)) {
        self.ui.selected_building = btype;
        self.view = view;
        for _ in 0..100 {
            self.scan_some(100_000);
            if self.marker_scan.done {
                break;
            }
        }
    }

    fn refresh_world(&mut self, gpu: &Gpu, parts: &[[f32; 4]]) {
        let world = &self.session.game().world;
        let fog_version = self.mil.fog.as_ref().map_or(0, |f| f.version);
        // cells changed: ground (roads, levelling) or fog; the chunks in view
        // follow at most 10 times a second
        let forced = self.world_version == u64::MAX;
        if forced {
            self.land.rescan();
        }
        self.world_version = world.ground_version;
        let key = world.ground_version.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ fog_version;
        let due = forced || self.land_refreshed.elapsed() > std::time::Duration::from_millis(100);
        let fog = self.mil.fog.as_ref();
        self.land.soften(self.land_pipe.soft());
        // (whoever comes from far away sees the land as from there until its triangles are ready)
        let far = self.camera.zoom * self.enlarged < crate::far_ground::BELOW && !self.never_far && self.land_pipe.can_paint(&gpu.device, &self.land);
        let needs = match (far, self.ground_from_afar) {
            (true, _) => landscape::Needs::Nothing,
            (_, true) => landscape::Needs::Soon,
            _ => landscape::Needs::All,
        };
        if self.land.update(gpu, parts, needs, key, due, |i| tile_of(world, fog, i)) {
            self.land_refreshed = std::time::Instant::now();
        }
        self.ground_from_afar = far || needs == landscape::Needs::Soon && !self.land.is_whole();
        if self.ground_from_afar && let Some(view) = parts.first() {
            self.land_pipe.paint(gpu, &mut self.land, *view);
        }
    }

    /// The world pixels whose landscape may show in a `w`×`h` view (terrain
    /// lifted by height reaches up to ~320 px above its row).
    fn land_rect(&self, w: u32, h: u32) -> [f32; 4] {
        let cam = self.camera;
        let (hw, hh) = (w as f32 / 2.0 / cam.zoom, h as f32 / 2.0 / cam.zoom);
        [cam.center[0] - hw, cam.center[1] - hh, cam.center[0] + hw, cam.center[1] + hh + 320.0]
    }

    fn dynamic(&mut self, gpu: &Gpu) -> Vec<Draw> {
        let whose = Whose::of(self.session.running(), &mut self.sprites);
        let planned = self.preview();
        let mut planned_house = Vec::new();
        if let Some(p) = planned {
            self.draw_preview(gpu, &whose, p, &mut planned_house);
        }
        let mut places = Vec::new();
        self.place_marks(gpu, planned.map(|p| p.at), |p, sprite| places.push((p, sprite)));
        let ball = self.trade_balls(gpu);
        let g = self.session.game();
        let tick_f = self.tick_f();
        let w = &g.world;
        let hpos = |p: Pos| landscape::point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        let mut out = Vec::new();
        self.depth.begin();
        self.hulls.clear();
        self.damage.tidy(g);
        let (alike, rules) = (Alike::now(), g.rules());
        let mil = &self.mil;
        let player = self.player;
        let viewer = self.viewer();
        let selected_building = match self.ui.context {
            crate::ui::Context::Building { id } => Some(id),
            _ => None,
        };
        let mut workers: Vec<(Id, Draw)> = Vec::new();
        let mut worker_slots: Vec<WorkerSlot> = Vec::new();
        // only what can reach into the view: a late game has thousands of
        // settlers off screen (on a phone that was ~5 ms a frame)
        let on_screen = self.on_screen_test();
        for e in g.entities.iter() {
            if !e.alive || !on_screen(hpos(e.pos)) {
                continue;
            }
            // fog of war: foreign settlers only where visible, nothing in
            // unexplored land, dimmed in explored land
            let fv = if e.owner == player {
                0
            } else {
                mil.fog_at(e.pos)
            };
            let Some(tint) = fog_tint_at(fv, matches!(e.kind, Kind::Pile(_) | Kind::Deco(_))) else {
                continue;
            };
            match &e.kind {
                // the player's own game has a picture of it
                Kind::Building(_) if g.is_guest(e.owner) => {}
                Kind::Settler(_) if g.is_guest_soldier(e.id) => {}
                Kind::Settler(s) if s.stype == wusel_game::dark::MANAKOPTER => {
                    kopter_draws(
                        &mut self.sprites,
                        &mut self.sets,
                        gpu,
                        g,
                        e,
                        s,
                        tick_f,
                        tint,
                        &mut out,
                    );
                }
                Kind::Settler(s) => {
                    if !s.visible {
                        continue;
                    }
                    // enemies see somebody else in a disguised saboteur or thief
                    let role = disguise::role(g, e, s, viewer);
                    let (colour, tribe, stype, carrying) =
                        role.map_or((e.owner, e.tribe, s.stype, s.carrying), |r| (r.owner, r.tribe, r.stype, r.carrying));
                    let own = wusel_game::folk::person(tribe, stype);
                    let movement = role.map_or(s.anim, |r| r.anim);
                    let like = if whose.get(colour).is_some() {
                        own
                    } else if carrying != 0 && work::walks(movement) {
                        alike.bearer(&mut self.sets, tribe, stype, movement, s.dir)
                    } else {
                        alike.person(&mut self.sets, tribe, stype)
                    };
                    let Some(gfx) = self.sets.get(20 + u32::from(like)) else {
                        continue;
                    };
                    let dir = s.dir as usize;
                    let pastime = pastime(g, e, s, tick_f as u32);
                    let (anim, anim_start) = pastime.unwrap_or((role.map_or(s.anim, |r| r.anim), s.anim_start));
                    let job = if anim > 0 && gfx.first_frame(anim as usize, dir).is_some() {
                        Some(anim as usize)
                    } else {
                        objects::group_job(gfx, wusel_game::folk::moves_like(stype) as usize, dir)
                    };
                    let Some(job) = job else { continue };
                    // (the tribe he looks like may not know this work)
                    let known = like == own || job == anim as usize;
                    let moving = (tick_f - s.step_start as f32) < s.step_ticks as f32;
                    let frames = gfx.frame_count(job, dir).max(1);
                    let step = work::Step::of(g, e.tribe, s);
                    let anim_start = step.map_or(anim_start, |step| step.since);
                    // (the first picture of its walk has a leg in the air)
                    let rests = stype == wusel_game::ids::settler::DONKEY && !moving && carrying == 0 && pastime.is_none() && step.is_none();
                    let job = if rests && gfx.first_frame(DONKEY_STANDS, dir).is_some() { DONKEY_STANDS } else { job };
                    // (nobody walks on the spot)
                    let anim_job = anim > 0
                        && known
                        && !work::walks(anim)
                        && step.is_none_or(work::Step::works)
                        && (pastime.is_some()
                            || s.strike
                            || !matches!(
                                s.activity,
                                wusel_game::entity::Activity::Idle
                                    | wusel_game::entity::Activity::GoTo { .. }
                            ));
                    let age = (tick_f - anim_start as f32).max(0.0) as usize;
                    let frame = if moving {
                        walk_frame(age, frames)
                    } else if known && role.is_some_and(|r| r.busy) {
                        let own = g.rules().frames(e.tribe, i32::from(s.anim), i32::from(s.dir)).max(1) as usize;
                        disguise::in_the_middle(age % own, own, frames)
                    } else if anim_job {
                        // (a sign for the strike is raised once, and stays up)
                        let own = if s.strike { age.min(frames - 1) } else { age % frames };
                        step.map_or(own, |step| step.picture(age, frames))
                    } else {
                        0
                    };
                    let at = work::place(g, e, s, tick_f);
                    let order = (e.pos.y as u32 * 4 + 1, e.pos.x as u32);
                    if let Some(people) = whose.get(colour) {
                        // (Settlers III has a movement for those without a bed)
                        let works = anim_job || s.strike;
                        let m = guise::moment(tick_f, anim_start, frames, moving, works, step.is_some_and(work::Step::puts_down));
                        let pose = wusel_looks::s3_for_s4::pose(stype, anim, carrying, people, m);
                        let spot = Spot { at, order, tint, color: colour.saturating_sub(1) };
                        let mut draws = Vec::new();
                        let ours = wusel_looks::s3_for_s4::figures::settler(stype, anim, carrying, s.dir, people, m);
                        let brush = Brush::new(&mut self.sprites, gpu, &mut draws);
                        let known = brush.is_some_and(|mut b| match (ours, pose) {
                            (Some(shot), _) => b.figure(spot, &shot, 1.0),
                            (None, Some(p)) => b.settler(spot, people, s.dir, &p),
                            _ => false,
                        });
                        if known {
                            match worker_patch(g, e.id, s) {
                                Some(b) => workers.extend(draws.into_iter().map(|d| (b, d))),
                                None => out.append(&mut draws),
                            }
                            continue;
                        }
                    }
                    let Some(image) = gfx.frame(job, dir, frame) else {
                        continue;
                    };
                    let Some(sprite) = self.sprites.get(
                        &gpu.device,
                        &gpu.queue,
                        gfx,
                        image,
                        colour.saturating_sub(1),
                    ) else {
                        continue;
                    };
                    if trace_id() == Some(e.id as u32) {
                        log::info!(
                            "trace {}: tick_f {tick_f:.2} job {job} dir {dir} frame {frame} at {:.1},{:.1} moving {moving}",
                            e.id, at[0], at[1]
                        );
                    }
                    // sorted at the cell holding his id (during a step
                    // already its target), also while he is shown at a
                    // virtual position; a worker at a virtual position
                    // around his building is part of its composite
                    let d = Draw { sprite, at, order, fraction: 1.0, tint };
                    match worker_patch(g, e.id, s) {
                        Some(b) => workers.push((b, d)),
                        None => out.push(d),
                    }
                }
                Kind::Pile(p) => {
                    // patch piles are drawn with their building
                    if p.amount == 0 || pile_patch(g, e.pos, p).is_some() {
                        continue;
                    }
                    if let Some(people) = whose.get(e.owner) {
                        let order = (e.pos.y as u32 * 4, e.pos.x as u32);
                        let spot = Spot { at: hpos(e.pos), order, tint, color: 0 };
                        let brush = Brush::new(&mut self.sprites, gpu, &mut out);
                        if brush.is_some_and(|mut b| b.stack(spot, people, p.good, p.amount)) {
                            continue;
                        }
                    }
                    let Some(gfx) = self.sets.get(3) else {
                        continue;
                    };
                    let Some(image) =
                        gfx.frame(p.good as usize, (p.amount.clamp(1, 8) - 1) as usize, 0)
                    else {
                        continue;
                    };
                    let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0)
                    else {
                        continue;
                    };
                    out.push(Draw {
                        sprite,
                        at: hpos(e.pos),
                        order: (e.pos.y as u32 * 4, e.pos.x as u32),
                        fraction: 1.0,
                        tint,
                    });
                }
                Kind::Building(b) => {
                    // (the Dark Tribe borrows some houses)
                    let look = look(e.tribe, b.btype);
                    let dressed = whose.of_house(e.owner, e.tribe);
                    let other = if dressed.is_none() { alike.house(&rules.data, &mut self.sets, e.tribe, b.btype) } else { None };
                    let fit = other.as_ref().map_or(Fit::OWN, |o| o.fit);
                    let Some(gfx) = self.sets.get(10 + u32::from(other.as_ref().map_or(look.tribe, |o| o.tribe))) else {
                        continue;
                    };
                    let Some(layers) = gfx.building_layers(look.btype as usize) else {
                        continue;
                    };
                    let own_tint = tint;
                    let colour = crate::sprite::linear([look.tint[0], look.tint[1], look.tint[2], 255]);
                    let part = |i: usize| (u16::from(own_tint[i]) * u16::from(colour[i]) / 255) as u8;
                    let tint = [part(0), part(1), part(2), own_tint[3]];
                    let at = hpos(e.pos);
                    let order = (e.pos.y as u32 * 4 + 2, e.pos.x as u32);
                    self.depth.house(e.pos, (e.tribe, b.btype), || g.building_info(e.tribe, b.btype).map(|i| i.block.cells(i.hotspot).collect()).unwrap_or_default());
                    let chosen = selected_building == Some(e.id);
                    if let Some(people) = dressed {
                        let spot = Spot { at, order, tint, color: e.owner.saturating_sub(1) };
                        let first = out.len();
                        let brush = Brush::new(&mut self.sprites, gpu, &mut out);
                        if brush.is_some_and(|mut brush| guise::building(&mut brush, g, e, b, (people, whose.get(e.owner)), spot, gfx, tick_f)) {
                            if b.site.is_none() {
                                building_overlays(
                                    &mut self.sprites,
                                    &mut self.sets,
                                    gpu,
                                    g,
                                    e,
                                    b,
                                    at,
                                    order,
                                    tint,
                                    chosen,
                                    Some(people),
                                    alike,
                                    &self.mil.moving,
                                    &mut out,
                                    &mut worker_slots,
                                );
                                if fv < 3 {
                                    self.damage.draw((&mut self.sprites, &mut self.sets, gpu), g, e, at, order, false, first, &mut out);
                                }
                            } else if chosen {
                                out.extend(frame_round(&mut self.sprites, &mut self.sets, gpu, at, order, own_tint));
                            }
                            continue;
                        }
                    }
                    let finished = gfx
                        .layer_frames(layers.start + 1)
                        .and_then(|(i, _)| self.sprites.get(&gpu.device, &gpu.queue, gfx, i, 0));
                    match &b.site {
                        None => {
                            let first = out.len();
                            let info = rules.data.buildings.get(usize::from(e.tribe)).and_then(|m| m.get(&b.btype.into()));
                            let body = other.as_ref().map(|o| o.info).or(info)
                                .and_then(|info| castle::body(info.house_kind, &info.patches, layers.start))
                                .and_then(|layer| gfx.layer_frames(layer))
                                .and_then(|(i, _)| self.sprites.get(&gpu.device, &gpu.queue, gfx, i, 0));
                            if let Some(sprite) = body.or(finished) {
                                out.push(Draw {
                                    sprite: fit.sized(sprite),
                                    at: fit.place(at),
                                    order,
                                    fraction: 1.0,
                                    tint,
                                });
                            }
                            building_overlays(
                                &mut self.sprites,
                                &mut self.sets,
                                gpu,
                                g,
                                e,
                                b,
                                at,
                                order,
                                own_tint,
                                chosen,
                                None,
                                // (a house of III that has no picture is the real one, with all that is at it)
                                if dressed.is_none() { alike } else { Alike::NONE },
                                &self.mil.moving,
                                &mut out,
                                &mut worker_slots,
                            );
                            if fv < 3 {
                                self.damage.draw((&mut self.sprites, &mut self.sets, gpu), g, e, at, order, other.is_none(), first, &mut out);
                            }
                        }
                        Some(site) => {
                            for part in site_parts(site, chosen) {
                                let (sprite, fraction) = match part {
                                    SitePart::Scaffold(f) => {
                                        let first = gfx.layer_frames(layers.start).map(|l| l.0);
                                        (first.and_then(|i| self.sprites.get(&gpu.device, &gpu.queue, gfx, i, 0)), f)
                                    }
                                    SitePart::House(f) => (finished, f),
                                    SitePart::Frame => {
                                        out.extend(frame_round(&mut self.sprites, &mut self.sets, gpu, at, order, own_tint));
                                        // (nothing comes after it)
                                        break;
                                    }
                                };
                                out.extend(sprite.map(|sprite| Draw { sprite: fit.sized(sprite), at: fit.place(at), order, fraction, tint }));
                            }
                        }
                    }
                }
                Kind::Deco(_) => {}
                Kind::Vehicle(v) => {
                    if v.aboard != 0 || fv >= 3 {
                        continue;
                    }
                    if wusel_game::vehicle::is_ship(v.vtype) {
                        self.depth.ship(e.pos, v.dir);
                    }
                    if let Some(people) = whose.get(e.owner) {
                        let (at, _) = vehicle_at(g, e.pos, v, tick_f);
                        let order = vehicle_order(e.pos);
                        let spot = Spot { at, order, tint, color: e.owner.saturating_sub(1) };
                        let built = if v.ready() { 1.0 } else { vehicle_progress(g, e, v).max(0.05) };
                        let brush = Brush::new(&mut self.sprites, gpu, &mut out);
                        if brush.is_some_and(|mut b| b.vehicle(spot, people, v, tick_f, built)) {
                            continue;
                        }
                    }
                    let drawn = vehicle_draws(&mut self.sprites, &mut self.sets, gpu, g, e, v, tick_f, tint, &mut out);
                    self.hulls.extend(drawn.map(|image| {
                        let (at, _) = vehicle_at(g, e.pos, v, tick_f);
                        hulls::Hull { id: e.id, set: vehicle_set(e.tribe), image, at }
                    }));
                }
            }
        }
        // workers into their building's composite, after its pile patches
        // (a worker whose building is not drawn is not drawn either)
        let mut inserts: Vec<(usize, Draw)> = Vec::new();
        for (b, mut d) in workers {
            let Some(slot) = worker_slots.iter().find(|w| w.building == b) else {
                continue;
            };
            d.order = slot.order;
            inserts.push((slot.index, d));
        }
        // (each goes before the ones that were put in at the same place)
        inserts.reverse();
        inserts.sort_by_key(|(i, _)| std::cmp::Reverse(*i));
        for (i, d) in inserts {
            out.insert(i, d);
        }
        // animals (no owner, no player colour; only where currently visible)
        if let Some(gfx) = self.sets.get(8) {
            for (_, a) in g.animals.iter() {
                if !w.inside(a.pos) || mil.fog_at(a.pos) >= 3 || !on_screen(hpos(a.pos)) {
                    continue;
                }
                let job = a.anim as usize;
                let dir = a.dir as usize % 6;
                let dir = if gfx.first_frame(job, dir).is_some() {
                    dir
                } else {
                    2
                };
                let frames = gfx.frame_count(job, dir).max(1);
                // a walking animal's frame restarts with every step (1..=10
                // of its 10-tick step); dying shows 1..N−1 and stays on the
                // last; other animations loop from their start
                let dead = matches!(a.state, wusel_game::animals::AState::Dead { .. });
                let age = (tick_f - a.anim_start as f32).max(0.0) as usize;
                let step_age = tick_f - a.step_start as f32;
                let walking = a.step_ticks > 0 && step_age >= 0.0 && step_age < a.step_ticks as f32;
                let frame = if dead {
                    (age + 1).min(frames - 1)
                } else if walking {
                    (step_age as usize + 1) % frames
                } else if matches!(
                    a.state,
                    wusel_game::animals::AState::Walk { .. } | wusel_game::animals::AState::Flee { .. }
                ) {
                    0 // between steps: the standing pose
                } else {
                    age % frames
                };
                let Some(image) = gfx.frame(job, dir, frame) else {
                    continue;
                };
                let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
                    continue;
                };
                let (pa, pb) = (hpos(a.from), hpos(a.pos));
                let t = if a.step_ticks == 0 {
                    1.0
                } else {
                    ((tick_f - a.step_start as f32) / a.step_ticks as f32).clamp(0.0, 1.0)
                };
                let at = [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t];
                // sorted at the cell holding its id
                out.push(Draw {
                    sprite,
                    at,
                    order: (a.pos.y as u32 * 4 + 1, a.pos.x as u32),
                    fraction: 1.0,
                    tint: fog_tint(mil.fog_at(a.pos)).unwrap_or([255; 4]),
                });
            }
        }
        // building placement markers
        out.extend(places.into_iter().map(|(p, sprite)| Draw { sprite, at: hpos(p), order: PEARLS, fraction: 1.0, tint: [255; 4] }));
        if let Some(sprite) = ball {
            for &p in self.trade_route.1.iter().filter(|&&p| g.world.inside(p)) {
                let order = (p.y as u32 * 4 + 3, p.x as u32);
                out.push(Draw { sprite, at: hpos(p), order, fraction: 1.0, tint: [255; 4] });
            }
        }
        out.extend(planned_house);
        out
    }

    pub(crate) fn white(&mut self, gpu: &Gpu) -> SpriteRef {
        if self.white.is_none() {
            let mut s =
                self.sprites
                    .atlas
                    .add(&gpu.device, &gpu.queue, 3, 3, &[255; 36], [0.0, 0.0]);
            let (cu, cv) = ((s.uv[0] + s.uv[2]) / 2.0, (s.uv[1] + s.uv[3]) / 2.0);
            s.uv = [cu, cv, cu, cv];
            self.white = Some(s);
        }
        self.white.unwrap()
    }

    /// Border stones on owned cells next to other land: job 533 of the
    /// object set, one frame per player.
    fn border_stones(
        &mut self,
        gpu: &Gpu,
        rows: (i32, i32),
        xmin: &impl Fn(i32) -> i32,
        cols: i32,
        out: &mut Vec<Draw>,
    ) {
        let whose = Whose::of(self.session.running(), &mut self.sprites);
        let g = self.session.game();
        let Some(gfx) = self.sets.get(5) else { return };
        let job = objects::BORDER_JOB;
        let frames = gfx.frame_count(job, 0).max(1);
        let w = &g.world;
        for y in rows.0..rows.1 {
            let x0 = xmin(y);
            for &x in self.spots.border_stones.row(y, x0, x0 + cols) {
                let p = Pos::new(x, y);
                if g.is_guest(w.owner[w.idx(p)]) {
                    continue;
                }
                let Some(tint) = fog_tint_at(self.mil.fog_at(p), false) else {
                    continue;
                };
                let i = w.idx(p);
                let owner = w.owner[i].max(1) as usize;
                if let Some(people) = whose.get(w.owner[i]) {
                    let at = landscape::point_pos(x as u32, y as u32, w.height[i]);
                    let spot = Spot { at, order: (y as u32 * 4, x as u32), tint, color: owner as u8 - 1 };
                    if Brush::new(&mut self.sprites, gpu, out).is_some_and(|mut b| b.border_post(spot, people)) {
                        continue;
                    }
                }
                let Some(image) = gfx.frame(job, 0, self.sprites.worn.drawn(owner as u8 - 1) % frames) else {
                    continue;
                };
                let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
                    continue;
                };
                out.push(Draw {
                    sprite,
                    at: landscape::point_pos(x as u32, y as u32, w.height[i]),
                    order: (y as u32 * 4, x as u32),
                    fraction: 1.0,
                    tint,
                });
            }
        }
    }

    /// Missiles (small marks on an arc) and angels rising from the dead.
    fn effects(&mut self, gpu: &Gpu, out: &mut Vec<Draw>) {
        let white = self.white(gpu);
        let whose = Whose::of(self.session.running(), &mut self.sprites);
        let g = self.session.game();
        let tick_f = self.tick_f();
        let w = &g.world;
        let hpos = |p: Pos| landscape::point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        for m in &self.mil.missiles {
            let age = tick_f - m.start as f32;
            if age < 0.0 || age >= m.ticks as f32 || !w.inside(m.from) || !w.inside(m.to) {
                continue;
            }
            if self.mil.fog_at(m.from) >= 3 && self.mil.fog_at(m.to) >= 3 {
                continue;
            }
            let Some(look) = crate::mil_view::missile_look(m.missile) else {
                continue; // Thor's hammer: only the effect at the target
            };
            let fl = m.flight(&look, hpos);
            // war machines and warships keep the simulation's flight time
            // (their hit lands then): the path is stretched over it
            let t = if matches!(m.kind, 8 | 10) && m.ticks > 1 {
                age / (m.ticks - 1).max(1) as f32 * fl.n as f32
            } else {
                age
            }
            .min(fl.n as f32);
            let order = (m.to.y.max(m.from.y) as u32 * 4 + 3, u32::MAX);
            if guise::throws_nets(whose.get(m.owner), m.missile) {
                let spot = Spot { at: fl.at(t), order, tint: [255; 4], color: 0 };
                let brush = Brush::new(&mut self.sprites, gpu, out);
                if brush.is_some_and(|mut b| b.net(spot, t / fl.n.max(1) as f32)) {
                    continue;
                }
            }
            let (set, job) = if look.effect >= 100 {
                (37, look.effect as usize - 100)
            } else {
                (6, look.effect as usize)
            };
            let Some(gfx) = self.sets.get(set) else { continue };
            let dir = if gfx.first_frame(job, fl.dir).is_some() { fl.dir } else { 0 };
            let frame = if look.animated {
                age as usize % gfx.frame_count(job, dir).max(1)
            } else {
                0
            };
            let Some(image) = gfx.frame(job, dir, frame) else { continue };
            let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
                continue;
            };
            out.push(Draw {
                sprite,
                at: fl.at(t),
                order,
                fraction: 1.0,
                tint: [255; 4],
            });
        }
        // our own fighters fall; under the angel
        for f in &self.mil.fallen {
            if !w.inside(f.at) || self.mil.fog_at(f.at) >= 3 {
                continue;
            }
            let Some(people) = whose.get(f.owner) else { continue };
            let (done, seen) = f.look(tick_f);
            let Some(shot) = wusel_looks::s3_for_s4::figures::dying(f.stype, f.dir, people, done) else { continue };
            let order = (f.at.y as u32 * 4, f.at.x as u32);
            let spot = Spot { at: hpos(f.at), order, tint: [255, 255, 255, (seen * 255.0) as u8], color: f.owner.saturating_sub(1) };
            if let Some(mut b) = Brush::new(&mut self.sprites, gpu, out) {
                b.figure(spot, &shot, 1.0);
            }
        }
        // nets over those who cannot move
        for n in &self.mil.nets {
            let Some((since, e)) = n.since.zip(g.entities.get(n.over).filter(|e| e.alive)) else { continue };
            let Kind::Settler(s) = &e.kind else { continue };
            if !s.visible || self.mil.fog_at(e.pos) >= 3 || !guise::throws_nets(whose.get(n.owner), wusel_game::military::missile::DART) {
                continue;
            }
            let order = (e.pos.y as u32 * 4 + 2, e.pos.x as u32);
            let spot = Spot { at: work::place(g, e, s, tick_f), order, tint: [255; 4], color: 0 };
            if let Some(mut b) = Brush::new(&mut self.sprites, gpu, out) {
                b.caught(spot, (tick_f - since as f32).max(0.0) as u32);
            }
        }
        // impact / destruction animations (job = effect id; those of the add-ons from 100 on)
        for addon in [false, true] {
            let Some(gfx) = self.sets.effects(addon) else {
                continue;
            };
            for ef in &self.mil.effects {
                if tick_f < ef.start as f32 || !w.inside(ef.at) || self.mil.fog_at(ef.at) >= 3 || (ef.effect >= 100) != addon {
                    continue;
                }
                let job = if addon {
                    ef.effect as usize - 100
                } else {
                    ef.effect as usize
                };
                let dir = (0..16).find(|&d| gfx.first_frame(job, d).is_some());
                let Some(dir) = dir else { continue };
                let age = (tick_f - ef.start as f32) as usize;
                if age >= gfx.frame_count(job, dir).max(1) {
                    continue;
                }
                let Some(image) = gfx.frame(job, dir, age) else {
                    continue;
                };
                let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
                    continue;
                };
                out.push(Draw {
                    sprite,
                    at: hpos(ef.at),
                    order: (ef.at.y as u32 * 4 + 3, ef.at.x as u32),
                    fraction: 1.0,
                    tint: [255; 4],
                });
            }
        }
        // butterflies, birds, seagulls (effects, too); fish, dolphins, sharks (animals)
        if let Some(gfx) = self.sets.effects(false) {
            for f in &self.mil.critters.flyers {
                let Some(tint) = fog_tint_at(self.mil.fog_at(f.from), false) else { continue };
                let age = (tick_f - f.start as f32).max(0.0);
                let job = f.job as usize;
                let frame = (age as usize + f.frame as usize) % gfx.frame_count(job, f.dir).max(1);
                let Some(image) = gfx.frame(job, f.dir, frame) else { continue };
                let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
                    continue;
                };
                let (a, b) = (hpos(f.from), hpos(f.to));
                let t = (age / f.ticks.max(1) as f32).min(1.0);
                out.push(Draw {
                    sprite,
                    at: [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
                    order: above_all(f.from),
                    fraction: 1.0,
                    tint,
                });
            }
        }
        if let Some(gfx) = self.sets.get(8) {
            for s in &self.mil.critters.swimmers {
                let (job, age) = (s.job as usize, (tick_f - s.start as f32).max(0.0) as usize);
                if self.mil.fog_at(s.at) >= 3 || age >= gfx.frame_count(job, s.dir) {
                    continue;
                }
                let Some(image) = gfx.frame(job, s.dir, age) else { continue };
                let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
                    continue;
                };
                out.push(Draw {
                    sprite,
                    at: hpos(s.at),
                    order: (s.at.y as u32 * 4 + 1, s.at.x as u32),
                    fraction: 1.0,
                    tint: [255; 4],
                });
            }
        }
        // temple strikes: a dark bolt from the temple to the victim
        for &(from, to, start) in &self.mil.strikes {
            let t = (tick_f - start as f32) / crate::mil_view::STRIKE_TICKS as f32;
            if !(0.0..1.0).contains(&t) || !w.inside(from) || !w.inside(to) {
                continue;
            }
            if self.mil.fog_at(to) >= 3 {
                continue;
            }
            let (a, b) = (hpos(from), hpos(to));
            let mut s = white;
            s.size = [7.0, 7.0];
            s.offset = [-3.5, -40.0];
            for k in 0..3 {
                let tk = (t - k as f32 * 0.08).max(0.0);
                out.push(Draw {
                    sprite: s,
                    at: [
                        a[0] + (b[0] - a[0]) * tk,
                        a[1] + (b[1] - a[1]) * tk + 30.0 * tk,
                    ],
                    order: (to.y.max(from.y) as u32 * 4 + 3, k),
                    fraction: 1.0,
                    tint: [120, 40, 160, 220 - k as u8 * 60],
                });
            }
        }
        // mushrooms dissolve, their spores fly to the farm
        for &(from, to, start, grow, until) in &self.mil.spores {
            if !w.inside(from) || !w.inside(to) || self.mil.fog_at(from) >= 3 {
                continue;
            }
            let Some(gfx) = self.sets.effects(false) else { continue };
            let age = (tick_f - start as f32).max(0.0);
            let (job, t) = match age < grow as f32 {
                true => (crate::mil_view::fx::SPORES_GROW, 0.0),
                false => (crate::mil_view::fx::SPORES, (age - grow as f32) / (until - start - grow).max(1) as f32),
            };
            let frame = age as usize % gfx.frame_count(job, 0).max(1);
            let Some(image) = gfx.frame(job, 0, frame) else { continue };
            let Some(sprite) = self.sprites.get(&gpu.device, &gpu.queue, gfx, image, 0) else {
                continue;
            };
            let (a, mut b) = (hpos(from), hpos(to));
            let up = if job == crate::mil_view::fx::SPORES { 18.0 } else { 0.0 };
            b = [b[0] - 48.0, b[1] - 90.0];
            out.push(Draw {
                sprite,
                at: [a[0] + (b[0] - a[0]) * t, a[1] - up + (b[1] - a[1] + up) * t],
                order: (from.y.max(to.y) as u32 * 4 + 3, from.x as u32),
                fraction: 1.0,
                tint: [255; 4],
            });
        }
        for an in &self.mil.angels {
            if !w.inside(an.at) || self.mil.fog_at(an.at) >= 3 {
                continue;
            }
            let tribe = g.tribe_of(an.owner);
            // SETTLER_ANGEL_01..03 = 57..59 (only direction 2 exists)
            let stype = 56 + an.angel as usize;
            let like = Alike::now().soldier(&mut self.sets, tribe, stype as u16);
            let Some(gfx) = self.sets.get(20 + u32::from(like)) else {
                continue;
            };
            let Some(job) = objects::group_job(gfx, stype, 2) else {
                continue;
            };
            // the rise plays once (12 frames, 2 ticks each), then the angel is gone
            let age = (tick_f - an.start as f32).max(0.0);
            let frames = gfx.frame_count(job, 2).max(1);
            let life = (frames * crate::mil_view::ANGEL_FRAME_TICKS) as f32;
            if age >= life {
                continue;
            }
            let frame = age as usize / crate::mil_view::ANGEL_FRAME_TICKS;
            let Some(image) = gfx.frame(job, 2, frame.min(frames - 1)) else {
                continue;
            };
            let Some(sprite) = self.sprites.get(
                &gpu.device,
                &gpu.queue,
                gfx,
                image,
                an.owner.saturating_sub(1),
            ) else {
                continue;
            };
            let p = hpos(an.at);
            let fade = (1.0 - age / life).clamp(0.0, 1.0);
            out.push(Draw {
                sprite,
                at: [p[0], p[1] - age * 1.5],
                order: (an.at.y as u32 * 4 + 3, an.at.x as u32),
                fraction: 1.0,
                tint: [255, 255, 255, (fade * 230.0) as u8],
            });
        }
    }

    /// Where the selected units go, see `stops`: their ways, the pictures of a flag, its cloth, the rim of a dot and
    /// the dot, and the colour.
    fn goals(&mut self, gpu: &Gpu) -> Option<(Vec<stops::Way>, [SpriteRef; 4], [u8; 4])> {
        if !crate::options::on("goal_marks") {
            return None;
        }
        let g = self.session.game();
        let ways = self.stops.ways(g, &self.mil.selected);
        let first = self.mil.selected.first().filter(|_| !ways.is_empty())?;
        let owner = g.entities.get(*first).map_or(self.player, |e| e.owner);
        let pictures = *self.stop_pictures.get_or_insert_with(|| {
            use stops::drawn::{self, DOT, FINE, FLAG, FOOT};
            let fine = 1.0 / FINE as f32;
            let mut add = |(w, h): (u32, u32), picture: Vec<u8>, [x, y]: [f32; 2]| {
                let s = self.sprites.atlas.add(&gpu.device, &gpu.queue, w * FINE, h * FINE, &picture, [0.0; 2]);
                SpriteRef { size: s.size.map(|v| v * fine), offset: [-x, -y], ..s }
            };
            let middle = [DOT as f32 / 2.0; 2];
            [add(FLAG, drawn::pole(), FOOT), add(FLAG, drawn::pennant(), FOOT), add((DOT, DOT), drawn::dot(2.2), middle), add((DOT, DOT), drawn::dot(1.2), middle)]
        });
        let [r, green, b] = self.sprites.worn.rgb(owner.saturating_sub(1));
        // (in full colour: a dark one would not be seen on the land)
        let most = u32::from(r.max(green).max(b).max(1));
        let [r, green, b] = [r, green, b].map(|v| (u32::from(v) * 255 / most) as u8);
        Some((ways, pictures, [r, green, b, 255]))
    }

    /// The way of the selected units and flags at their goals.
    fn goal_marks(&mut self, gpu: &Gpu) {
        let Some((ways, [flag, cloth, rim, dot], full)) = self.goals(gpu) else { return };
        // (from far away it is no smaller)
        let k = (1.0 / self.camera.zoom).max(1.0);
        let w = &self.session.game().world;
        let height = |x: i32, y: i32| {
            let p = Pos::new(x, y);
            if w.inside(p) { f32::from(w.height[w.idx(p)]) } else { 0.0 }
        };
        // (between the nodes it is as high as they are together)
        let at = |[x, y]: [f32; 2]| {
            let (left, top) = (x.floor(), y.floor());
            let (tx, ty, x0, y0) = (x - left, y - top, left as i32, top as i32);
            let row = |y| height(x0, y) * (1.0 - tx) + height(x0 + 1, y) * tx;
            let high = row(y0) * (1.0 - ty) + row(y0 + 1) * ty;
            [(x - y * 0.5) * landscape::TILE_W, y * landscape::TILE_H - high * landscape::HEIGHT_PX]
        };
        for way in &ways {
            let line: Vec<[f32; 2]> = way.line.iter().map(|p| at(*p)).collect();
            let dots = stops::dots(&line, k);
            dots.iter().for_each(|p| self.batch.push_scaled(&rim, *p, k, [0, 0, 0, 255]));
            dots.iter().for_each(|p| self.batch.push_scaled(&dot, *p, k, full));
        }
        for p in ways.iter().flat_map(|way| &way.flags) {
            let p = at([p.x as f32, p.y as f32]);
            self.batch.push_scaled(&flag, p, k * stops::drawn::LARGE, [255; 4]);
            self.batch.push_scaled(&cloth, p, k * stops::drawn::LARGE, full);
        }
    }

    /// The signs above units: selection frame, spell icon, health icon.
    fn unit_signs(&self) -> Vec<(Id, [Option<usize>; 3])> {
        let g = self.session.game();
        let mut marks = Vec::new();
        // spell icons on every visible unit, any owner, selected or not
        let tick = g.tick;
        for (&id, u) in &g.mil.units {
            let Some(e) = g.entities.get(id).filter(|e| e.alive) else { continue };
            let Kind::Settler(s) = &e.kind else { continue };
            if !s.visible || (e.owner != self.player && self.mil.fog_at(e.pos) >= 3) {
                continue;
            }
            let icon = if u.bloodlust_until > tick {
                32
            } else if u.shield_until > tick {
                35
            } else if u.frightened_until > tick {
                33
            } else if u.frozen_until > tick {
                34
            } else {
                continue;
            };
            if !self.mil.selected.contains(&id) {
                marks.push((id, [None, Some(icon), None]));
            }
        }
        // whoever fetches the tool of a specialist can be told apart, but not selected yet
        let fetches = |e: &&Entity| e.alive && matches!(&e.kind, Kind::Settler(s) if s.visible && crate::game_flow::becomes_specialist(s));
        let recruits = self.converting.iter().filter(|_| self.looked.is_none()).filter_map(|&id| g.entities.get(id).filter(fetches));
        marks.extend(recruits.map(|e| (e.id, [Some(marks::RECRUIT), None, None])));
        for &id in &self.mil.selected {
            let Some(e) = g.entities.get(id) else {
                continue;
            };
            if let Kind::Vehicle(v) = &e.kind {
                let hp = (e.health, g.vehicle_max_hp(e.tribe, v.vtype));
                let ammo = wusel_game::vehicle::is_armed(v.vtype).then(|| {
                    let full = match wusel_game::vehicle::shoots_with_mana(e.tribe) {
                        true => 40,
                        false => i32::from(g.max_ammo(id)),
                    };
                    (g.shots_left(id) as i32, full)
                });
                let (frame, ammo, health) = marks::vehicle(v.vtype, hp, ammo);
                marks.push((id, [Some(frame), ammo, health]));
                continue;
            }
            let Kind::Settler(s) = &e.kind else { continue };
            // accessory icons at the settler's sprite anchor: the
            // selection frame by rank, then the health bar
            let frame = marks::settler(s.stype);
            let health = g.settler_hp(id).filter(|_| marks::has_health(s.stype)).map(|(hp, max)| marks::left(hp, max, 7) + 2);
            let spell = g.mil.units.get(&id).and_then(|u| {
                let t = g.tick;
                [(u.bloodlust_until, 32), (u.shield_until, 35), (u.frightened_until, 33), (u.frozen_until, 34)]
                    .into_iter()
                    .find(|(until, _)| *until > t)
                    .map(|x| x.1)
            });
            marks.push((id, [Some(frame), spell, health]));
        }
        marks
    }

    /// The signs above the selected units.
    fn selection_marks(&mut self, gpu: &Gpu) {
        let signs = self.unit_signs();
        let g = self.session.game();
        let tick_f = self.tick_f();
        let anchor = |id: Id| {
            let e = g.entities.get(id)?;
            match &e.kind {
                Kind::Vehicle(v) => Some(vehicle_at(g, e.pos, v, tick_f).0),
                Kind::Settler(s) => Some(work::place(g, e, s, tick_f)),
                _ => None,
            }
        };
        let marks: Vec<([f32; 2], [Option<usize>; 3])> = signs.into_iter().filter_map(|(id, signs)| Some((anchor(id)?, signs))).collect();
        // all frames, then all spell icons, then all health icons (drawn
        // after the object layer)
        if let Some(gfx) = self.sets.get(7) {
            for pass in 0..3 {
                for (at, signs) in &marks {
                    let Some(img) = signs[pass] else { continue };
                    if let Some(sp) = self.sprites.get(&gpu.device, &gpu.queue, gfx, img, 0) {
                        self.batch.push(&sp, *at, [255; 4]);
                    }
                }
            }
        }
    }

    /// Screen position of an entity's body (window pixels), and how many of them a pixel of the pictures has there.
    fn unit_screen(&self, eye: &eye::Eye, id: Id) -> Option<([f32; 2], f32)> {
        let g = self.session.game();
        let e = g.entities.get(id)?;
        let Kind::Vehicle(v) = &e.kind else { return eye.spot(&g.world, e.pos, 15.0) };
        let up = if wusel_game::vehicle::is_ship(v.vtype) { 25.0 } else { 15.0 };
        eye.between(&g.world, (v.from, e.pos), solid::part(self.tick_f(), v.step_start, v.step_ticks.into()), up)
    }

    /// Find-settler page search: type `t` (0 = none chosen), mode 0 next
    /// unit (newest → oldest, wrapping), 1 the visible ones on screen, 2
    /// those in the land sector at the screen centre.
    pub fn find_settlers(&mut self, t: u16, mode: u8) {
        use crate::ui::finder;
        use wusel_game::military::{warrior_type, wt};
        let (w, h) = self.ui.screen;
        let player = self.player;
        let g = self.session.game();
        if finder::only_shown(t) {
            if let Some(at) = self.ui.next_shown(g, t) {
                // (chosen like anybody else who is found, so that one sees which it is)
                let found: Vec<Id> = self.ui.finder.last.filter(|&id| crate::mil_view::donkey_to_see(g, player, id)).into_iter().collect();
                self.end_placing();
                self.mil.selected.clone_from(&found);
                self.ui.units = found;
                self.center_on(at);
            }
            return;
        }
        // the local player's settlers of a type with a warrior type, or vehicles, newest first
        let list = |t: u16| finder::all(g, player, t);
        let levels = |t: u16| -> Vec<u16> {
            match t {
                29 | 32 | 35 | 38 | 41 | 61 | 71 | 74 | 77 | 80 => vec![t, t + 1, t + 2],
                _ => vec![t],
            }
        };
        let mut found: Vec<Id> = Vec::new();
        let limit = g.max_group();
        let mut centre = false;
        match (t, mode) {
            (0, _) => {}
            (_, 0) => {
                centre = true;
                let cur = match self.mil.selected.as_slice() {
                    [one] => g
                        .entities
                        .get(*one)
                        .filter(|e| finder::is(e, t))
                        .map(|e| e.id),
                    _ => None,
                };
                let l = list(t);
                let next = cur
                    .and_then(|c| l.iter().position(|&x| x == c))
                    .and_then(|i| l.get(i + 1).copied());
                let mut pick = next.or_else(|| l.first().copied());
                // soldiers fall back to the next level (not the catapultist)
                let mut tt = t;
                while pick.is_none() && matches!(tt, 29 | 30 | 32 | 33 | 35 | 36 | 38 | 39 | 41 | 42) {
                    tt += 1;
                    pick = list(tt).first().copied();
                }
                found.extend(pick);
            }
            (_, 1) => {
                let eye = self.eye(w, h);
                let class = warrior_type(t);
                let matches_class = |s: u16| {
                    if matches!(class, wt::SWORD | wt::BOW | wt::SPECIAL | wt::LEADER | wt::PRIEST) {
                        warrior_type(s) == class
                    } else {
                        s == t
                    }
                };
                for e in g.entities.iter() {
                    let meant = match &e.kind {
                        Kind::Settler(s) => s.visible && matches_class(s.stype),
                        _ => finder::is(e, t),
                    };
                    if !e.alive || e.owner != player || !meant {
                        continue;
                    }
                    if let Some((sp, _)) = self.unit_screen(&eye, e.id) {
                        if sp[0] >= 1.0 && sp[1] >= 1.0 && sp[0] <= w as f32 && sp[1] <= h as f32 {
                            found.push(e.id);
                        }
                    }
                    if found.len() >= limit {
                        break;
                    }
                }
            }
            // (the sea has no sectors)
            _ if finder::is_ship(t) => {
                centre = true;
                found = list(t);
                found.truncate(limit);
            }
            _ => {
                centre = true;
                let tiling = g.tiling.as_ref();
                let sector = self
                    .pick(w as f32 / 2.0, h as f32 / 2.0, w, h)
                    .map_or(0, |p| tiling.map_or(0, |ti| ti.sector(&g.world, p)));
                if sector > 0 {
                    'outer: for lt in levels(t) {
                        for id in list(lt) {
                            if found.len() >= limit {
                                break 'outer;
                            }
                            let e = g.entities.get(id).unwrap();
                            if tiling.map_or(0, |ti| ti.sector(&g.world, e.pos)) == sector {
                                found.push(id);
                            }
                        }
                    }
                }
            }
        }
        // the port's selection only holds what it can command
        found.retain(|&id| crate::mil_view::selectable(g, player, id));
        let at = found.first().and_then(|&id| g.entities.get(id)).map(|e| e.pos);
        // the find page stays open (no context panel)
        self.end_placing();
        self.mil.selected = found;
        self.ui.units = self.mil.selected.clone();
        if let (true, Some(p)) = (centre, at) {
            self.center_on(p);
        }
    }

    /// Centre the camera on the first selected unit.
    pub fn follow_selection(&mut self) {
        let g = self.session.game();
        if let Some(e) = self.mil.selected.first().and_then(|&id| g.entities.get(id)) {
            let h = g.world.height[g.world.idx(e.pos)];
            self.camera.center = landscape::point_pos(e.pos.x as u32, e.pos.y as u32, h);
        }
    }

    pub fn clear_selection(&mut self) {
        self.mil.selected.clear();
        self.ui.units.clear();
    }

    /// An entity standing within `r` cells of `at` (spiral order) that
    /// satisfies `f` (map_obj ids; vehicle markers 1..6 are skipped).
    fn entity_near(
        &self,
        at: Pos,
        r: usize,
        f: impl Fn(&wusel_game::entity::Entity) -> bool,
    ) -> Option<Id> {
        let g = self.session.game();
        let w = &g.world;
        wusel_game::grid::Spiral::get()
            .up_to(r)
            .iter()
            .map(|e| at.offset(e.dx as i32, e.dy as i32))
            .filter(|&c| w.inside(c))
            .map(|c| w.map_obj[w.idx(c)])
            .filter(|&o| o >= 7)
            .find(|&o| g.entities.get(o).is_some_and(|e| e.alive && f(e)))
    }

    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, w: u32, h: u32) {
        self.begin_frame(gpu, self.zoom());
        self.render_in(gpu, target, [0, 0, w, h], true);
    }

    /// Before the views of a frame are drawn; `zoom`: the nearest one's.
    pub fn begin_frame(&mut self, gpu: &Gpu, zoom: f32) {
        self.sprites.begin_frame(&gpu.device, &gpu.queue, zoom);
        self.land_pipe.choose(&gpu.device, &gpu.queue);
        self.land_pipe.update(&gpu.device, &gpu.queue);
    }

    /// Exchange sprites with another view of the same split screen: all are
    /// drawn from one atlas.
    pub fn lend_sprites(&mut self, to: &mut Scene) {
        std::mem::swap(&mut self.sprites, &mut to.sprites);
    }

    /// Other games have a part in this match.
    pub fn is_mixed(&self) -> bool {
        self.guests.is_some()
    }

    /// Graphics for the view just drawn are still being loaded.
    pub fn loading(&self) -> bool {
        self.solid.comes() || self.sprites.loading() || self.land_pipe.loading() || self.guests.as_ref().is_some_and(|g| g.is_loading())
    }

    /// Everything is as large as it has to be in a part of the window of this size; the pixels of the interface there.
    fn fit(&mut self, part: (u32, u32)) -> (u32, u32) {
        // (a picture for `Upscale` has the right size)
        self.screen = crate::upscale::game_size(part, crate::upscale::factor(part.1).min(1.0));
        self.enlarge(if self.bare { 1.0 } else { crate::panel_size::times(self.screen) });
        crate::upscale::game_size(self.screen, self.enlarged)
    }

    /// Draw into `rect` (x, y, w, h) of the target: one view of a split
    /// screen; `clear`: the first view clears the whole target.
    pub fn render_in(&mut self, gpu: &Gpu, target: &wgpu::TextureView, rect: [u32; 4], clear: bool) {
        let part = (rect[2].max(1), rect[3].max(1));
        let (gw, gh) = self.fit(part);
        let simple = crate::simple::on();
        // (twice as large is even by itself)
        if self.ui_pipe.is_even() != (self.enlarged != 1.0 && !(simple && self.enlarged.fract() == 0.0)) {
            let make = if self.ui_pipe.is_even() { SpritePipeline::new } else { SpritePipeline::even };
            self.ui_pipe = make(&gpu.device, target.texture().format(), &self.sprites.atlas);
        }
        let pixels = crate::options::pixels();
        if self.sprite_pipe.pixels() != pixels {
            self.sprite_pipe = SpritePipeline::with(&gpu.device, target.texture().format(), &self.sprites.atlas, pixels);
        }
        self.sprite_pipe.seen_at(self.zoom() * part.0 as f32 / self.screen.0 as f32);
        // (simple: whole pixels, and a ground that stays)
        self.solid.part = part;
        self.go_solid(gpu, target.texture().format());
        let stays = simple && self.screen == part && !self.blind && !self.solid.on;
        let (exact, whole) = (self.camera, wusel_gpu::stays::whole(self.camera, self.zoom()));
        if stays {
            self.camera = whole;
        }
        self.prepare_in(gpu, [0, 0, gw, gh]);
        let windowed = !self.only_land && self.ui.window_rect().is_some();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let changed = self.land.take_changed();
        match stays && self.guests.is_none() && !self.blind {
            true => self.keep_ground(gpu, &mut enc, target.texture().format(), part, &changed),
            false => self.stays = None,
        }
        let load = if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
        let seen_at = self.zoom() * part.0 as f32 / self.screen.0 as f32;
        let sharper = crate::options::graphics().filter(|_| !self.solid.on && crate::hd::on()).map(|g| g.sharper(seen_at));
        let land = self.sharpen.land(gpu, target, sharper);
        let into_part = |pass: &mut wgpu::RenderPass| {
            let (w, h) = part;
            pass.set_viewport(rect[0] as f32, rect[1] as f32, w as f32, h as f32, 0.0, 1.0);
            pass.set_scissor_rect(rect[0], rect[1], w, h);
        };
        let interface = |pass: &mut wgpu::RenderPass| {
            let under = if windowed { self.ui.above_window.min(self.ui_batch.len()) } else { self.ui_batch.len() };
            self.ui_pipe.draw_some(pass, &self.sprites.atlas, &self.ui_batch, 0..under);
        };
        {
            let mut pass = pass(&mut enc, &land, load, self.solid.watch());
            into_part(&mut pass);
            self.paint_world(gpu, &mut pass);
            if !self.sharpen.is_on() {
                interface(&mut pass);
            }
        }
        if self.sharpen.is_on() {
            gpu.queue.submit([enc.finish()]);
            // (the HD graphics have two dots for each of the original's)
            self.sharpen.put(gpu, target, load, [rect], seen_at / 2.0);
            enc = gpu.device.create_command_encoder(&Default::default());
            let mut pass = pass(&mut enc, target, wgpu::LoadOp::Load, None);
            into_part(&mut pass);
            interface(&mut pass);
        } else {
            self.solid.done(&mut enc);
        }
        let orders = enc.finish();
        self.solid.handed();
        gpu.queue.submit([orders]);
        if windowed {
            self.paint_window(gpu, target, [rect[0], rect[1], part.0, part.1]);
        }
        if stays && self.camera.center == whole.center {
            // (slow movements add up)
            self.camera.center = exact.center;
        }
        crate::fps::lap(6);
    }

    /// Draws of the ground what is not there yet from the last picture.
    fn keep_ground(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, format: wgpu::TextureFormat, size: (u32, u32), changed: &[[f32; 4]]) {
        let mut stays = self.stays.take().unwrap_or_else(|| Stays::new(&gpu.device, format));
        let mut parts = stays.go((&gpu.device, &gpu.queue), size, &self.camera, self.zoom(), self.land_pipe.version() << 1 | u64::from(self.ground_from_afar));
        // (beyond the map there is nothing)
        parts.extend(changed.iter().filter_map(|c| stays.part_of(*c)));
        let world = self.world(gpu, &self.sprites.atlas, GameId::S4);
        stays.draw(enc, &parts, |pass| world.land(pass));
        self.stays = Some(stays);
    }

    /// The world as it has been prepared last.
    fn paint_world(&self, gpu: &Gpu, pass: &mut wgpu::RenderPass) {
        if self.blind {
            return;
        }
        if self.solid.on && !self.in_window {
            self.solid.paint(pass);
            return self.sprite_pipe.draw(pass, &self.sprites.atlas, &self.batch);
        }
        let world = self.world(gpu, &self.sprites.atlas, GameId::S4);
        match &self.stays {
            Some(ground) => ground.put(pass),
            None => world.land(pass),
        }
        world.things(pass, None, None);
        if let Some(guests) = &self.guests {
            guests.top(pass);
        }
    }

    /// What [`Self::prepare_in`] has prepared, without the interface.
    /// `game`: whose rows are painted between its own.
    pub(crate) fn world<'a>(&'a self, gpu: &'a Gpu, atlas: &'a crate::sprite::Atlas, game: GameId) -> World4<'a> {
        World4 { scene: self, gpu, atlas, game }
    }

    /// The sprites' atlas, for a view that borrows them.
    pub(crate) fn atlas(&self) -> &crate::sprite::Atlas {
        &self.sprites.atlas
    }

    /// The same moment as in another game's picture, which this is a part of.
    pub(crate) fn part_of(&mut self, camera: Camera, acc_ms: f32) {
        (self.camera, self.acc_ms) = (camera, acc_ms);
        // (nobody tells it how much time has gone by, only how far the match is)
        self.water = f64::from(self.tick_f()) * f64::from(BEAT.length());
    }

    /// Everything of a picture that needs no render pass.
    pub(crate) fn prepare_in(&mut self, gpu: &Gpu, rect: [u32; 4]) {
        let (w, h) = (rect[2].max(1), rect[3].max(1));
        crate::fps::begin();
        self.view = (w, h);
        self.wear();
        let mut parts = vec![self.land_rect(w, h)];
        if !self.bare {
            self.ui.screen = (w, h);
            self.ui.text.dense = self.enlarged;
            self.ui.text.edge = crate::options::on("clear_letters");
            self.ui.fit_window();
            parts.extend(self.window_land());
        }
        self.blind = !self.bare && crate::options::hides_world();
        if self.solid.on {
            // (what is left of the flat land is that in the window)
            parts.remove(0);
        }
        if !self.blind && !parts.is_empty() {
            self.refresh_world(gpu, &parts);
        }
        self.scan_markers();
        self.update_trade_route();
        let tick_f = self.tick_f();
        let (camera, screen) = self.on_screen(w, h);
        let turned = self.with_pose(|pose, _| pose.turned()).unwrap_or(0.0);
        let audio_view = crate::audio::View { turned, ..crate::audio::View::new(&camera, screen.0, screen.1) };
        let whose = Whose::of(self.session.running(), &mut self.sprites);
        self.audio.set_guises(whose.all());
        self.audio.few_equal = crate::options::on("few_equal_sounds");
        self.audio.update(self.session.game(), &audio_view, tick_f, self.mil.fog.as_ref(), &self.mil.moving);
        for (at, what) in std::mem::take(&mut self.mil.notices) {
            if matches!(what, wusel_game::notices::Notice::NoWood | wusel_game::notices::Notice::NoStone | wusel_game::notices::Notice::NoFish | wusel_game::notices::Notice::NoAnimals) && self.find_more_work(at) {
                continue;
            }
            let g = self.session.game();
            let spot = || {
                let here = |e: &&wusel_game::entity::Entity| e.alive && e.pos == at && e.owner == self.player && matches!(e.kind, wusel_game::entity::Kind::Building(_));
                let house = g.entities.iter().find(here).map(|e| (e.id, e.uid));
                crate::ui::news::Spot { at, house, what: crate::ui::news::About::Event(what), tick: g.tick }
            };
            if let Some((name, kind)) = crate::warnings::line(what) {
                let spot = spot();
                self.ui.push_warning(name, kind, spot);
            } else if let Some(text) = crate::warnings::own_words(what) {
                use crate::warnings::{Wishes, kind::RESOURCES};
                if what != wusel_game::notices::Notice::NoAnimals {
                    self.ui.push_message(text, None, true);
                } else if Wishes::now().lets(RESOURCES) {
                    let spot = spot();
                    self.ui.push_kind(text, RESOURCES, spot);
                }
            }
        }
        self.tell_stuck_sites();
        let now = self.session.game().tick;
        for (sound, at) in self.mil.scripts.due(now) {
            self.audio.play_at_cell(self.session.game(), &audio_view, sound, at);
        }
        // sounds of vehicle / Dark Tribe events
        for (id, p) in std::mem::take(&mut self.mil.sounds) {
            let g = self.session.game();
            if g.world.inside(p) && self.mil.fog_at(p) < 3 {
                self.audio.play_at_cell(g, &audio_view, id, p);
            }
        }
        crate::fps::lap(0);
        self.prepare_world(gpu, w, h);
        crate::fps::lap(3);
        self.ui_batch.clear();
        if !self.bare {
            self.interface(gpu, w, h);
        }
        let (k, (_, (w, h))) = (self.enlarged, self.on_screen(w, h));
        let ui_view = Camera { center: [w as f32 / k / 2.0, h as f32 / k / 2.0], zoom: k }.matrix(w, h);
        self.ui_pipe
            .prepare(&gpu.device, &gpu.queue, &self.ui_batch, ui_view);
        crate::fps::lap(5);
    }

    /// From far away the trees and all else that stays where it is come from the card
    /// ([`crate::far`]); returns whether they do.
    fn far_away(&mut self, gpu: &Gpu, whose: &Whose, rows: (i32, i32), view: [[f32; 4]; 4]) -> bool {
        // (the fields and border posts of who looks like a people of Settlers III are not among them)
        let zoom = self.zoom();
        if zoom >= crate::far::BELOW || self.never_far || !whose.nobody() {
            return false;
        }
        let far = self.far.get_or_insert_with(|| Box::new(crate::far::Far::new(&gpu.device, self.land_pipe.format)));
        let g = self.session.game();
        let there = far.follow(gpu, g, self.mil.fog.as_ref(), &self.spots, &self.sprites.worn, &mut self.sets, &mut self.tree_falls, rows, zoom, fog_tint_at, !self.land_pipe.waves());
        if there {
            far.prepare(gpu, view, zoom, g.tick, gusts(self.wind));
        }
        there
    }

    /// Trees, stones, plants and waves of the visible area (animated).
    fn standing(&mut self, gpu: &Gpu, whose: &Whose, rows: (i32, i32), xmin: &impl Fn(i32) -> i32, cols: i32, draws: &mut Vec<Draw>) {
        // map objects of the visible area (animated)
        let world = &self.session.game().world;
        let tick = self.session.game().tick;
        // water waves: per cell before the deco object
        let mut waves = Vec::new();
        let mil = &self.mil;
        if !self.land_pipe.waves() {
            objects::wave_sprites(
                &gpu.device,
                &gpu.queue,
                &mut self.sprites,
                &mut self.sets,
                world,
                &self.spots.waves,
                rows,
                xmin,
                cols,
                tick,
                |x, y| mil.fog_at(Pos::new(x, y)),
                &mut waves,
            );
        }
        // (they lie flat on the water: below everything, or those of the next row would wash over
        // ships and piers)
        draws.extend((0..).zip(waves).filter_map(|(n, (p, fog))| {
            Some(Draw {
                sprite: p.sprite,
                at: p.at,
                order: (0, n),
                fraction: 1.0,
                tint: fog_tint(fog)?,
            })
        }));
        let mut objs = Vec::new();
        let stones = crate::options::on("stones_in_fog");
        let tint_at = |p: Pos, i: usize| object_tint(mil.fog_at(p), world.deco[i], stones);
        objects::deco_sprites(
            &gpu.device,
            &gpu.queue,
            &mut self.sprites,
            &mut self.sets,
            world,
            &self.spots.objects,
            rows,
            xmin,
            cols,
            tick,
            gusts(self.wind),
            &mut self.tree_falls,
            |p, i| tint_at(p, i).is_none() || planted(world, whose, i).is_some(),
            &mut objs,
        );
        // the fields of who looks like a people of Settlers III
        for y in if whose.nobody() { 0..0 } else { rows.0..rows.1 } {
            for &x in self.spots.objects.row(y, xmin(y), xmin(y) + cols) {
                let (p, i) = (Pos::new(x, y), (y * world.w + x) as usize);
                let Some((plant, tint)) = planted(world, whose, i).zip(fog_tint(mil.fog_at(p))) else {
                    continue;
                };
                let at = landscape::point_pos(x as u32, y as u32, world.height[i]);
                let spot = Spot { at, order: (y as u32 * 4, x as u32), tint, color: 0 };
                if let Some(mut brush) = Brush::new(&mut self.sprites, gpu, draws) {
                    brush.plant(spot, plant, guise::there(p, tick as f32));
                }
            }
        }
        draws.extend(objs.into_iter().filter_map(|p| {
            let cell = Pos::new(p.order.1 as i32, (p.order.0 / 4) as i32);
            Some(Draw {
                sprite: p.sprite,
                at: p.at,
                order: p.order,
                fraction: 1.0,
                tint: tint_at(cell, world.idx(cell))?,
            })
        }));
    }

    /// The land and everything on it, as the camera sees it.
    fn prepare_world(&mut self, gpu: &Gpu, w: u32, h: u32) {
        if self.blind {
            self.batch.clear();
            self.rows.clear();
            if let Some(guests) = &mut self.guests {
                guests.listen(self.audio.is_heard().then_some(self.audio.settings));
            }
            return;
        }
        if self.solid.on && !self.in_window {
            return self.solid_world(gpu, w, h);
        }
        let (camera, screen) = self.on_screen(w, h);
        let view = camera.matrix(screen.0, screen.1);
        self.sprites.finer = true;
        let draws = self.gather_in_time(gpu, (w, h), view);
        crate::fps::lap(2);
        // one sweep over the cells: rows top to bottom, cells left to
        // right, per cell deco/pile/border stone under the entity;
        // effects after their row. `order` is (row·4 + layer, x).
        // What is larger than a cell has things moved around it ([`depth`]).
        self.batch.clear();
        self.rows.clear();
        for (n, row) in self.depth.sweep(&draws, self.from_afar) {
            let Some(d) = draws.get(n as usize) else { continue };
            let at = snap_to_pixels(&camera, d.at, d.sprite.offset);
            if d.fraction >= 1.0 {
                self.batch.push(&d.sprite, at, d.tint);
            } else {
                self.batch.push_bottom(&d.sprite, at, d.fraction, d.tint);
            }
            self.rows.resize(self.batch.len(), row);
        }
        self.goal_marks(gpu);
        self.selection_marks(gpu);
        self.rows.resize(self.batch.len(), u32::MAX);
        if let Some(guests) = &mut self.guests {
            guests.listen(self.audio.is_heard().then_some(self.audio.settings));
            guests.wear(&self.seen.all());
            guests.prepare(gpu, self.session.running(), &camera, screen, self.mil.fog.as_ref(), self.acc_ms);
        }
        self.sprites.finer = false;
        self.sprite_pipe
            .prepare(&gpu.device, &gpu.queue, &self.batch, view);
    }

    /// All that is on the land in the view.
    fn gather(&mut self, gpu: &Gpu, (w, h): (u32, u32), view: [[f32; 4]; 4]) -> Vec<Draw> {
        let mut draws = self.dynamic(gpu);
        crate::fps::lap(1);
        let (rows, xmin, cols) = self.visible_cells(w, h);
        self.spots.follow(self.session.game());
        let whose = Whose::of(self.session.running(), &mut self.sprites);
        self.from_afar = self.far_away(gpu, &whose, rows, view);
        if !self.from_afar {
            self.standing(gpu, &whose, rows, &xmin, cols, &mut draws);
            self.border_stones(gpu, rows, &xmin, cols, &mut draws);
        }
        self.effects(gpu, &mut draws);
        self.draw_pearls(gpu, &mut draws);
        draws
    }

    /// Everybody on the land in the colour that the player wants to see. (The sprites are lent from
    /// one view of a split screen to the next.)
    fn wear(&mut self) {
        let m = self.session.running();
        let now = (crate::table::colors_by(), self.viewer(), m.tick() / 16);
        if self.seen_for.replace(now) != Some(now) {
            self.seen = crate::worn::Worn::seen(m, now.0, now.1);
        }
        if self.sprites.worn != self.seen {
            self.sprites.wear(self.seen.clone());
        }
    }

    /// Whether everybody's number is to be seen beside their colour. (Friends are alike because
    /// somebody wants them to be.)
    fn numbered(&self) -> bool {
        let g = self.session.game();
        let playing = (0..g.players.len()).map(|p| self.ui.worn.rgb(p as u8));
        crate::table::numbers().now(playing)
    }

    /// Everybody's number below their towers and castles, as far as they can be seen: colours
    /// alone do not tell many players apart.
    fn tower_numbers(&mut self, gpu: &Gpu, w: u32, h: u32) {
        if self.zoom() < 0.3 || !self.numbered() {
            return;
        }
        let g = self.session.game();
        let own = g.mil.towers.keys().filter_map(|id| g.entities.get(*id)).filter(|e| e.alive).map(|e| (e.pos, e.owner));
        let guests = self.session.running().mixed().map(|m| m.towers()).unwrap_or_default();
        let seen = |p: Pos| g.world.inside(p) && self.mil.fog.as_ref().map_or(0, |f| f.value(p)) < 3;
        let eye = self.eye(w, h);
        let place = |(p, owner): (Pos, u8)| Some((eye.inside(&g.world, p, -12.0, 0.0)?, owner));
        let all: Vec<_> = own.chain(guests).filter(|t| t.1 > 0 && seen(t.0)).filter_map(place).collect();
        let white = self.white(gpu);
        for ([x, y], owner) in all {
            // (black and white)
            let color = self.sprites.worn.rgb(owner - 1);
            let font = if wusel_players::color::ink(color) == [0; 3] { 8 } else { 6 };
            let (text, high) = (owner.to_string(), crate::text::TextRenderer::line_height(font) + 2.0);
            let wide = (self.ui.text.width(&gpu.device, &gpu.queue, &mut self.sprites.atlas, &text, font) + 6.0).round();
            let rect = [(x - wide / 2.0).round(), y.round(), wide, high];
            let around = [rect[0] - 1.0, rect[1] - 1.0, wide + 2.0, high + 2.0];
            self.ui_batch.push_rect(&white, around, [0, 0, 0, 200]);
            self.ui_batch.push_rect(&white, rect, [color[0], color[1], color[2], 255]);
            let align = crate::text::Align::Center;
            self.ui.text.draw(&gpu.device, &gpu.queue, &mut self.sprites.atlas, &mut self.ui_batch, &text, font, rect, align, true, false);
        }
    }

    /// Everything above the land: the game's interface, marks, messages.
    fn interface(&mut self, gpu: &Gpu, w: u32, h: u32) {
        self.ui.screen = (w, h);
        self.ui.guise = Whose::of(self.session.running(), &mut self.sprites).get(self.player);
        if self.ui.map_title != self.flow.info.title {
            self.ui.map_title.clone_from(&self.flow.info.title);
        }
        self.ui_frame();
        // interface in window pixels; the minimap goes under the frame
        self.ui_batch.clear();
        let shown = crate::minimap::Shown {
            game: self.session.game(),
            me: self.player,
            viewer: self.viewer(),
            fog: self.mil.fog.as_ref(),
            mask: self.ui.minimap_mask,
            live: crate::options::on("live_map"),
            numbered: self.numbered(),
            marks: crate::options::on("map_marks"),
            worn: &self.sprites.worn,
        };
        let others = || self.session.running().mixed().map(|m| m.people(GameId::S4)).unwrap_or_default();
        let begun = std::time::Instant::now();
        let map = self.ui.map_shape();
        if self.minimap.shape != map {
            self.minimap = crate::minimap::Minimap::new(map);
        }
        let people = self.minimap.people(self.session.moment(), &shown, others);
        let img = self.minimap.update(&shown, begun, others);
        log::trace!("the small map took {:?}", begun.elapsed());
        let on_phone = self.ui.on_phone;
        let (img, of_phone) = if on_phone { (None, img.map(|i| i.into_owned())) } else { (img, None) };
        if let Some(img) = img {
            match self.minimap_sprites.get(&(map.w, map.h)) {
                Some(sp) => self.sprites.atlas.update(&gpu.queue, sp, &img),
                None => {
                    let sprite = self.sprites.atlas.add(&gpu.device, &gpu.queue, map.w, map.h, &img, [0.0, 0.0]);
                    self.minimap_sprites.insert((map.w, map.h), sprite);
                }
            }
        }
        self.draw_led(gpu, (w, h));
        self.draw_ranges(gpu, (w, h));
        self.draw_house_signs(gpu, (w, h));
        self.tower_numbers(gpu, w, h);
        self.draw_routes(gpu, w, h);
        self.look_for_signals();
        self.draw_work_areas(gpu, (w, h));
        self.draw_signals(gpu, (w, h));
        if on_phone {
            self.lay_phone(of_phone, &people, (w, h));
        } else {
            if let Some(sp) = self.minimap_sprites.get(&(map.w, map.h)) {
                self.ui_batch.push(sp, [0.0, 0.0], [255; 4]);
            }
            let white = self.white(gpu);
            let dot = map.side() as f32 / crate::minimap::SMALL.side() as f32;
            for &([x, y], [r, g, b]) in people.iter() {
                self.ui_batch.push_rect(&white, [x, y, dot, dot], crate::sprite::linear([r, g, b, 255]));
            }
            let size = (self.session.game().world.w, self.session.game().world.h);
            for line in map.frame(size, self.minimap_view(w, h)) {
                self.ui_batch.push_rect(&white, line, [255; 4]);
            }
        }
        self.draw_large_map(gpu, (w, h));
        self.mark_signals(gpu);
        crate::fps::lap(4);
        if !on_phone {
            self.ui.draw_fingers(&gpu.device, &gpu.queue, &mut self.sprites, &mut self.sets, &mut self.ui_batch);
        }
        let (me, session) = (self.player, &self.session);
        let writer = |who: &str| {
            let mut others = session.player_names().into_iter();
            others.find(|(_, name)| name == who).map(|(p, _)| p).or_else(|| (crate::platform::get().player_name() == who).then_some(me))
        };
        let may_chat = session.is_multiplayer() && session.chat_allowed();
        // (whom a line was for stands behind the name)
        let name_in = |who: &str, name: &str| if who.starts_with(name) { name.len() } else { who.len() };
        let line = |l: &wusel_net::lockstep::Line| crate::ui::news::Heard { who: session.sender(l), named: name_in(&session.sender(l), &l.from), to: session.audience(l), whom: session.whom(l), by: writer(&l.from), text: l.text.clone(), ours: session.is_ours(l) };
        let hearing = may_chat.then(|| {
            let all = session.hearers(me);
            let to = self.net.hearers(session).then(|| (session.hearers_in_line(&self.net.to), crate::netui::audience(&self.net.to)));
            crate::ui::news::Hearing { to, all: all.iter().map(|h| session.hearers_name(h)).collect() }
        });
        let known = self.ui.heard();
        let new: Vec<_> = session.chat().iter().skip(known).map(line).collect();
        let own = session.chat_allowed().then(|| session.player_names().remove(&me).unwrap_or_else(crate::platform::own_name));
        self.ui.hear(session.chat().len(), new, self.net.input.as_deref(), hearing, own);
        if let Some(why) = self.net.refused.take() {
            self.ui.push_state(why);
        }
        self.ui.script.ahead = self.minutes_left();
        let speed = self.game_speed();
        // (it stands with the other numbers otherwise)
        let elsewhere = self.ui.pulse.speed.is_some() && !self.ui.pulse_hidden;
        self.ui.script.speed = (speed != 1.0 && !elsewhere).then(|| crate::pace::said(speed, self.pace.short()));
        self.ui.lesson.place = self.place_in_view(w, h);
        let listens = self.game().script.lesson_listens();
        self.ui.lesson.listens(listens);
        if !on_phone {
            self.ui.draw(
                &gpu.device,
                &gpu.queue,
                &mut self.sprites,
                &mut self.sets,
                &mut self.ui_batch,
            );
        }
        self.draw_marked_place(gpu, w, h);
        if let Some(b) = self.mil.drag_box {
            let white = self.white(gpu);
            let (x0, x1) = (b[0].min(b[2]), b[0].max(b[2]));
            let (y0, y1) = (b[1].min(b[3]), b[1].max(b[3]));
            let c = [255, 255, 255, 220];
            for r in [
                [x0, y0, x1 - x0, 1.0],
                [x0, y1, x1 - x0, 1.0],
                [x0, y0, 1.0, y1 - y0],
                [x1, y0, 1.0, y1 - y0 + 1.0],
            ] {
                self.ui_batch.push_rect(&white, r, c);
            }
        }
        self.draw_ring(gpu, w);
        self.draw_ride(gpu);
        let heard = self.net.shown(&self.session);
        // (or it stands among the messages)
        let rows = if self.ui.has_chat() {
            Vec::new()
        } else {
            self.net.rows(&self.session, &heard, &mut self.ui.text, w)
        };
        self.net.draw(
            &rows,
            &mut self.ui.text,
            &gpu.device,
            &gpu.queue,
            &mut self.sprites.atlas,
            &mut self.ui_batch,
            w,
            self.reach[1],
        );
        for (words, top) in self.net.notices(&self.session, h) {
            self.ui.draw_notice((&gpu.device, &gpu.queue), &mut self.sprites, &mut self.ui_batch, &words, top);
        }
        if self.only_land {
            // (the end of a match and what lies over it must be seen)
            self.only_land = self.flow.ended.is_none() && self.overlay.is_none();
            if self.only_land {
                self.ui_batch.clear();
            }
        }
        // (who is too slow stands in the corner, unless the numbers there are off)
        let slow = || self.session.slow().filter(|_| !self.ui.tells_brake()).map(|s| s.text);
        if let Some(msg) = self.session.banner().or_else(slow) {
            // (below that the match pauses)
            self.ui.draw_notice((&gpu.device, &gpu.queue), &mut self.sprites, &mut self.ui_batch, &msg, h as f32 * 0.2 + 44.0);
        }
        if !self.status_line.is_empty() {
            self.ui.text.draw(
                &gpu.device,
                &gpu.queue,
                &mut self.sprites.atlas,
                &mut self.ui_batch,
                &self.status_line,
                1,
                [0.0, h as f32 - 60.0, w as f32 - 16.0, 24.0],
                crate::text::Align::Right,
                true,
                false,
            );
        }
        if let Some(m) = self.overlay.as_mut() {
            m.draw(
                self.hints,
                &mut self.ui.text,
                &gpu.device,
                &gpu.queue,
                &mut self.sprites.atlas,
                &mut self.ui_batch,
                w,
                h,
            );
        }
    }
}

#[cfg(test)]
mod site_tests {
    use super::SitePart::*;
    use wusel_game::entity::Site;

    /// The frame is round the chosen site in every stage: marked out, while it is levelled, with
    /// its material there, half built. Nothing else shows which one it is.
    #[test]
    fn the_chosen_site_has_its_frame() {
        for stage in 2..=5 {
            let site = Site { stage, work_total: 100, ..Site::default() };
            assert_eq!(super::site_parts(&site, true), [Frame], "{stage}");
            assert_eq!(super::site_parts(&site, false), [], "{stage}");
        }
        let site = |work_done| Site { stage: 5, work_total: 100, work_done, ..Site::default() };
        assert_eq!(super::site_parts(&site(25), true), [Scaffold(0.5), Frame]);
        assert_eq!(super::site_parts(&site(75), true), [Scaffold(1.0), House(0.5), Frame]);
        assert_eq!(super::site_parts(&site(75), false), [Scaffold(1.0), House(0.5)]);
    }
}

/// The places for a building around these, as they are now.
fn look_near(g: &wusel_game::game::Game, player: u8, btype: u16, changed: &[Pos], places: &mut std::collections::HashMap<Pos, u8>) {
    let near = wusel_game::grid::Spiral::get().up_to(PLACES_NEAR);
    for p in changed.iter().flat_map(|at| near.iter().map(|s| at.offset(s.dx.into(), s.dy.into()))).filter(|p| g.world.inside(*p)) {
        match g.check_build(player, btype, p) {
            Some(chk) => _ = places.insert(p, chk.level),
            None => _ = places.remove(&p),
        }
    }
}

#[cfg(test)]
mod place_tests {
    use super::*;

    /// Everything a house changes for the next one is within what is looked at again at once: large houses, too.
    #[test]
    fn nothing_farther_away_changes() {
        use wusel_game::{game::Command, ids::building, military::bt};
        let Some((g, _)) = many::tests::with(&[]) else { return };
        let start = g.players[0].start;
        let all = |g: &wusel_game::game::Game, btype: u16| -> std::collections::HashMap<Pos, u8> {
            let cells = wusel_game::grid::Spiral::get().up_to(60).iter().map(|s| start.offset(s.dx.into(), s.dy.into()));
            cells.filter(|p| g.world.inside(*p)).filter_map(|p| Some((p, g.check_build(1, btype, p)?.level))).collect()
        };
        for (first, next) in [(bt::CASTLE, bt::CASTLE), (bt::CASTLE, building::WOODCUTTERHUT), (building::WOODCUTTERHUT, bt::CASTLE), (building::STORAGEAREA, building::STORAGEAREA)] {
            let mut g = g.clone();
            let mut places = all(&g, next);
            let before = houses_of(&g, 1);
            let at = *all(&g, first).keys().min_by_key(|p| (p.dist(start), p.x, p.y)).unwrap();
            g.step(&[(1, Command::Build { player: 1, btype: first, at })]);
            let changed = changed_places(&before, &houses_of(&g, 1));
            assert_eq!(changed, [at]);
            assert_ne!(places, all(&g, next), "{first} {next}");
            look_near(&g, 1, next, &changed, &mut places);
            assert_eq!(places, all(&g, next), "{first} {next}");
            // and when it is pulled down again
            let before = houses_of(&g, 1);
            let id = g.world.map_obj[g.world.idx(at)];
            g.step(&[(1, Command::Demolish { id })]);
            look_near(&g, 1, next, &changed_places(&before, &houses_of(&g, 1)), &mut places);
            assert_eq!(places, all(&g, next), "{first} {next}, pulled down");
        }
    }

    #[test]
    fn a_house_that_comes_or_goes_changes_the_places_around_it() {
        let at = |x| Pos::new(x, 5);
        let before = [(at(1), 7, false), (at(2), 7, true)];
        assert!(changed_places(&before, &before).is_empty());
        assert!(changed_places(&before, &[(at(1), 7, false), (at(2), 7, false)]).is_empty(), "a site is ready");
        assert_eq!(changed_places(&before, &[(at(1), 7, false), (at(2), 7, true), (at(9), 3, true)]), [at(9)]);
        assert_eq!(changed_places(&before, &[(at(2), 7, true)]), [at(1)]);
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;

    /// No house, tree or person in front of a bird, and no ship.
    #[test]
    fn birds_are_above_everything() {
        let last = Pos::new(2047, 2047);
        let bird = place_in_sweep(above_all(Pos::new(0, 0)));
        for below in [(2047 * 4 + 3, u32::MAX), (2047 * 4 + 1, 2047), PEARLS, deferred(last)] {
            assert!(place_in_sweep(below) < bird, "{below:?}");
        }
        assert!(bird < place_in_sweep(above_all(last)), "among themselves row by row");
    }
}

#[cfg(test)]
mod walk_tests {
    /// A sprite's origin lands on a whole window pixel at any zoom.
    #[test]
    fn sprites_snap_to_window_pixels() {
        let cam = crate::camera::Camera { center: [1000.3, 777.7], zoom: 1.15f32.powi(3) }.on_pixels((1281, 720));
        for k in 0..40 {
            let at = [1003.0 + k as f32 * 0.37, 790.0 - k as f32 * 0.23];
            let off = [-17.0, -41.0];
            let s = super::snap_to_pixels(&cam, at, off);
            let o = super::to_screen(&cam, 1281, 720, [s[0] + off[0], s[1] + off[1]]);
            assert!((o[0] - o[0].round()).abs() < 1e-2 && (o[1] - o[1].round()).abs() < 1e-2, "{o:?}");
            assert!((s[0] - at[0]).abs() * cam.zoom <= 0.51 && (s[1] - at[1]).abs() * cam.zoom <= 0.51);
        }
    }

    /// 13 walk frames: 1..=12 in a 12-tick cycle, never the standing frame 0.
    #[test]
    fn walk_cycle_skips_standing_frame() {
        let f: Vec<usize> = (0..14).map(|t| super::walk_frame(t, 13)).collect();
        assert_eq!(f, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 1, 2]);
        assert_eq!(super::walk_frame(5, 1), 0);
    }
}

#[cfg(test)]
mod fog_tests {
    use super::*;

    #[test]
    fn stones_can_stay_in_sight() {
        let names = wusel_formats::defines::MAP_OBJECT_TYPES;
        let number = |name: &str| names.iter().find(|o| o.1.starts_with(name)).unwrap().0 as u16;
        let (stone, tree) = (number("OBJECT_STONEMINE1_"), number("OBJECT_TREE"));
        let all = |object, on| [0, 2, 4, 6, 7].map(|v| object_tint(v, object, on).map(|t| t[0]));
        let usual = [0, 2, 4, 6, 7].map(|v| fog_tint(v).map(|t| t[0]));
        assert_eq!([all(stone, false), all(tree, true), all(tree, false)], [usual; 3]);
        let third = fog_tint(3).map(|t| t[0]);
        assert_eq!(all(stone, true), [usual[0], usual[1], third, third, None], "nothing where nobody has been");
    }
}
