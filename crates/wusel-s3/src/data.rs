// Copyright (c) 2015 - 2020
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The table of buildings: what every people's buildings look like on the
//! ground, what they cost and what they work with. Read from
//! `data/buildings-*.txt`. Those of the game's own peoples were converted from
//! JSettlers' building files; those of the peoples from The Settlers IV have the
//! ground plans of their own houses.
//!
//! Each building is a block that starts with `building NAME`. The other lines
//! are a word and its values; places are written `x,y` and count from the
//! building's position.
//!
//! | Line | Meaning |
//! |---|---|
//! | `worker KIND` | who works here (none: needs nobody) |
//! | `work_radius n`, `work_center x,y` | where the worker looks for work |
//! | `view_distance n` | how far it sees |
//! | `mine` | stands on slopes, the ground is not levelled |
//! | `ground KIND…` | landscapes it may stand on |
//! | `tiles x,y…` | its area; `x,y~` may be walked on |
//! | `door`, `flag`, `smoke x,y [fire]` | places |
//! | `build x,y GOOD n` | goods needed to build it, and where they are put |
//! | `wants x,y GOOD`, `gives x,y GOOD` | stacks when finished |
//! | `bricklayer x,y DIR` | where builders stand |
//! | `build_marks x,y…` | posts around the building site |
//! | `garrison CLASS x,y dx,dy left\|right` | place of a soldier; `dx,dy` in pixels |
//! | `pause ms`, `time ms`, `residents n` | peoples from The Settlers IV: where they differ from what is usual |
//! | `scale n` | the same: the size of the building's own picture, in land pixels for 100 of it |
//! | `mine_work ms/1000 DIR GOOD…` | mines: work time, where the worker looks, foods by value |
//! | `heal`, `pig_feed`, `donkey_feed`, `saw`, `oven`, `anvil`, `smith_drop`, `animals`, `molten_metal`, `melt_input`, `melt_output` | places of special workers |

use crate::geo::{Dir, Pos};
use crate::kinds::*;
use std::sync::OnceLock;

/// A place counted from the building's position.
pub type Offset = (i32, i32);

/// A place and the direction to look in there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stand {
    pub at: Offset,
    pub dir: Dir,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildStack {
    pub at: Offset,
    pub good: Good,
    pub amount: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodStack {
    pub at: Offset,
    /// None: any good (the stacks of a stock).
    pub good: Option<Good>,
}

/// A place for a soldier in a tower.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GarrisonPlace {
    pub class: SoldierClass,
    pub at: Offset,
    /// Where to draw the soldier, in pixels from the building.
    pub picture: (i32, i32),
    pub looks_right: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MineWork {
    /// Seconds between two tries.
    pub interval: u32,
    pub drop_dir: Dir,
    /// Foods, the one that feeds longest first.
    pub foods: Vec<Good>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeltPlace {
    pub stand: Stand,
    pub good: Good,
}

/// Everything fixed about a building of one people.
#[derive(Clone, Debug)]
pub struct BuildingData {
    pub kind: BuildingKind,
    pub people: People,
    pub worker: Option<MovableKind>,
    /// 0: has no work area.
    pub work_radius: i32,
    pub work_center: Offset,
    pub view_distance: i32,
    pub mine: bool,
    pub ground: Vec<Landscape>,
    /// The whole area: nothing else can be built here.
    pub area: Vec<Offset>,
    /// The part of the area nobody can walk over.
    pub blocked: Vec<Offset>,
    /// The tiles just outside of the area. A tile that touches the area more
    /// than once is listed once.
    pub border: Vec<Offset>,
    pub door: Offset,
    pub flag: Offset,
    pub build: Vec<BuildStack>,
    pub wants: Vec<GoodStack>,
    pub gives: Vec<GoodStack>,
    pub bricklayers: Vec<Stand>,
    pub build_marks: Vec<Offset>,
    pub garrison: Vec<GarrisonPlace>,
    pub smoke: Offset,
    pub smoke_with_fire: bool,
    pub heal: Offset,
    pub pig_feed: Offset,
    pub donkey_feed: Vec<Stand>,
    pub saw: Stand,
    pub oven: Stand,
    pub anvil: Stand,
    pub smith_drop: Offset,
    pub animals: Vec<Offset>,
    pub molten_metal: Offset,
    pub melt_input: Option<MeltPlace>,
    pub melt_output: Option<MeltPlace>,
    pub mine_work: Option<MineWork>,
    /// Rest, work and residents, if they are not the usual ones of the kind.
    pub pause: Option<u32>,
    pub time: Option<u32>,
    pub residents: Option<u8>,
    /// Land pixels for 100 pixels of the picture this ground plan was made
    /// for; 0: the plan is that of the game's own picture.
    pub scale: u8,
}

impl BuildingData {
    fn new(people: People, kind: BuildingKind) -> Self {
        let stand = Stand { at: (0, 0), dir: Dir::NorthEast };
        BuildingData {
            kind,
            people,
            worker: None,
            work_radius: 0,
            work_center: (0, 0),
            view_distance: 5,
            mine: false,
            ground: Vec::new(),
            area: Vec::new(),
            blocked: Vec::new(),
            border: Vec::new(),
            door: (0, 0),
            flag: (0, 0),
            build: Vec::new(),
            wants: Vec::new(),
            gives: Vec::new(),
            bricklayers: Vec::new(),
            build_marks: Vec::new(),
            garrison: Vec::new(),
            smoke: (0, 0),
            smoke_with_fire: false,
            heal: (0, 0),
            pig_feed: (0, 0),
            donkey_feed: Vec::new(),
            saw: stand,
            oven: stand,
            anvil: stand,
            smith_drop: (0, 0),
            animals: Vec::new(),
            molten_metal: (0, 0),
            melt_input: None,
            melt_output: None,
            mine_work: None,
            pause: None,
            time: None,
            residents: None,
            scale: 0,
        }
    }

    /// Goods needed to build it.
    pub fn build_amount(&self) -> u32 {
        self.build.iter().map(|s| s.amount as u32).sum()
    }

    /// The landscapes allowed under one tile of the area.
    pub fn allowed_ground(&self, tile: Offset) -> &[Landscape] {
        if self.mine && tile == (0, 0) {
            &[Landscape::Mountain, Landscape::MountainBorder]
        } else {
            &self.ground
        }
    }

    /// The area at a place on the map.
    pub fn area_at(&self, pos: Pos) -> impl Iterator<Item = Pos> {
        self.area.iter().map(move |&o| pos.plus(o))
    }

    pub fn blocked_at(&self, pos: Pos) -> impl Iterator<Item = Pos> {
        self.blocked.iter().map(move |&o| pos.plus(o))
    }

    fn finish(&mut self) {
        // The tiles of some smiths and bakers leave out a place where they work. If somebody planted
        // a tree or built there, all that they make would be lost without a word.
        for place in [self.oven.at, self.anvil.at, self.smith_drop] {
            if !self.area.contains(&place) {
                self.area.push(place);
            }
        }
        for &(x, y) in &self.area {
            for d in Dir::ALL {
                let (dx, dy) = d.delta();
                let p = (x + dx, y + dy);
                if !self.area.contains(&p) && !self.border.contains(&p) {
                    self.border.push(p);
                }
            }
        }
    }
}

const FILES: [&str; People::COUNT] = [
    include_str!("../data/buildings-roman.txt"),
    include_str!("../data/buildings-egyptian.txt"),
    include_str!("../data/buildings-asian.txt"),
    include_str!("../data/buildings-amazon.txt"),
    include_str!("../data/buildings-viking.txt"),
    include_str!("../data/buildings-mayan.txt"),
    include_str!("../data/buildings-trojan.txt"),
    include_str!("../data/buildings-roman-iv.txt"),
];

type Table = Vec<Option<BuildingData>>;

fn table(people: People) -> &'static Table {
    static TABLES: [OnceLock<Table>; People::COUNT] = [const { OnceLock::new() }; People::COUNT];
    TABLES[people.index()].get_or_init(|| {
        // the files are part of the program and checked by a test
        parse(people, FILES[people.index()]).unwrap_or_else(|e| panic!("buildings of {}: {e}", people.name()))
    })
}

/// The data of a building; None when this people does not have it.
pub fn building(people: People, kind: BuildingKind) -> Option<&'static BuildingData> {
    table(people)[kind.index()].as_ref()
}

/// Buildings of a people that want `good` when they are finished.
pub fn users_of(people: People, good: Good) -> impl Iterator<Item = BuildingKind> {
    table(people)
        .iter()
        .flatten()
        .filter(move |b| b.wants.iter().any(|s| s.good == Some(good)))
        .map(|b| b.kind)
}

fn parse(people: People, text: &str) -> Result<Table, String> {
    let mut table: Table = BuildingKind::ALL.iter().map(|_| None).collect();
    let mut current: Option<BuildingData> = None;
    let mut store = |b: Option<BuildingData>| {
        if let Some(mut b) = b {
            b.finish();
            let i = b.kind.index();
            table[i] = Some(b);
        }
    };
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut words = line.split_whitespace();
        let word = words.next().unwrap_or_default();
        let words: Vec<&str> = words.collect();
        let fail = |e: String| format!("line {}: {e}", number + 1);
        if word == "building" {
            let kind = named(&words, 0, BuildingKind::from_name).map_err(fail)?;
            store(current.replace(BuildingData::new(people, kind)));
            continue;
        }
        let b = current.as_mut().ok_or_else(|| fail("no building yet".into()))?;
        read_line(b, word, &words).map_err(fail)?;
    }
    store(current);
    Ok(table)
}

fn read_line(b: &mut BuildingData, word: &str, w: &[&str]) -> Result<(), String> {
    match word {
        "worker" => b.worker = Some(named(w, 0, MovableKind::from_name)?),
        "work_radius" => b.work_radius = number(w, 0)?,
        "work_center" => b.work_center = place(w, 0)?,
        "view_distance" => b.view_distance = number(w, 0)?,
        "mine" => b.mine = true,
        "pause" => b.pause = Some(number(w, 0)? as u32),
        "time" => b.time = Some(number(w, 0)? as u32),
        "residents" => b.residents = Some(number(w, 0)? as u8),
        "scale" => b.scale = number(w, 0)? as u8,
        "ground" => {
            for i in 0..w.len() {
                b.ground.push(named(w, i, Landscape::from_name)?);
            }
        }
        "tiles" => {
            for text in w {
                let free = text.strip_suffix('~');
                let p = point(free.unwrap_or(text))?;
                b.area.push(p);
                if free.is_none() {
                    b.blocked.push(p);
                }
            }
        }
        "door" => b.door = place(w, 0)?,
        "flag" => b.flag = place(w, 0)?,
        "build" => b.build.push(BuildStack {
            at: place(w, 0)?,
            good: named(w, 1, Good::from_name)?,
            amount: number(w, 2)? as u8,
        }),
        "wants" | "gives" => {
            let good = if w.get(1) == Some(&"NO_MATERIAL") { None } else { Some(named(w, 1, Good::from_name)?) };
            let stack = GoodStack { at: place(w, 0)?, good };
            if word == "wants" { b.wants.push(stack) } else { b.gives.push(stack) }
        }
        "bricklayer" => b.bricklayers.push(stand(w)?),
        "build_marks" => b.build_marks = places(w)?,
        "garrison" => b.garrison.push(GarrisonPlace {
            class: match w.first() {
                Some(&"INFANTRY") => SoldierClass::Infantry,
                Some(&"BOWMAN") => SoldierClass::Bowman,
                _ => return Err("unknown class of soldier".into()),
            },
            at: place(w, 1)?,
            picture: place(w, 2)?,
            looks_right: w.get(3) == Some(&"right"),
        }),
        "smoke" => {
            b.smoke = place(w, 0)?;
            b.smoke_with_fire = w.get(1) == Some(&"fire");
        }
        "heal" => b.heal = place(w, 0)?,
        "pig_feed" => b.pig_feed = place(w, 0)?,
        "donkey_feed" => b.donkey_feed.push(stand(w)?),
        "saw" => b.saw = stand(w)?,
        "oven" => b.oven = stand(w)?,
        "anvil" => b.anvil = stand(w)?,
        "smith_drop" => b.smith_drop = place(w, 0)?,
        "animals" => b.animals = places(w)?,
        "molten_metal" => b.molten_metal = place(w, 0)?,
        "melt_input" | "melt_output" => {
            let melt = Some(MeltPlace { stand: stand(w)?, good: named(w, 2, Good::from_name)? });
            if word == "melt_input" { b.melt_input = melt } else { b.melt_output = melt }
        }
        "mine_work" => {
            let foods = (2..w.len()).map(|i| named(w, i, Good::from_name)).collect::<Result<_, _>>()?;
            b.mine_work = Some(MineWork {
                interval: number(w, 0)? as u32,
                drop_dir: named(w, 1, Dir::from_name)?,
                foods,
            });
        }
        _ => return Err(format!("unknown word {word}")),
    }
    Ok(())
}

fn text<'a>(words: &[&'a str], i: usize) -> Result<&'a str, String> {
    words.get(i).copied().ok_or_else(|| "value missing".to_string())
}

fn named<T>(words: &[&str], i: usize, find: fn(&str) -> Option<T>) -> Result<T, String> {
    let name = text(words, i)?;
    find(name).ok_or_else(|| format!("unknown name {name}"))
}

fn number(words: &[&str], i: usize) -> Result<i32, String> {
    let n = text(words, i)?;
    n.parse().map_err(|_| format!("not a number: {n}"))
}

fn point(text: &str) -> Result<Offset, String> {
    let parse = |t: &str| t.parse::<i32>().ok();
    text.split_once(',')
        .and_then(|(x, y)| Some((parse(x)?, parse(y)?)))
        .ok_or_else(|| format!("not a place: {text}"))
}

fn place(words: &[&str], i: usize) -> Result<Offset, String> {
    point(text(words, i)?)
}

fn places(words: &[&str]) -> Result<Vec<Offset>, String> {
    words.iter().map(|t| point(t)).collect()
}

fn stand(words: &[&str]) -> Result<Stand, String> {
    Ok(Stand { at: place(words, 0)?, dir: named(words, 1, Dir::from_name)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_building_is_complete() {
        let mut count = 0;
        for (people, file) in People::ALL.iter().zip(FILES) {
            let table = parse(*people, file).unwrap();
            for b in table.iter().flatten() {
                count += 1;
                let name = format!("{} {}", people.name(), b.kind.name());
                assert!(!b.area.is_empty() && !b.blocked.is_empty(), "{name}: no area");
                assert!(b.area.contains(&(0, 0)), "{name}: does not stand on its own place");
                assert!(b.blocked.iter().all(|p| b.area.contains(p)));
                for place in [b.oven.at, b.anvil.at, b.smith_drop] {
                    assert!(b.area.contains(&place), "{name}: somebody else could build at {place:?}");
                }
                if b.worker.is_some() || b.kind.is_military() {
                    assert!(!b.blocked.contains(&b.door), "{name}: door blocked");
                }
                assert!(!b.bricklayers.is_empty() && !b.build.is_empty() && !b.ground.is_empty(), "{name}");
                assert_eq!(b.mine, b.kind.is_mine(), "{name}");
                assert_eq!(b.mine, b.mine_work.is_some(), "{name}");
                assert_eq!(b.scale == 0, people.is_native(), "{name}");
                assert_eq!(b.kind.is_military(), !b.garrison.is_empty(), "{name}");
                assert!(b.build.iter().all(|s| s.good.is_droppable() && s.amount > 0));
                for s in b.wants.iter().map(|s| s.at).chain(b.build.iter().map(|s| s.at)) {
                    assert!(!b.blocked.contains(&s), "{name}: stack {s:?} is blocked");
                }
            }
        }
        // (and a stone mine for each of the eight, see `Options::stone_mine`)
        assert_eq!(count, 153 + 151 + 8);
    }

    /// What everybody needs to live, and what makes the peoples differ.
    #[test]
    fn every_people_can_live() {
        for &people in People::ALL {
            let has = |kind| building(people, kind).is_some();
            for kind in table(People::Roman).iter().flatten().map(|b| b.kind) {
                let own = [BuildingKind::Winegrower, BuildingKind::CharcoalBurner].contains(&kind);
                assert!(has(kind) || own, "{people:?} has no {kind:?}");
            }
            assert!(has(people.drink_maker()) && people.drink_farm().is_none_or(has), "{people:?}");
            assert!(users_of(people, people.drink()).eq([BuildingKind::Temple]), "{people:?}");
            for weapon in people.weapons() {
                assert!(users_of(people, weapon).eq([BuildingKind::Barrack]), "{people:?} {weapon:?}");
            }
        }
    }

    #[test]
    fn values() {
        let b = building(People::Roman, BuildingKind::Sawmill).unwrap();
        assert_eq!(b.worker, Some(MovableKind::Sawmiller));
        assert_eq!(b.saw, Stand { at: (0, 4), dir: Dir::NorthWest });
        assert_eq!(b.build_amount(), 7);
        assert_eq!(b.door, (5, 4));
        assert!(building(People::Roman, BuildingKind::RiceFarm).is_none());
        let users: Vec<_> = users_of(People::Roman, Good::Coal).collect();
        assert!(users.contains(&BuildingKind::IronMelt) && !users.contains(&BuildingKind::Sawmill));
    }
}
