-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name  = text{ en = "King of the hill", de = "König des Hügels" },
  about = text{ en = "Your clock runs while you own the hill. The first at zero wins.",
                de = "Deine Uhr läuft, solange dir der Hügel gehört. Wer zuerst bei null ist, gewinnt." },
  areas = { hill = 8 },   -- on maps without one: a circle in the middle, about as far for everybody
  settings = { minutes = { default = 20, from = 5, to = 60, text = text{ en = "Minutes", de = "Minuten" } } },
}

local hill, clocks = area("hill"), {}
local holds = text{ en = "{who}: the hill", de = "{who}: der Hügel" }
local taken = text{ en = "{who} took the hill!", de = "{who} hat den Hügel erobert!" }

for _, team in ipairs(teams) do
  clocks[team] = clock{ text = holds{ who = team }, seconds = setting.minutes * minute, paused = true }
end

on("area_taken", { area = hill }, function(e)
  if e.from then clocks[e.from]:pause() end
  if e.team then
    clocks[e.team]:go()
    players:say(taken{ who = e.team }, hill)
  end
end)

on("clock_over", function(e)
  for team, c in pairs(clocks) do
    if c == e.clock then match.win(team) end
  end
end)
