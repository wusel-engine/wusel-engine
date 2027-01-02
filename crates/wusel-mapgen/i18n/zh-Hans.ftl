# Texts of the map generator: its settings, their choices and its presets.
# `gen-<id>` with - for _, `gen-<id>-help`, `gen-<id>-<choice>`. Names stay short
# (tests/texts.rs). Every language has the same keys on the same lines.

# Map

gen-size = 地图大小
gen-size-help = 从左到右的格点数，从上到下通常也一样多。
gen-height = 地图高度
gen-height-help = 从上到下的行数；设为 0 时高度与宽度相同。
gen-style = 陆地形状
gen-style-help = 从上方看陆地的样子。
gen-style-continent = 海中的一块大陆
gen-style-islands = 每名玩家一座岛
gen-style-shared-islands = 两人或一队共用一座岛
gen-style-lakes = 有湖泊的陆地
gen-style-rivers = 被宽阔河流分割的陆地
gen-style-inland-sea = 环绕内海的陆地
gen-style-pangaea = 一大片陆地和绵长山脉
gen-style-valleys = 群山之间的山谷
gen-style-archipelago = 许多大小不一的岛屿
gen-style-fjords = 有深长海湾的陆地
gen-style-plateau = 高低不同的高原
gen-style-original = 像游戏自带的地图
gen-style-world = 游戏自带的数字世界
gen-world-size = 世界大小
gen-world-size-help = 1 很小，适合快速对局；3 是《工人物语》一代所有任务的大小；8 最大。种子也可以是你知道的某个世界的 16 位数字（1 到 8）。
gen-theme = 地貌
gen-theme-help = 地图的气候，以及上面生长什么。
gen-theme-summer = 夏季
gen-theme-desert = 沙漠
gen-theme-greenland = 绿地
gen-theme-wasteland = 荒原
gen-theme-winter = 冬季世界
gen-theme-temperate = 温带
gen-theme-north = 寒冷北方：雪和冷杉
gen-theme-south = 炎热南方：沙漠和棕榈
gen-theme-wet = 潮湿：沼泽和河流
gen-border = 地图边缘
gen-border-help = 地图边缘是什么。
gen-border-open = 无：地图首尾相连
gen-border-sea = 海洋
gen-border-mountains = 无人能越过的山脉
gen-edge = 边缘海域
gen-edge-help = 环绕地图的海有多宽。

# Players

gen-players = 玩家
gen-players-help = 这张地图能供多少人玩。
gen-teams = 队伍
gen-teams-help = 有多少支队伍；设为 0 时各自为战。
gen-team-layout = 队伍起点
gen-team-layout-help = 同队玩家从哪里开始。
gen-team-layout-together = 相邻
gen-team-layout-opposite = 相距很远
gen-team-layout-mixed = 随机
gen-team-layout-west-east = 东西对抗
gen-layout = 玩家起点
gen-layout-help = 起点在地图上如何分布。
gen-layout-spread = 分散在地图各处
gen-layout-ring = 围成一圈
gen-layout-line = 排成一行
gen-layout-free = 随机
gen-distance = 起点间距
gen-distance-help = 玩家起点相距多远，以最大可能距离的百分比表示。
gen-start-area = 起点空地
gen-start-area-help = 每个起点周围有多少步空地。
gen-symmetry = 对称
gen-symmetry-help = 让地图的各部分完全相同。
gen-symmetry-none = 无
gen-symmetry-auto = 按玩家数量
gen-symmetry-copies = 起点环境相同
gen-symmetry-diagonal = 一条对角线
gen-symmetry-antidiagonal = 另一条对角线
gen-symmetry-both-diagonals = 两条对角线
gen-symmetry-half-turn = 旋转半圈
gen-symmetry-left-right = 左右镜像
gen-symmetry-up-down = 上下镜像
gen-symmetry-four-mirrors = 两个方向
gen-symmetry-repeat-across = 左右重复
gen-symmetry-repeat-down = 上下重复
gen-symmetry-repeat-both = 四个相同部分
gen-symmetry-eight = 八个部分
gen-symmetry-third-turns = 旋转三分之一圈
gen-symmetry-sixth-turns = 旋转六分之一圈
gen-tiles-across = 横向份数
gen-tiles-across-help = 完成的土地从左到右在地图上出现几次。每一份都完全相同，各有自己的玩家；若土地有边缘，则以陆桥或海洋相连。
gen-tiles-down = 纵向份数
gen-tiles-down-help = 完成的土地从上到下在地图上出现几次。
gen-tiles-mirrored = 隔份镜像
gen-tiles-mirrored-help = 每隔一份是镜像，这样相同的一侧彼此相接。
gen-start-goods = 初始货物
gen-start-goods-help = 大家开局时有哪些货物和居民。
gen-start-goods-default = 默认
gen-start-goods-minimal = 极少
gen-start-goods-minimal-plus = 极少+
gen-start-goods-few = 少
gen-start-goods-medium = 中
gen-start-goods-many = 多

# Land

gen-water = 水域面积
gen-water-help = 地图上有多少水；50 是该陆地形状的常见值。
gen-coast = 曲折海岸
gen-coast-help = 从平滑的海岸到非常曲折的海岸。
gen-scale = 海湾和湖泊大小
gen-scale-help = 海湾、湖泊和其他地形有多大。
gen-islands = 小岛
gen-islands-help = 没有人在上面开局的小岛有多少。
gen-island-size = 小岛大小
gen-island-size-help = 小岛有多大。
gen-lakes = 湖泊
gen-lakes-help = 陆地上有多少湖泊。
gen-rivers = 河流
gen-rivers-help = 有多少条河流。
gen-fords = 浅滩
gen-fords-help = 河流有多少地方可以渡过。
gen-connected = 陆路相连
gen-connected-help = 哪些起点由陆路相连。
gen-connected-auto = 由陆地形状决定
gen-connected-yes = 所有起点陆路相连
gen-connected-teams = 只有同队陆路相连
gen-connected-no = 所有起点之间都隔着水
gen-frontier = 邻居之间
gen-frontier-help = 两个邻居之间是什么。
gen-frontier-open = 什么也没有
gen-frontier-mountains = 山脉
gen-frontier-water = 水
gen-passes = 通道
gen-passes-help = 两个邻居之间有多少条通道。
gen-pass-width = 通道宽度
gen-pass-width-help = 邻居之间的通道有多宽。
gen-middle = 地图中央
gen-middle-help = 地图中央是什么。山丘上有黄金、武器和储量丰富的矿山；四周是沼泽，每位玩家有一条通道。
gen-middle-nothing = 没有特别之处
gen-middle-mountain = 蕴藏各种矿石的山
gen-middle-gold = 满是黄金的山
gen-middle-lake = 湖泊
gen-middle-treasure = 宝藏
gen-middle-hill = 兵家必争的山丘

# Mountains

gen-mountains = 山脉数量
gen-mountains-help = 有多少山脉；50 是该陆地形状的常见值。
gen-mountain-size = 山脉大小
gen-mountain-size-help = 从许多小山到几座大山。
gen-ridges = 连绵山脉
gen-ridges-help = 从圆形的山到绵长的山脉。
gen-mountain-height = 山脉高度
gen-mountain-height-help = 山有多高。
gen-hills = 丘陵
gen-hills-help = 开阔地带有多少起伏。
gen-start-flat = 起点平地
gen-start-flat-help = 起点周围的土地有多平坦。
gen-snow = 山上积雪
gen-snow-help = 山上有多少雪。

# Ground

gen-desert = 沙漠
gen-desert-help = 有多少沙漠。
gen-swamp = 沼泽
gen-swamp-help = 有多少沼泽。
gen-mud = 泥地
gen-mud-help = 有多少泥地。
gen-dry-grass = 干草地
gen-dry-grass-help = 有多少草地是干枯的。
gen-dark = 黑暗土地
gen-dark-help = 远离起点的地方有多少黑暗部族的土地。
gen-lava = 熔岩
gen-lava-help = 山中有多少熔岩。
gen-variety = 草地变化
gen-variety-help = 各处草地的差别有多大。

# Nature

gen-forest = 树木数量
gen-forest-help = 有多少树木。
gen-forest-clump = 茂密森林
gen-forest-clump-help = 从零散的树木到茂密的森林。
gen-trees = 树木种类
gen-trees-help = 地图上生长哪些树。
gen-trees-auto = 由地貌决定
gen-trees-mixed = 各种都有
gen-trees-broad = 阔叶树
gen-trees-firs = 冷杉
gen-trees-palms = 棕榈
gen-stone = 石头
gen-stone-help = 有多少石头可以开采。
gen-fish = 鱼
gen-fish-help = 水中有多少鱼。
gen-animals = 野生动物
gen-animals-help = 有多少猎物供猎人捕猎。
gen-decoration = 灌木和花
gen-decoration-help = 有多少灌木、花、小石头之类的东西。

# Ores

gen-coal = 煤
gen-coal-help = 与其他矿石相比，煤所占的份额。
gen-iron = 铁
gen-iron-help = 与其他矿石相比，铁所占的份额。
gen-gold = 黄金
gen-gold-help = 与其他矿石相比，黄金所占的份额。
gen-granite = 花岗岩
gen-granite-help = 与矿石相比，花岗岩所占的份额。
gen-sulfur = 硫磺
gen-sulfur-help = 与其他矿石相比，硫磺所占的份额。
gen-gems = 宝石
gen-gems-help = 与矿石相比，宝石所占的份额。
gen-ore-cover = 山中矿石
gen-ore-cover-help = 山中有矿石的部分占百分之几。
gen-richness = 矿藏丰富度
gen-richness-help = 一处有多少矿石。
gen-vein-size = 矿脉大小
gen-vein-size-help = 从许多小矿脉到几条大矿脉。
gen-near-start = 起点附近的财富
gen-near-start-help = 从财富集中在争夺激烈的中央，到财富靠近起点。

# Extras

gen-start-kit = 起点必需品
gen-start-kit-help = 每个起点附近都有山、森林、石头和水。
gen-harbours = 港口位置
gen-harbours-help = 每个海边起点能建多少座港口。
gen-treasures = 宝藏
gen-treasures-help = 能找到多少堆货物，优先放在小岛上。

# Fairness

gen-balance = 不公平的起点
gen-balance-help = 如何处理不公平的起点。
gen-balance-off = 不处理
gen-balance-report = 只统计
gen-balance-repair = 让起点均等
gen-fairness = 允许的差距
gen-fairness-help = 两个起点之间最多留下多大差距，以百分比表示。

# Presets

gen-preset-west-east = 东西对抗
gen-preset-west-east-help = 两队各四人，左右镜像：土地广阔，资源丰富。
gen-preset-balanced = 均衡
gen-preset-balanced-help = 供四人玩的一块大陆，应有尽有。
gen-preset-duel = 对决
gen-preset-duel-help = 两名玩家，一张完全对称的小地图。
gen-preset-teams = 四支双人队
gen-preset-teams-help = 好友相邻，队伍之间隔着山脉。
gen-preset-two-teams = 两队一河
gen-preset-two-teams-help = 双方之间隔着一条宽阔的河和三处渡口。
gen-preset-peaceful = 和平建设
gen-preset-peaceful-help = 一片广阔宜人的土地，样样充足。
gen-preset-scarce = 资源匮乏
gen-preset-scarce-help = 木材、石头和矿石都很少：每棵树都珍贵。
gen-preset-sea-trade = 海上贸易
gen-preset-sea-trade-help = 每人一座岛，还有更多岛屿可占，处处有港口。
gen-preset-gold-rush = 淘金热
gen-preset-gold-rush-help = 中央有一座满是黄金的山，别处几乎没有。
gen-preset-king-of-the-hill = 山丘之王
gen-preset-king-of-the-hill-help = 中央的山丘上有黄金、武器和储量丰富的矿山，每位玩家有一条通道。
gen-preset-twelve = 十二名玩家
gen-preset-twelve-help = 适合漫长夜晚的巨大大陆。
gen-preset-valleys = 高山峡谷
gen-preset-valleys-help = 狭窄的山谷、富饶的山脉、大量的积雪。
gen-preset-shared-islands = 同岛邻居
gen-preset-shared-islands-help = 两人共用一座岛，其他人在海的另一边。
gen-preset-fjords = 峡湾
gen-preset-fjords-help = 深长的海湾、冷杉和鱼。
gen-preset-lake-land = 湖泊之乡
gen-preset-lake-land-help = 四处不见海，但每片树林后都有湖。
gen-preset-desert = 沙漠
gen-preset-desert-help = 沙子、棕榈和几处绿地。
gen-preset-fortress = 群山背后
gen-preset-fortress-help = 没有通道的山脉：谁都不会早早相遇。
gen-preset-original = 如同原版
gen-preset-original-help = 和游戏自带的地图一样。

# 草图

gen-sketch-no-land = 没有可用的陆地，请画一些。
gen-sketch-too-few = { $players } 位玩家中只有 { $room } 位有位置。请多画些陆地或减少玩家。
gen-sketch-in-water = 玩家 { $n } 的起点在水中，将移到陆地上。
gen-sketch-narrow = 玩家 { $n } 的空间太小，最好多些陆地。
gen-sketch-too-close = 玩家 { $a } 和 { $b } 的起点太近。
