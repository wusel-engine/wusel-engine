//! Finding the HD graphics inside an installation and listing what is there.

use crate::{Error, Result, pak::Pak, sheet::Sheets};
use std::path::{Path, PathBuf};
use wusel_formats::text::find_ci;

/// The two sizes on offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// `paks`: twice the original size.
    Full,
    /// `paks-lite`: most sets at the original size, in fewer pages.
    Lite,
}

/// One set of pictures: a folder of sheets or a `.pak` file.
#[derive(Clone, Debug)]
pub struct Item {
    /// Number of the original set (`20` for the Roman settlers).
    pub set: u32,
    /// Look, where there are several: `Orig`, `S3`, `SnowOrig`, `Old`.
    pub variant: Option<String>,
    /// Marks where the player's colour goes, see [`crate::mask`].
    pub mask: bool,
    /// A `.pak` file instead of a folder with sheets.
    pub pak: bool,
    pub path: PathBuf,
    pub files: usize,
    pub bytes: u64,
}

pub struct HdFolder {
    pub root: PathBuf,
}

impl HdFolder {
    /// Look in a game installation.
    pub fn find(install: &Path) -> Option<Self> {
        Self::at(&find_ci(&find_ci(install, "Plugins")?, "HDPatch")?)
    }

    /// The folder with `paks` or `paks-lite` itself, wherever it is.
    pub fn at(root: &Path) -> Option<Self> {
        let folder = Self { root: root.into() };
        (folder.size_folder(Size::Full).is_some() || folder.size_folder(Size::Lite).is_some()).then_some(folder)
    }

    /// One of its pointers for the mouse, by its name.
    pub fn pointer(&self, name: &str) -> Option<wusel_formats::exe::Cursor> {
        let file = find_ci(&find_ci(&self.root, "cursor")?, &format!("{name}.cur"))?;
        wusel_formats::cur::read(&std::fs::read(file).ok()?)
    }

    fn size_folder(&self, size: Size) -> Option<PathBuf> {
        let name = match size {
            Size::Full => "paks",
            Size::Lite => "paks-lite",
        };
        find_ci(&self.root, name).filter(|p| p.is_dir())
    }

    /// Everything of one size, sorted by set. Empty when it is not installed.
    pub fn items(&self, size: Size) -> Vec<Item> {
        let mut out: Vec<Item> = self
            .size_folder(size)
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flatten()
            .filter_map(|e| item(&e.ok()?.path()))
            .collect();
        out.sort_by(|a, b| (a.set, a.mask, &a.variant).cmp(&(b.set, b.mask, &b.variant)));
        out
    }

    fn item(&self, set: u32, size: Size, mask: bool, pak: bool, variant: Option<&str>) -> Result<Item> {
        self.items(size)
            .into_iter()
            .find(|i| (i.set, i.mask, i.pak) == (set, mask, pak) && i.variant.as_deref() == variant)
            .ok_or_else(|| Error::Invalid(format!("no HD graphics for set {set} (mask {mask}, {variant:?}, {size:?})")))
    }

    /// The sheets of a set, or of its masks.
    pub fn sheets(&self, set: u32, size: Size, mask: bool) -> Result<Sheets> {
        Sheets::open(&self.item(set, size, mask, false, None)?.path)
    }

    /// The archive of a set (menus, ground), `variant` as in [`Item`].
    pub fn pak(&self, set: u32, size: Size, mask: bool, variant: Option<&str>) -> Result<Pak> {
        Pak::open(&self.item(set, size, mask, true, variant)?.path)
    }
}

/// Take a name apart: `20-m`, `2#SnowOrig.pak`.
fn item(path: &Path) -> Option<Item> {
    let name = path.file_name()?.to_str()?;
    let pak = path.is_file();
    let name = if pak { name.strip_suffix(".pak")? } else { name };
    let (name, mask) = match name.strip_suffix("-m") {
        Some(n) => (n, true),
        None => (name, false),
    };
    let (number, variant) = match name.split_once('#') {
        Some((n, v)) => (n, Some(v.to_string())),
        None => (name, None),
    };
    let (mut files, mut bytes) = (0, 0);
    if pak {
        files = 1;
        bytes = path.metadata().ok()?.len();
    } else {
        for m in std::fs::read_dir(path).ok()?.filter_map(|e| e.ok()?.metadata().ok()) {
            files += 1;
            bytes += m.len();
        }
    }
    Some(Item {
        set: number.parse().ok()?,
        variant,
        mask,
        pak,
        path: path.to_owned(),
        files,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tell_what_is_inside() {
        let game = std::env::temp_dir().join(format!("wusel-hd-folder-{}", std::process::id()));
        assert!(HdFolder::find(&game).is_none());
        // the case of the names does not matter
        let paks = game.join("plugins").join("HDPatch").join("Paks");
        for d in ["20", "20-m", "notes"] {
            std::fs::create_dir_all(paks.join(d)).unwrap();
        }
        for f in ["20/20-0.dds", "2#SnowOrig.pak", "5-m.pak", "readme.txt", "x#y.pak"] {
            std::fs::write(paks.join(f), [0; 10]).unwrap();
        }
        let hd = HdFolder::find(&game).unwrap();
        let items = hd.items(Size::Full);
        let seen: Vec<_> = items.iter().map(|i| (i.set, i.variant.as_deref(), i.mask, i.pak, i.bytes)).collect();
        std::fs::remove_dir_all(&game).unwrap();
        assert_eq!(
            seen,
            [
                (2, Some("SnowOrig"), false, true, 10),
                (5, None, true, true, 10),
                (20, None, false, false, 10),
                (20, None, true, false, 0)
            ]
        );
        assert!(hd.items(Size::Lite).is_empty());
        assert!(hd.sheets(21, Size::Full, false).is_err());
    }
}
