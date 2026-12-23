// SPDX-License-Identifier: GPL-3.0-or-later

//! Words the original's files do not have: why something is refused, and what
//! buttons do.

use wusel_s2::commands::Refused;
use wusel_ui_s2::words::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    // Buttons
    Choose,
    Road,
    Back,
    Menu,
    Bar,
    Map,
    Aid,
    Tabs,
    Giveup,
    // States of a seat
    PressToPlay,
    LostDevice,
    Paused,
    Chat,
    TeamChat,
    // Buildings
    /// Of a building that is not finished.
    Site,
    Empty,
    Stopped,
    Soldier,
    Soldiers,
    // What happens
    RoadFailed,
    Defeated,
    Won,
    MissionLost,
}

impl Word {
    pub fn get(self, language: Language) -> &'static str {
        use Word::*;
        let [en, de, fr] = match self {
            Choose => ["Choose", "Auswählen", "Choisir"],
            Road => ["Road, flag", "Straße, Flagge", "Route, drapeau"],
            Back => ["Back", "Zurück", "Retour"],
            Menu => ["Menu", "Menü", "Menu"],
            Bar => ["Bar", "Leiste", "Barre"],
            Map => ["Map", "Karte", "Carte"],
            Aid => ["Building help", "Bauhilfe", "Aide"],
            Tabs => ["Pages", "Seiten", "Pages"],
            Giveup => ["Give up", "Abbrechen", "Annuler"],
            PressToPlay => ["Press a button to play", "Zum Mitspielen eine Taste drücken", "Appuyez sur un bouton"],
            LostDevice => ["Controller is gone", "Controller nicht verbunden", "Manette absente"],
            Paused => ["Pause", "Pause", "Pause"],
            Chat => ["To all:", "An alle:", "À tous :"],
            TeamChat => ["To allies:", "An Verbündete:", "Aux alliés :"],
            Site => ["(building)", "(im Bau)", "(en construction)"],
            Empty => ["(House unoccupied)", "(Haus unbesetzt)", "(Maison inoccupée)"],
            Stopped => ["(stopped)", "(gestoppt)", "(arrêté)"],
            Soldier => ["soldier", "Soldat", "soldat"],
            Soldiers => ["soldiers", "Soldaten", "soldats"],
            RoadFailed => ["The road could not be built.", "Die Straße konnte nicht gebaut werden.", "Route impossible."],
            Defeated => ["has lost.", "hat verloren.", "a perdu."],
            Won => ["The match is decided. Won by:", "Das Spiel ist entschieden. Gewonnen:", "Partie gagnée par :"],
            MissionLost => ["The mission has failed.", "Die Mission ist gescheitert.", "La mission a échoué."],
        };
        match language {
            Language::English => en,
            Language::German => de,
            Language::French => fr,
        }
    }
}

/// Why an order was refused, for the person who gave it.
pub fn refused(why: Refused, language: Language) -> &'static str {
    let [en, de, fr] = match why {
        Refused::Player => ["You cannot do anything any more.", "Ihr könnt nichts mehr tun.", "Vous ne pouvez plus rien faire."],
        Refused::NothingThere => ["There is nothing like that here.", "Hier ist nichts dergleichen.", "Rien de tel ici."],
        Refused::NotYours => ["That belongs to somebody else.", "Das gehört jemand anderem.", "Cela appartient à un autre."],
        Refused::Place => ["There is no room for it here.", "Hier ist kein Platz dafür.", "Pas de place ici."],
        Refused::MilitaryNear => [
            "Another military building is too close.",
            "Ein anderes Militärgebäude ist zu nah.",
            "Un autre bâtiment militaire est trop proche.",
        ],
        Refused::Forbidden => ["This match does not allow it.", "In diesem Spiel nicht erlaubt.", "Interdit dans cette partie."],
        Refused::TooMany => ["There are enough of them.", "Davon gibt es genug.", "Il y en a assez."],
        Refused::Route => ["No road can go this way.", "Hier kann keine Straße entlang.", "Aucune route ne passe ici."],
        Refused::Exists => ["It exists already.", "Das gibt es schon.", "Cela existe déjà."],
        Refused::Demolition => [
            "It may not be pulled down now.",
            "Es darf jetzt nicht abgerissen werden.",
            "Impossible de le démolir maintenant.",
        ],
        Refused::Value => ["This is not possible.", "Das geht nicht.", "Ce n'est pas possible."],
        Refused::NobodyFree => ["Nobody can come.", "Es kann niemand kommen.", "Personne ne peut venir."],
    };
    match language {
        Language::English => en,
        Language::German => de,
        Language::French => fr,
    }
}
