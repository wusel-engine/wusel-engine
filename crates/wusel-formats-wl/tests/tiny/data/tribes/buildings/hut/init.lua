-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

wl.Descriptions():new_productionsite_type {
   name = "hut",
   descname = _("Hut"),
   icon = dirname .. "menu.png",
   size = "small",
   buildcost = { log = 2 },
   return_on_dismantle = { log = 1 },
   aihints = {},
   animation_directory = dirname,
   animations = { idle = { hotspot = { 20, 30 } } },
   working_positions = { cutter = 1 },
   inputs = { { name = "axe", amount = 2 } },
   programs = {
      main = {
         descname = _("cutting"),
         actions = { "return=skipped unless economy needs log", "callworker=cut", "sleep=duration:20s" }
      }
   }
}
