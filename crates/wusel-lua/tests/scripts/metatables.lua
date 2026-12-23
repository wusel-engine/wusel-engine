-- SPDX-License-Identifier: GPL-3.0-or-later
local Set = {} Set.__index = Set
function Set.new(...) local s = setmetatable({items = {}}, Set) for _, v in ipairs{...} do s.items[v] = true end return s end
function Set.__add(a, b) local s = Set.new() for k in pairs(a.items) do s.items[k] = true end for k in pairs(b.items) do s.items[k] = true end return s end
function Set.__len(a) local n = 0 for _ in pairs(a.items) do n = n + 1 end return n end
function Set.__eq(a, b) return #a == #b end
function Set.__lt(a, b) return #a < #b end
function Set.__le(a, b) return #a <= #b end
function Set.__call(self, x) return self.items[x] or false end
function Set.__tostring(a) return "set of " .. #a end
function Set.__concat(a, b) return tostring(a) .. "|" .. tostring(b) end
function Set:has(x) return self.items[x] end
local a, b = Set.new(1, 2), Set.new(2, 3)
assert(#(a + b) == 3 and a == b and a ~= a + b and a < a + b and a + b >= a and a:has(1) and a(2) and not a(3))
assert(tostring(a) == "set of 2" and a .. "x" == "set of 2|x" and "x" .. a == "x|set of 2")
assert(rawequal(a, a) and not rawequal(a, b))
-- what is not there
local log = {}
local t = setmetatable({}, {__index = function(_, k) return k .. "!" end, __newindex = function(t, k, v) rawset(t, k, v * 2) end})
assert(t.x == "x!") t.x = 4 assert(t.x == 8) t.x = 5 assert(t.x == 5)
local base = {deep = 1} local mid = setmetatable({}, {__index = base}) local top = setmetatable({}, {__index = mid})
assert(top.deep == 1 and top.no == nil)
local store = {} local p = setmetatable({}, {__newindex = store}) p.a = 1 assert(rawget(p, "a") == nil and store.a == 1)
assert(getmetatable(setmetatable({}, {__metatable = "mine"})) == "mine")
assert(not pcall(setmetatable, setmetatable({}, {__metatable = 1}), {}))
assert(-setmetatable({}, {__unm = function() return 5 end}) == 5)
for k, v in pairs(setmetatable({}, {__pairs = function() return next, {z = 1}, nil end})) do assert(k == "z") end
