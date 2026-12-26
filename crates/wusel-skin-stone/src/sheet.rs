// SPDX-License-Identifier: GPL-3.0-or-later

//! The finished pieces of one people: a few pictures, and a table that says
//! where on them each piece lies. Both are made by `art/menu/stone/`.

use std::collections::HashMap;
use wusel_input::draw::Image;
use wusel_ui::{
    draw::Pic,
    files::{Bytes, decode, size},
    geom::Rect,
    node::id,
};

/// What a people brings along.
pub struct Folk {
    pub name: &'static str,
    table: &'static str,
    /// Every plate of the toolkit.
    plates: &'static [u8],
    /// Name and WebP file of what is shown in parts.
    files: &'static [(&'static str, &'static [u8])],
}

macro_rules! folk {
    ($name:literal) => {
        Folk {
            name: $name,
            table: include_str!(concat!("../assets/", $name, ".txt")),
            plates: include_bytes!(concat!("../assets/", $name, "-sheet.webp")),
            files: &[
                ("things", include_bytes!(concat!("../assets/", $name, "-things.webp"))),
                ("crew", include_bytes!(concat!("../assets/", $name, "-crew.webp"))),
                ("gate", include_bytes!(concat!("../assets/", $name, "-gate.webp"))),
                ("hall", include_bytes!(concat!("../assets/", $name, "-hall.webp"))),
                ("painted", include_bytes!(concat!("../assets/", $name, "-painted.webp"))),
                ("room", include_bytes!(concat!("../assets/", $name, "-room.webp"))),
                ("foot", include_bytes!(concat!("../assets/", $name, "-foot.webp"))),
            ],
        }
    };
}

pub const FOLKS: [Folk; 7] = [folk!("roman"), folk!("viking"), folk!("mayan"), folk!("trojan"), folk!("egyptian"), folk!("asian"), folk!("amazon")];

/// Heads of settlers of all peoples, shared.
const MEDALS: (&str, &[u8]) = (include_str!("../assets/medals.txt"), include_bytes!("../assets/roman-medals.webp"));
macro_rules! faces {
    ($($name:literal)*) => { [$((concat!("face.", $name), include_bytes!(concat!("../assets/face-", $name, ".webp")))),*] };
}

/// The same, larger, each in a file of its own: a page shows one to three of them, and all ten
/// together are fourteen megabytes.
const FACES: (&str, [(&str, &[u8]); 10]) =
    (include_str!("../assets/faces.txt"), faces!["roman" "viking" "mayan" "trojan" "roman3" "egyptian" "asian" "amazon" "legion" "smith"]);
/// A valley with a village, for as long as no match runs behind the pages.
pub const LAND: &[u8] = include_bytes!("../assets/land.webp");
/// The street before the building on the first page: `art/menu/stone/street.py`.
pub const STREET: &[u8] = include_bytes!("../assets/street.webp");
const MARKS: (&str, &[u8]) = (include_str!("../assets/marks.txt"), include_bytes!("../assets/marks.webp"));

/// Where a piece lies. All in pixels of its file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub file: Pic,
    /// With its shadow.
    pub at: Rect,
    /// How far the shadow reaches beyond the piece, on all sides.
    pub out: f32,
    /// Of the whole file.
    pub of: (f32, f32),
}

impl Spot {
    /// This part of it (0 to 1 across and down) as a part of the file.
    pub fn part(&self, x: (f32, f32), y: (f32, f32)) -> Rect {
        let (w, h) = self.of;
        let a = &self.at;
        Rect::new((a.x + a.w * x.0) / w, (a.y + a.h * y.0) / h, a.w * (x.1 - x.0) / w, a.h * (y.1 - y.0) / h)
    }
}

/// The table of one people, read.
pub struct Table {
    /// Pixels for one unit.
    pub scale: f32,
    pub spots: HashMap<String, Spot>,
    /// Places on the large pictures, in units: `gate.saved`, `hall.free`.
    pub places: HashMap<String, Rect>,
}

/// The name under which the toolkit knows a large picture.
pub fn file_name(folk: &Folk, file: &str) -> String {
    let shared = matches!(file, "medals" | "land" | "street") || file.starts_with("face.");
    format!("{}.{file}", if shared { "stone" } else { folk.name })
}

impl Table {
    pub fn read(folk: &Folk) -> Table {
        let mut t = Table { scale: 1.0, spots: HashMap::new(), places: HashMap::new() };
        let sizes: HashMap<&str, (f32, f32)> =
            folk.files.iter().chain([&("sheet", folk.plates), &("medals", MEDALS.1)]).chain(&FACES.1).filter_map(|(n, b)| size(b).map(|(w, h)| (*n, (w as f32, h as f32)))).collect();
        for line in folk.table.lines().chain(MEDALS.0.lines().chain(FACES.0.lines()).filter(|l| !l.starts_with("scale"))) {
            let w: Vec<&str> = line.split_whitespace().collect();
            let num = |n: usize| w.get(n).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
            match w[..] {
                [] | ["#", ..] => {}
                ["scale", _] => t.scale = num(1).max(0.1),
                ["-", name, ..] => _ = t.places.insert(name.into(), Rect::new(num(2), num(3), num(4), num(5))),
                [file, name, ..] => {
                    let of = sizes.get(file).copied().unwrap_or((1.0, 1.0));
                    t.spots.insert(name.into(), Spot { file: id(&file_name(folk, file)), at: Rect::new(num(2), num(3), num(4), num(5)), out: num(6), of });
                    if w.len() > 7 {
                        // where this picture lies on the whole, in units
                        t.places.insert(format!("{name}.at"), Rect::new(num(7), num(8), num(4) / t.scale, num(5) / t.scale));
                    }
                }
                _ => {}
            }
        }
        t
    }
}

/// A piece out of a sheet.
fn cut(sheet: &(u32, u32, Vec<u8>), at: Rect) -> Image {
    let (sw, sh, all) = sheet;
    let (x, y) = ((at.x as u32).min(*sw), (at.y as u32).min(*sh));
    let (w, h) = ((at.w as u32).min(sw - x), (at.h as u32).min(sh - y));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for line in y..y + h {
        let from = ((line * sw + x) * 4) as usize;
        rgba.extend_from_slice(&all[from..from + (w * 4) as usize]);
    }
    Image { w, h, rgba }
}

/// How wide the painted field of a switch is: so small that the toolkit keeps
/// it at hand, also where the page does not name it.
pub const SWITCH: u32 = 150;

/// Both ends of a plate with less between them, one going over into the other.
fn narrower(i: &Image, w: u32) -> Image {
    const OVER: u32 = 30;
    if i.w <= w {
        return Image { w: i.w, h: i.h, rgba: i.rgba.clone() };
    }
    let mut rgba = Vec::with_capacity((w * i.h * 4) as usize);
    for y in 0..i.h {
        for x in 0..w {
            let at = |x: u32| ((y * i.w + x) * 4) as usize;
            let (a, b) = (&i.rgba[at(x)..][..4], &i.rgba[at(x + i.w - w)..][..4]);
            let t = (x + OVER / 2).saturating_sub(w / 2).min(OVER);
            rgba.extend((0..4).map(|n| ((a[n] as u32 * (OVER - t) + b[n] as u32 * t) / OVER) as u8));
        }
    }
    Image { w, h: i.h, rgba }
}

/// How high the plate behind signs and short lists is made: over a land there
/// are lists of many lines on it.
pub const STRIP: u32 = 440;

/// A low plate made higher: its rim goes on, and inside is stone from a large
/// one, as light as its own. `edge`: how wide the rim is.
fn higher(i: &Image, wall: &Image, edge: u32, h: u32) -> Image {
    /// Pixels in which one stone goes over into the other.
    const OVER: f32 = 14.0;
    let from = 80;
    if i.h >= h || i.h <= 2 * edge || i.w <= 2 * edge || wall.w < i.w + from || wall.h < h + from {
        return Image { w: i.w, h: i.h, rgba: i.rgba.clone() };
    }
    let own = |x: u32, y: u32| &i.rgba[((y * i.w + x) * 4) as usize..][..4];
    let other = |x: u32, y: u32| &wall.rgba[(((y + from) * wall.w + x + from) * 4) as usize..][..4];
    let mean = |of: &dyn Fn(u32, u32) -> [f32; 3], (w, h): (u32, u32)| {
        let sum = (edge..h - edge).flat_map(|y| (edge..w - edge).map(move |x| (x, y))).map(|(x, y)| of(x, y)).fold([0.0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
        sum.map(|v| v / ((w - 2 * edge) * (h - 2 * edge)) as f32)
    };
    let three = |p: &[u8]| [p[0] as f32, p[1] as f32, p[2] as f32];
    let (a, b) = (mean(&|x, y| three(own(x, y)), (i.w, i.h)), mean(&|x, y| three(other(x, y)), (i.w, h)));
    let by: [f32; 3] = std::array::from_fn(|n| (a[n] / b[n].max(1.0)).clamp(0.7, 1.3));
    let (half, inner) = (i.h / 2, i.h - 2 * edge);
    let mut rgba = Vec::with_capacity((i.w * h * 4) as usize);
    for y in 0..h {
        let line = match y {
            y if y < half => y,
            y if y >= h - half => y + i.h - h,
            // there and back again, so that no joint shows
            y => {
                let n = (y - half) % (2 * inner);
                edge + if n < inner { n } else { 2 * inner - 1 - n }
            }
        };
        for x in 0..i.w {
            let p = own(x, line);
            let deep = x.min(i.w - 1 - x).min(y).min(h - 1 - y);
            let t = (deep.saturating_sub(edge) as f32 / OVER).min(1.0);
            let q = three(other(x, y));
            rgba.extend((0..3).map(|n| (p[n] as f32 * (1.0 - t) + q[n] * by[n] * t).min(255.0) as u8));
            rgba.push(p[3]);
        }
    }
    Image { w: i.w, h, rgba }
}

/// What the theme calls the picture of a plate; there are three rough stones.
pub fn plate_name(piece: &str) -> String {
    let n = ["stone.a", "stone.b", "stone.c"].iter().position(|s| *s == piece);
    n.map_or_else(|| format!("stone:{piece}"), |n| format!("stone:stone.{}", n + 1))
}

/// The plates of this people and the signs, each a picture of its own.
pub fn pictures(folk: &Folk, table: &Table) -> Vec<(String, Image)> {
    let mut out = Vec::new();
    match decode(folk.plates) {
        Ok(all) => {
            let of = id(&file_name(folk, "sheet"));
            out.extend(table.spots.iter().filter(|s| s.1.file == of).map(|(name, s)| (plate_name(name), cut(&all, s.at))));
            if let Some(field) = out.iter().find(|p| p.0 == "stone:tab.kept").map(|p| narrower(&p.1, SWITCH)) {
                out.push(("stone:switch".into(), field));
            }
            let find = |name: &str| out.iter().position(|p| p.0 == name);
            if let (Some(strip), Some(wall), Some(s)) = (find("stone:field"), find("stone:panel"), table.spots.get("field")) {
                let edge = (18.0 * table.scale + s.out).ceil() as u32;
                out[strip].1 = higher(&out[strip].1, &out[wall].1, edge, STRIP);
            }
        }
        Err(e) => eprintln!("the stones of the menu cannot be read: {e}"),
    }
    if let Ok(all) = decode(MARKS.1) {
        for (name, at) in marks() {
            out.push((format!("mark:{name}"), cut(&all, at)));
        }
    }
    out
}

/// The signs and where they lie.
pub fn marks() -> impl Iterator<Item = (&'static str, Rect)> {
    MARKS.0.lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        let name = w.next()?;
        let mut num = || w.next()?.parse::<f32>().ok();
        Some((name, Rect::new(num()?, num()?, num()?, num()?)))
    })
}

/// What the toolkit reads when a page shows it.
pub fn files(folk: &Folk) -> Vec<(String, Bytes)> {
    let shared = [("medals", MEDALS.1), ("land", LAND), ("street", STREET)];
    folk.files.iter().chain(&shared).chain(&FACES.1).map(|(n, b)| (file_name(folk, n), Bytes::Borrowed(*b))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is put together from others when the program starts.
    #[test]
    fn some_plates_are_made_here() {
        for f in &FOLKS {
            let all = pictures(f, &Table::read(f));
            let size = |name: &str| all.iter().find(|p| p.0 == name).map(|p| (p.1.w, p.1.h, p.1.rgba.len() as u32 / 4)).unwrap();
            let (strip, switch) = (size("stone:field"), size("stone:switch"));
            assert_eq!((strip.1, strip.2), (STRIP, strip.0 * STRIP), "{}", f.name);
            assert!(switch.0 == SWITCH && switch.1 <= 160 && switch.2 == switch.0 * switch.1, "{}: {switch:?}", f.name);
        }
    }

    /// Whatever the pages name is there for every people.
    #[test]
    fn nothing_is_missing() {
        for f in &FOLKS {
            let t = Table::read(f);
            assert!(t.scale >= 1.0, "{}", f.name);
            for (name, s) in &t.spots {
                assert!(s.at.right() <= s.of.0 && s.at.bottom() <= s.of.1, "{} {name}: {s:?}", f.name);
            }
            for name in crate::chisel::NEEDED {
                assert!(t.spots.contains_key(name), "{} has no {name}", f.name);
            }
            for name in ["gate.saved", "gate.title", "hall.campaigns", "hall.free", "hall.ranked", "gate.at", "hall.at", "room.at", "foot.at", "painted.free.at"] {
                assert!(t.places.contains_key(name), "{} has no place {name}", f.name);
            }
        }
    }

    /// Everybody has to load them, whatever look they like.
    #[test]
    fn all_of_it_stays_small() {
        let of = |f: &Folk| f.plates.len() + f.files.iter().map(|x| x.1.len()).sum::<usize>();
        for f in &FOLKS {
            println!("{}: {} KB", f.name, of(f) / 1024);
        }
        let all = FOLKS.iter().map(of).sum::<usize>() + MEDALS.1.len() + MARKS.1.len() + LAND.len();
        assert!(all < 8_500_000, "{} KB", all / 1024);
    }
}
