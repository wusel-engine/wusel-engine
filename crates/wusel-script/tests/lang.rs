//! Lua 3.2 semantics the shipped scripts depend on.

use wusel_script::{Host, Lua, NoHost, Value};

fn run(src: &str) -> Lua {
    let mut l = Lua::new();
    if let Err(e) = l.exec(&mut NoHost, "test", src.as_bytes()) {
        panic!("{e}");
    }
    l
}

fn num(l: &Lua, g: &str) -> f64 {
    match l.get_global(g) {
        Value::Num(n) => n,
        v => panic!("{g} = {v:?}"),
    }
}

fn s(l: &Lua, g: &str) -> String {
    match l.get_global(g) {
        Value::Str(s) => s.to_string_lossy(),
        v => panic!("{g} = {v:?}"),
    }
}

#[test]
fn truth_and_comparisons() {
    let l = run(
        "a = (0 and 1) ; b = (nil or 2); c = (1 == 1); d = (1 == 2); e = not nil; f = not 0\n\
                 g = (1 < 2); h = (\"a\" < \"b\"); i = (\"10\" == 10)",
    );
    assert_eq!(num(&l, "a"), 1.0);
    assert_eq!(num(&l, "b"), 2.0);
    assert_eq!(num(&l, "c"), 1.0);
    assert!(l.get_global("d").is_nil());
    assert_eq!(num(&l, "e"), 1.0);
    assert!(l.get_global("f").is_nil());
    assert_eq!(num(&l, "g"), 1.0);
    assert_eq!(num(&l, "h"), 1.0);
    assert!(l.get_global("i").is_nil());
}

#[test]
fn and_or_same_precedence() {
    // 3.2: `and` and `or` are one left-associative level.
    let l = run("x = 1 or nil and nil");
    assert!(l.get_global("x").is_nil());
    let l = run("x = nil and 1 or 2");
    assert_eq!(num(&l, "x"), 2.0);
}

#[test]
fn arithmetic_and_coercion() {
    let l = run(
        "a = 1 + 2 * 3 - 4 / 2; b = \"10\" + 5; c = -2 + 3; d = 1 .. 2; e = 0.5 .. \"x\"\n\
                 f = 1/3; g = 10 .. \"\"; h = 2 - -3",
    );
    assert_eq!(num(&l, "a"), 5.0);
    assert_eq!(num(&l, "b"), 15.0);
    assert_eq!(num(&l, "c"), 1.0);
    assert_eq!(s(&l, "d"), "12");
    assert_eq!(s(&l, "e"), "0.5x");
    assert_eq!(num(&l, "f"), 1.0 / 3.0);
    assert_eq!(s(&l, "g"), "10");
    assert_eq!(num(&l, "h"), 5.0);
}

#[test]
fn concat_right_assoc_and_precedence() {
    let l = run("x = \"a\" .. 1 + 2 .. \"b\"");
    assert_eq!(s(&l, "x"), "a3b");
}

#[test]
fn functions_locals_multiple_results() {
    let l = run("function f(a, b) local c = a + b; return c, a, b end\n\
         x, y, z, w = f(1, 2)\n\
         function g() return f(3, 4) end\n\
         p, q = g()\n\
         t = {}\n function t.add(a) return a + 1 end\n r = t.add(1)\n\
         local l1 = 5\n while l1 > 0 do local inner = l1; l1 = l1 - 1 end\n ll = l1");
    assert_eq!(num(&l, "x"), 3.0);
    assert_eq!(num(&l, "y"), 1.0);
    assert_eq!(num(&l, "z"), 2.0);
    assert!(l.get_global("w").is_nil());
    assert_eq!(num(&l, "p"), 7.0);
    assert_eq!(num(&l, "q"), 3.0);
    assert_eq!(num(&l, "r"), 2.0);
    assert_eq!(num(&l, "ll"), 0.0);
    assert!(l.get_global("inner").is_nil());
}

#[test]
fn tables_and_library() {
    let l = run(
        "t = {10, 20, 30; n = 3}\n a = getn(t)\n u = {5, 6, 7, 8}\n b = getn(u)\n\
         v = tremove(u, 2)\n c = getn(u)\n d = u[2]\n e = u[4]\n\
         w = {x = {1, 2, 3}}\n tinsert(w.x, 4)\n f = getn(w.x)\n\
         k = next(w.x, nil)\n sum = 0 i = next(u, nil)\n while i do sum = sum + 1 i = next(u, i) end\n\
         r = {y = 2; [1] = 'a'}\n g = r[1] .. r.y\n h = type(r) .. type(nil) .. type(1) .. type(print)\n\
         m = strsub(\"hello\", 2, 3) .. strlen(\"abc\") .. format(\"%d-%5.2f-%s\", 3.7, 1.5, \"z\")\n\
         n = tostring(nil) .. tostring(12) .. strupper('ab')",
    );
    assert_eq!(num(&l, "a"), 3.0);
    assert_eq!(num(&l, "b"), 4.0);
    assert_eq!(num(&l, "v"), 6.0);
    assert_eq!(num(&l, "c"), 3.0);
    assert_eq!(num(&l, "d"), 7.0);
    assert!(l.get_global("e").is_nil());
    assert_eq!(num(&l, "f"), 4.0);
    assert_eq!(num(&l, "k"), 1.0);
    assert_eq!(s(&l, "g"), "a2");
    assert_eq!(s(&l, "h"), "tablenilnumberfunction");
    assert_eq!(s(&l, "m"), "el33- 1.50-z");
    assert_eq!(s(&l, "n"), "nil12AB");
}

#[test]
fn next_order_is_insertion_order() {
    // MCD2_trojan4 drops piles in `next` order over a list table.
    let l = run(
        "t = {{a=1},{a=2},{a=3},{a=4},{a=5},{a=6},{a=7},{a=8},{a=9}}\n out = ''\n\
         i = next(t, nil)\n while i do out = out .. t[i].a i = next(t, i) end",
    );
    assert_eq!(s(&l, "out"), "123456789");
}

#[test]
fn upvalues_varargs_methods() {
    let l = run(
        "function mk(x) return function(y) return %x + y end end\n a = mk(10)(5)\n\
         function va(...) return arg.n, arg[2] end\n b, c = va(7, 8, 9)\n\
         o = {v = 3}\n function o:get(d) return self.v + d end\n e = o:get(1)",
    );
    assert_eq!(num(&l, "a"), 15.0);
    assert_eq!(num(&l, "b"), 3.0);
    assert_eq!(num(&l, "c"), 8.0);
    assert_eq!(num(&l, "e"), 4.0);
}

#[test]
fn bisection_sqrt_is_exact_ieee() {
    // MCD2_maya4 computes square roots by bisection with doubles.
    let l = run(
        "function sqrt(x) local lo, hi = 0, x\n while hi - lo > 0.001 do local m = (lo + hi) / 2\n\
         if m * m > x then hi = m else lo = m end end return lo end\n r = sqrt(2)",
    );
    let mut lo = 0.0f64;
    let mut hi = 2.0f64;
    while hi - lo > 0.001 {
        let m = (lo + hi) / 2.0;
        if m * m > 2.0 { hi = m } else { lo = m }
    }
    assert_eq!(num(&l, "r").to_bits(), lo.to_bits());
}

#[test]
fn errors_have_location_and_do_not_poison_state() {
    let mut l = Lua::new();
    let e = l
        .exec(
            &mut NoHost,
            "map.txt",
            b"x = 1\n\ninit_GetUserPosition()\nx = 2",
        )
        .unwrap_err();
    assert!(e.msg.starts_with("map.txt:3:"), "{}", e.msg);
    assert!(e.msg.contains("not a function"), "{}", e.msg);
    assert_eq!(num(&l, "x"), 1.0);
    let e = l
        .exec(&mut NoHost, "s.txt", b"if x then\n y = = 2 end")
        .unwrap_err();
    assert!(e.msg.starts_with("s.txt:2:"), "{}", e.msg);
    let e = l
        .exec(&mut NoHost, "s.txt", b"t = nil\nz = t.field")
        .unwrap_err();
    assert!(e.msg.starts_with("s.txt:2:"), "{}", e.msg);
    // Still usable.
    l.exec(&mut NoHost, "ok", b"x = 3").unwrap();
    assert_eq!(num(&l, "x"), 3.0);
}

#[test]
fn endless_loop_is_stopped() {
    let mut l = Lua::new();
    l.step_limit = 10_000;
    let e = l.exec(&mut NoHost, "loop", b"while 1 do end").unwrap_err();
    assert!(e.msg.contains("step limit"));
}

struct Counter(u32);

impl Host for Counter {
    fn call(&mut self, _: &mut Lua, id: u32, args: &[Value]) -> Result<Vec<Value>, String> {
        self.0 += 1;
        Ok(vec![Value::Num(id as f64 + args.len() as f64)])
    }
}

#[test]
fn host_functions_and_snapshot() {
    let mut l = Lua::new();
    let t = l.new_table();
    l.set_field(&t, "F", Value::Host(40));
    l.set_global("Game", t);
    let mut h = Counter(0);
    l.exec(
        &mut h,
        "h",
        b"a = Game.F(1, 2)\nfunction cb() a = a + 1 end\nVars = {Save1 = 5}",
    )
    .unwrap();
    assert_eq!(num(&l, "a"), 42.0);
    assert_eq!(h.0, 1);
    // Serialise, restore, and call a function defined before the snapshot.
    let bytes = bincode::serialize(&l).unwrap();
    let mut r: Lua = bincode::deserialize(&bytes).unwrap();
    let cb = r.get_global("cb");
    r.call(&mut h, &cb, vec![]).unwrap();
    assert_eq!(num(&r, "a"), 43.0);
    assert_eq!(bincode::serialize(&r).unwrap().len(), bytes.len());
    // The original is independent.
    assert_eq!(num(&l, "a"), 42.0);
}

#[test]
fn garbage_collection_keeps_reachable() {
    let mut l = Lua::new();
    l.exec(&mut NoHost, "gc", b"keep = {1, {2}}\nfunction f() local t = {} return t end\nn = 0\nwhile n < 5000 do f() n = n + 1 end")
        .unwrap();
    let before = l.live_objects();
    l.collect_garbage(&[]);
    assert!(l.live_objects() < before);
    l.exec(&mut NoHost, "gc2", b"x = keep[2][1]").unwrap();
    assert_eq!(num(&l, "x"), 2.0);
}
