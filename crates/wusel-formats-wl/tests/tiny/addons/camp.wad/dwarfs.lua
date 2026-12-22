-- SPDX-License-Identifier: GPL-3.0-or-later
return {
   descname = "Camp",
   tooltip = "Two houses",
   func = function(player)
      local sf = wl.Game().map.player_slots[player.number].starting_field
      place_building_in_region(player, "hut", sf:region(6), { inputs = { axe = 2 } })
   end
}
