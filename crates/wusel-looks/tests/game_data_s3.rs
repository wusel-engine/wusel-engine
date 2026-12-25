// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks with a real installation of Settlers III, whose folder comes from
//! `WUSEL_DATA_S3`. Without it these tests only say that they were skipped.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use wusel_formats_s1::content::object;
use wusel_formats_s2::content::{Building, Good, Job, MapPicture, Nation};
use wusel_formats_s2::map::Resource;
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::contents::People;
use wusel_looks::equals::building_s3;
use wusel_looks::fitted::{Fitted, Sizes};
use wusel_looks::look::*;
use wusel_looks::picture;
use wusel_looks::s3::{S3Look, Source};
use wusel_looks::s4::place::room;

fn open(landscape: Landscape) -> Option<Arc<Source>> {
    let Some(root) = std::env::var_os("WUSEL_DATA_S3").map(PathBuf::from) else {
        eprintln!("skipped: WUSEL_DATA_S3 is not set");
        return None;
    };
    Some(Source::open(&root, landscape).expect("the installation can be read"))
}

/// Asks the look and checks that every picture it names exists.
struct Check<L> {
    look: L,
    seen: HashSet<PictureId>,
}

impl<L: Look> Check<L> {
    fn new(look: L) -> Self {
        Self { look, seen: HashSet::new() }
    }

    fn ask(&mut self, what: &str, question: impl Fn(&L, &mut Parts) -> bool) -> Parts {
        let mut out = Parts::default();
        assert!(question(&self.look, &mut out), "no answer for {what}");
        assert!(out.list.iter().any(|p| !p.shadow), "{what} is invisible");
        for p in &out.list {
            assert!(p.scale > 0.0 && p.scale <= 1.5 && p.at.iter().all(|v| v.abs() < 250.0), "{what}: {p:?}");
            // Not every thing has a shadow.
            if self.seen.insert(p.picture) && !p.shadow {
                let image = self.look.image(p.picture);
                let image = image.unwrap_or_else(|| panic!("{what}: {:?} has no picture", p.picture));
                assert_eq!(image.rgba.len() as u32, image.width * image.height * 4);
            }
        }
        out
    }
}

#[test]
fn buildings() {
    let Some(source) = open(Landscape::Greenland) else { return };
    for &people in People::ALL {
        let mut c = Check::new(S3Look::new(source.clone(), people));
        let nation = Nation::Romans;
        let mut first: HashMap<PictureId, String> = HashMap::new();
        for kind in Building::every() {
            let what = format!("{people:?} {kind:?}");
            let mut info = BuildingInfo::new(kind, nation);
            // Theirs or one of our own drawings.
            let equal = building_s3(kind, people);
            let name = equal.thing().map(|b| format!("{b:?}")).or(equal.own().map(|b| format!("our {b:?}")));
            let name = name.unwrap_or_else(|| panic!("nothing shows {what}"));
            let house = c.ask(&what, |l, o| l.building(&info, Moment::default(), o));
            let part = house.list.iter().find(|p| !p.shadow).unwrap();
            assert_eq!(*first.entry(part.picture).or_insert(name.clone()), name, "{what} looks like another building");
            let image = c.look.image(part.picture).unwrap();
            let b = picture::body(&image).unwrap().map(|v| v as f32 * part.scale);
            let [width, height, _] = room(kind.size());
            assert!(b[2] - b[0] <= width + 1.0 && b[3] - b[1] <= height + 1.0, "{what} is too large");
            let Door::At([x, y]) = c.look.door(kind, nation) else { panic!("{what} has no door") };
            assert!(x.abs() <= 60.0 && y.abs() <= 40.0, "{what}: door at {x},{y}");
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
            if kind == Building::Catapult {
                info.stage = Stage::Finished;
                let still = c.ask(&what, |l, o| l.building(&info, Moment::default(), o)).list.len();
                for (steps, done) in [(-2, 0), (3, 100), (1, 250), (0, 900)] {
                    let progress = Progress::new(done, 1000);
                    for does in [Catapult::Aiming { steps, progress }, Catapult::Returning { steps, progress }] {
                        info.catapult = does;
                        let turns = c.ask(&what, |l, o| l.building(&info, Moment::default(), o));
                        assert_eq!(turns.list.len(), still, "{what} and its machine");
                    }
                }
            }
        }
    }
}

#[test]
fn people() {
    let Some(source) = open(Landscape::Greenland) else { return };
    let mut persons = vec![Person::Carrier { fat: false }, Person::Donkey, Person::Boat];
    persons.extend(Job::ALL.map(Person::Worker));
    for &people in People::ALL {
        let mut c = Check::new(S3Look::new(source.clone(), people));
        for &person in &persons {
            for direction in Direction::ALL {
                for carrying in Good::ALL.into_iter().map(Some).chain([None]) {
                    let pose = Pose::Walk { cycle: 0.4 };
                    let info =
                        SettlerInfo { person, nation: Nation::Vikings, carrying, direction, pose, armored: false, clothes: None, load: None };
                    let what = format!("{people:?} {info:?}");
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
        for percent in [1, 50, 100] {
            c.ask("ship site", |l, o| l.ship_site(percent, o));
        }
        for kind in [FlagKind::Normal, FlagKind::Large, FlagKind::Water] {
            c.ask("flag", |l, o| l.flag(kind, Nation::Romans, Moment::default(), o));
        }
        c.ask("border", |l, o| l.border_stone(Nation::Romans, o));
    }
}

#[test]
fn nature_and_ground() {
    for landscape in Landscape::ALL {
        let Some(source) = open(landscape) else { return };
        let mut c = Check::new(S3Look::new(source, People::Roman));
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
                let part = parts.list.iter().find(|p| !p.shadow).unwrap();
                let image = c.look.image(part.picture).unwrap();
                let seen = image.rgba.chunks(4).filter(|p| p[3] > 0).count();
                let seen = (seen as f32 * part.scale * part.scale) as usize;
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
        whole(&ground);
        for t in landscape.terrains() {
            assert!(ground.terrains.iter().any(|g| g.terrain == t.id), "{landscape:?} has no {}", t.id);
        }
    }
}

/// Everything the ground speaks of lies in its picture.
fn whole(ground: &Ground) {
    let GroundPixels::Rgba(steps) = &ground.pixels else { panic!("not in colours") };
    assert!(steps.iter().all(|s| s.len() as u32 == ground.width * ground.height * 4));
    let size = [ground.width as f32, ground.height as f32];
    let inside =
        |a: &Area| a.x >= 0.0 && a.y >= 0.0 && a.x + a.width <= size[0] && a.y + a.height <= size[1];
    assert!(ground.roads.iter().all(inside));
    for texture in &ground.terrains {
        let Mapping::Repeat { area, .. } = &texture.mapping else { panic!("not repeated") };
        assert!(inside(area) && texture.edge.as_ref().is_some_and(inside));
    }
}

/// The land of Settlers I has other objects and other numbers for its ground, and all is smaller.
#[test]
fn on_the_land_of_the_first_game() {
    let Some(source) = open(Landscape::Greenland) else { return };
    let large = S3Look::new(source.clone(), People::Roman);
    let mut c = Check::new(Fitted::new(Arc::new(S3Look::new(source, People::Roman)), None, Some(Sizes::FIRST)));
    let widest = |parts: &Parts| parts.list.iter().map(|p| p.scale).fold(0.0, f32::max);
    for kind in [Building::Headquarters, Building::Woodcutter, Building::Farm] {
        let info = BuildingInfo::new(kind, Nation::Romans);
        let mut before = Parts::default();
        assert!(large.building(&info, Moment::default(), &mut before));
        let now = c.ask(&format!("{kind:?}"), |l, o| l.building(&info, Moment::default(), o));
        assert!(widest(&now) < widest(&before), "{kind:?} is not smaller");
    }
    let things = [object::PALM, object::WATER_TREE, object::STUMP, object::CACTUS, object::DEAD_TREE, object::FELLED_PINE];
    for thing in things {
        let what = NatureInfo::Decoration(MapPicture::First(thing as usize));
        c.ask(&format!("object {thing}"), |l, o| l.nature(&what, Moment::default(), o));
    }
    let ground = c.look.ground().expect("a ground");
    whole(&ground);
    let numbers: Vec<u8> = ground.terrains.iter().map(|t| t.terrain).collect();
    assert_eq!(numbers, (0..16).collect::<Vec<u8>>());
}
