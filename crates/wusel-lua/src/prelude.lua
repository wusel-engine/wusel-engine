-- SPDX-License-Identifier: GPL-3.0-or-later
-- What is easiest to say in Lua itself, so that `yield` works through it.
local step = ...

local function handled(handler, fine, ...)
   if fine then
      return true, ...
   end
   return false, handler(...)
end

function xpcall(f, handler, ...)
   return handled(handler, pcall(f, ...))
end

local function passed(fine, ...)
   if fine then
      return ...
   end
   error((...), 0)
end

function coroutine.wrap(f)
   local co = coroutine.create(f)
   return function(...)
      return passed(coroutine.resume(co, ...))
   end
end

function string.gmatch(s, pattern)
   local at
   local function go(to, ...)
      at = to
      if to then
         return ...
      end
   end
   return function()
      if at ~= false then
         return go(step(s, pattern, at))
      end
   end
end
