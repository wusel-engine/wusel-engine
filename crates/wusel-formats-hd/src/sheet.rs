//! Picture sheets: pages of up to 4096×4096 pixels full of pictures, each page
//! with a JSON index (`20-3.dds` and `20-3.json`), as TexturePacker writes them.

use crate::{
    Error, Result,
    dds::Dds,
    picture::{MAX_SIDE, Picture, Rect},
};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Highest picture number accepted; the largest set has 19899 pictures.
const MAX_NUMBER: usize = 1 << 17;

/// Where a picture lies and how much of it was cut off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Index into [`Sheets::pages`].
    pub page: u16,
    /// Place on the page. For a turned picture this is the turned rectangle.
    pub rect: Rect,
    /// Stored turned by 90° clockwise (not used by any page seen so far).
    pub turned: bool,
    /// The whole picture before its transparent border was cut off.
    pub canvas: (u32, u32),
    /// Position of the cut picture inside the canvas.
    pub trim: (u32, u32),
}

impl Frame {
    /// Size of the cut picture, upright.
    pub fn size(&self) -> (u32, u32) {
        if self.turned {
            (self.rect.h, self.rect.w)
        } else {
            (self.rect.w, self.rect.h)
        }
    }

    /// Left, top, right and bottom on a page of this size, as fractions.
    pub fn uv(&self, page: &Page) -> [f32; 4] {
        let (w, h) = (page.width as f32, page.height as f32);
        let r = self.rect;
        [r.x as f32 / w, r.y as f32 / h, (r.x + r.w) as f32 / w, (r.y + r.h) as f32 / h]
    }

    /// Nothing to draw: the packer leaves one transparent pixel.
    pub fn is_blank(&self) -> bool {
        self.rect.w <= 1 && self.rect.h <= 1
    }
}

#[derive(Clone, Debug)]
pub struct Page {
    /// The `.dds` or `.png` file.
    pub file: PathBuf,
    pub width: u32,
    pub height: u32,
}

/// Contents of a page file.
pub enum PageData {
    /// Compressed blocks, ready for the graphics card.
    Blocks(Dds),
    Rgba(Picture),
}

impl PageData {
    /// Read the bytes of a `.dds` or `.png` file.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        Ok(if data.starts_with(b"DDS ") {
            Self::Blocks(Dds::parse(data)?)
        } else {
            Self::Rgba(Picture::from_png(&data)?)
        })
    }

    pub fn size(&self) -> (u32, u32) {
        match self {
            Self::Blocks(d) => (d.width, d.height),
            Self::Rgba(p) => (p.width, p.height),
        }
    }

    /// The page at half size, in the same form. Frames keep their places as
    /// fractions of the page ([`Frame::uv`]).
    pub fn half(&self) -> Self {
        match self {
            Self::Blocks(d) => Self::Blocks(d.half()),
            Self::Rgba(p) => Self::Rgba(p.half()),
        }
    }

    /// Cut out one picture, upright.
    pub fn picture(&self, f: &Frame) -> Result<Picture> {
        let p = match self {
            PageData::Blocks(d) => d.decode_rect(f.rect)?,
            PageData::Rgba(p) => p.crop(f.rect)?,
        };
        Ok(if f.turned { p.turned_back() } else { p })
    }

    pub fn into_picture(self) -> Picture {
        match self {
            PageData::Blocks(d) => d.decode(),
            PageData::Rgba(p) => p,
        }
    }
}

impl Page {
    pub fn load(&self) -> Result<PageData> {
        let page = PageData::parse(crate::read_file(&self.file)?)?;
        if page.size() != (self.width, self.height) {
            return Err(Error::Invalid(format!("{} and its index differ in size", self.file.display())));
        }
        Ok(page)
    }
}

/// All pages of a set and the places of its pictures.
#[derive(Clone, Debug)]
pub struct Sheets {
    pub pages: Vec<Page>,
    /// By picture number, the same numbers as in the original set.
    pub frames: Vec<Option<Frame>>,
}

// ---- the JSON files ----

#[derive(Deserialize)]
struct File {
    frames: Vec<Item>,
    meta: Meta,
}

#[derive(Deserialize)]
struct Item {
    filename: String,
    frame: Area,
    #[serde(default)]
    rotated: bool,
    #[serde(rename = "spriteSourceSize")]
    trim: Area,
    #[serde(rename = "sourceSize")]
    canvas: Size,
}

#[derive(Deserialize)]
struct Area {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

#[derive(Deserialize)]
struct Size {
    w: u32,
    h: u32,
}

#[derive(Deserialize)]
struct Meta {
    size: Size,
}

/// Read one index: the page's size and its pictures by number.
pub fn parse_index(json: &[u8], page: u16) -> Result<((u32, u32), Vec<(usize, Frame)>)> {
    let bad = |what: String| Error::Invalid(format!("sheet index: {what}"));
    let file: File = serde_json::from_slice(json).map_err(|e| bad(e.to_string()))?;
    let (width, height) = (file.meta.size.w, file.meta.size.h);
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(bad(format!("page of {width}x{height}")));
    }
    let mut out = Vec::with_capacity(file.frames.len());
    for i in file.frames {
        let number = i.filename.split('.').next().and_then(|n| n.parse::<usize>().ok());
        let Some(number) = number.filter(|&n| n < MAX_NUMBER) else {
            return Err(bad(format!("picture name {:?}", i.filename)));
        };
        // the index gives upright sizes; on the page a turned one lies on its side
        let (w, h) = if i.rotated { (i.frame.h, i.frame.w) } else { (i.frame.w, i.frame.h) };
        let rect = Rect { x: i.frame.x, y: i.frame.y, w, h };
        let trim = Rect { x: i.trim.x, y: i.trim.y, w: i.frame.w, h: i.frame.h };
        if !rect.inside(width, height) || i.canvas.w.max(i.canvas.h) > MAX_SIDE || !trim.inside(i.canvas.w, i.canvas.h) {
            return Err(bad(format!("picture {number} lies outside")));
        }
        out.push((
            number,
            Frame {
                page,
                rect,
                turned: i.rotated,
                canvas: (i.canvas.w, i.canvas.h),
                trim: (i.trim.x, i.trim.y),
            },
        ));
    }
    Ok(((width, height), out))
}

impl Sheets {
    /// Read all indexes of a folder such as `paks/20`. The pages themselves
    /// are only read by [`Page::load`].
    pub fn open(folder: &Path) -> Result<Self> {
        let io = |source| Error::Io {
            path: folder.to_owned(),
            source,
        };
        let mut files = Vec::new();
        for e in std::fs::read_dir(folder).map_err(io)? {
            let path = e.map_err(io)?.path();
            let number = path.file_stem().and_then(|s| s.to_str()?.rsplit('-').next()?.parse::<u32>().ok());
            if let (Some(n), true) = (number, path.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))) {
                files.push((n, path));
            }
        }
        files.sort();
        if files.is_empty() || files.len() > u16::MAX as usize {
            return Err(Error::Invalid(format!("no sheets in {}", folder.display())));
        }
        let mut sheets = Self {
            pages: Vec::new(),
            frames: Vec::new(),
        };
        for (i, (_, path)) in files.iter().enumerate() {
            let ((width, height), frames) = parse_index(&crate::read_file(path)?, i as u16)?;
            // the page's name in the index is not always right: take the
            // file next to it
            let file = ["dds", "png"].map(|x| path.with_extension(x)).into_iter().find(|p| p.is_file());
            let Some(file) = file else {
                return Err(Error::Invalid(format!("{} has no page", path.display())));
            };
            sheets.pages.push(Page { file, width, height });
            for (number, frame) in frames {
                if number >= sheets.frames.len() {
                    sheets.frames.resize(number + 1, None);
                }
                sheets.frames[number] = Some(frame);
            }
        }
        Ok(sheets)
    }

    pub fn frame(&self, number: usize) -> Option<&Frame> {
        self.frames.get(number)?.as_ref()
    }

    /// Read one picture from its page. Slow for many pictures: load the page
    /// once instead.
    pub fn picture(&self, number: usize) -> Result<Option<Picture>> {
        let Some(f) = self.frame(number) else {
            return Ok(None);
        };
        self.pages[f.page as usize].load()?.picture(f).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = r#"{"frames": [
        {"filename": "7.png", "frame": {"x":1,"y":2,"w":2,"h":3}, "rotated": false, "trimmed": true,
         "spriteSourceSize": {"x":4,"y":5,"w":2,"h":3}, "sourceSize": {"w":10,"h":12}},
        {"filename": "3.dds", "frame": {"x":4,"y":0,"w":2,"h":3}, "rotated": true, "trimmed": true,
         "spriteSourceSize": {"x":0,"y":0,"w":2,"h":3}, "sourceSize": {"w":2,"h":3}}],
        "meta": {"image": "x.png", "size": {"w":8,"h":8}, "scale": "1"}}"#;

    /// A folder below cargo's own for test files, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("wusel-hd-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_small_set() {
        let dir = Folder::new("set");
        let mut page = Picture::new(8, 8);
        page.set_pixel(1, 2, [1; 4]);
        // picture 3 lies on its side: its first pixel is at the top right
        page.set_pixel(6, 0, [3; 4]);
        std::fs::write(dir.0.join("5-0.json"), INDEX).unwrap();
        assert!(Sheets::open(&dir.0).is_err(), "page missing");
        std::fs::write(dir.0.join("5-0.png"), page.to_png().unwrap()).unwrap();
        let s = Sheets::open(&dir.0).unwrap();
        assert_eq!((s.pages.len(), s.frames.len()), (1, 8));
        let f = s.frame(7).unwrap();
        assert_eq!((f.trim, f.canvas, f.size()), ((4, 5), (10, 12), (2, 3)));
        assert_eq!(f.uv(&s.pages[0]), [0.125, 0.25, 0.375, 0.625]);
        assert_eq!(s.picture(7).unwrap().unwrap().pixel(0, 0), [1; 4]);
        let turned = s.picture(3).unwrap().unwrap();
        assert_eq!((turned.width, turned.height, turned.pixel(0, 0)), (2, 3, [3; 4]));
        assert!(s.picture(4).unwrap().is_none() && s.picture(999).unwrap().is_none());
        // a page of another size than the index says
        std::fs::write(dir.0.join("5-0.png"), Picture::new(4, 4).to_png().unwrap()).unwrap();
        assert!(s.picture(7).is_err());
    }

    #[test]
    fn damaged_indexes_are_refused() {
        assert_eq!(parse_index(INDEX.as_bytes(), 0).unwrap().1.len(), 2);
        for n in 0..INDEX.len() {
            assert!(parse_index(&INDEX.as_bytes()[..n], 0).is_err());
        }
        for (from, to) in [
            ("\"x\":1,", "\"x\":7,"),                 // beyond the page
            ("\"x\":1,", "\"x\":-1,"),
            ("\"x\":4,\"y\":5", "\"x\":9,\"y\":5"), // beyond the canvas
            ("7.png", "logo.png"),
            ("7.png", "4000000000.png"),
            ("{\"w\":8,", "{\"w\":4000000000,"),
            ("{\"w\":10,", "{\"w\":4000000000,"),
        ] {
            let bad = INDEX.replacen(from, to, 1);
            assert_ne!(bad, INDEX);
            assert!(parse_index(bad.as_bytes(), 0).is_err(), "{to}");
        }
    }
}
