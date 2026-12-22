-- SPDX-License-Identifier: GPL-3.0-or-later
local d = wl.Descriptions()
d:modify_unit("tribe", "dwarfs", "add_ware", "flute", 0, 10, 3, {})
d:modify_unit("productionsite", "hut", "input", "add_ware", "flute", 4)
d:modify_unit("productionsite", "hut", "programs", "set", "main", {
   descname = "playing",
   actions = { "consume=flute", "sleep=duration:5s", "produce=log:2" }
})
d:modify_unit("building", "house", "buildcost", "set", "axe", 3)
d:modify_unit("worker", "cutter", "experience", 77)
d:modify_unit("ware", "log", "preciousness", "dwarfs", 9)
