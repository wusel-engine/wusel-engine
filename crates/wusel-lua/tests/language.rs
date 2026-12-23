// SPDX-License-Identifier: GPL-3.0-or-later

//! Scripts that check themselves.

use wusel_lua::{Args, Error, Host, Lua, Nobody, Object, Result, Resumed, Status, Value};

fn run(source: &str) -> Result<Vec<Value>> {
    let mut lua = Lua::new();
    let f = lua.compile("test", source.as_bytes())?;
    lua.call(&mut Nobody, f, vec![])
}

fn fine(source: &str) {
    if let Err(e) = run(source) {
        panic!("{e}\n{source}");
    }
}

/// What a script answers, as text.
fn says(source: &str) -> String {
    match run(source) {
        Ok(v) => v.iter().map(wusel_lua::written).collect::<Vec<_>>().join(" "),
        Err(e) => format!("! {e}"),
    }
}

#[test]
fn numbers() {
    for (source, out) in [
        ("return 1 + 2 * 3 ^ 2, 7 // 2, -7 // 2, 7 % -3, -7 % 3", "19.0 3 -4 -2 2"),
        ("return 7 / 2, 6 / 2, 2 ^ 10, 1e15, 1e100, 0.1, 100000000000000", "3.5 3.0 1024.0 1e+15 1e+100 0.1 100000000000000"),
        ("return -2 ^ 2, 2 ^ -1, 2 ^ 3 ^ 2, not nil == true", "-4.0 0.5 512.0 true"),
        ("return 7.5 // 2, -7.5 % 2, 1 / 0, -1 / 0, 5.0 // 0", "3.0 0.5 inf -inf inf"),
        ("return 0xff, 0x10 | 1, 6 & 3, 6 ~ 3, ~0, 1 << 4, 256 >> 4, 1 << 64, -1 >> 60", "255 17 2 5 -1 16 16 0 15"),
        ("return '10' + 5, '3' * '4', 10 .. 20, '0x10' + 0, '1.5' + 1", "15 12 1020 16 2.5"),
        ("return 1 == 1.0, 1 < 1.5, 2^53 == 2^53 + 1, math.maxinteger + 1 == math.mininteger", "true true true true"),
        ("return math.maxinteger < math.maxinteger + 0.0, math.maxinteger + 0.0 == math.maxinteger", "true false"),
        ("return 0/0 ~= 0/0, 'a' < 'b', 'a' < 'B', 'Z' < 'a', '' < 'a', 3 >= 3, 2 > 3", "true true false true true true false"),
        ("return 1 < 2 == true, 'x' .. 1 + 2 .. 'y'", "true x3y"),
        ("return math.type(1), math.type(1.0), math.type('1')", "integer float nil"),
        ("return 5 // 0.0, -0.0, 0.0, 3 | 1.0", "inf -0.0 0.0 3"),
    ] {
        assert_eq!(says(source), out, "{source}");
    }
    for bad in ["return 1 // 0", "return 1 % 0", "return 1.5 | 1", "return {} + 1", "return 'a' + 1", "return 1 < '2'", "return {} < {}", "return 'a' .. {}", "return #5"] {
        assert!(says(bad).starts_with('!'), "{bad}: {}", says(bad));
    }
}

#[test]
fn control() {
    fine(include_str!("scripts/control.lua"));
}

#[test]
fn functions() {
    fine(include_str!("scripts/functions.lua"));
}

#[test]
fn metatables() {
    fine(include_str!("scripts/metatables.lua"));
}

#[test]
fn errors() {
    fine(include_str!("scripts/errors.lua"));
    let e = run("local a = 1\nlocal function inner()\n  return a.b.c\nend\n\ninner()").unwrap_err();
    assert_eq!(e.places, ["inner, line 3", "test, line 6"]);
    assert!(e.to_string().contains("number"), "{e}");
}

#[test]
fn what_is_no_script() {
    for (source, line, part) in [
        ("x = ", 1, "end of the file"),
        ("local t = {\n1, 2\nx = 1", 3, "line 1"),
        ("for i = 1 do end", 1, "expected"),
        ("break", 1, "loop"),
        ("goto nowhere", 1, "nowhere"),
        ("x = 'abc\ny", 1, ""),
        ("f() = 1", 1, "set"),
        ("a.b", 1, "unexpected"),
        ("return 1 2", 1, "unexpected"),
        ("function f() return ... end", 1, "..."),
        ("\n\n--[[ never closed", 1, ""),
        ("if x then", 1, "end"),
        ("local x = = 2", 1, "="),
    ] {
        let e = run(source).unwrap_err().to_string();
        assert!(e.starts_with(&format!("test:{line}:")) || e.starts_with("test:"), "{source}: {e}");
        assert!(e.contains(part), "{source}: {e}");
    }
    // deep, but no harm
    let deep = format!("return {}1{}", "(".repeat(100_000), ")".repeat(100_000));
    assert!(run(&deep).unwrap_err().to_string().contains("nested"));
    let deep = format!("x = {}1", "-".repeat(1) + &" - -".repeat(100_000));
    assert!(run(&deep).is_err());
    let mut long = "local x = 0 ".to_owned();
    (0..20_000).for_each(|_| long += "x = x + 1 ");
    assert_eq!(says(&(long + "return x")), "20000");
}

#[test]
fn library() {
    fine(include_str!("scripts/library.lua"));
}

/// What was put in first comes first, always. (What comes back may get its old place.)
#[test]
fn order() {
    assert_eq!(
        says(r##"local t = {z = 1, a = 2} t.m = 3 t[2] = "two" t[1] = "one" t.a = nil t.b = 4 t.a = 5
        local s = "" for k, v in pairs(t) do s = s .. tostring(k) .. "=" .. tostring(v) .. " " end return s"##),
        "1=one 2=two z=1 a=5 m=3 b=4 "
    );
    // what is there may go while a loop looks at it
    assert_eq!(says("local t, n = {1, 2, 3, x = 1, y = 2, [7] = 7, [8] = 8}, 0 for k in pairs(t) do t[k] = nil n = n + 1 end return n, next(t)"), "7 nil");
}

#[test]
fn coroutines() {
    fine(include_str!("scripts/coroutines.lua"));
}

/// Counts, and has one kind of thing with a name and a number.
#[derive(Default)]
struct Game {
    numbers: Vec<i64>,
    said: Vec<String>,
}

const ADD: u32 = 0;
const EACH: u32 = 1;

impl Host for Game {
    fn call(&mut self, lua: &mut Lua, n: u32, args: Args) -> Result<Vec<Value>> {
        match n {
            ADD => {
                let o = args.object(0)?;
                self.numbers[o.id as usize] += args.integer(1)?;
                Ok(vec![Value::Object(o)])
            }
            _ => {
                let mut sum = 0;
                for i in 0..self.numbers.len() as u64 {
                    let v = lua.call(self, args.get(0).clone(), vec![Value::Object(Object { class: 1, id: i })])?;
                    sum += v[0].integer().unwrap_or(0);
                }
                Ok(vec![sum.into()])
            }
        }
    }

    fn get(&mut self, lua: &mut Lua, o: Object, key: &Value) -> Result<Value> {
        match key {
            Value::Text(t) if t.is("number") => Ok(self.numbers[o.id as usize].into()),
            Value::Text(t) if t.is("add") => Ok(lua.add("add", ADD)),
            _ => Err(Error::new(format!("no {key:?} here"))),
        }
    }

    fn set(&mut self, _: &mut Lua, o: Object, key: &Value, value: Value) -> Result<()> {
        assert!(key.text().is_some_and(|t| t.is("number")));
        self.numbers[o.id as usize] = value.integer().ok_or(Error::new("a number, please"))?;
        Ok(())
    }

    fn name(&mut self, o: Object) -> String {
        format!("thing {}", o.id)
    }

    fn print(&mut self, line: &str) {
        self.said.push(line.into());
    }

    fn random(&mut self) -> u32 {
        0x8000_0000
    }
}

#[test]
fn a_program_around_it() {
    let mut game = Game { numbers: vec![1, 2, 3], said: vec![] };
    let mut lua = Lua::new();
    let each = lua.add("each", EACH);
    lua.set_global("each", each);
    lua.set_global("first", Value::Object(Object { class: 1, id: 0 }));
    let f = lua
        .compile(
            "game",
            br##"first:add(5):add(1) first.number = first.number * 2
            assert(first == first and first ~= 1)
            local sum = each(function(o) o.number = o.number + 1 return o.number end)
            print("sum", sum, first)
            assert(math.random(10) == 6 and math.random(5, 6) == 6 and math.random() == 0.5)
            assert(not pcall(function() return first.other end) and not pcall(function() first.number = "x" end))
            assert(not pcall(each, error))
            return sum"##,
        )
        .unwrap();
    assert_eq!(lua.call(&mut game, f, vec![]).unwrap(), [Value::Int(15 + 3 + 4)]);
    assert_eq!(game.said, ["sum\t22\tthing 0"]);
}

/// Saved in the middle of everything, and on again.
#[test]
fn saving() {
    const SCRIPT: &[u8] = br##"
        local count = 0
        local function up(n) count = count + n return count end
        local names = {z = 1, a = 2, m = 3, [1] = "one", [5] = "five"}
        shared = names
        for k, v in pairs(names) do
            local ok, e = pcall(function(...)
                for i, x in ipairs{...} do
                    local w = coroutine.wrap(function() for n = 1, 3 do coroutine.yield(up(n)) end end)
                    w() sleep(k, i, w())
                    if x == 3 then names[k] = nil error({count}) end
                    w()
                end
            end, 1, 2, 3)
            sleep(ok, e[1], count)
        end
        return count, next(names)
    "##;
    let mut lua = Lua::new();
    let sleep = lua.compile("sleep", b"function sleep(...) return coroutine.yield(...) end").unwrap();
    lua.call(&mut Nobody, sleep, vec![]).unwrap();
    let f = lua.compile("map", SCRIPT).unwrap();
    let t = lua.thread(f);
    let kept = lua.keep(Value::Thread(t));
    let go = |lua: &mut Lua, t| match lua.resume(&mut Nobody, t, vec![]).unwrap_or_else(|e| panic!("{e}")) {
        Resumed::Waits(v) => (v.iter().map(wusel_lua::written).collect::<Vec<_>>(), false),
        Resumed::Over(v) => (v.iter().map(wusel_lua::written).collect(), true),
    };
    let mut saved: Lua = lua.clone();
    let mut steps = 0;
    loop {
        let (a, over) = go(&mut lua, t);
        // the other one is saved, loaded and cleaned before every step
        let bytes = bincode::serialize(&saved).unwrap();
        saved = bincode::deserialize(&bytes).unwrap();
        assert_eq!(bincode::serialize(&saved).unwrap(), bytes);
        saved.clean_now();
        let Value::Thread(u) = *saved.kept(kept) else { panic!() };
        assert_eq!((a, over), go(&mut saved, u));
        steps += 1;
        if over {
            break;
        }
    }
    assert_eq!(steps, 5 * 4 + 1);
    assert_eq!(lua.status(t), Status::Over);
}

#[test]
fn cleaning() {
    let mut lua = Lua::new();
    let empty = lua.size();
    let f = lua
        .compile("t", b"keep = {} for i = 1, 1000 do local t = {i} t.me = t t.f = function() return t end if i % 100 == 0 then keep[#keep + 1] = t.f end end")
        .unwrap();
    lua.call(&mut Nobody, f, vec![]).unwrap();
    assert!(lua.size() > empty + 2000);
    lua.clean_now();
    assert_eq!(lua.size(), empty + 1 + 20);
    let f = lua.compile("u", b"local n = 0 for _, f in ipairs(keep) do n = n + f().me[1] end return n").unwrap();
    assert_eq!(lua.call(&mut Nobody, f, vec![]).unwrap(), [Value::Int(5500)]);
}

/// A script from anywhere must not stop the game or take all memory.
#[test]
fn bad_ones() {
    for source in [
        "while true do end",
        "repeat until pcall(function() while true do end end) and false",
        "local function f() pcall(f) pcall(f) end f() while true do end",
        "local s = 'x' while true do s = s .. s end",
        "return ('x'):rep(1e10)",
        "return ('x'):rep(1e8, 'yy')",
        "return (('a'):rep(30000)):find(('a-'):rep(20) .. 'b')",
        "return (('a'):rep(50) .. 'b'):find(('a*'):rep(50) .. 'c')",
        "local t = setmetatable({}, {__index = function(t, k) return t[k + 1] end}) return t[1]",
        "table.sort({3, 1, 2}, function(a, b) return error() end)",
        "local co co = coroutine.wrap(function() co() end) co()",
        "local function f() return coroutine.wrap(f)() end f()",
        "string.rep('x', -1)() ",
        "return table.unpack({}, 1, 1e8)",
        "local t = {} for i = 1, 1e9 do t = {t} end",
        "local t = {n = 1} for k in pairs(t) do t[k .. 'x'] = 1 t[k] = nil end while true do end",
    ] {
        let mut lua = Lua::new();
        lua.patience = 3_000_000;
        let begin = std::time::Instant::now();
        let f = lua.compile("bad", source.as_bytes()).unwrap();
        assert!(lua.call(&mut Nobody, f, vec![]).is_err(), "{source}");
        assert!(begin.elapsed().as_secs() < 5, "{:?}: {source}", begin.elapsed());
        // and the next one works
        let f = lua.compile("good", b"return 1").unwrap();
        assert_eq!(lua.call(&mut Nobody, f, vec![]).unwrap(), [Value::Int(1)]);
    }
    // a comparison without sense changes nothing but the order
    fine("local t = {} for i = 1, 100 do t[i] = i * 37 % 101 end table.sort(t, function() return true end) local n = 0 for _, v in ipairs(t) do n = n + v end assert(n == 5050)");
}
