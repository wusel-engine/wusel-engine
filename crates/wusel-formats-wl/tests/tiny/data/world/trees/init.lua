-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

local function tree(age, programs)
   wl.Descriptions():new_immovable_type {
      name = "tree_" .. age,
      descname = _("Tree"),
      size = "small",
      species = _("Oak"),
      terrain_affinity = {
         preferred_fertility = 600,
         preferred_humidity = 500,
         preferred_temperature = 290,
         pickiness = 50
      },
      programs = programs,
      animation_directory = dirname,
      animations = { idle = { basename = age, hotspot = { 2, 20 } } }
   }
end

tree("old", {
   main = { "animate=idle duration:10m", "remove=chance:12.5%", "seed=tree_young proximity:80%" },
   fall = { "remove=" }
})
tree("young", { main = { "animate=idle duration:1m5s", "grow=tree_old", "remove=" } })
