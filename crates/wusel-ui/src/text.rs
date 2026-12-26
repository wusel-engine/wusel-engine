//! Fonts and lines of text: a chain of fonts per character, wrapping,
//! shrinking to a minimum, emphasis, digits of one width.
//!
//! Sizes are whole pixels, so that a glyph is drawn once and used again.

use crate::letters::Letters;
use std::{
    borrow::Cow,
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
    rc::Rc,
};

/// One character at its place. `y` is the baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub face: u16,
    pub index: u16,
    pub size: u16,
    pub x: f32,
    pub y: f32,
    /// Belongs to an emphasised part.
    pub strong: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub from: usize,
    pub to: usize,
    pub w: f32,
}

/// Text cut into lines; every line begins at x 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub glyphs: Vec<Glyph>,
    pub lines: Vec<Line>,
    pub w: f32,
    pub h: f32,
    pub line_h: f32,
    pub size: f32,
    /// Everything is visible and no word was cut.
    pub fits: bool,
}

/// How a text is set, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub chain: u16,
    pub strong: u16,
    pub size: f32,
    pub min: f32,
    /// Distance of the lines, as a part of the size.
    pub line: f32,
    /// Added between letters, as a part of the size.
    pub gap: f32,
    /// All digits get the same width.
    pub even_digits: bool,
}

#[derive(Clone)]
struct Face {
    name: String,
    font: Rc<Option<Letters>>,
}

#[derive(Clone)]
struct Chain {
    names: String,
    /// The font, and whether it has to be made bolder.
    faces: Vec<(u16, bool)>,
    cap: f32,
    digit: f32,
}

#[derive(Clone, Copy)]
struct Info {
    face: u16,
    index: u16,
    /// Per pixel of size, `scale` included.
    advance: f32,
    scale: f32,
    fake_bold: bool,
}

struct Unit {
    ch: char,
    info: Info,
    strong: bool,
    advance: f32,
}

/// Hashes our own texts and numbers, which are looked up many hundred times for every page: a few
/// times as quick as the usual one, which has to withstand people who mean harm.
#[derive(Clone, Copy, Default)]
pub struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut b = [0; 8];
            b[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(b));
        }
    }

    fn write_u8(&mut self, x: u8) {
        self.write_u64(x.into());
    }

    fn write_u32(&mut self, x: u32) {
        self.write_u64(x.into());
    }

    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }

    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
}

pub type Quickly = BuildHasherDefault<Quick>;

type Key = (Rc<str>, bool, [u32; 6], u32, u32, u16);
/// A text, whether it is rich, and what of its style matters for widths.
type WideKey = (Rc<str>, bool, [u32; 4]);

/// All fonts, and what has been measured with them.
#[derive(Clone, Default)]
pub struct Fonts {
    faces: Vec<Face>,
    chains: Vec<Chain>,
    infos: HashMap<(u16, char), Info>,
    laid: HashMap<Key, Rc<Laid>, Quickly>,
    /// Widths of whole texts and of their longest words.
    wide: HashMap<WideKey, (f32, f32), Quickly>,
    /// The language writes one and a half as `1,5`.
    pub(crate) comma: bool,
}

/// Characters that may be followed by a new line without a space.
fn ideograph(c: char) -> bool {
    matches!(c as u32, 0x2e80..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xffef)
}

/// Never at the beginning of a line.
fn closes(c: char) -> bool {
    "，。！？、；：）》」』】〕”’…—·～,.!?;:)]}%»›".contains(c)
}

/// Never at the end of a line.
fn opens(c: char) -> bool {
    "（《「『【〔“‘([{«‹¿¡".contains(c)
}

/// A line may end between these two.
fn breaks(a: char, b: char) -> bool {
    if a == '\u{ad}' || a == '\u{200b}' {
        return true;
    }
    if matches!(a, '-' | '–' | '/' | '+') && b.is_alphabetic() {
        return true;
    }
    (ideograph(a) || ideograph(b)) && !closes(b) && !opens(a)
}

/// How many cells a letter takes where all have one width.
pub fn cells(c: char) -> usize {
    match c {
        '\t' => 2,
        '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' => 2,
        '\u{fe30}'..='\u{fe6f}' | '\u{ff00}'..='\u{ff60}' | '\u{ffe0}'..='\u{ffe6}' => 2,
        '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}' => 0,
        _ => 1,
    }
}

/// Fonts whose usual letters have been read, for whoever does that in a thread of its own:
/// [`Fonts`] stay in one.
pub struct Faces(Vec<(String, Option<Letters>)>);

impl Faces {
    pub fn read(all: Vec<(String, Cow<'static, [u8]>)>) -> Self {
        Self(all.into_iter().map(|(name, bytes)| (name, Letters::new(bytes).inspect(Letters::usual))).collect())
    }
}

impl Fonts {
    /// Those that are not there yet.
    pub fn take(&mut self, faces: Faces) {
        for (name, font) in faces.0 {
            if !self.has(&name) {
                self.put(name, font);
            }
        }
    }

    pub fn add(&mut self, name: &str, bytes: impl Into<Cow<'static, [u8]>>) {
        self.put(name.into(), Letters::new(bytes.into()));
    }

    fn put(&mut self, name: String, font: Option<Letters>) {
        self.faces.push(Face { name, font: Rc::new(font) });
        self.chains.clear();
        self.infos.clear();
        self.laid.clear();
        self.wide.clear();
    }

    pub fn has(&self, name: &str) -> bool {
        self.faces.iter().any(|f| f.name == name)
    }

    /// None of the fonts can draw this character.
    pub fn lacks(&self, c: char) -> bool {
        !c.is_whitespace()
            && !c.is_control()
            && !matches!(c, '\u{ad}' | '\u{200b}')
            && !(0..self.faces.len() as u16).any(|f| self.font(f).is_some_and(|f| f.lookup_glyph_index(c) != 0))
    }

    pub fn font(&self, face: u16) -> Option<&Letters> {
        self.faces.get(face as usize)?.font.as_ref().as_ref()
    }

    /// Letters that have been read of all fonts together.
    pub fn letters(&self) -> usize {
        self.faces.iter().filter_map(|f| f.font.as_ref().as_ref()).map(Letters::count).sum()
    }

    /// Read what a text needs at once.
    fn read(&self, chain: u16, text: &str) {
        let known = |c: &char| self.infos.contains_key(&(chain, *c));
        let mut left: Vec<char> = text.chars().filter(|c| !known(c)).collect();
        let Some(ch) = self.chains.get(chain as usize).filter(|_| !left.is_empty()) else { return };
        for f in &ch.faces {
            let Some(font) = self.font(f.0) else { continue };
            let mut here = Vec::new();
            left.retain(|c| {
                let g = font.lookup_glyph_index(*c);
                here.extend((g != 0).then_some(g));
                g == 0
            });
            font.want(here.into_iter());
            if left.is_empty() {
                break;
            }
        }
    }

    /// Fonts by name, separated by commas; a character comes from the first
    /// that has it. An exclamation mark behind a name: draw it bolder, for
    /// fonts that have no bold cut of their own.
    pub fn chain(&mut self, names: &str) -> u16 {
        if let Some(i) = self.chains.iter().position(|c| c.names == names) {
            return i as u16;
        }
        let mut faces = Vec::new();
        for n in names.split(',').map(str::trim) {
            let (n, bold) = n.strip_suffix('!').map_or((n, false), |n| (n, true));
            if let Some(i) = self.faces.iter().position(|f| f.name == n) {
                faces.push((i as u16, bold));
            }
        }
        if faces.is_empty() && !self.faces.is_empty() {
            faces.push((0, false));
        }
        let first = faces.first().and_then(|f| self.font(f.0));
        let cap = first.map_or(0.7, cap_height);
        let digit = first.map_or(0.5, |f| ('0'..='9').map(|c| f.metrics(c, 100.0).advance_width / 100.0).fold(0.0, f32::max));
        self.chains.push(Chain { names: names.into(), faces, cap, digit });
        self.chains.len() as u16 - 1
    }

    /// Height of capital letters, as a part of the size.
    pub fn cap(&self, chain: u16) -> f32 {
        self.chains.get(chain as usize).map_or(0.7, |c| c.cap)
    }

    fn info(&mut self, chain: u16, c: char) -> Info {
        if let Some(i) = self.infos.get(&(chain, c)) {
            return *i;
        }
        // a font without the special spaces has the width of the usual one (another font's, or its
        // box for what is missing, leaves a hole before a French question mark)
        if matches!(c, '\u{a0}' | '\u{202f}' | '\u{2009}') {
            let first = self.chains[chain as usize].faces.first().and_then(|f| self.font(f.0));
            if first.is_some_and(|f| f.lookup_glyph_index(c) == 0) {
                let usual = self.info(chain, ' ');
                let part = if c == '\u{a0}' { 1.0 } else { 0.6 };
                let info = Info { advance: usual.advance * part, ..usual };
                self.infos.insert((chain, c), info);
                return info;
            }
        }
        let ch = &self.chains[chain as usize];
        let has = |f: &(u16, bool)| self.font(f.0).is_some_and(|x| x.lookup_glyph_index(c) != 0);
        let (face, fake_bold) = ch.faces.iter().find(|f| has(f)).or(ch.faces.first()).copied().unwrap_or((0, false));
        let info = match self.font(face) {
            Some(f) => {
                let index = f.lookup_glyph_index(c);
                // letters of another font get the height of the first one's
                let scale = if Some(face) == ch.faces.first().map(|f| f.0) {
                    1.0
                } else if ideograph(c) {
                    let h = f.metrics('国', 100.0).height as f32 / 100.0;
                    if h > 0.0 { (ch.cap * 1.22 / h).clamp(0.85, 1.15) } else { 1.0 }
                } else {
                    (ch.cap / cap_height(f)).clamp(0.8, 1.2)
                };
                let advance = f.metrics_indexed(index, 100.0).advance_width / 100.0 * scale;
                Info { face, index, advance, scale, fake_bold }
            }
            None => Info { face, index: 0, advance: 0.5, scale: 1.0, fake_bold: false },
        };
        self.infos.insert((chain, c), info);
        info
    }

    fn units(&mut self, text: &str, rich: bool, s: &Style) -> Vec<Unit> {
        let mut out: Vec<Unit> = Vec::with_capacity(text.len());
        let (mut strong, mut escaped) = (false, false);
        let digit = self.chains.get(s.chain as usize).map_or(0.5, |c| c.digit);
        self.read(s.chain, text);
        if rich && text.contains('*') {
            self.read(s.strong, text);
        }
        for ch in text.chars() {
            if rich && !escaped {
                match ch {
                    '*' => {
                        strong = !strong;
                        continue;
                    }
                    '\\' => {
                        escaped = true;
                        continue;
                    }
                    _ => {}
                }
            }
            escaped = false;
            let ch = if ch == '\t' { ' ' } else { ch };
            let info = self.info(if strong { s.strong } else { s.chain }, ch);
            let mut advance = if matches!(ch, '\u{ad}' | '\u{200b}' | '\n') { 0.0 } else { info.advance + s.gap };
            if s.even_digits && ch.is_ascii_digit() {
                advance = digit;
            } else if let Some(before) = out.last_mut()
                && before.info.face == info.face
                && !(s.even_digits && before.ch.is_ascii_digit())
                && let Some(k) = self.font(info.face).and_then(|f| f.horizontal_kern_indexed(before.info.index, info.index, 100.0))
            {
                before.advance += k / 100.0;
            }
            out.push(Unit { ch, info, strong, advance });
        }
        out
    }

    /// How wide a letter is, as a part of the size.
    pub fn advance(&mut self, chain: u16, c: char) -> f32 {
        self.info(chain, c).advance
    }

    /// Letters in cells `w` wide, each in the middle of its own; the first cell begins at 0, and
    /// `y` is where the letters stand.
    pub fn in_cells(&mut self, chain: u16, text: &str, size: f32, w: f32, y: f32) -> Vec<Glyph> {
        self.read(chain, text);
        let mut out = Vec::with_capacity(text.len());
        let mut cell = 0;
        for c in text.chars() {
            let wide = cells(c);
            if !c.is_whitespace() && wide > 0 {
                let i = self.info(chain, c);
                let x = cell as f32 * w + (wide as f32 * w - i.advance * size) / 2.0;
                out.push(Glyph { face: i.face, index: i.index, size: (size * i.scale).round() as u16, x, y, strong: false });
            }
            cell += wide;
        }
        out
    }

    /// The width of a text in one line, at its full size.
    pub fn width(&mut self, text: &str, rich: bool, s: &Style) -> f32 {
        let part = |l: &str, me: &mut Fonts| me.units(l, rich, s).iter().map(|u| u.advance).sum::<f32>() * s.size;
        text.split('\n').map(|l| part(l, self)).fold(0.0, f32::max).ceil()
    }

    /// The width of the longest word at full size.
    pub fn word(&mut self, text: &str, rich: bool, s: &Style) -> f32 {
        let units = self.units(text, rich, s);
        let (mut most, mut now) = (0.0f32, 0.0);
        for i in 0..units.len() {
            if units[i].ch.is_whitespace() {
                now = 0.0;
                continue;
            }
            now += units[i].advance;
            most = most.max(now);
            if units.get(i + 1).is_some_and(|n| breaks(units[i].ch, n.ch)) {
                now = 0.0;
            }
        }
        (most * s.size).ceil()
    }

    /// `width` and `word` of a text that is measured again and again: every page is laid out anew
    /// after every change, and most of its texts are the same.
    pub fn widths(&mut self, text: &Rc<str>, rich: bool, s: &Style) -> (f32, f32) {
        let bits = [s.chain as u32 | (s.strong as u32) << 16, s.size.to_bits(), s.gap.to_bits(), s.even_digits as u32];
        let key = (text.clone(), rich, bits);
        if let Some(w) = self.wide.get(&key) {
            return *w;
        }
        if self.wide.len() > 4000 {
            self.wide.clear();
        }
        let w = (self.width(text, rich, s), self.word(text, rich, s));
        self.wide.insert(key, w);
        w
    }

    /// Cut into at most `most` lines (0: any number) of width `w`, smaller
    /// down to the minimum if needed.
    pub fn lay(&mut self, text: &Rc<str>, rich: bool, s: &Style, w: f32, most: u16) -> Rc<Laid> {
        let bits = [
            s.chain as u32 | (s.strong as u32) << 16,
            s.size.to_bits(),
            s.min.to_bits(),
            s.line.to_bits(),
            s.gap.to_bits(),
            s.even_digits as u32,
        ];
        let key = (text.clone(), rich, bits, (w.min(1e6) * 4.0) as u32, 0, most);
        if let Some(l) = self.laid.get(&key) {
            return l.clone();
        }
        if self.laid.len() > 4000 {
            self.laid.clear();
        }
        let units = self.units(text, rich, s);
        let mut size = s.size.round().max(1.0);
        let min = s.min.round().clamp(1.0, size);
        let (mut lines, mut whole) = cut(&units, w / size);
        let fits = |lines: &[(usize, usize, f32)], whole| whole && (most == 0 || lines.len() <= most as usize);
        while !fits(&lines, whole) && size > min {
            size -= 1.0;
            (lines, whole) = cut(&units, w / size);
        }
        let ok = fits(&lines, whole);
        if most == 1 && !ok {
            // one line stays one line, however long
            (lines, _) = cut(&units, f32::INFINITY);
        }
        if most > 0 {
            lines.truncate(most as usize);
        }
        let laid = Rc::new(self.set(&units, &lines, s, size, ok));
        self.laid.insert(key, laid.clone());
        laid
    }

    /// What somebody writes, cut into lines no wider than `w`: the number of the first letter of each,
    /// and the line. Nothing is left out, so that a caret can stand everywhere: a space at the end of a
    /// line belongs to it.
    pub fn wrap(&mut self, text: &str, s: &Style, w: f32) -> Vec<(usize, String)> {
        let mut lines = Vec::new();
        let (mut first, mut line, mut wide) = (0, String::new(), 0.0);
        let mut count = 0;
        for word in text.split_inclusive(' ') {
            let own = self.width(word.trim_end(), false, s);
            if !line.is_empty() && wide + own > w {
                lines.push((first, std::mem::take(&mut line)));
                (first, wide) = (count, 0.0);
            }
            if own <= w {
                line.push_str(word);
                count += word.chars().count();
                wide = self.width(&format!("{line}|"), false, s) - self.width("|", false, s);
                continue;
            }
            // a word that is too long, or a language without spaces
            for c in word.chars() {
                let next = self.width(c.encode_utf8(&mut [0; 4]), false, s);
                if !line.is_empty() && wide + next > w && c != ' ' {
                    lines.push((first, std::mem::take(&mut line)));
                    (first, wide) = (count, 0.0);
                }
                line.push(c);
                count += 1;
                wide += next;
            }
        }
        lines.push((first, line));
        lines
    }

    /// As much of a text as so many lines hold, for what can be read elsewhere as a whole: its
    /// first sentences, a single one in smaller letters if need be, else its first words.
    pub fn begin(&mut self, text: &Rc<str>, s: &Style, w: f32, most: u16) -> Rc<Laid> {
        let bits = [s.chain as u32, s.size.to_bits(), s.min.to_bits(), s.line.to_bits(), s.gap.to_bits(), s.even_digits as u32];
        let key = (text.clone(), false, bits, (w.min(1e6) * 4.0) as u32, 1, most);
        if let Some(l) = self.laid.get(&key) {
            return l.clone();
        }
        let (large, small) = (Style { min: s.size, ..*s }, Style { size: s.min, ..*s });
        let mut fits = |t: &str, s: &Style| {
            let units = self.units(t, false, s);
            let (lines, whole) = cut(&units, w / s.size.round().max(1.0));
            whole && lines.len() <= most as usize
        };
        let laid = if let Some(t) = begun(text, |t| fits(t, &large)) {
            (Rc::from(t), large)
        } else if let Some(t) = begun(text, |t| fits(t, &small)) {
            (Rc::from(t), *s)
        } else {
            let ends = text.char_indices().rev().filter(|c| matches!(c.1, ' ' | '，' | '、'));
            let mut words = ends.map(|c| format!("{}…", text[..c.0].trim_end_matches([' ', ',', ':', ';', '，', '、'])));
            words.find(|t| fits(t, &large)).map_or_else(|| (text.clone(), *s), |t| (t.into(), large))
        };
        let laid = self.lay(&laid.0, false, &laid.1, w, most);
        self.laid.insert(key, laid.clone());
        laid
    }

    fn set(&self, units: &[Unit], lines: &[(usize, usize, f32)], s: &Style, size: f32, fits: bool) -> Laid {
        let line_h = (size * s.line).ceil();
        let cap = self.cap(s.chain);
        let digit = self.chains.get(s.chain as usize).map_or(0.5, |c| c.digit);
        let mut out = Laid { line_h, size, fits, h: line_h * lines.len() as f32, ..Laid::default() };
        for (n, &(from, to, w)) in lines.iter().enumerate() {
            // capitals stand in the middle of the line
            let y = (n as f32 * line_h + (line_h + cap * size) / 2.0).round();
            let (mut x, first) = (0.0, out.glyphs.len());
            for u in &units[from..to] {
                let mut at = x;
                if s.even_digits && u.ch.is_ascii_digit() {
                    at += (digit - u.info.advance).max(0.0) / 2.0 * size;
                }
                if !u.ch.is_whitespace() && !matches!(u.ch, '\u{ad}' | '\u{200b}') {
                    let g = Glyph {
                        face: u.info.face,
                        index: u.info.index,
                        size: (size * u.info.scale).round() as u16,
                        x: at,
                        y,
                        strong: u.strong,
                    };
                    out.glyphs.push(g);
                    if u.info.fake_bold {
                        out.glyphs.push(Glyph { x: at + (size / 26.0).max(0.75), ..g });
                    }
                }
                x += u.advance * size;
            }
            let w = w * size;
            out.lines.push(Line { from: first, to: out.glyphs.len(), w });
            out.w = out.w.max(w);
        }
        out
    }

    /// How many texts are kept (for tests).
    pub fn kept(&self) -> usize {
        self.laid.len()
    }
}

fn cap_height(f: &Letters) -> f32 {
    let h = f.metrics('H', 200.0).height as f32 / 200.0;
    if h > 0.0 { h } else { 0.7 }
}

/// The whole sentences at the beginning of a text, as many as fit; else what
/// stands before a colon. `None`: not even that.
pub fn begun(text: &str, mut fits: impl FnMut(&str) -> bool) -> Option<&str> {
    let ends = |marks: &'static [char]| text.char_indices().filter(move |c| marks.contains(&c.1)).map(|c| (c.0, c.0 + c.1.len_utf8()));
    // (a point between two digits, in a name or after a letter that stands for a word is no end)
    let letter = |t: &str| t.rsplit([' ', '(']).next().is_some_and(|w| w.chars().count() == 1 && w.chars().all(|c| c.is_alphabetic() && c != 'I' && c != 'V'));
    let whole = |at: &(usize, usize)| text[at.1..].is_empty() || !text[..at.1].ends_with('.') || text[at.1..].starts_with(' ') && !letter(&text[..at.0]);
    let told = ends(&['.', '!', '?', '。', '！', '？']).filter(whole).map(|e| &text[..e.1]).chain([text]).take_while(|t| fits(t)).last();
    told.or_else(|| ends(&[':', ';', '：', '；']).map(|e| &text[..e.0]).take_while(|t| fits(t)).last())
}

/// Lines as (from, to, width) for a width given in parts of the size, and
/// whether no word had to be cut.
fn cut(units: &[Unit], w: f32) -> (Vec<(usize, usize, f32)>, bool) {
    let mut lines = Vec::new();
    let mut whole = true;
    let (mut from, mut i, mut x) = (0, 0, 0.0);
    // the last place where the line may end: its end, the next begin, width
    let mut chance: Option<(usize, usize, f32)> = None;
    while i < units.len() {
        let u = &units[i];
        if u.ch == '\n' {
            lines.push((from, i, x));
            (from, i, x, chance) = (i + 1, i + 1, 0.0, None);
            continue;
        }
        if u.ch.is_whitespace() && u.ch != '\u{a0}' && u.ch != '\u{202f}' {
            // spaces at the end of a line hang over
            chance = Some((i, i + 1, x));
            x += u.advance;
            i += 1;
            continue;
        }
        if x + u.advance > w + 0.001 && i > from {
            match chance.take() {
                Some((end, next, wide)) => {
                    lines.push((from, end, wide));
                    from = next;
                }
                None => {
                    whole = false;
                    lines.push((from, i, x));
                    from = i;
                }
            }
            x = units[from..i].iter().map(|u| u.advance).sum();
            continue;
        }
        x += u.advance;
        i += 1;
        if units.get(i).is_some_and(|n| breaks(u.ch, n.ch)) {
            chance = Some((i, i, x));
        }
    }
    if from < units.len() || lines.is_empty() {
        lines.push((from, units.len(), x));
    }
    whole &= lines.iter().all(|l| l.2 <= w + 0.01);
    (lines, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> (Fonts, Style) {
        let mut f = Fonts::default();
        let read = |n: &str| std::fs::read(format!("{}/../../assets/fonts/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        f.add("regular", read("LiberationSans-Regular.ttf"));
        f.add("bold", read("LiberationSans-Bold.ttf"));
        f.add("chinese", read("NotoSansSC-Subset.otf"));
        let (chain, strong) = (f.chain("regular, chinese"), f.chain("bold, chinese!"));
        (f, Style { chain, strong, size: 30.0, min: 20.0, line: 1.3, gap: 0.0, even_digits: false })
    }

    /// What stands in every line.
    fn lines(f: &mut Fonts, s: &Style, text: &str, w: f32) -> Vec<String> {
        let units = f.units(text, false, s);
        let (lines, _) = cut(&units, w / s.size);
        lines.iter().map(|l| units[l.0..l.1].iter().map(|u| u.ch).collect()).collect()
    }

    /// A thread has read the usual letters; what is there already stays.
    #[test]
    fn letters_from_a_thread() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/LiberationSans-Bold.ttf")).unwrap();
        let of = |file: &[u8]| vec![("bold".to_string(), Cow::Owned(file.to_vec())), ("none".into(), Cow::Borrowed(&b"no font"[..]))];
        let faces = |all| std::thread::spawn(|| Faces::read(all)).join().unwrap();
        let mut f = Fonts::default();
        f.take(faces(of(&file)));
        let usual = f.letters();
        assert!(usual > 100 && f.has("none") && !f.lacks('W') && f.lacks('木'));
        f.take(faces(of(&file)));
        assert_eq!((f.letters(), f.faces.len()), (usual, 2));
    }

    /// Whatever somebody writes stands there whole, in lines that are not too wide.
    #[test]
    fn what_is_typed_is_wrapped_whole() {
        let (mut f, s) = fonts();
        for text in ["", " ", "one", "It stopped when the ship came back, and then nothing  went on ", "Donaudampfschifffahrtsgesellschaftskapitän wartet", "当船回来时一切都停止了然后什么也没有发生"] {
            for w in [90.0, 200.0, 2000.0] {
                let lines = f.wrap(text, &s, w);
                assert_eq!(lines.iter().map(|l| l.1.as_str()).collect::<String>(), text);
                let mut at = 0;
                for (first, line) in &lines {
                    assert_eq!(*first, at, "{text:?} {w}");
                    at += line.chars().count();
                    assert!(f.width(line.trim_end(), false, &s) <= w + 2.0, "{line:?} is wider than {w}");
                }
            }
        }
    }

    #[test]
    fn lines_end_between_words() {
        let (mut f, s) = fonts();
        let text = "Three ships cross the sea,\nand nobody knows what waits there";
        for w in [150.0, 200.0, 333.0, 500.0, 2000.0] {
            let all = lines(&mut f, &s, text, w);
            assert_eq!(all.join(" "), text.replace('\n', " "), "{w}");
            for l in &all {
                assert!(f.width(l, false, &s) <= w + 1.0, "{w}: {l}");
            }
        }
        assert_eq!(lines(&mut f, &s, text, 2000.0).len(), 2);
    }

    /// French has a narrow space before a question mark, which many fonts lack.
    #[test]
    fn special_spaces_are_no_wider_than_others() {
        let (mut f, mut s) = fonts();
        f.add("heading", std::fs::read(format!("{}/assets/Bitter-ExtraBold.ttf", env!("CARGO_MANIFEST_DIR"))).unwrap());
        for chain in ["regular, chinese", "heading, regular", "heading"] {
            s.chain = f.chain(chain);
            let usual = f.width("ici ?", false, &s);
            for c in ['\u{a0}', '\u{202f}', '\u{2009}'] {
                let w = f.width(&format!("ici{c}?"), false, &s);
                assert!(w <= usual + 1.0 && w > f.width("ici?", false, &s), "{chain} {c:?}: {w}, {usual}");
            }
        }
    }

    #[test]
    fn chinese_marks_stay_with_their_word() {
        let (mut f, s) = fonts();
        let text = "漫长的冬天过后，议会派出三艘船（很大）横渡大海。新的海岸有丰富的木材和石料。";
        for w in 90..400 {
            let all = lines(&mut f, &s, text, w as f32);
            assert_eq!(all.concat(), text);
            for l in &all {
                assert!(!l.starts_with(closes) && !l.ends_with(opens), "{w}: {l}");
            }
        }
    }

    #[test]
    fn smaller_before_it_is_cut() {
        let (mut f, s) = fonts();
        let text: Rc<str> = "Wirtschaftssimulation".into();
        let whole = f.width(&text, false, &s);
        let full = f.lay(&text, false, &s, whole + 1.0, 1);
        assert!(full.fits && full.size == 30.0);
        let small = f.lay(&text, false, &s, whole * 0.8, 1);
        assert!(small.fits && small.size < 30.0 && small.size >= 20.0 && small.w <= whole * 0.8 + 0.5);
        let cut = f.lay(&text, false, &s, whole * 0.4, 1);
        assert!(!cut.fits && cut.size == 20.0 && cut.lines.len() == 1);
    }

    #[test]
    fn whole_sentences_are_told() {
        let short = |n: usize| move |t: &str| t.chars().count() <= n;
        let all = "Up to 2.5 times as large. Only on this computer: phones keep theirs.";
        assert_eq!(begun(all, short(100)), Some(all));
        assert_eq!(begun(all, short(60)), Some("Up to 2.5 times as large."));
        // (the point in "2.5" is no end, and there is nothing shorter)
        assert_eq!(begun(all, short(20)), None);
        assert_eq!(begun("Who builds: the carpenter, the smith and the mason", short(30)), Some("Who builds"));
        assert_eq!(begun("先画图。再盖房子。", short(5)), Some("先画图。"));
        // (nor has every text one at its end)
        assert_eq!(begun("How it is. What it does", short(30)), Some("How it is. What it does"));
        assert_eq!(begun("Wie die Siedler IV. Sonst z. B. nichts von allem.", short(30)), Some("Wie die Siedler IV."));
    }

    #[test]
    fn as_much_of_a_text_as_the_lines_hold() {
        let (mut f, s) = fonts();
        let text: Rc<str> = "How many settlers a player may have. The original has a limit, which counts those of all tribes together. This is one more sentence.".into();
        let first: Rc<str> = "How many settlers a player may have.".into();
        // all of it
        let all = f.begin(&text, &s, 700.0, 4);
        assert!(all.fits && all.size == 30.0 && *all == *f.lay(&text, false, &s, 700.0, 4));
        // its first sentence, in letters as large as those of the others
        let some = f.begin(&text, &s, 260.0, 4);
        assert_eq!(*some, *f.lay(&first, false, &s, 260.0, 4));
        assert!(some.fits && some.size == 30.0);
        // (once more from memory)
        assert!(Rc::ptr_eq(&some, &f.begin(&text, &s, 260.0, 4)));
        // the same in smaller ones
        let small = f.begin(&text, &s, 200.0, 2);
        assert!(!f.lay(&first, false, &Style { min: 30.0, ..s }, 200.0, 2).fits);
        assert!(small.fits && small.size < 30.0 && small.glyphs.len() == first.chars().filter(|c| *c != ' ').count(), "{small:?}");
        // its first words, and a sign that there are more
        let words = f.begin(&text, &s, 200.0, 1);
        assert_eq!(*words, *f.lay(&"How many…".into(), false, &s, 200.0, 1));
        assert!(words.fits);
    }

    #[test]
    fn numbers_stand_in_columns() {
        let (mut f, s) = fonts();
        let s = Style { even_digits: true, ..s };
        assert_eq!(f.width("1111", false, &s), f.width("8888", false, &s));
        // every character is found in one of the fonts
        for text in ["Wusel", "Поселенцы", "定居者", "Älä ñandú çà"] {
            let l = f.lay(&text.into(), false, &s, 2000.0, 1);
            assert!(l.glyphs.iter().all(|g| g.index != 0), "{text}");
        }
    }
}
