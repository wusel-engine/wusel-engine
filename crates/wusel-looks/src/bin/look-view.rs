// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws the demo settlement of the Settlers II view with the pictures of
//! Settlers IV or III, through the real view.
//!
//! ```text
//! look-view OUT.png X,Y [ZOOM] [WIDTHxHEIGHT] [II|III|IV] [TRIBE] [GROUP] [addons]
//! ```
//!
//! X,Y is the node in the middle, counted from the settlement's corner. TRIBE is
//! that of all four players (`roman`, `viking`, ...; `roman`, `egyptian`, ... of
//! Settlers III), else each has the one that fits. With a group (`Buildings`,
//! `Settlers`, ...) only that one comes from the other game. With `addons` the
//! buildings of the addons stand there, no others. The games' folders come from
//! `WUSEL_DATA`, `WUSEL_DATA_S3` and `WUSEL_DATA_S2`; the map is
//! `WUSEL_MAP` or a small one of the world campaign.

use std::path::Path;
use wusel_formats_s2::content::Nation;
use wusel_formats_s2::map::Map;
use wusel_gpu::{Camera, Gpu};
use wusel_looks::equals::Tribe;
use wusel_looks::look::{Group, Looks};
use wusel_formats_s3::contents::People;
use wusel_looks::s3::S3Look;
use wusel_looks::s4::S4Look;
use wusel_view_s2::s2look::S2Look;
use wusel_view_s2::scene::{Player, Scene};
use wusel_view_s2::{demo, view};

const COLORS: [[u8; 3]; 4] = [[40, 80, 220], [230, 40, 30], [240, 210, 40], [40, 170, 60]];

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn pair<T: std::str::FromStr>(text: &str, by: char) -> Option<[T; 2]> {
    let (a, b) = text.split_once(by)?;
    Some([a.parse().ok()?, b.parse().ok()?])
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, at, more @ ..] = args.as_slice() else {
        return Err("usage: look-view OUT.png X,Y [ZOOM] [WxH] [II|III|IV] [TRIBE] [GROUP] [addons]".into());
    };
    let folder = |name: &str| {
        let list = std::env::var_os(name).unwrap_or_default();
        std::env::split_paths(&list).next().ok_or(format!("{name} is not set"))
    };
    let s2 = folder("WUSEL_DATA_S2")?;
    let at: [f32; 2] = pair(at, ',').ok_or("X,Y are not two numbers")?;
    let (mut zoom, mut size, mut only) = (2.0, [1600, 1000], None);
    let (mut game, mut tribe, mut people) = (4, None, None);
    let mut build: fn(&mut Scene, [Player; 4], i32, i32) = demo::settle;
    for word in more {
        let named = |t: &Tribe| format!("{t:?}").eq_ignore_ascii_case(word);
        let called = |p: &People| p.name().eq_ignore_ascii_case(word);
        if let Ok(z) = word.parse() {
            zoom = z;
        } else if let Some(s) = pair(word, 'x') {
            size = s;
        } else if let Some(g) = ["II", "III", "IV"].iter().position(|g| g == word) {
            game = g + 2;
        } else if Tribe::ALL.iter().any(named) || People::ALL.iter().any(called) {
            tribe = tribe.or(Tribe::ALL.into_iter().find(named));
            people = people.or(People::ALL.iter().copied().find(called));
        } else if let Some(g) = Group::ALL.into_iter().find(|g| format!("{g:?}") == *word) {
            only = Some(g);
        } else if word == "addons" {
            build = demo::addons;
        } else {
            return Err(format!("what is {word}?").into());
        }
    }
    let map = std::env::var("WUSEL_MAP").unwrap_or("DATA/MAPS4/KARTE05.WLD".into());
    let map = Map::open(&wusel_formats_s2::resolve(&s2, &map))?;
    let landscape = map.landscape()?;
    let mut looks = Looks::new(vec![Box::new(S2Look::open(&s2, landscape)?)]);
    match game {
        3 => _ = looks.add(Box::new(S3Look::open(&folder("WUSEL_DATA_S3")?, landscape, people)?)),
        4 => _ = looks.add(Box::new(S4Look::open(&folder("WUSEL_DATA")?, landscape, tribe)?)),
        _ => {}
    }
    for group in Group::ALL.into_iter().filter(|g| game > 2 && only.is_none_or(|o| o == *g)) {
        looks.prefer(group, 1);
    }
    let mut scene = demo::from_map(&map, 41_300)?;
    let corner =
        [(scene.land.width - demo::WIDTH) as i32 / 2, (scene.land.height - demo::HEIGHT) as i32 / 2];
    let players: [Player; 4] =
        std::array::from_fn(|n| Player::new(Nation::ALL[n], COLORS[n]));
    build(&mut scene, players, corner[0], corner[1]);
    let center = [(corner[0] as f32 + at[0]) * 56.0, (corner[1] as f32 + at[1]) * 28.0];
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = view::View::new(&gpu, format, looks)?;
    wusel_gpu::shot::render_to_png(&gpu, format, (size[0], size[1]), Path::new(out), |target, w, h| {
        view.draw(&gpu, target, (w, h), &scene, &Camera { center, zoom });
    })?;
    let (pictures, memory) = view.statistics();
    println!("{out}: {pictures} pictures, atlas of {} MB", memory >> 20);
    Ok(())
}
