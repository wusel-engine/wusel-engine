// SPDX-License-Identifier: GPL-3.0-or-later

//! With the real game's files. `WUSEL_DATA_S2` names the folder of an
//! installation, or several of them separated like in `PATH`; without it these
//! tests do nothing. The last one also needs a graphics card.

use std::path::PathBuf;
use wusel_drawings::{Art, Manner, land};
use wusel_formats_s2::content::{Building, Good, Job, MapPicture, Nation};
use wusel_formats_s2::map::{Layer, Map, Resource};
use wusel_formats_s2::resolve;
use wusel_formats_s2::terrain::Landscape;
use wusel_gpu::{Camera, Gpu};
use wusel_view_s2::demo;
use wusel_view_s2::look::*;
use wusel_view_s2::s2look::S2Look;
use wusel_view_s2::scene::*;
use wusel_view_s2::view::{View, pick_node};

fn roots() -> Vec<PathBuf> {
    let Some(var) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return Vec::new();
    };
    std::env::split_paths(&var).collect()
}

/// The land's brightness computed here is the one stored in the maps.
#[test]
fn light_is_the_one_in_the_maps() {
    for root in roots() {
        let mut nodes = 0;
        for name in ["MISS200", "MISS201", "MISS202", "MISS203"] {
            let map = Map::open(&resolve(&root, &format!("DATA/MAPS/{name}.WLD"))).unwrap();
            let land = Land::from_map(&map).unwrap();
            for y in 0..land.height {
                for x in 0..land.width {
                    let stored = map.at(Layer::Shadows, x, y);
                    assert_eq!(land.light[land.index(x, y)], stored, "{name} at {x}, {y}");
                    nodes += 1;
                }
            }
        }
        eprintln!("light of {nodes} nodes is right");
    }
}

/// Asks a look for everything there is and checks that the pictures exist.
struct Questions {
    look: S2Look,
    pictures: std::collections::HashMap<PictureId, bool>,
    asked: usize,
    missing_shadows: usize,
}

impl Questions {
    /// `nothing`: the original has no picture for this.
    fn ask_for(
        &mut self,
        what: &dyn std::fmt::Debug,
        nothing: bool,
        question: impl Fn(&S2Look, &mut Parts) -> bool,
    ) {
        let mut out = Parts::default();
        assert!(question(&self.look, &mut out), "no answer: {what:?}");
        self.asked += 1;
        for part in &out.list {
            let there = self.pictures.entry(part.picture);
            let there = *there.or_insert_with(|| {
                self.look.image(part.picture).is_some_and(|i| {
                    let size = i.width as usize * i.height as usize * 4;
                    assert_eq!(i.rgba.len(), size, "{what:?}");
                    assert!(i.player.is_none_or(|p| p.len() == size), "{what:?}");
                    true
                })
            });
            // The original has no shadow for some things.
            assert!(there || part.shadow || nothing, "no picture {:?} for {what:?}", part.picture);
            self.missing_shadows += !there as usize;
        }
    }
}

impl Questions {
    fn ask(&mut self, what: &dyn std::fmt::Debug, question: impl Fn(&S2Look, &mut Parts) -> bool) {
        self.ask_for(what, false, question);
    }
}

/// These have no picture of an open door, at least not in every nation.
const NO_DOOR: [Building; 8] = [
    Building::GraniteMine,
    Building::CoalMine,
    Building::IronMine,
    Building::GoldMine,
    Building::LookoutTower,
    Building::Well,
    Building::Shipyard,
    Building::Harbor,
];

/// The pineapple neither grows nor is it ever cut.
const PINEAPPLE: u8 = 5;

const DONE: [u32; 5] = [0, 250, 500, 750, 999];

fn progresses() -> impl Iterator<Item = Progress> + Clone {
    DONE.into_iter().map(|done| Progress::new(done, 1000))
}

fn ask_everything(q: &mut Questions) {
    let at = Moment { time: 12_345, x: 3, y: 4 };
    for nation in Nation::ALL {
        for kind in Building::ALL {
            let new = BuildingInfo::new(kind, nation);
            let half = Stage::Construction { boards: 2, stones: 3, frame: 100, walls: 50 };
            let mut all = vec![
                new,
                BuildingInfo { door_open: true, stopped: true, staffed: true, productivity: 100, ..new },
                BuildingInfo { stage: Stage::Levelling, ..new },
                BuildingInfo { stage: half, ..new },
            ];
            all.extend(progresses().map(|p| BuildingInfo { staffed: true, work: Some(p), ..new }));
            let borders = [
                BorderDistance::Far,
                BorderDistance::Middle,
                BorderDistance::Near,
                BorderDistance::Harbor,
            ];
            all.extend((0..5).map(|soldiers| BuildingInfo {
                soldiers,
                border: Some(borders[soldiers as usize % 4]),
                staffed: true,
                ..new
            }));
            if kind == Building::Harbor {
                let expedition = Some(Expedition { boards: 4, stones: 6, builder: true });
                all.push(BuildingInfo { expedition, ..new });
            }
            if kind == Building::Catapult {
                all.extend(progresses().flat_map(|progress| {
                    [Catapult::Aiming { steps: 3, progress }, Catapult::Returning { steps: -2, progress }]
                        .map(|catapult| BuildingInfo { staffed: true, catapult, ..new })
                }));
            }
            for b in &all {
                let no_door = b.door_open && NO_DOOR.contains(&kind);
                q.ask_for(b, no_door, |l, o| l.building(b, at, o));
            }
        }
        for flag in [FlagKind::Normal, FlagKind::Large, FlagKind::Water] {
            q.ask(&(nation, flag), |l, o| l.flag(flag, nation, at, o));
        }
        q.ask(&nation, |l, o| l.border_stone(nation, o));

        let mut people: Vec<Person> = Job::ALL.into_iter().map(Person::Worker).collect();
        people.extend([true, false].map(|fat| Person::Carrier { fat }));
        people.extend([Person::Donkey, Person::Boat]);
        for direction in Direction::ALL {
            let mut poses = vec![Pose::Stand];
            poses.extend((0..8).map(|i| Pose::Walk { cycle: i as f32 / 8.0 }));
            for person in &people {
                let loads: &[Option<Good>] = match person {
                    Person::Worker(_) => &[None],
                    _ => &[None, Some(Good::Beer), Some(Good::Boards), Some(Good::Gold)],
                };
                for &carrying in loads {
                    for &pose in &poses {
                        let s = SettlerInfo { person: *person, nation, carrying, direction, pose, armored: false, clothes: None, load: None };
                        q.ask(&s, |l, o| l.settler(&s, at, o));
                    }
                }
            }
            for (sailing, loaded, expedition) in
                [(false, false, false), (true, false, true), (true, true, false), (false, true, true)]
            {
                let ship = ShipInfo { nation, direction, sailing, loaded, expedition };
                q.ask(&ship, |l, o| l.ship(&ship, at, o));
            }
        }
        let works = [
            (Job::Woodcutter, Work::Chop),
            (Job::Stonemason, Work::Quarry),
            (Job::Forester, Work::Plant),
            (Job::Farmer, Work::Sow),
            (Job::Farmer, Work::Harvest),
            (Job::Fisher, Work::Fish { caught: true }),
            (Job::Fisher, Work::Fish { caught: false }),
            (Job::Hunter, Work::Shoot),
            (Job::Hunter, Work::Gut),
            (Job::Geologist, Work::Dig),
            (Job::Geologist, Work::Cheer),
            (Job::Planer, Work::Level),
            (Job::Builder, Work::Build { side: 1 }),
            (Job::Shipwright, Work::BuildShip),
        ];
        for progress in progresses() {
            let mut poses: Vec<(Person, Pose)> =
                works.map(|(j, w)| (Person::Worker(j), Pose::Work(w, progress))).into();
            poses.extend((0..8).map(|number| {
                (Person::Carrier { fat: number % 2 == 0 }, Pose::Idle { number, progress })
            }));
            let acts = [Fight::StepApart, Fight::Attack, Fight::Parry(2), Fight::Hit { by: 3 }, Fight::Die];
            for job in [Job::Private, Job::Sergeant, Job::General] {
                poses.extend(acts.into_iter().flat_map(|act| {
                    [true, false].map(|left| (Person::Worker(job), Pose::Fight { left, act, progress }))
                }));
            }
            for (person, pose) in poses {
                let direction = Direction::SouthEast;
                let s = SettlerInfo { person, nation, carrying: None, direction, pose, armored: false, clothes: None, load: None };
                q.ask(&s, |l, o| l.settler(&s, at, o));
            }
        }
    }
    for good in Good::ALL {
        for place in [GoodPlace::Ground, GoodPlace::Icon] {
            q.ask(&(good, place), |l, o| l.good(good, place, o));
        }
    }
    let mut nature = Vec::new();
    for kind in 0..9 {
        nature.push(NatureInfo::Tree { kind, phase: TreePhase::Grown });
        nature.push(NatureInfo::Tree { kind, phase: TreePhase::Lying });
        nature.extend(progresses().map(|p| NatureInfo::Tree { kind, phase: TreePhase::Falling(p) }));
        nature.extend((0..3).map(|size| {
            let phase = TreePhase::Young { size, growing: Some(Progress::new(1, 2)) };
            NatureInfo::Tree { kind, phase }
        }));
    }
    for kind in 0..2 {
        nature.extend((0..6).map(|size| NatureInfo::Granite { kind, size }));
        nature.extend((0..4).map(|size| NatureInfo::Grain { kind, size, growing: None }));
        nature.push(NatureInfo::Skeleton { kind });
    }
    let signs = [
        None,
        Some((Resource::Gold, 7)),
        Some((Resource::Iron, 1)),
        Some((Resource::Coal, 4)),
        Some((Resource::Granite, 4)),
        Some((Resource::Water, 4)),
    ];
    nature.extend(signs.map(|found| NatureInfo::Sign { found, fading: None }));
    let species = [
        Species::PolarBear,
        Species::WhiteRabbit,
        Species::GreyRabbit,
        Species::Fox,
        Species::Stag,
        Species::Deer,
        Species::Duck,
        Species::Sheep,
    ];
    for species in species {
        for direction in Direction::ALL {
            for i in 0..8 {
                let pose = AnimalPose::Walk { cycle: i as f32 / 8.0 };
                nature.push(NatureInfo::Animal { species, direction, pose, fading: None });
            }
            let pose = AnimalPose::Stand;
            nature.push(NatureInfo::Animal { species, direction, pose, fading: None });
        }
    }
    for n in &nature {
        let nothing = matches!(n, NatureInfo::Tree { kind: PINEAPPLE, phase } if *phase != TreePhase::Grown);
        q.ask_for(n, nothing, |l, o| l.nature(n, at, o));
    }
    for progress in progresses() {
        for large in [true, false] {
            let fire = FireInfo { large, progress };
            q.ask(&fire, |l, o| l.fire(&fire, at, o));
        }
        q.ask(&progress, |l, o| l.shot(&ShotInfo::Bursting(progress), o));
    }
    for shadow in [true, false] {
        let flight = Progress::new(1, 2);
        q.ask(&"stone", |l, o| l.shot(&ShotInfo::Flying { shadow, flight }, o));
    }
    for percent in [0, 40, 80, 100] {
        q.ask(&"hull", |l, o| l.ship_site(percent, o));
    }
    let sites = [Site::Flag, Site::Hut, Site::House, Site::Castle, Site::Mine, Site::Harbor];
    let mut marks = vec![MarkInfo::Cursor(None), MarkInfo::Selected, MarkInfo::RoadEnd, MarkInfo::RoadBack];
    marks.extend(sites.map(MarkInfo::Site));
    marks.extend(sites.map(|s| MarkInfo::Cursor(Some(s))));
    marks.extend((-3..=3).map(MarkInfo::RoadNext));
    marks.extend([MarkInfo::Range, MarkInfo::Military, MarkInfo::Target, MarkInfo::Armor]);
    for m in marks {
        q.ask(&m, |l, o| l.mark(m, o));
    }
}

fn every_picture_exists(landscape: Landscape) {
    for root in roots() {
        let look = S2Look::open(&root, landscape).unwrap();
        let ground = look.ground().unwrap();
        for terrain in landscape.terrains() {
            assert!(ground.terrains.iter().any(|t| t.terrain == terrain.id), "{}", terrain.name);
        }
        let mut q =
            Questions { look, pictures: Default::default(), asked: 0, missing_shadows: 0 };
        ask_everything(&mut q);
        eprintln!(
            "{landscape:?}: {} questions, {} pictures, {} times no shadow",
            q.asked,
            q.pictures.len(),
            q.missing_shadows
        );
        assert!(q.missing_shadows * 20 < q.asked);
    }
}

#[test]
fn every_picture_exists_in_greenland() {
    every_picture_exists(Landscape::Greenland);
}

#[test]
fn every_picture_exists_in_the_wasteland() {
    every_picture_exists(Landscape::Wasteland);
}

#[test]
fn every_picture_exists_in_winter() {
    every_picture_exists(Landscape::Winterworld);
}

/// Draws the decorations of all maps' lists too.
#[test]
fn decorations() {
    for root in roots() {
        let mut found = std::collections::BTreeSet::new();
        for name in ["MISS200", "MISS201", "MISS202", "MISS203", "MISS204", "MISS205"] {
            let map = Map::open(&resolve(&root, &format!("DATA/MAPS/{name}.WLD"))).unwrap();
            let look = S2Look::open(&root, map.landscape().unwrap()).unwrap();
            let scene = demo::from_map(&map, 0).unwrap();
            for thing in &scene.things {
                let What::Nature(NatureInfo::Decoration(d), _) = thing.what else { continue };
                let mut out = Parts::default();
                assert!(look.nature(&NatureInfo::Decoration(d), Moment::default(), &mut out));
                for part in out.list.iter().filter(|p| !p.shadow) {
                    assert!(look.image(part.picture).is_some(), "{name}: {d:?}");
                }
                found.insert(number(d));
            }
        }
        eprintln!("{} kinds of decorations", found.len());
        assert!(found.len() > 10);
    }
}

fn number(d: MapPicture) -> String {
    format!("{d:?}")
}

#[test]
fn draws_and_picks() {
    let Ok(gpu) = Gpu::new(None, Gpu::instance(None)) else {
        eprintln!("skipped: no graphics card");
        return;
    };
    for root in roots() {
        let map = Map::open(&resolve(&root, "DATA/MAPS/MISS202.WLD")).unwrap();
        let look = S2Look::open(&root, map.landscape().unwrap()).unwrap();
        let players = std::array::from_fn(|n| look.player(Nation::ALL[n], n));
        let mut scene = demo::from_map(&map, 3000).unwrap();
        // Across the edges of the map.
        demo::settle(&mut scene, players, 120, -10);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut view = View::new(&gpu, format, Looks::new(vec![Box::new(look)])).unwrap();
        let size = (640, 480);

        let is_castle = |t: &Thing| {
            matches!(t.what, What::Building(b) if b.kind == Building::Headquarters && t.player == 0)
        };
        let castle = scene.things.iter().position(is_castle).unwrap();
        let (x, y) = (scene.things[castle].x as i32, scene.things[castle].y as i32);
        for (lap, zoom) in [(0, 1.0), (1, 1.0), (-1, 2.5)] {
            let place = scene.land.place(x + lap * scene.land.width as i32, y);
            let camera = Camera { center: place, zoom };
            let picture = render(&gpu, &mut view, size, &scene, &camera);
            let middle = [size.0 as f32 / 2.0, size.1 as f32 / 2.0];
            // The node is under the house, the house over the node.
            assert_eq!(view.pick([middle[0], middle[1] - 20.0]), Some(castle));
            assert_eq!(pick_node(&scene.land, &camera, size, middle), (x as u16, y as u16));
            assert_eq!(view.pick([5.0, 5.0]).filter(|&t| t == castle), None);
            let black = picture.chunks_exact(4).filter(|p| p[..3] == [0; 3]).count();
            assert!(black * 20 < picture.len() / 4, "{black} black pixels");
            assert!(picture.chunks_exact(4).all(|p| p[3] == 255));
        }

        // Nothing at all is seen of a land that nobody has seen.
        scene.land.fog.fill(Fog::Unseen);
        let camera = Camera { center: scene.land.place(x, y), zoom: 1.0 };
        let picture = render(&gpu, &mut view, size, &scene, &camera);
        assert!(picture.chunks_exact(4).all(|p| p[..3] == picture[..3] && p[1] < 32), "{:?}", &picture[..3]);
        assert_eq!(view.pick([320.0, 220.0]), None);
        eprintln!("drawn with {}", gpu.name);
    }
}

fn render(gpu: &Gpu, view: &mut View, size: (u32, u32), scene: &Scene, camera: &Camera) -> Vec<u8> {
    let extent = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    view.draw(gpu, &texture.create_view(&Default::default()), size, scene, camera);
    // 640 * 4 is a multiple of 256, as copies need it.
    let row = size.0 * 4;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: row as u64 * size.1 as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        extent,
    );
    gpu.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    buffer.slice(..).get_mapped_range().unwrap().to_vec()
}

/// A building of our own among those of the four peoples has pictures for every stage and season;
/// where nobody has drawn it, what stands in for it is shown.
#[test]
fn our_own_buildings_are_drawn() {
    for root in roots() {
        for landscape in [Landscape::Greenland, Landscape::Winterworld] {
            let look = S2Look::open(&root, landscape).unwrap();
            let shown = |info: &BuildingInfo| {
                let mut out = Parts::default();
                assert!(look.building(info, Moment::default(), &mut out));
                let pictures = out.list.iter().map(|p| look.image(p.picture).unwrap());
                pictures.map(|i| (i.width, i.height, i.rgba)).collect::<Vec<_>>()
            };
            let nation = |a: &Art| match a.manner {
                Manner::S2Romans => Some(Nation::Romans),
                Manner::S2Vikings => Some(Nation::Vikings),
                Manner::S2Nubians => Some(Nation::Africans),
                Manner::S2Japanese => Some(Nation::Japanese),
                _ => None,
            };
            let ours = wusel_drawings::all().iter().filter_map(|a| Some((a.kind, nation(a)?)));
            assert_eq!(ours.clone().count(), 4 + 19 + 15 + 19 + 24 + 16);
            let (drawn, mut stood_in) = (ours.clone(), 0);
            for (own, nation) in ours {
                let plain = BuildingInfo::new(Building::Woodcutter, nation);
                let info = BuildingInfo { own: Some(own), ..plain };
                let house = shown(&info);
                assert_eq!(house.len(), 2, "a shadow and a house: {own:?}");
                assert_ne!(house, shown(&plain), "{own:?}");
                assert_eq!(shown(&BuildingInfo { door_open: true, ..info }).len(), 3, "{own:?}");
                // Each soldier has his flag on the mast, see `mast` in `s2look/buildings.rs`.
                let military = matches!(own, Own::Outpost | Own::Barrier | Own::Citadel | Own::HighTower | Own::Sentry);
                let flags = if military { 3 } else { 0 };
                assert_eq!(shown(&BuildingInfo { soldiers: 3, ..info }).len(), 2 + flags, "{own:?}");
                let site = Stage::Construction { boards: 2, stones: 1, frame: 100, walls: 50 };
                // the stone of the site with its shadow, two boards and a stone; frame and walls
                assert_eq!(shown(&BuildingInfo { stage: site, ..info }).len(), 5 + 4, "{own:?}");
                let Door::OnWay { y } = look.door_of(&info) else { panic!("{own:?}") };
                assert!((10.0..20.0).contains(&y), "{own:?}");
                assert_eq!([&info, &plain].map(|i| look.has_own(i)), [true, false]);
                let without = |&n: &Nation| !drawn.clone().any(|d| d == (own, n));
                if let Some(nation) = Nation::ALL.into_iter().find(without) {
                    let others = BuildingInfo { nation, ..info };
                    assert_eq!(shown(&others), shown(&BuildingInfo { own: None, ..others }), "{own:?} {nation:?}");
                    assert!(!look.has_own(&others));
                    stood_in += 1;
                }
            }
            assert!(stood_in > 20);
            // Nobody has drawn it for this game.
            let plain = BuildingInfo::new(Building::Woodcutter, Nation::Romans);
            let hunter = BuildingInfo { own: Some(Own::Hunter), ..plain };
            assert_eq!(shown(&hunter), shown(&plain));
        }
    }
}

/// What we have drawn for the land has a picture and a shadow in every size, each another one.
#[test]
fn our_own_plants_are_drawn() {
    let Some(root) = roots().into_iter().next() else { return };
    let look = S2Look::open(&root, Landscape::Greenland).unwrap();
    let mut seen = std::collections::HashSet::new();
    for (thing, stage) in land::Thing::ALL.into_iter().flat_map(|t| (0..t.stages()).map(move |stage| (t, stage))) {
        let mut out = Parts::default();
        assert!(look.nature(&NatureInfo::Drawn(thing, stage), Moment::default(), &mut out));
        assert_eq!(out.list.iter().map(|p| p.shadow).collect::<Vec<_>>(), [true, false], "{thing:?} {stage}");
        for part in &out.list {
            assert!(look.image(part.picture).is_some_and(|i| i.width > 0), "{thing:?} {stage}");
        }
        assert!(seen.insert(look.image(out.list[1].picture).unwrap().rgba), "{thing:?} {stage}");
    }
    assert!(seen.len() > 50);
}
