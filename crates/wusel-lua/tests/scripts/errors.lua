-- SPDX-License-Identifier: GPL-3.0-or-later
local ok, e = pcall(error, "x") assert(not ok and e == "x")
ok, e = pcall(error, {code = 5}) assert(not ok and e.code == 5)
ok, e = pcall(function() local t t.x = 1 end) assert(not ok and e:find("nil"))
assert(select("#", pcall(function() return 1, nil, nil end)) == 4)
ok, e = pcall(pcall, error, "in") assert(ok and e == false)
-- locals live on, also those that were captured where it went wrong
local see
ok = pcall(function() local n = 1 see = function() return n end n = 2 error("now") end)
assert(not ok and see() == 2)
ok, e = xpcall(function() error("a") end, function(m) return m .. "b" end) assert(not ok and e == "ab")
assert(select(3, xpcall(function(...) return ... end, print, 1, 2)) == 2)
-- through functions of the library
ok, e = pcall(table.sort, {3, 2, 1}, function() error("sorted") end) assert(not ok and e == "sorted")
ok, e = pcall(string.gsub, "abc", "b", function() error("sub") end) assert(e == "sub")
-- without end
local function f() return f() + 1 end
ok, e = pcall(f) assert(not ok and e:find("without end"))
local t = setmetatable({}, {}) getmetatable(t).__index = function(t, k) return t[k .. "x"] end
ok, e = pcall(function() return t.a end) assert(not ok and e:find("without end"))
local a, b = {}, {} setmetatable(a, {__index = b}) setmetatable(b, {__index = a})
assert(not pcall(function() return a.x end))
