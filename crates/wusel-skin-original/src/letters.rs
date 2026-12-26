// SPDX-License-Identifier: GPL-3.0-or-later

//! The letters of the older games are small pictures. Here they become a font (TrueType, in
//! memory) that can be drawn in any size: around their pixels goes a line that cuts the corners.

use std::collections::{BTreeMap, HashMap};

/// One letter: the pixels that are its strokes, line by line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    pub w: u32,
    pub h: u32,
    pub ink: Vec<bool>,
    /// From the point where it is set: to the right, and from the top of the line down.
    pub at: (i32, i32),
    /// How far the next letter is.
    pub step: u32,
}

/// Units per pixel. (A corner is cut in the middle of a side: it has to be even.)
const UNIT: i32 = 64;

type Point = (i32, i32);

/// A letter with something above or below its picture, in the middle of its strokes.
pub fn with_accent(l: &Letter, rows: &[&str], below: bool) -> Letter {
    let more = rows.len() as u32;
    // in the middle of its strokes
    let from = (-l.at.0) + (l.step as i32 - 1 - rows[0].len() as i32) / 2;
    let accent = rows.iter().flat_map(|r| {
        let mut line = vec![false; l.w as usize];
        for (x, b) in r.bytes().enumerate() {
            if let Some(p) = usize::try_from(from + x as i32).ok().and_then(|x| line.get_mut(x)) {
                *p = b == b'#';
            }
        }
        line
    });
    let mut ink: Vec<bool> = accent.collect();
    if below {
        ink.splice(0..0, l.ink.iter().copied());
    } else {
        ink.extend(&l.ink);
    }
    Letter { h: l.h + more, ink, at: (l.at.0, if below { l.at.1 } else { l.at.1 - more as i32 }), ..l.clone() }
}

/// Without the empty rows above and below its strokes.
fn trimmed(l: &Letter) -> Letter {
    let rows: Vec<&[bool]> = l.ink.chunks(l.w.max(1) as usize).collect();
    let inked = |r: &&[bool]| r.contains(&true);
    let (Some(first), Some(last)) = (rows.iter().position(inked), rows.iter().rposition(inked)) else { return l.clone() };
    Letter { h: (last + 1 - first) as u32, ink: rows[first..=last].concat(), at: (l.at.0, l.at.1 + first as i32), ..l.clone() }
}

/// An L with the stroke through it: from below on its left to above on its right.
fn struck(l: &Letter) -> Letter {
    let w = l.w + 1;
    let mut ink = Vec::new();
    for row in l.ink.chunks(l.w.max(1) as usize) {
        ink.push(false);
        ink.extend(row);
    }
    let middle = l.h as i32 / 2;
    let stem = (0..w as i32).find(|x| ink.get((middle * w as i32 + x) as usize) == Some(&true)).unwrap_or(1);
    let end = (stem..w as i32).find(|x| !ink[(middle * w as i32 + x) as usize]).unwrap_or(w as i32);
    for (x, y) in [(stem - 1, middle + 1), (end, middle - 1), (end + 1, middle - 2)] {
        if (0..w as i32).contains(&x) && (0..l.h as i32).contains(&y) {
            ink[(y * w as i32 + x) as usize] = true;
        }
    }
    Letter { w, ink, step: l.step + 1, ..l.clone() }
}

/// The letters of Polish that a font of the games lacks, made of those it has: from another font
/// they would stand out in the middle of a word.
pub fn add_polish(own: &mut BTreeMap<char, Letter>) {
    const MORE: [(&str, &str, &[&str], bool); 3] = [
        ("ĆŃÓŚŹćńóśź", "CNOSZcnosz", &["..#", ".#."], false),
        ("Żż", "Zz", &["##", ".."], false),
        ("ĄĘąę", "AEae", &["...#.", "...##"], true),
    ];
    for (new, of, rows, below) in MORE {
        for (n, o) in new.chars().zip(of.chars()) {
            if let Some(l) = own.get(&o).filter(|_| !own.contains_key(&n)) {
                let made = with_accent(&trimmed(l), rows, below);
                own.insert(n, made);
            }
        }
    }
    for (n, o) in [('Ł', 'L'), ('ł', 'l')] {
        if let Some(l) = own.get(&o).filter(|_| !own.contains_key(&n)) {
            let made = struck(&trimmed(l));
            own.insert(n, made);
        }
    }
}

/// The lines around the strokes, each closed, with the ink on their right. y grows upwards from
/// the lower edge of the picture.
fn outlines(l: &Letter) -> Vec<Vec<Point>> {
    let (w, h) = (l.w as i32, l.h as i32);
    let ink = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && l.ink.get((y * w + x) as usize).copied().unwrap_or(false);
    let half = UNIT / 2;
    let mut next: HashMap<Point, Vec<Point>> = HashMap::new();
    let mut starts = Vec::new();
    // squares between the middles of four pixels
    for y in -1..h {
        for x in -1..w {
            let (a, b, c, d) = (ink(x, y), ink(x + 1, y), ink(x + 1, y + 1), ink(x, y + 1));
            // the middles of its sides, in units, y still downwards
            let (cx, cy) = ((x + 1) * UNIT, (y + 1) * UNIT);
            let (up, right, down, left) = ((cx, cy - half), (cx + half, cy), (cx, cy + half), (cx - half, cy));
            let lines: &[(Point, Point)] = match (a, b, c, d) {
                (true, false, false, false) => &[(up, left)],
                (false, true, false, false) => &[(right, up)],
                (false, false, true, false) => &[(down, right)],
                (false, false, false, true) => &[(left, down)],
                (true, true, false, false) => &[(right, left)],
                (false, true, true, false) => &[(down, up)],
                (false, false, true, true) => &[(left, right)],
                (true, false, false, true) => &[(up, down)],
                (false, true, true, true) => &[(left, up)],
                (true, false, true, true) => &[(up, right)],
                (true, true, false, true) => &[(right, down)],
                (true, true, true, false) => &[(down, left)],
                // strokes that touch at a corner stay one
                (true, false, true, false) => &[(up, right), (down, left)],
                (false, true, false, true) => &[(left, up), (right, down)],
                _ => &[],
            };
            for (from, to) in lines {
                next.entry(*from).or_default().push(*to);
                starts.push(*from);
            }
        }
    }
    let mut out = Vec::new();
    for s in starts {
        let mut line = vec![s];
        let mut at = s;
        while let Some(to) = next.get_mut(&at).and_then(Vec::pop) {
            if to == s {
                break;
            }
            line.push(to);
            at = to;
        }
        if line.len() < 3 {
            continue;
        }
        // (points on a straight line say nothing)
        let n = line.len();
        let turns = |i: usize| {
            let (p, q, r) = (line[(i + n - 1) % n], line[i], line[(i + 1) % n]);
            (q.0 - p.0) * (r.1 - q.1) != (q.1 - p.1) * (r.0 - q.0)
        };
        let kept: Vec<Point> = (0..n).filter(|i| turns(*i)).map(|i| (line[i].0, h * UNIT - line[i].1)).collect();
        if kept.len() > 2 {
            out.push(kept);
        }
    }
    out
}

fn u16s(all: &[i32]) -> Vec<u8> {
    all.iter().flat_map(|v| (*v as u16).to_be_bytes()).collect()
}

fn u32s(all: &[u32]) -> Vec<u8> {
    all.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// A font of them. `line`: pixels from the top of a line to its foot, and below that.
pub fn font(all: &BTreeMap<char, Letter>, line: (u32, u32)) -> Vec<u8> {
    let (over, under) = (line.0 as i32 * UNIT, line.1 as i32 * UNIT);
    let em = over + under;
    let (mut glyf, mut loca, mut hmtx) = (Vec::new(), vec![0u32], Vec::new());
    let nothing = Letter { step: line.0 / 2, ..Letter::default() };
    let mut most = (0, 0);
    for l in std::iter::once(&nothing).chain(all.values()) {
        let foot = over - (l.at.1 + l.h as i32) * UNIT;
        let lines: Vec<Vec<Point>> = outlines(l).into_iter().map(|o| o.into_iter().map(|(x, y)| (x + l.at.0 * UNIT, y + foot)).collect()).collect();
        let points: Vec<Point> = lines.iter().flatten().copied().collect();
        let left = points.iter().map(|p| p.0).min().unwrap_or(0);
        if !points.is_empty() {
            let right = points.iter().map(|p| p.0).max().unwrap_or(0);
            let low = points.iter().map(|p| p.1).min().unwrap_or(0);
            let high = points.iter().map(|p| p.1).max().unwrap_or(0);
            most = (most.0.max(points.len()), most.1.max(lines.len()));
            glyf.extend(u16s(&[lines.len() as i32, left, low, right, high]));
            let mut end = -1;
            for o in &lines {
                end += o.len() as i32;
                glyf.extend(u16s(&[end]));
            }
            glyf.extend(u16s(&[0]));
            // every point is on the line, and all steps are written in full
            glyf.extend(std::iter::repeat_n(1u8, points.len()));
            for of in [|p: &Point| p.0, |p: &Point| p.1] {
                let mut before = 0;
                for p in &points {
                    glyf.extend(u16s(&[of(p) - before]));
                    before = of(p);
                }
            }
            glyf.resize(glyf.len().next_multiple_of(4), 0);
        }
        loca.push(glyf.len() as u32);
        hmtx.extend(u16s(&[l.step as i32 * UNIT, left]));
    }
    let count = all.len() as i32 + 1;
    let head = [
        u32s(&[0x0001_0000, 0x0001_0000, 0, 0x5f0f_3cf5]),
        u16s(&[0, em]),
        vec![0; 16],
        u16s(&[0, -under, em, over, 0, 8, 2, 1, 0]),
    ];
    let hhea = [u32s(&[0x0001_0000]), u16s(&[over, -under, 0, em, 0, 0, em, 1, 0, 0, 0, 0, 0, 0, 0, count])];
    let maxp = [u32s(&[0x0001_0000]), u16s(&[count, most.0 as i32, most.1 as i32, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0])];
    // one group for each letter
    let groups: Vec<u32> = all.keys().zip(1u32..).flat_map(|(c, n)| [*c as u32, *c as u32, n]).collect();
    let cmap = [u16s(&[0, 1, 3, 10]), u32s(&[12]), u16s(&[12, 0]), u32s(&[16 + 4 * groups.len() as u32, 0, all.len() as u32]), u32s(&groups)];
    let tables: [(&[u8; 4], Vec<u8>); 7] = [
        (b"cmap", cmap.concat()),
        (b"glyf", glyf),
        (b"head", head.concat()),
        (b"hhea", hhea.concat()),
        (b"hmtx", hmtx),
        (b"loca", u32s(&loca)),
        (b"maxp", maxp.concat()),
    ];
    let mut out = [u32s(&[0x0001_0000]), u16s(&[tables.len() as i32, 64, 2, tables.len() as i32 * 16 - 64])].concat();
    let mut at = 12 + 16 * tables.len();
    for (name, t) in &tables {
        out.extend(*name);
        out.extend(u32s(&[0, at as u32, t.len() as u32]));
        at += t.len().next_multiple_of(4);
    }
    for (_, t) in tables {
        out.extend(t);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_ui::text::Fonts;

    fn letter(rows: &[&str]) -> Letter {
        let ink = rows.iter().flat_map(|r| r.chars().map(|c| c == '#')).collect();
        Letter { w: rows[0].len() as u32, h: rows.len() as u32, ink, at: (0, 0), step: rows[0].len() as u32 + 1 }
    }

    /// Twice the area of a line, positive if the ink is on the right going up.
    fn area(o: &[Point]) -> i32 {
        (0..o.len()).map(|i| (o[i], o[(i + 1) % o.len()])).map(|(a, b)| b.0 * a.1 - a.0 * b.1).sum()
    }

    #[test]
    fn a_ring_has_a_line_around_it_and_one_around_its_hole() {
        let ring = letter(&["####", "#..#", "#..#", "####"]);
        let mut all = outlines(&ring);
        all.sort_by_key(|o| -area(o));
        assert_eq!(all.len(), 2);
        let square = |n: i32| 2 * n * n * UNIT * UNIT;
        // the corners are cut
        assert_eq!(area(&all[0]), square(4) - 4 * UNIT * UNIT / 4);
        assert!(area(&all[1]) < 0 && -area(&all[1]) <= square(2));
        // a slanted stroke is one
        assert_eq!(outlines(&letter(&["#..", ".#.", "..#"])).len(), 1);
        assert!(outlines(&letter(&["..", ".."])).is_empty());
    }

    #[test]
    fn polish_letters_are_made_of_the_others() {
        let l = letter(&["......", "##....", "##....", "##....", "##....", "######", "......"]);
        let z = letter(&["#####", "...#.", "..#..", "#####"]);
        let mut own = BTreeMap::from([('L', l), ('Z', z.clone()), ('Ó', z)]);
        add_polish(&mut own);
        assert_eq!(own.keys().collect::<String>(), "LZÓŁŹŻ");
        let rows = |c: char| own[&c].ink.chunks(own[&c].w as usize).map(|r| r.iter().map(|b| if *b { '#' } else { '.' }).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(rows('Ł'), [".##.#..", ".###...", ".##....", "###....", ".######"]);
        assert_eq!((own[&'Ł'].at, own[&'Ł'].step), ((0, 1), 8));
        assert_eq!(rows('Ż')[..3], [".##..", ".....", "#####"]);
        assert_eq!((own[&'Ź'].at, own[&'Ź'].h), ((0, -2), 6));
    }

    #[test]
    fn it_is_a_font() {
        let i = letter(&["#", "#", "#", "#", "#"]);
        let o = letter(&["###", "#.#", "#.#", "#.#", "###"]);
        let bytes = font(&BTreeMap::from([('I', i), ('O', o), ('ä', letter(&["#.#", "...", "###"]))]), (6, 2));
        let mut f = Fonts::default();
        f.add("old", bytes);
        assert!(f.has("old") && !f.lacks('O') && !f.lacks('ä') && f.lacks('Z'));
        let n = (0..8).find(|n| f.font(*n).is_some()).expect("a face");
        let letters = f.font(n).unwrap();
        let _ = letters;
    }
}
