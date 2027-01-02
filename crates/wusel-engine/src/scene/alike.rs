// SPDX-License-Identifier: GPL-3.0-or-later

//! The houses and people of one tribe of The Settlers IV in the look of another one, for whoever
//! wants it and on that screen only. It is nothing but another picture: the ground of a house, its
//! door, where its people work and its goods lie and what a pointer hits are still those of the
//! real tribe. What the other tribe does not have looks as it is, and so does whatever is more
//! ground than house (storage yards, markets), lies at the water (harbours and shipyards, where the
//! ships come to the pier) or is there for its look only (monuments), and everything that drives.

use crate::objects::{self, Sets};
use crate::sprite::SpriteRef;
use wusel_formats::gamedata::{BuildingInfo, GameData};
use wusel_game::folk;
use wusel_game::ids::building;
use wusel_gpu::fine::Fine;

/// Who can look like whom: the option of a tribe, and the tribes behind its values. The first one
/// is the tribe itself. (The Dark Tribe has hardly a house or a trade in common with the others.)
const OPTIONS: [(&str, [u8; 4]); 4] = [
    ("look_romans_s4", [0, 1, 2, 4]),
    ("look_vikings_s4", [1, 0, 2, 4]),
    ("look_mayans_s4", [2, 0, 1, 4]),
    ("look_trojans_s4", [4, 0, 1, 2]),
];

const MONUMENTS: std::ops::RangeInclusive<u16> = 64..=75;

/// Pixels from a point of the land to the next one, and from row to row.
const POINT: [f32; 2] = [24.0, 12.0];
/// So much wider than the house that stands there the other one may be: there is a way around it.
const WIDER: f32 = 1.25;
/// To keep to that it becomes smaller, but not more than this.
const SMALLER: f32 = 0.75;

/// Whose look each of the five tribes has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Alike([u8; 5]);

/// A house in the look of another tribe's.
pub(super) struct Other<'a> {
    pub tribe: u8,
    /// How it is built there.
    pub info: &'a BuildingInfo,
    pub fit: Fit,
}

/// Where the picture of the other house stands and how large it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fit {
    scale: f32,
    /// In pixels from the point of the house.
    by: [f32; 2],
}

impl Alike {
    /// Everybody looks as they are.
    pub const NONE: Self = Self([0, 1, 2, 3, 4]);

    /// As the player has chosen now.
    pub fn now() -> Self {
        Self::of(crate::options::value)
    }

    fn of(value: impl Fn(&str) -> i32) -> Self {
        let mut looks = Self::NONE.0;
        for (key, tribes) in OPTIONS {
            let chosen = usize::try_from(value(key)).ok().and_then(|v| tribes.get(v));
            looks[usize::from(tribes[0])] = *chosen.unwrap_or(&tribes[0]);
        }
        Self(looks)
    }

    /// Whose look this tribe has. (Those of our own keep theirs.)
    pub fn tribe(self, tribe: u8) -> u8 {
        self.0.get(usize::from(tribe)).copied().unwrap_or(tribe)
    }

    /// Whose house is seen for this one, if not its own.
    pub fn house<'a>(self, data: &'a GameData, sets: &mut Sets, tribe: u8, btype: u16) -> Option<Other<'a>> {
        let other = self.tribe(tribe);
        if other == tribe || keeps_its_look(btype) {
            return None;
        }
        let of = |tribe: u8| data.buildings.get(usize::from(tribe))?.get(&i32::from(btype));
        let (own, info) = (of(tribe)?, of(other)?);
        // (one of them may be missing in this installation)
        let gfx = sets.get(10 + u32::from(other))?;
        gfx.layer_frames(gfx.building_layers(usize::from(btype))?.start + 1)?;
        Some(Other { tribe: other, info, fit: Fit::of(own, info)? })
    }

    /// Whose pictures this settler has.
    pub fn person(self, sets: &mut Sets, tribe: u8, stype: u16) -> u8 {
        self.or(sets, tribe, stype, folk::person(tribe, stype))
    }

    /// The same for somebody who carries something in this movement: where the other tribe has no picture of that
    /// he looks as he is, or nobody would see that he has it.
    pub fn bearer(self, sets: &mut Sets, tribe: u8, stype: u16, movement: u16, dir: u8) -> u8 {
        let (own, like) = (folk::person(tribe, stype), self.person(sets, tribe, stype));
        let mut has = |tribe: u8| sets.get(20 + u32::from(tribe)).is_some_and(|gfx| gfx.first_frame(movement.into(), dir.into()).is_some());
        if like != own && !has(like) && has(own) { own } else { like }
    }

    /// The same for a soldier, also one who has become an angel.
    pub fn soldier(self, sets: &mut Sets, tribe: u8, stype: u16) -> u8 {
        self.or(sets, tribe, stype, folk::kin(tribe))
    }

    fn or(self, sets: &mut Sets, tribe: u8, stype: u16, own: u8) -> u8 {
        let other = self.tribe(tribe);
        if other == tribe {
            return own;
        }
        let trade = usize::from(folk::moves_like(stype));
        let known = sets.get(20 + u32::from(other)).is_some_and(|gfx| (0..6).any(|dir| objects::group_job(gfx, trade, dir).is_some()));
        if known { other } else { own }
    }
}

fn keeps_its_look(btype: u16) -> bool {
    use building::{MARKETPLACE, PORTA, SHIPYARDA, STORAGEAREA};
    matches!(building::canonical(btype), PORTA | SHIPYARDA | MARKETPLACE | STORAGEAREA) || MONUMENTS.contains(&btype)
}

/// A point of the land in pixels from the one of the house.
fn pixels((dx, dy): (i32, i32)) -> [f32; 2] {
    let (dx, dy) = (dx as f32, dy as f32);
    [(dx - dy / 2.0) * POINT[0], dy * POINT[1]]
}

/// What the walls of a house stand on: left, right and bottom.
fn walls(info: &BuildingInfo) -> Option<[f32; 3]> {
    let points = info.block.cells(info.hotspot).map(pixels);
    points.map(|[x, y]| [x, x + POINT[0], y + POINT[1]]).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1]), a[2].max(b[2])])
}

impl Fit {
    /// As a house looks that is itself.
    pub const OWN: Self = Self { scale: 1.0, by: [0.0; 2] };

    fn of(own: &BuildingInfo, other: &BuildingInfo) -> Option<Self> {
        Some(Self::between(walls(own)?, pixels(own.door), walls(other)?, pixels(other.door)))
    }

    /// Door on door, but never far beside its ground: many a tribe has the door on the other side.
    fn between(own: [f32; 3], door: [f32; 2], other: [f32; 3], other_door: [f32; 2]) -> Self {
        let scale = ((own[1] - own[0]) * WIDER / (other[1] - other[0]).max(1.0)).clamp(SMALLER, 1.0);
        let middle = (own[0] + own[1] - (other[0] + other[1]) * scale) / 2.0;
        let foot = own[2] - other[2] * scale;
        let near = |k: usize, there: f32| (door[k] - other_door[k] * scale).clamp(there - POINT[k], there + POINT[k]).round();
        Self { scale, by: [near(0, middle), near(1, foot)] }
    }

    /// Where the picture goes of a house that stands here.
    pub fn place(self, at: [f32; 2]) -> [f32; 2] {
        [at[0] + self.by[0], at[1] + self.by[1]]
    }

    /// Where something at the picture is, in pixels from the point of the house.
    pub fn at(self, off: (i32, i32)) -> (i32, i32) {
        let to = |k: usize, v: i32| (v as f32 * self.scale + self.by[k]).round() as i32;
        (to(0, off.0), to(1, off.1))
    }

    /// The picture as large as it is seen.
    pub fn sized(self, sprite: SpriteRef) -> SpriteRef {
        let to = |v: [f32; 2]| v.map(|v| v * self.scale);
        // (an HD picture has a size of its own)
        let fine = sprite.fine.map(|f| Fine { size: to(f.size), offset: to(f.offset), ..f });
        SpriteRef { size: to(sprite.size), offset: to(sprite.offset), fine, ..sprite }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_game::rules::Rules;
    use wusel_options::{Kind, Scope, find};

    fn choose(chosen: &[(&str, i32)]) -> Alike {
        Alike::of(|key| chosen.iter().find(|c| c.0 == key).map_or(0, |c| c.1))
    }

    /// Nothing is swapped in any preset, nobody else gets to know of it, and every value shows the
    /// tribe that its word names.
    #[test]
    fn the_values_are_the_tribes() {
        let names = ["romans", "vikings", "mayans", "dark", "trojans"];
        for (key, tribes) in OPTIONS {
            let o = find(key).unwrap_or_else(|| panic!("no option {key}"));
            assert!(o.scope == Scope::Local && o.presets == [0; 3], "{key}");
            let Kind::Choice(words) = o.kind else { panic!("{key}") };
            let own = names[usize::from(tribes[0])];
            assert_eq!(key, format!("look_{own}_s4"));
            let named: Vec<&str> = words[1..].iter().map(|w| w.0).collect();
            assert_eq!(named, tribes[1..].iter().map(|t| names[usize::from(*t)]).collect::<Vec<_>>(), "{key}");
        }
    }

    #[test]
    fn only_who_was_chosen_looks_different() {
        let none = choose(&[]);
        assert!((0..9).all(|t| none.tribe(t) == t));
        // (both ways at once: they change places)
        let two = choose(&[("look_romans_s4", 1), ("look_vikings_s4", 1)]);
        assert_eq!([0, 1, 2, 3, 4, 5, 8].map(|t| two.tribe(t)), [1, 0, 2, 3, 4, 5, 8]);
        assert_eq!(choose(&[("look_trojans_s4", 3)]).tribe(4), 2);
        assert_eq!(choose(&[("look_trojans_s4", 9)]).tribe(4), 4, "a value of a later release");
    }

    #[test]
    fn a_house_stands_on_the_ground_of_the_real_one() {
        let own = [-60.0, 60.0, 48.0];
        // as large as it: door on door, where that is near
        assert_eq!(Fit::between(own, [12.0, 24.0], own, [0.0, 24.0]), Fit { scale: 1.0, by: [12.0, 0.0] });
        // on the other side: a point beside it at most
        assert_eq!(Fit::between(own, [60.0, 0.0], own, [-60.0, 48.0]), Fit { scale: 1.0, by: [24.0, -12.0] });
        // a small one stays small, a large one becomes smaller, and never tiny
        let wide = |k: f32| Fit::between(own, [0.0; 2], own.map(|v| v * k), [0.0; 2]).scale;
        assert_eq!([0.5, 1.25, 10.0].map(wide), [1.0, 1.0, SMALLER]);
        assert!(wide(1.5) < 1.0 && wide(1.5) > SMALLER);
        // what is at the picture goes with it
        let fit = Fit { scale: 0.8, by: [10.0, -5.0] };
        assert_eq!((fit.at((0, 0)), fit.at((-20, 50)), fit.place([1.0, 2.0])), ((10, -5), (-6, 35), [11.0, -3.0]));
        assert_eq!(Fit::OWN.at((-7, 9)), (-7, 9));
    }

    /// The HD picture is drawn instead of the original's: both become smaller.
    #[test]
    fn hd_pictures_become_smaller_too() {
        let fine = Fine { layer: 3, uv: [0.0; 4], size: [90.0, 60.0], offset: [-40.0, -50.0], team: [0; 4] };
        let sprite = SpriteRef { page: 0, uv: [0.0; 4], size: [100.0, 80.0], offset: [-50.0, -60.0], fine: Some(fine) };
        let seen = Fit { scale: 0.5, by: [0.0; 2] }.sized(sprite);
        assert_eq!((seen.size, seen.offset), ([50.0, 40.0], [-25.0, -30.0]));
        assert_eq!(seen.fine, Some(Fine { size: [45.0, 30.0], offset: [-20.0, -25.0], ..fine }));
    }

    /// With the game: every house that another tribe has, too, can be seen as that one's and stays
    /// where it is, everything else keeps its look.
    #[test]
    fn all_that_both_have() {
        let Some(root) = wusel_formats::install::find() else {
            eprintln!("game data not found; skipping");
            return;
        };
        let rules = Rules::load(&root, false).unwrap();
        let mut sets = Sets::new(&root.join("Gfx"));
        let mut seen = 0;
        for (key, tribes) in OPTIONS {
            for value in 1..4 {
                let (own, other) = (tribes[0], tribes[value as usize]);
                let alike = choose(&[(key, value)]);
                for &btype in rules.data.buildings[usize::from(own)].keys() {
                    let btype = btype as u16;
                    let both = rules.data.buildings[usize::from(other)].contains_key(&i32::from(btype));
                    let house = alike.house(&rules.data, &mut sets, own, btype);
                    assert_eq!(house.is_some(), both && !keeps_its_look(btype), "{own} as {other}: {btype}");
                    let Some(house) = house else { continue };
                    assert!(house.tribe == other && (SMALLER..=1.0).contains(&house.fit.scale));
                    assert!(house.fit.by.iter().all(|v| v.abs() < 100.0), "{own} as {other}: {btype}: {:?}", house.fit);
                    seen += 1;
                }
                // everybody has carriers, the healers of soldiers are Romans, and only Vikings have axes
                assert_eq!(alike.person(&mut sets, own, 1), other);
                assert_eq!(alike.person(&mut sets, own, 35), if other == 0 { 0 } else { own });
                assert_eq!(alike.person(&mut sets, own, 38), if other == 1 { 1 } else { own });
                // (a carrier with a log, and with sunflowers, which only Trojans have)
                let named = |name: &str| u16::try_from(rules.names().g(name)).unwrap();
                assert_eq!(alike.bearer(&mut sets, own, 1, named("C_WALK_LOG"), 0), other);
                assert_eq!(alike.bearer(&mut sets, own, 1, named("C_WALK_SUNFLOWER"), 0), if own == 4 { 4 } else { other });
            }
        }
        assert!(seen > 300, "{seen}");
    }
}
