-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

for i, name in ipairs { "flute", "log" } do
   wl.Descriptions():new_ware_type {
      name = name,
      descname = "Magic " .. name,
      icon = dirname .. "menu.png",
      animation_directory = dirname,
      animations = { idle = { hotspot = { 2, 6 } } }
   }
end
