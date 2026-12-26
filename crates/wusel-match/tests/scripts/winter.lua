-- SPDX-License-Identifier: GPL-3.0-or-later
-- An example for whoever wants to write the script of a map.
local me = player(1)

me:say("Welcome! Winter is near. Store 20 boards.")
local boards = goal{ text = "Store 20 boards", count = function() return me:count("board") end, of = 20 }

-- help, once, if it takes too long
after(15 * minute, function()
  if boards.state == "open" then
    me:give("board", 5)
    me:say("The neighbours send five boards.")
  end
end)

wait_for_goals(boards)
local answer = me:ask{
  text    = "The neighbours want to trade. Ten boards for five swordsmen?",
  answers = { yes = "Agreed", no = "No, thank you" },
}
if answer == "yes" then
  me:take("board", 10)
  me:create("swordsman", 5)
end
me:win()
