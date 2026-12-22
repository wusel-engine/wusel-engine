-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)
local picture = { hotspot = { 1, 1 } }

wl.Descriptions():new_tribe {
   name = "dwarfs",
   animation_directory = dirname,
   animations = {
      flag = picture,
      frontier = picture,
      pinned_note = picture,
      bridge_normal_e = picture,
      bridge_normal_se = picture,
      bridge_normal_sw = picture,
      bridge_busy_e = picture,
      bridge_busy_se = picture,
      bridge_busy_sw = picture,
   },
   bridge_height = 8,
   collectors_points_table = { { ware = "log", points = 1 } },
   roads = { busy = { "busy.png" }, normal = { "normal.png" }, waterway = { "water.png" } },
   resource_indicators = {
      [""] = { [0] = "tree_old" },
      fish = { [10] = "tree_young", [20] = "tree_old" }
   },
   wares_order = {
      {
         { name = "log", preciousness = 5, default_target_quantity = 40 },
         { name = "axe", preciousness = 1 }
      }
   },
   workers_order = {
      { { name = "carrier" }, { name = "ferryman" }, { name = "builder" }, { name = "soldier" } },
      { { name = "cutter" }, { name = "master" } }
   },
   immovables = { { name = "tree_old" }, { name = "tree_young" } },
   buildings = {
      { name = "hut", helptexts = { purpose = "Cuts trees" } },
      { name = "house" },
      { name = "port" }
   },
   builder = "builder",
   carriers = { "carrier" },
   geologist = "cutter",
   scouts_house = "hut",
   soldier = "soldier",
   ship = "ship",
   ferry = "ferryman",
   port = "port"
}
