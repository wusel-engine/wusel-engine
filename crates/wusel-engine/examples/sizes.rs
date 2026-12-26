// SPDX-License-Identifier: GPL-3.0-or-later

//! How large the buildings and people of each game are on the land of another one, as numbers.
//!
//! ```text
//! sizes [s2|s3|home|s4]      whose land; all of them without a word. home: tribes of IV with their own ground plans on III's
//! sizes picture <tribe of IV, 0 to 3> <people of III, 0 to 4> <picture.png>
//! ```
//!
//! The picture has all buildings of a tribe of Settlers IV, beside each the one of Settlers III that
//! stands for it there, both with a person at the door; what is where comes as text.
//!
//! One line for each building: its name, how much it is enlarged, the same as a share of the people
//! beside it (1: its door fits them as in its own game), and its width and height as a share of the
//! building that it stands for. First come the people: pixels of the land from foot to head, theirs
//! and those of the land's own game. The folders come from `WUSEL_DATA`, `WUSEL_DATA_S3` and
//! `WUSEL_DATA_S2`.

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::Arc;
use wusel_formats_s2::{content as two, terrain::Landscape};
use wusel_formats_s3::contents::{Action, Building, Direction, Good, People, Settler};
use wusel_looks::equals::Tribe;
use wusel_looks::s3_for_s4::{self as same, fit};
use wusel_looks::s4::files::{Files, set};
use wusel_looks::{s3, s4, s4_for_s3};
use wusel_view_s2::look as view2;
use wusel_view_s2::s2look::S2Look;
use wusel_view_s3::look::{self as view3, Look};
use wusel_view_s3::s3look::S3Look;

/// Left, top, right, bottom of all parts, and how much the first one is enlarged.
type Seen = ([f32; 4], f32);

macro_rules! seen {
    ($look:expr, $parts:expr) => {{
        let mut first = None;
        let mut around: Option<[f32; 4]> = None;
        for p in $parts.list.iter().filter(|p| !p.shadow) {
            let Some(image) = $look.image(p.picture) else { continue };
            first.get_or_insert(p.scale);
            let own = image.rgba.chunks_exact(4).map(|p| p[3] > 0);
            let theirs = image.player.iter().flat_map(|p| p.chunks_exact(4).map(|p| p[3] > 0)).chain(std::iter::repeat(false));
            for (i, _) in own.zip(theirs).enumerate().filter(|(_, (a, b))| *a || *b) {
                let (x, y) = ((i as u32 % image.width) as f32, (i as u32 / image.width) as f32);
                let at = |v: f32, axis: usize| (v - image.origin[axis] as f32) * p.scale + p.at[axis];
                let [l, t, r, b] = around.unwrap_or([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
                around = Some([l.min(at(x, 0)), t.min(at(y, 1)), r.max(at(x + 1.0, 0)), b.max(at(y + 1.0, 1))]);
            }
        }
        around.zip(first)
    }};
}

fn house3(look: &dyn Look, kind: Building, people: People) -> Option<Seen> {
    let mut parts = view3::Parts::default();
    look.building(&view3::BuildingInfo::new(kind, people), Default::default(), &mut parts).then_some(())?;
    seen!(look, parts)
}

fn man3(look: &dyn Look, people: People) -> Option<Seen> {
    let (action, direction, good) = (Action::NoAction, Direction::SouthEast, Good::NoMaterial);
    let mut parts = view3::Parts::default();
    look.settler(&view3::SettlerInfo { kind: Settler::Bearer, people, action, direction, good, progress: 0.0 }, &mut parts).then_some(())?;
    seen!(look, parts)
}

fn house2(look: &dyn view2::Look, kind: two::Building) -> Option<Seen> {
    let mut parts = view2::Parts::default();
    look.building(&view2::BuildingInfo::new(kind, two::Nation::Romans), Default::default(), &mut parts).then_some(())?;
    seen!(look, parts)
}

fn man2(look: &dyn view2::Look) -> Option<Seen> {
    let mut parts = view2::Parts::default();
    let who = view2::SettlerInfo {
        person: view2::Person::Carrier { fat: false },
        nation: two::Nation::Romans,
        carrying: None,
        direction: view2::Direction::SouthEast,
        pose: view2::Pose::Stand,
        armored: false,
        clothes: None,
        load: None,
    };
    look.settler(&who, Default::default(), &mut parts).then_some(())?;
    seen!(look, parts)
}

fn size([l, t, r, b]: [f32; 4]) -> [f32; 2] {
    [r - l, b - t]
}

/// `theirs`, `own`: a person of theirs and of the land's own game.
fn people(pair: &str, theirs: Option<Seen>, own: Option<Seen>) -> f32 {
    let height = |s: Option<Seen>| s.map_or(0.0, |s| size(s.0)[1]);
    println!("{pair}\tpeople\t{:.1}\t{:.1}", height(theirs), height(own));
    theirs.map_or(1.0, |s| s.1)
}

fn house(pair: &str, name: &str, man: f32, theirs: Seen, own: Option<Seen>) {
    let ([w, h], [ow, oh]) = (size(theirs.0), own.map_or([f32::NAN; 2], |o| size(o.0)));
    println!("{pair}\t{name}\t{:.3}\t{:.2}\t{:.2}\t{:.2}", theirs.1, theirs.1 / man, w / ow, h / oh);
}

fn folder(name: &str) -> Result<PathBuf> {
    let all = std::env::var_os(name).with_context(|| format!("{name} is not set"))?;
    std::env::split_paths(&all).next().context("no folder")
}

/// A picture in memory.
struct Sheet {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl Sheet {
    fn new(width: usize, height: usize) -> Self {
        Self { width, height, rgba: [84, 104, 46, 255].repeat(width * height) }
    }

    /// The origin of the image goes to `at`.
    fn draw(&mut self, image: &view3::Image, shadow: bool, at: [f32; 2], scale: f32) {
        let from = [0, 1].map(|i| at[i] - image.origin[i] as f32 * scale);
        let to = [from[0] + image.width as f32 * scale, from[1] + image.height as f32 * scale];
        for y in from[1].max(0.0) as usize..(to[1].max(0.0) as usize).min(self.height) {
            for x in from[0].max(0.0) as usize..(to[0].max(0.0) as usize).min(self.width) {
                let [u, v] = [(x, from[0]), (y, from[1])].map(|(at, from)| (at as f32 + 0.5 - from) / scale);
                if u < 0.0 || v < 0.0 || u >= image.width as f32 || v >= image.height as f32 {
                    continue;
                }
                let i = (v as usize * image.width as usize + u as usize) * 4;
                let mut color = [0, 1, 2, 3].map(|c| image.rgba[i + c] as u32);
                if shadow {
                    color = [0, 0, 0, color[3]];
                }
                if let Some(p) = image.player.as_ref().filter(|p| p[i + 3] > 0) {
                    color = [p[i] as u32, 0, 0, 255];
                }
                let to = &mut self.rgba[(y * self.width + x) * 4..][..3];
                for (to, own) in to.iter_mut().zip(color) {
                    *to = ((*to as u32 * (255 - color[3]) + own * color[3]) / 255) as u8;
                }
            }
        }
    }

    fn draw_all(&mut self, look: &dyn Look, parts: &view3::Parts, at: [f32; 2], scale: f32) {
        for p in &parts.list {
            if let Some(image) = look.image(p.picture) {
                self.draw(&image, p.shadow, [at[0] + p.at[0] * scale, at[1] + p.at[1] * scale], p.scale * scale);
            }
        }
    }

    fn write(&self, to: &str) -> Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(to)?);
        let mut encoder = png::Encoder::new(file, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.rgba)?;
        Ok(())
    }
}

/// All buildings of a tribe of IV and those of III on their sites.
fn picture(tribe: usize, who: usize, to: &str) -> Result<()> {
    const CELL: [usize; 2] = [560, 340];
    const COLUMNS: usize = 5;
    let (&tribe, &who) = TRIBES.get(tribe).zip(People::ALL.get(who)).context("no such people")?;
    let look = Arc::new(S3Look::open(&folder("WUSEL_DATA_S3")?)?);
    let source = s4_for_s3::Source::open(&folder("WUSEL_DATA")?, look.clone(), wusel_play_s3::table::ways)?;
    let four = s4_for_s3::S4Look::new(source.clone(), tribe);
    let gfx = &source.files().set(set::BUILDINGS + tribe as u8).context("no pictures")?.gfx;
    let mut plans: Vec<_> = source.files().data.buildings[tribe as usize].iter().collect();
    plans.sort_by_key(|p| p.0);
    let man = |look: &dyn Look| {
        let (action, direction, good) = (Action::NoAction, Direction::SouthEast, Good::NoMaterial);
        let mut parts = view3::Parts::default();
        look.settler(&view3::SettlerInfo { kind: Settler::Bearer, people: who, action, direction, good, progress: 0.0 }, &mut parts);
        parts
    };
    let men = [man(&four), man(&*look)];
    let mut sheet = Sheet::new(CELL[0] * COLUMNS, CELL[1] * plans.len().div_ceil(COLUMNS));
    let mut place = 0;
    for (&id, plan) in plans {
        let id = id as u16;
        let Some(house) = same::building(id, who) else { continue };
        let what = view3::BuildingInfo { own: house.own, ..view3::BuildingInfo::new(house.kind, who) };
        let Some(fit) = fit::fit(&*look, &what, id, plan, gfx) else { continue };
        let Some(layers) = gfx.building_layers(id as usize) else { continue };
        let Some(image) = gfx.layer_frames(layers.start + 1).and_then(|f| gfx.image_for(f.0, 0).ok()) else { continue };
        let (column, row) = (place % COLUMNS, place / COLUMNS);
        place += 1;
        println!("{column}\t{row}\t{id}\t{:?}\t{:?}\t{:.2}", house.kind, house.own, fit.scale);
        let at = |x: usize| [(column * CELL[0] + x) as f32, (row * CELL[1] + 230) as f32];
        let door = [(plan.door.0 as f32 - plan.door.1 as f32 / 2.0) * 24.0, plan.door.1 as f32 * 12.0 + 6.0];
        let beside = |at: [f32; 2]| [at[0] + door[0], at[1] + door[1]];
        let own = view3::Image { width: image.width, height: image.height, origin: [image.left as i32, image.top as i32], rgba: image.rgba.clone(), player: None };
        sheet.draw(&own, false, at(150), if image.half_scale() { 0.5 } else { 1.0 });
        sheet.draw_all(&four, &men[0], beside(at(150)), 1.0 / s4_for_s3::SCALE);
        let mut parts = view3::Parts::default();
        look.building(&what, Default::default(), &mut parts);
        let spot = [at(420)[0] + fit.at[0], at(420)[1] + fit.at[1]];
        sheet.draw_all(&*look, &parts, spot, fit.scale);
        sheet.draw_all(&*look, &men[1], beside(at(420)), fit::SCALE);
    }
    sheet.height = CELL[1] * place.div_ceil(COLUMNS);
    sheet.rgba.truncate(sheet.width * sheet.height * 4);
    sheet.write(to)
}

const TRIBES: [Tribe; 4] = [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan];

/// `home`: with their own ground plans.
fn on_three(home: bool) -> Result<()> {
    let original = Arc::new(S3Look::open(&folder("WUSEL_DATA_S3")?)?);
    let source = s4_for_s3::Source::open(&folder("WUSEL_DATA")?, original.clone(), wusel_play_s3::table::ways)?;
    for tribe in TRIBES {
        let look = s4_for_s3::S4Look::new(source.clone(), tribe);
        let look = if home { look.at_home(wusel_play_s3::table::plan) } else { look };
        for &who in if home { &People::ALL[..1] } else { People::ALL } {
            let pair = format!("{} {tribe:?} for {who:?}", if home { "home" } else { "s3" });
            let man = people(&pair, man3(&look, who), man3(&*original, who));
            for &kind in Building::ALL {
                let own = house3(&*original, kind, who);
                if let Some(theirs) = house3(&look, kind, who).filter(|_| own.is_some()) {
                    house(&pair, &format!("{kind:?}"), man, theirs, own);
                }
            }
        }
    }
    Ok(())
}

fn on_four() -> Result<()> {
    let look = S3Look::open(&folder("WUSEL_DATA_S3")?)?;
    let files = Files::open(&folder("WUSEL_DATA")?)?;
    for tribe in TRIBES {
        let gfx = &files.set(set::BUILDINGS + tribe as u8).context("no pictures")?.gfx;
        let mut plans: Vec<_> = files.data.buildings[tribe as usize].iter().collect();
        plans.sort_by_key(|p| p.0);
        for &who in People::ALL {
            let pair = format!("s4 {who:?} for {tribe:?}");
            people(&pair, man3(&look, who).map(|(b, _)| (b.map(|v| v * fit::SCALE), 1.0)), None);
            for &(id, plan) in &plans {
                let id = *id as u16;
                let Some(house_) = same::building(id, who) else { continue };
                let what = view3::BuildingInfo { own: house_.own, ..view3::BuildingInfo::new(house_.kind, who) };
                let Some(fit) = fit::fit(&look, &what, id, plan, gfx) else { continue };
                let theirs = fit::theirs(&look, &what).map(|b| (b.map(|v| v * fit.scale), fit.scale));
                let name = house_.own.map_or(format!("{:?}", house_.kind), |own| format!("our {own:?}"));
                if let Some(theirs) = theirs {
                    house(&pair, &format!("{name}/{id}"), fit::SCALE, theirs, fit::ours(gfx, id).map(|b| (b, 1.0)));
                }
            }
        }
    }
    Ok(())
}

fn on_two() -> Result<()> {
    let own = S2Look::open(&folder("WUSEL_DATA_S2")?, Landscape::Greenland)?;
    let four = s4::Source::open(&folder("WUSEL_DATA")?, Landscape::Greenland)?;
    let three = s3::Source::open(&folder("WUSEL_DATA_S3")?, Landscape::Greenland).map_err(anyhow::Error::msg)?;
    let four = TRIBES.map(|t| (format!("s2 {t:?} of IV"), Box::new(s4::S4Look::new(four.clone(), t)) as Box<dyn view2::Look>));
    let three = People::ALL.iter().take(4).map(|&p| (format!("s2 {p:?} of III"), Box::new(s3::S3Look::new(three.clone(), p)) as Box<dyn view2::Look>));
    for (pair, look) in four.into_iter().chain(three) {
        let man = people(&pair, man2(&*look), man2(&own));
        for kind in two::Building::every() {
            if let Some(theirs) = house2(&*look, kind) {
                house(&pair, &format!("{kind:?}"), man, theirs, house2(&own, kind));
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if let [word, tribe, who, to] = &words[..]
        && word == "picture"
    {
        return picture(tribe.parse()?, who.parse()?, to);
    }
    let which = words.first();
    let wanted = |name: &str| which.is_none_or(|w| w == name);
    if wanted("s3") {
        on_three(false)?;
    }
    if wanted("home") {
        on_three(true)?;
    }
    if wanted("s4") {
        on_four()?;
    }
    if wanted("s2") {
        on_two()?;
    }
    Ok(())
}
