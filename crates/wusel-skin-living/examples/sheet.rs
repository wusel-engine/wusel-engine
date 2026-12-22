// SPDX-License-Identifier: GPL-3.0-or-later

//! All pictures of the skin as files, to look at: `sheet <folder>`.

use wusel_skin_living::Living;
use wusel_ui::skin::Skin;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::path::PathBuf::from(std::env::args().nth(1).ok_or("where to?")?);
    std::fs::create_dir_all(&out)?;
    let start = std::time::Instant::now();
    let skin = Living::new();
    let all = skin.pictures();
    println!("{} pictures in {:.0?}", all.len(), start.elapsed());
    for (name, i) in all {
        let mut e = png::Encoder::new(std::fs::File::create(out.join(format!("{name}.png")))?, i.w, i.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()?.write_image_data(&i.rgba)?;
    }
    Ok(())
}
