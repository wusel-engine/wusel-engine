-- SPDX-License-Identifier: GPL-3.0-or-later
local function gen(n) return coroutine.wrap(function() for i = 1, n do coroutine.yield(i, i * i) end return "end" end) end
local g = gen(2) local a, b = g() assert(a == 1 and b == 1) a, b = g() assert(a == 2 and b == 4) assert(g() == "end") assert(not pcall(g))
local n = 0 for i in gen(5) do if i == "end" then break end n = n + i end assert(n == 15)
-- what resume gives comes out of yield
local co = coroutine.create(function(a, b)
    assert(a == 1 and b == 2)
    local c = coroutine.yield(a + b) assert(c == "c")
    local d, e = coroutine.yield() assert(d == nil and e == nil)
    return "x", "y"
end)
assert(coroutine.status(co) == "suspended")
local ok, v = coroutine.resume(co, 1, 2) assert(ok and v == 3)
assert(select("#", coroutine.resume(co, "c")) == 1)
local ok, x, y = coroutine.resume(co) assert(ok and x == "x" and y == "y" and coroutine.status(co) == "dead")
ok, v = coroutine.resume(co) assert(not ok and v == "cannot resume dead coroutine")
-- errors inside
co = coroutine.create(function() local x = nil; return x.y end)
ok, v = coroutine.resume(co) assert(not ok and type(v) == "string" and coroutine.status(co) == "dead")
-- yield through pcall and loops of its own
co = coroutine.wrap(function() local ok, e = pcall(function() coroutine.yield(1) error("late") end) coroutine.yield(e) for k in coroutine.wrap(function() coroutine.yield("in") end) do coroutine.yield(k) end return "done" end)
assert(co() == 1 and co() == "late" and co() == "in" and co() == "done")
co = coroutine.wrap(function() return pcall(coroutine.yield, 5) end) assert(co() == 5) a, b = co(6) assert(a == true and b == 6)
co = coroutine.create(function() end) ok, a, b = pcall(coroutine.resume, co) assert(ok and a == true and b == nil)
-- inside each other
local outer outer = coroutine.create(function()
    local inner = coroutine.create(function() assert(coroutine.status(outer) == "normal") assert(not coroutine.resume(outer)) coroutine.yield("i") end)
    coroutine.resume(inner) assert(coroutine.status(inner) == "suspended") coroutine.yield("o") coroutine.resume(inner) assert(coroutine.status(inner) == "dead") return coroutine.status(outer)
end)
ok, v = coroutine.resume(outer) assert(v == "o") ok, v = coroutine.resume(outer) assert(v == "running")
-- locals of a waiting one that others know
local set, get
co = coroutine.wrap(function() local n = 1 set = function(v) n = v end get = function() return n end coroutine.yield() n = n + 1 coroutine.yield(n) end)
co() set(10) assert(get() == 10 and co() == 11 and get() == 11)
-- not through the library
co = coroutine.create(function() table.sort({2, 1}, function() coroutine.yield() end) end)
ok, v = coroutine.resume(co) assert(not ok and v:find("not possible"))
