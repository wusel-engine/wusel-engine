# Wusel Engine UI-Texte (de): der deutsche Katalog. Dieselben Schlüssel wie in jeder Datei (tr.rs-Tests).
# Die Spieltexte stammen aus der eigenen Installation; hier steht nur unser eigener Text.

## Hauptmenü

menu-back = Zurück
menu-start = Start
menu-host-game = Spiel hosten
menu-friends = Freunde
menu-replays = Wiederholungen
menu-choose-map = Karte wählen
menu-choose-map-host = Karte zum Hosten wählen
menu-loading = Lädt…
maps-mod = Mod { $title }: { $name }
maps-random = Zufallskarte, { $players } Spieler, { $size }x{ $size } ({ $key })
maps-resume = Gespeichertes Spiel fortsetzen: { $name }

## Mehrspieler: Beitritt und Hosting

mp-join-help = Wähle ein offenes Spiel, gib einen Raumcode ein, hoste selbst eines oder spiele in der Rangliste
mp-join-help-vanilla = Wähle ein offenes Spiel, gib einen Raumcode ein oder hoste selbst eines
mp-open-games = Offene Spiele
mp-unreachable = Der Spieldienst ist nicht erreichbar
mp-looking = Suche nach Spielen…
mp-no-games = Gerade keine offenen Spiele — hoste eins
mp-room-friends = nur Freunde
mp-room-mods = Mods
mp-room-version = Version { $version }
mp-room-code = Raumcode:
mp-join = Beitreten
mp-joining = Trete dem Spiel bei…
mp-joined = Beigetreten — warte auf den Start durch den Host
mp-pick-game = Wähle ein Spiel aus der Liste oder gib einen 6-stelligen Code ein
mp-other-version = Dieses Spiel läuft mit Wusel Engine { $version } (du hast { $mine })
mp-host-public = Host: öffentlich
mp-host-friends = Host: Freunde
mp-host-private = Host: privat
mp-host-public-help = Gehostete Spiele sind gelistet: jeder kann beitreten
mp-host-friends-help = Gehostete Spiele sind nur für deine Freunde gelistet: sie treten ohne Code bei
mp-host-private-help = Gehostete Spiele sind privat: Spieler treten mit dem Code bei
mp-wait-public = Warte auf Spieler — das Spiel steht in der öffentlichen Liste
mp-wait-friends = Warte auf Spieler — deine Freunde sehen das Spiel in ihrer Liste
mp-wait-code = Warte auf Spieler — gib ihnen den Raumcode
mp-connecting = Verbinde…
mp-could-not-start = Start nicht möglich: { $error }
mp-kicked = Rausgeworfen: { $reason }
mp-ranked = Rangliste 1 gegen 1
mp-leave-queue = Warteschlange verlassen
mp-ranked-looking = Rangliste 1 gegen 1: suche Gegner…
mp-ranked-waiting = Rangliste 1 gegen 1: suche Gegner… ({ $count } in der Warteschlange)
mp-ranked-found = Rangliste 1 gegen 1: Gegner gefunden, Start…
mp-ranked-leaving = Verlasse die Ranglisten-Warteschlange…
mp-leave = Verlassen
mp-start-game = Spiel starten

## Lobby

lobby-title-code = { $map } — Raumcode { $code }
lobby-title-opening = { $map } — Raum wird geöffnet…
lobby-open = — offen —
lobby-open-host = — offen — (Klick: Computer)
lobby-set-by-map = , von der Karte festgelegt
lobby-team = Team { $team }
lobby-resources = Startwaren: { $amount }
lobby-res-few = wenige
lobby-res-medium = mittlere
lobby-res-many = viele
lobby-archon-on = Geteilte Völker: an (Klick)
lobby-archon-off = Geteilte Völker: aus (Klick)
lobby-coop-campaign = Koop-Kampagne: ein Volk gemeinsam
lobby-difficulty = Schwierigkeit: { $level }
lobby-diff-easy = leicht
lobby-diff-hard = schwer
lobby-missing-files = { $name } fehlen die Dateien von { $game }
split-off = Bildschirm: ein Spieler
split-n = Geteilter Bildschirm: { $n } Spieler
split-shared = Mitspieler: ein Volk gemeinsam
split-own = Mitspieler: eigene Völker

## Freunde

friends-title = Freunde
friends-help = Deine Freunde: tritt ihren Spielen bei, beantworte Anfragen, füge Freunde per Name oder Freundescode hinzu
friends-your-code = Dein Freundescode: { $code }
friends-loading = Lade deine Freunde…
friends-none = Noch keine Freunde — füge unten einen hinzu
friends-row-incoming = { $name } möchte dein Freund sein
friends-row-outgoing = { $name } — Anfrage gesendet
friends-in-game = in einem Spiel: { $map } ({ $players }/{ $max })
friends-playing-game = spielt Wusel Engine
friends-playing-other = spielt { $game }
friends-online = online
friends-offline = offline
friends-add-label = Freund hinzufügen (Name oder Freundescode):
friends-add = Hinzufügen
friends-accept = Annehmen
friends-decline = Ablehnen
friends-withdraw = Zurückziehen
friends-remove = Entfernen
friends-join = Beitreten
friends-type-name = Gib zuerst einen Namen oder Freundescode ein
friends-working = Einen Moment…

## Wiederholungen

replays-title = Wiederholungen
replays-help = Deine letzten Spiele. Wähle eins und sieh es dir an (Doppelklick geht auch)
replays-none = Noch keine Wiederholungen: jedes Spiel, das du spielst, wird aufgezeichnet
replays-watch = Ansehen
replay-status = Wiederholung · { $map } · { $time } / { $length } · { $state }
replay-paused = pausiert
replay-ended = beendet
replay-back = −30 s
replay-forward = +30 s
replay-slower = Langsamer
replay-faster = Schneller
replay-pause = Pause
replay-play = Abspielen
replay-again = Nochmal

## Im Spiel

chat-say = Sagen: { $line }
game-paused = Pause — P zum Fortsetzen
game-saved = Spiel gespeichert: { $name }
game-save-failed = Speichern fehlgeschlagen: { $error }
game-load-network = Laden ist in einem Netzwerkspiel nicht möglich
game-load-failed = Laden fehlgeschlagen: { $error }
net-waiting-seats = Spielstand: warte auf die Spieler ({ $back }/{ $all } zurück, Code { $code }) — P zum sofortigen Start
net-paused-by = Spiel von Spieler { $player } pausiert — P zum Fortsetzen
net-player = Spieler { $player }
net-waiting-for = Warte auf { $players } — weiter ohne sie in { $seconds } s
net-host-lost = Verbindung zum Host verloren — verbinde neu…
net-disconnected = Getrennt: { $reason }

## Spieldaten fehlen

nodata-title = Wusel Engine: Spieldaten nicht gefunden
nodata-body =
    Wusel Engine spielt Die Siedler IV mit den Dateien deiner eigenen Installation
    (History Edition oder Gold Edition). Kopiere den Spielordner in einen von:
nodata-env = einen Ordner, der in der Umgebungsvariable WUSEL_DATA steht
nodata-folders =
    (die Ordner Gfx, Map, Snd, GameData, Config, Txt, Script und Menu
    und die Datei S4_Main.exe werden benötigt).
nodata-all-files =
    Ordner außerhalb von Android/data brauchen „Zugriff auf alle Dateien“:
    tippe, um ihn zu erlauben, und komm dann hierher zurück.
nodata-tap-again = Tippe, um erneut zu suchen.
nodata-tap-allow = Tippe, um bei Bedarf „Zugriff auf alle Dateien“ zu erlauben oder erneut zu suchen.
nodata-exe-title = Wusel Engine: S4_Main.exe fehlt
nodata-exe-found = Die Spieldaten wurden gefunden in
nodata-exe-body =
    aber die Datei S4_Main.exe deiner Installation fehlt dort.
    Wusel Engine liest daraus die Namen der Spieltexte und Schaltflächen
    (sie wird nicht ausgeführt). Kopiere sie aus dem Spielordner (Gold Edition: Exe/S4_Main.exe)
    in diesen Ordner.




## Einzelspieler-Menüs (spmenu.rs)

sp-player = Spieler
sp-ai-player = KI-Spieler
sp-ai-slot = (KI) { $name }
sp-default-game-name = Spiel von Spieler
sp-cloud-save = { $title } (online)
sp-no-slots = Diese Karte hat keine Spielerplätze
sp-map-missing = { $map }.map nicht gefunden
sp-file-missing = { $file } nicht gefunden
sp-on = An
sp-off = Aus
sp-opt-language = Sprache
sp-opt-autosave = Autospeichern
sp-minutes = { $count } Min.
sp-continue = Klicken zum Fortfahren
sp-continue-next = Klicken, um mit der nächsten Mission fortzufahren



## Spielende (game_flow.rs)

flow-tutorial = Tutorial { $n }
flow-stat-time = Spielzeit
flow-stat-buildings = Gebäude
flow-stat-settlers = Siedler
flow-stat-soldiers = Soldaten
flow-stat-kills = Besiegte feindliche Einheiten

## Spieloberfläche (ui/)

ui-back = Zurück
ui-save-default-name = Spiel { $time }
ui-autosave-off = Autospeichern: aus
ui-autosave-every = Autospeichern: alle { $count } Min.
ui-health = Gesundheit: { $percent } %
ui-shots-mana = Schüsse (Mana): { $count }
ui-ammo = Munition: { $count ->
    [one] 1 Schuss
   *[other] { $count } Schüsse
}
ui-ammo-pickup-on = { $caption }: an
ui-ammo-pickup-off = { $caption }: aus
ui-request-ammo = Munition anfordern
ui-foundation-cart = Fundamentkarren
ui-manakopter = Manakopter
ui-kopter-flying = fliegt
ui-kopter-landed = gelandet
ui-kopter-hovering = schwebt
ui-kopter-passengers = Passagiere: { $count }/{ $max }
ui-kopter-state = Zustand: { $state }
ui-kopter-fly = Rechtsklick: dorthin fliegen
ui-shaman-mana = Mana: { $mana } ({ $count } × { $pool })
ui-cast-enslave = Versklaven
ui-cast-rot = Ernte verfaulen
ui-cast-teleport = Waren teleportieren
ui-spec-saboteur = Saboteur
ui-spec-pioneer = Pionier
ui-spec-thief = Dieb
ui-spec-geologist = Geologe
ui-spec-gardener = Gärtner
ui-spec-dark-gardener = Dunkler Gärtner
ui-spec-specialist = Spezialist
ui-spec-on-the-way = unterwegs
ui-spec-working = arbeitet
ui-spec-carrying = bringt { $good } heim
ui-spec-unloading = lädt ab
ui-spec-idle = untätig
ui-spec-line = { $name }: { $state }
ui-spec-line-disguised = { $name }: { $state } (verkleidet)
ui-no-vehicle = Kein Fahrzeug im Bau
ui-export = { $good } (Export)
ui-trade-click-dest = Klicke auf das Ziel auf der Karte
ui-trade-no-dest = Kein Ziel
ui-trade-none = Keine
ui-trade-pick = Auf der Karte wählen
ui-dark-swordsmen = Schwertkämpfer
ui-dark-bowmen = Bogenschützen
ui-dark-shamans = Schamanen
ui-dark-gardeners = Gärtner
ui-dark-farmers = Bauern

# replay viewer: views, playing on; spectators; achievements
replay-view = Sicht
replay-view-all = ganze Karte
replay-play-on = Weiterspielen
resume-title = Ab hier weiterspielen: wer spielt welche Siedlung?
resume-me = du
resume-ai = Computer
resume-open = Spieler online (kommt mit dem Code)
resume-idle = niemand
resume-start = Spielen
resume-host = Online hosten
resume-cancel = Zurück
watch-status = Zuschauen · { $map } · { $time } · { $view }
watch-ended = das Spiel ist vorbei
mp-watch = Zuschauen
mp-watching = Als Zuschauer beitreten…
achievement-unlocked = Erfolg: { $name }
mp-join-help-lan = Wähle ein Spiel in deinem Netzwerk, gib die Adresse des Gastgebers ein (Name oder IP, wahlweise :Port) oder eröffne eins
mp-pick-game-lan = Wähle ein Spiel aus der Liste oder gib die Adresse des Gastgebers ein
mp-address = Adresse des Gastgebers:
lobby-title-address = { $map } — andere treten bei mit { $address }
mp-wait-address = Warte auf Spieler — sie finden dein Spiel im Netzwerk oder treten mit deiner Adresse bei
whatsnew-title = Neu in Wusel Engine { $version }
whatsnew-version = Version { $version }:
whatsnew-more = … und mehr in den Versionshinweisen
whatsnew-no-notes = Kleine Fehlerbehebungen und Verbesserungen.
whatsnew-ok = OK
update-ready-title = Update bereit
update-ready = Version { $version } wurde heruntergeladen. Sie wird beim nächsten Start installiert — oder jetzt gleich.
update-restart = Jetzt neu starten
update-later = Später

## Engine settings and presets (options.rs, settings_ui.rs)
optcat-general = Allgemein
optcat-general-desc = Einstellungen dieses Computers: Sprache, Bildschirm, Ton, Controller, Updates und Absturzberichte. Profile ändern sie nicht.
optcat-display = Anzeige
optcat-display-desc = Das Spielfenster.
optcat-interface = Bedienung
optcat-interface-desc = Menüs und Bedienelemente auf dem Bildschirm.
optcat-gameplay = Spielablauf
optcat-gameplay-desc = Änderungen an den Spielregeln. In einem Netzwerkspiel gelten die Einstellungen des Gastgebers.
optcat-multiplayer = Mehrspieler
optcat-multiplayer-desc = Gemeinsam spielen: geteilter Bildschirm, geteilte Völker und Kampagnenmissionen im Netzwerkspiel.
optcat-advanced = Erweitert
optcat-advanced-desc = Werkzeuge zum Testen und zur Fehlersuche.
opt-language = Sprache
opt-language-desc = Die Sprache der Menüs und der Spieltexte. Die Texte des Spiels kommen aus deiner Installation, sie muss diese Sprache also enthalten.
opt-fullscreen = Vollbild
opt-fullscreen-desc = Im Vollbild oder in einem Fenster spielen.
opt-fx-volume = Soundeffekte
opt-fx-volume-desc = Die Lautstärke der Soundeffekte.
opt-music-volume = Musik
opt-music-volume-desc = Die Lautstärke der Musik.
opt-controller = Controller
opt-controller-desc = Xbox-, PlayStation- und Steam-Deck-Controller arbeiten wie eine Maus: Der linke Stick bewegt den Zeiger, A und B klicken, die Schultertasten zoomen. Schalte es aus, wenn ein Controller stört.
opt-auto-updates = Automatische Updates
opt-auto-updates-desc = Neue Versionen beim Start selbst herunterladen und installieren. Aus: Du aktualisierst von Hand.
opt-show-changelog = Neuigkeiten nach einem Update
opt-show-changelog-desc = Nach einem Update einmal zeigen, was sich in der neuen Version geändert hat.
opt-crash-reports = Absturzberichte
opt-crash-reports-desc = Stürzt das Spiel ab, wird ein kurzer Bericht geschickt, damit der Fehler behoben werden kann. Er enthält keine persönlichen Daten: nur die Version, das Betriebssystem, die Grafikkarte, diese Einstellungen und wo im Programm der Absturz war.
opt-resizable-window = Frei veränderbares Fenster
opt-resizable-window-desc = Das Fenster kann während des Spiels jede Größe bekommen. Das Original behält die Größe, mit der es gestartet wurde.
opt-fullscreen-key = Vollbild-Taste
opt-fullscreen-key-desc = F11 (oder die Back-Taste eines Controllers) wechselt jederzeit zwischen Vollbild und Fenster.
opt-hd-graphics = HD-Grafik
opt-hd-graphics-desc = Zeichnet Siedler, Gebäude und Landschaftsobjekte aus dem HD-Grafikpaket deiner Installation (Plugins/HDPatch). „Alles“ nutzt beim Heranzoomen auch dessen große Bilder. Gilt ab dem nächsten Spiel.
opt-hd-graphics-off = Aus
opt-hd-graphics-small = Kleine Bilder
opt-hd-graphics-full = Alles
opt-hd-ground = HD-Boden
opt-hd-ground-desc = Zeichnet den Boden mit den doppelt so feinen Texturen aus dem HD-Grafikpaket deiner Installation. „Wie die Karte“ behält Grün und Berge der Karte. Die anderen zeigen das dunklere Grün der Mission-CD-Karten, mit Lava oder mit Schnee auf den Bergen.
opt-hd-ground-off = Original
opt-hd-ground-map = Wie die Karte
opt-hd-ground-lava = Dunkelgrün mit Lava
opt-hd-ground-snow = Dunkelgrün mit Schnee
opt-touch-buttons = Touch-Schaltflächen
opt-touch-buttons-desc = Auf Touchscreens zwei Schaltflächen oben rechts im Spiel: „1:1“ setzt den Zoom zurück, „Scroll“/„Select“ wählt, ob ein Finger die Karte verschiebt oder einen Auswahlrahmen zieht.
opt-replays = Wiederholungen
opt-replays-desc = Jedes Spiel aufzeichnen, dazu eine Schaltfläche „Wiederholungen“ im Hauptmenü, um sie erneut anzusehen (Pause, schneller, langsamer, Sprünge). Die neuesten 40 bleiben erhalten.
opt-repeat-build = Gebäude wiederholt setzen
opt-repeat-build-desc = Nach dem Setzen einer Baustelle bleibt das Gebäude ausgewählt, sodass du gleich die nächste setzen kannst. „Mit Umschalt“: nur solange Umschalt gedrückt ist. Rechtsklick oder Esc beendet das Setzen.
opt-repeat-build-shift = Mit Umschalt
opt-repeat-build-always = Immer
opt-map-search = Suche in der Kartenliste
opt-map-search-desc = In den Kartenlisten springst du durch Tippen des Namensanfangs zur Karte; Pfeiltasten, Bild auf/ab, Pos1 und Ende blättern durch die Liste.
opt-transport-plus = Transport+
opt-transport-plus-desc = Träger übernehmen jeden wartenden Transport statt nur eines pro Ware und Sekunde. Behebt die Warenstaus des Originals, vor allem bei Kohle, in großen Siedlungen. Gilt ab dem nächsten Spiel, das du startest.
opt-settler-limit = Siedler-Limit
opt-settler-limit-desc = Wie viele Siedler ein Spieler haben darf, bevor Wohnhäuser keine neuen mehr hervorbringen. Das Original erlaubt 2500 (bei mehr als vier Spielern 10000 für alle zusammen). Gilt ab dem nächsten Spiel, das du startest.
opt-settler-limit-original = Original
opt-settler-limit-double = Doppelt
opt-settler-limit-quadruple = Vierfach
opt-big-selection = Große Auswahl
opt-big-selection-desc = Befehle erreichen bis zu 2500 ausgewählte Einheiten statt 100. Gilt ab dem nächsten Spiel, das du startest.
opt-game-speed = Spielgeschwindigkeit
opt-game-speed-desc = Im Einzelspieler ändern + und − die Geschwindigkeit des Spiels (1× bis 4×).
game-speed = Tempo { $speed }×
opt-split-screen = Geteilter Bildschirm
opt-split-screen-desc = Die Spieleinstellungen bieten 2 bis 4 Spieler an einem Bildschirm, jeder mit eigener Ansicht und eigenem Controller, mit eigenen Völkern oder zusammen an einem Volk.
opt-shared-tribes = Geteilte Völker
opt-shared-tribes-desc = Wenn du ein Netzwerkspiel eröffnest, bietet die Lobby „Geteilte Völker“ an: Mehrere Spieler können zusammen ein Volk spielen.
opt-coop-campaign = Kooperative Kampagne
opt-coop-campaign-desc = Wenn du ein Netzwerkspiel eröffnest, enthält die Kartenliste auch die Kampagnenmissionen: Alle Spieler treten deinem Volk bei, gegen die Computergegner der Mission.
opt-frame-log = Bildzeit-Protokoll
opt-frame-log-desc = Schreibt alle 10 Sekunden Bildrate und Bildzeiten ins Protokoll, um herauszufinden, warum ein Spiel ruckelt. Gilt ab dem nächsten Start.
opt-frame-log-off = Aus
opt-frame-log-auto = Handys und Tablets
opt-frame-log-on = An
opt-hd-memory = Speicher für HD-Grafik
opt-hd-memory-desc = Wie viel Speicher der Grafikkarte die HD-Grafik belegen darf. Ist er voll, werden Bilder verworfen, die länger nicht zu sehen waren. Gilt ab dem nächsten Spiel.
opt-hd-memory-auto = Automatisch
opt-hd-memory-128 = 128 MB
opt-hd-memory-256 = 256 MB
opt-hd-memory-512 = 512 MB
opt-hd-memory-1024 = 1 GB
opt-debug-build-key = Test-Bautaste
opt-debug-build-key-desc = Im Spiel wählt B die nächste Gebäudeart, ein Klick auf die Karte setzt ihre Baustelle. Ein Werkzeug zum Testen, nicht Teil des Originalspiels.
opt-scope-rule-tag = (für alle)
opt-scope-rule = Für alle Spieler gleich: In einem Netzwerkspiel gilt die Einstellung des Gastgebers für alle und lässt sich bis zum Spielende nicht ändern.
opt-scope-local = Nur für dich: In einem Netzwerkspiel behält jeder Spieler seine eigene Einstellung.
preset-vanilla = Vanilla
preset-vanilla-desc = Die Engine verhält sich so nah am Originalspiel wie möglich. Nichts, was das Original nicht konnte, ist eingeschaltet.
preset-vanilla-plus = Vanilla+
preset-vanilla-plus-desc = Fühlt sich an wie das Original, mit offensichtlichen Verbesserungen und Fehlerbehebungen: frei veränderbares Fenster, Vollbild-Taste, Touch-Schaltflächen, Transport+ gegen Warenstaus, Gebäude mit Umschalt wiederholt setzen, Suche in der Kartenliste und Spielgeschwindigkeit im Einzelspieler.
preset-recommended = Empfohlen
preset-recommended-desc = Geht etwas weiter als Vanilla+: Wiederholungen, große Auswahl, geteilter Bildschirm, geteilte Völker und kooperative Kampagnen. Nichts, was ändert, wie das Spiel selbst gespielt wird.
preset-custom-desc = Dein eigenes Profil, entstanden aus { $base }. Ändere unten seine Optionen; jede Änderung wird sofort gespeichert.
preset-copy-name = { $name } (Kopie)
settings-title = Engine-Einstellungen
settings-open = Engine-Einstellungen…
settings-preset = Profil
settings-preset-launcher = { $name } (vom Launcher gesetzt)
settings-copy = Kopieren
settings-rename = Umbenennen
settings-delete = Löschen
settings-delete-really = Wirklich löschen?
settings-ok = OK
settings-cancel = Abbrechen
settings-search = Suche
settings-search-hint = Tippen, um die Einstellungen zu durchsuchen
settings-general-note = Nicht Teil eines Profils: Diese gelten für jedes Profil.
settings-no-hits = Keine Einstellung passt zur Suche.
settings-keys = Klick oder Enter: ändern · Rechtsklick oder ←: zurück · Esc: verlassen
settings-forced-vanilla = Der Launcher hat das Originalspiel gestartet: Das Profil Vanilla gilt und kann hier nicht geändert werden.
settings-host-rules = Dieses Netzwerkspiel läuft mit der Einstellung des Gastgebers für diese Option.
settings-save-failed = Das Profil konnte nicht gespeichert werden: { $error }
settings-copied = Deine Kopie „{ $name }“ ist jetzt das aktive Profil.
settings-preset-chosen = Profil: { $name }
settings-builtin-fixed = Eingebaute Profile können nicht umbenannt oder gelöscht werden: Kopiere zuerst eines.
settings-delete-confirm = Noch einmal Löschen drücken, um „{ $name }“ zu löschen.
settings-deleted = „{ $name }“ gelöscht; { $base } ist aktiv.
first-title = Willkommen
first-intro = Bevor du spielst: Was das Spiel über das Internet tun darf. Alles ist eingeschaltet; schalte aus, was du nicht möchtest.
first-auto-updates = Erscheint eine neue Version, lädt und installiert das Spiel sie selbst, damit du immer die neuesten Fehlerbehebungen hast.
first-show-changelog = Nach einem Update zeigt das Spiel eine kurze Liste der Neuigkeiten.
first-crash-reports = Stürzt das Spiel ab, schickt es einen kurzen Bericht, damit der Fehler behoben werden kann. Keine persönlichen Daten: nur die Spielversion, dein System, deine Grafikkarte, deine Einstellungen und wo der Absturz war.
first-continue = Weiter
first-later = Du kannst das jederzeit unter Optionen → Engine-Einstellungen ändern.
ai-computer = Computer
ai-with-level = {$name} ({$level})
ai-level-easy = leicht
ai-level-normal = mittel
ai-level-hard = schwer
ai-cheats = schummelt
tribe-romans = Römer
tribe-vikings = Wikinger
tribe-mayans = Maya
tribe-dark = Dunkles Volk
tribe-trojans = Trojaner
