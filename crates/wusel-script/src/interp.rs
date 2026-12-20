//! Tree-walking evaluator (Lua 3.2 semantics).

use crate::parser::{BinOp, Block, CallExpr, Compiled, Expr, Proto, Stat, Target, UpvalSrc};
use crate::value::{Closure, LStr, Obj, Value, num_to_string};
use crate::{Host, Lua, LuaError};
use std::sync::Arc;

/// Maximum nesting of Lua function calls.
pub const MAX_DEPTH: usize = 120;

pub(crate) enum Flow {
    Normal,
    Return(Vec<Value>),
}

pub(crate) struct Frame {
    pub slots: Vec<Value>,
    pub upvals: Vec<Value>,
    pub chunk: u32,
}

type R<T> = Result<T, LuaError>;

impl Lua {
    pub(crate) fn rt_err<T>(&self, msg: impl Into<String>) -> R<T> {
        Err(self.make_error(msg.into()))
    }

    pub(crate) fn make_error(&self, msg: String) -> LuaError {
        let (chunk, line) = self.location;
        let name = self
            .chunks
            .get(chunk as usize)
            .map_or("?", |c| c.name.as_str());
        let mut trace = Vec::new();
        for (f, l) in self.call_stack.iter().rev() {
            trace.push(format!("{f} (line {l})"));
        }
        LuaError {
            msg: format!("{name}:{line}: {msg}"),
            trace,
        }
    }

    fn tick(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps > self.step_limit {
            return self.rt_err("step limit exceeded (endless loop?)");
        }
        Ok(())
    }

    pub(crate) fn compiled(&mut self, chunk: u32) -> R<Arc<Compiled>> {
        let i = chunk as usize;
        if self.compiled.len() <= i {
            self.compiled.resize(i + 1, None);
        }
        if let Some(c) = &self.compiled[i] {
            return Ok(c.clone());
        }
        let c = crate::parser::parse(&self.chunks[i].src).map_err(|e| LuaError {
            msg: format!("{}:{}: {}", self.chunks[i].name, e.line, e.msg),
            trace: Vec::new(),
        })?;
        let c = Arc::new(c);
        self.compiled[i] = Some(c.clone());
        Ok(c)
    }

    /// Call any function value with arguments; returns all results.
    pub(crate) fn call_value(
        &mut self,
        host: &mut dyn Host,
        f: &Value,
        args: Vec<Value>,
    ) -> R<Vec<Value>> {
        match f {
            Value::Func(id) => {
                let c = self.heap.closure(*id).clone();
                self.call_closure(host, &c, args)
            }
            Value::Builtin(b) => crate::stdlib::call_builtin(self, host, *b, args),
            Value::Host(h) => {
                let saved = self.location;
                let r = host.call(self, *h, &args);
                self.location = saved;
                r.map_err(|m| self.make_error(m))
            }
            _ => self.rt_err("call expression not a function"),
        }
    }

    fn call_closure(
        &mut self,
        host: &mut dyn Host,
        c: &Closure,
        mut args: Vec<Value>,
    ) -> R<Vec<Value>> {
        if self.call_stack.len() >= MAX_DEPTH {
            return self.rt_err("stack overflow (too many nested calls)");
        }
        let comp = self.compiled(c.chunk)?;
        let proto: &Proto = &comp.protos[c.proto as usize];
        let mut slots = vec![Value::Nil; proto.nslots.max(1) as usize];
        let np = proto.nparams as usize;
        if proto.vararg {
            let extra: Vec<Value> = if args.len() > np {
                args.split_off(np)
            } else {
                Vec::new()
            };
            let n = extra.len();
            let mut t = crate::value::Table::default();
            for (i, v) in extra.into_iter().enumerate() {
                t.set(Value::Num((i + 1) as f64), v);
            }
            t.set(Value::str("n"), Value::Num(n as f64));
            let tid = self.heap.alloc(Obj::Table(t));
            slots[np] = Value::Table(tid);
        }
        for (i, a) in args.into_iter().take(np).enumerate() {
            slots[i] = a;
        }
        let mut frame = Frame {
            slots,
            upvals: c.upvals.clone(),
            chunk: c.chunk,
        };
        let saved = self.location;
        self.call_stack.push((proto.name.clone(), saved.1));
        self.location = (c.chunk, proto.line);
        let r = self.exec_block(host, &mut frame, &proto.body);
        self.call_stack.pop();
        self.location = saved;
        match r? {
            Flow::Return(v) => Ok(v),
            Flow::Normal => Ok(Vec::new()),
        }
    }

    pub(crate) fn exec_block(&mut self, host: &mut dyn Host, fr: &mut Frame, b: &Block) -> R<Flow> {
        for s in b {
            if let Flow::Return(v) = self.exec_stat(host, fr, s)? {
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Normal)
    }

    fn set_line(&mut self, fr: &Frame, line: u32) {
        self.location = (fr.chunk, line);
    }

    fn exec_stat(&mut self, host: &mut dyn Host, fr: &mut Frame, s: &Stat) -> R<Flow> {
        self.tick()?;
        match s {
            Stat::Call(c) => {
                self.set_line(fr, c.line);
                self.eval_call(host, fr, c)?;
            }
            Stat::Assign {
                targets,
                values,
                line,
            } => {
                self.set_line(fr, *line);
                // Evaluate target tables/keys first, then the values.
                let mut places = Vec::with_capacity(targets.len());
                for t in targets {
                    places.push(match t {
                        Target::Index(te, ke) => {
                            let tv = self.eval(host, fr, te)?;
                            let kv = self.eval(host, fr, ke)?;
                            Some((tv, kv))
                        }
                        _ => None,
                    });
                }
                let vals = self.eval_list(host, fr, values, targets.len())?;
                self.set_line(fr, *line);
                for ((t, place), v) in targets.iter().zip(places).zip(vals).rev() {
                    match t {
                        Target::Local(s) => fr.slots[*s as usize] = v,
                        Target::Global(n) => self.set_global_v(n, v),
                        Target::Index(..) => {
                            let (tv, kv) = place.unwrap();
                            self.set_index(&tv, kv, v)?;
                        }
                    }
                }
            }
            Stat::Local {
                slots,
                values,
                line,
            } => {
                self.set_line(fr, *line);
                let vals = self.eval_list(host, fr, values, slots.len())?;
                for (s, v) in slots.iter().zip(vals) {
                    fr.slots[*s as usize] = v;
                }
            }
            Stat::If { arms, els, line } => {
                for (c, b) in arms {
                    self.set_line(fr, *line);
                    if self.eval(host, fr, c)?.truthy() {
                        return self.exec_block(host, fr, b);
                    }
                }
                if let Some(b) = els {
                    return self.exec_block(host, fr, b);
                }
            }
            Stat::While { cond, body, line } => loop {
                self.set_line(fr, *line);
                self.tick()?;
                if !self.eval(host, fr, cond)?.truthy() {
                    break;
                }
                if let Flow::Return(v) = self.exec_block(host, fr, body)? {
                    return Ok(Flow::Return(v));
                }
            },
            Stat::Repeat { body, cond, line } => loop {
                self.tick()?;
                if let Flow::Return(v) = self.exec_block(host, fr, body)? {
                    return Ok(Flow::Return(v));
                }
                self.set_line(fr, *line);
                if self.eval(host, fr, cond)?.truthy() {
                    break;
                }
            },
            Stat::Do(b) => return self.exec_block(host, fr, b),
            Stat::Return(vals, line) => {
                self.set_line(fr, *line);
                let v = self.eval_multi(host, fr, vals)?;
                return Ok(Flow::Return(v));
            }
        }
        Ok(Flow::Normal)
    }

    /// Evaluate an expression list adjusted to exactly `n` values.
    fn eval_list(
        &mut self,
        host: &mut dyn Host,
        fr: &mut Frame,
        es: &[Expr],
        n: usize,
    ) -> R<Vec<Value>> {
        let mut v = self.eval_multi(host, fr, es)?;
        v.resize(n, Value::Nil);
        Ok(v)
    }

    /// Evaluate an expression list; the last call expands to all its results.
    fn eval_multi(&mut self, host: &mut dyn Host, fr: &mut Frame, es: &[Expr]) -> R<Vec<Value>> {
        let mut out = Vec::with_capacity(es.len());
        for (i, e) in es.iter().enumerate() {
            if i + 1 == es.len() && e.is_multi() {
                if let Expr::Call(c) = e {
                    out.extend(self.eval_call(host, fr, c)?);
                }
            } else {
                out.push(self.eval(host, fr, e)?);
            }
        }
        Ok(out)
    }

    fn eval_call(&mut self, host: &mut dyn Host, fr: &mut Frame, c: &CallExpr) -> R<Vec<Value>> {
        let (f, mut args) = if let Some(m) = &c.method {
            let obj = self.eval(host, fr, &c.func)?;
            self.set_line(fr, c.line);
            let f = self.index(&obj, &Value::Str(m.clone()))?;
            (f, vec![obj])
        } else {
            (self.eval(host, fr, &c.func)?, Vec::new())
        };
        args.extend(self.eval_multi(host, fr, &c.args)?);
        self.set_line(fr, c.line);
        if !f.is_function() {
            let what = match &c.func {
                Expr::Global(n) => format!(" (global `{}')", n.to_string_lossy()),
                Expr::Index(_, k, _) => match &**k {
                    Expr::Str(s) => format!(" (field `{}')", s.to_string_lossy()),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            return self.rt_err(format!("call expression not a function{what}"));
        }
        self.call_value(host, &f, args)
    }

    pub(crate) fn eval(&mut self, host: &mut dyn Host, fr: &mut Frame, e: &Expr) -> R<Value> {
        Ok(match e {
            Expr::Nil => Value::Nil,
            Expr::Num(n) => Value::Num(*n),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::Local(s) => fr.slots[*s as usize].clone(),
            Expr::Upval(i) => fr.upvals[*i as usize].clone(),
            Expr::Global(n) => self.get_global_v(n),
            Expr::Index(t, k, line) => {
                let tv = self.eval(host, fr, t)?;
                let kv = self.eval(host, fr, k)?;
                self.set_line(fr, *line);
                self.index(&tv, &kv)?
            }
            Expr::Call(c) => self
                .eval_call(host, fr, c)?
                .into_iter()
                .next()
                .unwrap_or(Value::Nil),
            Expr::Function(p) => self.make_closure(fr, *p)?,
            Expr::Table(fields, line) => {
                let mut t = crate::value::Table::default();
                let mut n = 0.0;
                for (k, v) in fields {
                    let key = match k {
                        Some(k) => self.eval(host, fr, k)?,
                        None => {
                            n += 1.0;
                            Value::Num(n)
                        }
                    };
                    let val = self.eval(host, fr, v)?;
                    if !t.set(key, val) {
                        self.set_line(fr, *line);
                        return self.rt_err("invalid table key (nil)");
                    }
                }
                Value::Table(self.heap.alloc(Obj::Table(t)))
            }
            Expr::Bin(op, a, b, line) => {
                let av = self.eval(host, fr, a)?;
                let bv = self.eval(host, fr, b)?;
                self.set_line(fr, *line);
                self.binop(*op, av, bv)?
            }
            Expr::Not(a) => Value::from_bool(!self.eval(host, fr, a)?.truthy()),
            Expr::Neg(a, line) => {
                let v = self.eval(host, fr, a)?;
                match v.to_num() {
                    Some(n) => Value::Num(-n),
                    None => {
                        self.set_line(fr, *line);
                        return self.rt_err(format!(
                            "unexpected type at arithmetic operation (unary minus on {})",
                            v.type_name()
                        ));
                    }
                }
            }
            Expr::And(a, b) => {
                let av = self.eval(host, fr, a)?;
                if av.truthy() {
                    self.eval(host, fr, b)?
                } else {
                    av
                }
            }
            Expr::Or(a, b) => {
                let av = self.eval(host, fr, a)?;
                if av.truthy() {
                    av
                } else {
                    self.eval(host, fr, b)?
                }
            }
            Expr::Paren(a) => self.eval(host, fr, a)?,
        })
    }

    fn make_closure(&mut self, fr: &Frame, p: u32) -> R<Value> {
        let comp = self.compiled(fr.chunk)?;
        let proto = &comp.protos[p as usize];
        let mut upvals = Vec::with_capacity(proto.upvals.len());
        for u in &proto.upvals {
            upvals.push(match u {
                UpvalSrc::Local(s) => fr.slots[*s as usize].clone(),
                UpvalSrc::Global(n) => self.get_global_v(n),
            });
        }
        let id = self.heap.alloc(Obj::Closure(Closure {
            chunk: fr.chunk,
            proto: p,
            upvals,
        }));
        Ok(Value::Func(id))
    }

    pub(crate) fn get_global_v(&self, n: &LStr) -> Value {
        self.heap.table(self.globals).get(&Value::Str(n.clone()))
    }

    pub(crate) fn set_global_v(&mut self, n: &LStr, v: Value) {
        let g = self.globals;
        self.heap.table_mut(g).set(Value::Str(n.clone()), v);
    }

    pub(crate) fn index(&self, t: &Value, k: &Value) -> R<Value> {
        match t {
            Value::Table(id) => Ok(self.heap.table(*id).get(k)),
            _ => {
                let what = match k {
                    Value::Str(s) => format!(" (field `{}')", s.to_string_lossy()),
                    _ => String::new(),
                };
                self.rt_err(format!(
                    "unexpected type at indexing a {} value{what}",
                    t.type_name()
                ))
            }
        }
    }

    pub(crate) fn set_index(&mut self, t: &Value, k: Value, v: Value) -> R<()> {
        match t {
            Value::Table(id) => {
                if self.heap.table_mut(*id).set(k, v) {
                    Ok(())
                } else {
                    self.rt_err("invalid table key (nil)")
                }
            }
            _ => self.rt_err(format!(
                "unexpected type at indexed assignment to a {} value",
                t.type_name()
            )),
        }
    }

    fn binop(&self, op: BinOp, a: Value, b: Value) -> R<Value> {
        use BinOp::*;
        match op {
            Eq => Ok(Value::from_bool(a.raw_eq(&b))),
            Ne => Ok(Value::from_bool(!a.raw_eq(&b))),
            Lt | Le | Gt | Ge => {
                let ord = match (&a, &b) {
                    (Value::Num(x), Value::Num(y)) => x.partial_cmp(y),
                    (Value::Str(x), Value::Str(y)) => Some(x.as_bytes().cmp(y.as_bytes())),
                    _ => {
                        return self.rt_err(format!(
                            "unexpected type at comparison ({} with {})",
                            a.type_name(),
                            b.type_name()
                        ));
                    }
                };
                use std::cmp::Ordering::*;
                let r = match (op, ord) {
                    (_, None) => false,
                    (Lt, Some(o)) => o == Less,
                    (Le, Some(o)) => o != Greater,
                    (Gt, Some(o)) => o == Greater,
                    (_, Some(o)) => o != Less,
                };
                Ok(Value::from_bool(r))
            }
            Concat => {
                let mut s = Vec::new();
                for v in [&a, &b] {
                    match v {
                        Value::Str(x) => s.extend_from_slice(x.as_bytes()),
                        Value::Num(n) => s.extend_from_slice(num_to_string(*n).as_bytes()),
                        _ => {
                            return self.rt_err(format!(
                                "unexpected type at conversion to string (concatenating a {} value)",
                                v.type_name()
                            ));
                        }
                    }
                }
                Ok(Value::bytes(&s))
            }
            Pow => self
                .rt_err("undefined operation `^' (no `pow' tag method: maths library not loaded)"),
            Add | Sub | Mul | Div => {
                let (Some(x), Some(y)) = (a.to_num(), b.to_num()) else {
                    return self.rt_err(format!(
                        "unexpected type at arithmetic operation ({} with {})",
                        a.type_name(),
                        b.type_name()
                    ));
                };
                Ok(Value::Num(match op {
                    Add => x + y,
                    Sub => x - y,
                    Mul => x * y,
                    _ => x / y,
                }))
            }
        }
    }
}
