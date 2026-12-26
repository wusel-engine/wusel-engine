// SPDX-License-Identifier: GPL-3.0-or-later

//! Buildings on the sites of Settlers III: construction, moving parts, flags, smoke and the
//! places of soldiers.
//!
//! All of them have the size of the settlers, [`SCALE`], so that people and doors fit each other as
//! in Settlers IV. The picture that Settlers III has for a building tells how much room there is:
//! only what would stand far beyond it is smaller. A building stands on the same lower edge and
//! moves to the side until its door is where the settlers go in, as far as there is room for that.

use super::drawings;
use super::table::{self, Found};
use super::{Plan, S4Look, SCALE, Source, now, picture_id, put, shadow_id, tint_from};
use crate::equals::Tribe;
use crate::picture;
use crate::s4::files::{Files, Frames, Trigger, set};
use crate::s4::number;
use crate::s4::pictures::{self, Paint, Picture, WAVES};
use crate::s4::place::{Place, cell};
use wusel_drawings::{Art, FRAME, HOUSE};
use wusel_formats::defines;
use wusel_formats_s3::contents::{Building, People};
use wusel_view_s3::look::*;

/// A building is never smaller than this share of the others.
const SMALLEST: f32 = 0.8;
/// With its own ground plan it was so much larger or smaller than the others: a picture may be
/// nearer to them than its plan by this share.
const FROM_PLAN: f32 = 0.15;
/// A storehouse of our own has the goods in its yard: so much larger it has room for them, and so
/// many rows behind its point the house begins.
const ROOMY: f32 = 1.36;
const YARD: f32 = 2.5;
/// Corners of a picture are mostly empty, and there is a way around every building: so much wider
/// and higher than the other it may be.
const MORE: f32 = 1.3;
/// Bridges of harbours and shipyards lead far out to the sea of Settlers IV. Here the water can
/// be on any side: left out.
const BRIDGE: &str = "_FOOTBRIDGE";
/// Game ticks per picture of the moving parts of older and younger tribes.
const SLOW: u32 = 3;

/// When a moving part of a building can be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Always; `true`: and moves.
    Always(bool),
    /// While somebody works, `true`: rests otherwise.
    Work(bool),
    /// Molten metal.
    Metal,
}

struct Overlayer {
    frames: Frames,
    slot: i32,
    role: Role,
    /// Land pixels from its place in the picture to where it is needed.
    shift: [f32; 2],
}

/// Everything about a building that does not change.
pub struct Model {
    /// Of the moving parts.
    set: u8,
    scaffold: Picture,
    finished: Picture,
    place: Place,
    /// Sorted by slot.
    overlays: Vec<Overlayer>,
    pub places: BuildingPlaces,
    /// Lies on the ground, goods are put on it.
    flat: bool,
    /// Rows from its point to the wall that people and goods stand before.
    row: f32,
    tint: Option<[u8; 3]>,
    frame_ticks: u32,
}

impl Model {
    /// `home`: the tribe's own ground plan.
    pub fn new(
        source: &Source,
        tribe: Tribe,
        kind: Building,
        own: Option<Own>,
        people: People,
        home: Option<Plan>,
    ) -> Option<Self> {
        let Found { name, tribe: builder, wanted, .. } = table::building(kind, own, tribe);
        if let Some(drawing) = drawings::find(wanted, tribe).filter(|_| home.is_none()) {
            return Self::drawn(source, drawing, kind, own, people);
        }
        let files = &source.files;
        let id = number(defines::BUILDING_TYPES, name)?;
        let set_number = set::BUILDINGS + builder as u8;
        let gfx = files.set(set_number)?;
        let (scaffold, finished) = gfx.building(id)?;
        let [scaffold, finished] = [scaffold, finished].map(|f| Picture::new(set_number, f.first));
        let image = pictures::load(files, finished.id())?;
        let body = picture::body(&image)?.map(|v| v as f32);
        let info = files.data.buildings[builder as usize].get(&(id as i32))?;
        let what = BuildingInfo { own, ..BuildingInfo::new(kind, people) };
        let ways = (source.ways)(kind, people).filter(|_| home.is_none());
        let door = cell(info.door.0 as f32, info.door.1 as f32);
        let place = match home {
            Some(plan) => Place { scale: at_home(plan.scale), origin: [0.0; 2] },
            None => fit(site(&*source.original, &what)?, body, ways.map(|w| (w.door, door))),
        };
        let mut overlays: Vec<Overlayer> = info
            .patches
            .iter()
            .filter_map(|p| {
                let job = u32::try_from(p.job).ok().filter(|&j| j > 0)?;
                let name = defines::name(defines::BUILDING_GFX_JOBS_INCL_PATCHES, p.job)?;
                // The rules of Settlers III count the animals and put them on the pasture.
                let animal = ["_ANIMAL", "_DONKEY"].iter().any(|a| {
                    name.rsplit_once(a).is_some_and(|(_, n)| n.parse::<u8>().is_ok())
                });
                if animal || name.ends_with(BRIDGE) {
                    return None;
                }
                let wheel = kind == Building::Mill && name.ends_with("WHEEL");
                let melts = matches!(kind, Building::Goldmelt | Building::Ironmelt);
                let role = match p.kind {
                    _ if melts && name.ends_with("_MELTED") => Role::Metal,
                    _ if wheel => Role::Work(true),
                    _ if name.ends_with("_DOOR") => Role::Always(false),
                    0 => Role::Always(p.ticks != 0),
                    1 => Role::Always(true),
                    _ => Role::Work(false),
                };
                let frames = gfx.slot(job)?;
                let anvil = ways.filter(|_| name.ends_with("_ANVIL")).and_then(|w| {
                    let id = Picture::new(set_number, frames.first).id();
                    let [left, _, right, bottom] = picture::bounds(&pictures::load(files, id)?)?;
                    let foot = place.at((left + right) as f32 / 2.0, bottom as f32 - 6.0);
                    Some([w.anvil[0] - foot[0], w.anvil[1] - foot[1]])
                });
                Some(Overlayer { frames, slot: p.slot, role, shift: anvil.unwrap_or_default() })
            })
            .collect();
        overlays.sort_by_key(|o| o.slot);
        let at = |[x, y]: [f32; 2]| place.at(x, y);
        let original = source.original.places_of(&what);
        // On the ground where Settlers III has it there, as far from the door: the small ones of
        // Settlers IV are for roofs, and its towers show no cloth but a banner between the soldiers.
        let before_the_door = original.and_then(|p| p.flag).filter(|f| f.0 == FlagKind::Door);
        let flag = if let Some((kind, there)) = before_the_door {
            let own_door = ways.map(|w| (at(door), w.door));
            let there = home.map(|plan| plan.flag).unwrap_or_else(|| beside(there, own_door));
            (kind, there)
        } else {
            // Some have no useful place in the data: then on the roof.
            let named: [i32; 2] = info.miniflag.into();
            let useful = named != [0; 2] && picture::holds(&image, named);
            let spot = if useful { named } else { picture::roof(&image)? }.map(|v| v as f32);
            (FlagKind::Roof, Place3 { at: at(spot), row: 0.6 })
        };
        let smoke = original.and_then(|p| p.smoke).map(|(fire, _)| {
            let chimney = info.anim_lists.iter().find_map(|&l| chimney(files, builder, l));
            let from = chimney.unwrap_or([(body[0] + body[2]) / 2.0, body[1] + 12.0]);
            (fire, Place3 { at: at(from), row: 0.8 })
        });
        let wanted = original.map_or(&[][..], |p| &p.soldiers);
        let spots = |roof: bool| {
            let there = info.soldiers.iter().filter(move |s| s.top == roof);
            there.map(|s| ([s.offset.0 as f32, s.offset.1 as f32], s.direction)).collect()
        };
        let soldiers = soldiers(wanted, [spots(false), spots(true)], &place, body);
        Some(Self {
            set: set_number,
            scaffold,
            finished,
            overlays,
            places: BuildingPlaces {
                flag: Some(flag),
                smoke,
                soldiers,
            },
            place,
            flat: matches!(kind, Building::Stock | Building::MarketPlace),
            row: 0.0,
            // It stands beside the healer's, whose hut it is.
            tint: (kind == Building::Laboratory && own != Some(Own::Hunter))
                .then_some([190, 205, 255]),
            frame_ticks: if matches!(builder, Tribe::Roman | Tribe::Viking) { SLOW } else { 1 },
        })
    }
}

impl Model {
    /// A building of our own.
    fn drawn(
        source: &Source,
        (number, art): (u32, &Art),
        kind: Building,
        own: Option<Own>,
        people: People,
    ) -> Option<Self> {
        let finished = pictures::own_building(number, HOUSE);
        let image = pictures::load(&source.files, finished.id())?;
        let body = picture::body(&image)?.map(|v| v as f32);
        let what = BuildingInfo { own, ..BuildingInfo::new(kind, people) };
        let pixel = |[x, y]: [i16; 2]| [x as f32, y as f32];
        let door = art.yard.map_or([0.0, art.door_y as f32], |y| pixel(y.door));
        let doors = (source.ways)(kind, people).map(|w| (w.door, door));
        let mut place = fit(site(&*source.original, &what)?, body, doors);
        // The rules put the goods around the point, which is the middle of the yard.
        let has_yard = art.kind == Own::Storehouse;
        if has_yard {
            place = Place { scale: place.scale * ROOMY, origin: [0.0; 2] };
        }
        let at = |[x, y]: [f32; 2]| Place3 { at: place.at(x, y), row: 0.6 };
        let roof = art.yard.map(|y| pixel(y.flag));
        let roof = roof.or_else(|| Some(picture::roof(&image)?.map(|v| v as f32)))?;
        let fire = source.original.places_of(&what).and_then(|p| p.smoke).map(|s| s.0);
        let above = [(body[0] + body[2]) / 2.0, body[1] + 12.0];
        let from = art.smoke.map_or(above, |(_, at)| pixel(at));
        Some(Self {
            set: 0,
            scaffold: pictures::own_building(number, FRAME),
            finished,
            overlays: Vec::new(),
            places: BuildingPlaces {
                flag: Some((FlagKind::Roof, at(roof))),
                smoke: fire.map(|fire| (fire, Place3 { row: 0.8, ..at(from) })),
                soldiers: Vec::new(),
            },
            place,
            flat: false,
            row: if has_yard { -YARD } else { 0.0 },
            tint: None,
            frame_ticks: 1,
        })
    }
}

/// The view's places have the same name as those of the pictures.
type Place3 = wusel_view_s3::look::Place;

/// Around everything that Settlers III shows of a building.
fn site(original: &dyn Look, what: &BuildingInfo) -> Option<[f32; 4]> {
    let mut parts = Parts::default();
    if !original.building(what, Moment::default(), &mut parts) {
        return None;
    }
    let mut around: Option<[f32; 4]> = None;
    for part in parts.list.iter().filter(|p| !p.shadow) {
        let Some(image) = original.image(part.picture) else { continue };
        let Image { width, height, origin, mut rgba, player } = image;
        // Some roofs are in the player's colour only.
        for (pixel, above) in rgba.chunks_exact_mut(4).zip(player.iter().flat_map(|p| p.chunks_exact(4))) {
            pixel[3] = pixel[3].max(above[3]);
        }
        let image = crate::look::Image { width, height, origin, rgba, player: None };
        let Some(body) = picture::body(&image) else { continue };
        let [x, y] = part.at;
        let [left, top, right, bottom] = body.map(|v| v as f32 * part.scale);
        let one = [left + x, top + y, right + x, bottom + y];
        around = Some(around.map_or(one, |a| {
            [a[0].min(one[0]), a[1].min(one[1]), a[2].max(one[2]), a[3].max(one[3])]
        }));
    }
    around
}

/// Puts a picture on a site. Both are left, top, right, bottom; `doors`: where the door has to be
/// and where it is in the picture.
fn fit(site: [f32; 4], body: [f32; 4], doors: Option<([f32; 2], [f32; 2])>) -> Place {
    let size = |b: [f32; 4]| [(b[2] - b[0]).max(1.0), (b[3] - b[1]).max(1.0)];
    let ([width, height], [w, h]) = (size(site), size(body));
    let scale = SCALE * ((width / w).min(height / h) * MORE / SCALE).clamp(SMALLEST, 1.0);
    let mut x = (site[0] + site[2] - (body[0] + body[2]) * scale) / 2.0;
    let mut y = site[3] - body[3] * scale;
    if let Some((wanted, door)) = doors {
        let free = ((width - w * scale) / 2.0).max(0.0) + width * 0.06;
        x += (wanted[0] - (x + door[0] * scale)).clamp(-free, free);
        // The door of Settlers III is where one stands before it.
        let free = height * 0.05;
        y += (wanted[1] - (y + door[1] * scale)).clamp(-free, free);
    }
    Place { scale, origin: [x, y] }
}

/// How large a building is whose ground plan was made for `planned`.
fn at_home(planned: f32) -> f32 {
    SCALE.clamp(planned * (1.0 - FROM_PLAN), planned * (1.0 + FROM_PLAN))
}

/// A place before the door of the original as far from another door: `doors` are that one and the
/// original's.
fn beside(there: Place3, doors: Option<([f32; 2], [f32; 2])>) -> Place3 {
    let ([x, y], [from_x, from_y]) = doors.unwrap_or_default();
    Place3 { at: [there.at[0] + x - from_x, there.at[1] + y - from_y], ..there }
}

/// Where smoke rises while a tribe's worker does what is on its list.
fn chimney(files: &Files, tribe: Tribe, list: i32) -> Option<[f32; 2]> {
    let nodes = files.data.job(tribe as usize, list)?.len();
    (0..nodes).find_map(|n| match files.trigger(tribe as usize, list, n)? {
        Trigger::Effect { x, y, smoke: true, .. } => Some([x as f32, y as f32]),
        _ => None,
    })
}

/// As many places as the rules have, in their order: inside, then on the roof. If a tower of
/// Settlers IV has fewer, the next ones stand beside them.
fn soldiers(
    wanted: &[SoldierPlace],
    spots: [Vec<([f32; 2], i32)>; 2],
    place: &Place,
    body: [f32; 4],
) -> Vec<SoldierPlace> {
    let mut used = [0; 2];
    let one = |w: &SoldierPlace| {
        let mut list = &spots[w.roof as usize];
        if list.is_empty() {
            list = &spots[!w.roof as usize];
        }
        let n = used[w.roof as usize];
        used[w.roof as usize] += 1;
        let middle = ([(body[0] + body[2]) / 2.0, body[1] + 30.0], 1);
        let (spot, direction) = list.get(n % list.len().max(1)).copied().unwrap_or(middle);
        let again = (n / list.len().max(1)) as f32;
        let at = place.at(spot[0] + again * 14.0, spot[1] + again * 5.0);
        SoldierPlace { at, roof: w.roof, right: matches!(direction, 0 | 1 | 5) }
    };
    wanted.iter().map(one).collect()
}

impl S4Look {
    pub(super) fn draw_building(
        &self,
        what: &BuildingInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let m = self.model(what.kind, what.own, what.people)?;
        match what.stage {
            Stage::Construction { frame, walls } => {
                self.grow(&m.place, m.scaffold, frame, out);
                self.grow(&m.place, m.finished, walls, out);
            }
            Stage::Finished => {
                put(out, &m.place, m.finished, [0.0; 2]);
                self.moving_parts(m, what, at, out);
            }
        }
        for part in &mut out.list {
            part.flat |= m.flat;
            part.row += m.row;
        }
        if let Some(tint) = m.tint {
            tint_from(out, 0, tint);
        }
        Some(())
    }

    fn moving_parts(&self, m: &Model, what: &BuildingInfo, at: Moment, out: &mut Parts) {
        let now = now(at) + at.x as u32 * 5 + at.y as u32 * 3;
        let works = what.working || what.metal.is_some();
        for o in &m.overlays {
            let step = now / m.frame_ticks % o.frames.count;
            let frame = match o.role {
                Role::Always(moves) => if moves { step } else { 0 },
                Role::Work(rests) => match (works, rests) {
                    (true, _) => step,
                    (false, true) => 0,
                    (false, false) => continue,
                },
                Role::Metal => match what.metal {
                    // It flows during the first two thirds of the work.
                    Some(done) if done < 0.67 => {
                        ((done / 0.67 * o.frames.count as f32) as u32).min(o.frames.count - 1)
                    }
                    _ => continue,
                },
            };
            let part = put(out, &m.place, Picture::new(m.set, o.frames.first + frame), [0.0; 2]);
            // Front walls stand before the soldiers.
            if o.slot >= 5 {
                part.row(0.5);
            }
            let both = out.list.len() - 2;
            for part in &mut out.list[both..] {
                part.at = [part.at[0] + o.shift[0], part.at[1] + o.shift[1]];
            }
        }
    }

    /// Something that is built from the ground. The shadow ends at the same height as the walls.
    pub(super) fn grow(&self, place: &Place, what: Picture, visible: f32, out: &mut Parts) {
        if visible <= 0.0 {
            return;
        }
        let rows = |id| pictures::rows(self.files(), id).map(|r| r.map(|v| v as f32));
        let Some([top, bottom]) = rows(what.id()) else { return };
        let cut = bottom - (bottom - top) * visible.min(1.0);
        let at = place.at(0.0, 0.0);
        out.scale = place.scale;
        if let Some([top, bottom]) = rows(what.shadow()) {
            let part = out.shadow(shadow_id(what));
            part.at = at;
            part.visible((bottom - cut) / (bottom - top));
        }
        let part = out.push(picture_id(what));
        part.at = at;
        part.visible(visible);
    }

    pub(super) fn draw_flag(&self, kind: FlagKind, at: Moment, out: &mut Parts) -> Option<()> {
        match kind {
            FlagKind::Door => {
                let f = self.object("OBJECT_FLAG_OBJECT")?;
                let step = at.frame(WAVES, 1100 / WAVES, at.x as u32 * 5 + at.y as u32 * 3);
                let flag = Picture::new(set::OBJECTS, f.first).paint(Paint::Wave(step as u8));
                put(out, &Place { scale: 0.3, origin: [0.0; 2] }, flag, [0.0; 2]);
            }
            FlagKind::Roof => {
                let f = self.object("OBJECT_FLAG01_OBJECT")?;
                let frame = at.frame(f.count, 80, at.x as u32 * 5 + at.y as u32 * 3);
                let flag = Picture::new(set::OBJECTS, f.first + frame).paint(Paint::PlayerFlag);
                put(out, &Place { scale: 0.8, origin: [0.0; 2] }, flag, [0.0; 2]);
                // A cloth on a roof casts no shadow on the ground before the house.
                out.list.retain(|p| !p.shadow);
            }
        }
        Some(())
    }

    pub(super) fn draw_border_post(&self, out: &mut Parts) -> Option<()> {
        let f = self.object("OBJECT_BOUNDARY_OBJECT")?;
        let stone = Picture::new(set::OBJECTS, f.first).paint(Paint::PlayerStone);
        put(out, &super::on_point(), stone, [0.0; 2]);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_building_covers_its_site() {
        // 100 wide, 80 high, from a picture twice as large: there is room enough
        let site = [-50.0, -60.0, 50.0, 20.0];
        let place = fit(site, [-120.0, -100.0, 80.0, 60.0], None);
        assert_eq!(place.scale, SCALE);
        assert_eq!(place.at(0.0, 60.0)[1].round(), 20.0);
        assert_eq!(place.at(-20.0, 0.0)[0].round(), 0.0);
        // a little smaller, but it stays a house for these people
        let place = fit(site, [-120.0, -100.0, 110.0, 60.0], None);
        assert!((place.scale - 100.0 / 230.0 * MORE).abs() < 0.001);
        let place = fit(site, [-320.0, -100.0, 310.0, 60.0], None);
        assert!((place.scale - SCALE * SMALLEST).abs() < 0.001);
    }

    #[test]
    fn at_home_the_plan_counts_too() {
        assert_eq!([0.74, 0.65, 0.57].map(at_home), [SCALE; 3]);
        assert!((at_home(0.95) - 0.8075).abs() < 0.001 && at_home(0.55) < SCALE);
    }

    #[test]
    fn small_ones_move_their_door() {
        let (site, body) = ([-60.0, -90.0, 60.0, 20.0], [-50.0, -100.0, 50.0, 20.0]);
        let place = fit(site, body, Some(([30.0, 18.0], [10.0, 20.0])));
        assert_eq!(place.scale, SCALE);
        assert!((place.at(10.0, 20.0)[0] - 30.0).abs() < 0.01);
        let far = fit(site, body, Some(([90.0, 18.0], [10.0, 20.0])));
        assert!(far.at(50.0, 0.0)[0] < 70.0, "it stays on its site");
    }

    #[test]
    fn a_flag_stands_beside_the_door() {
        let there = Place3 { at: [32.0, 18.0], row: 2.0 };
        assert_eq!(beside(there, Some(([-10.0, 12.0], [24.0, 9.0]))), Place3 { at: [-2.0, 21.0], row: 2.0 });
        assert_eq!(beside(there, None), there);
    }

    #[test]
    fn everybody_gets_a_place() {
        let wanted = |roof| SoldierPlace { at: [0.0; 2], roof, right: false };
        let wanted = [wanted(false), wanted(false), wanted(true), wanted(true)];
        let place = Place { scale: 0.5, origin: [0.0; 2] };
        let spots = [vec![([10.0, -20.0], 1)], vec![([0.0, -80.0], 2), ([20.0, -80.0], 1)]];
        let all = soldiers(&wanted, spots, &place, [-50.0, -100.0, 50.0, 20.0]);
        assert_eq!(all.len(), 4);
        assert_eq!((all[0].at, all[0].right), ([5.0, -10.0], true));
        assert!(all[1].at != all[0].at, "beside the first");
        assert_eq!((all[3].at, all[3].roof), ([10.0, -40.0], true));
    }
}
