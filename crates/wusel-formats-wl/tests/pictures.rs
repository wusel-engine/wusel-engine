// SPDX-License-Identifier: GPL-3.0-or-later

//! Sprite sheets made for the test, and the original pictures as far as they
//! are there: `WUSEL_DATA_WL` with the files of at least one tribe.

use std::collections::BTreeMap;
use std::path::PathBuf;

use wusel_formats_wl::model::{Animation, Frames, Tribe};
use wusel_formats_wl::sheet::{Picture, Scale, pictures, scales, sprites};
use wusel_formats_wl::{Data, Error, Files, Options, load};

fn png(width: u32, height: u32, color: png::ColorType, pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
    writer.finish().unwrap();
    out
}

fn animation(frames: Frames) -> Animation {
    Animation {
        name: "walk".into(),
        file: "a/walk".into(),
        hotspot: (1, 2),
        frame_time: 100,
        frames,
        representative_frame: 0,
        play_once: false,
        sound: None,
    }
}

fn mount(files: &[(&str, Vec<u8>)]) -> Files {
    let files = files
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.clone()));
    let mut out = Files::new();
    out.mount_memory("a", files.collect::<BTreeMap<_, _>>())
        .unwrap();
    out
}

#[test]
fn sheet_with_mask() {
    // Three frames of 2 × 1 pixels in two columns: 4 × 2 pixels, the last
    // frame unused.
    let gray: Vec<u8> = (0..8).map(|i| i * 20).collect();
    let mask = [0, 255, 0, 0, 0, 0, 0, 0].map(|m| [255, 0, 0, m]).concat();
    let twice: Vec<u8> = vec![7; 8 * 4];
    let files = mount(&[
        ("walk_1.png", png(4, 2, png::ColorType::Grayscale, &gray)),
        ("walk_1_pc.png", png(4, 2, png::ColorType::Rgba, &mask)),
        ("walk_2.png", png(8, 4, png::ColorType::Grayscale, &twice)),
    ]);
    let sheet = animation(Frames::Sheet {
        frames: 3,
        columns: 2,
        rows: 2,
    });
    assert_eq!(scales(&files, &sheet), [Scale::One, Scale::Two]);
    let one = sprites(&files, &sheet, Scale::One).unwrap();
    assert_eq!((one.width, one.height, one.frames.len()), (2, 1, 3));
    assert_eq!(one.frames[1].rgba, [40, 40, 40, 255, 60, 60, 60, 255]);
    assert_eq!(one.frames[2].rgba, [80, 80, 80, 255, 100, 100, 100, 255]);
    assert_eq!(one.masks[0], [0, 255]);
    // The second pixel is wholly the player's.
    let red = one.colored(0, [255, 0, 0]).unwrap();
    assert_eq!(red.rgba, [0, 0, 0, 255, 20, 0, 0, 255]);
    let two = sprites(&files, &sheet, Scale::Two).unwrap();
    assert_eq!((two.width, two.height, two.hotspot), (4, 2, (2.0, 4.0)));
    assert!(two.masks.is_empty());
    assert!(sprites(&files, &sheet, Scale::Four).is_err());

    let wrong = animation(Frames::Sheet {
        frames: 3,
        columns: 3,
        rows: 1,
    });
    assert!(sprites(&files, &wrong, Scale::One).is_err());
    assert_eq!(
        Scale::best(&[Scale::One, Scale::Two], 1.5),
        Some(Scale::Two)
    );
    assert_eq!(
        Scale::best(&[Scale::One, Scale::Two], 3.0),
        Some(Scale::Two)
    );
    assert_eq!(
        Scale::best(&[Scale::One, Scale::Two], 0.7),
        Some(Scale::One)
    );
}

#[test]
fn numbered_files() {
    let pixel = |g: u8| png(1, 1, png::ColorType::GrayscaleAlpha, &[g, 9]);
    let files = mount(&[
        ("walk_00.png", pixel(1)),
        ("walk_01.png", pixel(2)),
        ("walk_03.png", pixel(4)),
    ]);
    let walk = animation(Frames::Files);
    // Up to the gap; without a number for the scale.
    assert_eq!(
        pictures(&files, &walk, Scale::One),
        ["a/walk_00.png", "a/walk_01.png"]
    );
    let read = sprites(&files, &walk, Scale::One).unwrap();
    assert_eq!(read.frames[1].rgba, [2, 2, 2, 9]);
    assert_eq!((walk.frame_at(250, 2), walk.frame_at(99, 2)), (0, 0));
    let once = Animation {
        play_once: true,
        ..walk
    };
    assert_eq!(once.frame_at(250, 2), 1);
}

#[test]
fn damaged_pictures() {
    let good = png(4, 2, png::ColorType::Rgb, &[100; 24]);
    assert_eq!(Picture::decode(&good).unwrap().rgba.len(), 32);
    for at in 0..good.len() {
        for change in [0, 0xff, 0x80] {
            let mut bad = good.clone();
            bad[at] = change;
            let _ = Picture::decode(&bad);
        }
        assert!(Picture::decode(&good[..at.min(good.len() - 20)]).is_err());
    }
}

fn root() -> Option<PathBuf> {
    let root = std::env::var_os("WUSEL_DATA_WL").map(PathBuf::from);
    if root.is_none() {
        eprintln!("skipped: WUSEL_DATA_WL is not set");
    }
    root
}

/// All animations of what a tribe uses, with the name of the owner.
fn of_tribe<'a>(data: &'a Data, tribe: &'a Tribe) -> Vec<(&'a str, &'a Animation)> {
    let mut objects = Vec::new();
    for ware in tribe.wares.iter().flatten() {
        objects.push(&data.wares[ware.ware.index()].object);
    }
    for worker in tribe.workers.iter().flatten() {
        objects.push(&data.workers[worker.worker.index()].object);
    }
    objects.extend(
        tribe
            .buildings
            .iter()
            .map(|b| &data.buildings[b.0.index()].object),
    );
    objects.extend(
        tribe
            .immovables
            .iter()
            .map(|i| &data.immovables[i.0.index()].object),
    );
    objects.push(&data.ships[tribe.ship.index()].object);
    let own = tribe.animations.iter().map(|a| (&*tribe.name, a));
    let all = objects
        .into_iter()
        .flat_map(|o| o.animations.iter().map(|a| (&*o.name, a)));
    own.chain(all).collect()
}

#[test]
fn original_pictures() {
    let Some(root) = root() else {
        return;
    };
    let mut files = Files::new();
    files.mount("", &root).unwrap();
    let data = load(&files, &[], &Options::default()).unwrap();
    let mut tested = 0;
    for tribe in &data.tribes {
        // The carrier stands for all: a package has a tribe's pictures or not.
        let carrier = &data.workers[tribe.carriers[0].index()].object;
        if pictures(&files, carrier.animation("idle").unwrap(), Scale::One).is_empty() {
            eprintln!("skipped: no pictures of the {}", tribe.name);
            continue;
        }
        tested += 1;
        let (mut count, mut frames, mut masked, mut problems) = (0, 0, 0, Vec::new());
        for (owner, animation) in of_tribe(&data, tribe) {
            let found = scales(&files, animation);
            if !found.contains(&Scale::One) {
                problems.push(format!("{owner} {}: no scale 1", animation.name));
            }
            for scale in found {
                match sprites(&files, animation, scale) {
                    Ok(sprites) => {
                        count += 1;
                        frames += sprites.frames.len();
                        masked += usize::from(!sprites.masks.is_empty());
                    }
                    Err(e) => problems.push(format!("{owner} {}: {e}", animation.name)),
                }
            }
        }
        println!(
            "{}: {count} animations, {frames} frames, {masked} with colours",
            tribe.name
        );
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        let mut paths: Vec<&String> = vec![&tribe.icon];
        paths.extend(tribe.roads.normal.iter().chain(&tribe.roads.busy));
        for path in paths {
            Picture::read(&files, path).unwrap();
        }
    }
    println!("{tested} tribes with pictures");
    let world = data.critters.iter().map(|c| &c.object);
    let mut frames = 0;
    for animation in world.flat_map(|o| &o.animations) {
        match sprites(&files, animation, Scale::One) {
            Ok(sprites) => frames += sprites.frames.len(),
            Err(Error::Missing(path)) => eprintln!("skipped: {path}"),
            Err(e) => panic!("{e}"),
        }
    }
    println!("{frames} frames of animals");
    for terrain in &data.terrains {
        for path in &terrain.textures {
            if files.exists(path) {
                let picture = Picture::read(&files, path).unwrap();
                assert_eq!((picture.width, picture.height), (64, 64), "{path}");
            } else {
                eprintln!("skipped: {path}");
            }
        }
    }
}
