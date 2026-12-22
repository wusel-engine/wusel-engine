// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::rc::Rc;

use super::Value;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Bool(bool),
    Int(i64),
    /// The bits of the number.
    Num(u64),
    Str(Rc<str>),
    Table(u32),
    Func(u32),
    Native(u16),
    Host(u32),
}

fn key(value: &Value) -> Option<Key> {
    if let Some(i) = value.as_int() {
        return Some(Key::Int(i));
    }
    Some(match value {
        Value::Bool(b) => Key::Bool(*b),
        Value::Num(n) if !n.is_nan() => Key::Num(n.to_bits()),
        Value::Str(s) => Key::Str(s.clone()),
        Value::Table(i) => Key::Table(*i),
        Value::Func(i) => Key::Func(*i),
        Value::Native(i) => Key::Native(*i),
        Value::Host(i) => Key::Host(*i),
        _ => return None,
    })
}

/// A Lua table. It is visited in a fixed order: first 1, 2, 3 …, then the
/// other keys in the order in which they came.
#[derive(Debug, Default)]
pub struct Table {
    array: Vec<Value>,
    /// Removed entries stay with the value nil, so that a loop over the table
    /// can remove what it visits.
    entries: Vec<(Value, Value)>,
    index: HashMap<Key, u32>,
}

impl Table {
    pub fn from_array(array: Vec<Value>) -> Table {
        Table {
            array,
            ..Table::default()
        }
    }

    pub fn get(&self, by: &Value) -> Value {
        match by.as_int() {
            Some(i) if i >= 1 && i <= self.array.len() as i64 => {
                return self.array[i as usize - 1].clone();
            }
            _ => {}
        }
        let at = key(by).and_then(|k| self.index.get(&k));
        at.map_or(Value::Nil, |&at| self.entries[at as usize].1.clone())
    }

    pub fn field(&self, name: &str) -> Value {
        self.get(&Value::str(name))
    }

    /// The values 1, 2, 3 ….
    pub fn array(&self) -> &[Value] {
        &self.array
    }

    pub fn array_mut(&mut self) -> &mut Vec<Value> {
        &mut self.array
    }

    pub fn len(&self) -> i64 {
        self.array.len() as i64
    }

    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }

    /// All entries in order.
    pub fn iter(&self) -> impl Iterator<Item = (Value, &Value)> {
        let array = self.array.iter().enumerate();
        let array = array.map(|(i, v)| (Value::Int(i as i64 + 1), v));
        let rest = self.entries.iter().map(|(k, v)| (k.clone(), v));
        array.chain(rest).filter(|(_, v)| !matches!(v, Value::Nil))
    }

    /// True if the table grew.
    pub(super) fn set(&mut self, by: Value, value: Value) -> Result<bool, &'static str> {
        let Some(k) = key(&by) else {
            return Err("a table index must not be nil or NaN");
        };
        if let Key::Int(i) = k {
            let len = self.array.len() as i64;
            if i >= 1 && i <= len {
                self.array[i as usize - 1] = value;
                while matches!(self.array.last(), Some(Value::Nil)) {
                    self.array.pop();
                }
                return Ok(false);
            }
            if i == len + 1 {
                if matches!(value, Value::Nil) {
                    self.forget(&k);
                    return Ok(false);
                }
                self.forget(&k);
                self.array.push(value);
                // Later numbers may be waiting among the other entries.
                while let Some(&at) = self.index.get(&Key::Int(self.array.len() as i64 + 1)) {
                    let next = std::mem::take(&mut self.entries[at as usize].1);
                    if matches!(next, Value::Nil) {
                        break;
                    }
                    self.array.push(next);
                }
                return Ok(true);
            }
        }
        if let Some(&at) = self.index.get(&k) {
            self.entries[at as usize].1 = value;
            return Ok(false);
        }
        if matches!(value, Value::Nil) {
            return Ok(false);
        }
        self.index.insert(k, self.entries.len() as u32);
        self.entries.push((by, value));
        Ok(true)
    }

    fn forget(&mut self, k: &Key) {
        if let Some(&at) = self.index.get(k) {
            self.entries[at as usize].1 = Value::Nil;
        }
    }

    /// The entry after `by`, or the first one after nil.
    pub(super) fn next(&self, by: &Value) -> Option<(Value, Value)> {
        let mut array_from = self.array.len();
        let mut entries_from = 0;
        match (by, by.as_int()) {
            (Value::Nil, _) => array_from = 0,
            (_, Some(i)) if i >= 1 && i <= self.array.len() as i64 => array_from = i as usize,
            // A number that is not known any more was the end of the array.
            _ => {
                let at = key(by).and_then(|k| self.index.get(&k));
                entries_from = at.map_or(0, |&at| at as usize + 1);
            }
        }
        for (i, value) in self.array.iter().enumerate().skip(array_from) {
            if !matches!(value, Value::Nil) {
                return Some((Value::Int(i as i64 + 1), value.clone()));
            }
        }
        let rest = self.entries.iter().skip(entries_from);
        let mut rest = rest.filter(|(_, v)| !matches!(v, Value::Nil));
        rest.next().cloned()
    }
}
