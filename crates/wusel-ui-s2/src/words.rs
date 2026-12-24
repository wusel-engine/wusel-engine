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
    DonkeyRoad,
    PlaceHeadquarters,
    BuildingSequence,
    ByAge,
    ByList,
    Range,
    ArmorDelivery,
    StrongestHome,
    SoldiersHome,
    TempleWish,
    Anything,
    TradeWith,
    Goods,
    People,
    Send,
    Economy,
    TimeLeft,
    TeamTotal,
    Mine,
    EconomyHelp,
    Hidden,
    Thoughts,
    NoThoughts,
    OtherPictures,
    Settings,
    Chains,
    /// The same in at most eleven letters: the first game's are wide.
    ChainsShort,
    /// The panel for trying things in a match.
    Simulation,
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
            PlaceHeadquarters => ["Place a headquarters", "Hauptquartier errichten", "Placer un quartier général"],
            DonkeyRoad => ["Upgrade to donkey road", "Zur Eselstraße ausbauen", "Aménager pour les ânes"],
            BuildingSequence => ["Building sequence", "Baureihenfolge", "Ordre de construction"],
            ByAge => ["Oldest first", "Älteste zuerst", "Par ancienneté"],
            ByList => ["In this order", "Nach der Liste", "Selon la liste"],
            Range => ["Range", "Reichweite", "Portée"],
            ArmorDelivery => ["Armor delivery", "Rüstungslieferung", "Livraison d'armures"],
            StrongestHome => ["Send strongest soldiers home", "Stärkste Soldaten heimschicken", "Renvoyer les plus forts"],
            SoldiersHome => ["Send soldiers home", "Soldaten heimschicken", "Renvoyer les soldats"],
            TempleWish => ["Asks for", "Erbittet", "Demande"],
            Anything => ["Anything", "Irgendetwas", "N'importe quoi"],
            TradeWith => ["Trade with", "Handel mit", "Commerce avec"],
            Goods => ["Goods", "Waren", "Biens"],
            People => ["Settlers", "Siedler", "Colons"],
            Send => ["Send", "Senden", "Envoyer"],
            Economy => ["Economic progress", "Wirtschaftsfortschritt", "Progrès économique"],
            TimeLeft => ["Time left:", "Restzeit:", "Temps restant :"],
            TeamTotal => ["Team", "Team", "Équipe"],
            Mine => ["You", "Du", "Vous"],
            EconomyHelp => [
                "Whoever has the most of these goods wins. Tools in the hands of workers count, and so do the weapons and the beer of soldiers. What the others have is shown at the end.",
                "Wer am meisten von diesen Waren hat, gewinnt. Werkzeuge in den Händen der Arbeiter zählen mit, ebenso Waffen und Bier der Soldaten. Was die anderen haben, zeigt sich am Ende.",
                "Celui qui a le plus de ces marchandises gagne. Les outils aux mains des ouvriers comptent, tout comme les armes et la bière des soldats. Ce qu'ont les autres se voit à la fin.",
            ],
            Hidden => ["Not to be seen in this match", "In dieser Partie nicht einsehbar", "Caché dans cette partie"],
            Thoughts => ["Computer players", "Computerspieler", "Joueurs ordinateur"],
            NoThoughts => ["No computer player is calculated here.", "Hier wird kein Computerspieler berechnet.", "Aucun joueur ordinateur n'est calculé ici."],
            OtherPictures => ["Other graphics, and back", "Andere Grafik und zurück", "Autres graphismes et retour"],
            Settings => ["Settings", "Einstellungen", "Paramètres"],
            Chains => ["Production chains", "Warenketten", "Chaînes de production"],
            ChainsShort => ["Production", "Warenketten", "Production"],
            Simulation => ["Go on as a simulation", "Als Simulation weiter", "Continuer en simulation"],
            NoSaves => ["No saved games", "Keine Spielstände", "Aucune partie"],
        };
        match language {
            Language::English => en,
            Language::German => de,
            Language::French => fr,
        }
    }
}
