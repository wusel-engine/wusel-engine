// SPDX-License-Identifier: GPL-3.0-or-later

//! The evaluator alone; no data files needed.

use wusel_formats_wl::lua::{Host, Limits, Lua, Message, NoHost, Value};

/// Runs a script and writes its result as text.
fn eval(source: &str) -> String {
    let mut lua = Lua::new(Limits::default());
    match lua.run(&mut NoHost, "test.lua", source) {
        Ok(value) => lua.display(&value),
        Err(e) => format!("error {e}"),
    }
}

#[track_caller]
fn check(source: &str, expected: &str) {
    assert_eq!(eval(source), expected, "{source}");
}

#[test]
fn arithmetic_and_precedence() {
    check("return 1 + 2 * 3", "7");
    check("return (1 + 2) * 3", "9");
    check("return 2 ^ 3 ^ 2", "512.0");
    check("return -2 ^ 2", "-4.0");
    check("return 7 / 2", "3.5");
    check("return 7 // 2 .. '|' .. -7 // 2", "3|-4");
    check("return 7 % 3 .. '|' .. -7 % 3 .. '|' .. 7 % -3", "1|2|-2");
    check("return 5.5 // 2 .. '|' .. -5.5 % 2", "2.0|0.5");
    check("return 0x10 + 1e2", "116.0");
    check("return '10' + 5", "15");
    check("return not nil == true", "true");
    check("return 1 < 2 and 2 or 3", "2");
    check("return nil and 1 or false or 'x'", "x");
    check("return 3 & 5 | 8 ~ 1", "9");
    check("return 1 << 4 >> 1", "8");
    check("return 'a' .. 1 .. 2.5 .. 'b' == 'a12.5b'", "true");
    check("return 1 == 1.0", "true");
    check(
        "return 9223372036854775807 + 1 == -9223372036854775807 - 1",
        "true",
    );
    check(
        "return 2 <= 2.5 and 3 > 2 and 'a' < 'b' and 'b' >= 'b'",
        "true",
    );
}

#[test]
fn strings() {
    check(r#"return "a\tb\65\x42\u{e9}\z   c""#, "a\tbAB\u{e9}c");
    check("return [[\nline 1\nline 2]]", "line 1\nline 2");
    check("return [==[a]]b]=]c]==]", "a]]b]=]c");
    check("return #'abc'", "3");
    check("return ('hello'):sub(2, -2)", "ell");
    check("return ('hello'):sub(-3) .. ('x'):rep(3, ',')", "llox,x,x");
    check("return ('Ab'):upper() .. ('Ab'):lower()", "ABab");
    check("return ('a,b;c'):gsub('[,;]', '.')", "a.b.c");
    check(
        "return ('hello world'):gsub('(%a+) (%a+)', '%2 %1')",
        "world hello",
    );
    check("return ('key = value'):match('^(%w+)%s*=')", "key");
    check("return ('x.png'):find('.', 1, true)", "2");
    check("return ('x.png'):find('%.png$')", "2");
    check("return ('x[1]'):match('[]%d]+')", "1]");
    check(
        "local s = '' for a, b in ('k=v,x=y'):gmatch('(%a)=(%a)') do s = s .. b .. a end return s",
        "vkyx",
    );
    check(
        "return ('%s has %d (%5.2f%%) %05d|%-3s|'):format('A', 3, 2.5, 42, 'x')",
        "A has 3 ( 2.50%) 00042|x  |",
    );
    check(
        "return ('%2% and %1%, %1$s %%'):bformat('a', 'b')",
        "b and a, a %",
    );
    check("return ('%d seconds'):bformat(5)", "5 seconds");
    check(
        "return tostring(1e100) == tostring(1e100) and tostring(3.0)",
        "3.0",
    );
    check(
        "return tonumber('0x1F') + tonumber('  12 ') + tonumber('11', 2)",
        "46",
    );
    check("return tonumber('x')", "nil");
}

#[test]
fn tables() {
    check(
        "local t = {1, 2, 3; x = 4, ['y z'] = 5} return #t + t.x + t['y z']",
        "12",
    );
    check(
        "local t = {} t[3] = 'c' t[1] = 'a' t[2] = 'b' return #t",
        "3",
    );
    check("local t = {1, 2, 3} t[#t] = nil return #t", "2");
    check("local t = {[1.0] = 'a'} return t[1]", "a");
    check("local k = {0, 0} local t = {[k] = 7} return t[k]", "7");
    check(
        "local t = {b = 1, a = 2, 10, 20} t.c = 3 t.b = nil \
         local s = '' for k, v in pairs(t) do s = s .. k .. v .. ' ' end return s",
        "110 220 a2 c3 ",
    );
    check(
        "local t = {5, 6, x = 1, y = 2} for k in pairs(t) do t[k] = nil end \
         return next(t)",
        "nil",
    );
    check(
        "local t = {3, 1, 2} table.sort(t) return table.concat(t, ',')",
        "1,2,3",
    );
    check(
        "local t = {3, 1, 2} table.sort(t, function(a, b) return a > b end) \
         return table.concat(t, ',')",
        "3,2,1",
    );
    check(
        "local t = {1, 3} table.insert(t, 2, 2) table.insert(t, 4) \
         return table.remove(t, 1) .. table.concat(t)",
        "1234",
    );
    check(
        "return select('#', table.unpack({1, 2, 3})) .. select(2, 'a', 'b')",
        "3b",
    );
}

#[test]
fn functions_and_scopes() {
    check(
        "local function fac(n) if n < 2 then return 1 end return n * fac(n - 1) end return fac(10)",
        "3628800",
    );
    check(
        "local fs = {} for i = 1, 3 do fs[i] = function() i = i + 1 return i end end \
         return fs[1]() + fs[1]() + fs[3]()",
        "9",
    );
    check(
        "local function counter() local n = 0 return function() n = n + 1 return n end end \
         local a, b = counter(), counter() a() a() return a() .. b()",
        "31",
    );
    check(
        "local function f(...) return select('#', ...), ... end return (f(1, nil, 3))",
        "3",
    );
    check(
        "local function f(...) local a, b = ... return b end return f(1, 2)",
        "2",
    );
    check(
        "t = {n = 1} function t:add(x) self.n = self.n + x return self end return t:add(2):add(3).n",
        "6",
    );
    check("local x = 1 do local x = 2 end return x", "1");
    check("local x = 5 local x = x + 1 return x", "6");
    check(
        "local i = 0 repeat local j = i i = i + 1 until j >= 3 return i",
        "4",
    );
    check(
        "local s = 0 for i = 10, 1, -3 do s = s + i end return s",
        "22",
    );
    check(
        "local n = 0 while true do n = n + 1 if n > 5 then break end end return n",
        "6",
    );
    check(
        "local a, b, c = (function() return 1, 2, 3 end)() return a + b + c",
        "6",
    );
    check("local a, b = 1, 2 a, b = b, a return a .. b", "21");
    check(
        "if false then return 1 elseif nil then return 2 else return 3 end",
        "3",
    );
    check("return pcall(error, 'no')", "false");
    check(
        "local ok, e = pcall(function() local x = nil; x.y = 1 end) return e",
        "attempt to index a nil value",
    );
    check("return f{1, 2}", "error test.lua:1: unknown function 'f'");
}

#[test]
fn errors_name_the_line() {
    check(
        "local a\n\nreturn a.b",
        "error test.lua:3: attempt to read 'b' of a nil value",
    );
    check(
        "local t = {\n  1,\n  2\n",
        "error test.lua:4: '}' expected near the end of the file",
    );
    check("x = = 1", "error test.lua:1: unexpected '='");
    check(
        "return 'a' + 1",
        "error test.lua:1: attempt to calculate with a string value",
    );
    check("x = 'abc", "error test.lua:1: unfinished string");
    check("goto a", "error test.lua:1: goto is not supported");
    check(
        "setmetatable({}, {})",
        "error test.lua:1: unknown function 'setmetatable'",
    );
    check(
        "return 1 // 0",
        "error test.lua:1: attempt to divide by zero",
    );
}

#[test]
fn limits_hold() {
    let run = |source: &str| eval(source);
    assert!(run("while true do end").contains("runs too long"));
    assert!(run("pcall(function() while true do end end) return 1").contains("runs too long"));
    assert!(run("local s = 'x' while true do s = s .. s end").contains("too much memory"));
    assert!(run("local t = {} while true do t[#t + 1] = {} end").contains("too much memory"));
    assert!(run("return ('x'):rep(1 << 40)").contains("too much memory"));
    assert!(run("local function f() return f() end return f()").contains("too deeply"));
    assert!(run("local function f() return 1 + f() end return pcall(f)").contains("too deeply"));
    assert!(run("return ('a'):rep(3000):find(('a*'):rep(30) .. 'b')").contains("too"));
    for open in [
        "(",
        "{",
        "- ",
        "not ",
        "do ",
        "f(",
        "a[",
        "if a then ",
        "function() ",
    ] {
        assert!(
            run(&format!("return {}", open.repeat(100_000))).starts_with("error"),
            "{open}"
        );
    }
    assert!(run(&"do ".repeat(100_000)).contains("too deeply"));
    assert!(run(&format!("return 1{}", " + 1".repeat(100_000))).contains("too deeply"));
    assert!(run(&format!("return a{}", ".a".repeat(100_000))).contains("too deeply"));
    assert_eq!(
        run(&format!("return #('a'{})", " .. 'a'".repeat(10_000))),
        "10001"
    );
}

/// The interpreter must also fit on a thread with a small stack.
#[test]
fn deepest_nesting_fits_a_small_stack() {
    let thread = std::thread::Builder::new().stack_size(1 << 20);
    let worker = thread.spawn(|| {
        let nested = format!("{}1{}", "{(".repeat(48), ")}".repeat(48));
        assert!(eval(&format!("return {nested}")).starts_with("table"));
        // Every kind of node between two calls.
        let f = "local function f(n) while true do if n then for i = 1, 1 do \
                 return {x = -(1 + f(n .. 'a'))} end end end end return f('')";
        assert!(eval(f).contains("too deeply"));
        let deep = format!(
            "local function f() return {}f(){} end return f()",
            "{(".repeat(40),
            ")}".repeat(40)
        );
        assert!(eval(&deep).contains("too deeply"));
        assert!(eval("local function f() return pcall(f) end return f()").contains("too deeply"));
        assert!(
            eval("local function f(a, b) table.sort({1, 2}, f) end f()").contains("too deeply")
        );
    });
    worker.unwrap().join().unwrap();
}

/// Random changes of a real-looking file give an error or a result, never a
/// panic.
#[test]
fn damaged_files_do_not_panic() {
    let source = "push_textdomain('x') local d = path.dirname(__file__) \
        local t = {name = 'a', [1] = 2, {3}, f = function(a, ...) return a .. ... end} \
        for i, v in ipairs(t) do t[i] = ('%d'):format(#v) end \
        while t.name ~= 'b' do t.name = 'b' end return t.name:gsub('(b)', '%1%1')";
    let mut seed = 1u32;
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 8) as usize % n
    };
    for _ in 0..20_000 {
        let mut bytes = source.as_bytes().to_vec();
        for _ in 0..1 + random(3) {
            let at = random(bytes.len());
            match random(3) {
                0 => bytes[at] = 32 + random(95) as u8,
                1 => drop(bytes.remove(at)),
                _ => bytes.insert(at, b"()[]{}'\"%.=~-"[random(13)]),
            }
        }
        let limits = Limits {
            steps: 5_000,
            memory: 1 << 20,
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let _ = Lua::new(limits).run(&mut NoHost, "x", &text);
    }
}

#[derive(Default)]
struct Files {
    calls: Vec<String>,
}

impl Host for Files {
    fn read(&mut self, path: &str) -> Result<String, String> {
        match path {
            "dir/a.lua" => Ok("shared = 'from a' return {file = __file__}".into()),
            "dir/loop.lua" => Ok("include 'dir/loop.lua'".into()),
            _ => Err(format!("{path} not found")),
        }
    }
    fn translate(&mut self, m: &Message) -> Option<String> {
        self.calls
            .push(format!("{}/{:?}/{}", m.domain, m.context, m.text));
        (m.text == "Log").then(|| "Baumstamm".into())
    }
    fn get(&mut self, _: &mut Lua, object: u32, key: &str) -> Result<Value, String> {
        Ok(match (object, key) {
            (0, "Descriptions") => Value::Host(1),
            _ => return Err(format!("no {key}")),
        })
    }
    fn call(
        &mut self,
        lua: &mut Lua,
        object: u32,
        method: &str,
        args: Vec<Value>,
    ) -> Result<Vec<Value>, String> {
        if object == 1 {
            return Ok(vec![Value::Host(2)]);
        }
        let Some(Value::Table(t)) = args.first() else {
            return Err("a table is needed".into());
        };
        let name = lua.display(&lua.table(*t).field("name"));
        self.calls.push(format!("{method} {name}"));
        Ok(Vec::new())
    }
}

#[test]
fn host_functions() {
    let mut host = Files::default();
    let mut lua = Lua::new(Limits::default());
    lua.set_global("wl", Value::Host(0));
    let source = "
        push_textdomain('tribes')
        local d = wl.Descriptions()
        d:new_ware_type{ name = pgettext('ware', 'Log') }
        d:new_ware_type{ name = _('Stone') }
        pop_textdomain()
        local a = include(path.dirname(__file__) .. 'a.lua')
        return a.file .. ' ' .. shared .. ' ' .. __file__ .. ' ' .. ngettext('one', 'more', 2)";
    let result = lua.run(&mut host, "dir/test.lua", source).unwrap();
    assert_eq!(lua.display(&result), "dir/a.lua from a dir/test.lua more");
    assert_eq!(
        host.calls,
        [
            "tribes/Some(\"ware\")/Log",
            "new_ware_type Baumstamm",
            "tribes/None/Stone",
            "new_ware_type Stone",
            "/None/one",
        ]
    );
    let e = lua.run(&mut host, "x.lua", "\nd = wl.Nothing").unwrap_err();
    assert_eq!(e.to_string(), "x.lua:2: no Nothing");
    let e = lua.run(&mut host, "x.lua", "include 'no.lua'").unwrap_err();
    assert_eq!(e.to_string(), "x.lua:1: no.lua not found");
    let e = lua
        .run(&mut host, "x.lua", "include 'dir/loop.lua'")
        .unwrap_err();
    assert!(e.to_string().contains("too deeply"), "{e}");
}
