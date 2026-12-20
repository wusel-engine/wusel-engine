//! Lexer for the Lua 3.2 dialect.

use crate::value::LStr;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Name(LStr),
    Num(f64),
    Str(LStr),
    // keywords
    And,
    Do,
    Else,
    Elseif,
    End,
    Function,
    If,
    Local,
    Nil,
    Not,
    Or,
    Repeat,
    Return,
    Then,
    Until,
    While,
    // symbols
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Percent,
    Concat,
    Dots,
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
    Assign,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Dot,
    Colon,
    Eof,
}

impl Tok {
    pub fn describe(&self) -> String {
        match self {
            Tok::Name(n) => format!("`{}'", n.to_string_lossy()),
            Tok::Num(n) => format!("`{}'", crate::value::num_to_string(*n)),
            Tok::Str(s) => format!("string \"{}\"", s.to_string_lossy()),
            Tok::Eof => "end of file".into(),
            t => format!("`{}'", symbol(t)),
        }
    }
}

fn symbol(t: &Tok) -> &'static str {
    match t {
        Tok::And => "and",
        Tok::Do => "do",
        Tok::Else => "else",
        Tok::Elseif => "elseif",
        Tok::End => "end",
        Tok::Function => "function",
        Tok::If => "if",
        Tok::Local => "local",
        Tok::Nil => "nil",
        Tok::Not => "not",
        Tok::Or => "or",
        Tok::Repeat => "repeat",
        Tok::Return => "return",
        Tok::Then => "then",
        Tok::Until => "until",
        Tok::While => "while",
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Slash => "/",
        Tok::Caret => "^",
        Tok::Percent => "%",
        Tok::Concat => "..",
        Tok::Dots => "...",
        Tok::Eq => "==",
        Tok::Ne => "~=",
        Tok::Le => "<=",
        Tok::Ge => ">=",
        Tok::Lt => "<",
        Tok::Gt => ">",
        Tok::Assign => "=",
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::LBracket => "[",
        Tok::RBracket => "]",
        Tok::Semi => ";",
        Tok::Comma => ",",
        Tok::Dot => ".",
        Tok::Colon => ":",
        _ => "?",
    }
}

fn keyword(s: &[u8]) -> Option<Tok> {
    Some(match s {
        b"and" => Tok::And,
        b"do" => Tok::Do,
        b"else" => Tok::Else,
        b"elseif" => Tok::Elseif,
        b"end" => Tok::End,
        b"function" => Tok::Function,
        b"if" => Tok::If,
        b"local" => Tok::Local,
        b"nil" => Tok::Nil,
        b"not" => Tok::Not,
        b"or" => Tok::Or,
        b"repeat" => Tok::Repeat,
        b"return" => Tok::Return,
        b"then" => Tok::Then,
        b"until" => Tok::Until,
        b"while" => Tok::While,
        _ => return None,
    })
}

pub struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    pub line: u32,
}

pub type LexResult<T> = Result<T, (u32, String)>;

impl<'a> Lexer<'a> {
    pub fn new(src: &'a [u8]) -> Self {
        let mut l = Lexer {
            src,
            pos: 0,
            line: 1,
        };
        // A first line starting with '#' is skipped (3.2 does this for files).
        if src.first() == Some(&b'#') {
            while l.pos < src.len() && src[l.pos] != b'\n' {
                l.pos += 1;
            }
        }
        l
    }

    fn peek(&self) -> u8 {
        self.src.get(self.pos).copied().unwrap_or(0)
    }

    fn peek_at(&self, o: usize) -> u8 {
        self.src.get(self.pos + o).copied().unwrap_or(0)
    }

    fn at_end(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn err<T>(&self, msg: impl Into<String>) -> LexResult<T> {
        Err((self.line, msg.into()))
    }

    /// Next token and the line it starts on.
    pub fn next_token(&mut self) -> LexResult<(Tok, u32)> {
        let mut line_start = self.pos == 0 || self.src.get(self.pos - 1) == Some(&b'\n');
        loop {
            if self.at_end() {
                return Ok((Tok::Eof, self.line));
            }
            let c = self.peek();
            match c {
                b'\n' => {
                    self.line += 1;
                    self.pos += 1;
                    line_start = true;
                }
                b' ' | b'\t' | b'\r' | 0x0B | 0x0C => self.pos += 1,
                b'-' if self.peek_at(1) == b'-' => {
                    while !self.at_end() && self.peek() != b'\n' {
                        self.pos += 1;
                    }
                }
                b'$' if line_start => self.pragma()?,
                _ => break,
            }
        }
        let line = self.line;
        let c = self.peek();
        let tok = match c {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let s = self.pos;
                while matches!(self.peek(), b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_') {
                    self.pos += 1;
                }
                let w = &self.src[s..self.pos];
                keyword(w).unwrap_or_else(|| Tok::Name(LStr::new(w)))
            }
            b'0'..=b'9' => self.number()?,
            b'.' if self.peek_at(1).is_ascii_digit() => self.number()?,
            b'"' | b'\'' => self.string(c)?,
            b'[' if self.peek_at(1) == b'[' => self.long_string()?,
            _ => {
                self.pos += 1;
                let two = |l: &mut Self, next: u8, yes: Tok, no: Tok| {
                    if l.peek() == next {
                        l.pos += 1;
                        yes
                    } else {
                        no
                    }
                };
                match c {
                    b'+' => Tok::Plus,
                    b'-' => Tok::Minus,
                    b'*' => Tok::Star,
                    b'/' => Tok::Slash,
                    b'^' => Tok::Caret,
                    b'%' => Tok::Percent,
                    b'(' => Tok::LParen,
                    b')' => Tok::RParen,
                    b'{' => Tok::LBrace,
                    b'}' => Tok::RBrace,
                    b'[' => Tok::LBracket,
                    b']' => Tok::RBracket,
                    b';' => Tok::Semi,
                    b',' => Tok::Comma,
                    b':' => Tok::Colon,
                    b'=' => two(self, b'=', Tok::Eq, Tok::Assign),
                    b'<' => two(self, b'=', Tok::Le, Tok::Lt),
                    b'>' => two(self, b'=', Tok::Ge, Tok::Gt),
                    b'~' => {
                        if self.peek() == b'=' {
                            self.pos += 1;
                            Tok::Ne
                        } else {
                            return self.err("unexpected character `~'");
                        }
                    }
                    b'.' => {
                        if self.peek() == b'.' {
                            self.pos += 1;
                            two(self, b'.', Tok::Dots, Tok::Concat)
                        } else {
                            Tok::Dot
                        }
                    }
                    _ => {
                        return self.err(format!(
                            "invalid control char / character (code {c}) in source"
                        ));
                    }
                }
            }
        };
        Ok((tok, line))
    }

    /// `$debug` / `$nodebug` are accepted and ignored; other pragmas
    /// (`$if`, `$ifnot`, `$else`, `$end`, `$endinput`) are not supported.
    fn pragma(&mut self) -> LexResult<()> {
        self.pos += 1;
        let s = self.pos;
        while self.peek().is_ascii_alphabetic() {
            self.pos += 1;
        }
        let w = &self.src[s..self.pos];
        match w {
            b"debug" | b"nodebug" => Ok(()),
            b"endinput" => {
                self.pos = self.src.len();
                Ok(())
            }
            _ => self.err(format!(
                "unsupported pragma `${}'",
                String::from_utf8_lossy(w)
            )),
        }
    }

    fn number(&mut self) -> LexResult<Tok> {
        let s = self.pos;
        while self.peek().is_ascii_digit() {
            self.pos += 1;
        }
        if self.peek() == b'.' && self.peek_at(1) != b'.' {
            self.pos += 1;
            while self.peek().is_ascii_digit() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), b'e' | b'E') {
            let save = self.pos;
            self.pos += 1;
            if matches!(self.peek(), b'+' | b'-') {
                self.pos += 1;
            }
            if !self.peek().is_ascii_digit() {
                self.pos = save;
                return self.err("malformed number");
            }
            while self.peek().is_ascii_digit() {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.src[s..self.pos]).unwrap();
        match text.parse::<f64>() {
            Ok(n) => Ok(Tok::Num(n)),
            Err(_) => self.err(format!("malformed number `{text}'")),
        }
    }

    fn string(&mut self, q: u8) -> LexResult<Tok> {
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            if self.at_end() {
                return self.err("unfinished string");
            }
            let c = self.peek();
            self.pos += 1;
            match c {
                b'\n' => return self.err("unfinished string"),
                _ if c == q => break,
                b'\\' => {
                    let e = self.peek();
                    self.pos += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'a' => out.push(7),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'v' => out.push(11),
                        b'\n' => {
                            self.line += 1;
                            out.push(b'\n');
                        }
                        b'0'..=b'9' => {
                            let mut v: u32 = (e - b'0') as u32;
                            for _ in 0..2 {
                                if self.peek().is_ascii_digit() {
                                    v = v * 10 + (self.peek() - b'0') as u32;
                                    self.pos += 1;
                                }
                            }
                            if v > 255 {
                                return self.err("escape sequence too large");
                            }
                            out.push(v as u8);
                        }
                        0 if self.at_end() => return self.err("unfinished string"),
                        other => out.push(other),
                    }
                }
                _ => out.push(c),
            }
        }
        Ok(Tok::Str(LStr::new(&out)))
    }

    /// `[[ ... ]]`, nesting allowed (3.2), a first newline is kept as is.
    fn long_string(&mut self) -> LexResult<Tok> {
        self.pos += 2;
        let start = self.pos;
        let mut depth = 1;
        loop {
            if self.at_end() {
                return self.err("unfinished long string");
            }
            match (self.peek(), self.peek_at(1)) {
                (b'[', b'[') => {
                    depth += 1;
                    self.pos += 2;
                }
                (b']', b']') => {
                    depth -= 1;
                    if depth == 0 {
                        let s = LStr::new(&self.src[start..self.pos]);
                        self.pos += 2;
                        return Ok(Tok::Str(s));
                    }
                    self.pos += 2;
                }
                (b'\n', _) => {
                    self.line += 1;
                    self.pos += 1;
                }
                _ => self.pos += 1,
            }
        }
    }
}
