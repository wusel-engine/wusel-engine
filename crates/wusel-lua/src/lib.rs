// SPDX-License-Identifier: GPL-3.0-or-later

//! Lua 5.3 for scripts that belong to a match: it gives the same results on
//! every machine, and all of it, waiting coroutines included, can be saved
//! with `serde` and goes on after loading.
//!
//! * `pairs` goes through a table in the order in which things were put in.
//! * Nothing reaches files, the clock or the network. A script that does not
//!   end is stopped (see [`Lua::patience`]), and so are too long texts.
//! * What the program around it has to offer comes from its [`Host`]:
//!   functions by name, and [`Object`]s, which are only two numbers here.
//! * Numbers are IEEE doubles and whole numbers of 64 bits. What the processor itself computes
//!   exactly (`+ - * /`, `math.sqrt`, rounding) is taken from it, everything else (`^`, `math.sin`,
//!   `cos`, `tan`, `asin`, `acos`, `atan`, `exp`, `log`, `fmod`, `%`) from code that comes along with
//!   this crate, never from the machine's own library: the last bits would differ. "No number" is
//!   always the same one, and so is the text of every number.
//! * A script can be given a few steps at a time ([`Lua::go_on`]), and a limit for its memory
//!   ([`Lua::set_most`]). Both are counted, not measured: they stop it at the same instruction
//!   everywhere.
//! * `yield` does not cross functions of the library or the host, such as the
//!   comparison of `table.sort`; `pcall` is no such function.
//!
//! ```
//! use wusel_lua::{Lua, Nobody, Value};
//!
//! let mut lua = Lua::new();
//! let script = lua.compile("sum", b"local n = 0 for i = 1, 4 do n = n + i end return n").unwrap();
//! assert_eq!(lua.call(&mut Nobody, script, vec![]).unwrap(), [Value::Int(10)]);
//! ```

mod compile;
mod lexer;
mod library;
mod look;
mod pattern;
mod value;
mod vm;

/// The kinds of parts of a stored [`Lua`], for the test that writes down its layout.
#[doc(hidden)]
pub mod saved {
    pub use crate::compile::{One, Op, Two, Up};
    pub use crate::vm::Cell;
}

pub use library::written;
pub use value::{Object, Ref, Table, Text, Value};
pub use lexer::KEYWORDS;
pub use look::{Globals, Paint, Word, globals, paints, placed, words};
pub use vm::{Args, Error, Host, Lua, Memory, Nobody, Result, Resumed, Status, Went};
