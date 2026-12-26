-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name = text{ en = "Waves", de = "Wellen", es = "Oleadas", fr = "Vagues", ru = "Волны", ["zh-Hans"] = "敌潮", pl = "Fale" },
  about = text{
    en = "All people together against more and more attackers from the edge of the map. One place is theirs.",
    de = "Alle Menschen zusammen gegen immer mehr Angreifer vom Rand der Karte. Ein Platz gehört ihnen.",
    es = "Todas las personas juntas contra cada vez más atacantes que llegan del borde del mapa. Un puesto es de ellos.",
    fr = "Tous les joueurs ensemble contre des assaillants toujours plus nombreux venus du bord de la carte. Une place est la leur.",
    ru = "Все люди вместе против всё большего числа нападающих с края карты. Одно место занято ими.",
    ["zh-Hans"] = "所有玩家共同抵御从地图边缘来犯、越来越多的敌人。其中一个席位属于他们。",
    pl = "Wszyscy ludzie razem przeciw coraz liczniejszym napastnikom z brzegu mapy. Jedno miejsce należy do nich.",
  },
  author = "Wusel Engine",
  games = { "s3", "s4" },
  seat = { raiders = text{ en = "Raiders", de = "Räuber", es = "Asaltantes", fr = "Pillards", ru = "Разбойники", ["zh-Hans"] = "强盗", pl = "Łupieżcy" } },
  settings = {
    waves = { default = 12, from = 1, to = 50, text = text{ en = "Waves", de = "Wellen", es = "Oleadas", fr = "Vagues", ru = "Волны", ["zh-Hans"] = "波数", pl = "Fale" } },
    first = {
      default = 15, from = 1, to = 120,
      text = text{ en = "Minutes until the first", de = "Minuten bis zur ersten", es = "Minutos hasta la primera", fr = "Minutes avant la première", ru = "Минут до первой", ["zh-Hans"] = "首波前的分钟数", pl = "Minuty do pierwszej" },
    },
    size = {
      default = "normal",
      choices = {
        small = text{ en = "small", de = "klein", es = "pequeñas", fr = "petites", ru = "малые", ["zh-Hans"] = "小", pl = "małe" },
        normal = text{ en = "normal", de = "normal", es = "normales", fr = "normales", ru = "обычные", ["zh-Hans"] = "普通", pl = "zwykłe" },
        large = text{ en = "large", de = "groß", es = "grandes", fr = "grandes", ru = "большие", ["zh-Hans"] = "大", pl = "duże" },
      },
      text = text{ en = "How many come", de = "Wie viele kommen", es = "Cuántos vienen", fr = "Combien viennent", ru = "Сколько приходит", ["zh-Hans"] = "来犯规模", pl = "Ilu przychodzi" },
    },
  },
}

local raiders, defenders = seat("raiders"), players.people
local coming = text{
  en = "Wave {n} of {all} is coming!", de = "Welle {n} von {all} kommt!", es = "¡Llega la oleada {n} de {all}!",
  fr = "La vague {n} sur {all} arrive !", ru = "Идёт волна {n} из {all}!", ["zh-Hans"] = "第 {n} 波来袭，共 {all} 波！", pl = "Nadchodzi fala {n} z {all}!",
}
local until_then = text{
  en = "Until the first wave", de = "Bis zur ersten Welle", es = "Hasta la primera oleada",
  fr = "Avant la première vague", ru = "До первой волны", ["zh-Hans"] = "距离第一波", pl = "Do pierwszej fali",
}
local times = ({ small = 1, normal = 2, large = 4 })[setting.size]

match.usual_end = false
raiders:buildings():remove()     -- nobody lives there: they only come and fight
raiders:units():remove()
for _, p in ipairs(defenders) do p:peace(defenders, true) end

on("player_lost", function()
  for _, p in ipairs(defenders) do
    if p.alive then return end
  end
  match.win(raiders)
end)

clock{ text = until_then, seconds = setting.first * minute }:wait()

for n = 1, setting.waves do
  players:say(coming{ n = n, all = setting.waves })
  for _, p in ipairs(defenders) do
    if p.alive then
      local gate = p.start:edge() or p.start
      raiders:create("swordsman", 2 + times * n, gate, { level = math.min(3, 1 + n // 4) }):attack(p)
      if n % 3 == 0 then raiders:create("bowman", times * n, gate):attack(p) end
    end
  end
  -- the next one comes after six minutes, or when nearly all are beaten
  wait_until(function() return raiders:count("soldiers") < 5 end, 6 * minute)
  wait(minute)
end

-- all beaten, or twenty minutes held out: bowmen alone never take a tower
wait_until(function() return raiders:count("soldiers") == 0 end, 20 * minute)
match.win(defenders)
