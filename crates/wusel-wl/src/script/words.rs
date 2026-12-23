// SPDX-License-Identifier: GPL-3.0-or-later

//! Texts that scripts write. Each player reads them in a language of their
//! own, but a script is part of the match and must do the same everywhere. So
//! `_` and its relatives do not translate: they leave a mark in the text, and
//! [`spoken`] puts the words in where the text is shown.
//!
//! A mark is `1 kind field 2 field … 3` (as bytes); fields can hold marks.

use std::fmt::Write;

const OPEN: char = '\u{1}';
const NEXT: char = '\u{2}';
const CLOSE: char = '\u{3}';

/// What the player's language says.
pub trait Words {
    /// `domain`: the group of translations, `context`: often empty.
    fn text(&self, domain: &str, context: &str, english: &str) -> String;
    fn count(&self, domain: &str, context: &str, one: &str, many: &str, n: u32) -> String;
    fn player(&self, number: u8) -> String;
    /// The name of a kind of thing, by what the data files call it.
    fn thing(&self, class: &str, name: &str) -> String;
    /// The key for something, by what the original calls it.
    fn key(&self, name: &str) -> String;
}

/// Something that is put into a text with `format`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Num(f64),
    Text(String),
}

impl Value {
    fn plain(&self) -> String {
        match self {
            Value::Int(n) => n.to_string(),
            Value::Num(n) => wusel_lua::written(&wusel_lua::Value::Num(*n)),
            Value::Text(t) => t.clone(),
        }
    }

    fn kept(&self) -> String {
        match self {
            Value::Int(n) => format!("i{n}"),
            Value::Num(n) => format!("n{:x}", n.to_bits()),
            Value::Text(t) => format!("s{t}"),
        }
    }

    fn found(s: &str) -> Value {
        let rest = s.get(1..).unwrap_or_default();
        match s.as_bytes().first() {
            Some(b'i') => Value::Int(rest.parse().unwrap_or(0)),
            Some(b'n') => Value::Num(f64::from_bits(u64::from_str_radix(rest, 16).unwrap_or(0))),
            _ => Value::Text(rest.into()),
        }
    }
}

fn mark(kind: char, fields: &[&str]) -> String {
    let mut out = String::from(OPEN);
    out.push(kind);
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(NEXT);
        }
        out.push_str(f);
    }
    out.push(CLOSE);
    out
}

pub fn has_marks(text: &str) -> bool {
    text.contains(OPEN)
}

/// Not everything needs translating.
pub fn text(domain: &str, context: &str, english: &str) -> String {
    if english.is_empty() { String::new() } else { mark('T', &[domain, context, english]) }
}

pub fn count(domain: &str, context: &str, one: &str, many: &str, n: u32) -> String {
    mark('N', &[domain, context, one, many, &n.to_string()])
}

pub fn player(number: u8) -> String {
    mark('P', &[&number.to_string()])
}

pub fn thing(class: &str, name: &str) -> String {
    mark('D', &[class, name])
}

pub fn key(name: &str) -> String {
    mark('K', &[name])
}

/// `template` can be known only where the text is shown; then its values wait
/// there as well.
pub fn format(template: &str, values: &[Value], numbered: bool) -> Result<String, String> {
    if !has_marks(template) {
        return fill(template, values, numbered);
    }
    let kept: Vec<String> = values.iter().map(Value::kept).collect();
    let mut fields = vec![if numbered { "b" } else { "f" }, template];
    fields.extend(kept.iter().map(|k| k.as_str()));
    Ok(mark('F', &fields))
}

/// The text for somebody who reads it.
pub fn spoken(text: &str, words: &dyn Words) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(OPEN) {
        out.push_str(&rest[..at]);
        let (kind, fields, after) = take_apart(&rest[at + 1..]);
        rest = after;
        let field = |i: usize| fields.get(i).copied().unwrap_or_default();
        match kind {
            'T' => out.push_str(&words.text(field(0), field(1), field(2))),
            'N' => out.push_str(&words.count(field(0), field(1), field(2), field(3), field(4).parse().unwrap_or(0))),
            'P' => out.push_str(&words.player(field(0).parse().unwrap_or(0))),
            'D' => out.push_str(&words.thing(field(0), field(1))),
            'K' => out.push_str(&words.key(field(0))),
            'F' => {
                let template = spoken(field(1), words);
                let values: Vec<Value> = fields.iter().skip(2).map(|f| Value::found(f)).collect();
                let values: Vec<Value> = values.into_iter().map(|v| if let Value::Text(t) = v { Value::Text(spoken(&t, words)) } else { v }).collect();
                // (a translation can be wrong)
                out.push_str(&fill(&template, &values, field(0) == "b").unwrap_or(template));
            }
            _ => {}
        }
    }
    out + rest
}

/// Kind, fields and what comes after the mark.
fn take_apart(s: &str) -> (char, Vec<&str>, &str) {
    let kind = s.chars().next().unwrap_or(CLOSE);
    let body = &s[kind.len_utf8().min(s.len())..];
    let (mut depth, mut from, mut fields) = (0, 0, Vec::new());
    for (i, c) in body.char_indices() {
        match c {
            OPEN => depth += 1,
            CLOSE if depth > 0 => depth -= 1,
            CLOSE => {
                fields.push(&body[from..i]);
                return (kind, fields, &body[i + 1..]);
            }
            NEXT if depth == 0 => {
                fields.push(&body[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    (kind, fields, "")
}

/// C's `printf`; `numbered`: also `%2$s` and `%2%`.
fn fill(template: &str, values: &[Value], numbered: bool) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = template;
    let mut next = 0;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('%') {
            out.push('%');
            rest = after;
            continue;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let which: Option<usize> = rest[..digits].parse().ok().filter(|_| numbered);
        let end = rest.as_bytes().get(digits);
        let which = which.filter(|_| matches!(end, Some(b'$' | b'%')));
        let value = values.get(which.map_or(next, |w| w.wrapping_sub(1))).ok_or("too few values for the text")?;
        match which {
            Some(_) => {
                rest = &rest[digits + 1..];
                if end == Some(&b'%') {
                    out.push_str(&value.plain());
                    continue;
                }
            }
            None => next += 1,
        }
        let flags = rest.bytes().take_while(|b| b"-+ #0".contains(b)).count();
        let (left, plus, space, zeros) = (rest[..flags].contains('-'), rest[..flags].contains('+'), rest[..flags].contains(' '), rest[..flags].contains('0'));
        rest = &rest[flags..];
        let wide = rest.bytes().take_while(u8::is_ascii_digit).count();
        let width: usize = rest[..wide].parse().unwrap_or(0).min(1000);
        rest = &rest[wide..];
        let mut digits = None;
        if let Some(after) = rest.strip_prefix('.') {
            let n = after.bytes().take_while(u8::is_ascii_digit).count();
            digits = Some(after[..n].parse().unwrap_or(0).min(100usize));
            rest = &after[n..];
        }
        // (the original accepts sizes, too)
        rest = rest.trim_start_matches(['l', 'h', 'z']);
        let kind = rest.chars().next().ok_or("a text ends with %")?;
        rest = &rest[kind.len_utf8()..];
        let (sign, body) = written(kind, value, digits)?;
        let sign = match sign {
            true => "-",
            false if kind == 's' => "",
            false if plus => "+",
            false if space => " ",
            false => "",
        };
        let fill = width.saturating_sub(sign.len() + body.chars().count());
        let _ = match () {
            _ if left => write!(out, "{sign}{body}{:fill$}", ""),
            _ if zeros && kind != 's' => write!(out, "{sign}{:0<fill$}{body}", ""),
            _ => write!(out, "{:fill$}{sign}{body}", ""),
        };
    }
    Ok(out + rest)
}

/// Whether it is below zero, and the rest.
fn written(kind: char, value: &Value, digits: Option<usize>) -> Result<(bool, String), String> {
    let number = match value {
        Value::Int(n) => Some(*n as f64),
        Value::Num(n) => Some(*n),
        Value::Text(t) => t.trim().parse::<f64>().ok(),
    };
    let wrong = || format!("%{kind} needs a number");
    Ok(match kind {
        's' => {
            let t = value.plain();
            (false, digits.map_or(t.clone(), |n| t.chars().take(n).collect()))
        }
        'd' | 'i' | 'u' => {
            let n = match value {
                Value::Int(n) => *n,
                _ => wusel_lua::Value::Num(number.ok_or_else(wrong)?).integer().ok_or("the number has no whole value")?,
            };
            (n < 0, format!("{:0>1$}", n.unsigned_abs(), digits.unwrap_or(1)))
        }
        'x' | 'X' => {
            let n = if let Value::Int(n) = value { *n } else { number.ok_or_else(wrong)? as i64 };
            (false, if kind == 'x' { format!("{n:x}") } else { format!("{n:X}") })
        }
        'c' => (false, char::from_u32(number.ok_or_else(wrong)? as u32).unwrap_or(' ').to_string()),
        'f' | 'F' => {
            let n = number.ok_or_else(wrong)?;
            (n.is_sign_negative(), format!("{:.*}", digits.unwrap_or(6), n.abs()))
        }
        'g' => {
            let n = number.ok_or_else(wrong)?;
            (n < 0.0, wusel_lua::written(&wusel_lua::Value::Num(n.abs())).trim_end_matches(".0").into())
        }
        _ => return Err(format!("%{kind} is not known")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct German;

    impl Words for German {
        fn text(&self, _: &str, context: &str, english: &str) -> String {
            match (context, english) {
                ("", "%1$s had %2$s.") => "%2$s waren bei %1$s.",
                ("", "Total: %i%%") => "Gesamt: %i%%",
                ("verb", "Fish") => "Angeln",
                _ => english,
            }
            .into()
        }

        fn count(&self, _: &str, _: &str, _: &str, _: &str, n: u32) -> String {
            if n == 1 { "%i Baum" } else { "%i Bäume" }.into()
        }

        fn player(&self, number: u8) -> String {
            ["", "Ada", "Bo"][usize::from(number)].into()
        }

        fn thing(&self, _: &str, name: &str) -> String {
            name.to_uppercase()
        }

        fn key(&self, name: &str) -> String {
            name.into()
        }
    }

    #[test]
    fn numbers() {
        let f = |t: &str, v: &[Value]| format(t, v, true).unwrap();
        assert_eq!(f("%02d:%2$02d %1$s", &[Value::Int(5), Value::Int(61)]), "05:61 5");
        assert_eq!(f("%3.0f%% %-4i| %+d %5.2f", &[Value::Num(49.6), Value::Int(7), Value::Int(3), Value::Num(-1.255)]), " 50% 7   | +3 -1.25");
        assert_eq!(f("%2% of %1%", &[Value::Int(2), Value::Text("a".into())]), "a of 2");
        assert!(format("%d", &[Value::Text("x".into())], false).is_err());
        assert!(format("%s %s", &[Value::Int(1)], false).is_err());
    }

    #[test]
    fn nothing_is_said_before_somebody_reads_it() {
        let trees = format(&count("", "", "%i tree", "%i trees", 3), &[Value::Int(3)], false).unwrap();
        let had = format(&("<p>".to_string() + &text("w", "", "%1$s had %2$s.") + "</p>"), &[Value::Text(player(2)), Value::Text(trees)], true).unwrap();
        assert_eq!(spoken(&(had + &text("", "verb", "Fish") + "!"), &German), "<p>3 Bäume waren bei Bo.</p>Angeln!");
        let total = format(&text("", "", "Total: %i%%"), &[Value::Num(12.0)], false).unwrap();
        assert_eq!(spoken(&total, &German), "Gesamt: 12%");
        assert_eq!(spoken(&(thing("ware", "log") + "s"), &German), "LOGs");
        assert_eq!(text("", "", ""), "");
    }
}
