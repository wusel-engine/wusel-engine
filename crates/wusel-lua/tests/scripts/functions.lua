-- SPDX-License-Identifier: GPL-3.0-or-later
local function many(...) return select("#", ...), ... end
assert(select("#", many(nil, nil)) == 3)
local a, b, c = many(7, 8) assert(a == 2 and b == 7 and c == 8)
a, b, c = (many(7, 8)) assert(a == 2 and b == nil)
local t = {many(1, 2), many(1, 2)} assert(#t == 4)
t = {many(1, 2), (many(1, 2))} assert(#t == 2)
t = {n = 1, 10, 20, [3] = 30, 40; 50} assert(t[3] == 40 and t[4] == 50 and t.n == 1)
-- more than 50 things in a list
t = {1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,
     41,42,43,44,45,46,47,48,49,50,51,52,53,54,55,56,57,58,59,60,many(61)}
assert(#t == 62 and t[51] == 51 and t[61] == 1 and t[62] == 61)
-- swap, and what is on the left is looked at first
local x, y = 1, 2 x, y = y, x assert(x == 2 and y == 1)
local i = 1 local l = {} i, l[i] = i + 1, 20 assert(i == 2 and l[1] == 20)
x, y = 1 assert(x == 1 and y == nil)
x, y = 1, 2, error == nil assert(y == 2)
-- captured locals: one for each round, shared by those who know it
local fs = {}
for i = 1, 3 do local n = i fs[i] = {function() n = n + 1 end, function() return n end} end
fs[1][1]() fs[1][1]() fs[2][1]()
assert(fs[1][2]() == 3 and fs[2][2]() == 3 and fs[3][2]() == 3)
local function counter() local n = 0 return function() n = n + 1 return function() return n end end end
local up = counter() local see = up() up() assert(see() == 2)
-- methods
local o = {n = 1} function o:add(k) self.n = self.n + k return self end function o.plain(a) return a end
assert(o:add(2):add(3).n == 6 and o.plain(5) == 5)
local deep = {a = {b = {}}} function deep.a.b.f() return "f" end function deep.a.b:g() return self end
assert(deep.a.b.f() == "f" and deep.a.b:g() == deep.a.b)
assert(("x"):rep(3) == "xxx" and #"abc" == 3 and ("%d"):format(5) == "5")
-- calls without brackets
local function same(v) return v end
assert(same"x" == "x" and same{1}[1] == 1 and same[[y]] == "y")
-- itself
local function fac(n) if n < 2 then return 1 end return n * fac(n - 1) end assert(fac(10) == 3628800)
-- what is missing is nil, what is too much is gone
local function two(a, b) return a, b end
local p, q = two(1) assert(p == 1 and q == nil) p, q = two(1, 2, 3) assert(q == 2)
local function rest(a, ...) local b, c = ... return a, b, c end
p, q = rest(1) assert(q == nil) p, q, x = rest(1, 2, 3, 4) assert(x == 3)
