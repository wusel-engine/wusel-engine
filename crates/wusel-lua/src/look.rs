// SPDX-License-Identifier: GPL-3.0-or-later

//! Looking at a script without running it, for those who check it or show it.

use crate::compile::{Op, Proto, compile};
use crate::lexer::{KEYWORDS, Lexer, Tok};
use crate::value::Value;
use std::ops::Range;

/// A part of the text.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Name(String),
    /// What a string means, without its quotes.
    Text(String),
    Number(f64),
    /// A keyword or a sign.
    Sign(&'static str),
}

impl Word {
    pub fn is(&self, sign: &str) -> bool {
        matches!(self, Word::Sign(s) if *s == sign)
    }

    pub fn name(&self) -> Option<&str> {
        if let Word::Name(n) = self { Some(n) } else { None }
    }
}

/// All words with their lines, without remarks. The error has the line, too.
pub fn words(source: &[u8]) -> Result<Vec<(Word, u32)>, (String, u32)> {
    read(source, |l| l.line)
}

/// The same with where they stand in bytes.
pub fn placed(source: &str) -> Result<Vec<(Word, Range<usize>)>, (String, u32)> {
    read(source.as_bytes(), |l| l.place())
}

fn read<T>(source: &[u8], mark: impl Fn(&Lexer) -> T) -> Result<Vec<(Word, T)>, (String, u32)> {
    let mut lexer = Lexer::new(source);
    let mut all = Vec::new();
    loop {
        let word = match lexer.next().map_err(|e| (e, lexer.line))? {
            Tok::Name(n) => Word::Name(n.to_string()),
            Tok::Literal(Value::Text(t)) => Word::Text(t.to_string()),
            Tok::Literal(v) => Word::Number(v.number().unwrap_or_default()),
            Tok::Sign(s) => Word::Sign(s),
            Tok::End => return Ok(all),
        };
        all.push((word, mark(&lexer)));
    }
}

/// The names a script uses that are no locals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Globals {
    /// With the lines, in the order of the functions.
    pub read: Vec<(String, u32)>,
    pub set: Vec<String>,
}

/// Fails for the reason a script cannot run at all: `name:line: what`.
pub fn globals(name: &str, source: &[u8]) -> Result<Globals, String> {
    fn walk(p: &Proto, all: &mut Globals) {
        let text = |n: u32| p.consts[n as usize].text().map(|t| t.to_string()).unwrap_or_default();
        for (op, line) in p.ops.iter().zip(&p.lines) {
            match op {
                Op::Global(n) => all.read.push((text(*n), *line)),
                Op::SetGlobal(n) => all.set.push(text(*n)),
                _ => {}
            }
        }
        p.inner.iter().for_each(|p| walk(p, all));
    }
    let mut all = Globals::default();
    walk(&compile(name, source)?, &mut all);
    Ok(all)
}

/// What a piece of a script is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Name,
    Keyword,
    /// With its quotes.
    Text,
    Number,
    Sign,
    Remark,
}

/// The pieces of a script and where they stand in bytes, without what is empty between them. It
/// takes everything: somebody may be in the middle of writing it. A text without an end goes to
/// the end of its line, a long one or a remark to the end of all.
pub fn paints(source: &str) -> Vec<(Range<usize>, Paint)> {
    let src = source.as_bytes();
    // (`[[`, `[==[` at `i`: where it ends)
    let long = |i: usize| -> Option<usize> {
        let level = src.get(i + 1..)?.iter().take_while(|&&c| c == b'=').count();
        if src.get(i) != Some(&b'[') || src.get(i + 1 + level) != Some(&b'[') {
            return None;
        }
        let (from, end) = (i + 2 + level, format!("]{}]", "=".repeat(level)));
        Some(source[from..].find(&end).map_or(src.len(), |n| from + n + end.len()))
    };
    let line = |i: usize| src[i..].iter().position(|&c| c == b'\n').map_or(src.len(), |n| i + n);
    let is_letter = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut all = Vec::new();
    let mut i = 0;
    while let Some(&c) = src.get(i) {
        let next = src.get(i + 1).copied().unwrap_or(0);
        let (end, paint) = match c {
            _ if c.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'#' if i == 0 => (line(i), Paint::Remark),
            b'-' if next == b'-' => (long(i + 2).unwrap_or_else(|| line(i)), Paint::Remark),
            b'[' if long(i).is_some() => (long(i).unwrap(), Paint::Text),
            b'"' | b'\'' => {
                let mut end = i + 1;
                while end < src.len() && src[end] != c && src[end] != b'\n' {
                    // (what stands behind a backslash ends nothing, not even at the end of a line)
                    end += 1 + usize::from(src[end] == b'\\');
                }
                let mut end = (end + usize::from(src.get(end) == Some(&c))).min(src.len());
                while !source.is_char_boundary(end) {
                    end += 1;
                }
                (end, Paint::Text)
            }
            _ if c.is_ascii_digit() || c == b'.' && next.is_ascii_digit() => {
                let is_hex = c == b'0' && next | 32 == b'x';
                let mut end = i + 1;
                while let Some(&d) = src.get(end) {
                    let is_sign = matches!(d, b'+' | b'-') && src[end - 1] | 32 == if is_hex { b'p' } else { b'e' };
                    // (`1..5` is two numbers)
                    let is_point = d == b'.' && src.get(end + 1) != Some(&b'.');
                    if !(is_letter(d) || is_point || is_sign) {
                        break;
                    }
                    end += 1;
                }
                (end, Paint::Number)
            }
            _ if is_letter(c) => {
                let end = src[i..].iter().position(|&c| !is_letter(c)).map_or(src.len(), |n| i + n);
                (end, if KEYWORDS.contains(&&source[i..end]) { Paint::Keyword } else { Paint::Name })
            }
            _ => {
                let more = source[i..].chars().next().map_or(1, char::len_utf8);
                (i + more, Paint::Sign)
            }
        };
        all.push((i..end, paint));
        i = end;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_a_colour() {
        let see = |s: &str| paints(s).into_iter().map(|(r, p)| (s[r].to_string(), p)).collect::<Vec<_>>();
        use Paint::*;
        let all = see("local x = 0x1F..'a\\'b' -- ü\nfoo:bar(1.5e-3, [=[ ]] ]=]) --[[ a\nb ]] if");
        let wanted = [
            ("local", Keyword), ("x", Name), ("=", Sign), ("0x1F", Number), (".", Sign), (".", Sign), ("'a\\'b'", Text), ("-- ü", Remark), ("foo", Name),
            (":", Sign), ("bar", Name), ("(", Sign), ("1.5e-3", Number), (",", Sign), ("[=[ ]] ]=]", Text), (")", Sign), ("--[[ a\nb ]]", Remark), ("if", Keyword),
        ];
        assert_eq!(all, wanted.map(|(s, p)| (s.to_string(), p)));
        // what is not finished
        assert_eq!(see("a = \"bo\nb"), [("a", Name), ("=", Sign), ("\"bo", Text), ("b", Name)].map(|(s, p)| (s.to_string(), p)));
        for wrong in ["\"", "'\\", "[[", "--[[ x", "[=", "ü ä", "'ü\\ü", "\"\\ü", "0x", "1..2", "#", "--"] {
            let all = paints(wrong);
            assert!(all.iter().all(|(r, _)| !r.is_empty() && wrong.get(r.clone()).is_some()), "{wrong}: {all:?}");
            assert!(all.windows(2).all(|w| w[0].0.end <= w[1].0.start), "{wrong}");
        }
    }

    /// The colours are found by other rules than the words, so they are held against each other.
    #[test]
    fn colours_and_words_agree() {
        for source in ["local a, b = 1, 0x10 -- c\nprint(a .. \"x\" .. [[y]], b // 2 >= 3 ~= not true)", "return function(...) t['a'][1].b = -1.5 end"] {
            let words: Vec<_> = words(source.as_bytes()).unwrap().into_iter().filter(|w| !matches!(w.0, Word::Sign(s) if !s.as_bytes()[0].is_ascii_alphabetic())).collect();
            let paints: Vec<_> = paints(source).into_iter().filter(|p| !matches!(p.1, Paint::Sign | Paint::Remark)).collect();
            assert_eq!(words.len(), paints.len(), "{source}");
            for ((word, _), (at, paint)) in words.iter().zip(&paints) {
                let fits = match word {
                    Word::Name(n) => *paint == Paint::Name && *n == source[at.clone()],
                    Word::Text(_) => *paint == Paint::Text,
                    Word::Number(_) => *paint == Paint::Number,
                    Word::Sign(s) => *paint == Paint::Keyword && **s == source[at.clone()],
                };
                assert!(fits, "{word:?} {paint:?}");
            }
        }
    }

    #[test]
    fn words_have_lines() {
        let all = words(b"a.b(\n'c', 2) -- d").unwrap();
        let lines: Vec<u32> = all.iter().map(|w| w.1).collect();
        assert_eq!(lines, [1, 1, 1, 1, 2, 2, 2, 2]);
        assert_eq!((all[0].0.name(), &all[4].0, &all[6].0), (Some("a"), &Word::Text("c".into()), &Word::Number(2.0)));
        assert!(all[3].0.is("("));
        assert_eq!(words(b"a\n'b").unwrap_err().1, 2);
        let text = "\u{feff}a -- ü\n .. 'c' [[\nd]]";
        let places: Vec<&str> = placed(text).unwrap().into_iter().map(|w| &text[w.1]).collect();
        assert_eq!(places, ["a", "..", "'c'", "[[\nd]]"]);
    }

    #[test]
    fn only_globals() {
        let g = globals("x", b"local a = b\nfunction c(d)\n return a + d + e\nend\nf = 1").unwrap();
        assert_eq!(g.read, [("b".to_owned(), 1), ("e".to_owned(), 3)]);
        assert_eq!(g.set, ["c", "f"]);
        assert!(globals("x", b"\nend").unwrap_err().starts_with("x:2: "));
    }
}
