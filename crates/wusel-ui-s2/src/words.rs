//! Words the game's own files do not have, for conveniences and new windows.
//! Everything else is in the player's language in [`crate::look::Texts`].

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English,
    German,
    French,
}

impl Language {
    /// Folder of the History Edition with this language's texts.
    pub fn folder(self) -> &'static str {
        match self {
            Self::English => "ENG",
            Self::German => "GER",
            Self::French => "FRE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    NextBuilding,
    CollectHere,
    Expedition,
    Exploration,
    Harbors,
    Diplomacy,
    Alliance,
    Peace,
    Accept,
    Decline,
    OffersAlliance,
    OffersPeace,
    FromLowest,
    OrderMore,
    OrderLess,
    Larger,
    Smaller,
    Territory,
    Buildings,
    Roads,
    Name,
    Date,
    Previous,
    NextStep,
    SeaAttack,
    Space,
    Erase,
    Done,
    NoSaves,
    Sounds,
}

impl Word {
    pub fn get(self, language: Language) -> &'static str {
        use Word::*;
        let [en, de, fr] = match self {
            NextBuilding => ["Next building of this kind", "Nächstes Gebäude dieser Art", "Bâtiment suivant"],
            CollectHere => ["Collect here", "Hier sammeln", "Rassembler ici"],
            Expedition => ["Expedition", "Expedition", "Expédition"],
            Exploration => ["Voyage of discovery", "Entdeckungsfahrt", "Voyage d'exploration"],
            Harbors => ["Harbors", "Hafengebiete", "Zones portuaires"],
            Diplomacy => ["Diplomacy", "Diplomatie", "Diplomatie"],
            Alliance => ["Alliance", "Bündnis", "Alliance"],
            Peace => ["Peace", "Frieden", "Paix"],
            Accept => ["Accept", "Annehmen", "Accepter"],
            Decline => ["Decline", "Ablehnen", "Refuser"],
            OffersAlliance => ["offers an alliance.", "bietet ein Bündnis an.", "propose une alliance."],
            OffersPeace => ["offers peace.", "bietet Frieden an.", "propose la paix."],
            FromLowest => ["Begin at the lowest value", "Beim kleinsten Wert beginnen", "Commencer à la valeur minimale"],
            OrderMore => ["Order one more", "Eins mehr bestellen", "Commander un de plus"],
            OrderLess => ["Order one less", "Eins weniger bestellen", "Commander un de moins"],
            Larger => ["Enlarge window", "Fenster vergrößern", "Agrandir la fenêtre"],
            Smaller => ["Reduce window", "Fenster verkleinern", "Réduire la fenêtre"],
            Territory => ["Territory", "Gebiet", "Territoire"],
            Buildings => ["Buildings", "Gebäude", "Bâtiments"],
            Roads => ["Roads", "Straßen", "Routes"],
            Date => ["Date", "Datum", "Date"],
            Name => ["Name", "Name", "Nom"],
            Previous => ["Previous page", "Vorige Seite", "Page précédente"],
            NextStep => ["Next page", "Nächste Seite", "Page suivante"],
            SeaAttack => ["Attack by sea", "Seeangriff", "Attaque par mer"],
            Space => ["Space", "Leerzeichen", "Espace"],
            Erase => ["Erase", "Löschen", "Effacer"],
            Done => ["Done", "Fertig", "Terminé"],
            Sounds => ["Sounds", "Geräusche", "Bruitages"],
            NoSaves => ["No saved games", "Keine Spielstände", "Aucune partie"],
        };
        match language {
            Language::English => en,
            Language::German => de,
            Language::French => fr,
        }
    }
}
