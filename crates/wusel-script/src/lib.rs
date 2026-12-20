//! A deterministic interpreter for the Lua 3.2 dialect used by Settlers IV
//! map scripts. It knows nothing about the game:
//! engine functions are provided by a [`Host`].
//!
//! Design points:
//! * The whole interpreter state ([`Lua`]) is a plain value: tables and
//!   closures live in an index-based arena, so `Clone` is a deep copy and
//!   serde serialises everything (savegames, multiplayer snapshots).
//!   Function values refer to their source chunk by index; chunk sources are
//!   part of the state and re-parsed on demand after loading.
//! * Table iteration (`next`) follows insertion order — deterministic on all
//!   platforms. Lua 3.2 iterates in hash-slot order; for the integer-keyed
//!   list tables scripts iterate over, both orders are ascending.
//! * Numbers are IEEE doubles; only `+ - * /` and comparisons are used, so
//!   results are bit-identical across platforms. No maths library.
//! * A per-entry step budget stops endless loops with an error instead of
//!   hanging the simulation.

mod interp;
pub mod lexer;
pub mod parser;
mod stdlib;
pub mod value;

pub use value::{LStr, Table, Value};

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::Arc;
use value::{Heap, Obj, ObjId};

/// Version string (`_VERSION`).
pub const VERSION: &str = "Lua 3.2.1";

/// Default step budget per entry from the host (statements + loop turns).
pub const DEFAULT_STEP_LIMIT: u64 = 20_000_000;

/// The embedding program: implements functions exposed as `Value::Host(id)`.
pub trait Host {
    /// Call host function `id`. An `Err` becomes a Lua run-time error.
    fn call(&mut self, lua: &mut Lua, id: u32, args: &[Value]) -> Result<Vec<Value>, String>;
}

/// A host without functions (tests, pure Lua).
pub struct NoHost;

impl Host for NoHost {
    fn call(&mut self, _: &mut Lua, id: u32, _: &[Value]) -> Result<Vec<Value>, String> {
        Err(format!("host function {id} not available"))
    }
}

/// A syntax or run-time error: "chunk:line: message" plus the call stack.
#[derive(Debug, Clone, PartialEq)]
pub struct LuaError {
    pub msg: String,
    /// Active functions, innermost first.
    pub trace: Vec<String>,
}

impl fmt::Display for LuaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.msg)?;
        for t in &self.trace {
            write!(f, "\n  in {t}")?;
        }
        Ok(())
    }
}

impl std::error::Error for LuaError {}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ChunkSrc {
    pub name: String,
    pub src: Vec<u8>,
}

/// One interpreter state ("Lua state").
#[derive(Clone, Serialize, Deserialize)]
pub struct Lua {
    pub(crate) heap: Heap,
    pub(crate) globals: ObjId,
    pub(crate) chunks: Vec<ChunkSrc>,
    /// Values the host keeps alive (garbage-collection roots).
    pub registry: Vec<Value>,
    /// Steps allowed per entry (`exec`, `call`).
    pub step_limit: u64,
    #[serde(skip)]
    pub(crate) compiled: Vec<Option<Arc<parser::Compiled>>>,
    #[serde(skip)]
    pub(crate) steps: u64,
    #[serde(skip)]
    pub(crate) location: (u32, u32),
    #[serde(skip)]
    pub(crate) call_stack: Vec<(String, u32)>,
    /// Lines written by `print`/`write` (the host may drain them).
    #[serde(skip)]
    pub output: Vec<String>,
}

impl Default for Lua {
    fn default() -> Self {
        Self::new()
    }
}

impl Lua {
    /// A new state with the 3.2 base and string libraries (no maths, no
    /// file I/O — as in the game).
    pub fn new() -> Lua {
        let mut heap = Heap::default();
        let globals = heap.alloc(Obj::Table(Table::default()));
        let mut l = Lua {
            heap,
            globals,
            chunks: Vec::new(),
            registry: Vec::new(),
            step_limit: DEFAULT_STEP_LIMIT,
            compiled: Vec::new(),
            steps: 0,
            location: (0, 0),
            call_stack: Vec::new(),
            output: Vec::new(),
        };
        stdlib::open(&mut l);
        l
    }

    /// Store a chunk (identical name + text share one entry) and check its
    /// syntax. Returns the chunk index.
    pub fn load(&mut self, name: &str, src: &[u8]) -> Result<u32, LuaError> {
        if let Some(i) = self
            .chunks
            .iter()
            .position(|c| c.name == name && c.src == src)
        {
            self.compiled(i as u32)?;
            return Ok(i as u32);
        }
        let c = parser::parse(src).map_err(|e| LuaError {
            msg: format!("{name}:{}: {}", e.line, e.msg),
            trace: Vec::new(),
        })?;
        self.chunks.push(ChunkSrc {
            name: name.to_string(),
            src: src.to_vec(),
        });
        let idx = self.chunks.len() - 1;
        self.compiled.resize(idx + 1, None);
        self.compiled[idx] = Some(Arc::new(c));
        Ok(idx as u32)
    }

    /// Parse and run a chunk (top-level statements). Returns its results.
    pub fn exec(
        &mut self,
        host: &mut dyn Host,
        name: &str,
        src: &[u8],
    ) -> Result<Vec<Value>, LuaError> {
        let c = self.load(name, src)?;
        self.run_chunk(host, c)
    }

    /// Run a loaded chunk.
    pub fn run_chunk(&mut self, host: &mut dyn Host, chunk: u32) -> Result<Vec<Value>, LuaError> {
        let f = self.heap.alloc(Obj::Closure(value::Closure {
            chunk,
            proto: 0,
            upvals: Vec::new(),
        }));
        self.call(host, &Value::Func(f), Vec::new())
    }

    /// Call a function value (protected: errors are returned).
    pub fn call(
        &mut self,
        host: &mut dyn Host,
        f: &Value,
        args: Vec<Value>,
    ) -> Result<Vec<Value>, LuaError> {
        let top = self.call_stack.is_empty();
        if top {
            self.steps = 0;
            self.location = (0, 0);
        }
        let r = self.call_value(host, f, args);
        if top {
            self.call_stack.clear();
        }
        r
    }

    /// Call a global function by name if it exists (`Ok(None)` if not).
    pub fn call_global(
        &mut self,
        host: &mut dyn Host,
        name: &str,
        args: Vec<Value>,
    ) -> Result<Option<Vec<Value>>, LuaError> {
        let f = self.get_global(name);
        if !f.is_function() {
            return Ok(None);
        }
        self.call(host, &f, args).map(Some)
    }

    /// True while a Lua call is running (re-entrant calls from the host).
    pub fn is_running(&self) -> bool {
        !self.call_stack.is_empty()
    }

    pub fn get_global(&self, name: &str) -> Value {
        self.heap.table(self.globals).get_str(name)
    }

    pub fn set_global(&mut self, name: &str, v: Value) {
        let g = self.globals;
        self.heap.table_mut(g).set(Value::str(name), v);
    }

    pub fn globals(&self) -> Value {
        Value::Table(self.globals)
    }

    pub fn new_table(&mut self) -> Value {
        Value::Table(self.heap.alloc(Obj::Table(Table::default())))
    }

    /// The table behind a value, if it is one.
    pub fn table(&self, v: &Value) -> Option<&Table> {
        match v {
            Value::Table(id) => Some(self.heap.table(*id)),
            _ => None,
        }
    }

    /// Raw `t[k]` (nil if `t` is not a table).
    pub fn get(&self, t: &Value, k: &Value) -> Value {
        self.table(t).map_or(Value::Nil, |t| t.get(k))
    }

    pub fn get_field(&self, t: &Value, k: &str) -> Value {
        self.get(t, &Value::str(k))
    }

    /// Raw `t[k] = v` (ignored if `t` is not a table or `k` is nil).
    pub fn set(&mut self, t: &Value, k: Value, v: Value) {
        if let Value::Table(id) = t {
            self.heap.table_mut(*id).set(k, v);
        }
    }

    pub fn set_field(&mut self, t: &Value, k: &str, v: Value) {
        self.set(t, Value::str(k), v);
    }

    /// `tostring` form of a value.
    pub fn to_display(&self, v: &Value) -> String {
        stdlib::tostring(v)
    }

    /// Number of live objects (tables, closures).
    pub fn live_objects(&self) -> usize {
        self.heap.live()
    }

    /// Collect garbage now if enough objects were allocated since the last
    /// collection. Only call while no Lua code is running; `extra` are
    /// additional roots held by the caller.
    pub fn maybe_collect(&mut self, extra: &[Value]) {
        if self.heap.allocs >= 4096 && !self.is_running() {
            self.collect_garbage(extra);
        }
    }

    /// Full collection (roots: globals, registry, `extra`).
    pub fn collect_garbage(&mut self, extra: &[Value]) {
        let mut roots = vec![Value::Table(self.globals)];
        roots.extend(self.registry.iter().cloned());
        roots.extend(extra.iter().cloned());
        self.heap.collect(&roots);
    }
}

/// Lua 3.2 `tonumber`-style conversion used by hosts reading arguments.
pub fn to_number(v: &Value) -> Option<f64> {
    v.to_num()
}
