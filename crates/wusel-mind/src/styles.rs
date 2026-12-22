// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine's own minds: opponents to choose, and something to start from.
//!
//! How they do against each other is measured with `examples/tournament.rs`.

use crate::recipe::Recipe;
use crate::words::{Text, say};

pub struct Style {
    /// Never begins like the id of a player's recipe.
    pub id: &'static str,
    pub name: Text,
    pub about: Text,
    json: &'static str,
}

pub static STYLES: [Style; 6] = [
    Style {
        id: "style-allrounder",
        name: ["All-rounder", "Allrounder", "Todoterreno", "Polyvalente", "Универсал", "全能型"],
        about: [
            "A bit of everything: grows, arms, and attacks when it is stronger.",
            "Von allem etwas: wächst, rüstet und greift an, wenn sie stärker ist.",
            "Un poco de todo: crece, se arma y ataca cuando es más fuerte.",
            "Un peu de tout : grandit, s'arme et attaque quand elle est plus forte.",
            "Всего понемногу: растёт, вооружается и нападает, когда сильнее.",
            "样样都来：发展、武装，占优时进攻。",
        ],
        json: include_str!("styles/allrounder.json"),
    },
    Style {
        id: "style-rusher",
        name: ["Rusher", "Überfall", "Asalto rápido", "Assaut éclair", "Натиск", "速攻型"],
        about: [
            "Comes early with few soldiers. Whoever survives that is ahead.",
            "Kommt früh mit wenigen Soldaten. Wer das übersteht, ist im Vorteil.",
            "Llega pronto con pocos soldados. Quien lo resiste tiene ventaja.",
            "Arrive tôt avec peu de soldats. Qui y survit prend l'avantage.",
            "Приходит рано с горсткой солдат. Кто выстоит, тот впереди.",
            "早早带少量士兵来袭。撑过去的人就占优势。",
        ],
        json: include_str!("styles/rusher.json"),
    },
    Style {
        id: "style-builder",
        name: ["Builder", "Baumeister", "Constructor", "Bâtisseur", "Строитель", "建设型"],
        about: [
            "Builds a big economy first and a big army from it.",
            "Baut zuerst eine große Wirtschaft auf und daraus ein großes Heer.",
            "Primero levanta una gran economía y con ella un gran ejército.",
            "Bâtit d'abord une grande économie, puis une grande armée.",
            "Сначала строит большое хозяйство, а из него — большое войско.",
            "先建立强大经济，再以此建立大军。",
        ],
        json: include_str!("styles/builder.json"),
    },
    Style {
        id: "style-turtle",
        name: ["Turtle", "Schildkröte", "Tortuga", "Tortue", "Черепаха", "龟缩型"],
        about: [
            "Stays small behind big towers and lets the others come.",
            "Bleibt klein hinter großen Türmen und lässt die anderen kommen.",
            "Se queda pequeña tras grandes torres y deja que vengan los demás.",
            "Reste petite derrière de grandes tours et laisse venir les autres.",
            "Остаётся маленькой за большими башнями и ждёт остальных.",
            "躲在大塔楼后保持小规模，等别人来攻。",
        ],
        json: include_str!("styles/turtle.json"),
    },
    Style {
        id: "style-settler",
        name: ["Land grabber", "Landnehmer", "Colonizador", "Conquérant de terres", "Землевладелец", "扩张型"],
        about: [
            "Takes land as fast as it can, and fights for it later.",
            "Nimmt Land, so schnell sie kann, und kämpft später darum.",
            "Toma tierra tan rápido como puede y lucha por ella después.",
            "Prend des terres aussi vite que possible et se bat pour elles plus tard.",
            "Занимает землю как можно быстрее, а сражается за неё потом.",
            "尽快占领土地，之后再为之而战。",
        ],
        json: include_str!("styles/settler.json"),
    },
    Style {
        id: "style-raider",
        name: ["Raider", "Plünderer", "Saqueador", "Pillard", "Налётчик", "袭扰型"],
        about: [
            "Never leaves you alone: small attacks again and again, home before it gets dangerous.",
            "Lässt niemanden in Ruhe: immer wieder kleine Angriffe, und zurück, bevor es gefährlich wird.",
            "No deja en paz a nadie: pequeños ataques una y otra vez, y a casa antes de que sea peligroso.",
            "Ne laisse personne tranquille : de petites attaques, encore et encore, et retour avant le danger.",
            "Не даёт покоя: снова и снова малые набеги, и домой, пока не стало опасно.",
            "从不让人安宁：一次次小规模进攻，危险前就撤回。",
        ],
        json: include_str!("styles/raider.json"),
    },
];

impl Style {
    pub fn recipe(&self) -> Recipe {
        // (a test reads them all)
        let (mut recipe, _) = Recipe::read(self.json).unwrap_or_default();
        recipe.id = self.id.into();
        recipe.name = self.name[0].into();
        recipe.about = self.about[0].into();
        recipe.author = "Wusel Engine".into();
        recipe
    }
}

pub fn all() -> Vec<Recipe> {
    STYLES.iter().map(Style::recipe).collect()
}

/// Name and text of a style in a language; `None`: not one of the engine's own.
pub fn words(id: &str, language: &str) -> Option<(&'static str, &'static str)> {
    STYLES.iter().find(|s| s.id == id).map(|s| (say(&s.name, language), say(&s.about, language)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_good_recipes() {
        for s in &STYLES {
            let (recipe, problems) = Recipe::read(s.json).unwrap_or_else(|e| panic!("{}: {e}", s.id));
            assert_eq!(problems, [], "{}", s.id);
            assert!(!recipe.plan.is_empty() && !recipe.rules.is_empty() && recipe.cheats.is_empty(), "{}", s.id);
            assert!(!s.id.starts_with(crate::recipe::ID) && s.name.iter().chain(&s.about).all(|t| !t.is_empty()));
            assert!(crate::play::Made::built_in(s.recipe()).is_some());
        }
    }
}
