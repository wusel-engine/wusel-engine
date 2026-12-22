-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

local walk = {
   hotspot = { 4, 9 }, fps = 10, frames = 10, columns = 5, rows = 2, directional = true
}

wl.Descriptions():new_critter_type {
   name = "hare",
   descname = _("Hare"),
   size = 2,
   reproduction_rate = 60,
   appetite = 30,
   herbivore = { "tree" },
   programs = { remove = { "remove=" } },
   animation_directory = dirname,
   animations = { idle = { hotspot = { 1, 1 } } },
   spritesheets = { walk = walk }
}
