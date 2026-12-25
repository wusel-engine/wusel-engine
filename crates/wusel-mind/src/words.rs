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
use wusel_s2::data::{BuildingType, Good};

/// One text in every language, in the order of [`LANGUAGES`].
pub type Text = [&'static str; 6];

pub const LANGUAGES: [&str; 6] = ["en", "de", "es", "fr", "ru", "zh-Hans"];

/// A text in a language such as `de`, `de-AT` or `zh`; English for all others.
pub fn say(text: &Text, language: &str) -> &'static str {
    let short = |l: &str| l.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    let at = LANGUAGES.iter().position(|l| l.eq_ignore_ascii_case(language)).or_else(|| LANGUAGES.iter().position(|l| short(l) == short(language)));
    text[at.unwrap_or(0)]
}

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
            Unit::Minutes => say(&["min", "min", "min", "min", "мин", "分钟"], language),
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
        text: ["Attack", "Angriff", "Ataque", "Attaque", "Нападение", "进攻"],
        help: [
            "How early and how often it attacks. At 0 it never does by itself.",
            "Wie früh und wie oft sie angreift. Bei 0 tut sie es nie von selbst.",
            "Con qué rapidez y frecuencia ataca. Con 0 nunca lo hace por su cuenta.",
            "À partir de quand et à quelle fréquence elle attaque. À 0, jamais d'elle-même.",
            "Как рано и как часто он нападает. При 0 сам не нападает никогда.",
            "进攻的早晚和频率。为 0 时从不主动进攻。",
        ],
    },
    TraitWords {
        it: Trait::Defence,
        name: "defence",
        games: BOTH,
        text: ["Defence", "Verteidigung", "Defensa", "Défense", "Оборона", "防守"],
        help: [
            "How many soldiers stay at home when the others attack.",
            "Wie viele Soldaten zu Hause bleiben, wenn die anderen angreifen.",
            "Cuántos soldados se quedan en casa cuando los demás atacan.",
            "Combien de soldats restent à la maison quand les autres attaquent.",
            "Сколько солдат остаётся дома, когда другие нападают.",
            "其他士兵进攻时有多少士兵留守。",
        ],
    },
    TraitWords {
        it: Trait::Expansion,
        name: "expansion",
        games: BOTH,
        text: ["Expansion", "Ausbreitung", "Expansión", "Expansion", "Расширение", "扩张"],
        help: [
            "How fast it takes new land with towers.",
            "Wie schnell sie mit Türmen neues Land nimmt.",
            "Con qué rapidez toma nuevas tierras con torres.",
            "À quelle vitesse elle prend de nouvelles terres avec des tours.",
            "Как быстро он занимает новые земли башнями.",
            "用塔楼占领新土地的速度。",
        ],
    },
    TraitWords {
        it: Trait::Economy,
        name: "economy",
        games: BOTH,
        text: ["Economy", "Wirtschaft", "Economía", "Économie", "Хозяйство", "经济"],
        help: [
            "High: many building sites at once, weapons later. Low: weapons first.",
            "Hoch: viele Baustellen gleichzeitig, Waffen später. Niedrig: zuerst Waffen.",
            "Alto: muchas obras a la vez, armas más tarde. Bajo: primero las armas.",
            "Haut : beaucoup de chantiers à la fois, les armes plus tard. Bas : d'abord les armes.",
            "Много: много строек сразу, оружие позже. Мало: сначала оружие.",
            "高：同时开工多，武器较晚。低：武器优先。",
        ],
    },
    TraitWords {
        it: Trait::Risk,
        name: "risk",
        games: BOTH,
        text: ["Daring", "Wagemut", "Audacia", "Audace", "Смелость", "胆量"],
        help: [
            "High: attacks stronger enemies too. Low: only much weaker ones.",
            "Hoch: greift auch stärkere Gegner an. Niedrig: nur viel schwächere.",
            "Alto: ataca también a enemigos más fuertes. Bajo: solo a los mucho más débiles.",
            "Haut : attaque aussi des ennemis plus forts. Bas : seulement les bien plus faibles.",
            "Много: нападает и на более сильных. Мало: только на гораздо более слабых.",
            "高：也进攻更强的敌人。低：只进攻弱得多的敌人。",
        ],
    },
    TraitWords {
        it: Trait::Patience,
        name: "patience",
        games: BOTH,
        text: ["Patience", "Geduld", "Paciencia", "Patience", "Терпение", "耐心"],
        help: [
            "High: gathers a big army before it attacks. Low: goes with a few soldiers.",
            "Hoch: sammelt vor dem Angriff ein großes Heer. Niedrig: zieht mit wenigen Soldaten los.",
            "Alto: reúne un gran ejército antes de atacar. Bajo: parte con pocos soldados.",
            "Haut : rassemble une grande armée avant d'attaquer. Bas : part avec peu de soldats.",
            "Много: сначала собирает большое войско. Мало: идёт с горсткой солдат.",
            "高：先集结大军再进攻。低：少量士兵就出击。",
        ],
    },
    TraitWords {
        it: Trait::Magic,
        name: "magic",
        games: S4,
        text: ["Magic", "Magie", "Magia", "Magie", "Магия", "魔法"],
        help: [
            "From 60 on it wants temples early. Below 20 its priests cast no spells.",
            "Ab 60 will sie früh Tempel. Unter 20 zaubern ihre Priester nicht.",
            "Desde 60 quiere templos pronto. Por debajo de 20 sus sacerdotes no lanzan hechizos.",
            "Dès 60, elle veut vite des temples. Sous 20, ses prêtres ne lancent pas de sorts.",
            "От 60 рано строит храмы. Ниже 20 его жрецы не колдуют.",
            "60 以上会尽早建神庙。低于 20 时祭司不施法。",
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
        text: ["Playing time", "Spielzeit", "Tiempo de juego", "Temps de jeu", "Время игры", "游戏时间"],
        help: [
            "Minutes since the match began, at normal speed.",
            "Minuten seit Beginn der Partie, bei normaler Geschwindigkeit.",
            "Minutos desde el inicio de la partida, a velocidad normal.",
            "Minutes depuis le début de la partie, à vitesse normale.",
            "Минуты с начала партии при обычной скорости.",
            "自比赛开始以来的分钟数（正常速度）。",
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
        text: ["Time in this stage", "Zeit in dieser Phase", "Tiempo en esta fase", "Temps dans cette phase", "Время на этом этапе", "本阶段时间"],
        help: [
            "Minutes since the current stage of the plan began.",
            "Minuten seit Beginn der laufenden Phase des Plans.",
            "Minutos desde que empezó la fase actual del plan.",
            "Minutes depuis le début de la phase actuelle du plan.",
            "Минуты с начала текущего этапа плана.",
            "自计划当前阶段开始以来的分钟数。",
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
        text: ["The plan is at", "Der Plan ist bei", "El plan está en", "Le plan en est à", "План на этапе", "计划处于"],
        help: [
            "Whether a certain stage of the plan is the current one.",
            "Ob eine bestimmte Phase des Plans gerade läuft.",
            "Si una fase determinada del plan es la actual.",
            "Si une certaine phase du plan est en cours.",
            "Идёт ли сейчас определённый этап плана.",
            "计划的某个阶段是否正在进行。",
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
        text: ["Own soldiers", "Eigene Soldaten", "Soldados propios", "Soldats à soi", "Свои солдаты", "己方士兵"],
        help: [
            "All its soldiers, those in towers too.",
            "Alle ihre Soldaten, auch die in Türmen.",
            "Todos sus soldados, también los de las torres.",
            "Tous ses soldats, y compris ceux des tours.",
            "Все его солдаты, и те, что в башнях.",
            "它的全部士兵，包括塔楼里的。",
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
        text: ["Soldiers of the strongest enemy", "Soldaten des stärksten Gegners", "Soldados del rival más fuerte", "Soldats du plus fort ennemi", "Солдаты главного врага", "最强敌人的士兵"],
        help: [
            "As far as its people have seen them in the last minutes. With the cheat \"sees everything\" it knows all.",
            "Soweit ihre Leute sie in den letzten Minuten gesehen haben. Mit dem Vorteil „sieht alles“ kennt sie alle.",
            "Los que su gente ha visto en los últimos minutos. Con la ventaja «lo ve todo» los conoce a todos.",
            "Ceux que ses gens ont vus ces dernières minutes. Avec la triche « voit tout », elle les connaît tous.",
            "Насколько его люди видели их за последние минуты. С преимуществом «видит всё» знает всех.",
            "其人民在最近几分钟内看到的数量。拥有“全图可见”作弊时知道全部。",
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
        text: ["Own strength against the enemy", "Eigene Stärke gegen den Gegner", "Fuerza propia frente al enemigo", "Force face à l'ennemi", "Своя сила против врага", "与敌人的实力对比"],
        help: [
            "Its army in percent of the strongest enemy's: 100 is equal, 200 twice as strong. Counts only enemies it knows of.",
            "Ihr Heer in Prozent des stärksten gegnerischen: 100 ist gleich stark, 200 doppelt so stark. Zählt nur Gegner, von denen sie weiß.",
            "Su ejército en porcentaje del enemigo más fuerte: 100 es igual, 200 el doble. Solo cuenta a los enemigos que conoce.",
            "Son armée en pourcentage de celle de l'ennemi le plus fort : 100 = égale, 200 = double. Ne compte que les ennemis connus.",
            "Его войско в процентах от сильнейшего врага: 100 — равны, 200 — вдвое сильнее. Считаются только известные ему враги.",
            "其军队相当于最强敌人的百分比：100 为相等，200 为两倍。只计算已知的敌人。",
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
        text: ["Enemies on its land", "Gegner auf ihrem Land", "Enemigos en su tierra", "Ennemis sur ses terres", "Враги на его земле", "境内敌兵"],
        help: [
            "Enemy soldiers on its own land right now.",
            "Gegnerische Soldaten, die gerade auf ihrem Land stehen.",
            "Soldados enemigos que están ahora en su tierra.",
            "Soldats ennemis présents en ce moment sur ses terres.",
            "Вражеские солдаты, которые сейчас на его земле.",
            "此刻在其领土上的敌方士兵。",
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
        text: ["Its own attack is under way", "Eigener Angriff läuft", "Su ataque está en marcha", "Sa propre attaque est en cours", "Идёт его нападение", "己方正在进攻"],
        help: [
            "Its soldiers are on their way to an enemy, or fight there.",
            "Ihre Soldaten sind zu einem Gegner unterwegs oder kämpfen dort.",
            "Sus soldados van hacia un enemigo o luchan allí.",
            "Ses soldats marchent vers un ennemi ou s'y battent.",
            "Его солдаты идут к врагу или сражаются там.",
            "其士兵正赶往敌人处或在那里作战。",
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
        text: ["Peaceful for", "Ruhe seit", "En paz desde hace", "En paix depuis", "Спокойно уже", "和平持续"],
        help: [
            "Minutes since enemies were on its land or it attacked somebody.",
            "Minuten, seit Gegner auf ihrem Land waren oder sie jemanden angegriffen hat.",
            "Minutos desde que hubo enemigos en su tierra o atacó a alguien.",
            "Minutes depuis que des ennemis étaient sur ses terres ou qu'elle a attaqué quelqu'un.",
            "Минуты с тех пор, как враги были на его земле или он сам напал.",
            "自敌人入境或己方进攻以来的分钟数。",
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
        text: ["Towers lost", "Verlorene Türme", "Torres perdidas", "Tours perdues", "Потерянные башни", "失去的塔楼"],
        help: [
            "Its military buildings that fell in the last ten minutes.",
            "Ihre Militärgebäude, die in den letzten zehn Minuten gefallen sind.",
            "Sus edificios militares caídos en los últimos diez minutos.",
            "Ses bâtiments militaires tombés ces dix dernières minutes.",
            "Его военные здания, павшие за последние десять минут.",
            "最近十分钟内失守的己方军事建筑。",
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
        text: ["Towers conquered", "Eroberte Türme", "Torres conquistadas", "Tours conquises", "Захваченные башни", "攻占的塔楼"],
        help: [
            "Military buildings it took from others in the last ten minutes.",
            "Militärgebäude, die sie in den letzten zehn Minuten anderen abgenommen hat.",
            "Edificios militares que quitó a otros en los últimos diez minutos.",
            "Bâtiments militaires pris à d'autres ces dix dernières minutes.",
            "Военные здания, отнятые у других за последние десять минут.",
            "最近十分钟内从他人手中夺取的军事建筑。",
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
        text: ["Own land", "Eigenes Land", "Tierra propia", "Terres à soi", "Своя земля", "己方领土"],
        help: [
            "In percent of what it had at the start: 200 is twice as much.",
            "In Prozent von dem, was sie am Anfang hatte: 200 ist doppelt so viel.",
            "En porcentaje de lo que tenía al principio: 200 es el doble.",
            "En pourcentage de ce qu'elle avait au début : 200 = le double.",
            "В процентах от того, что было вначале: 200 — вдвое больше.",
            "相对开局时的百分比：200 为两倍。",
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
        text: ["Own land against the biggest enemy", "Land gegen den größten Gegner", "Tierra propia frente al mayor enemigo", "Terres face au plus grand ennemi", "Земля против главного врага", "与最大敌人的领土对比"],
        help: [
            "Its land in percent of the biggest enemy's, as far as its people have seen that.",
            "Ihr Land in Prozent von dem des größten Gegners, soweit ihre Leute es gesehen haben.",
            "Su tierra en porcentaje de la del mayor enemigo, según lo que su gente ha visto.",
            "Ses terres en pourcentage de celles du plus grand ennemi, d'après ce que ses gens ont vu.",
            "Его земля в процентах от земли крупнейшего врага, насколько его люди её видели.",
            "其领土相当于最大敌人的百分比（以其人民所见为准）。",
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
        text: ["Own military buildings", "Eigene Militärgebäude", "Edificios militares propios", "Bâtiments militaires à soi", "Свои военные здания", "己方军事建筑"],
        help: [
            "Finished towers, castles and the like with soldiers inside.",
            "Fertige Türme, Burgen und Ähnliches mit Soldaten darin.",
            "Torres, castillos y similares terminados y con soldados.",
            "Tours, châteaux et autres, terminés et occupés par des soldats.",
            "Готовые башни, замки и тому подобное с солдатами внутри.",
            "已建成并有士兵驻守的塔楼、城堡等。",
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
        text: ["Own buildings", "Eigene Gebäude", "Edificios propios", "Bâtiments à soi", "Свои здания", "己方建筑"],
        help: [
            "Finished buildings of one kind.",
            "Fertige Gebäude einer Art.",
            "Edificios terminados de un tipo.",
            "Bâtiments terminés d'un type.",
            "Готовые здания одного вида.",
            "某一种已建成的建筑。",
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
        text: ["Building sites", "Baustellen", "Obras", "Chantiers", "Стройки", "工地"],
        help: [
            "Buildings that have been begun but not finished.",
            "Gebäude, die angefangen, aber noch nicht fertig sind.",
            "Edificios empezados y aún sin terminar.",
            "Bâtiments commencés mais pas encore terminés.",
            "Начатые, но ещё не законченные здания.",
            "已开工但未完成的建筑。",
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
        text: ["Goods in stock", "Waren auf Lager", "Mercancías en almacén", "Marchandises en stock", "Товары на складе", "库存货物"],
        help: [
            "How much of one good lies ready for use.",
            "Wie viel von einer Ware bereitliegt.",
            "Cuánto hay disponible de una mercancía.",
            "Combien il reste d'une marchandise prête à l'emploi.",
            "Сколько одного товара лежит наготове.",
            "某种货物可用的数量。",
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
        text: ["Left in its land", "Noch in ihrem Land", "Queda en su tierra", "Reste dans ses terres", "Осталось в его земле", "领土中剩余"],
        help: [
            "How much of a raw material its land still has. Ore counts only with the cheat \"sees everything\".",
            "Wie viel von einem Rohstoff ihr Land noch hat. Erz zählt nur mit dem Vorteil „sieht alles“.",
            "Cuánta materia prima queda en su tierra. El mineral solo cuenta con la ventaja «lo ve todo».",
            "Combien d'une matière première il reste dans ses terres. Le minerai ne compte qu'avec la triche « voit tout ».",
            "Сколько сырья ещё есть в его земле. Руда считается только с преимуществом «видит всё».",
            "其领土中某种原料的剩余量。矿石仅在拥有“全图可见”作弊时计算。",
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
        text: ["Settlers without a trade", "Siedler ohne Beruf", "Colonos sin oficio", "Colons sans métier", "Поселенцы без профессии", "无职业的居民"],
        help: [
            "Carriers and helpers who could learn a trade or become soldiers.",
            "Träger und Helfer, die einen Beruf lernen oder Soldat werden könnten.",
            "Porteadores y ayudantes que podrían aprender un oficio o ser soldados.",
            "Porteurs et aides qui pourraient apprendre un métier ou devenir soldats.",
            "Носильщики и помощники, которые могли бы получить профессию или стать солдатами.",
            "可以学习职业或成为士兵的搬运工和帮手。",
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
        text: ["Enemies left", "Verbliebene Gegner", "Enemigos restantes", "Ennemis restants", "Осталось врагов", "剩余敌人"],
        help: [
            "Players of other teams who are still in the match.",
            "Spieler anderer Teams, die noch in der Partie sind.",
            "Jugadores de otros equipos que siguen en la partida.",
            "Joueurs d'autres équipes encore en jeu.",
            "Игроки других команд, которые ещё в игре.",
            "仍在比赛中的其他队伍的玩家。",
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
        text: ["Mana", "Mana", "Maná", "Mana", "Мана", "法力"],
        help: [
            "What its priests can spend on spells.",
            "Was ihre Priester für Zauber ausgeben können.",
            "Lo que sus sacerdotes pueden gastar en hechizos.",
            "Ce que ses prêtres peuvent dépenser en sorts.",
            "Что его жрецы могут потратить на заклинания.",
            "其祭司可用于施法的法力。",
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
        text: ["By chance", "Zufall", "Al azar", "Au hasard", "Случайно", "随机"],
        help: [
            "True in so many of a hundred cases, drawn anew each time the rule is looked at.",
            "Trifft in so vielen von hundert Fällen zu; bei jedem Blick auf die Regel neu gelost.",
            "Se cumple en tantos de cada cien casos; se sortea cada vez que se mira la regla.",
            "Vrai dans tant de cas sur cent, tiré au sort à chaque examen de la règle.",
            "Верно в стольких случаях из ста; жребий при каждой проверке правила.",
            "一百次中有这么多次成立，每次检查规则时重新抽取。",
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
    Some(Number { unit: Unit::Minutes, from: 1, to: 120, step: 1, usual, text: ["For", "Für", "Durante", "Pendant", "На", "持续"] })
}

const fn how_many(to: i64, usual: i64) -> Option<Number> {
    Some(Number { unit: Unit::Count, from: 1, to, step: 1, usual, text: ["How many", "Wie viele", "Cuántos", "Combien", "Сколько", "数量"] })
}

pub static ACTS: [ActWords; 9] = [
    ActWords {
        it: Act::Attack,
        name: "attack",
        of: Of::Enemy,
        n: Some(Number { unit: Unit::Percent, from: 10, to: 100, step: 10, usual: 70, text: ["Share of the army", "Anteil des Heeres", "Parte del ejército", "Part de l'armée", "Доля войска", "军队比例"] }),
        minutes: None,
        games: BOTH,
        text: ["Attack", "Angreifen", "Atacar", "Attaquer", "Напасть", "进攻"],
        help: [
            "Send soldiers to an enemy at once, however strong that enemy is.",
            "Sofort Soldaten zu einem Gegner schicken, wie stark er auch ist.",
            "Enviar soldados a un enemigo de inmediato, por fuerte que sea.",
            "Envoyer tout de suite des soldats vers un ennemi, si fort soit-il.",
            "Сразу послать солдат на врага, каким бы сильным он ни был.",
            "立即派兵进攻敌人，无论其强弱。",
        ],
    },
    ActWords {
        it: Act::Peace,
        name: "peace",
        of: Of::Nothing,
        n: None,
        minutes: minutes(10),
        games: BOTH,
        text: ["Keep the peace", "Frieden halten", "Mantener la paz", "Rester en paix", "Хранить мир", "保持和平"],
        help: [
            "Begin no attack for a while.",
            "Eine Weile keinen Angriff beginnen.",
            "No empezar ningún ataque durante un tiempo.",
            "Ne lancer aucune attaque pendant un moment.",
            "Некоторое время не нападать.",
            "一段时间内不发动进攻。",
        ],
    },
    ActWords {
        it: Act::Retreat,
        name: "retreat",
        of: Of::Nothing,
        n: None,
        minutes: None,
        games: S4,
        text: ["Call the soldiers back", "Soldaten zurückrufen", "Llamar a retirada", "Rappeler les soldats", "Отозвать солдат", "召回士兵"],
        help: [
            "Break off its own attack; the soldiers go home.",
            "Den eigenen Angriff abbrechen; die Soldaten gehen nach Hause.",
            "Abandonar su ataque; los soldados vuelven a casa.",
            "Interrompre son attaque ; les soldats rentrent.",
            "Прервать своё нападение; солдаты идут домой.",
            "中止进攻，士兵返回。",
        ],
    },
    ActWords {
        it: Act::Build,
        name: "build",
        of: Of::Building,
        n: how_many(20, 1),
        minutes: None,
        games: BOTH,
        text: ["Build more", "Zusätzlich bauen", "Construir más", "Construire en plus", "Построить ещё", "增建"],
        help: [
            "So many more of a building than it has now, before everything else.",
            "So viele mehr von einem Gebäude, als sie jetzt hat, vor allem anderen.",
            "Tantos más de un edificio de los que tiene ahora, antes que nada.",
            "Autant de plus d'un bâtiment que ce qu'elle a maintenant, avant tout le reste.",
            "На столько больше таких зданий, чем есть сейчас, прежде всего остального.",
            "比现有数量再多建这么多，优先于其他一切。",
        ],
    },
    ActWords {
        it: Act::Expand,
        name: "expand",
        of: Of::Nothing,
        n: how_many(10, 1),
        minutes: None,
        games: BOTH,
        text: ["Take new land", "Neues Land nehmen", "Tomar nuevas tierras", "Prendre de nouvelles terres", "Занять новые земли", "占领新土地"],
        help: [
            "Build towers at the border at once.",
            "Sofort Türme an der Grenze bauen.",
            "Construir torres en la frontera de inmediato.",
            "Construire tout de suite des tours à la frontière.",
            "Сразу строить башни у границы.",
            "立即在边境建造塔楼。",
        ],
    },
    ActWords {
        it: Act::TearDown,
        name: "tear-down",
        of: Of::Building,
        n: how_many(10, 1),
        minutes: None,
        games: BOTH,
        text: ["Tear down", "Abreißen", "Derribar", "Démolir", "Снести", "拆除"],
        help: [
            "Tear down some buildings of a kind, the newest first. The last one stays.",
            "Einige Gebäude einer Art abreißen, die neuesten zuerst. Das letzte bleibt stehen.",
            "Derribar algunos edificios de un tipo, primero los más nuevos. El último se queda.",
            "Démolir quelques bâtiments d'un type, les plus récents d'abord. Le dernier reste.",
            "Снести несколько зданий одного вида, сначала новейшие. Последнее остаётся.",
            "拆除若干同类建筑，从最新的开始。保留最后一座。",
        ],
    },
    ActWords {
        it: Act::First,
        name: "first",
        of: Of::Good,
        n: None,
        minutes: None,
        games: BOTH,
        text: ["Carry this first", "Zuerst tragen", "Llevar esto primero", "Porter ceci d'abord", "Носить это первым", "优先搬运"],
        help: [
            "Put a good at the top of the transport order.",
            "Eine Ware an die Spitze der Transportreihenfolge setzen.",
            "Poner una mercancía en lo alto del orden de transporte.",
            "Mettre une marchandise en tête de l'ordre de transport.",
            "Поставить товар первым в порядке перевозки.",
            "将某种货物排到运输顺序的最前面。",
        ],
    },
    ActWords {
        it: Act::Mood,
        name: "mood",
        of: Of::Trait,
        n: Some(Number { unit: Unit::Count, from: -100, to: 100, step: 5, usual: 20, text: ["By how much", "Um wie viel", "Cuánto", "De combien", "На сколько", "幅度"] }),
        minutes: minutes(10),
        games: BOTH,
        text: ["Change the character", "Charakter ändern", "Cambiar el carácter", "Changer de caractère", "Изменить характер", "改变性格"],
        help: [
            "Raise or lower a trait for a while.",
            "Eine Eigenschaft für eine Weile erhöhen oder senken.",
            "Subir o bajar un rasgo durante un tiempo.",
            "Augmenter ou baisser un trait pendant un moment.",
            "На время повысить или понизить черту характера.",
            "在一段时间内提高或降低某项性格。",
        ],
    },
    ActWords {
        it: Act::Stage,
        name: "stage",
        of: Of::Stage,
        n: None,
        minutes: None,
        games: BOTH,
        text: ["Go to a stage", "Zu einer Phase gehen", "Ir a una fase", "Aller à une phase", "Перейти к этапу", "转到阶段"],
        help: [
            "Go on with another stage of the plan, or with the next one.",
            "Mit einer anderen Phase des Plans weitermachen oder mit der nächsten.",
            "Seguir con otra fase del plan, o con la siguiente.",
            "Continuer avec une autre phase du plan, ou avec la suivante.",
            "Продолжить с другого этапа плана или со следующего.",
            "继续计划的另一阶段或下一阶段。",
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
}

pub static WHOM: [(Whom, &str, Text); 4] = [
    (Whom::Easiest, "easiest", ["the worst guarded tower", "den schwächsten Turm", "la torre peor vigilada", "la tour la moins gardée", "слабейшую башню", "防守最薄弱的塔楼"]),
    (Whom::Weakest, "weakest", ["the weakest enemy", "den schwächsten Gegner", "al enemigo más débil", "l'ennemi le plus faible", "слабейшего врага", "最弱的敌人"]),
    (Whom::Strongest, "strongest", ["the strongest enemy", "den stärksten Gegner", "al enemigo más fuerte", "l'ennemi le plus fort", "сильнейшего врага", "最强的敌人"]),
    (Whom::Nearest, "nearest", ["the nearest enemy", "den nächsten Gegner", "al enemigo más cercano", "l'ennemi le plus proche", "ближайшего врага", "最近的敌人"]),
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

/// A building or a good.
pub struct Thing {
    pub name: &'static str,
    pub text: Text,
    /// Its number in Settlers IV, 0 if that game does not have it.
    pub s4: u16,
    pub s2: Two,
}

/// What it is in Settlers II.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Two {
    No,
    Building(BuildingType),
    Good(Good),
}

impl Thing {
    pub fn is_in(&self, game: GameId) -> bool {
        match game {
            GameId::S4 => self.s4 != 0,
            GameId::S2 => self.s2 != Two::No,
            _ => false,
        }
    }
}

/// The drink that a tribe of Settlers IV brews, with the farm for it: another building for each
/// tribe.
pub const S4_DRINK: u16 = 1000;

const fn building(name: &'static str, s4: u16, s2: Option<BuildingType>, text: Text) -> Thing {
    let s2 = match s2 {
        Some(b) => Two::Building(b),
        None => Two::No,
    };
    Thing { name, text, s4, s2 }
}

const fn good(name: &'static str, s4: u16, s2: Option<Good>, text: Text) -> Thing {
    let s2 = match s2 {
        Some(g) => Two::Good(g),
        None => Two::No,
    };
    Thing { name, text, s4, s2 }
}

use BuildingType as B;

pub static BUILDINGS: [Thing; 51] = [
    building("woodcutter", 1, Some(B::Woodcutter), ["Woodcutter", "Holzfäller", "Leñador", "Bûcheron", "Лесоруб", "伐木工"]),
    building("forester", 2, Some(B::Forester), ["Forester", "Förster", "Guardabosques", "Forestier", "Лесник", "护林员"]),
    building("sawmill", 3, Some(B::Sawmill), ["Sawmill", "Sägewerk", "Aserradero", "Scierie", "Лесопилка", "锯木厂"]),
    building("stonecutter", 4, Some(B::Quarry), ["Stonecutter", "Steinmetz", "Cantero", "Tailleur de pierre", "Каменотёс", "采石工"]),
    building("well", 5, Some(B::Well), ["Well", "Wasserwerk", "Pozo", "Puits", "Колодец", "水井"]),
    building("fisher", 6, Some(B::Fishery), ["Fisherman", "Fischer", "Pescador", "Pêcheur", "Рыбак", "渔夫"]),
    building("hunter", 7, Some(B::Hunter), ["Hunter", "Jäger", "Cazador", "Chasseur", "Охотник", "猎人"]),
    building("farm", 11, Some(B::Farm), ["Grain farm", "Getreidefarm", "Granja de cereales", "Ferme céréalière", "Зерновая ферма", "谷物农场"]),
    building("mill", 9, Some(B::Mill), ["Mill", "Mühle", "Molino", "Moulin", "Мельница", "磨坊"]),
    building("bakery", 10, Some(B::Bakery), ["Bakery", "Bäckerei", "Panadería", "Boulangerie", "Пекарня", "面包房"]),
    building("ranch", 12, Some(B::PigFarm), ["Animal farm", "Tierfarm", "Granja de animales", "Ferme d'élevage", "Скотный двор", "畜牧场"]),
    building("slaughterhouse", 8, Some(B::Slaughterhouse), ["Slaughterhouse", "Schlachthaus", "Matadero", "Abattoir", "Скотобойня", "屠宰场"]),
    building("drink", S4_DRINK, None, ["Drink for the temple", "Getränk für den Tempel", "Bebida para el templo", "Boisson pour le temple", "Напиток для храма", "神庙饮品"]),
    building("brewery", 0, Some(B::Brewery), ["Brewery", "Brauerei", "Cervecería", "Brasserie", "Пивоварня", "酿酒厂"]),
    building("coal-mine", 17, Some(B::CoalMine), ["Coal mine", "Kohlebergwerk", "Mina de carbón", "Mine de charbon", "Угольная шахта", "煤矿"]),
    building("iron-mine", 15, Some(B::IronMine), ["Iron mine", "Eisenbergwerk", "Mina de hierro", "Mine de fer", "Железный рудник", "铁矿"]),
    building("gold-mine", 16, Some(B::GoldMine), ["Gold mine", "Goldbergwerk", "Mina de oro", "Mine d'or", "Золотой рудник", "金矿"]),
    building("stone-mine", 14, Some(B::GraniteMine), ["Stone mine", "Steinbergwerk", "Mina de piedra", "Mine de pierre", "Каменный рудник", "石矿"]),
    building("sulfur-mine", 18, None, ["Sulfur mine", "Schwefelbergwerk", "Mina de azufre", "Mine de soufre", "Серный рудник", "硫磺矿"]),
    building("charcoal-maker", 25, Some(B::Charburner), ["Charcoal maker", "Köhler", "Carbonero", "Charbonnier", "Углежог", "烧炭工"]),
    building("iron-smelter", 20, Some(B::IronSmelter), ["Iron smelter", "Eisenschmelze", "Fundición de hierro", "Fonderie de fer", "Плавильня железа", "炼铁厂"]),
    building("gold-smelter", 19, None, ["Gold smelter", "Goldschmelze", "Fundición de oro", "Fonderie d'or", "Золотоплавильня", "炼金厂"]),
    building("mint", 0, Some(B::Mint), ["Mint", "Münzprägerei", "Casa de la moneda", "Hôtel des monnaies", "Монетный двор", "铸币厂"]),
    building("toolsmith", 21, Some(B::Metalworks), ["Toolsmith", "Werkzeugschmiede", "Herrería de herramientas", "Forge d'outils", "Кузница инструментов", "工具铺"]),
    building("weaponsmith", 22, Some(B::Armory), ["Weaponsmith", "Waffenschmiede", "Armería", "Forge d'armes", "Оружейная кузница", "武器铺"]),
    building("barracks", 24, None, ["Barracks", "Kaserne", "Cuartel", "Caserne", "Казарма", "兵营"]),
    building("siege-workshop", 23, None, ["Vehicle hall", "Fahrzeughalle", "Taller de vehículos", "Atelier de véhicules", "Мастерская машин", "战车工坊"]),
    building("ammo-maker", 28, None, ["Ammunition maker", "Munitionsmacher", "Fabricante de munición", "Fabricant de munitions", "Мастер боеприпасов", "弹药工"]),
    building("catapult", 0, Some(B::Catapult), ["Catapult", "Katapult", "Catapulta", "Catapulte", "Катапульта", "投石机"]),
    building("healer", 27, None, ["Healer", "Heiler", "Curandero", "Guérisseur", "Лекарь", "治疗师"]),
    building("home-small", 40, None, ["Small residence", "Kleines Wohnhaus", "Casa pequeña", "Petite maison", "Малый дом", "小型住宅"]),
    building("home", 41, None, ["Medium residence", "Mittleres Wohnhaus", "Casa mediana", "Maison moyenne", "Средний дом", "中型住宅"]),
    building("home-big", 42, None, ["Large residence", "Großes Wohnhaus", "Casa grande", "Grande maison", "Большой дом", "大型住宅"]),
    building("temple-small", 43, None, ["Small temple", "Kleiner Tempel", "Templo pequeño", "Petit temple", "Малый храм", "小神庙"]),
    building("temple-big", 44, None, ["Large temple", "Großer Tempel", "Templo grande", "Grand temple", "Большой храм", "大神庙"]),
    building("storehouse", 34, Some(B::Storehouse), ["Storehouse", "Lager", "Almacén", "Entrepôt", "Склад", "仓库"]),
    building("market", 33, None, ["Market place", "Marktplatz", "Mercado", "Marché", "Рынок", "市场"]),
    building("donkey-farm", 0, Some(B::DonkeyBreeder), ["Donkey breeder", "Eselzucht", "Criadero de burros", "Élevage d'ânes", "Ослиная ферма", "驴场"]),
    building("harbour", 0, Some(B::HarborBuilding), ["Harbour", "Hafen", "Puerto", "Port", "Гавань", "港口"]),
    building("shipyard", 0, Some(B::Shipyard), ["Shipyard", "Werft", "Astillero", "Chantier naval", "Верфь", "造船厂"]),
    building("lookout", 45, Some(B::LookoutTower), ["Lookout tower", "Spähturm", "Atalaya", "Tour de guet", "Дозорная башня", "瞭望塔"]),
    building("tower", 46, None, ["Small tower", "Kleiner Turm", "Torre pequeña", "Petite tour", "Малая башня", "小塔楼"]),
    building("tower-big", 47, None, ["Large tower", "Großer Turm", "Torre grande", "Grande tour", "Большая башня", "大塔楼"]),
    building("castle", 48, None, ["Castle", "Burg", "Castillo", "Château", "Замок", "城堡"]),
    building("hut", 0, Some(B::Barracks), ["Military hut", "Baracke", "Barraca", "Baraque", "Барак", "营房"]),
    building("guardhouse", 0, Some(B::Guardhouse), ["Guardhouse", "Wachstube", "Cuerpo de guardia", "Corps de garde", "Караульня", "警卫室"]),
    building("watchtower", 0, Some(B::Watchtower), ["Watchtower", "Wachturm", "Torre de vigilancia", "Tour de garde", "Сторожевая башня", "望楼"]),
    building("fortress", 0, Some(B::Fortress), ["Fortress", "Festung", "Fortaleza", "Forteresse", "Крепость", "要塞"]),
    building("statue", 64, None, ["Ornament", "Zierde", "Adorno", "Ornement", "Украшение", "装饰"]),
    building("vineyard", 0, Some(B::Vineyard), ["Vineyard", "Weinberg", "Viñedo", "Vignoble", "Виноградник", "葡萄园"]),
    building("winery", 0, Some(B::Winery), ["Winery", "Kelterei", "Bodega", "Cave à vin", "Винодельня", "酒庄"]),
];

pub static GOODS: [Thing; 28] = [
    good("log", 22, Some(Good::Wood), ["Logs", "Stämme", "Troncos", "Rondins", "Брёвна", "原木"]),
    good("board", 7, Some(Good::Boards), ["Boards", "Bretter", "Tablas", "Planches", "Доски", "木板"]),
    good("stone", 32, Some(Good::Stones), ["Stones", "Steine", "Piedras", "Pierres", "Камни", "石头"]),
    good("fish", 11, Some(Good::Fish), ["Fish", "Fische", "Pescado", "Poisson", "Рыба", "鱼"]),
    good("grain", 16, Some(Good::Grain), ["Grain", "Getreide", "Cereales", "Céréales", "Зерно", "谷物"]),
    good("flour", 12, Some(Good::Flour), ["Flour", "Mehl", "Harina", "Farine", "Мука", "面粉"]),
    good("water", 36, Some(Good::Water), ["Water", "Wasser", "Agua", "Eau", "Вода", "水"]),
    good("bread", 9, Some(Good::Bread), ["Bread", "Brot", "Pan", "Pain", "Хлеб", "面包"]),
    good("meat", 24, Some(Good::Meat), ["Meat", "Fleisch", "Carne", "Viande", "Мясо", "肉"]),
    good("beer", 0, Some(Good::Beer), ["Beer", "Bier", "Cerveza", "Bière", "Пиво", "啤酒"]),
    good("coal", 10, Some(Good::Coal), ["Coal", "Kohle", "Carbón", "Charbon", "Уголь", "煤"]),
    good("iron-ore", 21, Some(Good::IronOre), ["Iron ore", "Eisenerz", "Mineral de hierro", "Minerai de fer", "Железная руда", "铁矿石"]),
    good("gold-ore", 15, Some(Good::Gold), ["Gold ore", "Golderz", "Mineral de oro", "Minerai d'or", "Золотая руда", "金矿石"]),
    good("sulfur", 33, None, ["Sulfur", "Schwefel", "Azufre", "Soufre", "Сера", "硫磺"]),
    good("iron", 20, Some(Good::Iron), ["Iron", "Eisen", "Hierro", "Fer", "Железо", "铁"]),
    good("gold", 14, None, ["Gold bars", "Goldbarren", "Lingotes de oro", "Lingots d'or", "Золотые слитки", "金条"]),
    good("coins", 0, Some(Good::Coins), ["Coins", "Münzen", "Monedas", "Pièces", "Монеты", "金币"]),
    good("sword", 34, Some(Good::Sword), ["Swords", "Schwerter", "Espadas", "Épées", "Мечи", "剑"]),
    good("shield", 0, Some(Good::ShieldRomans), ["Shields", "Schilde", "Escudos", "Boucliers", "Щиты", "盾牌"]),
    good("bow", 8, Some(Good::Bow), ["Bows", "Bögen", "Arcos", "Arcs", "Луки", "弓"]),
    good("armour", 3, None, ["Armour", "Rüstungen", "Armaduras", "Armures", "Доспехи", "盔甲"]),
    good("ammo", 2, None, ["Ammunition", "Munition", "Munición", "Munitions", "Боеприпасы", "弹药"]),
    good("axe", 4, Some(Good::Axe), ["Axes", "Äxte", "Hachas", "Haches", "Топоры", "斧头"]),
    good("saw", 28, Some(Good::Saw), ["Saws", "Sägen", "Sierras", "Scies", "Пилы", "锯子"]),
    good("pickaxe", 25, Some(Good::PickAxe), ["Pickaxes", "Spitzhacken", "Picos", "Pioches", "Кирки", "镐"]),
    good("shovel", 31, Some(Good::Shovel), ["Shovels", "Schaufeln", "Palas", "Pelles", "Лопаты", "铲子"]),
    good("hammer", 18, Some(Good::Hammer), ["Hammers", "Hämmer", "Martillos", "Marteaux", "Молоты", "锤子"]),
    good("scythe", 29, Some(Good::Scythe), ["Scythes", "Sensen", "Guadañas", "Faux", "Косы", "镰刀"]),
];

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
        ["Soldiers", "Soldaten", "Soldados", "Soldats", "Солдаты", "士兵"],
        [
            "Train until it has so many soldiers, then stop.",
            "Ausbilden, bis sie so viele Soldaten hat, dann aufhören.",
            "Entrenar hasta tener tantos soldados y entonces parar.",
            "Former jusqu'à avoir tant de soldats, puis arrêter.",
            "Обучать, пока не будет столько солдат, потом остановиться.",
            "训练到这么多士兵为止。",
        ],
    ),
    (
        LAND,
        Unit::Percent,
        2000,
        25,
        200,
        ["Land", "Land", "Tierra", "Terres", "Земля", "领土"],
        [
            "Grow fast until it has so much land, in percent of the start; after that hardly at all.",
            "Schnell wachsen, bis sie so viel Land hat (in Prozent vom Anfang), danach kaum noch.",
            "Crecer rápido hasta tener tanta tierra, en porcentaje del inicio; después, apenas.",
            "S'étendre vite jusqu'à avoir tant de terres, en pourcentage du début ; ensuite presque plus.",
            "Быстро расти, пока не будет столько земли (в процентах от начала), затем почти не расти.",
            "快速扩张到这么多领土（相对开局的百分比），之后几乎不再扩张。",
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
    (Why::NoEnemy, ["knows no enemy", "kennt keinen Gegner", "no conoce ningún enemigo", "ne connaît aucun ennemi", "не знает врагов", "没有已知敌人"]),
    (Why::NoSoldiers, ["nobody to send", "niemand zum Schicken da", "no hay a quién enviar", "personne à envoyer", "некого послать", "无兵可派"]),
    (Why::NoPlace, ["no place for it", "kein Platz dafür", "no hay sitio", "pas de place", "нет места", "没有位置"]),
    (Why::Nothing, ["there is none", "nichts davon da", "no hay ninguno", "il n'y en a pas", "ничего такого нет", "没有可用对象"]),
    (Why::NotHere, ["not in this game", "gibt es in diesem Spiel nicht", "no existe en este juego", "n'existe pas dans ce jeu", "нет в этой игре", "本游戏中没有"]),
    (Why::Refused, ["the rules do not allow it", "die Regeln erlauben es nicht", "las reglas no lo permiten", "les règles ne le permettent pas", "правила не позволяют", "规则不允许"]),
    (Why::Peaceful, ["is to attack nobody", "soll niemanden angreifen", "no debe atacar a nadie", "ne doit attaquer personne", "не должен ни на кого нападать", "不得进攻任何人"]),
    (Why::Already, ["already doing it", "ist schon dabei", "ya lo está haciendo", "c'est déjà en cours", "уже делает", "已在进行"]),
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
