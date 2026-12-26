// SPDX-License-Identifier: GPL-3.0-or-later

//! From the text of a script to words and signs.

use crate::value::{Text, Value, number};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    Name(Text),
    /// A number or a string.
    Literal(Value),
    /// A keyword or a sign.
    Sign(&'static str),
    End,
}

/// The words that cannot be names.
pub const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return",
    "then", "true", "until", "while",
];

/// The longest first.
const SIGNS: [&str; 33] = [
    "...", "<<", ">>", "//", "==", "~=", "<=", ">=", "::", "..", "+", "-", "*", "/", "%", "^", "#", "&", "~", "|", "<", ">", "=", "(", ")", "{",
    "}", "[", "]", ";", ":", ",", ".",
];

pub(crate) struct Lexer<'a> {
    src: &'a [u8],
    at: usize,
    pub line: u32,
    /// Where the last word began.
    from: usize,
    /// Bytes before `src`.
    before: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a [u8]) -> Self {
        let all = src.len();
        let src = src.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(src);
        let mut l = Lexer { src, at: 0, line: 1, from: 0, before: all - src.len() };
        if src.starts_with(b"#") {
            l.skip_line();
        }
        l
    }

    /// Where the last word stands in the text.
    pub fn place(&self) -> std::ops::Range<usize> {
        self.before + self.from..self.before + self.at
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.src.get(self.at + ahead).copied().unwrap_or(0)
    }

    fn skip_line(&mut self) {
        while self.at < self.src.len() && self.peek(0) != b'\n' {
            self.at += 1;
        }
    }

    pub fn next(&mut self) -> Result<Tok, String> {
        loop {
            match self.peek(0) {
                _ if self.at >= self.src.len() => return Ok(Tok::End),
                b'\n' => {
                    self.line += 1;
                    self.at += 1;
                }
                b' ' | b'\t' | b'\r' | 0x0B | 0x0C => self.at += 1,
                b'-' if self.peek(1) == b'-' => {
                    self.at += 2;
                    if self.peek(0) != b'[' || self.long()?.is_none() {
                        self.skip_line();
                    }
                }
                _ => break,
            }
        }
        self.from = self.at;
        let c = self.peek(0);
        if c.is_ascii_alphabetic() || c == b'_' {
            let from = self.at;
            while self.peek(0).is_ascii_alphanumeric() || self.peek(0) == b'_' {
                self.at += 1;
            }
            let word = &self.src[from..self.at];
            let keyword = KEYWORDS.into_iter().find(|k| k.as_bytes() == word);
            return Ok(keyword.map_or_else(|| Tok::Name(word.into()), Tok::Sign));
        }
        if c.is_ascii_digit() || c == b'.' && self.peek(1).is_ascii_digit() {
            return self.number();
        }
        if c == b'"' || c == b'\'' {
            return self.string(c);
        }
        if c == b'['
            && let Some(t) = self.long()?
        {
            return Ok(Tok::Literal(Value::Text(t)));
        }
        let rest = &self.src[self.at..];
        match SIGNS.into_iter().find(|s| rest.starts_with(s.as_bytes())) {
            Some(s) => {
                self.at += s.len();
                Ok(Tok::Sign(s))
            }
            None => Err(format!("unexpected {:?}", c as char)),
        }
    }

    fn number(&mut self) -> Result<Tok, String> {
        let from = self.at;
        let hex = self.peek(0) == b'0' && matches!(self.peek(1), b'x' | b'X');
        while self.peek(0).is_ascii_alphanumeric()
            || self.peek(0) == b'.' && self.peek(1) != b'.'
            || !hex && matches!(self.peek(0), b'+' | b'-') && matches!(self.src[self.at - 1], b'e' | b'E')
        {
            self.at += 1;
        }
        let word = &self.src[from..self.at];
        number(word).map(Tok::Literal).ok_or_else(|| format!("no number: {}", String::from_utf8_lossy(word)))
    }

    /// `[[ … ]]`, `[==[ … ]==]`; none if there is something else.
    fn long(&mut self) -> Result<Option<Text>, String> {
        let mut level = 0;
        while self.peek(1 + level) == b'=' {
            level += 1;
        }
        if self.peek(1 + level) != b'[' {
            return Ok(None);
        }
        let begun = self.line;
        self.at += level + 2;
        if self.peek(0) == b'\r' {
            self.at += 1;
        }
        if self.peek(0) == b'\n' {
            self.line += 1;
            self.at += 1;
        }
        let from = self.at;
        while self.at < self.src.len() {
            let ends = self.peek(0) == b']' && (0..level).all(|i| self.peek(1 + i) == b'=') && self.peek(1 + level) == b']';
            if ends {
                let text = Text::from(&self.src[from..self.at]);
                self.at += level + 2;
                return Ok(Some(text));
            }
            self.line += u32::from(self.peek(0) == b'\n');
            self.at += 1;
        }
        Err(format!("the text from line {begun} has no end"))
    }

    fn string(&mut self, quote: u8) -> Result<Tok, String> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let c = self.peek(0);
            if self.at >= self.src.len() || c == b'\n' {
                return Err("a string has no end".into());
            }
            self.at += 1;
            if c == quote {
                return Ok(Tok::Literal(Value::Text(out.as_slice().into())));
            }
            if c != b'\\' {
                out.push(c);
                continue;
            }
            let e = self.peek(0);
            self.at += 1;
            match e {
                b'n' => out.push(b'\n'),
                b't' => out.push(b'\t'),
                b'r' => out.push(b'\r'),
                b'a' => out.push(7),
                b'b' => out.push(8),
                b'f' => out.push(12),
                b'v' => out.push(11),
                b'\\' | b'"' | b'\'' => out.push(e),
                b'\n' => {
                    self.line += 1;
                    out.push(b'\n');
                }
                b'z' => {
                    while self.peek(0).is_ascii_whitespace() {
                        self.line += u32::from(self.peek(0) == b'\n');
                        self.at += 1;
                    }
                }
                b'x' => {
                    let digits = [self.peek(0), self.peek(1)].map(|c| (c as char).to_digit(16));
                    let [Some(a), Some(b)] = digits else { return Err("two hex digits belong after \\x".into()) };
                    out.push((a * 16 + b) as u8);
                    self.at += 2;
                }
                b'0'..=b'9' => {
                    let mut n = u32::from(e - b'0');
                    for _ in 0..2 {
                        if self.peek(0).is_ascii_digit() {
                            n = n * 10 + u32::from(self.peek(0) - b'0');
                            self.at += 1;
                        }
                    }
                    out.push(u8::try_from(n).map_err(|_| format!("no byte: \\{n}"))?);
                }
                b'u' if self.peek(0) == b'{' => {
                    let from = self.at + 1;
                    while self.peek(0) != b'}' && self.at < self.src.len() {
                        self.at += 1;
                    }
                    let hex = std::str::from_utf8(&self.src[from..self.at]).unwrap_or("");
                    self.at += 1;
                    let c = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).ok_or("no letter after \\u")?;
                    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                _ => return Err(format!("unknown: \\{}", e as char)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(s: &str) -> Vec<Tok> {
        let mut l = Lexer::new(s.as_bytes());
        let mut out = Vec::new();
        loop {
            match l.next().unwrap() {
                Tok::End => return out,
                t => out.push(t),
            }
        }
    }

    #[test]
    fn words_and_signs() {
        use Tok::*;
        let lit = |v: Value| Literal(v);
        assert_eq!(
            all("a1 --[[x\n]] ..'b\\065\\n' -- c\n= 1..2 0x10 1e-3 [=[\n]]]=]"),
            [
                Name("a1".into()),
                Sign(".."),
                lit("bA\n".into()),
                Sign("="),
                lit(Value::Int(1)),
                Sign(".."),
                lit(Value::Int(2)),
                lit(Value::Int(16)),
                lit(Value::Num(0.001)),
                lit("]]".into())
            ]
        );
        assert!(Lexer::new(b"'a").next().is_err() && Lexer::new(b"[[a").next().is_err() && Lexer::new(b"$").next().is_err());
    }
}
