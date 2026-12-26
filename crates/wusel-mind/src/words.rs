// SPDX-License-Identifier: GPL-3.0-or-later

//! The vocabulary of player-made computer players: every trait, question, action, building
//! and good a recipe can name, with its unit, its range and its texts in all languages.
//!
//! Adding one: a line here, and an answer (or an action) in the module of each game that has it
//! ([`crate::s4`]). The editor, the reader and the tests follow from the tables.
//!
//! **Names are for ever**: recipes are in files, savegames, chats and replays. A name that has
//! to change goes into [`OLD_NAMES`].

use wusel_match::GameId;
pub use wusel_match::words::{BUILDINGS, GOODS, LANGUAGES, S4_DRINK, Text, Thing, Two, say};

/// Kind, what a name was, what it is now.
pub const OLD_NAMES: &[(Kind, &str, &str)] = &[];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Trait,
    Ask,
    Deed,
    Thing,
}

/// The name as it is called today.
pub fn today(kind: Kind, name: &str) -> &str {
    OLD_NAMES.iter().find(|(k, old, _)| *k == kind && *old == name).map_or(name, |x| x.2)
}

const S4: &[GameId] = &[GameId::S4];
const BOTH: &[GameId] = &[GameId::S4, GameId::S2];

/// How a number is meant and shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// 0 or 1.
    YesNo,
    Count,
    Percent,
    Minutes,
}

impl Unit {
    pub fn sign(self, language: &str) -> &'static str {
        match self {
            Unit::YesNo | Unit::Count => "",
            Unit::Percent => "%",
            Unit::Minutes => say(&["min", "min", "min", "min", "мин", "分钟", "min"], language),
        }
    }
}

/// What a question or an action is about besides its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    Nothing,
    Building,
    Good,
    /// Goods that lie in the ground or grow on it.
    Ground,
    /// See [`Whom`].
    Enemy,
    Trait,
    /// One of the recipe's own stages.
    Stage,
}

// ------------------------------------------------------------------ character

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trait {
    Attack,
    Defence,
    Expansion,
    Economy,
    Risk,
    Patience,
    Magic,
}

/// 0 to 100 each; [`NEUTRAL`] is how the computer player of the game itself does it, and what a
/// recipe that does not mention a trait means.
pub struct TraitWords {
    pub it: Trait,
    pub name: &'static str,
    pub games: &'static [GameId],
    pub text: Text,
    pub help: Text,
}

pub const NEUTRAL: i32 = 50;

/// How many traits there are.
pub const COUNT: usize = 7;

pub static TRAITS: [TraitWords; COUNT] = [
    TraitWords {
        it: Trait::Attack,
        name: "attack",
        games: BOTH,
        text: ["Attack", "Angriff", "Ataque", "Attaque", "Нападение", "进攻", "Atak"],
        help: [
            "How early and how often it attacks. At 0 it never does by itself.",
            "Wie früh und wie oft sie angreift. Bei 0 tut sie es nie von selbst.",
            "Con qué rapidez y frecuencia ataca. Con 0 nunca lo hace por su cuenta.",
            "À partir de quand et à quelle fréquence elle attaque. À 0, jamais d'elle-même.",
            "Как рано и как часто он нападает. При 0 сам не нападает никогда.",
            "进攻的早晚和频率。为 0 时从不主动进攻。",
            "Jak wcześnie i jak często atakuje. Przy 0 sam nigdy tego nie robi.",
        ],
    },
    TraitWords {
        it: Trait::Defence,
        name: "defence",
        games: BOTH,
        text: ["Defence", "Verteidigung", "Defensa", "Défense", "Оборона", "防守", "Obrona"],
        help: [
            "How many soldiers stay at home when the others attack.",
            "Wie viele Soldaten zu Hause bleiben, wenn die anderen angreifen.",
            "Cuántos soldados se quedan en casa cuando los demás atacan.",
            "Combien de soldats restent à la maison quand les autres attaquent.",
            "Сколько солдат остаётся дома, когда другие нападают.",
            "其他士兵进攻时有多少士兵留守。",
            "Ilu żołnierzy zostaje w domu, gdy inni atakują.",
        ],
    },
    TraitWords {
        it: Trait::Expansion,
        name: "expansion",
        games: BOTH,
        text: ["Expansion", "Ausbreitung", "Expansión", "Expansion", "Расширение", "扩张", "Ekspansja"],
        help: [
            "How fast it takes new land with towers.",
            "Wie schnell sie mit Türmen neues Land nimmt.",
            "Con qué rapidez toma nuevas tierras con torres.",
            "À quelle vitesse elle prend de nouvelles terres avec des tours.",
            "Как быстро он занимает новые земли башнями.",
            "用塔楼占领新土地的速度。",
            "Jak szybko zajmuje wieżami nową ziemię.",
        ],
    },
    TraitWords {
        it: Trait::Economy,
        name: "economy",
        games: BOTH,
        text: ["Economy", "Wirtschaft", "Economía", "Économie", "Хозяйство", "经济", "Gospodarka"],
        help: [
            "High: many building sites at once, weapons later. Low: weapons first.",
            "Hoch: viele Baustellen gleichzeitig, Waffen später. Niedrig: zuerst Waffen.",
            "Alto: muchas obras a la vez, armas más tarde. Bajo: primero las armas.",
            "Haut : beaucoup de chantiers à la fois, les armes plus tard. Bas : d'abord les armes.",
            "Много: много строек сразу, оружие позже. Мало: сначала оружие.",
            "高：同时开工多，武器较晚。低：武器优先。",
            "Wysoko: wiele placów budowy naraz, broń później. Nisko: najpierw broń.",
        ],
    },
    TraitWords {
        it: Trait::Risk,
        name: "risk",
        games: BOTH,
        text: ["Daring", "Wagemut", "Audacia", "Audace", "Смелость", "胆量", "Odwaga"],
        help: [
            "High: attacks stronger enemies too. Low: only much weaker ones.",
            "Hoch: greift auch stärkere Gegner an. Niedrig: nur viel schwächere.",
            "Alto: ataca también a enemigos más fuertes. Bajo: solo a los mucho más débiles.",
            "Haut : attaque aussi des ennemis plus forts. Bas : seulement les bien plus faibles.",
            "Много: нападает и на более сильных. Мало: только на гораздо более слабых.",
            "高：也进攻更强的敌人。低：只进攻弱得多的敌人。",
            "Wysoko: atakuje też silniejszych wrogów. Nisko: tylko dużo słabszych.",
        ],
    },
    TraitWords {
        it: Trait::Patience,
        name: "patience",
        games: BOTH,
        text: ["Patience", "Geduld", "Paciencia", "Patience", "Терпение", "耐心", "Cierpliwość"],
        help: [
            "High: gathers a big army before it attacks. Low: goes with a few soldiers.",
            "Hoch: sammelt vor dem Angriff ein großes Heer. Niedrig: zieht mit wenigen Soldaten los.",
            "Alto: reúne un gran ejército antes de atacar. Bajo: parte con pocos soldados.",
            "Haut : rassemble une grande armée avant d'attaquer. Bas : part avec peu de soldats.",
            "Много: сначала собирает большое войско. Мало: идёт с горсткой солдат.",
            "高：先集结大军再进攻。低：少量士兵就出击。",
            "Wysoko: przed atakiem zbiera wielką armię. Nisko: rusza z kilkoma żołnierzami.",
        ],
    },
    TraitWords {
        it: Trait::Magic,
        name: "magic",
        games: S4,
        text: ["Magic", "Magie", "Magia", "Magie", "Магия", "魔法", "Magia"],
        help: [
            "From 60 on it wants temples early. Below 20 its priests cast no spells.",
            "Ab 60 will sie früh Tempel. Unter 20 zaubern ihre Priester nicht.",
            "Desde 60 quiere templos pronto. Por debajo de 20 sus sacerdotes no lanzan hechizos.",
            "Dès 60, elle veut vite des temples. Sous 20, ses prêtres ne lancent pas de sorts.",
            "От 60 рано строит храмы. Ниже 20 его жрецы не колдуют.",
            "60 以上会尽早建神庙。低于 20 时祭司不施法。",
            "Od 60 wcześnie chce świątyń. Poniżej 20 jego kapłani nie rzucają zaklęć.",
        ],
    },
];

// ------------------------------------------------------------------ questions

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Time,
    StageTime,
    Stage,
    Soldiers,
    EnemySoldiers,
    Strength,
    Attackers,
    Attacking,
    Quiet,
    Lost,
    Conquered,
    Land,
    LandShare,
    Towers,
    Buildings,
    Sites,
    Stock,
    Ground,
    Idle,
    Enemies,
    Mana,
    Chance,
}

pub struct AskWords {
    pub it: Ask,
    pub name: &'static str,
    pub unit: Unit,
    pub of: Of,
    /// Least, most and step of the number it is compared with, and what a new condition has.
    pub from: i64,
    pub to: i64,
    pub step: i64,
    pub usual: i64,
    pub games: &'static [GameId],
    pub text: Text,
    pub help: Text,
}

pub static ASKS: [AskWords; 22] = [
    AskWords {
        it: Ask::Time,
        name: "time",
        unit: Unit::Minutes,
        of: Of::Nothing,
        from: 0,
        to: 300,
        step: 1,
        usual: 10,
        games: BOTH,
        text: ["Playing time", "Spielzeit", "Tiempo de juego", "Temps de jeu", "Время игры", "游戏时间", "Czas gry"],
        help: [
            "Minutes since the match began, at normal speed.",
            "Minuten seit Beginn der Partie, bei normaler Geschwindigkeit.",
            "Minutos desde el inicio de la partida, a velocidad normal.",
            "Minutes depuis le début de la partie, à vitesse normale.",
            "Минуты с начала партии при обычной скорости.",
            "自比赛开始以来的分钟数（正常速度）。",
            "Minuty od początku rozgrywki, przy normalnej prędkości.",
        ],
    },
    AskWords {
        it: Ask::StageTime,
        name: "stage-time",
        unit: Unit::Minutes,
        of: Of::Nothing,
        from: 0,
        to: 300,
        step: 1,
        usual: 5,
        games: BOTH,
        text: ["Time in this stage", "Zeit in dieser Phase", "Tiempo en esta fase", "Temps dans cette phase", "Время на этом этапе", "本阶段时间", "Czas w tym etapie"],
        help: [
            "Minutes since the current stage of the plan began.",
            "Minuten seit Beginn der laufenden Phase des Plans.",
            "Minutos desde que empezó la fase actual del plan.",
            "Minutes depuis le début de la phase actuelle du plan.",
            "Минуты с начала текущего этапа плана.",
            "自计划当前阶段开始以来的分钟数。",
            "Minuty od początku obecnego etapu planu.",
        ],
    },
    AskWords {
        it: Ask::Stage,
        name: "stage",
        unit: Unit::YesNo,
        of: Of::Stage,
        from: 0,
        to: 1,
        step: 1,
        usual: 1,
        games: BOTH,
        text: ["The plan is at", "Der Plan ist bei", "El plan está en", "Le plan en est à", "План на этапе", "计划处于", "Plan jest przy"],
        help: [
            "Whether a certain stage of the plan is the current one.",
            "Ob eine bestimmte Phase des Plans gerade läuft.",
            "Si una fase determinada del plan es la actual.",
            "Si une certaine phase du plan est en cours.",
            "Идёт ли сейчас определённый этап плана.",
            "计划的某个阶段是否正在进行。",
            "Czy trwa właśnie pewien etap planu.",
        ],
    },
    AskWords {
        it: Ask::Soldiers,
        name: "soldiers",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 500,
        step: 5,
        usual: 40,
        games: BOTH,
        text: ["Own soldiers", "Eigene Soldaten", "Soldados propios", "Soldats à soi", "Свои солдаты", "己方士兵", "Własni żołnierze"],
        help: [
            "All its soldiers, those in towers too.",
            "Alle ihre Soldaten, auch die in Türmen.",
            "Todos sus soldados, también los de las torres.",
            "Tous ses soldats, y compris ceux des tours.",
            "Все его солдаты, и те, что в башнях.",
            "它的全部士兵，包括塔楼里的。",
            "Wszyscy jego żołnierze, także ci w wieżach.",
        ],
    },
    AskWords {
        it: Ask::EnemySoldiers,
        name: "enemy-soldiers",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 500,
        step: 5,
        usual: 40,
        games: BOTH,
        text: ["Soldiers of the strongest enemy", "Soldaten des stärksten Gegners", "Soldados del rival más fuerte", "Soldats du plus fort ennemi", "Солдаты главного врага", "最强敌人的士兵", "Żołnierze najsilniejszego wroga"],
        help: [
            "As far as its people have seen them in the last minutes. With the cheat \"sees everything\" it knows all.",
            "Soweit ihre Leute sie in den letzten Minuten gesehen haben. Mit dem Vorteil „sieht alles“ kennt sie alle.",
            "Los que su gente ha visto en los últimos minutos. Con la ventaja «lo ve todo» los conoce a todos.",
            "Ceux que ses gens ont vus ces dernières minutes. Avec la triche « voit tout », elle les connaît tous.",
            "Насколько его люди видели их за последние минуты. С преимуществом «видит всё» знает всех.",
            "其人民在最近几分钟内看到的数量。拥有“全图可见”作弊时知道全部。",
            "Na ile widzieli ich jego ludzie w ostatnich minutach. Z oszustwem „widzi wszystko” zna wszystkich.",
        ],
    },
    AskWords {
        it: Ask::Strength,
        name: "strength",
        unit: Unit::Percent,
        of: Of::Nothing,
        from: 0,
        to: 500,
        step: 10,
        usual: 150,
        games: BOTH,
        text: ["Own strength against the enemy", "Eigene Stärke gegen den Gegner", "Fuerza propia frente al enemigo", "Force face à l'ennemi", "Своя сила против врага", "与敌人的实力对比", "Własna siła wobec wroga"],
        help: [
            "Its army in percent of the strongest enemy's: 100 is equal, 200 twice as strong. Counts only enemies it knows of.",
            "Ihr Heer in Prozent des stärksten gegnerischen: 100 ist gleich stark, 200 doppelt so stark. Zählt nur Gegner, von denen sie weiß.",
            "Su ejército en porcentaje del enemigo más fuerte: 100 es igual, 200 el doble. Solo cuenta a los enemigos que conoce.",
            "Son armée en pourcentage de celle de l'ennemi le plus fort : 100 = égale, 200 = double. Ne compte que les ennemis connus.",
            "Его войско в процентах от сильнейшего врага: 100 — равны, 200 — вдвое сильнее. Считаются только известные ему враги.",
            "其军队相当于最强敌人的百分比：100 为相等，200 为两倍。只计算已知的敌人。",
            "Jego armia w procentach armii najsilniejszego wroga: 100 to tyle samo, 200 to dwa razy tyle. Liczą się tylko znani mu wrogowie.",
        ],
    },
    AskWords {
        it: Ask::Attackers,
        name: "attackers",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 200,
        step: 1,
        usual: 3,
        games: BOTH,
        text: ["Enemies on its land", "Gegner auf ihrem Land", "Enemigos en su tierra", "Ennemis sur ses terres", "Враги на его земле", "境内敌兵", "Wrogowie na jego ziemi"],
        help: [
            "Enemy soldiers on its own land right now.",
            "Gegnerische Soldaten, die gerade auf ihrem Land stehen.",
            "Soldados enemigos que están ahora en su tierra.",
            "Soldats ennemis présents en ce moment sur ses terres.",
            "Вражеские солдаты, которые сейчас на его земле.",
            "此刻在其领土上的敌方士兵。",
            "Żołnierze wroga, którzy są teraz na jego ziemi.",
        ],
    },
    AskWords {
        it: Ask::Attacking,
        name: "attacking",
        unit: Unit::YesNo,
        of: Of::Nothing,
        from: 0,
        to: 1,
        step: 1,
        usual: 1,
        games: BOTH,
        text: ["Its own attack is under way", "Eigener Angriff läuft", "Su ataque está en marcha", "Sa propre attaque est en cours", "Идёт его нападение", "己方正在进攻", "Trwa jego własny atak"],
        help: [
            "Its soldiers are on their way to an enemy, or fight there.",
            "Ihre Soldaten sind zu einem Gegner unterwegs oder kämpfen dort.",
            "Sus soldados van hacia un enemigo o luchan allí.",
            "Ses soldats marchent vers un ennemi ou s'y battent.",
            "Его солдаты идут к врагу или сражаются там.",
            "其士兵正赶往敌人处或在那里作战。",
            "Jego żołnierze są w drodze do wroga albo tam walczą.",
        ],
    },
    AskWords {
        it: Ask::Quiet,
        name: "quiet",
        unit: Unit::Minutes,
        of: Of::Nothing,
        from: 0,
        to: 120,
        step: 1,
        usual: 10,
        games: BOTH,
        text: ["Peaceful for", "Ruhe seit", "En paz desde hace", "En paix depuis", "Спокойно уже", "和平持续", "Spokój od"],
        help: [
            "Minutes since enemies were on its land or it attacked somebody.",
            "Minuten, seit Gegner auf ihrem Land waren oder sie jemanden angegriffen hat.",
            "Minutos desde que hubo enemigos en su tierra o atacó a alguien.",
            "Minutes depuis que des ennemis étaient sur ses terres ou qu'elle a attaqué quelqu'un.",
            "Минуты с тех пор, как враги были на его земле или он сам напал.",
            "自敌人入境或己方进攻以来的分钟数。",
            "Minuty, odkąd wrogowie byli na jego ziemi albo sam kogoś zaatakował.",
        ],
    },
    AskWords {
        it: Ask::Lost,
        name: "lost",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 20,
        step: 1,
        usual: 1,
        games: BOTH,
        text: ["Towers lost", "Verlorene Türme", "Torres perdidas", "Tours perdues", "Потерянные башни", "失去的塔楼", "Stracone wieże"],
        help: [
            "Its military buildings that fell in the last ten minutes.",
            "Ihre Militärgebäude, die in den letzten zehn Minuten gefallen sind.",
            "Sus edificios militares caídos en los últimos diez minutos.",
            "Ses bâtiments militaires tombés ces dix dernières minutes.",
            "Его военные здания, павшие за последние десять минут.",
            "最近十分钟内失守的己方军事建筑。",
            "Jego budynki wojskowe, które padły w ostatnich dziesięciu minutach.",
        ],
    },
    AskWords {
        it: Ask::Conquered,
        name: "conquered",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 20,
        step: 1,
        usual: 1,
        games: BOTH,
        text: ["Towers conquered", "Eroberte Türme", "Torres conquistadas", "Tours conquises", "Захваченные башни", "攻占的塔楼", "Zdobyte wieże"],
        help: [
            "Military buildings it took from others in the last ten minutes.",
            "Militärgebäude, die sie in den letzten zehn Minuten anderen abgenommen hat.",
            "Edificios militares que quitó a otros en los últimos diez minutos.",
            "Bâtiments militaires pris à d'autres ces dix dernières minutes.",
            "Военные здания, отнятые у других за последние десять минут.",
            "最近十分钟内从他人手中夺取的军事建筑。",
            "Budynki wojskowe, które odebrał innym w ostatnich dziesięciu minutach.",
        ],
    },
    AskWords {
        it: Ask::Land,
        name: "land",
        unit: Unit::Percent,
        of: Of::Nothing,
        from: 0,
        to: 2000,
        step: 25,
        usual: 200,
        games: BOTH,
        text: ["Own land", "Eigenes Land", "Tierra propia", "Terres à soi", "Своя земля", "己方领土", "Własna ziemia"],
        help: [
            "In percent of what it had at the start: 200 is twice as much.",
            "In Prozent von dem, was sie am Anfang hatte: 200 ist doppelt so viel.",
            "En porcentaje de lo que tenía al principio: 200 es el doble.",
            "En pourcentage de ce qu'elle avait au début : 200 = le double.",
            "В процентах от того, что было вначале: 200 — вдвое больше.",
            "相对开局时的百分比：200 为两倍。",
            "W procentach tego, co miał na początku: 200 to dwa razy tyle.",
        ],
    },
    AskWords {
        it: Ask::LandShare,
        name: "land-share",
        unit: Unit::Percent,
        of: Of::Nothing,
        from: 0,
        to: 500,
        step: 10,
        usual: 100,
        games: BOTH,
        text: ["Own land against the biggest enemy", "Land gegen den größten Gegner", "Tierra propia frente al mayor enemigo", "Terres face au plus grand ennemi", "Земля против главного врага", "与最大敌人的领土对比", "Własna ziemia wobec największego wroga"],
        help: [
            "Its land in percent of the biggest enemy's, as far as its people have seen that.",
            "Ihr Land in Prozent von dem des größten Gegners, soweit ihre Leute es gesehen haben.",
            "Su tierra en porcentaje de la del mayor enemigo, según lo que su gente ha visto.",
            "Ses terres en pourcentage de celles du plus grand ennemi, d'après ce que ses gens ont vu.",
            "Его земля в процентах от земли крупнейшего врага, насколько его люди её видели.",
            "其领土相当于最大敌人的百分比（以其人民所见为准）。",
            "Jego ziemia w procentach ziemi największego wroga, na ile widzieli ją jego ludzie.",
        ],
    },
    AskWords {
        it: Ask::Towers,
        name: "towers",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 100,
        step: 1,
        usual: 5,
        games: BOTH,
        text: ["Own military buildings", "Eigene Militärgebäude", "Edificios militares propios", "Bâtiments militaires à soi", "Свои военные здания", "己方军事建筑", "Własne budynki wojskowe"],
        help: [
            "Finished towers, castles and the like with soldiers inside.",
            "Fertige Türme, Burgen und Ähnliches mit Soldaten darin.",
            "Torres, castillos y similares terminados y con soldados.",
            "Tours, châteaux et autres, terminés et occupés par des soldats.",
            "Готовые башни, замки и тому подобное с солдатами внутри.",
            "已建成并有士兵驻守的塔楼、城堡等。",
            "Ukończone wieże, zamki i podobne, z żołnierzami w środku.",
        ],
    },
    AskWords {
        it: Ask::Buildings,
        name: "buildings",
        unit: Unit::Count,
        of: Of::Building,
        from: 0,
        to: 50,
        step: 1,
        usual: 1,
        games: BOTH,
        text: ["Own buildings", "Eigene Gebäude", "Edificios propios", "Bâtiments à soi", "Свои здания", "己方建筑", "Własne budynki"],
        help: [
            "Finished buildings of one kind.",
            "Fertige Gebäude einer Art.",
            "Edificios terminados de un tipo.",
            "Bâtiments terminés d'un type.",
            "Готовые здания одного вида.",
            "某一种已建成的建筑。",
            "Ukończone budynki jednego rodzaju.",
        ],
    },
    AskWords {
        it: Ask::Sites,
        name: "sites",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 40,
        step: 1,
        usual: 5,
        games: BOTH,
        text: ["Building sites", "Baustellen", "Obras", "Chantiers", "Стройки", "工地", "Place budowy"],
        help: [
            "Buildings that have been begun but not finished.",
            "Gebäude, die angefangen, aber noch nicht fertig sind.",
            "Edificios empezados y aún sin terminar.",
            "Bâtiments commencés mais pas encore terminés.",
            "Начатые, но ещё не законченные здания.",
            "已开工但未完成的建筑。",
            "Budynki rozpoczęte, ale nieukończone.",
        ],
    },
    AskWords {
        it: Ask::Stock,
        name: "stock",
        unit: Unit::Count,
        of: Of::Good,
        from: 0,
        to: 500,
        step: 5,
        usual: 20,
        games: BOTH,
        text: ["Goods in stock", "Waren auf Lager", "Mercancías en almacén", "Marchandises en stock", "Товары на складе", "库存货物", "Towary w zapasie"],
        help: [
            "How much of one good lies ready for use.",
            "Wie viel von einer Ware bereitliegt.",
            "Cuánto hay disponible de una mercancía.",
            "Combien il reste d'une marchandise prête à l'emploi.",
            "Сколько одного товара лежит наготове.",
            "某种货物可用的数量。",
            "Ile jednego towaru leży gotowe do użycia.",
        ],
    },
    AskWords {
        it: Ask::Ground,
        name: "ground",
        unit: Unit::Count,
        of: Of::Ground,
        from: 0,
        to: 1000,
        step: 10,
        usual: 50,
        games: S4,
        text: ["Left in its land", "Noch in ihrem Land", "Queda en su tierra", "Reste dans ses terres", "Осталось в его земле", "领土中剩余", "Zostało w jego ziemi"],
        help: [
            "How much of a raw material its land still has. Ore counts only with the cheat \"sees everything\".",
            "Wie viel von einem Rohstoff ihr Land noch hat. Erz zählt nur mit dem Vorteil „sieht alles“.",
            "Cuánta materia prima queda en su tierra. El mineral solo cuenta con la ventaja «lo ve todo».",
            "Combien d'une matière première il reste dans ses terres. Le minerai ne compte qu'avec la triche « voit tout ».",
            "Сколько сырья ещё есть в его земле. Руда считается только с преимуществом «видит всё».",
            "其领土中某种原料的剩余量。矿石仅在拥有“全图可见”作弊时计算。",
            "Ile surowca ma jeszcze jego ziemia. Ruda liczy się tylko z oszustwem „widzi wszystko”.",
        ],
    },
    AskWords {
        it: Ask::Idle,
        name: "idle",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 300,
        step: 5,
        usual: 20,
        games: BOTH,
        text: ["Settlers without a trade", "Siedler ohne Beruf", "Colonos sin oficio", "Colons sans métier", "Поселенцы без профессии", "无职业的居民", "Osadnicy bez zawodu"],
        help: [
            "Carriers and helpers who could learn a trade or become soldiers.",
            "Träger und Helfer, die einen Beruf lernen oder Soldat werden könnten.",
            "Porteadores y ayudantes que podrían aprender un oficio o ser soldados.",
            "Porteurs et aides qui pourraient apprendre un métier ou devenir soldats.",
            "Носильщики и помощники, которые могли бы получить профессию или стать солдатами.",
            "可以学习职业或成为士兵的搬运工和帮手。",
            "Tragarze i pomocnicy, którzy mogliby nauczyć się zawodu lub zostać żołnierzami.",
        ],
    },
    AskWords {
        it: Ask::Enemies,
        name: "enemies",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 20,
        step: 1,
        usual: 2,
        games: BOTH,
        text: ["Enemies left", "Verbliebene Gegner", "Enemigos restantes", "Ennemis restants", "Осталось врагов", "剩余敌人", "Pozostali wrogowie"],
        help: [
            "Players of other teams who are still in the match.",
            "Spieler anderer Teams, die noch in der Partie sind.",
            "Jugadores de otros equipos que siguen en la partida.",
            "Joueurs d'autres équipes encore en jeu.",
            "Игроки других команд, которые ещё в игре.",
            "仍在比赛中的其他队伍的玩家。",
            "Gracze innych drużyn, którzy jeszcze grają.",
        ],
    },
    AskWords {
        it: Ask::Mana,
        name: "mana",
        unit: Unit::Count,
        of: Of::Nothing,
        from: 0,
        to: 1000,
        step: 10,
        usual: 50,
        games: S4,
        text: ["Mana", "Mana", "Maná", "Mana", "Мана", "法力", "Mana"],
        help: [
            "What its priests can spend on spells.",
            "Was ihre Priester für Zauber ausgeben können.",
            "Lo que sus sacerdotes pueden gastar en hechizos.",
            "Ce que ses prêtres peuvent dépenser en sorts.",
            "Что его жрецы могут потратить на заклинания.",
            "其祭司可用于施法的法力。",
            "Ile jego kapłani mogą wydać na zaklęcia.",
        ],
    },
    AskWords {
        it: Ask::Chance,
        name: "chance",
        unit: Unit::Percent,
        of: Of::Nothing,
        from: 1,
        to: 100,
        step: 1,
        usual: 50,
        games: BOTH,
        text: ["By chance", "Zufall", "Al azar", "Au hasard", "Случайно", "随机", "Przypadek"],
        help: [
            "True in so many of a hundred cases, drawn anew each time the rule is looked at.",
            "Trifft in so vielen von hundert Fällen zu; bei jedem Blick auf die Regel neu gelost.",
            "Se cumple en tantos de cada cien casos; se sortea cada vez que se mira la regla.",
            "Vrai dans tant de cas sur cent, tiré au sort à chaque examen de la règle.",
            "Верно в стольких случаях из ста; жребий при каждой проверке правила.",
            "一百次中有这么多次成立，每次检查规则时重新抽取。",
            "Prawda w tylu przypadkach na sto, losowane na nowo przy każdym sprawdzeniu zasady.",
        ],
    },
];

// ------------------------------------------------------------------ actions

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    Attack,
    Peace,
    Retreat,
    Build,
    Expand,
    TearDown,
    First,
    Mood,
    Stage,
}

/// A number of an action.
pub struct Number {
    pub unit: Unit,
    pub from: i64,
    pub to: i64,
    pub step: i64,
    pub usual: i64,
    pub text: Text,
}

pub struct ActWords {
    pub it: Act,
    pub name: &'static str,
    pub of: Of,
    /// `n` in the recipe.
    pub n: Option<Number>,
    /// `minutes` in the recipe.
    pub minutes: Option<Number>,
    pub games: &'static [GameId],
    pub text: Text,
    pub help: Text,
}

const fn minutes(usual: i64) -> Option<Number> {
    Some(Number { unit: Unit::Minutes, from: 1, to: 120, step: 1, usual, text: ["For", "Für", "Durante", "Pendant", "На", "持续", "Przez"] })
}

const fn how_many(to: i64, usual: i64) -> Option<Number> {
    Some(Number { unit: Unit::Count, from: 1, to, step: 1, usual, text: ["How many", "Wie viele", "Cuántos", "Combien", "Сколько", "数量", "Ile"] })
}

pub static ACTS: [ActWords; 9] = [
    ActWords {
        it: Act::Attack,
        name: "attack",
        of: Of::Enemy,
        n: Some(Number { unit: Unit::Percent, from: 10, to: 100, step: 10, usual: 70, text: ["Share of the army", "Anteil des Heeres", "Parte del ejército", "Part de l'armée", "Доля войска", "军队比例", "Część armii"] }),
        minutes: None,
        games: BOTH,
        text: ["Attack", "Angreifen", "Atacar", "Attaquer", "Напасть", "进攻", "Atakuj"],
        help: [
            "Send soldiers to an enemy at once, however strong that enemy is.",
            "Sofort Soldaten zu einem Gegner schicken, wie stark er auch ist.",
            "Enviar soldados a un enemigo de inmediato, por fuerte que sea.",
            "Envoyer tout de suite des soldats vers un ennemi, si fort soit-il.",
            "Сразу послать солдат на врага, каким бы сильным он ни был.",
            "立即派兵进攻敌人，无论其强弱。",
            "Natychmiast wysyła żołnierzy do wroga, choćby był nie wiem jak silny.",
        ],
    },
    ActWords {
        it: Act::Peace,
        name: "peace",
        of: Of::Nothing,
        n: None,
        minutes: minutes(10),
        games: BOTH,
        text: ["Keep the peace", "Frieden halten", "Mantener la paz", "Rester en paix", "Хранить мир", "保持和平", "Zachowaj pokój"],
        help: [
            "Begin no attack for a while.",
            "Eine Weile keinen Angriff beginnen.",
            "No empezar ningún ataque durante un tiempo.",
            "Ne lancer aucune attaque pendant un moment.",
            "Некоторое время не нападать.",
            "一段时间内不发动进攻。",
            "Przez jakiś czas nie zaczyna ataku.",
        ],
    },
    ActWords {
        it: Act::Retreat,
        name: "retreat",
        of: Of::Nothing,
        n: None,
        minutes: None,
        games: S4,
        text: ["Call the soldiers back", "Soldaten zurückrufen", "Llamar a retirada", "Rappeler les soldats", "Отозвать солдат", "召回士兵", "Odwołaj żołnierzy"],
        help: [
            "Break off its own attack; the soldiers go home.",
            "Den eigenen Angriff abbrechen; die Soldaten gehen nach Hause.",
            "Abandonar su ataque; los soldados vuelven a casa.",
            "Interrompre son attaque ; les soldats rentrent.",
            "Прервать своё нападение; солдаты идут домой.",
            "中止进攻，士兵返回。",
            "Przerywa własny atak; żołnierze wracają do domu.",
        ],
    },
    ActWords {
        it: Act::Build,
        name: "build",
        of: Of::Building,
        n: how_many(20, 1),
        minutes: None,
        games: BOTH,
        text: ["Build more", "Zusätzlich bauen", "Construir más", "Construire en plus", "Построить ещё", "增建", "Zbuduj więcej"],
        help: [
            "So many more of a building than it has now, before everything else.",
            "So viele mehr von einem Gebäude, als sie jetzt hat, vor allem anderen.",
            "Tantos más de un edificio de los que tiene ahora, antes que nada.",
            "Autant de plus d'un bâtiment que ce qu'elle a maintenant, avant tout le reste.",
            "На столько больше таких зданий, чем есть сейчас, прежде всего остального.",
            "比现有数量再多建这么多，优先于其他一切。",
            "O tyle budynków więcej, niż ma teraz, przed wszystkim innym.",
        ],
    },
    ActWords {
        it: Act::Expand,
        name: "expand",
        of: Of::Nothing,
        n: how_many(10, 1),
        minutes: None,
        games: BOTH,
        text: ["Take new land", "Neues Land nehmen", "Tomar nuevas tierras", "Prendre de nouvelles terres", "Занять новые земли", "占领新土地", "Zajmij nową ziemię"],
        help: [
            "Build towers at the border at once.",
            "Sofort Türme an der Grenze bauen.",
            "Construir torres en la frontera de inmediato.",
            "Construire tout de suite des tours à la frontière.",
            "Сразу строить башни у границы.",
            "立即在边境建造塔楼。",
            "Natychmiast buduje wieże na granicy.",
        ],
    },
    ActWords {
        it: Act::TearDown,
        name: "tear-down",
        of: Of::Building,
        n: how_many(10, 1),
        minutes: None,
        games: BOTH,
        text: ["Tear down", "Abreißen", "Derribar", "Démolir", "Снести", "拆除", "Rozbierz"],
        help: [
            "Tear down some buildings of a kind, the newest first. The last one stays.",
            "Einige Gebäude einer Art abreißen, die neuesten zuerst. Das letzte bleibt stehen.",
            "Derribar algunos edificios de un tipo, primero los más nuevos. El último se queda.",
            "Démolir quelques bâtiments d'un type, les plus récents d'abord. Le dernier reste.",
            "Снести несколько зданий одного вида, сначала новейшие. Последнее остаётся.",
            "拆除若干同类建筑，从最新的开始。保留最后一座。",
            "Rozbiera kilka budynków jednego rodzaju, najpierw najnowsze. Ostatni zostaje.",
        ],
    },
    ActWords {
        it: Act::First,
        name: "first",
        of: Of::Good,
        n: None,
        minutes: None,
        games: BOTH,
        text: ["Carry this first", "Zuerst tragen", "Llevar esto primero", "Porter ceci d'abord", "Носить это первым", "优先搬运", "Noś to najpierw"],
        help: [
            "Put a good at the top of the transport order.",
            "Eine Ware an die Spitze der Transportreihenfolge setzen.",
            "Poner una mercancía en lo alto del orden de transporte.",
            "Mettre une marchandise en tête de l'ordre de transport.",
            "Поставить товар первым в порядке перевозки.",
            "将某种货物排到运输顺序的最前面。",
            "Daje towar na samą górę kolejności transportu.",
        ],
    },
    ActWords {
        it: Act::Mood,
        name: "mood",
        of: Of::Trait,
        n: Some(Number { unit: Unit::Count, from: -100, to: 100, step: 5, usual: 20, text: ["By how much", "Um wie viel", "Cuánto", "De combien", "На сколько", "幅度", "O ile"] }),
        minutes: minutes(10),
        games: BOTH,
        text: ["Change the character", "Charakter ändern", "Cambiar el carácter", "Changer de caractère", "Изменить характер", "改变性格", "Zmień charakter"],
        help: [
            "Raise or lower a trait for a while.",
            "Eine Eigenschaft für eine Weile erhöhen oder senken.",
            "Subir o bajar un rasgo durante un tiempo.",
            "Augmenter ou baisser un trait pendant un moment.",
            "На время повысить или понизить черту характера.",
            "在一段时间内提高或降低某项性格。",
            "Na jakiś czas podnosi lub obniża jedną cechę.",
        ],
    },
    ActWords {
        it: Act::Stage,
        name: "stage",
        of: Of::Stage,
        n: None,
        minutes: None,
        games: BOTH,
        text: ["Go to a stage", "Zu einer Phase gehen", "Ir a una fase", "Aller à une phase", "Перейти к этапу", "转到阶段", "Przejdź do etapu"],
        help: [
            "Go on with another stage of the plan, or with the next one.",
            "Mit einer anderen Phase des Plans weitermachen oder mit der nächsten.",
            "Seguir con otra fase del plan, o con la siguiente.",
            "Continuer avec une autre phase du plan, ou avec la suivante.",
            "Продолжить с другого этапа плана или со следующего.",
            "继续计划的另一阶段或下一阶段。",
            "Idzie dalej innym etapem planu albo następnym.",
        ],
    },
];

/// Whom to attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Whom {
    /// Where the fewest soldiers stand, whoever that is.
    #[default]
    Easiest,
    Weakest,
    Strongest,
    Nearest,
    /// This one, from 1. Only programs know numbers.
    Player(u8),
}

pub static WHOM: [(Whom, &str, Text); 4] = [
    (Whom::Easiest, "easiest", ["the worst guarded tower", "den schwächsten Turm", "la torre peor vigilada", "la tour la moins gardée", "слабейшую башню", "防守最薄弱的塔楼", "najsłabiej strzeżoną wieżę"]),
    (Whom::Weakest, "weakest", ["the weakest enemy", "den schwächsten Gegner", "al enemigo más débil", "l'ennemi le plus faible", "слабейшего врага", "最弱的敌人", "najsłabszego wroga"]),
    (Whom::Strongest, "strongest", ["the strongest enemy", "den stärksten Gegner", "al enemigo más fuerte", "l'ennemi le plus fort", "сильнейшего врага", "最强的敌人", "najsilniejszego wroga"]),
    (Whom::Nearest, "nearest", ["the nearest enemy", "den nächsten Gegner", "al enemigo más cercano", "l'ennemi le plus proche", "ближайшего врага", "最近的敌人", "najbliższego wroga"]),
];

impl Whom {
    pub fn named(name: &str) -> Option<Whom> {
        WHOM.iter().find(|w| w.1 == name).map(|w| w.0)
    }

    pub fn name(self) -> &'static str {
        WHOM.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }

    pub fn text(self, language: &str) -> &'static str {
        WHOM.iter().find(|w| w.0 == self).map_or("", |w| say(&w.2, language))
    }
}

// ------------------------------------------------------------------ buildings and goods

/// Goods that a land can have ([`Of::Ground`]), and whether anybody sees them there. In the
/// order of the resources of Settlers IV.
pub static GROUND: [(&str, bool); 7] = [("fish", true), ("coal", false), ("iron-ore", false), ("gold-ore", false), ("sulfur", false), ("stone", true), ("log", true)];

// ------------------------------------------------------------------ what a stage wants

/// Besides buildings a stage can want soldiers and land.
pub const SOLDIERS: &str = "soldiers";
pub const LAND: &str = "land";

/// Name, unit, most, step, usual, text, help.
pub static GOALS: [(&str, Unit, i64, i64, i64, Text, Text); 2] = [
    (
        SOLDIERS,
        Unit::Count,
        1000,
        10,
        60,
        ["Soldiers", "Soldaten", "Soldados", "Soldats", "Солдаты", "士兵", "Żołnierze"],
        [
            "Train until it has so many soldiers, then stop.",
            "Ausbilden, bis sie so viele Soldaten hat, dann aufhören.",
            "Entrenar hasta tener tantos soldados y entonces parar.",
            "Former jusqu'à avoir tant de soldats, puis arrêter.",
            "Обучать, пока не будет столько солдат, потом остановиться.",
            "训练到这么多士兵为止。",
            "Szkoli, aż będzie miał tylu żołnierzy, potem przestaje.",
        ],
    ),
    (
        LAND,
        Unit::Percent,
        2000,
        25,
        200,
        ["Land", "Land", "Tierra", "Terres", "Земля", "领土", "Ziemia"],
        [
            "Grow fast until it has so much land, in percent of the start; after that hardly at all.",
            "Schnell wachsen, bis sie so viel Land hat (in Prozent vom Anfang), danach kaum noch.",
            "Crecer rápido hasta tener tanta tierra, en porcentaje del inicio; después, apenas.",
            "S'étendre vite jusqu'à avoir tant de terres, en pourcentage du début ; ensuite presque plus.",
            "Быстро расти, пока не будет столько земли (в процентах от начала), затем почти не расти.",
            "快速扩张到这么多领土（相对开局的百分比），之后几乎不再扩张。",
            "Szybko rośnie, aż będzie miał tyle ziemi, w procentach początku; potem prawie wcale.",
        ],
    ),
];

// ------------------------------------------------------------------ why something did not work

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// No enemy it knows of.
    NoEnemy,
    /// Nobody can be sent.
    NoSoldiers,
    NoPlace,
    /// Nothing of this kind is there.
    Nothing,
    /// The game or the tribe does not have it.
    NotHere,
    /// The rules did not allow it.
    Refused,
    /// It is under way already.
    Already,
    /// It is to attack nobody.
    Peaceful,
}

pub static WHY: [(Why, Text); 8] = [
    (Why::NoEnemy, ["knows no enemy", "kennt keinen Gegner", "no conoce ningún enemigo", "ne connaît aucun ennemi", "не знает врагов", "没有已知敌人", "nie zna żadnego wroga"]),
    (Why::NoSoldiers, ["nobody to send", "niemand zum Schicken da", "no hay a quién enviar", "personne à envoyer", "некого послать", "无兵可派", "nie ma kogo wysłać"]),
    (Why::NoPlace, ["no place for it", "kein Platz dafür", "no hay sitio", "pas de place", "нет места", "没有位置", "nie ma na to miejsca"]),
    (Why::Nothing, ["there is none", "nichts davon da", "no hay ninguno", "il n'y en a pas", "ничего такого нет", "没有可用对象", "nie ma niczego takiego"]),
    (Why::NotHere, ["not in this game", "gibt es in diesem Spiel nicht", "no existe en este juego", "n'existe pas dans ce jeu", "нет в этой игре", "本游戏中没有", "nie ma tego w tej grze"]),
    (Why::Refused, ["the rules do not allow it", "die Regeln erlauben es nicht", "las reglas no lo permiten", "les règles ne le permettent pas", "правила не позволяют", "规则不允许", "zasady na to nie pozwalają"]),
    (Why::Peaceful, ["is to attack nobody", "soll niemanden angreifen", "no debe atacar a nadie", "ne doit attaquer personne", "не должен ни на кого нападать", "不得进攻任何人", "nie ma nikogo atakować"]),
    (Why::Already, ["already doing it", "ist schon dabei", "ya lo está haciendo", "c'est déjà en cours", "уже делает", "已在进行", "już to robi"]),
];

impl Why {
    pub fn text(self, language: &str) -> &'static str {
        WHY.iter().find(|w| w.0 == self).map_or("", |w| say(&w.1, language))
    }
}

// ------------------------------------------------------------------ finding them

impl Trait {
    pub fn named(name: &str) -> Option<Trait> {
        let name = today(Kind::Trait, name);
        TRAITS.iter().find(|t| t.name == name).map(|t| t.it)
    }
    pub fn words(self) -> &'static TraitWords {
        &TRAITS[self as usize]
    }
}

impl Ask {
    pub fn named(name: &str) -> Option<Ask> {
        let name = today(Kind::Ask, name);
        ASKS.iter().find(|a| a.name == name).map(|a| a.it)
    }
    pub fn words(self) -> &'static AskWords {
        &ASKS[self as usize]
    }
}

impl Act {
    pub fn named(name: &str) -> Option<Act> {
        let name = today(Kind::Deed, name);
        ACTS.iter().find(|a| a.name == name).map(|a| a.it)
    }
    pub fn words(self) -> &'static ActWords {
        &ACTS[self as usize]
    }
}

pub fn building_named(name: &str) -> Option<&'static Thing> {
    let name = today(Kind::Thing, name);
    BUILDINGS.iter().find(|t| t.name == name)
}

pub fn good_named(name: &str) -> Option<&'static Thing> {
    let name = today(Kind::Thing, name);
    GOODS.iter().find(|t| t.name == name)
}

/// Everything of a kind that one of these games has.
pub fn things(of: Of, games: &[GameId]) -> Vec<&'static Thing> {
    let here = |t: &&Thing| games.iter().any(|g| t.is_in(*g));
    match of {
        Of::Building => BUILDINGS.iter().filter(here).collect(),
        Of::Good => GOODS.iter().filter(here).collect(),
        Of::Ground => GROUND.iter().filter_map(|g| good_named(g.0)).filter(here).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The tables are found by position, and names are used once.
    #[test]
    fn tables_are_in_order() {
        assert!(TRAITS.iter().enumerate().all(|(i, t)| t.it as usize == i && Trait::named(t.name) == Some(t.it)));
        assert!(ASKS.iter().enumerate().all(|(i, t)| t.it as usize == i && Ask::named(t.name) == Some(t.it)));
        assert!(ACTS.iter().enumerate().all(|(i, t)| t.it as usize == i && Act::named(t.name) == Some(t.it)));
        for things in [&BUILDINGS[..], &GOODS[..]] {
            let names: BTreeSet<_> = things.iter().map(|t| t.name).collect();
            let numbers: BTreeSet<_> = things.iter().filter(|t| t.s4 != 0).map(|t| t.s4).collect();
            assert_eq!((names.len(), numbers.len()), (things.len(), things.iter().filter(|t| t.s4 != 0).count()));
            assert!(things.iter().all(|t| t.is_in(GameId::S4) || t.is_in(GameId::S2)), "nobody has it");
        }
        assert!(GROUND.iter().all(|g| good_named(g.0).is_some()));
        for a in &ASKS {
            assert!(a.from <= a.usual && a.usual <= a.to && a.step > 0, "{}", a.name);
        }
        for n in ACTS.iter().flat_map(|a| a.n.iter().chain(&a.minutes)) {
            assert!(n.from <= n.usual && n.usual <= n.to && n.step > 0);
        }
    }

    fn all_texts() -> Vec<&'static Text> {
        let mut all: Vec<&'static Text> = Vec::new();
        all.extend(TRAITS.iter().flat_map(|t| [&t.text, &t.help]));
        all.extend(ASKS.iter().flat_map(|t| [&t.text, &t.help]));
        all.extend(ACTS.iter().flat_map(|t| [&t.text, &t.help]));
        all.extend(WHOM.iter().map(|w| &w.2));
        all.extend(WHY.iter().map(|w| &w.1));
        all.extend(BUILDINGS.iter().chain(&GOODS).map(|t| &t.text));
        all.extend(GOALS.iter().flat_map(|g| [&g.5, &g.6]));
        all
    }

    /// Nothing is missing, and nothing slipped into another column.
    #[test]
    fn every_language_has_its_text() {
        for t in all_texts() {
            assert!(t.iter().all(|s| !s.trim().is_empty()), "{t:?}");
            let cyrillic = |s: &str| s.chars().any(|c| ('а'..='я').contains(&c.to_lowercase().next().unwrap_or(c)));
            let chinese = |s: &str| s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
            assert!(cyrillic(t[4]) && chinese(t[5]), "{t:?}");
            assert!(t[..4].iter().all(|s| !cyrillic(s) && !chinese(s)), "{t:?}");
        }
        assert_eq!([say(&TRAITS[0].text, "de-AT"), say(&TRAITS[0].text, "zh"), say(&TRAITS[0].text, "it")], ["Angriff", "进攻", "Attack"]);
    }
}
