// SPDX-License-Identifier: GPL-3.0-or-later

//! A small evaluator for the part of Lua 5.4 that Widelands' data files use.
//!
//! It walks the syntax tree. Scripts come from strangers (add-ons, maps), so
//! every one runs with a limit on steps, memory and nesting, has no access to
//! files except through its [`Host`], and cannot crash or hang the program.
//! Everything a script makes lives in the [`Lua`] value and goes with it.
//!
//! Left out on purpose, with an error when used: metatables, coroutines,
//! `goto`, `load`, `io` and `os`. `pairs` visits a table in the order in which
//! it was filled, so two computers always read the same data. Strings are
//! UTF-8; cutting one in the middle of a character replaces the rest of it.

mod library;
mod parse;
mod pattern;
mod table;

use std::collections::HashMap;
use std::rc::Rc;

use parse::{BinOp, Block, Call, Capture, Expr, Stat, UnOp};
pub(crate) use parse::{Number, Proto, number, parse};
pub use table::Table;

/// Nested calls and expressions while running.
const MAX_DEPTH: u32 = 250;

#[derive(Debug, Clone, thiserror::Error)]
#[error("{file}:{line}: {message}")]
pub struct LuaError {
    pub file: String,
    pub line: u32,
    pub message: String,
    /// A limit was reached: `pcall` does not catch this.
    limit: bool,
}

impl LuaError {
    pub(crate) fn new(file: &str, line: u32, message: impl Into<String>) -> LuaError {
        LuaError {
            file: file.into(),
            line,
            message: message.into(),
            limit: false,
        }
    }
}

type Res<T> = Result<T, LuaError>;

#[derive(Debug, Clone, Default)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(Rc<str>),
    /// Index for [`Lua::table`].
    Table(u32),
    Func(u32),
    /// A function of the library.
    Native(u16),
    /// Something of the [`Host`], which knows what the number means.
    Host(u32),
}

impl Value {
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    pub fn str(text: &str) -> Value {
        Value::Str(text.into())
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Int(_) | Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Table(_) => "table",
            Value::Func(_) | Value::Native(_) => "function",
            Value::Host(_) => "userdata",
        }
    }

    /// As a whole number; `3.0` counts.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Num(n) if n.fract() == 0.0 && n.abs() < 9e18 => Some(*n as i64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Int(a), Value::Num(b)) | (Value::Num(b), Value::Int(a)) => *a as f64 == *b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Table(a), Value::Table(b)) => a == b,
            (Value::Func(a), Value::Func(b)) => a == b,
            (Value::Native(a), Value::Native(b)) => a == b,
            (Value::Host(a), Value::Host(b)) => a == b,
            _ => false,
        }
    }
}

/// A text for translation, as `_`, `pgettext` and `ngettext` get it.
#[derive(Debug, Clone, Copy)]
pub struct Message<'a> {
    /// The part of the translations (`tribes`, `world`, …) and whether it
    /// belongs to an add-on.
    pub domain: &'a str,
    pub addon: bool,
    pub context: Option<&'a str>,
    pub text: &'a str,
    /// The text for more than one, and the number.
    pub plural: Option<(&'a str, i64)>,
}

/// What the scripts can reach outside. A message in an `Err` gets the
/// script's file and line.
pub trait Host {
    fn read(&mut self, path: &str) -> Result<String, String> {
        Err(format!("cannot read {path}"))
    }
    fn exists(&mut self, _path: &str) -> bool {
        false
    }
    /// Files for a name in which `?` stands for a digit, in order.
    fn list(&mut self, _pattern: &str) -> Vec<String> {
        Vec::new()
    }
    fn translate(&mut self, _message: &Message) -> Option<String> {
        None
    }
    fn get(&mut self, _lua: &mut Lua, _object: u32, key: &str) -> Result<Value, String> {
        Err(format!("unknown property '{key}'"))
    }
    fn set(
        &mut self,
        _lua: &mut Lua,
        _object: u32,
        key: &str,
        _value: Value,
    ) -> Result<(), String> {
        Err(format!("cannot set '{key}'"))
    }
    /// `object:method(…)`, or `object(…)` with an empty method.
    fn call(
        &mut self,
        _lua: &mut Lua,
        _object: u32,
        method: &str,
        _args: Vec<Value>,
    ) -> Result<Vec<Value>, String> {
        Err(format!("unknown function '{method}'"))
    }
    /// `+` and `<` with a host object on at least one side.
    fn add(&mut self, _lua: &mut Lua, _a: &Value, _b: &Value) -> Result<Value, String> {
        Err("attempt to add an object".into())
    }
    fn less(&mut self, _lua: &mut Lua, _a: &Value, _b: &Value) -> Result<bool, String> {
        Err("attempt to compare an object".into())
    }
}

/// A host without anything.
pub struct NoHost;
impl Host for NoHost {}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Expressions and statements.
    pub steps: u64,
    /// Bytes, counted roughly and never given back while the state lives.
    pub memory: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            steps: 10_000_000,
            memory: 64 << 20,
        }
    }
}

struct Closure {
    proto: Rc<Proto>,
    /// Indices into `Lua::cells`.
    ups: Vec<u32>,
}

enum Slot {
    Own(Value),
    /// Shared with closures: index into `Lua::cells`.
    Cell(u32),
}

struct Frame {
    proto: Rc<Proto>,
    slots: Vec<Slot>,
    ups: Vec<u32>,
    varargs: Vec<Value>,
}

enum Flow {
    Next,
    Break,
    Return(Vec<Value>),
}

pub struct Lua {
    limits: Limits,
    depth: u32,
    globals: HashMap<Rc<str>, Value>,
    tables: Vec<Table>,
    closures: Vec<Closure>,
    cells: Vec<Value>,
    /// Name and "belongs to an add-on".
    domains: Vec<(Rc<str>, bool)>,
    /// The line that runs, for errors in library functions.
    at: (Rc<str>, u32),
}

impl Lua {
    pub fn new(limits: Limits) -> Lua {
        let mut lua = Lua {
            limits,
            depth: 0,
            globals: HashMap::new(),
            tables: Vec::new(),
            closures: Vec::new(),
            cells: Vec::new(),
            domains: Vec::new(),
            at: ("".into(), 0),
        };
        library::install(&mut lua);
        lua
    }

    pub fn steps_left(&self) -> u64 {
        self.limits.steps
    }

    pub fn global(&self, name: &str) -> Value {
        self.globals.get(name).cloned().unwrap_or_default()
    }

    pub fn set_global(&mut self, name: &str, value: Value) {
        self.globals.insert(name.into(), value);
    }

    pub fn table(&self, id: u32) -> &Table {
        &self.tables[id as usize]
    }

    pub fn new_table(&mut self) -> Res<u32> {
        self.charge(96)?;
        self.tables.push(Table::default());
        Ok(self.tables.len() as u32 - 1)
    }

    /// An array of the values.
    pub fn new_array(&mut self, values: Vec<Value>) -> Res<Value> {
        let id = self.new_table()?;
        self.charge(24 * values.len() as u64)?;
        self.tables[id as usize] = Table::from_array(values);
        Ok(Value::Table(id))
    }

    pub fn set_field(&mut self, table: u32, key: &str, value: Value) -> Res<()> {
        self.table_set(table, Value::str(key), value)
    }

    /// Runs a file and gives back what it returns.
    pub fn run(&mut self, host: &mut dyn Host, file: &str, source: &str) -> Res<Value> {
        let proto = parse(file, source)?;
        self.run_parsed(host, proto)
    }

    pub(crate) fn run_parsed(&mut self, host: &mut dyn Host, proto: Rc<Proto>) -> Res<Value> {
        let outer = self.global("__file__");
        self.set_global("__file__", Value::Str(proto.file.clone()));
        let at = self.at.clone();
        let result = self.enter(host, proto, Vec::new(), Vec::new());
        self.at = at;
        self.set_global("__file__", outer);
        Ok(result?.into_iter().next().unwrap_or_default())
    }

    pub fn call(&mut self, host: &mut dyn Host, func: &Value, args: Vec<Value>) -> Res<Vec<Value>> {
        match func {
            Value::Func(id) => {
                let closure = &self.closures[*id as usize];
                let (proto, ups) = (closure.proto.clone(), closure.ups.clone());
                let at = self.at.clone();
                let result = self.enter(host, proto, ups, args)?;
                self.at = at;
                Ok(result)
            }
            Value::Native(id) => library::call(self, host, *id, args),
            Value::Host(id) => match host.call(self, *id, "", args) {
                Ok(values) => Ok(values),
                Err(e) => self.error(e),
            },
            other => self.error(format!("attempt to call a {} value", other.type_name())),
        }
    }

    pub fn error<T>(&self, message: impl Into<String>) -> Res<T> {
        Err(LuaError::new(&self.at.0, self.at.1, message))
    }

    fn over_limit<T>(&self, what: &str) -> Res<T> {
        let mut e = LuaError::new(&self.at.0, self.at.1, format!("the script {what}"));
        e.limit = true;
        Err(e)
    }

    fn charge(&mut self, bytes: u64) -> Res<()> {
        match self.limits.memory.checked_sub(bytes) {
            Some(left) => self.limits.memory = left,
            None => return self.over_limit("needs too much memory"),
        }
        Ok(())
    }

    fn step(&mut self, count: u64) -> Res<()> {
        match self.limits.steps.checked_sub(count) {
            Some(left) => self.limits.steps = left,
            None => return self.over_limit("runs too long"),
        }
        Ok(())
    }

    fn string(&mut self, text: String) -> Res<Value> {
        self.charge(24 + text.len() as u64)?;
        Ok(Value::Str(text.into()))
    }

    fn deeper(&mut self) -> Res<()> {
        self.depth += 1;
        match self.depth > MAX_DEPTH {
            true => self.over_limit("nests calls too deeply"),
            false => Ok(()),
        }
    }

    fn table_set(&mut self, table: u32, key: Value, value: Value) -> Res<()> {
        let added = match self.tables[table as usize].set(key, value) {
            Ok(added) => added,
            Err(e) => return self.error(e),
        };
        match added {
            true => self.charge(96),
            false => Ok(()),
        }
    }

    /// Runs a function's body.
    fn enter(
        &mut self,
        host: &mut dyn Host,
        proto: Rc<Proto>,
        ups: Vec<u32>,
        mut args: Vec<Value>,
    ) -> Res<Vec<Value>> {
        let depth = self.depth;
        self.deeper()?;
        self.charge(32 * proto.slots.len() as u64)?;
        let params = proto.params as usize;
        let varargs = match proto.varargs && args.len() > params {
            true => args.split_off(params),
            false => Vec::new(),
        };
        let mut frame = Frame {
            slots: proto.slots.iter().map(|_| Slot::Own(Value::Nil)).collect(),
            proto: proto.clone(),
            ups,
            varargs,
        };
        args.resize(params, Value::Nil);
        for (slot, value) in args.into_iter().enumerate() {
            self.declare(&mut frame, slot as u32, value)?;
        }
        let result = self.block(host, &mut frame, &proto.body);
        self.depth = depth;
        match result? {
            Flow::Return(values) => Ok(values),
            _ => Ok(Vec::new()),
        }
    }

    /// A new variable; each round of a loop gets its own.
    fn declare(&mut self, frame: &mut Frame, slot: u32, value: Value) -> Res<()> {
        frame.slots[slot as usize] = match frame.proto.slots[slot as usize] {
            true => {
                self.charge(24)?;
                self.cells.push(value);
                Slot::Cell(self.cells.len() as u32 - 1)
            }
            false => Slot::Own(value),
        };
        Ok(())
    }

    fn block(&mut self, host: &mut dyn Host, frame: &mut Frame, block: &Block) -> Res<Flow> {
        let depth = self.depth;
        self.deeper()?;
        for stat in block {
            self.step(1)?;
            match self.stat(host, frame, stat)? {
                Flow::Next => {}
                other => {
                    self.depth = depth;
                    return Ok(other);
                }
            }
        }
        self.depth = depth;
        Ok(Flow::Next)
    }

    fn stat(&mut self, host: &mut dyn Host, frame: &mut Frame, stat: &Stat) -> Res<Flow> {
        match stat {
            Stat::Local(slots, exprs) => {
                if let ([slot], [expr]) = (&slots[..], &exprs[..]) {
                    let value = self.eval(host, frame, expr)?;
                    self.declare(frame, *slot, value)?;
                } else {
                    let mut values = self.eval_list(host, frame, exprs)?.into_iter();
                    for slot in slots {
                        self.declare(frame, *slot, values.next().unwrap_or_default())?;
                    }
                }
            }
            Stat::Assign(targets, exprs) => {
                if let ([target], [expr]) = (&targets[..], &exprs[..]) {
                    let value = self.eval(host, frame, expr)?;
                    self.assign(host, frame, target, value)?;
                } else {
                    let mut values = self.eval_list(host, frame, exprs)?.into_iter();
                    for target in targets {
                        self.assign(host, frame, target, values.next().unwrap_or_default())?;
                    }
                }
            }
            Stat::Call(call) => {
                self.eval_call(host, frame, call)?;
            }
            Stat::Do(body) => return self.block(host, frame, body),
            Stat::While(cond, body) => {
                while self.eval(host, frame, cond)?.truthy() {
                    match self.block(host, frame, body)? {
                        Flow::Next => {}
                        Flow::Break => break,
                        done => return Ok(done),
                    }
                }
            }
            Stat::Repeat(body, cond) => loop {
                match self.block(host, frame, body)? {
                    Flow::Next => {}
                    Flow::Break => break,
                    done => return Ok(done),
                }
                if self.eval(host, frame, cond)?.truthy() {
                    break;
                }
            },
            Stat::If(arms, otherwise) => {
                for (cond, body) in arms {
                    if self.eval(host, frame, cond)?.truthy() {
                        return self.block(host, frame, body);
                    }
                }
                return self.block(host, frame, otherwise);
            }
            Stat::NumFor {
                slot,
                from,
                to,
                step,
                body,
                line,
            } => {
                let from = self.eval(host, frame, from)?;
                let to = self.eval(host, frame, to)?;
                let step = match step {
                    Some(step) => self.eval(host, frame, step)?,
                    None => Value::Int(1),
                };
                self.at.1 = *line;
                return self.num_for(host, frame, (*slot, from, to, step), body);
            }
            Stat::GenFor {
                slots,
                exprs,
                body,
                line,
            } => {
                let mut values = self.eval_list(host, frame, exprs)?.into_iter();
                let next = values.next().unwrap_or_default();
                let state = values.next().unwrap_or_default();
                let mut control = values.next().unwrap_or_default();
                loop {
                    self.step(1)?;
                    self.at.1 = *line;
                    let results = self.call(host, &next, vec![state.clone(), control])?;
                    let mut results = results.into_iter();
                    control = results.next().unwrap_or_default();
                    if matches!(control, Value::Nil) {
                        break;
                    }
                    self.declare(frame, slots[0], control.clone())?;
                    for slot in &slots[1..] {
                        self.declare(frame, *slot, results.next().unwrap_or_default())?;
                    }
                    match self.block(host, frame, body)? {
                        Flow::Next => {}
                        Flow::Break => break,
                        done => return Ok(done),
                    }
                }
            }
            Stat::LocalFunction(slot, proto) => {
                // Declared first: the function can call itself.
                self.declare(frame, *slot, Value::Nil)?;
                let value = self.closure(frame, proto)?;
                self.set_slot(frame, *slot, value);
            }
            Stat::Return(exprs) => {
                return Ok(Flow::Return(self.eval_list(host, frame, exprs)?));
            }
            Stat::Break => return Ok(Flow::Break),
        }
        Ok(Flow::Next)
    }

    fn num_for(
        &mut self,
        host: &mut dyn Host,
        frame: &mut Frame,
        (slot, from, to, step): (u32, Value, Value, Value),
        body: &Block,
    ) -> Res<Flow> {
        if let (Value::Int(from), Value::Int(step), Some(to)) = (&from, &step, float(&to)) {
            if *step == 0 {
                return self.error("'for' step is zero");
            }
            // Whole numbers: the limit may still be a fraction.
            let mut i = *from;
            while if *step > 0 {
                i as f64 <= to
            } else {
                i as f64 >= to
            } {
                self.step(1)?;
                self.declare(frame, slot, Value::Int(i))?;
                match self.block(host, frame, body)? {
                    Flow::Next => {}
                    Flow::Break => break,
                    done => return Ok(done),
                }
                match i.checked_add(*step) {
                    Some(next) => i = next,
                    None => break,
                }
            }
            return Ok(Flow::Next);
        }
        let (Some(mut i), Some(to), Some(step)) = (float(&from), float(&to), float(&step)) else {
            return self.error("'for' needs numbers");
        };
        if step == 0.0 {
            return self.error("'for' step is zero");
        }
        while if step > 0.0 { i <= to } else { i >= to } {
            self.step(1)?;
            self.declare(frame, slot, Value::Num(i))?;
            match self.block(host, frame, body)? {
                Flow::Next => {}
                Flow::Break => break,
                done => return Ok(done),
            }
            i += step;
        }
        Ok(Flow::Next)
    }

    fn set_slot(&mut self, frame: &mut Frame, slot: u32, value: Value) {
        match &mut frame.slots[slot as usize] {
            Slot::Own(v) => *v = value,
            Slot::Cell(cell) => self.cells[*cell as usize] = value,
        }
    }

    fn assign(
        &mut self,
        host: &mut dyn Host,
        frame: &mut Frame,
        target: &Expr,
        value: Value,
    ) -> Res<()> {
        match target {
            Expr::Local(slot) => self.set_slot(frame, *slot, value),
            Expr::Up(up) => self.cells[frame.ups[*up as usize] as usize] = value,
            Expr::Global(name) => {
                self.charge(64)?;
                self.globals.insert(name.clone(), value);
            }
            Expr::Index(sides, line) => {
                let object = self.eval(host, frame, &sides.0)?;
                let key = self.eval(host, frame, &sides.1)?;
                self.here(frame, *line);
                match object {
                    Value::Table(t) => self.table_set(t, key, value)?,
                    Value::Host(id) => {
                        let Value::Str(key) = key else {
                            return self.error("the name of a property must be a string");
                        };
                        if let Err(e) = host.set(self, id, &key, value) {
                            return self.error(e);
                        }
                    }
                    other => {
                        return self
                            .error(format!("attempt to index a {} value", other.type_name()));
                    }
                }
            }
            _ => return self.error("cannot assign to this expression"),
        }
        Ok(())
    }

    fn here(&mut self, frame: &Frame, line: u32) {
        if !Rc::ptr_eq(&self.at.0, &frame.proto.file) {
            self.at.0 = frame.proto.file.clone();
        }
        self.at.1 = line;
    }

    fn closure(&mut self, frame: &Frame, proto: &Rc<Proto>) -> Res<Value> {
        self.charge(48 + 4 * proto.captures.len() as u64)?;
        let mut ups = Vec::with_capacity(proto.captures.len());
        for capture in &proto.captures {
            ups.push(match capture {
                Capture::Up(up) => frame.ups[*up as usize],
                Capture::Local(slot) => match &frame.slots[*slot as usize] {
                    Slot::Cell(cell) => *cell,
                    Slot::Own(_) => return self.error("a variable is used before its declaration"),
                },
            });
        }
        self.closures.push(Closure {
            proto: proto.clone(),
            ups,
        });
        Ok(Value::Func(self.closures.len() as u32 - 1))
    }

    fn eval_list(
        &mut self,
        host: &mut dyn Host,
        frame: &mut Frame,
        exprs: &[Expr],
    ) -> Res<Vec<Value>> {
        let mut out = Vec::with_capacity(exprs.len());
        for (i, expr) in exprs.iter().enumerate() {
            match expr {
                // Only the last one gives all its results.
                Expr::Call(call) if i + 1 == exprs.len() => {
                    out.extend(self.eval_call(host, frame, call)?);
                }
                Expr::VarArgs if i + 1 == exprs.len() => {
                    self.step(frame.varargs.len() as u64)?;
                    out.extend(frame.varargs.iter().cloned());
                }
                _ => out.push(self.eval(host, frame, expr)?),
            }
        }
        Ok(out)
    }

    fn eval_call(
        &mut self,
        host: &mut dyn Host,
        frame: &mut Frame,
        call: &Call,
    ) -> Res<Vec<Value>> {
        let object = self.eval(host, frame, &call.func)?;
        let Some(method) = &call.method else {
            let args = self.eval_list(host, frame, &call.args)?;
            self.here(frame, call.line);
            if matches!(object, Value::Nil)
                && let Some(name) = name_of(&call.func)
            {
                return self.error(format!("unknown function '{name}'"));
            }
            return self.call(host, &object, args);
        };
        let mut args = self.eval_list(host, frame, &call.args)?;
        self.here(frame, call.line);
        if let Value::Host(id) = object {
            return match host.call(self, id, method, args) {
                Ok(values) => Ok(values),
                Err(e) => self.error(e),
            };
        }
        let func = self.index(host, &object, &Value::Str(method.clone()))?;
        if matches!(func, Value::Nil) {
            return self.error(format!("unknown method '{method}'"));
        }
        args.insert(0, object);
        self.call(host, &func, args)
    }

    fn index(&mut self, host: &mut dyn Host, object: &Value, key: &Value) -> Res<Value> {
        match (object, key) {
            (Value::Table(t), _) => Ok(self.tables[*t as usize].get(key)),
            (Value::Str(_), Value::Str(name)) => {
                let Value::Table(strings) = self.global("string") else {
                    return self.error("the library 'string' is gone");
                };
                Ok(self.tables[strings as usize].get(&Value::Str(name.clone())))
            }
            (Value::Host(id), Value::Str(name)) => match host.get(self, *id, name) {
                Ok(value) => Ok(value),
                Err(e) => self.error(e),
            },
            (other, Value::Str(name)) => self.error(format!(
                "attempt to read '{name}' of a {} value",
                other.type_name()
            )),
            (other, _) => self.error(format!("attempt to index a {} value", other.type_name())),
        }
    }

    fn eval(&mut self, host: &mut dyn Host, frame: &mut Frame, expr: &Expr) -> Res<Value> {
        self.step(1)?;
        Ok(match expr {
            Expr::Nil => Value::Nil,
            Expr::True => Value::Bool(true),
            Expr::False => Value::Bool(false),
            Expr::Int(i) => Value::Int(*i),
            Expr::Num(n) => Value::Num(*n),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::VarArgs => frame.varargs.first().cloned().unwrap_or_default(),
            Expr::Local(slot) => match &frame.slots[*slot as usize] {
                Slot::Own(value) => value.clone(),
                Slot::Cell(cell) => self.cells[*cell as usize].clone(),
            },
            Expr::Up(up) => self.cells[frame.ups[*up as usize] as usize].clone(),
            Expr::Global(name) => self.globals.get(name).cloned().unwrap_or_default(),
            Expr::Function(proto) => self.closure(frame, proto)?,
            _ => {
                let depth = self.depth;
                self.deeper()?;
                let value = self.eval_nested(host, frame, expr)?;
                self.depth = depth;
                value
            }
        })
    }

    fn eval_nested(&mut self, host: &mut dyn Host, frame: &mut Frame, expr: &Expr) -> Res<Value> {
        match expr {
            Expr::Paren(inner) => self.eval(host, frame, inner),
            Expr::Call(call) => {
                let values = self.eval_call(host, frame, call)?;
                Ok(values.into_iter().next().unwrap_or_default())
            }
            Expr::Index(sides, line) => {
                let object = self.eval(host, frame, &sides.0)?;
                let key = self.eval(host, frame, &sides.1)?;
                self.here(frame, *line);
                self.index(host, &object, &key)
            }
            Expr::And(sides) => match self.eval(host, frame, &sides.0)? {
                left if left.truthy() => self.eval(host, frame, &sides.1),
                left => Ok(left),
            },
            Expr::Or(sides) => match self.eval(host, frame, &sides.0)? {
                left if left.truthy() => Ok(left),
                _ => self.eval(host, frame, &sides.1),
            },
            Expr::Unary(op, inner, line) => {
                let value = self.eval(host, frame, inner)?;
                self.here(frame, *line);
                self.unary(*op, &value)
            }
            Expr::Binary(op, sides, line) => {
                let left = self.eval(host, frame, &sides.0)?;
                let right = self.eval(host, frame, &sides.1)?;
                self.here(frame, *line);
                self.binary(host, *op, &left, &right)
            }
            Expr::Concat(parts, line) => {
                let mut out = String::new();
                for part in parts {
                    let value = self.eval(host, frame, part)?;
                    self.here(frame, *line);
                    match &value {
                        Value::Str(s) => out.push_str(s),
                        Value::Int(_) | Value::Num(_) => out.push_str(&self.display(&value)),
                        other => {
                            return self.error(format!(
                                "attempt to concatenate a {} value",
                                other.type_name()
                            ));
                        }
                    }
                    if out.len() as u64 > self.limits.memory {
                        return self.over_limit("needs too much memory");
                    }
                }
                self.string(out)
            }
            Expr::Table(entries, line) => {
                let id = self.new_table()?;
                let mut position = 0;
                for (i, (key, value)) in entries.iter().enumerate() {
                    if let Some(key) = key {
                        let key = self.eval(host, frame, key)?;
                        let value = self.eval(host, frame, value)?;
                        self.here(frame, *line);
                        self.table_set(id, key, value)?;
                        continue;
                    }
                    let last = i + 1 == entries.len();
                    let values = match value {
                        Expr::Call(call) if last => self.eval_call(host, frame, call)?,
                        Expr::VarArgs if last => frame.varargs.clone(),
                        _ => vec![self.eval(host, frame, value)?],
                    };
                    for value in values {
                        position += 1;
                        self.table_set(id, Value::Int(position), value)?;
                    }
                }
                Ok(Value::Table(id))
            }
            _ => self.error("unexpected expression"),
        }
    }

    fn unary(&mut self, op: UnOp, value: &Value) -> Res<Value> {
        Ok(match (op, value) {
            (UnOp::Not, value) => Value::Bool(!value.truthy()),
            (UnOp::Neg, Value::Int(i)) => Value::Int(i.wrapping_neg()),
            (UnOp::Neg, value) => match arithmetic(value) {
                Some(Value::Int(i)) => Value::Int(i.wrapping_neg()),
                Some(Value::Num(n)) => Value::Num(-n),
                _ => return self.error(format!("attempt to negate a {} value", value.type_name())),
            },
            (UnOp::Len, Value::Str(s)) => Value::Int(s.len() as i64),
            (UnOp::Len, Value::Table(t)) => Value::Int(self.tables[*t as usize].len()),
            (UnOp::Len, value) => {
                return self.error(format!(
                    "attempt to get the length of a {} value",
                    value.type_name()
                ));
            }
            (UnOp::BitNot, value) => match value.as_int() {
                Some(i) => Value::Int(!i),
                None => return self.error("a whole number is needed for '~'"),
            },
        })
    }

    fn binary(&mut self, host: &mut dyn Host, op: BinOp, a: &Value, b: &Value) -> Res<Value> {
        match op {
            BinOp::Eq => return Ok(Value::Bool(a.equals(b))),
            BinOp::Ne => return Ok(Value::Bool(!a.equals(b))),
            BinOp::Lt => return Ok(Value::Bool(self.less(host, a, b)?)),
            BinOp::Gt => return Ok(Value::Bool(self.less(host, b, a)?)),
            BinOp::Le | BinOp::Ge => {
                let (a, b) = if op == BinOp::Le { (a, b) } else { (b, a) };
                // Not simply "not b < a": that is wrong for NaN.
                return Ok(Value::Bool(match (float(a), float(b)) {
                    (Some(a), Some(b)) => a <= b,
                    _ => !self.less(host, b, a)?,
                }));
            }
            _ => {}
        }
        if matches!(a, Value::Host(_)) || matches!(b, Value::Host(_)) {
            if op != BinOp::Add {
                return self.error("attempt to calculate with an object");
            }
            return match host.add(self, a, b) {
                Ok(value) => Ok(value),
                Err(e) => self.error(e),
            };
        }
        let (Some(x), Some(y)) = (arithmetic(a), arithmetic(b)) else {
            let bad = if arithmetic(a).is_none() { a } else { b };
            return self.error(format!(
                "attempt to calculate with a {} value",
                bad.type_name()
            ));
        };
        if let (Value::Int(x), Value::Int(y)) = (&x, &y) {
            let (x, y) = (*x, *y);
            let zero = y == 0 && matches!(op, BinOp::IDiv | BinOp::Mod);
            if zero {
                return self.error("attempt to divide by zero");
            }
            let whole = match op {
                BinOp::Add => Some(x.wrapping_add(y)),
                BinOp::Sub => Some(x.wrapping_sub(y)),
                BinOp::Mul => Some(x.wrapping_mul(y)),
                // Rounded down, not towards zero.
                BinOp::IDiv => {
                    let q = x.wrapping_div(y);
                    let inexact = x.wrapping_rem(y) != 0;
                    Some(if inexact && (x < 0) != (y < 0) {
                        q - 1
                    } else {
                        q
                    })
                }
                BinOp::Mod => {
                    let r = x.wrapping_rem(y);
                    Some(if r != 0 && (r < 0) != (y < 0) {
                        r + y
                    } else {
                        r
                    })
                }
                _ => None,
            };
            if let Some(whole) = whole {
                return Ok(Value::Int(whole));
            }
        }
        if matches!(
            op,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
        ) {
            let (Some(x), Some(y)) = (x.as_int(), y.as_int()) else {
                return self.error("bit operations need whole numbers");
            };
            let shift = |x: i64, by: i64| match by {
                0..=63 => ((x as u64) << by) as i64,
                -63..=-1 => ((x as u64) >> -by) as i64,
                _ => 0,
            };
            return Ok(Value::Int(match op {
                BinOp::BitAnd => x & y,
                BinOp::BitOr => x | y,
                BinOp::BitXor => x ^ y,
                BinOp::Shl => shift(x, y),
                _ => shift(x, y.checked_neg().unwrap_or(64)),
            }));
        }
        let (x, y) = (float(&x).unwrap_or_default(), float(&y).unwrap_or_default());
        Ok(Value::Num(match op {
            BinOp::Add => x + y,
            BinOp::Sub => x - y,
            BinOp::Mul => x * y,
            BinOp::Div => x / y,
            BinOp::IDiv => (x / y).floor(),
            BinOp::Mod => {
                let r = x % y;
                if r != 0.0 && (r < 0.0) != (y < 0.0) {
                    r + y
                } else {
                    r
                }
            }
            _ => x.powf(y),
        }))
    }

    fn less(&mut self, host: &mut dyn Host, a: &Value, b: &Value) -> Res<bool> {
        match (a, b) {
            (Value::Int(a), Value::Int(b)) => Ok(a < b),
            (Value::Str(a), Value::Str(b)) => Ok(a < b),
            (Value::Host(_), _) | (_, Value::Host(_)) => match host.less(self, a, b) {
                Ok(less) => Ok(less),
                Err(e) => self.error(e),
            },
            _ => match (float(a), float(b)) {
                (Some(a), Some(b)) => Ok(a < b),
                _ => self.error(format!(
                    "attempt to compare a {} with a {} value",
                    a.type_name(),
                    b.type_name()
                )),
            },
        }
    }

    /// As `tostring` writes it.
    pub fn display(&self, value: &Value) -> String {
        match value {
            Value::Nil => "nil".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Num(n) if n.is_nan() => "nan".into(),
            Value::Num(n) if n.is_infinite() => if *n > 0.0 { "inf" } else { "-inf" }.into(),
            Value::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{n:.1}"),
            Value::Num(n) => n.to_string(),
            Value::Str(s) => s.to_string(),
            Value::Table(i) | Value::Func(i) | Value::Host(i) => {
                format!("{}: {i:08x}", value.type_name())
            }
            Value::Native(i) => format!("function: builtin {i}"),
        }
    }
}

fn name_of(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Global(name) => Some(name),
        Expr::Index(sides, _) => match &sides.1 {
            Expr::Str(name) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

fn float(value: &Value) -> Option<f64> {
    match value {
        Value::Int(i) => Some(*i as f64),
        Value::Num(n) => Some(*n),
        _ => None,
    }
}

/// A number, or a string that looks like one.
fn arithmetic(value: &Value) -> Option<Value> {
    match value {
        Value::Int(_) | Value::Num(_) => Some(value.clone()),
        Value::Str(s) => to_number(s),
        _ => None,
    }
}

fn to_number(text: &str) -> Option<Value> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    Some(match number(digits)? {
        Number::Int(i) if negative => Value::Int(i.wrapping_neg()),
        Number::Int(i) => Value::Int(i),
        Number::Num(n) if negative => Value::Num(-n),
        Number::Num(n) => Value::Num(n),
    })
}
