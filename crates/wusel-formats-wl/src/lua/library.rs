// SPDX-License-Identifier: GPL-3.0-or-later

//! The library functions: the harmless part of Lua's own, and those that
//! Widelands adds for its data files.

use super::{Host, Lua, LuaError, Message, Res, Value, float, parse, pattern, to_number};

type Function = fn(&mut Lua, &mut dyn Host, Vec<Value>) -> Res<Vec<Value>>;

/// A dot in the name puts the function into a table.
const FUNCTIONS: &[(&str, Function)] = &[
    ("assert", assert),
    ("error", error),
    ("include", include),
    ("ipairs", ipairs),
    ("next", next),
    ("pairs", pairs),
    ("pcall", pcall),
    ("print", |_, _, _| Ok(Vec::new())),
    ("select", select),
    ("tonumber", tonumber),
    ("tostring", |lua, _, args| {
        let text = lua.display(&arg(&args, 0));
        Ok(vec![lua.string(text)?])
    }),
    ("type", |_, _, args| {
        Ok(vec![Value::str(arg(&args, 0).type_name())])
    }),
    // Texts.
    ("_", |lua, host, args| translate(lua, host, None, &args)),
    ("pgettext", |lua, host, args| {
        let context = string(lua, &args, 0)?;
        translate(lua, host, Some(&context), &args[1..])
    }),
    ("ngettext", |lua, host, args| plural(lua, host, None, &args)),
    ("npgettext", |lua, host, args| {
        let context = string(lua, &args, 0)?;
        plural(lua, host, Some(&context), &args[1..])
    }),
    ("push_textdomain", push_textdomain),
    ("pop_textdomain", |lua, _, _| {
        lua.domains.pop();
        Ok(Vec::new())
    }),
    // Files.
    ("path.dirname", |lua, _, args| {
        let path = string(lua, &args, 0)?;
        let end = path.rfind('/').map_or(0, |i| i + 1);
        Ok(vec![Value::str(&path[..end])])
    }),
    ("path.file_exists", |lua, host, args| {
        let path = string(lua, &args, 0)?;
        Ok(vec![Value::Bool(host.exists(&path))])
    }),
    ("path.list_files", |lua, host, args| {
        let path = string(lua, &args, 0)?;
        let files = host.list(&path);
        let mut out = Vec::new();
        for file in files {
            out.push(lua.string(file)?);
        }
        Ok(vec![lua.new_array(out)?])
    }),
    // Lua's own tables.
    ("math.abs", |lua, _, args| match arg(&args, 0) {
        Value::Int(i) => Ok(vec![Value::Int(i.wrapping_abs())]),
        _ => Ok(vec![Value::Num(number(lua, &args, 0)?.abs())]),
    }),
    ("math.ceil", |lua, _, args| rounded(lua, &args, f64::ceil)),
    ("math.floor", |lua, _, args| rounded(lua, &args, f64::floor)),
    ("math.max", |lua, host, args| extreme(lua, host, args, true)),
    ("math.min", |lua, host, args| {
        extreme(lua, host, args, false)
    }),
    ("string.bformat", |lua, _, args| {
        let text = string(lua, &args, 0)?;
        let text = boost_format(lua, &text, &args[1..])?;
        Ok(vec![lua.string(text)?])
    }),
    ("string.find", |lua, _, args| find(lua, &args, true)),
    ("string.format", |lua, _, args| {
        let text = string(lua, &args, 0)?;
        let text = lua_format(lua, &text, &args[1..])?;
        Ok(vec![lua.string(text)?])
    }),
    ("string.gmatch", gmatch),
    ("string.gsub", gsub),
    ("string.len", |lua, _, args| {
        Ok(vec![Value::Int(string(lua, &args, 0)?.len() as i64)])
    }),
    ("string.lower", |lua, _, args| {
        let text = string(lua, &args, 0)?.to_ascii_lowercase();
        Ok(vec![lua.string(text)?])
    }),
    ("string.match", |lua, _, args| find(lua, &args, false)),
    ("string.rep", rep),
    ("string.sub", sub),
    ("string.upper", |lua, _, args| {
        let text = string(lua, &args, 0)?.to_ascii_uppercase();
        Ok(vec![lua.string(text)?])
    }),
    ("table.concat", concat),
    ("table.insert", insert),
    ("table.remove", remove),
    ("table.sort", sort),
    ("table.unpack", unpack),
];

pub fn install(lua: &mut Lua) {
    let mut library = ("", 0);
    for (i, (name, _)) in FUNCTIONS.iter().enumerate() {
        let function = Value::Native(i as u16);
        let Some((table, name)) = name.split_once('.') else {
            lua.set_global(name, function);
            continue;
        };
        if library.0 != table {
            lua.tables.push(super::Table::default());
            library = (table, lua.tables.len() as u32 - 1);
            lua.set_global(table, Value::Table(library.1));
        }
        // Keys that are strings are always accepted.
        let _ = lua.tables[library.1 as usize].set(Value::str(name), function);
    }
}

pub fn call(lua: &mut Lua, host: &mut dyn Host, id: u16, args: Vec<Value>) -> Res<Vec<Value>> {
    lua.step(1)?;
    lua.deeper()?;
    let result = FUNCTIONS[usize::from(id)].1(lua, host, args);
    lua.depth -= 1;
    result
}

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or_default()
}

fn wrong<T>(lua: &Lua, args: &[Value], i: usize, wanted: &str) -> Res<T> {
    let found = arg(args, i);
    lua.error(format!(
        "argument {}: {wanted} expected, got {}",
        i + 1,
        found.type_name()
    ))
}

fn string(lua: &Lua, args: &[Value], i: usize) -> Res<std::rc::Rc<str>> {
    match arg(args, i) {
        Value::Str(s) => Ok(s),
        n @ (Value::Int(_) | Value::Num(_)) => Ok(lua.display(&n).into()),
        _ => wrong(lua, args, i, "a string"),
    }
}

fn number(lua: &Lua, args: &[Value], i: usize) -> Res<f64> {
    match float(&arg(args, i)) {
        Some(n) => Ok(n),
        None => wrong(lua, args, i, "a number"),
    }
}

fn int(lua: &Lua, args: &[Value], i: usize) -> Res<i64> {
    match arg(args, i).as_int() {
        Some(n) => Ok(n),
        None => wrong(lua, args, i, "a whole number"),
    }
}

fn int_or(lua: &Lua, args: &[Value], i: usize, default: i64) -> Res<i64> {
    match arg(args, i) {
        Value::Nil => Ok(default),
        _ => int(lua, args, i),
    }
}

fn table(lua: &Lua, args: &[Value], i: usize) -> Res<u32> {
    match arg(args, i) {
        Value::Table(t) => Ok(t),
        _ => wrong(lua, args, i, "a table"),
    }
}

fn assert(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    match arg(&args, 0).truthy() {
        true => Ok(args),
        false => match arg(&args, 1) {
            Value::Nil => lua.error("assertion failed!"),
            message => lua.error(lua.display(&message)),
        },
    }
}

fn error(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    lua.error(lua.display(&arg(&args, 0)))
}

fn include(lua: &mut Lua, host: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let path = string(lua, &args, 0)?;
    let source = match host.read(&path) {
        Ok(source) => source,
        Err(e) => return lua.error(e),
    };
    // The text is not kept, but a file that includes itself costs something.
    lua.step(source.len() as u64 / 16)?;
    let proto = parse(&path, &source)?;
    Ok(vec![lua.run_parsed(host, proto)?])
}

fn next(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    Ok(match lua.table(t).next(&arg(&args, 1)) {
        Some((key, value)) => vec![key, value],
        None => vec![Value::Nil],
    })
}

fn pairs(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    Ok(vec![native("next"), Value::Table(t), Value::Nil])
}

/// `ipairs` gives this function itself, with the number of the last entry.
fn ipairs(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    let Value::Int(last) = arg(&args, 1) else {
        return Ok(vec![native("ipairs"), Value::Table(t), Value::Int(0)]);
    };
    let i = Value::Int(last.wrapping_add(1));
    Ok(match lua.table(t).get(&i) {
        Value::Nil => vec![Value::Nil],
        value => vec![i, value],
    })
}

fn native(name: &str) -> Value {
    let at = FUNCTIONS.iter().position(|f| f.0 == name);
    at.map_or(Value::Nil, |i| Value::Native(i as u16))
}

fn pcall(lua: &mut Lua, host: &mut dyn Host, mut args: Vec<Value>) -> Res<Vec<Value>> {
    if args.is_empty() {
        return wrong(lua, &args, 0, "a function");
    }
    let func = args.remove(0);
    let depth = lua.depth;
    match lua.call(host, &func, args) {
        Ok(mut values) => {
            values.insert(0, Value::Bool(true));
            Ok(values)
        }
        Err(e) if e.limit => Err(e),
        Err(LuaError { message, .. }) => {
            lua.depth = depth;
            Ok(vec![Value::Bool(false), lua.string(message)?])
        }
    }
}

fn select(lua: &mut Lua, _: &mut dyn Host, mut args: Vec<Value>) -> Res<Vec<Value>> {
    if arg(&args, 0).as_str() == Some("#") {
        return Ok(vec![Value::Int(args.len() as i64 - 1)]);
    }
    let n = int(lua, &args, 0)?;
    let count = args.len() as i64;
    let from = if n < 0 { count + n } else { n };
    if from < 1 {
        return lua.error("argument 1: out of range");
    }
    Ok(args.split_off(from.min(count) as usize))
}

fn tonumber(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    if !matches!(arg(&args, 1), Value::Nil) {
        let base = int(lua, &args, 1)?;
        let text = string(lua, &args, 0)?;
        let base = match u32::try_from(base) {
            Ok(base @ 2..=36) => base,
            _ => return lua.error("argument 2: base out of range"),
        };
        let n = i64::from_str_radix(text.trim(), base);
        return Ok(vec![n.map_or(Value::Nil, Value::Int)]);
    }
    Ok(vec![match arg(&args, 0) {
        n @ (Value::Int(_) | Value::Num(_)) => n,
        Value::Str(s) => to_number(&s).unwrap_or_default(),
        _ => Value::Nil,
    }])
}

fn push_textdomain(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let domain = string(lua, &args, 0)?;
    lua.charge(32)?;
    lua.domains.push((domain, arg(&args, 1).truthy()));
    Ok(Vec::new())
}

fn message(
    lua: &mut Lua,
    host: &mut dyn Host,
    context: Option<&str>,
    text: &str,
    plural: Option<(&str, i64)>,
) -> Res<Vec<Value>> {
    let (domain, addon) = lua.domains.last().cloned().unwrap_or(("".into(), false));
    // An empty text stands for the header of the translations.
    let translated = match text {
        "" => None,
        _ => host.translate(&Message {
            domain: &domain,
            addon,
            context,
            text,
            plural,
        }),
    };
    let original = match plural {
        Some((many, n)) if n != 1 => many,
        _ => text,
    };
    let text = translated.unwrap_or_else(|| original.into());
    Ok(vec![lua.string(text)?])
}

fn translate(
    lua: &mut Lua,
    host: &mut dyn Host,
    context: Option<&str>,
    args: &[Value],
) -> Res<Vec<Value>> {
    let text = string(lua, args, 0)?;
    message(lua, host, context, &text, None)
}

fn plural(
    lua: &mut Lua,
    host: &mut dyn Host,
    context: Option<&str>,
    args: &[Value],
) -> Res<Vec<Value>> {
    let one = string(lua, args, 0)?;
    let many = string(lua, args, 1)?;
    let n = int(lua, args, 2)?;
    message(lua, host, context, &one, Some((&many, n)))
}

fn rounded(lua: &mut Lua, args: &[Value], round: fn(f64) -> f64) -> Res<Vec<Value>> {
    if let Value::Int(i) = arg(args, 0) {
        return Ok(vec![Value::Int(i)]);
    }
    let n = Value::Num(round(number(lua, args, 0)?));
    Ok(vec![n.as_int().map_or(n, Value::Int)])
}

fn extreme(lua: &mut Lua, host: &mut dyn Host, args: Vec<Value>, largest: bool) -> Res<Vec<Value>> {
    let mut best = Value::Num(number(lua, &args, 0)?);
    if let Value::Int(i) = args[0] {
        best = Value::Int(i);
    }
    for i in 1..args.len() {
        number(lua, &args, i)?;
        let (a, b) = if largest {
            (&best, &args[i])
        } else {
            (&args[i], &best)
        };
        if lua.less(host, a, b)? {
            best = args[i].clone();
        }
    }
    Ok(vec![best])
}

/// Lua's positions: from 1, negative ones from the end.
fn position(i: i64, len: usize) -> i64 {
    match i < 0 {
        true => (len as i64 + i + 1).max(0),
        false => i,
    }
}

fn slice(text: &str, from: usize, to: usize) -> String {
    String::from_utf8_lossy(&text.as_bytes()[from..to]).into_owned()
}

fn sub(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let text = string(lua, &args, 0)?;
    let from = position(int(lua, &args, 1)?, text.len()).max(1);
    let to = position(int_or(lua, &args, 2, -1)?, text.len()).min(text.len() as i64);
    let part = match from <= to {
        true => slice(&text, from as usize - 1, to as usize),
        false => String::new(),
    };
    Ok(vec![lua.string(part)?])
}

fn rep(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let text = string(lua, &args, 0)?;
    let count = int(lua, &args, 1)?.max(0) as u64;
    let separator = match args.len() {
        0..=2 => "".into(),
        _ => string(lua, &args, 2)?,
    };
    // Paid before it is made.
    lua.charge(count.saturating_mul((text.len() + separator.len()) as u64))?;
    if text.is_empty() && separator.is_empty() {
        return Ok(vec![Value::Str(text)]);
    }
    Ok(vec![Value::Str(
        vec![&*text; count as usize].join(&separator).into(),
    )])
}

type Match = (usize, usize, Vec<Value>);

/// The next match and its captures (the whole match if there are none).
fn search(lua: &mut Lua, text: &str, wanted: &str, from: usize) -> Res<Option<Match>> {
    let found = pattern::find(
        text.as_bytes(),
        wanted.as_bytes(),
        from,
        &mut lua.limits.steps,
    );
    let (start, end, ranges) = match found {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(None),
        Err(_) if lua.limits.steps == 0 => return lua.over_limit("runs too long"),
        Err(e) => return lua.error(e),
    };
    let mut captures = Vec::new();
    for (from, to) in ranges {
        captures.push(match to {
            // `()` gives the position.
            Some(to) if to == from => Value::Int(from as i64 + 1),
            Some(to) => lua.string(slice(text, from, to))?,
            None => return lua.error("unfinished capture"),
        });
    }
    Ok(Some((start, end, captures)))
}

fn find(lua: &mut Lua, args: &[Value], positions: bool) -> Res<Vec<Value>> {
    let text = string(lua, args, 0)?;
    let wanted = string(lua, args, 1)?;
    let from = position(int_or(lua, args, 2, 1)?, text.len()).max(1) as usize - 1;
    if from > text.len() {
        return Ok(vec![Value::Nil]);
    }
    if positions && arg(args, 3).truthy() {
        lua.step(text.len() as u64 / 16)?;
        let rest = &text.as_bytes()[from..];
        let plain = wanted.as_bytes();
        let at = match plain.is_empty() {
            true => Some(0),
            false => rest.windows(plain.len()).position(|w| w == plain),
        };
        return Ok(at.map_or(vec![Value::Nil], |at| {
            let start = (from + at) as i64;
            vec![
                Value::Int(start + 1),
                Value::Int(start + plain.len() as i64),
            ]
        }));
    }
    let Some((start, end, mut captures)) = search(lua, &text, &wanted, from)? else {
        return Ok(vec![Value::Nil]);
    };
    if positions {
        captures.insert(0, Value::Int(end as i64));
        captures.insert(0, Value::Int(start as i64 + 1));
    } else if captures.is_empty() {
        captures.push(lua.string(slice(&text, start, end))?);
    }
    Ok(captures)
}

/// All matches are looked up at once; the result walks through them.
fn gmatch(lua: &mut Lua, host: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let text = string(lua, &args, 0)?;
    let wanted = string(lua, &args, 1)?;
    let mut matches = Vec::new();
    let mut from = 0;
    while from <= text.len()
        && let Some((start, end, mut captures)) = search(lua, &text, &wanted, from)?
    {
        if captures.is_empty() {
            captures.push(lua.string(slice(&text, start, end))?);
        }
        matches.push(lua.new_array(captures)?);
        from = end.max(start + 1);
    }
    let matches = lua.new_array(matches)?;
    // The iterator needs a place in the list, so it is written in Lua.
    let source = "local list = ... local at = 0 \
                  return function() at = at + 1 \
                  if list[at] then return table.unpack(list[at]) end end";
    let maker = parse("gmatch", source)?;
    let maker = lua.enter(host, maker, Vec::new(), vec![matches])?;
    Ok(maker)
}

fn gsub(lua: &mut Lua, host: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let text = string(lua, &args, 0)?;
    let wanted = string(lua, &args, 1)?;
    let with = arg(&args, 2);
    let most = int_or(lua, &args, 3, i64::MAX)?;
    let anchored = wanted.starts_with('^');
    let mut out: Vec<u8> = Vec::new();
    let mut from = 0;
    let mut count = 0;
    while count < most
        && from <= text.len()
        && let Some((start, end, captures)) = search(lua, &text, &wanted, from)?
    {
        count += 1;
        let whole = lua.string(slice(&text, start, end))?;
        let first = captures.first().unwrap_or(&whole).clone();
        let new = match &with {
            Value::Str(pattern) => {
                let mut new = String::new();
                let mut chars = pattern.chars();
                while let Some(c) = chars.next() {
                    let digit = match c {
                        '%' => chars.next(),
                        _ => {
                            new.push(c);
                            continue;
                        }
                    };
                    match digit.and_then(|d| d.to_digit(10)) {
                        Some(0) => new.push_str(&lua.display(&whole)),
                        Some(1) => new.push_str(&lua.display(&first)),
                        Some(n) => match captures.get(n as usize - 1) {
                            Some(capture) => new.push_str(&lua.display(capture)),
                            None => return lua.error("invalid capture in the replacement"),
                        },
                        None => new.extend(digit),
                    }
                }
                Value::Str(new.into())
            }
            Value::Table(t) => lua.table(*t).get(&first),
            function => {
                let args = match captures.is_empty() {
                    true => vec![whole.clone()],
                    false => captures.clone(),
                };
                let results = lua.call(host, function, args)?;
                results.into_iter().next().unwrap_or_default()
            }
        };
        out.extend(&text.as_bytes()[from..start]);
        let new = if new.truthy() { new } else { whole };
        out.extend(lua.display(&new).bytes());
        lua.charge(end as u64 - from as u64 + 24)?;
        from = end;
        if start == end {
            out.extend(text.as_bytes().get(end));
            from += 1;
        }
        if anchored {
            break;
        }
    }
    out.extend(text.as_bytes().get(from..).unwrap_or_default());
    let out = String::from_utf8_lossy(&out).into_owned();
    Ok(vec![lua.string(out)?, Value::Int(count)])
}

fn concat(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    let separator = match arg(&args, 1) {
        Value::Nil => "".into(),
        _ => string(lua, &args, 1)?,
    };
    let from = int_or(lua, &args, 2, 1)?;
    let to = int_or(lua, &args, 3, lua.table(t).len())?;
    let mut out = String::new();
    for i in from..=to {
        lua.step(1)?;
        let value = [lua.table(t).get(&Value::Int(i))];
        out.push_str(&string(lua, &value, 0)?);
        if i < to {
            out.push_str(&separator);
        }
        if out.len() as u64 > lua.limits.memory {
            return lua.over_limit("needs too much memory");
        }
    }
    Ok(vec![lua.string(out)?])
}

fn insert(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    let len = lua.table(t).len();
    if args.len() < 3 {
        lua.table_set(t, Value::Int(len + 1), arg(&args, 1))?;
        return Ok(Vec::new());
    }
    let at = int(lua, &args, 1)?;
    if at < 1 || at > len + 1 {
        return lua.error("argument 2: position out of range");
    }
    if matches!(args[2], Value::Nil) {
        return wrong(lua, &args, 2, "a value");
    }
    if at == len + 1 {
        lua.table_set(t, Value::Int(at), arg(&args, 2))?;
        return Ok(Vec::new());
    }
    lua.charge(24)?;
    lua.step((len - at) as u64 / 16)?;
    let array = lua.tables[t as usize].array_mut();
    array.insert(at as usize - 1, args[2].clone());
    Ok(Vec::new())
}

fn remove(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    let len = lua.table(t).len();
    let at = int_or(lua, &args, 1, len)?;
    if len == 0 {
        return Ok(vec![Value::Nil]);
    }
    if at < 1 || at > len {
        return lua.error("argument 2: position out of range");
    }
    lua.step((len - at) as u64 / 16)?;
    let array = lua.tables[t as usize].array_mut();
    Ok(vec![array.remove(at as usize - 1)])
}

fn unpack(lua: &mut Lua, _: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    let from = int_or(lua, &args, 1, 1)?;
    let to = int_or(lua, &args, 2, lua.table(t).len())?;
    if to.saturating_sub(from) > 100_000 {
        return lua.error("too many values to unpack");
    }
    lua.step((to - from).max(0) as u64)?;
    Ok((from..=to)
        .map(|i| lua.table(t).get(&Value::Int(i)))
        .collect())
}

/// A merge sort: the order function may be wrong or fail.
fn sort(lua: &mut Lua, host: &mut dyn Host, args: Vec<Value>) -> Res<Vec<Value>> {
    let t = table(lua, &args, 0)?;
    let order = arg(&args, 1);
    let mut from = lua.table(t).array().to_vec();
    lua.charge(48 * from.len() as u64)?;
    let mut width = 1;
    while width < from.len() {
        let mut to = Vec::with_capacity(from.len());
        for pair in from.chunks(2 * width) {
            let (left, right) = pair.split_at(width.min(pair.len()));
            let (mut l, mut r) = (0, 0);
            while l < left.len() && r < right.len() {
                lua.step(1)?;
                let swap = match &order {
                    Value::Nil => lua.less(host, &right[r], &left[l])?,
                    order => {
                        let sides = vec![right[r].clone(), left[l].clone()];
                        let result = lua.call(host, order, sides)?;
                        result.first().is_some_and(Value::truthy)
                    }
                };
                if swap {
                    to.push(right[r].clone());
                    r += 1;
                } else {
                    to.push(left[l].clone());
                    l += 1;
                }
            }
            to.extend_from_slice(&left[l..]);
            to.extend_from_slice(&right[r..]);
        }
        from = to;
        width *= 2;
    }
    *lua.tables[t as usize].array_mut() = from;
    Ok(Vec::new())
}

/// One `%…` of a format: flags, width, digits after the point, letter.
struct Spec {
    left: bool,
    zero: bool,
    plus: bool,
    width: usize,
    precision: Option<usize>,
    kind: char,
}

/// Reads the part after `%` (and after `1$`).
fn spec(chars: &mut std::iter::Peekable<std::str::Chars>) -> Option<Spec> {
    let mut spec = Spec {
        left: false,
        zero: false,
        plus: false,
        width: 0,
        precision: None,
        kind: 's',
    };
    while let Some(c) = chars.next_if(|c| "-0+ #".contains(*c)) {
        spec.left |= c == '-';
        spec.zero |= c == '0';
        spec.plus |= c == '+';
    }
    let mut digits = |max: usize| {
        let mut n = 0;
        while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
            n = n * 10 + d as usize;
            chars.next();
            if n > max {
                return None;
            }
        }
        Some(n)
    };
    spec.width = digits(999)?;
    if chars.next_if_eq(&'.').is_some() {
        let mut n = 0;
        while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
            n = n * 10 + d as usize;
            chars.next();
            if n > 99 {
                return None;
            }
        }
        spec.precision = Some(n);
    }
    while chars.next_if(|c| matches!(c, 'l' | 'h')).is_some() {}
    spec.kind = chars.next()?;
    Some(spec)
}

fn write(lua: &Lua, spec: &Spec, value: &Value) -> Res<String> {
    let args = std::slice::from_ref(value);
    let mut text = match spec.kind {
        's' => {
            let mut text = lua.display(value);
            if let Some(n) = spec.precision {
                text = text.chars().take(n).collect();
            }
            text
        }
        'd' | 'i' | 'u' => int(lua, args, 0)?.to_string(),
        'x' => format!("{:x}", int(lua, args, 0)?),
        'X' => format!("{:X}", int(lua, args, 0)?),
        'c' => {
            let code = int(lua, args, 0)?;
            u8::try_from(code).map(char::from).unwrap_or('?').into()
        }
        'f' | 'F' => format!("{:.*}", spec.precision.unwrap_or(6), number(lua, args, 0)?),
        'g' => number(lua, args, 0)?.to_string(),
        'q' => format!("{:?}", lua.display(value)),
        other => return lua.error(format!("unknown format '%{other}'")),
    };
    let numeric = !matches!(spec.kind, 's' | 'c' | 'q');
    if spec.plus && numeric && !text.starts_with('-') {
        text.insert(0, '+');
    }
    let missing = spec.width.saturating_sub(text.chars().count());
    if spec.left {
        text.push_str(&" ".repeat(missing));
    } else if spec.zero && numeric {
        let sign = usize::from(text.starts_with(['-', '+']));
        text.insert_str(sign, &"0".repeat(missing));
    } else {
        text.insert_str(0, &" ".repeat(missing));
    }
    Ok(text)
}

/// `string.format`.
fn lua_format(lua: &Lua, format: &str, args: &[Value]) -> Res<String> {
    let mut out = String::new();
    let mut chars = format.chars().peekable();
    let mut next = 0;
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
        } else if chars.next_if_eq(&'%').is_some() {
            out.push('%');
        } else {
            let Some(spec) = spec(&mut chars) else {
                return lua.error("invalid format");
            };
            if next >= args.len() {
                return lua.error("too few values for the format");
            }
            out.push_str(&write(lua, &spec, &args[next])?);
            next += 1;
        }
    }
    Ok(out)
}

/// `bformat`: also knows `%1%` and `%2$s`, so that translations can change
/// the order.
fn boost_format(lua: &Lua, format: &str, args: &[Value]) -> Res<String> {
    let mut out = String::new();
    let mut rest = format;
    let mut next = 0;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('%') {
            out.push('%');
            rest = after;
            continue;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let position = rest[..digits].parse::<usize>().ok();
        let after = &rest[digits..];
        let mut which = next;
        let mut plain = false;
        if let Some(position) = position
            && after.starts_with(['%', '$'])
        {
            which = position.wrapping_sub(1);
            plain = after.starts_with('%');
            rest = &after[1..];
        } else {
            next += 1;
        }
        let Some(value) = args.get(which) else {
            return lua.error("too few values for the format");
        };
        if plain {
            out.push_str(&lua.display(value));
            continue;
        }
        let mut chars = rest.chars().peekable();
        let Some(spec) = spec(&mut chars) else {
            return lua.error("invalid format");
        };
        rest = &rest[rest.len() - chars.collect::<String>().len()..];
        out.push_str(&write(lua, &spec, value)?);
    }
    out.push_str(rest);
    Ok(out)
}
