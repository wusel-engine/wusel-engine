-- SPDX-License-Identifier: GPL-3.0-or-later
-- What calls back and waits is written in Lua itself, so that it can be saved in the middle. The
-- names are kept here: a script may have variables of its own that are called like them.
local wait, every, on, random, match = wait, every, on, random, match
local pcall, error, type, tostring, pairs, ipairs, unpack = pcall, error, type, tostring, pairs, ipairs, table.unpack

function wait_until(ready, seconds)
  local late = seconds and match.time + seconds
  while true do
    local answer = ready()
    if answer then return answer end
    if late and match.time >= late then return nil end
    wait(1)
  end
end

-- Rules: "when … then …" as plain data, so that a page can show them as blocks.

local SIGNS = { ["<"] = true, [">"] = true, ["<="] = true, [">="] = true, ["=="] = true, ["~="] = true }
local PARTS = { name = true, on = true, when = true, does = true, pause = true, times = true }

local function get(thing, name) return thing[name] end

local function compare(a, sign, b)
  if sign == "==" then return a == b end
  if sign == "~=" then return a ~= b end
  if sign == "<" then return a < b end
  if sign == ">" then return a > b end
  if sign == "<=" then return a <= b end
  return a >= b
end

-- A text instead of somebody means a part of the event: "player" is whom it is about.
local function named(who, heard)
  if type(who) == "string" and not heard then
    error('"' .. who .. '" would be a part of an event, but this rule has no `on`')
  end
  return who
end

local function question(q, heard)
  if type(q) == "function" then return q end
  if type(q) ~= "table" or type(q[1]) ~= "string" then
    error('a condition is written like this: { "soldiers", player(1), "<", 10 }')
  end
  local what, last = q[1], #q
  if what == "any" or what == "all" or what == "not" then
    local parts = {}
    for i = 2, last do parts[i - 1] = question(q[i], heard) end
    -- any: one of them; all: each of them; not: none of them
    return function(e)
      for _, part in ipairs(parts) do
        if part(e) then
          if what ~= "all" then return what == "any" end
        elseif what == "all" then
          return false
        end
      end
      return what ~= "any"
    end
  end
  if what == "chance" then
    local percent = q[2]
    if type(percent) ~= "number" then error('{ "chance", 30 } is 30 percent') end
    return function() return random(100) <= percent end
  end
  local sign, than
  if last > 2 and SIGNS[q[last - 1]] then sign, than, last = q[last - 1], q[last], last - 2 end
  local who = match
  if last > 1 then who = named(q[2], heard) end
  -- something they are or can be asked, or else how many of it they have
  local counts = false
  return function(e)
    local of = who
    if type(of) == "string" then of = e[of] end
    if of == nil then return false end
    local is
    if not counts then
      local there, v = pcall(get, of, what)
      if there then
        is = v
        if type(v) == "function" then is = v(of, unpack(q, 3, last)) end
      elseif pcall(get, of, "count") then
        counts = true
      else
        error(v)
      end
    end
    if counts then is = of:count(what, unpack(q, 3, last)) end
    if what == "time" and of == match then is = is / 60 end
    if type(is) == "table" then is = #is end
    if not sign then return is and is ~= 0 end
    local other = than
    if type(other) == "function" then other = other(e) end
    return compare(is, sign, other)
  end
end

local function deed(d, heard)
  if type(d) == "function" then return d end
  if type(d) ~= "table" or type(d[1]) ~= "string" then
    error('what a rule does is written like this: { "give", player(1), "board", 5 }')
  end
  local what, last = d[1], #d
  if what == "wait" then
    return function() wait(d[2]) end
  end
  if last < 2 then error('"' .. what .. '" needs somebody: { "' .. what .. '", player(1) }') end
  local who = named(d[2], heard)
  return function(e)
    local of = who
    if type(of) == "string" then of = e[of] end
    if of ~= nil then of[what](of, unpack(d, 3, last)) end
  end
end

-- One of them needs no braces around it.
local function list(r, name)
  local all = r[name]
  if all == nil then return {} end
  if type(all) == "function" or type(all) == "table" and type(all[1]) == "string" then return { all } end
  if type(all) ~= "table" then error("`" .. name .. "` is a list in braces") end
  return all
end

local rules = 0

function rule(r)
  if type(r) ~= "table" then error("a rule is written like this: rule{ when = { … }, does = { … } }") end
  for key in pairs(r) do
    if not PARTS[key] then error("a rule has no `" .. tostring(key) .. "`, only name, on, when, does, pause and times") end
  end
  local heard, which = r.on, {}
  if type(heard) == "table" then
    heard = r.on[1]
    for key, v in pairs(r.on) do
      if key ~= 1 then which[key] = v end
    end
  end
  -- the dice are thrown last, when everything else is true
  local asks, dice, deeds = {}, {}, {}
  for _, q in ipairs(list(r, "when")) do
    local to = asks
    if type(q) == "table" and q[1] == "chance" then to = dice end
    to[#to + 1] = question(q, heard)
  end
  for i, d in ipairs(list(r, "does")) do deeds[i] = deed(d, heard) end
  if #deeds == 0 then error("a rule needs `does`: what happens then") end
  local pause, left = r.pause, r.times
  if pause == nil then pause = heard and 0 or 1 end
  if type(pause) ~= "number" or pause < 0 then error("`pause` is a number of minutes") end
  if left ~= nil and (type(left) ~= "number" or left < 1) then error("`times` is a number from 1") end

  rules = rules + 1
  local called = r.name and '"' .. tostring(r.name) .. '"' or tostring(rules)
  local rests, job = 0, nil
  local function go(e)
    for _, ask in ipairs(asks) do
      if not ask(e) then return end
    end
    rests = match.time + pause * 60
    for _, die in ipairs(dice) do
      if not die(e) then return end
    end
    if left then
      left = left - 1
      if left < 1 then job:stop() end
    end
    for _, d in ipairs(deeds) do d(e) end
  end
  local function round(e)
    if match.time < rests or left and left < 1 then return end
    local fine, why = pcall(go, e)
    if not fine then error("rule " .. called .. ": " .. tostring(why)) end
  end
  if heard then job = on(heard, which, round) else job = every(1, round) end
  return job
end
