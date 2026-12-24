-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name  = text{ en = "Waves", de = "Wellen" },
  about = text{ en = "All people against more and more attackers.", de = "Alle Menschen gegen immer mehr Angreifer." },
  games = { "s3", "s4" },
  seat  = "raiders",               -- the lobby keeps one seat for the script
  settings = { waves = { default = 12, from = 3, to = 50, text = text{ en = "Waves", de = "Wellen" } } },
}

local raiders, defenders = seat("raiders"), players.people
local coming = text{ en = "Wave {n} of {all}", de = "Welle {n} von {all}" }
match.usual_end = false
raiders:buildings():remove()     -- nobody lives there: they only come and fight
raiders:units():remove()

on("player_lost", function()
  for _, p in ipairs(defenders) do
    if p.alive then return end
  end
  match.win(raiders)
end)

clock{ text = text{ en = "Until the first wave", de = "Bis zur ersten Welle" }, seconds = 15 * minute }:wait()

for n = 1, setting.waves do
  players:say(coming{ n = n, all = setting.waves })
  for _, p in ipairs(defenders) do
    if p.alive then
      local gate = p.start:edge()
      raiders:create("swordsman", 3 + 2 * n, gate, { level = math.min(3, 1 + n // 4) }):attack(p)
      if n % 3 == 0 then raiders:create("bowman", 2 * n, gate):attack(p) end
    end
  end
  -- the next one comes after six minutes, or when nearly all are beaten
  wait_until(function() return raiders:count("soldiers") < 5 end, 6 * minute)
  wait(minute)
end

-- all beaten, or twenty minutes held out: bowmen alone never take a tower
wait_until(function() return raiders:count("soldiers") == 0 end, 20 * minute)
match.win(defenders)
