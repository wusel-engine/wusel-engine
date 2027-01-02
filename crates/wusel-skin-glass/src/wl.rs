// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands: its name and its pointer.

use crate::art;
use std::path::{Path, PathBuf};
use wusel_formats_wl::sheet::Picture;
use wusel_input::draw::Image;

fn look(folder: &Path) -> PathBuf {
    folder.join("templates/default")
}

/// The file with its name is there.
pub fn is_there(folder: &Path) -> bool {
    look(folder).join("loadscreens/logo.png").is_file()
}

fn png(file: &Path) -> Result<Image, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let p = Picture::decode(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(Image { w: p.width, h: p.height, rgba: p.rgba })
}

/// Its golden name, as large as anybody sees it (the file has more than three times as much).
fn name(folder: &Path) -> Result<Image, String> {
    let all = png(&look(folder).join("loadscreens/logo.png"))?;
    Ok(art::sized(&all, 1116, all.h * 1116 / all.w.max(1)))
}

/// Its pointer, and the point that points.
pub fn pointer(folder: &Path) -> Result<(Image, (i32, i32)), String> {
    Ok((png(&folder.join("images/ui_basic/cursor.png"))?, (3, 3)))
}

/// Its name.
pub fn logo(folder: &Path) -> Result<Image, String> {
    name(folder).map(|i| art::trimmed(&i))
}
