-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name  = text{ en = "Only bows", de = "Nur Bögen" },
  about = text{ en = "Barracks train bowmen only. The first soldiers stay.",
                de = "Kasernen bilden nur Bogenschützen aus. Die ersten Soldaten bleiben." },
  games = { "s3", "s4" },
  settings = {
    guards = { default = true, text = text{ en = "A swordsman for every new tower", de = "Ein Schwertkämpfer für jeden neuen Turm" } },
  },
}

players:forbid("soldiers")
players:allow("bowman")

-- bowmen alone cannot hold a tower, nor take one
if setting.guards then
  on("building_finished", { what = "towers" }, function(e)
    e.building:man("swordsman", 1)
  end)
end
