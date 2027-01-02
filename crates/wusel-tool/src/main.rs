//! `wusel-tool`: inspect and export the original game's data files.

use anyhow::{Context, Result, bail};
use wusel_formats::{install, map::MapFile};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: wusel-tool <command> [args]
  data                     print the detected game directory
  map-info <file>          list the chunks of a map/savegame
  map-check [dir]          parse + decompress every map below dir (default: <data>/Map)
  chunk-dump <file> <kind> <out>  write the unpacked chunk to a file
  gfx-sheet <n> [first] [count]   contact sheet of Gfx/<n>.gfx images -> out/gfx/<n>.png
  gfx-jobs <n> [first] [count]    list job groups (sil), jobs, directions, frames
  gfx-layers <n> <building>       .dil layers (image, frames) of a building (sets 10–14)
  text <lang> <id|NAME>           show a game text (names read from S4_Main.exe; GUI_* for all that begin so)
  sound <entry> <out.wav>         decode a sound effect entry to PCM WAV
  gui <DATNAME> [container]       list GUI containers/controls (with tooltip texts)
  cursors                  sheet of the exe's cursors (ids 100..150) -> out/cursors.png
  bink-info <file>         header, audio tracks and frame index of a Bink video
  bink-frame <file> <n> <out.png>        decode frames 0..=n, write frame n as PNG
  bink-yuv <file> <count> <out.yuv>      first frames as raw yuv420p (compare with ffmpeg)
  bink-audio <file> <out.wav>            decode the first audio track to WAV (16-bit)
  patch <old> <new> <out>  what has changed between two packages of Wusel Engine (.zip, .tar.gz), for its updater";

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("data") => println!("{}", data_dir()?.display()),
        Some(c @ ("bink-info" | "bink-frame" | "bink-yuv" | "bink-audio")) => bink_cmd(c, &args)?,
        Some("patch") => {
            let file = |n: usize| args.get(n).map(Path::new).context(USAGE);
            wusel_patch::make(file(1)?, file(2)?, file(3)?)?
        }
        Some("map-info") => map_info(Path::new(args.get(1).context(USAGE)?))?,
        Some("chunk-dump") => {
            let m = MapFile::open(Path::new(args.get(1).context(USAGE)?))?;
            let kind: u32 = args.get(2).context(USAGE)?.parse()?;
            let c = m.chunk(kind).context("no such chunk")?;
            std::fs::write(args.get(3).context(USAGE)?, m.unpack(c)?)?;
        }
        Some("gfx-sheet") => {
            let n: u32 = args.get(1).context(USAGE)?.parse()?;
            let first: usize = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0);
            let count: usize = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(200);
            gfx_sheet(n, first, count)?
        }
        Some("gfx-layers") => {
            // building sets (10–14): .dil layers of a building type
            let g = wusel_formats::gfx::GfxFile::open(
                &data_dir()?.join("Gfx"),
                args.get(1).context(USAGE)?.parse()?,
            )?;
            let b: usize = args.get(2).context(USAGE)?.parse()?;
            for slot in g.building_layers(b).into_iter().flatten() {
                println!("dil {slot}: {:?}", g.layer_frames(slot));
            }
        }
        Some("gfx-jobs") => {
            let g = wusel_formats::gfx::GfxFile::open(
                &data_dir()?.join("Gfx"),
                args.get(1).context(USAGE)?.parse()?,
            )?;
            let first: usize = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0);
            let count: usize = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(50);
            let groups: Vec<usize> = g
                .sil
                .as_ref()
                .map(|s| {
                    s.offsets
                        .iter()
                        .map(|&o| {
                            if o == 0 {
                                usize::MAX
                            } else {
                                (o as usize - 20) / 4
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            for job in first..(first + count).min(g.job_count()) {
                let grp = groups.iter().position(|&j| j == job);
                let dirs: Vec<String> = (0..g.directions())
                    .filter_map(|d| {
                        g.first_frame(job, d)
                            .map(|f| format!("d{d}:{f}+{}", g.frame_count(job, d)))
                    })
                    .collect();
                if !dirs.is_empty() || grp.is_some() {
                    println!(
                        "job {job:4} {} {}",
                        grp.map(|x| format!("[group {x}]")).unwrap_or_default(),
                        dirs.join(" ")
                    );
                }
            }
        }
        Some("cursors") => {
            let d = data_dir()?;
            let exe = std::fs::read(install::exe_path(&d).context("S4_Main.exe not found")?)?;
            let pe = wusel_formats::exe::Pe::parse(&exe)?;
            let found: Vec<_> = (100..150).filter_map(|id| Some((id, pe.cursor(id)?))).collect();
            let (cw, ch) = (40usize, 40usize);
            let cols = 10;
            let rows = found.len().div_ceil(cols).max(1);
            let (w, h) = (cols * cw, rows * ch);
            let mut img = vec![0u8; w * h * 4];
            for (i, px) in img.chunks_mut(4).enumerate() {
                let v = if ((i % w) / 4 + (i / w) / 4) % 2 == 0 { 120 } else { 160 };
                px.copy_from_slice(&[v, v, v, 255]);
            }
            for (k, (id, c)) in found.iter().enumerate() {
                println!("cursor {id}: {}x{} hotspot {:?}", c.width, c.height, c.hotspot);
                let (ox, oy) = ((k % cols) * cw + 4, (k / cols) * ch + 4);
                for y in 0..c.height as usize {
                    for x in 0..c.width as usize {
                        let s = &c.rgba[(y * c.width as usize + x) * 4..][..4];
                        let hot = (x, y) == (c.hotspot.0 as usize, c.hotspot.1 as usize);
                        if s[3] == 255 || hot {
                            let o = ((oy + y) * w + ox + x) * 4;
                            let p = if hot { [255, 0, 0, 255] } else { [s[0], s[1], s[2], 255] };
                            img[o..o + 4].copy_from_slice(&p);
                        }
                    }
                }
            }
            write_png(Path::new("out/cursors.png"), w as u32, h as u32, &img)?;
            println!("wrote out/cursors.png");
        }
        Some("text") => {
            let d = data_dir()?;
            let exe = std::fs::read(install::exe_path(&d).context("S4_Main.exe not found")?)?;
            let names = wusel_formats::exe::Pe::parse(&exe)?
                .name_table("AO_BONUS_BRIEFING_01")
                .unwrap_or_default();
            println!("{} text names from S4_Main.exe", names.len());
            let all = names.clone();
            let lang = wusel_formats::text::Language(args.get(1).context(USAGE)?.parse()?);
            let t = wusel_formats::text::Texts::load(&d.join("Txt"), lang, names)?;
            let key = args.get(2).context(USAGE)?;
            match key.parse::<usize>() {
                Ok(id) => println!("{}", t.get(id)),
                Err(_) if key.ends_with('*') => {
                    let begin = key.trim_end_matches('*');
                    all.iter().filter(|n| n.starts_with(begin)).for_each(|n| println!("{n}\t{}", t.by_name(n).unwrap_or_default().replace(['\r', '\n'], " ")));
                }
                Err(_) => println!("{}", t.by_name(key).unwrap_or("(no such name)")),
            }
        }
        Some("sound") => {
            let bank = wusel_formats::sound::SoundBank::open(&data_dir()?.join("Snd"))?;
            let pcm = bank
                .decode(args.get(1).context(USAGE)?.parse()?)?
                .context("empty entry")?;
            let mut w = Vec::new();
            let bytes = (pcm.samples.len() * 2) as u32;
            w.extend_from_slice(b"RIFF");
            w.extend_from_slice(&(36 + bytes).to_le_bytes());
            w.extend_from_slice(b"WAVEfmt ");
            w.extend_from_slice(&16u32.to_le_bytes());
            w.extend_from_slice(&1u16.to_le_bytes());
            w.extend_from_slice(&pcm.channels.to_le_bytes());
            w.extend_from_slice(&pcm.rate.to_le_bytes());
            w.extend_from_slice(&(pcm.rate * 2 * pcm.channels as u32).to_le_bytes());
            w.extend_from_slice(&(2 * pcm.channels).to_le_bytes());
            w.extend_from_slice(&16u16.to_le_bytes());
            w.extend_from_slice(b"data");
            w.extend_from_slice(&bytes.to_le_bytes());
            for s in &pcm.samples {
                w.extend_from_slice(&s.to_le_bytes());
            }
            std::fs::write(args.get(2).context(USAGE)?, w)?;
            println!(
                "{} Hz, {} ch, {:.2} s",
                pcm.rate,
                pcm.channels,
                pcm.samples.len() as f32 / pcm.channels as f32 / pcm.rate as f32
            );
        }
        Some("gui") => {
            let d = data_dir()?;
            let dat = wusel_formats::guidat::GuiDat::open(
                &wusel_formats::text::find_ci(&d.join("Menu"), args.get(1).context(USAGE)?)
                    .context("no such DAT")?,
            )?;
            let exe = std::fs::read(install::exe_path(&d).context("S4_Main.exe not found")?)?;
            let names = wusel_formats::exe::Pe::parse(&exe)?
                .name_table("AO_BONUS_BRIEFING_01")
                .unwrap_or_default();
            let t = wusel_formats::text::Texts::load(
                &d.join("Txt"),
                wusel_formats::text::Language::ENGLISH,
                names.clone(),
            )?;
            let only: Option<usize> = args.get(2).map(|s| s.parse()).transpose()?;
            for c in dat.containers.iter().flatten() {
                if only.is_some_and(|o| o != c.index) {
                    continue;
                }
                println!(
                    "container {} slot {} at {},{} {}x{} bg {} flags {} controls {}",
                    c.index,
                    c.slot,
                    c.x,
                    c.y,
                    c.width,
                    c.height,
                    c.background,
                    c.flags,
                    c.controls.len()
                );
                if only.is_some() {
                    for k in &c.controls {
                        let tip = if k.tooltip != 0xFFFF {
                            format!(
                                "{} \"{}\"",
                                names.get(k.tooltip as usize).map_or("", |s| s.as_str()),
                                t.get(k.tooltip as usize)
                            )
                        } else {
                            String::new()
                        };
                        println!(
                            "   id {:5} type {:2} at {:3},{:3} {:3}x{:3} img {:4}/{:4} font {:2} grp {} st {:#x} {}",
                            k.id,
                            k.kind,
                            k.x,
                            k.y,
                            k.width,
                            k.height,
                            k.image,
                            k.pressed_image,
                            k.font,
                            k.group,
                            k.state,
                            tip
                        );
                    }
                }
            }
        }
        Some("alpha-rows") => {
            // print the transparent span of each row of a GUI image
            let n: u32 = args.get(1).context(USAGE)?.parse()?;
            let i: usize = args.get(2).context(USAGE)?.parse()?;
            let g = wusel_formats::gfx::GfxFile::open(&data_dir()?.join("Gfx"), n)?;
            let img = g.image(i)?;
            for y in 0..img.height {
                let row: Vec<u32> = (0..img.width)
                    .filter(|&x| img.rgba[((y * img.width + x) * 4 + 3) as usize] == 0)
                    .collect();
                if let (Some(a), Some(b)) = (row.first(), row.last()) {
                    println!("{y} {a} {b} {}", row.len());
                }
            }
        }
        Some("text-grep") => {
            let d = data_dir()?;
            let exe = std::fs::read(install::exe_path(&d).context("S4_Main.exe not found")?)?;
            let names = wusel_formats::exe::Pe::parse(&exe)?
                .name_table("AO_BONUS_BRIEFING_01")
                .unwrap_or_default();
            let t = wusel_formats::text::Texts::load(
                &d.join("Txt"),
                wusel_formats::text::Language::ENGLISH,
                names.clone(),
            )?;
            let pat = args.get(1).context(USAGE)?.to_lowercase();
            for (i, n) in names.iter().enumerate() {
                let txt = t.get(i);
                if n.to_lowercase().contains(&pat) || txt.to_lowercase().contains(&pat) {
                    println!(
                        "{i} {n} = {}",
                        txt.replace('\n', " | ")
                            .chars()
                            .take(80)
                            .collect::<String>()
                    );
                }
            }
        }
        Some("map-check") => {
            let dir = match args.get(1) {
                Some(d) => PathBuf::from(d),
                None => data_dir()?.join("Map"),
            };
            map_check(&dir)?
        }
        _ => bail!(USAGE),
    }
    Ok(())
}

fn data_dir() -> Result<PathBuf> {
    install::find().context("game data not found; set WUSEL_DATA to the game directory")
}

fn map_info(path: &Path) -> Result<()> {
    let m = MapFile::open(path)?;
    println!(
        "{}: {:?} version {} checksum {:#x} ({})",
        path.display(),
        m.source,
        m.version,
        m.checksum,
        if m.checksum_ok { "ok" } else { "MISMATCH" }
    );
    for c in &m.chunks {
        let ok = m.chunk_checksum_ok(c);
        let un = m
            .unpack(c)
            .map(|d| d.len().to_string())
            .unwrap_or_else(|e| format!("ERR {e}"));
        println!(
            "  chunk {:4}.{} @{:8} packed {:8} unpacked {:>8} -> {:>8} sum {} param {}{}",
            c.kind,
            c.subtype,
            c.offset,
            c.packed_len,
            c.unpacked_len.map_or("stored".into(), |n| n.to_string()),
            un,
            if ok { "ok" } else { "BAD" },
            c.param,
            if MapFile::is_filler(c) {
                " (filler)"
            } else {
                ""
            }
        );
    }
    Ok(())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("map") || x.eq_ignore_ascii_case("edm"))
        {
            out.push(p);
        }
    }
}

fn map_check(dir: &Path) -> Result<()> {
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort();
    let (mut ok, mut bad) = (0, 0);
    for f in &files {
        let res = (|| -> Result<String> {
            let m = MapFile::open(f)?;
            let mut notes = Vec::new();
            if !m.checksum_ok {
                notes.push("file-checksum".to_string());
            }
            for c in &m.chunks {
                if !m.chunk_checksum_ok(c) {
                    notes.push(format!("sum{}", c.kind));
                }
                m.unpack(c).with_context(|| format!("chunk {}", c.kind))?;
            }
            Ok(format!(
                "v{} {} chunks {}",
                m.version,
                m.chunks.len(),
                notes.join(",")
            ))
        })();
        match res {
            Ok(s) => {
                ok += 1;
                log::debug!("{}: {s}", f.display());
                if s.contains("sum") {
                    println!("WARN {}: {s}", f.display());
                }
            }
            Err(e) => {
                bad += 1;
                println!("FAIL {}: {e:#}", f.display());
            }
        }
    }
    println!("{ok} ok, {bad} failed, {} total", files.len());
    Ok(())
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// Lay out images left to right in rows on a checkerboard background.
fn gfx_sheet(n: u32, first: usize, count: usize) -> Result<()> {
    let g = wusel_formats::gfx::GfxFile::open(&data_dir()?.join("Gfx"), n)?;
    let end = (first + count).min(g.len());
    let imgs: Vec<_> = (first..end)
        .filter_map(|i| match g.image(i) {
            Ok(img) => Some(img),
            Err(e) => {
                log::warn!("image {i}: {e}");
                None
            }
        })
        .collect();
    println!("{n}.gfx: {} images, showing {}..{}", g.len(), first, end);
    let sheet_w = 2048u32;
    let (mut x, mut y, mut row_h) = (0u32, 0u32, 0u32);
    let mut pos = Vec::new();
    for img in &imgs {
        let (w, h) = (img.width.min(sheet_w), img.height);
        if x + w > sheet_w {
            x = 0;
            y += row_h + 2;
            row_h = 0;
        }
        pos.push((x, y));
        x += w + 2;
        row_h = row_h.max(h);
    }
    let sheet_h = (y + row_h).max(1);
    let mut out = vec![0u8; (sheet_w * sheet_h * 4) as usize];
    for py in 0..sheet_h {
        for px in 0..sheet_w {
            let c = if ((px / 8) + (py / 8)) % 2 == 0 {
                90
            } else {
                120
            };
            let o = ((py * sheet_w + px) * 4) as usize;
            out[o..o + 4].copy_from_slice(&[c, c, c, 255]);
        }
    }
    for (img, &(ox, oy)) in imgs.iter().zip(&pos) {
        for iy in 0..img.height {
            for ix in 0..img.width.min(sheet_w) {
                let s = ((iy * img.width + ix) * 4) as usize;
                let a = img.rgba[s + 3] as u32;
                let o = (((oy + iy) * sheet_w + ox + ix) * 4) as usize;
                for k in 0..3 {
                    out[o + k] =
                        ((img.rgba[s + k] as u32 * a + out[o + k] as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
    let path = PathBuf::from(format!("out/gfx/{n}.png"));
    write_png(&path, sheet_w, sheet_h, &out)?;
    println!("wrote {}", path.display());
    Ok(())
}

/// The `bink-*` commands: check our Bink decoder against reference output.
fn bink_cmd(cmd: &str, args: &[String]) -> Result<()> {
    use wusel_formats::bink::{AudioDecoder, Bink, VideoDecoder};
    let file = Bink::parse(std::fs::read(args.get(1).context(USAGE)?)?)?;
    match cmd {
        "bink-info" => {
            println!(
                "{}x{} {} frames, {:.3} fps, revision {:?}, flags {:#x}",
                file.width,
                file.height,
                file.frame_count(),
                file.fps(),
                file.revision as char,
                file.video_flags
            );
            for t in &file.audio {
                println!("audio track {}: {} Hz, flags {:#x}", t.id, t.sample_rate, t.flags);
            }
            let keys = (0..file.frame_count()).filter(|&i| file.keyframe(i)).count();
            println!("{keys} keyframes");
        }
        "bink-frame" | "bink-yuv" => {
            let n: usize = args.get(2).context(USAGE)?.parse()?;
            let out = PathBuf::from(args.get(3).context(USAGE)?);
            let mut dec = VideoDecoder::new(&file)?;
            let mut raw = Vec::new();
            let last = if cmd == "bink-frame" { n } else { n.min(file.frame_count()).saturating_sub(1) };
            let t0 = std::time::Instant::now();
            for i in 0..=last.min(file.frame_count().saturating_sub(1)) {
                let f = dec.decode(file.packet(i)?.video)?;
                if cmd == "bink-yuv" {
                    for p in 0..3 {
                        raw.extend_from_slice(f.plane(p));
                    }
                } else if i == last {
                    let (w, h) = (file.width, file.height);
                    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                    let (y, u, v) = (f.plane(0), f.plane(1), f.plane(2));
                    let cw = w.div_ceil(2) as usize;
                    for py in 0..h as usize {
                        for px in 0..w as usize {
                            let c = (py / 2) * cw + px / 2;
                            let yy = (y[py * w as usize + px] as f32 - 16.0) * 1.164;
                            let (uu, vv) = (u[c] as f32 - 128.0, v[c] as f32 - 128.0);
                            let cl = |x: f32| x.round().clamp(0.0, 255.0) as u8;
                            rgba.extend_from_slice(&[
                                cl(yy + 1.596 * vv),
                                cl(yy - 0.392 * uu - 0.813 * vv),
                                cl(yy + 2.017 * uu),
                                255,
                            ]);
                        }
                    }
                    write_png(&out, w, h, &rgba)?;
                }
            }
            eprintln!("decoded {} frames in {:.2?}", last + 1, t0.elapsed());
            if cmd == "bink-yuv" {
                std::fs::write(&out, raw)?;
            }
        }
        _ => {
            let out = PathBuf::from(args.get(2).context(USAGE)?);
            let track = file.audio.first().context("no audio track")?;
            let mut dec = AudioDecoder::new(track)?;
            let mut pcm = Vec::new();
            for i in 0..file.frame_count() {
                if let Some(a) = file.packet(i)?.audio.first() {
                    dec.decode(a, &mut pcm)?;
                }
            }
            let ch = dec.channels() as u16;
            let rate = dec.sample_rate();
            let mut wav = Vec::new();
            let data_len = (pcm.len() * 2) as u32;
            wav.extend_from_slice(b"RIFF");
            wav.extend_from_slice(&(36 + data_len).to_le_bytes());
            wav.extend_from_slice(b"WAVEfmt ");
            wav.extend_from_slice(&16u32.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&ch.to_le_bytes());
            wav.extend_from_slice(&rate.to_le_bytes());
            wav.extend_from_slice(&(rate * ch as u32 * 2).to_le_bytes());
            wav.extend_from_slice(&(ch * 2).to_le_bytes());
            wav.extend_from_slice(&16u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&data_len.to_le_bytes());
            for s in &pcm {
                wav.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
            }
            std::fs::write(&out, wav)?;
            println!("{} samples/channel at {rate} Hz", pcm.len() / ch as usize);
        }
    }
    Ok(())
}
