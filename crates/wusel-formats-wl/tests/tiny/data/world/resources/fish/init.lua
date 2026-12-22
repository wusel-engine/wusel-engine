-- SPDX-License-Identifier: GPL-3.0-or-later
local dirname = path.dirname(__file__)

wl.Descriptions():new_resource_type {
   name = "fish",
   descname = _("Fish"),
   max_amount = 20,
   timeout_ms = 300000,
   timeout_radius = 8,
   detectable = false,
   representative_image = dirname .. "few.png",
   editor_pictures = { [5] = dirname .. "few.png", [1000] = dirname .. "many.png" }
}
