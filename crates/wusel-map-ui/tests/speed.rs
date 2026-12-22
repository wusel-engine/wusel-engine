// SPDX-License-Identifier: GPL-3.0-or-later

//! How long a picture takes while somebody paints on a map of 1024 × 1024. Run it alone:
//!
//! `cargo test --release -p wusel-map-ui --test speed -- --ignored --nocapture --test-threads=1`
//!
//! The maps of Settlers II and III are measured too if `WUSEL_DATA_S2` and `WUSEL_DATA_S3` name
//! the folders of the games.

#[allow(dead_code)]
#[path = "../examples/pictures/person.rs"]
mod person;

use person::{FORMAT, Person, data, island, skin};
use std::time::Instant;
use wusel_gpu::gpu::Gpu;
use wusel_input::{
    device::{EventKind, MOUSE, MouseButton},
    key::Key,
};
use wusel_map::doc::{Game, Layer};
use wusel_map_ui::canvas;
use wusel_ui::{node::id, screen::Screen};

const SIDE: u16 = 1024;
/// So much time a picture may take, in milliseconds.
const LIMIT: f64 = 8.0;

fn paint(game: Game, plain: bool, tool: Key, (radius, near): (usize, bool), name: &str) -> f64 {
    let gpu = Gpu::new(None, Gpu::instance(None)).unwrap();
    let screen = Screen::new(1920.0, 1080.0);
    let folder = std::env::temp_dir().join(format!("wusel-map-ui-{}-speed", std::process::id()));
    let root = data(game).filter(|_| !plain);
    let mut p = Person::over(move |d| canvas::open(FORMAT, d, root.as_deref()), skin("toybox", screen), "en", screen, island(game, SIDE), &folder);
    let size = wgpu::Extent3d { width: 1920, height: 1080, depth_or_array_layers: 1 };
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    p.point(960.0, 540.0);
    p.key(tool);
    if tool == Key::Digit1 {
        // not what is there already
        p.click(id("kind:2"));
    }
    for _ in 0..radius {
        p.key(Key::NumpadAdd);
    }
    p.point(960.0, 540.0);
    for _ in 0..if near { 12 } else { 0 } {
        p.wheel(1.0);
    }
    // the first pictures get everything ready
    for _ in 0..30 {
        p.frame();
        p.desk.render(&gpu, &view, (1920, 1080));
    }
    let before = p.desk.doc().clone();
    let mut times = Vec::new();
    p.desk.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down: true });
    // long enough for the small map, which is drawn again after a stroke
    for n in 0..200 {
        let part = n as f32 / 200.0;
        let (x, y) = (700.0 + 900.0 * part, 540.0 + 300.0 * (part * 12.0).sin());
        // a new stroke every second
        if n % 60 == 59 {
            p.desk.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down: false });
        }
        if n % 60 == 0 && n > 0 {
            p.desk.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down: true });
        }
        p.desk.input.devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
        let start = Instant::now();
        p.out.extend(p.desk.frame(1.0 / 60.0, (1920, 1080)));
        let frame = start.elapsed();
        p.desk.render(&gpu, &view, (1920, 1080));
        let all = start.elapsed();
        // the graphics card has its own time
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        times.push((ms(all), ms(frame), ms(start.elapsed())));
    }
    let doc = p.desk.doc();
    let different = [Layer::Ground, Layer::Height, Layer::Object]
        .iter()
        .map(|l| doc.full_layer(*l).iter().zip(before.full_layer(*l).iter()).filter(|(a, b)| a != b).count())
        .max()
        .unwrap();
    assert!(different > 100, "{name}: only {different} places were painted");
    times.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = |part: f64| times[((times.len() - 1) as f64 * part) as usize];
    println!(
        "{name:28} middle {:5.2} ms (tools {:5.2}), 95 of 100 under {:5.2} ms, longest {:5.2} ms; with the graphics card {:5.2} ms, {different} places",
        at(0.5).0,
        at(0.5).1,
        at(0.95).0,
        at(1.0).0,
        at(0.5).2
    );
    _ = std::fs::remove_dir_all(&folder);
    at(0.95).0
}

/// Every tool with a brush 4 and 20 steps larger than the usual one, and the large one with the
/// whole map in sight.
fn tools(game: Game, plain: bool) {
    if !plain && data(game).is_none() {
        return println!("{game:?}: no data, not measured");
    }
    let mut slow = Vec::new();
    for (tool, what) in [(Key::Digit1, "ground"), (Key::Digit2, "hills"), (Key::Digit3, "nature")] {
        for (radius, near) in [(4, true), (20, true), (20, false)] {
            let name = format!("{game:?}{} {what} {radius}{}", if plain { " plain" } else { "" }, if near { "" } else { " far" });
            let t = paint(game, plain, tool, (radius, near), &name);
            if t > LIMIT {
                slow.push(format!("{name}: {t:.2} ms"));
            }
        }
    }
    assert!(slow.is_empty(), "too slow: {slow:?}");
}

#[test]
#[ignore = "measures time: alone, with full optimisation"]
fn plain_rings() {
    tools(Game::S4, true);
}

#[test]
#[ignore = "measures time: alone, with full optimisation"]
fn plain_triangles() {
    tools(Game::S2, true);
}

#[test]
#[ignore = "measures time: alone, with full optimisation"]
fn settlers_2() {
    tools(Game::S2, false);
}

#[test]
#[ignore = "measures time: alone, with full optimisation"]
fn settlers_3() {
    tools(Game::S3, false);
}
