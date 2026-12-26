-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name = text{ en = "Capital", de = "Hauptstadt", es = "Capital", fr = "Capitale", ru = "Столица", ["zh-Hans"] = "都城", pl = "Stolica" },
  about = text{
    en = "Whoever loses the tower or headquarters they began with is out, whatever else they own.",
    de = "Wer den Turm oder das Hauptquartier verliert, womit er begonnen hat, scheidet aus, egal was ihm sonst noch gehört.",
    es = "Quien pierde la torre o el cuartel general con que empezó queda fuera, tenga lo que tenga.",
    fr = "Qui perd la tour ou le quartier général de ses débuts est éliminé, quoi qu'il possède d'autre.",
    ru = "Кто теряет башню или штаб, с которых начал, выбывает, чем бы он ещё ни владел.",
    ["zh-Hans"] = "失去开局塔楼或总部的玩家出局，不论还拥有什么。",
    pl = "Kto straci wieżę lub kwaterę główną, z którą zaczynał, odpada, cokolwiek jeszcze ma.",
  },
  author = "Wusel Engine",
  games = { "s1", "s2", "s3", "s4", "wl" },
  settings = {
    minutes = {
      default = 0, from = 0, to = 120,
      text = text{ en = "From this minute on", de = "Ab dieser Minute", es = "A partir de este minuto", fr = "À partir de cette minute", ru = "Начиная с этой минуты", ["zh-Hans"] = "从第几分钟开始", pl = "Od tej minuty" },
    },
  },
}

local guard = text{
  en = "This is your capital. Lose it and you are out!", de = "Das ist deine Hauptstadt. Verlierst du sie, bist du raus!",
  es = "Esta es tu capital. ¡Si la pierdes, quedas fuera!", fr = "Voici votre capitale. Perdez-la et vous êtes éliminé !",
  ru = "Это ваша столица. Потеряете её — и вы выбыли!", ["zh-Hans"] = "这是你的都城。失去它就会出局！", pl = "To jest twoja stolica. Jeśli ją stracisz, odpadasz!",
}
local fallen = text{
  en = "The capital of {who} has fallen!", de = "Die Hauptstadt von {who} ist gefallen!", es = "¡Ha caído la capital de {who}!",
  fr = "La capitale de {who} est tombée !", ru = "Столица игрока {who} пала!", ["zh-Hans"] = "{who} 的都城已陷落！", pl = "Stolica gracza {who} padła!",
}

wait(setting.minutes * minute)

local capitals = {}
local function choose(p)
  local tower = p:buildings("headquarters")[1] or p:buildings("towers")[1]
  if tower then
    capitals[p] = tower
    p:say(guard, tower)
  end
end
for _, p in ipairs(players) do choose(p) end

every(1, function()
  for _, p in ipairs(players) do
    local tower = capitals[p]
    if not p.alive then
      capitals[p] = nil
    elseif not tower then
      choose(p)          -- somebody who began without one gets it with the first tower
    elseif tower.player ~= p then
      capitals[p] = nil
      players:say(fallen{ who = p })
      p:lose()
    end
  end
end)
