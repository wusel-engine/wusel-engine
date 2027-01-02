// SPDX-License-Identifier: GPL-3.0-or-later

//! Buildings: construction, moving parts, workers, smoke, flags and fire.

use super::files::{Files, Frames, set};
use super::figure::Figure;
use super::pictures::{self, Paint, Picture, WAVES};
use super::place::{Place, cell};
use super::play::{Overlay, Play, TICK};
use super::{S4Look, number, on_node, picture, put, tint_from};
use crate::equals::{Tribe, building_s4, manner_s4};
use crate::look::*;
use wusel_drawings::{FRAME, HOUSE, Kind, Manner, people};
use wusel_formats::defines;
use wusel_formats_s2::content::Building;

/// The Dark Tribe borrows buildings and makes them its own.
const DARK: [u8; 3] = [150, 128, 158];

/// What a moving part of a building means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Plain,
    /// The closed door.
    Door,
    /// The n-th animal in the yard, from 1.
    Animal(u8),
}

/// Bridges of harbours and shipyards lead far out to the sea of Settlers IV.
/// In Settlers II the water can be on any side: left out.
const BRIDGE: &str = "_FOOTBRIDGE";

struct Overlayer {
    frames: Frames,
    slot: i32,
    role: Role,
    /// Runs all the time; otherwise it rests until a worker starts it.
    runs: bool,
    /// Cannot be seen until a worker starts it.
    hidden: bool,
}

/// Everything about a building that does not change.
pub struct Model {
    /// Graphics set of the overlays.
    set: u8,
    scaffold: Picture,
    finished: Picture,
    place: Place,
    /// Land pixels from the node.
    pub door: [f32; 2],
    /// Sorted by slot.
    overlays: Vec<Overlayer>,
    /// In picture pixels.
    flag: [f32; 2],
    soldiers: Vec<([f32; 2], u32)>,
    /// Places for goods in the yard.
    piles: Vec<[f32; 2]>,
    /// The machine of an emplacement and where it stands, in picture pixels.
    machine: Option<(Figure, [f32; 2])>,
    play: Option<Play>,
    tint: Option<[u8; 3]>,
    /// Game ticks per frame of moving parts.
    frame_ticks: u32,
    tribe: u8,
    /// Of the castle: the ends of its roofs, on the land.
    tips: Vec<[f32; 2]>,
}

/// So far one flag is above the other where each stands for a soldier.
pub(crate) const ON_A_MAST: f32 = 6.0;

/// Whose knights are inside has the flag of Settlers I on the roof: `put` gets its picture and its size.
pub(crate) fn garrison(what: &BuildingInfo, at: Moment, put: impl FnOnce(Picture, f32)) {
    let room = match what.kind {
        Building::Barracks => 3,
        Building::Guardhouse | Building::Watchtower => 6,
        _ => 12,
    };
    let threat = match what.border {
        None | Some(BorderDistance::Far) => 0,
        Some(BorderDistance::Middle) => 1,
        Some(BorderDistance::Near | BorderDistance::Harbor) => 3,
    };
    if what.soldiers > 0 && what.stage != Stage::Tent {
        let high = (u32::from(what.soldiers) * 4 / room).saturating_sub(1);
        put(pictures::garrison(threat, high, at.frame(crate::drawn::WAVES, 800, at.x as u32 * 5)), 0.5);
    }
}

impl Model {
    pub fn new(files: &Files, tribe: Tribe, kind: Building) -> Option<Self> {
        let equal = building_s4(kind, tribe);
        if let Some(own) = equal.own() {
            return Self::drawn(files, tribe, kind, own);
        }
        let Some(name) = equal.thing() else {
            // Romans build for the Dark Tribe; what they do not have either, nobody has.
            if tribe != Tribe::Dark {
                return None;
            }
            let mut borrowed = Self::new(files, Tribe::Roman, kind)?;
            borrowed.tint = Some(DARK);
            return Some(borrowed);
        };
        let id = number(defines::BUILDING_TYPES, name)?;
        let set_number = set::BUILDINGS + tribe as u8;
        let gfx = files.set(set_number)?;
        let (scaffold, finished) = gfx.building(id)?;
        let image = pictures::load(files, Picture::new(set_number, finished.first).id())?;
        let bounds = picture::body(&image)?;
        let info = files.data.buildings[tribe as usize].get(&(id as i32))?;
        let pixel = |c: (i32, i32)| cell(c.0 as f32, c.1 as f32);
        let door = pixel(info.door);
        let place = Place::new(kind.size(), bounds, door);
        let mut overlays: Vec<Overlayer> = info
            .patches
            .iter()
            .filter_map(|p| {
                let job = u32::try_from(p.job).ok().filter(|&j| j > 0)?;
                let name = defines::name(defines::BUILDING_GFX_JOBS_INCL_PATCHES, p.job)?;
                if name.ends_with(BRIDGE) {
                    return None;
                }
                let digit = |n: &str| n.parse::<u8>().ok();
                let animal = name
                    .rsplit_once("_ANIMAL")
                    .or_else(|| name.rsplit_once("_DONKEY"))
                    .and_then(|(_, n)| digit(n));
                let role = match animal {
                    Some(n) => Role::Animal(n),
                    None if name.ends_with("_DOOR") => Role::Door,
                    None => Role::Plain,
                };
                let runs = match p.kind {
                    0 => p.ticks != 0,
                    1 => true,
                    _ => role != Role::Plain,
                };
                Some(Overlayer {
                    frames: gfx.slot(job)?,
                    slot: p.slot,
                    role,
                    runs,
                    hidden: p.kind == 2 && role == Role::Plain,
                })
            })
            .collect();
        overlays.sort_by_key(|o| o.slot);
        // Some flags have no useful place in the data: then on the roof.
        let named: [i32; 2] = info.miniflag.into();
        let flag = if named != [0; 2] && picture::holds(&image, named) {
            named
        } else {
            picture::roof(&image)?
        };
        let flag = flag.map(|v| v as f32);
        let list = info.anim_lists.first();
        Some(Self {
            set: set_number,
            scaffold: Picture::new(set_number, scaffold.first),
            finished: Picture::new(set_number, finished.first),
            door: place.door(door),
            place,
            overlays,
            flag,
            soldiers: info
                .soldiers
                .iter()
                .map(|s| {
                    let at = [s.offset.0 as f32, s.offset.1 as f32];
                    (at, s.direction.clamp(0, 5) as u32)
                })
                .collect(),
            piles: info.piles.iter().map(|p| pixel(p.offset)).collect(),
            machine: None,
            play: list.and_then(|&l| Play::new(files, tribe as u8, l, info.door)),
            tint: None,
            frame_ticks: if matches!(tribe, Tribe::Roman | Tribe::Viking) { 3 } else { 1 },
            tribe: tribe as u8,
            tips: Vec::new(),
        })
    }

    /// The tent in place of `headquarters`. Whoever goes in finds its entrance where the door of the house is.
    pub fn tent(files: &Files, tribe: Tribe, headquarters: &Self) -> Option<Self> {
        let mut tent = Self::drawn(files, tribe, Building::Headquarters, Kind::Tent)?;
        for n in 0..2 {
            tent.place.origin[n] += headquarters.door[n] - tent.door[n];
        }
        tent.door = headquarters.door;
        tent.tint = headquarters.tint.or((tribe == Tribe::Dark).then_some(DARK));
        Some(tent)
    }

    /// The castle of Settlers I, as large as we have drawn it: it covers the same nodes as there.
    /// The Dark Tribe has none.
    pub fn castle(files: &Files, tribe: Tribe) -> Option<Self> {
        if tribe == Tribe::Dark {
            return None;
        }
        let art = wusel_drawings::art(Kind::Castle, manner_s4(tribe))?;
        let mut castle = Self::drawn(files, tribe, Building::Headquarters, Kind::Castle)?;
        castle.place = on_node();
        let at = |[x, y]: [i16; 2]| on_node().at(x as f32, y as f32);
        castle.door = at(art.yard?.door);
        castle.tips = art.tips.iter().map(|&tip| at(tip)).collect();
        Some(castle)
    }

    /// A building of our own.
    pub(super) fn drawn(files: &Files, tribe: Tribe, kind: Building, own: Kind) -> Option<Self> {
        let art = wusel_drawings::art(own, manner_s4(tribe))?;
        let number = wusel_drawings::all().iter().position(|a| std::ptr::eq(a, art))?;
        let picture = |what| pictures::own_building(number as u32, what);
        let bounds = picture::body(&pictures::load(files, picture(HOUSE).id())?)?;
        let pixel = |[x, y]: [i16; 2]| [x as f32, y as f32];
        let yard = art.yard?;
        let place = Place::new(kind.size(), bounds, pixel(yard.door));
        let machine = Figure::of(people::Job::Catapult, tribe);
        Some(Self {
            set: 0,
            scaffold: picture(FRAME),
            finished: picture(HOUSE),
            door: place.door(pixel(yard.door)),
            place,
            overlays: Vec::new(),
            flag: pixel(yard.flag),
            soldiers: Vec::new(),
            piles: Vec::new(),
            machine: machine.zip(art.stand.map(pixel)),
            play: None,
            tint: (tribe == Tribe::Dark).then_some(DARK),
            frame_ticks: 1,
            tribe: tribe as u8,
            tips: Vec::new(),
        })
    }
}

impl S4Look {
    pub(super) fn draw_building(
        &self,
        what: &BuildingInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let m = self.model_of(what)?;
        match what.stage {
            Stage::Levelling => {
                // Settlers IV has no sign for this: tools and a first board.
                let ground = on_node();
                put(out, &ground, self.pile("GOOD_BOARD", 1)?, [-6.0, 0.0]);
                put(out, &ground, self.pile("GOOD_SHOVEL", 1)?, [12.0, 8.0]);
            }
            Stage::Construction { boards, stones, frame, walls } => {
                let (frame, walls) = (frame as f32 / 100.0, walls as f32 / 100.0);
                self.grow(&m.place, m.scaffold, frame, out);
                self.grow(&m.place, m.finished, walls, out);
                if frame == 0.0 {
                    put(out, &on_node(), pictures::site_stone(Manner::S4Romans)?, [0.0; 2]);
                }
                if let Some(tint) = m.tint {
                    tint_from(out, 0, tint);
                }
                // Before the house, left of the way to the flag.
                let ground = on_node();
                if stones > 0 {
                    put(out, &ground, self.pile("GOOD_STONE", stones as u32)?, [-62.0, 22.0]);
                }
                if boards > 0 {
                    put(out, &ground, self.pile("GOOD_BOARD", boards as u32)?, [-26.0, 34.0]);
                }
            }
            Stage::Finished | Stage::Tent => self.finished(m, what, at, out),
        }
        Some(())
    }

    /// Something that is built from the ground. The shadow ends at the same
    /// height as the walls.
    pub(super) fn grow(&self, place: &Place, what: Picture, visible: f32, out: &mut Parts) {
        if visible <= 0.0 {
            return;
        }
        let from = out.list.len();
        put(out, place, what, [0.0; 2]);
        let rows = |id| pictures::rows(self.files(), id).map(|r| r.map(|v| v as f32));
        let Some([top, bottom]) = rows(what.id()) else { return };
        let cut = bottom - (bottom - top) * visible.min(1.0);
        for p in &mut out.list[from..] {
            if !p.shadow {
                p.visible(visible);
            } else if let Some([top, bottom]) = rows(what.shadow()) {
                p.visible(((bottom - cut) / (bottom - top)).clamp(0.0, 1.0));
            }
        }
    }

    fn finished(&self, m: &Model, what: &BuildingInfo, at: Moment, out: &mut Parts) {
        put(out, &m.place, m.finished, [0.0; 2]);
        let work = what.work.filter(|_| !what.stopped || what.staffed);
        let play = m.play.as_ref();
        let tick = play.zip(work).and_then(|(p, w)| p.tick(w.done, w.length));
        let now = (at.time as f32 / TICK) as u32;
        let shift = at.x as u32 * 5 + at.y as u32 * 3;
        let overlays = |out: &mut Parts, slots: std::ops::RangeInclusive<i32>| {
            for o in m.overlays.iter().filter(|o| slots.contains(&o.slot)) {
                let state = play.zip(tick).and_then(|(p, t)| p.overlay(o.slot, t));
                let step = |ticks: u32| ticks / m.frame_ticks % o.frames.count;
                let frame = match (o.role, state) {
                    (Role::Door, _) if what.door_open => continue,
                    (Role::Animal(n), _) => {
                        // As many as the ranch is productive, at least one.
                        let there = 1 + what.productivity as u32 * 6 / 101;
                        if !what.staffed || n as u32 > there {
                            continue;
                        }
                        step(now + shift + n as u32 * 11)
                    }
                    (_, Some(Overlay::Hidden)) => continue,
                    (_, Some(Overlay::Runs(ticks))) => step(ticks),
                    (_, Some(Overlay::Rests)) if !o.hidden => 0,
                    (_, None) if o.hidden => continue,
                    (_, Some(Overlay::Rests)) => continue,
                    (_, None) if o.runs => step(now + shift),
                    (_, None) => 0,
                };
                put(out, &m.place, Picture::new(m.set, o.frames.first + frame), [0.0; 2]);
            }
        };
        overlays(out, 0..=4);
        self.yard(m, what, out);
        let actor = play.zip(tick).and_then(|(p, t)| p.actor(t));
        if let Some(a) = actor {
            self.person(m, a.job, a.direction, a.frame, a.at, out);
        }
        for &(spot, direction) in m.soldiers.iter().take(what.soldiers as usize) {
            self.person(m, SWORDSMAN, direction, 0, spot, out);
        }
        overlays(out, 5..=99);
        if let Some(tint) = m.tint {
            tint_from(out, 0, tint);
        }
        if let Some((machine, stand)) = &m.machine {
            let (direction, throw) = catapult(what.catapult);
            let act = if throw.is_some() { people::Move::Fight } else { people::Move::Walk };
            if let Some(strip) = machine.strip(act, direction) {
                put(out, &m.place, strip.part(throw.unwrap_or(0.0)), *stand);
            }
        }
        if let Some((play, tick)) = play.zip(tick) {
            self.smoke(m, play, tick, out);
        }
        self.banners(m, what, at, out);
        if what.stopped
            && let Some(sign) = self.object("OBJECT_SHIELD_EMPTY_OBJECT")
        {
            let [x, y] = m.door;
            let beside = Place { origin: [x - 14.0, y + 3.0], ..on_node() };
            put(out, &beside, Picture::new(set::OBJECTS, sign.first), [0.0; 2]);
        }
    }

    /// Somebody of the building's tribe, `at` in picture pixels.
    fn person(&self, m: &Model, job: u32, dir: u32, frame: u32, at: [f32; 2], out: &mut Parts) {
        let number = set::SETTLERS + m.tribe;
        let frames = self.files().set(number).and_then(|s| s.frames(job, dir));
        if let Some(f) = frames {
            put(out, &m.place, Picture::new(number, f.first + frame.min(f.count - 1)), at);
        }
    }

    /// Goods lying around a storehouse or waiting for an expedition.
    fn yard(&self, m: &Model, what: &BuildingInfo, out: &mut Parts) {
        const STORED: [(&str, u32); 8] = [
            ("GOOD_LOG", 6),
            ("GOOD_BOARD", 8),
            ("GOOD_STONE", 7),
            ("GOOD_GRAIN", 5),
            ("GOOD_COAL", 6),
            ("GOOD_IRONBAR", 4),
            ("GOOD_WATER", 5),
            ("GOOD_FLOUR", 6),
        ];
        let mut lay = |good: &str, amount: u32, at: [f32; 2]| {
            if let Some(p) = self.pile(good, amount) {
                put(out, &m.place, p, at);
            }
        };
        if what.kind == Building::Storehouse {
            let mut piles: Vec<_> = m.piles.iter().zip(STORED).collect();
            piles.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]));
            for (&at, (good, amount)) in piles {
                lay(good, amount, at);
            }
        }
        if let Some(e) = what.expedition {
            let place = |n: usize| m.piles.get(n).copied().unwrap_or([n as f32 * 24.0, 24.0]);
            if e.boards > 0 {
                lay("GOOD_BOARD", e.boards as u32, place(0));
            }
            if e.stones > 0 {
                lay("GOOD_STONE", e.stones as u32, place(1));
            }
            if e.builder
                && let Some(job) = number(defines::SETTLER_JOB_PARTS_ANIMATIONS, "B_WALK")
            {
                let [x, y] = place(2);
                self.person(m, job, 2, 0, [x, y + 10.0], out);
            }
        }
    }

    fn smoke(&self, m: &Model, play: &Play, tick: u32, out: &mut Parts) {
        const RISE: u32 = 14;
        let Some(effects) = self.files().set(set::EFFECTS_SMOOTH) else { return };
        for s in play.smoke(tick, RISE) {
            let Some(f) = effects.frames(s.job, 0) else { continue };
            // Comes and goes softly.
            let left = (s.ticks + RISE - s.age) as f32 / RISE as f32;
            let alpha = (s.age as f32 / 6.0).min(left).min(1.0);
            out.scale = m.place.scale;
            let part = out.push(Picture::new(set::EFFECTS_SMOOTH, f.first + s.age % f.count).id());
            part.at = m.place.at(s.at[0], s.at[1]);
            part.alpha(alpha);
        }
    }

    /// On military buildings, as in Settlers II: a flag for every soldier up to
    /// four, all on one mast. One or two more at the door tell that the border is near.
    /// Those of Settlers I have the one flag of that game.
    fn banners(&self, m: &Model, what: &BuildingInfo, at: Moment, out: &mut Parts) {
        use Building as B;
        let main = what.kind == B::Headquarters;
        let military = [B::Barracks, B::Guardhouse, B::Watchtower, B::Fortress];
        if !main && !military.contains(&what.kind) {
            return;
        }
        let on_the_roof = m.place.at(m.flag[0], m.flag[1]);
        if what.one_flag && !main {
            garrison(what, at, |picture, scale| put(out, &Place { scale, origin: on_the_roof }, picture, [0.0; 2]));
            return;
        }
        let standards = match what.border {
            _ if main => 0,
            None | Some(BorderDistance::Far) => 0,
            Some(BorderDistance::Middle) => 1,
            Some(BorderDistance::Near | BorderDistance::Harbor) => 2,
        };
        // Whose castle it is: a flag on every roof and one on both sides of the gate.
        let castle = !m.tips.is_empty();
        let (standards, beside) = if castle { (2, [[-17.0, 1.0], [15.0, -4.0]]) } else { (standards, [[13.0, -3.0], [-15.0, 3.0]]) };
        if let Some(f) = self.object("OBJECT_FLAG_OBJECT") {
            for n in 0..standards {
                let step = at.frame(WAVES, 1100, at.x as u32 * 5 + n as u32 * 3);
                let flag = Picture::new(set::OBJECTS, f.first).paint(Paint::Wave(step as u8));
                let [x, y] = m.door;
                let origin = [x + beside[n][0], y + beside[n][1]];
                put(out, &Place { scale: 0.19, origin }, flag, [0.0; 2]);
            }
        }
        let Some(f) = self.object("OBJECT_FLAG01_OBJECT") else { return };
        let soldiers = what.soldiers.min(4) as u32;
        let flags = match what.stage {
            Stage::Tent => 0, // they would stand in its cloth
            _ if castle => m.tips.len() as u32,
            _ if main => soldiers.max(1),
            _ => soldiers,
        };
        for n in 0..flags {
            let frame = at.frame(f.count, f.count * 90, at.x as u32 * 5 + n * 4);
            let picture = Picture::new(set::OBJECTS, f.first + frame).paint(Paint::PlayerFlag);
            let on_the_mast = [on_the_roof[0], on_the_roof[1] - ON_A_MAST * n as f32];
            let origin = m.tips.get(n as usize).copied().unwrap_or(on_the_mast);
            put(out, &Place { scale: 0.75, origin }, picture, [0.0; 2]);
        }
    }

    pub(super) fn draw_fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) -> Option<()> {
        let size = if what.large { 1.5 } else { 1.0 };
        let part = what.progress.fraction();
        let ground = on_node();
        // Rubble, first hidden by the flames.
        let rubble =
            [("GOOD_COAL", -22.0, -6.0), ("GOOD_LOG", 16.0, -10.0), ("GOOD_COAL", 8.0, 12.0)];
        for (good, x, y) in rubble {
            let from = out.list.len();
            put(out, &ground, self.pile(good, 3)?, [x * size, y * size]);
            tint_from(out, from, [90, 80, 75]);
            for p in &mut out.list[from..] {
                p.alpha((1.0 - part) * 6.0);
            }
        }
        let effect = |name| {
            let job = number(defines::EFFECTS, name)?;
            self.files().set(set::EFFECTS_SMOOTH)?.frames(job, 0)
        };
        let (flame, smoke) = (effect("EFFECT_DARKFLAME")?, effect("EFFECT_SMALLSMOKE05")?);
        let strength = ((1.0 - part) * 2.2).min(1.0);
        out.scale = ground.scale * size;
        for (n, (x, y)) in [(4.0, -40.0), (-30.0, -34.0)].into_iter().enumerate() {
            let frame = at.frame(smoke.count, smoke.count * 80, n as u32 * 9);
            let p = out.push(Picture::new(set::EFFECTS_SMOOTH, smoke.first + frame).id());
            p.at(x, y).alpha(strength * 0.8);
        }
        // Pairs of x and y.
        let fires =
            [[-36.0, -6.0], [26.0, -10.0], [-8.0, 2.0], [2.0, -26.0], [-20.0, 14.0], [18.0, 12.0]];
        for (n, [x, y]) in fires.into_iter().enumerate() {
            // They go out one after another.
            let left = strength * 6.0 - n as f32;
            if left > 0.0 {
                // A flame pales while it rises; only its glowing part is
                // taken, forth and back.
                let half = (flame.count * 2 / 5).max(2) - 1;
                let step = at.frame(half * 2, half * 140, n as u32 * 5);
                let frame = step.min(half * 2 - step);
                let p = out.push(Picture::new(set::EFFECTS_SMOOTH, flame.first + frame).id());
                p.at(x, y).alpha(left);
            }
        }
        Some(())
    }
}

/// Walking animation of a swordsman; the first frame stands.
const SWORDSMAN: u32 = 227;
/// Direction in which the catapult looks when nothing happens.
const RESTING: i32 = 1;
/// How much of the time after the throw the machine needs for it, before it turns back.
const THROW: f32 = 0.3;

/// Where the machine of an emplacement looks, and how far it is with its throw.
pub(crate) fn catapult(does: Catapult) -> (u32, Option<f32>) {
    let turned = |steps: i8, part: f32| (steps as f32 * part).round() as i32;
    let (steps, throw) = match does {
        Catapult::Resting => (0, None),
        Catapult::Aiming { steps, progress } => (turned(steps, progress.fraction()), None),
        Catapult::Returning { steps, progress } => {
            let part = progress.fraction();
            let back = ((part - THROW - 0.1) / (0.9 - THROW)).max(0.0);
            (turned(steps, 1.0 - back), Some(part / THROW).filter(|&t| t < 1.0))
        }
    };
    ((RESTING + steps).rem_euclid(6) as u32, throw)
}
