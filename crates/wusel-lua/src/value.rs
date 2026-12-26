// SPDX-License-Identifier: GPL-3.0-or-later

//! Values and the heap they live in. Everything points at each other by
//! number, so the heap is saved as it is.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Text as Lua has it: any bytes, mostly UTF-8.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename = "LuaText")]
pub struct Text(Arc<[u8]>);

impl Text {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn is(&self, s: &str) -> bool {
        *self.0 == *s.as_bytes()
    }
}

impl From<&[u8]> for Text {
    fn from(b: &[u8]) -> Text {
        Text(Arc::from(b))
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Text {
        Text(Arc::from(s.as_bytes()))
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.0))
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self.to_string())
    }
}

/// Something of the program around the script: it knows what the numbers mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename = "LuaObject")]
pub struct Object {
    pub class: u32,
    pub id: u64,
}

/// Number of something in the heap.
pub type Ref = u32;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename = "LuaValue")]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Int(i64),
    Num(f64),
    Text(Text),
    Table(Ref),
    /// Written in Lua.
    Function(Ref),
    /// Of the library or the program around the script: a number in
    /// `Lua::natives`.
    Native(Ref),
    Thread(Ref),
    Object(Object),
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::Text(s.into())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::Text(s.as_str().into())
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}

impl From<i64> for Value {
    fn from(n: i64) -> Value {
        Value::Int(n)
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Value {
        num(n)
    }
}

/// As a value. The sign of "no number" differs between processors, and a state with it would
/// differ, too: here there is only one of them.
pub(crate) fn num(n: f64) -> Value {
    // (The compiler takes every such sign for as good as the other, and where it sees the
    // calculation it leaves a mere comparison out, even one of the bits. So it must not see it.)
    let bits = std::hint::black_box(n.to_bits());
    const NONE: u64 = 0x7ff8_0000_0000_0000;
    const INFINITE: u64 = 0x7ff0_0000_0000_0000;
    Value::Num(f64::from_bits(if bits & (u64::MAX >> 1) > INFINITE { NONE } else { bits }))
}

/// A whole number that a float stands for, if it is one.
pub fn whole(n: f64) -> Option<i64> {
    // (2^63 itself does not fit)
    (n.floor() == n && (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&n)).then_some(n as i64)
}

impl Value {
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Int(_) | Value::Num(_) => "number",
            Value::Text(_) => "string",
            Value::Table(_) => "table",
            Value::Function(_) | Value::Native(_) => "function",
            Value::Thread(_) => "thread",
            Value::Object(_) => "userdata",
        }
    }

    pub fn text(&self) -> Option<&Text> {
        if let Value::Text(t) = self { Some(t) } else { None }
    }

    /// A number, also written in a string.
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Int(n) => Some(*n as f64),
            Value::Num(n) => Some(*n),
            Value::Text(t) => match number(t.bytes())? {
                Value::Int(n) => Some(n as f64),
                Value::Num(n) => Some(n),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn integer(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            Value::Num(n) => whole(*n),
            Value::Text(t) => number(t.bytes()).filter(|v| v.text().is_none())?.integer(),
            _ => None,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, o: &Value) -> bool {
        use Value::*;
        match (self, o) {
            (Nil, Nil) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Num(a), Num(b)) => a == b,
            (Int(a), Num(b)) | (Num(b), Int(a)) => whole(*b) == Some(*a),
            (Text(a), Text(b)) => a == b,
            (Table(a), Table(b)) | (Function(a), Function(b)) | (Native(a), Native(b)) | (Thread(a), Thread(b)) => a == b,
            (Object(a), Object(b)) => a == b,
            _ => false,
        }
    }
}

/// (a NaN is never a key)
impl Eq for Value {}

impl Hash for Value {
    fn hash<H: Hasher>(&self, h: &mut H) {
        match self {
            Value::Nil => 0u8.hash(h),
            Value::Bool(b) => b.hash(h),
            Value::Int(n) => n.hash(h),
            Value::Num(n) => match whole(*n) {
                Some(n) => n.hash(h),
                None => n.to_bits().hash(h),
            },
            Value::Text(t) => t.hash(h),
            Value::Table(r) => (1u8, r).hash(h),
            Value::Function(r) => (2u8, r).hash(h),
            Value::Native(r) => (3u8, r).hash(h),
            Value::Thread(r) => (4u8, r).hash(h),
            Value::Object(o) => o.hash(h),
        }
    }
}

/// A number as it stands in a script or a string.
pub fn number(b: &[u8]) -> Option<Value> {
    let s = std::str::from_utf8(b).ok()?.trim_matches(|c: char| c.is_ascii_whitespace());
    let (minus, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if hex.is_empty() || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        // (too long ones wrap around)
        let n = hex.bytes().fold(0u64, |n, c| n.wrapping_mul(16).wrapping_add((c as char).to_digit(16).unwrap_or(0).into())) as i64;
        return Some(Value::Int(if minus { n.wrapping_neg() } else { n }));
    }
    if !body.starts_with(|c: char| c.is_ascii_digit() || c == '.') || !body.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if body.bytes().all(|c| c.is_ascii_digit())
        && let Ok(n) = s.parse::<i64>()
    {
        return Some(Value::Int(n));
    }
    if !body.bytes().all(|c| matches!(c, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')) {
        return None;
    }
    s.parse().ok().map(Value::Num)
}

/// The order of `pairs` is the one in which things were put in: the same on
/// every machine and after loading.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Saved", into = "Saved")]
pub struct Table {
    /// From 1.
    list: Vec<Value>,
    /// The rest; what was taken out leaves nil behind until something is added.
    entries: Vec<(Value, Value)>,
    at: HashMap<Value, u32>,
    gone: u32,
    pub meta: Option<Ref>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "LuaTable")]
struct Saved(Vec<Value>, Vec<(Value, Value)>, Option<Ref>);

// (what is gone is saved as well: a loop that waits may stand there)
impl From<Table> for Saved {
    fn from(t: Table) -> Saved {
        Saved(t.list, t.entries, t.meta)
    }
}

impl From<Saved> for Table {
    fn from(Saved(list, entries, meta): Saved) -> Table {
        let at = (0..).zip(&entries).filter(|(_, e)| !e.0.is_nil()).map(|(i, e)| (e.0.clone(), i)).collect();
        let gone = entries.iter().filter(|e| e.1.is_nil()).count() as u32;
        Table { list, entries, at, gone, meta }
    }
}

impl From<Vec<Value>> for Table {
    fn from(list: Vec<Value>) -> Table {
        let mut t = Table { list, ..Table::default() };
        t.trim();
        t
    }
}

impl Table {
    fn place(&self, k: &Value) -> Option<usize> {
        let n = match k {
            Value::Int(n) => *n,
            Value::Num(n) => whole(*n)?,
            _ => return None,
        };
        usize::try_from(n).ok()?.checked_sub(1)
    }

    pub fn get(&self, k: &Value) -> Value {
        if let Some(v) = self.place(k).and_then(|i| self.list.get(i)) {
            return v.clone();
        }
        if self.entries.is_empty() {
            return Value::Nil;
        }
        self.at.get(k).map_or(Value::Nil, |i| self.entries[*i as usize].1.clone())
    }

    pub fn field(&self, name: &str) -> Value {
        self.get(&name.into())
    }

    /// `k` is neither nil nor NaN.
    pub fn set(&mut self, k: Value, v: Value) {
        if let Some(i) = self.place(&k) {
            if i < self.list.len() {
                self.list[i] = v;
                return self.trim();
            }
            if i == self.list.len() && !v.is_nil() {
                self.lift(&k);
                self.list.push(v);
                // what stood behind it follows
                while let Some(v) = self.lift(&Value::Int(self.list.len() as i64 + 1)) {
                    self.list.push(v);
                }
                return;
            }
        }
        self.put(&k, v);
    }

    /// Out of the rest and into the list. Nothing is left there of its key, so
    /// that `next` looks for it in the list.
    fn lift(&mut self, k: &Value) -> Option<Value> {
        if self.at.is_empty() {
            return None;
        }
        let i = *self.at.get(k)? as usize;
        if self.entries[i].1.is_nil() {
            // (it was counted when it went)
            self.at.remove(k);
            self.entries[i].0 = Value::Nil;
            return None;
        }
        self.at.remove(k);
        self.gone += 1;
        Some(std::mem::take(&mut self.entries[i]).1)
    }

    fn put(&mut self, k: &Value, v: Value) {
        if let Some(i) = self.at.get(k) {
            let old = &mut self.entries[*i as usize].1;
            match (old.is_nil(), v.is_nil()) {
                (false, true) => self.gone += 1,
                (true, false) => self.gone -= 1,
                _ => {}
            }
            *old = v;
        } else if !v.is_nil() {
            if self.gone > 8 && self.gone as usize > self.entries.len() / 2 {
                self.tidy();
            }
            self.at.insert(k.clone(), self.entries.len() as u32);
            self.entries.push((k.clone(), v));
        }
    }

    fn tidy(&mut self) {
        if self.gone > 0 {
            self.entries.retain(|e| !e.1.is_nil());
            self.at = (0..).zip(&self.entries).map(|(i, e)| (e.0.clone(), i)).collect();
            self.gone = 0;
        }
    }

    fn trim(&mut self) {
        while self.list.last().is_some_and(Value::is_nil) {
            self.list.pop();
        }
    }

    /// The length as `#` gives it; `is_empty` looks at everything.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Places for pairs, also of those that are gone.
    pub(crate) fn size(&self) -> u64 {
        (self.list.len() + self.entries.len()) as u64
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty() && self.entries.len() == self.gone as usize
    }

    /// What follows on a key, from nil. `None`: that key is not here.
    pub fn next(&self, k: &Value) -> Option<Option<(Value, Value)>> {
        let from = if k.is_nil() {
            0
        } else if let Some(i) = self.place(k).filter(|i| *i < self.list.len()) {
            i + 1
        } else if let Some(i) = self.at.get(k) {
            self.list.len() + *i as usize + 1
        } else if self.place(k).is_some() {
            // the last ones of the list were taken out meanwhile
            self.list.len()
        } else {
            return None;
        };
        let list = self.list.iter().enumerate().skip(from).find(|e| !e.1.is_nil());
        if let Some((i, v)) = list {
            return Some(Some((Value::Int(i as i64 + 1), v.clone())));
        }
        let from = from.saturating_sub(self.list.len());
        Some(self.entries.iter().skip(from).find(|e| !e.1.is_nil()).cloned())
    }

    /// Everything in it, in order.
    pub fn iter(&self) -> impl Iterator<Item = (Value, &Value)> {
        let list = (1i64..).zip(&self.list).map(|(i, v)| (Value::Int(i), v));
        list.chain(self.entries.iter().map(|e| (e.0.clone(), &e.1))).filter(|e| !e.1.is_nil())
    }

    pub fn list(&self) -> &[Value] {
        &self.list
    }

    /// Into the list at `i`, from 0; the others move up.
    pub(crate) fn insert(&mut self, i: usize, v: Value) {
        if i >= self.list.len() {
            return self.set(Value::Int(self.list.len() as i64 + 1), v);
        }
        self.list.insert(i, v);
        while let Some(v) = self.lift(&Value::Int(self.list.len() as i64 + 1)) {
            self.list.push(v);
        }
    }

    pub(crate) fn remove(&mut self, i: usize) -> Value {
        if i >= self.list.len() {
            return Value::Nil;
        }
        let v = self.list.remove(i);
        self.trim();
        v
    }

    pub(crate) fn set_list(&mut self, list: Vec<Value>) {
        self.list = list;
        self.trim();
    }
}

/// Things of one kind; the places of those that are gone are used again.
#[derive(Clone, Debug)]
pub(crate) struct Arena<T> {
    items: Vec<Option<T>>,
    free: Vec<Ref>,
}

// (without a name of its own: what describes the layout of savegames knows no generic types)
impl<T: Serialize> Serialize for Arena<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (&self.items, &self.free).serialize(s)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Arena<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (items, free) = Deserialize::deserialize(d)?;
        Ok(Arena { items, free })
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena { items: Vec::new(), free: Vec::new() }
    }
}

impl<T> Arena<T> {
    pub fn add(&mut self, item: T) -> Ref {
        match self.free.pop() {
            Some(i) => {
                self.items[i as usize] = Some(item);
                i
            }
            None => {
                self.items.push(Some(item));
                self.items.len() as Ref - 1
            }
        }
    }

    pub fn get(&self, r: Ref) -> &T {
        self.items[r as usize].as_ref().expect("a reference to something that is there")
    }

    pub fn get_mut(&mut self, r: Ref) -> &mut T {
        self.items[r as usize].as_mut().expect("a reference to something that is there")
    }

    pub fn count(&self) -> usize {
        self.items.len() - self.free.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().flatten()
    }

    pub fn take(&mut self, r: Ref) -> T {
        self.free.push(r);
        self.items[r as usize].take().expect("a reference to something that is there")
    }

    /// Those in `seen` stay.
    pub fn keep(&mut self, seen: &[bool]) {
        for (i, item) in self.items.iter_mut().enumerate() {
            if item.is_some() && !seen.get(i).copied().unwrap_or(false) {
                *item = None;
                self.free.push(i as Ref);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_text() {
        let of = |s: &str| number(s.as_bytes());
        assert_eq!(of(" 12 "), Some(Value::Int(12)));
        assert_eq!(of("-0x1F"), Some(Value::Int(-31)));
        assert_eq!(of("1e2"), Some(Value::Num(100.0)));
        assert_eq!(of(".5"), Some(Value::Num(0.5)));
        assert!(matches!(of("3.0"), Some(Value::Num(_))));
        for bad in ["", "-", "1x", "0x", "inf", "nan", "1 2", "e5", "--1"] {
            assert_eq!(of(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_table_keeps_its_order() {
        let mut t = Table::default();
        for k in ["z", "a", "m"] {
            t.set(k.into(), Value::Int(1));
        }
        // backwards: the list only begins with the last one
        for n in (1..=3).rev() {
            t.set(Value::Int(n), Value::Int(n * 10));
        }
        assert_eq!(t.len(), 3);
        t.set("a".into(), Value::Nil);
        let keys: Vec<Value> = t.iter().map(|e| e.0).collect();
        assert_eq!(keys, [Value::Int(1), Value::Int(2), Value::Int(3), "z".into(), "m".into()]);
        // the same with `next`, also when things go while it runs
        let (mut k, mut n) = (Value::Nil, 0);
        while let Some((next, _)) = t.next(&k).expect("known") {
            t.set(next.clone(), Value::Nil);
            (k, n) = (next, n + 1);
        }
        assert_eq!((n, t.is_empty()), (5, true));
        assert_eq!(t.next(&"never".into()), None);
    }

    #[test]
    fn much_coming_and_going() {
        let mut t = Table::default();
        for n in 0..10_000i64 {
            t.set(Value::from(format!("k{n}")), Value::Int(n));
            t.set(Value::from(format!("k{}", n - 5)), Value::Nil);
        }
        assert!(t.entries.len() < 50 && t.iter().count() == 5);
        assert_eq!(t.field("k9999"), Value::Int(9999));
    }
}
