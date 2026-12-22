# Wusel Engine UI text (en). Same keys in every file (tr.rs tests). The game's own
# text comes from the player's install; these are only our own words.

## Main menu

menu-back = Back
menu-start = Start
menu-host-game = Host game
menu-friends = Friends
menu-replays = Replays
menu-choose-map = Choose a map
menu-choose-map-host = Choose a map to host
menu-loading = Loading…
maps-mod = Mod { $title }: { $name }
maps-random = Random map, { $players } players, { $size }x{ $size } ({ $key })
maps-resume = Resume saved game: { $name }

## Multiplayer: join screen and hosting

mp-join-help = Pick an open game, enter a room code, host one or play ranked
mp-join-help-vanilla = Pick an open game, enter a room code or host one
mp-open-games = Open games
mp-unreachable = The game service is not reachable
mp-looking = Looking for games…
mp-no-games = No open games right now — host one
mp-room-friends = friends only
mp-room-mods = mods
mp-room-version = version { $version }
mp-room-code = Room code:
mp-join = Join
mp-joining = Joining the game…
mp-joined = Joined — waiting for the host to start
mp-pick-game = Pick a game from the list or enter a 6-character code
mp-other-version = That game runs Wusel Engine { $version } (you have { $mine })
mp-host-public = Host: public
mp-host-friends = Host: friends
mp-host-private = Host: private
mp-host-public-help = Hosted games are listed: anybody can join
mp-host-friends-help = Hosted games are listed for your friends only: they join without a code
mp-host-private-help = Hosted games are private: players join with the code
mp-wait-public = Waiting for players — the game is in the public list
mp-wait-friends = Waiting for players — your friends see the game in their list
mp-wait-code = Waiting for players — give them the room code
mp-connecting = Connecting…
mp-could-not-start = Could not start: { $error }
mp-kicked = Kicked: { $reason }
mp-ranked = Ranked 1v1
mp-leave-queue = Leave queue
mp-ranked-looking = Ranked 1v1: looking for an opponent…
mp-ranked-waiting = Ranked 1v1: looking for an opponent… ({ $count } in the queue)
mp-ranked-found = Ranked 1v1: match found, starting…
mp-ranked-leaving = Leaving the ranked queue…
mp-leave = Leave
mp-start-game = Start game

## Lobby

lobby-title-code = { $map } — room code { $code }
lobby-title-opening = { $map } — opening room…
lobby-open = — open —
lobby-open-host = — open — (click: computer)
lobby-set-by-map = , set by map
lobby-team = Team { $team }
lobby-resources = Start resources: { $amount }
lobby-res-few = few
lobby-res-medium = medium
lobby-res-many = many
lobby-archon-on = Shared tribes: on (click)
lobby-archon-off = Shared tribes: off (click)
lobby-coop-campaign = Co-op campaign: one tribe together
lobby-difficulty = Difficulty: { $level }
lobby-diff-easy = easy
lobby-diff-hard = hard
lobby-missing-files = { $name } does not have the files of { $game }
split-off = Screen: one player
split-n = Split screen: { $n } players
split-shared = Split players: one tribe together
split-own = Split players: own tribes

## Friends

friends-title = Friends
friends-help = Your friends: join their games, answer requests, add friends by name or friend code
friends-your-code = Your friend code: { $code }
friends-loading = Loading your friends…
friends-none = No friends yet — add one below
friends-row-incoming = { $name } wants to be your friend
friends-row-outgoing = { $name } — request sent
friends-in-game = in a game: { $map } ({ $players }/{ $max })
friends-playing-game = playing Wusel Engine
friends-playing-other = playing { $game }
friends-online = online
friends-offline = offline
friends-add-label = Add a friend (name or friend code):
friends-add = Add friend
friends-accept = Accept
friends-decline = Decline
friends-withdraw = Withdraw
friends-remove = Remove
friends-join = Join game
friends-type-name = Type a name or a friend code first
friends-working = One moment…

## Replays

replays-title = Replays
replays-help = Your recent games. Pick one and watch it (double-click works too)
replays-none = No replays yet: every game you play is recorded
replays-watch = Watch
replay-status = Replay · { $map } · { $time } / { $length } · { $state }
replay-paused = paused
replay-ended = ended
replay-back = −30 s
replay-forward = +30 s
replay-slower = Slower
replay-faster = Faster
replay-pause = Pause
replay-play = Play
replay-again = Again

## In game

chat-say = Say: { $line }
game-paused = Paused — P to resume
game-saved = Game saved: { $name }
game-save-failed = Saving failed: { $error }
game-load-network = Loading is not possible in a network game
game-load-failed = Loading failed: { $error }
net-waiting-seats = Saved game: waiting for the players ({ $back }/{ $all } back, code { $code }) — P to start now
net-paused-by = Game paused by player { $player } — P to resume
net-player = player { $player }
net-waiting-for = Waiting for { $players } — continuing without them in { $seconds } s
net-host-lost = Connection to the host lost — reconnecting…
net-disconnected = Disconnected: { $reason }

## Game data missing

nodata-title = Wusel Engine: game data not found
nodata-body =
    Wusel Engine plays The Settlers IV with the files of your own installation
    (History Edition or Gold Edition). Copy the game folder to one of:
nodata-env = a folder named in the environment variable WUSEL_DATA
nodata-folders =
    (the folders Gfx, Map, Snd, GameData, Config, Txt, Script and Menu
    and the file S4_Main.exe are needed).
nodata-all-files =
    Folders outside Android/data need "All files access":
    tap to allow it, then come back here.
nodata-tap-again = Tap to look again.
nodata-tap-allow = Tap to allow "All files access" if needed, or to look again.
nodata-exe-title = Wusel Engine: S4_Main.exe is missing
nodata-exe-found = The game data was found in
nodata-exe-body =
    but the file S4_Main.exe of your installation is not there.
    Wusel Engine reads the names of the game's texts and buttons from it
    (it is not run). Copy it from the game folder (Gold Edition: Exe/S4_Main.exe)
    into that folder.




## Single-player menus (spmenu.rs)

sp-player = Player
sp-ai-player = AI Player
sp-ai-slot = (AI) { $name }
sp-default-game-name = Player's game
sp-cloud-save = { $title } (online)
sp-no-slots = This map has no player slots
sp-map-missing = { $map }.map not found
sp-file-missing = { $file } not found
sp-on = On
sp-off = Off
sp-opt-language = Language
sp-opt-autosave = Autosave
sp-minutes = { $count } min
sp-continue = Click to continue
sp-continue-next = Click to continue with the next mission



## Game end (game_flow.rs)

flow-tutorial = Tutorial { $n }
flow-stat-time = Game time
flow-stat-buildings = Buildings
flow-stat-settlers = Settlers
flow-stat-soldiers = Soldiers
flow-stat-kills = Enemy units defeated

## In-game panels (ui/)

ui-back = Back
ui-save-default-name = Game { $time }
ui-autosave-off = Autosave: off
ui-autosave-every = Autosave: every { $count } min
ui-health = Health: { $percent } %
ui-shots-mana = Shots (mana): { $count }
ui-ammo = Ammunition: { $count ->
    [one] 1 shot
   *[other] { $count } shots
}
ui-ammo-pickup-on = { $caption }: on
ui-ammo-pickup-off = { $caption }: off
ui-request-ammo = Request ammunition
ui-foundation-cart = Foundation cart
ui-manakopter = Manakopter
ui-kopter-flying = flying
ui-kopter-landed = landed
ui-kopter-hovering = hovering
ui-kopter-passengers = Passengers: { $count }/{ $max }
ui-kopter-state = State: { $state }
ui-kopter-fly = Right click: fly there
ui-shaman-mana = Mana: { $mana } ({ $count } × { $pool })
ui-cast-enslave = Enslave
ui-cast-rot = Rot crops
ui-cast-teleport = Teleport goods
ui-spec-saboteur = Saboteur
ui-spec-pioneer = Pioneer
ui-spec-thief = Thief
ui-spec-geologist = Geologist
ui-spec-gardener = Gardener
ui-spec-dark-gardener = Dark gardener
ui-spec-specialist = Specialist
ui-spec-on-the-way = on the way
ui-spec-working = working
ui-spec-carrying = carrying { $good } home
ui-spec-unloading = unloading
ui-spec-idle = idle
ui-spec-line = { $name }: { $state }
ui-spec-line-disguised = { $name }: { $state } (disguised)
ui-no-vehicle = No vehicle under construction
ui-export = { $good } (export)
ui-trade-click-dest = Click the destination on the map
ui-trade-no-dest = No destination
ui-trade-none = None
ui-trade-pick = Pick on the map
ui-dark-swordsmen = Swordsmen
ui-dark-bowmen = Bowmen
ui-dark-shamans = Shamans
ui-dark-gardeners = Gardeners
ui-dark-farmers = Farmers

# replay viewer: views, playing on; spectators; achievements
replay-view = View
replay-view-all = whole map
replay-play-on = Play on
resume-title = Play on from here: who plays which settlement?
resume-me = you
resume-ai = computer
resume-open = player online (joins with the code)
resume-idle = nobody
resume-start = Play
resume-host = Host online
resume-cancel = Back
watch-status = Watching · { $map } · { $time } · { $view }
watch-ended = the game has ended
mp-watch = Watch
mp-watching = Joining as a spectator…
achievement-unlocked = Achievement: { $name }
mp-join-help-lan = Pick a game on your network, type the host's address (name or IP, optionally :port) or host one
mp-pick-game-lan = Pick a game from the list or type the host's address
mp-address = Host address:
lobby-title-address = { $map } — others join with { $address }
mp-wait-address = Waiting for players — they find your game on the network or join with your address
whatsnew-title = What's new in Wusel Engine { $version }
whatsnew-version = Version { $version }:
whatsnew-more = … and more in the release notes
whatsnew-no-notes = Small fixes and improvements.
whatsnew-ok = OK
update-ready-title = Update ready
update-ready = Version { $version } has been downloaded. It is installed when the game starts next time — or right now.
update-restart = Restart now
update-later = Later

## Engine settings and presets (options.rs, settings_ui.rs)
optcat-general = General
optcat-general-desc = Settings of this computer: language, screen, sound, controllers, updates and crash reports. Presets do not change them.
optcat-display = Display
optcat-display-desc = The game window.
optcat-interface = Interface
optcat-interface-desc = Menus and on-screen controls.
optcat-gameplay = Gameplay
optcat-gameplay-desc = Changes to the game's rules. In a network game the host's settings apply.
optcat-multiplayer = Multiplayer
optcat-multiplayer-desc = Playing together: split screen, shared tribes and campaign missions in network games.
optcat-advanced = Advanced
optcat-advanced-desc = Tools for testing and for finding problems.
opt-language = Language
opt-language-desc = The language of the menus and of the game's texts. The game's own texts come from your installation, so it needs to have that language.
opt-fullscreen = Fullscreen
opt-fullscreen-desc = Play in fullscreen, or in a window.
opt-fx-volume = Sound effects
opt-fx-volume-desc = The volume of the sound effects.
opt-music-volume = Music
opt-music-volume-desc = The volume of the music.
opt-controller = Game controllers
opt-controller-desc = Xbox, PlayStation and Steam Deck controllers work as a mouse: the left stick moves the pointer, A and B click, the bumpers zoom. Switch this off if a controller gets in the way.
opt-auto-updates = Automatic updates
opt-auto-updates-desc = Download and install new versions by itself when the game starts. Off: you update by hand.
opt-show-changelog = What's new after an update
opt-show-changelog-desc = After an update, show once what changed in the new version.
opt-crash-reports = Crash reports
opt-crash-reports-desc = If the game crashes, send a short report so the error can be fixed. It holds no personal data: only the version, the operating system, the graphics card, these settings and where in the program it crashed.
opt-resizable-window = Resizable window
opt-resizable-window-desc = The window can be given any size while you play. The original keeps its window at the size it started with.
opt-fullscreen-key = Fullscreen key
opt-fullscreen-key-desc = F11 (or a controller's Back button) switches between fullscreen and a window at any time.
opt-hd-graphics = HD graphics
opt-hd-graphics-desc = Draws the settlers, buildings and landscape objects from the HD graphics pack in your installation (Plugins/HDPatch). "Everything" also uses its large pictures when you zoom in. Takes effect with the next game.
opt-hd-graphics-off = Off
opt-hd-graphics-small = Small pictures
opt-hd-graphics-full = Everything
opt-hd-ground = HD ground
opt-hd-ground-desc = Draws the ground with the textures of the HD graphics pack in your installation, twice as fine as the original ones. "Like the map" keeps the map's green and mountains. The others show the darker green of the Mission CD maps, with lava or with snow on the mountains.
opt-hd-ground-off = Original
opt-hd-ground-map = Like the map
opt-hd-ground-lava = Dark green with lava
opt-hd-ground-snow = Dark green with snow
opt-touch-buttons = Touch buttons
opt-touch-buttons-desc = On touch screens, two buttons in the top right corner of the game: "1:1" resets the zoom, "Scroll"/"Select" chooses whether one finger moves the map or draws a selection box.
opt-replays = Replays
opt-replays-desc = Record every game you play, and a Replays button in the main menu to watch them again (pause, faster, slower, jumps). The newest 40 are kept.
opt-repeat-build = Place buildings repeatedly
opt-repeat-build-desc = After placing a construction site, the building stays picked so you can place the next one right away. "With Shift": only while Shift is held. Right-click or Esc ends placing.
opt-repeat-build-shift = With Shift
opt-repeat-build-always = Always
opt-map-search = Map list search
opt-map-search-desc = In the map lists, type the start of a map's name to jump to it; the arrow keys, Page Up/Down, Home and End move through the list.
opt-transport-plus = Transport+
opt-transport-plus-desc = Carriers take on every transport that is waiting, instead of only one per good every second. Fixes the original's goods jams, coal above all, on big settlements. Takes effect in the next game you start.
opt-settler-limit = Settler limit
opt-settler-limit-desc = How many settlers a player may have before residences stop releasing new ones. The original allows 2500 (with more than four players, 10000 shared among all). Takes effect in the next game you start.
opt-settler-limit-original = Original
opt-settler-limit-double = Double
opt-settler-limit-quadruple = Four times
opt-big-selection = Large selections
opt-big-selection-desc = Orders reach up to 2500 selected units instead of 100. Takes effect in the next game you start.
opt-game-speed = Game speed
opt-game-speed-desc = In single player, + and − change the speed of the game (1× to 4×).
game-speed = Speed { $speed }×
opt-split-screen = Split screen
opt-split-screen-desc = The game set-up offers 2 to 4 players on one screen, each with their own view and controller, on their own tribes or on one tribe together.
opt-shared-tribes = Shared tribes
opt-shared-tribes-desc = When you host a network game, the lobby offers "Shared tribes": several players can play one tribe together.
opt-coop-campaign = Co-op campaign
opt-coop-campaign-desc = When you host a network game, the map list also offers the campaign missions: every player joins your tribe against the mission's computer players.
opt-frame-log = Frame-time log
opt-frame-log-desc = Writes the frame rate and frame times to the log every 10 seconds, to find out why a game stutters. Takes effect at the next start.
opt-frame-log-off = Off
opt-frame-log-auto = Phones and tablets
opt-frame-log-on = On
opt-hd-memory = Memory for HD graphics
opt-hd-memory-desc = How much of the graphics card's memory the HD graphics may use. When it is full, pictures that were not seen for a while are dropped. Takes effect with the next game.
opt-hd-memory-auto = Automatic
opt-hd-memory-128 = 128 MB
opt-hd-memory-256 = 256 MB
opt-hd-memory-512 = 512 MB
opt-hd-memory-1024 = 1 GB
opt-debug-build-key = Test placement key
opt-debug-build-key-desc = In a game, B picks the next building type and a click on the map places its construction site. A tool for testing, not part of the original game.
opt-scope-rule-tag = (shared)
opt-scope-rule = Same for every player: in a network game the host's setting applies to everyone and cannot be changed until the game ends.
opt-scope-local = Only for you: in a network game every player keeps their own setting.
preset-vanilla = Vanilla
preset-vanilla-desc = The engine acts as close to the original game as possible. Nothing the original could not do is switched on.
preset-vanilla-plus = Vanilla+
preset-vanilla-plus-desc = Feels like the original, with obvious improvements and fixes: a freely resizable window, the fullscreen key, touch buttons, Transport+ against the goods jams, placing buildings repeatedly with Shift, the map list search and the game speed in single player.
preset-recommended = Recommended
preset-recommended-desc = Goes a bit further than Vanilla+: replays, large selections, split screen, shared tribes and co-op campaigns. Nothing that changes how the game itself plays.
preset-custom-desc = Your own preset, made from { $base }. Change its options below; every change is saved at once.
preset-copy-name = { $name } (copy)
settings-title = Engine settings
settings-open = Engine settings…
settings-preset = Preset
settings-preset-launcher = { $name } (set by the launcher)
settings-copy = Copy
settings-rename = Rename
settings-delete = Delete
settings-delete-really = Really delete?
settings-ok = OK
settings-cancel = Cancel
settings-search = Search
settings-search-hint = Type to search the settings
settings-general-note = Not part of a preset: these apply to every preset.
settings-no-hits = No setting matches the search.
settings-keys = Click or Enter: change · right click or ←: back · Esc: leave
settings-forced-vanilla = The launcher started the original game: the Vanilla preset applies and cannot be changed here.
settings-host-rules = This network game runs with the host's setting for this option.
settings-save-failed = Could not save the preset: { $error }
settings-copied = Your copy "{ $name }" is the active preset now.
settings-preset-chosen = Preset: { $name }
settings-builtin-fixed = Built-in presets cannot be renamed or deleted: copy one first.
settings-delete-confirm = Press Delete again to delete "{ $name }".
settings-deleted = "{ $name }" deleted; { $base } is active.
first-title = Welcome
first-intro = Before you play: what the game may do over the internet. All of it is on; switch off what you do not want.
first-auto-updates = When a new version comes out, the game downloads and installs it by itself, so you always have the latest fixes.
first-show-changelog = After an update, the game shows a short list of what is new.
first-crash-reports = If the game crashes, it sends a short report so the error can be fixed. No personal data: only the game version, your system, your graphics card, your settings and where it crashed.
first-continue = Continue
first-later = You can change this at any time in Options → Engine settings.
ai-computer = Computer
ai-with-level = {$name} ({$level})
ai-level-easy = easy
ai-level-normal = normal
ai-level-hard = hard
ai-cheats = cheats
tribe-romans = Romans
tribe-vikings = Vikings
tribe-mayans = Mayans
tribe-dark = Dark Tribe
tribe-trojans = Trojans
