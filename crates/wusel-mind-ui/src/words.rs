// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of the editor itself, in the order of [`wusel_mind::words::LANGUAGES`]. What a
//! question, an action or a building is called stands in [`wusel_mind::words`].

use wusel_mind::words::Text;
use wusel_match::ai::Cheat;

// ------------------------------------------------------------------ parts of the page

pub const TABS: [Text; 6] = [
    ["Start", "Anfang", "Inicio", "Début", "Начало", "开始", "Początek"],
    ["Character", "Charakter", "Carácter", "Caractère", "Характер", "性格", "Charakter"],
    ["Plan", "Plan", "Plan", "Plan", "План", "计划", "Plan"],
    ["Rules", "Regeln", "Reglas", "Règles", "Правила", "规则", "Zasady"],
    ["Cheats", "Schummeln", "Trampas", "Triche", "Хитрости", "作弊", "Oszustwa"],
    ["Try it", "Ausprobieren", "Probar", "Essayer", "Проверка", "试玩", "Wypróbuj"],
];
pub const TABS_HELP: Text = [
    "What makes a computer player: a character, a plan and rules. Whatever you leave out it does like the one of the game.",
    "Was einen Computerspieler ausmacht: Charakter, Plan und Regeln. Was du weglässt, macht er wie der des Spiels.",
    "Lo que define a un jugador del ordenador: carácter, plan y reglas. Lo que omitas lo hará como el del juego.",
    "Ce qui fait un joueur de l'ordinateur : un caractère, un plan et des règles. Ce que tu omets, il le fait comme celui du jeu.",
    "Из чего состоит компьютерный игрок: характер, план и правила. Всё остальное он делает как игрок самой игры.",
    "电脑玩家由性格、计划和规则组成。未设置的部分与游戏自带的电脑玩家相同。",
    "Z czego składa się gracz komputerowy: charakter, plan i zasady. To, co pominiesz, robi tak jak ten z gry.",
];
pub const NEW: Text = ["New computer player", "Neuer Computerspieler", "Nuevo jugador", "Nouveau joueur", "Новый игрок", "新电脑玩家", "Nowy gracz komputerowy"];

// ------------------------------------------------------------------ buttons

pub const CHANGE: Text = ["Change", "Ändern", "Cambiar", "Modifier", "Изменить", "修改", "Zmień"];
pub const DONE: Text = ["Done", "Fertig", "Listo", "Terminé", "Готово", "完成", "Gotowe"];
pub const EARLIER: Text = ["Earlier", "Früher", "Antes", "Plus tôt", "Раньше", "提前", "Wcześniej"];
pub const LATER: Text = ["Later", "Später", "Después", "Plus tard", "Позже", "推后", "Później"];
pub const PLACE: Text = ["Place in the list", "Platz in der Liste", "Lugar en la lista", "Place dans la liste", "Место в списке", "列表中的位置", "Miejsce na liście"];
pub const MOVE_HELP: Text = [
    "Change its place in the list.",
    "Den Platz in der Liste ändern.",
    "Cambiar su lugar en la lista.",
    "Changer sa place dans la liste.",
    "Изменить место в списке.",
    "更改在列表中的位置。",
    "Zmienia miejsce na liście.",
];
pub const COPY: Text = ["Copy", "Kopieren", "Copiar", "Copier", "Копировать", "复制", "Kopiuj"];
pub const COPY_HELP: Text = [
    "The same again, right after it.",
    "Dasselbe noch einmal, gleich dahinter.",
    "Lo mismo otra vez, justo después.",
    "La même chose encore une fois, juste après.",
    "То же ещё раз, сразу после.",
    "在其后再添加一份相同的。",
    "To samo jeszcze raz, tuż za tym.",
];
pub const OFF: Text = ["Switch off", "Ausschalten", "Desactivar", "Désactiver", "Выключить", "关闭", "Wyłącz"];
pub const ON: Text = ["Switched on", "Eingeschaltet", "Activado", "Activé", "Включено", "已开启", "Włączone"];
pub const OFF_HELP: Text = [
    "It stays here, but the computer player leaves it out.",
    "Bleibt hier stehen, aber der Computerspieler lässt es aus.",
    "Se queda aquí, pero el jugador lo omite.",
    "Cela reste ici, mais le joueur n'en tient pas compte.",
    "Остаётся здесь, но игрок это пропускает.",
    "保留在此处，但电脑玩家会跳过它。",
    "Zostaje tutaj, ale gracz komputerowy to pomija.",
];
pub const IS_OFF: Text = ["switched off", "ausgeschaltet", "desactivado", "désactivé", "выключено", "已关闭", "wyłączone"];
pub const DELETE: Text = ["Delete", "Löschen", "Borrar", "Supprimer", "Удалить", "删除", "Usuń"];
pub const DELETE_HELP: Text = [
    "Take it away. “Undo” brings it back.",
    "Wegnehmen. „Rückgängig“ bringt es zurück.",
    "Quitarlo. «Deshacer» lo recupera.",
    "L'enlever. « Annuler » le ramène.",
    "Убрать. «Отменить» вернёт назад.",
    "移除。可用“撤销”恢复。",
    "Zabiera to. „Cofnij” przywróci.",
];
pub const UNDO: Text = ["Undo", "Rückgängig", "Deshacer", "Annuler", "Отменить", "撤销", "Cofnij"];
pub const UNDO_HELP: Text = [
    "Take the last change back.",
    "Die letzte Änderung zurücknehmen.",
    "Deshacer el último cambio.",
    "Annuler la dernière modification.",
    "Отменить последнее изменение.",
    "撤销上一次更改。",
    "Cofa ostatnią zmianę.",
];
pub const REDO: Text = ["Redo", "Wiederholen", "Rehacer", "Rétablir", "Вернуть", "重做", "Ponów"];
pub const REDO_HELP: Text = [
    "Do again what was just taken back.",
    "Das eben Zurückgenommene wieder tun.",
    "Volver a hacer lo que se acaba de deshacer.",
    "Refaire ce qui vient d'être annulé.",
    "Снова сделать то, что было отменено.",
    "重新执行刚撤销的更改。",
    "Robi znowu to, co właśnie cofnięto.",
];
pub const SHARE: Text = ["Copy as text", "Als Text kopieren", "Copiar como texto", "Copier en texte", "Копировать текстом", "复制为文本", "Kopiuj jako tekst"];
pub const SHARE_HELP: Text = [
    "Puts the whole computer player on the clipboard as a text, to send to others.",
    "Legt den ganzen Computerspieler als Text in die Zwischenablage, zum Verschicken.",
    "Pone el jugador entero en el portapapeles como texto, para enviarlo a otros.",
    "Met tout le joueur dans le presse-papiers sous forme de texte, à envoyer.",
    "Помещает всего игрока в буфер обмена как текст, чтобы послать другим.",
    "将整个电脑玩家以文本形式放入剪贴板，以便发送给他人。",
    "Umieszcza całego gracza komputerowego w schowku jako tekst, który można wysłać innym.",
];
pub const COPIED: Text = ["Copied. Now paste it anywhere.", "Kopiert. Jetzt irgendwo einfügen.", "Copiado. Ahora pégalo donde quieras.", "Copié. À coller où tu veux.", "Скопировано. Теперь вставь куда нужно.", "已复制，可粘贴到任何地方。", "Skopiowano. Teraz wklej to gdziekolwiek."];
pub const PASTE: Text = ["Paste", "Einfügen", "Pegar", "Coller", "Вставить", "粘贴", "Wklej"];
pub const PASTE_HELP: Text = [
    "Takes the computer player from the text on the clipboard instead of this one. “Undo” brings this one back.",
    "Nimmt statt diesem den Computerspieler aus dem Text der Zwischenablage. „Rückgängig“ bringt diesen zurück.",
    "Toma el jugador del texto del portapapeles en lugar de este. «Deshacer» recupera este.",
    "Prend le joueur du texte du presse-papiers à la place de celui-ci. « Annuler » ramène celui-ci.",
    "Берёт игрока из текста в буфере обмена вместо этого. «Отменить» вернёт этого.",
    "用剪贴板文本中的电脑玩家替换当前的。可用“撤销”恢复。",
    "Bierze gracza komputerowego z tekstu w schowku zamiast tego. „Cofnij” przywróci tego.",
];
pub const PASTED: Text = ["This is it now.", "Das ist er jetzt.", "Ahora es este.", "Le voici.", "Теперь это он.", "已替换。", "Teraz to jest on."];
pub const FULL: Text = [
    "No room for more: it has to stay small enough to be sent.",
    "Kein Platz für mehr: Er muss klein genug zum Verschicken bleiben.",
    "No cabe más: debe ser lo bastante pequeño para enviarlo.",
    "Plus de place : il doit rester assez petit pour être envoyé.",
    "Больше нет места: игрок должен быть достаточно мал для отправки.",
    "没有更多空间：内容必须足够小才能发送。",
    "Nie ma miejsca na więcej: musi zostać dość mały, by dało się go wysłać.",
];

// ------------------------------------------------------------------ start

pub const NAME: Text = ["Name", "Name", "Nombre", "Nom", "Имя", "名称", "Nazwa"];
pub const NAME_HELP: Text = [
    "What it is called in the list and in a match.",
    "Wie er in der Liste und in einer Partie heißt.",
    "Cómo se llama en la lista y en una partida.",
    "Son nom dans la liste et dans une partie.",
    "Как он называется в списке и в партии.",
    "在列表和比赛中显示的名称。",
    "Jak nazywa się na liście i w rozgrywce.",
];
pub const STYLE: Text = ["Start from a style", "Mit einem Stil beginnen", "Partir de un estilo", "Partir d'un style", "Начать со стиля", "从一种风格开始", "Zacznij od stylu"];
pub const STYLE_HELP: Text = [
    "Take over character, plan and rules of a ready-made computer player and change them.",
    "Charakter, Plan und Regeln eines fertigen Computerspielers übernehmen und ändern.",
    "Tomar el carácter, el plan y las reglas de un jugador ya hecho y cambiarlos.",
    "Reprendre le caractère, le plan et les règles d'un joueur tout prêt et les modifier.",
    "Взять характер, план и правила готового игрока и изменить их.",
    "采用现成电脑玩家的性格、计划和规则，再加以修改。",
    "Przejmij charakter, plan i zasady gotowego gracza komputerowego i zmień je.",
];
pub const CHOOSE: Text = ["Choose", "Auswählen", "Elegir", "Choisir", "Выбрать", "选择", "Wybierz"];
pub const GAMES: Text = ["Plays", "Spielt", "Juega a", "Joue à", "Играет в", "适用游戏", "Gra w"];
pub const GAMES_HELP: Text = [
    "It can be chosen in matches of this game, and can want and do what there is in it.",
    "Er ist in Partien dieses Spiels wählbar und kann wollen und tun, was es darin gibt.",
    "Se puede elegir en partidas de este juego, y puede querer y hacer lo que hay en él.",
    "On peut le choisir dans les parties de ce jeu ; il peut vouloir et faire ce qui s'y trouve.",
    "Его можно выбрать в партиях этой игры; он может хотеть и делать то, что в ней есть.",
    "可在这款游戏的对局中选用，并能使用其中的内容。",
    "Można go wybrać w rozgrywkach tej gry, a chcieć i robić może to, co w niej jest.",
];
pub const UNKNOWN: Text = ["Does not work here", "Geht hier nicht", "No funciona aquí", "Ne marche pas ici", "Здесь не работает", "在此无效", "Tutaj nie działa"];
pub const UNKNOWN_HELP: Text = [
    "It is kept for versions and games that know it.",
    "Es bleibt erhalten für Versionen und Spiele, die es kennen.",
    "Se conserva para versiones y juegos que lo conozcan.",
    "C'est conservé pour les versions et jeux qui le connaissent.",
    "Сохраняется для версий и игр, которые это знают.",
    "会为支持它的版本和游戏保留。",
    "Zostaje dla wersji i gier, które to znają.",
];

// ------------------------------------------------------------------ plan

pub const NEW_STAGE: Text = ["New stage", "Neue Phase", "Nueva fase", "Nouvelle phase", "Новый этап", "新阶段", "Nowy etap"];
pub const NEW_STAGE_HELP: Text = [
    "A part of the plan: what it builds and trains before it goes on.",
    "Ein Teil des Plans: was gebaut und ausgebildet wird, bevor es weitergeht.",
    "Una parte del plan: lo que construye y entrena antes de seguir.",
    "Une partie du plan : ce qu'il construit et forme avant de continuer.",
    "Часть плана: что построить и кого обучить, прежде чем идти дальше.",
    "计划的一部分：在继续之前要建造和训练的内容。",
    "Część planu: co buduje i szkoli, zanim pójdzie dalej.",
];
pub const NO_STAGES: Text = [
    "No plan yet. Without one it builds like the computer player of the game.",
    "Noch kein Plan. Ohne einen baut er wie der Computerspieler des Spiels.",
    "Aún no hay plan. Sin uno construye como el jugador del juego.",
    "Pas encore de plan. Sans plan, il construit comme le joueur du jeu.",
    "Плана ещё нет. Без него он строит как игрок самой игры.",
    "还没有计划。没有计划时，它像游戏自带的电脑玩家那样建造。",
    "Nie ma jeszcze planu. Bez niego buduje jak gracz komputerowy z gry.",
];
pub const STAGE_NAME_HELP: Text = [
    "Only for you, to find it again. Without a name it is a number.",
    "Nur für dich, zum Wiederfinden. Ohne Namen ist es eine Nummer.",
    "Solo para ti, para encontrarla. Sin nombre es un número.",
    "Seulement pour toi, pour la retrouver. Sans nom, c'est un numéro.",
    "Только для тебя, чтобы найти. Без имени это номер.",
    "仅供自己辨认。没有名称时显示编号。",
    "Tylko dla ciebie, żeby to odnaleźć. Bez nazwy jest to numer.",
];
pub const STAGE_MINUTES: Text = ["At most", "Höchstens", "Máximo", "Au plus", "Не дольше", "最长", "Najwyżej"];
pub const STAGE_MINUTES_HELP: Text = [
    "The next stage begins when everything below is there, or after this time. 0: only when everything is there.",
    "Die nächste Phase beginnt, wenn alles unten da ist, oder nach dieser Zeit. 0: erst wenn alles da ist.",
    "La siguiente fase empieza cuando está todo lo de abajo, o tras este tiempo. 0: solo cuando está todo.",
    "La phase suivante commence quand tout ce qui suit est là, ou après ce temps. 0 : seulement quand tout est là.",
    "Следующий этап начнётся, когда всё перечисленное готово или время вышло. 0: только когда всё готово.",
    "下列内容全部完成或时间到时进入下一阶段。0：仅在全部完成时。",
    "Następny etap zaczyna się, gdy jest wszystko poniżej, albo po tym czasie. 0: dopiero gdy jest wszystko.",
];
pub const WANTS: Text = ["What it wants", "Was es haben will", "Lo que quiere", "Ce qu'il veut", "Что нужно", "目标", "Czego chce"];
pub const ADD_WANT: Text = ["Add a building or goal", "Gebäude oder Ziel dazu", "Añadir edificio o meta", "Ajouter bâtiment ou but", "Добавить здание или цель", "添加建筑或目标", "Dodaj budynek lub cel"];
pub const ADD_WANT_HELP: Text = [
    "What is there already counts too. The first in the list comes first.",
    "Was schon da ist, zählt mit. Das Oberste kommt zuerst.",
    "Lo que ya existe también cuenta. Lo primero de la lista va antes.",
    "Ce qui existe déjà compte aussi. Le premier de la liste passe avant.",
    "Уже построенное тоже считается. Первое в списке делается первым.",
    "已有的也计算在内。列表中靠前的优先。",
    "To, co już jest, też się liczy. Pierwsze na liście jest pierwsze.",
];
pub const WANT_HELP: Text = [
    "How many it has in the end, with those that are there already. 0 takes it off the list. “Details” (right mouse button, long touch) moves it up.",
    "Wie viele es am Ende sind, mit denen, die schon da sind. 0 streicht es von der Liste. „Details“ (rechte Maustaste, langes Tippen) schiebt es nach oben.",
    "Cuántos tendrá al final, contando los que ya hay. 0 lo quita de la lista. «Detalles» (botón derecho, toque largo) lo sube.",
    "Combien il y en aura à la fin, avec ceux déjà là. 0 le retire de la liste. « Détails » (clic droit, appui long) le fait monter.",
    "Сколько будет в итоге вместе с уже имеющимися. 0 убирает из списка. «Подробно» (правая кнопка мыши, долгое касание) поднимает выше.",
    "最终拥有的数量（含已有的）。0 表示从列表移除。“详情”（鼠标右键、长按）将其上移。",
    "Ile ma ich być na końcu, razem z tymi, które już są. 0 usuwa to z listy. „Szczegóły” (prawy przycisk myszy, długie dotknięcie) przesuwają to w górę.",
];
pub const OWN_CHARACTER: Text = ["Another character in this stage", "In dieser Phase anderer Charakter", "Otro carácter en esta fase", "Autre caractère dans cette phase", "Другой характер на этом этапе", "此阶段使用不同性格", "Inny charakter w tym etapie"];
pub const OWN_CHARACTER_HELP: Text = [
    "Peaceful at first and wild later, for example. Otherwise the general character counts.",
    "Zum Beispiel erst friedlich und später wild. Sonst gilt der allgemeine Charakter.",
    "Por ejemplo, pacífico al principio y feroz después. Si no, vale el carácter general.",
    "Par exemple paisible d'abord, féroce ensuite. Sinon, le caractère général s'applique.",
    "Например, сначала мирный, потом свирепый. Иначе действует общий характер.",
    "例如先和平后凶猛。否则使用总体性格。",
    "Na przykład najpierw spokojny, a później dziki. Inaczej liczy się charakter ogólny.",
];

// ------------------------------------------------------------------ rules

pub const NEW_RULE: Text = ["New rule", "Neue Regel", "Nueva regla", "Nouvelle règle", "Новое правило", "新规则", "Nowa zasada"];
pub const NEW_RULE_HELP: Text = [
    "When something holds, then do something.",
    "Wenn etwas zutrifft, dann etwas tun.",
    "Cuando algo se cumple, hacer algo.",
    "Quand quelque chose est vrai, faire quelque chose.",
    "Когда что-то верно, что-то сделать.",
    "当某条件成立时，执行某操作。",
    "Gdy coś jest prawdą, zrób coś.",
];
pub const NO_RULES: Text = [
    "No rules yet. They let it react: when it is attacked, when goods run out, when the enemy is weak.",
    "Noch keine Regeln. Mit ihnen reagiert er: wenn er angegriffen wird, Waren ausgehen, der Gegner schwach ist.",
    "Aún no hay reglas. Con ellas reacciona: si lo atacan, si faltan mercancías, si el enemigo es débil.",
    "Pas encore de règles. Elles le font réagir : quand on l'attaque, quand il manque de biens, quand l'ennemi est faible.",
    "Правил ещё нет. С ними он реагирует: на нападение, нехватку товаров, слабость врага.",
    "还没有规则。规则让它做出反应：受到攻击时、货物耗尽时、敌人虚弱时。",
    "Nie ma jeszcze zasad. Dzięki nim reaguje: gdy go atakują, gdy kończą się towary, gdy wróg jest słaby.",
];
pub const WHEN: Text = ["When", "Wenn", "Cuando", "Quand", "Когда", "当", "Gdy"];
pub const THEN: Text = ["Then", "Dann", "Entonces", "Alors", "Тогда", "则", "To"];
pub const ALWAYS: Text = ["always", "immer", "siempre", "toujours", "всегда", "始终", "zawsze"];
pub const CONDITIONS: Text = ["Conditions", "Bedingungen", "Condiciones", "Conditions", "Условий", "条件", "Warunki"];
pub const NOTHING: Text = ["nothing yet", "noch nichts", "nada aún", "rien encore", "пока ничего", "尚无", "jeszcze nic"];
pub const ADD_WHEN: Text = ["Add a condition", "Bedingung dazu", "Añadir condición", "Ajouter une condition", "Добавить условие", "添加条件", "Dodaj warunek"];
pub const ADD_WHEN_HELP: Text = [
    "All conditions have to hold at the same time. Without any the rule always holds.",
    "Alle Bedingungen müssen gleichzeitig zutreffen. Ohne eine gilt die Regel immer.",
    "Todas las condiciones deben cumplirse a la vez. Sin ninguna, la regla vale siempre.",
    "Toutes les conditions doivent être vraies en même temps. Sans condition, la règle vaut toujours.",
    "Все условия должны выполняться одновременно. Без условий правило верно всегда.",
    "所有条件须同时成立。没有条件时规则始终成立。",
    "Wszystkie warunki muszą być spełnione naraz. Bez żadnego zasada działa zawsze.",
];
pub const ADD_THEN: Text = ["Add an action", "Aktion dazu", "Añadir acción", "Ajouter une action", "Добавить действие", "添加操作", "Dodaj działanie"];
pub const ADD_THEN_HELP: Text = [
    "Everything here is done, one after the other.",
    "Alles hier wird getan, eins nach dem anderen.",
    "Todo lo de aquí se hace, una cosa tras otra.",
    "Tout ce qui est ici est fait, l'un après l'autre.",
    "Всё это выполняется по порядку.",
    "此处的所有操作依次执行。",
    "Wszystko tutaj jest wykonywane po kolei.",
];
pub const PAUSE: Text = ["Pause afterwards", "Pause danach", "Pausa después", "Pause ensuite", "Пауза после", "之后暂停", "Przerwa potem"];
pub const PAUSE_HELP: Text = [
    "So long the rule does nothing after it has done something.",
    "So lange tut die Regel nichts mehr, nachdem sie etwas getan hat.",
    "Durante ese tiempo la regla no hace nada tras haber actuado.",
    "Pendant ce temps la règle ne fait plus rien après avoir agi.",
    "Столько правило бездействует после срабатывания.",
    "规则执行后在此期间不再执行。",
    "Tyle czasu zasada nic nie robi, gdy już coś zrobiła.",
];
pub const TIMES: Text = ["How often in all", "Wie oft insgesamt", "Cuántas veces en total", "Combien de fois en tout", "Сколько раз всего", "总次数", "Ile razy w sumie"];
pub const TIMES_HELP: Text = [
    "In the whole match. 0: as often as it holds.",
    "In der ganzen Partie. 0: so oft sie zutrifft.",
    "En toda la partida. 0: siempre que se cumpla.",
    "Dans toute la partie. 0 : aussi souvent qu'elle est vraie.",
    "За всю партию. 0: всякий раз, когда верно.",
    "整场比赛中。0：每次成立都执行。",
    "W całej rozgrywce. 0: za każdym razem, gdy warunki są spełnione.",
];
pub const RULE_NAME_HELP: Text = [
    "Only for you, to find it again. Without a name the list shows what it does.",
    "Nur für dich, zum Wiederfinden. Ohne Namen zeigt die Liste, was sie tut.",
    "Solo para ti, para encontrarla. Sin nombre la lista muestra lo que hace.",
    "Seulement pour toi, pour la retrouver. Sans nom, la liste montre ce qu'elle fait.",
    "Только для тебя, чтобы найти. Без имени список показывает, что оно делает.",
    "仅供自己辨认。没有名称时列表显示其作用。",
    "Tylko dla ciebie, żeby to odnaleźć. Bez nazwy lista pokazuje, co robi.",
];
pub const QUESTION: Text = ["Question", "Frage", "Pregunta", "Question", "Вопрос", "条件", "Pytanie"];
pub const ACTION: Text = ["Action", "Aktion", "Acción", "Action", "Действие", "操作", "Działanie"];
pub const ABOUT: Text = ["Which", "Was", "Cuál", "Lequel", "Что", "对象", "Co"];
pub const COMPARE: Text = ["Is it", "Ist es", "Es", "Est-ce", "Это", "比较", "Czy to"];
pub const NUMBER: Text = ["Number", "Zahl", "Número", "Nombre", "Число", "数值", "Liczba"];

// ------------------------------------------------------------------ cheats

/// Name and help of each.
pub fn cheat(c: Cheat) -> (Text, Text) {
    match c {
        Cheat::Sight => (
            ["Knows the whole map", "Kennt die ganze Karte", "Conoce todo el mapa", "Connaît toute la carte", "Знает всю карту", "知道整张地图", "Zna całą mapę"],
            [
                "It also knows what its people have never seen.",
                "Er weiß auch, was seine Leute nie gesehen haben.",
                "Sabe también lo que su gente nunca ha visto.",
                "Il sait aussi ce que son peuple n'a jamais vu.",
                "Он знает и то, чего его люди не видели.",
                "它也知道其居民从未见过的地方。",
                "Wie też to, czego jego ludzie nigdy nie widzieli.",
            ],
        ),
        Cheat::Mines => (
            ["Mines never run dry", "Bergwerke werden nie leer", "Minas inagotables", "Mines inépuisables", "Рудники не иссякают", "矿山永不枯竭", "Kopalnie nigdy się nie wyczerpują"],
            [
                "Its mines go on after the ore is gone.",
                "Seine Bergwerke fördern weiter, wenn das Erz verbraucht ist.",
                "Sus minas siguen cuando se acaba el mineral.",
                "Ses mines continuent quand il n'y a plus de minerai.",
                "Его рудники работают, когда руда кончилась.",
                "矿石耗尽后矿山仍继续产出。",
                "Jego kopalnie pracują dalej, gdy ruda się skończy.",
            ],
        ),
        Cheat::Strength => (
            ["Soldiers fight better", "Soldaten kämpfen besser", "Soldados más fuertes", "Soldats plus forts", "Солдаты сильнее", "士兵战斗力更强", "Żołnierze walczą lepiej"],
            [
                "They are stronger than a person's would be on the same land.",
                "Sie sind stärker, als es die eines Menschen auf demselben Land wären.",
                "Son más fuertes de lo que serían los de una persona en la misma tierra.",
                "Ils sont plus forts que ceux d'une personne sur les mêmes terres.",
                "Они сильнее, чем были бы у человека на той же земле.",
                "比同样领土上的真人玩家的士兵更强。",
                "Są silniejsi, niż byliby u człowieka na tej samej ziemi.",
            ],
        ),
        Cheat::Goods => (
            ["Gets goods for nothing", "Bekommt Waren geschenkt", "Recibe mercancías gratis", "Reçoit des biens gratuits", "Получает товары даром", "免费获得货物", "Dostaje towary za darmo"],
            [
                "Again and again goods appear in its land, those it has least of.",
                "Immer wieder tauchen in seinem Land Waren auf, und zwar die knappsten.",
                "Una y otra vez aparecen mercancías en su tierra, las más escasas.",
                "Des biens apparaissent régulièrement sur ses terres, ceux qui manquent le plus.",
                "Снова и снова на его земле появляются товары, которых меньше всего.",
                "其领土上会不断出现最缺乏的货物。",
                "Na jego ziemi co jakiś czas pojawiają się towary, te, których ma najmniej.",
            ],
        ),
        Cheat::Soldiers => (
            ["Gets soldiers for nothing", "Bekommt Soldaten geschenkt", "Recibe soldados gratis", "Reçoit des soldats gratuits", "Получает солдат даром", "免费获得士兵", "Dostaje żołnierzy za darmo"],
            [
                "Again and again soldiers join it without weapons or gold.",
                "Immer wieder kommen Soldaten dazu, ohne Waffen und Gold.",
                "Una y otra vez se le unen soldados sin armas ni oro.",
                "Des soldats le rejoignent régulièrement, sans armes ni or.",
                "Снова и снова к нему приходят солдаты без оружия и золота.",
                "不需武器和黄金，不断有士兵加入。",
                "Co jakiś czas dołączają do niego żołnierze, bez broni i złota.",
            ],
        ),
        Cheat::Settlers => (
            ["Gets settlers for nothing", "Bekommt Siedler geschenkt", "Recibe colonos gratis", "Reçoit des colons gratuits", "Получает поселенцев даром", "免费获得定居者", "Dostaje osadników za darmo"],
            [
                "Again and again settlers join it without houses for them.",
                "Immer wieder kommen Siedler dazu, ohne Häuser für sie.",
                "Una y otra vez se le unen colonos sin casas para ellos.",
                "Des colons le rejoignent régulièrement, sans maisons pour eux.",
                "Снова и снова к нему приходят поселенцы без домов.",
                "不需住房，不断有定居者加入。",
                "Co jakiś czas dołączają do niego osadnicy, bez domów dla nich.",
            ],
        ),
        Cheat::Start => (
            ["Starts with more", "Beginnt mit mehr", "Empieza con más", "Commence avec plus", "Начинает с бо́льшим", "开局资源更多", "Zaczyna z większą ilością"],
            [
                "It has more goods, builders and, from the middle level on, soldiers at the start.",
                "Er hat zu Beginn mehr Waren, Bauarbeiter und ab der mittleren Stufe Soldaten.",
                "Al empezar tiene más mercancías, constructores y, desde el nivel medio, soldados.",
                "Au début, il a plus de biens, de bâtisseurs et, dès le niveau moyen, de soldats.",
                "В начале у него больше товаров, строителей и, со среднего уровня, солдат.",
                "开局时拥有更多货物和建筑工人，中等及以上难度还有士兵。",
                "Na początku ma więcej towarów, budowniczych, a od średniego poziomu także żołnierzy.",
            ],
        ),
    }
}
pub const CHEATS_SEEN: Text = [
    "Everybody in the match sees which cheats it has.",
    "Alle in der Partie sehen, womit er schummelt.",
    "Todos en la partida ven qué trampas tiene.",
    "Tout le monde dans la partie voit comment il triche.",
    "Все в партии видят, как он хитрит.",
    "比赛中的所有人都能看到它的作弊方式。",
    "Każdy w rozgrywce widzi, jakie ma oszustwa.",
];
pub const AMOUNT: Text = ["How much at a time", "Wie viel auf einmal", "Cuánto cada vez", "Combien à la fois", "Сколько за раз", "每次数量", "Ile za jednym razem"];
pub const EVERY: Text = ["Time between", "Zeit dazwischen", "Tiempo entre medias", "Temps entre deux", "Промежуток", "间隔时间", "Czas pomiędzy"];
pub const SECONDS: Text = ["s", "s", "s", "s", "с", "秒", "s"];

// ------------------------------------------------------------------ trying it

pub const BEGIN: Text = ["Let it play", "Spielen lassen", "Dejarlo jugar", "Le laisser jouer", "Пусть играет", "开始试玩", "Niech zagra"];
pub const BEGIN_HELP: Text = [
    "Plays a match by itself on a small map, as fast as it can. It takes some seconds.",
    "Spielt für sich eine Partie auf einer kleinen Karte, so schnell es geht. Das dauert ein paar Sekunden.",
    "Juega solo una partida en un mapa pequeño, lo más rápido posible. Tarda unos segundos.",
    "Joue seul une partie sur une petite carte, aussi vite que possible. Cela prend quelques secondes.",
    "Сам играет партию на маленькой карте так быстро, как может. Это занимает несколько секунд.",
    "在小地图上以最快速度自行进行一场比赛，需要几秒钟。",
    "Sam rozgrywa partię na małej mapie, tak szybko, jak umie. Trwa to kilka sekund.",
];
pub const STOP: Text = ["Stop", "Anhalten", "Parar", "Arrêter", "Стоп", "停止", "Zatrzymaj"];
pub const AGAIN: Text = ["Once more", "Noch einmal", "Otra vez", "Encore une fois", "Ещё раз", "再来一次", "Jeszcze raz"];
pub const RESULT: Text = ["Look at the last try", "Letzten Versuch ansehen", "Ver el último intento", "Voir le dernier essai", "Последняя проверка", "查看上次试玩", "Obejrzyj ostatnią próbę"];
pub const OPPONENT: Text = ["Against", "Gegen", "Contra", "Contre", "Против", "对手", "Przeciw"];
pub const OPPONENT_HELP: Text = [
    "Alone you see best how it builds, against somebody how it fights.",
    "Allein siehst du am besten, wie er baut, gegen jemanden, wie er kämpft.",
    "Solo se ve mejor cómo construye; contra alguien, cómo lucha.",
    "Seul, on voit mieux comment il construit ; contre quelqu'un, comment il se bat.",
    "В одиночку лучше видно, как он строит, против кого-то — как сражается.",
    "单独时最能看出如何建造，有对手时能看出如何战斗。",
    "Gdy gra bez przeciwnika, najlepiej widać, jak buduje, a przeciw komuś, jak walczy.",
];
pub const NOBODY: Text = ["nobody", "niemanden", "nadie", "personne", "никого", "无", "nikomu"];
pub const GAMES_OWN: Text = ["the one of the game", "den des Spiels", "el del juego", "celui du jeu", "игрока самой игры", "游戏自带的", "temu z gry"];
pub const ITSELF_BEFORE: Text = ["itself as it was", "sich selbst wie vorher", "sí mismo como era", "lui-même avant", "себя прежнего", "修改前的自己", "sobie sprzed zmian"];
pub const LEVEL: Text = ["Difficulty", "Schwierigkeit", "Dificultad", "Difficulté", "Сложность", "难度", "Trudność"];
pub const LEVEL_HELP: Text = [
    "How fast it thinks and works, for both.",
    "Wie schnell gedacht und gearbeitet wird, für beide.",
    "Con qué rapidez piensa y trabaja, para ambos.",
    "À quelle vitesse il pense et travaille, pour les deux.",
    "Как быстро он думает и работает, для обоих.",
    "双方思考和行动的速度。",
    "Jak szybko myśli i pracuje, dla obu.",
];
pub const LEVELS: [Text; 3] = [
    ["easy", "leicht", "fácil", "facile", "легко", "简单", "łatwy"],
    ["normal", "normal", "normal", "normal", "обычно", "普通", "normalny"],
    ["hard", "schwer", "difícil", "difficile", "трудно", "困难", "trudny"],
];
pub const LENGTH: Text = ["Playing time", "Spielzeit", "Tiempo de juego", "Temps de jeu", "Время игры", "游戏时间", "Czas gry"];
pub const LENGTH_HELP: Text = [
    "Minutes of the match, not of your time.",
    "Minuten der Partie, nicht deiner Zeit.",
    "Minutos de la partida, no de tu tiempo.",
    "Minutes de la partie, pas de ton temps.",
    "Минуты партии, а не твоего времени.",
    "比赛中的分钟数，而非实际时间。",
    "Minuty rozgrywki, a nie twojego czasu.",
];
pub const GAME: Text = ["Game", "Spiel", "Juego", "Jeu", "Игра", "游戏", "Gra"];
pub const GAME_HELP: Text = [
    "It can play several games. This is the one it is tried in.",
    "Er kann mehrere Spiele. In diesem wird er ausprobiert.",
    "Sabe jugar a varios juegos. En este se prueba.",
    "Il sait jouer à plusieurs jeux. Il est essayé dans celui-ci.",
    "Он умеет играть в несколько игр. Проверяется в этой.",
    "它会玩多款游戏，在这款中试玩。",
    "Umie grać w kilka gier. W tej jest próbowany.",
];
pub const MAP: Text = ["Map", "Karte", "Mapa", "Carte", "Карта", "地图", "Mapa"];
pub const MAP_HELP: Text = [
    "Each number is another land with another tribe. The same number is always the same.",
    "Jede Nummer ist ein anderes Land mit anderem Volk. Dieselbe Nummer ist immer gleich.",
    "Cada número es otra tierra con otro pueblo. El mismo número es siempre igual.",
    "Chaque numéro est une autre terre avec un autre peuple. Le même numéro est toujours pareil.",
    "Каждый номер — другая земля и другой народ. Один и тот же номер всегда одинаков.",
    "每个编号对应不同的地形和民族。相同编号始终相同。",
    "Każdy numer to inna kraina i inne plemię. Ten sam numer to zawsze to samo.",
];
pub const BESIDE: Text = ["Side by side with", "Daneben zeigen", "Comparar con", "À côté de", "Рядом показать", "并排比较", "Obok pokaż"];
pub const BESIDE_HELP: Text = [
    "Plays the same match with an older version too, so that you see what your changes do.",
    "Spielt dieselbe Partie auch mit einer älteren Fassung, damit du siehst, was deine Änderungen bewirken.",
    "Juega la misma partida también con una versión anterior, para que veas qué hacen tus cambios.",
    "Joue aussi la même partie avec une version plus ancienne, pour voir l'effet de tes changements.",
    "Играет ту же партию и с прежней версией, чтобы видеть, что дали изменения.",
    "同时用旧版本进行同一场比赛，以便看出更改的效果。",
    "Rozgrywa tę samą partię także starszą wersją, żeby było widać, co dają twoje zmiany.",
];
pub const BESIDES: [Text; 3] = [
    ["nothing", "nichts", "nada", "rien", "ничего", "无", "nic"],
    ["the last try", "letzter Versuch", "último intento", "dernier essai", "прошлая проверка", "上次试玩", "ostatnia próba"],
    ["how it was", "wie er war", "como era", "l'état initial", "как было", "最初的版本", "jak było"],
];
pub const NO_FILES: Text = [
    "Trying it needs the files of the game.",
    "Zum Ausprobieren werden die Dateien des Spiels gebraucht.",
    "Para probarlo hacen falta los archivos del juego.",
    "Il faut les fichiers du jeu pour l'essayer.",
    "Для проверки нужны файлы игры.",
    "试玩需要游戏文件。",
    "Do wypróbowania potrzebne są pliki gry.",
];

pub const MINUTE: Text = ["Minute", "Minute", "Minuto", "Minute", "Минута", "分钟", "Minuta"];
pub const MINUTE_HELP: Text = [
    "Go through the match: the map as it was then.",
    "Durch die Partie gehen: die Karte, wie sie da war.",
    "Recorrer la partida: el mapa como era entonces.",
    "Parcourir la partie : la carte telle qu'elle était.",
    "Листать партию: карта, какой она была тогда.",
    "浏览比赛过程：显示当时的地图。",
    "Przejrzyj rozgrywkę: mapa taka, jaka wtedy była.",
];
/// Land, buildings, soldiers, goods.
pub const CURVES: [Text; 4] = [
    ["Land", "Land", "Tierra", "Terres", "Земля", "领土", "Ziemia"],
    ["Buildings", "Gebäude", "Edificios", "Bâtiments", "Здания", "建筑", "Budynki"],
    ["Soldiers", "Soldaten", "Soldados", "Soldats", "Солдаты", "士兵", "Żołnierze"],
    ["Goods made", "Hergestellte Waren", "Mercancías hechas", "Biens produits", "Сделано товаров", "产出货物", "Wytworzone towary"],
];
pub const THIS: Text = ["This one", "Dieser", "Este", "Celui-ci", "Этот", "当前", "Ten"];
pub const OTHER: Text = ["Opponent", "Gegner", "Rival", "Adversaire", "Противник", "对手", "Przeciwnik"];
pub const BEFORE: Text = ["Before", "Vorher", "Antes", "Avant", "Прежде", "之前", "Przedtem"];
pub const RUNNING: Text = ["playing …", "spielt …", "jugando …", "joue …", "играет …", "进行中…", "gra …"];
pub const PLAYED: Text = ["Not decided when the time was up.", "Nach Ablauf der Zeit nicht entschieden.", "Sin decidir al acabar el tiempo.", "Pas de décision à la fin du temps.", "Время вышло, исход не решён.", "时间到，未分胜负。", "Nierozstrzygnięte, gdy minął czas."];
pub const PLAYED_ALONE: Text = ["The time is up.", "Die Zeit ist um.", "Se acabó el tiempo.", "Le temps est écoulé.", "Время вышло.", "时间到。", "Czas minął."];
pub const WON: Text = ["It has won.", "Er hat gewonnen.", "Ha ganado.", "Il a gagné.", "Он победил.", "获胜。", "Zwyciężył."];
pub const LOST: Text = ["It has lost.", "Er hat verloren.", "Ha perdido.", "Il a perdu.", "Он проиграл.", "落败。", "Przegrał."];
pub const LIMIT: Text = ["Stopped: it took too long.", "Angehalten: Es dauerte zu lange.", "Parado: tardaba demasiado.", "Arrêté : c'était trop long.", "Остановлено: слишком долго.", "已停止：耗时过长。", "Zatrzymano: trwało to za długo."];
pub const CANCELLED: Text = ["Stopped.", "Angehalten.", "Parado.", "Arrêté.", "Остановлено.", "已停止。", "Zatrzymano."];
pub const FAILED: Text = ["It could not be played:", "Es konnte nicht gespielt werden:", "No se pudo jugar:", "Impossible de jouer :", "Сыграть не удалось:", "无法进行：", "Nie udało się tego rozegrać:"];
pub const NEVER: Text = ["never", "nie", "nunca", "jamais", "никогда", "从未", "nigdy"];
pub const NO_PLACE: Text = ["no place for", "kein Platz für", "sin sitio para", "pas de place pour", "нет места для", "没有位置：", "brak miejsca na"];
pub const NOT_REACHED: Text = ["not reached", "nicht erreicht", "no alcanzada", "pas atteinte", "не достигнут", "未达到", "nieosiągnięte"];

// ------------------------------------------------------------------ the script

pub const FOR_AUTHORS: Text = ["For those who write programs", "Für alle, die programmieren", "Para quienes programan", "Pour ceux qui programment", "Для тех, кто программирует", "写给会编程的人", "Dla tych, którzy piszą programy"];
pub const SCRIPT: Text = ["Script", "Skript", "Script", "Script", "Скрипт", "脚本", "Skrypt"];
pub const SCRIPT_HELP: Text = [
    "A program in Lua beside plan and rules, for everything they cannot say. Nobody needs one.",
    "Ein Programm in Lua neben Plan und Regeln, für alles, was sie nicht ausdrücken können. Niemand braucht eins.",
    "Un programa en Lua junto al plan y las reglas, para todo lo que no pueden expresar. Nadie lo necesita.",
    "Un programme en Lua à côté du plan et des règles, pour tout ce qu'ils ne peuvent pas dire. Personne n'en a besoin.",
    "Программа на Lua рядом с планом и правилами — для всего, что ими не выразить. Она никому не обязательна.",
    "除计划和规则外的 Lua 程序，用来表达它们无法表达的内容。并非必需。",
    "Program w języku Lua obok planu i zasad, do wszystkiego, czego one nie umieją. Nikt go nie potrzebuje.",
];
pub const LINES: Text = ["Lines", "Zeilen", "Líneas", "Lignes", "Строк", "行数", "Wiersze"];
pub const MISTAKES: Text = ["Mistakes", "Fehler", "Errores", "Erreurs", "Ошибки", "错误", "Błędy"];
pub const NO_LINES: Text = ["No script yet", "Noch kein Skript", "Aún no hay script", "Pas encore de script", "Скрипта пока нет", "还没有脚本", "Nie ma jeszcze skryptu"];
pub const ABOUT_SCRIPTS: Text = [
    "Write it in any program for texts and paste it here. Or put it as a file with the ending .lua into the folder “minds” beside the savegames: there it needs a head, computer{ name = \"Otter\" }, and every change counts as soon as the game starts again.",
    "Schreib es in einem beliebigen Textprogramm und füge es hier ein. Oder leg es als Datei mit der Endung .lua in den Ordner „minds“ neben den Spielständen: Dort braucht es einen Kopf, computer{ name = \"Otter\" }, und jede Änderung gilt, sobald das Spiel neu startet.",
    "Escríbelo en cualquier programa de textos y pégalo aquí. O ponlo como archivo terminado en .lua en la carpeta «minds» junto a las partidas guardadas: allí necesita una cabecera, computer{ name = \"Otter\" }, y cada cambio vale en cuanto el juego vuelve a empezar.",
    "Écris-le dans n'importe quel programme de texte et colle-le ici. Ou mets-le comme fichier finissant par .lua dans le dossier « minds » à côté des sauvegardes : il lui faut alors un en-tête, computer{ name = \"Otter\" }, et chaque modification compte dès que le jeu redémarre.",
    "Напиши его в любом текстовом редакторе и вставь сюда. Или положи файлом с окончанием .lua в папку «minds» рядом с сохранениями: там ему нужен заголовок computer{ name = \"Otter\" }, и каждое изменение действует после перезапуска игры.",
    "可以在任何文本编辑器中编写并粘贴到这里。也可以作为以 .lua 结尾的文件放入存档旁边的“minds”文件夹：此时需要开头 computer{ name = \"Otter\" }，每次更改在重新启动游戏后生效。",
    "Napisz go w dowolnym programie do tekstów i wklej tutaj. Albo umieść go jako plik z końcówką .lua w folderze „minds” obok zapisów gry: tam potrzebuje nagłówka computer{ name = \"Otter\" }, a każda zmiana działa, gdy tylko gra ruszy ponownie.",
];
pub const WORDS: Text = ["What it can say", "Was es sagen kann", "Lo que puede decir", "Ce qu'il peut dire", "Что он умеет", "可用的函数", "Co umie powiedzieć"];
pub const WORDS_HELP: Text = [
    "All functions, each with an example. Pressing one copies the example.",
    "Alle Funktionen, jede mit einem Beispiel. Drücken kopiert das Beispiel.",
    "Todas las funciones, cada una con un ejemplo. Al pulsar se copia el ejemplo.",
    "Toutes les fonctions, chacune avec un exemple. Appuyer copie l'exemple.",
    "Все функции, каждая с примером. Нажатие копирует пример.",
    "所有函数，均附示例。按下即可复制示例。",
    "Wszystkie funkcje, każda z przykładem. Naciśnięcie kopiuje przykład.",
];
pub const PASTE_SCRIPT: Text = ["Paste a script", "Skript einfügen", "Pegar un script", "Coller un script", "Вставить скрипт", "粘贴脚本", "Wklej skrypt"];
pub const PASTE_SCRIPT_HELP: Text = [
    "Takes the text on the clipboard as the script. “Undo” brings the old one back.",
    "Nimmt den Text der Zwischenablage als Skript. „Rückgängig“ bringt das alte zurück.",
    "Toma el texto del portapapeles como script. «Deshacer» recupera el anterior.",
    "Prend le texte du presse-papiers comme script. « Annuler » ramène l'ancien.",
    "Берёт текст из буфера обмена как скрипт. «Отменить» вернёт прежний.",
    "将剪贴板中的文本作为脚本。可用“撤销”恢复原来的。",
    "Bierze tekst ze schowka jako skrypt. „Cofnij” przywróci stary.",
];
pub const COPY_SCRIPT: Text = ["Copy the script", "Skript kopieren", "Copiar el script", "Copier le script", "Копировать скрипт", "复制脚本", "Kopiuj skrypt"];
pub const COPY_SCRIPT_HELP: Text = [
    "Puts it on the clipboard, to go on writing in another program.",
    "Legt es in die Zwischenablage, um in einem anderen Programm weiterzuschreiben.",
    "Lo pone en el portapapeles, para seguir escribiendo en otro programa.",
    "Le met dans le presse-papiers, pour continuer à écrire dans un autre programme.",
    "Помещает его в буфер обмена, чтобы писать дальше в другой программе.",
    "放入剪贴板，以便在其他程序中继续编写。",
    "Umieszcza go w schowku, by pisać dalej w innym programie.",
];
pub const NO_SCRIPT: Text = ["This cannot be a script:", "Das kann kein Skript sein:", "Esto no puede ser un script:", "Cela ne peut pas être un script :", "Это не может быть скриптом:", "这不是有效的脚本：", "To nie może być skrypt:"];
pub const EXAMPLE_COPIED: Text = ["The example is copied.", "Das Beispiel ist kopiert.", "El ejemplo está copiado.", "L'exemple est copié.", "Пример скопирован.", "示例已复制。", "Przykład skopiowany."];

/// Every text of this file that is not empty by accident, for the tests.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_are_there() {
        let mut all = Vec::new();
        all.extend(TABS);
        all.extend(CURVES);
        all.extend(BESIDES);
        all.extend(LEVELS);
        all.extend(Cheat::ALL.into_iter().flat_map(|c| [cheat(c).0, cheat(c).1]));
        assert!(all.iter().flatten().all(|t| !t.trim().is_empty()));
    }
}
