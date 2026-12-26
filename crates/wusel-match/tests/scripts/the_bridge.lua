-- SPDX-License-Identifier: GPL-3.0-or-later
local me, robbers = player(1), player(2)
local castle = named("robbers' castle")
match.usual_end = false

local elder  = text{ en = "The elder", de = "Der Älteste" }
local hello  = text{ en = "Robbers hold the bridge. Will you help us?", de = "Räuber halten die Brücke. Hilfst du uns?" }
local yes    = text{ en = "Of course.", de = "Natürlich." }
local reward = text{ en = "What do I get for it?", de = "Was bekomme ich dafür?" }
local thanks = text{ en = "Then take our last gold, but hurry.", de = "Dann nimm unser letztes Gold, aber beeil dich." }
local found  = text{ en = "We know their castle now!", de = "Wir wissen jetzt, wo ihre Burg steht!" }

wait(3)
me:look(area("village"))
local answer = me:ask{ who = elder, text = hello, answers = { help = yes, gold = reward }, otherwise = "help" }
if answer == "gold" then
  me:give("gold", 4)
  me:say(thanks)
end

local boards = goal{ text = text{ en = "Store 20 boards", de = "Lagere 20 Bretter" },
                     count = function() return me:count("board") end, of = 20 }
local mine   = goal{ text = text{ en = "Build an iron mine", de = "Baue ein Eisenbergwerk" },
                     count = function() return me:count("iron_mine") end, of = 1 }

-- whoever asks for gold gets visitors
if answer == "gold" and me:has("free soldiers") then
  after(8 * minute, function()
    robbers:create("swordsman", 5, area("bridge")):attack(me)
  end)
end

on("player_lost", { player = me }, function() me:lose() end)

wait_for_goals(boards, mine)
me:reveal(area(castle, 10))
me:say(found, castle)
local take = goal{ text = text{ en = "Take the castle at the bridge", de = "Erobere die Burg an der Brücke" } }

-- taken, or burnt down: both will do
wait_until(function() return not castle.alive or castle.player == me end)
take:done()
store.gold = me:count("gold")   -- for the next mission
me:win()
