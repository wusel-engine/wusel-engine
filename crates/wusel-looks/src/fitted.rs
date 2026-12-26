// SPDX-License-Identifier: GPL-3.0-or-later

//! A look worn by others than it was made for: by another nation, or on the land of another game:
//! the fields of Settlers I are smaller and its ground has other numbers, those of Widelands are
//! larger.

use std::sync::Arc;
use wusel_drawings::wares::Ware;
use wusel_formats_s1::content::object;
use wusel_formats_s2::content::{Building, Good, MapPicture, Nation, map};
use wusel_view_s2::look::{
    BuildingInfo, Door, FireInfo, FlagKind, GoodPlace, Ground, GroundTexture, Image, InFiles, Look, Mapping, MarkInfo,
    Moment, NatureInfo, Parts, PictureId, SettlerInfo, ShipInfo, ShotInfo, TreePhase,
};

/// How large things are on other land than that of Settlers II.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// The numbers of the ground are those of Settlers I.
    pub first_ground: bool,
    pub buildings: f32,
    /// The castle, which is larger there beside the other houses.
    pub castle: f32,
    /// With their goods, flags and ships.
    pub people: f32,
    pub nature: f32,
    pub ground: f32,
}

impl Sizes {
    /// On the land of Settlers I a field is 32 land pixels wide and 20 high, not 56 and 28. Its
    /// own trees and huts are about half as large as those of the others, its people a bit more.
    pub const FIRST: Self = Self { first_ground: true, buildings: 0.6, castle: 0.76, people: 0.66, nature: 0.5, ground: 0.6 };

    /// On the land of Widelands a field is 64 land pixels wide and 32 high: everything is larger
    /// by as much. Only the ground is painted as large as there.
    pub const WIDELANDS: Self = {
        let more = 8.0 / 7.0;
        Self { first_ground: false, buildings: more, castle: more, people: more, nature: more, ground: 1.0 }
    };
}

/// For each kind of ground of Settlers I the one of Settlers II that is most like it: four
/// waters, four meadows, three deserts, three mountains, snow.
const FIRST_GROUND: [u8; 16] = [5, 5, 5, 5, 8, 9, 10, 15, 4, 7, 7, 1, 11, 12, 2, 2];

/// What Settlers II has like an object of the land of Settlers I.
fn like_first(object: usize) -> Option<NatureInfo> {
    let lies = |n| NatureInfo::Decoration(MapPicture::Map(n));
    let grown = |kind| NatureInfo::Tree { kind, phase: TreePhase::Grown };
    let lying = |kind| NatureInfo::Tree { kind, phase: TreePhase::Lying };
    Some(match u8::try_from(object).ok()? {
        n @ object::PALM..object::WATER_TREE => grown(3 + n % 2),
        object::WATER_TREE..32 => grown(1),
        object::SANDSTONE | 81 => lies(511),
        object::STUMP => lies(map::STUMP),
        object::SMALL_STONE => lies(502),
        85 => lies(555),
        n @ (object::SKELETON | 87) => NatureInfo::Skeleton { kind: n % 2 },
        object::WATER_STONE | 89 => lies(504),
        object::CACTUS => lies(512),
        91 => lies(513),
        object::DEAD_TREE => lies(506),
        object::FELLED_PINE..object::FELLED_TREE => lying(0),
        object::FELLED_TREE..object::NEW_PINE => lying(1),
        // a cross
        _ => return None,
    })
}

pub struct Fitted {
    look: Arc<dyn Look>,
    /// Who everybody is.
    nation: Option<Nation>,
    /// On the land of another game.
    sizes: Option<Sizes>,
}

impl Fitted {
    pub fn new(look: Arc<dyn Look>, nation: Option<Nation>, sizes: Option<Sizes>) -> Self {
        Self { look, nation, sizes }
    }

    fn who(&self, nation: Nation) -> Nation {
        self.nation.unwrap_or(nation)
    }

    fn size(&self, of: impl Fn(&Sizes) -> f32) -> f32 {
        self.sizes.as_ref().map_or(1.0, of)
    }

    fn house(&self, kind: Building) -> f32 {
        self.size(|s| if kind == Building::Headquarters { s.castle } else { s.buildings })
    }

    fn building_info(&self, what: &BuildingInfo) -> BuildingInfo {
        let size = self.house(what.kind);
        BuildingInfo { nation: self.who(what.nation), flag: what.flag.map(|v| v / size), ..*what }
    }

    fn door_at(&self, kind: Building, door: Door) -> Door {
        let size = self.house(kind);
        match door {
            Door::OnWay { y } => Door::OnWay { y: y * size },
            Door::At(at) => Door::At(at.map(|v| v * size)),
        }
    }
}

/// What `draw` adds, smaller.
fn sized(out: &mut Parts, size: f32, draw: impl FnOnce(&mut Parts) -> bool) -> bool {
    let first = out.list.len();
    let drawn = draw(out);
    if size != 1.0 {
        for part in &mut out.list[first..] {
            part.at = part.at.map(|v| v * size);
            part.scale *= size;
        }
    }
    drawn
}

/// The ground of Settlers II, or another in its place, under the numbers of Settlers I.
fn first_ground(mut ground: Ground, size: f32) -> Ground {
    let find = |like: u8| ground.terrains.iter().find(|t| t.terrain == like).or(ground.terrains.first());
    let make = |(number, like): (usize, &u8)| {
        let texture = find(*like)?;
        let covers = |other: u8| other != *like && texture.edge_over >> other & 1 != 0;
        let edge_over = FIRST_GROUND.iter().enumerate().filter(|(_, other)| covers(**other)).map(|(n, _)| 1 << n).sum();
        let mapping = match texture.mapping {
            Mapping::Repeat { area, scale } => Mapping::Repeat { area, scale: scale * size },
            triangles => triangles,
        };
        Some(GroundTexture { terrain: number as u8, edge_over, mapping, ..*texture })
    };
    let terrains = FIRST_GROUND.iter().enumerate().filter_map(make).collect();
    ground.terrains = terrains;
    ground.road_width *= size;
    ground.masked = None;
    ground
}

impl Look for Fitted {
    fn name(&self) -> &str {
        self.look.name()
    }

    fn image(&self, picture: PictureId) -> Option<Image> {
        self.look.image(picture)
    }

    fn files(&self) -> Option<usize> {
        self.look.files()
    }

    fn in_files(&self, picture: PictureId) -> Option<InFiles> {
        self.look.in_files(picture)
    }

    fn native_zoom(&self) -> f32 {
        self.look.native_zoom() / self.size(|s| s.buildings)
    }

    fn building(&self, what: &BuildingInfo, at: Moment, out: &mut Parts) -> bool {
        let size = self.house(what.kind);
        let what = self.building_info(what);
        sized(out, size, |out| self.look.building(&what, at, out))
    }

    fn door(&self, kind: Building, nation: Nation) -> Door {
        self.door_at(kind, self.look.door(kind, self.who(nation)))
    }

    fn has_own(&self, what: &BuildingInfo) -> bool {
        self.look.has_own(&self.building_info(what))
    }

    fn door_of(&self, what: &BuildingInfo) -> Door {
        self.door_at(what.kind, self.look.door_of(&self.building_info(what)))
    }

    fn fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.buildings), |out| self.look.fire(what, at, out))
    }

    fn flag(&self, kind: FlagKind, nation: Nation, at: Moment, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.people), |out| self.look.flag(kind, self.who(nation), at, out))
    }

    fn goods_at_flag(&self) -> [[f32; 2]; 8] {
        let size = self.size(|s| s.people);
        self.look.goods_at_flag().map(|at| at.map(|v| v * size))
    }

    fn border_stone(&self, nation: Nation, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.people), |out| self.look.border_stone(self.who(nation), out))
    }

    fn border_post(&self, ground: u8, climb: i32, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.people), |out| self.look.border_post(ground, climb, out))
    }

    fn settler(&self, what: &SettlerInfo, at: Moment, out: &mut Parts) -> bool {
        let what = SettlerInfo { nation: self.who(what.nation), ..*what };
        sized(out, self.size(|s| s.people), |out| self.look.settler(&what, at, out))
    }

    fn ship(&self, what: &ShipInfo, at: Moment, out: &mut Parts) -> bool {
        let what = ShipInfo { nation: self.who(what.nation), ..*what };
        sized(out, self.size(|s| s.people), |out| self.look.ship(&what, at, out))
    }

    fn ship_site(&self, percent: u8, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.people), |out| self.look.ship_site(percent, out))
    }

    fn good(&self, good: Good, place: GoodPlace, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.people), |out| self.look.good(good, place, out))
    }

    fn foreign_good(&self, ware: Ware, place: GoodPlace, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.people), |out| self.look.foreign_good(ware, place, out))
    }

    fn nature(&self, what: &NatureInfo, at: Moment, out: &mut Parts) -> bool {
        let what = match what {
            NatureInfo::Decoration(MapPicture::First(object)) => match like_first(*object) {
                Some(like) => like,
                None => return false,
            },
            what => *what,
        };
        sized(out, self.size(|s| s.nature), |out| self.look.nature(&what, at, out))
    }

    fn shot(&self, what: &ShotInfo, out: &mut Parts) -> bool {
        sized(out, self.size(|s| s.people), |out| self.look.shot(what, out))
    }

    fn mark(&self, what: MarkInfo, out: &mut Parts) -> bool {
        self.look.mark(what, out)
    }

    fn ground(&self) -> Option<Ground> {
        let ground = self.look.ground()?;
        Some(match &self.sizes {
            Some(sizes) if sizes.first_ground => first_ground(ground, sizes.ground),
            _ => ground,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Romans have picture 0, everybody else 1.
    struct Plain;

    impl Look for Plain {
        fn name(&self) -> &str {
            "plain"
        }

        fn image(&self, _: PictureId) -> Option<Image> {
            None
        }

        fn building(&self, what: &BuildingInfo, _: Moment, out: &mut Parts) -> bool {
            out.scale = 0.5;
            out.push(PictureId(u64::from(what.nation != Nation::Romans))).at = what.flag;
            true
        }

        fn door(&self, _: Building, _: Nation) -> Door {
            Door::At([10.0, 20.0])
        }

        fn has_own(&self, what: &BuildingInfo) -> bool {
            what.nation == Nation::Romans
        }
    }

    #[test]
    fn another_nation_and_smaller() {
        let sizes = Sizes { buildings: 0.5, ..Sizes::FIRST };
        let mut what = BuildingInfo::new(Building::Mill, Nation::Vikings);
        what.flag = [16.0, 20.0];
        let draw = |look: &dyn Look| {
            let mut out = Parts::default();
            assert!(look.building(&what, Moment::default(), &mut out));
            out.list[0]
        };
        let romans = Fitted::new(Arc::new(Plain), Some(Nation::Romans), None);
        assert_eq!((draw(&Plain).picture.0, draw(&romans).picture.0), (1, 0));
        assert_eq!((Plain.has_own(&what), romans.has_own(&what)), (false, true));
        assert_eq!(draw(&romans).scale, 0.5);
        let small = Fitted::new(Arc::new(Plain), None, Some(sizes));
        let part = draw(&small);
        assert_eq!((part.picture.0, part.scale, part.at), (1, 0.25, [16.0, 20.0]), "the flag stays where it is");
        assert_eq!(small.door_of(&what), Door::At([5.0, 10.0]));
    }
}
