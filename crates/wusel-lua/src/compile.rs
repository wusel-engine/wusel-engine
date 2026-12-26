// SPDX-License-Identifier: GPL-3.0-or-later

//! From a script to instructions, in one go. Everything lies on a stack:
//! locals keep the place where their value was pushed, so the height of the
//! stack is known at every instruction. Only after a call or `...` whose
//! results are all wanted it is not; whatever comes next takes everything
//! above a known place.

use crate::lexer::{Lexer, Tok};
use crate::value::{Text, Value};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// All results, however many.
pub(crate) const ALL: i32 = -1;

/// Places (`at`, `key`, …) count from the first parameter of the function.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename = "LuaOp")]
pub enum Op {
    Const(u32),
    Nil,
    True,
    False,
    Local(u32),
    SetLocal(u32),
    Up(u32),
    SetUp(u32),
    Global(u32),
    SetGlobal(u32),
    /// Of the value on top, which it replaces.
    Field(u32),
    SetField { at: u32, name: u32 },
    Index,
    SetIndex { at: u32, key: u32 },
    /// The value on top becomes its method and itself.
    Method(u32),
    /// The function lies at `at`, everything above it goes in.
    Call { at: u32, want: i32 },
    Return(u32),
    Rest(i32),
    Table,
    /// Everything above the table goes in from `first`.
    Append { at: u32, above: u32, first: u32 },
    Two(Two),
    One(One),
    Jump(u32),
    /// Takes the value on top.
    Unless(u32),
    /// Leave the value on top there if they jump.
    And(u32),
    Or(u32),
    Pop(u32),
    /// Forgets everything from there on; what functions have captured of it
    /// lives on.
    Cut(u32),
    Closure(u32),
    /// Counter, limit and step lie at `at`.
    Count { at: u32, end: u32 },
    CountOn { at: u32, back: u32 },
    /// Function, state and key lie at `at`.
    Each { at: u32, want: i32 },
    EachOn { at: u32, end: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LuaTwo")]
pub enum Two {
    Add,
    Sub,
    Mul,
    Div,
    Whole,
    Mod,
    Pow,
    And,
    Or,
    Xor,
    Left,
    Right,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LuaOne")]
pub enum One {
    Minus,
    Not,
    Length,
    Inverse,
}

/// A function as it is written.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename = "LuaProto")]
pub(crate) struct Proto {
    pub name: String,
    pub params: u32,
    pub rest: bool,
    pub ops: Vec<Op>,
    /// Line of every instruction.
    pub lines: Vec<u32>,
    pub consts: Vec<Value>,
    /// What it takes from around it: a local there, or something that the
    /// function there has taken itself.
    pub ups: Vec<Up>,
    pub inner: Vec<Proto>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "LuaUp")]
pub enum Up {
    Local(u32),
    Outer(u32),
}

struct Block {
    /// Locals, labels and jumps from outside.
    locals: usize,
    labels: usize,
    jumps: usize,
    height: u32,
}

struct Label {
    name: Text,
    at: u32,
    height: u32,
}

/// A `goto` or `break` whose label has not come yet: two instructions, `Cut`
/// and `Jump`.
struct Leap {
    name: Text,
    at: usize,
    line: u32,
}

#[derive(Default)]
struct Function {
    proto: Proto,
    known: HashMap<Value, u32>,
    locals: Vec<(Text, u32)>,
    ups: Vec<Text>,
    blocks: Vec<Block>,
    labels: Vec<Label>,
    leaps: Vec<Leap>,
    height: u32,
}

struct Compiler<'a> {
    lexer: Lexer<'a>,
    file: &'a str,
    tok: Tok,
    line: u32,
    /// The line of what was read before `tok`: instructions belong to it.
    last: u32,
    ahead: Option<(Tok, u32)>,
    functions: Vec<Function>,
    depth: u32,
}

/// What an expression has left.
#[derive(Clone, Copy, PartialEq)]
enum Left {
    One,
    /// A call or `...`: the last instruction says how many.
    Many,
}

type Done<T = ()> = Result<T, String>;

/// Nested deeper than anybody writes.
const DEEPEST: u32 = 150;

pub(crate) fn compile(file: &str, src: &[u8]) -> Result<Proto, String> {
    let lexer = Lexer::new(src);
    let mut c = Compiler { lexer, file, tok: Tok::End, line: 1, last: 1, ahead: None, functions: Vec::new(), depth: 0 };
    let run = |c: &mut Compiler| {
        c.step()?;
        c.functions.push(Function::default());
        c.f().proto.name = file.to_owned();
        c.f().proto.rest = true;
        c.block(&[])?;
        if c.tok != Tok::End {
            return Err(format!("unexpected {}", c.shown()));
        }
        c.finish()
    };
    run(&mut c).map_err(|e| format!("{file}:{}: {e}", c.line))
}

impl Compiler<'_> {
    fn f(&mut self) -> &mut Function {
        self.functions.last_mut().expect("inside a function")
    }

    fn read(&mut self) -> Done<(Tok, u32)> {
        let t = self.lexer.next();
        let line = self.lexer.line;
        t.map(|t| (t, line)).inspect_err(|_| self.line = line)
    }

    fn step(&mut self) -> Done<Tok> {
        let next = match self.ahead.take() {
            Some(n) => n,
            None => self.read()?,
        };
        (self.last, self.line) = (self.line, next.1);
        Ok(std::mem::replace(&mut self.tok, next.0))
    }

    fn peek(&mut self) -> Done<&Tok> {
        if self.ahead.is_none() {
            self.ahead = Some(self.read()?);
        }
        Ok(&self.ahead.as_ref().expect("just read").0)
    }

    fn shown(&self) -> String {
        match &self.tok {
            Tok::Name(n) => format!("{:?}", n.to_string()),
            Tok::Literal(Value::Text(t)) => format!("{t:?}"),
            Tok::Literal(v) => format!("{v:?}"),
            Tok::Sign(s) => format!("{s:?}"),
            Tok::End => "end of the file".into(),
        }
    }

    fn is(&self, sign: &str) -> bool {
        matches!(&self.tok, Tok::Sign(s) if *s == sign)
    }

    fn take(&mut self, sign: &str) -> Done<bool> {
        let is = self.is(sign);
        if is {
            self.step()?;
        }
        Ok(is)
    }

    fn need(&mut self, sign: &str) -> Done {
        if self.take(sign)? { Ok(()) } else { Err(format!("expected {sign:?} instead of {}", self.shown())) }
    }

    /// The end of something that began in another line.
    fn close(&mut self, sign: &str, begun: u32) -> Done {
        self.need(sign).map_err(|e| format!("{e} (for line {begun})"))
    }

    fn name(&mut self) -> Done<Text> {
        match self.step()? {
            Tok::Name(n) => Ok(n),
            other => {
                self.tok = other;
                Err(format!("expected a name instead of {}", self.shown()))
            }
        }
    }

    fn emit(&mut self, op: Op) -> usize {
        let line = self.last;
        let f = self.f();
        f.proto.ops.push(op);
        f.proto.lines.push(line);
        f.proto.ops.len() - 1
    }

    /// An instruction that adds one value.
    fn push(&mut self, op: Op) {
        self.emit(op);
        self.f().height += 1;
    }

    fn here(&mut self) -> u32 {
        self.f().proto.ops.len() as u32
    }

    /// A jump that ends here.
    fn land(&mut self, at: usize) {
        let here = self.here();
        use Op::*;
        match &mut self.f().proto.ops[at] {
            Jump(to) | Unless(to) | And(to) | Or(to) | Count { end: to, .. } | EachOn { end: to, .. } => *to = here,
            _ => {}
        }
    }

    fn constant(&mut self, v: Value) -> u32 {
        let f = self.f();
        // (1 and 1.0 are the same key)
        let exact = |f: &Function, i: u32| std::mem::discriminant(&f.proto.consts[i as usize]) == std::mem::discriminant(&v);
        if let Some(i) = f.known.get(&v).copied().filter(|i| exact(f, *i)) {
            return i;
        }
        let i = f.proto.consts.len() as u32;
        f.proto.consts.push(v.clone());
        f.known.insert(v, i);
        i
    }

    fn open(&mut self) {
        let f = self.f();
        let b = Block { locals: f.locals.len(), labels: f.labels.len(), jumps: f.leaps.len(), height: f.height };
        f.blocks.push(b);
    }

    fn shut(&mut self) {
        let f = self.f();
        let Some(b) = f.blocks.pop() else { return };
        f.locals.truncate(b.locals);
        f.labels.truncate(b.labels);
        if f.height > b.height {
            f.height = b.height;
            self.emit(Op::Cut(b.height));
        }
    }

    fn local(&mut self, name: Text, slot: u32) {
        self.f().locals.push((name, slot));
    }

    /// The number of something around the function `depth`, which takes it along.
    fn outer(&mut self, depth: usize, name: &Text) -> Option<u32> {
        if let Some(i) = self.functions[depth].ups.iter().position(|n| n == name) {
            return Some(i as u32);
        }
        let around = depth.checked_sub(1)?;
        let local = self.functions[around].locals.iter().rev().find(|l| l.0 == *name).map(|l| Up::Local(l.1));
        let up = match local {
            Some(l) => l,
            None => Up::Outer(self.outer(around, name)?),
        };
        let f = &mut self.functions[depth];
        f.ups.push(name.clone());
        f.proto.ups.push(up);
        Some(f.ups.len() as u32 - 1)
    }

    fn variable(&mut self, name: Text) {
        if let Some(slot) = self.f().locals.iter().rev().find(|l| l.0 == name).map(|l| l.1) {
            return self.push(Op::Local(slot));
        }
        if let Some(i) = self.outer(self.functions.len() - 1, &name) {
            return self.push(Op::Up(i));
        }
        let name = self.constant(Value::Text(name));
        self.push(Op::Global(name));
    }

    /// Statements until one of `ends`, which is left there.
    fn block(&mut self, ends: &[&str]) -> Done {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("too deeply nested".into());
        }
        self.open();
        while self.tok != Tok::End && !ends.iter().any(|e| self.is(e)) {
            if self.take("return")? {
                let from = self.f().height;
                if self.tok != Tok::End && !self.is(";") && !ends.iter().any(|e| self.is(e)) {
                    self.values(ALL)?;
                }
                self.emit(Op::Return(from));
                self.f().height = from;
                self.take(";")?;
                break;
            }
            self.statement()?;
        }
        self.shut();
        self.depth -= 1;
        Ok(())
    }

    fn statement(&mut self) -> Done {
        let line = self.line;
        let Tok::Sign(sign) = self.tok else { return self.assignment() };
        match sign {
            ";" => drop(self.step()?),
            "::" => {
                self.step()?;
                let name = self.name()?;
                self.need("::")?;
                self.label(name)?;
            }
            "goto" => {
                self.step()?;
                let name = self.name()?;
                self.leap(name);
            }
            "break" => {
                self.step()?;
                self.leap("break".into());
            }
            "do" => {
                self.step()?;
                self.block(&["end"])?;
                self.close("end", line)?;
            }
            "while" => {
                self.step()?;
                self.open();
                let again = self.here();
                self.expression(0)?;
                self.f().height -= 1;
                let out = self.emit(Op::Unless(0));
                self.need("do")?;
                self.block(&["end"])?;
                self.close("end", line)?;
                self.emit(Op::Jump(again));
                self.land(out);
                self.end_of_loop()?;
            }
            "repeat" => {
                self.step()?;
                self.open();
                let again = self.here();
                // (the condition still knows the locals of the block)
                self.open();
                let height = self.f().height;
                while self.tok != Tok::End && !self.is("until") {
                    if self.is("return") {
                        self.block(&["until"])?;
                        break;
                    }
                    self.statement()?;
                }
                self.close("until", line)?;
                self.expression(0)?;
                self.f().height -= 1;
                let more = self.emit(Op::Unless(0));
                self.shut();
                let out = self.emit(Op::Jump(0));
                self.land(more);
                self.emit(Op::Cut(height));
                self.emit(Op::Jump(again));
                self.land(out);
                self.end_of_loop()?;
            }
            "if" => {
                let mut outs = Vec::new();
                loop {
                    // `if` or `elseif`
                    self.step()?;
                    self.expression(0)?;
                    self.f().height -= 1;
                    let not = self.emit(Op::Unless(0));
                    self.need("then")?;
                    self.block(&["elseif", "else", "end"])?;
                    if !self.is("end") {
                        outs.push(self.emit(Op::Jump(0)));
                    }
                    self.land(not);
                    if !self.is("elseif") {
                        break;
                    }
                }
                if self.take("else")? {
                    self.block(&["end"])?;
                }
                self.close("end", line)?;
                outs.into_iter().for_each(|at| self.land(at));
            }
            "for" => self.loop_over(line)?,
            "function" => {
                self.step()?;
                let mut name = self.name()?;
                let mut whole = name.to_string();
                let height = self.f().height;
                let mut target = None;
                let mut method = false;
                while !method && (self.is(".") || self.is(":")) {
                    method = self.is(":");
                    self.step()?;
                    match target.take() {
                        None => self.variable(name.clone()),
                        Some(field) => {
                            self.emit(Op::Field(field));
                        }
                    }
                    name = self.name()?;
                    whole = format!("{whole}{}{name}", if method { ":" } else { "." });
                    target = Some(self.constant(Value::Text(name.clone())));
                }
                self.function(whole, method, line)?;
                match target {
                    Some(name) => {
                        self.emit(Op::SetField { at: height, name });
                        self.emit(Op::Pop(1));
                    }
                    None => {
                        self.variable(name);
                        self.set_last()?;
                    }
                }
                self.f().height = height;
            }
            "local" => {
                self.step()?;
                if self.take("function")? {
                    let name = self.name()?;
                    let slot = self.f().height;
                    self.local(name.clone(), slot);
                    // (it can call itself: its place is there before it is)
                    self.push(Op::Nil);
                    self.function(name.to_string(), false, line)?;
                    self.emit(Op::SetLocal(slot));
                    self.f().height = slot + 1;
                    return Ok(());
                }
                let mut names = Vec::new();
                loop {
                    names.push(self.name()?);
                    if self.take("<")? {
                        self.name()?;
                        self.need(">")?;
                    }
                    if !self.take(",")? {
                        break;
                    }
                }
                let slot = self.f().height;
                if self.take("=")? {
                    self.values(names.len() as i32)?;
                } else {
                    names.iter().for_each(|_| self.push(Op::Nil));
                }
                (slot..).zip(names).for_each(|(slot, name)| self.local(name, slot));
            }
            _ => self.assignment()?,
        }
        Ok(())
    }

    fn label(&mut self, name: Text) -> Done {
        if self.f().labels.iter().any(|l| l.name == name) {
            return Err(format!("the label {name} is there twice"));
        }
        let (at, f) = (self.here(), self.f());
        let height = f.height;
        // jumps from this block and those in it, which have been waiting
        let from = f.blocks.last().map_or(0, |b| b.jumps);
        let mut i = from;
        while i < f.leaps.len() {
            if f.leaps[i].name == name {
                let l = f.leaps.remove(i);
                f.proto.ops[l.at] = Op::Cut(height);
                f.proto.ops[l.at + 1] = Op::Jump(at);
            } else {
                i += 1;
            }
        }
        f.labels.push(Label { name, at, height });
        Ok(())
    }

    fn leap(&mut self, name: Text) {
        let line = self.line;
        let back = self.f().labels.iter().rev().find(|l| l.name == name).map(|l| (l.at, l.height));
        let (to, height) = back.unwrap_or_default();
        let at = self.emit(Op::Cut(height));
        self.emit(Op::Jump(to));
        if back.is_none() {
            self.f().leaps.push(Leap { name, at, line });
        }
    }

    /// Where `break` leads, and the end of the block around the loop.
    fn end_of_loop(&mut self) -> Done {
        let f = self.f();
        let (from, height) = f.blocks.last().map_or((0, 0), |b| (b.jumps, b.height));
        let at = f.proto.ops.len() as u32;
        let mut i = from;
        while i < f.leaps.len() {
            if f.leaps[i].name.is("break") {
                let l = f.leaps.remove(i);
                f.proto.ops[l.at] = Op::Cut(height);
                f.proto.ops[l.at + 1] = Op::Jump(at);
            } else {
                i += 1;
            }
        }
        self.shut();
        Ok(())
    }

    fn loop_over(&mut self, line: u32) -> Done {
        self.step()?;
        let first = self.name()?;
        self.open();
        let at = self.f().height;
        if self.take("=")? {
            self.expression(0)?;
            self.need(",")?;
            self.expression(0)?;
            if self.take(",")? {
                self.expression(0)?;
            } else {
                let one = self.constant(Value::Int(1));
                self.push(Op::Const(one));
            }
            self.need("do")?;
            let begin = self.emit(Op::Count { at, end: 0 });
            let again = self.here();
            self.open();
            self.f().height += 1;
            self.local(first, at + 3);
            self.block(&["end"])?;
            self.close("end", line)?;
            self.shut();
            self.emit(Op::CountOn { at, back: again });
            self.land(begin);
            return self.end_of_loop();
        }
        let mut names = vec![first];
        while self.take(",")? {
            names.push(self.name()?);
        }
        self.need("in")?;
        self.values(3)?;
        self.need("do")?;
        let again = self.here();
        self.open();
        self.emit(Op::Each { at, want: names.len() as i32 });
        self.f().height += names.len() as u32;
        let out = self.emit(Op::EachOn { at, end: 0 });
        (at + 3..).zip(names).for_each(|(slot, name)| self.local(name, slot));
        self.block(&["end"])?;
        self.close("end", line)?;
        self.shut();
        self.emit(Op::Jump(again));
        self.land(out);
        self.end_of_loop()
    }

    /// `a, b.c = …` or a call.
    fn assignment(&mut self) -> Done {
        let height = self.f().height;
        let left = self.prefixed()?;
        if !self.is("=") && !self.is(",") {
            if left != Left::Many {
                return Err(format!("unexpected {}", self.shown()));
            }
            self.want(0);
            self.f().height = height;
            return Ok(());
        }
        let mut targets = vec![self.target()?];
        while self.take(",")? {
            self.prefixed()?;
            targets.push(self.target()?);
        }
        self.need("=")?;
        self.values(targets.len() as i32)?;
        for t in targets.into_iter().rev() {
            self.emit(t);
            self.f().height -= 1;
        }
        let used = self.f().height - height;
        if used > 0 {
            self.emit(Op::Pop(used));
        }
        self.f().height = height;
        Ok(())
    }

    /// Instead of reading the last thing it will be set.
    fn target(&mut self) -> Done<Op> {
        let f = self.f();
        let (h, last) = (f.height, f.proto.ops.pop());
        f.proto.lines.pop();
        // (what is read stands on top, or the two things it is read from)
        let (op, height) = match last {
            Some(Op::Local(i)) => (Op::SetLocal(i), h - 1),
            Some(Op::Up(i)) => (Op::SetUp(i), h - 1),
            Some(Op::Global(i)) => (Op::SetGlobal(i), h - 1),
            Some(Op::Field(name)) => (Op::SetField { at: h - 1, name }, h),
            Some(Op::Index) => (Op::SetIndex { at: h - 1, key: h }, h + 1),
            _ => return Err("this cannot be set".into()),
        };
        f.height = height;
        Ok(op)
    }

    /// The value below the variable that was just read goes into it.
    fn set_last(&mut self) -> Done {
        let op = self.target()?;
        self.emit(op);
        Ok(())
    }

    /// The last call or `...` gives so many values.
    fn want(&mut self, n: i32) {
        if let Some(Op::Call { want, .. } | Op::Rest(want)) = self.f().proto.ops.last_mut() {
            *want = n;
        }
    }

    /// Expressions with commas between them: `n` values in the end, or
    /// however many there are.
    fn values(&mut self, n: i32) -> Done {
        let from = self.f().height;
        let mut count = 0;
        let left = loop {
            let left = self.expression(0)?;
            count += 1;
            if !self.take(",")? {
                break left;
            }
        };
        if n == ALL {
            if left == Left::Many {
                self.want(ALL);
            }
            return Ok(());
        }
        let missing = n - count;
        if left == Left::Many && missing >= 0 {
            self.want(missing + 1);
        } else if missing > 0 {
            for _ in 0..missing {
                self.emit(Op::Nil);
            }
        } else if missing < 0 {
            self.emit(Op::Pop(-missing as u32));
        }
        self.f().height = from + n as u32;
        Ok(())
    }

    fn expression(&mut self, least: u8) -> Done<Left> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("too deeply nested".into());
        }
        let mut left = Left::One;
        let one = match self.tok {
            Tok::Sign("not") => Some(One::Not),
            Tok::Sign("-") => Some(One::Minus),
            Tok::Sign("#") => Some(One::Length),
            Tok::Sign("~") => Some(One::Inverse),
            _ => None,
        };
        if let Some(op) = one {
            self.step()?;
            self.expression(12)?;
            let f = self.f();
            match (op, f.proto.ops.last()) {
                (One::Minus, Some(Op::Const(c))) if matches!(f.proto.consts[*c as usize], Value::Int(_) | Value::Num(_)) => {
                    let v = match f.proto.consts[*c as usize] {
                        Value::Int(n) => Value::Int(n.wrapping_neg()),
                        Value::Num(n) => Value::Num(-n),
                        _ => Value::Nil,
                    };
                    f.proto.ops.pop();
                    f.proto.lines.pop();
                    let c = match v {
                        // (-0.0 and 0 are the same key)
                        Value::Num(0.0) => {
                            f.proto.consts.push(v);
                            f.proto.consts.len() as u32 - 1
                        }
                        v => self.constant(v),
                    };
                    self.emit(Op::Const(c));
                }
                _ => {
                    self.emit(Op::One(op));
                }
            }
        } else {
            left = self.simple()?;
        }
        while let Tok::Sign(sign) = self.tok {
            // how strongly it binds to the left and to the right
            let (l, r, op) = match sign {
                "or" => (1, 2, None),
                "and" => (2, 3, None),
                "<" => (3, 4, Some(Two::Lt)),
                ">" => (3, 4, Some(Two::Gt)),
                "<=" => (3, 4, Some(Two::Le)),
                ">=" => (3, 4, Some(Two::Ge)),
                "~=" => (3, 4, Some(Two::Ne)),
                "==" => (3, 4, Some(Two::Eq)),
                "|" => (4, 5, Some(Two::Or)),
                "~" => (5, 6, Some(Two::Xor)),
                "&" => (6, 7, Some(Two::And)),
                "<<" => (7, 8, Some(Two::Left)),
                ">>" => (7, 8, Some(Two::Right)),
                ".." => (9, 8, Some(Two::Concat)),
                "+" => (10, 11, Some(Two::Add)),
                "-" => (10, 11, Some(Two::Sub)),
                "*" => (11, 12, Some(Two::Mul)),
                "/" => (11, 12, Some(Two::Div)),
                "//" => (11, 12, Some(Two::Whole)),
                "%" => (11, 12, Some(Two::Mod)),
                "^" => (14, 13, Some(Two::Pow)),
                _ => break,
            };
            if l < least {
                break;
            }
            self.step()?;
            left = Left::One;
            match op {
                Some(op) => {
                    self.expression(r)?;
                    self.emit(Op::Two(op));
                }
                None => {
                    let skip = self.emit(if sign == "and" { Op::And(0) } else { Op::Or(0) });
                    self.f().height -= 1;
                    self.expression(r)?;
                    self.land(skip);
                    continue;
                }
            }
            self.f().height -= 1;
        }
        self.depth -= 1;
        Ok(left)
    }

    fn simple(&mut self) -> Done<Left> {
        match &self.tok {
            Tok::Literal(v) => {
                let c = v.clone();
                let c = self.constant(c);
                self.push(Op::Const(c));
                self.step()?;
            }
            Tok::Sign("nil") => {
                self.push(Op::Nil);
                self.step()?;
            }
            Tok::Sign("true") => {
                self.push(Op::True);
                self.step()?;
            }
            Tok::Sign("false") => {
                self.push(Op::False);
                self.step()?;
            }
            Tok::Sign("...") => {
                if !self.f().proto.rest {
                    return Err("this function has no ...".into());
                }
                self.push(Op::Rest(1));
                self.step()?;
                return Ok(Left::Many);
            }
            Tok::Sign("{") => self.table()?,
            Tok::Sign("function") => {
                let line = self.line;
                self.step()?;
                self.function(format!("{}:{line}", self.file), false, line)?;
            }
            _ => return self.prefixed(),
        }
        Ok(Left::One)
    }

    /// A variable or something in brackets, and what follows it.
    fn prefixed(&mut self) -> Done<Left> {
        let line = self.line;
        let mut left = Left::One;
        if self.take("(")? {
            if self.expression(0)? == Left::Many {
                // (only one value; an instruction that does nothing keeps it so)
                self.emit(Op::Pop(0));
            }
            self.close(")", line)?;
        } else {
            let name = self.name()?;
            self.variable(name);
        }
        loop {
            let at = self.f().height - 1;
            match &self.tok {
                Tok::Sign(".") => {
                    self.step()?;
                    let name = self.name()?;
                    let name = self.constant(Value::Text(name));
                    self.emit(Op::Field(name));
                    left = Left::One;
                }
                Tok::Sign("[") => {
                    self.step()?;
                    self.expression(0)?;
                    self.need("]")?;
                    self.emit(Op::Index);
                    self.f().height -= 1;
                    left = Left::One;
                }
                Tok::Sign(":") => {
                    self.step()?;
                    let name = self.name()?;
                    let name = self.constant(Value::Text(name));
                    self.push(Op::Method(name));
                    self.arguments(at)?;
                    left = Left::Many;
                }
                Tok::Sign("(" | "{") | Tok::Literal(Value::Text(_)) => {
                    self.arguments(at)?;
                    left = Left::Many;
                }
                _ => return Ok(left),
            }
        }
    }

    /// And the call of the function at `at`.
    fn arguments(&mut self, at: u32) -> Done {
        let line = self.line;
        if self.take("(")? {
            if !self.is(")") {
                self.values(ALL)?;
            }
            self.close(")", line)?;
        } else if self.is("{") {
            self.table()?;
        } else if let Tok::Literal(v) = self.step()? {
            let c = self.constant(v);
            self.push(Op::Const(c));
        }
        let i = self.emit(Op::Call { at, want: 1 });
        // (errors are where the call begins)
        self.f().proto.lines[i] = line;
        self.f().height = at + 1;
        Ok(())
    }

    fn table(&mut self) -> Done {
        let line = self.line;
        self.need("{")?;
        let at = self.f().height;
        self.push(Op::Table);
        let (mut first, mut waiting) = (1, 0);
        while !self.is("}") {
            let named = matches!(self.tok, Tok::Name(_)) && *self.peek()? == Tok::Sign("=");
            let mut left = Left::One;
            if named {
                let name = self.name()?;
                self.step()?;
                self.expression(0)?;
                let name = self.constant(Value::Text(name));
                self.emit(Op::SetField { at, name });
                self.f().height -= 1;
            } else if self.take("[")? {
                let key = self.f().height;
                self.expression(0)?;
                self.need("]")?;
                self.need("=")?;
                self.expression(0)?;
                self.emit(Op::SetIndex { at, key });
                self.emit(Op::Pop(1));
                self.f().height -= 2;
            } else {
                left = self.expression(0)?;
                waiting += 1;
            }
            let more = self.take(",")? || self.take(";")?;
            let last = !more || self.is("}");
            if last && left == Left::Many {
                self.want(ALL);
            }
            if waiting > 0 && (last || waiting == 50) {
                self.emit(Op::Append { at, above: at + 1, first });
                self.f().height -= waiting;
                first += waiting;
                waiting = 0;
            }
            if !more {
                break;
            }
        }
        self.close("}", line)
    }

    /// From the bracket of its parameters on.
    fn function(&mut self, name: String, method: bool, line: u32) -> Done {
        self.functions.push(Function::default());
        self.f().proto.name = name;
        let mut params: Vec<Text> = method.then(|| "self".into()).into_iter().collect();
        self.need("(")?;
        while !self.is(")") {
            if self.take("...")? {
                self.f().proto.rest = true;
                break;
            }
            params.push(self.name()?);
            if !self.take(",")? {
                break;
            }
        }
        self.need(")")?;
        let f = self.f();
        (f.proto.params, f.height) = (params.len() as u32, params.len() as u32);
        (0..).zip(params).for_each(|(slot, name)| f.locals.push((name, slot)));
        self.block(&["end"])?;
        self.close("end", line)?;
        let inner = self.finish()?;
        let f = self.f();
        f.proto.inner.push(inner);
        let n = f.proto.inner.len() as u32 - 1;
        self.push(Op::Closure(n));
        Ok(())
    }

    fn finish(&mut self) -> Done<Proto> {
        let params = self.f().proto.params;
        self.emit(Op::Return(params));
        let f = self.functions.pop().expect("inside a function");
        if let Some(l) = f.leaps.first() {
            self.line = l.line;
            return Err(if l.name.is("break") { "break outside of a loop".into() } else { format!("no label {}", l.name) });
        }
        Ok(f.proto)
    }
}
