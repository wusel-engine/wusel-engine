// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// The English names and explanations are those of s25client
// (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Names and explanations of what the addons of Return to the Roots bring; the game's own files
//! do not have them.

use crate::words::Language;
use wusel_formats_s2::content::{Building, Good, Job};

fn choose(all: [&'static str; 3], language: Language) -> &'static str {
    all[language as usize]
}

/// `None`: the game's own files have it. Likewise below.
pub fn good(good: Good, language: Language) -> Option<&'static str> {
    let all = match good {
        Good::Grapes => ["Grapes", "Trauben", "Raisin"],
        Good::Wine => ["Wine", "Wein", "Vin"],
        Good::Skins => ["Skins", "Häute", "Peaux"],
        Good::Leather => ["Leather", "Leder", "Cuir"],
        Good::Armor => ["Armor", "Rüstung", "Armure"],
        _ => return None,
    };
    Some(choose(all, language))
}

pub fn job(job: Job, language: Language) -> Option<&'static str> {
    let all = match job {
        Job::CharBurner => ["Charburner", "Köhler", "Charbonnier"],
        Job::Winegrower => ["Winegrower", "Winzer", "Vigneron"],
        Job::Vintner => ["Vintner", "Kellermeister", "Maître de chai"],
        Job::TempleServant => ["Temple servant", "Tempeldiener", "Servant du temple"],
        Job::Skinner => ["Skinner", "Abdecker", "Écorcheur"],
        Job::Tanner => ["Tanner", "Gerber", "Tanneur"],
        Job::LeatherWorker => ["Leatherworker", "Lederer", "Maroquinier"],
        _ => return None,
    };
    Some(choose(all, language))
}

pub fn building(b: Building, language: Language) -> Option<&'static str> {
    let all = match b {
        Building::Charburner => ["Charburner", "Köhlerei", "Charbonnière"],
        Building::Vineyard => ["Vineyard", "Weingut", "Vignoble"],
        Building::Winery => ["Winery", "Kelterei", "Chai"],
        Building::Temple => ["Temple", "Tempel", "Temple"],
        Building::Skinner => ["Skinner", "Abdeckerei", "Écorcherie"],
        Building::Tannery => ["Tannery", "Gerberei", "Tannerie"],
        Building::LeatherWorks => ["Leatherworks", "Lederwerkstatt", "Maroquinerie"],
        _ => return None,
    };
    Some(choose(all, language))
}

/// The answer to "What is this?".
pub fn building_help(b: Building, language: Language) -> Option<&'static str> {
    let all = match b {
        Building::Charburner => [
            "The charburner stacks up piles of wood and straw which is then burned to create charcoal. This can be used just like the coal from the mine without any loss in quality.",
            "Der Köhler schichtet Meiler aus Holz und Stroh auf und verbrennt sie zu Holzkohle. Sie lässt sich genauso verwenden wie die Kohle aus dem Bergwerk.",
            "Le charbonnier dresse des meules de bois et de paille et les brûle pour en faire du charbon de bois. Il s'utilise comme le charbon de la mine, sans perte de qualité.",
        ],
        Building::Vineyard => [
            "The winegrower plants and harvests grapes in the surrounding fields. A vineyard requires a steady supply of sturdy logs for trellises and fresh water to irrigate the fields. Ripe grapes are sent to the winery to produce wine.",
            "Der Winzer pflanzt und erntet Trauben auf den Feldern ringsum. Er braucht ständig Holz für die Rebstöcke und frisches Wasser für die Felder. Reife Trauben gehen in die Kelterei, wo Wein daraus wird.",
            "Le vigneron plante et récolte le raisin dans les champs alentour. Il lui faut sans cesse du bois pour les treilles et de l'eau fraîche pour les champs. Le raisin mûr part au chai, où il devient du vin.",
        ],
        Building::Winery => [
            "At the winery, grapes are stomped in a vat to produce wine. The vintner's wine is of high quality, worthy of sacrifice at the temple.",
            "In der Kelterei werden die Trauben in einem Bottich zu Wein gestampft. Der Wein des Kellermeisters ist so gut, dass er im Tempel geopfert werden kann.",
            "Au chai, le raisin est foulé dans une cuve pour en faire du vin. Le vin du maître de chai est assez bon pour être offert au temple.",
        ],
        Building::Temple => [
            "The temple servant sacrifices wine and food granting a blessing of gold, iron ore, coal or granite. This allows your iron founder and minter to continue working when mines become exhausted. The desired mineral can be selected by clicking on the output button.",
            "Der Tempeldiener opfert Wein und Nahrung und erhält dafür Gold, Eisenerz, Kohle oder Granit. So können Eisenschmelze und Münzprägerei weiterarbeiten, wenn die Bergwerke erschöpft sind. Was er erbittet, wird mit dem Knopf im Fenster des Tempels gewählt.",
            "Le servant du temple offre du vin et de la nourriture et reçoit en échange de l'or, du minerai de fer, du charbon ou du granit. La fonderie et l'atelier monétaire peuvent ainsi continuer quand les mines sont épuisées. Le bouton dans la fenêtre du temple choisit ce qu'il demande.",
        ],
        Building::Skinner => [
            "Skins are gathered from animal carcasses by the skinner. They are sent to the tannery for leather production. The skinner can also be supplied with pigs for extra skins.",
            "Der Abdecker zieht erlegten Tieren die Haut ab. Die Häute gehen in die Gerberei, wo Leder daraus wird. Für mehr Häute können ihm auch Schweine geliefert werden.",
            "L'écorcheur prélève la peau des animaux abattus. Les peaux partent à la tannerie, où elles deviennent du cuir. On peut aussi lui livrer des porcs pour avoir plus de peaux.",
        ],
        Building::Tannery => [
            "The tanner works animal skins to form leather. Before tanning, the skins are cured, scraped and stretched on wooden frames made from boards. Leather is used to produce armor at the leatherworks.",
            "Der Gerber macht aus Häuten Leder. Vorher werden sie eingesalzen, geschabt und auf Rahmen aus Brettern gespannt. Aus dem Leder entstehen in der Lederwerkstatt Rüstungen.",
            "Le tanneur fait du cuir avec les peaux. Elles sont d'abord salées, raclées et tendues sur des cadres en planches. La maroquinerie en fait des armures.",
        ],
        Building::LeatherWorks => [
            "The leatherworker makes armor from leather. It is brought to the military buildings; a soldier who wears one withstands one hit more.",
            "Der Lederer macht aus Leder Rüstungen. Sie werden in die Militärgebäude gebracht; wer eine trägt, hält einen Treffer mehr aus.",
            "Le maroquinier fait des armures en cuir. Elles sont livrées aux bâtiments militaires ; le soldat qui en porte une résiste à un coup de plus.",
        ],
        _ => return None,
    };
    Some(choose(all, language))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_them_have_names() {
        for l in [Language::English, Language::German, Language::French] {
            assert!(Good::EXTRA.iter().all(|&g| good(g, l).is_some()));
            assert!(Job::EXTRA.iter().all(|&j| job(j, l).is_some()));
            assert!(Building::EXTRA.iter().all(|&b| building(b, l).is_some() && building_help(b, l).is_some()));
            assert!(Good::ALL.iter().all(|&g| good(g, l).is_none()));
            assert!(Job::ALL.iter().all(|&j| job(j, l).is_none()));
            assert!(Building::ALL.iter().all(|&b| building(b, l).is_none()));
        }
    }
}
