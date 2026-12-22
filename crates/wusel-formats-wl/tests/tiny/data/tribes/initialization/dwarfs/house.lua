-- SPDX-License-Identifier: GPL-3.0-or-later
return {
   descname = "House",
   tooltip = "One house",
   func = function(player, shared_in_start)
      local sf = wl.Game().map.player_slots[player.number].starting_field
      if shared_in_start then
         sf = shared_in_start
      else
         player:allow_workers("all")
      end
      prefilled_buildings(player, { "house", sf.x, sf.y, wares = { log = 7 } })
   end
}
