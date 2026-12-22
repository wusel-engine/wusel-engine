# Textes de l'interface d'Wusel Engine (fr) : catalogue français. Mêmes clés dans
# chaque fichier (tests de tr.rs). Les textes du jeu viennent de l'installation
# du joueur ; ceci ne contient que nos propres mots.

## Menu principal

menu-back = Retour
menu-start = Démarrer
menu-host-game = Créer une partie
menu-friends = Amis
menu-replays = Replays
menu-choose-map = Choisir une carte
menu-choose-map-host = Choisir une carte à héberger
menu-loading = Chargement…
maps-mod = Mod { $title } : { $name }
maps-random = Carte aléatoire, { $players } joueurs, { $size }x{ $size } ({ $key })
maps-resume = Reprendre la partie sauvegardée : { $name }

## Multiplayer: join screen and hosting

mp-join-help = Choisis une partie ouverte, saisis un code de salon, crée une partie ou joue en classé
mp-join-help-vanilla = Choisis une partie ouverte, saisis un code de salon ou crée une partie
mp-open-games = Parties ouvertes
mp-unreachable = Le service de jeu est inaccessible
mp-looking = Recherche de parties…
mp-no-games = Aucune partie ouverte pour l'instant — crées-en une
mp-room-friends = amis uniquement
mp-room-mods = mods
mp-room-version = version { $version }
mp-room-code = Code du salon :
mp-join = Rejoindre
mp-joining = Connexion à la partie…
mp-joined = Connecté — en attente du lancement par l'hôte
mp-pick-game = Choisis une partie dans la liste ou saisis un code à 6 caractères
mp-other-version = Cette partie utilise Wusel Engine { $version } (tu as { $mine })
mp-host-public = Hôte : public
mp-host-friends = Hôte : amis
mp-host-private = Hôte : privé
mp-host-public-help = Les parties créées sont listées : tout le monde peut les rejoindre
mp-host-friends-help = Les parties créées ne sont listées que pour tes amis : ils les rejoignent sans code
mp-host-private-help = Les parties créées sont privées : les joueurs les rejoignent avec le code
mp-wait-public = En attente de joueurs — la partie est dans la liste publique
mp-wait-friends = En attente de joueurs — tes amis voient la partie dans leur liste
mp-wait-code = En attente de joueurs — donne-leur le code du salon
mp-connecting = Connexion…
mp-could-not-start = Démarrage impossible : { $error }
mp-kicked = Expulsé : { $reason }
mp-ranked = Classé 1v1
mp-leave-queue = Quitter la file
mp-ranked-looking = Classé 1v1 : recherche d'un adversaire…
mp-ranked-waiting = Classé 1v1 : recherche d'un adversaire… ({ $count } dans la file)
mp-ranked-found = Classé 1v1 : adversaire trouvé, démarrage…
mp-ranked-leaving = Sortie de la file classée…
mp-leave = Quitter
mp-start-game = Lancer la partie

## Lobby

lobby-title-code = { $map } — code du salon { $code }
lobby-title-opening = { $map } — ouverture du salon…
lobby-open = — libre —
lobby-open-host = — libre — (clic : ordinateur)
lobby-set-by-map = , fixé par la carte
lobby-team = Équipe { $team }
lobby-resources = Ressources de départ : { $amount }
lobby-res-few = peu
lobby-res-medium = moyennes
lobby-res-many = beaucoup
lobby-archon-on = Peuples partagés : oui (clic)
lobby-archon-off = Peuples partagés : non (clic)
lobby-coop-campaign = Campagne coop : un peuple ensemble
lobby-difficulty = Difficulté : { $level }
lobby-diff-easy = facile
lobby-diff-hard = difficile
lobby-missing-files = Il manque à { $name } les fichiers de { $game }
split-off = Écran : un joueur
split-n = Écran partagé : { $n } joueurs
split-shared = Joueurs : un peuple ensemble
split-own = Joueurs : peuples séparés

## Friends

friends-title = Amis
friends-help = Tes amis : rejoins leurs parties, réponds aux demandes, ajoute des amis par nom ou code ami
friends-your-code = Ton code ami : { $code }
friends-loading = Chargement de tes amis…
friends-none = Pas encore d'amis — ajoutes-en un ci-dessous
friends-row-incoming = { $name } veut devenir ton ami
friends-row-outgoing = { $name } — demande envoyée
friends-in-game = en partie : { $map } ({ $players }/{ $max })
friends-playing-game = joue à Wusel Engine
friends-playing-other = joue à { $game }
friends-online = en ligne
friends-offline = hors ligne
friends-add-label = Ajouter un ami (nom ou code ami) :
friends-add = Ajouter
friends-accept = Accepter
friends-decline = Refuser
friends-withdraw = Annuler
friends-remove = Retirer
friends-join = Rejoindre
friends-type-name = Saisis d'abord un nom ou un code ami
friends-working = Un instant…

## Replays

replays-title = Replays
replays-help = Tes dernières parties. Choisis-en une pour la regarder (le double-clic marche aussi)
replays-none = Pas encore de replay : chaque partie jouée est enregistrée
replays-watch = Regarder
replay-status = Replay · { $map } · { $time } / { $length } · { $state }
replay-paused = en pause
replay-ended = terminé
replay-back = −30 s
replay-forward = +30 s
replay-slower = Ralentir
replay-faster = Accélérer
replay-pause = Pause
replay-play = Lecture
replay-again = Rejouer

## In game

chat-say = Dire : { $line }
game-paused = Pause — P pour reprendre
game-saved = Partie sauvegardée : { $name }
game-save-failed = Échec de la sauvegarde : { $error }
game-load-network = Chargement impossible dans une partie en réseau
game-load-failed = Échec du chargement : { $error }
net-waiting-seats = Partie sauvegardée : en attente des joueurs ({ $back }/{ $all } de retour, code { $code }) — P pour démarrer maintenant
net-paused-by = Partie mise en pause par le joueur { $player } — P pour reprendre
net-player = joueur { $player }
net-waiting-for = En attente de { $players } — on continue sans eux dans { $seconds } s
net-host-lost = Connexion à l'hôte perdue — reconnexion…
net-disconnected = Déconnecté : { $reason }

## Game data missing

nodata-title = Wusel Engine : données du jeu introuvables
nodata-body =
    Wusel Engine fait tourner The Settlers IV (Les Colons IV) avec les fichiers de ta propre installation
    (History Edition ou Gold Edition). Copie le dossier du jeu dans l'un de :
nodata-env = un dossier indiqué par la variable d'environnement WUSEL_DATA
nodata-folders =
    (les dossiers Gfx, Map, Snd, GameData, Config, Txt, Script et Menu
    et le fichier S4_Main.exe sont nécessaires).
nodata-all-files =
    Les dossiers hors d'Android/data demandent « l'accès à tous les fichiers » :
    touche pour l'autoriser, puis reviens ici.
nodata-tap-again = Touche pour chercher à nouveau.
nodata-tap-allow = Touche pour autoriser « l'accès à tous les fichiers » si besoin, ou pour chercher à nouveau.
nodata-exe-title = Wusel Engine : S4_Main.exe est absent
nodata-exe-found = Les données du jeu ont été trouvées dans
nodata-exe-body =
    mais le fichier S4_Main.exe de ton installation n'y est pas.
    Wusel Engine y lit les noms des textes et des boutons du jeu
    (il n'est pas exécuté). Copie-le depuis le dossier du jeu (Gold Edition : Exe/S4_Main.exe)
    dans ce dossier.




## Single-player menus (spmenu.rs)

sp-player = Joueur
sp-ai-player = Joueur IA
sp-ai-slot = (IA) { $name }
sp-default-game-name = Partie de joueur
sp-cloud-save = { $title } (en ligne)
sp-no-slots = Cette carte n'a pas de place de joueur
sp-map-missing = { $map }.map introuvable
sp-file-missing = { $file } introuvable
sp-on = Oui
sp-off = Non
sp-opt-language = Langue
sp-opt-autosave = Sauvegarde auto
sp-minutes = { $count } min
sp-continue = Clique pour continuer
sp-continue-next = Clique pour continuer avec la mission suivante



## Game end (game_flow.rs)

flow-tutorial = Tutoriel { $n }
flow-stat-time = Durée de jeu
flow-stat-buildings = Bâtiments
flow-stat-settlers = Colons
flow-stat-soldiers = Soldats
flow-stat-kills = Unités ennemies vaincues

## In-game panels (ui/)

ui-back = Retour
ui-save-default-name = Partie { $time }
ui-autosave-off = Sauvegarde auto : non
ui-autosave-every = Sauvegarde auto : toutes les { $count } min
ui-health = Santé : { $percent } %
ui-shots-mana = Tirs (mana) : { $count }
ui-ammo = Munitions : { $count ->
    [one] 1 tir
   *[other] { $count } tirs
}
ui-ammo-pickup-on = { $caption } : oui
ui-ammo-pickup-off = { $caption } : non
ui-request-ammo = Demander des munitions
ui-foundation-cart = Chariot de fondation
ui-manakopter = Manakopter
ui-kopter-flying = en vol
ui-kopter-landed = posé
ui-kopter-hovering = en vol stationnaire
ui-kopter-passengers = Passagers : { $count }/{ $max }
ui-kopter-state = État : { $state }
ui-kopter-fly = Clic droit : y voler
ui-shaman-mana = Mana : { $mana } ({ $count } × { $pool })
ui-cast-enslave = Asservir
ui-cast-rot = Pourrir les cultures
ui-cast-teleport = Téléporter les biens
ui-spec-saboteur = Saboteur
ui-spec-pioneer = Pionnier
ui-spec-thief = Voleur
ui-spec-geologist = Géologue
ui-spec-gardener = Jardinier
ui-spec-dark-gardener = Jardinier sombre
ui-spec-specialist = Spécialiste
ui-spec-on-the-way = en route
ui-spec-working = au travail
ui-spec-carrying = rapporte { $good }
ui-spec-unloading = déchargement
ui-spec-idle = inactif
ui-spec-line = { $name } : { $state }
ui-spec-line-disguised = { $name } : { $state } (déguisé)
ui-no-vehicle = Aucun véhicule en construction
ui-export = { $good } (export)
ui-trade-click-dest = Clique sur la destination sur la carte
ui-trade-no-dest = Aucune destination
ui-trade-none = Aucun
ui-trade-pick = Choisir sur la carte
ui-dark-swordsmen = Épéistes
ui-dark-bowmen = Archers
ui-dark-shamans = Chamans
ui-dark-gardeners = Jardiniers
ui-dark-farmers = Fermiers

# replay viewer: views, playing on; spectators; achievements
replay-view = Vue
replay-view-all = carte entière
replay-play-on = Reprendre
resume-title = Reprendre d'ici : qui joue quelle colonie ?
resume-me = vous
resume-ai = ordinateur
resume-open = joueur en ligne (rejoint avec le code)
resume-idle = personne
resume-start = Jouer
resume-host = Héberger en ligne
resume-cancel = Retour
watch-status = Spectateur · { $map } · { $time } · { $view }
watch-ended = la partie est terminée
mp-watch = Regarder
mp-watching = Connexion en spectateur…
achievement-unlocked = Succès : { $name }
mp-join-help-lan = Choisis une partie sur ton réseau, saisis l'adresse de l'hôte (nom ou IP, éventuellement :port) ou crée une partie
mp-pick-game-lan = Choisis une partie dans la liste ou saisis l'adresse de l'hôte
mp-address = Adresse de l'hôte :
lobby-title-address = { $map } — les autres rejoignent avec { $address }
mp-wait-address = En attente de joueurs — ils trouvent ta partie sur le réseau ou rejoignent avec ton adresse
whatsnew-title = Nouveautés de Wusel Engine { $version }
whatsnew-version = Version { $version } :
whatsnew-more = … et plus dans les notes de version
whatsnew-no-notes = Petites corrections et améliorations.
whatsnew-ok = OK
update-ready-title = Mise à jour prête
update-ready = La version { $version } a été téléchargée. Elle sera installée au prochain démarrage du jeu — ou tout de suite.
update-restart = Redémarrer maintenant
update-later = Plus tard

## Engine settings and presets (options.rs, settings_ui.rs)
optcat-general = Général
optcat-general-desc = Réglages de cet ordinateur : langue, écran, son, manettes, mises à jour et rapports de plantage. Les profils ne les changent pas.
optcat-display = Affichage
optcat-display-desc = La fenêtre du jeu.
optcat-interface = Interface
optcat-interface-desc = Menus et commandes à l'écran.
optcat-gameplay = Jeu
optcat-gameplay-desc = Modifications des règles du jeu. Dans une partie en réseau, les réglages de l'hôte s'appliquent.
optcat-multiplayer = Multijoueur
optcat-multiplayer-desc = Jouer ensemble : écran partagé, peuples partagés et missions de campagne en réseau.
optcat-advanced = Avancé
optcat-advanced-desc = Outils de test et de recherche de problèmes.
opt-language = Langue
opt-language-desc = La langue des menus et des textes du jeu. Les textes du jeu viennent de votre installation, qui doit donc contenir cette langue.
opt-fullscreen = Plein écran
opt-fullscreen-desc = Jouer en plein écran ou dans une fenêtre.
opt-fx-volume = Effets sonores
opt-fx-volume-desc = Le volume des effets sonores.
opt-music-volume = Musique
opt-music-volume-desc = Le volume de la musique.
opt-controller = Manettes
opt-controller-desc = Les manettes Xbox, PlayStation et Steam Deck servent de souris : le stick gauche déplace le pointeur, A et B cliquent, les gâchettes hautes zooment. Désactivez-les si une manette vous gêne.
opt-auto-updates = Mises à jour automatiques
opt-auto-updates-desc = Télécharger et installer les nouvelles versions tout seul au démarrage. Désactivé : vous mettez à jour vous-même.
opt-show-changelog = Nouveautés après une mise à jour
opt-show-changelog-desc = Après une mise à jour, montrer une fois ce qui a changé dans la nouvelle version.
opt-crash-reports = Rapports de plantage
opt-crash-reports-desc = Si le jeu plante, un court rapport est envoyé pour que l'erreur puisse être corrigée. Aucune donnée personnelle : seulement la version, le système d'exploitation, la carte graphique, ces réglages et l'endroit du programme où il a planté.
opt-resizable-window = Fenêtre redimensionnable
opt-resizable-window-desc = La fenêtre peut prendre n'importe quelle taille pendant la partie. L'original garde la taille de départ.
opt-fullscreen-key = Touche plein écran
opt-fullscreen-key-desc = F11 (ou le bouton Back d'une manette) passe à tout moment du plein écran à une fenêtre et inversement.
opt-hd-graphics = Graphismes HD
opt-hd-graphics-desc = Dessine les colons, les bâtiments et les objets du paysage avec le pack de graphismes HD de ton installation (Plugins/HDPatch). « Tout » utilise aussi ses grandes images quand on zoome. Prend effet à la prochaine partie.
opt-hd-graphics-off = Non
opt-hd-graphics-small = Petites images
opt-hd-graphics-full = Tout
opt-hd-ground = Sol HD
opt-hd-ground-desc = Dessine le sol avec les textures du pack de graphismes HD de ton installation, deux fois plus fines que les originales. « Comme la carte » garde le vert et les montagnes de la carte. Les autres montrent le vert plus sombre des cartes du CD de missions, avec de la lave ou de la neige sur les montagnes.
opt-hd-ground-off = Original
opt-hd-ground-map = Comme la carte
opt-hd-ground-lava = Vert sombre avec lave
opt-hd-ground-snow = Vert sombre avec neige
opt-touch-buttons = Boutons tactiles
opt-touch-buttons-desc = Sur écran tactile, deux boutons en haut à droite du jeu : « 1:1 » remet le zoom à zéro, « Scroll »/« Select » choisit si un doigt déplace la carte ou trace un cadre de sélection.
opt-replays = Rediffusions
opt-replays-desc = Enregistrer chaque partie, avec un bouton Rediffusions dans le menu principal pour les revoir (pause, plus vite, plus lent, sauts). Les 40 plus récentes sont gardées.
opt-repeat-build = Placer les bâtiments à la suite
opt-repeat-build-desc = Après avoir placé un chantier, le bâtiment reste choisi pour placer le suivant aussitôt. « Avec Maj » : seulement tant que Maj est enfoncée. Clic droit ou Échap termine le placement.
opt-repeat-build-shift = Avec Maj
opt-repeat-build-always = Toujours
opt-map-search = Recherche dans la liste des cartes
opt-map-search-desc = Dans les listes de cartes, tapez le début du nom d'une carte pour y aller ; les flèches, Page préc./suiv., Début et Fin parcourent la liste.
opt-transport-plus = Transport+
opt-transport-plus-desc = Les porteurs prennent chaque transport en attente au lieu d'un seul par marchandise et par seconde. Corrige les embouteillages de l'original, surtout du charbon, dans les grandes colonies. S'applique à la prochaine partie que vous lancez.
opt-settler-limit = Limite de colons
opt-settler-limit-desc = Combien de colons un joueur peut avoir avant que les habitations n'en libèrent plus. L'original en permet 2500 (avec plus de quatre joueurs, 10000 partagés entre tous). S'applique à la prochaine partie que vous lancez.
opt-settler-limit-original = Original
opt-settler-limit-double = Double
opt-settler-limit-quadruple = Quadruple
opt-big-selection = Grandes sélections
opt-big-selection-desc = Les ordres atteignent jusqu'à 2500 unités sélectionnées au lieu de 100. S'applique à la prochaine partie que vous lancez.
opt-game-speed = Vitesse du jeu
opt-game-speed-desc = En solo, + et − changent la vitesse du jeu (de 1× à 4×).
game-speed = Vitesse { $speed }×
opt-split-screen = Écran partagé
opt-split-screen-desc = La configuration de partie propose 2 à 4 joueurs sur un écran, chacun avec sa vue et sa manette, sur leurs propres peuples ou ensemble sur un seul.
opt-shared-tribes = Peuples partagés
opt-shared-tribes-desc = Quand vous hébergez une partie en réseau, le salon propose « Peuples partagés » : plusieurs joueurs peuvent jouer un même peuple ensemble.
opt-coop-campaign = Campagne en coopération
opt-coop-campaign-desc = Quand vous hébergez une partie en réseau, la liste des cartes propose aussi les missions de campagne : tous les joueurs rejoignent votre peuple contre les joueurs ordinateur de la mission.
opt-frame-log = Journal des images
opt-frame-log-desc = Écrit toutes les 10 secondes la fréquence et les temps d'image dans le journal, pour trouver pourquoi une partie saccade. Prend effet au prochain démarrage.
opt-frame-log-off = Non
opt-frame-log-auto = Téléphones et tablettes
opt-frame-log-on = Oui
opt-hd-memory = Mémoire pour les graphismes HD
opt-hd-memory-desc = Quantité de mémoire de la carte graphique que les graphismes HD peuvent utiliser. Quand elle est pleine, les images qui n'ont pas été vues depuis un moment sont retirées. Prend effet à la prochaine partie.
opt-hd-memory-auto = Automatique
opt-hd-memory-128 = 128 Mo
opt-hd-memory-256 = 256 Mo
opt-hd-memory-512 = 512 Mo
opt-hd-memory-1024 = 1 Go
opt-debug-build-key = Touche de construction de test
opt-debug-build-key-desc = En partie, B choisit le type de bâtiment suivant et un clic sur la carte pose son chantier. Un outil de test, absent du jeu original.
opt-scope-rule-tag = (commune)
opt-scope-rule = Identique pour tous les joueurs : dans une partie en réseau, le réglage de l'hôte s'applique à tous et ne peut pas être changé avant la fin de la partie.
opt-scope-local = Pour vous seul : dans une partie en réseau, chaque joueur garde son propre réglage.
preset-vanilla = Vanilla
preset-vanilla-desc = Le moteur se comporte aussi près que possible du jeu original. Rien de ce que l'original ne savait pas faire n'est activé.
preset-vanilla-plus = Vanilla+
preset-vanilla-plus-desc = Comme l'original, avec des améliorations et corrections évidentes : fenêtre librement redimensionnable, touche plein écran, boutons tactiles, Transport+ contre les embouteillages, bâtiments placés à la suite avec Maj, recherche dans la liste des cartes et vitesse du jeu en solo.
preset-recommended = Recommandé
preset-recommended-desc = Va un peu plus loin que Vanilla+ : rediffusions, grandes sélections, écran partagé, peuples partagés et campagnes en coopération. Rien qui change la façon dont le jeu lui-même se joue.
preset-custom-desc = Votre propre profil, créé à partir de { $base }. Modifiez ses options ci-dessous ; chaque modification est enregistrée aussitôt.
preset-copy-name = { $name } (copie)
settings-title = Réglages du moteur
settings-open = Réglages du moteur…
settings-preset = Profil
settings-preset-launcher = { $name } (choisi par le lanceur)
settings-copy = Copier
settings-rename = Renommer
settings-delete = Supprimer
settings-delete-really = Vraiment supprimer ?
settings-ok = OK
settings-cancel = Annuler
settings-search = Chercher
settings-search-hint = Tapez pour chercher dans les réglages
settings-general-note = Hors profil : ces réglages valent pour tous les profils.
settings-no-hits = Aucun réglage ne correspond à la recherche.
settings-keys = Clic ou Entrée : changer · clic droit ou ← : revenir · Échap : quitter
settings-forced-vanilla = Le lanceur a démarré le jeu original : le profil Vanilla s'applique et ne peut pas être changé ici.
settings-host-rules = Cette partie en réseau utilise le réglage de l'hôte pour cette option.
settings-save-failed = Impossible d'enregistrer le profil : { $error }
settings-copied = Votre copie « { $name } » est maintenant le profil actif.
settings-preset-chosen = Profil : { $name }
settings-builtin-fixed = Les profils intégrés ne peuvent être ni renommés ni supprimés : copiez-en un d'abord.
settings-delete-confirm = Appuyez encore sur Supprimer pour supprimer « { $name } ».
settings-deleted = « { $name } » supprimé ; { $base } est actif.
first-title = Bienvenue
first-intro = Avant de jouer : ce que le jeu peut faire par Internet. Tout est activé ; désactivez ce que vous ne voulez pas.
first-auto-updates = Quand une nouvelle version sort, le jeu la télécharge et l'installe tout seul : vous avez toujours les dernières corrections.
first-show-changelog = Après une mise à jour, le jeu montre une courte liste des nouveautés.
first-crash-reports = Si le jeu plante, il envoie un court rapport pour que l'erreur puisse être corrigée. Aucune donnée personnelle : seulement la version du jeu, votre système, votre carte graphique, vos réglages et l'endroit du plantage.
first-continue = Continuer
first-later = Vous pouvez changer cela à tout moment dans Options → Réglages du moteur.
ai-computer = Ordinateur
ai-with-level = {$name} ({$level})
ai-level-easy = facile
ai-level-normal = normal
ai-level-hard = difficile
ai-cheats = triche
tribe-romans = Romains
tribe-vikings = Vikings
tribe-mayans = Mayas
tribe-dark = Peuple des Ténèbres
tribe-trojans = Troyens
