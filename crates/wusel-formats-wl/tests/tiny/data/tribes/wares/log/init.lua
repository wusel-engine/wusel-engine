-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

wl.Descriptions():new_ware_type {
   name = "log",
   descname = _("Log"),
   icon = dirname .. "menu.png",
   animation_directory = dirname,
   animations = { idle = { hotspot = { 2, 6 } } }
}
