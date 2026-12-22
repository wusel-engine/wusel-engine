-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

wl.Descriptions():new_warehouse_type {
   name = "house",
   descname = _("House"),
   icon = dirname .. "menu.png",
   size = "medium",
   buildcost = { log = 2 },
   return_on_dismantle = { log = 1 },
   aihints = {},
   animation_directory = dirname,
   animations = { idle = { hotspot = { 20, 30 } } },
   heal_per_second = 100,
   conquers = 5,
   max_garrison = 9
}
