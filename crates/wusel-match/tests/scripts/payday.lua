-- SPDX-License-Identifier: GPL-3.0-or-later
-- An example for whoever wants to write a mode.
mode{
  name     = "Payday",
  about    = "Gold for everybody, again and again.",
  games    = { "s1", "s2", "s3", "s4", "wl" },
  settings = {
    minutes = { default = 10, from = 1, to = 60, text = "Minutes between two paydays" },
  },
}

every(setting.minutes * minute, function()
  players:give("gold", 5)
  players:say("Payday! Five bars of gold for everybody.")
end)
