//! Reads the HD graphics of a real installation, named by `WUSEL_DATA`.
//! Without that variable, or without HD graphics there, these tests do
//! nothing.

use std::path::{Path, PathBuf};
use wusel_formats::{gfx::{GfxFile, PLAYER_COLORS}, landtex::LandTextures};
use wusel_formats_hd::{
    compare::Outline,
    folder::{HdFolder, Size},
    ground::{Ground, Look, PAGE},
    mask::{Strength, colour_picture, to_bc4},
    pak,
    picture::Picture,
    place::{Original, Placed, partner, place_all},
    settings::Settings,
    sheet::{PageData, Sheets},
    sprites::Sprites,
};

/// Figures, buildings, objects.
const SHEETS: [u32; 22] = [3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 20, 21, 22, 23, 24, 30, 31, 32, 34, 36, 37];
/// Sets with player colours.
const MASKED: [u32; 8] = [20, 21, 22, 24, 30, 31, 32, 34];
const SIZES: [Size; 2] = [Size::Full, Size::Lite];

/// Whether to do all of it (`WUSEL_DEEP=1`): see AGENTS.md, "The deep set".
fn deep() -> bool {
    std::env::var_os("WUSEL_DEEP").is_some()
}

/// Of a sample only one in so many, if not all of it is wanted.
fn part(of: usize) -> usize {
    if deep() { 1 } else { of }
}

fn data() -> Option<(PathBuf, HdFolder)> {
    let game = PathBuf::from(std::env::var_os("WUSEL_DATA")?);
    let hd = HdFolder::find(&game);
    if hd.is_none() {
        eprintln!("skipped: no HD graphics in WUSEL_DATA");
    }
    Some((game, hd?))
}

fn gfx(game: &Path, set: u32) -> GfxFile {
    GfxFile::open(&game.join("Gfx"), set).unwrap()
}

/// Run `work` for all of `items`, a few at a time.
fn parallel<T: Sync>(items: &[T], work: impl Fn(&T) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| while let Some(i) = items.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                work(i);
            });
        }
    });
}

struct Set {
    own: GfxFile,
    other: Option<GfxFile>,
    sheets: Sheets,
    places: Vec<Option<Placed>>,
}

fn open(game: &Path, hd: &HdFolder, set: u32, size: Size) -> Set {
    let own = gfx(game, set);
    let other = partner(set).map(|n| gfx(game, n));
    let sheets = hd.sheets(set, size, false).unwrap();
    let places = place_all(&sheets, &own, other.as_ref());
    Set { own, other, sheets, places }
}

fn original(g: &GfxFile, i: usize) -> (Picture, Original) {
    let im = g.image(i).unwrap();
    (Picture { width: im.width, height: im.height, rgba: im.rgba }, Original::read(g, i).unwrap())
}

/// Every index is readable, has the original's picture numbers, and every
/// picture has a place.
#[test]
fn every_picture_has_a_place() {
    let Some((game, hd)) = data() else { return };
    for size in SIZES {
        for set in SHEETS {
            let s = open(&game, &hd, set, size);
            assert_eq!(s.sheets.frames.len(), s.own.len(), "set {set} {size:?}");
            for (i, p) in s.places.iter().enumerate() {
                let p = p.unwrap_or_else(|| panic!("set {set} {size:?}: picture {i} has no place"));
                assert!(p.picture == i || set == 6 && (1822..1968).contains(&i), "set {set}: {i} is {}", p.picture);
                assert!(!s.sheets.frame(p.picture).unwrap().turned);
            }
        }
        for set in MASKED {
            let (s, m) = (hd.sheets(set, size, false).unwrap(), hd.sheets(set, size, true).unwrap());
            // at full size the masks lie at the same places as the pictures
            assert_eq!(s.frames == m.frames, size == Size::Full, "masks of {set}");
            let canvases = |s: &Sheets| s.frames.iter().map(|f| f.unwrap().canvas).collect::<Vec<_>>();
            assert_eq!(canvases(&s), canvases(&m), "masks of {set}");
        }
    }
}

/// The original's header read here is the one the picture reader uses.
#[test]
fn headers_agree_with_the_picture_reader() {
    let Some((game, _)) = data() else { return };
    parallel(&SHEETS, |&set| {
        let g = gfx(&game, set);
        for i in (0..g.len()).step_by(7) {
            let (a, b) = (g.image(i).unwrap(), Original::read(&g, i).unwrap());
            assert_eq!((a.width, a.height, a.left, a.top), (b.width, b.height, b.left, b.top), "set {set} {i}");
            assert_eq!(a.half_scale(), b.half, "set {set} {i}");
        }
    });
}

/// HD pictures lie exactly where the originals lie: no picture fits better a
/// pixel to the side, and nearly all outlines agree. Not for the effects,
/// whose originals are cut out roughly or not at all.
#[test]
fn outlines_agree() {
    let Some((game, hd)) = data() else { return };
    // (set, lowest mean overlap, most pictures below 70 %)
    let sets = [
        (3, 0.95, 11), // small piles with softer edges
        (5, 0.94, 91), // sparks
        (7, 0.95, 4),
        (8, 0.96, 0),
        (10, 0.97, 13), // 591 to 603 lack the shadow
        (11, 0.98, 0),
        (12, 0.98, 0),
        (13, 0.98, 0),
        (14, 0.97, 13), // 778 to 790 lack the shadow
        (20, 0.97, 0),
        (21, 0.97, 0),
        (22, 0.97, 0),
        (23, 0.97, 0),
        (24, 0.97, 0),
        (30, 0.94, 0),
        (31, 0.94, 0),
        (32, 0.93, 0),
        (34, 0.94, 0),
    ];
    let jobs: Vec<_> = sets.iter().flat_map(|s| SIZES.map(|size| (*s, size))).collect();
    parallel(&jobs, |&((set, least, poor), size)| {
        let s = open(&game, &hd, set, size);
        let step = (s.own.len() / if deep() { 700 } else { 230 }).max(1);
        let (mut sum, mut count, mut moved, mut bad) = (0.0, 0, 0, 0);
        for (n, page) in s.sheets.pages.iter().enumerate() {
            let page = page.load().unwrap();
            for i in (0..s.own.len()).step_by(step) {
                let p = s.places[i].unwrap();
                let f = s.sheets.frame(p.picture).unwrap();
                if f.page as usize != n {
                    continue;
                }
                let (im, o) = original(&s.own, i);
                let a = Outline::original(&im, &o, false);
                let b = Outline::hd(&page.picture(f).unwrap(), &p.place, o.half);
                let overlap = a.overlap(&b, 0, 0);
                sum += overlap;
                count += 1;
                bad += (overlap < 0.7) as usize;
                moved += (a.area() > 40 && a.best_shift(&b, 2).0 != (0, 0)) as usize;
            }
        }
        let mean = sum / count as f64;
        eprintln!("set {set:2} {size:?}: {count} compared, mean overlap {mean:.3}, below 70 %: {bad}, moved: {moved}");
        assert!(mean > least && bad <= poor, "set {set} {size:?}: {mean:.3}, {bad} poor");
        // eight pictures of set 3 fit a pixel to the side a little better
        assert!(moved <= if set == 3 { 8 } else { 0 }, "set {set} {size:?}: {moved} moved");
    });
}

/// Effects: compare colours instead, with the original on its coloured
/// background. The place is right when moving the picture makes it worse.
#[test]
fn effects_lie_on_their_originals() {
    let Some((game, hd)) = data() else { return };
    parallel(&[4u32, 6, 36, 37], |&set| {
        let s = open(&game, &hd, set, Size::Lite);
        let pages: Vec<PageData> = s.sheets.pages.iter().map(|p| p.load().unwrap()).collect();
        // sets 4 and 36 are the ones with a background
        let back = if matches!(set, 4 | 36) { &s.own } else { s.other.as_ref().unwrap() };
        const SHIFTS: [(i32, i32); 5] = [(0, 0), (2, 0), (-2, 0), (0, 2), (0, -2)];
        let (mut errors, mut best, mut count) = ([0.0; 5], 0, 0);
        for job in 0..s.own.job_count() {
            for dir in 0..s.own.directions() {
                let (Some(a), Some(b)) = (s.own.first_frame(job, dir), back.first_frame(job, dir)) else { continue };
                let frames = s.own.frame_count(job, dir).min(back.frame_count(job, dir));
                for k in (0..frames).step_by(3 * part(3)) {
                    let p = s.places[a + k].unwrap();
                    let f = s.sheets.frame(p.picture).unwrap();
                    let hd = pages[f.page as usize].picture(f).unwrap();
                    let (im, o) = original(back, b + k);
                    let error = SHIFTS.map(|d| difference(&hd, &p, &im, &o, d));
                    let Some(at_place) = error[0] else { continue };
                    count += 1;
                    best += error.iter().all(|e| e.is_none_or(|e| e >= at_place)) as usize;
                    for (sum, e) in errors.iter_mut().zip(error) {
                        *sum += e.unwrap_or(at_place);
                    }
                }
            }
        }
        let mean = errors.map(|e| e / count as f64);
        eprintln!("set {set}: {count} compared, best at their place {best}, mean difference {:.1}, moved {:.1?}", mean[0], &mean[1..]);
        assert!(mean[1..].iter().all(|&m| m > mean[0] * 1.2), "set {set}: {mean:?}");
        assert!(best * 100 > count * 85, "set {set}: {best} of {count}");
    });
}

/// Mean colour difference where the HD picture is solid, moved by `d`
/// original pixels. `None` for too few pixels.
fn difference(hd: &Picture, p: &Placed, im: &Picture, o: &Original, d: (i32, i32)) -> Option<f64> {
    let (mut sum, mut n) = (0u64, 0u64);
    for y in 0..hd.height {
        for x in 0..hd.width {
            let c = hd.pixel(x, y);
            let at = |i: u32, k: usize| (p.place.offset[k] + (i as f32 + 0.5) / p.place.detail).floor() as i32;
            let (ox, oy) = (at(x, 0) + o.left + d.0, at(y, 1) + o.top + d.1);
            if c[3] < 200 || ox < 0 || oy < 0 || ox >= im.width as i32 || oy >= im.height as i32 {
                continue;
            }
            let q = im.pixel(ox as u32, oy as u32);
            sum += (0..3).map(|i| c[i].abs_diff(q[i]) as u64).sum::<u64>();
            n += 3;
        }
    }
    (n > 300).then(|| sum as f64 / n as f64)
}

/// Player colours computed from picture and mask against the original's, for
/// the eight players the game's files have palettes for.
#[test]
fn player_colours_agree() {
    let Some((game, hd)) = data() else { return };
    parallel(&MASKED, |&set| {
        let s = open(&game, &hd, set, Size::Lite);
        let masks = hd.sheets(set, Size::Lite, true).unwrap();
        let load = |s: &Sheets| s.pages.iter().map(|p| p.load().unwrap()).collect::<Vec<_>>();
        let (pages, mask_pages) = (load(&s.sheets), load(&masks));
        let strength = Strength::of_sheets(Size::Lite);
        let (mut coloured, mut plain) = ((0u64, 0u64), (0u64, 0u64));
        for i in (0..s.own.len()).step_by(s.own.len() / 150 * part(3)) {
            let (f, m) = (s.sheets.frame(i).unwrap(), masks.frame(i).unwrap());
            let picture = pages[f.page as usize].picture(f).unwrap();
            let mask = mask_pages[m.page as usize].picture(m).unwrap();
            let originals: Vec<_> = (0..8).map(|p| s.own.image_for(i, p).unwrap()).collect();
            for (player, im) in originals.iter().enumerate() {
                let mut p = picture.clone();
                let team = PLAYER_COLORS[player];
                colour_picture(&mut p, f.trim, &mask, m.trim, strength, team);
                for y in 0..p.height {
                    for x in 0..p.width {
                        let at = (((y + f.trim.1) * im.width + x + f.trim.0) * 4) as usize;
                        let (o, c) = (&im.rgba[at..at + 4], p.pixel(x, y));
                        if o[3] < 255 || c[3] < 250 {
                            continue;
                        }
                        // the player's pixels differ between two players
                        let other = &originals[(player + 1) % 8].rgba[at..at + 4];
                        let sum = if o != other { &mut coloured } else { &mut plain };
                        sum.0 += (0..3).map(|k| o[k].abs_diff(c[k]) as u64).sum::<u64>();
                        sum.1 += 3;
                    }
                }
            }
        }
        let mean = |(sum, n): (u64, u64)| sum as f64 / n as f64;
        eprintln!("set {set}: mean difference with player colour {:.1}, without {:.1}", mean(coloured), mean(plain));
        assert!(mean(coloured) < mean(plain) * 1.25, "set {set}");
    });
}

/// Pictures loaded one at a time equal those cut from the decoded pages, and
/// their masks give the same colours.
#[test]
fn single_pictures_equal_the_pages() {
    let Some((game, hd)) = data() else { return };
    let jobs: Vec<_> = [4u32, 5, 6, 10, 20, 24, 34].iter().flat_map(|&n| SIZES.map(|size| (n, size))).collect();
    parallel(&jobs, |&(set, size)| {
        let s = open(&game, &hd, set, size);
        let sprites = Sprites::open(&hd, size, &s.own, s.other.as_ref()).unwrap();
        let masks = hd.sheets(set, size, true).ok();
        let (mut bytes, mut count, mut coloured) = (0, 0, 0);
        // one page is enough for a PNG set, whose pages are slow
        let page = s.sheets.pages[0].load().unwrap();
        let mask_page = masks.as_ref().map(|m| m.pages[0].load().unwrap());
        for i in 0..s.own.len() {
            let p = s.places[i].unwrap();
            let f = s.sheets.frame(p.picture).unwrap();
            let enough = count > 400 || !deep() && count > 200 && (masks.is_none() || coloured > 40);
            if f.page != 0 || enough {
                continue;
            }
            let sprite = sprites.load(i, 3).unwrap().unwrap();
            assert_eq!(sprite.place, p.place);
            assert_eq!(sprite.levels.len(), 3);
            for (k, l) in sprite.levels.iter().enumerate() {
                assert_eq!((l.width << k, l.height << k), (sprite.levels[0].width, sprite.levels[0].height));
                assert_eq!((l.width % 4, l.height % 4), (0, 0));
            }
            count += 1;
            bytes += sprite.bytes();
            let mut whole = page.picture(f).unwrap();
            // PNG pages were compressed: compare the size only
            if matches!(page, PageData::Rgba(_)) {
                assert_eq!(sprite.levels[0].decode_rect(sprite.inner).unwrap().rgba.len(), whole.rgba.len());
                continue;
            }
            whole.clear_haze();
            assert_eq!(sprite.picture(None).unwrap(), whole, "set {set} {size:?} {i}");
            let (Some(masks), Some(mask_page)) = (&masks, &mask_page) else { continue };
            let m = masks.frame(p.picture).unwrap();
            if m.page == 0 && sprite.mask.is_some() {
                let team = PLAYER_COLORS[i % 8];
                let mask = mask_page.picture(m).unwrap();
                colour_picture(&mut whole, f.trim, &mask, m.trim, Strength::of_sheets(size), team);
                let ours = sprite.picture(Some(team)).unwrap();
                let error = ours.rgba.iter().zip(&whole.rgba).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>();
                assert!(error < whole.rgba.len() as u64 * 2, "set {set} {size:?} {i}: {error}");
                coloured += 1;
            }
        }
        assert!(masks.is_none() || coloured > 40, "set {set} {size:?}: {coloured}");
        eprintln!("set {set} {size:?}: {count} loaded, {coloured} coloured, {} KB each", bytes / count / 1024);
    });
}

/// The white flags of set 5 have their masks in an archive.
#[test]
fn flags_have_masks() {
    let Some((game, hd)) = data() else { return };
    let own = gfx(&game, 5);
    parallel(&SIZES, |&size| {
        let sprites = Sprites::open(&hd, size, &own, None).unwrap();
        for (image, flag) in [(1857, true), (2043, true), (2066, true), (100, false)] {
            let s = sprites.load(image, 1).unwrap().unwrap();
            assert_eq!(s.mask.is_some(), flag, "{size:?} {image}");
            if !flag {
                continue;
            }
            // the original's red flag is where ours is red
            let (hd, im) = (s.picture(Some(PLAYER_COLORS[0])).unwrap(), s.picture(Some(PLAYER_COLORS[7])).unwrap());
            assert!(hd.rgba.chunks_exact(4).zip(im.rgba.chunks_exact(4)).filter(|(a, b)| a != b).count() > 15);
        }
    });
}

/// The strips hold the 44 pages in order; the looks belong to the page sets.
#[test]
fn ground_pages_agree() {
    let Some((game, hd)) = data() else { return };
    let small = |p: &Picture| {
        let mut p = p.clone();
        while p.width > 32 {
            p = p.half();
        }
        p
    };
    let load = |set| {
        let t = LandTextures::open(&game.join("Gfx"), set, true).unwrap();
        t.pages.into_iter().map(|rgba| small(&Picture { width: t.size, height: t.size, rgba })).collect::<Vec<_>>()
    };
    let (normal, mcd2) = (load(2), load(41));
    let far = |a: &Picture, b: &Picture| {
        a.rgba.iter().zip(&b.rgba).map(|(x, y)| x.abs_diff(*y) as u64).sum::<u64>() as f64 / a.rgba.len() as f64
    };
    parallel(&[Look::Old, Look::Lava, Look::Snow], |&look| {
        let ground = Ground::open(&hd, look).unwrap();
        let own = if look == Look::Old { &normal } else { &mcd2 };
        for n in 0..44 {
            let page = ground.page(n).unwrap();
            assert_eq!((page.width, page.height), (PAGE, PAGE));
            assert_eq!(ground.blocks(n).is_some(), look == Look::Old);
            let page = small(&page);
            match (look, n) {
                (Look::Snow, 17) => assert!(far(&page, &normal[17]) < 10.0 && far(&page, &mcd2[17]) > 60.0),
                (Look::Snow, 16) => {}
                // its lower half is empty; no ground uses it
                (Look::Old, 19) => {}
                _ => assert!(far(&page, &own[n]) < 10.0, "{look:?} page {n}: {:.1}", far(&page, &own[n])),
            }
        }
    });
    assert!(Look::from_variant(&Settings::open(&hd).unwrap().terrain).is_some());
}

/// Every page and every archive entry decodes; pages have the size their
/// index says.
#[test]
fn every_file_is_readable() {
    let Some((_, hd)) = data() else { return };
    let mut work = Vec::new();
    for size in SIZES {
        for i in hd.items(size) {
            if i.pak {
                let p = pak::Pak::open(&i.path).unwrap();
                assert!(p.others.is_empty() && !p.pictures.is_empty(), "{}", i.path.display());
                // the same archives lie in both folders
                if size == Size::Full {
                    let entries: Vec<_> = p.pictures.values().cloned().collect();
                    work.extend(entries.chunks(60).map(|c| (Some((p.path.clone(), c.to_vec())), None)));
                }
            } else {
                work.extend(hd.sheets(i.set, size, i.mask).unwrap().pages.into_iter().map(|p| (None, Some((p, i.mask, size)))));
            }
        }
    }
    // (the pages of one set are made alike: every fifth has all kinds among them)
    let work: Vec<_> = work.into_iter().step_by(part(5)).collect();
    eprintln!("{} pages and parts of archives", work.len());
    parallel(&work, |(entries, page)| {
        if let Some((path, entries)) = entries {
            let p = pak::Pak::open(path).unwrap();
            for e in entries {
                pak::decode(&e.name, p.read(e).unwrap()).unwrap_or_else(|x| panic!("{} {}: {x}", path.display(), e.name));
            }
        }
        if let Some((page, mask, size)) = page {
            let data = page.load().unwrap();
            if let (PageData::Blocks(d), true) = (&data, mask) {
                assert_eq!(to_bc4(d, Strength::of_sheets(*size)).unwrap().len() * 2, d.blocks().len());
            }
        }
    });
}
