// SPDX-License-Identifier: GPL-3.0-or-later

//! Lua's patterns: `%a+`, `[^,]*`, `(%d-)`, `%b()`, `%f[%w]` and so on.

use crate::value::{Text, Value};

/// So many parts in brackets.
const MOST: usize = 32;
/// Repeated things inside each other.
const DEEPEST: u32 = 200;

#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Its closing bracket has not come yet.
    Open,
    /// `()`: only where it is.
    Place,
    At(usize),
}

pub struct Match {
    pub from: usize,
    pub to: usize,
    parts: Vec<(usize, End)>,
}

impl Match {
    /// The parts in brackets, or else all of it.
    pub fn parts(&self, s: &[u8]) -> Vec<Value> {
        if self.parts.is_empty() {
            return vec![Value::Text(s[self.from..self.to].into())];
        }
        self.parts.iter().map(|p| part(s, p)).collect()
    }

    /// None if it had no brackets.
    pub fn captures(&self, s: &[u8]) -> Vec<Value> {
        if self.parts.is_empty() { Vec::new() } else { self.parts(s) }
    }

    pub fn whole(&self, s: &[u8]) -> Text {
        s[self.from..self.to].into()
    }
}

fn part(s: &[u8], p: &(usize, End)) -> Value {
    match p.1 {
        End::At(to) => Value::Text(s[p.0..to].into()),
        _ => Value::Int(p.0 as i64 + 1),
    }
}

struct State<'a> {
    s: &'a [u8],
    p: &'a [u8],
    parts: Vec<(usize, End)>,
    depth: u32,
    work: &'a mut usize,
}

type Found = Result<Option<usize>, String>;

/// The first place from `at` on where `p` fits. `work`: about how many more
/// steps it may take.
pub fn find(s: &[u8], p: &[u8], at: usize, work: &mut usize) -> Result<Option<Match>, String> {
    let (fixed, p) = p.strip_prefix(b"^").map_or((false, p), |p| (true, p));
    for from in at..=s.len() {
        let mut st = State { s, p, parts: Vec::new(), depth: 0, work: &mut *work };
        if let Some(to) = st.fit(from, 0)? {
            if st.parts.iter().any(|x| x.1 == End::Open) {
                return Err("a bracket of the pattern is not closed".into());
            }
            return Ok(Some(Match { from, to, parts: st.parts }));
        }
        if fixed {
            break;
        }
    }
    Ok(None)
}

fn class(c: u8, class: u8) -> bool {
    let is = match class.to_ascii_lowercase() {
        b'a' => c.is_ascii_alphabetic(),
        b'c' => c.is_ascii_control(),
        b'd' => c.is_ascii_digit(),
        b'g' => c.is_ascii_graphic(),
        b'l' => c.is_ascii_lowercase(),
        b'p' => c.is_ascii_punctuation(),
        b's' => c == b' ' || (9..=13).contains(&c),
        b'u' => c.is_ascii_uppercase(),
        b'w' => c.is_ascii_alphanumeric(),
        b'x' => c.is_ascii_hexdigit(),
        _ => return c == class,
    };
    is != class.is_ascii_uppercase()
}

impl State<'_> {
    /// Where the single thing at `p` ends.
    fn end(&self, p: usize) -> Result<usize, String> {
        match self.p[p] {
            b'%' if p + 1 >= self.p.len() => Err("the pattern ends with %".into()),
            b'%' => Ok(p + 2),
            b'[' => {
                let mut i = p + 1;
                if self.p.get(i) == Some(&b'^') {
                    i += 1;
                }
                // (a bracket that comes first is meant itself)
                let first = i;
                loop {
                    match self.p.get(i) {
                        None => return Err("[ of the pattern is not closed".into()),
                        Some(b']') if i > first => return Ok(i + 1),
                        Some(b'%') => i += 2,
                        _ => i += 1,
                    }
                }
            }
            _ => Ok(p + 1),
        }
    }

    /// Whether the byte is in the set from `p` to `end`, with its brackets.
    fn set(&self, c: u8, p: usize, end: usize) -> bool {
        let (mut i, last) = (p + 1, end - 1);
        let not = self.p[i] == b'^';
        i += usize::from(not);
        while i < last {
            if self.p[i] == b'%' {
                if class(c, self.p[i + 1]) {
                    return !not;
                }
                i += 2;
            } else if i + 2 < last && self.p[i + 1] == b'-' {
                if (self.p[i]..=self.p[i + 2]).contains(&c) {
                    return !not;
                }
                i += 3;
            } else {
                if self.p[i] == c {
                    return !not;
                }
                i += 1;
            }
        }
        not
    }

    fn one(&self, at: usize, p: usize, end: usize) -> bool {
        self.s.get(at).is_some_and(|&c| match self.p[p] {
            b'.' => true,
            b'%' => class(c, self.p[p + 1]),
            b'[' => self.set(c, p, end),
            x => x == c,
        })
    }

    fn fit(&mut self, at: usize, p: usize) -> Found {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("the pattern is too complicated".into());
        }
        let out = self.fits(at, p);
        self.depth -= 1;
        out
    }

    fn fits(&mut self, mut at: usize, mut p: usize) -> Found {
        loop {
            *self.work = self.work.checked_sub(1).ok_or("looking for a pattern takes too long")?;
            let Some(&c) = self.p.get(p) else { return Ok(Some(at)) };
            let next = self.p.get(p + 1).copied();
            match (c, next) {
                (b'(', Some(b')')) => return self.open(at, p + 2, End::Place),
                (b'(', _) => return self.open(at, p + 1, End::Open),
                (b')', _) => {
                    let i = self.parts.iter().rposition(|x| x.1 == End::Open).ok_or("a bracket of the pattern was not opened")?;
                    self.parts[i].1 = End::At(at);
                    let out = self.fit(at, p + 1)?;
                    if out.is_none() {
                        self.parts[i].1 = End::Open;
                    }
                    return Ok(out);
                }
                (b'$', None) => return Ok((at == self.s.len()).then_some(at)),
                (b'%', Some(b'b')) => {
                    let (Some(&open), Some(&close)) = (self.p.get(p + 2), self.p.get(p + 3)) else {
                        return Err("%b needs two characters".into());
                    };
                    let Some(end) = self.balance(at, open, close) else { return Ok(None) };
                    (at, p) = (end, p + 4);
                    continue;
                }
                (b'%', Some(b'f')) => {
                    p += 2;
                    if self.p.get(p) != Some(&b'[') {
                        return Err("%f needs a set".into());
                    }
                    let end = self.end(p)?;
                    let before = if at == 0 { 0 } else { self.s[at - 1] };
                    let here = self.s.get(at).copied().unwrap_or(0);
                    if self.set(before, p, end) || !self.set(here, p, end) {
                        return Ok(None);
                    }
                    p = end;
                    continue;
                }
                (b'%', Some(d @ b'0'..=b'9')) => {
                    let n = (d as usize).wrapping_sub(b'1' as usize);
                    let Some(&(from, End::At(to))) = self.parts.get(n) else { return Err(format!("%{} is not there yet", d - b'0')) };
                    if !self.s[at..].starts_with(&self.s[from..to]) {
                        return Ok(None);
                    }
                    (at, p) = (at + to - from, p + 2);
                    continue;
                }
                _ => {}
            }
            let end = self.end(p)?;
            match self.p.get(end) {
                Some(b'?') => {
                    if self.one(at, p, end)
                        && let Some(e) = self.fit(at + 1, end + 1)?
                    {
                        return Ok(Some(e));
                    }
                    p = end + 1;
                }
                Some(b'-') => loop {
                    if let Some(e) = self.fit(at, end + 1)? {
                        return Ok(Some(e));
                    }
                    if !self.one(at, p, end) {
                        return Ok(None);
                    }
                    at += 1;
                },
                Some(more @ (b'*' | b'+')) => {
                    let least = usize::from(*more == b'+');
                    let mut n = 0;
                    while self.one(at + n, p, end) {
                        n += 1;
                    }
                    *self.work = self.work.saturating_sub(n);
                    while n >= least {
                        if let Some(e) = self.fit(at + n, end + 1)? {
                            return Ok(Some(e));
                        }
                        let Some(less) = n.checked_sub(1) else { break };
                        n = less;
                    }
                    return Ok(None);
                }
                _ => {
                    if !self.one(at, p, end) {
                        return Ok(None);
                    }
                    (at, p) = (at + 1, end);
                }
            }
        }
    }

    fn open(&mut self, at: usize, p: usize, end: End) -> Found {
        if self.parts.len() >= MOST {
            return Err("too many brackets in the pattern".into());
        }
        let n = self.parts.len();
        self.parts.push((at, end));
        let out = self.fit(at, p)?;
        if out.is_none() {
            self.parts.truncate(n);
        }
        Ok(out)
    }

    fn balance(&self, at: usize, open: u8, close: u8) -> Option<usize> {
        if self.s.get(at) != Some(&open) {
            return None;
        }
        let mut deep = 1;
        for (i, c) in self.s.iter().enumerate().skip(at + 1) {
            if *c == close {
                deep -= 1;
                if deep == 0 {
                    return Some(i + 1);
                }
            } else if *c == open {
                deep += 1;
            }
        }
        None
    }
}
