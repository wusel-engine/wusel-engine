-- SPDX-License-Identifier: GPL-3.0-or-later
-- loops
local n = 0
for i = 1, 10 do if i == 5 then break end n = n + i end
assert(n == 10)
n = 0 for i = 10, 1, -3 do n = n * 100 + i end assert(n == 10070401)
for i = 1, 0 do error() end
for i = 1.0, 2 do assert(math.type(i) == "float") end
n = 0 for i = 1, 2.9 do n = n + i end assert(n == 3)
for i = math.maxinteger - 1, math.maxinteger do n = n + 1 end assert(n == 5)
local i = 0
while true do i = i + 1 if i > 5 then break end end assert(i == 6)
repeat local x = i i = i - 1 until x < 3 assert(i == 1)
-- the control variable is a copy
n = 0 for i = 1, 3 do n = n + i i = 10 end assert(n == 6)
-- goto
local out = {}
for i = 1, 5 do
    if i % 2 == 0 then goto continue end
    local inner = i
    out[#out + 1] = function() inner = inner + 1 return inner end
    ::continue::
end
assert(#out == 3 and out[1]() == 2 and out[1]() == 3 and out[3]() == 6)
do local k = 0 ::top:: k = k + 1 if k < 5 then goto top end assert(k == 5) end
-- nested breaks
n = 0
for a = 1, 3 do for b = 1, 3 do if b == 2 then break end n = n + 1 end if a == 2 then break end end
assert(n == 2)
-- if
local function kind(x) if x < 0 then return "less" elseif x == 0 then return "none" else return "more" end end
assert(kind(-1) == "less" and kind(0) == "none" and kind(1) == "more")
assert((nil and 1) == nil and (false or 2) == 2 and (1 and 2) == 2 and (1 or error()) == 1)
local t = nil assert(not (t and t.x))
