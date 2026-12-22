-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

local walk = {
   hotspot = { 4, 9 }, fps = 10, frames = 10, columns = 5, rows = 2, directional = true
}

wl.Descriptions():new_carrier_type {
   name = "carrier",
   descname = _("Carrier"),
   icon = dirname .. "menu.png",
   vision_range = 2,
   animation_directory = dirname,
   animations = { idle = { hotspot = { 4, 9 } } },
   spritesheets = { walk = walk, walkload = walk },
   buildcost = {}
}
