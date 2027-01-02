# Texts of the map generator: its settings, their choices and its presets.
# `gen-<id>` with - for _, `gen-<id>-help`, `gen-<id>-<choice>`. Names stay short
# (tests/texts.rs). Every language has the same keys on the same lines.

# Map

gen-size = Rozmiar mapy
gen-size-help = Punkty od lewej do prawej i zwykle tyle samo od góry do dołu.
gen-height = Wysokość mapy
gen-height-help = Rzędy od góry do dołu; 0 sprawia, że mapa jest tak wysoka, jak szeroka.
gen-style = Kształt lądu
gen-style-help = Jak ląd wygląda z góry.
gen-style-continent = Jeden kontynent na morzu
gen-style-islands = Wyspa dla każdego gracza
gen-style-shared-islands = Wyspy dla dwóch lub dla drużyny
gen-style-lakes = Ląd z jeziorami
gen-style-rivers = Ląd przecięty szerokimi rzekami
gen-style-inland-sea = Ląd wokół morza
gen-style-pangaea = Jeden wielki ląd, długie góry
gen-style-valleys = Doliny między górami
gen-style-archipelago = Wiele wysp różnej wielkości
gen-style-fjords = Ląd z głębokimi zatokami
gen-style-plateau = Wysokie równiny na kilku poziomach
gen-style-original = Jak mapa dołączona do gry
gen-style-world = Jeden ze światów samej gry
gen-world-size = Rozmiar świata
gen-world-size-help = 1 jest mały i szybki w grze, 3 to rozmiar wszystkich misji Settlers I, 8 jest największy. Numerem mapy może być 16 cyfr (od 1 do 8) znanego ci świata.
gen-theme = Krajobraz
gen-theme-help = Jaki klimat ma mapa, a więc co na niej rośnie.
gen-theme-summer = Lato
gen-theme-desert = Pustynia
gen-theme-greenland = Zielona kraina
gen-theme-wasteland = Pustkowie
gen-theme-winter = Świat zimy
gen-theme-temperate = Umiarkowany
gen-theme-north = Zimna północ: śnieg i jodły
gen-theme-south = Gorące południe: pustynie i palmy
gen-theme-wet = Mokro: bagna i rzeki
gen-border = Krawędź mapy
gen-border-help = Co leży przy krawędzi mapy.
gen-border-open = Brak: mapa się zapętla
gen-border-sea = Morze
gen-border-mountains = Góry nie do przebycia
gen-edge = Morze przy krawędzi
gen-edge-help = Jak szerokie jest morze wokół mapy.

# Players

gen-players = Gracze
gen-players-help = Ilu może grać na tej mapie.
gen-teams = Drużyny
gen-teams-help = Ile jest drużyn; 0 oznacza, że każdy gra sam.
gen-team-layout = Start drużyn
gen-team-layout-help = Gdzie zaczynają gracze jednej drużyny.
gen-team-layout-together = Obok siebie
gen-team-layout-opposite = Daleko od siebie
gen-team-layout-mixed = Losowo
gen-team-layout-west-east = Zachód przeciw wschodowi
gen-layout = Start graczy
gen-layout-help = Jak starty są rozłożone na mapie.
gen-layout-spread = Po całej mapie
gen-layout-ring = W kręgu
gen-layout-line = W linii
gen-layout-free = Losowo
gen-distance = Odstęp między startami
gen-distance-help = Jak daleko od siebie zaczynają gracze, w procentach największej możliwej odległości.
gen-start-area = Wolna ziemia na start
gen-start-area-help = Na ile kroków wokół każdego startu ziemia jest wolna.
gen-symmetry = Symetria
gen-symmetry-help = Sprawia, że części mapy są dokładnie jednakowe.
gen-symmetry-none = Brak
gen-symmetry-auto = Pasująca do graczy
gen-symmetry-copies = Jednakowe okolice startu
gen-symmetry-diagonal = Jedna przekątna
gen-symmetry-antidiagonal = Druga przekątna
gen-symmetry-both-diagonals = Obie przekątne
gen-symmetry-half-turn = Pół obrotu
gen-symmetry-left-right = Lewo i prawo
gen-symmetry-up-down = Góra i dół
gen-symmetry-four-mirrors = W obu kierunkach
gen-symmetry-repeat-across = Dwa razy, obok siebie
gen-symmetry-repeat-down = Dwa razy, pod sobą
gen-symmetry-repeat-both = Cztery równe części
gen-symmetry-eight = Osiem części
gen-symmetry-third-turns = Obrót co jedną trzecią
gen-symmetry-sixth-turns = Obrót co jedną szóstą
gen-tiles-across = Kopie obok siebie
gen-tiles-across-help = Ile razy gotowy ląd leży na mapie od lewej do prawej. Wszystkie kopie są dokładnie równe, każda z własnymi graczami; na lądzie z krawędzią łączą je mosty lub morze.
gen-tiles-down = Kopie pod sobą
gen-tiles-down-help = Ile razy gotowy ląd leży na mapie od góry do dołu.
gen-tiles-mirrored = Odbijaj co drugą
gen-tiles-mirrored-help = Co druga kopia jest odbiciem lustrzanym, dzięki czemu stykają się równe strony.
gen-start-goods = Towary na start
gen-start-goods-help = Z jakimi towarami i osadnikami każdy zaczyna.
gen-start-goods-default = Zwykłe
gen-start-goods-minimal = Minimum
gen-start-goods-minimal-plus = Minimum+
gen-start-goods-few = Mało
gen-start-goods-medium = Średnio
gen-start-goods-many = Dużo

# Land

gen-water = Ilość wody
gen-water-help = Ile mapy zajmuje woda; 50 to zwykła wartość dla danego kształtu lądu.
gen-coast = Poszarpane wybrzeża
gen-coast-help = Od gładkich wybrzeży po bardzo postrzępione.
gen-scale = Rozmiar zatok i jezior
gen-scale-help = Jak duże są zatoki, jeziora i inne kształty lądu.
gen-islands = Małe wyspy
gen-islands-help = Ile jest małych wysp, na których nikt nie zaczyna.
gen-island-size = Wielkość małych wysp
gen-island-size-help = Jak duże są małe wyspy.
gen-lakes = Jeziora
gen-lakes-help = Ile jezior jest na lądzie.
gen-rivers = Rzeki
gen-rivers-help = Ile jest rzek.
gen-fords = Brody
gen-fords-help = Jak często można przejść przez rzekę.
gen-connected = Drogi lądowe
gen-connected-help = Które starty są połączone lądem.
gen-connected-auto = Zależnie od kształtu lądu
gen-connected-yes = Wszystkie starty lądem
gen-connected-teams = Tylko drużyny lądem
gen-connected-no = Woda między wszystkimi startami
gen-frontier = Między sąsiadami
gen-frontier-help = Co leży między dwoma sąsiadami.
gen-frontier-open = Nic
gen-frontier-mountains = Góry
gen-frontier-water = Woda
gen-passes = Przejścia
gen-passes-help = Ile dróg prowadzi od jednego sąsiada do drugiego.
gen-pass-width = Szerokość przejść
gen-pass-width-help = Jak szerokie są drogi między sąsiadami.
gen-middle = Środek mapy
gen-middle-help = Co leży w środku mapy. Wzgórze kryje złoto, broń i bogate góry; otacza je bagno z jednym przejściem dla każdego gracza.
gen-middle-nothing = Nic szczególnego
gen-middle-mountain = Góra ze wszystkimi rudami
gen-middle-gold = Góra pełna złota
gen-middle-lake = Jezioro
gen-middle-treasure = Skarb
gen-middle-hill = Wzgórze, o które się walczy

# Mountains

gen-mountains = Ilość gór
gen-mountains-help = Ile jest gór; 50 to zwykła wartość dla danego kształtu lądu.
gen-mountain-size = Wielkość gór
gen-mountain-size-help = Od wielu małych gór po kilka dużych.
gen-ridges = Łańcuchy górskie
gen-ridges-help = Od okrągłych gór po długie łańcuchy.
gen-mountain-height = Wysokość gór
gen-mountain-height-help = Jak wysokie są góry.
gen-hills = Wzgórza
gen-hills-help = Jak pagórkowaty jest otwarty teren.
gen-start-flat = Płaski teren na start
gen-start-flat-help = Jak płaska jest ziemia wokół startów.
gen-snow = Śnieg w górach
gen-snow-help = Ile śniegu leży na górach.

# Ground

gen-desert = Pustynie
gen-desert-help = Ile jest pustyni.
gen-swamp = Bagna
gen-swamp-help = Ile jest bagien.
gen-mud = Błoto
gen-mud-help = Ile jest błota.
gen-dry-grass = Sucha trawa
gen-dry-grass-help = Jaka część trawy jest sucha.
gen-dark = Mroczne Ziemie
gen-dark-help = Ile jest ziemi Mrocznego Plemienia, daleko od startów.
gen-lava = Lawa
gen-lava-help = Ile lawy jest w górach.
gen-variety = Rozmaitość łąk
gen-variety-help = Jak bardzo łąki zmieniają się z miejsca na miejsce.

# Nature

gen-forest = Liczba drzew
gen-forest-help = Ile jest drzew.
gen-forest-clump = Gęste lasy
gen-forest-clump-help = Od pojedynczych drzew po gęste lasy.
gen-trees = Rodzaje drzew
gen-trees-help = Jakie drzewa rosną na mapie.
gen-trees-auto = Zależnie od krajobrazu
gen-trees-mixed = Wszystkie rodzaje
gen-trees-broad = Drzewa liściaste
gen-trees-firs = Jodły
gen-trees-palms = Palmy
gen-stone = Kamień
gen-stone-help = Ile jest kamieni do ciosania.
gen-fish = Ryby
gen-fish-help = Ile ryb jest w wodzie.
gen-animals = Dzikie zwierzęta
gen-animals-help = Ile zwierzyny jest dla myśliwych.
gen-decoration = Krzewy i kwiaty
gen-decoration-help = Ile jest krzewów, kwiatów, małych kamieni i podobnych ozdób.

# Ores

gen-coal = Węgiel
gen-coal-help = Udział węgla w porównaniu z innymi rudami.
gen-iron = Żelazo
gen-iron-help = Udział żelaza w porównaniu z innymi rudami.
gen-gold = Złoto
gen-gold-help = Udział złota w porównaniu z innymi rudami.
gen-granite = Granit
gen-granite-help = Udział granitu w porównaniu z rudami.
gen-sulfur = Siarka
gen-sulfur-help = Udział siarki w porównaniu z innymi rudami.
gen-gems = Klejnoty
gen-gems-help = Udział klejnotów w porównaniu z rudami.
gen-ore-cover = Ruda w górach
gen-ore-cover-help = Jaka część gór kryje rudę, w procentach.
gen-richness = Bogate złoża
gen-richness-help = Ile rudy leży w jednym miejscu.
gen-vein-size = Wielkość żył
gen-vein-size-help = Od wielu małych żył po kilka dużych.
gen-near-start = Bogactwa przy starcie
gen-near-start-help = Od bogactw w spornym środku po bogactwa blisko startów.

# Extras

gen-start-kit = Wszystko na start
gen-start-kit-help = Każdy start dostaje w pobliżu górę, las, kamienie i wodę.
gen-harbours = Miejsca na port
gen-harbours-help = Na ile portów jest miejsce przy każdym starcie nad morzem.
gen-treasures = Skarby
gen-treasures-help = Ile stosów towarów można znaleźć, najpierw na małych wyspach.

# Fairness

gen-balance = Nierówne starty
gen-balance-help = Co robić z nierównymi startami.
gen-balance-off = Nic
gen-balance-report = Tylko policz
gen-balance-repair = Wyrównaj starty
gen-fairness = Dozwolona różnica
gen-fairness-help = Największa różnica między dwoma startami, jaka może zostać, w procentach.

# Presets

gen-preset-west-east = Zachód kontra wschód
gen-preset-west-east-help = Dwie drużyny po cztery osoby, lustrzane odbicie: dużo ziemi, dużo wszystkiego.
gen-preset-balanced = Wyważona
gen-preset-balanced-help = Jeden kontynent dla czterech, ze wszystkim, co potrzebne.
gen-preset-duel = Pojedynek
gen-preset-duel-help = Dwóch graczy na małej, dokładnie symetrycznej mapie.
gen-preset-teams = Cztery drużyny po 2
gen-preset-teams-help = Przyjaciele obok siebie, góry między drużynami.
gen-preset-two-teams = Dwie drużyny, rzeka
gen-preset-two-teams-help = Dwie strony, a między nimi szeroka rzeka z trzema przeprawami.
gen-preset-peaceful = Spokojna budowa
gen-preset-peaceful-help = Wielka, przyjazna kraina, w której wszystkiego jest dużo.
gen-preset-scarce = Niedostatek
gen-preset-scarce-help = Mało drewna, kamienia i rudy: liczy się każde drzewo.
gen-preset-sea-trade = Handel morski
gen-preset-sea-trade-help = Wyspa dla każdego, więcej wysp do zdobycia, wszędzie porty.
gen-preset-gold-rush = Gorączka złota
gen-preset-gold-rush-help = Góra pełna złota w środku, gdzie indziej prawie wcale.
gen-preset-king-of-the-hill = Król wzgórza
gen-preset-king-of-the-hill-help = Złoto, broń i bogate góry na wzgórzu w środku, z jednym przejściem dla każdego gracza.
gen-preset-twelve = Dwunastu graczy
gen-preset-twelve-help = Ogromny kontynent na długi wieczór.
gen-preset-valleys = Górskie doliny
gen-preset-valleys-help = Wąskie doliny, bogate góry, dużo śniegu.
gen-preset-shared-islands = Sąsiedzi z wyspy
gen-preset-shared-islands-help = Dwóch dzieli wyspę; pozostali są za morzem.
gen-preset-fjords = Fiordy
gen-preset-fjords-help = Głębokie zatoki, jodły i ryby.
gen-preset-lake-land = Kraina jezior
gen-preset-lake-land-help = Jak okiem sięgnąć, nie ma morza, ale za każdym lasem jest jezioro.
gen-preset-desert = Pustynia
gen-preset-desert-help = Piasek, palmy i kilka zielonych miejsc.
gen-preset-fortress = Za górami
gen-preset-fortress-help = Góry bez przejścia: nikt nie spotka się wcześnie.
gen-preset-original = Jak w oryginale
gen-preset-original-help = Jak mapy dołączone do gry.

# Sketches

gen-sketch-no-land = Nie ma ziemi dla nikogo. Narysuj trochę.
gen-sketch-too-few = Jest miejsce dla { $room } z { $players } graczy. Narysuj więcej lądu albo wybierz mniej graczy.
gen-sketch-in-water = Gracz { $n } zaczyna w wodzie i dostanie miejsce na lądzie.
gen-sketch-narrow = Gracz { $n } ma mało miejsca: przydałoby się więcej lądu.
gen-sketch-too-close = Gracze { $a } i { $b } zaczynają bardzo blisko siebie.
