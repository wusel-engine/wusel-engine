// SPDX-License-Identifier: GPL-3.0-or-later

//! What the panel says about a spell, a building or a soldier, with the numbers of the running match. The game's own texts
//! have numbers of one balance written into them; those sentences are left out, and the rules in force are asked instead.

use super::Ui;
use super::reasons::a_minute;
use wusel_formats::guidat::Control;
use wusel_game::folk::{self, Effect};
use wusel_game::game::{BEAT, Game};
use wusel_game::ids::{good, house};
use wusel_game::magic::{Reach, spell};
use wusel_game::military::{PRIEST, bt, full_health, is_unit};

impl Ui {
    /// What the match has to say of whatever the pointer is on goes before the text of the game.
    pub(super) fn tell_facts(&mut self, g: &Game) {
        let Some((c, id)) = self.hover else { return };
        let Some(k) = self.container(c).and_then(|c| c.controls.iter().find(|k| k.id == id)).cloned() else { return };
        if let Some(text) = self.facts(g, c, &k) {
            self.about = Some(text);
        }
    }

    /// The explanation of a button whose thing has numbers in the rules; `None`: what the game says is right.
    pub(super) fn facts(&self, g: &Game, c: usize, k: &Control) -> Option<String> {
        if self.dark {
            return None;
        }
        let name = self.tname(k.tooltip);
        // (what the game says of the kin's things does not hold for a tribe of our own)
        let said = if self.own_tip(c, k).is_some() { String::new() } else { self.text_id(k.tooltip_extra) };
        if let Some(n) = super::sidebars::spell_of(name) {
            return Some(self.of_spell(g, n, &said));
        }
        if let Some(&b) = self.build_buttons.get(&k.id).filter(|_| (9..=13).contains(&c)) {
            return Some(under(&without_numbers(&said), self.of_building(g, b)?));
        }
        if let Some((like, _)) = super::military::soldier_of(self.tribe, name) {
            // (the sentence after his name says what he is; what follows is what he costs and is worth)
            let what = sentences(&said).get(1).filter(|s| !has_number(s)).map_or(String::new(), |s| s.trim().to_owned());
            return Some(under(&what, self.of_soldier(g, folk::own_soldier(self.tribe, like), true)?));
        }
        let [stype] = self.tip_jobs.get(&k.tooltip)?[..] else { return None };
        let counts = (is_unit(stype) || stype == PRIEST) && has_number(&said);
        counts.then(|| Some(under(&without_numbers(&said), self.of_soldier(g, stype, false)?))).flatten()
    }

    fn of_spell(&self, g: &Game, k: u8, said: &str) -> String {
        let first_name = |good: u8| self.good_name(good).split(" / ").next().unwrap_or_default().to_owned();
        let mut does = spell_does(g, self.tribe, k, first_name);
        // (which ground becomes which is known only to the game's text)
        let land = matches!(folk::effect(self.tribe, k), Effect::Of(_, spell::TERRAIN));
        let said = if land { without_numbers(said) } else { String::new() };
        if !said.is_empty() {
            does = format!("{said}\n{does}");
        }
        let mana = g.spell_cost(self.player.max(1), k).max(1);
        let next = g.spell_cost_after(self.tribe, k, mana);
        format!("{does}\n{}", tr!("ui-fact-price", mana = mana, next = next))
    }

    fn of_building(&self, g: &Game, btype: u16) -> Option<Vec<String>> {
        let info = g.building_info(self.tribe, btype)?;
        let rules = g.rules();
        let mut all = Vec::new();
        if bt::is_tower(btype) {
            let above = info.soldiers.iter().filter(|s| s.top).count();
            all.push(tr!("ui-fact-health", n = full_health(&info)));
            all.push(tr!("ui-fact-armor", n = info.armor));
            all.push(tr!("ui-fact-garrison", below = info.soldiers.len() - above, above = above));
        } else if info.house_kind == house::RESIDENCE {
            all.push(tr!("ui-fact-beds", n = u32::from(g.residents(self.player, &info))));
        } else if info.house_kind == house::BIGTEMPLE {
            let mana = rules.config.int("MAGIC", "ManaPerBigTemple", 8);
            all.push(tr!("ui-fact-temple", priests = g.numbers().priests, mana = mana));
        } else {
            let best = wusel_chains::s4::at_best(&rules, self.tribe, btype).filter(|n| *n > 0)?;
            all.push(tr!("ui-fact-best", rate = &a_minute(best)));
        }
        Some(all)
    }

    fn of_soldier(&self, g: &Game, stype: u16, price: bool) -> Option<Vec<String>> {
        let values = g.settler_values(self.tribe, stype)?;
        let mut all = vec![tr!("ui-fact-health", n = g.full_hp(self.player, self.tribe, stype))];
        for (key, n) in [("ui-fact-damage", values.damage), ("ui-fact-armor", values.armor)] {
            if n > 0 {
                all.push(tr!(key, n = n));
            }
        }
        if price {
            let cost = g.numbers().recruit(stype);
            let need = (0..10).filter_map(|slot| wusel_game::barracks::recruit_need(self.tribe, slot)).find(|n| n.stype == stype)?;
            let goods = [(need.weapon, cost.weapon), (good::ARMOR, cost.armor), (good::GOLDBAR, cost.gold)];
            let goods = goods.into_iter().filter(|(good, n)| *good != 0 && *n > 0).map(|(good, n)| format!("{n} × {}", self.good_name(good)));
            let goods = goods.collect::<Vec<_>>().join(", ");
            if !goods.is_empty() {
                all.push(tr!("ui-fact-needs", goods = &goods));
            }
        }
        Some(all)
    }
}

/// What spell `k` of a tribe does by the rules in force.
fn spell_does(g: &Game, tribe: u8, k: u8, good: impl Fn(u8) -> String) -> String {
    let Reach { radius, least, most, seconds } = g.spell_reach(tribe, k);
    let many = &span(least, most);
    let config = |key, usual| g.rules().config.int("MAGIC", key, usual);
    // (from parts of 256)
    let percent = |part: i32| (part * 100 + 128) / 256;
    let key = match folk::effect(tribe, k) {
        Effect::Of(_, spell::GIFT) => "ui-does-gift",
        Effect::Of(_, spell::CONVERT_GOODS) => {
            let (from, to) = g.converted_goods(tribe);
            let many = g.converted_at_most(most);
            return tr!("ui-does-convert", many = many, radius = radius, from = &good(from), to = &good(to));
        }
        Effect::Of(0, spell::FOOD) => "ui-does-fish",
        Effect::Of(1, spell::FOOD) => "ui-does-game",
        Effect::Of(2, spell::FOOD) => "ui-does-crops",
        Effect::Of(_, spell::FOOD) => "ui-does-mines",
        Effect::Of(_, spell::TERRAIN) => "ui-does-land",
        Effect::Of(0, spell::DEFENCE) => {
            let percent = 100 - percent(config("ShieldDmgDecrease256", 128));
            return tr!("ui-does-shield", many = many, radius = radius, seconds = seconds, percent = percent);
        }
        Effect::Of(0, spell::ATTACK) => {
            let (least, most) = g.lightning_damage();
            return tr!("ui-does-lightning", many = many, radius = radius, damage = &span(least, most));
        }
        Effect::Of(0, spell::SOLDIERS) => "ui-does-join",
        Effect::Of(0, _) => "ui-does-ore",
        Effect::Of(1, spell::DEFENCE) => "ui-does-freeze",
        Effect::Of(1, spell::ATTACK) => {
            let percent = percent(config("BloodlustDmgIncrease256", 256));
            return tr!("ui-does-rage", many = many, radius = radius, seconds = seconds, percent = percent);
        }
        Effect::Of(1, spell::SOLDIERS) => "ui-does-fear",
        Effect::Of(1, _) => return tr!("ui-does-hammer", radius = radius, damage = g.numbers().hammer_damage),
        Effect::Of(2, spell::DEFENCE) => "ui-does-ban",
        Effect::Of(2, spell::ATTACK) => "ui-does-butterflies",
        Effect::Of(2, spell::SOLDIERS) => "ui-does-promote",
        Effect::Of(2, _) => {
            let [least, most] = g.numbers().stone_heap;
            return tr!("ui-does-stones", many = many, radius = radius, size = &span(least, most));
        }
        Effect::Of(_, spell::DEFENCE) => "ui-does-doors",
        Effect::Of(_, spell::ATTACK) => "ui-does-unseen",
        Effect::Of(_, spell::SOLDIERS) => "ui-does-peace",
        Effect::Of(..) => return tr!("ui-does-oracle", seconds = BEAT.seconds(g.numbers().oracle_ticks.max(0) as u32)),
        Effect::Pioneers => "ui-does-pioneers",
        Effect::BurnWood => "ui-does-fire",
        Effect::Forest => "ui-does-trees",
        Effect::NoArrows => "ui-does-no-arrows",
        Effect::CallHelp => "ui-does-help",
    };
    tr!(key, many = many, radius = radius, seconds = seconds)
}

/// "8–12", or only one number.
fn span(least: i32, most: i32) -> String {
    if least >= most { least.to_string() } else { format!("{least}–{most}") }
}

fn under(said: &str, facts: Vec<String>) -> String {
    let said = Some(said.to_owned()).filter(|s| !s.is_empty());
    said.into_iter().chain(facts).collect::<Vec<_>>().join("\n")
}

fn has_number(s: &str) -> bool {
    s.contains(|c: char| c.is_ascii_digit() || ('０'..='９').contains(&c))
}

/// Every sentence with the space that follows it. A point inside a number or an abbreviation ends none.
fn sentences(text: &str) -> Vec<&str> {
    let mut all = Vec::new();
    let (mut from, mut ended) = (0, false);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|n| n.1);
        ended |= matches!(c, '。' | '！' | '？' | '\n') || matches!(c, '.' | '!' | '?') && next.is_none_or(char::is_whitespace);
        if ended && next.is_some_and(|n| !n.is_whitespace()) {
            if next.is_some_and(|n| !n.is_lowercase()) {
                all.push(&text[from..i + c.len_utf8()]);
                from = i + c.len_utf8();
            }
            ended = false;
        }
    }
    all.push(&text[from..]);
    all.retain(|s| !s.trim().is_empty());
    all
}

fn without_numbers(text: &str) -> String {
    sentences(text).into_iter().filter(|s| !has_number(s)).collect::<String>().trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wusel_game::rules::Rules;

    #[test]
    fn sentences_with_numbers_go() {
        let of = without_numbers;
        assert_eq!(of("This is a tower. It guards the land! Health: 250 | Armor: 5"), "This is a tower. It guards the land!");
        assert_eq!(of("Makes 3.16 boards. Needs mind. one worker. Good"), "Needs mind. one worker. Good");
        assert_eq!(of("这是塔楼。生命值：250。很好。"), "这是塔楼。很好。");
        assert_eq!(of("Nothing to change"), "Nothing to change");
        assert_eq!(of("Up to 32 stones."), "");
        assert_eq!(sentences("A, level 1. He fights. Needs 2 bars."), ["A, level 1. ", "He fights. ", "Needs 2 bars."]);
    }

    fn a_match(rules: Rules) -> Game {
        use wusel_game::randmap::{Params, map_for_path, name_of};
        use wusel_game::script::{GameSetup, Slot};
        let map = map_for_path(std::path::Path::new(&name_of(&Params { seed: 7, size: 256, players: 2, ..Params::default() }))).expect("a random map");
        let mut setup = GameSetup::from_map(&map);
        for (n, s) in setup.slots.iter_mut().enumerate() {
            *s = if n < 2 { Slot { team: n as u8 + 1, kind: 1 } } else { Slot { team: 0, kind: 0 } };
        }
        setup.tribes = vec![0; setup.slots.len()];
        Game::from_map_with(&map, Arc::new(rules), setup).expect("a match")
    }

    /// Every spell says what it does with the numbers of its match (with the installed game only).
    #[test]
    fn spells_say_the_numbers_in_force() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let Ok(rules) = Rules::load(&dir, false) else { return };
        let mut other = Rules::load(&dir, false).unwrap();
        other.numbers.hammer_damage = 777;
        other.numbers.stone_heap = [3, 7];
        let (usual, other) = (a_match(rules), a_match(other));
        for tribe in [0, 1, 2, 4, folk::EGYPTIANS, folk::ASIANS, folk::AMAZONS, folk::ROMANS_3] {
            for k in 0..8 {
                let text = spell_does(&usual, tribe, k, |good| format!("good {good}"));
                assert!(has_number(&text) && !text.contains("ui-does") && !text.contains('$'), "tribe {tribe}, spell {k}: {text}");
            }
        }
        let name = |_| String::new();
        assert!(spell_does(&other, 1, spell::SPECIAL, name).contains("777"));
        assert!(!spell_does(&usual, 1, spell::SPECIAL, name).contains("777"));
        assert!(spell_does(&other, 2, spell::SPECIAL, name).contains("3–7"));
    }

    /// The buildings and soldiers of the panel have their numbers from the rules, and nothing of the numbers in the game's
    /// texts is left (with the installed game only).
    #[test]
    fn buttons_say_the_numbers_in_force() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let Ok(mut rules) = Rules::load(&dir, false) else { return };
        for tribe in [0usize, 1, 2, 4] {
            rules.data.buildings[tribe].get_mut(&i32::from(bt::BIG_TOWER)).unwrap().hitpoints = 4 * 7531;
            rules.data.settlers[tribe].get_mut(&29).unwrap().damage = 6421;
        }
        let g = a_match(rules);
        for tribe in [0, 1, 2, 4] {
            let mut ui = Ui::new(&dir, tribe, g.rules().names()).unwrap();
            ui.player = 1;
            let all: Vec<(usize, Control)> = ui.dat.containers.iter().flatten().flat_map(|c| c.controls.iter().map(|k| (c.index, k.clone()))).collect();
            let told: Vec<String> = all.iter().filter_map(|(c, k)| ui.facts(&g, *c, k)).collect();
            assert!(told.iter().any(|t| t.contains("7531")), "tribe {tribe}: no tower");
            assert!(told.iter().any(|t| t.contains("6421")), "tribe {tribe}: no swordsman");
            assert!(told.iter().all(|t| !t.contains("(R)") && !t.contains("UBO")), "tribe {tribe}");
        }
    }
}
