//! Values, tables and the object arena.
//!
//! Tables and closures live in an arena owned by the interpreter state and
//! are referenced by index, so the whole state is a plain value: `Clone`
//! makes an independent deep copy and serde serialises everything (no
//! pointers, no hash-order dependence).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// Byte string (scripts are 8-bit text, passed through unchanged).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LStr(pub Arc<[u8]>);

impl LStr {
    pub fn new(b: &[u8]) -> Self {
        LStr(Arc::from(b))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Lossy text form (cp1252 bytes ≥ 0x80 shown as Latin-1).
    pub fn to_string_lossy(&self) -> String {
        self.0.iter().map(|&b| b as char).collect()
    }
}

impl fmt::Debug for LStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_string_lossy())
    }
}

impl From<&str> for LStr {
    fn from(s: &str) -> Self {
        LStr::new(s.as_bytes())
    }
}

/// Index of an object (table or closure) in the arena.
pub type ObjId = u32;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub enum Value {
    #[default]
    Nil,
    Num(f64),
    Str(LStr),
    Table(ObjId),
    /// A Lua function (closure object in the arena).
    Func(ObjId),
    /// A library function of the interpreter.
    Builtin(u16),
    /// A function provided by the embedding program (`Host`).
    Host(u32),
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(s.into())
    }

    pub fn bytes(b: &[u8]) -> Value {
        Value::Str(LStr::new(b))
    }

    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    pub fn is_function(&self) -> bool {
        matches!(self, Value::Func(_) | Value::Builtin(_) | Value::Host(_))
    }

    /// Lua 3.2 truth: only nil is false.
    pub fn truthy(&self) -> bool {
        !self.is_nil()
    }

    pub fn from_bool(b: bool) -> Value {
        if b { Value::Num(1.0) } else { Value::Nil }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Table(_) => "table",
            Value::Func(_) | Value::Builtin(_) | Value::Host(_) => "function",
        }
    }

    /// Number conversion as in Lua 3.2 arithmetic (numeric strings convert).
    pub fn to_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Str(s) => str_to_num(s.as_bytes()),
            _ => None,
        }
    }

    /// Raw equality (`==`): no coercion; objects by identity.
    pub fn raw_eq(&self, o: &Value) -> bool {
        match (self, o) {
            (Value::Nil, Value::Nil) => true,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Table(a), Value::Table(b)) => a == b,
            (Value::Func(a), Value::Func(b)) => a == b,
            (Value::Builtin(a), Value::Builtin(b)) => a == b,
            (Value::Host(a), Value::Host(b)) => a == b,
            _ => false,
        }
    }
}

/// Lua 3.2 string → number: optional surrounding whitespace, optional sign,
/// digits with optional fraction and exponent. No hex.
pub fn str_to_num(b: &[u8]) -> Option<f64> {
    let s = std::str::from_utf8(b).ok()?;
    let t = s.trim_matches(|c: char| c.is_ascii_whitespace());
    if t.is_empty() {
        return None;
    }
    let body = t.strip_prefix(['-', '+']).unwrap_or(t);
    let mut digits = 0;
    let mut it = body.bytes().peekable();
    while it.peek().is_some_and(u8::is_ascii_digit) {
        it.next();
        digits += 1;
    }
    if it.peek() == Some(&b'.') {
        it.next();
        while it.peek().is_some_and(u8::is_ascii_digit) {
            it.next();
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if matches!(it.peek(), Some(b'e' | b'E')) {
        it.next();
        if matches!(it.peek(), Some(b'+' | b'-')) {
            it.next();
        }
        let mut ed = 0;
        while it.peek().is_some_and(u8::is_ascii_digit) {
            it.next();
            ed += 1;
        }
        if ed == 0 {
            return None;
        }
    }
    if it.next().is_some() {
        return None;
    }
    t.parse::<f64>().ok()
}

/// Number → string with C's `%.16g` (Lua 3.2's number format).
pub fn num_to_string(n: f64) -> String {
    fmt_g(n, 16, false)
}

/// C `%.<prec>g` formatting (correctly rounded, like glibc).
pub fn fmt_g(n: f64, prec: usize, alt: bool) -> String {
    if n.is_nan() {
        return if n.is_sign_negative() { "-nan" } else { "nan" }.into();
    }
    if n.is_infinite() {
        return if n < 0.0 { "-inf" } else { "inf" }.into();
    }
    let p = prec.max(1);
    if n == 0.0 {
        let z = if n.is_sign_negative() { "-0" } else { "0" };
        return if alt {
            format!("{z}.{}", "0".repeat(p - 1))
        } else {
            z.into()
        };
    }
    // Exponent after rounding to p significant digits.
    let e_str = format!("{:.*e}", p - 1, n);
    let (mant, exp) = e_str.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    if exp < -4 || exp >= p as i32 {
        let mut m = mant.to_string();
        if !alt && m.contains('.') {
            m = m.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{m}e{sign}{:02}", exp.abs())
    } else {
        let decimals = (p as i32 - 1 - exp).max(0) as usize;
        let mut s = format!("{:.*}", decimals, n);
        if !alt && s.contains('.') {
            s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        s
    }
}

/// Hashable key form of a value (normalised numbers).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Num(u64),
    Str(LStr),
    Table(ObjId),
    Func(ObjId),
    Builtin(u16),
    Host(u32),
}

impl Key {
    /// `None` for nil and NaN (not valid table keys).
    pub fn of(v: &Value) -> Option<Key> {
        Some(match v {
            Value::Nil => return None,
            Value::Num(n) => {
                if n.is_nan() {
                    return None;
                }
                Key::Num(if *n == 0.0 {
                    0f64.to_bits()
                } else {
                    n.to_bits()
                })
            }
            Value::Str(s) => Key::Str(s.clone()),
            Value::Table(i) => Key::Table(*i),
            Value::Func(i) => Key::Func(*i),
            Value::Builtin(i) => Key::Builtin(*i),
            Value::Host(i) => Key::Host(*i),
        })
    }
}

/// A table: entries in insertion order (that order is the `next` order),
/// plus a lookup index. Assigning nil keeps the entry as a tombstone so that
/// a running `next` traversal stays valid (as in Lua 3.2, where a nil'ed
/// key keeps its slot until the table is rehashed).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Vec<(Value, Value)>", into = "Vec<(Value, Value)>")]
pub struct Table {
    entries: Vec<(Value, Value)>,
    index: HashMap<Key, u32>,
    tombstones: u32,
}

impl From<Vec<(Value, Value)>> for Table {
    /// Rebuild from serialised entries (tombstones included, so iteration
    /// order after a later re-insert is the same as in the original).
    fn from(entries: Vec<(Value, Value)>) -> Self {
        let mut t = Table::default();
        for (k, v) in entries {
            let Some(key) = Key::of(&k) else { continue };
            if t.index.contains_key(&key) {
                continue;
            }
            if v.is_nil() {
                t.tombstones += 1;
            }
            t.index.insert(key, t.entries.len() as u32);
            t.entries.push((k, v));
        }
        t
    }
}

impl From<Table> for Vec<(Value, Value)> {
    fn from(t: Table) -> Self {
        t.entries
    }
}

impl Table {
    pub fn get(&self, k: &Value) -> Value {
        match Key::of(k).and_then(|k| self.index.get(&k)) {
            Some(&i) => self.entries[i as usize].1.clone(),
            None => Value::Nil,
        }
    }

    pub fn get_str(&self, k: &str) -> Value {
        self.get(&Value::str(k))
    }

    /// Set a field; returns false for an invalid key (nil/NaN).
    pub fn set(&mut self, k: Value, v: Value) -> bool {
        let Some(key) = Key::of(&k) else {
            return false;
        };
        if let Some(&i) = self.index.get(&key) {
            let e = &mut self.entries[i as usize].1;
            if e.is_nil() && !v.is_nil() {
                self.tombstones -= 1;
            } else if !e.is_nil() && v.is_nil() {
                self.tombstones += 1;
            }
            *e = v;
            return true;
        }
        if v.is_nil() {
            return true;
        }
        if self.tombstones > 8 && self.tombstones as usize * 2 > self.entries.len() {
            self.compact();
        }
        self.index.insert(key, self.entries.len() as u32);
        self.entries.push((k, v));
        true
    }

    fn compact(&mut self) {
        self.entries.retain(|e| !e.1.is_nil());
        self.index.clear();
        for (i, (k, _)) in self.entries.iter().enumerate() {
            self.index.insert(Key::of(k).unwrap(), i as u32);
        }
        self.tombstones = 0;
    }

    /// The entry after key `k` (nil = first) with a non-nil value.
    /// `Err(())` if `k` is not a key of the table.
    #[allow(clippy::result_unit_err)]
    pub fn next(&self, k: &Value) -> Result<Option<(Value, Value)>, ()> {
        let start = if k.is_nil() {
            0
        } else {
            match Key::of(k).and_then(|k| self.index.get(&k)) {
                Some(&i) => i as usize + 1,
                None => return Err(()),
            }
        };
        Ok(self.entries[start.min(self.entries.len())..]
            .iter()
            .find(|e| !e.1.is_nil())
            .cloned())
    }

    /// Live entries in iteration order.
    pub fn iter(&self) -> impl Iterator<Item = &(Value, Value)> {
        self.entries.iter().filter(|e| !e.1.is_nil())
    }

    /// Lua 3.2 `getn`: field `n` if it is a number, else the largest
    /// positive integer key.
    pub fn getn(&self) -> f64 {
        if let Value::Num(n) = self.get_str("n") {
            return n;
        }
        let mut max = 0.0f64;
        for (k, _) in self.iter() {
            if let Value::Num(n) = k {
                if *n > max && n.fract() == 0.0 {
                    max = *n;
                }
            }
        }
        max
    }
}

/// A Lua function value: prototype reference and captured upvalues.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Closure {
    pub chunk: u32,
    pub proto: u32,
    pub upvals: Vec<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Obj {
    Table(Table),
    Closure(Closure),
}

/// Object arena with a free list and a mark-and-sweep collector.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Heap {
    objs: Vec<Option<Obj>>,
    free: Vec<ObjId>,
    /// Allocations since the last collection.
    pub allocs: u32,
}

impl Heap {
    pub fn alloc(&mut self, o: Obj) -> ObjId {
        self.allocs += 1;
        if let Some(i) = self.free.pop() {
            self.objs[i as usize] = Some(o);
            i
        } else {
            self.objs.push(Some(o));
            (self.objs.len() - 1) as ObjId
        }
    }

    pub fn table(&self, id: ObjId) -> &Table {
        match self.objs.get(id as usize) {
            Some(Some(Obj::Table(t))) => t,
            _ => panic!("dangling table reference {id}"),
        }
    }

    pub fn table_mut(&mut self, id: ObjId) -> &mut Table {
        match self.objs.get_mut(id as usize) {
            Some(Some(Obj::Table(t))) => t,
            _ => panic!("dangling table reference {id}"),
        }
    }

    pub fn closure(&self, id: ObjId) -> &Closure {
        match self.objs.get(id as usize) {
            Some(Some(Obj::Closure(c))) => c,
            _ => panic!("dangling function reference {id}"),
        }
    }

    pub fn live(&self) -> usize {
        self.objs.len() - self.free.len()
    }

    /// Free every object not reachable from `roots`.
    pub fn collect(&mut self, roots: &[Value]) {
        let mut mark = vec![false; self.objs.len()];
        let mut stack: Vec<ObjId> = Vec::new();
        let push = |v: &Value, stack: &mut Vec<ObjId>| {
            if let Value::Table(i) | Value::Func(i) = v {
                stack.push(*i);
            }
        };
        for r in roots {
            push(r, &mut stack);
        }
        while let Some(i) = stack.pop() {
            if mark[i as usize] {
                continue;
            }
            mark[i as usize] = true;
            match &self.objs[i as usize] {
                Some(Obj::Table(t)) => {
                    for (k, v) in &t.entries {
                        push(k, &mut stack);
                        push(v, &mut stack);
                    }
                }
                Some(Obj::Closure(c)) => {
                    for v in &c.upvals {
                        push(v, &mut stack);
                    }
                }
                None => {}
            }
        }
        self.free.clear();
        for (i, m) in mark.iter().enumerate() {
            if !m {
                self.objs[i] = None;
            }
        }
        while matches!(self.objs.last(), Some(None)) {
            self.objs.pop();
        }
        // Lowest ids are reused first (deterministic).
        for i in (0..self.objs.len()).rev() {
            if self.objs[i].is_none() {
                self.free.push(i as ObjId);
            }
        }
        self.allocs = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_format() {
        assert_eq!(num_to_string(1.0), "1");
        assert_eq!(num_to_string(-3.0), "-3");
        assert_eq!(num_to_string(0.1), "0.1");
        assert_eq!(num_to_string(1.0 / 3.0), "0.3333333333333333");
        assert_eq!(num_to_string(1e16), "1e+16");
        assert_eq!(num_to_string(123456789012345.0), "123456789012345");
        assert_eq!(num_to_string(0.0001), "0.0001");
        assert_eq!(num_to_string(0.00001), "1e-05");
        assert_eq!(fmt_g(2.5, 6, false), "2.5");
        assert_eq!(fmt_g(100000.0, 6, false), "100000");
        assert_eq!(fmt_g(1000000.0, 6, false), "1e+06");
    }

    #[test]
    fn str_num() {
        assert_eq!(str_to_num(b" 10 "), Some(10.0));
        assert_eq!(str_to_num(b"1e3"), Some(1000.0));
        assert_eq!(str_to_num(b".5"), Some(0.5));
        assert_eq!(str_to_num(b"5."), Some(5.0));
        assert_eq!(str_to_num(b"0x10"), None);
        assert_eq!(str_to_num(b"abc"), None);
        assert_eq!(str_to_num(b""), None);
    }

    #[test]
    fn table_order_and_tombstones() {
        let mut t = Table::default();
        for i in 1..=5 {
            t.set(Value::Num(i as f64), Value::Num(i as f64 * 10.0));
        }
        t.set(Value::Num(2.0), Value::Nil);
        let mut k = Value::Nil;
        let mut seen = vec![];
        while let Ok(Some((nk, _))) = t.next(&k) {
            seen.push(nk.to_num().unwrap());
            k = nk;
        }
        assert_eq!(seen, vec![1.0, 3.0, 4.0, 5.0]);
        assert_eq!(t.getn(), 5.0);
    }
}
