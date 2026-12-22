// SPDX-License-Identifier: GPL-3.0-or-later

//! Text of a Lua file to a syntax tree. Names are resolved here: a local
//! variable becomes a slot of its function, so the interpreter never looks
//! up a local by name.

use std::rc::Rc;

use super::LuaError;

/// Nesting of blocks, expressions and functions. The interpreter recurses
/// along the tree, so this also bounds its stack.
const MAX_NESTING: u32 = 100;
/// No data file is near this; the largest has about 100 KB.
const MAX_SOURCE: usize = 4 << 20;

pub type Block = Vec<Stat>;

#[derive(Debug)]
pub enum Expr {
    Nil,
    True,
    False,
    VarArgs,
    Int(i64),
    Num(f64),
    Str(Rc<str>),
    Local(u32),
    Up(u32),
    Global(Rc<str>),
    Index(Box<(Expr, Expr)>, u32),
    Call(Box<Call>),
    Function(Rc<Proto>),
    And(Box<(Expr, Expr)>),
    Or(Box<(Expr, Expr)>),
    Unary(UnOp, Box<Expr>, u32),
    Binary(BinOp, Box<(Expr, Expr)>, u32),
    /// `a .. b .. c` as one list: help texts chain dozens of parts.
    Concat(Vec<Expr>, u32),
    /// Positional entries have no key.
    Table(Vec<(Option<Expr>, Expr)>, u32),
    /// `(f())` cuts the results down to one.
    Paren(Box<Expr>),
}

#[derive(Debug)]
pub struct Call {
    pub func: Expr,
    pub method: Option<Rc<str>>,
    pub args: Vec<Expr>,
    pub line: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
    Len,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    IDiv,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Debug)]
pub enum Stat {
    Local(Vec<u32>, Vec<Expr>),
    Assign(Vec<Expr>, Vec<Expr>),
    Call(Call),
    Do(Block),
    While(Expr, Block),
    Repeat(Block, Expr),
    If(Vec<(Expr, Block)>, Block),
    NumFor {
        slot: u32,
        from: Expr,
        to: Expr,
        step: Option<Expr>,
        body: Block,
        line: u32,
    },
    GenFor {
        slots: Vec<u32>,
        exprs: Vec<Expr>,
        body: Block,
        line: u32,
    },
    LocalFunction(u32, Rc<Proto>),
    Return(Vec<Expr>),
    Break,
}

/// Where a closure finds a captured variable when it is created.
#[derive(Debug, Clone, Copy)]
pub enum Capture {
    Local(u32),
    Up(u32),
}

#[derive(Debug)]
pub struct Proto {
    pub file: Rc<str>,
    pub params: u32,
    pub varargs: bool,
    /// For every local variable: is it captured by a closure?
    pub slots: Vec<bool>,
    pub captures: Vec<Capture>,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Name(Rc<str>),
    Str(Rc<str>),
    Int(i64),
    Num(f64),
    /// Keywords and punctuation.
    Op(&'static str),
    End,
}

const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];
/// Longest first, so that `...` is not read as `..`.
const PUNCTUATION: [&str; 33] = [
    "...", "..", "==", "~=", "<=", ">=", "//", "::", "<<", ">>", "+", "-", "*", "/", "%", "^", "#",
    "&", "~", "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", ".",
];

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    line: u32,
    file: Rc<str>,
}

impl Lexer<'_> {
    fn error<T>(&self, message: impl Into<String>) -> Result<T, LuaError> {
        Err(LuaError::new(&self.file, self.line, message))
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.src.get(self.pos + ahead).copied().unwrap_or(0)
    }

    /// `[[`, `[=[` …: the number of `=`, if a long bracket starts here.
    fn long_bracket(&self) -> Option<usize> {
        let level = self.src[self.pos + 1..]
            .iter()
            .take_while(|&&c| c == b'=')
            .count();
        (self.peek(0) == b'[' && self.peek(1 + level) == b'[').then_some(level)
    }

    fn long_string(&mut self, level: usize) -> Result<&[u8], LuaError> {
        self.pos += level + 2;
        if self.peek(0) == b'\r' {
            self.pos += 1;
        }
        if self.peek(0) == b'\n' {
            self.pos += 1;
            self.line += 1;
        }
        let start = self.pos;
        while self.pos < self.src.len() {
            let rest = &self.src[self.pos..];
            if rest[0] == b']'
                && rest.len() >= level + 2
                && rest[1..=level].iter().all(|&c| c == b'=')
                && rest[level + 1] == b']'
            {
                let text = &self.src[start..self.pos];
                self.pos += level + 2;
                return Ok(text);
            }
            if rest[0] == b'\n' {
                self.line += 1;
            }
            self.pos += 1;
        }
        self.error("unfinished long string or comment")
    }

    fn skip_space(&mut self) -> Result<(), LuaError> {
        loop {
            match self.peek(0) {
                b'\n' => {
                    self.line += 1;
                    self.pos += 1;
                }
                b' ' | b'\t' | b'\r' | 11 | 12 => self.pos += 1,
                b'-' if self.peek(1) == b'-' => {
                    self.pos += 2;
                    match self.peek(0) == b'[' {
                        true if self.long_bracket().is_some() => {
                            let level = self.long_bracket().unwrap_or(0);
                            self.long_string(level)?;
                        }
                        _ => {
                            while self.pos < self.src.len() && self.src[self.pos] != b'\n' {
                                self.pos += 1;
                            }
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn quoted(&mut self, quote: u8) -> Result<Tok, LuaError> {
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            let c = self.peek(0);
            if self.pos >= self.src.len() || c == b'\n' {
                return self.error("unfinished string");
            }
            self.pos += 1;
            if c == quote {
                return Ok(Tok::Str(lossy(&out)));
            }
            if c != b'\\' {
                out.push(c);
                continue;
            }
            let e = self.peek(0);
            self.pos += 1;
            match e {
                b'n' => out.push(b'\n'),
                b't' => out.push(b'\t'),
                b'r' => out.push(b'\r'),
                b'a' => out.push(7),
                b'b' => out.push(8),
                b'f' => out.push(12),
                b'v' => out.push(11),
                b'\\' | b'"' | b'\'' => out.push(e),
                b'\n' => {
                    self.line += 1;
                    out.push(b'\n');
                }
                b'z' => {
                    while self.peek(0).is_ascii_whitespace() {
                        if self.peek(0) == b'\n' {
                            self.line += 1;
                        }
                        self.pos += 1;
                    }
                }
                b'x' => {
                    let hex = self.src.get(self.pos..self.pos + 2);
                    let hex = hex.and_then(|h| std::str::from_utf8(h).ok());
                    match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                        Some(b) => out.push(b),
                        None => return self.error("bad \\x escape"),
                    }
                    self.pos += 2;
                }
                b'u' => {
                    let rest = &self.src[self.pos..];
                    let end = rest.iter().take(10).position(|&c| c == b'}');
                    let code = end.filter(|_| rest[0] == b'{');
                    let code = code.and_then(|end| std::str::from_utf8(&rest[1..end]).ok());
                    let code = code.and_then(|h| u32::from_str_radix(h, 16).ok());
                    match code.and_then(char::from_u32) {
                        Some(c) => out.extend(c.to_string().bytes()),
                        None => return self.error("bad \\u escape"),
                    }
                    self.pos += end.unwrap_or(0) + 1;
                }
                b'0'..=b'9' => {
                    let mut n = u32::from(e - b'0');
                    for _ in 0..2 {
                        if self.peek(0).is_ascii_digit() {
                            n = n * 10 + u32::from(self.peek(0) - b'0');
                            self.pos += 1;
                        }
                    }
                    match u8::try_from(n) {
                        Ok(b) => out.push(b),
                        Err(_) => return self.error("bad decimal escape"),
                    }
                }
                _ => return self.error("bad escape in a string"),
            }
        }
    }

    fn next(&mut self) -> Result<Tok, LuaError> {
        self.skip_space()?;
        if self.pos >= self.src.len() {
            return Ok(Tok::End);
        }
        let c = self.peek(0);
        let start = self.pos;
        if c.is_ascii_alphabetic() || c == b'_' {
            while self.peek(0).is_ascii_alphanumeric() || self.peek(0) == b'_' {
                self.pos += 1;
            }
            let word = lossy(&self.src[start..self.pos]);
            return Ok(match KEYWORDS.iter().find(|&&k| k == &*word) {
                Some(k) => Tok::Op(k),
                None => Tok::Name(word),
            });
        }
        if c.is_ascii_digit() || c == b'.' && self.peek(1).is_ascii_digit() {
            let hex = c == b'0' && matches!(self.peek(1), b'x' | b'X');
            loop {
                let c = self.peek(0);
                let sign = matches!(c, b'+' | b'-')
                    && !hex
                    && self.pos > start
                    && matches!(self.src[self.pos - 1], b'e' | b'E');
                if !(c.is_ascii_alphanumeric() || c == b'.' || sign) {
                    break;
                }
                self.pos += 1;
            }
            let text = lossy(&self.src[start..self.pos]);
            return match number(&text) {
                Some(Number::Int(i)) => Ok(Tok::Int(i)),
                Some(Number::Num(n)) => Ok(Tok::Num(n)),
                None => self.error(format!("malformed number '{text}'")),
            };
        }
        if c == b'"' || c == b'\'' {
            return self.quoted(c);
        }
        if c == b'['
            && let Some(level) = self.long_bracket()
        {
            return Ok(Tok::Str(lossy(self.long_string(level)?)));
        }
        let rest = &self.src[self.pos..];
        match PUNCTUATION.iter().find(|p| rest.starts_with(p.as_bytes())) {
            Some(p) => {
                self.pos += p.len();
                Ok(Tok::Op(p))
            }
            None => self.error(format!("unexpected character '{}'", char::from(c))),
        }
    }
}

fn lossy(bytes: &[u8]) -> Rc<str> {
    String::from_utf8_lossy(bytes).into()
}

pub enum Number {
    Int(i64),
    Num(f64),
}

/// A number as Lua writes it, without surrounding space.
pub fn number(text: &str) -> Option<Number> {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        // Hexadecimal integers wrap around; hexadecimal fractions are not used.
        if hex.is_empty() || hex.len() > 16 {
            return None;
        }
        return u64::from_str_radix(hex, 16)
            .ok()
            .map(|n| Number::Int(n as i64));
    }
    if !text.bytes().next()?.is_ascii_digit() && !text.starts_with('.') {
        return None;
    }
    if text.bytes().all(|c| c.is_ascii_digit())
        && let Ok(i) = text.parse()
    {
        return Some(Number::Int(i));
    }
    let valid = |c: u8| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-');
    if !text.bytes().all(valid) {
        return None;
    }
    text.parse().ok().map(Number::Num)
}

struct Local {
    name: Rc<str>,
    slot: u32,
}

/// The function being parsed.
struct Func {
    locals: Vec<Local>,
    slots: Vec<bool>,
    ups: Vec<(Rc<str>, Capture)>,
    varargs: bool,
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    tok: Tok,
    /// Line of `tok`.
    line: u32,
    ahead: Option<(Tok, u32)>,
    funcs: Vec<Func>,
    nesting: u32,
}

/// Parses a file. The result is a function without parameters.
pub fn parse(file: &str, source: &str) -> Result<Rc<Proto>, LuaError> {
    let file: Rc<str> = file.into();
    if source.len() > MAX_SOURCE {
        return Err(LuaError::new(&file, 0, "file too large"));
    }
    let mut lexer = Lexer {
        src: source.as_bytes(),
        pos: 0,
        line: 1,
        file: file.clone(),
    };
    if source.starts_with('\u{feff}') {
        lexer.pos = 3;
    }
    let tok = lexer.next()?;
    let mut p = Parser {
        line: lexer.line,
        lexer,
        tok,
        ahead: None,
        funcs: Vec::new(),
        nesting: 0,
    };
    p.funcs.push(Func {
        locals: Vec::new(),
        slots: Vec::new(),
        ups: Vec::new(),
        varargs: true,
    });
    let body = p.block()?;
    if p.tok != Tok::End {
        return p.error("unexpected end of a block");
    }
    Ok(Rc::new(p.finish(0, body)))
}

impl Parser<'_> {
    fn error<T>(&self, message: impl Into<String>) -> Result<T, LuaError> {
        Err(LuaError::new(&self.lexer.file, self.line, message))
    }

    fn advance(&mut self) -> Result<Tok, LuaError> {
        let (tok, line) = match self.ahead.take() {
            Some(next) => next,
            None => (self.lexer.next()?, self.lexer.line),
        };
        self.line = line;
        Ok(std::mem::replace(&mut self.tok, tok))
    }

    fn look_ahead(&mut self) -> Result<&Tok, LuaError> {
        if self.ahead.is_none() {
            let tok = self.lexer.next()?;
            self.ahead = Some((tok, self.lexer.line));
        }
        Ok(self.ahead.as_ref().map_or(&Tok::End, |a| &a.0))
    }

    fn is(&self, op: &str) -> bool {
        matches!(self.tok, Tok::Op(o) if o == op)
    }

    fn accept(&mut self, op: &str) -> Result<bool, LuaError> {
        let found = self.is(op);
        if found {
            self.advance()?;
        }
        Ok(found)
    }

    fn expect(&mut self, op: &str) -> Result<(), LuaError> {
        match self.accept(op)? {
            true => Ok(()),
            false => self.error(format!("'{op}' expected near {}", self.near())),
        }
    }

    fn near(&self) -> String {
        match &self.tok {
            Tok::Name(n) => format!("'{n}'"),
            Tok::Str(_) => "a string".into(),
            Tok::Int(i) => format!("'{i}'"),
            Tok::Num(n) => format!("'{n}'"),
            Tok::Op(o) => format!("'{o}'"),
            Tok::End => "the end of the file".into(),
        }
    }

    fn name(&mut self) -> Result<Rc<str>, LuaError> {
        match self.advance()? {
            Tok::Name(name) => Ok(name),
            _ => self.error("name expected"),
        }
    }

    fn nested<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, LuaError>,
    ) -> Result<T, LuaError> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            return self.error("nested too deeply");
        }
        let result = f(self);
        self.nesting -= 1;
        result
    }

    fn func(&mut self) -> &mut Func {
        self.funcs.last_mut().expect("the file is a function")
    }

    fn declare(&mut self, name: Rc<str>) -> u32 {
        let func = self.func();
        let slot = func.slots.len() as u32;
        func.slots.push(false);
        func.locals.push(Local { name, slot });
        slot
    }

    /// The variable in the function `level`, captured from outside if needed.
    fn resolve(&mut self, level: usize, name: &str) -> Option<Capture> {
        let func = &self.funcs[level];
        if let Some(local) = func.locals.iter().rev().find(|l| &*l.name == name) {
            return Some(Capture::Local(local.slot));
        }
        if let Some(i) = func.ups.iter().position(|u| &*u.0 == name) {
            return Some(Capture::Up(i as u32));
        }
        let outer = self.resolve(level.checked_sub(1)?, name)?;
        if let Capture::Local(slot) = outer {
            self.funcs[level - 1].slots[slot as usize] = true;
        }
        let ups = &mut self.funcs[level].ups;
        ups.push((name.into(), outer));
        Some(Capture::Up(ups.len() as u32 - 1))
    }

    fn variable(&mut self, name: Rc<str>) -> Expr {
        match self.resolve(self.funcs.len() - 1, &name) {
            Some(Capture::Local(slot)) => Expr::Local(slot),
            Some(Capture::Up(up)) => Expr::Up(up),
            None => Expr::Global(name),
        }
    }

    fn finish(&mut self, params: u32, body: Block) -> Proto {
        let func = self.funcs.pop().expect("pushed by the caller");
        Proto {
            file: self.lexer.file.clone(),
            params,
            varargs: func.varargs,
            slots: func.slots,
            captures: func.ups.into_iter().map(|u| u.1).collect(),
            body,
        }
    }

    /// Statements up to the end of the block; its locals end with it.
    fn block(&mut self) -> Result<Block, LuaError> {
        let visible = self.func().locals.len();
        let body = self.nested(|p| p.statements())?;
        self.func().locals.truncate(visible);
        Ok(body)
    }

    fn statements(&mut self) -> Result<Block, LuaError> {
        let mut out = Vec::new();
        loop {
            while self.accept(";")? {}
            if ["end", "else", "elseif", "until"]
                .iter()
                .any(|o| self.is(o))
                || self.tok == Tok::End
            {
                return Ok(out);
            }
            if self.accept("return")? {
                let ends = ["end", "else", "elseif", "until", ";"];
                let empty = ends.iter().any(|o| self.is(o)) || self.tok == Tok::End;
                let values = match empty {
                    true => Vec::new(),
                    false => self.expressions()?,
                };
                while self.accept(";")? {}
                out.push(Stat::Return(values));
                return Ok(out);
            }
            let stat = self.statement()?;
            out.push(stat);
        }
    }

    fn statement(&mut self) -> Result<Stat, LuaError> {
        let line = self.line;
        if self.accept("if")? {
            let mut arms = Vec::new();
            let mut otherwise = Vec::new();
            let cond = self.expr()?;
            self.expect("then")?;
            arms.push((cond, self.block()?));
            loop {
                if self.accept("elseif")? {
                    let cond = self.expr()?;
                    self.expect("then")?;
                    arms.push((cond, self.block()?));
                } else if self.accept("else")? {
                    otherwise = self.block()?;
                    self.expect("end")?;
                    break;
                } else {
                    self.expect("end")?;
                    break;
                }
            }
            return Ok(Stat::If(arms, otherwise));
        }
        if self.accept("while")? {
            let cond = self.expr()?;
            self.expect("do")?;
            let body = self.block()?;
            self.expect("end")?;
            return Ok(Stat::While(cond, body));
        }
        if self.accept("do")? {
            let body = self.block()?;
            self.expect("end")?;
            return Ok(Stat::Do(body));
        }
        if self.accept("repeat")? {
            // The condition still sees the locals of the block.
            let visible = self.func().locals.len();
            let body = self.nested(|p| p.statements())?;
            self.expect("until")?;
            let cond = self.expr()?;
            self.func().locals.truncate(visible);
            return Ok(Stat::Repeat(body, cond));
        }
        if self.accept("for")? {
            return self.for_loop(line);
        }
        if self.accept("function")? {
            let first = self.name()?;
            let mut target = self.variable(first);
            let mut method = false;
            while !method && (self.is(".") || self.is(":")) {
                method = self.is(":");
                self.advance()?;
                let key = Expr::Str(self.name()?);
                target = Expr::Index(Box::new((target, key)), line);
            }
            let function = Expr::Function(self.function(method)?);
            return Ok(Stat::Assign(vec![target], vec![function]));
        }
        if self.accept("local")? {
            if self.accept("function")? {
                let name = self.name()?;
                let slot = self.declare(name);
                return Ok(Stat::LocalFunction(slot, self.function(false)?));
            }
            let mut names = vec![self.name()?];
            while self.accept(",")? {
                names.push(self.name()?);
            }
            let values = match self.accept("=")? {
                true => self.expressions()?,
                false => Vec::new(),
            };
            // Declared after the values: `local x = x` reads the outer one.
            let slots = names.into_iter().map(|n| self.declare(n)).collect();
            return Ok(Stat::Local(slots, values));
        }
        if self.accept("break")? {
            return Ok(Stat::Break);
        }
        if self.is("goto") || self.is("::") {
            return self.error("goto is not supported");
        }

        let first = self.suffixed()?;
        if self.is("=") || self.is(",") {
            let mut targets = vec![first];
            while self.accept(",")? {
                targets.push(self.suffixed()?);
            }
            self.expect("=")?;
            let values = self.expressions()?;
            let assignable = |e: &Expr| {
                matches!(
                    e,
                    Expr::Local(_) | Expr::Up(_) | Expr::Global(_) | Expr::Index(..)
                )
            };
            return match targets.iter().all(assignable) {
                true => Ok(Stat::Assign(targets, values)),
                false => self.error("cannot assign to this expression"),
            };
        }
        match first {
            Expr::Call(call) => Ok(Stat::Call(*call)),
            _ => self.error(format!("syntax error near {}", self.near())),
        }
    }

    fn for_loop(&mut self, line: u32) -> Result<Stat, LuaError> {
        let mut names = vec![self.name()?];
        if self.accept("=")? {
            let from = self.expr()?;
            self.expect(",")?;
            let to = self.expr()?;
            let step = match self.accept(",")? {
                true => Some(self.expr()?),
                false => None,
            };
            self.expect("do")?;
            let visible = self.func().locals.len();
            let slot = self.declare(names.remove(0));
            let body = self.block()?;
            self.func().locals.truncate(visible);
            self.expect("end")?;
            return Ok(Stat::NumFor {
                slot,
                from,
                to,
                step,
                body,
                line,
            });
        }
        while self.accept(",")? {
            names.push(self.name()?);
        }
        self.expect("in")?;
        let exprs = self.expressions()?;
        self.expect("do")?;
        let visible = self.func().locals.len();
        let slots = names.into_iter().map(|n| self.declare(n)).collect();
        let body = self.block()?;
        self.func().locals.truncate(visible);
        self.expect("end")?;
        Ok(Stat::GenFor {
            slots,
            exprs,
            body,
            line,
        })
    }

    /// Parameters and body, after `function` and its name.
    fn function(&mut self, method: bool) -> Result<Rc<Proto>, LuaError> {
        self.funcs.push(Func {
            locals: Vec::new(),
            slots: Vec::new(),
            ups: Vec::new(),
            varargs: false,
        });
        if method {
            self.declare("self".into());
        }
        self.expect("(")?;
        while !self.is(")") {
            if self.accept("...")? {
                self.func().varargs = true;
                break;
            }
            let name = self.name()?;
            self.declare(name);
            if !self.accept(",")? {
                break;
            }
        }
        self.expect(")")?;
        let params = self.func().slots.len() as u32;
        let body = self.block()?;
        self.expect("end")?;
        Ok(Rc::new(self.finish(params, body)))
    }

    fn expressions(&mut self) -> Result<Vec<Expr>, LuaError> {
        let mut out = vec![self.expr()?];
        while self.accept(",")? {
            out.push(self.expr()?);
        }
        Ok(out)
    }

    fn expr(&mut self) -> Result<Expr, LuaError> {
        self.binary(0)
    }

    /// Operators that bind tighter than `limit`.
    fn binary(&mut self, limit: u8) -> Result<Expr, LuaError> {
        self.nested(|p| {
            let line = p.line;
            let unary = match p.tok {
                Tok::Op("not") => Some(UnOp::Not),
                Tok::Op("-") => Some(UnOp::Neg),
                Tok::Op("#") => Some(UnOp::Len),
                Tok::Op("~") => Some(UnOp::BitNot),
                _ => None,
            };
            let mut left = match unary {
                Some(op) => {
                    p.advance()?;
                    Expr::Unary(op, Box::new(p.binary(12)?), line)
                }
                None => p.simple()?,
            };
            let mut chain = 0;
            while let Tok::Op(op) = p.tok {
                let Some((left_power, right_power)) = power(op) else {
                    break;
                };
                if left_power <= limit {
                    break;
                }
                // A chain `a + b + c` is a tree that leans to the left.
                chain += 1;
                if chain + p.nesting > MAX_NESTING {
                    return p.error("nested too deeply");
                }
                let line = p.line;
                p.advance()?;
                if op == ".." {
                    let mut parts = vec![left, p.binary(9)?];
                    while p.accept("..")? {
                        parts.push(p.binary(9)?);
                    }
                    left = Expr::Concat(parts, line);
                    continue;
                }
                let right = p.binary(right_power)?;
                let sides = Box::new((left, right));
                left = match op {
                    "and" => Expr::And(sides),
                    "or" => Expr::Or(sides),
                    _ => Expr::Binary(binary_op(op), sides, line),
                };
            }
            Ok(left)
        })
    }

    fn simple(&mut self) -> Result<Expr, LuaError> {
        let expr = match &self.tok {
            Tok::Int(i) => Expr::Int(*i),
            Tok::Num(n) => Expr::Num(*n),
            Tok::Str(s) => Expr::Str(s.clone()),
            Tok::Op("nil") => Expr::Nil,
            Tok::Op("true") => Expr::True,
            Tok::Op("false") => Expr::False,
            Tok::Op("...") => match self.funcs.last().is_some_and(|f| f.varargs) {
                true => Expr::VarArgs,
                false => return self.error("'...' outside a function with '...'"),
            },
            Tok::Op("{") => return self.table(),
            Tok::Op("function") => {
                self.advance()?;
                return Ok(Expr::Function(self.function(false)?));
            }
            _ => return self.suffixed(),
        };
        self.advance()?;
        Ok(expr)
    }

    fn table(&mut self) -> Result<Expr, LuaError> {
        let line = self.line;
        self.expect("{")?;
        let mut entries = Vec::new();
        while !self.is("}") {
            if self.accept("[")? {
                let key = self.expr()?;
                self.expect("]")?;
                self.expect("=")?;
                entries.push((Some(key), self.expr()?));
            } else if matches!(self.tok, Tok::Name(_)) && *self.look_ahead()? == Tok::Op("=") {
                let key = Expr::Str(self.name()?);
                self.advance()?;
                entries.push((Some(key), self.expr()?));
            } else {
                entries.push((None, self.expr()?));
            }
            if !(self.accept(",")? || self.accept(";")?) {
                break;
            }
        }
        self.expect("}")?;
        Ok(Expr::Table(entries, line))
    }

    /// A name or `(…)` with any number of `.x`, `[x]`, `:x()` and calls.
    fn suffixed(&mut self) -> Result<Expr, LuaError> {
        let mut expr = if self.accept("(")? {
            let inner = self.expr()?;
            self.expect(")")?;
            Expr::Paren(Box::new(inner))
        } else {
            match &self.tok {
                Tok::Name(name) => {
                    let name = name.clone();
                    let variable = self.variable(name);
                    self.advance()?;
                    variable
                }
                _ => return self.error(format!("unexpected {}", self.near())),
            }
        };
        let mut chain = 0;
        loop {
            chain += 1;
            if chain + self.nesting > MAX_NESTING {
                return self.error("nested too deeply");
            }
            let line = self.line;
            let mut method = None;
            if self.accept(".")? {
                let key = Expr::Str(self.name()?);
                expr = Expr::Index(Box::new((expr, key)), line);
                continue;
            }
            if self.accept("[")? {
                let key = self.expr()?;
                self.expect("]")?;
                expr = Expr::Index(Box::new((expr, key)), line);
                continue;
            }
            if self.accept(":")? {
                method = Some(self.name()?);
            }
            let args = match &self.tok {
                Tok::Str(s) => {
                    let s = s.clone();
                    self.advance()?;
                    vec![Expr::Str(s)]
                }
                Tok::Op("{") => vec![self.table()?],
                Tok::Op("(") => {
                    self.advance()?;
                    let args = match self.is(")") {
                        true => Vec::new(),
                        false => self.expressions()?,
                    };
                    self.expect(")")?;
                    args
                }
                _ if method.is_some() => return self.error("arguments expected"),
                _ => return Ok(expr),
            };
            expr = Expr::Call(Box::new(Call {
                func: expr,
                method,
                args,
                line,
            }));
        }
    }
}

/// Binding power to the left and right, as in the Lua manual.
fn power(op: &str) -> Option<(u8, u8)> {
    Some(match op {
        "or" => (1, 1),
        "and" => (2, 2),
        "<" | ">" | "<=" | ">=" | "~=" | "==" => (3, 3),
        "|" => (4, 4),
        "~" => (5, 5),
        "&" => (6, 6),
        "<<" | ">>" => (7, 7),
        ".." => (9, 9),
        "+" | "-" => (10, 10),
        "*" | "/" | "//" | "%" => (11, 11),
        "^" => (14, 13),
        _ => return None,
    })
}

fn binary_op(op: &str) -> BinOp {
    match op {
        "+" => BinOp::Add,
        "-" => BinOp::Sub,
        "*" => BinOp::Mul,
        "/" => BinOp::Div,
        "//" => BinOp::IDiv,
        "%" => BinOp::Mod,
        "^" => BinOp::Pow,
        "==" => BinOp::Eq,
        "~=" => BinOp::Ne,
        "<" => BinOp::Lt,
        "<=" => BinOp::Le,
        ">" => BinOp::Gt,
        ">=" => BinOp::Ge,
        "&" => BinOp::BitAnd,
        "|" => BinOp::BitOr,
        "~" => BinOp::BitXor,
        "<<" => BinOp::Shl,
        _ => BinOp::Shr,
    }
}
