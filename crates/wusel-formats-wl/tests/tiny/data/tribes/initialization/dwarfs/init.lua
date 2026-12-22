-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

return {
   name = "dwarfs",
   author = "Nobody",
   descname = "Dwarfs",
   tooltip = "Small people",
   icon = dirname .. "icon.png",
   script = dirname .. "units.lua",
   starting_conditions = { dirname .. "house.lua" }
}
