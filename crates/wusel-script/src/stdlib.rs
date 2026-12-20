//! The Lua 3.2 libraries the game opens: base functions and the string
//! library. File I/O is absent (set to nil by the game); the harmless
//! I/O functions are deterministic stand-ins.
//!
//! Builtin ids are stored in saved states: append new entries only.

use crate::value::{Obj, Table, Value, fmt_g, num_to_string};
use crate::{Host, Lua, LuaError, VERSION};

const NAMES: &[&str] = &[
    "print",
    "type",
    "tostring",
    "tonumber",
    "next",
    "nextvar",
    "getn",
    "tinsert",
    "tremove",
    "sort",
    "foreach",
    "foreachi",
    "foreachvar",
    "getglobal",
    "setglobal",
    "rawgetglobal",
    "rawsetglobal",
    "rawgettable",
    "rawsettable",
    "call",
    "dostring",
    "dofile",
    "assert",
    "error",
    "_ALERT",
    "tag",
    "newtag",
    "settag",
    "settagmethod",
    "gettagmethod",
    "copytagmethods",
    "seterrormethod",
    "collectgarbage",
    "strlen",
    "strsub",
    "strlower",
    "strupper",
    "strchar",
    "strrep",
    "ascii",
    "strbyte",
    "format",
    "strfind",
    "gsub",
    "write",
    "date",
    "clock",
    "getenv",
    "exit",
];

pub fn open(l: &mut Lua) {
    for (i, n) in NAMES.iter().enumerate() {
        l.set_global(n, Value::Builtin(i as u16));
    }
    l.set_global("_VERSION", Value::str(VERSION));
}

pub fn tostring(v: &Value) -> String {
    match v {
        Value::Nil => "nil".into(),
        Value::Num(n) => num_to_string(*n),
        Value::Str(s) => s.to_string_lossy(),
        Value::Table(i) => format!("table: 0x{i:08x}"),
        Value::Func(i) => format!("function: 0x{i:08x}"),
        Value::Builtin(i) => format!(
            "function: builtin {}",
            NAMES.get(*i as usize).unwrap_or(&"?")
        ),
        Value::Host(i) => format!("function: host 0x{i:04x}"),
    }
}

fn tostring_bytes(v: &Value) -> Vec<u8> {
    match v {
        Value::Str(s) => s.as_bytes().to_vec(),
        v => tostring(v).into_bytes(),
    }
}

/// Builtin error: a plain message (located by the caller) or a nested error.
enum E {
    Msg(String),
    Lua(LuaError),
}

impl From<LuaError> for E {
    fn from(e: LuaError) -> Self {
        E::Lua(e)
    }
}

fn err<T>(m: impl Into<String>) -> Result<T, E> {
    Err(E::Msg(m.into()))
}

type R = Result<Vec<Value>, E>;

struct Args<'a> {
    name: &'static str,
    v: &'a [Value],
}

impl Args<'_> {
    fn get(&self, i: usize) -> Value {
        self.v.get(i).cloned().unwrap_or(Value::Nil)
    }

    fn bad<T>(&self, i: usize, what: &str) -> Result<T, E> {
        err(format!(
            "bad argument #{} to function `{}' ({what} expected)",
            i + 1,
            self.name
        ))
    }

    fn num(&self, i: usize) -> Result<f64, E> {
        match self.get(i).to_num() {
            Some(n) => Ok(n),
            None => self.bad(i, "number"),
        }
    }

    fn opt_num(&self, i: usize, d: f64) -> Result<f64, E> {
        if self.get(i).is_nil() {
            Ok(d)
        } else {
            self.num(i)
        }
    }

    fn str(&self, i: usize) -> Result<Vec<u8>, E> {
        match self.get(i) {
            Value::Str(s) => Ok(s.as_bytes().to_vec()),
            Value::Num(n) => Ok(num_to_string(n).into_bytes()),
            _ => self.bad(i, "string"),
        }
    }

    fn table(&self, i: usize) -> Result<Value, E> {
        match self.get(i) {
            v @ Value::Table(_) => Ok(v),
            _ => self.bad(i, "table"),
        }
    }

    fn func(&self, i: usize) -> Result<Value, E> {
        let v = self.get(i);
        if v.is_function() {
            Ok(v)
        } else {
            self.bad(i, "function")
        }
    }
}

fn one(v: Value) -> R {
    Ok(vec![v])
}

fn num(n: f64) -> R {
    Ok(vec![Value::Num(n)])
}

fn tbl(l: &Lua, v: &Value) -> Table {
    l.table(v).cloned().unwrap_or_default()
}

pub fn call_builtin(
    l: &mut Lua,
    host: &mut dyn Host,
    id: u16,
    args: Vec<Value>,
) -> Result<Vec<Value>, LuaError> {
    match builtin(l, host, id, &args) {
        Ok(v) => Ok(v),
        Err(E::Msg(m)) => Err(l.make_error(m)),
        Err(E::Lua(e)) => Err(e),
    }
}

fn builtin(l: &mut Lua, host: &mut dyn Host, id: u16, args: &[Value]) -> R {
    let name = NAMES.get(id as usize).copied().unwrap_or("?");
    let a = Args { name, v: args };
    match name {
        "print" | "write" | "_ALERT" => {
            let line: Vec<String> = args.iter().map(tostring).collect();
            if l.output.len() < 10_000 {
                l.output.push(line.join("\t"));
            }
            Ok(Vec::new())
        }
        "type" => one(Value::str(a.get(0).type_name())),
        "tostring" => one(Value::bytes(&tostring_bytes(&a.get(0)))),
        "tonumber" => {
            let v = a.get(0);
            if a.get(1).is_nil() {
                return one(v.to_num().map_or(Value::Nil, Value::Num));
            }
            let base = a.num(1)? as u32;
            let s = tostring(&v);
            let t = s.trim();
            if !(2..=36).contains(&base) || t.is_empty() {
                return one(Value::Nil);
            }
            match i64::from_str_radix(t, base) {
                Ok(n) => num(n as f64),
                Err(_) => one(Value::Nil),
            }
        }
        "next" => {
            let t = a.table(0)?;
            let r = l.table(&t).unwrap().next(&a.get(1));
            match r {
                Ok(Some((k, v))) => Ok(vec![k, v]),
                Ok(None) => one(Value::Nil),
                Err(()) => err("invalid key for `next'"),
            }
        }
        "nextvar" => {
            let g = l.globals();
            let r = l.table(&g).unwrap().next(&a.get(0));
            match r {
                Ok(Some((k, v))) => Ok(vec![k, v]),
                Ok(None) => one(Value::Nil),
                Err(()) => err("invalid key for `nextvar'"),
            }
        }
        "getn" => {
            let t = a.table(0)?;
            num(l.table(&t).unwrap().getn())
        }
        "tinsert" => {
            let t = a.table(0)?;
            let n = l.table(&t).unwrap().getn();
            let (pos, v) = if args.len() >= 3 {
                (a.num(1)?, a.get(2))
            } else {
                (n + 1.0, a.get(1))
            };
            l.set(&t, Value::str("n"), Value::Num(n + 1.0));
            let mut i = n;
            while i >= pos {
                let v = l.get(&t, &Value::Num(i));
                l.set(&t, Value::Num(i + 1.0), v);
                i -= 1.0;
            }
            l.set(&t, Value::Num(pos), v);
            Ok(Vec::new())
        }
        "tremove" => {
            let t = a.table(0)?;
            let n = l.table(&t).unwrap().getn();
            let pos = a.opt_num(1, n)?;
            if n <= 0.0 {
                return one(Value::Nil);
            }
            let removed = l.get(&t, &Value::Num(pos));
            l.set(&t, Value::str("n"), Value::Num(n - 1.0));
            let mut i = pos;
            while i < n {
                let v = l.get(&t, &Value::Num(i + 1.0));
                l.set(&t, Value::Num(i), v);
                i += 1.0;
            }
            l.set(&t, Value::Num(n), Value::Nil);
            one(removed)
        }
        "sort" => {
            let t = a.table(0)?;
            let comp = a.get(1);
            let n = l.table(&t).unwrap().getn() as i64;
            let mut items: Vec<Value> = (1..=n).map(|i| l.get(&t, &Value::Num(i as f64))).collect();
            // Stable binary-insertion sort (deterministic for any comparator).
            let mut sorted: Vec<Value> = Vec::with_capacity(items.len());
            for v in items.drain(..) {
                let (mut lo, mut hi) = (0usize, sorted.len());
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    if less(l, host, &comp, &v, &sorted[mid])? {
                        hi = mid;
                    } else {
                        lo = mid + 1;
                    }
                }
                sorted.insert(lo, v);
            }
            for (i, v) in sorted.into_iter().enumerate() {
                l.set(&t, Value::Num((i + 1) as f64), v);
            }
            Ok(Vec::new())
        }
        "foreach" => {
            let t = a.table(0)?;
            let f = a.func(1)?;
            let entries: Vec<(Value, Value)> = tbl(l, &t).iter().cloned().collect();
            for (k, v) in entries {
                let r = l.call_value(host, &f, vec![k, v])?;
                if let Some(r) = r.into_iter().next().filter(|r| !r.is_nil()) {
                    return one(r);
                }
            }
            Ok(Vec::new())
        }
        "foreachi" => {
            let t = a.table(0)?;
            let f = a.func(1)?;
            let n = l.table(&t).unwrap().getn() as i64;
            for i in 1..=n {
                let v = l.get(&t, &Value::Num(i as f64));
                let r = l.call_value(host, &f, vec![Value::Num(i as f64), v])?;
                if let Some(r) = r.into_iter().next().filter(|r| !r.is_nil()) {
                    return one(r);
                }
            }
            Ok(Vec::new())
        }
        "foreachvar" => {
            let f = a.func(0)?;
            let g = l.globals();
            let entries: Vec<(Value, Value)> = tbl(l, &g).iter().cloned().collect();
            for (k, v) in entries {
                let r = l.call_value(host, &f, vec![k, v])?;
                if let Some(r) = r.into_iter().next().filter(|r| !r.is_nil()) {
                    return one(r);
                }
            }
            Ok(Vec::new())
        }
        "getglobal" | "rawgetglobal" => {
            let n = a.str(0)?;
            let g = l.globals();
            one(l.get(&g, &Value::bytes(&n)))
        }
        "setglobal" | "rawsetglobal" => {
            let n = a.str(0)?;
            let g = l.globals();
            l.set(&g, Value::bytes(&n), a.get(1));
            Ok(Vec::new())
        }
        "rawgettable" => {
            let t = a.table(0)?;
            one(l.get(&t, &a.get(1)))
        }
        "rawsettable" => {
            let t = a.table(0)?;
            l.set(&t, a.get(1), a.get(2));
            Ok(Vec::new())
        }
        "call" => {
            let f = a.func(0)?;
            let t = a.table(1)?;
            let n = l.table(&t).unwrap().getn() as i64;
            let cargs: Vec<Value> = (1..=n).map(|i| l.get(&t, &Value::Num(i as f64))).collect();
            let protected = matches!(a.get(2), Value::Str(ref s) if s.as_bytes().contains(&b'x'));
            match l.call_value(host, &f, cargs) {
                Ok(r) => Ok(r),
                Err(e) if protected => {
                    l.output.push(e.to_string());
                    one(Value::Nil)
                }
                Err(e) => Err(e.into()),
            }
        }
        "dostring" => {
            let src = a.str(0)?;
            let cname = match a.get(1) {
                Value::Str(s) => s.to_string_lossy(),
                _ => "(dostring)".into(),
            };
            let chunk = match l.load(&cname, &src) {
                Ok(c) => c,
                Err(e) => {
                    l.output.push(e.to_string());
                    return one(Value::Nil);
                }
            };
            let f = l.heap.alloc(Obj::Closure(crate::value::Closure {
                chunk,
                proto: 0,
                upvals: Vec::new(),
            }));
            match l.call_value(host, &Value::Func(f), Vec::new()) {
                Ok(r) if r.is_empty() => one(Value::Num(1.0)),
                Ok(r) => Ok(r),
                Err(e) => {
                    l.output.push(e.to_string());
                    one(Value::Nil)
                }
            }
        }
        "dofile" => one(Value::Nil),
        "assert" => {
            if a.get(0).is_nil() {
                let m = match a.get(1) {
                    Value::Str(s) => s.to_string_lossy(),
                    _ => String::new(),
                };
                err(format!("assertion failed! {m}"))
            } else {
                Ok(Vec::new())
            }
        }
        "error" => {
            let m = match a.get(0) {
                Value::Nil => "unknown error".to_string(),
                v => tostring(&v),
            };
            err(m)
        }
        "tag" => num(match a.get(0) {
            Value::Nil => -7.0,
            Value::Num(_) => -2.0,
            Value::Str(_) => -3.0,
            Value::Table(_) => -4.0,
            Value::Func(_) => -5.0,
            _ => -6.0,
        }),
        "newtag" => num(1.0),
        "settag" | "settagmethod" | "gettagmethod" | "copytagmethods" | "seterrormethod" => {
            one(Value::Nil)
        }
        "collectgarbage" => num(0.0),
        "strlen" => num(a.str(0)?.len() as f64),
        "strsub" => {
            let s = a.str(0)?;
            let len = s.len() as f64;
            let rel = |p: f64| if p < 0.0 { len + p + 1.0 } else { p };
            let i = rel(a.num(1)?.trunc()).max(1.0);
            let j = rel(a.opt_num(2, -1.0)?.trunc()).min(len);
            if i <= j {
                one(Value::bytes(&s[i as usize - 1..j as usize]))
            } else {
                one(Value::str(""))
            }
        }
        "strlower" => one(Value::bytes(&a.str(0)?.to_ascii_lowercase())),
        "strupper" => one(Value::bytes(&a.str(0)?.to_ascii_uppercase())),
        "strchar" => {
            let mut out = Vec::new();
            for i in 0..args.len() {
                out.push(a.num(i)? as i64 as u8);
            }
            one(Value::bytes(&out))
        }
        "strrep" => {
            let s = a.str(0)?;
            let n = a.num(1)?.max(0.0) as usize;
            if s.len().saturating_mul(n) > 1 << 24 {
                return err("strrep: result too large");
            }
            one(Value::bytes(&s.repeat(n)))
        }
        "ascii" | "strbyte" => {
            let s = a.str(0)?;
            let i = a.opt_num(1, 1.0)? as i64;
            let i = if i < 0 { s.len() as i64 + i + 1 } else { i };
            match s.get((i - 1).max(0) as usize).filter(|_| i >= 1) {
                Some(&b) => num(b as f64),
                None => one(Value::Nil),
            }
        }
        "format" => {
            let f = a.str(0)?;
            format(&f, &args[1..]).map(|s| vec![Value::bytes(&s)])
        }
        "strfind" => {
            // Plain substring search (patterns are not used by any script).
            let s = a.str(0)?;
            let p = a.str(1)?;
            let init = a.opt_num(2, 1.0)? as i64;
            let init = if init < 0 {
                s.len() as i64 + init + 1
            } else {
                init
            }
            .max(1) as usize;
            if init > s.len() + 1 {
                return one(Value::Nil);
            }
            match find(&s[init - 1..], &p) {
                Some(pos) => {
                    let st = init + pos;
                    Ok(vec![
                        Value::Num(st as f64),
                        Value::Num((st + p.len() - 1) as f64),
                    ])
                }
                None => one(Value::Nil),
            }
        }
        "gsub" => {
            let s = a.str(0)?;
            let p = a.str(1)?;
            let repl = a.get(2);
            let max = a.opt_num(3, f64::INFINITY)?;
            let mut out = Vec::new();
            let mut i = 0;
            let mut count = 0.0;
            while i <= s.len() && count < max && !p.is_empty() {
                match find(&s[i..], &p) {
                    Some(pos) => {
                        out.extend_from_slice(&s[i..i + pos]);
                        let m = Value::bytes(&p);
                        let r = match &repl {
                            Value::Str(r) => Value::Str(r.clone()),
                            Value::Num(n) => Value::Num(*n),
                            Value::Table(_) => l.get(&repl, &m),
                            f if f.is_function() => l
                                .call_value(host, f, vec![m])?
                                .into_iter()
                                .next()
                                .unwrap_or(Value::Nil),
                            _ => return a.bad(2, "string or function"),
                        };
                        match r {
                            Value::Nil => out.extend_from_slice(&p),
                            r => out.extend_from_slice(&tostring_bytes(&r)),
                        }
                        i += pos + p.len();
                        count += 1.0;
                    }
                    None => break,
                }
            }
            if i < s.len() {
                out.extend_from_slice(&s[i..]);
            }
            Ok(vec![Value::bytes(&out), Value::Num(count)])
        }
        "date" => one(Value::str("")),
        "clock" => num(0.0),
        "getenv" => one(Value::Nil),
        "exit" => Ok(Vec::new()),
        _ => err(format!("unknown builtin {id}")),
    }
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    if n.is_empty() {
        return Some(0);
    }
    h.windows(n.len()).position(|w| w == n)
}

fn less(l: &mut Lua, host: &mut dyn Host, comp: &Value, a: &Value, b: &Value) -> Result<bool, E> {
    if comp.is_function() {
        let r = l.call_value(host, comp, vec![a.clone(), b.clone()])?;
        return Ok(r.first().is_some_and(Value::truthy));
    }
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => Ok(x < y),
        (Value::Str(x), Value::Str(y)) => Ok(x.as_bytes() < y.as_bytes()),
        _ => err(format!(
            "unexpected type at comparison ({} with {})",
            a.type_name(),
            b.type_name()
        )),
    }
}

/// `format` with C conversions `d i u c o x X e E f g G q s %`.
fn format(f: &[u8], args: &[Value]) -> Result<Vec<u8>, E> {
    let mut out = Vec::new();
    let mut ai = 0;
    let mut i = 0;
    let next_arg = |ai: &mut usize| {
        let v = args.get(*ai).cloned().unwrap_or(Value::Nil);
        *ai += 1;
        v
    };
    while i < f.len() {
        let c = f[i];
        i += 1;
        if c != b'%' {
            out.push(c);
            continue;
        }
        if f.get(i) == Some(&b'%') {
            out.push(b'%');
            i += 1;
            continue;
        }
        let mut flags = String::new();
        while let Some(&c) = f.get(i).filter(|c| b"-+ #0".contains(c)) {
            flags.push(c as char);
            i += 1;
        }
        let mut width = 0usize;
        while let Some(&c) = f.get(i).filter(|c| c.is_ascii_digit()) {
            width = width * 10 + (c - b'0') as usize;
            i += 1;
        }
        let mut prec: Option<usize> = None;
        if f.get(i) == Some(&b'.') {
            i += 1;
            let mut p = 0;
            while let Some(&c) = f.get(i).filter(|c| c.is_ascii_digit()) {
                p = p * 10 + (c - b'0') as usize;
                i += 1;
            }
            prec = Some(p);
        }
        let Some(&conv) = f.get(i) else {
            return err("invalid format (incomplete conversion)");
        };
        i += 1;
        let left = flags.contains('-');
        let zero = flags.contains('0') && !left;
        let plus = flags.contains('+');
        let space = flags.contains(' ');
        let alt = flags.contains('#');
        let arg = next_arg(&mut ai);
        let need_num = |v: &Value| -> Result<f64, E> {
            v.to_num().map_or_else(
                || err("bad argument to function `format' (number expected)"),
                Ok,
            )
        };
        let sign = |neg: bool| {
            if neg {
                "-"
            } else if plus {
                "+"
            } else if space {
                " "
            } else {
                ""
            }
        };
        let body: (String, String) = match conv {
            b'd' | b'i' => {
                let n = need_num(&arg)?.trunc() as i64;
                let mut digits = n.unsigned_abs().to_string();
                if let Some(p) = prec {
                    while digits.len() < p {
                        digits.insert(0, '0');
                    }
                }
                (sign(n < 0).to_string(), digits)
            }
            b'u' => (
                String::new(),
                (need_num(&arg)?.trunc() as i64 as u32).to_string(),
            ),
            b'o' => (
                String::new(),
                format!("{:o}", need_num(&arg)?.trunc() as i64 as u32),
            ),
            b'x' => (
                if alt { "0x".into() } else { String::new() },
                format!("{:x}", need_num(&arg)?.trunc() as i64 as u32),
            ),
            b'X' => (
                if alt { "0X".into() } else { String::new() },
                format!("{:X}", need_num(&arg)?.trunc() as i64 as u32),
            ),
            b'c' => {
                out.push(need_num(&arg)? as i64 as u8);
                continue;
            }
            b'f' | b'F' => {
                let n = need_num(&arg)?;
                (
                    sign(n.is_sign_negative() && n != 0.0).to_string(),
                    format!("{:.*}", prec.unwrap_or(6), n.abs()),
                )
            }
            b'e' | b'E' => {
                let n = need_num(&arg)?;
                let s = format!("{:.*e}", prec.unwrap_or(6), n.abs());
                let (m, e) = s.split_once('e').unwrap();
                let e: i32 = e.parse().unwrap();
                let s = format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
                (
                    sign(n.is_sign_negative() && n != 0.0).to_string(),
                    if conv == b'E' { s.to_uppercase() } else { s },
                )
            }
            b'g' | b'G' => {
                let n = need_num(&arg)?;
                let s = fmt_g(n.abs(), prec.unwrap_or(6).max(1), alt);
                (
                    sign(n.is_sign_negative() && n != 0.0).to_string(),
                    if conv == b'G' { s.to_uppercase() } else { s },
                )
            }
            b'q' => {
                let s = tostring_bytes(&arg);
                out.push(b'"');
                for b in s {
                    match b {
                        b'"' | b'\\' | b'\n' => {
                            out.push(b'\\');
                            out.push(b);
                        }
                        _ => out.push(b),
                    }
                }
                out.push(b'"');
                continue;
            }
            b's' => {
                let mut s = match &arg {
                    Value::Str(s) => s.as_bytes().to_vec(),
                    Value::Num(n) => num_to_string(*n).into_bytes(),
                    _ => return err("bad argument to function `format' (string expected)"),
                };
                if let Some(p) = prec {
                    s.truncate(p);
                }
                let pad = width.saturating_sub(s.len());
                if !left {
                    out.extend(std::iter::repeat_n(b' ', pad));
                }
                out.extend_from_slice(&s);
                if left {
                    out.extend(std::iter::repeat_n(b' ', pad));
                }
                continue;
            }
            other => {
                return err(format!("invalid option `%{}' in format", other as char));
            }
        };
        let (pre, digits) = body;
        let len = pre.len() + digits.len();
        let pad = width.saturating_sub(len);
        if left {
            out.extend_from_slice(pre.as_bytes());
            out.extend_from_slice(digits.as_bytes());
            out.extend(std::iter::repeat_n(b' ', pad));
        } else if zero {
            out.extend_from_slice(pre.as_bytes());
            out.extend(std::iter::repeat_n(b'0', pad));
            out.extend_from_slice(digits.as_bytes());
        } else {
            out.extend(std::iter::repeat_n(b' ', pad));
            out.extend_from_slice(pre.as_bytes());
            out.extend_from_slice(digits.as_bytes());
        }
    }
    Ok(out)
}
