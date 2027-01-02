// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks with a real installation of Settlers IV, whose folder comes from
//! `WUSEL_DATA`. Without it these tests only say that they were skipped.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use wusel_formats::gfx::GfxFile;
use wusel_drawings::wares::Ware;
use wusel_drawings::{Kind, folk, land};
use wusel_formats_s2::content::{Building, Good, Job, Nation};
use wusel_formats_s2::map::Resource;
use wusel_formats_s2::terrain::Landscape;
use wusel_looks::equals::{Tribe, building_s4, manner_s4};
use wusel_looks::look::*;
use wusel_looks::picture;
use wusel_looks::s4::S4Look;
use wusel_looks::s4::pictures::large;
use wusel_looks::s4::place::room;

fn open(landscape: Landscape, tribe: Tribe) -> Option<S4Look> {
    let Some(root) = std::env::var_os("WUSEL_DATA").map(PathBuf::from) else {
        eprintln!("skipped: WUSEL_DATA is not set");
        return None;
    };
    Some(S4Look::open(&root, landscape, Some(tribe)).expect("the installation can be read"))
}

/// Empty in the game's own files: the offering in the Trojans' small temple is not there yet when it begins to rise.
const EMPTY: PictureId = PictureId(14 << 32 | 733);

/// Asks the look and checks that every picture it names exists.
struct Check {
    look: S4Look,
    seen: HashSet<PictureId>,
    files: HashMap<u32, GfxFile>,
}

impl Check {
    fn new(look: S4Look) -> Self {
        Self { look, seen: HashSet::new(), files: HashMap::new() }
    }

    fn ask(&mut self, what: &str, question: impl Fn(&S4Look, &mut Parts) -> bool) -> Parts {
        let mut out = Parts::default();
        assert!(question(&self.look, &mut out), "no answer for {what}");
        assert!(out.list.iter().any(|p| !p.shadow), "{what} is invisible");
        for p in &out.list {
            assert!(p.scale > 0.0 && p.scale <= 1.0 && p.at.iter().all(|v| v.abs() < 200.0), "{what}: {p:?}");
            // Not every thing has a shadow.
            if self.seen.insert(p.picture) && !p.shadow && p.picture != EMPTY {
                let image = self.look.image(p.picture);
                let image = image.unwrap_or_else(|| panic!("{what}: {:?} has no picture", p.picture));
                assert_eq!(image.rgba.len() as u32, image.width * image.height * 4);
                // (whoever has finer pictures finds the one to replace it with by this)
                if let Some(InFiles { set, number }) = self.look.in_files(p.picture).filter(|w| large(*w).is_none()) {
                    let files = self.files.entry(set).or_insert_with(|| {
                        let gfx = PathBuf::from(std::env::var_os("WUSEL_DATA").unwrap()).join("Gfx");
                        GfxFile::open(&gfx, set).unwrap()
                    });
                    let own = files.image_for(number as usize, 0).unwrap();
                    // (what is empty without the shadow is cut off)
                    let [x, y] = [own.left - image.origin[0], own.top - image.origin[1]].map(|v| u32::try_from(v).unwrap());
                    assert!(x + image.width <= own.width && y + image.height <= own.height, "{what}");
                    let solid = |rgba: &[u8], width: u32, x: u32, y: u32| rgba[((y * width + x) * 4 + 3) as usize] == 255;
                    let mut places = (0..image.height).flat_map(|b| (0..image.width).map(move |a| (a, b)));
                    assert!(places.all(|(a, b)| !solid(&image.rgba, image.width, a, b) || solid(&own.rgba, own.width, a + x, b + y)), "{what}");
                }
            }
        }
        out
    }
}

fn buildings(tribe: Tribe) {
    let Some(look) = open(Landscape::Greenland, tribe) else { return };
    let mut c = Check::new(look);
    let nation = Nation::Romans;
    let mut first: HashMap<PictureId, String> = HashMap::new();
    for kind in Building::every() {
        let what = format!("{tribe:?} {kind:?}");
        let mut info = BuildingInfo::new(kind, nation);
        let [width, height, below] = room(kind.size());
        let house = c.ask(&what, |l, o| l.building(&info, Moment::default(), o));
        let part = house.list.iter().find(|p| !p.shadow).unwrap();
        // Numbers of buildings have gaps: each must still show its own picture.
        let thing = building_s4(kind, tribe).thing().or(building_s4(kind, Tribe::Roman).thing());
        let name = thing.map_or_else(|| format!("{:?}", building_s4(kind, tribe)), str::to_owned);
        let known = first.entry(part.picture).or_insert_with(|| name.clone());
        assert_eq!(*known, name, "{what} looks like another building");
        let image = c.look.image(part.picture).unwrap();
        let b = picture::body(&image).unwrap().map(|v| v as f32 * part.scale);
        assert!(b[2] - b[0] <= width + 0.1 && b[3] - b[1] <= height + 0.1, "{what} is too large");
        assert!((part.at[1] + b[3] - below).abs() < 0.1, "{what} does not stand on its node");
        let Door::At([x, y]) = c.look.door(kind, nation) else { panic!("{what} has no door") };
        assert!(x <= 20.0 && (-20.0..=18.0).contains(&y), "{what}: door at {x},{y}");
        info.staffed = true;
        info.productivity = 100;
        info.soldiers = 9;
        info.border = Some(BorderDistance::Near);
        for done in 0..12 {
            info.work = Some(Progress::new(done * 1000, 12_000));
            c.ask(&what, |l, o| l.building(&info, Moment { time: done * 777, x: 3, y: 9 }, o));
        }
        for (frame, walls) in [(0, 0), (1, 0), (100, 0), (100, 50), (100, 100)] {
            info.stage = Stage::Construction { boards: 2, stones: 1, frame, walls };
            c.ask(&what, |l, o| l.building(&info, Moment::default(), o));
        }
        info.stage = Stage::Levelling;
        c.ask(&what, |l, o| l.building(&info, Moment::default(), o));
    }
}

#[test]
fn roman_buildings() {
    buildings(Tribe::Roman);
}

#[test]
fn viking_buildings() {
    buildings(Tribe::Viking);
}

#[test]
fn mayan_buildings() {
    buildings(Tribe::Mayan);
}

#[test]
fn trojan_buildings() {
    buildings(Tribe::Trojan);
}

#[test]
fn dark_buildings() {
    buildings(Tribe::Dark);
}

/// Who has only just landed lives in a tent, and not yet in a headquarters.
#[test]
fn tents() {
    for tribe in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan, Tribe::Dark] {
        let Some(look) = open(Landscape::Greenland, tribe) else { return };
        let mut c = Check::new(look);
        let [house, tent] = [Stage::Finished, Stage::Tent].map(|stage| {
            let info = BuildingInfo { stage, soldiers: 4, ..BuildingInfo::new(Building::Headquarters, Nation::Romans) };
            let parts = c.ask(&format!("{tribe:?} {stage:?}"), |l, o| l.building(&info, Moment::default(), o));
            (parts.list.iter().find(|p| !p.shadow).unwrap().picture, parts.list.len())
        });
        assert_ne!(house.0, tent.0, "{tribe:?}");
        assert!(tent.1 < house.1, "{tribe:?}: flags of the soldiers stand on a roof, not in cloth");
    }
}

/// The castle of Settlers I is the same house for everybody, with a flag on each of its seven roofs and two at the gate.
#[test]
fn castles_of_the_first_game() {
    let mut seen = None;
    for who in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan, Tribe::Dark] {
        let Some(look) = open(Landscape::Greenland, who) else { return };
        let mut c = Check::new(look);
        let info = BuildingInfo::new(Building::Headquarters, Nation::Romans);
        let castle = BuildingInfo { own: Some(Kind::Castle), ..info };
        assert!(!c.look.has_own(&info));
        let house = c.ask(&format!("{who:?}"), |l, o| l.building(&info, Moment::default(), o));
        let drawn = c.ask(&format!("{who:?}: castle"), |l, o| l.building(&castle, Moment::default(), o));
        let first = |parts: &Parts| parts.list.iter().find(|p| !p.shadow).unwrap().picture;
        assert_eq!(c.look.has_own(&castle), who != Tribe::Dark);
        if who == Tribe::Dark {
            assert_eq!(first(&house), first(&drawn), "its temple");
            continue;
        }
        assert_ne!(first(&house), first(&drawn), "{who:?}");
        assert!(seen.is_none_or(|p| p == first(&drawn)), "{who:?}");
        seen = Some(first(&drawn));
        assert_eq!(drawn.list.iter().filter(|p| !p.shadow).count(), 1 + 7 + 2, "{who:?}");
        let Door::At([x, y]) = c.look.door_of(&castle) else { panic!("{who:?}") };
        assert!((0.0..20.0).contains(&x) && (-15.0..0.0).contains(&y), "{who:?}: {x} {y}");
    }
}

/// What Widelands has and neither The Settlers II nor IV: houses, wares, plants, pack animals.
#[test]
fn what_only_widelands_has() {
    for who in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan, Tribe::Dark] {
        let Some(look) = open(Landscape::Greenland, who) else { return };
        let mut c = Check::new(look);
        let houses = Kind::ALL.into_iter().filter(|k| wusel_drawings::art(*k, manner_s4(who)).is_some());
        for own in houses.filter(|k| !matches!(k, Kind::Castle | Kind::SiteStone)) {
            for stage in [Stage::Finished, Stage::Construction { boards: 2, stones: 1, frame: 100, walls: 40 }] {
                let info = BuildingInfo { stage, own: Some(own), ..BuildingInfo::new(Building::Mill, Nation::Romans) };
                let what = format!("{who:?} {own:?} {stage:?}");
                c.ask(&what, |l, o| l.building(&info, Moment::default(), o));
                let Door::At([x, y]) = c.look.door_of(&info) else { panic!("{what}") };
                assert!(x.abs() < 40.0 && y.abs() < 40.0, "{what}: {x} {y}");
            }
        }
        for ware in Ware::all() {
            for place in [GoodPlace::Ground, GoodPlace::Icon] {
                c.ask(ware.name(), |l, o| l.foreign_good(ware, place, o));
            }
        }
        for thing in land::Thing::ALL {
            for stage in 0..thing.stages() {
                c.ask(&format!("{thing:?} {stage}"), |l, o| l.nature(&NatureInfo::Drawn(thing, stage), Moment::default(), o));
            }
        }
        for direction in Direction::ALL {
            let clothes = folk::Beast::ALL.map(|b| Some(Clothes::Beast(b)));
            for (person, clothes) in clothes.map(|c| (Person::Donkey, c)).into_iter().chain([(Person::Worker(Job::Helper), None), (Person::Worker(Job::Scout), None), (Person::Boat, None)]) {
                for cycle in [0.0, 0.3, 0.6, 0.95, 1.4] {
                    let pose = Pose::Walk { cycle };
                    let mut info = SettlerInfo { person, nation: Nation::Romans, carrying: None, direction, pose, armored: false, clothes, load: None };
                    let what = format!("{who:?} {person:?} {clothes:?} {direction:?}");
                    let empty = c.ask(&what, |l, o| l.settler(&info, Moment::default(), o)).list.len();
                    info.load = Ware::of_widelands("marble");
                    let full = c.ask(&what, |l, o| l.settler(&info, Moment::default(), o)).list.len();
                    assert!(full > empty, "{what}: the ware is to be seen");
                }
            }
        }
    }
}

fn people(tribe: Tribe) {
    let Some(look) = open(Landscape::Greenland, tribe) else { return };
    let mut c = Check::new(look);
    let mut persons = vec![Person::Carrier { fat: false }, Person::Donkey, Person::Boat];
    persons.extend(Job::ALL.map(Person::Worker));
    for person in persons {
        for direction in Direction::ALL {
            let goods = Good::ALL.into_iter().map(Some).chain([None]);
            for carrying in goods {
                let pose = Pose::Walk { cycle: 0.4 };
                let info = SettlerInfo { person, nation: Nation::Vikings, carrying, direction, pose, armored: false, clothes: None, load: None };
                let what = format!("{tribe:?} {info:?}");
                c.ask(&what, |l, o| l.settler(&info, Moment::default(), o));
            }
        }
    }
    for good in Good::ALL {
        for place in [GoodPlace::Ground, GoodPlace::Icon] {
            c.ask(&format!("{good:?}"), |l, o| l.good(good, place, o));
        }
    }
    for direction in Direction::ALL {
        let ship = ShipInfo { nation: Nation::Romans, direction, sailing: true, loaded: true, expedition: true };
        c.ask("ship", |l, o| l.ship(&ship, Moment::default(), o));
    }
    c.ask("ship site", |l, o| l.ship_site(50, o));
}

/// Whoever builds stays where he is when he begins to hammer: the view says where that is.
#[test]
fn a_builder_does_not_jump() {
    for tribe in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan] {
        let Some(look) = open(Landscape::Greenland, tribe) else { return };
        let mut c = Check::new(look);
        let mut feet = |direction, pose| {
            let info = SettlerInfo {
                person: Person::Worker(Job::Builder),
                nation: Nation::Romans,
                carrying: None,
                direction,
                pose,
                armored: false,
                clothes: None,
                load: None,
            };
            let parts = c.ask(&format!("{info:?}"), |l, o| l.settler(&info, Moment::default(), o));
            let part = parts.list.iter().find(|p| !p.shadow).unwrap();
            let [left, _, right, below] = picture::body(&c.look.image(part.picture).unwrap()).unwrap().map(|v| v as f32 * part.scale);
            [part.at[0] + (left + right) / 2.0, part.at[1] + below]
        };
        let stands = feet(Direction::East, Pose::Stand);
        for side in [-1, 0, 1] {
            for done in (0..1400).step_by(100) {
                let there = feet(Direction::East, Pose::Work(Work::Build { side }, Progress::new(done, 1400)));
                let far = [0, 1].map(|i| (there[i] - stands[i]).abs());
                assert!(far[0] < 10.0 && far[1] < 6.0, "{side} {done}: {stands:?} {there:?}");
            }
        }
    }
}

#[test]
fn romans_and_vikings() {
    people(Tribe::Roman);
    people(Tribe::Viking);
}

#[test]
fn mayans_and_trojans() {
    people(Tribe::Mayan);
    people(Tribe::Trojan);
}

#[test]
fn dark_people() {
    people(Tribe::Dark);
}

#[test]
fn nature_and_ground() {
    for landscape in Landscape::ALL {
        let Some(look) = open(landscape, Tribe::Roman) else { return };
        let mut c = Check::new(look);
        let at = Moment { time: 1234, x: 5, y: 7 };
        for kind in 0..9 {
            for phase in [
                TreePhase::Young { size: 0, growing: None },
                TreePhase::Young { size: 1, growing: Some(Progress::new(1, 2)) },
                TreePhase::Young { size: 2, growing: None },
                TreePhase::Grown,
                TreePhase::Falling(Progress::new(1, 2)),
                TreePhase::Lying,
            ] {
                let tree = NatureInfo::Tree { kind, phase };
                c.ask(&format!("{landscape:?} {tree:?}"), |l, o| l.nature(&tree, at, o));
            }
        }
        // Rocks become smaller and smaller.
        for kind in 0..2 {
            let mut last = 0;
            for size in 0..6 {
                let what = NatureInfo::Granite { kind, size };
                let parts = c.ask("granite", |l, o| l.nature(&what, at, o));
                let id = parts.list.iter().find(|p| !p.shadow).unwrap().picture;
                let image = c.look.image(id).unwrap();
                let seen = image.rgba.chunks(4).filter(|p| p[3] > 0).count();
                assert!(seen > last, "size {size} of granite {kind}: {seen} pixels after {last}");
                last = seen;
            }
        }
        for size in 0..4 {
            let what = NatureInfo::Grain { kind: size % 2, size, growing: Some(Progress::new(1, 3)) };
            c.ask("grain", |l, o| l.nature(&what, at, o));
        }
        for what in [Resource::Iron, Resource::Gold, Resource::Coal, Resource::Granite, Resource::Water] {
            for amount in [0, 1, 4, 7, 255] {
                let sign = NatureInfo::Sign { found: Some((what, amount)), fading: None };
                c.ask("sign", |l, o| l.nature(&sign, at, o));
            }
        }
        c.ask("fire", |l, o| l.fire(&FireInfo { large: true, progress: Progress::new(1, 9) }, at, o));

        let ground = c.look.ground().expect("a ground");
        let GroundPixels::Rgba(steps) = &ground.pixels else { panic!("not in colours") };
        assert!(steps.iter().all(|s| s.len() as u32 == ground.width * ground.height * 4));
        let inside = |a: &Area| {
            a.x >= 0.0
                && a.y >= 0.0
                && a.x + a.width <= ground.width as f32
                && a.y + a.height <= ground.height as f32
        };
        assert!(ground.roads.iter().all(inside));
        for t in landscape.terrains() {
            let found = ground.terrains.iter().find(|g| g.terrain == t.id).expect("every terrain");
            let Mapping::Repeat { area, .. } = &found.mapping else { panic!("not repeated") };
            assert!(inside(area) && found.edge.as_ref().is_some_and(inside));
        }
    }
}
