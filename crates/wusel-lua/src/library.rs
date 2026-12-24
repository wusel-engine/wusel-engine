// SPDX-License-Identifier: GPL-3.0-or-later

//! The functions of Lua itself. In a savegame they are known by their names.

use crate::pattern::{self, Match};
use crate::value::{Ref, Table, Text, Value, number, whole};
use crate::vm::{Args, Error, Host, Lua, Nobody, PAIR, Result, Status, first};
use wusel_script::value::fmt_g;

type Plain = fn(&mut Lua, &mut dyn Host, Args) -> Result<Vec<Value>>;

#[derive(Clone, Copy)]
pub(crate) enum Fun {
    Plain(Plain),
    /// `pcall`
    Guarded,
    Yield,
    Resume,
}

/// Bytes of the longest text a script can make.
pub(crate) const LONGEST: usize = 1 << 26;
/// Results of `table.unpack` and the like.
const MOST: usize = 100_000;

use Fun::Plain as P;

const FUNCTIONS: &[(&str, Fun)] = &[
    ("assert", P(assert)),
    ("collectgarbage", P(|_, _, _| one(0i64))),
    ("error", P(error)),
    ("getmetatable", P(getmetatable)),
    ("ipairs", P(ipairs)),
    ("load", P(load)),
    ("next", P(next)),
    ("pairs", P(pairs)),
    ("pcall", Fun::Guarded),
    ("print", P(print)),
    ("rawequal", P(|_, _, a| one(a.get(0) == a.get(1)))),
    ("rawget", P(|l, _, a| Ok(vec![l.table(a.table(0)?).get(a.get(1))]))),
    ("rawlen", P(rawlen)),
    ("rawset", P(rawset)),
    ("select", P(select)),
    ("setmetatable", P(setmetatable)),
    ("tonumber", P(tonumber)),
    ("tostring", P(|l, h, a| Ok(vec![Value::Text(tostring(l, h, a.get(0))?)]))),
    ("type", P(|_, _, a| one(a.get(0).kind()))),
    ("coroutine.create", P(|l, _, a| Ok(vec![Value::Thread(l.thread(a.get(0).clone()))]))),
    ("coroutine.isyieldable", P(|l, _, _| one(l.can_yield()))),
    ("coroutine.resume", Fun::Resume),
    ("coroutine.running", P(|l, _, _| Ok(vec![l.running().map_or(Value::Nil, Value::Thread), false.into()]))),
    ("coroutine.status", P(status)),
    ("coroutine.yield", Fun::Yield),
    ("math.abs", P(|_, _, a| numeric(&a, |n| n.wrapping_abs().into(), |x| x.abs().into()))),
    ("math.acos", P(|_, _, a| one(libm::acos(a.number(0)?)))),
    ("math.asin", P(|_, _, a| one(libm::asin(a.number(0)?)))),
    ("math.atan", P(|_, _, a| one(libm::atan2(a.number(0)?, if a.get(1).is_nil() { 1.0 } else { a.number(1)? })))),
    ("math.ceil", P(|_, _, a| numeric(&a, Value::Int, |x| rounded(x.ceil())))),
    ("math.cos", P(|_, _, a| one(libm::cos(a.number(0)?)))),
    ("math.deg", P(|_, _, a| one(a.number(0)? * (180.0 / std::f64::consts::PI)))),
    ("math.exp", P(|_, _, a| one(libm::exp(a.number(0)?)))),
    ("math.floor", P(|_, _, a| numeric(&a, Value::Int, |x| rounded(x.floor())))),
    ("math.fmod", P(fmod)),
    ("math.log", P(log)),
    ("math.max", P(|l, h, a| extreme(l, h, a, false))),
    ("math.min", P(|l, h, a| extreme(l, h, a, true))),
    ("math.modf", P(modf)),
    ("math.pow", P(|_, _, a| one(power(a.number(0)?, a.number(1)?)))),
    ("math.rad", P(|_, _, a| one(a.number(0)? * (std::f64::consts::PI / 180.0)))),
    ("math.random", P(random)),
    // (the host has the numbers, nobody else changes them)
    ("math.randomseed", P(|_, _, _| Ok(Vec::new()))),
    ("math.sin", P(|_, _, a| one(libm::sin(a.number(0)?)))),
    ("math.sqrt", P(|_, _, a| one(a.number(0)?.sqrt()))),
    ("math.tan", P(|_, _, a| one(libm::tan(a.number(0)?)))),
    ("math.tointeger", P(|_, _, a| Ok(vec![if a.get(0).text().is_some() { None } else { a.get(0).integer() }.map_or(Value::Nil, Value::Int)]))),
    ("math.type", P(kind_of_number)),
    ("math.ult", P(|_, _, a| one((a.integer(0)? as u64) < a.integer(1)? as u64))),
    ("string.byte", P(byte)),
    ("string.char", P(char)),
    ("string.find", P(|l, _, a| find_or_match(l, a, true))),
    ("string.format", P(format)),
    ("string.gsub", P(gsub)),
    ("string.len", P(|_, _, a| one(a.text(0)?.bytes().len() as i64))),
    ("string.lower", P(|_, _, a| bytes(a.text(0)?.bytes().to_ascii_lowercase()))),
    ("string.match", P(|l, _, a| find_or_match(l, a, false))),
    ("string.rep", P(rep)),
    ("string.reverse", P(|_, _, a| bytes(a.text(0)?.bytes().iter().rev().copied().collect()))),
    ("string.sub", P(sub)),
    ("string.upper", P(|_, _, a| bytes(a.text(0)?.bytes().to_ascii_uppercase()))),
    ("table.concat", P(concat)),
    ("table.insert", P(insert)),
    ("table.move", P(shift)),
    ("table.pack", P(pack)),
    ("table.remove", P(remove)),
    ("table.sort", P(sort)),
    ("table.unpack", P(unpack)),
    // not to be seen from scripts
    ("(next of ipairs)", P(next_of_ipairs)),
    ("(step of gmatch)", P(step_of_gmatch)),
];

pub(crate) fn find(name: &str) -> Option<Fun> {
    FUNCTIONS.iter().find(|f| f.0 == name).map(|f| f.1)
}

/// Everything in its place; `texts` becomes `string`.
pub(crate) fn open(lua: &mut Lua, texts: Ref) {
    lua.set_global("string", Value::Table(texts));
    for t in ["coroutine", "math", "table"] {
        let v = lua.add_table(Table::default());
        lua.set_global(t, v);
    }
    let mut step = Value::Nil;
    for (name, _) in FUNCTIONS {
        let f = lua.add_own(name);
        match name.split_once('.') {
            _ if name.starts_with('(') => step = f,
            Some((t, name)) => {
                if let Value::Table(t) = lua.global(t) {
                    lua.table_mut(t).set(name.into(), f);
                }
            }
            None => lua.set_global(name, f),
        }
    }
    if let Value::Table(m) = lua.global("math") {
        let numbers = [("pi", std::f64::consts::PI.into()), ("huge", f64::INFINITY.into()), ("maxinteger", i64::MAX.into()), ("mininteger", i64::MIN.into())];
        numbers.into_iter().for_each(|(name, v)| lua.table_mut(m).set(name.into(), v));
    }
    lua.set_global("_G", Value::Table(lua.globals));
    lua.set_global("_VERSION", "Lua 5.3".into());
    let prelude = lua.compile("library", include_bytes!("prelude.lua")).expect("it compiles");
    lua.call(&mut Nobody, prelude, vec![step]).expect("it runs");
    lua.clean_now();
}

fn one(v: impl Into<Value>) -> Result<Vec<Value>> {
    Ok(vec![v.into()])
}

fn bytes(b: Vec<u8>) -> Result<Vec<Value>> {
    Ok(vec![Value::Text(b.as_slice().into())])
}

fn wrong<T>(text: impl Into<String>) -> Result<T> {
    Err(Error::new(text))
}

/// Without looking at metatables or names of objects.
pub fn written(v: &Value) -> String {
    match v {
        Value::Nil => "nil".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Num(n) => {
            let s = fmt_g(*n, 14, false);
            // (one can see that it is no whole number type)
            if s.bytes().all(|c| c.is_ascii_digit() || c == b'-') { s + ".0" } else { s }
        }
        Value::Text(t) => t.to_string(),
        Value::Table(r) => format!("table: 0x{r:08x}"),
        Value::Function(r) => format!("function: 0x{r:08x}"),
        Value::Native(r) => format!("function: builtin: {r:08x}"),
        Value::Thread(r) => format!("thread: 0x{r:08x}"),
        Value::Object(o) => format!("userdata: {}:{}", o.class, o.id),
    }
}

fn tostring(lua: &mut Lua, host: &mut dyn Host, v: &Value) -> Result<Text> {
    match v {
        Value::Text(t) => return Ok(t.clone()),
        Value::Object(o) => return Ok(host.name(*o).as_str().into()),
        _ => {}
    }
    let f = lua.meta(v, "__tostring");
    if f.is_nil() {
        return Ok(written(v).as_str().into());
    }
    match first(lua.call(host, f, vec![v.clone()])?) {
        Value::Text(t) => Ok(t),
        v @ (Value::Int(_) | Value::Num(_)) => Ok(written(&v).as_str().into()),
        _ => wrong("__tostring gave no string"),
    }
}

/// `^`
pub(crate) fn power(a: f64, b: f64) -> f64 {
    libm::pow(a, b)
}

fn rounded(x: f64) -> Value {
    whole(x).map_or(Value::Num(x), Value::Int)
}

fn numeric(a: &Args, int: fn(i64) -> Value, num: fn(f64) -> Value) -> Result<Vec<Value>> {
    let v = a.get(0);
    let v = v.text().and_then(|t| number(t.bytes())).unwrap_or_else(|| v.clone());
    one(match v {
        Value::Int(n) => int(n),
        _ => num(a.number(0)?),
    })
}

// ---------------------------------------------------------------- basics

fn assert(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    if a.get(0).truthy() {
        return Ok(a.0);
    }
    match a.0.into_iter().nth(1) {
        Some(value) => Err(Error { value, places: Vec::new() }),
        None => wrong("assertion failed!"),
    }
}

fn error(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    Err(Error { value: first(a.0), places: Vec::new() })
}

fn getmetatable(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let shown = lua.meta(a.get(0), "__metatable");
    one(match a.get(0) {
        _ if !shown.is_nil() => shown,
        Value::Table(t) => lua.table(*t).meta.map_or(Value::Nil, Value::Table),
        _ => Value::Nil,
    })
}

fn setmetatable(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let meta = if a.get(1).is_nil() { None } else { Some(a.table(1)?) };
    if !lua.meta(a.get(0), "__metatable").is_nil() {
        return wrong("cannot change a protected metatable");
    }
    lua.table_mut(a.table(0)?).meta = meta;
    one(a.get(0).clone())
}

fn next(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    match lua.table(a.table(0)?).next(a.get(1)) {
        Some(Some((k, v))) => Ok(vec![k, v]),
        Some(None) => one(Value::Nil),
        None => wrong("invalid key to 'next'"),
    }
}

fn pairs(lua: &mut Lua, host: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let f = lua.meta(a.get(0), "__pairs");
    if !f.is_nil() {
        let mut out = lua.call(host, f, vec![a.get(0).clone()])?;
        out.resize(3, Value::Nil);
        return Ok(out);
    }
    if let Value::Object(_) = a.get(0) {
        // (a list of the host)
        return ipairs(lua, host, a);
    }
    let t = a.table(0)?;
    Ok(vec![lua.own("next"), Value::Table(t), Value::Nil])
}

fn ipairs(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    if a.get(0).is_nil() {
        a.table(0)?;
    }
    Ok(vec![lua.own("(next of ipairs)"), a.get(0).clone(), Value::Int(0)])
}

fn next_of_ipairs(lua: &mut Lua, host: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let i = Value::Int(a.integer(1)?.wrapping_add(1));
    let v = lua.get(host, a.get(0), &i)?;
    if v.is_nil() { one(Value::Nil) } else { Ok(vec![i, v]) }
}

fn load(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let source = a.text(0)?;
    let name = if a.get(1).is_nil() { "text".into() } else { a.text(1)?.to_string() };
    lua.spend(source.bytes().len())?;
    match lua.compile(&name, source.bytes()) {
        Ok(f) => one(f),
        Err(e) => Ok(vec![Value::Nil, e.value]),
    }
}

fn print(lua: &mut Lua, host: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let texts = a.0.iter().map(|v| tostring(lua, host, v).map(|t| t.to_string())).collect::<Result<Vec<_>>>()?;
    host.print(&texts.join("\t"));
    Ok(Vec::new())
}

fn rawlen(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    one(match a.get(0) {
        Value::Text(t) => t.bytes().len() as i64,
        _ => lua.table(a.table(0)?).len() as i64,
    })
}

fn rawset(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let t = lua.table_mut(a.table(0)?);
    crate::vm::put(t, a.get(1), a.get(2).clone())?;
    one(a.get(0).clone())
}

fn select(_: &mut Lua, _: &mut dyn Host, mut a: Args) -> Result<Vec<Value>> {
    let many = a.0.len() as i64 - 1;
    if a.get(0).text().is_some_and(|t| t.is("#")) {
        return one(many);
    }
    let n = a.integer(0)?;
    let from = if n < 0 { many + n + 1 } else { n };
    if from < 1 {
        return wrong("bad argument #1 (index out of range)");
    }
    Ok(a.0.split_off(from.min(many + 1) as usize))
}

fn tonumber(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    if a.get(1).is_nil() {
        return one(match a.get(0) {
            v @ (Value::Int(_) | Value::Num(_)) => v.clone(),
            Value::Text(t) => number(t.bytes()).unwrap_or_default(),
            _ => Value::Nil,
        });
    }
    let (t, base) = (a.text(0)?.to_string(), a.integer(1)?);
    if !(2..=36).contains(&base) {
        return wrong("bad argument #2 (base out of range)");
    }
    let t = t.trim_matches(|c: char| c.is_ascii_whitespace());
    let (minus, digits) = t.strip_prefix('-').map_or((false, t), |t| (true, t));
    let n = digits.chars().try_fold(0i64, |n, c| Some(n.wrapping_mul(base).wrapping_add(c.to_digit(base as u32)?.into())));
    let n = n.filter(|_| !digits.is_empty());
    one(n.map_or(Value::Nil, |n| Value::Int(if minus { n.wrapping_neg() } else { n })))
}

fn status(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let Value::Thread(t) = a.get(0) else { return wrong("status needs a coroutine") };
    one(match lua.status(*t) {
        Status::Waiting => "suspended",
        Status::Running => "running",
        Status::Resuming => "normal",
        Status::Over => "dead",
    })
}

// ---------------------------------------------------------------- numbers

fn fmod(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    match (a.get(0), a.get(1)) {
        (Value::Int(_), Value::Int(0)) => wrong("bad argument #2 (zero)"),
        (Value::Int(a), Value::Int(b)) => one(a.wrapping_rem(*b)),
        _ => one(libm::fmod(a.number(0)?, a.number(1)?)),
    }
}

fn log(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let x = a.number(0)?;
    if a.get(1).is_nil() {
        return one(libm::log(x));
    }
    let base = a.number(1)?;
    one(match base {
        2.0 => libm::log2(x),
        10.0 => libm::log10(x),
        b => libm::log(x) / libm::log(b),
    })
}

fn modf(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let x = a.number(0)?;
    Ok(vec![x.trunc().into(), if x.is_infinite() { 0.0 } else { x - x.trunc() }.into()])
}

fn extreme(lua: &mut Lua, host: &mut dyn Host, a: Args, least: bool) -> Result<Vec<Value>> {
    a.number(0)?;
    let mut best = a.get(0).clone();
    for (i, v) in a.0.iter().enumerate().skip(1) {
        a.number(i)?;
        let better = if least { lua.less(host, v, &best)? } else { lua.less(host, &best, v)? };
        if better {
            best = v.clone();
        }
    }
    one(best)
}

fn kind_of_number(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    one(match a.get(0) {
        Value::Int(_) => "integer".into(),
        Value::Num(_) => "float".into(),
        _ => Value::Nil,
    })
}

fn random(_: &mut Lua, host: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let n = u128::from(host.random());
    let (low, high) = match a.0.len() {
        0 => return one(n as f64 / 4_294_967_296.0),
        1 => (1, a.integer(0)?),
        _ => (a.integer(0)?, a.integer(1)?),
    };
    if low > high {
        return wrong("bad argument (interval is empty)");
    }
    let many = (i128::from(high) - i128::from(low) + 1) as u128;
    one((i128::from(low) + ((n * many) >> 32) as i128) as i64)
}

// ---------------------------------------------------------------- texts

/// From and to as Lua counts them, as a range that is there.
fn range(len: usize, from: i64, to: i64) -> std::ops::Range<usize> {
    let len = len as i64;
    let from = if from < 0 { (len + from + 1).max(1) } else { from.max(1) };
    let to = if to < 0 { len + to + 1 } else { to.min(len) };
    if from > to { 0..0 } else { from as usize - 1..to as usize }
}

fn sub(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let s = a.text(0)?;
    bytes(s.bytes()[range(s.bytes().len(), a.integer_or(1, 1)?, a.integer_or(2, -1)?)].to_vec())
}

fn byte(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let (s, from) = (a.text(0)?, a.integer_or(1, 1)?);
    let r = range(s.bytes().len(), from, a.integer_or(2, from)?);
    if r.len() > MOST {
        return wrong("too many results");
    }
    Ok(s.bytes()[r].iter().map(|b| Value::Int((*b).into())).collect())
}

fn char(_: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let one = |i: usize| u8::try_from(a.integer(i)?).or_else(|_| wrong(format!("bad argument #{} (value out of range)", i + 1)));
    bytes((0..a.0.len()).map(one).collect::<Result<_>>()?)
}

fn rep(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let (s, n) = (a.text(0)?, usize::try_from(a.integer(1)?.max(0)).unwrap_or(usize::MAX));
    let between = if a.get(2).is_nil() { "".into() } else { a.text(2)? };
    let len = (s.bytes().len() + between.bytes().len()).saturating_mul(n);
    if len > lua.longest() {
        return wrong("a text gets too long");
    }
    lua.spend(len / 64)?;
    bytes(vec![s.bytes(); if len == 0 { 0 } else { n }].join(between.bytes()))
}

/// `pattern::find` as part of the script's work.
fn search(lua: &mut Lua, s: &[u8], p: &[u8], at: usize) -> Result<Option<Match>> {
    // (enough for a long text; only a pattern that tries out everything needs more, and nobody can
    // interrupt it)
    let most = 500_000 + 20 * s.len();
    let mut left = most;
    let m = pattern::find(s, p, at, &mut left);
    lua.spend(most - left)?;
    let m = m.map_err(Error::new)?;
    Ok(m)
}

/// `find` or `match`
fn find_or_match(lua: &mut Lua, a: Args, places: bool) -> Result<Vec<Value>> {
    let (s, p, from) = (a.text(0)?, a.text(1)?, a.integer_or(2, 1)?);
    let (s, p) = (s.bytes(), p.bytes());
    let from = if from < 0 { (s.len() as i64 + from).max(0) } else { from.max(1) - 1 } as usize;
    if from > s.len() {
        return one(Value::Nil);
    }
    let both = |from: usize, to: usize| vec![Value::Int(from as i64 + 1), Value::Int(to as i64)];
    if places && (a.get(3).truthy() || !p.iter().any(|c| b"^$*+?.([%-".contains(c))) {
        lua.spend((s.len() - from) / 8)?;
        let at = if p.is_empty() { Some(0) } else { s[from..].windows(p.len()).position(|w| w == p) };
        return at.map_or_else(|| one(Value::Nil), |i| Ok(both(from + i, from + i + p.len())));
    }
    match search(lua, s, p, from)? {
        None => one(Value::Nil),
        Some(m) if places => Ok([both(m.from, m.to), m.captures(s)].concat()),
        Some(m) => Ok(m.parts(s)),
    }
}

/// The next find of `gmatch` from where the last one has ended, with its end
/// before it.
fn step_of_gmatch(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let (s, p) = (a.text(0)?, a.text(1)?);
    let last = if a.get(2).is_nil() { None } else { Some(usize::try_from(a.integer(2)?.max(0)).unwrap_or(usize::MAX)) };
    let mut at = last.unwrap_or(0);
    while at <= s.bytes().len() {
        match search(lua, s.bytes(), p.bytes(), at)? {
            // nothing at the end of the last one is not found again
            Some(m) if Some(m.to) == last => at += 1,
            Some(m) => return Ok([vec![Value::Int(m.to as i64)], m.parts(s.bytes())].concat()),
            None => break,
        }
    }
    one(false)
}

fn gsub(lua: &mut Lua, host: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let (s, p, with) = (a.text(0)?, a.text(1)?, a.get(2).clone());
    let most = a.integer_or(3, i64::MAX)?;
    let with = match with {
        Value::Int(_) | Value::Num(_) => Value::Text(a.text(2)?),
        Value::Text(_) | Value::Table(_) | Value::Function(_) | Value::Native(_) => with,
        v => return wrong(format!("bad argument #3 (string/function/table expected, got {})", v.kind())),
    };
    let s = s.bytes();
    let (mut out, mut at, mut last, mut n) = (Vec::new(), 0, None, 0);
    while n < most && at <= s.len() {
        let Some(m) = search(lua, s, p.bytes(), at)? else { break };
        if Some(m.to) == last {
            if at < s.len() {
                out.push(s[at]);
            }
            at += 1;
            continue;
        }
        n += 1;
        out.extend(&s[at..m.from]);
        let parts = m.parts(s);
        let new = match &with {
            Value::Text(t) => {
                expand(t.bytes(), &m.whole(s), &parts, &mut out)?;
                None
            }
            Value::Table(_) => Some(lua.get(host, &with, &parts[0])?),
            f => Some(first(lua.call(host, f.clone(), parts)?)),
        };
        match new {
            None => {}
            Some(Value::Nil | Value::Bool(false)) => out.extend(&s[m.from..m.to]),
            Some(Value::Text(t)) => out.extend(t.bytes()),
            Some(v @ (Value::Int(_) | Value::Num(_))) => out.extend(written(&v).as_bytes()),
            Some(v) => return wrong(format!("invalid replacement value (a {})", v.kind())),
        }
        if out.len() > lua.longest() {
            return wrong("a text gets too long");
        }
        (at, last) = (m.to, Some(m.to));
        if p.bytes().first() == Some(&b'^') {
            break;
        }
    }
    out.extend(&s[at.min(s.len())..]);
    Ok(vec![Value::Text(out.as_slice().into()), Value::Int(n)])
}

/// `%1` and so on in the text that `gsub` puts in.
fn expand(with: &[u8], whole: &Text, parts: &[Value], out: &mut Vec<u8>) -> Result<()> {
    let mut i = 0;
    while i < with.len() {
        if with[i] != b'%' {
            out.push(with[i]);
            i += 1;
            continue;
        }
        match with.get(i + 1) {
            Some(b'%') => out.push(b'%'),
            Some(b'0') => out.extend(whole.bytes()),
            Some(d @ b'1'..=b'9') => match parts.get(usize::from(d - b'1')) {
                Some(Value::Text(t)) => out.extend(t.bytes()),
                Some(v) => out.extend(written(v).as_bytes()),
                None => return wrong(format!("invalid capture index %{}", d - b'0')),
            },
            _ => return wrong("invalid use of '%' in replacement string"),
        }
        i += 2;
    }
    Ok(())
}

fn format(lua: &mut Lua, host: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let f = a.text(0)?;
    let f = f.bytes();
    let (mut out, mut i, mut n) = (Vec::new(), 0, 0);
    while i < f.len() {
        if f[i] != b'%' {
            out.push(f[i]);
            i += 1;
            continue;
        }
        i += 1;
        if f.get(i) == Some(&b'%') {
            out.push(b'%');
            i += 1;
            continue;
        }
        let mut spec = Spec::default();
        while let Some(c) = f.get(i).filter(|c| b"-+ #0".contains(c)) {
            match c {
                b'-' => spec.left = true,
                b'+' => spec.plus = "+",
                b' ' if spec.plus.is_empty() => spec.plus = " ",
                b'#' => spec.other = true,
                b'0' => spec.zeros = true,
                _ => {}
            }
            i += 1;
        }
        let digits = |i: &mut usize| {
            let mut n = 0usize;
            while let Some(c) = f.get(*i).filter(|c| c.is_ascii_digit()) {
                n = n * 10 + usize::from(c - b'0');
                *i += 1;
                if n > 99 {
                    return wrong("invalid format (width or precision too long)");
                }
            }
            Ok(n)
        };
        spec.width = digits(&mut i)?;
        if f.get(i) == Some(&b'.') {
            i += 1;
            spec.precision = Some(digits(&mut i)?);
        }
        let Some(&c) = f.get(i) else { return wrong("invalid conversion at the end of a format") };
        i += 1;
        n += 1;
        match c {
            b'd' | b'i' => {
                let v = a.integer(n)?;
                spec.number(v < 0, &spec.digits(v.unsigned_abs().to_string()), spec.precision.is_none(), &mut out);
            }
            b'u' => spec.number(false, &spec.digits((a.integer(n)? as u64).to_string()), spec.precision.is_none(), &mut out),
            b'x' | b'X' | b'o' => {
                let v = a.integer(n)?;
                let s = match c {
                    b'x' => format!("{v:x}"),
                    b'X' => format!("{v:X}"),
                    _ => format!("{v:o}"),
                };
                let before = if spec.other && v != 0 { [("0", b'o'), ("0x", b'x'), ("0X", b'X')].iter().find(|x| x.1 == c).map_or("", |x| x.0) } else { "" };
                spec.plus = "";
                spec.number(false, &(before.to_owned() + &spec.digits(s)), spec.precision.is_none(), &mut out);
            }
            b'c' => spec.pad(&[a.integer(n)? as u8], &mut out),
            b'e' | b'E' | b'f' | b'F' | b'g' | b'G' => {
                let v = a.number(n)?;
                let p = spec.precision.unwrap_or(6);
                let mut s = match c.to_ascii_lowercase() {
                    _ if !v.is_finite() => fmt_g(v.abs(), 6, false),
                    b'f' => format!("{:.p$}", v.abs()),
                    b'g' => fmt_g(v.abs(), p, spec.other),
                    _ => {
                        let s = format!("{:.p$e}", v.abs());
                        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
                        let e: i32 = e.parse().unwrap_or(0);
                        format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
                    }
                };
                if c.is_ascii_uppercase() {
                    s = s.to_uppercase();
                }
                spec.number(v.is_sign_negative() && !v.is_nan(), &s, v.is_finite(), &mut out);
            }
            b's' => {
                if a.0.len() <= n {
                    return wrong(format!("bad argument #{} (no value)", n + 1));
                }
                let t = tostring(lua, host, a.get(n))?;
                let b = t.bytes();
                spec.pad(&b[..spec.precision.unwrap_or(b.len()).min(b.len())], &mut out);
            }
            b'q' => quoted(a.get(n), &mut out)?,
            c => return wrong(format!("invalid conversion '%{}' to 'format'", c as char)),
        }
        if out.len() > lua.longest() {
            return wrong("a text gets too long");
        }
    }
    bytes(out)
}

#[derive(Default)]
struct Spec {
    left: bool,
    zeros: bool,
    other: bool,
    plus: &'static str,
    width: usize,
    precision: Option<usize>,
}

impl Spec {
    fn pad(&self, b: &[u8], out: &mut Vec<u8>) {
        let more = self.width.saturating_sub(b.len());
        if !self.left {
            out.extend(std::iter::repeat_n(b' ', more));
        }
        out.extend(b);
        if self.left {
            out.extend(std::iter::repeat_n(b' ', more));
        }
    }

    /// At least as many digits as wanted.
    fn digits(&self, s: String) -> String {
        "0".repeat(self.precision.unwrap_or(0).saturating_sub(s.len())) + &s
    }

    fn number(&self, minus: bool, digits: &str, zeros: bool, out: &mut Vec<u8>) {
        let sign = if minus { "-" } else { self.plus };
        let more = if self.zeros && zeros && !self.left { self.width.saturating_sub(sign.len() + digits.len()) } else { 0 };
        self.pad(format!("{sign}{}{digits}", "0".repeat(more)).as_bytes(), out);
    }
}

/// So that `load` reads the same value again.
fn quoted(v: &Value, out: &mut Vec<u8>) -> Result<()> {
    let Value::Text(t) = v else {
        return match v {
            Value::Nil | Value::Bool(_) | Value::Int(_) | Value::Num(_) => {
                out.extend(written(v).as_bytes());
                Ok(())
            }
            _ => wrong("value has no literal form"),
        };
    };
    out.push(b'"');
    for (i, c) in t.bytes().iter().enumerate() {
        match c {
            b'"' | b'\\' | b'\n' => out.extend([b'\\', *c]),
            c if c.is_ascii_control() => {
                let long = t.bytes().get(i + 1).is_some_and(u8::is_ascii_digit);
                out.extend(if long { format!("\\{c:03}") } else { format!("\\{c}") }.as_bytes());
            }
            c => out.push(*c),
        }
    }
    out.push(b'"');
    Ok(())
}

// ---------------------------------------------------------------- tables

fn concat(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let t = a.table(0)?;
    let between = if a.get(1).is_nil() { "".into() } else { a.text(1)? };
    let (from, to) = (a.integer_or(2, 1)?, a.integer_or(3, lua.table(t).len() as i64)?);
    let mut out = Vec::new();
    for i in from..=to {
        match lua.table(t).get(&Value::Int(i)) {
            Value::Text(t) => out.extend(t.bytes()),
            v @ (Value::Int(_) | Value::Num(_)) => out.extend(written(&v).as_bytes()),
            v => return wrong(format!("invalid value (a {}) at index {i} in table for 'concat'", v.kind())),
        }
        if i < to {
            out.extend(between.bytes());
        }
        if out.len() > lua.longest() {
            return wrong("a text gets too long");
        }
    }
    lua.spend(out.len() / 64 + (to - from).max(0) as usize)?;
    bytes(out)
}

fn insert(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let t = a.table(0)?;
    let len = lua.table(t).len();
    match a.0.len() {
        2 => {
            lua.grow(PAIR);
            lua.table_mut(t).insert(len, a.get(1).clone());
        }
        3 => {
            let at = a.integer(1)?;
            if !(1..=len as i64 + 1).contains(&at) {
                return wrong("bad argument #2 (position out of bounds)");
            }
            lua.spend((len + 1 - at as usize) / 8)?;
            lua.grow(PAIR);
            lua.table_mut(t).insert(at as usize - 1, a.get(2).clone());
        }
        _ => return wrong("wrong number of arguments to 'insert'"),
    }
    Ok(Vec::new())
}

fn remove(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let t = a.table(0)?;
    let len = lua.table(t).len() as i64;
    let at = a.integer_or(1, len)?;
    // (one behind the last, and 0 if there is nothing, are fine)
    if !(1..=len + 1).contains(&at) && !(len == 0 && at == 0) {
        return wrong("bad argument #2 (position out of bounds)");
    }
    lua.spend((len + 1 - at) as usize / 8)?;
    if at < 1 || at > len {
        let v = lua.table(t).get(&Value::Int(at));
        lua.table_mut(t).set(Value::Int(at), Value::Nil);
        return one(v);
    }
    one(lua.table_mut(t).remove(at as usize - 1))
}

fn shift(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let (from, first, last, at) = (a.table(0)?, a.integer(1)?, a.integer(2)?, a.integer(3)?);
    let to = if a.get(4).is_nil() { from } else { a.table(4)? };
    if last >= first {
        let many = (i128::from(last) - i128::from(first)) as u128;
        if many > 10_000_000 || at.checked_add(many as i64).is_none() {
            return wrong("too many elements to move");
        }
        lua.spend(many as usize)?;
        lua.grow(many as u64 * PAIR);
        let values: Vec<Value> = (first..=last).map(|i| lua.table(from).get(&Value::Int(i))).collect();
        let t = lua.table_mut(to);
        (at..).zip(values).for_each(|(i, v)| t.set(Value::Int(i), v));
    }
    one(Value::Table(to))
}

fn pack(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let mut t = Table::default();
    let many = a.0.len() as i64;
    (1..).zip(a.0).for_each(|(i, v)| t.set(Value::Int(i), v));
    t.set("n".into(), Value::Int(many));
    one(lua.add_table(t))
}

fn unpack(lua: &mut Lua, _: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let t = lua.table(a.table(0)?);
    let (from, to) = (a.integer_or(1, 1)?, a.integer_or(2, t.len() as i64)?);
    if from > to {
        return Ok(Vec::new());
    }
    if i128::from(to) - i128::from(from) >= MOST as i128 {
        return wrong("too many results to unpack");
    }
    Ok((from..=to).map(|i| t.get(&Value::Int(i))).collect())
}

/// Equal ones keep their order, whatever the comparison says of them.
fn sort(lua: &mut Lua, host: &mut dyn Host, a: Args) -> Result<Vec<Value>> {
    let (t, f) = (a.table(0)?, a.get(1).clone());
    let mut list = lua.table(t).list().to_vec();
    let mut less = |lua: &mut Lua, a: &Value, b: &Value| {
        lua.spend(1)?;
        if f.is_nil() { lua.less(host, a, b) } else { Ok(first(lua.call(host, f.clone(), vec![a.clone(), b.clone()])?).truthy()) }
    };
    let mut part = 1;
    while part < list.len() {
        let mut out = Vec::with_capacity(list.len());
        for two in list.chunks(part * 2) {
            let (mut a, mut b) = two.split_at(part.min(two.len()));
            while let (Some(x), Some(y)) = (a.first(), b.first()) {
                if less(lua, y, x)? {
                    out.push(y.clone());
                    b = &b[1..];
                } else {
                    out.push(x.clone());
                    a = &a[1..];
                }
            }
            out.extend_from_slice(a);
            out.extend_from_slice(b);
        }
        list = out;
        part *= 2;
    }
    lua.table_mut(t).set_list(list);
    Ok(Vec::new())
}
