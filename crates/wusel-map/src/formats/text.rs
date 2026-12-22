// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows code page 1252, in which Settlers IV stores texts.

/// Characters 128 to 159. The five numbers without a character stand for
/// themselves, so that every text comes back unchanged.
const HIGH: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}', '\u{90}',
    '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// Up to the first zero byte.
pub fn decode(bytes: &[u8]) -> String {
    let char_of = |&b: &u8| match b {
        0x80..=0x9F => HIGH[b as usize - 0x80],
        _ => b as char,
    };
    bytes.iter().take_while(|&&b| b != 0).map(char_of).collect()
}

fn byte(c: char) -> Option<u8> {
    match c as u32 {
        1..=0x7F | 0xA0..=0xFF => Some(c as u8),
        _ => HIGH.iter().position(|&h| h == c).map(|i| i as u8 + 0x80),
    }
}

/// Characters without a number become question marks.
pub fn encode(text: &str) -> Vec<u8> {
    text.chars().map(|c| byte(c).unwrap_or(b'?')).collect()
}

/// How many characters have no number.
pub fn unknown(text: &str) -> usize {
    text.chars().filter(|&c| byte(c).is_none()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bytes_come_back() {
        let all: Vec<u8> = (1..=255).collect();
        assert_eq!(encode(&decode(&all)), all);
        assert_eq!(decode(b"Gr\xFC\xDFe \x80\0rest"), "Grüße €");
        assert_eq!((encode("Ω"), unknown("aΩб")), (b"?".to_vec(), 2));
    }
}
