//! Words the game's own files do not have, in all their languages: the names
//! of the goods and what belongs to conveniences and small views.

use crate::game::Good;
pub use wusel_formats_s3::gfx::Language;

macro_rules! words {
    ($($(#[$doc:meta])* $name:ident = $text:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Word { $($(#[$doc])* $name,)* }

        impl Word {
            pub const ALL: &'static [Self] = &[$(Self::$name,)*];

            /// All languages, in the order of [`Language::ALL`].
            fn all(self) -> &'static str {
                match self { $(Self::$name => $text,)* }
            }
        }
    };
}

words! {
    Map = "Karte|Map|Mappa|Carte|Mapa|Mapa|지도|地図",
    EnlargeMap = "Karte vergrößern|Enlarge the map|Ingrandisci la mappa|Agrandir la carte|Powiększ mapę|Ampliar el mapa|지도 확대|地図を拡大",
    CloseMap = "Große Karte schließen|Close the large map|Chiudi la mappa grande|Fermer la grande carte|Zamknij dużą mapę|Cerrar el mapa grande|큰 지도 닫기|大きな地図を閉じる",
    Selected = "Auswahl|Selection|Selezione|Sélection|Wybór|Selección|선택|選択",
    Settings = "Einstellungen|Settings|Impostazioni|Réglages|Ustawienia|Ajustes|설정|設定",
    Music = "Musik|Music|Musica|Musique|Muzyka|Música|음악|音楽",
    Effects = "Geräusche|Sounds|Suoni|Bruitages|Dźwięki|Sonidos|효과음|効果音",
    EdgeScroll = "Am Bildrand scrollen|Scroll at the edge|Scorri ai bordi|Défiler aux bords|Przewijaj przy krawędzi|Desplazar en el borde|가장자리 스크롤|画面端スクロール",
    On = "An|On|Sì|Oui|Tak|Sí|켜짐|オン",
    Off = "Aus|Off|No|Non|Nie|No|꺼짐|オフ",
    NextBuilding = "Nächstes Gebäude dieser Art|Next building of this kind|Prossimo edificio uguale|Bâtiment semblable suivant|Następny taki budynek|Siguiente edificio igual|같은 종류의 다음 건물|同じ種類の次の建物",
    Beds = "Schlafplätze|Beds|Posti letto|Lits|Miejsca do spania|Camas|침대|寝床",
    Civilians = "Zivilisten|Civilians|Civili|Civils|Cywile|Civiles|민간인|民間人",
    OtherJobs = "Andere Berufe|Other occupations|Altri mestieri|Autres métiers|Inne zawody|Otros oficios|다른 직업|その他の職業",
    Allies = "Bündnis|Alliance|Alleanza|Alliance|Sojusz|Alianza|동맹|同盟",
    OfferAlliance = "Bündnis anbieten|Offer an alliance|Proponi alleanza|Proposer une alliance|Zaproponuj sojusz|Ofrecer alianza|동맹 제안|同盟を申し込む",
    EndAlliance = "Bündnis beenden|End the alliance|Sciogli l'alleanza|Rompre l'alliance|Zerwij sojusz|Romper la alianza|동맹 파기|同盟を破棄",
    KeepWatching = "Weiter zuschauen|Keep watching|Continua a guardare|Continuer à regarder|Oglądaj dalej|Seguir mirando|계속 보기|観戦を続ける",
    Letters = "Buchstaben|Letters|Lettere|Lettres|Litery|Letras|글자|文字",
    OtherPictures = "Andere Grafik|Other graphics|Altra grafica|Autres graphismes|Inna grafika|Otros gráficos|다른 그래픽|別のグラフィック",
    AllSettings = "Alle Einstellungen|All settings|Tutte le impostazioni|Tous les réglages|Wszystkie ustawienia|Todos los ajustes|모든 설정|すべての設定",
    Chains = "Warenketten|Production chains|Catene di merci|Chaînes de production|Łańcuchy materiałów|Cadenas de producción|생산 사슬|生産の流れ",
    Standing = "Statistik der Partie|Match statistics|Statistiche della partita|Statistiques de la partie|Statystyka partii|Estadísticas de la partida|경기 통계|対戦の統計",
    Help = "Hilfe|Help|Aiuto|Aide|Pomoc|Ayuda|도움말|ヘルプ",
    MapLand = "Kleine Karte: was das Land zeigt|Small map: what the land shows|Mappa piccola: che cosa mostra il terreno|Petite carte : ce que montre le terrain|Mała mapa: co pokazuje teren|Mapa pequeño: qué muestra el terreno|작은 지도: 땅에 표시할 것|小さな地図：土地の表示",
    MapSettlers = "Kleine Karte: alle Siedler, nur Soldaten oder niemand|Small map: all settlers, only soldiers, or nobody|Mappa piccola: tutti i coloni, solo i soldati o nessuno|Petite carte : tous les colons, seulement les soldats ou personne|Mała mapa: wszyscy osadnicy, tylko żołnierze albo nikt|Mapa pequeño: todos los colonos, solo soldados o nadie|작은 지도: 모든 주민, 병사만 또는 표시 안 함|小さな地図：全員、兵士のみ、表示なし",
    MapBuildings = "Kleine Karte: Gebäude zeigen|Small map: show buildings|Mappa piccola: mostra gli edifici|Petite carte : montrer les bâtiments|Mała mapa: pokaż budynki|Mapa pequeño: mostrar edificios|작은 지도: 건물 표시|小さな地図：建物を表示",
    Report = "Problem melden|Report a problem|Segnala un problema|Signaler un problème|Zgłoś problem|Informar de un fallo|문제 신고|問題を報告",
    SkipMinute = "Eine Minute weiter|One minute ahead|Avanti di un minuto|Avancer d'une minute|Minuta naprzód|Avanzar un minuto|1분 앞으로|1分進める",
    /// The panel for trying things in a match.
    Simulation = "Simulation|Simulation|Simulazione|Simulation|Symulacja|Simulación|시뮬레이션|シミュレーション",
    Soldiers = "Soldaten|Soldiers|Soldati|Soldats|Żołnierze|Soldados|병사|兵士",
    StrengthAbroad = "Kampfkraft auf fremdem Land in Prozent|Fighting strength on foreign land in percent|Forza in terra straniera in percentuale|Force en terre étrangère en pour cent|Siła bojowa na obcej ziemi w procentach|Fuerza en tierra ajena en porcentaje|적지에서의 전투력 (%)|敵地での戦闘力（%）",
    /// Before the number, or "any amount".
    KeepInStock = "Auf Lager halten|Keep in stock|Tenere in magazzino|Garder en stock|Trzymaj w magazynie|Mantener en almacén|비축량 유지|在庫を保つ",
    AnyAmount = "beliebig viel|any amount|senza limite|sans limite|bez limitu|sin límite|제한 없음|無制限",
    /// Behind the name of a good, the second one behind a number.
    NoneFree = "nichts frei|none free|niente di libero|rien de libre|nic wolnego|nada libre|여유 없음|空きなし",
    AreFree = "frei|free|liberi|libres|wolne|libres|여유|空き",
    /// How much of a good shall lie in stock.
    Target = "Ziel|Target|Obiettivo|Objectif|Cel|Objetivo|목표|目標",
    NoTarget = "Kein Ziel: es wird immer weiter hergestellt|No target: work never pauses|Nessun obiettivo: si produce sempre|Aucun objectif : on produit toujours|Bez celu: produkcja trwa stale|Sin objetivo: se produce siempre|목표 없음: 계속 생산|目標なし：作り続ける",
    TargetHelp = "So viel soll auf Lager liegen; dann pausieren die Betriebe|So much shall lie in stock; then the workshops pause|Scorta desiderata; poi i laboratori fanno pausa|Stock souhaité ; ensuite les ateliers s'arrêtent|Tyle ma leżeć w magazynie; potem warsztaty stają|Existencias deseadas; después los talleres paran|이만큼 쌓이면 작업장이 쉰다|この数に達すると作業場は休む",
    /// Why a workshop stands still, see [`crate::game::Why`].
    Stopped = "Angehalten|Stopped|Fermo|À l'arrêt|Zatrzymane|Parado|중지됨|停止中",
    NoWorker = "Hier arbeitet niemand|Nobody works here|Nessuno lavora qui|Personne ne travaille ici|Nikt tu nie pracuje|Nadie trabaja aquí|일하는 사람이 없음|働く人がいない",
    NoCarrier = "Kein Träger frei|No carrier free|Nessun portatore libero|Aucun porteur libre|Brak wolnego tragarza|Ningún porteador libre|빈 운반꾼 없음|手の空いた運搬人がいない",
    /// With a tool behind it.
    NoTool = "Kein Werkzeug|No tool|Manca l'attrezzo|Pas d'outil|Brak narzędzia|Falta la herramienta|도구 없음|道具がない",
    /// With goods behind it.
    Missing = "Es fehlt|Missing|Manca|Il manque|Brakuje|Falta|부족|不足",
    NoFood = "Nichts zu essen|No food|Niente cibo|Rien à manger|Brak jedzenia|Sin comida|음식 없음|食べ物がない",
    StoreFull = "Lager voll|Store full|Magazzino pieno|Stock plein|Magazyn pełny|Almacén lleno|보관소 가득 참|置き場が満杯",
    TargetReached = "Ziel erreicht|Target reached|Obiettivo raggiunto|Objectif atteint|Cel osiągnięty|Objetivo alcanzado|목표 달성|目標達成",
    NothingInArea = "Nichts im Arbeitsbereich|Nothing in the work area|Nulla nell'area di lavoro|Rien dans la zone de travail|Nic w obszarze pracy|Nada en la zona de trabajo|작업 구역에 할 일 없음|作業範囲に何もない",
    StoneMine = "Steinmine|Stone mine|Miniera di pietra|Mine de pierre|Kopalnia kamienia|Mina de piedra|돌 광산|石の鉱山",
    NothingLeft = "Nichts mehr im Boden|Nothing left in the ground|Il suolo è esaurito|Plus rien dans le sol|W ziemi nic już nie ma|No queda nada en el suelo|땅속에 남은 것이 없음|地中に何も残っていない",
    NoOrders = "Kein Auftrag|No orders|Nessun ordine|Aucune commande|Brak zamówień|Sin encargos|주문 없음|注文なし",
    AnimalsGrow = "Die Tiere wachsen noch|The animals are growing|Gli animali crescono|Les animaux grandissent|Zwierzęta rosną|Los animales crecen|동물이 자라는 중|動物が成長中",
    NobodyHurt = "Niemand ist verletzt|Nobody is hurt|Nessun ferito|Aucun blessé|Nikt nie jest ranny|Nadie está herido|다친 사람 없음|けが人なし",
    /// How the last pieces of work went; `{a}` and `{b}` are numbers.
    Efficiency = "Ausbeute: {a} %|Efficiency: {a} %|Resa: {a} %|Rendement : {a} %|Wydajność: {a} %|Rendimiento: {a} %|효율: {a} %|効率：{a} %",
    LastRuns = "Letzte Arbeitsgänge: {a} brachten etwas, {b} nichts.|Last rounds of work: {a} brought something, {b} nothing.|Ultimi turni: {a} riusciti, {b} a vuoto.|Derniers essais : {a} réussis, {b} sans rien.|Ostatnie próby: {a} udane, {b} bez skutku.|Últimos intentos: {a} con éxito, {b} sin nada.|최근 작업: 성공 {a}, 허탕 {b}.|直近の作業：成功{a}、空振り{b}。",
    Statistics = "Statistik|Statistics|Statistiche|Statistiques|Statystyka|Estadísticas|통계|統計",
    /// How much of a good was made, and so many minutes ago.
    MadeBefore = "%u, vor %u Min.|%u, %u min ago|%u, %u min fa|%u, il y a %u min|%u, %u min temu|%u, hace %u min|%u개, %u분 전|%u個、%u分前",
    /// What the bar over the land can count.
    IdleCarriers = "Träger ohne Arbeit|Idle carriers|Portatori inattivi|Porteurs inoccupés|Tragarze bez pracy|Porteadores sin trabajo|쉬는 운반꾼|手の空いた運搬人",
    IdleDiggers = "Planierer ohne Arbeit|Idle diggers|Sterratori inattivi|Terrassiers inoccupés|Kopacze bez pracy|Niveladores sin trabajo|쉬는 땅파기꾼|手の空いた整地人",
    IdleBuilders = "Baumeister ohne Arbeit|Idle builders|Costruttori inattivi|Bâtisseurs inoccupés|Budowniczowie bez pracy|Constructores sin trabajo|쉬는 건축가|手の空いた大工",
    IdleWorkers = "Andere Berufe ohne Arbeitsplatz|Other trades without a workplace|Altri mestieri senza posto|Autres métiers sans atelier|Inne zawody bez miejsca pracy|Otros oficios sin puesto|일터 없는 다른 직업|職場のないその他の職業",
    WhatToCount = "Was hier gezählt wird|What is counted here|Che cosa si conta qui|Ce qui est compté ici|Co jest tu liczone|Qué se cuenta aquí|여기서 셀 것|ここで数えるもの",
    Ranks = "Stärke nach Rang|Strength by rank|Forza per grado|Force par grade|Siła według stopnia|Fuerza por rango|계급별 전투력|階級別の強さ",
    RanksHelp = "Anzahl, darunter: Schaden eines Treffers in der Fremde / Gesundheit|Number, below: damage of a hit abroad / health|Numero, sotto: danno di un colpo all'estero / salute|Nombre, dessous : dégâts d'un coup à l'étranger / santé|Liczba, niżej: obrażenia ciosu na obcej ziemi / zdrowie|Número, debajo: daño de un golpe en tierra ajena / salud|수, 아래: 타지에서의 타격 피해 / 체력|人数、下は他国での一撃の威力／体力",
    RanksBelow = "Darunter: Schaden / Gesundheit|Below: damage / health|Sotto: danno / salute|Dessous : dégâts / santé|Niżej: obrażenia / zdrowie|Debajo: daño / salud|아래: 타격 피해 / 체력|下は威力／体力",
    NoMessages = "Keine Nachrichten|No messages|Nessun messaggio|Aucun message|Brak wiadomości|Sin mensajes|메시지 없음|メッセージなし",
}

impl Word {
    pub fn get(self, language: Language) -> &'static str {
        nth(self.all(), language)
    }
}

fn nth(all: &'static str, language: Language) -> &'static str {
    all.split('|').nth(language as usize).unwrap_or(all)
}

/// The name of a good that can lie on the ground.
pub fn good_name(good: Good, language: Language) -> &'static str {
    use Good::*;
    let all = match good {
        Axe => "Axt|Axe|Ascia|Hache|Siekiera|Hacha|도끼|斧",
        Bow => "Bogen|Bow|Arco|Arc|Łuk|Arco|활|弓",
        Blade => "Schaufel|Shovel|Pala|Pelle|Łopata|Pala|삽|シャベル",
        Bread => "Brot|Bread|Pane|Pain|Chleb|Pan|빵|パン",
        Coal => "Kohle|Coal|Carbone|Charbon|Węgiel|Carbón|석탄|石炭",
        Crop => "Getreide|Grain|Grano|Céréales|Zboże|Trigo|곡물|穀物",
        Fish => "Fisch|Fish|Pesce|Poisson|Ryby|Pescado|생선|魚",
        Fishingrod => "Angel|Fishing rod|Canna da pesca|Canne à pêche|Wędka|Caña de pescar|낚싯대|釣竿",
        Flour => "Mehl|Flour|Farina|Farine|Mąka|Harina|밀가루|小麦粉",
        Gold => "Gold|Gold|Oro|Or|Złoto|Oro|금|金",
        Goldore => "Golderz|Gold ore|Oro grezzo|Minerai d'or|Ruda złota|Mineral de oro|금광석|金鉱石",
        Hammer => "Hammer|Hammer|Martello|Marteau|Młot|Martillo|망치|ハンマー",
        Iron => "Eisen|Iron|Ferro|Fer|Żelazo|Hierro|철|鉄",
        Ironore => "Eisenerz|Iron ore|Ferro grezzo|Minerai de fer|Ruda żelaza|Mineral de hierro|철광석|鉄鉱石",
        Meat => "Fleisch|Meat|Carne|Viande|Mięso|Carne|고기|肉",
        Pick => "Spitzhacke|Pickaxe|Piccone|Pioche|Kilof|Pico|곡괭이|つるはし",
        Pig => "Schwein|Pig|Maiale|Cochon|Świnia|Cerdo|돼지|豚",
        Plank => "Bretter|Boards|Assi|Planches|Deski|Tablones|판자|板",
        Saw => "Säge|Saw|Sega|Scie|Piła|Sierra|톱|のこぎり",
        Scythe => "Sense|Scythe|Falce|Faux|Kosa|Guadaña|큰 낫|大鎌",
        Spear => "Speer|Spear|Lancia|Lance|Włócznia|Lanza|창|槍",
        Stone => "Steine|Stones|Pietre|Pierres|Kamienie|Piedras|돌|石",
        Sword => "Schwert|Sword|Spada|Épée|Miecz|Espada|검|剣",
        Trunk => "Baumstämme|Logs|Tronchi|Troncs|Pnie|Troncos|통나무|丸太",
        Water => "Wasser|Water|Acqua|Eau|Woda|Agua|물|水",
        Wine => "Wein|Wine|Vino|Vin|Wino|Vino|포도주|ワイン",
        Mead => "Met|Mead|Idromele|Hydromel|Miód pitny|Hidromiel|벌꿀 술|蜂蜜酒",
        Honey => "Honig|Honey|Miele|Miel|Miód|Miel|꿀|蜂蜜",
        Gems => "Edelsteine|Gems|Gemme|Pierres précieuses|Klejnoty|Gemas|보석|宝石",
        Sulfur => "Schwefel|Sulfur|Zolfo|Soufre|Siarka|Azufre|유황|硫黄",
        Rice => "Reis|Rice|Riso|Riz|Ryż|Arroz|쌀|米",
        Keg => "Bier|Beer|Birra|Bière|Piwo|Cerveza|맥주|ビール",
        Liquor => "Reiswein|Rice wine|Vino di riso|Vin de riz|Wino ryżowe|Vino de arroz|청주|米酒",
        GunPowder => "Schwarzpulver|Gunpowder|Polvere da sparo|Poudre à canon|Proch|Pólvora|화약|火薬",
        _ => "?|?|?|?|?|?|?|?",
    };
    nth(all, language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::GOODS;

    #[test]
    fn all_languages() {
        for w in Word::ALL {
            assert_eq!(w.all().split('|').count(), Language::ALL.len(), "{w:?}");
        }
        for g in GOODS {
            for l in Language::ALL {
                assert!(good_name(g, l).chars().all(|c| c != '?' && c != '|'), "{g:?} {l:?}");
            }
        }
        assert_eq!(good_name(Good::Keg, Language::German), "Bier");
        assert_eq!(good_name(Good::GunPowder, Language::Japanese), "火薬");
    }
}
