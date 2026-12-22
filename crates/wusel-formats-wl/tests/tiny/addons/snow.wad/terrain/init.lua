-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

for i, name in ipairs { "snow", "meadow" } do
   wl.Descriptions():new_terrain_type {
      name = name,
      descname = "Cold " .. name,
      is = "arable",
      valid_resources = {},
      default_resource = "",
      default_resource_amount = 0,
      textures = path.list_files(dirname .. name .. "_??.png"),
      dither_layer = 10 + i,
      temperature = 260,
      humidity = 500,
      fertility = 100
   }
end
