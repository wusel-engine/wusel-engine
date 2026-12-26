// SPDX-License-Identifier: GPL-3.0-or-later

//! What is in a setup: `look <setup.exe>`; all of it into a new folder: `look <setup.exe> <folder>`.

use std::collections::HashSet;
use std::path::{Component, Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let setup = args.next().ok_or("look <setup.exe> [folder]")?;
    let to = args.next();
    let begun = std::time::Instant::now();
    let setup = wusel_inno::Setup::open(Path::new(&setup))?;
    eprintln!("{} {} by {}, Inno Setup {}, {:?}", setup.name, setup.version, setup.publisher, setup.made_with, begun.elapsed());
    let mut unpack = setup.unpack();
    let mut taken = HashSet::new();
    for f in setup.files() {
        let Some(to) = &to else {
            println!("{:>12} {} {}", f.bytes, f.name, f.languages.join(" "));
            continue;
        };
        let path = Path::new(&f.name);
        if !path.components().all(|c| matches!(c, Component::Normal(_))) || !taken.insert(f.name.to_lowercase()) {
            eprintln!("left out: {} {}", f.name, f.languages.join(" "));
            continue;
        }
        let path = Path::new(to).join(path);
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
        let n = std::io::copy(&mut unpack.file(f), &mut std::fs::File::create_new(path)?)?;
        if n != f.bytes {
            eprintln!("{}: {n} bytes and not {}", f.name, f.bytes);
        }
    }
    eprintln!("{} files, {} bytes, {:?}", setup.files().len(), setup.files().iter().map(|f| f.bytes).sum::<u64>(), begun.elapsed());
    Ok(())
}
