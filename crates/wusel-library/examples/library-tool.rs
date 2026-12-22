// SPDX-License-Identifier: GPL-3.0-or-later

//! What `library/build.py` needs from the engine.
//!
//! `facts`: reads paths of map files from the standard input, one per line,
//! and prints one line of JSON for each: hash, facts, number of the land and
//! sketch, or why it cannot be read.
//! `picture <map> <png>`: the preview from the file and the one from the
//! sketch side by side.
//! `contents <zip> <keep.json>`: the number over the kept files of an archive.
//! `keygen <key file>`: makes a key for signing and prints the public one.
//! `sign <key file> <index.json.gz>`: writes the signature beside the list,
//! after reading the list as the game does; one for tests is not signed.
//! `check <index.json.gz>`: reads a list as the game does.

use serde_json::json;
use std::io::{BufRead, Write};
use std::path::Path;
use base64::prelude::{BASE64_STANDARD, Engine as _};
use ring::signature::{Ed25519KeyPair, KeyPair};
use wusel_library::{Trust, download, facts, index, sketch::Sketch, unpack, update};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["facts"] => all_facts(),
        ["picture", map, png] => picture(map.as_ref(), png),
        ["contents", zip, keep] => contents(zip.as_ref(), keep),
        ["keygen", key] => keygen(key.as_ref()),
        ["sign", key, list] => sign(key, list),
        ["check", list] => check(list, Trust::Tests),
        _ => Err("facts | picture | contents | keygen | sign | check, see the source".into()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn all_facts() -> Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let path = Path::new(&line);
        // a panic in a reader costs one map, not the run
        let read = std::panic::catch_unwind(|| facts::read_with_land(path)).unwrap_or(Err("the reader failed".into()));
        let sha256 = facts::sha256_of(path)?;
        let about = match read {
            Ok((f, ground)) => {
                let sketch = Sketch::of(&ground).to_text();
                json!({"sha256": sha256, "facts": f, "land": facts::land_number(&f.game, &ground), "sketch": sketch})
            }
            Err(e) => json!({"sha256": sha256, "error": e}),
        };
        writeln!(out, "{about}")?;
    }
    Ok(())
}

fn contents(zip: &Path, keep: &str) -> Result<()> {
    let keep: Vec<wusel_library::entry::Keep> = serde_json::from_slice(&std::fs::read(keep)?)?;
    let to = std::env::temp_dir().join(format!("wusel-contents-{}", std::process::id()));
    std::fs::create_dir(&to)?;
    let watch = download::Watch { stop: &Default::default(), progress: &|_, _| {} };
    let files = unpack::unpack(zip, &to, &keep, unpack::Limits::DATA, &watch);
    std::fs::remove_dir_all(&to)?;
    println!("{}", serde_json::to_string(&unpack::contents_of(&files?))?);
    Ok(())
}

fn keygen(path: &Path) -> Result<()> {
    let random = ring::rand::SystemRandom::new();
    let key = Ed25519KeyPair::generate_pkcs8(&random).map_err(|_| "no random numbers")?;
    // never over an old one
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    writeln!(options.open(path)?, "{}", BASE64_STANDARD.encode(key.as_ref()))?;
    let pair = Ed25519KeyPair::from_pkcs8(key.as_ref()).map_err(|_| "a bad key")?;
    println!("{}", BASE64_STANDARD.encode(pair.public_key()));
    Ok(())
}

fn sign(key: &str, list: &str) -> Result<()> {
    check(list, Trust::Published)?;
    let key = BASE64_STANDARD.decode(std::fs::read_to_string(key)?.trim())?;
    let pair = Ed25519KeyPair::from_pkcs8(&key).map_err(|_| "a bad key")?;
    let signature = BASE64_STANDARD.encode(pair.sign(&std::fs::read(list)?));
    std::fs::write(Path::new(list).with_file_name(update::SIGNATURE), signature + "\n")?;
    Ok(())
}

fn check(list: &str, trust: Trust) -> Result<()> {
    let (index, left_out) = index::read(&std::fs::read(list)?, trust)?;
    left_out.iter().for_each(|l| println!("left out: {l}"));
    let get = index.entries.iter().filter(|e| e.get.is_some()).count();
    println!("{} entries, {get} with an address, serial {}", index.entries.len(), index.serial);
    if left_out.is_empty() { Ok(()) } else { Err("the game would leave out entries".into()) }
}

fn picture(map: &Path, png: &str) -> Result<()> {
    let (_, ground) = facts::read_with_land(map)?;
    let text = Sketch::of(&ground).to_text();
    let sketch = Sketch::from_text(&text).ok_or("the sketch cannot be read")?;
    let begin = std::time::Instant::now();
    let (a, b) = (ground.picture(420, 300), sketch.picture(420, 300));
    let small = sketch.picture(140, 100);
    println!("{} letters, both drawn in {:?}", text.len(), begin.elapsed());
    let mut rgba = vec![24u8; 980 * 300 * 4];
    for (p, left) in [(&a, 0), (&b, 420), (&small, 840)] {
        for y in 0..p.height as usize {
            for x in 0..p.width as usize {
                let from = (y * p.width as usize + x) * 4;
                let to = (y * 980 + x + left) * 4;
                if p.rgba[from + 3] > 127 {
                    rgba[to..to + 3].copy_from_slice(&p.rgba[from..from + 3]);
                }
                rgba[to + 3] = 255;
            }
        }
        for s in &p.starts {
            let at = ((s.y as usize).min(299) * 980 + s.x as usize + left) * 4;
            rgba[at..at + 3].copy_from_slice(&[255, 0, 0]);
        }
    }
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(png)?), 980, 300);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(&rgba)?;
    Ok(())
}
