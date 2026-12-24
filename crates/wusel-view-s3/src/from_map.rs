// SPDX-License-Identifier: GPL-3.0-or-later

//! A scene from a map file: the land as the match begins. For the demo
//! program, a map editor and pictures of maps.

use crate::{
    look::{NatureInfo, TreePhase},
    scene::*,
};
use anyhow::{Result, ensure};
use wusel_formats_s3::{
    contents::{Action, Building, Direction, Good, Landscape, People, Settler},
    map::{MapFile, types},
};

/// As far as numbers for places go. (Maps for this game have up to 768 points; the same one several
/// times side by side has more.)
const MAX_SIZE: u32 = i16::MAX as u32;

pub fn scene(map: &MapFile) -> Result<SceneData> {
    let area = map.area()?;
    ensure!([area.size, area.height].iter().all(|n| (2..=MAX_SIZE).contains(n)), "a map of {} points", area.size);
    let mut scene = SceneData {
        land: Land {
            width: area.size,
            height: area.height,
            heights: area.tiles.iter().map(|t| t.height).collect(),
            height_step: crate::grid::FILE_HEIGHT_STEP,
            rows: crate::grid::Rows::default(),
            landscape: area
                .tiles
                .iter()
                .map(|t| t.landscape_type().unwrap_or(Landscape::Grass))
                .collect(),
            fog: Vec::new(),
            light: Vec::new(),
            owner: area.tiles.iter().map(|t| t.owner.unwrap_or(NOBODY)).collect(),
            version: 1,
        },
        ..SceneData::default()
    };
    // a file may lack parts; then those things are missing
    let players = map.players().unwrap_or_default();
    let people = |player: u8| {
        players.get(player as usize).and_then(|p| p.people).unwrap_or(People::Roman)
    };
    scene.players = (0..players.len().max(1))
        .map(|i| PlayerView::new(i as u8, people(i as u8)))
        .collect();
    for (i, tile) in area.tiles.iter().enumerate() {
        let (x, y) = ((i as u32 % area.size) as u16, (i as u32 / area.size) as u16);
        if let Some(what) = nature(tile.object) {
            scene.nature.push(NatureView { x, y, what });
        } else if tile.resource == 0 && tile.resource_amount > 8 && x % 7 == 3 && y % 5 == 2 {
            // plenty of fish: now and then one is seen
            let water = scene.land.landscape(x as i32, y as i32).is_some_and(is_water);
            if water {
                scene.nature.push(NatureView { x, y, what: NatureInfo::Fish });
            }
        }
    }
    for b in map.buildings().unwrap_or_default() {
        let Some(kind) = types::building(b.kind) else { continue };
        let id = scene.buildings.len() as u32;
        let people = people(b.player);
        let mut building = BuildingView::new(id, b.x, b.y, kind, people, b.player);
        building.flag = !crate::needs_worker(kind);
        if kind == Building::Temple {
            building.bowl = Some(0.0);
        }
        building.guards = guards(kind, people, b.swordsmen, b.bowmen, b.pikemen);
        scene.buildings.push(building);
    }
    for s in map.settlers().unwrap_or_default() {
        let Some(kind) = types::settler(s.kind) else { continue };
        let id = (scene.buildings.len() + scene.settlers.len() + scene.ships.len()) as u32;
        let people = people(s.player);
        let direction = Direction::ALL[(s.x as usize * 3 + s.y as usize * 5) % 6];
        if matches!(kind, Settler::Ferry | Settler::CargoShip) {
            scene.ships.push(ShipView {
                id,
                x: s.x,
                y: s.y,
                kind,
                people,
                player: s.player,
                direction,
                sailing: None,
                passengers: Vec::new(),
                cargo: Vec::new(),
                selected: false,
                health: 1.0,
            });
            continue;
        }
        let mut settler = SettlerView::new(id, s.x, s.y, kind, people, s.player);
        settler.direction = direction;
        scene.settlers.push(settler);
    }
    for s in map.stacks().unwrap_or_default() {
        if let Some(good) = types::good(s.kind)
            && s.count > 0
        {
            scene.stacks.push(StackView { x: s.x, y: s.y, good, count: s.count.min(8) });
        }
    }
    Ok(scene)
}

/// What a number in the map file's list of objects looks like.
pub fn nature(object: u8) -> Option<NatureInfo> {
    match types::map_object(object)? {
        types::MapObject::Tree(kind) => Some(NatureInfo::Tree { kind, phase: TreePhase::Grown }),
        types::MapObject::Sapling => Some(NatureInfo::Tree { kind: 0, phase: TreePhase::Growing(0.0) }),
        types::MapObject::CuttableStone(left) => Some(NatureInfo::Stone { left }),
        types::MapObject::Decoration(..) => Some(NatureInfo::Decoration(object)),
    }
}

/// Soldiers of a building at the start: close fighters behind the windows,
/// bowmen on the roof, the best first.
fn guards(
    kind: Building,
    people: People,
    swordsmen: [u8; 3],
    bowmen: [u8; 3],
    pikemen: [u8; 3],
) -> Vec<GuardView> {
    use Settler::*;
    let list = |counts: [u8; 3], kinds: [Settler; 3]| {
        let all = counts.into_iter().zip(kinds).rev();
        all.flat_map(|(n, kind)| std::iter::repeat_n(kind, n as usize)).collect::<Vec<_>>()
    };
    let mut close = list(swordsmen, [SwordsmanL1, SwordsmanL2, SwordsmanL3]);
    close.extend(list(pikemen, [PikemanL1, PikemanL2, PikemanL3]));
    let bowmen = list(bowmen, [BowmanL1, BowmanL2, BowmanL3]);
    let windows = window_count(kind, people);
    let guard = |place: usize, kind| GuardView {
        kind,
        place: place as u8,
        action: Action::NoAction,
        direction: Direction::ALL[place % 6],
        progress: 0.0,
    };
    let inside = close.into_iter().take(windows).enumerate();
    let roof = bowmen.into_iter().take(16).enumerate();
    inside
        .map(|(i, kind)| guard(i, kind))
        .chain(roof.map(|(i, kind)| guard(windows + i, kind)))
        .collect()
}

/// Places behind windows; those on the roof follow them.
pub(crate) fn window_count(kind: Building, people: People) -> usize {
    match (kind, people) {
        (Building::Tower, _) => 1,
        (Building::BigTower, _) => 3,
        (Building::Castle, People::Roman) => 5,
        (Building::Castle, _) => 6,
        _ => 0,
    }
}

/// All goods that can lie on the land, in the order of their icons, those of other games last.
pub fn goods() -> impl Iterator<Item = Good> {
    Good::ALL.iter().copied().filter(|g| g.stack(1).is_some() || Good::GUESTS.contains(g))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects() {
        let tree = |kind| Some(NatureInfo::Tree { kind, phase: TreePhase::Grown });
        assert_eq!((nature(68), nature(81)), (tree(0), tree(13)));
        assert_eq!(nature(80), tree(12));
        assert_eq!(nature(115), Some(NatureInfo::Stone { left: 12 }));
        assert_eq!(nature(40), Some(NatureInfo::Decoration(40)));
        assert_eq!((nature(0), nature(255)), (None, None));
    }

    #[test]
    fn garrison() {
        let guards = guards(Building::BigTower, People::Roman, [1, 0, 1], [2, 0, 0], [3, 0, 0]);
        let places: Vec<u8> = guards.iter().map(|g| g.place).collect();
        assert_eq!(places, [0, 1, 2, 3, 4]);
        assert_eq!(guards[0].kind, Settler::SwordsmanL3);
        assert_eq!(guards[3].kind, Settler::BowmanL1);
        assert_eq!(goods().count(), 34 + 3 + Good::GUESTS.len());
    }
}
