// SPDX-License-Identifier: GPL-3.0-or-later

//! Peoples of The Settlers IV that live by the rules of The Settlers III. The pages show them as
//! they show the people they are most like, but some things have a name of their own, and the
//! priests know other miracles.
//!
//! The kinds of things on the pages are always those of The Settlers III: the agaves of the
//! Mayans are [`Good::Rice`] with another name. With the files of The Settlers IV they have its
//! pictures as well, see [`crate::look::Pic::Lent`].

use crate::kinds::Arm;
use wusel_formats_s3::contents::{Building, Good, People, Settler};
use wusel_formats_s3::gfx::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Guest {
    Viking,
    Mayan,
    Trojan,
    Roman,
}

/// A name in all languages, in the order of [`Language::ALL`].
type Name = &'static str;

struct Data {
    like: People,
    /// What it builds and those do not, with the people whose pictures show it. Where that people
    /// did not build it either, the picture is a drawing of our own.
    more: &'static [(Building, People)],
    /// What those build and it does not.
    less: &'static [Building],
    buildings: &'static [(Building, Name)],
    /// Of the goods that not every people has: what it makes.
    makes: &'static [Good],
    goods: &'static [(Good, Name)],
    /// Who fights in the place of the spearmen.
    fighters: Name,
    machine: Name,
    ammunition: bool,
    /// The cheapest first.
    miracles: [&'static str; 8],
}

/// All of them build these.
const HALL: Name = "Kriegsmaschinenbauer|War machine workshop|Officina di macchine da guerra|Atelier de machines de guerre|Warsztat machin wojennych|Taller de máquinas de guerra|전쟁 기계 공방|兵器工房";

static VIKING: Data = Data {
    like: People::Amazon,
    more: &[(Building::CharcoalBurner, People::Amazon)],
    less: &[Building::Gemsmine, Building::Laboratory, Building::Sulfurmine],
    buildings: &[],
    makes: &[Good::Mead, Good::Honey],
    goods: &[(Good::Spear, "Streitaxt|Battle axe|Ascia da guerra|Hache de guerre|Topór bojowy|Hacha de guerra|전투 도끼|戦斧")],
    fighters: "Axtkrieger|Axe warriors|Guerrieri con l'ascia|Guerriers à la hache|Topornicy|Guerreros con hacha|도끼 전사|斧戦士",
    machine: "Thors Hammer|Thor's hammer|Martello di Thor|Marteau de Thor|Młot Thora|Martillo de Thor|토르의 망치|トールの鎚",
    ammunition: false,
    miracles: ["MELT_SNOW", "SUMMON_FISH", "GIFTS", "FREEZE_FOES", "BLOODLUST", "FEAR", "MELT_STONE", "WRATH_OF_THOR"],
};

static MAYAN: Data = Data {
    like: People::Asian,
    more: &[],
    less: &[],
    buildings: &[
        (Building::RiceFarm, "Agavenfarm|Agave farm|Piantagione di agavi|Plantation d'agaves|Plantacja agawy|Plantación de agaves|용설란 농장|リュウゼツラン畑"),
        (Building::Distillery, "Agavenbrennerei|Agave distillery|Distilleria di agave|Distillerie d'agave|Gorzelnia agawy|Destilería de agave|용설란 양조장|リュウゼツランの蒸留所"),
    ],
    makes: &[Good::Liquor, Good::Rice, Good::GunPowder, Good::Sulfur],
    goods: &[
        (Good::Spear, "Blasrohr|Blowgun|Cerbottana|Sarbacane|Dmuchawka|Cerbatana|바람총|吹き矢"),
        (Good::Rice, "Agaven|Agaves|Agavi|Agaves|Agawy|Agaves|용설란|リュウゼツラン"),
        (Good::Liquor, "Agavenschnaps|Agave spirit|Acquavite di agave|Eau-de-vie d'agave|Wódka z agawy|Aguardiente de agave|용설란 술|リュウゼツラン酒"),
    ],
    fighters: "Blasrohrkrieger|Blowgunners|Guerrieri con cerbottana|Guerriers à la sarbacane|Wojownicy z dmuchawkami|Guerreros con cerbatana|바람총 전사|吹き矢の戦士",
    machine: "Pulverwerfer|Powder thrower|Lanciapolvere|Lance-poudre|Miotacz prochu|Lanzapólvora|화약 투척기|火薬投擲機",
    ammunition: true,
    miracles: ["GREEN_THUMB", "GIFTS", "SUMMON_STONE", "GILDING", "DESERTIFICATION", "SEND_FOES", "PUNISH_BOWMEN", "RAISE_RANK"],
};

static TROJAN: Data = Data {
    like: People::Egyptian,
    more: &[(Building::RiceFarm, People::Asian), (Building::Sulfurmine, People::Egyptian)],
    less: &[Building::Gemsmine],
    buildings: &[
        (Building::RiceFarm, "Sonnenblumenfarm|Sunflower farm|Piantagione di girasoli|Plantation de tournesols|Plantacja słoneczników|Plantación de girasoles|해바라기 농장|ヒマワリ畑"),
        (Building::Brewery, "Ölpresse|Oil press|Frantoio|Presse à huile|Olejarnia|Prensa de aceite|기름 짜는 집|搾油所"),
    ],
    makes: &[Good::Keg, Good::Rice, Good::Sulfur],
    goods: &[
        (Good::Spear, "Rucksackkatapult|Backpack catapult|Catapulta da spalla|Catapulte portative|Katapulta plecakowa|Catapulta de mochila|배낭 투석기|背負い投石機"),
        (Good::Rice, "Sonnenblumen|Sunflowers|Girasoli|Tournesols|Słoneczniki|Girasoles|해바라기|ヒマワリ"),
        (Good::Keg, "Sonnenblumenöl|Sunflower oil|Olio di girasole|Huile de tournesol|Olej słonecznikowy|Aceite de girasol|해바라기유|ひまわり油"),
    ],
    fighters: "Rucksackkatapult-Krieger|Backpack catapultists|Catapultieri|Porteurs de catapulte|Wojownicy z katapultami|Guerreros con catapulta|배낭 투석병|背負い投石兵",
    machine: "Pfeilschleuder|Arrow thrower|Lanciafrecce|Lance-flèches|Miotacz strzał|Lanzaflechas|화살 발사기|矢投げ機",
    ammunition: true,
    miracles: ["ROMAN_EYE", "CONVERT_FOOD", "GIFTS", "DRAIN_MOOR", "RESTOCK_MINES", "FORTIFY_DOORS", "INVISIBILITY", "PACIFY"],
};

static ROMAN: Data = Data {
    like: People::Roman,
    more: &[],
    less: &[Building::CharcoalBurner],
    buildings: &[],
    makes: &[Good::Wine],
    goods: &[(Good::Spear, "Sanitätstasche|Medic's bag|Borsa da medico|Trousse de médecin|Torba medyka|Botiquín|구급 가방|救急かばん")],
    fighters: "Sanitäter|Medics|Medici militari|Médecins militaires|Medycy|Médicos militares|위생병|衛生兵",
    machine: "Steinschleuder|Stone thrower|Lanciapietre|Lance-pierres|Miotacz kamieni|Lanzapiedras|투석기|投石機",
    ammunition: true,
    miracles: ["IRRIGATE", "SUMMON_FISH", "GIFTS", "GILDING", "SHIELD", "MORE_RESOURCES", "LIGHTNING", "DEFECT"],
};

/// The miracles that no people of The Settlers III has: price in manna, the one whose button they
/// have, and their name.
static MIRACLES: [(&str, u16, &str, Name); 11] = [
    ("BLOODLUST", 20, "INCREASE_MORALE", "Blutrausch|Bloodlust|Furia di sangue|Soif de sang|Żądza krwi|Sed de sangre|피의 광란|血の渇望"),
    ("FEAR", 20, "DEFEATISM", "Furcht|Fear|Paura|Peur|Strach|Miedo|공포|恐怖"),
    ("WRATH_OF_THOR", 30, "CURSE_MOUNTAIN", "Zorn des Thor|Wrath of Thor|Ira di Thor|Colère de Thor|Gniew Thora|Ira de Thor|토르의 분노|トールの怒り"),
    ("PUNISH_BOWMEN", 20, "CURSE_BOWMAN", "Bogenschützen strafen|Punish bowmen|Punisci gli arcieri|Punir les archers|Ukarz łuczników|Castigar arqueros|궁수 징벌|弓兵を罰する"),
    ("RAISE_RANK", 30, "MOTIVATE_SWORDSMAN", "Soldaten befördern|Promote soldiers|Promuovi i soldati|Promouvoir les soldats|Awansuj żołnierzy|Ascender soldados|병사 진급|兵士の昇進"),
    ("RESTOCK_MINES", 15, "CURSE_MOUNTAIN", "Minen versorgen|Supply the mines|Rifornisci le miniere|Ravitailler les mines|Zaopatrz kopalnie|Abastecer las minas|광산 보급|鉱山への補給"),
    ("FORTIFY_DOORS", 15, "SHIELD", "Tore verstärken|Strengthen the gates|Rinforza le porte|Renforcer les portes|Wzmocnij bramy|Reforzar las puertas|성문 강화|門の強化"),
    ("INVISIBILITY", 20, "DESTROY_ARROWS", "Unsichtbarkeit|Invisibility|Invisibilità|Invisibilité|Niewidzialność|Invisibilidad|투명화|透明化"),
    ("PACIFY", 40, "DEFECT", "Friedfertigkeit|Peacefulness|Pacificazione|Pacification|Pokojowość|Pacificación|평화|平和"),
    ("LIGHTNING", 25, "CURSE_BOWMAN", "Blitzschlag|Lightning|Fulmine|Foudre|Piorun|Rayo|번개|稲妻"),
    ("MORE_RESOURCES", 20, "SUMMON_STONE", "Bodenschätze mehren|Richer mountains|Monti più ricchi|Montagnes plus riches|Bogatsze góry|Montañas más ricas|풍부한 산|豊かな山"),
];

/// The same in the language.
fn nth(name: Name, language: Language) -> &'static str {
    name.split('|').nth(language as usize).unwrap_or(name)
}

fn find<K: PartialEq>(list: &[(K, Name)], key: K, language: Language) -> Option<&'static str> {
    list.iter().find(|(k, _)| *k == key).map(|(_, name)| nth(name, language))
}

impl Guest {
    pub const ALL: [Self; 4] = [Self::Viking, Self::Mayan, Self::Trojan, Self::Roman];

    fn data(self) -> &'static Data {
        [&VIKING, &MAYAN, &TROJAN, &ROMAN][self as usize]
    }

    /// The people of The Settlers III whose things stand for its own.
    pub fn like(self) -> People {
        self.data().like
    }

    /// Whose building of the kind is shown for the one it has; `None`: it has none.
    pub fn whose(self, kind: Building) -> Option<People> {
        let data = self.data();
        let more = data.more.iter().find(|m| m.0 == kind).map(|m| m.1);
        let usual = || wusel_formats_s3::contents::building(data.like, kind).map(|_| data.like);
        if data.less.contains(&kind) { None } else { more.or_else(usual) }
    }

    /// Whose settler shows somebody who works for it.
    pub fn whose_settler(self, kind: Settler) -> People {
        match kind {
            Settler::RiceFarmer => People::Asian,
            Settler::CharcoalBurner => People::Roman,
            _ => self.like(),
        }
    }

    pub fn building_name(self, kind: Building, language: Language) -> Option<&'static str> {
        if kind == Building::MachineHall {
            return Some(nth(HALL, language));
        }
        find(self.data().buildings, kind, language)
    }

    pub fn good_name(self, good: Good, language: Language) -> Option<&'static str> {
        find(self.data().goods, good, language)
    }

    /// Of an arm that has another name than in The Settlers III.
    pub fn soldiers(self, arm: Arm, language: Language) -> Option<&'static str> {
        (arm == Arm::Spear).then(|| nth(self.data().fighters, language))
    }

    pub fn machine(self, language: Language) -> &'static str {
        nth(self.data().machine, language)
    }

    /// Whether its machine needs any.
    pub fn has_ammunition(self) -> bool {
        self.data().ammunition
    }

    /// Of the goods that not every people has.
    pub(crate) fn makes(self, good: Good) -> bool {
        self.data().makes.contains(&good)
    }

    /// The cheapest is 0.
    pub(crate) fn miracle(self, number: u8) -> &'static str {
        self.data().miracles[number.min(7) as usize]
    }
}

/// A miracle that The Settlers III does not have: price and the one whose button it has.
pub(crate) fn miracle(name: &str) -> Option<(u16, &'static str)> {
    MIRACLES.iter().find(|m| m.0 == name).map(|m| (m.1, m.2))
}

pub(crate) fn miracle_name(name: &str, language: Language) -> Option<&'static str> {
    MIRACLES.iter().find(|m| m.0 == name).map(|m| nth(m.3, language))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_has_all_languages() {
        let of = |g: &Guest| {
            let d = g.data();
            let names = d.buildings.iter().map(|b| b.1).chain(d.goods.iter().map(|g| g.1));
            names.chain([d.fighters, d.machine]).collect::<Vec<_>>()
        };
        let all = Guest::ALL.iter().flat_map(of).chain(MIRACLES.iter().map(|m| m.3)).chain([HALL]);
        for name in all {
            let parts: Vec<_> = name.split('|').collect();
            assert!(parts.len() == Language::ALL.len() && parts.iter().all(|p| !p.is_empty()), "{name}");
        }
    }

    #[test]
    fn what_they_have() {
        assert_eq!(Guest::Viking.whose(Building::CharcoalBurner), Some(People::Amazon));
        assert_eq!(Guest::Viking.whose(Building::Laboratory), None);
        assert_eq!(Guest::Trojan.whose(Building::RiceFarm), Some(People::Asian));
        assert_eq!(Guest::Trojan.whose(Building::Brewery), Some(People::Egyptian));
        for guest in Guest::ALL {
            for (kind, _) in guest.data().buildings {
                assert!(guest.whose(*kind).is_some());
            }
        }
    }
}
