# Texts of the map generator: its settings, their choices and its presets.
# `gen-<id>` with - for _, `gen-<id>-help`, `gen-<id>-<choice>`. Names stay short
# (tests/texts.rs). Every language has the same keys on the same lines.

# Map

gen-size = Größe der Karte
gen-size-help = Punkte von links nach rechts, und meist ebenso viele von oben nach unten.
gen-height = Höhe der Karte
gen-height-help = Zeilen von oben nach unten; bei 0 wird die Karte so hoch, wie sie breit ist.
gen-style = Form des Landes
gen-style-help = Wie das Land von oben aussieht.
gen-style-continent = Ein Kontinent im Meer
gen-style-islands = Eine Insel für jeden Spieler
gen-style-shared-islands = Inseln für zwei oder ein Team
gen-style-lakes = Land mit Seen
gen-style-rivers = Land zwischen breiten Flüssen
gen-style-inland-sea = Land rund um ein Meer
gen-style-pangaea = Ein großes Land mit langen Bergen
gen-style-valleys = Täler zwischen Bergen
gen-style-archipelago = Viele Inseln, große und kleine
gen-style-fjords = Land mit tiefen Buchten
gen-style-plateau = Hochebenen in mehreren Stufen
gen-style-original = Wie eine Karte aus dem Spiel
gen-style-world = Welt des Spiels mit Nummer
gen-world-size = Weltgröße
gen-world-size-help = 1 ist klein und schnell gespielt, 3 haben alle Missionen von Siedler I, 8 ist am größten. Als Startwert gehen auch die 16 Ziffern (1 bis 8) einer Welt, die du kennst.
gen-theme = Landschaft
gen-theme-help = Welches Klima die Karte hat und was darauf wächst.
gen-theme-summer = Sommer
gen-theme-desert = Wüste
gen-theme-greenland = Grünland
gen-theme-wasteland = Ödland
gen-theme-winter = Winterwelt
gen-theme-temperate = Gemäßigt
gen-theme-north = Kalter Norden: Schnee und Tannen
gen-theme-south = Heißer Süden: Wüsten und Palmen
gen-theme-wet = Nass: Sümpfe und Flüsse
gen-border = Rand der Karte
gen-border-help = Was am Rand der Karte liegt.
gen-border-open = Keiner: Die Karte geht rundherum
gen-border-sea = Meer
gen-border-mountains = Berge, über die niemand kommt
gen-edge = Meer am Rand
gen-edge-help = Wie breit das Meer um die Karte ist.

# Players

gen-players = Spieler
gen-players-help = Wie viele auf dieser Karte spielen können.
gen-teams = Teams
gen-teams-help = Wie viele Teams es gibt; bei 0 spielen alle für sich.
gen-team-layout = Teams starten
gen-team-layout-help = Wo die Spieler eines Teams anfangen.
gen-team-layout-together = Nebeneinander
gen-team-layout-opposite = Weit auseinander
gen-team-layout-mixed = Zufällig
gen-team-layout-west-east = West gegen Ost
gen-layout = Spieler starten
gen-layout-help = Wie die Startplätze auf der Karte verteilt sind.
gen-layout-spread = Über die Karte verteilt
gen-layout-ring = Im Kreis
gen-layout-line = In einer Reihe
gen-layout-free = Zufällig
gen-distance = Abstand der Starts
gen-distance-help = Wie weit auseinander alle anfangen, in Prozent des größten möglichen Abstands.
gen-start-area = Freies Land am Start
gen-start-area-help = Wie viele Schritte freies Land um jeden Startplatz liegen.
gen-symmetry = Symmetrie
gen-symmetry-help = Macht Teile der Karte genau gleich.
gen-symmetry-none = Keine
gen-symmetry-auto = Passend zu den Spielern
gen-symmetry-copies = Gleiche Startplätze
gen-symmetry-diagonal = Eine Diagonale
gen-symmetry-antidiagonal = Die andere Diagonale
gen-symmetry-both-diagonals = Beide Diagonalen
gen-symmetry-half-turn = Halbe Drehung
gen-symmetry-left-right = Links und rechts
gen-symmetry-up-down = Oben und unten
gen-symmetry-four-mirrors = Beide Richtungen
gen-symmetry-repeat-across = Zweimal nebeneinander
gen-symmetry-repeat-down = Zweimal untereinander
gen-symmetry-repeat-both = Vier gleiche Teile
gen-symmetry-eight = Acht Teile
gen-symmetry-third-turns = Drittel einer Drehung
gen-symmetry-sixth-turns = Sechstel einer Drehung
gen-tiles-across = Kopien nebeneinander
gen-tiles-across-help = Wie oft das fertige Land von links nach rechts auf der Karte liegt. Alle Kopien sind genau gleich, jede mit eigenen Spielern; hat das Land einen Rand, verbinden sie Landbrücken oder das Meer.
gen-tiles-down = Kopien untereinander
gen-tiles-down-help = Wie oft das fertige Land von oben nach unten auf der Karte liegt.
gen-tiles-mirrored = Jede zweite spiegeln
gen-tiles-mirrored-help = Jede zweite Kopie ist ein Spiegelbild, so treffen gleiche Seiten aufeinander.
gen-start-goods = Waren am Anfang
gen-start-goods-help = Mit welchen Waren und Siedlern alle anfangen.
gen-start-goods-default = Wie üblich
gen-start-goods-minimal = Minimal
gen-start-goods-minimal-plus = Minimal+
gen-start-goods-few = Wenig
gen-start-goods-medium = Mittel
gen-start-goods-many = Viel

# Land

gen-water = Menge an Wasser
gen-water-help = Wie viel von der Karte Wasser ist; 50 ist üblich für die Form des Landes.
gen-coast = Raue Küsten
gen-coast-help = Von glatten Küsten bis zu stark zerklüfteten.
gen-scale = Größe der Buchten
gen-scale-help = Wie groß Buchten, Seen und andere Formen des Landes sind.
gen-islands = Kleine Inseln
gen-islands-help = Wie viele kleine Inseln es gibt, auf denen niemand anfängt.
gen-island-size = Größe kleiner Inseln
gen-island-size-help = Wie groß die kleinen Inseln sind.
gen-lakes = Seen
gen-lakes-help = Wie viele Seen auf dem Land liegen.
gen-rivers = Flüsse
gen-rivers-help = Wie viele Flüsse es gibt.
gen-fords = Furten
gen-fords-help = Wie oft man über Flüsse kommt.
gen-connected = Wege über Land
gen-connected-help = Welche Startplätze über Land verbunden sind.
gen-connected-auto = Wie es zur Form des Landes passt
gen-connected-yes = Alle Starts über Land
gen-connected-teams = Nur Teams über Land
gen-connected-no = Wasser zwischen allen Starts
gen-frontier = Zwischen Nachbarn
gen-frontier-help = Was zwischen zwei Nachbarn liegt.
gen-frontier-open = Nichts
gen-frontier-mountains = Berge
gen-frontier-water = Wasser
gen-passes = Durchgänge
gen-passes-help = Wie viele Wege von einem Nachbarn zum nächsten führen.
gen-pass-width = Breite der Durchgänge
gen-pass-width-help = Wie breit die Wege zwischen Nachbarn sind.
gen-middle = Mitte der Karte
gen-middle-help = Was in der Mitte der Karte liegt. Der Hügel birgt Gold, Waffen und volle Berge; ringsum liegt ein Sumpf mit einem Durchgang für jeden Spieler.
gen-middle-nothing = Nichts Besonderes
gen-middle-mountain = Ein Berg mit allen Erzen
gen-middle-gold = Ein Berg voller Gold
gen-middle-lake = Ein See
gen-middle-treasure = Ein Schatz
gen-middle-hill = Ein umkämpfter Hügel

# Mountains

gen-mountains = Menge an Bergen
gen-mountains-help = Wie viele Berge es gibt; 50 ist üblich für die Form des Landes.
gen-mountain-size = Größe der Berge
gen-mountain-size-help = Von vielen kleinen Bergen bis zu wenigen großen.
gen-ridges = Bergketten
gen-ridges-help = Von runden Bergen bis zu langen Ketten.
gen-mountain-height = Höhe der Berge
gen-mountain-height-help = Wie hoch die Berge sind.
gen-hills = Hügel
gen-hills-help = Wie hügelig das offene Land ist.
gen-start-flat = Flaches Land am Start
gen-start-flat-help = Wie flach das Land um die Startplätze ist.
gen-snow = Schnee auf den Bergen
gen-snow-help = Wie viel Schnee auf den Bergen liegt.

# Ground

gen-desert = Wüsten
gen-desert-help = Wie viel Wüste es gibt.
gen-swamp = Sümpfe
gen-swamp-help = Wie viel Sumpf es gibt.
gen-mud = Schlamm
gen-mud-help = Wie viel Schlamm es gibt.
gen-dry-grass = Trockenes Gras
gen-dry-grass-help = Wie viel vom Gras trocken ist.
gen-dark = Dunkles Land
gen-dark-help = Wie viel Land des Dunklen Volkes es gibt, weit weg von den Startplätzen.
gen-lava = Lava
gen-lava-help = Wie viel Lava es in den Bergen gibt.
gen-variety = Abwechslung der Wiesen
gen-variety-help = Wie sehr sich die Wiesen von Ort zu Ort unterscheiden.

# Nature

gen-forest = Anzahl der Bäume
gen-forest-help = Wie viele Bäume es gibt.
gen-forest-clump = Dichte Wälder
gen-forest-clump-help = Von einzelnen Bäumen bis zu dichten Wäldern.
gen-trees = Arten von Bäumen
gen-trees-help = Welche Bäume auf der Karte wachsen.
gen-trees-auto = Wie es zur Landschaft passt
gen-trees-mixed = Alle Arten
gen-trees-broad = Laubbäume
gen-trees-firs = Tannen
gen-trees-palms = Palmen
gen-stone = Steine
gen-stone-help = Wie viele Steine es zum Abbauen gibt.
gen-fish = Fische
gen-fish-help = Wie viele Fische im Wasser sind.
gen-animals = Wild
gen-animals-help = Wie viel Wild es für die Jäger gibt.
gen-decoration = Büsche und Blumen
gen-decoration-help = Wie viele Büsche, Blumen, kleine Steine und Ähnliches es gibt.

# Ores

gen-coal = Kohle
gen-coal-help = Der Anteil der Kohle, verglichen mit den anderen Erzen.
gen-iron = Eisen
gen-iron-help = Der Anteil des Eisens, verglichen mit den anderen Erzen.
gen-gold = Gold
gen-gold-help = Der Anteil des Goldes, verglichen mit den anderen Erzen.
gen-granite = Granit
gen-granite-help = Der Anteil des Granits, verglichen mit den Erzen.
gen-sulfur = Schwefel
gen-sulfur-help = Der Anteil des Schwefels, verglichen mit den anderen Erzen.
gen-gems = Edelsteine
gen-gems-help = Der Anteil der Edelsteine, verglichen mit den Erzen.
gen-ore-cover = Erz in den Bergen
gen-ore-cover-help = In wie viel Prozent der Berge Erz liegt.
gen-richness = Reiche Vorkommen
gen-richness-help = Wie viel Erz an einer Stelle liegt.
gen-vein-size = Größe der Erzadern
gen-vein-size-help = Von vielen kleinen Adern bis zu wenigen großen.
gen-near-start = Schätze nahe am Start
gen-near-start-help = Von Reichtum in der umkämpften Mitte bis zu Reichtum nahe an den Startplätzen.

# Extras

gen-start-kit = Alles Nötige am Start
gen-start-kit-help = Gibt jedem Startplatz einen Berg, Wald, Steine und Wasser in der Nähe.
gen-harbours = Hafenplätze
gen-harbours-help = Für wie viele Häfen jeder Startplatz am Meer Platz hat.
gen-treasures = Schätze
gen-treasures-help = Wie viele Warenstapel zu finden sind, zuerst auf kleinen Inseln.

# Fairness

gen-balance = Unfaire Starts
gen-balance-help = Was gegen unfaire Startplätze getan wird.
gen-balance-off = Nichts
gen-balance-report = Nur zählen
gen-balance-repair = Starts angleichen
gen-fairness = Erlaubter Unterschied
gen-fairness-help = Der größte Unterschied zwischen zwei Startplätzen, der bleiben darf, in Prozent.

# Presets

gen-preset-west-east = West gegen Ost
gen-preset-west-east-help = Zwei Vierer-Teams, gespiegelt: viel Land und von allem viel.
gen-preset-balanced = Ausgewogen
gen-preset-balanced-help = Ein Kontinent für vier, mit allem, was man braucht.
gen-preset-duel = Duell
gen-preset-duel-help = Zwei Spieler auf einer kleinen, genau symmetrischen Karte.
gen-preset-teams = Vier Zweierteams
gen-preset-teams-help = Freunde nebeneinander, Berge zwischen den Teams.
gen-preset-two-teams = Zwei Teams, ein Fluss
gen-preset-two-teams-help = Zwei Seiten, dazwischen ein breiter Fluss mit drei Übergängen.
gen-preset-peaceful = Friedlich siedeln
gen-preset-peaceful-help = Ein großes, freundliches Land mit viel von allem.
gen-preset-scarce = Karg
gen-preset-scarce-help = Wenig Holz, Stein und Erz: Jeder Baum zählt.
gen-preset-sea-trade = Seehandel
gen-preset-sea-trade-help = Eine Insel für jeden, noch mehr zum Besiedeln, überall Häfen.
gen-preset-gold-rush = Goldrausch
gen-preset-gold-rush-help = Ein Berg voller Gold in der Mitte, anderswo kaum etwas.
gen-preset-king-of-the-hill = King of the Hill
gen-preset-king-of-the-hill-help = Gold, Waffen und volle Berge auf einem Hügel in der Mitte, mit einem Durchgang für jeden Spieler.
gen-preset-twelve = Zwölf Spieler
gen-preset-twelve-help = Ein riesiger Kontinent für einen langen Abend.
gen-preset-valleys = Bergtäler
gen-preset-valleys-help = Enge Täler, reiche Berge, viel Schnee.
gen-preset-shared-islands = Inselnachbarn
gen-preset-shared-islands-help = Zwei teilen sich eine Insel, die anderen sind jenseits des Meeres.
gen-preset-fjords = Fjorde
gen-preset-fjords-help = Tiefe Buchten, Tannen und Fische.
gen-preset-lake-land = Seenland
gen-preset-lake-land-help = Weit und breit kein Meer, aber hinter jedem Wald ein See.
gen-preset-desert = Wüste
gen-preset-desert-help = Sand, Palmen und ein paar grüne Flecken.
gen-preset-fortress = Hinter den Bergen
gen-preset-fortress-help = Berge ohne Durchgang: Niemand trifft früh auf andere.
gen-preset-original = Wie das Original
gen-preset-original-help = Wie die Karten, die beim Spiel dabei waren.

# Skizzen

gen-sketch-no-land = Es gibt kein Land für die Spieler. Male welches.
gen-sketch-too-few = Es ist Platz für { $room } von { $players } Spielern. Male mehr Land oder wähle weniger Spieler.
gen-sketch-in-water = Spieler { $n } fängt im Wasser an und bekommt einen Platz an Land.
gen-sketch-narrow = Spieler { $n } hat wenig Platz: mehr Land würde helfen.
gen-sketch-too-close = Spieler { $a } und { $b } fangen sehr nah beieinander an.
