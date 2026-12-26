-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name = text{ en = "Helping hand", de = "Helfende Hand", es = "Una mano amiga", fr = "Coup de main", ru = "Рука помощи", ["zh-Hans"] = "援助之手", pl = "Pomocna dłoń" },
  about = text{
    en = "Again and again whoever has the fewest soldiers and the least land gets goods and a few soldiers. Good for players of different strength.",
    de = "Immer wieder bekommt, wer am wenigsten Soldaten und Land hat, Waren und ein paar Soldaten. Gut, wenn nicht alle gleich stark spielen.",
    es = "Una y otra vez, quien menos soldados y tierra tiene recibe mercancías y algunos soldados. Ideal para jugadores de distinto nivel.",
    fr = "Régulièrement, celui qui a le moins de soldats et de terres reçoit des marchandises et quelques soldats. Idéal pour des joueurs de niveaux différents.",
    ru = "Снова и снова тот, у кого меньше всего солдат и земли, получает товары и нескольких солдат. Хорошо для игроков разной силы.",
    ["zh-Hans"] = "每隔一段时间，士兵和土地最少的玩家会得到物资和少量士兵。适合水平不同的玩家。",
    pl = "Kto ma najmniej żołnierzy i ziemi, co jakiś czas dostaje towary i kilku żołnierzy. Dobre dla graczy o różnej sile.",
  },
  author = "Wusel Engine",
  games = { "s1", "s2", "s3", "s4", "wl" },
  settings = {
    minutes = { default = 10, from = 2, to = 60, text = text{ en = "Every so many minutes", de = "Alle so viele Minuten", es = "Cada cuántos minutos", fr = "Toutes les … minutes", ru = "Раз во столько минут", ["zh-Hans"] = "间隔分钟数", pl = "Co ile minut" } },
    soldiers = { default = 3, from = 0, to = 20, text = text{ en = "Soldiers", de = "Soldaten", es = "Soldados", fr = "Soldats", ru = "Солдаты", ["zh-Hans"] = "士兵", pl = "Żołnierze" } },
    goods = { default = 10, from = 0, to = 50, text = text{ en = "Of each good", de = "Von jeder Ware", es = "De cada mercancía", fr = "De chaque marchandise", ru = "Каждого товара", ["zh-Hans"] = "每种物资数量", pl = "Każdego towaru" } },
  },
}

local help = text{
  en = "Help has come for {who}.", de = "Hilfe ist da für {who}.", es = "Ha llegado ayuda para {who}.",
  fr = "De l'aide est arrivée pour {who}.", ru = "Прибыла помощь: {who}.", ["zh-Hans"] = "{who} 得到了援助。", pl = "Nadeszła pomoc: {who}.",
}

every(setting.minutes * minute, function()
  local weakest, least, others = nil, nil, 0
  for _, p in ipairs(players) do
    if p.alive then
      others = others + 1
      local strength = 40 * p:count("soldiers") + p:count("land") // 20
      if not least or strength < least then weakest, least = p, strength end
    end
  end
  if others < 2 then return end
  for _, good in ipairs({ "board", "stone", "fish", "bread", "coal", "iron" }) do
    weakest:give(good, setting.goods)
  end
  if setting.soldiers > 0 then weakest:create("swordsman", setting.soldiers, weakest) end
  players:say(help{ who = weakest })
end)
