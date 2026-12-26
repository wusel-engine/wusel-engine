// Places of the panel's parts ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! What the interface has to know about pictures, letters and texts to lay
//! itself out: sizes, but no pixels. [`crate::art`] fills it from the game's
//! files; [`Look::plain`] is a stand-in without them.

use crate::{
    fingers::FACE,
    game::Color,
    geom::{Rect, rect},
    words::Language,
};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};
use wusel_formats_s3::contents::{Building, Good, People, PictureRef, Settler};
use wusel_gpu::letters::font_with;
use wusel_players::fingers::Symbol;

/// The game has all pictures of its interface in three sizes, for the screens
/// of its time. Places are given in pixels of the middle one, where the others
/// are exactly 3/4 and 5/4 as large.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Size {
    /// 640 x 480
    Small,
    /// 800 x 600
    Medium,
    /// 1024 x 768
    Large,
}

impl Size {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Height of the screen it is made for.
    pub fn screen(self) -> i32 {
        [480, 600, 768][self as usize]
    }

    /// From pixels of the middle size to this one's.
    pub fn px(self, v: i32) -> i32 {
        (v * (3 + self as i32) + 2).div_euclid(4)
    }

    /// From pixels of the largest size to this one's.
    pub fn of_large(self, v: i32) -> i32 {
        (v * self.screen() + 384).div_euclid(768)
    }

    /// Edges are rounded one by one: what touches still touches.
    pub fn rect(self, r: Rect) -> Rect {
        let (x, y) = (self.px(r.x), self.px(r.y));
        rect(x, y, self.px(r.right()) - x, self.px(r.bottom()) - y)
    }
}

/// [`Pic::Arrow`]. Its first pixel points.
pub fn arrow(percent: u16) -> wusel_gpu::pointer::Picture {
    wusel_gpu::pointer::Picture::arrow().sized(percent.into())
}

/// A picture the interface draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pic {
    /// One white pixel, to be stretched and coloured.
    White,
    /// From the game's files.
    File(PictureRef),
    /// The same with its parts in a player's colour, without shadow.
    Colored(PictureRef, Color),
    /// The main panel, `extra` pixels higher than the original's.
    Panel { size: Size, extra: u16 },
    /// Its right edge, over the map.
    PanelEdge { size: Size, extra: u16 },
    /// The dark cloth in the panel, to be repeated.
    Cloth,
    /// Bare stone, to be repeated.
    Stone,
    /// A magnifier on the stone button of the small map's buildings.
    Magnifier(Size),
    /// The arrow that computers have for a pointer, in percent of its usual size.
    Arrow(u16),
    /// The same thing as on the map, for a player who has another look than
    /// their people's own; drawn to fit `w` x `h`. See [`crate::art::Lender`].
    Lent { look: u8, thing: Thing, w: u16, h: u16 },
    /// The stone of a button, to be repeated.
    Slab,
    /// What is on a button for fingers, in a square of this size.
    Symbol(Symbol, u16),
}

/// What a lent picture shows, with the player's colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Thing {
    House(Building, People, Color),
    /// The same as the buttons of the building menus show it: small, with a dark rim.
    HouseButton(Building, People, Color),
    Settler(Settler, People, Color),
    Good(Good),
    /// The button for ammunition in a hall of machines, `true` if it is on.
    Ammunition(Good, bool),
    /// The button of a miracle that only a guest knows, by its name in the rules.
    Miracle(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PicSize {
    pub w: i32,
    pub h: i32,
    /// From the picture's anchor to its top left.
    pub ox: i32,
    pub oy: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    /// Headlines, with serifs.
    Title,
    Text,
    Small,
    /// For names on pictures that are too long for the others.
    Tiny,
}

/// Font sizes, by [`Font`] and [`Size`].
const PX: [[i32; 3]; 4] = [[14, 18, 23], [11, 13, 16], [10, 11, 13], [8, 9, 11]];

/// The original has no letters of its own but uses the system's Times New Roman
/// and Arial. These fonts have the same widths.
pub struct Fonts {
    faces: Vec<fontdue::Font>,
    /// Widths of the letters below [`KNOWN`], by font and size.
    widths: Vec<[u8; KNOWN]>,
}

const KNOWN: usize = 0x180;
const SERIF: &[u8] = include_bytes!("../fonts/LiberationSerif-Regular.ttf");
const SANS: &[u8] = include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf");

impl std::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Fonts({})", self.faces.len())
    }
}

impl Fonts {
    /// The two built-in fonts. They have the letters of all languages of the
    /// game but Korean and Japanese; Chinese ones come from a font of the
    /// engine.
    pub fn built_in() -> Arc<Self> {
        static FONTS: OnceLock<Arc<Fonts>> = OnceLock::new();
        FONTS.get_or_init(|| Arc::new(Self::with(&[]))).clone()
    }

    /// `more`: files of fonts (and for collections, which one) for letters the
    /// built-in ones lack, best first. Those that cannot be read are left out.
    pub fn with(more: &[(&[u8], u32)]) -> Self {
        let open = |(data, index): &(&[u8], u32)| {
            let settings = fontdue::FontSettings { collection_index: *index, ..Default::default() };
            fontdue::Font::from_bytes(*data, settings).ok()
        };
        let faces: Vec<_> = [(SERIF, 0), (SANS, 0)].iter().chain(more).filter_map(open).collect();
        let mut fonts = Self { faces, widths: Vec::new() };
        for (font, size) in [Font::Title, Font::Text, Font::Small, Font::Tiny].into_iter().flat_map(|f| Size::ALL.map(|s| (f, s))) {
            let mut widths = [0; KNOWN];
            for (code, w) in widths.iter_mut().enumerate() {
                let c = char::from_u32(code as u32).unwrap_or(' ');
                *w = fonts.measure(font, size, c).clamp(0, 255) as u8;
            }
            fonts.widths.push(widths);
        }
        fonts
    }

    /// The face that has the letter, and the letter; a question mark if none has.
    fn face(&self, font: Font, c: char) -> (Option<&fontdue::Font>, char) {
        let first = (font != Font::Title) as usize;
        let has = |i: &usize| self.faces.get(*i).is_some_and(|f| f.lookup_glyph_index(c) != 0);
        let mut order = [first].into_iter().chain(2..self.faces.len()).chain([1 - first]);
        match order.find(has) {
            Some(i) => (self.faces.get(i), c),
            None => match font_with(c) {
                Some(f) => (Some(f), c),
                None => (self.faces.get(first), if c.is_whitespace() { ' ' } else { '?' }),
            },
        }
    }

    pub fn has(&self, font: Font, c: char) -> bool {
        self.face(font, c).1 == c
    }

    fn measure(&self, font: Font, size: Size, c: char) -> i32 {
        if c.is_control() {
            return 0;
        }
        let (face, c) = self.face(font, c);
        let px = PX[font as usize][size as usize] as f32;
        face.map_or(0, |f| f.metrics(c, px).advance_width.round() as i32)
    }

    /// How far to the next letter.
    pub fn advance(&self, font: Font, size: Size, c: char) -> i32 {
        let known = self.widths.get(font as usize * 3 + size as usize);
        match known.and_then(|w| w.get(c as usize)) {
            Some(w) => *w as i32,
            None => self.measure(font, size, c),
        }
    }

    /// The letter as shades of grey, `scale` times enlarged: left, top (from
    /// the base line, up is negative), width, height, pixels.
    pub fn draw(&self, font: Font, size: Size, scale: u32, c: char) -> (i32, i32, u32, u32, Vec<u8>) {
        let (face, c) = self.face(font, c);
        let px = (PX[font as usize][size as usize] * scale as i32) as f32;
        let Some(f) = face else { return (0, 0, 0, 0, Vec::new()) };
        let (m, grey) = f.rasterize(c, px);
        let top = -(m.ymin + m.height as i32);
        (m.xmin, top, m.width as u32, m.height as u32, grey)
    }
}

/// The game's texts in one language, as they are in the files 08, 09 and 99.
#[derive(Debug, Clone, Default)]
pub struct Texts {
    pub game: Vec<String>,
    pub menus: Vec<String>,
    pub settings: Vec<String>,
}

fn nth(list: &[String], n: u16) -> &str {
    list.get(n as usize).map_or("?", String::as_str).trim()
}

impl Texts {
    pub fn game(&self, n: u16) -> &str {
        nth(&self.game, n)
    }

    pub fn menu(&self, n: u16) -> &str {
        nth(&self.menus, n)
    }

    pub fn setting(&self, n: u16) -> &str {
        nth(&self.settings, n)
    }
}

/// Puts values into a text with `%u` or `%s`; `%%` is a percent sign.
pub fn fill<T: AsRef<str>>(text: &str, values: &[T]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut values = values.iter();
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match rest.next() {
            Some('u' | 's' | 'd') => out.push_str(values.next().map_or("", |v| v.as_ref())),
            Some('%') => out.push('%'),
            Some(other) => out.extend(['%', other]),
            None => out.push('%'),
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct Look {
    pub sizes: HashMap<Pic, PicSize>,
    pub fonts: Arc<Fonts>,
    pub texts: Texts,
    pub language: Language,
}

impl Look {
    /// Numbers in place of the game's texts and one size for all pictures. For
    /// tests without the game's files.
    pub fn plain() -> Self {
        let text = |list: &str, count: usize| (0..count).map(|n| format!("{list} {n}")).collect();
        let mut texts = Texts { game: text("Text", 400), menus: text("Menu", 380), settings: text("Set", 45) };
        for (n, t) in [(239, "> %u %% Carriers"), (240, "< %u %% Diggers"), (241, "< %u %% Builders")] {
            texts.game[n] = t.into();
        }
        texts.game[271] = "Offensive: %u%%".into();
        texts.game[272] = "Divine Promotion: %u%%".into();
        // The only button whose place depends on its picture.
        let chat = |(n, w, h)| (Pic::File(PictureRef::gui(3, n)), PicSize { w, h, ox: 0, oy: 0 });
        let sizes = [(318, 18, 15), (319, 24, 20), (320, 30, 25)].map(chat).into();
        Self { sizes, fonts: Fonts::built_in(), texts, language: Language::English }
    }

    pub fn size(&self, pic: Pic) -> PicSize {
        let of = |w, h| PicSize { w, h, ox: 0, oy: 0 };
        match pic {
            Pic::White => of(1, 1),
            Pic::Panel { size, extra } => of(panel(size).width, panel(size).main_height + extra as i32),
            Pic::PanelEdge { size, extra } => of(8, panel(size).main_height + extra as i32),
            Pic::Cloth => of(2 * CLOTH.w, 2 * CLOTH.h),
            Pic::Stone => of(2 * STONE.w, 2 * STONE.h),
            Pic::Magnifier(size) => of(panel(size).map_button.0, panel(size).map_button.1),
            Pic::Arrow(percent) => {
                let (w, h) = arrow(percent).size;
                of(w as i32, h as i32)
            }
            Pic::Colored(p, _) => self.sizes.get(&Pic::File(p)).copied().unwrap_or(of(24, 24)),
            Pic::File(_) => self.sizes.get(&pic).copied().unwrap_or(of(24, 24)),
            Pic::Lent { w, h, .. } => of(w as i32, h as i32),
            Pic::Slab => of(2 * FACE.w, 2 * FACE.h),
            Pic::Symbol(_, side) => of(side.into(), side.into()),
        }
    }

    pub fn knows(&self, pic: Pic) -> bool {
        match pic {
            Pic::Colored(p, _) => self.sizes.contains_key(&Pic::File(p)),
            Pic::File(_) => self.sizes.contains_key(&pic),
            _ => true,
        }
    }

    pub fn height(&self, font: Font, size: Size) -> i32 {
        let px = PX[font as usize][size as usize];
        px + (px + 4) / 7
    }

    /// From the top of a line to the feet of its letters.
    pub fn base(&self, font: Font, size: Size) -> i32 {
        let px = PX[font as usize][size as usize];
        (px * 9 + 5) / 10
    }

    pub fn width(&self, font: Font, size: Size, text: &str) -> i32 {
        text.chars().map(|c| self.fonts.advance(font, size, c)).sum()
    }

    /// `text` as far as it fits into `width`, with dots if something is
    /// missing.
    pub fn shorten(&self, font: Font, size: Size, text: &str, width: i32) -> String {
        if self.width(font, size, text) <= width {
            return text.to_string();
        }
        let room = width - self.width(font, size, "...");
        let mut out = String::new();
        let mut used = 0;
        for c in text.chars() {
            used += self.fonts.advance(font, size, c);
            if used > room {
                break;
            }
            out.push(c);
        }
        out.truncate(out.trim_end().len());
        out + "..."
    }

    /// Breaks `text` into lines of at most `width`. A word that is too long
    /// for a line is cut. Japanese may be broken between any two letters.
    pub fn wrap(&self, font: Font, size: Size, text: &str, width: i32) -> Vec<String> {
        let mut lines = Vec::new();
        for part in text.split('\n') {
            let mut line = String::new();
            let mut used = 0;
            // Where the line can be broken: bytes and width so far.
            let mut gap: Option<(usize, i32)> = None;
            for c in part.trim().chars() {
                let w = self.fonts.advance(font, size, c);
                if used + w > width && !line.is_empty() {
                    if c == ' ' {
                        lines.push(std::mem::take(&mut line));
                        (used, gap) = (0, None);
                        continue;
                    }
                    let (at, before) = gap.unwrap_or((line.len(), used));
                    let rest = line.split_off(at);
                    lines.push(std::mem::replace(&mut line, rest.trim_start().to_string()));
                    // The space at the break is gone.
                    used -= before;
                    if rest.starts_with(' ') {
                        used -= self.fonts.advance(font, size, ' ');
                    }
                    gap = None;
                }
                if c == ' ' || (c as u32) >= 0x3000 && (c as u32) < 0xA000 {
                    gap = Some((line.len(), used));
                }
                line.push(c);
                used += w;
            }
            lines.push(line.trim_end().to_string());
        }
        lines
    }
}

/// The piece of the panel's cloth and of stone that is mirrored and repeated.
pub(crate) const CLOTH: Rect = rect(40, 104, 108, 256);
pub(crate) const STONE: Rect = rect(290, 110, 256, 256);

/// Places in the panel at the left of the screen, in its own size's pixels.
#[derive(Debug, Clone, Copy)]
pub struct PanelPlaces {
    pub width: i32,
    /// Part with the small map, and the wedge that covers the map's right edge.
    pub map_height: i32,
    pub wedge: i32,
    pub chat: (i32, i32),
    pub land: (i32, i32),
    pub settlers: (i32, i32),
    pub buildings: (i32, i32),
    /// Ours, below them on the same slope.
    pub help: (i32, i32),
    pub map_button: (i32, i32),
    /// The small map: its left lower corner and its whole size.
    pub map: Rect,
    /// The part below; places from here on are relative to it.
    pub main_height: i32,
    /// First main tab, its size, distance to the next.
    pub main: Rect,
    pub main_step: i32,
    pub tab: Rect,
    pub tab_step: i32,
    pub page: Rect,
    /// Relative to the lower edge.
    pub menu: Rect,
    pub message: Rect,
}

/// From JSettlers; the map's buttons in the small size as in a picture of the
/// original in the manual.
pub fn panel(size: Size) -> PanelPlaces {
    match size {
        Size::Small => PanelPlaces {
            width: 136,
            map_height: 142,
            wedge: 71,
            chat: (5, 10),
            land: (35, 13),
            settlers: (26, 31),
            buildings: (16, 50),
            help: (7, 69),
            map_button: (18, 15),
            map: rect(4, 10, 192, 128),
            main_height: 338,
            main: rect(9, 14, 33, 32),
            main_step: 42,
            tab: rect(10, 46, 27, 24),
            tab_step: 29,
            page: rect(9, 77, 118, 216),
            menu: rect(9, -36, 18, 27),
            message: rect(30, -36, 24, 24),
        },
        Size::Medium => PanelPlaces {
            width: 176,
            map_height: 170,
            wedge: 84,
            chat: (5, 5),
            land: (44, 9),
            settlers: (32, 32),
            buildings: (22, 55),
            help: (12, 78),
            map_button: (24, 20),
            map: rect(8, 5, 240, 160),
            main_height: 430,
            main: rect(9, 5, 44, 44),
            main_step: 56,
            tab: rect(9, 49, 36, 32),
            tab_step: 40,
            page: rect(10, 91, 157, 288),
            menu: rect(8, -42, 24, 36),
            message: rect(38, -39, 32, 32),
        },
        Size::Large => PanelPlaces {
            width: 216,
            map_height: 224,
            wedge: 117,
            chat: (8, 8),
            land: (57, 13),
            settlers: (41, 43),
            buildings: (25, 72),
            help: (9, 101),
            map_button: (30, 25),
            map: rect(4, 8, 314, 208),
            main_height: 544,
            main: rect(10, 9, 55, 55),
            main_step: 70,
            tab: rect(10, 64, 45, 40),
            tab_step: 49,
            page: rect(9, 115, 197, 360),
            menu: rect(10, -53, 30, 45),
            message: rect(45, -53, 40, 40),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_lines() {
        let l = Look::plain();
        let (f, s) = (Font::Title, Size::Small);
        let lines = l.wrap(f, s, "one two three\nfour  fivefivefivefivefive", 60);
        assert!(lines.iter().all(|t| l.width(f, s, t) <= 60), "{lines:?}");
        assert_eq!(lines.concat().replace(' ', ""), "onetwothreefourfivefivefivefivefive");
        assert_eq!(lines[0], "one two");
        assert_eq!(l.wrap(f, s, "", 50), [""]);
        // Narrower than any letter: still ends.
        assert_eq!(l.wrap(f, s, "abc", 1).len(), 3);
        let t = l.shorten(f, s, "a rather long text", 70);
        assert!(t.ends_with("...") && l.width(f, s, &t) <= 70);
    }

    #[test]
    fn fills_texts() {
        assert_eq!(fill("> %u %% Carriers", &["20"]), "> 20 % Carriers");
        assert_eq!(fill("%s left", &["Ann"]), "Ann left");
        assert_eq!(fill::<&str>("%u and 5%", &[]), " and 5%");
    }

    #[test]
    fn sizes() {
        for s in Size::ALL {
            let p = panel(s);
            assert_eq!(p.map_height + p.main_height, s.screen());
            let page = s.rect(rect(0, 0, 157, 288));
            assert!((page.w - p.page.w).abs() <= 1 && page.h == p.page.h, "{page:?}");
        }
        // Neighbours stay neighbours.
        let (a, b) = (rect(3, 4, 24, 24), rect(27, 4, 5, 24));
        for s in Size::ALL {
            assert_eq!(s.rect(a).right(), s.rect(b).x);
        }
    }

    #[test]
    fn letters() {
        let f = Fonts::built_in();
        for c in "AZażółćęśńźŁßäéñ¿ç".chars() {
            assert!(f.has(Font::Title, c) && f.has(Font::Text, c), "{c}");
        }
        assert!(!f.has(Font::Text, '한'));
        assert!(f.has(Font::Text, '人') && f.advance(Font::Text, Size::Small, '人') > 8);
        assert!(f.advance(Font::Title, Size::Large, 'W') > f.advance(Font::Title, Size::Small, 'W'));
        let (_, top, w, h, grey) = f.draw(Font::Text, Size::Medium, 2, 'H');
        assert!(top < 0 && (w * h) as usize == grey.len() && h > 10);
    }
}
