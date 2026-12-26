// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the instructions.

use crate::compile::{ALL, One, Op, Proto, Two, Up, compile};
use crate::library::{self, Fun};
use crate::value::{Arena, Object, Ref, Table, Text, Value, num, whole};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::mem::{replace, take};
use std::sync::Arc;

/// Something went wrong, in the script or because of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    /// What `error` was given, mostly a text.
    pub value: Value,
    /// Where it happened, the innermost first.
    pub places: Vec<String>,
}

impl Error {
    pub fn new(text: impl Into<String>) -> Error {
        Error { value: text.into().into(), places: Vec::new() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.value {
            Value::Text(t) => write!(f, "{t}")?,
            v => write!(f, "{v:?}")?,
        }
        self.places.iter().try_for_each(|p| write!(f, "\n  in {p}"))
    }
}

impl std::error::Error for Error {}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The program around the scripts: its functions and objects.
pub trait Host {
    /// A function that was made known with [`Lua::add`]; `n` is its number there.
    fn call(&mut self, lua: &mut Lua, n: u32, args: Args) -> Result<Vec<Value>>;

    /// `object.key`, also for methods.
    fn get(&mut self, lua: &mut Lua, object: Object, key: &Value) -> Result<Value> {
        let _ = lua;
        Err(Error::new(format!("{object:?} has no {key:?}")))
    }

    /// `object.key = value`
    fn set(&mut self, lua: &mut Lua, object: Object, key: &Value, value: Value) -> Result<()> {
        let _ = (lua, value);
        Err(Error::new(format!("{object:?} has no {key:?}")))
    }

    fn name(&mut self, object: Object) -> String {
        format!("{object:?}")
    }

    fn print(&mut self, line: &str) {
        let _ = line;
    }

    /// For `math.random`: any number, the same on every machine.
    fn random(&mut self) -> u32 {
        0
    }
}

/// For scripts that only calculate.
pub struct Nobody;

impl Host for Nobody {
    fn call(&mut self, _: &mut Lua, n: u32, _: Args) -> Result<Vec<Value>> {
        Err(Error::new(format!("no function {n}")))
    }
}

/// What a function was called with.
#[derive(Clone, Debug, Default)]
pub struct Args(pub Vec<Value>);

impl Args {
    /// From 0; nil if there are fewer.
    pub fn get(&self, i: usize) -> &Value {
        self.0.get(i).unwrap_or(&Value::Nil)
    }

    fn wrong<T>(&self, i: usize, wanted: &str) -> Result<T> {
        let kind = if i < self.0.len() { self.0[i].kind() } else { "nothing" };
        Err(Error::new(format!("bad argument #{} ({wanted} expected, got {kind})", i + 1)))
    }

    pub fn text(&self, i: usize) -> Result<Text> {
        match self.get(i) {
            Value::Text(t) => Ok(t.clone()),
            v @ (Value::Int(_) | Value::Num(_)) => Ok(library::written(v).as_str().into()),
            _ => self.wrong(i, "string"),
        }
    }

    pub fn integer(&self, i: usize) -> Result<i64> {
        self.get(i).integer().map_or_else(|| self.wrong(i, "whole number"), Ok)
    }

    pub fn number(&self, i: usize) -> Result<f64> {
        self.get(i).number().map_or_else(|| self.wrong(i, "number"), Ok)
    }

    pub fn table(&self, i: usize) -> Result<Ref> {
        if let Value::Table(t) = self.get(i) { Ok(*t) } else { self.wrong(i, "table") }
    }

    pub fn object(&self, i: usize) -> Result<Object> {
        if let Value::Object(o) = self.get(i) { Ok(*o) } else { self.wrong(i, "object") }
    }

    /// `other` if there is nothing.
    pub fn integer_or(&self, i: usize, other: i64) -> Result<i64> {
        if self.get(i).is_nil() { Ok(other) } else { self.integer(i) }
    }
}

/// A local that functions have captured: still on a stack, or on its own.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "LuaCell")]
pub enum Cell {
    Open(Ref, u32),
    Shut(Value),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "LuaClosure")]
pub(crate) struct Closure {
    proto: Ref,
    ups: Vec<Ref>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "LuaFrame")]
struct Frame {
    closure: Ref,
    pc: u32,
    /// Where its first parameter lies.
    base: u32,
    /// Where the results go, and how many are wanted.
    to: u32,
    want: i32,
    rest: Vec<Value>,
    /// `pcall`: errors end here.
    guards: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LuaStatus")]
pub enum Status {
    /// Not begun, or waiting in `yield`.
    Waiting,
    Running,
    /// Has started another one, which runs now.
    Resuming,
    Over,
}

/// Where what `yield` or `resume` give goes, how many are wanted, and whether
/// `pcall` says first that it went well.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename = "LuaWait")]
struct Wait {
    to: u32,
    want: i32,
    guarded: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "LuaThread")]
pub(crate) struct Thread {
    pub status: Status,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    /// Captured locals that are still on the stack, the highest last.
    open: Vec<(u32, Ref)>,
    waits: Option<Wait>,
}

impl Thread {
    fn new(stack: Vec<Value>) -> Thread {
        Thread { status: Status::Waiting, stack, frames: Vec::new(), open: Vec::new(), waits: None }
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().unwrap_or_default()
    }

    /// `want` values on the stack, or all of them.
    fn give(&mut self, mut values: Vec<Value>, want: i32) {
        if want >= 0 {
            values.resize(want as usize, Value::Nil);
        }
        self.stack.append(&mut values);
    }

    fn give_waiting(&mut self, mut values: Vec<Value>) {
        if let Some(w) = self.waits.take() {
            if w.guarded {
                values.insert(0, true.into());
            }
            self.stack.truncate(w.to as usize);
            self.give(values, w.want);
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename = "LuaHeap")]
struct Heap {
    tables: Arena<Table>,
    closures: Arena<Closure>,
    cells: Arena<Cell>,
    threads: Arena<Thread>,
    /// What the program around the scripts keeps.
    kept: Arena<Value>,
}

/// All scripts with everything they have made, to be saved and loaded as it
/// is. A clone is a copy of all of that.
#[derive(Clone, Serialize, Deserialize)]
pub struct Lua {
    heap: Heap,
    /// Every function that was ever compiled.
    protos: Vec<Arc<Proto>>,
    /// The numbers of the functions in each of them.
    inner: Vec<Vec<Ref>>,
    /// By name: a number for the text and its function.
    scripts: BTreeMap<String, (u64, Ref)>,
    pub globals: Ref,
    /// Methods of strings.
    texts: Ref,
    /// Names of the functions of the library and of the host, whose have a
    /// number as well.
    natives: Vec<(String, Option<u32>)>,
    /// How much was made since the last [`Lua::clean`].
    made: u64,
    /// Instructions of one call from outside before it counts as hanging.
    pub patience: u64,
    /// The threads that wait for the one that runs, and it as the last one.
    #[serde(skip)]
    active: Vec<Ref>,
    #[serde(skip)]
    steps: u64,
    #[serde(skip)]
    nested: u32,
    #[serde(skip)]
    known: Vec<Option<Fun>>,
    #[serde(skip)]
    limits: Limits,
    /// What a function of the host has asked for with [`Lua::wait`].
    #[serde(skip)]
    asked: Option<Vec<Value>>,
}

/// What [`Lua::go_on`] keeps to. All 0: nothing.
#[derive(Clone, Copy, Debug, Default)]
struct Limits {
    /// The thread that runs may be left in the middle.
    pauses: bool,
    pause_at: u64,
    /// The next look at all of this: the lesser of `pause_at` and `patience`.
    look_at: u64,
    /// Bytes; 0: no limit.
    most: u64,
    memory: Memory,
}

/// About how many bytes a script has. It is counted the same way on every machine, also after
/// loading, so whoever saves a [`Lua`] with a limit saves this beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LuaMemory")]
pub struct Memory {
    /// When it was cleaned the last time.
    pub held: u64,
    /// Made since then, also what is forgotten already.
    pub made: u64,
}

impl Memory {
    /// It may be worth looking for what nobody needs any more.
    fn is_dirty(self) -> bool {
        self.made > (self.held / 2).max(1 << 18)
    }
}

/// Bytes that count for a table, a function, a captured local or a pair in a table.
const THING: u64 = 64;
pub(crate) const PAIR: u64 = 48;
/// And for a thread, which has stacks.
const THREAD: u64 = 512;

const MOST_FRAMES: usize = 200;
const MOST_VALUES: usize = 200_000;
const MOST_NESTED: u32 = 40;

/// How far a thread has come in the steps it was given.
#[derive(Clone, Debug, PartialEq)]
pub enum Went {
    /// It waits in `yield`, or a function of the host has called [`Lua::wait`].
    Waits(Vec<Value>),
    Over(Vec<Value>),
    /// Its steps are used up, or there is something to clean. It goes on where it was.
    Paused,
}

/// How far a thread has come.
#[derive(Clone, Debug, PartialEq)]
pub enum Resumed {
    /// It waits in `yield` with these values.
    Waits(Vec<Value>),
    Over(Vec<Value>),
}

/// Why [`Lua::run`] is back.
enum Stopped {
    Done,
    Waits(Vec<Value>),
    Paused,
}

/// What a call has done.
enum Called {
    /// The results are there, or its frame is.
    Done,
    /// This thread waits now, see `Thread::waits`.
    Yield(Vec<Value>),
    Resume(Ref, Vec<Value>),
    /// Here, before the next instruction.
    Pause,
}

impl Default for Lua {
    fn default() -> Self {
        Self::new()
    }
}

impl Lua {
    /// With Lua's library, except for what would differ between machines
    /// (files, the time).
    pub fn new() -> Lua {
        let mut heap = Heap::default();
        let (globals, texts) = (heap.tables.add(Table::default()), heap.tables.add(Table::default()));
        let mut lua = Lua {
            heap,
            protos: Vec::new(),
            inner: Vec::new(),
            scripts: BTreeMap::new(),
            globals,
            texts,
            natives: Vec::new(),
            made: 0,
            patience: 200_000_000,
            active: Vec::new(),
            steps: 0,
            nested: 0,
            known: Vec::new(),
            limits: Limits::default(),
            asked: None,
        };
        library::open(&mut lua, texts);
        lua
    }

    pub fn table(&self, r: Ref) -> &Table {
        self.heap.tables.get(r)
    }

    pub fn table_mut(&mut self, r: Ref) -> &mut Table {
        self.heap.tables.get_mut(r)
    }

    pub fn add_table(&mut self, t: impl Into<Table>) -> Value {
        self.made += 1;
        let t = t.into();
        self.limits.memory.made += THING + t.size() * PAIR;
        Value::Table(self.heap.tables.add(t))
    }

    pub fn global(&self, name: &str) -> Value {
        self.table(self.globals).field(name)
    }

    pub fn set_global(&mut self, name: &str, v: Value) {
        self.table_mut(self.globals).set(name.into(), v);
    }

    /// [`Lua::clean`] leaves it alone until [`Lua::let_go`], and it is saved.
    pub fn keep(&mut self, v: Value) -> Ref {
        self.heap.kept.add(v)
    }

    pub fn kept(&self, r: Ref) -> &Value {
        self.heap.kept.get(r)
    }

    pub fn let_go(&mut self, r: Ref) -> Value {
        self.heap.kept.take(r)
    }

    /// A function of the host. In savegames it is known by its name; its
    /// number can change, see [`Lua::renumber`].
    pub fn add(&mut self, name: &str, number: u32) -> Value {
        let there = self.natives.iter().position(|x| x.0 == name && x.1.is_some());
        let i = there.unwrap_or_else(|| {
            self.natives.push((name.to_owned(), None));
            self.natives.len() - 1
        });
        self.natives[i].1 = Some(number);
        Value::Native(i as Ref)
    }

    /// One of the library.
    pub(crate) fn add_own(&mut self, name: &str) -> Value {
        self.natives.push((name.to_owned(), None));
        Value::Native(self.natives.len() as Ref - 1)
    }

    /// The one of the library with that name.
    pub(crate) fn own(&self, name: &str) -> Value {
        let i = self.natives.iter().position(|x| x.0 == name && x.1.is_none());
        i.map_or(Value::Nil, |i| Value::Native(i as Ref))
    }

    /// After loading: the numbers that the host's functions have now. Answers
    /// with the names of those that are gone.
    pub fn renumber(&mut self, number: impl Fn(&str) -> Option<u32>) -> Vec<String> {
        let mut gone = Vec::new();
        for (name, n) in self.natives.iter_mut() {
            if let Some(n) = n {
                match number(name) {
                    Some(new) => *n = new,
                    None => gone.push(name.clone()),
                }
            }
        }
        gone
    }

    /// A script as a function. `name` is what errors say.
    pub fn compile(&mut self, name: &str, source: &[u8]) -> Result<Value> {
        // (FNV)
        let hash = source.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
        let proto = match self.scripts.get(name) {
            Some((h, p)) if *h == hash => *p,
            _ => {
                let p = compile(name, source).map_err(Error::new)?;
                let p = self.add_proto(p);
                self.scripts.insert(name.to_owned(), (hash, p));
                p
            }
        };
        self.made += 1;
        Ok(Value::Function(self.heap.closures.add(Closure { proto, ups: Vec::new() })))
    }

    fn add_proto(&mut self, mut p: Proto) -> Ref {
        let inner = take(&mut p.inner);
        let at = self.protos.len();
        self.protos.push(Arc::new(p));
        self.inner.push(Vec::new());
        self.inner[at] = inner.into_iter().map(|p| self.add_proto(p)).collect();
        at as Ref
    }

    /// Something that can wait in `yield`, for [`Lua::resume`].
    pub fn thread(&mut self, function: Value) -> Ref {
        self.made += 1;
        self.limits.memory.made += THREAD;
        self.heap.threads.add(Thread::new(vec![function]))
    }

    pub fn status(&self, thread: Ref) -> Status {
        self.heap.threads.get(thread).status
    }

    /// The thread that runs, if one does.
    pub fn running(&self) -> Option<Ref> {
        self.active.last().copied()
    }

    /// Whether `yield` would be possible.
    pub(crate) fn can_yield(&self) -> bool {
        self.nested == 0
    }

    /// Runs a script or a function to its end. It cannot wait in `yield`.
    pub fn call(&mut self, host: &mut dyn Host, function: Value, args: Vec<Value>) -> Result<Vec<Value>> {
        let Some(mut me) = self.running() else {
            let t = self.thread(function);
            return match self.resume(host, t, args)? {
                Resumed::Over(values) => Ok(values),
                Resumed::Waits(_) => {
                    *self.heap.threads.get_mut(t) = Thread { status: Status::Over, ..Thread::new(Vec::new()) };
                    Err(Error::new("yield is not possible here"))
                }
            };
        };
        // from a function of the library or the host
        if self.nested >= MOST_NESTED {
            return Err(Error::new("functions call each other without end"));
        }
        self.nested += 1;
        let mut t = self.lift(me);
        let (at, floor) = (t.stack.len(), t.frames.len());
        t.stack.push(function);
        t.stack.extend(args);
        let first = self.begin(host, &mut t, me, at as u32, ALL);
        let done = self.run(host, &mut t, &mut me, floor, first);
        self.nested -= 1;
        if done.is_err() {
            self.shut(&mut t, at as u32);
            t.frames.truncate(floor);
        }
        let out = t.stack.split_off(at.min(t.stack.len()));
        self.put_back(me, t);
        done.map(|_| out)
    }

    /// Lets a thread go on until it waits or ends. `args`: what its function
    /// gets, or what `yield` gives.
    pub fn resume(&mut self, host: &mut dyn Host, thread: Ref, args: Vec<Value>) -> Result<Resumed> {
        (self.limits.pauses, self.limits.pause_at) = (false, u64::MAX);
        match self.run_on(host, thread, args)? {
            Went::Waits(values) => Ok(Resumed::Waits(values)),
            Went::Over(values) => Ok(Resumed::Over(values)),
            Went::Paused => Err(Error::new("a pause nobody asked for")),
        }
    }

    /// The same for about `steps` instructions: then it pauses, and goes on where it was the next
    /// time (`args` count for nothing then). It also pauses when there may be something to clean,
    /// see [`Lua::tidy`]; whoever calls again at once has lost nothing. Inside a function of the
    /// library that calls back, like `table.sort`, it does not pause.
    pub fn go_on(&mut self, host: &mut dyn Host, thread: Ref, args: Vec<Value>, steps: u64) -> Result<Went> {
        (self.limits.pauses, self.limits.pause_at) = (true, steps);
        let went = self.run_on(host, thread, args);
        self.limits.pauses = false;
        went
    }

    /// Where a thread is that waits or was paused, the innermost first, as in [`Error::places`].
    pub fn places(&self, thread: Ref) -> Vec<String> {
        let mut e = Error::new("");
        self.place(self.heap.threads.get(thread), 0, &mut e);
        e.places
    }

    /// Instructions of the last [`Lua::go_on`] or [`Lua::resume`].
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// For functions of the host: it was as much work as so many instructions.
    pub fn charge(&mut self, steps: u64) {
        self.steps = self.steps.saturating_add(steps);
    }

    /// For functions of the host that let the script wait: as if it had called `yield` with these
    /// values. What the function itself returns is lost, what [`Lua::go_on`] is given next comes
    /// in its place.
    pub fn wait(&mut self, values: Vec<Value>) {
        self.asked = Some(values);
    }

    fn run_on(&mut self, host: &mut dyn Host, thread: Ref, args: Vec<Value>) -> Result<Went> {
        if !self.active.is_empty() {
            return Err(Error::new("a script is running already"));
        }
        if self.status(thread) != Status::Waiting {
            return Err(Error::new("this coroutine is over"));
        }
        (self.steps, self.nested, self.asked) = (0, 0, None);
        self.limits.look_at = self.limits.pause_at.min(self.patience);
        let mut me = thread;
        let mut t = self.lift(me);
        self.active.push(me);
        let first = self.enter(host, &mut t, me, args);
        let done = self.run(host, &mut t, &mut me, 0, first);
        self.active.clear();
        let out = match done {
            Ok(Stopped::Waits(values)) => {
                t.status = Status::Waiting;
                Ok(Went::Waits(values))
            }
            Ok(Stopped::Paused) => {
                t.status = Status::Waiting;
                Ok(Went::Paused)
            }
            Ok(Stopped::Done) => Ok(Went::Over(self.end(&mut t))),
            Err(e) => {
                self.end(&mut t);
                Err(e)
            }
        };
        self.put_back(me, t);
        out
    }

    /// The thread that runs is taken out of the heap meanwhile.
    fn lift(&mut self, r: Ref) -> Thread {
        replace(self.heap.threads.get_mut(r), Thread { status: Status::Running, ..Thread::new(Vec::new()) })
    }

    fn put_back(&mut self, r: Ref, t: Thread) {
        *self.heap.threads.get_mut(r) = t;
    }

    /// It is over; what it has left.
    fn end(&mut self, t: &mut Thread) -> Vec<Value> {
        self.shut(t, 0);
        (t.status, t.frames, t.waits) = (Status::Over, Vec::new(), None);
        take(&mut t.stack)
    }

    /// A waiting thread goes on.
    fn enter(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref, args: Vec<Value>) -> Result<Called> {
        t.status = Status::Running;
        if t.waits.is_some() {
            t.give_waiting(args);
            return Ok(Called::Done);
        }
        // (it was paused)
        if !t.frames.is_empty() {
            return Ok(Called::Done);
        }
        t.stack.extend(args);
        self.begin(host, t, me, 0, ALL)
    }

    /// The one that has started this one goes on with `values`.
    fn leave(&mut self, t: &mut Thread, me: &mut Ref, fine: bool, mut values: Vec<Value>) {
        values.insert(0, fine.into());
        self.active.pop();
        let before = self.running().expect("somebody has started this thread");
        let new = self.lift(before);
        self.put_back(*me, replace(t, new));
        *me = before;
        t.status = Status::Running;
        t.give_waiting(values);
    }

    /// Until there are only `floor` frames, or a thread waits: then with what
    /// it gives. The thread at the end is the one from the beginning.
    fn run(&mut self, host: &mut dyn Host, t: &mut Thread, me: &mut Ref, floor: usize, first: Result<Called>) -> Result<Stopped> {
        let threads = self.active.len();
        let mut last = first;
        loop {
            let own = self.active.len() == threads;
            last = match last {
                Ok(Called::Done) if own && t.frames.len() == floor => return Ok(Stopped::Done),
                Ok(Called::Done) if t.frames.is_empty() => {
                    let values = self.end(t);
                    self.leave(t, me, true, values);
                    Ok(Called::Done)
                }
                Ok(Called::Done) => self.step(host, t, *me),
                Ok(Called::Yield(_)) if own && self.nested > 0 => Err(Error::new("yield is not possible here")),
                Ok(Called::Yield(values)) if own => return Ok(Stopped::Waits(values)),
                // (only outside of everything)
                Ok(Called::Pause) => return Ok(Stopped::Paused),
                Ok(Called::Yield(values)) => {
                    t.status = Status::Waiting;
                    self.leave(t, me, true, values);
                    Ok(Called::Done)
                }
                Ok(Called::Resume(other, args)) => {
                    t.status = Status::Resuming;
                    let new = self.lift(other);
                    self.put_back(*me, replace(t, new));
                    *me = other;
                    self.active.push(other);
                    self.enter(host, t, other, args)
                }
                Err(mut e) => {
                    t.waits = None;
                    let bottom = if own { floor } else { 0 };
                    self.place(t, bottom, &mut e);
                    let guard = t.frames[bottom..].iter().rposition(|f| f.guards);
                    if let Some(n) = guard {
                        let (to, want) = (t.frames[bottom + n].to, t.frames[bottom + n].want);
                        self.shut(t, to);
                        t.frames.truncate(bottom + n);
                        t.stack.truncate(to as usize);
                        t.give(vec![false.into(), e.value], want);
                    } else if own {
                        return Err(e);
                    } else {
                        self.end(t);
                        self.leave(t, me, false, vec![e.value]);
                    }
                    Ok(Called::Done)
                }
            };
        }
    }

    /// Where the error was, for whoever reads it.
    fn place(&self, t: &Thread, bottom: usize, e: &mut Error) {
        for f in t.frames[bottom..].iter().rev() {
            if e.places.len() >= 12 {
                break;
            }
            let p = &self.protos[self.heap.closures.get(f.closure).proto as usize];
            let line = p.lines.get((f.pc as usize).saturating_sub(1)).copied().unwrap_or(0);
            e.places.push(format!("{}, line {line}", p.name));
        }
    }

    /// Captured locals from there on live on without the stack.
    fn shut(&mut self, t: &mut Thread, from: u32) {
        while let Some((at, cell)) = t.open.last().copied()
            && at >= from
        {
            t.open.pop();
            *self.heap.cells.get_mut(cell) = Cell::Shut(t.stack.get(at as usize).cloned().unwrap_or_default());
        }
    }

    /// Calls what lies at `at` with everything above it.
    fn begin(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref, at: u32, want: i32) -> Result<Called> {
        for _ in 0..5 {
            match &t.stack[at as usize] {
                Value::Function(r) => {
                    let closure = *r;
                    let p = &self.protos[self.heap.closures.get(closure).proto as usize];
                    if t.frames.len() >= MOST_FRAMES || t.stack.len() > MOST_VALUES {
                        return Err(Error::new("functions call each other without end"));
                    }
                    let (base, params) = (at + 1, p.params as usize);
                    let end = base as usize + params;
                    let mut rest = if t.stack.len() > end { t.stack.split_off(end) } else { Vec::new() };
                    t.stack.resize(end, Value::Nil);
                    if !p.rest {
                        rest = Vec::new();
                    }
                    t.frames.push(Frame { closure, pc: 0, base, to: at, want, rest, guards: false });
                    return Ok(Called::Done);
                }
                Value::Native(n) => {
                    let n = *n;
                    let args = t.stack.split_off(at as usize + 1);
                    t.stack.pop();
                    return self.native(host, t, me, n, args, want);
                }
                v => {
                    let f = self.meta(v, "__call");
                    if f.is_nil() {
                        return Err(Error::new(format!("a {} is called, which is no function", v.kind())));
                    }
                    t.stack.insert(at as usize, f);
                }
            }
        }
        Err(Error::new("__call leads nowhere"))
    }

    fn native(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref, n: Ref, mut args: Vec<Value>, want: i32) -> Result<Called> {
        let n = n as usize;
        if let Some(number) = self.natives[n].1 {
            let out = self.outside(t, me, |lua| host.call(lua, number, Args(args)));
            if let Some(values) = self.asked.take().filter(|_| out.is_ok()) {
                if self.nested > 0 || self.active.len() > 1 {
                    return Err(Error::new("one cannot wait inside this function"));
                }
                t.waits = Some(Wait { to: t.stack.len() as u32, want, guarded: false });
                return Ok(Called::Yield(values));
            }
            let out = out?;
            self.count_texts(&out);
            t.give(out, want);
            return Ok(Called::Done);
        }
        self.known.resize(self.natives.len(), None);
        let fun = match self.known[n] {
            Some(f) => f,
            None => {
                let name = &self.natives[n].0;
                let f = library::find(name).ok_or_else(|| Error::new(format!("there is no {name} here")))?;
                self.known[n] = Some(f);
                f
            }
        };
        let to = t.stack.len() as u32;
        let first = |args: &mut Vec<Value>| if args.is_empty() { Value::Nil } else { args.remove(0) };
        match fun {
            Fun::Plain(f) => {
                let out = self.outside(t, me, |lua| f(lua, host, Args(args)))?;
                self.count_texts(&out);
                t.give(out, want);
                Ok(Called::Done)
            }
            Fun::Guarded => {
                let frames = t.frames.len();
                if args.is_empty() {
                    args.push(Value::Nil);
                }
                t.stack.extend(args);
                match self.begin(host, t, me, to, want) {
                    Ok(Called::Done) if t.frames.len() > frames => {
                        t.frames[frames].guards = true;
                        Ok(Called::Done)
                    }
                    Ok(Called::Done) => {
                        t.stack.insert(to as usize, true.into());
                        if want >= 0 {
                            t.stack.truncate(to as usize + want as usize);
                        }
                        Ok(Called::Done)
                    }
                    Ok(other) => {
                        if let Some(w) = &mut t.waits {
                            w.guarded = true;
                        }
                        Ok(other)
                    }
                    Err(e) => {
                        t.stack.truncate(to as usize);
                        t.give(vec![false.into(), e.value], want);
                        Ok(Called::Done)
                    }
                }
            }
            Fun::Yield => {
                t.waits = Some(Wait { to, want, guarded: false });
                Ok(Called::Yield(args))
            }
            Fun::Resume => {
                let Value::Thread(other) = first(&mut args) else { return Err(Error::new("resume needs a coroutine")) };
                let why = match self.status(other) {
                    Status::Waiting if self.active.len() < MOST_NESTED as usize => {
                        t.waits = Some(Wait { to, want, guarded: false });
                        return Ok(Called::Resume(other, args));
                    }
                    Status::Waiting => "too many coroutines inside each other",
                    Status::Over => "cannot resume dead coroutine",
                    _ => "cannot resume non-suspended coroutine",
                };
                t.give(vec![false.into(), why.into()], want);
                Ok(Called::Done)
            }
        }
    }

    /// While something else than the interpreter works, the thread lies in
    /// the heap.
    fn outside<T>(&mut self, t: &mut Thread, me: Ref, f: impl FnOnce(&mut Lua) -> T) -> T {
        let lifted = replace(t, Thread::new(Vec::new()));
        self.put_back(me, lifted);
        let out = f(self);
        *t = self.lift(me);
        out
    }

    fn cell(&self, t: &Thread, me: Ref, cell: Ref) -> Value {
        match self.heap.cells.get(cell) {
            Cell::Shut(v) => v.clone(),
            Cell::Open(r, at) if *r == me => t.stack[*at as usize].clone(),
            Cell::Open(r, at) => self.heap.threads.get(*r).stack[*at as usize].clone(),
        }
    }

    fn set_cell(&mut self, t: &mut Thread, me: Ref, cell: Ref, v: Value) {
        match self.heap.cells.get_mut(cell) {
            Cell::Shut(old) => *old = v,
            Cell::Open(r, at) if *r == me => t.stack[*at as usize] = v,
            Cell::Open(r, at) => {
                let (r, at) = (*r, *at as usize);
                self.heap.threads.get_mut(r).stack[at] = v;
            }
        }
    }

    /// The instructions of the uppermost frame, until it calls something
    /// written in Lua, waits or is over.
    fn step(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref) -> Result<Called> {
        let top = t.frames.len() - 1;
        let Frame { closure, base, mut pc, .. } = t.frames[top];
        let proto = self.heap.closures.get(closure).proto;
        let p = self.protos[proto as usize].clone();
        let at = |n: u32| (base + n) as usize;
        let constant = |n: u32| &p.consts[n as usize];
        loop {
            self.steps += 1;
            if self.steps > self.limits.look_at && self.look()? {
                return Ok(Called::Pause);
            }
            let op = p.ops[pc as usize];
            pc += 1;
            t.frames[top].pc = pc;
            match op {
                Op::Const(c) => t.stack.push(constant(c).clone()),
                Op::Nil => t.stack.push(Value::Nil),
                Op::True => t.stack.push(true.into()),
                Op::False => t.stack.push(false.into()),
                Op::Local(n) => t.stack.push(t.stack[at(n)].clone()),
                Op::SetLocal(n) => t.stack[at(n)] = t.pop(),
                Op::Up(n) => {
                    let cell = self.heap.closures.get(closure).ups[n as usize];
                    t.stack.push(self.cell(t, me, cell));
                }
                Op::SetUp(n) => {
                    let (cell, v) = (self.heap.closures.get(closure).ups[n as usize], t.pop());
                    self.set_cell(t, me, cell, v);
                }
                Op::Global(name) => {
                    let v = self.read(host, t, me, &Value::Table(self.globals), constant(name))?;
                    t.stack.push(v);
                }
                Op::SetGlobal(name) => {
                    let v = t.pop();
                    self.write(host, t, me, &Value::Table(self.globals), constant(name), v)?;
                }
                Op::Field(name) => {
                    let of = t.pop();
                    let v = self.read(host, t, me, &of, constant(name))?;
                    t.stack.push(v);
                }
                Op::SetField { at: a, name } => {
                    let (v, of) = (t.pop(), t.stack[at(a)].clone());
                    self.write(host, t, me, &of, constant(name), v)?;
                }
                Op::Index => {
                    let (key, of) = (t.pop(), t.pop());
                    let v = self.read(host, t, me, &of, &key)?;
                    t.stack.push(v);
                }
                Op::SetIndex { at: a, key } => {
                    let (v, of, key) = (t.pop(), t.stack[at(a)].clone(), t.stack[at(key)].clone());
                    self.write(host, t, me, &of, &key, v)?;
                }
                Op::Method(name) => {
                    let of = t.pop();
                    let v = self.read(host, t, me, &of, constant(name))?;
                    t.stack.extend([v, of]);
                }
                Op::Call { at: a, want } => match self.begin(host, t, me, base + a, want)? {
                    Called::Done if t.frames.len() == top + 1 => {}
                    other => return Ok(other),
                },
                Op::Return(from) => {
                    self.shut(t, base);
                    let mut values = t.stack.split_off(at(from).min(t.stack.len()));
                    if let Some(f) = t.frames.pop() {
                        t.stack.truncate(f.to as usize);
                        if f.guards {
                            values.insert(0, true.into());
                        }
                        t.give(values, f.want);
                    }
                    return Ok(Called::Done);
                }
                Op::Rest(want) => {
                    let rest = t.frames[top].rest.clone();
                    self.steps += rest.len() as u64;
                    t.give(rest, want);
                }
                Op::Table => {
                    let v = self.add_table(Table::default());
                    t.stack.push(v);
                }
                Op::Append { at: a, above, first } => {
                    let values = t.stack.split_off(at(above));
                    if let Value::Table(r) = t.stack[at(a)] {
                        self.limits.memory.made += values.len() as u64 * PAIR;
                        let table = self.heap.tables.get_mut(r);
                        for (i, v) in (i64::from(first)..).zip(values) {
                            table.set(Value::Int(i), v);
                        }
                    }
                }
                Op::Two(op) => {
                    let (b, a) = (t.pop(), t.pop());
                    let v = match calculate(op, &a, &b) {
                        Some(v) => v?,
                        None => self.two(host, t, me, op, a, b)?,
                    };
                    if let Value::Text(s) = &v {
                        self.steps += s.bytes().len() as u64 / 16;
                        self.count_text(s.bytes().len())?;
                    }
                    t.stack.push(v);
                }
                Op::One(op) => {
                    let v = t.pop();
                    let v = self.one(host, t, me, op, v)?;
                    t.stack.push(v);
                }
                Op::Jump(to) => pc = to,
                Op::Unless(to) => {
                    if !t.pop().truthy() {
                        pc = to;
                    }
                }
                Op::And(to) | Op::Or(to) => {
                    let truthy = t.stack.last().is_some_and(Value::truthy);
                    if truthy == matches!(op, Op::Or(_)) {
                        pc = to;
                    } else {
                        t.pop();
                    }
                }
                Op::Pop(n) => t.stack.truncate(t.stack.len() - n as usize),
                Op::Cut(n) => {
                    self.shut(t, base + n);
                    t.stack.resize(at(n), Value::Nil);
                }
                Op::Closure(n) => {
                    let inner = self.inner[proto as usize][n as usize];
                    let wanted = self.protos[inner as usize].clone();
                    let ups = wanted.ups.iter().map(|u| match u {
                        Up::Outer(i) => self.heap.closures.get(closure).ups[*i as usize],
                        Up::Local(slot) => {
                            let abs = base + slot;
                            match t.open.binary_search_by_key(&abs, |o| o.0) {
                                Ok(i) => t.open[i].1,
                                Err(i) => {
                                    let cell = self.heap.cells.add(Cell::Open(me, abs));
                                    t.open.insert(i, (abs, cell));
                                    cell
                                }
                            }
                        }
                    });
                    let ups: Vec<Ref> = ups.collect();
                    self.made += 1;
                    self.grow(THING + ups.len() as u64 * THING);
                    t.stack.push(Value::Function(self.heap.closures.add(Closure { proto: inner, ups })));
                }
                Op::Count { at: a, end } => match prepare(&mut t.stack[at(a)..])? {
                    Some(v) => t.stack.push(v),
                    None => pc = end,
                },
                Op::CountOn { at: a, back } => {
                    if let Some(v) = count_on(&mut t.stack[at(a)..]) {
                        t.stack.push(v);
                        pc = back;
                    }
                }
                Op::Each { at: a, want } => {
                    let three = t.stack[at(a)..at(a) + 3].to_vec();
                    t.stack.extend(three);
                    match self.begin(host, t, me, base + a + 3, want)? {
                        Called::Done if t.frames.len() == top + 1 => {}
                        other => return Ok(other),
                    }
                }
                Op::EachOn { at: a, end } => {
                    let key = t.stack[at(a) + 3].clone();
                    if key.is_nil() {
                        pc = end;
                    } else {
                        t.stack[at(a) + 2] = key;
                    }
                }
            }
            t.frames[top].pc = pc;
        }
    }

    fn read(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref, of: &Value, key: &Value) -> Result<Value> {
        // (mostly it is simply there)
        if let Value::Table(r) = of {
            let table = self.heap.tables.get(*r);
            let v = table.get(key);
            if !v.is_nil() || table.meta.is_none() {
                return Ok(v);
            }
        }
        self.outside(t, me, |lua| lua.get(host, of, key))
    }

    fn write(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref, of: &Value, key: &Value, v: Value) -> Result<()> {
        if let Value::Table(r) = of {
            let table = self.heap.tables.get_mut(*r);
            if table.meta.is_none() {
                let before = table.size();
                put(table, key, v)?;
                if table.size() > before {
                    self.grow(PAIR);
                }
                return Ok(());
            }
        }
        self.outside(t, me, |lua| lua.set(host, of, key, v))
    }

    /// `of[key]` with everything that goes with it.
    pub fn get(&mut self, host: &mut dyn Host, of: &Value, key: &Value) -> Result<Value> {
        let mut of = of.clone();
        for _ in 0..100 {
            let next = match &of {
                Value::Table(r) => {
                    let v = self.table(*r).get(key);
                    if !v.is_nil() {
                        return Ok(v);
                    }
                    self.meta(&of, "__index")
                }
                Value::Text(_) => Value::Table(self.texts),
                Value::Object(o) => return host.get(self, *o, key),
                _ => return Err(Error::new(format!("{} was asked for {}", none(&of), shown(key)))),
            };
            match next {
                Value::Nil => return Ok(Value::Nil),
                Value::Function(_) | Value::Native(_) => return self.call(host, next, vec![of, key.clone()]).map(first),
                next => of = next,
            }
        }
        Err(Error::new("__index leads nowhere"))
    }

    /// `of[key] = v` with everything that goes with it.
    pub fn set(&mut self, host: &mut dyn Host, of: &Value, key: &Value, v: Value) -> Result<()> {
        let mut of = of.clone();
        for _ in 0..100 {
            let next = match &of {
                Value::Table(r) => {
                    let next = if self.table(*r).get(key).is_nil() { self.meta(&of, "__newindex") } else { Value::Nil };
                    if next.is_nil() {
                        self.grow(PAIR);
                        return put(self.table_mut(*r), key, v);
                    }
                    next
                }
                Value::Object(o) => return host.set(self, *o, key, v),
                _ => return Err(Error::new(format!("{} was given {}", none(&of), shown(key)))),
            };
            match next {
                Value::Function(_) | Value::Native(_) => return self.call(host, next, vec![of, key.clone(), v]).map(drop),
                next => of = next,
            }
        }
        Err(Error::new("__newindex leads nowhere"))
    }

    /// What the metatable says about it.
    pub(crate) fn meta(&self, v: &Value, name: &str) -> Value {
        match v {
            Value::Table(r) => self.table(*r).meta.map_or(Value::Nil, |m| self.table(m).field(name)),
            _ => Value::Nil,
        }
    }

    /// `==`
    pub fn equal(&mut self, host: &mut dyn Host, a: &Value, b: &Value) -> Result<bool> {
        if a == b || !matches!((a, b), (Value::Table(_), Value::Table(_))) {
            return Ok(a == b);
        }
        let mut f = self.meta(a, "__eq");
        if f.is_nil() {
            f = self.meta(b, "__eq");
        }
        Ok(!f.is_nil() && first(self.call(host, f, vec![a.clone(), b.clone()])?).truthy())
    }

    /// `<`
    pub fn less(&mut self, host: &mut dyn Host, a: &Value, b: &Value) -> Result<bool> {
        match calculate(Two::Lt, a, b) {
            Some(v) => v.map(|v| v.truthy()),
            None => self.special(host, Two::Lt, a.clone(), b.clone()).map(|v| v.truthy()),
        }
    }

    /// What is not simply calculated.
    fn two(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref, op: Two, a: Value, b: Value) -> Result<Value> {
        self.steps += 1;
        self.outside(t, me, |lua| lua.special(host, op, a, b))
    }

    fn special(&mut self, host: &mut dyn Host, op: Two, a: Value, b: Value) -> Result<Value> {
        let name = match op {
            Two::Eq | Two::Ne => return Ok((self.equal(host, &a, &b)? == (op == Two::Eq)).into()),
            Two::Gt => return self.special(host, Two::Lt, b, a),
            Two::Ge => return self.special(host, Two::Le, b, a),
            Two::Lt => "__lt",
            Two::Le => "__le",
            Two::Concat => "__concat",
            Two::Add => "__add",
            Two::Sub => "__sub",
            Two::Mul => "__mul",
            Two::Div => "__div",
            Two::Whole => "__idiv",
            Two::Mod => "__mod",
            Two::Pow => "__pow",
            Two::And => "__band",
            Two::Or => "__bor",
            Two::Xor => "__bxor",
            Two::Left => "__shl",
            Two::Right => "__shr",
        };
        let mut f = self.meta(&a, name);
        if f.is_nil() {
            f = self.meta(&b, name);
        }
        if f.is_nil() {
            let does = match op {
                Two::Lt | Two::Le => "compared with",
                Two::Concat => "joined to",
                _ => "calculated with",
            };
            return Err(Error::new(format!("a {} is {does} a {}", a.kind(), b.kind())));
        }
        let v = first(self.call(host, f, vec![a, b])?);
        Ok(if matches!(op, Two::Lt | Two::Le) { v.truthy().into() } else { v })
    }

    fn one(&mut self, host: &mut dyn Host, t: &mut Thread, me: Ref, op: One, v: Value) -> Result<Value> {
        let name = match (op, &v) {
            (One::Not, _) => return Ok((!v.truthy()).into()),
            (One::Length, Value::Text(s)) => return Ok((s.bytes().len() as i64).into()),
            // (the host knows it by the name of the sign)
            (One::Length, Value::Object(o)) => return self.outside(t, me, |lua| host.get(lua, *o, &"#".into())),
            (One::Length, _) => "__len",
            (One::Minus, Value::Int(n)) => return Ok(n.wrapping_neg().into()),
            (One::Minus, Value::Num(n)) => return Ok(num(-n)),
            (One::Minus, _) => "__unm",
            (One::Inverse, _) => "__bnot",
        };
        let f = self.meta(&v, name);
        if !f.is_nil() {
            return self.outside(t, me, |lua| lua.call(host, f, vec![v.clone(), v])).map(first);
        }
        match (op, &v) {
            (One::Length, Value::Table(r)) => Ok((self.table(*r).len() as i64).into()),
            (One::Minus, Value::Text(_)) if v.number().is_some() => {
                Ok(v.integer().map_or_else(|| (-v.number().unwrap_or_default()).into(), |n| n.wrapping_neg().into()))
            }
            (One::Inverse, _) if v.integer().is_some() => Ok((!v.integer().unwrap_or_default()).into()),
            (One::Length, _) => Err(Error::new(format!("a {} has no length", v.kind()))),
            _ => Err(Error::new(format!("a {} is calculated with", v.kind()))),
        }
    }

    /// Forgets what cannot be reached any more, if there may be enough of it.
    /// Only for when no script runs, and the program holds no values except
    /// with [`Lua::keep`].
    pub fn clean(&mut self) {
        let h = &self.heap;
        let there = h.tables.count() + h.closures.count() + h.threads.count();
        if self.active.is_empty() && self.made > there as u64 / 2 + 10_000 {
            self.clean_now();
        }
    }

    pub fn clean_now(&mut self) {
        if !self.active.is_empty() {
            return;
        }
        self.made = 0;
        let h = &self.heap;
        let (mut tables, mut closures) = (vec![false; h.tables.len()], vec![false; h.closures.len()]);
        let (mut cells, mut threads) = (vec![false; h.cells.len()], vec![false; h.threads.len()]);
        let mut todo = vec![Value::Table(self.globals), Value::Table(self.texts)];
        todo.extend(h.kept.iter().cloned());
        while let Some(v) = todo.pop() {
            let new = |seen: &mut Vec<bool>, r: Ref| !replace(&mut seen[r as usize], true);
            match v {
                Value::Table(r) if new(&mut tables, r) => {
                    let t = h.tables.get(r);
                    todo.extend(t.meta.map(Value::Table));
                    t.iter().for_each(|(k, v)| todo.extend([k, v.clone()].into_iter().filter(|v| !matches!(v, Value::Int(_) | Value::Text(_)))));
                }
                Value::Function(r) if new(&mut closures, r) => {
                    for cell in &h.closures.get(r).ups {
                        if new(&mut cells, *cell) {
                            todo.push(match h.cells.get(*cell) {
                                Cell::Shut(v) => v.clone(),
                                // (its stack is looked at with it)
                                Cell::Open(r, _) => Value::Thread(*r),
                            });
                        }
                    }
                }
                Value::Thread(r) if new(&mut threads, r) => {
                    let t = h.threads.get(r);
                    todo.extend(t.stack.iter().cloned());
                    for f in &t.frames {
                        todo.push(Value::Function(f.closure));
                        todo.extend(f.rest.iter().cloned());
                    }
                    t.open.iter().for_each(|o| cells[o.1 as usize] = true);
                }
                _ => {}
            }
        }
        self.heap.tables.keep(&tables);
        self.heap.closures.keep(&closures);
        self.heap.cells.keep(&cells);
        self.heap.threads.keep(&threads);
    }

    // ------------------------------------------------------------ limits

    /// It may not have more than about so many bytes; 0: as many as it likes. Not saved.
    pub fn set_most(&mut self, bytes: u64) {
        self.limits.most = bytes;
    }

    /// To be saved beside it if there is a limit, and given back after loading.
    pub fn memory(&self) -> Memory {
        self.limits.memory
    }

    pub fn set_memory(&mut self, memory: Memory) {
        self.limits.memory = memory;
    }

    /// After [`Lua::go_on`], for a script with a limit: cleans when there may be enough to clean.
    /// `false`: it has too much even so.
    pub fn tidy(&mut self) -> bool {
        if self.limits.memory.is_dirty() {
            self.clean_now();
            self.limits.memory = Memory { held: self.weigh(), made: 0 };
        }
        self.limits.most == 0 || self.limits.memory.held <= self.limits.most
    }

    /// Everything that is there. Texts count wherever they are used: after loading they are no
    /// longer shared.
    fn weigh(&self) -> u64 {
        let h = &self.heap;
        let text = |v: &Value| v.text().map_or(0, |t| t.bytes().len() as u64);
        let tables = h.tables.iter().map(|t| THING + t.size() * PAIR + t.iter().map(|(k, v)| text(&k) + text(v)).sum::<u64>());
        let closures = h.closures.iter().map(|c| THING + c.ups.len() as u64 * THING);
        let cells = h.cells.iter().map(|c| if let Cell::Shut(v) = c { text(v) } else { 0 });
        let threads = h.threads.iter().map(|t| THREAD + t.stack.iter().map(|v| 24 + text(v)).sum::<u64>());
        tables.sum::<u64>() + closures.sum::<u64>() + cells.sum::<u64>() + threads.sum::<u64>()
    }

    pub(crate) fn grow(&mut self, bytes: u64) {
        let l = &mut self.limits;
        l.memory.made += bytes;
        if l.pauses && l.memory.is_dirty() {
            l.look_at = 0;
        }
    }

    /// The longest text it may make.
    pub(crate) fn longest(&self) -> usize {
        if self.limits.most > 0 { library::LONGEST.min(1 << 20) } else { library::LONGEST }
    }

    fn count_text(&mut self, len: usize) -> Result<()> {
        if len > self.longest() {
            return Err(Error::new("a text gets too long"));
        }
        self.grow(len as u64);
        Ok(())
    }

    fn count_texts(&mut self, values: &[Value]) {
        let bytes: usize = values.iter().filter_map(Value::text).map(|t| t.bytes().len()).sum();
        self.grow(bytes as u64);
    }

    /// The steps have reached `look_at`. `true`: this is the place for a pause.
    fn look(&mut self) -> Result<bool> {
        if self.steps > self.patience {
            return Err(Error::new("this script does not come to an end"));
        }
        let l = &mut self.limits;
        let dirty = l.pauses && l.memory.is_dirty();
        if l.pauses && self.nested == 0 && self.active.len() == 1 && (dirty || self.steps > l.pause_at) {
            return Ok(true);
        }
        // (inside a function of the library nothing can be cleaned)
        if dirty && l.most > 0 && l.memory.held + l.memory.made > l.most.saturating_mul(4) {
            return Err(Error::new("this script needs too much memory"));
        }
        const LATER: u64 = 1000;
        let next = if dirty || self.steps > l.pause_at { self.steps + LATER } else { l.pause_at };
        l.look_at = next.min(self.patience);
        Ok(false)
    }

    /// How many tables, functions and coroutines there are.
    pub fn size(&self) -> usize {
        self.heap.tables.count() + self.heap.closures.count() + self.heap.threads.count()
    }

    /// Work of the library that counts like so many instructions.
    pub(crate) fn spend(&mut self, n: usize) -> Result<()> {
        self.steps = self.steps.saturating_add(n as u64);
        if self.steps > self.patience { Err(Error::new("this script does not come to an end")) } else { Ok(()) }
    }
}

pub(crate) fn first(values: Vec<Value>) -> Value {
    values.into_iter().next().unwrap_or_default()
}

fn none(v: &Value) -> String {
    if v.is_nil() { "nil".into() } else { format!("a {}", v.kind()) }
}

fn shown(key: &Value) -> String {
    match key {
        Value::Text(t) => format!("{t:?}"),
        Value::Int(_) | Value::Num(_) | Value::Bool(_) => library::written(key),
        k => none(k),
    }
}

pub(crate) fn put(table: &mut Table, key: &Value, v: Value) -> Result<()> {
    match key {
        Value::Nil => return Err(Error::new("nil as a key")),
        Value::Num(n) if n.is_nan() => return Err(Error::new("a key that is no number")),
        // (3.0 is the same key as 3, and comes back as that)
        Value::Num(n) if whole(*n).is_some() => table.set(Value::Int(whole(*n).unwrap_or_default()), v),
        _ => table.set(key.clone(), v),
    }
    Ok(())
}

/// The first value of `for i = a, b, c`, if there is one.
fn prepare(v: &mut [Value]) -> Result<Option<Value>> {
    if let Some(n) = v[..3].iter().position(|v| !matches!(v, Value::Int(_) | Value::Num(_))) {
        return Err(Error::new(format!("the {} of a for loop is {}", ["beginning", "end", "step"][n], none(&v[n]))));
    }
    if matches!((&v[0], &v[2]), (Value::Int(_), Value::Int(_))) {
        if let Value::Num(n) = v[1] {
            if n.is_nan() {
                return Ok(None);
            }
            let up = matches!(v[2], Value::Int(s) if s > 0);
            // (what does not fit is cut)
            v[1] = Value::Int(if up { n.floor() } else { n.ceil() } as i64);
        }
    } else {
        v[..3].iter_mut().for_each(|v| *v = Value::Num(v.number().unwrap_or_default()));
    }
    let (go, stands) = match (&v[0], &v[1], &v[2]) {
        (Value::Int(i), Value::Int(end), Value::Int(step)) => (if *step > 0 { i <= end } else { i >= end }, *step == 0),
        (Value::Num(i), Value::Num(end), Value::Num(step)) => (if *step > 0.0 { i <= end } else { i >= end }, *step == 0.0),
        _ => (false, false),
    };
    if stands { Err(Error::new("the step of a for loop is 0")) } else { Ok(go.then(|| v[0].clone())) }
}

fn count_on(v: &mut [Value]) -> Option<Value> {
    let next = match (&v[0], &v[1], &v[2]) {
        (Value::Int(i), Value::Int(end), Value::Int(step)) => {
            let i = i.checked_add(*step)?;
            (if *step > 0 { i <= *end } else { i >= *end }).then_some(Value::Int(i))
        }
        (Value::Num(i), Value::Num(end), Value::Num(step)) => {
            let i = i + step;
            (if *step > 0.0 { i <= *end } else { i >= *end }).then_some(Value::Num(i))
        }
        _ => None,
    }?;
    v[0] = next.clone();
    Some(next)
}

/// With numbers and texts; `None`: with something else.
fn calculate(op: Two, a: &Value, b: &Value) -> Option<Result<Value>> {
    use Value::{Int, Num};
    let fine = |v: Value| Some(Ok(v));
    let compare = |o: Option<std::cmp::Ordering>| {
        let o = o?;
        Some(match op {
            Two::Lt => o.is_lt(),
            Two::Le => o.is_le(),
            Two::Gt => o.is_gt(),
            _ => o.is_ge(),
        })
    };
    match op {
        Two::Eq | Two::Ne if matches!((a, b), (Value::Table(_), Value::Table(_))) => return None,
        Two::Eq => return fine((a == b).into()),
        Two::Ne => return fine((a != b).into()),
        Two::Lt | Two::Le | Two::Gt | Two::Ge => {
            let o = match (a, b) {
                (Int(a), Int(b)) => Some(a.cmp(b)),
                (Num(a), Num(b)) => a.partial_cmp(b),
                (Int(a), Num(b)) => order(*a, *b),
                (Num(a), Int(b)) => order(*b, *a).map(|o| o.reverse()),
                (Value::Text(a), Value::Text(b)) => Some(a.cmp(b)),
                _ => return None,
            };
            // (nothing is less or more than what is no number)
            return fine(compare(o).unwrap_or(false).into());
        }
        Two::Concat => {
            let bytes = |v: &Value| match v {
                Value::Text(t) => Some(t.bytes().to_vec()),
                Int(_) | Num(_) => Some(library::written(v).into_bytes()),
                _ => None,
            };
            let mut all = bytes(a)?;
            all.extend(bytes(b)?);
            if all.len() > library::LONGEST {
                return Some(Err(Error::new("a text gets too long")));
            }
            return fine(Value::Text(all.as_slice().into()));
        }
        _ => {}
    }
    // a number in a text counts as one
    let number = |v: &Value| match v {
        Int(_) | Num(_) => Some(v.clone()),
        Value::Text(t) => crate::value::number(t.bytes()),
        _ => None,
    };
    let (a, b) = (number(a)?, number(b)?);
    let zero = |what| Some(Err(Error::new(format!("{what} by 0"))));
    if let (Int(a), Int(b)) = (&a, &b) {
        let (a, b) = (*a, *b);
        match op {
            Two::Add => return fine(a.wrapping_add(b).into()),
            Two::Sub => return fine(a.wrapping_sub(b).into()),
            Two::Mul => return fine(a.wrapping_mul(b).into()),
            Two::Whole | Two::Mod if b == 0 => return zero("divided"),
            Two::Whole => {
                let q = a.wrapping_div(b);
                return fine((q - i64::from(a.wrapping_rem(b) != 0 && (a < 0) != (b < 0))).into());
            }
            Two::Mod => {
                let r = a.wrapping_rem(b);
                return fine((if r != 0 && (r < 0) != (b < 0) { r + b } else { r }).into());
            }
            _ => {}
        }
    }
    if matches!(op, Two::And | Two::Or | Two::Xor | Two::Left | Two::Right) {
        let (Some(a), Some(b)) = (a.integer(), b.integer()) else {
            return Some(Err(Error::new("bits of a number that is not whole")));
        };
        let shift = |a: i64, by: i64| match by {
            0..=63 => ((a as u64) << by) as i64,
            -63..=-1 => ((a as u64) >> -by) as i64,
            _ => 0,
        };
        return fine(Int(match op {
            Two::And => a & b,
            Two::Or => a | b,
            Two::Xor => a ^ b,
            Two::Left => shift(a, b),
            _ => shift(a, b.saturating_neg()),
        }));
    }
    let (a, b) = (a.number()?, b.number()?);
    fine(num(match op {
        Two::Add => a + b,
        Two::Sub => a - b,
        Two::Mul => a * b,
        Two::Div => a / b,
        Two::Whole => (a / b).floor(),
        Two::Mod => {
            let r = libm::fmod(a, b);
            if r != 0.0 && (r < 0.0) != (b < 0.0) { r + b } else { r }
        }
        _ => library::power(a, b),
    }))
}

/// How a whole number stands to a float, exactly.
fn order(a: i64, b: f64) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering::*;
    if b.is_nan() {
        None
    } else if b >= 9_223_372_036_854_775_808.0 {
        Some(Less)
    } else if b < -9_223_372_036_854_775_808.0 {
        Some(Greater)
    } else {
        // (then its whole part fits)
        Some(a.cmp(&(b.floor() as i64)).then(if b.floor() < b { Less } else { Equal }))
    }
}
