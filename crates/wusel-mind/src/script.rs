// SPDX-License-Identifier: GPL-3.0-or-later

//! A program beside plan and rules, in the language of maps and modes ([`wusel_match::script`]).
//!
//! It is part of the [`Recipe`](crate::recipe::Recipe) and runs with every thought of its
//! [`Mind`], after the rules, with the same eyes and hands: it knows what its player could know, and
//! gives orders that a person could give. It runs at the host only, so it need not be the same on
//! every machine; what it keeps in `memory` is saved, everything else begins again after loading.
//!
//! Every function and property is a [`Row`]; out of the rows come the check before a match and the
//! help. Names are for ever.

use crate::mind::{Aims, Eyes, Hands, Mind, Object as About, Wish};
use crate::recipe::Recipe;
use crate::words::{self, Act, Ask, LAND, SOLDIERS, Text, Thing, Trait, Unit, Whom, say};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use wusel_lua::{Args, Error, Host, Lua, Object, Ref, Result, Table, Value, Went, Word};
use wusel_match::ai::Lasting;
use wusel_match::script::check::{self, Found};
use wusel_match::script::words::{did_you_mean, plain};
use wusel_match::script::{PRELUDE, api, lines};

/// What a row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// A function or a value for everybody.
    Global,
    /// The computer player itself: `me`.
    Me,
    Enemy,
    /// What `on`, `every`, `after`, `start` and `rule` answer with.
    Job,
}

enum Says {
    Own(Text),
    /// As the question and the action of a rule.
    Ask(Ask),
    Act(Act),
}

pub struct Row {
    pub of: Of,
    pub name: &'static str,
    /// What goes in, a question mark: it may be left out. `None`: it is a value.
    pub takes: Option<&'static str>,
    says: Says,
    pub example: &'static str,
}

impl Row {
    pub fn says(&self, language: &str) -> &'static str {
        match &self.says {
            Says::Own(t) => say(t, language),
            Says::Ask(a) => say(&a.words().help, language),
            Says::Act(a) => say(&a.words().help, language),
        }
    }

    /// How one gets there: `me:build`, `enemy.land`.
    pub fn path(&self) -> String {
        let of = match self.of {
            Of::Global => return self.name.into(),
            Of::Me => "me",
            Of::Enemy => "enemy",
            Of::Job => "handler",
        };
        format!("{of}{}{}", if self.takes.is_some() { ':' } else { '.' }, self.name)
    }

    /// As one writes it: `me:build(what, how many?)`.
    pub fn written(&self) -> String {
        match self.takes {
            Some(t) if t.starts_with('{') => format!("{}{t}", self.path()),
            Some(t) => format!("{}({t})", self.path()),
            None => self.path(),
        }
    }
}

macro_rules! rows {
    ($($of:ident { $($name:literal $takes:expr, $says:expr, $example:literal;)* })*) => {
        &[$($(Row { of: Of::$of, name: $name, takes: $takes, says: $says, example: $example },)*)*]
    };
}

pub static ROWS: &[Row] = rows! {
    Global {
        "me" None, Says::Own([
            "The computer player itself.",
            "Der Computerspieler selbst.",
            "El propio jugador del ordenador.",
            "Le joueur de l'ordinateur lui-même.",
            "Сам компьютерный игрок.",
            "电脑玩家自己。",
            "Sam gracz komputerowy.",
        ]), "print(me.soldiers)";
        "enemies" None, Says::Own([
            "A list of the players of other teams who are still in the match.",
            "Eine Liste der Spieler anderer Teams, die noch in der Partie sind.",
            "Una lista de los jugadores de otros equipos que siguen en la partida.",
            "La liste des joueurs d'autres équipes encore en jeu.",
            "Список игроков других команд, которые ещё в игре.",
            "仍在比赛中的其他队伍玩家的列表。",
            "Lista graczy innych drużyn, którzy jeszcze grają.",
        ]), "for _, e in ipairs(enemies) do print(e.number, e.soldiers) end";
        "match" None, Says::Own([
            "`match.time`: seconds since the beginning, at normal speed.",
            "`match.time`: Sekunden seit dem Anfang, bei normaler Geschwindigkeit.",
            "`match.time`: segundos desde el principio, a velocidad normal.",
            "`match.time` : secondes depuis le début, à vitesse normale.",
            "`match.time`: секунды с начала при обычной скорости.",
            "`match.time`：以正常速度计算的开局以来的秒数。",
            "`match.time`: sekundy od początku, przy normalnej prędkości.",
        ]), "if match.time > 20 * minute then me:attack() end";
        "memory" None, Says::Own([
            "A table that is saved with the match: numbers, texts, true and false and tables of them, up to 16 KB. Everything else begins again after loading.",
            "Eine Tabelle, die mit der Partie gespeichert wird: Zahlen, Texte, wahr und falsch und Tabellen daraus, bis 16 KB. Alles andere beginnt nach dem Laden von vorn.",
            "Una tabla que se guarda con la partida: números, textos, verdadero y falso y tablas de ellos, hasta 16 KB. Todo lo demás empieza de nuevo tras cargar.",
            "Une table sauvegardée avec la partie : nombres, textes, vrai et faux et tables de ceux-ci, jusqu'à 16 Ko. Tout le reste recommence après le chargement.",
            "Таблица, которая сохраняется вместе с игрой: числа, тексты, истина и ложь и таблицы из них, до 16 КБ. Всё остальное после загрузки начинается заново.",
            "随比赛一起保存的表：数字、文本、真假值以及由它们组成的表，最多 16 KB。其他内容在读档后重新开始。",
            "Tabela, która jest zapisywana razem z rozgrywką: liczby, teksty, prawda i fałsz oraz tabele z nich, do 16 KB. Wszystko inne po wczytaniu zaczyna się od nowa.",
        ]), "memory.attacks = (memory.attacks or 0) + 1";
        "minute" None, Says::Own([
            "60: the seconds of a minute.",
            "60: die Sekunden einer Minute.",
            "60: los segundos de un minuto.",
            "60 : les secondes d'une minute.",
            "60: секунд в минуте.",
            "60：一分钟的秒数。",
            "60: sekundy jednej minuty.",
        ]), "wait(5 * minute)";
        "random" Some("from?, to?"), Says::Own([
            "A random number: between two whole numbers, from 1 to one, or below 1.",
            "Eine Zufallszahl: zwischen zwei ganzen Zahlen, von 1 bis zu einer, oder unter 1.",
            "Un número al azar: entre dos números enteros, de 1 a uno, o menor que 1.",
            "Un nombre au hasard : entre deux nombres entiers, de 1 à un nombre, ou inférieur à 1.",
            "Случайное число: между двумя целыми, от 1 до данного или меньше 1.",
            "随机数：两个整数之间、从 1 到某个数，或小于 1。",
            "Liczba losowa: między dwiema liczbami całkowitymi, od 1 do jednej albo poniżej 1.",
        ]), "if random(100) <= 30 then me:expand(2) end";
        "every" Some("seconds, function"), Says::Own([
            "Does something again and again. A computer player thinks every 3, 8 or 20 seconds, depending on its level: more often is not possible.",
            "Tut etwas immer wieder. Ein Computerspieler denkt je nach Stufe alle 3, 8 oder 20 Sekunden nach: öfter geht nicht.",
            "Hace algo una y otra vez. Un jugador del ordenador piensa cada 3, 8 o 20 segundos según su nivel: más a menudo no es posible.",
            "Fait quelque chose encore et encore. Un joueur de l'ordinateur réfléchit toutes les 3, 8 ou 20 secondes selon son niveau : pas plus souvent.",
            "Делает что-то снова и снова. Компьютерный игрок думает каждые 3, 8 или 20 секунд, смотря по уровню: чаще нельзя.",
            "反复做某事。电脑玩家根据等级每 3、8 或 20 秒思考一次：不能更频繁。",
            "Robi coś wciąż od nowa. Gracz komputerowy myśli co 3, 8 lub 20 sekund, zależnie od poziomu: częściej się nie da.",
        ]), "every(60, function() if me.soldiers > 40 then me:attack(\"weakest\", 60) end end)";
        "after" Some("seconds, function"), Says::Own([
            "Does something later.",
            "Tut etwas später.",
            "Hace algo más tarde.",
            "Fait quelque chose plus tard.",
            "Делает что-то позже.",
            "稍后做某事。",
            "Robi coś później.",
        ]), "after(10 * minute, function() me:mood(\"attack\", 30, 20) end)";
        "start" Some("function"), Says::Own([
            "Lets something run beside the rest, which may wait.",
            "Lässt etwas neben allem anderen laufen, das auch warten darf.",
            "Deja que algo se ejecute junto al resto, y puede esperar.",
            "Fait tourner quelque chose à côté du reste, qui peut attendre.",
            "Запускает что-то рядом с остальным, и оно может ждать.",
            "让某段程序与其余部分同时运行，并且可以等待。",
            "Uruchamia coś obok reszty, co może czekać.",
        ]), "start(function() wait(5 * minute) me:expand(2) end)";
        "wait" Some("seconds"), Says::Own([
            "Waits. Everything else goes on meanwhile.",
            "Wartet. Alles andere geht inzwischen weiter.",
            "Espera. Todo lo demás sigue mientras tanto.",
            "Attend. Tout le reste continue pendant ce temps.",
            "Ждёт. Всё остальное тем временем продолжается.",
            "等待。其他内容同时继续。",
            "Czeka. Wszystko inne toczy się tymczasem dalej.",
        ]), "wait(30)";
        "wait_until" Some("function, seconds?"), Says::Own([
            "Waits until a function says yes, and answers what it said; nil if it takes longer than so many seconds.",
            "Wartet, bis eine Funktion ja sagt, und antwortet, was sie sagte; nil, wenn es länger als so viele Sekunden dauert.",
            "Espera hasta que una función diga que sí y responde lo que dijo; nil si tarda más de esos segundos.",
            "Attend qu'une fonction dise oui et répond ce qu'elle a dit ; nil si cela dure plus que ces secondes.",
            "Ждёт, пока функция не скажет «да», и отвечает тем, что она сказала; nil, если прошло больше стольких секунд.",
            "等待直到函数给出肯定答案，并返回该答案；超过给定秒数则返回 nil。",
            "Czeka, aż funkcja powie „tak”, i odpowiada, co powiedziała; nil, jeśli trwa to dłużej niż tyle sekund.",
        ]), "wait_until(function() return me.soldiers > 60 end)  me:attack(\"nearest\", 80)";
        "on" Some("event, function"), Says::Own([
            "Does something whenever something happens: \"attacked\", \"tower_lost\", \"tower_taken\", \"enemy_seen\", \"player_lost\", \"stage\".",
            "Tut etwas, sooft etwas geschieht: \"attacked\", \"tower_lost\", \"tower_taken\", \"enemy_seen\", \"player_lost\", \"stage\".",
            "Hace algo cada vez que ocurre algo: \"attacked\", \"tower_lost\", \"tower_taken\", \"enemy_seen\", \"player_lost\", \"stage\".",
            "Fait quelque chose chaque fois que quelque chose arrive : \"attacked\", \"tower_lost\", \"tower_taken\", \"enemy_seen\", \"player_lost\", \"stage\".",
            "Делает что-то каждый раз, когда что-то происходит: \"attacked\", \"tower_lost\", \"tower_taken\", \"enemy_seen\", \"player_lost\", \"stage\".",
            "每当某事发生时做某事：\"attacked\"、\"tower_lost\"、\"tower_taken\"、\"enemy_seen\"、\"player_lost\"、\"stage\"。",
            "Robi coś za każdym razem, gdy coś się dzieje: \"attacked\", \"tower_lost\", \"tower_taken\", \"enemy_seen\", \"player_lost\", \"stage\".",
        ]), "on(\"attacked\", function() me:mood(\"defence\", 30, 5) end)";
        "once" Some("event, function"), Says::Own([
            "The same, for one time.",
            "Dasselbe, für ein einziges Mal.",
            "Lo mismo, una sola vez.",
            "La même chose, une seule fois.",
            "То же самое, но один раз.",
            "同上，但只做一次。",
            "To samo, ale tylko raz.",
        ]), "once(\"enemy_seen\", function(e) print(e.player.number) end)";
        "rule" Some("{ when = …, does = … }"), Says::Own([
            "When all in `when` is true, all in `does` happens. It rests for `pause` minutes (1 if nothing is said) and does it at most `times` times.",
            "Wenn alles in `when` stimmt, geschieht alles in `does`. Sie ruht danach `pause` Minuten (1, wenn nichts dasteht) und tut es höchstens `times` Mal.",
            "Cuando todo en `when` es cierto, ocurre todo lo de `does`. Descansa `pause` minutos (1 si no se dice nada) y lo hace como mucho `times` veces.",
            "Quand tout dans `when` est vrai, tout dans `does` arrive. Elle se repose `pause` minutes (1 si rien n'est dit) et le fait au plus `times` fois.",
            "Когда всё в `when` верно, происходит всё в `does`. Затем отдыхает `pause` минут (1, если не указано) и делает это не больше `times` раз.",
            "当 `when` 中的一切成立时，执行 `does` 中的一切。之后休息 `pause` 分钟（未写则为 1），最多执行 `times` 次。",
            "Gdy wszystko w `when` jest prawdą, dzieje się wszystko w `does`. Odpoczywa `pause` minut (1, jeśli nic nie podano) i działa najwyżej `times` razy.",
        ]), "rule{ when = { { \"soldiers\", me, \">\", 60 } }, does = { { \"attack\", me, \"weakest\", 80 } }, pause = 5 }";
        "computer" Some("{ name = …, about = …, games = …, character = … }"), Says::Own([
            "The head of a computer player in a file of its own. `cheats = { \"sight\" }` names what it may that people may not.",
            "Der Kopf eines Computerspielers in einer eigenen Datei. `cheats = { \"sight\" }` nennt, was er darf und Menschen nicht.",
            "La cabecera de un jugador del ordenador en su propio archivo. `cheats = { \"sight\" }` nombra lo que él puede y las personas no.",
            "L'en-tête d'un joueur de l'ordinateur dans son propre fichier. `cheats = { \"sight\" }` nomme ce qu'il peut et que les gens ne peuvent pas.",
            "Заголовок компьютерного игрока в отдельном файле. `cheats = { \"sight\" }` называет, что ему можно, а людям нельзя.",
            "单独文件中电脑玩家的开头。`cheats = { \"sight\" }` 写明它可以而人类不可以的事。",
            "Nagłówek gracza komputerowego we własnym pliku. `cheats = { \"sight\" }` wymienia to, co jemu wolno, a ludziom nie.",
        ]), "computer{ name = \"Otter\", games = { \"s4\", \"s2\" }, character = { attack = 80 } }";
    }
    Me {
        "level" None, Says::Own([
            "1, 2 or 3: easy, normal, hard.",
            "1, 2 oder 3: leicht, normal, schwer.",
            "1, 2 o 3: fácil, normal, difícil.",
            "1, 2 ou 3 : facile, normal, difficile.",
            "1, 2 или 3: легко, нормально, трудно.",
            "1、2 或 3：简单、普通、困难。",
            "1, 2 lub 3: łatwy, normalny, trudny.",
        ]), "if me.level == 3 then me:expand(1) end";
        "stage" None, Says::Own([
            "The number of the stage of its plan, nil without a plan.",
            "Die Nummer der Phase seines Plans, nil ohne Plan.",
            "El número de la fase de su plan, nil sin plan.",
            "Le numéro de la phase de son plan, nil sans plan.",
            "Номер этапа его плана, nil без плана.",
            "其计划所处阶段的编号，没有计划则为 nil。",
            "Numer etapu jego planu, bez planu nil.",
        ]), "print(me.stage)";
        "soldiers" None, Says::Ask(Ask::Soldiers), "print(me.soldiers)";
        "enemy_soldiers" None, Says::Ask(Ask::EnemySoldiers), "if (me.enemy_soldiers or 0) > 50 then me:peace(5) end";
        "strength" None, Says::Ask(Ask::Strength), "if (me.strength or 0) > 150 then me:attack() end";
        "attackers" None, Says::Ask(Ask::Attackers), "print(me.attackers)";
        "attacking" None, Says::Ask(Ask::Attacking), "if me.attacking and me.attackers > 10 then me:retreat() end";
        "quiet" None, Says::Ask(Ask::Quiet), "print(me.quiet)";
        "lost" None, Says::Ask(Ask::Lost), "print(me.lost)";
        "conquered" None, Says::Ask(Ask::Conquered), "print(me.conquered)";
        "land" None, Says::Ask(Ask::Land), "if me.land < 200 then me:expand(1) end";
        "land_share" None, Says::Ask(Ask::LandShare), "print(me.land_share)";
        "towers" None, Says::Ask(Ask::Towers), "print(me.towers)";
        "sites" None, Says::Ask(Ask::Sites), "print(me.sites)";
        "idle" None, Says::Ask(Ask::Idle), "print(me.idle)";
        "mana" None, Says::Ask(Ask::Mana), "print(me.mana)";
        "count" Some("what"), Says::Own([
            "How many it has: goods in stock or finished buildings.",
            "Wie viele es hat: Waren auf Lager oder fertige Gebäude.",
            "Cuántos tiene: mercancías en almacén o edificios terminados.",
            "Combien il en a : marchandises en stock ou bâtiments terminés.",
            "Сколько у него есть: товаров на складе или готовых зданий.",
            "它有多少：库存货物或已完工的建筑。",
            "Ile ma: towary w zapasie lub ukończone budynki.",
        ]), "if me:count(\"board\") < 10 then me:build(\"sawmill\") end";
        "left" Some("what"), Says::Ask(Ask::Ground), "print(me:left(\"stone\"))";
        "want" Some("what, how many"), Says::Own([
            "So many of a building it shall have from now on, or \"soldiers\", or \"land\" in percent of that at the start. 0: it no longer wants any.",
            "So viele von einem Gebäude soll es ab jetzt haben, oder \"soldiers\", oder \"land\" in Prozent vom Anfang. 0: es will keine mehr.",
            "Tantos de un edificio debe tener desde ahora, o \"soldiers\", o \"land\" en porcentaje del inicial. 0: ya no quiere ninguno.",
            "Autant d'un bâtiment qu'il doit avoir désormais, ou \"soldiers\", ou \"land\" en pour cent du début. 0 : il n'en veut plus.",
            "Столько таких зданий у него должно быть отныне, или \"soldiers\", или \"land\" в процентах от начала. 0: больше не нужно.",
            "从现在起应拥有这么多某种建筑，或 \"soldiers\"，或以开局百分比计的 \"land\"。0：不再需要。",
            "Tyle budynków ma mieć od teraz, albo \"soldiers\", albo \"land\" w procentach tego z początku. 0: już żadnych nie chce.",
        ]), "me:want(\"woodcutter\", 5)  me:want(\"soldiers\", 80)";
        "build" Some("what, how many?"), Says::Act(Act::Build), "me:build(\"sawmill\", 2)";
        "expand" Some("how many?"), Says::Act(Act::Expand), "me:expand(2)";
        "tear_down" Some("what, how many?"), Says::Act(Act::TearDown), "me:tear_down(\"woodcutter\", 1)";
        "first" Some("good"), Says::Act(Act::First), "me:first(\"board\")";
        "attack" Some("whom?, percent?"), Says::Own([
            "Sends so many percent of its soldiers to an enemy, to \"weakest\", \"strongest\" or \"nearest\", else to the worst guarded tower. Answers true, or false and why not.",
            "Schickt so viel Prozent seiner Soldaten zu einem Gegner, zu \"weakest\", \"strongest\" oder \"nearest\", sonst zum schwächsten Turm. Antwortet true, oder false und warum nicht.",
            "Envía ese porcentaje de sus soldados a un enemigo, a \"weakest\", \"strongest\" o \"nearest\", o si no a la torre peor vigilada. Responde true, o false y por qué no.",
            "Envoie ce pourcentage de ses soldats vers un ennemi, vers \"weakest\", \"strongest\" ou \"nearest\", sinon vers la tour la moins gardée. Répond true, ou false et pourquoi.",
            "Посылает столько процентов своих солдат к врагу, к \"weakest\", \"strongest\" или \"nearest\", иначе к хуже всего охраняемой башне. Отвечает true или false и почему нет.",
            "派出相应百分比的士兵进攻某个敌人、\"weakest\"、\"strongest\" 或 \"nearest\"，否则进攻防守最弱的塔楼。返回 true，或 false 及原因。",
            "Wysyła tyle procent żołnierzy do wroga, do \"weakest\", \"strongest\" lub \"nearest\", a bez tego do najsłabiej strzeżonej wieży. Odpowiada true albo false i dlaczego nie.",
        ]), "me:attack(enemies[1], 60)";
        "retreat" Some(""), Says::Act(Act::Retreat), "me:retreat()";
        "peace" Some("minutes"), Says::Act(Act::Peace), "me:peace(10)";
        "mood" Some("trait, by how much, minutes?"), Says::Own([
            "Raises or lowers a trait for a while: \"attack\", \"defence\", \"expansion\", \"economy\", \"risk\", \"patience\", \"magic\".",
            "Erhöht oder senkt eine Eigenschaft für eine Weile: \"attack\", \"defence\", \"expansion\", \"economy\", \"risk\", \"patience\", \"magic\".",
            "Sube o baja un rasgo durante un tiempo: \"attack\", \"defence\", \"expansion\", \"economy\", \"risk\", \"patience\", \"magic\".",
            "Augmente ou baisse un trait pendant un moment : \"attack\", \"defence\", \"expansion\", \"economy\", \"risk\", \"patience\", \"magic\".",
            "Повышает или понижает черту характера на время: \"attack\", \"defence\", \"expansion\", \"economy\", \"risk\", \"patience\", \"magic\".",
            "在一段时间内提高或降低某个性格：\"attack\"、\"defence\"、\"expansion\"、\"economy\"、\"risk\"、\"patience\"、\"magic\"。",
            "Na jakiś czas podnosi lub obniża cechę: \"attack\", \"defence\", \"expansion\", \"economy\", \"risk\", \"patience\", \"magic\".",
        ]), "me:mood(\"attack\", 30, 10)";
        "go_to" Some("stage?"), Says::Act(Act::Stage), "me:go_to()";
    }
    Enemy {
        "number" None, Says::Own([
            "The player's number, from 1.",
            "Die Nummer des Spielers, ab 1.",
            "El número del jugador, desde 1.",
            "Le numéro du joueur, à partir de 1.",
            "Номер игрока, с 1.",
            "玩家编号，从 1 开始。",
            "Numer gracza, od 1.",
        ]), "print(enemies[1].number)";
        "alive" None, Says::Own([
            "Whether the player is still in it.",
            "Ob der Spieler noch dabei ist.",
            "Si el jugador sigue en juego.",
            "Si le joueur est encore en jeu.",
            "В игре ли ещё этот игрок.",
            "该玩家是否仍在比赛中。",
            "Czy gracz jeszcze gra.",
        ]), "print(enemies[1].alive)";
        "soldiers" None, Says::Own([
            "Its soldiers, as far as anybody of yours has seen them; nil: nobody has seen any.",
            "Seine Soldaten, soweit jemand von dir sie gesehen hat; nil: niemand hat welche gesehen.",
            "Sus soldados, hasta donde alguien de los tuyos los ha visto; nil: nadie ha visto ninguno.",
            "Ses soldats, pour autant que l'un des vôtres les ait vus ; nil : personne n'en a vu.",
            "Его солдаты, насколько их видели твои люди; nil: никто не видел.",
            "己方所见到的其士兵数量；nil：没人见过。",
            "Jego żołnierze, na ile widział ich ktoś od ciebie; nil: nikt żadnych nie widział.",
        ]), "if (enemies[1].soldiers or 0) < 20 then me:attack(enemies[1]) end";
        "land" None, Says::Own([
            "Its land as far as it is known, in percent of your own; nil: nobody has seen any.",
            "Sein Land, soweit bekannt, in Prozent vom eigenen; nil: niemand hat welches gesehen.",
            "Su tierra, hasta donde se conoce, en porcentaje de la propia; nil: nadie ha visto ninguna.",
            "Ses terres, pour autant qu'on les connaisse, en pour cent des vôtres ; nil : personne n'en a vu.",
            "Его земля, насколько известно, в процентах от своей; nil: никто не видел.",
            "已知的其领土，以己方领土的百分比计；nil：没人见过。",
            "Jego ziemia, na ile jest znana, w procentach twojej; nil: nikt żadnej nie widział.",
        ]), "print(enemies[1].land)";
    }
    Job {
        "stop" Some(""), Says::Own([
            "It does nothing any more.",
            "Es tut nichts mehr.",
            "Ya no hace nada.",
            "Il ne fait plus rien.",
            "Больше ничего не делает.",
            "不再做任何事。",
            "Nic już nie robi.",
        ]), "local h = every(30, function() print(me.soldiers) end)  h:stop()";
    }
};

/// What happens, and what is in the table that a function gets.
pub const EVENTS: [(&str, &[&str]); 6] = [
    ("attacked", &[]),
    ("tower_lost", &[]),
    ("tower_taken", &[]),
    ("enemy_seen", &["player"]),
    ("player_lost", &["player"]),
    ("stage", &["stage"]),
];

const ATTACKED: usize = 0;
const TOWER_LOST: usize = 1;
const TOWER_TAKEN: usize = 2;
const ENEMY_SEEN: usize = 3;
const PLAYER_LOST: usize = 4;
const STAGE: usize = 5;

pub fn row(of: Of, name: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.of == of && r.name == name)
}

/// Things that scripts hold. (They are not saved, so the numbers can change.)
const ME: u32 = 1;
const MATCH: u32 = 2;
const ENEMY: u32 = 3;
const JOB: u32 = 4;

/// Instructions of a thought; what is left goes on in the next one. Fifty milliseconds at most on a
/// slow machine, and only at the host.
const STEPS: u64 = 100_000;
/// Those of a line that never waits: more is a mistake.
const WITHOUT_WAITING: u64 = 1_000_000;
const IN_ONE_GO: u64 = 500_000;
/// Bytes of everything it holds, and of what is saved of it.
const MEMORY: u64 = 4 << 20;
pub const MOST_MEMORY: usize = 16 << 10;
/// Tables in tables in `memory`.
const DEEPEST: usize = 20;
/// Handlers, and lines that wait.
const MOST: usize = 500;
/// Errors until a handler is switched off.
const PATIENCE: u32 = 10;
/// Lines that nobody has read yet.
const MOST_SAID: usize = 500;
/// Mistakes that people hear of during a match.
const MOST_FAULTS: usize = 3;

/// What a program has said, with the second of the match.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub second: u32,
    /// A mistake, not something it printed.
    pub is_error: bool,
    pub text: String,
}

/// What is known about somebody of another team ([`Eyes::rivals`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rival {
    pub player: u8,
    pub soldiers: Option<u32>,
    /// Percent of the own land.
    pub land: Option<u32>,
}

struct Line {
    number: i64,
    thread: Ref,
    kept: Ref,
    /// What its function gets.
    value: Option<Ref>,
    /// Second of the match.
    from: u32,
    steps: u64,
    is_over: bool,
    /// The handler it belongs to.
    job: Option<i64>,
}

enum When {
    Every(u32, u32),
    /// Position in [`EVENTS`], and whether it is only for one time.
    On(usize, bool),
}

struct Job {
    function: Ref,
    when: When,
    failed: u32,
}

#[derive(Default)]
struct Own {
    level: u8,
    lines: Vec<Line>,
    jobs: BTreeMap<i64, Job>,
    last: i64,
    dice: u64,
    said: Vec<Said>,
    told: BTreeSet<String>,
    /// The first of them, for the people in the match.
    faults: Vec<String>,
    natives: Vec<Value>,
    rivals: Vec<Rival>,
    /// What it shall have, by the program's word.
    wants: Vec<(&'static Thing, u16)>,
    soldiers: Option<u16>,
    land: Option<u16>,
}

/// What the last thought knew, to find out what has happened.
#[derive(Default)]
struct Before {
    attackers: i64,
    lost: i64,
    conquered: i64,
    seen: BTreeSet<u8>,
    rivals: Vec<u8>,
    stage: Option<u16>,
}

/// A program that runs.
pub struct Script {
    lua: Lua,
    own: Own,
    before: Option<Before>,
    /// Compiled, until it begins.
    main: Option<Value>,
    /// See [`checksum`].
    text: u64,
    /// `memory` was too large when somebody last looked.
    measured: u32,
}

/// Lua as computer players have it.
fn lua(natives: &mut Vec<Value>) -> Result<Lua, String> {
    let mut lua = Lua::new();
    for gone in ["coroutine", "load", "collectgarbage"] {
        lua.set_global(gone, Value::Nil);
    }
    *natives = (0u32..).zip(ROWS).map(|(n, r)| lua.add(r.name, n)).collect();
    for (r, f) in ROWS.iter().zip(natives.iter()).filter(|(r, _)| r.of == Of::Global && r.takes.is_some()) {
        lua.set_global(r.name, f.clone());
    }
    let random = if let Value::Table(math) = lua.global("math") { lua.table(math).field("random") } else { Value::Nil };
    let memory = lua.add_table(Vec::new());
    let enemies = lua.add_table(Vec::new());
    for (name, v) in [
        ("me", object(ME, 0)),
        ("match", object(MATCH, 0)),
        ("minute", 60i64.into()),
        ("random", random),
        ("memory", memory),
        ("enemies", enemies),
    ] {
        lua.set_global(name, v);
    }
    let prelude = lua.compile(PRELUDE.0, PRELUDE.1.as_bytes()).map_err(|e| lines::explain(&e))?;
    lua.call(&mut wusel_lua::Nobody, prelude, Vec::new()).map_err(|e| lines::explain(&e))?;
    lua.set_most(MEMORY);
    Ok(lua)
}

/// To know a script again (FNV). It stands in savegames: never another way.
fn checksum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// `Err`: the line and what is wrong there.
fn compiled(lua: &mut Lua, text: &str) -> Result<Value, String> {
    lua.compile("script", text.as_bytes()).map_err(|e| {
        let said = wusel_lua::written(&e.value);
        said.strip_prefix("script:").map_or(said.clone(), |rest| format!("line {rest}"))
    })
}

fn object(class: u32, id: u64) -> Value {
    Value::Object(Object { class, id })
}

impl Script {
    /// `Err`: why it is no program.
    pub fn new(text: &str, level: u8, seed: u64) -> Result<Script, String> {
        let mut own = Own { level, dice: seed, ..Own::default() };
        let mut lua = lua(&mut own.natives)?;
        let main = compiled(&mut lua, text)?;
        lua.keep(main.clone());
        Ok(Script { lua, own, before: None, main: Some(main), text: checksum(text), measured: 0 })
    }

    /// What it has printed, and its mistakes, since somebody asked last.
    pub fn take_said(&mut self) -> Vec<Said> {
        std::mem::take(&mut self.own.said)
    }

    /// The first mistakes that nobody has asked for yet.
    pub fn take_faults(&mut self) -> Vec<String> {
        std::mem::take(&mut self.own.faults)
    }

    /// The last of it, for who only looks.
    pub fn said(&self) -> &[Said] {
        &self.own.said
    }

    /// One thought.
    pub fn think(&mut self, now: u32, mind: &mut Mind, eyes: &mut dyn Eyes, hands: &mut dyn Hands) {
        self.own.rivals = eyes.rivals();
        let there: Vec<Value> = self.own.rivals.iter().map(|r| object(ENEMY, r.player.into())).collect();
        let there = self.lua.add_table(there);
        self.lua.set_global("enemies", there);
        if let Some(main) = self.main.take() {
            self.own.start(&mut self.lua, main, now, None, None);
        }
        self.hear(now, mind, eyes);
        let due: Vec<i64> =
            self.own.jobs.iter().filter(|(_, j)| matches!(j.when, When::Every(_, next) if next <= now)).map(|(n, _)| *n).collect();
        for n in due {
            // (a round is left out while the last one still waits)
            let waits = self.own.lines.iter().any(|l| l.job == Some(n));
            let Some(job) = self.own.jobs.get_mut(&n) else { continue };
            if let When::Every(every, next) = &mut job.when {
                // (a mind that thinks slowly comes late, but as often as it should)
                *next = (*next + *every).max(now + 1);
            }
            let function = self.lua.kept(job.function).clone();
            if !waits {
                self.own.start(&mut self.lua, function, now, None, Some(n));
            }
        }
        let mut left = STEPS;
        while left > 0 {
            let Some(i) = self.own.lines.iter().position(|l| l.is_over || l.from <= now) else { break };
            if self.own.lines[i].is_over {
                self.own.end(&mut self.lua, i);
                continue;
            }
            left = left.saturating_sub(self.go_on(i, now, left, mind, eyes, hands));
        }
        if now >= self.measured + 60 {
            self.measured = now;
            if let Err(why) = self.kept() {
                self.own.error(now, why);
            }
        }
    }

    /// What has happened since the last thought.
    fn hear(&mut self, now: u32, mind: &Mind, eyes: &mut dyn Eyes) {
        let mut count = |ask| eyes.answer(ask, None).unwrap_or(0);
        let rivals = &self.own.rivals;
        let after = Before {
            attackers: count(Ask::Attackers),
            lost: count(Ask::Lost),
            conquered: count(Ask::Conquered),
            seen: rivals.iter().filter(|r| r.soldiers.is_some() || r.land.is_some()).map(|r| r.player).collect(),
            rivals: rivals.iter().map(|r| r.player).collect(),
            stage: mind.stage_key(),
        };
        let Some(before) = self.before.replace(after) else { return };
        let Some(after) = &self.before else { return };
        let mut news: Vec<(usize, Option<Value>)> = Vec::new();
        news.extend((before.attackers == 0 && after.attackers > 0).then_some((ATTACKED, None)));
        news.extend((after.lost > before.lost).then_some((TOWER_LOST, None)));
        news.extend((after.conquered > before.conquered).then_some((TOWER_TAKEN, None)));
        news.extend(after.seen.difference(&before.seen).map(|p| (ENEMY_SEEN, Some(object(ENEMY, (*p).into())))));
        news.extend(before.rivals.iter().filter(|p| !after.rivals.contains(p)).map(|p| (PLAYER_LOST, Some(object(ENEMY, (*p).into())))));
        news.extend((after.stage != before.stage).then(|| (STAGE, after.stage.map(|s| i64::from(s).into()))));
        for (what, part) in news {
            let (name, fields) = EVENTS[what];
            let listens = |j: &Job| matches!(j.when, When::On(e, _) if e == what);
            let who: Vec<i64> = self.own.jobs.iter().filter(|(_, j)| listens(j)).map(|(n, _)| *n).collect();
            for n in who {
                let mut e = Table::from(Vec::new());
                e.set("event".into(), name.into());
                if let (Some(field), Some(v)) = (fields.first(), &part) {
                    e.set((*field).into(), v.clone());
                }
                let e = self.lua.add_table(e);
                let e = self.lua.keep(e);
                let Some(job) = self.own.jobs.get(&n) else { continue };
                let (function, once) = (self.lua.kept(job.function).clone(), matches!(job.when, When::On(_, true)));
                self.own.start(&mut self.lua, function, now, Some(e), Some(n));
                if once {
                    self.own.stop(&mut self.lua, n);
                }
            }
        }
    }

    /// A line goes on; answers how many steps that took.
    fn go_on(&mut self, i: usize, now: u32, most: u64, mind: &mut Mind, eyes: &mut dyn Eyes, hands: &mut dyn Hands) -> u64 {
        let (thread, number, job) = (self.own.lines[i].thread, self.own.lines[i].number, self.own.lines[i].job);
        let mut args: Vec<Value> = self.own.lines[i].value.take().map(|v| self.lua.let_go(v)).into_iter().collect();
        let (mut used, mut asked);
        used = 0;
        let went = loop {
            let mut desk = Desk { own: &mut self.own, mind: &mut *mind, eyes: &mut *eyes, hands: &mut *hands, now, asked: None };
            self.lua.patience = (most - used).saturating_add(IN_ONE_GO);
            let went = self.lua.go_on(&mut desk, thread, std::mem::take(&mut args), most - used);
            asked = desk.asked.take();
            used += self.lua.steps().max(1);
            if !matches!(went, Ok(Went::Paused)) || used >= most {
                break went;
            }
            if !self.lua.tidy() {
                break Err(Error::new("it needs too much memory"));
            }
        };
        // (others may have come and gone meanwhile)
        let Some(i) = self.own.lines.iter().position(|l| l.number == number) else { return used };
        let line = &mut self.own.lines[i];
        line.steps += used;
        let done = match went {
            Ok(Went::Paused) if line.steps <= WITHOUT_WAITING => return used,
            Ok(Went::Paused) => Err(Error { value: "this runs for too long without waiting".into(), places: self.lua.places(thread) }),
            Ok(Went::Waits(_)) => {
                (line.steps, line.from) = (0, asked.unwrap_or(now + 1));
                return used;
            }
            Ok(Went::Over(_)) => Ok(()),
            Err(e) => Err(e),
        };
        self.own.end(&mut self.lua, i);
        if let Err(e) = done {
            let why = lines::explain(&e);
            self.own.error(now, why.clone());
            let failed = job.and_then(|n| self.own.jobs.get_mut(&n)).map(|j| {
                j.failed += 1;
                j.failed
            });
            if let Some(n) = job.filter(|_| failed == Some(PATIENCE)) {
                self.own.stop(&mut self.lua, n);
                self.own.error(now, format!("{why} – it failed {PATIENCE} times and is switched off"));
            }
        }
        used
    }

    /// What it wants besides plan and rules: first of all, and in place of their goals.
    pub fn add_to(&self, aims: &mut Aims) {
        for (thing, n) in self.own.wants.iter().rev() {
            let other = aims.wants.iter().position(|w| w.0 == *thing).map_or(0, |i| aims.wants.remove(i).1);
            aims.wants.insert(0, (*thing, other.max(*n)));
        }
        aims.soldiers = self.own.soldiers.or(aims.soldiers);
        aims.land = self.own.land.or(aims.land);
    }

    /// `memory` and its wants. `Err`: why that cannot be saved.
    fn kept(&self) -> Result<Vec<u8>, String> {
        let mut room = MOST_MEMORY;
        let memory =
            to_json(&self.lua, &self.lua.global("memory"), 0, &mut room).ok_or("`memory` cannot be saved: there is too much in it")?;
        let wants: Vec<(&str, u16)> = self.own.wants.iter().map(|(t, n)| (t.name, *n)).collect();
        let all = json!({ "memory": memory, "wants": wants, "soldiers": self.own.soldiers, "land": self.own.land }).to_string();
        if all.len() > MOST_MEMORY {
            return Err(format!("`memory` cannot be saved: it has {} KB, and {} are allowed", all.len() >> 10, MOST_MEMORY >> 10));
        }
        Ok(all.into_bytes())
    }

    /// For a savegame of any version.
    pub fn lasting(&self) -> Option<Lasting> {
        Some(Lasting { of: self.text, notes: String::from_utf8(self.kept().ok()?).ok()? })
    }

    /// Before the first thought. What cannot be read is left alone: it may come from anywhere.
    pub fn recall(&mut self, lasting: &Lasting, now: u32) {
        if lasting.of != self.text {
            return self.own.error(now, "this is not the script that was saved: `memory` begins empty".into());
        }
        let notes = Some(&lasting.notes).filter(|n| n.len() <= MOST_MEMORY);
        let Some(all) = notes.and_then(|n| serde_json::from_str::<serde_json::Value>(n).ok()) else { return };
        let memory = from_json(&mut self.lua, &all["memory"]);
        if matches!(memory, Value::Table(_)) {
            self.lua.set_global("memory", memory);
        }
        let number = |v: &serde_json::Value| v.as_u64().map(|n| n.min(1000) as u16);
        let wants = all["wants"].as_array().into_iter().flatten();
        self.own.wants = wants.filter_map(|w| Some((words::building_named(w[0].as_str()?)?, number(&w[1])?.min(200)))).take(200).collect();
        (self.own.soldiers, self.own.land) = (number(&all["soldiers"]), number(&all["land"]));
    }
}

/// Tables as lists of pairs: their keys may be numbers. What has no text, like functions, is left
/// out. `None`: too deep, or more things than `room`.
fn to_json(lua: &Lua, v: &Value, depth: usize, room: &mut usize) -> Option<serde_json::Value> {
    *room = room.checked_sub(1)?;
    Some(match v {
        Value::Bool(b) => json!(b),
        Value::Int(n) => json!(n),
        Value::Num(n) => json!(n),
        Value::Text(t) => json!(t.to_string()),
        Value::Table(_) if depth >= DEEPEST => return None,
        Value::Table(t) => {
            let mut all = Vec::new();
            for (k, v) in lua.table(*t).iter() {
                let (k, v) = (to_json(lua, &k, depth + 1, room)?, to_json(lua, v, depth + 1, room)?);
                if !k.is_null() && !v.is_null() {
                    all.push(json!([k, v]));
                }
            }
            all.into()
        }
        _ => serde_json::Value::Null,
    })
}

fn from_json(lua: &mut Lua, v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Bool(b) => (*b).into(),
        serde_json::Value::Number(n) => n.as_i64().map(Value::from).or_else(|| n.as_f64().map(Value::from)).unwrap_or_default(),
        serde_json::Value::String(s) => s.as_str().into(),
        serde_json::Value::Array(pairs) => {
            let mut t = Table::from(Vec::new());
            for pair in pairs {
                let (k, v) = (from_json(lua, &pair[0]), from_json(lua, &pair[1]));
                if !k.is_nil() {
                    t.set(k, v);
                }
            }
            lua.add_table(t)
        }
        _ => Value::Nil,
    }
}

impl Own {
    fn number(&mut self) -> i64 {
        self.last += 1;
        self.last
    }

    fn say(&mut self, second: u32, is_error: bool, text: String) {
        if self.said.len() >= MOST_SAID {
            self.said.remove(0);
        }
        self.said.push(Said { second, is_error, text });
    }

    /// Each only once: a handler fails again and again.
    fn error(&mut self, now: u32, text: String) {
        if self.told.len() < MOST_SAID && self.told.insert(text.clone()) {
            log::warn!("the script of a computer player: {text}");
            if self.told.len() <= MOST_FAULTS {
                self.faults.push(text.clone());
            }
            self.say(now, true, text);
        }
    }

    fn start(&mut self, lua: &mut Lua, function: Value, from: u32, value: Option<Ref>, job: Option<i64>) -> Option<i64> {
        if self.lines.len() >= MOST {
            value.map(|v| lua.let_go(v));
            self.error(from, format!("more than {MOST} lines wait: one was left out"));
            return None;
        }
        let thread = lua.thread(function);
        let kept = lua.keep(Value::Thread(thread));
        let number = self.number();
        self.lines.push(Line { number, thread, kept, value, from, steps: 0, is_over: false, job });
        Some(number)
    }

    fn end(&mut self, lua: &mut Lua, i: usize) {
        let line = self.lines.remove(i);
        lua.let_go(line.kept);
        line.value.map(|v| lua.let_go(v));
    }

    /// A handler is gone, or a line that waits ends.
    fn stop(&mut self, lua: &mut Lua, n: i64) {
        if let Some(job) = self.jobs.remove(&n) {
            lua.let_go(job.function);
        }
        self.lines.iter_mut().filter(|l| l.number == n).for_each(|l| l.is_over = true);
    }
}

/// What a running program asks.
struct Desk<'a> {
    own: &'a mut Own,
    mind: &'a mut Mind,
    eyes: &'a mut dyn Eyes,
    hands: &'a mut dyn Hands,
    now: u32,
    /// Second until which it waits.
    asked: Option<u32>,
}

type Answer = Result<Vec<Value>>;

/// A building or a good by its word.
fn thing(name: &str, all: &'static [Thing]) -> Option<&'static Thing> {
    let name = plain(name);
    all.iter().find(|t| plain(t.name) == name)
}

fn unknown(name: &str, all: &[&'static [Thing]]) -> String {
    let there: Vec<String> = all.iter().flat_map(|a| a.iter()).map(|t| plain(t.name)).collect();
    format!("there is no \"{name}\"{}", did_you_mean(name, there.iter().map(String::as_str)))
}

fn seconds(a: &Args, i: usize) -> Result<u32> {
    let s = a.number(i)?;
    if s.is_nan() || s < 0.0 { Err(Error::new("seconds are a number from 0")) } else { Ok(s.ceil().clamp(1.0, 1e8) as u32) }
}

fn function(a: &Args, i: usize) -> Result<Value> {
    match a.get(i) {
        f @ (Value::Function(_) | Value::Native(_)) => Ok(f.clone()),
        v => Err(Error::new(format!("a function is wanted here, not a {}", v.kind()))),
    }
}

/// Why nothing here is called like that.
fn no_such(of: Of, name: &str) -> String {
    let there = ROWS.iter().filter(|r| r.of == of).map(|r| r.name);
    let like = did_you_mean(name, there);
    if like.is_empty() && api::rows().iter().any(|r| r.name == name) {
        return format!("a computer player has no `{name}`: it knows only what people see and gives only orders that they could give");
    }
    format!("{} no `{name}`{like}", if of == Of::Enemy { "an enemy has" } else { "a computer player has" })
}

impl Desk<'_> {
    fn act(&mut self, act: Act, of: About, n: i64, minutes: i64) -> Answer {
        let wish = Wish { act, of, n, minutes };
        Ok(match self.mind.carry_out(&wish, self.now, self.eyes, self.hands) {
            Ok(()) => vec![true.into()],
            Err(why) => vec![false.into(), why.text("en").into()],
        })
    }

    fn building(&self, a: &Args) -> Result<&'static Thing> {
        let name = a.text(0)?.to_string();
        thing(&name, &words::BUILDINGS).ok_or_else(|| Error::new(unknown(&name, &[&words::BUILDINGS])))
    }

    fn whom(&self, v: &Value) -> Result<Whom> {
        const HOW: &str = "attack an enemy, \"weakest\", \"strongest\", \"nearest\" or \"easiest\"";
        match v {
            Value::Nil => Ok(Whom::Easiest),
            Value::Object(o) if o.class == ENEMY => Ok(Whom::Player(o.id as u8)),
            Value::Text(t) => Whom::named(&plain(&t.to_string())).ok_or_else(|| Error::new(HOW)),
            _ => Err(Error::new(HOW)),
        }
    }

    fn listen(&mut self, lua: &mut Lua, a: &Args, once: bool) -> Answer {
        let name = a.text(0)?.to_string();
        let what = EVENTS.iter().position(|e| e.0 == plain(&name)).ok_or_else(|| Error::new(no_event(&name)))?;
        // (rules give a table for what they want to hear of: nothing can be chosen here)
        let at = if let Value::Table(t) = a.get(1) {
            if lua.table(*t).iter().next().is_some() {
                return Err(Error::new("nothing can be chosen of the events of a computer player"));
            }
            2
        } else {
            1
        };
        let f = function(a, at)?;
        self.job(lua, f, When::On(what, once))
    }

    fn job(&mut self, lua: &mut Lua, function: Value, when: When) -> Answer {
        if self.own.jobs.len() >= MOST {
            return Err(Error::new(format!("no more than {MOST} handlers")));
        }
        let n = self.own.number();
        let function = lua.keep(function);
        self.own.jobs.insert(n, Job { function, when, failed: 0 });
        Ok(vec![object(JOB, n as u64)])
    }

    fn global(&mut self, lua: &mut Lua, name: &str, a: &Args) -> Answer {
        match name {
            "every" => {
                let every = seconds(a, 0)?;
                let f = function(a, 1)?;
                self.job(lua, f, When::Every(every, self.now + every))
            }
            "after" | "start" => {
                let (from, at) = if name == "after" { (self.now + seconds(a, 0)?, 1) } else { (self.now, 0) };
                let f = function(a, at)?;
                Ok(self.own.start(lua, f, from, None, None).map(|n| object(JOB, n as u64)).into_iter().collect())
            }
            "wait" => {
                self.asked = Some(self.now + seconds(a, 0)?);
                lua.wait(Vec::new());
                Ok(Vec::new())
            }
            "on" => self.listen(lua, a, false),
            "once" => self.listen(lua, a, true),
            // (it was read before the match)
            "computer" => Ok(Vec::new()),
            _ => Err(Error::new("this version does not have this function")),
        }
    }

    fn mine(&mut self, name: &str, a: &Args) -> Answer {
        let many = |i: usize| a.integer_or(i, 1);
        match name {
            "count" | "left" => {
                let what = a.text(0)?.to_string();
                let good = thing(&what, &words::GOODS);
                let ask = match (name, good, thing(&what, &words::BUILDINGS)) {
                    ("left", Some(g), _) => (Ask::Ground, g),
                    ("count", Some(g), _) => (Ask::Stock, g),
                    ("count", _, Some(b)) => (Ask::Buildings, b),
                    ("left", ..) => return Err(Error::new(unknown(&what, &[&words::GOODS]))),
                    _ => return Err(Error::new(unknown(&what, &[&words::GOODS, &words::BUILDINGS]))),
                };
                let n = self.eyes.answer(ask.0, Some(ask.1));
                Ok(vec![if name == "count" { n.unwrap_or(0).into() } else { n.map_or(Value::Nil, Value::from) }])
            }
            "want" => {
                let what = plain(&a.text(0)?.to_string());
                let n = a.integer(1)?.clamp(0, 1000) as u16;
                match what.as_str() {
                    SOLDIERS => self.own.soldiers = (n > 0).then_some(n),
                    LAND => self.own.land = (n > 0).then_some(n),
                    _ => {
                        let b = self.building(a)?;
                        match self.own.wants.iter_mut().find(|w| w.0 == b) {
                            Some(w) => w.1 = n.min(200),
                            None => self.own.wants.push((b, n.min(200))),
                        }
                        self.own.wants.retain(|w| w.1 > 0);
                    }
                }
                Ok(Vec::new())
            }
            "build" => {
                let b = self.building(a)?;
                self.act(Act::Build, About::Thing(b), many(1)?.clamp(1, 100), 0)
            }
            "tear_down" => {
                let b = self.building(a)?;
                self.act(Act::TearDown, About::Thing(b), many(1)?.clamp(1, 20), 0)
            }
            "first" => {
                let what = a.text(0)?.to_string();
                let good = thing(&what, &words::GOODS).ok_or_else(|| Error::new(unknown(&what, &[&words::GOODS])))?;
                self.act(Act::First, About::Thing(good), 0, 0)
            }
            "expand" => self.act(Act::Expand, About::Nothing, many(0)?.clamp(1, 100), 0),
            "attack" => {
                let whom = self.whom(a.get(0))?;
                self.act(Act::Attack, About::Enemy(whom), a.integer_or(1, 100)?.clamp(1, 100), 0)
            }
            "retreat" => self.act(Act::Retreat, About::Nothing, 0, 0),
            "peace" => self.act(Act::Peace, About::Nothing, 0, a.integer(0)?.clamp(0, 600)),
            "mood" => {
                let name = a.text(0)?.to_string();
                let known = || words::TRAITS.iter().map(|t| t.name);
                let t = Trait::named(&plain(&name))
                    .ok_or_else(|| Error::new(format!("there is no trait \"{name}\"{}", did_you_mean(&name, known()))))?;
                self.act(Act::Mood, About::Trait(t), a.integer(1)?.clamp(-100, 100), a.integer_or(2, 5)?.clamp(1, 600))
            }
            "go_to" => {
                let key = if a.get(0).is_nil() { None } else { Some(a.integer(0)?.clamp(0, u16::MAX.into()) as u16) };
                self.act(Act::Stage, About::Stage(key), 0, 0)
            }
            _ => Err(Error::new("this version does not have this function")),
        }
    }

    /// `None`: there is no such property.
    fn of_mine(&mut self, name: &str) -> Option<Value> {
        let whole = |n: Option<i64>| n.map_or(Value::Nil, Value::from);
        match name {
            "level" => return Some(i64::from(self.own.level).into()),
            "stage" => return Some(whole(self.mind.stage_key().map(i64::from))),
            _ => {}
        }
        let Says::Ask(ask) = &row(Of::Me, name).filter(|r| r.takes.is_none())?.says else { return None };
        let n = self.eyes.answer(*ask, None);
        Some(if ask.words().unit == Unit::YesNo { (n.unwrap_or(0) != 0).into() } else { whole(n) })
    }

    fn of_enemy(&self, player: u64, name: &str) -> Option<Value> {
        let there = self.own.rivals.iter().find(|r| u64::from(r.player) == player);
        let whole = |n: Option<u32>| n.map_or(Value::Nil, |n| i64::from(n).into());
        Some(match name {
            "number" => (player as i64).into(),
            "alive" => there.is_some().into(),
            "soldiers" => whole(there.and_then(|r| r.soldiers)),
            "land" => whole(there.and_then(|r| r.land)),
            _ => return None,
        })
    }
}

fn no_event(name: &str) -> String {
    format!("a computer player hears of no event \"{name}\"{}", did_you_mean(name, EVENTS.iter().map(|e| e.0)))
}

impl Host for Desk<'_> {
    fn call(&mut self, lua: &mut Lua, n: u32, mut args: Args) -> Answer {
        let Some(row) = ROWS.get(n as usize) else { return Err(Error::new("this version does not have this function")) };
        // (some of them look at the whole land)
        lua.charge(if row.of == Of::Me { 200 } else { 20 });
        if row.of == Of::Global {
            return self.global(lua, row.name, &args);
        }
        let me = if args.0.is_empty() { Value::Nil } else { args.0.remove(0) };
        match (row.of, &me) {
            (Of::Me, Value::Object(o)) if [ME, MATCH].contains(&o.class) => self.mine(row.name, &args),
            (Of::Job, Value::Object(o)) if o.class == JOB => {
                self.own.stop(lua, o.id as i64);
                Ok(Vec::new())
            }
            _ => Err(Error::new(format!("write it with a colon: {}", row.written()))),
        }
    }

    fn get(&mut self, lua: &mut Lua, o: Object, key: &Value) -> Result<Value> {
        lua.charge(100);
        let Some(name) = key.text().map(|t| t.to_string()) else { return Ok(Value::Nil) };
        let of = match o.class {
            ENEMY => Of::Enemy,
            JOB => Of::Job,
            _ => Of::Me,
        };
        if o.class == MATCH && name == "time" {
            return Ok(i64::from(self.now).into());
        }
        if let Some(n) = ROWS.iter().position(|r| r.of == of && r.name == name && r.takes.is_some()) {
            return Ok(self.own.natives.get(n).cloned().unwrap_or_default());
        }
        let there = match of {
            Of::Enemy => self.of_enemy(o.id, &name),
            Of::Me => self.of_mine(&name),
            _ => None,
        };
        there.ok_or_else(|| Error::new(no_such(of, &name)))
    }

    fn set(&mut self, _: &mut Lua, _: Object, key: &Value, _: Value) -> Result<()> {
        Err(Error::new(format!("`{}` cannot be changed; keep things in variables or in `memory`", wusel_lua::written(key))))
    }

    fn name(&mut self, o: Object) -> String {
        match o.class {
            ME => "me".into(),
            MATCH => "match".into(),
            ENEMY => format!("enemy {}", o.id),
            _ => "handler".into(),
        }
    }

    fn print(&mut self, line: &str) {
        self.own.say(self.now, false, line.chars().take(500).collect());
    }

    fn random(&mut self) -> u32 {
        // (splitmix64)
        self.own.dice = self.own.dice.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.own.dice;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z >> 32) as u32
    }
}

// ------------------------------------------------------------------ its head

/// What may stand in a head.
const IN_HEAD: [&str; 6] = ["name", "about", "author", "games", "character", "cheats"];

struct Reader(Option<serde_json::Value>);

impl Reader {
    fn head(&self, lua: &Lua, v: &Value) -> Result<serde_json::Value> {
        let Value::Table(t) = v else { return Err(Error::new("a computer player begins with computer{ name = \"…\" }")) };
        let mut head = serde_json::Map::new();
        for (key, v) in lua.table(*t).iter() {
            let key = wusel_lua::written(&key);
            let wrong = |how: &str| Error::new(format!("`{key}` is written like this: {how}"));
            let list = |v: &Value| {
                if let Value::Table(t) = v { Some(lua.table(*t).iter().map(|(k, v)| (k, v.clone())).collect::<Vec<_>>()) } else { None }
            };
            let value = match key.as_str() {
                "name" | "about" | "author" => json!(v.text().ok_or_else(|| wrong("\"a text\""))?.to_string()),
                "games" => {
                    let all = list(v).ok_or_else(|| wrong("{ \"s4\", \"s2\" }"))?;
                    json!(all.iter().map(|g| wusel_lua::written(&g.1)).collect::<Vec<_>>())
                }
                "character" => {
                    let mut character = BTreeMap::new();
                    for (k, v) in list(v).ok_or_else(|| wrong("{ attack = 80, defence = 20 }"))? {
                        let name = plain(&wusel_lua::written(&k));
                        if Trait::named(&name).is_none() {
                            return Err(Error::new(format!(
                                "there is no trait \"{name}\"{}",
                                did_you_mean(&name, words::TRAITS.iter().map(|t| t.name))
                            )));
                        }
                        character.insert(name, v.integer().ok_or_else(|| wrong("{ attack = 80, defence = 20 }"))?);
                    }
                    json!(character)
                }
                "cheats" => {
                    let mut cheats = serde_json::Map::new();
                    for (_, v) in list(v).ok_or_else(|| wrong("{ \"sight\", \"goods\" }"))? {
                        let name = plain(&wusel_lua::written(&v));
                        if wusel_match::ai::Cheat::from_name(&name).is_none() {
                            let all = wusel_match::ai::Cheat::ALL.map(|c| c.name());
                            return Err(Error::new(format!("there is no cheat \"{name}\"{}", did_you_mean(&name, all))));
                        }
                        cheats.insert(name, json!(true));
                    }
                    cheats.into()
                }
                _ => return Err(Error::new(format!("there is no `{key}` here{}", did_you_mean(&key, IN_HEAD)))),
            };
            head.insert(key, value);
        }
        Ok(head.into())
    }
}

impl Host for Reader {
    fn call(&mut self, lua: &mut Lua, n: u32, args: Args) -> Answer {
        if ROWS.get(n as usize).is_some_and(|r| r.name == "computer") {
            self.0 = Some(self.head(lua, args.get(0))?);
            return Err(Error::new("that is enough"));
        }
        Err(Error::new("computer{ … } has to stand before everything else"))
    }

    fn get(&mut self, _: &mut Lua, _: Object, _: &Value) -> Result<Value> {
        Err(Error::new("computer{ … } has to stand before everything else"))
    }
}

/// Whether it can be read as a program at all.
pub fn check(text: &str) -> Result<(), String> {
    check::read(text).map(drop).map_err(|f| if f.line > 0 { format!("line {}: {}", f.line, f.text) } else { f.text })
}

/// Does it say what it is called?
pub fn has_head(text: &str) -> bool {
    check::read(text).is_ok_and(|g| g.read.iter().any(|(name, _)| name == "computer"))
}

/// A text with nothing but a program: its head says the rest. What it does not mention stays as it
/// is in `base`.
pub fn read(text: &str, base: &Recipe) -> Result<Recipe, String> {
    let mut lua = lua(&mut Vec::new())?;
    let main = compiled(&mut lua, text)?;
    lua.patience = STEPS;
    let mut reader = Reader(None);
    let went = lua.call(&mut reader, main, Vec::new());
    let head = match (reader.0, went) {
        (Some(head), _) => head,
        (None, Err(e)) => return Err(lines::explain(&e)),
        (None, Ok(_)) => return Err("a computer player begins with computer{ name = \"…\" }".into()),
    };
    let mut all = serde_json::to_value(base).map_err(|e| e.to_string())?;
    for (key, v) in head.as_object().into_iter().flatten() {
        all[key] = v.clone();
    }
    if all["name"].as_str().is_none_or(|n| n.trim().is_empty()) {
        return Err("a computer player needs a `name`".into());
    }
    if base.games.is_empty() && all["games"].as_array().is_none_or(Vec::is_empty) {
        all["games"] = json!(["s4", "s2"]);
    }
    all["script"] = json!(text);
    Recipe::from_value(all).map(|r| r.0).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ mistakes

/// Functions of `me` whose first argument is a word for something in the games.
const WITH_WORDS: [&str; 6] = ["count", "left", "want", "build", "tear_down", "first"];

/// All mistakes that can be seen without running it, in the order of the lines.
pub fn mistakes(text: &str) -> Vec<Found> {
    let globals = match check::read(text) {
        Ok(g) => g,
        Err(f) => return vec![f],
    };
    let mut found = Vec::new();
    let mut error = |line: u32, text: String| found.push(Found { line, text, is_error: true });
    let is_set = |n: &str| globals.set.iter().any(|s| s == n);
    let mut told = BTreeSet::new();
    for (name, line) in &globals.read {
        if row(Of::Global, name).is_some() || is_set(name) || check::globals().any(|g| g == name) || !told.insert(name) {
            continue;
        }
        let why = match check::instead(name) {
            Some(instead) => format!("there is no `{name}`: {instead}"),
            None if api::row(api::Of::Global, name).is_some() => format!("a computer player has no `{name}`, only maps and modes do"),
            None => {
                let there = ROWS.iter().filter(|r| r.of == Of::Global).map(|r| r.name).chain(check::globals());
                format!("there is no `{name}`{}", did_you_mean(name, there))
            }
        };
        error(*line, why);
    }
    let Ok(all) = wusel_lua::words(text.as_bytes()) else { return found };
    let sign = |i: usize, s: &str| all.get(i).is_some_and(|w| w.0.is(s));
    let name = |i: usize| all.get(i).and_then(|w| w.0.name());
    // (a text that is all of a value)
    let word = |i: usize| if let Some((Word::Text(t), _)) = all.get(i).filter(|_| !sign(i + 1, "..")) { Some(t.as_str()) } else { None };
    // a script may have a `me` of its own
    let own_me = is_set("me") || (0..all.len()).any(|i| sign(i, "local") && name(i + 1) == Some("me"));
    for i in 0..all.len() {
        let line = all[i].1;
        if name(i) == Some("me")
            && !own_me
            && (sign(i + 1, ".") || sign(i + 1, ":"))
            && let Some(n) = name(i + 2)
        {
            match row(Of::Me, n) {
                None => error(line, no_such(Of::Me, n)),
                Some(r) if WITH_WORDS.contains(&n) && r.takes.is_some() => {
                    let at = if sign(i + 3, "(") { i + 4 } else { i + 3 };
                    let Some(w) = word(at) else { continue };
                    let lists: &[&'static [Thing]] = match n {
                        "count" => &[&words::GOODS, &words::BUILDINGS],
                        "left" | "first" => &[&words::GOODS],
                        _ => &[&words::BUILDINGS],
                    };
                    let is_goal = n == "want" && [SOLDIERS, LAND].contains(&w);
                    if !is_goal && !lists.iter().any(|&l| thing(w, l).is_some()) {
                        error(line, unknown(w, lists));
                    }
                }
                Some(_) => {}
            }
        }
        if matches!(name(i), Some("on" | "once"))
            && sign(i + 1, "(")
            && !(i > 0 && (sign(i - 1, ".") || sign(i - 1, ":")))
            && let Some(e) = word(i + 2)
            && !EVENTS.iter().any(|x| x.0 == plain(e))
        {
            error(line, no_event(e));
        }
    }
    found.sort_by_key(|f| f.line);
    found.dedup();
    found
}

/// The help as a page: a table for each kind of thing.
pub fn reference(language: &str) -> String {
    let mut out = String::new();
    for (of, title) in
        [(Of::Global, "Functions and values"), (Of::Me, "`me`: the computer player"), (Of::Enemy, "Enemies"), (Of::Job, "Handlers")]
    {
        out += &format!("### {title}\n\n| | |\n|---|---|\n");
        for r in ROWS.iter().filter(|r| r.of == of) {
            let example = r.example.replace('|', "\\|");
            out += &format!("| `{}` | {}<br>`{example}` |\n", r.written(), r.says(language).replace('|', "\\|"));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
