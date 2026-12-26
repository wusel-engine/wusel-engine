-- SPDX-License-Identifier: GPL-3.0-or-later
mode{
  name = text{
    en = "King of the hill", de = "König des Hügels", es = "El rey de la colina",
    fr = "Le roi de la colline", ru = "Царь горы", ["zh-Hans"] = "山丘之王", pl = "Król wzgórza",
  },
  about = text{
    en = "Your clock runs while your team owns most of the hill. The first at zero wins.",
    de = "Deine Uhr läuft, solange deinem Team der größte Teil des Hügels gehört. Wer zuerst bei null ist, gewinnt.",
    es = "Tu reloj corre mientras tu equipo posee la mayor parte de la colina. Gana el primero que llega a cero.",
    fr = "Votre horloge tourne tant que votre équipe possède la plus grande partie de la colline. Le premier à zéro gagne.",
    ru = "Ваши часы идут, пока вашей команде принадлежит большая часть горы. Побеждает тот, кто первым дойдёт до нуля.",
    ["zh-Hans"] = "只要你的队伍占有山丘的大部分，你的时钟就会走动。最先归零者获胜。",
    pl = "Twój zegar idzie, dopóki większość wzgórza należy do twojej drużyny. Wygrywa ten, kto pierwszy dojdzie do zera.",
  },
  author = "Wusel Engine",
  games = { "s1", "s2", "s3", "s4", "wl" },
  areas = { hill = 8 },   -- on maps without one: a circle in the middle, about as far for everybody
  settings = {
    minutes = {
      default = 20, from = 1, to = 120,
      text = text{ en = "Minutes on the hill", de = "Minuten auf dem Hügel", es = "Minutos en la colina", fr = "Minutes sur la colline", ru = "Минут на горе", ["zh-Hans"] = "占领山丘的分钟数", pl = "Minuty na wzgórzu" },
    },
  },
}

local hill, clocks = area("hill"), {}
local holds = text{ en = "{who}: the hill", de = "{who}: der Hügel", es = "{who}: la colina", fr = "{who} : la colline", ru = "{who}: гора", ["zh-Hans"] = "{who}：山丘", pl = "{who}: wzgórze" }
local taken = text{
  en = "{who} holds the hill!", de = "{who} hält den Hügel!", es = "¡{who} controla la colina!",
  fr = "{who} tient la colline !", ru = "Гору держит {who}!", ["zh-Hans"] = "{who} 占领了山丘！", pl = "Wzgórze trzyma {who}!",
}
local here = text{
  en = "This is the hill. Whoever owns it long enough wins.", de = "Das ist der Hügel. Wem er lange genug gehört, der gewinnt.",
  es = "Esta es la colina. Gana quien la posea el tiempo suficiente.", fr = "Voici la colline. Celui qui la possède assez longtemps gagne.",
  ru = "Это гора. Побеждает тот, кто владеет ею достаточно долго.", ["zh-Hans"] = "这就是山丘。占有足够久的人获胜。", pl = "To jest wzgórze. Wygrywa ten, kto ma je wystarczająco długo.",
}

for _, team in ipairs(teams) do
  clocks[team] = clock{ text = holds{ who = team }, seconds = setting.minutes * minute, paused = true }
end

on("area_taken", { area = hill }, function(e)
  if e.from then clocks[e.from]:pause() end
  if e.team then
    clocks[e.team]:go()
    players:say(taken{ who = e.team }, hill)
  end
end)

on("clock_over", function(e)
  for team, c in pairs(clocks) do
    if c == e.clock then match.win(team) end
  end
end)

wait(5)
players:say(here, hill)
