-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

wl.Descriptions():new_terrain_type {
   name = "meadow",
   descname = _("Meadow"),
   is = "arable",
   valid_resources = { "fish" },
   default_resource = "fish",
   default_resource_amount = 5,
   textures = path.list_files(dirname .. "meadow_??.png"),
   dither_layer = 10,
   temperature = 290,
   humidity = 500,
   fertility = 600
}
