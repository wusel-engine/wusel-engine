// SPDX-License-Identifier: GPL-3.0-or-later

//! Buildings: construction, work, smoke, soldiers, flags and fire.

use super::settler::direction;
use super::{S3Look, SCALE, beside, fade, image, lay, on_node, tint_from};
use super::{Original, Paint};
use crate::equals::building_s3;
use crate::look::*;
use crate::picture;
use crate::s3_for_s4::{drink, machine, own_door};
use crate::s4::place::Place;
use wusel_formats_s2::content::Building;
use wusel_formats_s3::contents::{Action, Building as Three, Direction as To, Good, People, Settler};
use wusel_s3::data::{self as plans, BuildingData, Stand};
use wusel_s3::kinds::{BuildingKind, People as Rules};
use wusel_view_s3::grid::to_land;
use wusel_view_s3::look::{self as three, BuildingPlaces, EffectInfo, Look as _, MarkInfo, TreePhase};

/// Milliseconds that a cloud of smoke rises.
const SMOKE: u64 = 4200;

/// Everything about a building that does not change.
pub struct Model {
    house: three::BuildingInfo,
    place: Place,
    /// Land pixels from the node.
    pub door: [f32; 2],
    places: BuildingPlaces,
    /// Where flags stand on the roof, in picture pixels.
    roof: [f32; 2],
    /// Where the war machine stands.
    yard: [f32; 2],
    /// The ground plan in the rules of Settlers III.
    plan: Option<&'static BuildingData>,
}

/// The house that shows a building of Settlers II.
fn house(kind: Building, people: People) -> Option<three::BuildingInfo> {
    let equal = building_s3(kind);
    let same = match kind {
        Building::Brewery | Building::Winery => Some(drink(people).0),
        Building::Catapult => Some(Three::MachineHall),
        _ => equal.thing(),
    };
    let own = equal.own();
    // The kind only counts where there is no drawing of ours.
    let mut house = three::BuildingInfo::new(same.or(own.map(|_| Three::Stock))?, people);
    house.own = own;
    Some(house)
}

fn point((x, y): (i32, i32)) -> [f32; 2] {
    to_land(x as f32, y as f32, 0.0)
}

fn plan(kind: Three, people: People) -> Option<&'static BuildingData> {
    plans::building(Rules::from_name(people.name())?, BuildingKind::from_name(kind.name())?)
}

/// Adds a question's answer to a scene around a building, moved by `at`; `row` as in
/// [`three::Part::row`].
fn stand(
    scene: &mut three::Parts,
    at: [f32; 2],
    row: f32,
    question: impl FnOnce(&mut three::Parts) -> bool,
) {
    let mut parts = three::Parts::default();
    if question(&mut parts) {
        for mut p in parts.list {
            p.at = [p.at[0] + at[0], p.at[1] + at[1]];
            p.row += row;
            scene.list.push(p);
        }
    }
}

impl Model {
    pub fn new(original: &Original, people: People, kind: Building) -> Option<Self> {
        let house = house(kind, people)?;
        let mut parts = three::Parts::default();
        if !original.building(&house, three::Moment::default(), &mut parts) {
            return None;
        }
        // What all its pictures take together.
        let mut bounds: Option<[i32; 4]> = None;
        let mut roof: Option<[f32; 2]> = None;
        for p in parts.list.iter().filter(|p| !p.shadow) {
            let Some(picture) = original.image(p.picture).map(image) else { continue };
            // The player's colour has its own layer.
            let picture = with_player(picture);
            let Some(b) = picture::body(&picture) else { continue };
            let [dx, dy] = p.at.map(|v| v as i32);
            let b = [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy];
            bounds = Some(bounds.map_or(b, |a| {
                [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
            }));
            if let Some([x, y]) = picture::roof(&picture) {
                let top = [(x + dx) as f32, (y + dy) as f32];
                roof = Some(roof.filter(|r| r[1] <= top[1]).unwrap_or(top));
            }
        }
        let bounds = bounds?;
        let plan = match house.own {
            Some(_) => None,
            None => plan(house.kind, people),
        };
        let own = house.own.or_else(|| crate::equals::own_for_s3(house.kind));
        let door = match plan {
            Some(plan) => point(plan.door),
            None => own.and_then(|own| own_door(own, people)).unwrap_or([0.0, 12.0]),
        };
        let place = Place::fit(kind.size(), bounds, door, SCALE);
        let [_, _, right, bottom] = bounds.map(|v| v as f32);
        Some(Self {
            house,
            door: place.door(door),
            place,
            places: original.places_of(&house).cloned().unwrap_or_default(),
            roof: roof?,
            yard: [right - 34.0, bottom - 18.0],
            plan,
        })
    }
}

/// The player's colour as if it were part of the picture.
fn with_player(mut picture: Image) -> Image {
    if let Some(player) = picture.player.take() {
        for (p, q) in picture.rgba.chunks_exact_mut(4).zip(player.chunks_exact(4)) {
            p[3] = p[3].max(q[3]);
        }
    }
    picture
}

impl S3Look {
    pub(super) fn draw_building(
        &self,
        what: &BuildingInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let people = self.people(what.nation);
        let m = self.model(people, what.kind)?;
        let original = &self.source.original;
        let mark = |what, place: &Place, out: &mut Parts| self.ask(place, out, |l, o| l.mark(what, o));
        match what.stage {
            Stage::Levelling => {
                for (x, y) in [(-26.0, -4.0), (0.0, -14.0), (24.0, -4.0), (-14.0, 9.0), (13.0, 9.0)] {
                    mark(MarkInfo::SitePost, &beside(x, y), out);
                }
                mark(MarkInfo::SiteSign, &on_node(), out)?;
            }
            Stage::Construction { boards, stones, frame, walls } => {
                let (frame, walls) = (frame as f32 / 100.0, walls as f32 / 100.0);
                let stage = three::Stage::Construction { frame, walls };
                let mut scene = three::Parts::default();
                original.building(&three::BuildingInfo { stage, ..m.house }, three::Moment::default(), &mut scene);
                scene.list.retain(|p| p.visible > 0.0);
                lay(&mut scene, &m.place, Paint::None, out);
                if frame == 0.0 {
                    mark(MarkInfo::SiteSign, &on_node(), out)?;
                }
                // Before the house, left of the way to the flag.
                for (good, count, [x, y]) in
                    [(Good::Stone, stones, [-31.0, 11.0]), (Good::Plank, boards, [-13.0, 17.0])]
                {
                    if count > 0 {
                        self.ask(&beside(x, y), out, |l, o| l.stack(good, count, o));
                    }
                }
            }
            Stage::Finished | Stage::Tent => self.finished(m, what, at, out),
        }
        Some(())
    }

    fn finished(&self, m: &Model, what: &BuildingInfo, at: Moment, out: &mut Parts) {
        let original = &self.source.original;
        let people = m.house.people;
        let work = what.work.filter(|_| !what.stopped || what.staffed);
        let now = three::Moment { time: at.time as u64, x: at.x, y: at.y };
        let mut house = m.house;
        house.working = work.is_some();
        if matches!(what.kind, Building::IronSmelter | Building::Mint) {
            house.metal = work.map(Progress::fraction);
        }
        let mut scene = three::Parts::default();
        original.building(&house, now, &mut scene);
        self.at_work(m, what, now, &mut scene);
        if let (Some(work), Some((fire, place))) = (work, &m.places.smoke) {
            // The fire is made at the beginning.
            let since = work.done as u64 % SMOKE;
            let progress = since as f32 / SMOKE as f32;
            let smoke = EffectInfo::Smoke { fire: *fire };
            stand(&mut scene, place.at, place.row, |o| original.effect(smoke, progress, o));
        }
        self.yard(m, what, &mut scene);
        self.garrison(m, what, &mut scene);
        if what.kind == Building::Catapult {
            self.catapult(m, what.catapult, &mut scene);
        }
        lay(&mut scene, &m.place, Paint::None, out);
        self.banners(m, people, what, at, out);
        if what.stopped {
            let [x, y] = m.door;
            let sign = three::NatureInfo::Sign { found: None, amount: 0.0 };
            self.ask(&beside(x - 12.0, y + 3.0), out, |l, o| l.nature(&sign, now, o));
        }
    }

    /// Those who can be seen working at the house, and the animals.
    fn at_work(&self, m: &Model, what: &BuildingInfo, now: three::Moment, scene: &mut three::Parts) {
        let Some(plan) = m.plan else { return };
        let original = &self.source.original;
        let mut show = |(kind, stand_at, good, length): (Settler, Stand, Good, u32), done: u32| {
            let at = point(stand_at.at);
            let info = three::SettlerInfo {
                kind,
                people: m.house.people,
                action: Action::Action1,
                direction: To::ALL[stand_at.dir as usize],
                good,
                progress: (done % length) as f32 / length as f32,
            };
            stand(scene, at, stand_at.at.1 as f32, |o| original.settler(&info, o));
        };
        if let Some(work) = what.work.filter(|_| what.staffed) {
            match what.kind {
                Building::Sawmill => {
                    show((Settler::Sawmiller, plan.saw, Good::NoMaterial, 900), work.done);
                }
                Building::Metalworks | Building::Armory => {
                    show((Settler::Smith, plan.anvil, Good::NoMaterial, 900), work.done);
                }
                _ => {}
            }
        }
        let animal = match what.kind {
            Building::PigFarm => three::NatureInfo::Pig,
            Building::DonkeyBreeding => three::NatureInfo::Donkey,
            _ => return,
        };
        // As many as the farm is productive, at least one.
        let there = 1 + what.productivity as usize * plan.animals.len() / 101;
        for (n, &spot) in plan.animals.iter().enumerate().take(if what.staffed { there } else { 0 }) {
            let moment = three::Moment { x: now.x + n as u16 * 7, ..now };
            stand(scene, point(spot), spot.1 as f32, |o| original.nature(&animal, moment, o));
        }
    }

    /// Goods lying in a storehouse or waiting for an expedition.
    fn yard(&self, m: &Model, what: &BuildingInfo, scene: &mut three::Parts) {
        const STORED: [(Good, u8); 8] = [
            (Good::Trunk, 6),
            (Good::Plank, 8),
            (Good::Stone, 7),
            (Good::Crop, 5),
            (Good::Coal, 6),
            (Good::Iron, 4),
            (Good::Water, 5),
            (Good::Flour, 6),
        ];
        let original = &self.source.original;
        if let (Building::Storehouse, Some(plan)) = (what.kind, m.plan) {
            let places = plan.wants.iter().chain(&plan.gives).map(|s| s.at);
            for (at, (good, count)) in places.zip(STORED) {
                stand(scene, point(at), at.1 as f32, |o| original.stack(good, count, o));
            }
        }
        if let Some(e) = what.expedition {
            let [x, y] = [m.door[0] - m.place.origin[0], m.door[1] - m.place.origin[1]]
                .map(|v| v / m.place.scale);
            for (n, (good, count)) in [(Good::Plank, e.boards), (Good::Stone, e.stones)].into_iter().enumerate() {
                if count > 0 {
                    let at = [x - 30.0 - 24.0 * n as f32, y + 4.0];
                    stand(scene, at, 20.0, |o| original.stack(good, count.min(8), o));
                }
            }
            if e.builder {
                let builder = standing(Settler::Bricklayer, m.house.people, To::SouthEast);
                stand(scene, [x - 78.0, y + 6.0], 20.0, |o| original.settler(&builder, o));
            }
        }
    }

    /// Soldiers behind the windows, on the roof and before the barracks.
    fn garrison(&self, m: &Model, what: &BuildingInfo, scene: &mut three::Parts) {
        let original = &self.source.original;
        let people = m.house.people;
        for place in m.places.soldiers.iter().take(what.soldiers as usize) {
            if place.roof {
                let soldier = standing(Settler::SwordsmanL1, people, To::SouthWest);
                stand(scene, place.at, 0.0, |o| original.settler(&soldier, o));
            } else {
                stand(scene, place.at, 0.0, |o| original.guard(Settler::SwordsmanL1, people, place.right, o));
            }
        }
        if what.kind == Building::Barracks && what.soldiers > 0 {
            let [x, y] = [m.door[0] - m.place.origin[0], m.door[1] - m.place.origin[1]]
                .map(|v| v / m.place.scale);
            let guard = standing(Settler::SwordsmanL1, people, To::SouthEast);
            stand(scene, [x - 18.0, y + 2.0], 10.0, |o| original.settler(&guard, o));
        }
    }

    /// On military buildings, as in Settlers II: a flag for every soldier up to
    /// four. One or two more at the door tell that the border is near.
    fn banners(&self, m: &Model, people: People, what: &BuildingInfo, at: Moment, out: &mut Parts) {
        use Building as B;
        let main = what.kind == B::Headquarters;
        let military = [B::Barracks, B::Guardhouse, B::Watchtower, B::Fortress];
        if !main && !military.contains(&what.kind) {
            return;
        }
        let standards = match what.border {
            _ if main => 1,
            None | Some(BorderDistance::Far) => 0,
            Some(BorderDistance::Middle) => 1,
            Some(BorderDistance::Near | BorderDistance::Harbor) => 2,
        };
        let mut flag = |kind, origin, scale, shift: u64| {
            let now = three::Moment { time: at.time as u64 + shift * 170, x: at.x, y: at.y };
            self.ask(&Place { scale, origin }, out, |l, o| l.flag(kind, people, now, o));
        };
        let [x, y] = m.door;
        for n in 0..standards {
            flag(three::FlagKind::Door, [x + [13.0, -15.0][n], y + [-3.0, 3.0][n]], SCALE, n as u64 * 3);
        }
        let soldiers = what.soldiers.min(4) as u32;
        let flags = if main { soldiers.max(1) } else { soldiers };
        let [x, y] = m.place.at(m.roof[0], m.roof[1]);
        for n in 0..flags {
            let aside = n as f32 - (flags - 1) as f32 / 2.0;
            let origin = [x + aside * 10.0, y + (n % 2) as f32 * 4.0];
            flag(three::FlagKind::Roof, origin, 1.0, n as u64 * 4);
        }
    }

    /// The people's machine of war in the yard of the hall where it is built.
    fn catapult(&self, m: &Model, does: Catapult, scene: &mut three::Parts) {
        let turned = |steps: i8, part: f32| (steps as f32 * part).round() as i32;
        let (steps, shot) = match does {
            Catapult::Resting => (0, None),
            Catapult::Aiming { steps, progress } => (turned(steps, progress.fraction()), None),
            Catapult::Returning { steps, progress } => {
                // Fires in the first third, then turns back.
                let part = progress.fraction();
                (turned(steps, 1.0 - ((part - 0.4) / 0.6).max(0.0)), Some(part / 0.3))
            }
        };
        let info = three::SettlerInfo {
            kind: machine(m.house.people),
            people: m.house.people,
            action: if shot.is_some_and(|s| s < 1.0) { Action::Action1 } else { Action::NoAction },
            direction: direction((RESTING + steps).rem_euclid(6) as u32),
            good: Good::NoMaterial,
            progress: shot.unwrap_or(0.0).min(0.999),
        };
        stand(scene, m.yard, 20.0, |o| self.source.original.settler(&info, o));
    }

    pub(super) fn draw_fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) -> Option<()> {
        let size = if what.large { 1.0 } else { 0.7 };
        let part = what.progress.fraction();
        let strength = ((1.0 - part) * 2.2).min(1.0);
        // Rubble, first hidden by the flames.
        for (good, x, y) in
            [(Good::Coal, -15.0, -4.0), (Good::Trunk, 11.0, -7.0), (Good::Coal, 6.0, 8.0)]
        {
            let from = out.list.len();
            self.ask(&beside(x * size, y * size), out, |l, o| l.stack(good, 3, o))?;
            tint_from(out, from, [90, 80, 75]);
            fade(out, from, (1.0 - part) * 6.0);
        }
        // They go out one after another.
        let fires = [[0.0, -14.0], [-20.0, -4.0], [18.0, -5.0], [-3.0, 8.0]];
        for (n, [x, y]) in fires.into_iter().enumerate() {
            let left = strength * 4.0 - n as f32;
            if left > 0.0 {
                let now = three::Moment { time: at.time as u64 + n as u64 * 370, x: at.x, y: at.y };
                let burning = three::NatureInfo::Tree { kind: 0, phase: TreePhase::Burning };
                let from = out.list.len();
                let place = Place { scale: 0.55 * size, origin: [x * size, y * size] };
                self.ask(&place, out, |l, o| l.nature(&burning, now, o))?;
                fade(out, from, left);
            }
        }
        // It collapses in a cloud.
        const CLOUD: u32 = 2600;
        if what.progress.done < CLOUD {
            let progress = what.progress.done as f32 / CLOUD as f32;
            let place = Place { scale: 0.62 * size, origin: [0.0, 4.0] };
            self.ask(&place, out, |l, o| l.effect(EffectInfo::Collapse, progress, o))?;
        }
        Some(())
    }
}

pub(super) fn standing(kind: Settler, people: People, direction: To) -> three::SettlerInfo {
    three::SettlerInfo {
        kind,
        people,
        action: Action::NoAction,
        direction,
        good: Good::NoMaterial,
        progress: 0.0,
    }
}

/// Direction in which the catapult looks when nothing happens.
const RESTING: i32 = 1;
