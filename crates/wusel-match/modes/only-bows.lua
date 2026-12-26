-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name = text{ en = "Only bows", de = "Nur Bögen", es = "Solo arcos", fr = "Arcs seulement", ru = "Только луки", ["zh-Hans"] = "只用弓箭", pl = "Tylko łuki" },
  about = text{
    en = "Barracks train bowmen only. The first soldiers stay.", de = "Kasernen bilden nur Bogenschützen aus. Die ersten Soldaten bleiben.",
    es = "Los cuarteles solo entrenan arqueros. Los primeros soldados se quedan.", fr = "Les casernes ne forment que des archers. Les premiers soldats restent.",
    ru = "Казармы обучают только лучников. Первые солдаты остаются.", ["zh-Hans"] = "兵营只训练弓箭手。初始士兵保留。", pl = "Koszary szkolą tylko łuczników. Pierwsi żołnierze zostają.",
  },
  author = "Wusel Engine",
  games = { "s3", "s4" },
  settings = {
    guards = {
      default = true,
      text = text{
        en = "A swordsman for every new tower", de = "Ein Schwertkämpfer für jeden neuen Turm", es = "Un espadachín para cada torre nueva",
        fr = "Un épéiste pour chaque nouvelle tour", ru = "Мечник для каждой новой башни", ["zh-Hans"] = "每座新塔楼配一名剑士", pl = "Miecznik dla każdej nowej wieży",
      },
    },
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
