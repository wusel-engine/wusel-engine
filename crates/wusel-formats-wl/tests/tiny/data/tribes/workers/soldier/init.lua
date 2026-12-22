-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

local walk = {
   hotspot = { 4, 9 }, fps = 10, frames = 10, columns = 5, rows = 2, directional = true
}

local all = {
   min_health = 0, max_health = 1, min_attack = 0, max_attack = 1,
   min_defense = 0, max_defense = 1, min_evade = 0, max_evade = 1
}

wl.Descriptions():new_soldier_type {
   name = "soldier",
   descname = _("Soldier"),
   icon = dirname .. "menu.png",
   vision_range = 2,
   animation_directory = dirname,
   animations = { idle = { hotspot = { 4, 9 } } },
   spritesheets = { walk = walk, walkload = walk },
   health = { max_level = 1, base = 100, increase_per_level = 50, pictures = { "0.png", "1.png" } },
   defense = { max_level = 1, base = 100, increase_per_level = 50, pictures = { "0.png", "1.png" } },
   evade = { max_level = 1, base = 100, increase_per_level = 50, pictures = { "0.png", "1.png" } },
   attack = {
      max_level = 1, base = 100, maximum = 200, increase_per_level = 50,
      pictures = { "0.png", "1.png" }
   },
   attack_success_w = { idle = all },
   attack_success_e = { idle = all },
   attack_failure_w = { idle = all },
   attack_failure_e = { idle = all },
   evade_success_w = { idle = all },
   evade_success_e = { idle = all },
   evade_failure_w = { idle = all },
   evade_failure_e = { idle = all },
   die_w = { idle = all },
   die_e = { idle = all },
   idle = { idle = all },
   walk = {
      {
         range = all,
         ne = "walk_ne", e = "walk_e", se = "walk_se", sw = "walk_sw", w = "walk_w", nw = "walk_nw"
      }
   }
}
