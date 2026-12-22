//! The engine's own fonts, for letters that a game's fonts lack (names and
//! chat in any language, translations of the engine's own messages).

use fontdue::{Font, FontSettings};
use std::sync::OnceLock;

type Slot = OnceLock<Option<Font>>;

/// The font that has the letter. The large Chinese one is only read when
/// something may be in it.
pub fn font_with(c: char) -> Option<&'static Font> {
    static SANS: Slot = OnceLock::new();
    static CHINESE: Slot = OnceLock::new();
    let read = |data: &[u8]| Font::from_bytes(data, FontSettings::default()).ok();
    let sans = || SANS.get_or_init(|| read(include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf")));
    let chinese = || CHINESE.get_or_init(|| read(include_bytes!("../../../assets/fonts/NotoSansSC-Subset.otf")));
    let has = |f: &&Font| f.lookup_glyph_index(c) != 0;
    if c.is_control() {
        return None;
    }
    let found = sans().as_ref().filter(has);
    if found.is_none() && c >= '\u{2000}' { chinese().as_ref().filter(has) } else { found }
}

#[cfg(test)]
mod tests {
    use super::font_with;

    #[test]
    fn has_the_letters_of_all_languages() {
        for c in "aÄłЖя…—’人口建".chars() {
            assert!(font_with(c).is_some(), "{c}");
        }
        assert!(font_with('\n').is_none() && font_with('\u{e000}').is_none());
    }
}
