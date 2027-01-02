# Texts of the map generator: its settings, their choices and its presets.
# `gen-<id>` with - for _, `gen-<id>-help`, `gen-<id>-<choice>`. Names stay short
# (tests/texts.rs). Every language has the same keys on the same lines.

# Map

gen-size = Taille de la carte
gen-size-help = Points de gauche à droite, et le plus souvent autant de haut en bas.
gen-height = Hauteur de la carte
gen-height-help = Rangées de haut en bas ; avec 0, la carte est aussi haute que large.
gen-style = Forme des terres
gen-style-help = À quoi ressemblent les terres vues d’en haut.
gen-style-continent = Un continent dans la mer
gen-style-islands = Une île pour chaque joueur
gen-style-shared-islands = Des îles pour deux ou une équipe
gen-style-lakes = Terres et lacs
gen-style-rivers = Terres entre de larges fleuves
gen-style-inland-sea = Terres autour d’une mer
gen-style-pangaea = Une grande terre, de longs monts
gen-style-valleys = Vallées entre les montagnes
gen-style-archipelago = Beaucoup d’îles de toutes tailles
gen-style-fjords = Terres aux criques profondes
gen-style-plateau = Plateaux à plusieurs niveaux
gen-style-original = Comme une carte du jeu
gen-style-world = Un monde du jeu lui-même
gen-world-size = Taille du monde
gen-world-size-help = 1 est petit et vite joué, 3 est la taille de toutes les missions des Settlers I, 8 est le plus grand. La graine peut aussi être les 16 chiffres (de 1 à 8) d’un monde que vous connaissez.
gen-theme = Paysage
gen-theme-help = Le climat de la carte, et donc ce qui y pousse.
gen-theme-summer = Été
gen-theme-desert = Désert
gen-theme-greenland = Terre verte
gen-theme-wasteland = Terre aride
gen-theme-winter = Monde d’hiver
gen-theme-temperate = Tempéré
gen-theme-north = Nord froid : neige et sapins
gen-theme-south = Sud chaud : déserts et palmiers
gen-theme-wet = Humide : marais et rivières
gen-border = Bord de la carte
gen-border-help = Ce qu’il y a au bord de la carte.
gen-border-open = Aucun : la carte fait le tour
gen-border-sea = Mer
gen-border-mountains = Montagnes infranchissables
gen-edge = Mer au bord
gen-edge-help = La largeur de la mer autour de la carte.

# Players

gen-players = Joueurs
gen-players-help = Combien de joueurs peuvent jouer sur cette carte.
gen-teams = Équipes
gen-teams-help = Combien il y a d’équipes ; avec 0, chacun joue pour soi.
gen-team-layout = Départ des équipes
gen-team-layout-help = Où commencent les joueurs d’une équipe.
gen-team-layout-together = Côte à côte
gen-team-layout-opposite = Très éloignés
gen-team-layout-mixed = Au hasard
gen-team-layout-west-east = Ouest contre est
gen-layout = Départ des joueurs
gen-layout-help = Comment les départs sont répartis sur la carte.
gen-layout-spread = Répartis sur la carte
gen-layout-ring = En cercle
gen-layout-line = En ligne
gen-layout-free = Au hasard
gen-distance = Écart entre départs
gen-distance-help = À quelle distance les joueurs commencent, en pourcentage du plus grand écart possible.
gen-start-area = Espace libre au départ
gen-start-area-help = Combien de pas de terrain libre entourent chaque départ.
gen-symmetry = Symétrie
gen-symmetry-help = Rend des parties de la carte exactement égales.
gen-symmetry-none = Aucune
gen-symmetry-auto = Selon les joueurs
gen-symmetry-copies = Départs égaux
gen-symmetry-diagonal = Une diagonale
gen-symmetry-antidiagonal = L’autre diagonale
gen-symmetry-both-diagonals = Les deux diagonales
gen-symmetry-half-turn = Demi-tour
gen-symmetry-left-right = Gauche et droite
gen-symmetry-up-down = Haut et bas
gen-symmetry-four-mirrors = Les deux sens
gen-symmetry-repeat-across = Deux fois côte à côte
gen-symmetry-repeat-down = Deux fois, haut et bas
gen-symmetry-repeat-both = Quatre parties égales
gen-symmetry-eight = Huit parties
gen-symmetry-third-turns = Tiers de tour
gen-symmetry-sixth-turns = Sixièmes de tour
gen-tiles-across = Copies côte à côte
gen-tiles-across-help = Combien de fois le terrain terminé se trouve sur la carte de gauche à droite. Toutes les copies sont exactement égales, chacune avec ses propres joueurs ; si le terrain a un bord, des ponts de terre ou la mer les relient.
gen-tiles-down = Copies en hauteur
gen-tiles-down-help = Combien de fois le terrain terminé se trouve sur la carte de haut en bas.
gen-tiles-mirrored = Une sur deux miroir
gen-tiles-mirrored-help = Une copie sur deux est une image miroir : des côtés égaux se rencontrent.
gen-start-goods = Marchandises au départ
gen-start-goods-help = Les marchandises et les colons que chacun a au début.
gen-start-goods-default = Habituel
gen-start-goods-minimal = Minimal
gen-start-goods-minimal-plus = Minimal+
gen-start-goods-few = Peu
gen-start-goods-medium = Moyen
gen-start-goods-many = Beaucoup

# Land

gen-water = Quantité d’eau
gen-water-help = La part d’eau sur la carte ; 50 est habituel pour la forme des terres.
gen-coast = Côtes découpées
gen-coast-help = Des côtes lisses aux côtes très découpées.
gen-scale = Taille des baies
gen-scale-help = La taille des baies, des lacs et des autres formes des terres.
gen-islands = Petites îles
gen-islands-help = Combien il y a de petites îles où personne ne commence.
gen-island-size = Taille des îlots
gen-island-size-help = La taille des petites îles.
gen-lakes = Lacs
gen-lakes-help = Combien il y a de lacs sur les terres.
gen-rivers = Rivières
gen-rivers-help = Combien il y a de rivières.
gen-fords = Gués
gen-fords-help = À quel point il est facile de traverser les rivières.
gen-connected = Reliés par la terre
gen-connected-help = Quels départs sont reliés par la terre.
gen-connected-auto = Selon la forme des terres
gen-connected-yes = Tous les départs
gen-connected-teams = Seulement les équipes
gen-connected-no = De l’eau entre tous les départs
gen-frontier = Entre voisins
gen-frontier-help = Ce qu’il y a entre deux voisins.
gen-frontier-open = Rien
gen-frontier-mountains = Montagnes
gen-frontier-water = Eau
gen-passes = Passages
gen-passes-help = Combien de chemins mènent d’un voisin à l’autre.
gen-pass-width = Largeur des passages
gen-pass-width-help = La largeur des chemins entre voisins.
gen-middle = Milieu de la carte
gen-middle-help = Ce qu’il y a au milieu de la carte. La colline recèle de l’or, des armes et des montagnes pleines ; un marais l’entoure, avec un passage pour chaque joueur.
gen-middle-nothing = Rien de spécial
gen-middle-mountain = Une montagne avec tout minerai
gen-middle-gold = Une montagne pleine d’or
gen-middle-lake = Un lac
gen-middle-treasure = Un trésor
gen-middle-hill = Une colline à conquérir

# Mountains

gen-mountains = Part de montagnes
gen-mountains-help = Combien il y a de montagnes ; 50 est habituel pour la forme des terres.
gen-mountain-size = Taille des montagnes
gen-mountain-size-help = De beaucoup de petites montagnes à quelques grandes.
gen-ridges = Chaînes de montagnes
gen-ridges-help = Des montagnes rondes aux longues chaînes.
gen-mountain-height = Hauteur des montagnes
gen-mountain-height-help = À quel point les montagnes sont hautes.
gen-hills = Collines
gen-hills-help = À quel point la campagne est vallonnée.
gen-start-flat = Terrain plat au départ
gen-start-flat-help = À quel point le terrain est plat autour des départs.
gen-snow = Neige en montagne
gen-snow-help = Combien de neige il y a sur les montagnes.

# Ground

gen-desert = Déserts
gen-desert-help = Combien il y a de désert.
gen-swamp = Marais
gen-swamp-help = Combien il y a de marais.
gen-mud = Boue
gen-mud-help = Combien il y a de boue.
gen-dry-grass = Herbe sèche
gen-dry-grass-help = Combien d’herbe est sèche.
gen-dark = Terre des Ténèbres
gen-dark-help = Combien il y a de terre du Peuple des Ténèbres, loin des départs.
gen-lava = Lave
gen-lava-help = Combien il y a de lave dans les montagnes.
gen-variety = Variété des prés
gen-variety-help = À quel point les prés changent d’un endroit à l’autre.

# Nature

gen-forest = Nombre d’arbres
gen-forest-help = Combien il y a d’arbres.
gen-forest-clump = Forêts denses
gen-forest-clump-help = Des arbres isolés aux forêts denses.
gen-trees = Sortes d’arbres
gen-trees-help = Quels arbres poussent sur la carte.
gen-trees-auto = Selon le paysage
gen-trees-mixed = Toutes sortes
gen-trees-broad = Feuillus
gen-trees-firs = Sapins
gen-trees-palms = Palmiers
gen-stone = Pierre
gen-stone-help = Combien il y a de pierre à tailler.
gen-fish = Poisson
gen-fish-help = Combien il y a de poisson dans l’eau.
gen-animals = Gibier
gen-animals-help = Combien il y a de gibier pour les chasseurs.
gen-decoration = Buissons et fleurs
gen-decoration-help = Combien il y a de buissons, de fleurs, de petites pierres et autres.

# Ores

gen-coal = Charbon
gen-coal-help = La part de charbon, comparée aux autres minerais.
gen-iron = Fer
gen-iron-help = La part de fer, comparée aux autres minerais.
gen-gold = Or
gen-gold-help = La part d’or, comparée aux autres minerais.
gen-granite = Granit
gen-granite-help = La part de granit, comparée aux minerais.
gen-sulfur = Soufre
gen-sulfur-help = La part de soufre, comparée aux autres minerais.
gen-gems = Gemmes
gen-gems-help = La part de gemmes, comparée aux minerais.
gen-ore-cover = Minerai en montagne
gen-ore-cover-help = La part des montagnes qui contient du minerai, en pourcentage.
gen-richness = Gisements riches
gen-richness-help = Combien de minerai se trouve au même endroit.
gen-vein-size = Taille des filons
gen-vein-size-help = De beaucoup de petits filons à quelques grands.
gen-near-start = Richesses proches
gen-near-start-help = Des richesses au milieu disputé aux richesses près des départs.

# Extras

gen-start-kit = L’essentiel au départ
gen-start-kit-help = Donne à chaque départ une montagne, une forêt, des pierres et de l’eau à proximité.
gen-harbours = Sites portuaires
gen-harbours-help = Pour combien de ports chaque départ au bord de la mer a de la place.
gen-treasures = Trésors
gen-treasures-help = Combien de tas de marchandises il y a à trouver, d’abord sur les petites îles.

# Fairness

gen-balance = Départs injustes
gen-balance-help = Ce qui est fait contre les départs injustes.
gen-balance-off = Rien
gen-balance-report = Compter seulement
gen-balance-repair = Égaliser les départs
gen-fairness = Écart permis
gen-fairness-help = La plus grande différence qui peut rester entre deux départs, en pourcentage.

# Presets

gen-preset-west-east = Ouest contre est
gen-preset-west-east-help = Deux équipes de quatre en miroir : beaucoup de terre et beaucoup de tout.
gen-preset-balanced = Équilibré
gen-preset-balanced-help = Un continent pour quatre, avec tout ce qu’il faut.
gen-preset-duel = Duel
gen-preset-duel-help = Deux joueurs sur une petite carte exactement symétrique.
gen-preset-teams = Quatre duos
gen-preset-teams-help = Les amis côte à côte, des montagnes entre les équipes.
gen-preset-two-teams = Deux camps, un fleuve
gen-preset-two-teams-help = Deux camps, avec entre eux un large fleuve et trois passages.
gen-preset-peaceful = Bâtir en paix
gen-preset-peaceful-help = Une grande terre accueillante avec beaucoup de tout.
gen-preset-scarce = Pénurie
gen-preset-scarce-help = Peu de bois, de pierre et de minerai : chaque arbre compte.
gen-preset-sea-trade = Commerce maritime
gen-preset-sea-trade-help = Une île pour chacun, d’autres îles à prendre, des ports partout.
gen-preset-gold-rush = Ruée vers l’or
gen-preset-gold-rush-help = Une montagne pleine d’or au milieu, presque rien ailleurs.
gen-preset-king-of-the-hill = Le roi de la colline
gen-preset-king-of-the-hill-help = De l’or, des armes et des montagnes pleines sur une colline au milieu, avec un passage pour chaque joueur.
gen-preset-twelve = Douze joueurs
gen-preset-twelve-help = Un immense continent pour une longue soirée.
gen-preset-valleys = Vallées de montagne
gen-preset-valleys-help = Des vallées étroites, des montagnes riches, beaucoup de neige.
gen-preset-shared-islands = Voisins d’île
gen-preset-shared-islands-help = Deux joueurs partagent une île ; les autres sont outre-mer.
gen-preset-fjords = Fjords
gen-preset-fjords-help = Des criques profondes, des sapins et du poisson.
gen-preset-lake-land = Pays des lacs
gen-preset-lake-land-help = Pas de mer à l’horizon, mais un lac derrière chaque bois.
gen-preset-desert = Désert
gen-preset-desert-help = Du sable, des palmiers et quelques coins de verdure.
gen-preset-fortress = Derrière les montagnes
gen-preset-fortress-help = Des montagnes sans passage : personne ne se croise trop tôt.
gen-preset-original = Comme l’original
gen-preset-original-help = Comme les cartes livrées avec le jeu.

# Esquisses

gen-sketch-no-land = Il n’y a de terre pour personne. Dessines-en.
gen-sketch-too-few = Place pour { $room } joueurs sur { $players }. Dessine plus de terre ou choisis moins de joueurs.
gen-sketch-in-water = Le joueur { $n } commence dans l’eau et reçoit une place sur terre.
gen-sketch-narrow = Le joueur { $n } a peu de place : plus de terre aiderait.
gen-sketch-too-close = Les joueurs { $a } et { $b } commencent très près.
