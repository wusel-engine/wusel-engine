//! Parser for the Lua 3.2 dialect: source → resolved AST (locals become
//! frame slots, `%name` upvalues are bound to the enclosing function).
//!
//! Operator precedence is the 3.2 one (lowest first): `and or` (same
//! level, left associative) · comparisons · `..` (right) · `+ -` · `* /` ·
//! unary `not -` · `^` (right).

use crate::lexer::{Lexer, Tok};
use crate::value::LStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug)]
pub enum Expr {
    Nil,
    Num(f64),
    Str(LStr),
    Local(u16),
    Upval(u16),
    Global(LStr),
    Index(Box<Expr>, Box<Expr>, u32),
    Call(Box<CallExpr>),
    Function(u32),
    /// Fields: `None` key = positional item.
    Table(Vec<(Option<Expr>, Expr)>, u32),
    Bin(BinOp, Box<Expr>, Box<Expr>, u32),
    Not(Box<Expr>),
    Neg(Box<Expr>, u32),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// Parenthesised expression (truncated to one value).
    Paren(Box<Expr>),
}

impl Expr {
    pub fn is_multi(&self) -> bool {
        matches!(self, Expr::Call(_))
    }
}

#[derive(Debug)]
pub struct CallExpr {
    pub func: Expr,
    /// `obj:name(args)`.
    pub method: Option<LStr>,
    pub args: Vec<Expr>,
    pub line: u32,
}

#[derive(Debug)]
pub enum Target {
    Local(u16),
    Global(LStr),
    Index(Expr, Expr),
}

#[derive(Debug)]
pub enum Stat {
    Assign {
        targets: Vec<Target>,
        values: Vec<Expr>,
        line: u32,
    },
    Local {
        slots: Vec<u16>,
        values: Vec<Expr>,
        line: u32,
    },
    Call(CallExpr),
    If {
        arms: Vec<(Expr, Block)>,
        els: Option<Block>,
        line: u32,
    },
    While {
        cond: Expr,
        body: Block,
        line: u32,
    },
    Repeat {
        body: Block,
        cond: Expr,
        line: u32,
    },
    Do(Block),
    Return(Vec<Expr>, u32),
}

pub type Block = Vec<Stat>;

#[derive(Debug)]
pub enum UpvalSrc {
    Local(u16),
    Global(LStr),
}

#[derive(Debug)]
pub struct Proto {
    pub nparams: u16,
    pub vararg: bool,
    /// Number of local slots (params first, then `arg` if vararg).
    pub nslots: u16,
    pub upvals: Vec<UpvalSrc>,
    pub body: Block,
    pub name: String,
    pub line: u32,
}

/// A parsed chunk: prototype 0 is the main chunk.
#[derive(Debug)]
pub struct Compiled {
    pub protos: Vec<Proto>,
}

#[derive(Debug, Clone)]
pub struct SyntaxError {
    pub line: u32,
    pub msg: String,
}

type PResult<T> = Result<T, SyntaxError>;

struct FuncState {
    actives: Vec<(LStr, u16)>,
    nslots: u16,
    upvals: Vec<(LStr, UpvalSrc)>,
}

impl FuncState {
    fn new() -> Self {
        FuncState {
            actives: Vec::new(),
            nslots: 0,
            upvals: Vec::new(),
        }
    }

    fn find_local(&self, name: &LStr) -> Option<u16> {
        self.actives
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|&(_, s)| s)
    }

    fn activate(&mut self, name: LStr) -> u16 {
        let slot = self.actives.len() as u16;
        self.actives.push((name, slot));
        self.nslots = self.nslots.max(slot + 1);
        slot
    }
}

pub struct Parser<'a> {
    lex: Lexer<'a>,
    tok: Tok,
    line: u32,
    ahead: Option<(Tok, u32)>,
    funcs: Vec<FuncState>,
    protos: Vec<Option<Proto>>,
}

pub fn parse(src: &[u8]) -> Result<Compiled, SyntaxError> {
    let mut p = Parser {
        lex: Lexer::new(src),
        tok: Tok::Eof,
        line: 1,
        ahead: None,
        funcs: vec![FuncState::new()],
        protos: vec![None],
    };
    p.advance()?;
    let body = p.block()?;
    if p.tok != Tok::Eof {
        return p.error_near("`<eof>' expected");
    }
    let fs = p.funcs.pop().unwrap();
    p.protos[0] = Some(Proto {
        nparams: 0,
        vararg: false,
        nslots: fs.nslots,
        upvals: Vec::new(),
        body,
        name: "main chunk".into(),
        line: 0,
    });
    Ok(Compiled {
        protos: p.protos.into_iter().map(Option::unwrap).collect(),
    })
}

fn block_follow(t: &Tok) -> bool {
    matches!(
        t,
        Tok::Else | Tok::Elseif | Tok::End | Tok::Until | Tok::Eof
    )
}

impl<'a> Parser<'a> {
    fn advance(&mut self) -> PResult<()> {
        let (t, l) = match self.ahead.take() {
            Some(x) => x,
            None => self
                .lex
                .next_token()
                .map_err(|(line, msg)| SyntaxError { line, msg })?,
        };
        self.tok = t;
        self.line = l;
        Ok(())
    }

    fn error_near<T>(&self, msg: &str) -> PResult<T> {
        Err(SyntaxError {
            line: self.line,
            msg: format!("{msg}; last token read: {}", self.tok.describe()),
        })
    }

    fn check(&mut self, t: Tok) -> PResult<()> {
        if self.tok == t {
            self.advance()
        } else {
            self.error_near(&format!("{} expected", t.describe()))
        }
    }

    fn check_match(&mut self, what: Tok, who: Tok, line: u32) -> PResult<()> {
        if self.tok == what {
            return self.advance();
        }
        if line == self.line {
            self.error_near(&format!("{} expected", what.describe()))
        } else {
            self.error_near(&format!(
                "{} expected (to close {} at line {line})",
                what.describe(),
                who.describe()
            ))
        }
    }

    fn name(&mut self) -> PResult<LStr> {
        if let Tok::Name(n) = &self.tok {
            let n = n.clone();
            self.advance()?;
            Ok(n)
        } else {
            self.error_near("<name> expected")
        }
    }

    fn fs(&mut self) -> &mut FuncState {
        self.funcs.last_mut().unwrap()
    }

    fn block(&mut self) -> PResult<Block> {
        let saved = self.fs().actives.len();
        let mut out = Vec::new();
        while !block_follow(&self.tok) {
            if self.tok == Tok::Return {
                let line = self.line;
                self.advance()?;
                let vals = if block_follow(&self.tok) || self.tok == Tok::Semi {
                    Vec::new()
                } else {
                    self.explist()?
                };
                if self.tok == Tok::Semi {
                    self.advance()?;
                }
                out.push(Stat::Return(vals, line));
                if !block_follow(&self.tok) {
                    return self.error_near("`end' expected (return must be the last statement)");
                }
                break;
            }
            out.push(self.statement()?);
            if self.tok == Tok::Semi {
                self.advance()?;
            }
        }
        self.fs().actives.truncate(saved);
        Ok(out)
    }

    fn statement(&mut self) -> PResult<Stat> {
        let line = self.line;
        match self.tok {
            Tok::If => {
                self.advance()?;
                let mut arms = Vec::new();
                let cond = self.expr()?;
                self.check(Tok::Then)?;
                let body = self.block()?;
                arms.push((cond, body));
                let mut els = None;
                loop {
                    match self.tok {
                        Tok::Elseif => {
                            self.advance()?;
                            let c = self.expr()?;
                            self.check(Tok::Then)?;
                            let b = self.block()?;
                            arms.push((c, b));
                        }
                        Tok::Else => {
                            self.advance()?;
                            els = Some(self.block()?);
                            self.check_match(Tok::End, Tok::If, line)?;
                            break;
                        }
                        _ => {
                            self.check_match(Tok::End, Tok::If, line)?;
                            break;
                        }
                    }
                }
                Ok(Stat::If { arms, els, line })
            }
            Tok::While => {
                self.advance()?;
                let cond = self.expr()?;
                self.check(Tok::Do)?;
                let body = self.block()?;
                self.check_match(Tok::End, Tok::While, line)?;
                Ok(Stat::While { cond, body, line })
            }
            Tok::Repeat => {
                self.advance()?;
                let body = self.block()?;
                self.check_match(Tok::Until, Tok::Repeat, line)?;
                let cond = self.expr()?;
                Ok(Stat::Repeat { body, cond, line })
            }
            Tok::Do => {
                self.advance()?;
                let b = self.block()?;
                self.check_match(Tok::End, Tok::Do, line)?;
                Ok(Stat::Do(b))
            }
            Tok::Function => self.func_stat(),
            Tok::Local => {
                self.advance()?;
                let mut names = vec![self.name()?];
                while self.tok == Tok::Comma {
                    self.advance()?;
                    names.push(self.name()?);
                }
                let values = if self.tok == Tok::Assign {
                    self.advance()?;
                    self.explist()?
                } else {
                    Vec::new()
                };
                let slots = names.into_iter().map(|n| self.fs().activate(n)).collect();
                Ok(Stat::Local {
                    slots,
                    values,
                    line,
                })
            }
            _ => self.expr_stat(),
        }
    }

    fn func_stat(&mut self) -> PResult<Stat> {
        let line = self.line;
        self.advance()?;
        let first = self.name()?;
        let mut full = first.to_string_lossy();
        let mut target_expr = self.single_var(first);
        let mut keys: Vec<LStr> = Vec::new();
        let mut method = false;
        loop {
            match self.tok {
                Tok::Dot => {
                    self.advance()?;
                    let k = self.name()?;
                    full.push('.');
                    full.push_str(&k.to_string_lossy());
                    keys.push(k);
                }
                Tok::Colon => {
                    self.advance()?;
                    let k = self.name()?;
                    full.push(':');
                    full.push_str(&k.to_string_lossy());
                    keys.push(k);
                    method = true;
                    break;
                }
                _ => break,
            }
        }
        let f = self.body(method, full, line)?;
        let target = if let Some(last) = keys.pop() {
            for k in keys {
                target_expr = Expr::Index(Box::new(target_expr), Box::new(Expr::Str(k)), line);
            }
            Target::Index(target_expr, Expr::Str(last))
        } else {
            match target_expr {
                Expr::Local(s) => Target::Local(s),
                Expr::Global(n) => Target::Global(n),
                _ => unreachable!(),
            }
        };
        Ok(Stat::Assign {
            targets: vec![target],
            values: vec![f],
            line,
        })
    }

    fn single_var(&mut self, n: LStr) -> Expr {
        match self.fs().find_local(&n) {
            Some(s) => Expr::Local(s),
            None => Expr::Global(n),
        }
    }

    /// Function body after the name: `(params) block end`.
    fn body(&mut self, method: bool, name: String, line: u32) -> PResult<Expr> {
        self.funcs.push(FuncState::new());
        if method {
            self.fs().activate("self".into());
        }
        self.check(Tok::LParen)?;
        let mut vararg = false;
        if self.tok != Tok::RParen {
            loop {
                match &self.tok {
                    Tok::Name(n) => {
                        let n = n.clone();
                        self.advance()?;
                        self.fs().activate(n);
                    }
                    Tok::Dots => {
                        self.advance()?;
                        vararg = true;
                        break;
                    }
                    _ => return self.error_near("<name> or `...' expected"),
                }
                if self.tok == Tok::Comma {
                    self.advance()?;
                } else {
                    break;
                }
            }
        }
        let nparams = self.fs().actives.len() as u16;
        if vararg {
            self.fs().activate("arg".into());
        }
        self.check(Tok::RParen)?;
        let body = self.block()?;
        self.check_match(Tok::End, Tok::Function, line)?;
        let fs = self.funcs.pop().unwrap();
        let idx = self.protos.len();
        self.protos.push(Some(Proto {
            nparams,
            vararg,
            nslots: fs.nslots,
            upvals: fs.upvals.into_iter().map(|u| u.1).collect(),
            body,
            name,
            line,
        }));
        Ok(Expr::Function(idx as u32))
    }

    fn expr_stat(&mut self) -> PResult<Stat> {
        let line = self.line;
        let e = self.suffixed_exp()?;
        if self.tok == Tok::Assign || self.tok == Tok::Comma {
            let mut targets = vec![self.to_target(e)?];
            while self.tok == Tok::Comma {
                self.advance()?;
                let e = self.suffixed_exp()?;
                targets.push(self.to_target(e)?);
            }
            self.check(Tok::Assign)?;
            let values = self.explist()?;
            return Ok(Stat::Assign {
                targets,
                values,
                line,
            });
        }
        match e {
            Expr::Call(c) => Ok(Stat::Call(*c)),
            _ => self.error_near("syntax error"),
        }
    }

    fn to_target(&self, e: Expr) -> PResult<Target> {
        match e {
            Expr::Local(s) => Ok(Target::Local(s)),
            Expr::Global(n) => Ok(Target::Global(n)),
            Expr::Index(t, k, _) => Ok(Target::Index(*t, *k)),
            _ => self.error_near("syntax error (cannot assign to this expression)"),
        }
    }

    fn explist(&mut self) -> PResult<Vec<Expr>> {
        let mut v = vec![self.expr()?];
        while self.tok == Tok::Comma {
            self.advance()?;
            v.push(self.expr()?);
        }
        Ok(v)
    }

    fn primary_exp(&mut self) -> PResult<Expr> {
        match &self.tok {
            Tok::Name(n) => {
                let n = n.clone();
                self.advance()?;
                Ok(self.single_var(n))
            }
            Tok::LParen => {
                let line = self.line;
                self.advance()?;
                let e = self.expr()?;
                self.check_match(Tok::RParen, Tok::LParen, line)?;
                Ok(Expr::Paren(Box::new(e)))
            }
            Tok::Percent => {
                self.advance()?;
                let n = self.name()?;
                self.upvalue(n)
            }
            _ => self.error_near("unexpected symbol"),
        }
    }

    /// `%name`: a local of the immediately enclosing function or a global,
    /// captured by value when the closure is created.
    fn upvalue(&mut self, n: LStr) -> PResult<Expr> {
        let depth = self.funcs.len();
        if depth < 2 {
            return self.error_near("cannot access an upvalue at top level");
        }
        if let Some(i) = self.funcs[depth - 1].upvals.iter().position(|u| u.0 == n) {
            return Ok(Expr::Upval(i as u16));
        }
        let src = match self.funcs[depth - 2].find_local(&n) {
            Some(s) => UpvalSrc::Local(s),
            None => {
                if self.funcs[depth - 1].find_local(&n).is_some() {
                    return self.error_near("upvalue must be global or local to the outer scope");
                }
                UpvalSrc::Global(n.clone())
            }
        };
        let f = &mut self.funcs[depth - 1];
        f.upvals.push((n, src));
        Ok(Expr::Upval((f.upvals.len() - 1) as u16))
    }

    fn suffixed_exp(&mut self) -> PResult<Expr> {
        let mut e = self.primary_exp()?;
        loop {
            let line = self.line;
            match &self.tok {
                Tok::Dot => {
                    self.advance()?;
                    let k = self.name()?;
                    e = Expr::Index(Box::new(e), Box::new(Expr::Str(k)), line);
                }
                Tok::LBracket => {
                    self.advance()?;
                    let k = self.expr()?;
                    self.check(Tok::RBracket)?;
                    e = Expr::Index(Box::new(e), Box::new(k), line);
                }
                Tok::Colon => {
                    self.advance()?;
                    let m = self.name()?;
                    let args = self.call_args()?;
                    e = Expr::Call(Box::new(CallExpr {
                        func: e,
                        method: Some(m),
                        args,
                        line,
                    }));
                }
                Tok::LParen | Tok::Str(_) | Tok::LBrace => {
                    let args = self.call_args()?;
                    e = Expr::Call(Box::new(CallExpr {
                        func: e,
                        method: None,
                        args,
                        line,
                    }));
                }
                _ => return Ok(e),
            }
        }
    }

    fn call_args(&mut self) -> PResult<Vec<Expr>> {
        match &self.tok {
            Tok::Str(s) => {
                let s = s.clone();
                self.advance()?;
                Ok(vec![Expr::Str(s)])
            }
            Tok::LBrace => Ok(vec![self.constructor()?]),
            Tok::LParen => {
                let line = self.line;
                self.advance()?;
                let args = if self.tok == Tok::RParen {
                    Vec::new()
                } else {
                    self.explist()?
                };
                self.check_match(Tok::RParen, Tok::LParen, line)?;
                Ok(args)
            }
            _ => self.error_near("function arguments expected"),
        }
    }

    /// Table constructor; positional items, `name = e` and `[k] = e`, in any
    /// order, separated by `,` or `;`.
    fn constructor(&mut self) -> PResult<Expr> {
        let line = self.line;
        self.check(Tok::LBrace)?;
        let mut fields = Vec::new();
        while self.tok != Tok::RBrace {
            match &self.tok {
                Tok::LBracket => {
                    self.advance()?;
                    let k = self.expr()?;
                    self.check(Tok::RBracket)?;
                    self.check(Tok::Assign)?;
                    let v = self.expr()?;
                    fields.push((Some(k), v));
                }
                Tok::Name(n) => {
                    let n = n.clone();
                    // NAME '=' → record field; otherwise an expression.
                    let (t2, l2) = self
                        .lex
                        .next_token()
                        .map_err(|(line, msg)| SyntaxError { line, msg })?;
                    if t2 == Tok::Assign {
                        self.advance()?;
                        let v = self.expr()?;
                        fields.push((Some(Expr::Str(n)), v));
                    } else {
                        self.ahead = Some((t2, l2));
                        let v = self.expr()?;
                        fields.push((None, v));
                    }
                }
                _ => {
                    let v = self.expr()?;
                    fields.push((None, v));
                }
            }
            if self.tok == Tok::Comma || self.tok == Tok::Semi {
                self.advance()?;
            } else {
                break;
            }
        }
        self.check_match(Tok::RBrace, Tok::LBrace, line)?;
        Ok(Expr::Table(fields, line))
    }

    fn simple_exp(&mut self) -> PResult<Expr> {
        let e = match &self.tok {
            Tok::Num(n) => Expr::Num(*n),
            Tok::Str(s) => Expr::Str(s.clone()),
            Tok::Nil => Expr::Nil,
            Tok::LBrace => return self.constructor(),
            Tok::Function => {
                let line = self.line;
                self.advance()?;
                return self.body(false, format!("anonymous function at line {line}"), line);
            }
            _ => return self.suffixed_exp(),
        };
        self.advance()?;
        Ok(e)
    }

    fn expr(&mut self) -> PResult<Expr> {
        self.subexpr(0)
    }

    fn subexpr(&mut self, limit: u8) -> PResult<Expr> {
        const UNARY: u8 = 7;
        let mut e = match self.tok {
            Tok::Not => {
                self.advance()?;
                Expr::Not(Box::new(self.subexpr(UNARY)?))
            }
            Tok::Minus => {
                let line = self.line;
                self.advance()?;
                let o = self.subexpr(UNARY)?;
                match o {
                    Expr::Num(n) => Expr::Num(-n),
                    o => Expr::Neg(Box::new(o), line),
                }
            }
            _ => self.simple_exp()?,
        };
        loop {
            let (left, right) = match self.tok {
                Tok::And | Tok::Or => (1, 1),
                Tok::Eq | Tok::Ne | Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge => (2, 2),
                Tok::Concat => (4, 3),
                Tok::Plus | Tok::Minus => (5, 5),
                Tok::Star | Tok::Slash => (6, 6),
                Tok::Caret => (9, 8),
                _ => break,
            };
            if left <= limit {
                break;
            }
            let op = self.tok.clone();
            let line = self.line;
            self.advance()?;
            let r = self.subexpr(right)?;
            e = match op {
                Tok::And => Expr::And(Box::new(e), Box::new(r)),
                Tok::Or => Expr::Or(Box::new(e), Box::new(r)),
                t => {
                    let op = match t {
                        Tok::Eq => BinOp::Eq,
                        Tok::Ne => BinOp::Ne,
                        Tok::Lt => BinOp::Lt,
                        Tok::Le => BinOp::Le,
                        Tok::Gt => BinOp::Gt,
                        Tok::Ge => BinOp::Ge,
                        Tok::Concat => BinOp::Concat,
                        Tok::Plus => BinOp::Add,
                        Tok::Minus => BinOp::Sub,
                        Tok::Star => BinOp::Mul,
                        Tok::Slash => BinOp::Div,
                        _ => BinOp::Pow,
                    };
                    Expr::Bin(op, Box::new(e), Box::new(r), line)
                }
            };
        }
        Ok(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_forms() {
        let src = b"x = 1; local a, b = 2, 3\nfunction t.f(a, b) return a + b end\n\
                    if x == 1 then y = {1, 2; n = 3, [4] = 5} elseif x then else end\n\
                    while nil do end repeat x = x + 1 until x > 3\n\
                    function o:m() return self end f{1} g\"s\"";
        let c = parse(src).expect("parse");
        assert!(c.protos.len() >= 3);
    }

    #[test]
    fn syntax_error_has_line() {
        let e = parse(b"x = 1\ny = = 2").unwrap_err();
        assert_eq!(e.line, 2);
    }
}
