// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests with the files of a real installation, named by `WUSEL_DATA_S3`.
//! Without that variable they do nothing; those that draw also need a graphics
//! card (or a program that acts as one).

use std::path::{Path, PathBuf};
use wusel_formats_s3::{
    DATA_VARIABLE,
    contents::{self, Action, Building, Direction, Good, Landscape, People, Settler},
    map::MapFile,
};
use wusel_gpu::{Camera, Gpu};
use wusel_view_s3::{
    SceneData, Thing, View, from_map, grid,
    look::{
        BuildingInfo, Look, Looks, Moment, NatureInfo, Own, Parts, SettlerInfo, Stage, TREE_KINDS,
        TreePhase, manner,
    },
    look_at, minimap,
    s3look::S3Look,
    scene::{BuildingView, Land, NatureView, PlayerView, SettlerView},
};

const SIZE: (u32, u32) = (640, 480);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const PEOPLES: [People; 4] = [People::Roman, People::Egyptian, People::Asian, People::Amazon];

fn data() -> Option<PathBuf> {
    let folder = std::env::var_os(DATA_VARIABLE).map(PathBuf::from).filter(|f| f.is_dir());
    if folder.is_none() {
        eprintln!("skipped: {DATA_VARIABLE} does not name a folder");
    }
    folder
}

struct Setup {
    gpu: Gpu,
    view: View,
}

fn setup() -> Option<Setup> {
    let look = S3Look::open(&data()?).expect("the graphics can be read");
    let gpu = match Gpu::new(None, Gpu::instance(None)) {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("skipped: no graphics card ({e})");
            return None;
        }
    };
    let looks = Looks::new(vec![Box::new(look)]);
    let view = View::new(&gpu.device, &gpu.queue, FORMAT, looks).unwrap();
    Some(Setup { gpu, view })
}

impl Setup {
    fn prepare(&mut self, scene: &SceneData, camera: Camera) {
        self.view.prepare(&self.gpu.device, &self.gpu.queue, scene, camera, SIZE);
    }

    /// Draws what was prepared; red, green, blue and alpha per pixel.
    fn pixels(&self, name: &str) -> Vec<u8> {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
        let Gpu { device, queue, .. } = &self.gpu;
        wusel_gpu::shot::render_to_png(&self.gpu, FORMAT, SIZE, &path, |target, _, _| {
            let mut encoder = device.create_command_encoder(&Default::default());
            let attachment = wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            };
            self.view.draw(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(attachment)],
                ..Default::default()
            }));
            queue.submit([encoder.finish()]);
        })
        .unwrap();
        let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        let mut png = png::Decoder::new(file).read_info().unwrap();
        let mut pixels = vec![0; png.output_buffer_size()];
        png.next_frame(&mut pixels).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(pixels.len(), (SIZE.0 * SIZE.1 * 4) as usize);
        pixels
    }
}

fn meadow() -> SceneData {
    SceneData {
        land: Land::new(100, 100),
        players: (0..4).map(|p| PlayerView::new(p, People::Roman)).collect(),
        ..SceneData::default()
    }
}

/// All maps of the installation.
fn maps(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            maps(&path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) {
            out.push(path);
        }
    }
}

#[test]
fn everything_has_pictures() {
    let Some(data) = data() else { return };
    let look = S3Look::open(&data).unwrap();
    let mut parts = Parts::default();
    let mut missing = Vec::new();
    let mut check = |name: String, answered: bool, parts: &mut Parts| {
        let drawn = parts.list.iter().any(|p| look.image(p.picture).is_some());
        if !answered || !drawn {
            missing.push(name);
        }
        parts.clear();
    };
    let at = Moment { time: 12345, x: 7, y: 9 };
    for people in PEOPLES {
        for &kind in Building::ALL {
            if contents::building(people, kind).is_none() {
                continue;
            }
            let ok = look.building(&BuildingInfo::new(kind, people), at, &mut parts);
            check(format!("{people:?} {kind:?}"), ok, &mut parts);
            assert!(look.places(kind, people).is_some(), "{people:?} {kind:?}");
        }
        for &kind in Settler::ALL {
            // ships are not settlers
            if matches!(kind, Settler::Ferry | Settler::CargoShip) {
                continue;
            }
            for &direction in Direction::ALL {
                for action in [Action::NoAction, Action::Walking] {
                    let good = Good::NoMaterial;
                    let what =
                        SettlerInfo { kind, people, action, direction, good, progress: 0.99 };
                    let ok = look.settler(&what, &mut parts);
                    check(format!("{people:?} {kind:?} {direction:?}"), ok, &mut parts);
                }
            }
        }
    }
    for good in from_map::goods() {
        for count in 1..=8 {
            let ok = look.stack(good, count, &mut parts);
            check(format!("{count} {good:?}"), ok, &mut parts);
        }
    }
    for kind in 0..TREE_KINDS {
        let what = NatureInfo::Tree { kind, phase: TreePhase::Grown };
        let ok = look.nature(&what, at, &mut parts);
        check(format!("tree {kind}"), ok, &mut parts);
    }
    for object in 0..=255 {
        if let Some(what) = from_map::nature(object) {
            let ok = look.nature(&what, at, &mut parts);
            check(format!("object {object}"), ok, &mut parts);
        }
    }
    assert!(missing.is_empty(), "{} without a picture: {missing:?}", missing.len());
}

#[test]
fn all_maps_become_scenes() {
    let Some(data) = data() else { return };
    let mut files = Vec::new();
    maps(&data, &mut files);
    let mut count = 0;
    for file in &files {
        // what cannot be read is a matter of the reader's own tests
        let Ok(map) = MapFile::open(file) else { continue };
        let Ok(scene) = from_map::scene(&map) else { continue };
        assert!(scene.land.is_valid(), "{}", file.display());
        let small = minimap::draw(&scene, minimap::Options::default(), 150, 100);
        let colored = small.rgba.chunks(4).filter(|p| p[3] != 0 && p[..3] != [0; 3]).count();
        assert!(colored > 5000, "{}: only {colored} pixels", file.display());
        count += 1;
    }
    println!("{count} of {} maps", files.len());
    assert!(count > 0);
}

#[test]
fn finds_things_under_the_pointer() {
    let Some(mut setup) = setup() else { return };
    let mut scene = meadow();
    scene.buildings = vec![BuildingView::new(7, 50, 50, Building::Castle, People::Roman, 0)];
    scene.settlers = vec![
        SettlerView::new(8, 58, 62, Settler::Bearer, People::Roman, 0),
        SettlerView::new(9, 30, 40, Settler::Miner, People::Roman, 1),
    ];
    setup.prepare(&scene, look_at(&scene, 50, 50, 1.5));
    let view = &setup.view;
    let place = |x, y, up| {
        let [sx, sy] = scene.land.heights().place(x, y);
        view.to_screen([sx, sy - up])
    };
    assert_eq!(view.building_at(place(50, 50, 20.0)), Some(7));
    assert_eq!(view.building_at(place(50, 80, 0.0)), None);
    assert_eq!(view.settler_at(place(58, 62, 10.0)), Some(8));
    assert_eq!(view.settler_at(place(50, 50, 20.0)), None);
    assert_eq!(view.thing_at(place(58, 62, 10.0), |_| true), Some(Thing::Settler(8)));
    assert_eq!(view.point_at(&scene, place(41, 57, 0.0)), Some((41, 57)));
    let all = view.settlers_in(&scene, [0.0; 2], [SIZE.0 as f32, SIZE.1 as f32]);
    assert_eq!(all, [8]); // the other one is outside the picture
}

#[test]
fn draws_land_fog_and_things() {
    let Some(mut setup) = setup() else { return };
    let mut scene = meadow();
    let camera = look_at(&scene, 50, 50, 1.0);
    setup.prepare(&scene, camera);
    let empty = setup.pixels("empty");
    let green = empty.chunks(4).filter(|p| p[1] > p[2] + 20).count();
    assert!(green > empty.len() / 4 * 9 / 10, "{green} pixels are green");
    let first = setup.view.statistics();
    assert!(first.chunks > 0 && first.sprites == 0);

    // the same land again: no new triangles, and the same picture
    setup.prepare(&scene, camera);
    assert_eq!(setup.view.statistics(), first);
    assert!(setup.pixels("again") == empty);

    // a change of single points must look like a land that was so from the start
    scene.land.landscape[50 * 100 + 50] = Landscape::Road;
    scene.land.heights[52 * 100 + 50] = 6;
    setup.prepare(&scene, camera);
    let changed = setup.pixels("changed");
    assert!(changed != empty);
    let mut fresh = self::setup().unwrap();
    fresh.prepare(&scene, camera);
    assert!(fresh.pixels("fresh") == changed);

    // a tree changes the picture, a hidden one does not
    scene.nature = vec![NatureView {
        x: 50,
        y: 55,
        what: NatureInfo::Tree { kind: 0, phase: TreePhase::Grown },
    }];
    setup.prepare(&scene, camera);
    assert!(setup.view.statistics().sprites > 0);
    assert!(setup.pixels("tree") != changed);
    scene.land.fog = vec![0; 100 * 100];
    setup.prepare(&scene, camera);
    assert!(setup.pixels("fog").chunks(4).all(|p| p[..3] == [0; 3]));
}

/// A ground that stays looks like one that is drawn anew for each picture, wherever the view goes
/// and whatever changes.
#[test]
fn a_ground_that_stays() {
    let (Some(mut still), Some(mut plain)) = (setup(), setup()) else { return };
    still.view.still = true;
    let mut scene = meadow();
    let look = |scene: &SceneData, dx: f32, dy: f32, zoom: f32| {
        let at = look_at(scene, 50, 50, zoom);
        Camera { center: [at.center[0] + dx, at.center[1] + dy], ..at }
    };
    let steps: [(f32, f32, f32, fn(&mut Land)); 9] = [
        (0.0, 0.0, 1.0, |_| ()),
        (13.0, 0.0, 1.0, |_| ()),
        (13.0, -31.0, 1.0, |l| l.landscape[50 * 100 + 50] = Landscape::Road),
        (-20.4, 7.3, 1.0, |l| l.heights[52 * 100 + 50] = 30),
        // lower again: what was behind it is seen
        (-20.4, 7.3, 1.0, |l| l.heights[52 * 100 + 50] = 2),
        (-20.4, 7.3, 1.0, |l| l.fog = (0..100 * 100).map(|i| if i % 100 < 45 { 40 } else { 100 }).collect()),
        // beyond the edge of the map, far away and back
        (-900.0, -300.0, 1.0, |_| ()),
        (0.0, 0.0, 0.5, |_| ()),
        (3.0, 5.0, 2.0, |l| l.landscape[51 * 100 + 50] = Landscape::Water6),
    ];
    for (i, (dx, dy, zoom, change)) in steps.into_iter().enumerate() {
        change(&mut scene.land);
        let camera = look(&scene, dx, dy, zoom);
        let [a, b] = [&mut still, &mut plain].map(|s| {
            s.prepare(&scene, camera);
            s.pixels(&format!("stays-{i}-{}", s.view.still))
        });
        // (rounding may take the texture's next dot at an edge of a triangle)
        let other = a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count();
        assert!(other < a.len() / 4 / 200, "step {i}: {other} pixels are different");
    }
}

/// A smoothed ground is the one of the original, enlarged: each pixel lies between the four around
/// it there. No line of another colour comes between the triangles.
#[test]
fn a_smooth_ground_has_no_lines() {
    let Some(mut setup) = setup() else { return };
    let mut scene = meadow();
    for (i, what) in [Landscape::Sand, Landscape::Road, Landscape::Mountainborderouter, Landscape::Sand].into_iter().enumerate() {
        scene.land.landscape[(46 + i * 2) * 100 + 46 + i * 3] = what;
    }
    let at = look_at(&scene, 50, 50, 1.0);
    setup.prepare(&scene, at);
    let plain = setup.pixels("own-size");
    setup.view.soft = true;
    setup.prepare(&scene, Camera { zoom: 2.0, ..at });
    let smooth = setup.pixels("enlarged");
    let (width, height) = (SIZE.0 as usize, SIZE.1 as usize);
    let mut beyond = 0;
    for y in 0..height {
        for x in 0..width {
            // (the pixels of the original left and right of it, above and below)
            let (px, py) = (width / 4 + (x + 1) / 2 - 1, height / 4 + (y + 1) / 2 - 1);
            beyond += usize::from((0..3).any(|c| {
                let around = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| plain[((py + dy) * width + px + dx) * 4 + c]);
                let (low, high) = (around.iter().min().unwrap(), around.iter().max().unwrap());
                !(low.saturating_sub(2)..=high.saturating_add(2)).contains(&smooth[(y * width + x) * 4 + c])
            }));
        }
    }
    // (rounding may take the texture's next dot)
    assert!(beyond < width * height / 50, "{beyond} pixels have another colour");

    // what changes is seen, and a picture that is not smoothed is as before
    scene.land.landscape[50 * 100 + 50] = Landscape::Water1;
    setup.prepare(&scene, Camera { zoom: 2.0, ..at });
    assert!(setup.pixels("enlarged-changed") != smooth);
    scene.land.landscape[50 * 100 + 50] = Landscape::Grass;
    setup.view.soft = false;
    setup.prepare(&scene, at);
    assert!(setup.pixels("own-size-again") == plain);
}

#[test]
fn far_away_and_beside_the_map() {
    let Some(mut setup) = setup() else { return };
    let scene = meadow();
    for zoom in [0.125, 0.5, 8.0, 0.0, f32::NAN] {
        setup.prepare(&scene, look_at(&scene, 50, 50, zoom));
    }
    setup.prepare(&scene, Camera { center: grid::to_land(5000.0, 5000.0, 0.0), zoom: 1.0 });
    assert_eq!(setup.view.statistics().chunks, 0);
    setup.prepare(&SceneData::default(), Camera { center: [0.0; 2], zoom: 1.0 });
    assert_eq!(setup.view.statistics().sprites, 0);
}

/// Our own buildings and ornaments stand among each people's buildings, each in its manner; what
/// nobody has drawn is shown by the picture of the building that stands in.
#[test]
fn our_own_buildings_are_drawn() {
    let Some(data) = data() else { return };
    let look = S3Look::open(&data).unwrap();
    let shown = |info: &BuildingInfo| {
        let mut out = Parts::default();
        assert!(look.building(info, Moment::default(), &mut out));
        let pictures = out.list.iter().map(|p| (p.shadow, look.image(p.picture)));
        pictures.map(|(s, i)| (s, i.map(|i| (i.width, i.height, i.rgba)))).collect::<Vec<_>>()
    };
    let mut seen = Vec::new();
    for &people in People::ALL {
        let plain = BuildingInfo::new(Building::Lumberjack, people);
        let ours = wusel_drawings::all().iter().filter(|a| a.manner == manner(people));
        let kinds: Vec<_> = ours.map(|a| a.kind).collect();
        assert!(kinds.contains(&Own::Hunter) && kinds.contains(&Own::Ornament(12)), "{people:?}");
        for kind in kinds {
            let ours = BuildingInfo { own: Some(kind), ..plain };
            let house = shown(&ours);
            let parts: Vec<_> = house.iter().map(|(s, i)| (*s, i.is_some())).collect();
            assert_eq!(parts, [(true, true), (false, true)], "{people:?} {kind:?}");
            assert_ne!(house, shown(&plain));
            assert!(!seen.contains(&house), "{people:?} {kind:?} looks like another");
            seen.push(house);
            let stage = Stage::Construction { frame: 1.0, walls: 0.5 };
            assert_eq!(shown(&BuildingInfo { stage, ..ours }).len(), 4);
            // an ornament (or the stone of a site) belongs to nobody who would hoist a flag on it
            let places = look.places_of(&ours);
            let nobody_enters = kind.is_ornament() || kind == Own::SiteStone;
            assert_eq!(places.is_some_and(|p| p.flag.is_some()), !nobody_enters, "{people:?} {kind:?}");
            assert_ne!(places, look.places(Building::Lumberjack, people));
        }
        let healer = BuildingInfo { own: Some(Own::Healer), ..plain };
        assert_eq!(shown(&healer), shown(&plain));
        assert_eq!(look.places_of(&healer), look.places(Building::Lumberjack, people));
    }
}
