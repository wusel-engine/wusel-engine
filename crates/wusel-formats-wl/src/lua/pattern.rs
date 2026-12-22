// SPDX-License-Identifier: GPL-3.0-or-later

//! Lua's string patterns (`%a+`, `[^,]*`, `(…)`), without `%b` and `%f`.

const MAX_CAPTURES: usize = 32;
const MAX_DEPTH: u32 = 200;

/// Start and end of a capture; an open one has no end yet.
pub type Range = (usize, Option<usize>);

struct Matcher<'a> {
    text: &'a [u8],
    pattern: &'a [u8],
    captures: Vec<Range>,
    steps: &'a mut u64,
}

/// Looks for the pattern from `start` on: the matched part and its captures.
/// Every comparison takes one of the `steps`.
pub fn find(
    text: &[u8],
    pattern: &[u8],
    start: usize,
    steps: &mut u64,
) -> Result<Option<(usize, usize, Vec<Range>)>, &'static str> {
    let (anchored, pattern) = match pattern.strip_prefix(b"^") {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    for from in start..=text.len() {
        let mut m = Matcher {
            text,
            pattern,
            captures: Vec::new(),
            steps,
        };
        if let Some(end) = m.run(from, 0, 0)? {
            return Ok(Some((from, end, m.captures)));
        }
        if anchored {
            break;
        }
    }
    Ok(None)
}

impl Matcher<'_> {
    /// End of the single item (a character, `%a` or `[…]`) at `p`.
    fn item_end(&self, p: usize) -> Result<usize, &'static str> {
        match self.pattern[p] {
            b'%' if p + 1 < self.pattern.len() => Ok(p + 2),
            b'%' => Err("malformed pattern (ends with '%')"),
            b'[' => {
                let mut q = p + 1;
                if self.pattern.get(q) == Some(&b'^') {
                    q += 1;
                }
                // A bracket right at the start stands for itself.
                let first = q;
                loop {
                    match self.pattern.get(q) {
                        None => return Err("malformed pattern (missing ']')"),
                        Some(b'%') => q += 2,
                        Some(b']') if q > first => return Ok(q + 1),
                        Some(_) => q += 1,
                    }
                }
            }
            _ => Ok(p + 1),
        }
    }

    fn matches(&mut self, at: usize, p: usize, end: usize) -> Result<bool, &'static str> {
        *self.steps = self
            .steps
            .checked_sub(1)
            .ok_or("the pattern runs too long")?;
        let Some(&c) = self.text.get(at) else {
            return Ok(false);
        };
        Ok(match self.pattern[p] {
            b'.' => true,
            b'%' => class(c, self.pattern[p + 1]),
            b'[' => {
                let mut set = &self.pattern[p + 1..end - 1];
                let negated = set.first() == Some(&b'^');
                if negated {
                    set = &set[1..];
                }
                let mut found = false;
                while let Some(&first) = set.first() {
                    if first == b'%' && set.len() > 1 {
                        found |= class(c, set[1]);
                        set = &set[2..];
                    } else if set.len() > 2 && set[1] == b'-' {
                        found |= (first..=set[2]).contains(&c);
                        set = &set[3..];
                    } else {
                        found |= c == first;
                        set = &set[1..];
                    }
                }
                found != negated
            }
            other => other == c,
        })
    }

    fn run(
        &mut self,
        mut at: usize,
        mut p: usize,
        depth: u32,
    ) -> Result<Option<usize>, &'static str> {
        if depth > MAX_DEPTH {
            return Err("the pattern is too complicated");
        }
        loop {
            match self.pattern.get(p) {
                None => return Ok(Some(at)),
                Some(b'(') => {
                    if self.captures.len() >= MAX_CAPTURES {
                        return Err("too many captures");
                    }
                    self.captures.push((at, None));
                    let end = self.run(at, p + 1, depth + 1)?;
                    if end.is_none() {
                        self.captures.pop();
                    }
                    return Ok(end);
                }
                Some(b')') => {
                    let open = self.captures.iter().rposition(|c| c.1.is_none());
                    let open = open.ok_or("malformed pattern (unexpected ')')")?;
                    self.captures[open].1 = Some(at);
                    let end = self.run(at, p + 1, depth + 1)?;
                    if end.is_none() {
                        self.captures[open].1 = None;
                    }
                    return Ok(end);
                }
                Some(b'$') if p + 1 == self.pattern.len() => {
                    return Ok((at == self.text.len()).then_some(at));
                }
                Some(b'%')
                    if matches!(self.pattern.get(p + 1), Some(b'b' | b'f' | b'0'..=b'9')) =>
                {
                    return Err("this kind of pattern is not supported");
                }
                _ => {}
            }
            let end = self.item_end(p)?;
            match self.pattern.get(end) {
                Some(b'?') => {
                    if self.matches(at, p, end)?
                        && let Some(done) = self.run(at + 1, end + 1, depth + 1)?
                    {
                        return Ok(Some(done));
                    }
                    p = end + 1;
                }
                Some(b'-') => loop {
                    if let Some(done) = self.run(at, end + 1, depth + 1)? {
                        return Ok(Some(done));
                    }
                    if !self.matches(at, p, end)? {
                        return Ok(None);
                    }
                    at += 1;
                },
                Some(&(b'*' | b'+')) => {
                    let least = at + usize::from(self.pattern[end] == b'+');
                    let mut to = at;
                    while self.matches(to, p, end)? {
                        to += 1;
                    }
                    while to >= least {
                        if let Some(done) = self.run(to, end + 1, depth + 1)? {
                            return Ok(Some(done));
                        }
                        if to == 0 {
                            break;
                        }
                        to -= 1;
                    }
                    return Ok(None);
                }
                _ => {
                    if !self.matches(at, p, end)? {
                        return Ok(None);
                    }
                    at += 1;
                    p = end;
                }
            }
        }
    }
}

fn class(c: u8, class: u8) -> bool {
    let found = match class.to_ascii_lowercase() {
        b'a' => c.is_ascii_alphabetic(),
        b'c' => c.is_ascii_control(),
        b'd' => c.is_ascii_digit(),
        b'g' => c.is_ascii_graphic(),
        b'l' => c.is_ascii_lowercase(),
        b'p' => c.is_ascii_punctuation(),
        b's' => c.is_ascii_whitespace() || c == 11,
        b'u' => c.is_ascii_uppercase(),
        b'w' => c.is_ascii_alphanumeric(),
        b'x' => c.is_ascii_hexdigit(),
        _ => return c == class,
    };
    found != class.is_ascii_uppercase()
}
