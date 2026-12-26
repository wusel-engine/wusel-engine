-- SPDX-License-Identifier: GPL-3.0-or-later
map{
  about = text{ en = "15 minutes of peace, 90 minutes of play, then points.",
                de = "15 Minuten Frieden, 90 Minuten Spiel, dann Punkte." },
  options = { cheats = 0, goal = "usual" },   -- fixed: the lobby shows them locked, with the reason
}

local start = { log = 20, board = 60, stone = 50, fish = 20, bread = 20, coal = 30, iron = 20, hammer = 6, axe = 4, saw = 2 }

for _, p in ipairs(players) do
  p:take("goods")                  -- whatever the map or the lobby gave
  for what, n in pairs(start) do p:give(what, n) end
end

match.peace(true)
clock{ text = text{ en = "Peace", de = "Frieden" }, seconds = 15 * minute }:wait()
match.peace(false)
players:say(text{ en = "The peace is over.", de = "Der Frieden ist vorbei." })

local points = score{
  text  = text{ en = "Points", de = "Punkte" },
  count = function(team) return team:count("land") // 100 + 5 * team:count("soldiers") + 10 * team:count("gold") end,
}

clock{ text = text{ en = "Until the end", de = "Bis zum Ende" }, seconds = 90 * minute }:wait()
if not points:best() then
  players:say(text{ en = "A tie: the next point decides.", de = "Gleichstand: Der nächste Punkt entscheidet." })
  wait_until(function() return points:best() end)
end
match.win(points:best())
