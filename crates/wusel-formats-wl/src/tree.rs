// SPDX-License-Identifier: GPL-3.0-or-later

//! A finished Lua table as plain data, detached from the interpreter, and
//! readers that notice which fields nobody asked for.

use std::cell::Cell;
use std::rc::Rc;

use crate::lua::{Lua, LuaError, Value};

/// Tables in tables; the deepest in the data files is 7.
const MAX_DEPTH: u32 = 24;

#[derive(Debug, Clone)]
pub enum Node {
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(Rc<str>),
    Table(Rc<Tree>),
}

impl Node {
    pub fn kind(&self) -> &'static str {
        match self {
            Node::Bool(_) => "a boolean",
            Node::Int(_) | Node::Num(_) => "a number",
            Node::Str(_) => "a string",
            Node::Table(_) => "a table",
        }
    }
}

#[derive(Debug)]
struct Entry {
    key: Node,
    value: Node,
    used: Cell<bool>,
}

/// A table; its entries keep their order.
#[derive(Debug, Default)]
pub struct Tree {
    entries: Vec<Entry>,
}

/// Copies a table. A table that contains itself or is used very often would
/// grow without end, so the copy counts against `budget` (entries).
pub fn copy(lua: &Lua, value: &Value, budget: &mut u64) -> Result<Option<Node>, String> {
    node(lua, value, budget, 0)
}

fn node(lua: &Lua, value: &Value, budget: &mut u64, depth: u32) -> Result<Option<Node>, String> {
    *budget = budget.checked_sub(1).ok_or("the table is too large")?;
    if depth > MAX_DEPTH {
        return Err("tables nested too deeply".into());
    }
    Ok(Some(match value {
        // Functions have no place in the data.
        Value::Nil | Value::Func(_) | Value::Native(_) | Value::Host(_) => return Ok(None),
        Value::Bool(b) => Node::Bool(*b),
        Value::Int(i) => Node::Int(*i),
        Value::Num(n) => Node::Num(*n),
        Value::Str(s) => Node::Str(s.clone()),
        Value::Table(t) => {
            let mut tree = Tree::default();
            for (key, value) in lua.table(*t).iter() {
                let Some(key) = node(lua, &key, budget, depth + 1)? else {
                    continue;
                };
                let Some(value) = node(lua, value, budget, depth + 1)? else {
                    continue;
                };
                tree.entries.push(Entry {
                    key,
                    value,
                    used: Cell::new(false),
                });
            }
            Node::Table(Rc::new(tree))
        }
    }))
}

impl From<LuaError> for String {
    fn from(e: LuaError) -> String {
        e.to_string()
    }
}

pub type Res<T> = Result<T, String>;

/// Adds the place to a message.
pub trait Within<T> {
    fn within(self, place: &str) -> Res<T>;
}

impl<T> Within<T> for Res<T> {
    fn within(self, place: &str) -> Res<T> {
        self.map_err(|e| format!("{place}: {e}"))
    }
}

impl Tree {
    fn get(&self, name: &str) -> Option<&Node> {
        let is = |e: &&Entry| matches!(&e.key, Node::Str(k) if &**k == name);
        let entry = self.entries.iter().find(is)?;
        entry.used.set(true);
        Some(&entry.value)
    }

    /// The same table with the lists of another one put after its own.
    pub fn joined(&self, more: &Tree, lists: &[&str]) -> Tree {
        let list = |n: &Node| if let Node::Table(t) = n { t.array().into_iter().cloned().collect() } else { Vec::new() };
        let of = |values: Vec<Node>| {
            let entry = |(i, value)| Entry { key: Node::Int(i), value, used: Cell::new(false) };
            Node::Table(Rc::new(Tree { entries: (1..).zip(values).map(entry).collect() }))
        };
        let mut entries: Vec<Entry> = self.entries.iter().map(|e| Entry { key: e.key.clone(), value: e.value.clone(), used: Cell::new(false) }).collect();
        for name in lists {
            let Some(new) = more.get(name) else { continue };
            let is = |e: &&mut Entry| matches!(&e.key, Node::Str(k) if &**k == *name);
            match entries.iter_mut().find(is) {
                Some(e) => e.value = of(list(&e.value).into_iter().chain(list(new)).collect()),
                None => entries.push(Entry { key: Node::Str((*name).into()), value: new.clone(), used: Cell::new(false) }),
            }
        }
        Tree { entries }
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    fn required<T>(&self, name: &str, found: Res<Option<T>>) -> Res<T> {
        found?.ok_or_else(|| format!("field '{name}' is missing"))
    }

    pub fn opt_str(&self, name: &str) -> Res<Option<String>> {
        match self.get(name) {
            None => Ok(None),
            Some(Node::Str(s)) => Ok(Some(s.to_string())),
            Some(other) => Err(format!("'{name}' must be a string, not {}", other.kind())),
        }
    }

    pub fn str(&self, name: &str) -> Res<String> {
        self.required(name, self.opt_str(name))
    }

    /// A whole number within the range.
    pub fn opt_int(&self, name: &str, min: i64, max: i64) -> Res<Option<i64>> {
        let Some(node) = self.get(name) else {
            return Ok(None);
        };
        let n = whole(node)
            .ok_or_else(|| format!("'{name}' must be a whole number, not {}", node.kind()))?;
        match (min..=max).contains(&n) {
            true => Ok(Some(n)),
            false => Err(format!("'{name}' is {n}, allowed is {min} to {max}")),
        }
    }

    pub fn int(&self, name: &str, min: i64, max: i64) -> Res<i64> {
        self.required(name, self.opt_int(name, min, max))
    }

    /// A number from 0 on.
    pub fn count(&self, name: &str) -> Res<u32> {
        Ok(self.int(name, 0, i64::from(u32::MAX))? as u32)
    }

    pub fn opt_count(&self, name: &str) -> Res<Option<u32>> {
        let n = self.opt_int(name, 0, i64::from(u32::MAX))?;
        Ok(n.map(|n| n as u32))
    }

    pub fn opt_bool(&self, name: &str) -> Res<Option<bool>> {
        match self.get(name) {
            None => Ok(None),
            Some(Node::Bool(b)) => Ok(Some(*b)),
            Some(other) => Err(format!(
                "'{name}' must be true or false, not {}",
                other.kind()
            )),
        }
    }

    pub fn opt_table(&self, name: &str) -> Res<Option<&Tree>> {
        match self.get(name) {
            None => Ok(None),
            Some(Node::Table(t)) => Ok(Some(t)),
            Some(other) => Err(format!("'{name}' must be a table, not {}", other.kind())),
        }
    }

    pub fn table(&self, name: &str) -> Res<&Tree> {
        self.required(name, self.opt_table(name))
    }

    /// The entries with a name, sorted by it (the order in which Widelands
    /// goes through such tables).
    pub fn named(&self) -> Vec<(&str, &Node)> {
        let mut out = Vec::new();
        for entry in &self.entries {
            if let Node::Str(key) = &entry.key {
                entry.used.set(true);
                out.push((&**key, &entry.value));
            }
        }
        out.sort_by_key(|e| e.0);
        out
    }

    pub fn named_tables(&self) -> Res<Vec<(&str, &Tree)>> {
        let mut out = Vec::new();
        for (name, node) in self.named() {
            match node {
                Node::Table(t) => out.push((name, &**t)),
                other => return Err(format!("'{name}' must be a table, not {}", other.kind())),
            }
        }
        Ok(out)
    }

    /// The entries with a whole number as key, in rising order.
    pub fn numbered(&self) -> Vec<(i64, &Node)> {
        let mut out = Vec::new();
        for entry in &self.entries {
            if let Some(key) = whole(&entry.key) {
                entry.used.set(true);
                out.push((key, &entry.value));
            }
        }
        out.sort_by_key(|e| e.0);
        out
    }

    /// The values 1, 2, 3 …, which end at the first gap.
    pub fn array(&self) -> Vec<&Node> {
        let mut out = Vec::new();
        for (key, node) in self.numbered() {
            if key == out.len() as i64 + 1 {
                out.push(node);
            }
        }
        out
    }

    pub fn tables(&self) -> Res<Vec<&Tree>> {
        let array = self.array().into_iter().enumerate();
        array
            .map(|(i, node)| match node {
                Node::Table(t) => Ok(&**t),
                other => Err(format!(
                    "entry {} must be a table, not {}",
                    i + 1,
                    other.kind()
                )),
            })
            .collect()
    }

    pub fn strings(&self) -> Res<Vec<String>> {
        let array = self.array().into_iter().enumerate();
        array
            .map(|(i, node)| match node {
                Node::Str(s) => Ok(s.to_string()),
                other => Err(format!(
                    "entry {} must be a string, not {}",
                    i + 1,
                    other.kind()
                )),
            })
            .collect()
    }

    /// `{ x, y }`
    pub fn point(&self, name: &str) -> Res<Option<(i32, i32)>> {
        let Some(t) = self.opt_table(name)? else {
            return Ok(None);
        };
        let limit = i64::from(i16::MAX);
        let numbers: Option<Vec<i64>> = t.array().into_iter().map(whole).collect();
        match numbers.as_deref() {
            Some(&[x, y]) if x.abs() <= limit && y.abs() <= limit => Ok(Some((x as i32, y as i32))),
            _ => Err(format!("'{name}' must be two whole numbers")),
        }
    }

    /// Fields nobody read, as `a.b.c`. Names with `UNUSED_` in front are
    /// comments.
    pub fn unread(&self, place: &str, out: &mut Vec<String>) {
        for entry in &self.entries {
            let key = match &entry.key {
                Node::Str(s) if s.starts_with("UNUSED_") => continue,
                Node::Str(s) => s.to_string(),
                Node::Int(i) => i.to_string(),
                other => other.kind().to_string(),
            };
            let path = match place {
                "" => key,
                _ => format!("{place}.{key}"),
            };
            if !entry.used.get() {
                out.push(path);
            } else if let Node::Table(t) = &entry.value {
                t.unread(&path, out);
            }
        }
    }
}

/// A whole number; fractions within a rounding error count.
pub fn whole(node: &Node) -> Option<i64> {
    match node {
        Node::Int(i) => Some(*i),
        Node::Num(n) if (n - n.round()).abs() < 1e-7 && n.abs() < 9e15 => Some(n.round() as i64),
        _ => None,
    }
}
