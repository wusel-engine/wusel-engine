// SPDX-License-Identifier: GPL-3.0-or-later

//! What things are called in a match with the windows of Settlers II: what it has has its name, the rest the one in
//! Widelands' data, which is in the player's language already.

use wusel_formats_s2::content::{Building, Good, Job};

/// One text in every language, in the order of [`LANGUAGES`].
type Text = [&'static str; 7];

const LANGUAGES: [&str; 7] = ["en", "de", "es", "fr", "ru", "zh-Hans", "pl"];

/// The place of a language such as `de`, `de-AT` or `zh` in our lists; English for all others.
fn place(language: &str) -> usize {
    let short = |l: &str| l.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    LANGUAGES.iter().position(|l| l.eq_ignore_ascii_case(language)).or_else(|| LANGUAGES.iter().position(|l| short(l) == short(language))).unwrap_or(0)
}

pub fn good(good: Good, language: &str) -> Option<&'static str> {
    use Good::*;
    let text: Text = match good {
        Wood => ["Wood", "Holz", "Madera", "Bois", "Древесина", "木材", "Drewno"],
        Boards => ["Boards", "Bretter", "Tablas", "Planches", "Доски", "木板", "Deski"],
        Stones => ["Stones", "Steine", "Piedras", "Pierres", "Камни", "石头", "Kamień"],
        Coal => ["Coal", "Kohle", "Carbón", "Charbon", "Уголь", "煤", "Węgiel"],
        IronOre => ["Iron ore", "Eisenerz", "Mineral de hierro", "Minerai de fer", "Железная руда", "铁矿石", "Ruda żelaza"],
        Gold => ["Gold ore", "Golderz", "Mineral de oro", "Minerai d'or", "Золотая руда", "金矿石", "Ruda złota"],
        Iron => ["Iron", "Eisen", "Hierro", "Fer", "Железо", "铁", "Żelazo"],
        Water => ["Water", "Wasser", "Agua", "Eau", "Вода", "水", "Woda"],
        Fish => ["Fish", "Fisch", "Pescado", "Poisson", "Рыба", "鱼", "Ryby"],
        Meat => ["Meat", "Fleisch", "Carne", "Viande", "Мясо", "肉", "Mięso"],
        Grain => ["Grain", "Getreide", "Cereales", "Céréales", "Зерно", "谷物", "Ziarno"],
        Flour => ["Flour", "Mehl", "Harina", "Farine", "Мука", "面粉", "Mąka"],
        Bread => ["Bread", "Brot", "Pan", "Pain", "Хлеб", "面包", "Chleb"],
        Beer => ["Beer", "Bier", "Cerveza", "Bière", "Пиво", "啤酒", "Piwo"],
        Wine => ["Wine", "Wein", "Vino", "Vin", "Вино", "葡萄酒", "Wino"],
        Grapes => ["Grapes", "Trauben", "Uvas", "Raisins", "Виноград", "葡萄", "Winogrona"],
        Axe => ["Axe", "Axt", "Hacha", "Hache", "Топор", "斧头", "Topór"],
        Saw => ["Saw", "Säge", "Sierra", "Scie", "Пила", "锯子", "Piła"],
        PickAxe => ["Pick-axe", "Spitzhacke", "Pico", "Pioche", "Кирка", "镐", "Kilof"],
        Shovel => ["Shovel", "Schaufel", "Pala", "Pelle", "Лопата", "铲子", "Łopata"],
        Hammer => ["Hammer", "Hammer", "Martillo", "Marteau", "Молот", "锤子", "Młotek"],
        Tongs => ["Tongs", "Zange", "Tenazas", "Pinces", "Клещи", "火钳", "Szczypce"],
        Scythe => ["Scythe", "Sense", "Guadaña", "Faux", "Коса", "镰刀", "Kosa"],
        RodAndLine => ["Rod and line", "Angel", "Caña de pescar", "Canne à pêche", "Удочка", "钓竿", "Wędka"],
        Bow => ["Bow", "Bogen", "Arco", "Arc", "Лук", "弓", "Łuk"],
        Sword => ["Sword", "Schwert", "Espada", "Épée", "Меч", "剑", "Miecz"],
        _ => return None,
    };
    Some(text[place(language)])
}

pub fn building(building: Building, language: &str) -> Option<&'static str> {
    use Building::*;
    let text: Text = match building {
        Headquarters => ["Headquarters", "Hauptquartier", "Cuartel general", "Quartier général", "Штаб", "总部", "Kwatera główna"],
        Storehouse => ["Storehouse", "Lagerhaus", "Almacén", "Entrepôt", "Склад", "仓库", "Magazyn"],
        Harbor => ["Harbor", "Hafen", "Puerto", "Port", "Гавань", "港口", "Port"],
        Shipyard => ["Shipyard", "Werft", "Astillero", "Chantier naval", "Верфь", "造船厂", "Stocznia"],
        Charburner => ["Charburner", "Köhlerei", "Carbonero", "Charbonnier", "Углежог", "烧炭工", "Wypalarnia węgla"],
        Barracks => ["Barracks", "Baracke", "Barraca", "Baraque", "Барак", "营房", "Barak"],
        Guardhouse => ["Guardhouse", "Wachstube", "Cuerpo de guardia", "Corps de garde", "Караульня", "警卫室", "Wartownia"],
        Watchtower => ["Watchtower", "Wachturm", "Torre de vigilancia", "Tour de garde", "Сторожевая башня", "望楼", "Wieża strażnicza"],
        Fortress => ["Fortress", "Festung", "Fortaleza", "Forteresse", "Крепость", "要塞", "Forteca"],
        Woodcutter => ["Woodcutter", "Holzfäller", "Leñador", "Bûcheron", "Лесоруб", "伐木工", "Drwal"],
        Forester => ["Forester", "Förster", "Guardabosques", "Forestier", "Лесник", "护林员", "Leśnik"],
        Quarry => ["Quarry", "Steinbruch", "Cantera", "Carrière", "Каменоломня", "采石场", "Kamieniołom"],
        Sawmill => ["Sawmill", "Sägewerk", "Aserradero", "Scierie", "Лесопилка", "锯木厂", "Tartak"],
        CoalMine => ["Coal mine", "Kohlebergwerk", "Mina de carbón", "Mine de charbon", "Угольная шахта", "煤矿", "Kopalnia węgla"],
        IronMine => ["Iron mine", "Eisenbergwerk", "Mina de hierro", "Mine de fer", "Железный рудник", "铁矿", "Kopalnia żelaza"],
        GoldMine => ["Gold mine", "Goldbergwerk", "Mina de oro", "Mine d'or", "Золотой рудник", "金矿", "Kopalnia złota"],
        GraniteMine => ["Granite mine", "Granitbergwerk", "Mina de granito", "Mine de granit", "Гранитный рудник", "花岗岩矿", "Kopalnia granitu"],
        Fishery => ["Fishery", "Fischerei", "Pesquería", "Pêcherie", "Рыбак", "渔场", "Rybak"],
        Hunter => ["Hunter", "Jäger", "Cazador", "Chasseur", "Охотник", "猎人", "Myśliwy"],
        Well => ["Well", "Brunnen", "Pozo", "Puits", "Колодец", "水井", "Studnia"],
        Farm => ["Farm", "Bauernhof", "Granja", "Ferme", "Ферма", "农场", "Gospodarstwo"],
        Mill => ["Mill", "Mühle", "Molino", "Moulin", "Мельница", "磨坊", "Młyn"],
        Bakery => ["Bakery", "Bäckerei", "Panadería", "Boulangerie", "Пекарня", "面包房", "Piekarnia"],
        PigFarm => ["Pig farm", "Schweinezucht", "Granja de cerdos", "Porcherie", "Свиноферма", "养猪场", "Hodowla świń"],
        Brewery => ["Brewery", "Brauerei", "Cervecería", "Brasserie", "Пивоварня", "酿酒厂", "Browar"],
        Winery => ["Winery", "Kelterei", "Bodega", "Cave à vin", "Винодельня", "酒庄", "Tłocznia wina"],
        DonkeyBreeding => ["Donkey breeding", "Eselzucht", "Criadero de burros", "Élevage d'ânes", "Ослиная ферма", "驴场", "Hodowla osłów"],
        IronSmelter => ["Iron smelter", "Eisenschmelze", "Fundición de hierro", "Fonderie de fer", "Плавильня железа", "炼铁厂", "Huta żelaza"],
        Metalworks => ["Metalworks", "Schlosserei", "Herrería", "Serrurerie", "Слесарня", "金工坊", "Ślusarnia"],
        Armory => ["Armory", "Schmiede", "Armería", "Armurerie", "Оружейная", "武器铺", "Zbrojownia"],
        _ => return None,
    };
    Some(text[place(language)])
}

/// The same house as another one of its tribe, or as good as: it keeps its own name.
pub fn keeps_name(building: &str) -> bool {
    matches!(
        building,
        "marblemine" | "crystalmine" | "gold_digger_dwelling" | "micro_brewery" | "hunter_gatherers_hut" | "water_gatherers_hut" | "furnace" | "patrol_post" | "sentinel"
    )
}

pub fn job(job: Job, language: &str) -> Option<&'static str> {
    use Job::*;
    let text: Text = match job {
        Helper => ["Helper", "Träger", "Porteador", "Porteur", "Носильщик", "搬运工", "Tragarz"],
        Builder => ["Builder", "Bauarbeiter", "Constructor", "Constructeur", "Строитель", "建筑工", "Budowniczy"],
        Geologist => ["Geologist", "Geologe", "Geólogo", "Géologue", "Геолог", "地质学家", "Geolog"],
        Scout => ["Scout", "Späher", "Explorador", "Éclaireur", "Разведчик", "侦察兵", "Zwiadowca"],
        Shipwright => ["Shipwright", "Schiffsbauer", "Constructor naval", "Charpentier naval", "Корабел", "造船工", "Szkutnik"],
        Woodcutter => ["Woodcutter", "Holzfäller", "Leñador", "Bûcheron", "Лесоруб", "伐木工", "Drwal"],
        Forester => ["Forester", "Förster", "Guardabosques", "Forestier", "Лесник", "护林员", "Leśnik"],
        Carpenter => ["Carpenter", "Schreiner", "Carpintero", "Menuisier", "Плотник", "木匠", "Cieśla"],
        Stonemason => ["Stonemason", "Steinmetz", "Cantero", "Tailleur de pierre", "Каменотёс", "石匠", "Kamieniarz"],
        Miner => ["Miner", "Bergmann", "Minero", "Mineur", "Шахтёр", "矿工", "Górnik"],
        Fisher => ["Fisher", "Fischer", "Pescador", "Pêcheur", "Рыбак", "渔夫", "Rybak"],
        Hunter => ["Hunter", "Jäger", "Cazador", "Chasseur", "Охотник", "猎人", "Myśliwy"],
        Farmer => ["Farmer", "Bauer", "Granjero", "Fermier", "Фермер", "农夫", "Rolnik"],
        Winegrower => ["Winegrower", "Winzer", "Viticultor", "Vigneron", "Виноградарь", "葡萄农", "Winiarz"],
        Vintner => ["Vintner", "Kelterer", "Vinatero", "Caviste", "Винодел", "酿酒师", "Winiarz"],
        Miller => ["Miller", "Müller", "Molinero", "Meunier", "Мельник", "磨坊主", "Młynarz"],
        Baker => ["Baker", "Bäcker", "Panadero", "Boulanger", "Пекарь", "面包师", "Piekarz"],
        Brewer => ["Brewer", "Brauer", "Cervecero", "Brasseur", "Пивовар", "酿酒师傅", "Piwowar"],
        PigBreeder => ["Pig breeder", "Schweinezüchter", "Criador de cerdos", "Éleveur de porcs", "Свиновод", "养猪人", "Hodowca świń"],
        DonkeyBreeder => ["Donkey breeder", "Eselzüchter", "Criador de burros", "Éleveur d'ânes", "Ословод", "养驴人", "Hodowca osłów"],
        CharBurner => ["Charburner", "Köhler", "Carbonero", "Charbonnier", "Углежог", "烧炭工", "Węglarz"],
        IronFounder => ["Iron founder", "Eisengießer", "Fundidor", "Fondeur", "Литейщик", "铸铁工", "Hutnik"],
        Metalworker => ["Metalworker", "Schlosser", "Herrero", "Serrurier", "Слесарь", "金属工匠", "Ślusarz"],
        Armorer => ["Armorer", "Schmied", "Armero", "Armurier", "Оружейник", "军械匠", "Płatnerz"],
        _ => return None,
    };
    Some(text[place(language)])
}

/// Words that neither Settlers II nor Widelands' translations have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// How much of every good shall be there.
    Stocks,
    /// Nothing to see on this page.
    Nothing,
    Endless,
    Soldiers,
    SeaTravel,
    Help,
    /// A queue: more, less.
    Wanted,
    Priority,
    Workers,
    Missing,
    Coming,
    Stop,
    Enhance,
    TakeDown,
    Burn,
    /// Which soldiers a house likes best.
    Strong,
    Weak,
    AnySoldier,
    SendAway,
    Attack,
    Conquer,
    Destroy,
    All,
    None,
    Home,
    Land,
    AroundLeft,
    AroundRight,
    SendTo,
    Ports,
    Ships,
    Cargo,
    GiveUp,
    Makes,
    Needs,
    BuiltOf,
    Economy,
    // Before what cannot be taken back.
    AskTakeDown,
    AskEnhance,
    AskOtherSite,
    AskSink,
    AskHome,
    Resign,
    KeepWares,
    KeptWares,
    LostWares,
    WhenBuilt,
    StopBuilt,
    GatherBuilt,
    Builder,
    Luggage,
    NotThere,
    ShipsWanted,
    IdleBoats,
    DeadEnds,
    Rename,
    AskResign,
    // Trade with other players.
    Trade,
    NewOffer,
    OffersCame,
    OffersSent,
    Agreed,
    Partner,
    HowOften,
    NoEnd,
    YouGive,
    YouGet,
    EachTime,
    BothSides,
    TooMany,
    AcceptAt,
    Accept,
    Reject,
    Retract,
    NoMarket,
    MoveHere,
    Pause,
    Resume,
    Paused,
    Longer,
    EndTrade,
    AskEndTrade,
}

impl Word {
    pub fn get(self, language: &str) -> &'static str {
        use Word::*;
        let text: Text = match self {
            Stocks => ["Stocks to be kept", "Gewünschte Vorräte", "Existencias deseadas", "Réserves souhaitées", "Желаемые запасы", "目标库存", "Pożądane zapasy"],
            Nothing => ["There is nothing here yet.", "Hier gibt es noch nichts.", "Aquí todavía no hay nada.", "Il n'y a encore rien ici.", "Здесь пока ничего нет.", "这里还什么都没有。", "Tu jeszcze nic nie ma."],
            Endless => ["Work without end", "Ohne Ende arbeiten", "Trabajar sin fin", "Travailler sans fin", "Работать без конца", "不停工作", "Pracuj bez końca"],
            Soldiers => ["Soldiers", "Soldaten", "Soldados", "Soldats", "Солдаты", "士兵", "Żołnierze"],
            SeaTravel => ["Ships and harbors", "Schiffe und Häfen", "Barcos y puertos", "Navires et ports", "Корабли и гавани", "船只与港口", "Statki i porty"],
            Help => ["Help", "Hilfe", "Ayuda", "Aide", "Справка", "帮助", "Pomoc"],
            Wanted => ["Keep in store here", "Hier bereithalten", "Guardar aquí", "Garder ici", "Держать здесь", "在此存放", "Trzymaj tutaj"],
            Priority => ["Who gets it first", "Wer es zuerst bekommt", "Quién lo recibe primero", "Qui est servi d'abord", "Кто получит первым", "优先供应", "Kto dostanie pierwszy"],
            Workers => ["Workers", "Arbeiter", "Trabajadores", "Ouvriers", "Рабочие", "工人", "Robotnicy"],
            Missing => ["missing", "fehlt", "falta", "manque", "нет", "缺少", "brak"],
            Coming => ["on the way", "unterwegs", "en camino", "en route", "в пути", "在路上", "w drodze"],
            Stop => ["Stop work", "Arbeit einstellen", "Detener el trabajo", "Arrêter le travail", "Остановить работу", "停止工作", "Wstrzymaj pracę"],
            Enhance => ["Rebuild as: {}", "Ausbauen zu: {}", "Ampliar a: {}", "Agrandir en : {}", "Перестроить в: {}", "扩建为：{}", "Rozbuduj do: {}"],
            TakeDown => ["Take down, some of the material comes back", "Abbauen, ein Teil des Materials kommt zurück", "Desmontar, parte del material vuelve", "Démonter, une partie des matériaux revient", "Разобрать, часть материалов вернётся", "拆除并收回部分材料", "Rozbierz, część materiału wróci"],
            Burn => ["Burn down", "Abreißen", "Derribar", "Démolir", "Снести", "烧毁", "Zburz"],
            Strong => ["Prefer strong soldiers", "Starke Soldaten bevorzugen", "Preferir soldados fuertes", "Préférer les soldats forts", "Предпочитать сильных", "优先强兵", "Wybieraj silnych"],
            Weak => ["Prefer weak soldiers", "Schwache Soldaten bevorzugen", "Preferir soldados débiles", "Préférer les soldats faibles", "Предпочитать слабых", "优先弱兵", "Wybieraj słabych"],
            AnySoldier => ["Any soldiers", "Beliebige Soldaten", "Cualquier soldado", "N'importe quels soldats", "Любые солдаты", "任何士兵", "Dowolni żołnierze"],
            SendAway => ["Send away", "Fortschicken", "Despedir", "Renvoyer", "Отослать", "遣走", "Odeślij"],
            Attack => ["Attack", "Angriff", "Atacar", "Attaque", "Атака", "进攻", "Atak"],
            Conquer => ["Conquer", "Erobern", "Conquistar", "Conquérir", "Захватить", "占领", "Zdobądź"],
            Destroy => ["Destroy", "Zerstören", "Destruir", "Détruire", "Разрушить", "摧毁", "Zniszcz"],
            All => ["All", "Alle", "Todos", "Tous", "Все", "全部", "Wszyscy"],
            None => ["None", "Keiner", "Ninguno", "Aucun", "Никто", "无", "Nikt"],
            Home => ["Back home", "Zurück nach Hause", "Volver a casa", "Rentrer", "Домой", "返航", "Do domu"],
            Land => ["Build a harbor here", "Hier einen Hafen bauen", "Construir un puerto aquí", "Construire un port ici", "Построить гавань здесь", "在此建港", "Zbuduj tu port"],
            AroundLeft => ["Around the island, to the left", "Um die Insel, links herum", "Rodear la isla por la izquierda", "Autour de l'île, par la gauche", "Вокруг острова влево", "向左绕岛", "Wokół wyspy w lewo"],
            AroundRight => ["Around the island, to the right", "Um die Insel, rechts herum", "Rodear la isla por la derecha", "Autour de l'île, par la droite", "Вокруг острова вправо", "向右绕岛", "Wokół wyspy w prawo"],
            SendTo => ["Send to", "Schicken nach", "Enviar a", "Envoyer à", "Отправить в", "派往", "Wyślij do"],
            Ports => ["Harbors", "Häfen", "Puertos", "Ports", "Гавани", "港口", "Porty"],
            Ships => ["Ships", "Schiffe", "Barcos", "Navires", "Корабли", "船只", "Statki"],
            Cargo => ["Cargo", "Ladung", "Carga", "Cargaison", "Груз", "货物", "Ładunek"],
            GiveUp => ["Sink the ship", "Schiff versenken", "Hundir el barco", "Couler le navire", "Потопить корабль", "凿沉船只", "Zatop statek"],
            Makes => ["Makes", "Stellt her", "Produce", "Produit", "Производит", "产出", "Wytwarza"],
            Needs => ["Needs", "Braucht", "Necesita", "Utilise", "Нужно", "需要", "Potrzebuje"],
            BuiltOf => ["Built of", "Baukosten", "Se construye con", "Construit avec", "Строится из", "建造材料", "Budowane z"],
            Economy => ["Settlement", "Siedlung", "Asentamiento", "Colonie", "Поселение", "聚落", "Osada"],
            AskTakeDown => [
                "Shall the building be taken down? A builder comes and saves a part of the material. This cannot be undone.",
                "Soll das Gebäude abgebaut werden? Ein Bauarbeiter kommt und rettet einen Teil des Materials. Das lässt sich nicht rückgängig machen.",
                "¿Desmontar el edificio? Vendrá un constructor y salvará parte del material. Esto no se puede deshacer.",
                "Démonter le bâtiment ? Un constructeur vient et sauve une partie des matériaux. Cela ne peut pas être annulé.",
                "Разобрать здание? Придёт строитель и спасёт часть материалов. Это нельзя отменить.",
                "要拆除这座建筑吗？建筑工会来收回部分材料。此操作无法撤销。",
                "Rozebrać budynek? Przyjdzie budowniczy i uratuje część materiału. Tego nie można cofnąć.",
            ],
            AskEnhance => [
                "Shall the building be rebuilt? It does not work until the new one is finished. This cannot be undone.",
                "Soll das Gebäude ausgebaut werden? Bis das neue fertig ist, arbeitet hier niemand. Das lässt sich nicht rückgängig machen.",
                "¿Ampliar el edificio? No trabajará hasta que el nuevo esté terminado. Esto no se puede deshacer.",
                "Agrandir le bâtiment ? Il ne travaille plus jusqu'à ce que le nouveau soit terminé. Cela ne peut pas être annulé.",
                "Перестроить здание? Оно не будет работать, пока новое не готово. Это нельзя отменить.",
                "要扩建这座建筑吗？新建筑完工前它不会工作。此操作无法撤销。",
                "Rozbudować budynek? Nie będzie pracował, dopóki nowy nie zostanie ukończony. Tego nie można cofnąć.",
            ],
            AskOtherSite => [
                "Shall the better building be built here at once? That needs more material. This cannot be undone.",
                "Soll hier gleich das bessere Gebäude entstehen? Dafür wird mehr Material gebraucht. Das lässt sich nicht rückgängig machen.",
                "¿Construir aquí directamente el edificio mejor? Hace falta más material. Esto no se puede deshacer.",
                "Construire ici tout de suite le meilleur bâtiment ? Il faut plus de matériaux. Cela ne peut pas être annulé.",
                "Сразу построить здесь лучшее здание? Понадобится больше материалов. Это нельзя отменить.",
                "要在这里直接建造更好的建筑吗？这需要更多材料。此操作无法撤销。",
                "Zbudować tu od razu lepszy budynek? Potrzeba na to więcej materiału. Tego nie można cofnąć.",
            ],
            AskSink => [
                "Shall the ship be sunk? Everything on board is lost.",
                "Soll das Schiff versenkt werden? Alles an Bord geht verloren.",
                "¿Hundir el barco? Se pierde todo lo que lleva a bordo.",
                "Couler le navire ? Tout ce qui est à bord est perdu.",
                "Потопить корабль? Всё, что на борту, будет потеряно.",
                "要凿沉这艘船吗？船上的一切都会失去。",
                "Zatopić statek? Wszystko na pokładzie przepadnie.",
            ],
            AskHome => [
                "Shall the expedition end? The ship brings everything on board back to a harbor.",
                "Soll die Expedition beendet werden? Das Schiff bringt alles an Bord zurück in einen Hafen.",
                "¿Terminar la expedición? El barco devuelve todo lo que lleva a bordo a un puerto.",
                "Mettre fin à l'expédition ? Le navire ramène tout ce qui est à bord dans un port.",
                "Закончить экспедицию? Корабль отвезёт всё, что на борту, обратно в гавань.",
                "要结束远征吗？船会把船上的一切运回港口。",
                "Zakończyć wyprawę? Statek odwiezie wszystko z pokładu do portu.",
            ],
            Resign => ["Give up", "Aufgeben", "Rendirse", "Abandonner", "Сдаться", "认输", "Poddaj się"],
            KeepWares => ["Save the goods inside first", "Erst die Waren darin retten", "Salvar primero las mercancías que contiene", "Sauver d'abord les marchandises à l'intérieur", "Сначала спасти товары внутри", "先抢救里面的货物", "Najpierw uratuj towary w środku"],
            KeptWares => ["A builder carries them out, which takes longer.", "Ein Bauarbeiter trägt sie heraus, das dauert länger.", "Un constructor las saca, lo que tarda más.", "Un constructeur les sort, cela prend plus de temps.", "Строитель выносит их, это занимает больше времени.", "由建筑工搬出，需要更长时间。", "Budowniczy je wynosi, to trwa dłużej."],
            LostWares => ["They are lost.", "Sie gehen verloren.", "Se pierden.", "Elles sont perdues.", "Они пропадут.", "它们会丢失。", "Przepadną."],
            WhenBuilt => ["When it is finished", "Wenn es fertig ist", "Cuando esté terminado", "Quand il sera terminé", "Когда будет готово", "完工之后", "Gdy będzie gotowe"],
            StopBuilt => ["Do not begin to work", "Nicht mit der Arbeit beginnen", "No empezar a trabajar", "Ne pas commencer à travailler", "Не начинать работу", "不开始工作", "Nie zaczynaj pracy"],
            GatherBuilt => ["Prepare an expedition at once", "Gleich eine Expedition vorbereiten", "Preparar enseguida una expedición", "Préparer aussitôt une expédition", "Сразу готовить экспедицию", "立即准备远征", "Od razu przygotuj wyprawę"],
            Builder => ["Send the builder away", "Bauarbeiter fortschicken", "Despedir al constructor", "Renvoyer le constructeur", "Отослать строителя", "遣走建筑工", "Odeślij budowniczego"],
            Luggage => ["Goods and people to take along", "Waren und Leute zum Mitnehmen", "Mercancías y personas que llevar", "Marchandises et gens à emmener", "Товары и люди с собой", "随行的货物和人员", "Towary i ludzie do zabrania"],
            NotThere => ["Do not go there", "Nicht dorthin fahren", "No ir allí", "Ne pas y aller", "Не плыть туда", "不去那里", "Nie płyń tam"],
            ShipsWanted => ["Ships wanted", "Gewünschte Schiffe", "Barcos deseados", "Navires souhaités", "Нужно кораблей", "所需船只", "Pożądane statki"],
            IdleBoats => ["shall wait for work", "sollen auf Arbeit warten", "deben esperar trabajo", "doivent attendre du travail", "должны ждать работы", "待命数量", "mają czekać na pracę"],
            DeadEnds => ["Remove, with the dead ends of the roads", "Entfernen, mit den Sackgassen der Wege", "Quitar, con los caminos sin salida", "Enlever, avec les routes sans issue", "Убрать вместе с тупиками дорог", "拆除，连同断头路一起", "Usuń razem ze ślepymi drogami"],
            Rename => ["Give it another name", "Umbenennen", "Cambiar el nombre", "Renommer", "Переименовать", "重命名", "Zmień nazwę"],
            AskResign => [
                "Do you want to give up? All your buildings are destroyed, and you only watch from then on. This cannot be undone.",
                "Möchtest du aufgeben? Alle deine Gebäude werden zerstört, und du siehst danach nur noch zu. Das lässt sich nicht rückgängig machen.",
                "¿Quieres rendirte? Todos tus edificios se destruyen y a partir de entonces solo miras. Esto no se puede deshacer.",
                "Veux-tu abandonner ? Tous tes bâtiments sont détruits et tu ne fais plus que regarder. Cela ne peut pas être annulé.",
                "Хочешь сдаться? Все твои здания будут разрушены, и дальше ты будешь только смотреть. Это нельзя отменить.",
                "要认输吗？你的所有建筑都会被摧毁，此后你只能观看。此操作无法撤销。",
                "Chcesz się poddać? Wszystkie twoje budynki zostaną zniszczone i dalej będziesz tylko patrzeć. Tego nie można cofnąć.",
            ],
            Trade => ["Trade", "Handel", "Comercio", "Commerce", "Торговля", "贸易", "Handel"],
            NewOffer => ["Make an offer", "Ein Angebot machen", "Hacer una oferta", "Faire une offre", "Сделать предложение", "提出交易", "Złóż ofertę"],
            OffersCame => ["Offers to you", "Angebote an dich", "Ofertas para ti", "Offres pour toi", "Предложения тебе", "给你的提议", "Oferty dla ciebie"],
            OffersSent => ["Your offers", "Deine Angebote", "Tus ofertas", "Tes offres", "Твои предложения", "你的提议", "Twoje oferty"],
            Agreed => ["Agreed trades", "Vereinbarter Handel", "Comercio acordado", "Échanges convenus", "Действующие сделки", "已达成的交易", "Uzgodnione wymiany"],
            Partner => ["Trading partner", "Handelspartner", "Socio comercial", "Partenaire commercial", "Торговый партнёр", "贸易伙伴", "Partner handlowy"],
            HowOften => ["How many times", "Wie oft", "Cuántas veces", "Combien de fois", "Сколько раз", "次数", "Ile razy"],
            NoEnd => ["Without end", "Ohne Ende", "Sin fin", "Sans fin", "Без конца", "无限次", "Bez końca"],
            YouGive => ["You give", "Du gibst", "Tú das", "Tu donnes", "Ты отдаёшь", "你给出", "Dajesz"],
            YouGet => ["You receive", "Du bekommst", "Tú recibes", "Tu reçois", "Ты получаешь", "你得到", "Dostajesz"],
            EachTime => ["Goods each time", "Waren bei jedem Mal", "Mercancías cada vez", "Marchandises à chaque fois", "Товары за каждый раз", "每次的货物", "Towary za każdym razem"],
            BothSides => ["Choose goods for both sides.", "Wähle Waren für beide Seiten.", "Elige mercancías para ambas partes.", "Choisis des marchandises pour les deux côtés.", "Выбери товары для обеих сторон.", "请为双方选择货物。", "Wybierz towary dla obu stron."],
            TooMany => ["At most 100 goods on each side.", "Höchstens 100 Waren auf jeder Seite.", "Como máximo 100 mercancías por parte.", "Au plus 100 marchandises de chaque côté.", "Не больше 100 товаров с каждой стороны.", "每方最多 100 件货物。", "Najwyżej 100 towarów z każdej strony."],
            AcceptAt => ["Accept at this market", "An diesem Markt annehmen", "Aceptar en este mercado", "Accepter à ce marché", "Принять на этом рынке", "在这座市场接受", "Przyjmij na tym targu"],
            Accept => ["Accept", "Annehmen", "Aceptar", "Accepter", "Принять", "接受", "Przyjmij"],
            Reject => ["Reject", "Ablehnen", "Rechazar", "Refuser", "Отклонить", "拒绝", "Odrzuć"],
            Retract => ["Take the offer back", "Angebot zurückziehen", "Retirar la oferta", "Retirer l'offre", "Отозвать предложение", "撤回提议", "Wycofaj ofertę"],
            NoMarket => ["You need a market from which people can walk to the other one.", "Du brauchst einen Markt, von dem aus man zu Fuß zum anderen kommt.", "Necesitas un mercado desde el que se pueda ir a pie al otro.", "Il te faut un marché d'où l'on peut aller à pied à l'autre.", "Нужен рынок, от которого можно дойти пешком до другого.", "你需要一座能步行到对方市场的市场。", "Potrzebujesz targu, z którego można dojść pieszo do drugiego."],
            MoveHere => ["Move it to this market", "An diesen Markt verlegen", "Trasladarlo a este mercado", "Le déplacer vers ce marché", "Перенести на этот рынок", "移到这座市场", "Przenieś na ten targ"],
            Pause => ["Pause the trade", "Handel unterbrechen", "Pausar el comercio", "Suspendre l'échange", "Приостановить сделку", "暂停交易", "Wstrzymaj wymianę"],
            Resume => ["Go on with the trade", "Handel fortsetzen", "Continuar el comercio", "Reprendre l'échange", "Продолжить сделку", "继续交易", "Wznów wymianę"],
            Paused => ["Paused: {}", "Unterbrochen: {}", "En pausa: {}", "Suspendu : {}", "Приостановлено: {}", "已暂停：{}", "Wstrzymane: {}"],
            Longer => ["Go on longer", "Verlängern", "Prolongar", "Prolonger", "Продлить", "延长", "Przedłuż"],
            EndTrade => ["End the trade", "Handel beenden", "Terminar el comercio", "Mettre fin à l'échange", "Прекратить сделку", "终止交易", "Zakończ wymianę"],
            AskEndTrade => ["Shall this trade end at once, for both of you? This cannot be undone.", "Soll dieser Handel sofort enden, für euch beide? Das lässt sich nicht rückgängig machen.", "¿Terminar este comercio enseguida, para ambos? Esto no se puede deshacer.", "Mettre fin à cet échange tout de suite, pour vous deux ? Cela ne peut pas être annulé.", "Прекратить эту сделку сразу для вас обоих? Это нельзя отменить.", "要立即为双方终止这笔交易吗？此操作无法撤销。", "Zakończyć tę wymianę od razu, dla was obu? Tego nie można cofnąć."],
        };
        text[place(language)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages() {
        assert_eq!(good(Good::Wood, "de"), Some("Holz"));
        assert_eq!(good(Good::Wood, "zh"), Some("木材"));
        assert_eq!(good(Good::Wood, "it"), Some("Wood"));
        assert_eq!(building(Building::Harbor, "pl"), Some("Port"));
        assert_eq!(job(Job::Helper, "de-AT"), Some("Träger"));
        for language in LANGUAGES {
            assert!(Word::Enhance.get(language).contains("{}") && Word::Paused.get(language).contains("{}"));
        }
    }
}
