//! Looks into the HD graphics of an installation:
//!
//! ```text
//! hd-inspect list
//! hd-inspect export <set> <picture> <folder> [--lite] [--player N] [--variant NAME]
//! hd-inspect check <set> [--lite]
//! hd-inspect speed <set> [--lite]
//! hd-inspect single <set> [--lite]
//! hd-inspect half <set>
//! hd-inspect moved <set> [every n-th picture] [--lite]
//! ```
//!
//! Set 2 is the ground: `<picture>` is then the ground page, 0 to 43. The
//! game folder comes from `WUSEL_DATA`, else the usual places are searched.
//! Exported pictures belong to the makers of the HD graphics: for looking at,
//! not for passing on.

use std::{collections::BTreeMap, path::PathBuf, process::ExitCode, time::{Duration, Instant}};
use wusel_formats::gfx::{GfxFile, PLAYER_COLORS};
use wusel_formats_hd::{
    Error, Result,
    compare::{Outline, moved},
    folder::{HdFolder, Size},
    ground::{Ground, Look},
    mask::{self, Strength},
    picture::Picture,
    place::{Original, partner, place_all},
    settings::Settings,
    sheet::PageData,
    sprites::Sprites,
};

struct Args {
    words: Vec<String>,
    size: Size,
    player: Option<usize>,
    variant: Option<String>,
}

fn args() -> Option<Args> {
    let mut a = Args { words: Vec::new(), size: Size::Full, player: None, variant: None };
    let mut it = std::env::args().skip(1);
    while let Some(w) = it.next() {
        match w.as_str() {
            "--lite" => a.size = Size::Lite,
            "--player" => a.player = Some(it.next()?.parse().ok().filter(|p| (1..=PLAYER_COLORS.len()).contains(p))?),
            "--variant" => a.variant = Some(it.next()?),
            _ => a.words.push(w),
        }
    }
    Some(a)
}

struct Game {
    root: PathBuf,
    hd: HdFolder,
}

impl Game {
    fn find() -> Result<Self> {
        let missing = |what: &str| Error::Invalid(format!("no {what} found"));
        let root = wusel_formats::install::find().ok_or_else(|| missing("installation"))?;
        let hd = HdFolder::find(&root).ok_or_else(|| missing("HD graphics in the installation"))?;
        Ok(Self { root, hd })
    }

    fn gfx(&self, set: u32) -> Result<GfxFile> {
        GfxFile::open(&self.root.join("Gfx"), set).map_err(|e| Error::Invalid(e.to_string()))
    }
}

fn main() -> ExitCode {
    let Some(a) = args() else { return usage() };
    let words: Vec<&str> = a.words.iter().map(String::as_str).collect();
    let number = |w: &str| w.parse::<u32>().unwrap_or(u32::MAX);
    let done = Game::find().and_then(|g| match words[..] {
        ["list"] => list(&g).map(|_| true),
        ["export", set, picture, folder] => export(&g, &a, number(set), number(picture), folder.into()).map(|_| true),
        ["check", set] => check(&g, number(set), a.size).map(|_| true),
        ["half", set] => halves(&g, number(set)).map(|_| true),
        ["moved", set] => all_moved(&g, number(set), a.size, 1).map(|_| true),
        ["moved", set, every] => all_moved(&g, number(set), a.size, number(every) as usize).map(|_| true),
        ["single", set] => single(&g, number(set), a.size).map(|_| true),
        ["speed", set] => speed(&g, number(set), a.size).and_then(|_| single(&g, number(set), a.size)).map(|_| true),
        _ => Ok(false),
    });
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => usage(),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("hd-inspect list | export <set> <picture> <folder> | check <set> | speed <set> | single <set> | half <set> | moved <set> [every]");
    eprintln!("options: --lite, --player N, --variant Orig|S3|SnowOrig|Old");
    ExitCode::FAILURE
}

fn list(g: &Game) -> Result<()> {
    println!("{}", g.hd.root.display());
    println!("{:?}", Settings::open(&g.hd)?);
    for size in [Size::Full, Size::Lite] {
        let items = g.hd.items(size);
        let total: u64 = items.iter().map(|i| i.bytes).sum();
        println!("\n{size:?}: {} sets, {} MB", items.len(), total >> 20);
        for i in items {
            let what = match (i.pak, i.set, i.mask) {
                (_, _, true) => "player colour masks",
                (_, 2, _) => "ground",
                (true, ..) => "interface",
                (false, ..) => "figures, buildings, objects",
            };
            let count = if i.pak {
                format!("{} pictures", g.hd.pak(i.set, size, i.mask, i.variant.as_deref())?.pictures.len())
            } else {
                let s = g.hd.sheets(i.set, size, i.mask)?;
                format!("{} pictures on {} pages", s.frames.iter().flatten().count(), s.pages.len())
            };
            let name = i.path.file_name().unwrap_or_default().to_string_lossy();
            println!("  {name:14} {:5} MB  {what}: {count}", i.bytes >> 20);
        }
    }
    Ok(())
}

fn export(g: &Game, a: &Args, set: u32, number: u32, folder: PathBuf) -> Result<()> {
    let missing = || Error::Invalid(format!("set {set} has no picture {number}"));
    let variant = a.variant.as_deref();
    let mut name = format!("{set}-{number}");
    let picture = if set == 2 {
        let look = variant.map_or(Some(Look::Old), Look::from_variant);
        let look = look.ok_or_else(|| Error::Invalid("ground variants: Old, Orig, SnowOrig".into()))?;
        name += &format!("-{}", look.variant());
        Ground::open(&g.hd, look)?.page(number as usize)?
    } else if let Ok(sheets) = g.hd.sheets(set, a.size, false) {
        let frame = *sheets.frame(number as usize).ok_or_else(missing)?;
        let mut p = sheets.picture(number as usize)?.ok_or_else(missing)?;
        println!("{frame:?}");
        if let Some(player) = a.player {
            let team = PLAYER_COLORS[player - 1];
            let none = || Error::Invalid(format!("picture {number} of set {set} has no player colour"));
            if let Ok(masks) = g.hd.sheets(set, a.size, true) {
                let m = masks.frame(number as usize).ok_or_else(none)?;
                let mask = masks.picture(number as usize)?.ok_or_else(none)?;
                mask::colour_picture(&mut p, frame.trim, &mask, m.trim, Strength::of_sheets(a.size), team);
            } else {
                // the few masks in archives cover the whole canvas
                let mask = g.hd.pak(set, a.size, true, None).map_err(|_| none())?;
                let mask = mask.picture(number)?.ok_or_else(none)?;
                mask::colour_picture(&mut p, frame.trim, &mask, (0, 0), Strength::Alpha, team);
            }
            name += &format!("-player{player}");
        }
        p
    } else {
        // the interface sets have themes; the default one is called Orig
        let pak = g.hd.pak(set, a.size, false, variant);
        let pak = pak.or_else(|e| g.hd.pak(set, a.size, false, Some("Orig")).map_err(|_| e))?;
        pak.picture(number)?.ok_or_else(missing)?
    };
    let io = |path: &PathBuf| {
        let path = path.clone();
        move |source| Error::Io { path, source }
    };
    std::fs::create_dir_all(&folder).map_err(io(&folder))?;
    let file = folder.join(format!("{name}.png"));
    std::fs::write(&file, picture.to_png()?).map_err(io(&file))?;
    println!("{} ({}x{})", file.display(), picture.width, picture.height);
    Ok(())
}

/// Time this program has had from the processor: other programs do not count. (Linux only, else
/// the time since `start`.)
fn spent(start: Instant) -> Duration {
    let own = std::fs::read_to_string("/proc/thread-self/schedstat").ok();
    let nanos = own.and_then(|t| t.split(' ').next()?.parse().ok());
    nanos.map_or_else(|| start.elapsed(), Duration::from_nanos)
}

/// Mean time and size of single pictures, best of three rounds.
fn single(g: &Game, set: u32, size: Size) -> Result<()> {
    let start = Instant::now();
    let own = g.gfx(set)?;
    let other = partner(set).map(|n| g.gfx(n)).transpose()?;
    let t = spent(start);
    let s = Sprites::open(&g.hd, size, &own, other.as_ref())?;
    println!("  open the set for single pictures            {:7.1} ms", (spent(start) - t).as_secs_f64() * 1e3);
    if let Some(page) = g.hd.sheets(set, size, false)?.pages.iter().find(|p| p.file.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))) {
        let t = spent(start);
        let PageData::Rgba(p) = page.load()? else { return Ok(()) };
        let read = spent(start) - t;
        let t = spent(start);
        let n = wusel_formats_hd::dds::compress(&p).blocks().len();
        println!("  a PNG page: read in {read:.1?}, {} MB of blocks in {:.1?}", n >> 20, (spent(start) - t));
    }
    // spread over the whole set
    let list: Vec<usize> = (0..own.len().min(500)).map(|i| i * 7919 % own.len()).collect();
    for levels in [1, 3] {
        let (mut best, mut bytes) = (f64::MAX, 0);
        for _ in 0..3 {
            let t = spent(start);
            bytes = 0;
            for &i in &list {
                bytes += s.load(i, levels)?.map_or(0, |p| p.bytes());
            }
            best = best.min((spent(start) - t).as_secs_f64() * 1e6 / list.len() as f64);
        }
        let each = bytes as f64 / 1024.0 / list.len() as f64;
        println!("  a single picture with mask, {levels} level(s)       {best:7.0} us, {each:.1} KB");
    }
    Ok(())
}

/// Which small picture is nearer to the exact half of the full one: the installation's own, or
/// the half this crate makes of the full one? Mean error of a visible pixel's channel, 0 to 255.
fn halves(g: &Game, set: u32) -> Result<()> {
    let own = g.gfx(set)?;
    let other = partner(set).map(|n| g.gfx(n)).transpose()?;
    let [full, lite] = [Size::Full, Size::Lite].map(|s| Sprites::open(&g.hd, s, &own, other.as_ref()));
    let (full, lite) = (full?, lite?);
    let error = |a: &Picture, b: &Picture, dx: i32, dy: i32| {
        let (mut sum, mut n) = (0.0, 0u64);
        for y in 0..a.height as i32 {
            for x in 0..a.width as i32 {
                let (u, v) = (x + dx, y + dy);
                if u < 0 || v < 0 || u >= b.width as i32 || v >= b.height as i32 {
                    continue;
                }
                let (p, q) = (a.pixel(x as u32, y as u32), b.pixel(u as u32, v as u32));
                if p[3] > 250 && q[3] > 250 {
                    sum += (0..3).map(|c| (p[c] as f64 - q[c] as f64).powi(2)).sum::<f64>() / 3.0;
                    n += 1;
                }
            }
        }
        (n > 0).then(|| (sum / n as f64).sqrt())
    };
    let (mut sums, mut n) = ([0.0; 2], 0);
    for image in (0..own.len().min(300)).map(|i| i * 7919 % own.len()) {
        let (Some(f), Some(l)) = (full.load(image, 2)?, lite.load(image, 1)?) else { continue };
        let (exact, ours) = (f.levels[0].decode().half(), f.levels[1].decode());
        let theirs = l.picture(None)?;
        let Some(a) = error(&exact, &ours, 0, 0) else { continue };
        // where the small one lies is known to about a pixel
        let near = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y)));
        let at = [f.inner.x as i32 / 2, f.inner.y as i32 / 2];
        let Some(b) = near.filter_map(|(x, y)| error(&exact, &theirs, x - at[0], y - at[1])).min_by(f64::total_cmp) else { continue };
        sums = [sums[0] + a, sums[1] + b];
        n += 1;
    }
    let n = n.max(1) as f64;
    println!("set {set}: {n} pictures, made of the full ones {:.2}, the small ones {:.2}", sums[0] / n, sums[1] / n);
    Ok(())
}

/// Compare every HD picture's place and outline with the original's.
fn check(g: &Game, set: u32, size: Size) -> Result<()> {
    let own = g.gfx(set)?;
    let other = partner(set).map(|n| g.gfx(n)).transpose()?;
    let sheets = g.hd.sheets(set, size, false)?;
    let places = place_all(&sheets, &own, other.as_ref());
    let mut details: BTreeMap<String, u32> = BTreeMap::new();
    for p in places.iter().flatten() {
        *details.entry(format!("{}x", p.place.detail)).or_default() += 1;
    }
    let none: Vec<usize> = (0..places.len()).filter(|&i| places[i].is_none()).collect();
    println!("set {set} {size:?}: {} pictures, detail {details:?}, without a place {none:?}", places.len());
    let (mut count, mut sum, mut moved, mut poor) = (0, 0.0, Vec::new(), Vec::new());
    for page in 0..sheets.pages.len() {
        let data = sheets.pages[page].load()?;
        for (i, placed) in places.iter().enumerate() {
            let Some(p) = placed else { continue };
            let Some(f) = sheets.frame(p.picture).filter(|f| f.page as usize == page) else { continue };
            let (Some(o), Ok(im)) = (Original::read(&own, i), own.image(i)) else { continue };
            let im = Picture { width: im.width, height: im.height, rgba: im.rgba };
            let a = Outline::original(&im, &o, matches!(set, 4 | 36));
            let b = Outline::hd(&data.picture(f)?, &p.place, o.half);
            let (shift, _) = a.best_shift(&b, 1);
            let overlap = a.overlap(&b, 0, 0);
            count += 1;
            sum += overlap;
            if shift != (0, 0) && a.area() > 40 {
                moved.push(i);
            }
            if overlap < 0.7 {
                poor.push((i, (overlap * 100.0) as u32));
            }
        }
    }
    println!("  {count} compared, mean overlap {:.3}", sum / count.max(1) as f64);
    println!("  fit better one pixel away: {} {:?}", moved.len(), &moved[..moved.len().min(12)]);
    println!("  overlap below 70 %: {} {:?}", poor.len(), &poor[..poor.len().min(12)]);
    Ok(())
}

/// How far the content of each HD picture lies from the original's, one line for each: number,
/// what is to be added to its place (game pixels), difference before and after, covered pixels.
fn all_moved(g: &Game, set: u32, size: Size, every: usize) -> Result<()> {
    let own = g.gfx(set)?;
    let other = partner(set).map(|n| g.gfx(n)).transpose()?;
    let sprites = Sprites::open(&g.hd, size, &own, other.as_ref())?;
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(every, std::sync::atomic::Ordering::Relaxed);
                    if i >= own.len() {
                        break;
                    }
                    let Ok(Some(hd)) = sprites.load(i, 1) else { continue };
                    let (Some(o), Ok(im), Ok(p)) = (Original::read(&own, i), own.image(i), hd.picture(None)) else { continue };
                    let im = Picture { width: im.width, height: im.height, rgba: im.rgba };
                    let area = im.rgba.chunks_exact(4).filter(|c| c[3] > 63).count();
                    let m = moved(&im, &o, &p, &hd.place, matches!(set, 4 | 36));
                    println!("{i}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{area}", m.by[0], m.by[1], m.error[0], m.error[1]);
                }
            });
        }
    });
    Ok(())
}

/// How long the steps of loading one page take.
fn speed(g: &Game, set: u32, size: Size) -> Result<()> {
    let time = |what: &str, start: Instant| println!("  {what:42} {:7.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    let start = Instant::now();
    let sheets = g.hd.sheets(set, size, false)?;
    println!("set {set} {size:?}: {} pages", sheets.pages.len());
    time("read all indexes", start);
    let own = g.gfx(set)?;
    let other = partner(set).map(|n| g.gfx(n)).transpose()?;
    let start = Instant::now();
    place_all(&sheets, &own, other.as_ref());
    time("work out all places", start);
    for what in ["read a page (first time)", "read it again (from the system's cache)"] {
        let start = Instant::now();
        sheets.pages[0].load()?;
        time(what, start);
    }
    let page = sheets.pages[0].load()?;
    let start = Instant::now();
    if let PageData::Blocks(d) = &page {
        d.decode();
        time("decode to RGBA", start);
        let start = Instant::now();
        let half = d.half();
        time("half size, compressed again", start);
        let (a, b) = (d.decode().half(), half.decode());
        let visible = a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)).filter(|(p, _)| p[3] >= 64);
        let (sum, count) = visible.fold((0u64, 0u64), |(s, n), (p, q)| {
            (s + (0..4).map(|c| p[c].abs_diff(q[c]) as u64).sum::<u64>(), n + 4)
        });
        println!("    mean error of compressing: {:.2} of 255", sum as f64 / count.max(1) as f64);
        let start = Instant::now();
        d.levels(3);
        time("three smaller levels, compressed again", start);
    }
    if let Ok(masks) = g.hd.sheets(set, size, true) {
        if let PageData::Blocks(d) = masks.pages[0].load()? {
            let start = Instant::now();
            mask::to_bc4(&d, Strength::of_sheets(size));
            time("mask page to BC4", start);
        }
    }
    Ok(())
}
