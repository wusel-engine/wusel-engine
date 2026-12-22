# Текст интерфейса Wusel Engine (ru): русский каталог. Ключи те же, что в каждом файле (тесты tr.rs).
# Тексты самой игры берутся из установки игрока; здесь только наши собственные слова.

## Main menu

menu-back = Назад
menu-start = Старт
menu-host-game = Создать игру
menu-friends = Друзья
menu-replays = Записи
menu-choose-map = Выбери карту
menu-choose-map-host = Выбери карту для игры
menu-loading = Загрузка…
maps-mod = Мод { $title }: { $name }
maps-random = Случайная карта, игроков: { $players }, { $size }x{ $size } ({ $key })
maps-resume = Продолжить сохранённую игру: { $name }

## Multiplayer: join screen and hosting

mp-join-help = Выбери открытую игру, введи код комнаты, создай свою или играй рейтинговую
mp-join-help-vanilla = Выбери открытую игру, введи код комнаты или создай свою
mp-open-games = Открытые игры
mp-unreachable = Игровой сервис недоступен
mp-looking = Поиск игр…
mp-no-games = Сейчас нет открытых игр — создай свою
mp-room-friends = только друзья
mp-room-mods = моды
mp-room-version = версия { $version }
mp-room-code = Код комнаты:
mp-join = Войти
mp-joining = Вход в игру…
mp-joined = Ты в игре — ждём старта от хозяина
mp-pick-game = Выбери игру из списка или введи код из 6 символов
mp-other-version = В этой игре Wusel Engine { $version } (у тебя { $mine })
mp-host-public = Игра: открытая
mp-host-friends = Игра: друзья
mp-host-private = Игра: закрытая
mp-host-public-help = Игра видна в списке: войти может любой
mp-host-friends-help = Игра видна в списке только твоим друзьям: они входят без кода
mp-host-private-help = Игра закрытая: игроки входят по коду
mp-wait-public = Ждём игроков — игра в открытом списке
mp-wait-friends = Ждём игроков — друзья видят игру в своём списке
mp-wait-code = Ждём игроков — сообщи им код комнаты
mp-connecting = Подключение…
mp-could-not-start = Не удалось начать: { $error }
mp-kicked = Исключён: { $reason }
mp-ranked = Рейтинг 1 на 1
mp-leave-queue = Выйти из очереди
mp-ranked-looking = Рейтинг 1 на 1: ищем соперника…
mp-ranked-waiting = Рейтинг 1 на 1: ищем соперника… (в очереди: { $count })
mp-ranked-found = Рейтинг 1 на 1: соперник найден, начинаем…
mp-ranked-leaving = Выход из рейтинговой очереди…
mp-leave = Выйти
mp-start-game = Начать игру

## Lobby

lobby-title-code = { $map } — код комнаты { $code }
lobby-title-opening = { $map } — открываем комнату…
lobby-open = — свободно —
lobby-open-host = — свободно — (щелчок: компьютер)
lobby-set-by-map = , задано картой
lobby-team = Команда { $team }
lobby-resources = Начальные ресурсы: { $amount }
lobby-res-few = мало
lobby-res-medium = средне
lobby-res-many = много
lobby-archon-on = Общие народы: вкл. (щелчок)
lobby-archon-off = Общие народы: выкл. (щелчок)
lobby-coop-campaign = Кооп-кампания: один народ вместе
lobby-difficulty = Сложность: { $level }
lobby-diff-easy = легко
lobby-diff-hard = сложно
lobby-missing-files = У { $name } нет файлов { $game }
split-off = Экран: один игрок
split-n = Разделённый экран: { $n } игрока
split-shared = Игроки: один народ вместе
split-own = Игроки: свои народы

## Friends

friends-title = Друзья
friends-help = Твои друзья: заходи в их игры, отвечай на запросы, добавляй друзей по имени или коду друга
friends-your-code = Твой код друга: { $code }
friends-loading = Загрузка списка друзей…
friends-none = Друзей пока нет — добавь кого-нибудь ниже
friends-row-incoming = { $name } хочет дружить
friends-row-outgoing = { $name } — запрос отправлен
friends-in-game = в игре: { $map } ({ $players }/{ $max })
friends-playing-game = играет в Wusel Engine
friends-playing-other = играет в { $game }
friends-online = в сети
friends-offline = не в сети
friends-add-label = Добавить друга (имя или код друга):
friends-add = Добавить
friends-accept = Принять
friends-decline = Отклонить
friends-withdraw = Отозвать
friends-remove = Удалить
friends-join = В игру
friends-type-name = Сначала введи имя или код друга
friends-working = Минутку…

## Replays

replays-title = Записи
replays-help = Твои последние игры. Выбери одну и смотри (двойной щелчок тоже работает)
replays-none = Записей пока нет: каждая твоя игра записывается
replays-watch = Смотреть
replay-status = Запись · { $map } · { $time } / { $length } · { $state }
replay-paused = пауза
replay-ended = конец
replay-back = −30 с
replay-forward = +30 с
replay-slower = Медленнее
replay-faster = Быстрее
replay-pause = Пауза
replay-play = Играть
replay-again = Заново

## In game

chat-say = Сказать: { $line }
game-paused = Пауза — P, чтобы продолжить
game-saved = Игра сохранена: { $name }
game-save-failed = Не удалось сохранить: { $error }
game-load-network = В сетевой игре загрузка невозможна
game-load-failed = Не удалось загрузить: { $error }
net-waiting-seats = Сохранённая игра: ждём игроков (вернулись { $back } из { $all }, код { $code }) — P, чтобы начать сейчас
net-paused-by = Игрок { $player } поставил игру на паузу — P, чтобы продолжить
net-player = игрок { $player }
net-waiting-for = Ждём: { $players } — продолжим без них через { $seconds } с
net-host-lost = Связь с хозяином потеряна — переподключение…
net-disconnected = Отключено: { $reason }

## Game data missing

nodata-title = Wusel Engine: данные игры не найдены
nodata-body =
    Wusel Engine запускает The Settlers IV на файлах твоей собственной установки
    (History Edition или Gold Edition). Скопируй папку игры в одно из мест:
nodata-env = папка, указанная в переменной окружения WUSEL_DATA
nodata-folders =
    (нужны папки Gfx, Map, Snd, GameData, Config, Txt, Script и Menu
    и файл S4_Main.exe).
nodata-all-files =
    Папкам вне Android/data нужен «доступ ко всем файлам»:
    нажми, чтобы разрешить, и вернись сюда.
nodata-tap-again = Нажми, чтобы поискать снова.
nodata-tap-allow = Нажми, чтобы при необходимости разрешить «доступ ко всем файлам» или поискать снова.
nodata-exe-title = Wusel Engine: нет S4_Main.exe
nodata-exe-found = Данные игры найдены в
nodata-exe-body =
    но файла S4_Main.exe из твоей установки там нет.
    Wusel Engine берёт из него названия текстов и кнопок игры
    (он не запускается). Скопируй его из папки игры (Gold Edition: Exe/S4_Main.exe)
    в эту папку.




## Single-player menus (spmenu.rs)

sp-player = Игрок
sp-ai-player = Игрок ИИ
sp-ai-slot = (ИИ) { $name }
sp-default-game-name = Игра игрока
sp-cloud-save = { $title } (онлайн)
sp-no-slots = На этой карте нет мест для игроков
sp-map-missing = { $map }.map не найден
sp-file-missing = { $file } не найден
sp-on = Вкл
sp-off = Выкл
sp-opt-language = Язык
sp-opt-autosave = Автосохранение
sp-minutes = { $count } мин
sp-continue = Щёлкни, чтобы продолжить
sp-continue-next = Щёлкни, чтобы перейти к следующей миссии



## Game end (game_flow.rs)

flow-tutorial = Обучение { $n }
flow-stat-time = Время игры
flow-stat-buildings = Здания
flow-stat-settlers = Поселенцы
flow-stat-soldiers = Солдаты
flow-stat-kills = Побеждено врагов

## In-game panels (ui/)

ui-back = Назад
ui-save-default-name = Игра { $time }
ui-autosave-off = Автосохранение: выкл
ui-autosave-every = Автосохранение: каждые { $count } мин
ui-health = Здоровье: { $percent } %
ui-shots-mana = Выстрелы (мана): { $count }
ui-ammo = Боеприпасы: { $count ->
    [one] { $count } выстрел
    [few] { $count } выстрела
    [many] { $count } выстрелов
   *[other] { $count } выстрела
}
ui-ammo-pickup-on = { $caption }: вкл
ui-ammo-pickup-off = { $caption }: выкл
ui-request-ammo = Запросить боеприпасы
ui-foundation-cart = Повозка с фундаментом
ui-manakopter = Манакоптер
ui-kopter-flying = летит
ui-kopter-landed = на земле
ui-kopter-hovering = парит
ui-kopter-passengers = Пассажиры: { $count }/{ $max }
ui-kopter-state = Состояние: { $state }
ui-kopter-fly = Правый щелчок: лететь туда
ui-shaman-mana = Мана: { $mana } ({ $count } × { $pool })
ui-cast-enslave = Порабощение
ui-cast-rot = Порча посевов
ui-cast-teleport = Телепорт товаров
ui-spec-saboteur = Диверсант
ui-spec-pioneer = Первопроходец
ui-spec-thief = Вор
ui-spec-geologist = Геолог
ui-spec-gardener = Садовник
ui-spec-dark-gardener = Тёмный садовник
ui-spec-specialist = Специалист
ui-spec-on-the-way = в пути
ui-spec-working = работает
ui-spec-carrying = несёт домой: { $good }
ui-spec-unloading = разгружает
ui-spec-idle = бездействует
ui-spec-line = { $name }: { $state }
ui-spec-line-disguised = { $name }: { $state } (замаскирован)
ui-no-vehicle = Транспорт не строится
ui-export = { $good } (вывоз)
ui-trade-click-dest = Щёлкни по цели на карте
ui-trade-no-dest = Нет цели
ui-trade-none = Нет
ui-trade-pick = Выбрать на карте
ui-dark-swordsmen = Мечники
ui-dark-bowmen = Лучники
ui-dark-shamans = Шаманы
ui-dark-gardeners = Садовники
ui-dark-farmers = Фермеры

# replay viewer: views, playing on; spectators; achievements
replay-view = Вид
replay-view-all = вся карта
replay-play-on = Играть дальше
resume-title = Играть отсюда: кто играет за какое поселение?
resume-me = вы
resume-ai = компьютер
resume-open = игрок онлайн (входит по коду)
resume-idle = никто
resume-start = Играть
resume-host = Создать онлайн-игру
resume-cancel = Назад
watch-status = Наблюдение · { $map } · { $time } · { $view }
watch-ended = игра окончена
mp-watch = Смотреть
mp-watching = Подключение зрителем…
achievement-unlocked = Достижение: { $name }
mp-join-help-lan = Выберите игру в своей сети, введите адрес хоста (имя или IP, можно с :портом) или создайте игру
mp-pick-game-lan = Выберите игру из списка или введите адрес хоста
mp-address = Адрес хоста:
lobby-title-address = { $map } — другие подключаются по адресу { $address }
mp-wait-address = Ожидание игроков — они найдут вашу игру в сети или подключатся по вашему адресу
whatsnew-title = Что нового в Wusel Engine { $version }
whatsnew-version = Версия { $version }:
whatsnew-more = … и другое в примечаниях к выпуску
whatsnew-no-notes = Небольшие исправления и улучшения.
whatsnew-ok = OK
update-ready-title = Обновление готово
update-ready = Версия { $version } загружена. Она установится при следующем запуске игры — или прямо сейчас.
update-restart = Перезапустить сейчас
update-later = Позже

## Engine settings and presets (options.rs, settings_ui.rs)
optcat-general = Общие
optcat-general-desc = Настройки этого компьютера: язык, экран, звук, геймпады, обновления и отчёты о сбоях. Профили их не меняют.
optcat-display = Экран
optcat-display-desc = Окно игры.
optcat-interface = Интерфейс
optcat-interface-desc = Меню и экранные элементы управления.
optcat-gameplay = Игровой процесс
optcat-gameplay-desc = Изменения правил игры. В сетевой игре действуют настройки хоста.
optcat-multiplayer = Мультиплеер
optcat-multiplayer-desc = Совместная игра: разделённый экран, общие племена и миссии кампании по сети.
optcat-advanced = Дополнительно
optcat-advanced-desc = Инструменты для тестирования и поиска проблем.
opt-language = Язык
opt-language-desc = Язык меню и текстов игры. Тексты самой игры берутся из вашей установки, поэтому в ней должен быть этот язык.
opt-fullscreen = Полный экран
opt-fullscreen-desc = Играть в полноэкранном режиме или в окне.
opt-fx-volume = Звуковые эффекты
opt-fx-volume-desc = Громкость звуковых эффектов.
opt-music-volume = Музыка
opt-music-volume-desc = Громкость музыки.
opt-controller = Геймпады
opt-controller-desc = Геймпады Xbox, PlayStation и Steam Deck работают как мышь: левый стик двигает указатель, A и B нажимают, бамперы меняют масштаб. Выключите, если геймпад мешает.
opt-auto-updates = Автоматические обновления
opt-auto-updates-desc = Самостоятельно загружать и устанавливать новые версии при запуске. Выключено: вы обновляете вручную.
opt-show-changelog = Что нового после обновления
opt-show-changelog-desc = После обновления один раз показать, что изменилось в новой версии.
opt-crash-reports = Отчёты о сбоях
opt-crash-reports-desc = Если игра аварийно завершится, отправляется короткий отчёт, чтобы ошибку можно было исправить. Никаких личных данных: только версия, операционная система, видеокарта, эти настройки и место в программе, где произошёл сбой.
opt-resizable-window = Изменяемое окно
opt-resizable-window-desc = Окну можно задать любой размер прямо во время игры. Оригинал сохраняет размер, с которым был запущен.
opt-fullscreen-key = Клавиша полного экрана
opt-fullscreen-key-desc = F11 (или кнопка Back на геймпаде) в любой момент переключает между полным экраном и окном.
opt-hd-graphics = HD-графика
opt-hd-graphics-desc = Рисует поселенцев, здания и объекты местности из набора HD-графики в вашей установке (Plugins/HDPatch). «Всё» при приближении использует и большие изображения. Действует со следующей игры.
opt-hd-graphics-off = Выкл
opt-hd-graphics-small = Малые изображения
opt-hd-graphics-full = Всё
opt-hd-ground = HD-земля
opt-hd-ground-desc = Рисует землю текстурами из набора HD-графики в вашей установке, вдвое более детальными, чем оригинальные. «Как на карте» сохраняет зелень и горы карты. Другие варианты показывают более тёмную зелень карт с диска миссий, с лавой или снегом на горах.
opt-hd-ground-off = Оригинал
opt-hd-ground-map = Как на карте
opt-hd-ground-lava = Тёмно-зелёная с лавой
opt-hd-ground-snow = Тёмно-зелёная со снегом
opt-touch-buttons = Сенсорные кнопки
opt-touch-buttons-desc = На сенсорных экранах две кнопки в правом верхнем углу игры: «1:1» сбрасывает масштаб, «Scroll»/«Select» выбирает, двигает ли один палец карту или рисует рамку выделения.
opt-replays = Повторы
opt-replays-desc = Записывать каждую игру и показывать в главном меню кнопку «Повторы», чтобы посмотреть их снова (пауза, быстрее, медленнее, переходы). Хранятся 40 последних.
opt-repeat-build = Повторная установка зданий
opt-repeat-build-desc = После установки стройплощадки здание остаётся выбранным, и можно сразу поставить следующее. «С Shift»: только пока нажат Shift. Правый щелчок или Esc завершает установку.
opt-repeat-build-shift = С Shift
opt-repeat-build-always = Всегда
opt-map-search = Поиск в списке карт
opt-map-search-desc = В списках карт наберите начало названия карты, чтобы перейти к ней; стрелки, Page Up/Down, Home и End листают список.
opt-transport-plus = Транспорт+
opt-transport-plus-desc = Носильщики берут каждую ожидающую перевозку, а не одну на товар в секунду. Устраняет заторы товаров оригинала, прежде всего угля, в больших поселениях. Действует со следующей начатой игры.
opt-settler-limit = Лимит поселенцев
opt-settler-limit-desc = Сколько поселенцев может быть у игрока, прежде чем жилые дома перестанут выпускать новых. Оригинал разрешает 2500 (при более чем четырёх игроках — 10000 на всех). Действует со следующей начатой игры.
opt-settler-limit-original = Оригинал
opt-settler-limit-double = Вдвое больше
opt-settler-limit-quadruple = Вчетверо больше
opt-big-selection = Большой выбор
opt-big-selection-desc = Приказы доходят до 2500 выбранных юнитов вместо 100. Действует со следующей начатой игры.
opt-game-speed = Скорость игры
opt-game-speed-desc = В одиночной игре + и − меняют скорость игры (от 1× до 4×).
game-speed = Скорость { $speed }×
opt-split-screen = Разделённый экран
opt-split-screen-desc = Настройка игры предлагает от 2 до 4 игроков на одном экране, у каждого свой вид и геймпад, со своими племенами или вместе за одно.
opt-shared-tribes = Общие племена
opt-shared-tribes-desc = Когда вы создаёте сетевую игру, лобби предлагает «Общие племена»: несколько игроков могут вместе играть за одно племя.
opt-coop-campaign = Совместная кампания
opt-coop-campaign-desc = Когда вы создаёте сетевую игру, в списке карт есть и миссии кампании: все игроки присоединяются к вашему племени против компьютерных игроков миссии.
opt-frame-log = Журнал кадров
opt-frame-log-desc = Каждые 10 секунд записывает в журнал частоту и время кадров, чтобы выяснить, почему игра подтормаживает. Действует со следующего запуска.
opt-frame-log-off = Выкл
opt-frame-log-auto = Телефоны и планшеты
opt-frame-log-on = Вкл
opt-hd-memory = Память для HD-графики
opt-hd-memory-desc = Сколько памяти видеокарты может занимать HD-графика. Когда память заполнена, удаляются изображения, которых давно не было видно. Действует со следующей игры.
opt-hd-memory-auto = Автоматически
opt-hd-memory-128 = 128 МБ
opt-hd-memory-256 = 256 МБ
opt-hd-memory-512 = 512 МБ
opt-hd-memory-1024 = 1 ГБ
opt-debug-build-key = Тестовая клавиша стройки
opt-debug-build-key-desc = В игре B выбирает следующий тип здания, а щелчок по карте ставит его стройплощадку. Инструмент для тестов, в оригинальной игре его нет.
opt-scope-rule-tag = (общая)
opt-scope-rule = Одинакова для всех игроков: в сетевой игре для всех действует настройка хоста, и до конца игры её нельзя изменить.
opt-scope-local = Только для вас: в сетевой игре каждый игрок сохраняет свою настройку.
preset-vanilla = Vanilla
preset-vanilla-desc = Движок ведёт себя максимально близко к оригинальной игре. Ничего, чего не умел оригинал, не включено.
preset-vanilla-plus = Vanilla+
preset-vanilla-plus-desc = Ощущается как оригинал, но с очевидными улучшениями и исправлениями: свободно изменяемое окно, клавиша полного экрана, сенсорные кнопки, Транспорт+ против заторов товаров, повторная установка зданий с Shift, поиск в списке карт и скорость игры в одиночной игре.
preset-recommended = Рекомендуемый
preset-recommended-desc = Идёт чуть дальше Vanilla+: повторы, большой выбор, разделённый экран, общие племена и совместные кампании. Ничего, что меняет сам игровой процесс.
preset-custom-desc = Ваш собственный профиль на основе { $base }. Меняйте его параметры ниже; каждое изменение сразу сохраняется.
preset-copy-name = { $name } (копия)
settings-title = Настройки движка
settings-open = Настройки движка…
settings-preset = Профиль
settings-preset-launcher = { $name } (задан лаунчером)
settings-copy = Копировать
settings-rename = Переименовать
settings-delete = Удалить
settings-delete-really = Точно удалить?
settings-ok = OK
settings-cancel = Отмена
settings-search = Поиск
settings-search-hint = Начните печатать, чтобы искать в настройках
settings-general-note = Не входят в профиль: действуют для всех профилей.
settings-no-hits = Ни одна настройка не подходит под поиск.
settings-keys = Щелчок или Enter: изменить · правый щелчок или ←: назад · Esc: выйти
settings-forced-vanilla = Лаунчер запустил оригинальную игру: действует профиль Vanilla, здесь его изменить нельзя.
settings-host-rules = Эта сетевая игра идёт с настройкой хоста для этого параметра.
settings-save-failed = Не удалось сохранить профиль: { $error }
settings-copied = Ваша копия «{ $name }» теперь активный профиль.
settings-preset-chosen = Профиль: { $name }
settings-builtin-fixed = Встроенные профили нельзя переименовать или удалить: сначала скопируйте один.
settings-delete-confirm = Нажмите «Удалить» ещё раз, чтобы удалить «{ $name }».
settings-deleted = «{ $name }» удалён; активен { $base }.
first-title = Добро пожаловать
first-intro = Перед игрой: что игра может делать через интернет. Всё включено; выключите то, что вам не нужно.
first-auto-updates = Когда выходит новая версия, игра сама её скачивает и устанавливает, так что у вас всегда последние исправления.
first-show-changelog = После обновления игра показывает короткий список нового.
first-crash-reports = Если игра аварийно завершится, она отправит короткий отчёт, чтобы ошибку можно было исправить. Никаких личных данных: только версия игры, ваша система, видеокарта, настройки и место сбоя.
first-continue = Продолжить
first-later = Это можно изменить в любой момент: Опции → Настройки движка.
ai-computer = Компьютер
ai-with-level = {$name} ({$level})
ai-level-easy = лёгкий
ai-level-normal = средний
ai-level-hard = сложный
ai-cheats = жульничает
tribe-romans = Римляне
tribe-vikings = Викинги
tribe-mayans = Майя
tribe-dark = Тёмный народ
tribe-trojans = Троянцы
