# Wusel Engine 界面文字（zh-Hans，简体中文目录）。所有文件的键必须相同（tr.rs 测试）。
# 游戏自身的文字来自玩家的安装目录，这里只是我们自己的文字。

## 主菜单

menu-back = 返回
menu-start = 开始
menu-host-game = 创建游戏
menu-friends = 好友
menu-replays = 回放
menu-choose-map = 选择地图
menu-choose-map-host = 选择要创建的地图
menu-loading = 加载中…
maps-mod = 模组 { $title }：{ $name }
maps-random = 随机地图，{ $players } 名玩家，{ $size }x{ $size }（{ $key }）
maps-resume = 继续存档：{ $name }

## 多人游戏：加入界面与创建

mp-join-help = 选择一个开放的游戏，输入房间码，创建游戏或进行排位
mp-join-help-vanilla = 选择一个开放的游戏，输入房间码或创建游戏
mp-open-games = 开放的游戏
mp-unreachable = 无法连接游戏服务
mp-looking = 正在寻找游戏…
mp-no-games = 目前没有开放的游戏，请自己创建一个
mp-room-friends = 仅限好友
mp-room-mods = 模组
mp-room-version = 版本 { $version }
mp-room-code = 房间码：
mp-join = 加入
mp-joining = 正在加入游戏…
mp-joined = 已加入，等待主机开始
mp-pick-game = 从列表中选择游戏，或输入6位代码
mp-other-version = 该游戏运行 Wusel Engine { $version }（你的版本是 { $mine }）
mp-host-public = 创建：公开
mp-host-friends = 创建：好友
mp-host-private = 创建：私人
mp-host-public-help = 创建的游戏会出现在列表中，任何人都可加入
mp-host-friends-help = 创建的游戏只对你的好友列出，他们无需代码即可加入
mp-host-private-help = 创建的游戏为私人游戏，玩家凭代码加入
mp-wait-public = 等待玩家加入，游戏已在公开列表中
mp-wait-friends = 等待玩家加入，你的好友能在列表中看到该游戏
mp-wait-code = 等待玩家加入，请把房间码告诉他们
mp-connecting = 正在连接…
mp-could-not-start = 无法启动：{ $error }
mp-kicked = 已被踢出：{ $reason }
mp-ranked = 排位 1v1
mp-leave-queue = 离开队列
mp-ranked-looking = 排位 1v1：正在寻找对手…
mp-ranked-waiting = 排位 1v1：正在寻找对手…（队列中 { $count } 人）
mp-ranked-found = 排位 1v1：已找到对手，即将开始…
mp-ranked-leaving = 正在离开排位队列…
mp-leave = 离开
mp-start-game = 开始游戏

## 大厅

lobby-title-code = { $map }，房间码 { $code }
lobby-title-opening = { $map }，正在开启房间…
lobby-open = — 空位 —
lobby-open-host = — 空位 —（点击：电脑）
lobby-set-by-map = ，由地图指定
lobby-team = 队伍 { $team }
lobby-resources = 初始资源：{ $amount }
lobby-res-few = 少
lobby-res-medium = 中
lobby-res-many = 多
lobby-archon-on = 共享种族：开（点击）
lobby-archon-off = 共享种族：关（点击）
lobby-coop-campaign = 合作战役：共同指挥一个种族
lobby-difficulty = 难度：{ $level }
lobby-diff-easy = 简单
lobby-diff-hard = 困难
lobby-missing-files = { $name } 缺少 { $game } 的文件
split-off = 画面：一名玩家
split-n = 分屏：{ $n } 名玩家
split-shared = 分屏玩家：共同指挥一个种族
split-own = 分屏玩家：各自的种族

## 好友

friends-title = 好友
friends-help = 你的好友：加入他们的游戏，回应请求，按名字或好友码添加好友
friends-your-code = 你的好友码：{ $code }
friends-loading = 正在加载好友…
friends-none = 还没有好友，请在下方添加
friends-row-incoming = { $name } 想加你为好友
friends-row-outgoing = { $name }，请求已发送
friends-in-game = 游戏中：{ $map }（{ $players }/{ $max }）
friends-playing-game = 正在玩 Wusel Engine
friends-playing-other = 正在玩 { $game }
friends-online = 在线
friends-offline = 离线
friends-add-label = 添加好友（名字或好友码）：
friends-add = 添加好友
friends-accept = 接受
friends-decline = 拒绝
friends-withdraw = 撤回
friends-remove = 删除
friends-join = 加入游戏
friends-type-name = 请先输入名字或好友码
friends-working = 请稍候…

## 回放

replays-title = 回放
replays-help = 你最近的游戏。选择一个观看（双击也可以）
replays-none = 还没有回放：你玩的每局游戏都会被记录
replays-watch = 观看
replay-status = 回放 · { $map } · { $time } / { $length } · { $state }
replay-paused = 已暂停
replay-ended = 已结束
replay-back = -30 秒
replay-forward = +30 秒
replay-slower = 减速
replay-faster = 加速
replay-pause = 暂停
replay-play = 播放
replay-again = 重播

## 游戏中

chat-say = 说：{ $line }
game-paused = 已暂停，按 P 继续
game-saved = 游戏已保存：{ $name }
game-save-failed = 保存失败：{ $error }
game-load-network = 网络游戏中无法读取存档
game-load-failed = 读取失败：{ $error }
net-waiting-seats = 存档游戏：等待玩家（已回来 { $back }/{ $all }，代码 { $code }），按 P 立即开始
net-paused-by = 玩家 { $player } 暂停了游戏，按 P 继续
net-player = 玩家 { $player }
net-waiting-for = 等待 { $players }，{ $seconds } 秒后不再等待并继续
net-host-lost = 与主机的连接已断开，正在重新连接…
net-disconnected = 已断开：{ $reason }

## 缺少游戏数据

nodata-title = Wusel Engine：未找到游戏数据
nodata-body =
    Wusel Engine 使用你自己安装的文件来运行工人物语4
    （历史版或黄金版）。请把游戏文件夹复制到以下位置之一：
nodata-env = 环境变量 WUSEL_DATA 指定的文件夹
nodata-folders =
    （需要文件夹 Gfx、Map、Snd、GameData、Config、Txt、Script、Menu
    以及文件 S4_Main.exe）。
nodata-all-files =
    Android/data 以外的文件夹需要“所有文件访问权限”：
    点击以允许，然后回到这里。
nodata-tap-again = 点击重新查找。
nodata-tap-allow = 如有需要，点击允许“所有文件访问权限”，或重新查找。
nodata-exe-title = Wusel Engine：缺少 S4_Main.exe
nodata-exe-found = 已找到游戏数据，位于
nodata-exe-body =
    但你的安装中没有文件 S4_Main.exe。
    Wusel Engine 从中读取游戏文字和按钮的名称
    （不会运行它）。请从游戏文件夹复制（黄金版：Exe/S4_Main.exe）
    到该文件夹中。




## 单人菜单（spmenu.rs）

sp-player = 玩家
sp-ai-player = 电脑玩家
sp-ai-slot = （电脑）{ $name }
sp-default-game-name = 玩家的游戏
sp-cloud-save = { $title }（在线）
sp-no-slots = 这张地图没有玩家位置
sp-map-missing = 未找到 { $map }.map
sp-file-missing = 未找到 { $file }
sp-on = 开
sp-off = 关
sp-opt-language = 语言
sp-opt-autosave = 自动保存
sp-minutes = { $count } 分钟
sp-continue = 点击继续
sp-continue-next = 点击继续下一个任务



## 游戏结束（game_flow.rs）

flow-tutorial = 教程 { $n }
flow-stat-time = 游戏时间
flow-stat-buildings = 建筑
flow-stat-settlers = 居民
flow-stat-soldiers = 士兵
flow-stat-kills = 击败的敌方单位

## 游戏内面板（ui/）

ui-back = 返回
ui-save-default-name = 游戏 { $time }
ui-autosave-off = 自动保存：关
ui-autosave-every = 自动保存：每 { $count } 分钟
ui-health = 生命：{ $percent } %
ui-shots-mana = 射击（魔力）：{ $count }
ui-ammo = 弹药：{ $count ->
    [one] 1 发
   *[other] { $count } 发
}
ui-ammo-pickup-on = { $caption }：开
ui-ammo-pickup-off = { $caption }：关
ui-request-ammo = 请求弹药
ui-foundation-cart = 地基车
ui-manakopter = 魔力飞行器
ui-kopter-flying = 飞行中
ui-kopter-landed = 已降落
ui-kopter-hovering = 悬停中
ui-kopter-passengers = 乘客：{ $count }/{ $max }
ui-kopter-state = 状态：{ $state }
ui-kopter-fly = 右键：飞往该处
ui-shaman-mana = 魔力：{ $mana }（{ $count } × { $pool }）
ui-cast-enslave = 奴役
ui-cast-rot = 作物腐烂
ui-cast-teleport = 传送货物
ui-spec-saboteur = 破坏者
ui-spec-pioneer = 开拓者
ui-spec-thief = 盗贼
ui-spec-geologist = 地质学家
ui-spec-gardener = 园丁
ui-spec-dark-gardener = 黑暗园丁
ui-spec-specialist = 专家
ui-spec-on-the-way = 在途中
ui-spec-working = 工作中
ui-spec-carrying = 正把 { $good } 运回
ui-spec-unloading = 正在卸货
ui-spec-idle = 空闲
ui-spec-line = { $name }：{ $state }
ui-spec-line-disguised = { $name }：{ $state }（已伪装）
ui-no-vehicle = 没有在建的载具
ui-export = { $good }（出口）
ui-trade-click-dest = 在地图上点击目的地
ui-trade-no-dest = 无目的地
ui-trade-none = 无
ui-trade-pick = 在地图上选择
ui-dark-swordsmen = 剑士
ui-dark-bowmen = 弓箭手
ui-dark-shamans = 萨满
ui-dark-gardeners = 园丁
ui-dark-farmers = 农夫

# replay viewer: views, playing on; spectators; achievements
replay-view = 视角
replay-view-all = 全图
replay-play-on = 从此继续
resume-title = 从这里继续：谁来控制哪个聚落？
resume-me = 你
resume-ai = 电脑
resume-open = 在线玩家（用房间码加入）
resume-idle = 无人
resume-start = 开始
resume-host = 在线主持
resume-cancel = 返回
watch-status = 观战 · { $map } · { $time } · { $view }
watch-ended = 游戏已结束
mp-watch = 观战
mp-watching = 正在以观众身份加入…
achievement-unlocked = 成就：{ $name }
mp-join-help-lan = 选择局域网中的游戏，输入主机地址（名称或 IP，可加 :端口），或创建游戏
mp-pick-game-lan = 从列表中选择游戏，或输入主机地址
mp-address = 主机地址：
lobby-title-address = { $map } — 其他玩家通过 { $address } 加入
mp-wait-address = 等待玩家 — 他们可在局域网中找到你的游戏，或通过你的地址加入
whatsnew-title = Wusel Engine { $version } 的新内容
whatsnew-version = 版本 { $version }：
whatsnew-more = … 更多内容见发布说明
whatsnew-no-notes = 小修复和改进。
whatsnew-ok = 确定
update-ready-title = 更新已就绪
update-ready = 版本 { $version } 已下载，将在下次启动游戏时安装，也可以现在安装。
update-restart = 立即重启
update-later = 稍后

## Engine settings and presets (options.rs, settings_ui.rs)
optcat-general = 常规
optcat-general-desc = 这台电脑的设置：语言、屏幕、声音、手柄、更新和崩溃报告。预设不会改变它们。
optcat-display = 显示
optcat-display-desc = 游戏窗口。
optcat-interface = 界面
optcat-interface-desc = 菜单和屏幕上的控件。
optcat-gameplay = 玩法
optcat-gameplay-desc = 对游戏规则的改动。在网络游戏中以主机的设置为准。
optcat-multiplayer = 多人游戏
optcat-multiplayer-desc = 一起玩：分屏、共享部族以及网络游戏中的战役任务。
optcat-advanced = 高级
optcat-advanced-desc = 用于测试和查找问题的工具。
opt-language = 语言
opt-language-desc = 菜单和游戏文本的语言。游戏本身的文本来自你的安装，因此安装中需要有该语言。
opt-fullscreen = 全屏
opt-fullscreen-desc = 以全屏或窗口方式游戏。
opt-fx-volume = 音效
opt-fx-volume-desc = 音效的音量。
opt-music-volume = 音乐
opt-music-volume-desc = 音乐的音量。
opt-controller = 游戏手柄
opt-controller-desc = Xbox、PlayStation 和 Steam Deck 手柄可当作鼠标使用：左摇杆移动指针，A 和 B 点击，肩键缩放。如果手柄造成干扰，请关闭此项。
opt-auto-updates = 自动更新
opt-auto-updates-desc = 启动时自动下载并安装新版本。关闭：由你手动更新。
opt-show-changelog = 更新后显示新内容
opt-show-changelog-desc = 更新后显示一次新版本中的变化。
opt-crash-reports = 崩溃报告
opt-crash-reports-desc = 游戏崩溃时发送一份简短报告，以便修复错误。不含任何个人数据：只有版本、操作系统、显卡、这些设置以及程序崩溃的位置。
opt-resizable-window = 可调整大小的窗口
opt-resizable-window-desc = 游戏时可以把窗口调整为任意大小。原版窗口保持启动时的大小。
opt-fullscreen-key = 全屏键
opt-fullscreen-key-desc = F11（或手柄的 Back 键）随时在全屏和窗口之间切换。
opt-hd-graphics = 高清画面
opt-hd-graphics-desc = 用安装目录中的高清图像包（Plugins/HDPatch）绘制人物、建筑和地面物体。选择“全部”时，放大画面还会使用其大尺寸图像。下一局游戏生效。
opt-hd-graphics-off = 关
opt-hd-graphics-small = 小图像
opt-hd-graphics-full = 全部
opt-hd-ground = 高清地面
opt-hd-ground-desc = 用安装目录中高清图像包的纹理绘制地面，精细度是原版的两倍。“与地图相同”保留地图的绿色和山脉；其他选项显示任务光盘地图较深的绿色，山上为熔岩或积雪。
opt-hd-ground-off = 原版
opt-hd-ground-map = 与地图相同
opt-hd-ground-lava = 深绿色与熔岩
opt-hd-ground-snow = 深绿色与积雪
opt-touch-buttons = 触摸按钮
opt-touch-buttons-desc = 在触摸屏上，游戏右上角有两个按钮：“1:1”重置缩放，“Scroll”/“Select”选择单指是移动地图还是拉出选择框。
opt-replays = 录像
opt-replays-desc = 录下你玩的每一局，并在主菜单中加入“录像”按钮以便重看（暂停、加速、减速、跳转）。保留最新的 40 个。
opt-repeat-build = 连续放置建筑
opt-repeat-build-desc = 放下一个工地后，建筑仍保持选中，可以立即放下一个。“按住 Shift”：仅在按住 Shift 时。右键或 Esc 结束放置。
opt-repeat-build-shift = 按住 Shift
opt-repeat-build-always = 始终
opt-map-search = 地图列表搜索
opt-map-search-desc = 在地图列表中输入地图名称的开头即可跳到该地图；方向键、Page Up/Down、Home 和 End 可在列表中移动。
opt-transport-plus = 运输+
opt-transport-plus-desc = 搬运工会接下每一个等待中的运输，而不是每种货物每秒只接一个。修复原版在大型定居点中的货物拥堵，尤其是煤。从你开始的下一局游戏起生效。
opt-settler-limit = 定居者上限
opt-settler-limit-desc = 一名玩家最多能有多少定居者，超过后住宅不再产生新的定居者。原版允许 2500 人（超过四名玩家时，所有人共 10000 人）。从你开始的下一局游戏起生效。
opt-settler-limit-original = 原版
opt-settler-limit-double = 两倍
opt-settler-limit-quadruple = 四倍
opt-big-selection = 大规模选择
opt-big-selection-desc = 命令可作用于最多 2500 个选中的单位，而不是 100 个。从你开始的下一局游戏起生效。
opt-game-speed = 游戏速度
opt-game-speed-desc = 在单人游戏中，用 + 和 − 改变游戏速度（1× 到 4×）。
game-speed = 速度 { $speed }×
opt-split-screen = 分屏
opt-split-screen-desc = 游戏设置中可选择 2 到 4 名玩家同屏，每人有自己的视野和手柄，可以各自一个部族，也可以共同操作一个部族。
opt-shared-tribes = 共享部族
opt-shared-tribes-desc = 你主持网络游戏时，大厅提供“共享部族”：多名玩家可以一起操作同一个部族。
opt-coop-campaign = 合作战役
opt-coop-campaign-desc = 你主持网络游戏时，地图列表中也有战役任务：所有玩家加入你的部族，对抗任务中的电脑玩家。
opt-frame-log = 帧时间日志
opt-frame-log-desc = 每 10 秒把帧率和帧时间写入日志，用于查找游戏卡顿的原因。下次启动时生效。
opt-frame-log-off = 关
opt-frame-log-auto = 手机和平板
opt-frame-log-on = 开
opt-hd-memory = 高清画面的显存
opt-hd-memory-desc = 高清画面最多可以使用多少显存。用满后会移除一段时间没有出现的图像。下一局游戏生效。
opt-hd-memory-auto = 自动
opt-hd-memory-128 = 128 MB
opt-hd-memory-256 = 256 MB
opt-hd-memory-512 = 512 MB
opt-hd-memory-1024 = 1 GB
opt-debug-build-key = 测试建造键
opt-debug-build-key-desc = 游戏中按 B 选择下一种建筑，在地图上点击即放置其工地。这是测试工具，原版游戏中没有。
opt-scope-rule-tag = （共享）
opt-scope-rule = 所有玩家相同：在网络游戏中，主机的设置适用于所有人，游戏结束前无法更改。
opt-scope-local = 仅对你有效：在网络游戏中，每位玩家保留自己的设置。
preset-vanilla = Vanilla
preset-vanilla-desc = 引擎尽可能接近原版游戏。原版做不到的功能一律不开启。
preset-vanilla-plus = Vanilla+
preset-vanilla-plus-desc = 感觉和原版一样，但带有明显的改进和修复：可自由调整大小的窗口、全屏键、触摸按钮、解决货物拥堵的运输+、按住 Shift 连续放置建筑、地图列表搜索以及单人游戏中的游戏速度。
preset-recommended = 推荐
preset-recommended-desc = 比 Vanilla+ 更进一步：录像、大规模选择、分屏、共享部族和合作战役。不会改变游戏本身的玩法。
preset-custom-desc = 你自己的预设，基于 { $base }。在下方修改选项；每次修改都会立即保存。
preset-copy-name = { $name }（副本）
settings-title = 引擎设置
settings-open = 引擎设置…
settings-preset = 预设
settings-preset-launcher = { $name }（由启动器设定）
settings-copy = 复制
settings-rename = 重命名
settings-delete = 删除
settings-delete-really = 确定删除？
settings-ok = 确定
settings-cancel = 取消
settings-search = 搜索
settings-search-hint = 输入文字以搜索设置
settings-general-note = 不属于预设：这些设置对所有预设都有效。
settings-no-hits = 没有符合搜索的设置。
settings-keys = 点击或 Enter：更改 · 右键或 ←：返回上一项 · Esc：离开
settings-forced-vanilla = 启动器以原版游戏方式启动：使用 Vanilla 预设，此处无法更改。
settings-host-rules = 本局网络游戏使用主机对此选项的设置。
settings-save-failed = 无法保存预设：{ $error }
settings-copied = 你的副本“{ $name }”现在是当前预设。
settings-preset-chosen = 预设：{ $name }
settings-builtin-fixed = 内置预设不能重命名或删除：请先复制一个。
settings-delete-confirm = 再按一次“删除”即可删除“{ $name }”。
settings-deleted = 已删除“{ $name }”；当前为 { $base }。
first-title = 欢迎
first-intro = 开始游戏前：游戏可以通过互联网做哪些事。全部默认开启；关闭你不需要的。
first-auto-updates = 有新版本时，游戏会自动下载并安装，让你始终拥有最新的修复。
first-show-changelog = 更新后，游戏会显示一份简短的新内容列表。
first-crash-reports = 游戏崩溃时会发送一份简短报告，以便修复错误。不含个人数据：只有游戏版本、你的系统、显卡、设置以及崩溃的位置。
first-continue = 继续
first-later = 你可以随时在“选项 → 引擎设置”中更改。
ai-computer = 电脑
ai-with-level = {$name} ({$level})
ai-level-easy = 简单
ai-level-normal = 普通
ai-level-hard = 困难
ai-cheats = 作弊
tribe-romans = 罗马人
tribe-vikings = 维京人
tribe-mayans = 玛雅人
tribe-dark = 黑暗部族
tribe-trojans = 特洛伊人
