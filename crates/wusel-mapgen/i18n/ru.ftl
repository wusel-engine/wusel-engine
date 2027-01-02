# Texts of the map generator: its settings, their choices and its presets.
# `gen-<id>` with - for _, `gen-<id>-help`, `gen-<id>-<choice>`. Names stay short
# (tests/texts.rs). Every language has the same keys on the same lines.

# Map

gen-size = Размер карты
gen-size-help = Точек слева направо и обычно столько же сверху вниз.
gen-height = Высота карты
gen-height-help = Рядов сверху вниз; при 0 высота карты равна ширине.
gen-style = Форма суши
gen-style-help = Как суша выглядит сверху.
gen-style-continent = Один континент в море
gen-style-islands = По острову каждому игроку
gen-style-shared-islands = Острова на двоих или на команду
gen-style-lakes = Суша с озёрами
gen-style-rivers = Суша между широкими реками
gen-style-inland-sea = Суша вокруг моря
gen-style-pangaea = Большая суша с длинными горами
gen-style-valleys = Долины между горами
gen-style-archipelago = Много островов разного размера
gen-style-fjords = Суша с глубокими заливами
gen-style-plateau = Плоскогорья на разной высоте
gen-style-original = Как карта из самой игры
gen-style-world = Мир самой игры по номеру
gen-world-size = Размер мира
gen-world-size-help = 1 — маленький, для быстрой игры; 3 — как во всех миссиях «The Settlers I»; 8 — самый большой. Зерном могут быть и 16 цифр (от 1 до 8) знакомого тебе мира.
gen-theme = Местность
gen-theme-help = Какой на карте климат и что на ней растёт.
gen-theme-summer = Лето
gen-theme-desert = Пустыня
gen-theme-greenland = Зелёная земля
gen-theme-wasteland = Пустошь
gen-theme-winter = Зимний мир
gen-theme-temperate = Умеренная
gen-theme-north = Холодный север: снег и ели
gen-theme-south = Жаркий юг: пустыни и пальмы
gen-theme-wet = Влажная: болота и реки
gen-border = Край карты
gen-border-help = Что находится на краю карты.
gen-border-open = Нет: карта замкнута по кругу
gen-border-sea = Море
gen-border-mountains = Непроходимые горы
gen-edge = Море по краю
gen-edge-help = Какой ширины море вокруг карты.

# Players

gen-players = Игроки
gen-players-help = Сколько игроков может играть на этой карте.
gen-teams = Команды
gen-teams-help = Сколько команд; при 0 каждый играет сам за себя.
gen-team-layout = Старт команд
gen-team-layout-help = Где начинают игроки одной команды.
gen-team-layout-together = Рядом
gen-team-layout-opposite = Далеко друг от друга
gen-team-layout-mixed = Случайно
gen-team-layout-west-east = Запад против востока
gen-layout = Старт игроков
gen-layout-help = Как места старта распределены по карте.
gen-layout-spread = По всей карте
gen-layout-ring = По кругу
gen-layout-line = В ряд
gen-layout-free = Случайно
gen-distance = Расстояние на старте
gen-distance-help = Как далеко друг от друга начинают игроки, в процентах от наибольшего расстояния.
gen-start-area = Простор на старте
gen-start-area-help = Сколько шагов свободной земли вокруг каждого старта.
gen-symmetry = Симметрия
gen-symmetry-help = Делает части карты совершенно одинаковыми.
gen-symmetry-none = Нет
gen-symmetry-auto = По числу игроков
gen-symmetry-copies = Равные старты
gen-symmetry-diagonal = Одна диагональ
gen-symmetry-antidiagonal = Другая диагональ
gen-symmetry-both-diagonals = Обе диагонали
gen-symmetry-half-turn = Пол-оборота
gen-symmetry-left-right = Слева и справа
gen-symmetry-up-down = Сверху и снизу
gen-symmetry-four-mirrors = В обе стороны
gen-symmetry-repeat-across = Дважды рядом
gen-symmetry-repeat-down = Дважды друг под другом
gen-symmetry-repeat-both = Четыре равные части
gen-symmetry-eight = Восемь частей
gen-symmetry-third-turns = Треть оборота
gen-symmetry-sixth-turns = Шестая часть оборота
gen-tiles-across = Копий в ширину
gen-tiles-across-help = Сколько раз готовая земля лежит на карте слева направо. Все копии совершенно одинаковы, в каждой свои игроки; если у земли есть край, их соединяют перешейки или море.
gen-tiles-down = Копий в высоту
gen-tiles-down-help = Сколько раз готовая земля лежит на карте сверху вниз.
gen-tiles-mirrored = Через одну зеркально
gen-tiles-mirrored-help = Каждая вторая копия — зеркальное отражение: встречаются одинаковые стороны.
gen-start-goods = Начальные товары
gen-start-goods-help = С какими товарами и поселенцами все начинают.
gen-start-goods-default = Как обычно
gen-start-goods-minimal = Минимум
gen-start-goods-minimal-plus = Минимум+
gen-start-goods-few = Мало
gen-start-goods-medium = Средне
gen-start-goods-many = Много

# Land

gen-water = Количество воды
gen-water-help = Какую часть карты занимает вода; 50 обычно для этой формы суши.
gen-coast = Изрезанные берега
gen-coast-help = От ровных берегов до сильно изрезанных.
gen-scale = Размер заливов
gen-scale-help = Насколько велики заливы, озёра и другие очертания суши.
gen-islands = Малые острова
gen-islands-help = Сколько малых островов, на которых никто не начинает.
gen-island-size = Размер островков
gen-island-size-help = Насколько велики малые острова.
gen-lakes = Озёра
gen-lakes-help = Сколько на суше озёр.
gen-rivers = Реки
gen-rivers-help = Сколько на карте рек.
gen-fords = Броды
gen-fords-help = Как часто через реки можно перейти.
gen-connected = Пути по суше
gen-connected-help = Какие места старта соединены по суше.
gen-connected-auto = Как задаёт форма суши
gen-connected-yes = Все старты по суше
gen-connected-teams = Только команды по суше
gen-connected-no = Вода между всеми стартами
gen-frontier = Между соседями
gen-frontier-help = Что лежит между двумя соседями.
gen-frontier-open = Ничего
gen-frontier-mountains = Горы
gen-frontier-water = Вода
gen-passes = Проходы
gen-passes-help = Сколько путей ведёт от одного соседа к другому.
gen-pass-width = Ширина проходов
gen-pass-width-help = Насколько широки пути между соседями.
gen-middle = Середина карты
gen-middle-help = Что лежит в середине карты. На холме лежат золото и оружие, а горы полны руды; вокруг болото с одним проходом для каждого игрока.
gen-middle-nothing = Ничего особенного
gen-middle-mountain = Гора со всеми рудами
gen-middle-gold = Гора, полная золота
gen-middle-lake = Озеро
gen-middle-treasure = Сокровище
gen-middle-hill = Холм, за который стоит биться

# Mountains

gen-mountains = Количество гор
gen-mountains-help = Сколько на карте гор; 50 обычно для этой формы суши.
gen-mountain-size = Размер гор
gen-mountain-size-help = От множества малых гор до нескольких больших.
gen-ridges = Горные цепи
gen-ridges-help = От округлых гор до длинных цепей.
gen-mountain-height = Высота гор
gen-mountain-height-help = Насколько высоки горы.
gen-hills = Холмы
gen-hills-help = Насколько холмиста открытая местность.
gen-start-flat = Ровная земля у старта
gen-start-flat-help = Насколько ровная земля вокруг мест старта.
gen-snow = Снег на горах
gen-snow-help = Сколько снега на горах.

# Ground

gen-desert = Пустыни
gen-desert-help = Сколько на карте пустынь.
gen-swamp = Болота
gen-swamp-help = Сколько на карте болот.
gen-mud = Грязь
gen-mud-help = Сколько на карте грязи.
gen-dry-grass = Сухая трава
gen-dry-grass-help = Какая часть травы сухая.
gen-dark = Тёмная земля
gen-dark-help = Сколько земли Тёмного народа, вдали от мест старта.
gen-lava = Лава
gen-lava-help = Сколько в горах лавы.
gen-variety = Разнообразие лугов
gen-variety-help = Насколько луга отличаются от места к месту.

# Nature

gen-forest = Количество деревьев
gen-forest-help = Сколько на карте деревьев.
gen-forest-clump = Густые леса
gen-forest-clump-help = От одиночных деревьев до густых лесов.
gen-trees = Виды деревьев
gen-trees-help = Какие деревья растут на карте.
gen-trees-auto = Как задаёт местность
gen-trees-mixed = Всех видов
gen-trees-broad = Лиственные деревья
gen-trees-firs = Ели
gen-trees-palms = Пальмы
gen-stone = Камень
gen-stone-help = Сколько камня можно добыть.
gen-fish = Рыба
gen-fish-help = Сколько в воде рыбы.
gen-animals = Дичь
gen-animals-help = Сколько дичи для охотников.
gen-decoration = Кусты и цветы
gen-decoration-help = Сколько кустов, цветов, мелких камней и тому подобного.

# Ores

gen-coal = Уголь
gen-coal-help = Доля угля по сравнению с другими рудами.
gen-iron = Железо
gen-iron-help = Доля железа по сравнению с другими рудами.
gen-gold = Золото
gen-gold-help = Доля золота по сравнению с другими рудами.
gen-granite = Гранит
gen-granite-help = Доля гранита по сравнению с рудами.
gen-sulfur = Сера
gen-sulfur-help = Доля серы по сравнению с другими рудами.
gen-gems = Самоцветы
gen-gems-help = Доля самоцветов по сравнению с рудами.
gen-ore-cover = Руда в горах
gen-ore-cover-help = В какой части гор есть руда, в процентах.
gen-richness = Богатые залежи
gen-richness-help = Сколько руды в одном месте.
gen-vein-size = Размер жил
gen-vein-size-help = От множества малых жил до нескольких больших.
gen-near-start = Богатства у старта
gen-near-start-help = От богатств в спорной середине до богатств у мест старта.

# Extras

gen-start-kit = Всё нужное у старта
gen-start-kit-help = Рядом с каждым стартом есть гора, лес, камни и вода.
gen-harbours = Места для гаваней
gen-harbours-help = Сколько гаваней помещается у каждого старта на берегу моря.
gen-treasures = Сокровища
gen-treasures-help = Сколько можно найти куч с товарами, сначала на малых островах.

# Fairness

gen-balance = Нечестные старты
gen-balance-help = Что делать с нечестными местами старта.
gen-balance-off = Ничего
gen-balance-report = Только посчитать
gen-balance-repair = Уравнять старты
gen-fairness = Допустимая разница
gen-fairness-help = Наибольшая разница, которая может остаться между двумя стартами, в процентах.

# Presets

gen-preset-west-east = Запад против востока
gen-preset-west-east-help = Две команды по четыре, зеркально: много земли и много всего.
gen-preset-balanced = Равновесие
gen-preset-balanced-help = Один континент на четверых, со всем, что нужно.
gen-preset-duel = Дуэль
gen-preset-duel-help = Два игрока на маленькой, точно симметричной карте.
gen-preset-teams = Четыре пары
gen-preset-teams-help = Друзья рядом, между командами горы.
gen-preset-two-teams = Две команды, одна река
gen-preset-two-teams-help = Две стороны, а между ними широкая река с тремя переправами.
gen-preset-peaceful = Мирная стройка
gen-preset-peaceful-help = Большая приветливая земля, где всего много.
gen-preset-scarce = Скудная земля
gen-preset-scarce-help = Мало дерева, камня и руды: каждое дерево на счету.
gen-preset-sea-trade = Морская торговля
gen-preset-sea-trade-help = По острову каждому, ещё острова на выбор и всюду гавани.
gen-preset-gold-rush = Золотая лихорадка
gen-preset-gold-rush-help = Гора, полная золота, в середине, а в других местах его почти нет.
gen-preset-king-of-the-hill = Царь горы
gen-preset-king-of-the-hill-help = Золото, оружие и полные руды горы на холме в середине, с одним проходом для каждого игрока.
gen-preset-twelve = Двенадцать игроков
gen-preset-twelve-help = Огромный континент на долгий вечер.
gen-preset-valleys = Горные долины
gen-preset-valleys-help = Узкие долины, богатые горы, много снега.
gen-preset-shared-islands = Соседи по острову
gen-preset-shared-islands-help = Двое делят остров, остальные за морем.
gen-preset-fjords = Фьорды
gen-preset-fjords-help = Глубокие заливы, ели и рыба.
gen-preset-lake-land = Озёрный край
gen-preset-lake-land-help = Моря нигде не видно, зато за каждым лесом озеро.
gen-preset-desert = Пустыня
gen-preset-desert-help = Песок, пальмы и немного зелени.
gen-preset-fortress = За горами
gen-preset-fortress-help = Горы без проходов: никто не встретится рано.
gen-preset-original = Как в оригинале
gen-preset-original-help = Как карты, которые шли вместе с игрой.

# Наброски

gen-sketch-no-land = Ни для кого нет суши. Нарисуй её.
gen-sketch-too-few = Места хватает на { $room } из { $players } игроков. Добавь суши или убавь игроков.
gen-sketch-in-water = Игрок { $n } начинает в воде и получит место на суше.
gen-sketch-narrow = Игроку { $n } тесно: больше суши поможет.
gen-sketch-too-close = Игроки { $a } и { $b } начинают очень близко друг к другу.
