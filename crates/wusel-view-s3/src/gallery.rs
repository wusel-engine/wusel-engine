// SPDX-License-Identifier: GPL-3.0-or-later

//! Scenes that show everything of a kind, for looking at pictures and places.

use anyhow::{Context, Result, bail};
use wusel_drawings as drawings;
use wusel_formats_s3::{
    contents::{self, Action, Building, Direction, Good, Landscape, People, Settler, settlers},
    map::types::Resource,
};
use crate::{
    SceneData, from_map,
    look::{Crop, CropPhase, EffectInfo, Miracle, NatureInfo, ShotKind, Spell, TREE_KINDS, TreePhase, manner},
    scene::*,
};

pub fn scene(what: &str, people: &str) -> Result<(SceneData, (i32, i32))> {
    let people = People::from_name(&people.to_uppercase()).context("unknown people")?;
    let mut scene = SceneData {
        land: Land::new(200, 200),
        players: (0..20).map(|p| PlayerView::new(p, people)).collect(),
        ..SceneData::default()
    };
    let middle = match what {
        "buildings" => buildings(&mut scene, people, None),
        "construction" => buildings(&mut scene, people, Some(())),
        "settlers" => all_settlers(&mut scene, people),
        "work" => work(&mut scene, people),
        "goods" => goods(&mut scene, people),
        "nature" => nature(&mut scene),
        "ships" => ships(&mut scene, people),
        "marks" => marks(&mut scene, people),
        "machines" => machines(&mut scene),
        other => bail!("unknown gallery {other:?}"),
    };
    Ok((scene, middle))
}

/// A point `right` land pixels / 16 and `down` rows from a corner of the
/// picture; the rows of the map are slanted, those of the picture are not.
fn point(right: usize, down: usize) -> (u16, u16) {
    ((20 + right + down / 2) as u16, (20 + down) as u16)
}

fn buildings(scene: &mut SceneData, people: People, growing: Option<()>) -> (i32, i32) {
    let all = Building::ALL.iter().filter(|&&b| contents::building(people, b).is_some());
    // our own stand behind them; the hut of a lumberjack where nobody has drawn one
    let ours = drawings::all().iter().filter(|a| a.manner == manner(people));
    let ours = ours.map(|a| (Building::Lumberjack, Some(a.kind)));
    for (i, (kind, own)) in all.map(|&kind| (kind, None)).chain(ours).enumerate() {
        let (x, y) = point(i % 8 * 13, i / 8 * 22);
        let mut b = BuildingView::new(i as u32, x, y, kind, people, (i % 8) as u8);
        b.own = own;
        b.working = true;
        b.smoke = Some(0.4);
        b.metal = Some(0.9);
        b.bowl = (kind == Building::Temple).then_some(0.8);
        if growing.is_some() {
            b.progress = 0.05 + (i % 8) as f32 * 0.13;
        }
        let bowmen = [Settler::BowmanL1, Settler::BowmanL2, Settler::BowmanL3];
        let close = [Settler::SwordsmanL1, Settler::SwordsmanL2, Settler::PikemanL3];
        let windows = match kind {
            Building::Tower => 1,
            Building::BigTower => 3,
            Building::Castle if people == People::Roman => 5,
            Building::Castle => 6,
            _ => 0,
        };
        for place in 0..if windows > 0 { 12 } else { 0 } {
            let kinds = if place < windows { close } else { bowmen };
            b.guards.push(GuardView {
                kind: kinds[place % 3],
                place: place as u8,
                action: Action::NoAction,
                direction: Direction::ALL[place % 6],
                progress: 0.0,
            });
        }
        scene.buildings.push(b);
        if kind == Building::Stock && growing.is_none() {
            let places = [(-2, -2), (0, -2), (2, 0), (-2, 0), (0, 2), (2, 2)];
            let goods = [Good::Plank, Good::Stone, Good::Coal, Good::Iron, Good::Crop, Good::Sword];
            for ((dx, dy), good) in places.into_iter().zip(goods) {
                let (x, y) = (x.saturating_add_signed(dx), y.saturating_add_signed(dy));
                scene.stacks.push(StackView { x, y, good, count: 6 });
            }
        }
    }
    let (x, y) = point(46, 48);
    (x as i32, y as i32)
}

fn put(scene: &mut SceneData, right: usize, down: usize, kind: Settler, people: People) -> usize {
    let (x, y) = point(right, down);
    let id = scene.settlers.len();
    scene.settlers.push(SettlerView::new(id as u32, x, y, kind, people, (down / 4 % 8) as u8));
    id
}

/// Every kind standing in all directions and walking.
fn all_settlers(scene: &mut SceneData, people: People) -> (i32, i32) {
    let kinds = Settler::ALL.iter().filter(|k| !matches!(k, Settler::Ferry | Settler::CargoShip));
    for (i, &kind) in kinds.enumerate() {
        let (right, down) = (i % 3 * 28, i / 3 * 5);
        for (d, &direction) in Direction::ALL.iter().enumerate() {
            let id = put(scene, right + d * 2, down, kind, people);
            scene.settlers[id].direction = direction;
            let id = put(scene, right + 13 + d * 2, down, kind, people);
            let s = &mut scene.settlers[id];
            (s.direction, s.action, s.progress) = (direction, Action::Walking, d as f32 / 6.0);
        }
    }
    let (x, y) = point(40, 34);
    (x as i32, y as i32)
}

/// Every action that has its own pictures, at six moments.
fn work(scene: &mut SceneData, people: People) -> (i32, i32) {
    let mut i = 0;
    for &kind in Settler::ALL {
        for action in [Action::Action1, Action::Action2, Action::Action3] {
            let of = |action| {
                settlers::animation(people, kind, action, Good::NoMaterial, Direction::SouthEast)
            };
            if of(action) == of(Action::NoAction) || of(action).frames.abs() < 2 {
                continue;
            }
            for n in 0..6 {
                let id = put(scene, i % 4 * 21 + n * 3, i / 4 * 5, kind, people);
                let s = &mut scene.settlers[id];
                (s.action, s.progress) = (action, n as f32 / 6.0);
            }
            i += 1;
        }
    }
    let (x, y) = point(40, 34);
    (x as i32, y as i32)
}

/// The machines of war of all peoples: on their way, shooting, their shots,
/// and the halls that make them.
fn machines(scene: &mut SceneData) -> (i32, i32) {
    let all = [Settler::Catapult, Settler::Ballista, Settler::Cannon, Settler::Gong];
    for (m, (&people, kind)) in People::ALL.iter().zip(all).enumerate() {
        let down = m * 20;
        for (d, &direction) in Direction::ALL.iter().enumerate() {
            for (row, action) in [Action::Walking, Action::Action1].into_iter().enumerate() {
                let id = put(scene, 5 + d * 6, down + row * 8, kind, people);
                let s = &mut scene.settlers[id];
                (s.direction, s.action, s.progress) = (direction, action, d as f32 / 6.0);
            }
        }
        for i in 0..6 {
            let (from, to) = (point(44, down + 8), point(68, down + 8));
            let (kind, progress) = (ShotKind::Of(kind), i as f32 / 5.0);
            scene.shots.push(ShotView { from, to, kind, direction: Direction::East, progress });
        }
        let (x, y) = point(80, down + 6);
        let mut hall = BuildingView::new(m as u32, x, y, Building::MachineHall, people, m as u8);
        hall.soundness = 1.0 - m as f32 * 0.3;
        scene.buildings.push(hall);
    }
    let (x, y) = point(46, 36);
    (x as i32, y as i32)
}

/// Bearers with everything, and all stacks.
fn goods(scene: &mut SceneData, people: People) -> (i32, i32) {
    for (i, good) in from_map::goods().enumerate() {
        let (right, down) = (i % 4 * 22, i / 4 * 6);
        for (n, direction) in [Direction::East, Direction::SouthWest].into_iter().enumerate() {
            let id = put(scene, right + n * 2, down, Settler::Bearer, people);
            let s = &mut scene.settlers[id];
            (s.good, s.direction, s.action) = (good, direction, Action::Walking);
        }
        for count in 1..=8 {
            let (x, y) = point(right + 3 + count as usize * 2, down);
            scene.stacks.push(StackView { x, y, good, count });
        }
    }
    let (x, y) = point(40, 28);
    (x as i32, y as i32)
}

fn nature(scene: &mut SceneData) -> (i32, i32) {
    let mut add = |right, down, what| {
        let (x, y) = point(right, down);
        scene.nature.push(NatureView { x, y, what });
    };
    for kind in 0..TREE_KINDS {
        let phases = [
            TreePhase::Growing(0.1),
            TreePhase::Growing(0.5),
            TreePhase::Growing(0.8),
            TreePhase::Grown,
            TreePhase::Dead(0.002),
            TreePhase::Dead(0.05),
            TreePhase::Dead(0.095),
            TreePhase::Dead(0.6),
            TreePhase::Burning,
        ];
        for (i, phase) in phases.into_iter().enumerate() {
            add(kind as usize * 6, i * 7, NatureInfo::Tree { kind, phase });
        }
    }
    let decorations = (1..=67).chain(111..=114);
    for (i, number) in decorations.enumerate() {
        add(i % 24 * 3, 66 + i / 24 * 7, NatureInfo::Decoration(number));
    }
    for left in 0..=12 {
        add(left as usize * 4, 90, NatureInfo::Stone { left });
    }
    for (row, crop) in [Crop::Corn, Crop::Rice, Crop::Wine].into_iter().enumerate() {
        let growing = (0..8).map(|i| CropPhase::Growing(i as f32 / 8.0));
        for (i, phase) in growing.chain([CropPhase::Ripe, CropPhase::Harvested]).enumerate() {
            add(i * 3, 96 + row * 4, NatureInfo::Crop { crop, phase });
        }
    }
    let found = [
        None,
        Some(Resource::Coal),
        Some(Resource::IronOre),
        Some(Resource::GoldOre),
        Some(Resource::Gems),
        Some(Resource::Sulfur),
    ];
    for (i, found) in found.into_iter().enumerate() {
        add(34 + i * 3, 96, NatureInfo::Sign { found, amount: 0.2 });
        add(34 + i * 3, 100, NatureInfo::Sign { found, amount: 0.9 });
    }
    for fill in 0..3 {
        add(34 + fill as usize * 4, 104, NatureInfo::Hive { fill });
    }
    add(48, 104, NatureInfo::Pig);
    add(52, 104, NatureInfo::Donkey);
    let (x, y) = point(40, 45);
    (x as i32, y as i32)
}

fn ships(scene: &mut SceneData, people: People) -> (i32, i32) {
    scene.land.landscape.fill(Landscape::Water4);
    for (i, &direction) in Direction::ALL.iter().enumerate() {
        for (row, kind) in [Settler::Ferry, Settler::CargoShip].into_iter().enumerate() {
            let (x, y) = point(i * 14, row * 18);
            let crew = [Settler::Bearer, Settler::SwordsmanL2, Settler::BowmanL3];
            scene.ships.push(ShipView {
                id: (i * 2 + row) as u32,
                x,
                y,
                kind,
                people,
                player: i as u8,
                direction,
                sailing: (i % 2 == 0).then_some(0.5),
                passengers: (0..7).map(|n| (crew[n % 3], people)).collect(),
                cargo: vec![(Good::Plank, 8), (Good::Stone, 5), (Good::Gold, 3)],
                selected: i == 0,
                health: 0.7,
            });
            let (x, y) = point(i * 14, 40 + row * 18);
            let progress = 0.2 + i as f32 * 0.16;
            scene.ship_sites.push(ShipSiteView { x, y, kind, people, player: i as u8, direction, progress });
        }
    }
    for i in 0..6 {
        let (x, y) = point(i * 3, 72);
        scene.docks.push(DockView { x, y, player: i as u8 });
    }
    let (x, y) = point(38, 34);
    (x as i32, y as i32)
}

fn marks(scene: &mut SceneData, people: People) -> (i32, i32) {
    let (x, y) = point(20, 24);
    let mut tower = BuildingView::new(1, x, y, Building::Tower, people, 0);
    tower.selected = true;
    scene.buildings.push(tower);
    scene.marks.work_area = Some((x, y, 12.0));
    let (x, y) = point(60, 24);
    scene.marks.placement =
        Some(Placement { x, y, kind: Building::Sawmill, people, player: 0, fits: true });
    for i in 0..200 {
        let (x, y) = point(48 + i % 20, i / 20 * 2 + 14);
        scene.marks.construction.push((x, y, (i % 8) as f32 / 7.0));
    }
    for i in 0..8 {
        let id = put(scene, 4 + i * 3, 48, Settler::SwordsmanL1, people);
        let s = &mut scene.settlers[id];
        (s.selected, s.health) = (true, i as f32 / 7.0);
        // (the last one has those that only guests have)
        s.spells = if i == 7 { Spell::ALL[7..].to_vec() } else { Spell::ALL[..i].to_vec() };
        let (x, y) = point(32 + i * 3, 48);
        scene.marks.move_targets.push((x, y, i as f32 / 8.0));
        let (from, to) = (point(4, 60), point(28, 60));
        let kind = if i % 2 == 0 { ShotKind::Arrow } else { ShotKind::Of(Settler::Ballista) };
        let progress = i as f32 / 7.0;
        scene.shots.push(ShotView { from, to, kind, direction: Direction::East, progress });
        let effects = [
            EffectInfo::Collapse,
            EffectInfo::Dying { kind: Settler::PikemanL1, people, direction: Direction::SouthWest },
            EffectInfo::Ghost,
            EffectInfo::Smoke { fire: false },
            EffectInfo::Smoke { fire: true },
        ];
        for (row, what) in effects.into_iter().enumerate() {
            let (x, y) = point(32 + i * 6, 56 + row * 7);
            scene.effects.push(EffectView { x, y, what, progress, player: 1 });
        }
    }
    for (n, miracle) in Miracle::ALL.into_iter().filter(|m| m.panel() == 3).enumerate() {
        for i in 0..10 {
            let (x, y) = point(4 + i * 7, 88 + n * 9);
            let what = EffectInfo::Miracle(miracle);
            scene.effects.push(EffectView { x, y, what, progress: (i as f32 + 0.5) / 10.0, player: 1 });
        }
    }
    for i in 0..8 {
        let (x, y) = point(4 + i * 7, 88 + 11 * 9);
        scene.effects.push(EffectView { x, y, what: EffectInfo::Blow, progress: (i as f32 + 0.5) / 8.0, player: 1 });
    }
    let posts = [(0, 10), (6, 10), (0, 6), (6, 6)];
    scene.marks.site_posts = posts.map(|(a, b)| point(a, b)).to_vec();
    scene.marks.site_signs.push(point(3, 8));
    let (x, y) = point(74, 24);
    scene.marks.go_to = Some((x, y, 0.2));
    scene.land.owner = (0..200 * 200)
        .map(|i| if (i % 200) as i32 - i / 200 / 2 < 60 { 0 } else { 3 })
        .collect();
    let (x, y) = point(38, 34);
    (x as i32, y as i32)
}
