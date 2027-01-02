# Texts of the map generator: its settings, their choices and its presets.
# `gen-<id>` with - for _, `gen-<id>-help`, `gen-<id>-<choice>`. Names stay short
# (tests/texts.rs). Every language has the same keys on the same lines.

# Map

gen-size = Size of the map
gen-size-help = Points from left to right, and usually as many from top to bottom.
gen-height = Height of the map
gen-height-help = Rows from top to bottom; 0 makes the map as high as it is wide.
gen-style = Shape of the land
gen-style-help = What the land looks like from above.
gen-style-continent = One continent in the sea
gen-style-islands = An island for each player
gen-style-shared-islands = Islands for two or for a team
gen-style-lakes = Land with lakes
gen-style-rivers = Land cut by wide rivers
gen-style-inland-sea = Land around a sea
gen-style-pangaea = One large land with long mountains
gen-style-valleys = Valleys between mountains
gen-style-archipelago = Many islands of all sizes
gen-style-fjords = Land with deep inlets
gen-style-plateau = High plains on several levels
gen-style-original = Like a map that came with the game
gen-style-world = One of the game’s own worlds
gen-world-size = World size
gen-world-size-help = 1 is small and quickly played, 3 the size of all missions of Settlers I, 8 the largest. The seed can be the 16 digits (1 to 8) of a world you know.
gen-theme = Landscape
gen-theme-help = Which climate the map has, and so what grows on it.
gen-theme-summer = Summer
gen-theme-desert = Desert
gen-theme-greenland = Greenland
gen-theme-wasteland = Wasteland
gen-theme-winter = Winter world
gen-theme-temperate = Temperate
gen-theme-north = Cold north: snow and firs
gen-theme-south = Hot south: deserts and palms
gen-theme-wet = Wet: swamps and rivers
gen-border = Edge of the map
gen-border-help = What lies at the edge of the map.
gen-border-open = None: the map goes round
gen-border-sea = Sea
gen-border-mountains = Mountains nobody can cross
gen-edge = Sea at the edge
gen-edge-help = How wide the sea around the map is.

# Players

gen-players = Players
gen-players-help = How many can play on this map.
gen-teams = Teams
gen-teams-help = How many teams there are; 0 means that everybody plays alone.
gen-team-layout = Teams begin
gen-team-layout-help = Where the players of a team begin.
gen-team-layout-together = Side by side
gen-team-layout-opposite = Far apart
gen-team-layout-mixed = By chance
gen-team-layout-west-east = West against east
gen-layout = Players begin
gen-layout-help = How the starts are spread over the map.
gen-layout-spread = Spread over the map
gen-layout-ring = In a ring
gen-layout-line = In a line
gen-layout-free = By chance
gen-distance = Space between starts
gen-distance-help = How far apart players begin, in percent of the largest possible distance.
gen-start-area = Open land at the start
gen-start-area-help = How many steps of open land there are around every start.
gen-symmetry = Symmetry
gen-symmetry-help = Makes parts of the map exactly equal.
gen-symmetry-none = None
gen-symmetry-auto = Fits the players
gen-symmetry-copies = Same start areas
gen-symmetry-diagonal = One diagonal
gen-symmetry-antidiagonal = The other diagonal
gen-symmetry-both-diagonals = Both diagonals
gen-symmetry-half-turn = Half a turn
gen-symmetry-left-right = Left and right
gen-symmetry-up-down = Top and bottom
gen-symmetry-four-mirrors = Both ways
gen-symmetry-repeat-across = Twice, side by side
gen-symmetry-repeat-down = Twice, below each other
gen-symmetry-repeat-both = Four equal parts
gen-symmetry-eight = Eight parts
gen-symmetry-third-turns = Thirds of a turn
gen-symmetry-sixth-turns = Sixths of a turn
gen-tiles-across = Copies side by side
gen-tiles-across-help = How often the finished land lies on the map from left to right. All copies are exactly equal, each with players of its own; on land with an edge, bridges or the sea join them.
gen-tiles-down = Copies below
gen-tiles-down-help = How often the finished land lies on the map from top to bottom.
gen-tiles-mirrored = Mirror every other
gen-tiles-mirrored-help = Every other copy is a mirror image, so that equal sides meet.
gen-start-goods = Goods at the start
gen-start-goods-help = Which goods and settlers everybody begins with.
gen-start-goods-default = Usual
gen-start-goods-minimal = Minimal
gen-start-goods-minimal-plus = Minimal+
gen-start-goods-few = Few
gen-start-goods-medium = Medium
gen-start-goods-many = Many

# Land

gen-water = Amount of water
gen-water-help = How much of the map is water; 50 is usual for the shape of the land.
gen-coast = Rough coasts
gen-coast-help = From smooth coasts to very ragged ones.
gen-scale = Size of bays and lakes
gen-scale-help = How large bays, lakes and other shapes of the land are.
gen-islands = Small islands
gen-islands-help = How many small islands there are where nobody begins.
gen-island-size = Size of small islands
gen-island-size-help = How large the small islands are.
gen-lakes = Lakes
gen-lakes-help = How many lakes there are on the land.
gen-rivers = Rivers
gen-rivers-help = How many rivers there are.
gen-fords = Fords
gen-fords-help = How often rivers can be crossed.
gen-connected = Ways by land
gen-connected-help = Which starts are connected by land.
gen-connected-auto = As the shape of the land says
gen-connected-yes = All starts by land
gen-connected-teams = Only teams by land
gen-connected-no = Water between all starts
gen-frontier = Between neighbours
gen-frontier-help = What lies between two neighbours.
gen-frontier-open = Nothing
gen-frontier-mountains = Mountains
gen-frontier-water = Water
gen-passes = Ways through
gen-passes-help = How many ways lead from one neighbour to the next.
gen-pass-width = Width of ways through
gen-pass-width-help = How wide the ways between neighbours are.
gen-middle = Middle of the map
gen-middle-help = What lies in the middle of the map. The hill holds gold, weapons and full mountains; around it lies a swamp with one pass for each player.
gen-middle-nothing = Nothing special
gen-middle-mountain = A mountain with all ores
gen-middle-gold = A mountain full of gold
gen-middle-lake = A lake
gen-middle-treasure = A treasure
gen-middle-hill = A hill to fight for

# Mountains

gen-mountains = Amount of mountains
gen-mountains-help = How many mountains there are; 50 is usual for the shape of the land.
gen-mountain-size = Size of mountains
gen-mountain-size-help = From many small mountains to a few large ones.
gen-ridges = Mountain chains
gen-ridges-help = From round mountains to long chains.
gen-mountain-height = Height of mountains
gen-mountain-height-help = How high the mountains are.
gen-hills = Hills
gen-hills-help = How hilly the open country is.
gen-start-flat = Flat land at the start
gen-start-flat-help = How flat the land around the starts is.
gen-snow = Snow on mountains
gen-snow-help = How much snow lies on the mountains.

# Ground

gen-desert = Deserts
gen-desert-help = How much desert there is.
gen-swamp = Swamps
gen-swamp-help = How much swamp there is.
gen-mud = Mud
gen-mud-help = How much mud there is.
gen-dry-grass = Dry grass
gen-dry-grass-help = How much of the grass is dry.
gen-dark = Dark Tribe's land
gen-dark-help = How much land of the Dark Tribe there is, far away from the starts.
gen-lava = Lava
gen-lava-help = How much lava there is in the mountains.
gen-variety = Variety of meadows
gen-variety-help = How much the meadows change from place to place.

# Nature

gen-forest = Number of trees
gen-forest-help = How many trees there are.
gen-forest-clump = Dense forests
gen-forest-clump-help = From single trees to dense forests.
gen-trees = Kinds of trees
gen-trees-help = Which trees grow on the map.
gen-trees-auto = As the landscape says
gen-trees-mixed = All kinds
gen-trees-broad = Broad-leaved trees
gen-trees-firs = Firs
gen-trees-palms = Palms
gen-stone = Stone
gen-stone-help = How much stone there is to cut.
gen-fish = Fish
gen-fish-help = How much fish there is in the water.
gen-animals = Wild animals
gen-animals-help = How much game there is for the hunters.
gen-decoration = Bushes and flowers
gen-decoration-help = How many bushes, flowers, small stones and the like there are.

# Ores

gen-coal = Coal
gen-coal-help = The share of coal, compared with the other ores.
gen-iron = Iron
gen-iron-help = The share of iron, compared with the other ores.
gen-gold = Gold
gen-gold-help = The share of gold, compared with the other ores.
gen-granite = Granite
gen-granite-help = The share of granite, compared with the ores.
gen-sulfur = Sulphur
gen-sulfur-help = The share of sulphur, compared with the other ores.
gen-gems = Gems
gen-gems-help = The share of gems, compared with the ores.
gen-ore-cover = Ore in the mountains
gen-ore-cover-help = How much of the mountains holds ore, in percent.
gen-richness = Rich deposits
gen-richness-help = How much ore lies at one place.
gen-vein-size = Size of veins
gen-vein-size-help = From many small veins to a few large ones.
gen-near-start = Riches near the start
gen-near-start-help = From riches in the contested middle to riches near the starts.

# Extras

gen-start-kit = All needs at the start
gen-start-kit-help = Gives every start a mountain, a forest, stones and water nearby.
gen-harbours = Places for harbours
gen-harbours-help = How many harbours every start at the sea has room for.
gen-treasures = Treasures
gen-treasures-help = How many piles of goods can be found, on small islands first.

# Fairness

gen-balance = Unfair starts
gen-balance-help = What is done about unfair starts.
gen-balance-off = Nothing
gen-balance-report = Only count
gen-balance-repair = Make starts equal
gen-fairness = Allowed difference
gen-fairness-help = The largest difference between two starts that is left, in percent.

# Presets

gen-preset-west-east = West against east
gen-preset-west-east-help = Two teams of four, mirrored: much land, much of everything.
gen-preset-balanced = Balanced
gen-preset-balanced-help = One continent for four, with all that is needed.
gen-preset-duel = Duel
gen-preset-duel-help = Two players on a small map that is exactly symmetric.
gen-preset-teams = Four teams of two
gen-preset-teams-help = Friends side by side, mountains between the teams.
gen-preset-two-teams = Two teams, one river
gen-preset-two-teams-help = Two sides, with a wide river and three crossings between them.
gen-preset-peaceful = Peaceful building
gen-preset-peaceful-help = A large, friendly land with much of everything.
gen-preset-scarce = Scarce
gen-preset-scarce-help = Little wood, stone and ore: every tree counts.
gen-preset-sea-trade = Sea trade
gen-preset-sea-trade-help = An island for everybody, more islands to take, harbours everywhere.
gen-preset-gold-rush = Gold rush
gen-preset-gold-rush-help = A mountain full of gold in the middle, hardly any elsewhere.
gen-preset-king-of-the-hill = King of the Hill
gen-preset-king-of-the-hill-help = Gold, weapons and full mountains on a hill in the middle, with one pass for each player.
gen-preset-twelve = Twelve players
gen-preset-twelve-help = A huge continent for a long evening.
gen-preset-valleys = Mountain valleys
gen-preset-valleys-help = Narrow valleys, rich mountains, much snow.
gen-preset-shared-islands = Island neighbours
gen-preset-shared-islands-help = Two share an island; the others are overseas.
gen-preset-fjords = Fjords
gen-preset-fjords-help = Deep inlets, firs and fish.
gen-preset-lake-land = Land of lakes
gen-preset-lake-land-help = No sea far and wide, but a lake behind every wood.
gen-preset-desert = Desert
gen-preset-desert-help = Sand, palms and a few green places.
gen-preset-fortress = Behind the mountains
gen-preset-fortress-help = Mountains without a way through: nobody meets early.
gen-preset-original = Like the original
gen-preset-original-help = Like the maps that came with the game.

# Sketches

gen-sketch-no-land = There is no land for anybody. Draw some.
gen-sketch-too-few = There is room for { $room } of { $players } players. Draw more land, or choose fewer players.
gen-sketch-in-water = Player { $n } begins in the water and gets a place on land.
gen-sketch-narrow = Player { $n } has little room: more land would help.
gen-sketch-too-close = Players { $a } and { $b } begin very close to each other.
