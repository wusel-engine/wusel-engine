//! The words of the example, read from the engine's own language files where
//! they exist, so that the pages are tried with real lengths.

use std::{collections::HashMap, fs, path::PathBuf};

pub const LANGUAGES: [&str; 7] = ["de", "en", "es", "fr", "ru", "zh-Hans", "pl"];

/// What no file has yet: key, then one text per language.
const OWN: [(&str, [&str; 7]); 46] = [
    ("campaigns", ["Kampagnen", "Campaigns", "Campañas", "Campagnes", "Кампании", "战役", "Kampanie"]),
    ("free", ["Freies Spiel", "Free play", "Partida libre", "Partie libre", "Свободная игра", "自由游戏", "Swobodna gra"]),
    ("ranked", ["Rangliste", "Ranked", "Clasificatorias", "Classement", "Рейтинг", "排位赛", "Ranking"]),
    ("editor", ["Karteneditor", "Map editor", "Editor de mapas", "Éditeur de cartes", "Редактор карт", "地图编辑器", "Edytor map"]),
    ("options", ["Einstellungen", "Settings", "Ajustes", "Réglages", "Настройки", "设置", "Ustawienia"]),
    ("quit", ["Beenden", "Quit", "Salir", "Quitter", "Выход", "退出", "Wyjście"]),
    ("go-on", ["Weiterspielen", "Continue", "Continuar", "Continuer", "Продолжить", "继续", "Graj dalej"]),
    (
        "go-on-note",
        ["Wikinger-Kampagne, Mission 7", "Viking campaign, mission 7", "Campaña vikinga, misión 7", "Campagne viking, mission 7", "Кампания викингов, миссия 7", "维京战役，第 7 关", "Kampania Wikingów, misja 7"],
    ),
    (
        "campaigns-help",
        [
            "Alle Kampagnen der vier Spiele, allein oder zusammen an einem Bildschirm.",
            "All campaigns of the four games, alone or together at one screen.",
            "Todas las campañas de los cuatro juegos, a solas o juntos en una pantalla.",
            "Toutes les campagnes des quatre jeux, seul ou ensemble devant un écran.",
            "Все кампании четырёх игр: в одиночку или вместе за одним экраном.",
            "四款游戏的全部战役，可以独自或在同一屏幕上一起游玩。",
            "Wszystkie kampanie czterech gier, samodzielnie lub razem przy jednym ekranie.",
        ],
    ),
    (
        "free-help",
        [
            "Eine Karte aussuchen und gegen Computer oder Freunde spielen.",
            "Pick a map and play against computers or friends.",
            "Elige un mapa y juega contra el ordenador o tus amigos.",
            "Choisis une carte et joue contre l'ordinateur ou des amis.",
            "Выберите карту и играйте против компьютера или друзей.",
            "选择地图，与电脑或朋友对战。",
            "Wybierz mapę i graj przeciw komputerowi lub znajomym.",
        ],
    ),
    (
        "ranked-help",
        [
            "Eins gegen eins gegen jemanden, der etwa gleich gut ist.",
            "One against one with somebody of about your strength.",
            "Uno contra uno con alguien de tu nivel.",
            "Un contre un face à quelqu'un de ton niveau.",
            "Один на один с соперником примерно вашего уровня.",
            "与水平相近的对手一对一。",
            "Jeden na jednego z kimś, kto gra mniej więcej tak samo dobrze.",
        ],
    ),
    (
        "editor-help",
        [
            "Eigene Karten bauen und mit anderen teilen.",
            "Build your own maps and share them.",
            "Crea tus propios mapas y compártelos.",
            "Crée tes propres cartes et partage-les.",
            "Создавайте свои карты и делитесь ими.",
            "制作并分享自己的地图。",
            "Buduj własne mapy i dziel się nimi z innymi.",
        ],
    ),
    ("all", ["Alle", "All", "Todos", "Tous", "Все", "全部", "Wszystkie"]),
    ("choose", ["Auswählen", "Choose", "Elegir", "Choisir", "Выбрать", "选择", "Wybierz"]),
    ("details", ["Mehr dazu", "Details", "Detalles", "Détails", "Подробнее", "详情", "Szczegóły"]),
    ("next-game", ["Nächstes Spiel", "Next game", "Otro juego", "Jeu suivant", "Другая игра", "下一款", "Następna gra"]),
    ("part", ["Bereich", "Part", "Sección", "Partie", "Раздел", "分类", "Część"]),
    ("missions", ["{ $done } von { $all } Missionen", "{ $done } of { $all } missions", "{ $done } de { $all } misiones", "{ $done } sur { $all } missions", "Миссии: { $done } из { $all }", "已完成 { $done }/{ $all } 关", "Misje: { $done } z { $all }"]),
    (
        "story",
        [
            "Nach einem langen Winter schickt der Rat *drei Schiffe* über das Meer. An der neuen Küste gibt es Holz und Stein im Überfluss, aber *kein Gold* und nur wenig Platz. Baue eine Siedlung, die den nächsten Winter übersteht, und finde heraus, wem die Feuer auf den Hügeln gehören.",
            "After a long winter the council sends *three ships* across the sea. The new coast has plenty of wood and stone, but *no gold* and little room. Build a settlement that lasts through the next winter, and find out whose fires burn on the hills.",
            "Tras un largo invierno, el consejo envía *tres barcos* al otro lado del mar. En la nueva costa abundan la madera y la piedra, pero *no hay oro* y queda poco sitio. Levanta un asentamiento que resista el próximo invierno y averigua de quién son las hogueras de las colinas.",
            "Après un long hiver, le conseil envoie *trois navires* de l'autre côté de la mer. La nouvelle côte regorge de bois et de pierre, mais il n'y a *pas d'or* et peu de place. Bâtis une colonie qui tiendra jusqu'au prochain printemps et découvre à qui sont les feux sur les collines.",
            "После долгой зимы совет отправляет за море *три корабля*. На новом берегу много дерева и камня, но *нет золота* и мало места. Постройте поселение, которое переживёт следующую зиму, и узнайте, чьи костры горят на холмах.",
            "漫长的冬天过后，议会派出*三艘船*横渡大海。新的海岸有丰富的木材和石料，但*没有黄金*，空间也很有限。建立一个能熬过下一个冬天的聚落，并查明山丘上的火光属于谁。",
            "Po długiej zimie rada wysyła za morze *trzy statki*. Na nowym wybrzeżu drewna i kamienia jest pod dostatkiem, ale *nie ma złota* i brakuje miejsca. Zbuduj osadę, która przetrwa następną zimę, i dowiedz się, do kogo należą ognie na wzgórzach.",
        ],
    ),
    ("player", ["Spieler", "Player", "Jugador", "Joueur", "Игрок", "玩家", "Gracz"]),
    ("tribe", ["Volk", "Tribe", "Pueblo", "Peuple", "Народ", "民族", "Plemię"]),
    ("team", ["Team", "Team", "Equipo", "Équipe", "Команда", "队伍", "Drużyna"]),
    ("device", ["Gerät", "Device", "Mando", "Manette", "Устройство", "设备", "Urządzenie"]),
    ("ready", ["Bereit", "Ready", "Listo", "Prêt", "Готов", "准备", "Gotowe"]),
    ("open", ["Frei", "Open", "Libre", "Libre", "Свободно", "空位", "Wolne"]),
    ("computer", ["Computer", "Computer", "Ordenador", "Ordinateur", "Компьютер", "电脑", "Komputer"]),
    ("start", ["Spiel starten", "Start game", "Empezar", "Lancer la partie", "Начать игру", "开始游戏", "Rozpocznij grę"]),
    ("hold-help", ["Halten, damit es niemand aus Versehen startet.", "Hold it, so that nobody starts by accident.", "Mantenlo pulsado para no empezar sin querer.", "Maintiens pour ne pas lancer par erreur.", "Удерживайте, чтобы не начать случайно.", "按住以免误触开始。", "Przytrzymaj, żeby nikt nie zaczął przez pomyłkę."]),
    ("keys", ["Tasten", "Controls", "Controles", "Commandes", "Управление", "按键", "Klawisze"]),
    ("press-key", ["Taste drücken …", "Press a key …", "Pulsa una tecla…", "Appuie sur une touche…", "Нажмите клавишу…", "请按键……", "Naciśnij klawisz …"]),
    ("k-build", ["Baumenü", "Build menu", "Menú de construcción", "Menu de construction", "Меню строительства", "建造菜单", "Menu budowy"]),
    ("k-stats", ["Statistik", "Statistics", "Estadísticas", "Statistiques", "Статистика", "统计", "Statystyki"]),
    ("k-map", ["Karte zeigen", "Show the map", "Mostrar el mapa", "Afficher la carte", "Показать карту", "显示地图", "Pokaż mapę"]),
    ("k-pause", ["Pause", "Pause", "Pausa", "Pause", "Пауза", "暂停", "Pauza"]),
    ("k-home", ["Zum Anfang springen", "Jump to the start", "Ir al inicio", "Aller au départ", "К начальной точке", "回到起点", "Skocz na początek"]),
    ("k-soldiers", ["Alle Soldaten auswählen", "Select all soldiers", "Elegir a todos los soldados", "Choisir tous les soldats", "Выбрать всех солдат", "选择所有士兵", "Zaznacz wszystkich żołnierzy"]),
    ("k-save", ["Schnell speichern", "Quick save", "Guardado rápido", "Sauvegarde rapide", "Быстрое сохранение", "快速保存", "Szybki zapis"]),
    ("k-load", ["Schnell laden", "Quick load", "Carga rápida", "Chargement rapide", "Быстрая загрузка", "快速读取", "Szybkie wczytanie"]),
    ("k-closer", ["Näher heran", "Closer", "Acercar", "Rapprocher", "Ближе", "放大", "Przybliż"]),
    ("k-farther", ["Weiter weg", "Farther away", "Alejar", "Éloigner", "Дальше", "缩小", "Oddal"]),
    ("k-faster", ["Schneller spielen", "Faster", "Más rápido", "Plus vite", "Быстрее", "加快", "Szybciej"]),
    ("k-slower", ["Langsamer spielen", "Slower", "Más lento", "Plus lentement", "Медленнее", "减慢", "Wolniej"]),
    ("k-chat", ["Nachricht schreiben", "Write a message", "Escribir un mensaje", "Écrire un message", "Написать сообщение", "发送消息", "Napisz wiadomość"]),
    ("k-photo", ["Bild speichern", "Save a picture", "Guardar una imagen", "Enregistrer une image", "Сохранить снимок", "保存图片", "Zapisz obraz"]),
    ("k-help", ["Womit diese Aktion ausgelöst wird.", "What triggers this action.", "Lo que activa esta acción.", "Ce qui déclenche cette action.", "Чем вызывается это действие.", "触发此操作的按键。", "Co wywołuje to działanie."]),
    ("reset", ["Alles zurücksetzen", "Reset everything", "Restablecer todo", "Tout réinitialiser", "Сбросить всё", "全部重置", "Przywróć wszystko"]),
];

pub struct Words {
    map: HashMap<String, String>,
}

/// A folder of the repository, from wherever the program was started.
pub fn folder(name: &str) -> Option<PathBuf> {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        if dir.join(name).is_dir() {
            return Some(dir.join(name));
        }
        if !dir.pop() {
            return None;
        }
    }
}

impl Words {
    pub fn load(language: &str) -> Words {
        let mut map = HashMap::new();
        for dir in ["crates/wusel-engine/i18n", "crates/wusel-catalog/i18n"] {
            let file = folder(dir).map(|d| d.join(format!("{language}.ftl")));
            let text = file.and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
            let mut key = String::new();
            for line in text.lines() {
                if line.starts_with([' ', '\t']) {
                    let v: &mut String = map.entry(key.clone()).or_default();
                    v.push(' ');
                    v.push_str(line.trim());
                } else if let Some((k, v)) = line.split_once('=').filter(|_| !line.starts_with('#')) {
                    key = k.trim().into();
                    map.insert(key.clone(), v.trim().into());
                }
            }
        }
        let n = LANGUAGES.iter().position(|l| *l == language).unwrap_or(1);
        for (k, all) in OWN {
            map.insert(k.into(), all[n].into());
        }
        Words { map }
    }

    pub fn has(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    pub fn get(&self, key: &str) -> &str {
        self.map.get(key).map_or("?", |s| s)
    }

    pub fn with(&self, key: &str, values: &[(&str, &str)]) -> String {
        values.iter().fold(self.get(key).to_string(), |s, (k, v)| s.replace(&format!("{{ ${k} }}"), v))
    }

    /// Keys that begin like this, sorted.
    pub fn keys(&self, begin: &str) -> Vec<String> {
        let mut all: Vec<String> = self.map.keys().filter(|k| k.starts_with(begin)).cloned().collect();
        all.sort();
        all
    }
}
