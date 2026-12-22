-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

local walk = {
   hotspot = { 4, 9 }, fps = 10, frames = 10, columns = 5, rows = 2, directional = true
}

wl.Descriptions():new_worker_type {
   name = "cutter",
   descname = _("Cutter"),
   icon = dirname .. "menu.png",
   vision_range = 2,
   animation_directory = dirname,
   animations = { idle = { hotspot = { 4, 9 } } },
   spritesheets = { walk = walk, walkload = walk },
   buildcost = { carrier = 1, axe = 1 },
   experience = 10,
   becomes = "master",
   programs = {
      cut = {
         "findobject=attrib:tree radius:8",
         "walk=object",
         "animate=idle duration:9s",
         "callobject=fall",
         "createware=log",
         "return"
      }
   }
}
