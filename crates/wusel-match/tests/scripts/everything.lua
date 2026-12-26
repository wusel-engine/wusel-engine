-- SPDX-License-Identifier: GPL-3.0-or-later
-- Uses everything once, and says what is not as it should be. Player 1 is a person, player 2 a
-- computer player who does not have to do anything.

local function is(got, wanted, what)
  if got ~= wanted then print("WRONG " .. what .. ": " .. tostring(got) .. " instead of " .. tostring(wanted)) end
end
local function yes(got, what)
  if not got then print("WRONG " .. what .. ": no") end
end

local a, b = player(1), player(2)
-- in The Settlers II and I nobody commands single people
local commands = match.has("free_soldiers")
match.usual_end = false
is(match.usual_end, false, "usual_end")

-- players and teams
is(#players, 2, "players")
is(#teams, 2, "teams")
is(a.team, teams[1], "team")
is(teams[2].players[1], b, "the player of a team")
is(players.people[1], a, "people")
is(players.computers[1], b, "computers")
is(a.number, 1, "number")
yes(a.alive and b.alive and teams[1].alive, "alive")
yes(a:has("levels") and a:has("woodcutter"), "has")
is(match.has("ships"), a.game ~= "s1", "has ships")
is(match.has("roads"), not commands, "has roads")
print(a.game, a.tribe, b.game, b.tribe, match.games[1])

-- places
local home = a.start
yes(home:distance(b.start) > 20, "distance")
is(home:distance(home), 0, "no distance")
local gate = home:edge()
yes(gate and gate ~= home, "edge")
yes(area(home, 5):has(home) and not area(home, 5):has(b.start), "area.has")
is(area(home, 5).center, home, "center")

-- the land, and what grows on it
is(home.player, a, "whose land")
is(home.ground, "land", "ground")
yes(gate:reaches(home) and home:reaches(gate), "a way to the edge")
local wide = area(home, 60)
local trees, rocks = wide:count("trees"), wide:count("rocks")
yes(trees > 0, "trees")
is(wide:count({ "trees", "rocks" }), trees + rocks, "both")
yes(a:count("trees", wide) <= trees and a:count("trees") <= trees, "own trees")
print("trees", trees, a:count("trees"), "rocks", rocks)

-- goods
is(a:give("board", 20), 20, "given boards")
local boards = a:count("board")
yes(boards >= 20, "boards")
is(a:take("board", 5), 5, "taken boards")
is(a:count("board"), boards - 5, "boards left")

-- what may be built
is(a:allowed("castle"), true, "allowed")
players:forbid({ "castle", "soldiers" })
is(a:allowed("castle"), false, "forbidden castle")
is(b:allowed("bowman"), false, "forbidden bowman")
players:allow("bowman")
is(b:allowed("bowman"), commands, "allowed bowman")
is(b:allowed("swordsman"), false, "forbidden swordsman")
players:allow({ "castle", "soldiers" })
is(b:allowed("swordsman"), true, "allowed swordsman")

-- events: what happens is written down
local heard = {}
local function hear(name, which)
  on(name, which, function(e)
    yes(e.event == name, "its name")
    heard[name] = e
    heard[#heard + 1] = name
  end)
end
hear("building_finished", { player = a, what = "towers" })
hear("building_placed", { player = a, what = "woodcutter" })
hear("building_taken", { from = a })
hear("building_lost", { what = "towers" })
hear("unit_made", { what = "swordsman" })
hear("unit_died", { what = "soldiers", player = b })
hear("area_entered", { area = area(gate, 12), player = b })
hear("area_left", { area = area(gate, 12), player = b })
hear("area_taken", { area = area(home, 4) })
hear("player_lost")
hear("match_over")
hear("clock_over")
hear("goal_done")
local never = on("unit_made", function() error("this was stopped") end)
never:stop()

-- buildings
-- (in Widelands a tower takes the land at its feet, and the headquarters must not stand there)
local spot = a.game == "wl" and place(home.x + 7, home.y) or home
local tower = a:build("tower", spot)
yes(tower, "a tower")
is(tower.kind, "tower", "its kind")
is(tower.player, a, "its player")
yes(tower.finished and tower.alive and tower:is("towers") and not tower:is("mines"), "a finished tower")
yes(a:count("towers") >= (commands and 2 or 1), "towers")
local site = a:build("woodcutter", home, { site = true })
yes(site and not site.finished, "a building site")
wait(1)
is(heard.building_finished.building, tower, "the event of the tower")
is(heard.building_finished.what, "tower", "what it is")
is(heard.building_placed.building, site, "the event of the site")
yes(tower:man(commands and "bowman" or "swordsman", 1) <= 1, "one more inside")

-- people
local before = b:count("swordsman")
local band = b:create("swordsman", 5, commands and gate or b.start, { level = 2 })
is(b:count("swordsman"), before + 5, "five more")
is(#band, commands and 5 or 0, "five swordsmen")
if commands then
  is(band[1].level, 2, "level")
  is(band[1].health, 100, "health")
  is(band[1].player, b, "player")
  is(band[1].kind, "swordsman", "kind")
  yes(band[1]:is("soldiers") and not band[1]:is("bowman"), "is")
  is(b:count("swordsman", area(gate, 20)), 5, "around the gate")
  is(#area(gate, 20):units("soldiers", b), 5, "the same")

  wait(2)
  is(heard.unit_made.unit.player, b, "the event of the swordsmen")
  band:go(home)
  local came = wait_for("area_left", { area = area(gate, 12), player = b, seconds = 60 })
  yes(came, "they went away")
  is(came.unit:is("swordsman"), true, "who went")
  wait(1)
  -- (an arrow from the tower may have been first)
  local was = band[1].health
  band:hurt(30)
  yes(math.abs(was - 30 - band[1].health) <= 1, "hurt: " .. was .. " " .. band[1].health)
  band:heal(10)
  yes(math.abs(was - 20 - band[1].health) <= 1, "healed: " .. was .. " " .. band[1].health)
  band:heal()
  is(band[1].health, 100, "healthy")
  band[5]:hurt(100)
  is(band[5].alive, false, "dead")
  wait(1)
  is(heard.unit_died.what, "swordsman", "who died")
  is(heard.unit_died.player, b, "whose it was")
  band:remove()
  is(band[1].alive, false, "gone")
  is(band[1].player, nil, "nobody's")
  is(#b:units("swordsman", area(home, 30)), 0, "none is left")
end

-- the tower changes its owner; only between players of the same game
if a.game == b.game then
  tower:give_to(b)
  is(tower.player, b, "the new owner")
  wait(1)
  is(heard.building_taken.player, b, "the event of the tower")
  is(heard.building_taken.from, a, "whose it was")
  is(heard.building_taken.building, tower, "the same tower")
end
tower:remove()
is(tower.alive, false, "the tower is gone")
wait(1)
is(heard.building_lost.what, "tower", "a lost tower")

-- a workshop that stands still
local hut = a:build("woodcutter", home)
yes(hut and hut.working, "it works")
hut:stop()
is(hut.working, false, "it stands still")
hut:go_on()
is(hut.working, true, "it works again")

-- clocks, goals and scores
local c = clock{ text = text{ en = "Peace", de = "Frieden" }, seconds = 3 }
yes(c.running and c.left <= 3, "a clock")
c:wait()
is(heard.clock_over, nil, "told after this")
wait(1)
is(heard.clock_over.clock, c, "the event of the clock")
is(c.left, 0, "no time left")
local still = clock{ text = "Still", seconds = 5, paused = true }
wait(1)
is(still.left, 5, "it stands")
still:go()
still:pause()
still:remove()

local g = goal{ text = "Boards", count = function() return a:count("board") end, of = boards + 5 }
is(g.state, "open", "a new goal")
after(2, function() a:give("board", 30) end)
yes(wait_for_goals(g), "goals")
is(g.state, "done", "a goal")
wait(1)
is(heard.goal_done.goal, g, "the event of the goal")
local failed = goal{ text = "Never" }
start(function() wait(1) failed:fail() end)
is(wait_for_goals(failed), false, "a failed goal")

local s = score{ text = "Points", count = function(t) return t == teams[1] and 5 or 3 end }
wait(2)
is(s:best(), teams[1], "the best")
is(s:of(teams[2]), 3, "points")

-- time
local rounds = 0
local again = every(1, function() rounds = rounds + 1 end)
wait(5.5)
again:stop()
is(rounds, 5, "rounds")
wait(2)
is(rounds, 5, "no more rounds")
is(wait_until(function() return false end, 2), nil, "too late")
is(wait_until(function() return 7 end), 7, "at once")

-- texts
local hello = text{ en = "{who} has {n} {what}", de = "{who} hat {n} {what}" }
a:say(hello{ who = a, n = 5, what = "board" }, home)
a:look(home)
a:point(home)
players:say("Hello!")

-- an error ends only its own line, and what is no word is a mistake
start(function() a:give("goods", 1) end)
wait(0)
local fine, why = pcall(function() return a:count("bo" .. "rad") end)
is(fine, false, "a wrong word")
yes(tostring(why):find("board", 1, true), "what was meant")

-- the end
b:lose()
is(b.alive, false, "out")
wait(2)
is(heard.player_lost.player, b, "who has lost")
match.win(a)
wait(2)
is(heard.match_over.teams[1], a.team, "who has won")
print("done")
