//! One font file, of which only those letters are read that somebody uses: the
//! outlines of a whole Chinese font take sixty megabytes and a while.
//!
//! The library for fonts reads every letter that the table of characters of a
//! file names. So it gets the file with another such table, one that names what
//! is wanted.

use fontdue::{Font, FontSettings, Metrics};
use std::{borrow::Cow, cell::RefCell, collections::HashMap, ops::Range, sync::{Arc, Mutex}};
use ttf_parser::cmap;

/// These are read with the first one: nearly every page has them.
const USUAL: [Range<u32>; 2] = [0x20..0x7f, 0xa1..0x180];

/// Where a letter is found in the table that is made here.
const FROM: u32 = 0x10000;

/// The usual letters of the fonts in the program that were wanted last: the next window or look
/// with one of them need not read them again.
static LAST: Mutex<Vec<(&[u8], Part)>> = Mutex::new(Vec::new());
/// So many of them are kept: those of two or three looks.
const KEPT: usize = 12;

/// Some letters of a font, and which.
type Part = (Arc<Font>, Vec<u16>);

pub struct Letters {
    file: Cow<'static, [u8]>,
    /// Its own table of characters.
    names: Range<usize>,
    /// Where it says where that table is.
    entry: usize,
    read: RefCell<Read>,
}

#[derive(Default)]
struct Read {
    /// Each with some of the letters, the largest first.
    parts: Vec<Part>,
    /// In which part a letter is.
    of: HashMap<u16, usize>,
}

fn number<const N: usize>(b: &[u8], at: usize) -> Option<usize> {
    Some(b.get(at..at + N)?.iter().fold(0, |n, b| n << 8 | usize::from(*b)))
}

impl Letters {
    /// Quick: letters are read when somebody wants them.
    pub fn new(file: Cow<'static, [u8]>) -> Option<Self> {
        let b = &file[..];
        // (several fonts can be in one file: the first)
        let from = if b.get(..4)? == b"ttcf" { number::<4>(b, 12)? } else { 0 };
        let entry = (0..number::<2>(b, from + 4)?).map(|n| from + 12 + n * 16).find(|at| b.get(*at..at + 4) == Some(b"cmap"))?;
        let at = number::<4>(b, entry + 8)?;
        let names = at..at + number::<4>(b, entry + 12)?;
        cmap::Table::parse(b.get(names.clone())?)?;
        Some(Self { names, entry, read: Default::default(), file })
    }

    /// 0: it has none for this character.
    pub fn lookup_glyph_index(&self, c: char) -> u16 {
        let Some(t) = cmap::Table::parse(&self.file[self.names.clone()]) else { return 0 };
        let of = t.subtables.into_iter().filter_map(|t| t.glyph_index(u32::from(c)));
        of.filter(|g| g.0 != 0).last().map_or(0, |g| g.0)
    }

    /// Read these letters together, which is quicker than one after the other.
    pub fn want(&self, letters: impl Iterator<Item = u16>) {
        let new: Vec<u16> = {
            let read = self.read.borrow();
            letters.filter(|g| !read.of.contains_key(g)).collect()
        };
        if !new.is_empty() {
            self.load(&new);
        }
    }

    /// Read those that nearly every page has.
    pub fn usual(&self) {
        self.want([self.lookup_glyph_index('a')].into_iter());
    }

    fn load(&self, letters: &[u16]) {
        let read = &mut *self.read.borrow_mut();
        let mut all = letters.to_vec();
        if read.of.is_empty() && let Some(usual) = self.usual_part() {
            read.of.extend(usual.1.iter().map(|g| (*g, 0)));
            all.retain(|g| !read.of.contains_key(g));
            read.parts.push(usual);
            if all.is_empty() {
                return;
            }
        }
        // small parts become one with the new one: there are never many
        while read.parts.last().is_some_and(|p| p.1.len() <= all.len() * 2) {
            all.extend(read.parts.pop().into_iter().flat_map(|p| p.1));
        }
        all.sort_unstable();
        all.dedup();
        // (what was taken out of them comes with this one)
        let n = read.parts.len();
        read.of.extend(all.iter().map(|g| (*g, n)));
        if let Some(f) = self.part(&all) {
            read.parts.push((f, all));
        }
    }

    fn part(&self, letters: &[u16]) -> Option<Arc<Font>> {
        let table = table(letters);
        let mut file = Vec::with_capacity(self.file.len() + table.len());
        file.extend_from_slice(&self.file);
        let place = [file.len(), table.len()].map(|n| (n as u32).to_be_bytes()).concat();
        file[self.entry + 8..self.entry + 16].copy_from_slice(&place);
        file.extend(table);
        Font::from_bytes(file, FontSettings { load_substitutions: false, ..FontSettings::default() }).ok().map(Arc::new)
    }

    /// Those that nearly every page has.
    fn usual_part(&self) -> Option<Part> {
        let make = || {
            let mut all: Vec<u16> = USUAL.into_iter().flatten().filter_map(char::from_u32).map(|c| self.lookup_glyph_index(c)).collect();
            all.sort_unstable();
            all.dedup();
            Some((self.part(&all)?, all))
        };
        // (a file from elsewhere may be another one the next time)
        let Cow::Borrowed(file) = self.file else { return make() };
        // (while one reads them, the others wait and need not)
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let found = match last.iter().position(|l| std::ptr::eq(l.0, file)) {
            Some(i) => last.remove(i),
            None => (file, make()?),
        };
        last.push(found.clone());
        let more = last.len().saturating_sub(KEPT);
        last.drain(..more);
        Some(found.1)
    }

    fn with<T>(&self, letter: u16, f: impl Fn(&Font) -> T) -> Option<T> {
        self.want([letter].into_iter());
        let read = self.read.borrow();
        Some(f(&read.parts.get(*read.of.get(&letter)?)?.0))
    }

    pub fn metrics_indexed(&self, letter: u16, px: f32) -> Metrics {
        self.with(letter, |f| f.metrics_indexed(letter, px)).unwrap_or_default()
    }

    pub fn metrics(&self, c: char, px: f32) -> Metrics {
        self.metrics_indexed(self.lookup_glyph_index(c), px)
    }

    pub fn rasterize_indexed(&self, letter: u16, px: f32) -> (Metrics, Vec<u8>) {
        self.with(letter, |f| f.rasterize_indexed(letter, px)).unwrap_or_default()
    }

    pub fn horizontal_kern_indexed(&self, left: u16, right: u16, px: f32) -> Option<f32> {
        self.read.borrow().parts.first()?.0.horizontal_kern_indexed(left, right, px)
    }

    /// How many letters have been read.
    pub fn count(&self) -> usize {
        self.read.borrow().of.len()
    }
}

/// A table of characters (of the format 12) for these letters.
fn table(letters: &[u16]) -> Vec<u8> {
    let mut out: Vec<u8> = [0u16, 1, 3, 10, 0, 12, 12, 0].into_iter().flat_map(u16::to_be_bytes).collect();
    let count = letters.len() as u32;
    out.extend([16 + count * 12, 0, count].into_iter().flat_map(u32::to_be_bytes));
    for g in letters {
        let c = FROM + u32::from(*g);
        out.extend([c, c, u32::from(*g)].into_iter().flat_map(u32::to_be_bytes));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter looks as if the whole font had been read.
    #[test]
    fn the_same_letters_as_the_whole_font() {
        for name in ["LiberationSans-Regular.ttf", "LiberationSans-Bold.ttf", "NotoSansSC-Subset.otf"] {
            let bytes = std::fs::read(format!("{}/../../assets/fonts/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let whole = Font::from_bytes(&bytes[..], FontSettings::default()).unwrap();
            let some = Letters::new(bytes.into()).unwrap();
            some.usual();
            let few = some.count();
            assert!(few < 500, "{name}: {few}");
            for text in ["Wusel Engine 0123", "Ёжик, Ǆ — „ﬁ“", "定居者的新海岸", "定居者有木材", "→ ∞ 漫长的冬天过后"] {
                some.want(text.chars().map(|c| some.lookup_glyph_index(c)));
                for c in text.chars() {
                    let g = whole.lookup_glyph_index(c);
                    assert_eq!(some.lookup_glyph_index(c), g, "{name}: {c}");
                    assert_eq!(some.rasterize_indexed(g, 27.0), whole.rasterize_indexed(g, 27.0), "{name}: {c}");
                    let before = whole.lookup_glyph_index('T');
                    assert_eq!(some.horizontal_kern_indexed(before, g, 100.0), whole.horizontal_kern_indexed(before, g, 100.0));
                }
            }
            assert!(some.count() < few + 60);
            // one after the other: they do not stay many small parts
            for c in (0x4e00..0x5000).filter_map(char::from_u32) {
                let g = some.lookup_glyph_index(c);
                assert_eq!(some.metrics_indexed(g, 50.0), whole.metrics_indexed(g, 50.0));
            }
            assert!(some.read.borrow().parts.len() < 12, "{name}: {}", some.read.borrow().parts.len());
        }
    }

    /// Whoever wants a font of the program again gets the usual letters that were read already.
    #[test]
    fn the_usual_letters_are_read_once() {
        let bytes: &'static [u8] = include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf");
        let new = || {
            let l = Letters::new(bytes.into()).unwrap();
            l.want("Жa定".chars().map(|c| l.lookup_glyph_index(c)));
            l
        };
        let (one, other) = (new(), new());
        let first = |l: &Letters| l.read.borrow().parts[0].0.clone();
        assert!(Arc::ptr_eq(&first(&one), &first(&other)));
        for c in "Wusel Жa定".chars() {
            let g = one.lookup_glyph_index(c);
            assert_eq!(one.rasterize_indexed(g, 20.0), other.rasterize_indexed(g, 20.0));
        }
        // a file that was read from somewhere is read each time
        let own = Letters::new(bytes.to_vec().into()).unwrap();
        own.usual();
        assert!(!Arc::ptr_eq(&first(&one), &first(&own)));
    }

    #[test]
    fn what_is_no_font() {
        for bytes in [&b""[..], b"ttcf", b"OTTO and then nothing that makes sense, for long enough"] {
            assert!(Letters::new(bytes.into()).is_none());
        }
    }
}
