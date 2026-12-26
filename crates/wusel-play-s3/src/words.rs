// SPDX-License-Identifier: GPL-3.0-or-later

//! Words the original's files do not have: why something is refused, what
//! buttons do, and messages it has no text for.

use wusel_s3::command::CommandError;
use wusel_ui_s3::words::Language;

/// One text in the order of [`Language::ALL`]: German, English, Italian,
/// French, Polish, Spanish, Korean, Japanese.
fn pick(all: &'static str, language: Language) -> &'static str {
    all.split('|').nth(language as usize).unwrap_or(all)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    // Buttons
    Choose,
    Send,
    Back,
    Panel,
    Build,
    Soldiers,
    Pages,
    Place,
    // The ring of orders
    GoThen,
    March,
    Halt,
    OnlyWounded,
    Patrol,
    WorkThere,
    // States of a seat
    PressToPlay,
    LostDevice,
    // Messages
    NothingToDo,
    NoFish,
    NewPriest,
    CastFailed,
    DockLost,
    TeamWon,
    /// `{}`: the other player.
    AllianceOffered,
    AllianceMade,
    AllianceEnded,
    MachineReady,
    /// `{}`: the other player.
    GaveUp,
    PeaceEnds,
    PeaceOver,
    // Why nothing happens
    NoPriest,
    NotInRules,
    NoRoomHere,
}

impl Word {
    pub const ALL: [Self; 32] = [
        Self::Choose,
        Self::Send,
        Self::Back,
        Self::Panel,
        Self::Build,
        Self::Soldiers,
        Self::Pages,
        Self::Place,
        Self::GoThen,
        Self::March,
        Self::Halt,
        Self::OnlyWounded,
        Self::Patrol,
        Self::WorkThere,
        Self::PressToPlay,
        Self::LostDevice,
        Self::NothingToDo,
        Self::NoFish,
        Self::NewPriest,
        Self::CastFailed,
        Self::DockLost,
        Self::TeamWon,
        Self::AllianceOffered,
        Self::AllianceMade,
        Self::AllianceEnded,
        Self::MachineReady,
        Self::GaveUp,
        Self::PeaceEnds,
        Self::PeaceOver,
        Self::NoPriest,
        Self::NotInRules,
        Self::NoRoomHere,
    ];

    pub fn get(self, language: Language) -> &'static str {
        pick(self.all(), language)
    }

    fn all(self) -> &'static str {
        use Word::*;
        match self {
            Choose => "Auswählen|Select|Seleziona|Choisir|Wybierz|Elegir|선택|選択",
            Send => "Schicken|Send|Invia|Envoyer|Wyślij|Enviar|보내기|移動",
            Back => "Zurück|Back|Indietro|Retour|Wstecz|Atrás|뒤로|戻る",
            Panel => "Leiste|Panel|Pannello|Panneau|Panel|Panel|패널|パネル",
            Build => "Bauen|Build|Costruisci|Construire|Buduj|Construir|건설|建設",
            Soldiers => "Soldaten|Soldiers|Soldati|Soldats|Żołnierze|Soldados|병사|兵士",
            Pages => "Seiten|Pages|Pagine|Pages|Strony|Páginas|페이지|ページ",
            Place => "Hier bauen|Build here|Costruisci qui|Construire ici|Buduj tutaj|Construir aquí|여기에 건설|ここに建てる",
            GoThen => "Danach dorthin|Then go there|Poi vai lì|Puis aller là|Potem idź tam|Después ir allí|그다음 이동|次にそこへ",
            March => {
                "Hingehen ohne zu kämpfen|Go there without fighting|Vai lì senza combattere|Y aller sans combattre|\
                 Idź tam bez walki|Ir allí sin luchar|싸우지 않고 이동|戦わずに移動"
            }
            Halt => "Halt|Halt|Alt|Halte|Stój|Alto|정지|停止",
            OnlyWounded => {
                "Nur die Verletzten|Only the wounded|Solo i feriti|Seulement les blessés|Tylko ranni|Solo los heridos|\
                 부상자만|負傷者のみ"
            }
            Patrol => "Patrouillieren|Patrol|Pattuglia|Patrouiller|Patroluj|Patrullar|순찰|巡回",
            WorkThere => "Dort arbeiten|Work there|Lavora lì|Travailler là|Pracuj tam|Trabajar allí|거기서 작업|そこで働く",
            PressToPlay => {
                "Zum Mitspielen eine Taste drücken|Press a button to play|Premi un tasto per giocare|\
                 Appuyez sur un bouton|Naciśnij przycisk, by zagrać|Pulsa un botón para jugar|\
                 버튼을 눌러 참가|ボタンを押して参加"
            }
            LostDevice => {
                "Controller nicht verbunden|Controller is gone|Controller scollegato|Manette absente|\
                 Brak kontrolera|Mando desconectado|컨트롤러 연결 끊김|コントローラー未接続"
            }
            NothingToDo => {
                "In diesem Arbeitsgebiet gibt es nichts zu tun.|There is nothing to do in this working area.|\
                 Non c'è nulla da fare in quest'area di lavoro.|Il n'y a rien à faire dans cette zone de travail.|\
                 W tym obszarze pracy nie ma nic do roboty.|No hay nada que hacer en esta zona de trabajo.|\
                 이 작업 구역에는 할 일이 없습니다.|この作業範囲には仕事がありません。"
            }
            NoFish => {
                "Euer Fischer findet in seinem Arbeitsgebiet keine Fische.|\
                 Your fisherman cannot find any fish in his working area.|\
                 Il pescatore non trova pesci nella sua area di lavoro.|\
                 Votre pêcheur ne trouve pas de poisson dans sa zone de travail.|\
                 Rybak nie znajduje ryb w swoim obszarze pracy.|\
                 Tu pescador no encuentra peces en su zona de trabajo.|\
                 어부가 작업 구역에서 물고기를 찾지 못합니다.|漁師の作業範囲に魚がいません。"
            }
            NewPriest => {
                "Ein neuer Priester ist da.|A new priest has come.|È arrivato un nuovo sacerdote.|\
                 Un nouveau prêtre est arrivé.|Przybył nowy kapłan.|Ha llegado un nuevo sacerdote.|\
                 새로운 사제가 왔습니다.|新しい司祭が来ました。"
            }
            CastFailed => {
                "Das Wunder ist misslungen.|The miracle has failed.|Il miracolo è fallito.|Le miracle a échoué.|\
                 Cud się nie udał.|El milagro ha fallado.|기적이 실패했습니다.|奇跡は失敗しました。"
            }
            DockLost => {
                "Ein Anleger ist verloren.|A dock has been lost.|Un molo è andato perduto.|Un quai a été perdu.|\
                 Utracono przystań.|Se ha perdido un muelle.|선착장을 잃었습니다.|桟橋が失われました。"
            }
            TeamWon => {
                "Das Spiel ist entschieden. Gewonnen:|The match is decided. Won by:|La partita è decisa. Vince:|\
                 Partie gagnée par :|Mecz rozstrzygnięty. Wygrywa:|La partida está decidida. Gana:|\
                 승부가 결정되었습니다. 승자:|勝敗が決まりました。勝者："
            }
            AllianceOffered => {
                "{} bietet Euch ein Bündnis an.|{} offers you an alliance.|\
                 {} vi offre un'alleanza.|{} vous propose une alliance.|\
                 {} proponuje sojusz.|{} te ofrece una alianza.|\
                 {} 님이 동맹을 제안합니다.|{}が同盟を申し出ています。"
            }
            AllianceMade => {
                "Ihr seid jetzt mit {} verbündet.|You are now allied with {}.|\
                 Ora siete alleati con {}.|Vous êtes maintenant alliés avec {}.|\
                 Jesteście teraz w sojuszu z {}.|Ahora sois aliados de {}.|\
                 이제 {} 님과 동맹입니다.|{}と同盟を結びました。"
            }
            AllianceEnded => {
                "{} hat das Bündnis mit Euch beendet.|{} has ended the alliance with you.|\
                 {} ha rotto l'alleanza con voi.|{} a rompu l'alliance avec vous.|\
                 {} zrywa sojusz z wami.|{} ha roto la alianza contigo.|\
                 {} 님이 동맹을 끝냈습니다.|{}が同盟を破棄しました。"
            }
            MachineReady => {
                "Eine Kriegsmaschine ist fertig.|A machine of war is finished.|\
                 Una macchina da guerra è pronta.|Une machine de guerre est prête.|\
                 Machina wojenna jest gotowa.|Una máquina de guerra está lista.|\
                 전쟁 병기가 완성되었습니다.|攻城兵器が完成しました。"
            }
            GaveUp => {
                "{} hat aufgegeben.|{} has given up.|{} si è arreso.|{} a abandonné.|\
                 {} poddaje się.|{} se ha rendido.|{} 님이 항복했습니다.|{}が降参しました。"
            }
            PeaceEnds => {
                "Noch eine Minute Frieden.|One more minute of peace.|Ancora un minuto di pace.|\
                 Encore une minute de paix.|Jeszcze minuta pokoju.|Queda un minuto de paz.|\
                 평화가 1분 남았습니다.|平和はあと1分です。"
            }
            PeaceOver => {
                "Der Frieden ist vorbei.|The peace is over.|La pace è finita.|La paix est terminée.|\
                 Pokój się skończył.|La paz ha terminado.|평화가 끝났습니다.|平和は終わりました。"
            }
            NoPriest => {
                "Dafür braucht es einen Priester.|A priest is needed for this.|Serve un sacerdote.|\
                 Il faut un prêtre pour cela.|Do tego potrzebny jest kapłan.|Hace falta un sacerdote.|\
                 사제가 필요합니다.|司祭が必要です。"
            }
            NotInRules => {
                "Das geht noch nicht.|This does not work yet.|Non è ancora possibile.|Pas encore possible.|\
                 To jeszcze nie działa.|Todavía no es posible.|아직 지원되지 않습니다.|まだできません。"
            }
            NoRoomHere => {
                "Hier kann das nicht stehen.|This cannot stand here.|Qui non può stare.|Impossible de construire ici.|\
                 To nie może tu stać.|Esto no puede estar aquí.|여기에 지을 수 없습니다.|ここには建てられません。"
            }
        }
    }
}

/// Why an order was refused, for the person who gave it.
pub fn refused(why: CommandError, language: Language) -> &'static str {
    use CommandError as E;
    let all = match why {
        E::NoPlayer => {
            "Ihr könnt nichts mehr tun.|You cannot do anything any more.|Non puoi fare più nulla.|\
             Vous ne pouvez plus rien faire.|Nic już nie możesz zrobić.|Ya no puedes hacer nada.|\
             더 이상 아무것도 할 수 없습니다.|もう何もできません。"
        }
        E::CannotBuild => return Word::NoRoomHere.get(language),
        E::NoBuilding => {
            "Dieses Gebäude gibt es nicht mehr.|This building is gone.|L'edificio non c'è più.|\
             Ce bâtiment n'existe plus.|Tego budynku już nie ma.|Este edificio ya no existe.|\
             건물이 더 이상 없습니다.|この建物はもうありません。"
        }
        E::NoMovable => {
            "Niemand kann das tun.|Nobody can do this.|Nessuno può farlo.|Personne ne peut le faire.|\
             Nikt nie może tego zrobić.|Nadie puede hacerlo.|할 수 있는 사람이 없습니다.|できる人がいません。"
        }
        E::BadPlace | E::NoLand => {
            "Dieser Ort ist nicht möglich.|This place is not possible.|Luogo non valido.|\
             Cet endroit est impossible.|To miejsce jest niemożliwe.|Este lugar no es posible.|\
             이 장소는 불가능합니다.|この場所にはできません。"
        }
        E::NotYourLand => {
            "Dieses Land gehört jemand anderem.|This land belongs to somebody else.|Questa terra è di un altro.|\
             Cette terre appartient à un autre.|Ta ziemia należy do kogoś innego.|Esta tierra es de otro.|\
             다른 플레이어의 땅입니다.|この土地は他人のものです。"
        }
        E::BadValue => {
            "Das geht nicht.|This is not possible.|Non è possibile.|Ce n'est pas possible.|To niemożliwe.|\
             No es posible.|불가능합니다.|できません。"
        }
        E::NoMana => {
            "Das Manna reicht nicht.|There is not enough manna.|La manna non basta.|Il n'y a pas assez de manne.|\
             Za mało manny.|No hay bastante maná.|만나가 부족합니다.|マナが足りません。"
        }
        E::NoRoom => {
            "Es ist kein Platz mehr.|There is no room left.|Non c'è più posto.|Il n'y a plus de place.|\
             Nie ma już miejsca.|No queda sitio.|자리가 없습니다.|場所がありません。"
        }
        E::Peace => {
            "Es herrscht Frieden.|There is peace.|C'è pace.|C'est la paix.|Panuje pokój.|\
             Hay paz.|평화 기간입니다.|今は平和です。"
        }
        E::Forbidden => {
            "In dieser Partie ist das verboten.|This is forbidden in this match.|In questa partita è vietato.|\
             C'est interdit dans cette partie.|W tej rozgrywce to zabronione.|En esta partida está prohibido.|\
             이 게임에서는 금지되어 있습니다.|このゲームでは禁止されています。"
        }
    };
    pick(all, language)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_word() {
        use CommandError as E;
        let errors = [E::NoPlayer, E::NoLand, E::CannotBuild, E::NoBuilding, E::NoMovable];
        let more = [E::BadPlace, E::NotYourLand, E::BadValue, E::NoMana, E::NoRoom, E::Peace, E::Forbidden];
        for language in Language::ALL {
            for word in Word::ALL {
                let text = word.get(language);
                assert!(!text.is_empty() && !text.contains('|'), "{word:?} {language:?}: {text}");
                assert_eq!(word.all().split('|').count(), Language::ALL.len(), "{word:?}");
            }
            for why in errors.into_iter().chain(more) {
                let text = refused(why, language);
                assert!(!text.is_empty() && !text.contains('|'), "{why:?} {language:?}");
            }
        }
        assert_eq!(Word::Back.get(Language::English), "Back");
        assert_eq!(Word::Back.get(Language::German), "Zurück");
    }
}
