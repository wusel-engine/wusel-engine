-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

local walk = {
   hotspot = { 4, 9 }, fps = 10, frames = 10, columns = 5, rows = 2, directional = true
}

wl.Descriptions():new_ship_type {
   name = "ship",
   descname = _("Ship"),
   capacity = 30,
   vision_range = 4,
   hitpoints = 100,
   min_attack = 1,
   max_attack = 2,
   defense = 3,
   attack_accuracy = 50,
   heal_per_second = 1,
   names = { "One" },
   animation_directory = dirname,
   animations = { idle = { hotspot = { 9, 9 } } },
   spritesheets = { sail = walk }
}
